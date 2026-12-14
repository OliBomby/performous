#include "performous-core/src/settings.rs.h"
#include "requesthandler.hh"
#include "unicode.hh"
#include "game.hh"

#include <cstdint>

#ifdef USE_WEBSERVER
namespace {
	// cpprest's string reply overloads reinterpret a char stream buffer as
	// an unsigned-char buffer. Build a byte stream with the correct type.
	void replyBytes(web::http::http_request const& request, web::http::status_code status,
		std::string const& text, std::string const& mime = "text/plain; charset=utf-8") {
		std::vector<unsigned char> bytes(text.begin(), text.end());
		auto body = concurrency::streams::bytestream::open_istream(std::move(bytes));
		request.reply(status, body, text.size(), utility::conversions::to_string_t(mime));
	}

	void replyJson(web::http::http_request const& request, web::json::value const& value) {
		replyBytes(request, web::http::status_codes::OK, utility::conversions::to_utf8string(value.serialize()), "application/json");
	}
}

RequestHandler::RequestHandler(Game& game, Songs& songs)
	: m_game(game), m_songs(songs) {
}

RequestHandler::RequestHandler(Game& game, std::string url, Songs& songs)
	: m_listener(utility::conversions::to_string_t(url)), m_game(game), m_songs(songs) {
	m_listener.support(web::http::methods::GET, std::bind(&RequestHandler::Get, this, std::placeholders::_1));
	m_listener.support(web::http::methods::PUT, std::bind(&RequestHandler::Put, this, std::placeholders::_1));
	m_listener.support(web::http::methods::POST, std::bind(&RequestHandler::Post, this, std::placeholders::_1));
	m_listener.support(web::http::methods::DEL, std::bind(&RequestHandler::Delete, this, std::placeholders::_1));

}

void RequestHandler::Error(pplx::task<void>& t) {
	try {
		t.get();
	}
	catch (...) {
	}
}

void RequestHandler::HandleFile(web::http::http_request request, std::string filePath) {
	std::string fileToSend;
	std::string clientIp = utility::conversions::to_utf8string(request.remote_address());
	auto path = filePath != "" ? utility::conversions::to_utf8string(utility::conversions::to_string_t(filePath)) : utility::conversions::to_utf8string(request.relative_uri().path());
	auto const fileName = fs::path(path).filename().string();

	try {
		fileToSend = findFile(fileName).string();
	}
	catch (std::exception const& e) {  // findFile("") (e.g. GET /js/) throws std::logic_error
		SpdLogger::error(LogSystem::WEBSERVER, std::string("HandleFile() File Not Found. Client {}. {}"), clientIp, e.what());
		auto const errorMsg = std::string("INTERNAL ERROR, MISSING FILE: ") + e.what();
		replyBytes(request, web::http::status_codes::NotFound, errorMsg);
		return;
	}


	concurrency::streams::fstream::open_istream(utility::conversions::to_string_t(fileToSend), std::ios::in).then([=](concurrency::streams::istream is) {
		std::string content_type = "";
		if (path.find(".html") != std::string::npos) {
			content_type = "text/html";
		}
		else if (path.find(".js") != std::string::npos) {
			content_type = "text/javascript";
		}
		else if (path.find(".css") != std::string::npos) {
			content_type = "text/css";
		}
		else
		{
			// This will identify most common image types or use "application/octet-stream"
			content_type = getImageMimeType(path);
		}

		request.reply(web::http::status_codes::OK, is, utility::conversions::to_string_t(content_type)).then([](pplx::task<void> t) {
			try {
				t.get();
			}
			catch (...) {
				//
			}
			});

		}).then([=](pplx::task<void>t) {
			try {
				t.get();
			}
			catch (const web::http::http_exception &e) {
				SpdLogger::error(LogSystem::WEBSERVER, std::string("HandleFile() HTTP Exception. Client {}. {}"), clientIp, e.what());
				auto const errorMsg = std::string("HTTP ERROR: ") + e.what();
				replyBytes(request, web::http::status_codes::InternalError, errorMsg);
			}
			catch (const std::exception &e)
			{
				SpdLogger::error(LogSystem::WEBSERVER, std::string("HandleFile() Std. Exception. Client {}. {}"), clientIp, e.what());
				auto const errorMsg = std::string("INTERNAL ERROR: ") + e.what();
				replyBytes(request, web::http::status_codes::InternalError, errorMsg);
			}
			catch (...) {
				SpdLogger::error(LogSystem::WEBSERVER, "HandleFile() Unknown Exception. Client {}.", clientIp);
				replyBytes(request, web::http::status_codes::InternalError, "INTERNAL ERROR: Unknown Exception");
			}
		});
}

void RequestHandler::Get(web::http::http_request request)
{
	std::string content_type = "text/html";
	auto uri = request.relative_uri().path();
	auto query = utility::conversions::to_utf8string(request.relative_uri().query());
	if (query != "") {
		uri += utility::conversions::to_string_t("?") + request.relative_uri().query();
	}
	SpdLogger::debug(LogSystem::WEBSERVER, "RequestHandler GET request, path={}", utility::conversions::to_utf8string(uri));
	auto path = utility::conversions::to_utf8string(request.relative_uri().path());
	if (path == "/") {
		HandleFile(request, findFile("index.html").string());
	}
	else if (path == "/api/getDataBase.json") { //get database
		auto lock = m_songs.lockBrowser();
		m_songs.setFilter("");
		auto sort = browser::web_order(query);
		if (sort.valid) m_songs.sortSpecificChange(static_cast<unsigned short>(sort.order), sort.descending);
		m_songs.update();
		auto jsonRoot = SongsToJsonObject(std::move(lock), true);
		replyJson(request, jsonRoot);
		return;
	}
	else if (path == "/api/language") {
		auto localeMap = GenerateLocaleDict();
		web::json::value jsonRoot = web::json::value::object();
		for (auto const& kv : localeMap) {
			std::string key = kv.first;
			//Hack to get an easy key value pair within the json object.
			if (key == "Web interface by Niek Nooijens and Arjan Speiard, for full credits regarding Performous see /docs/Authors.txt") {
				key = "Credits";
			}
			std::replace(key.begin(), key.end(), ' ', '_');
			key = UnicodeUtil::toLower(key);
			jsonRoot[utility::conversions::to_string_t(key)] = web::json::value(utility::conversions::to_string_t(kv.second));
		}
		replyJson(request, jsonRoot);
		return;
	}
	else if (path == "/api/getCurrentPlaylist.json") {
		web::json::value jsonRoot = web::json::value::array();
		unsigned i = 0;
		for (auto const& song : m_game.getCurrentPlayList().getList()) {
			auto lock = m_songs.lockBrowser();
			web::json::value songObject = web::json::value::object();
			songObject[utility::conversions::to_string_t("Title")] = web::json::value::string(utility::conversions::to_string_t(song->title));
			songObject[utility::conversions::to_string_t("Artist")] = web::json::value::string(utility::conversions::to_string_t(song->artist));
			songObject[utility::conversions::to_string_t("Edition")] = web::json::value::string(utility::conversions::to_string_t(song->edition));
			songObject[utility::conversions::to_string_t("Language")] = web::json::value::string(utility::conversions::to_string_t(song->language));
			songObject[utility::conversions::to_string_t("Creator")] = web::json::value::string(utility::conversions::to_string_t(song->creator));
			songObject[utility::conversions::to_string_t("Duration")] = web::json::value(song->getDurationSeconds());
			songObject[utility::conversions::to_string_t("HasError")] = web::json::value::boolean(song->loadStatus == Song::LoadStatus::PARSERERROR);
			songObject[utility::conversions::to_string_t("ProvidedBy")] = web::json::value(utility::conversions::to_string_t(song->providedBy));
			songObject[utility::conversions::to_string_t("Comment")] = web::json::value(utility::conversions::to_string_t(song->comment));
			jsonRoot[i] = songObject;
			i++;
		}

		replyJson(request, jsonRoot);
		return;
	}
	else if (path == "/api/getplaylistTimeout") {
		replyBytes(request, web::http::status_codes::OK, std::to_string(settings::playlist_timeout()));
		return;
	}
	else {
		HandleFile(request);
	}
}

void RequestHandler::Post(web::http::http_request request)
{
	auto uri = request.relative_uri().path();
	auto query = utility::conversions::to_utf8string(request.relative_uri().query());
	if (query != "") {
		uri += utility::conversions::to_string_t("?") + request.relative_uri().query();
	}
	SpdLogger::debug(LogSystem::WEBSERVER, "RequestHandler POST request, path={}", utility::conversions::to_utf8string(uri));

	auto path = utility::conversions::to_utf8string(request.relative_uri().path());

	web::json::value jsonPostBody = ExtractJsonFromRequest(request);

	if (jsonPostBody == web::json::value::null()) {
		replyBytes(request, web::http::status_codes::BadRequest, "Post body is malformed. Please make a valid request.");
		return;
	}

	if (path == "/api/add") {
		auto lock = m_songs.lockBrowser();
		std::shared_ptr<Song> songPointer = GetSongFromJSON(jsonPostBody);
		if (!songPointer) {
			auto artist = utility::conversions::to_utf8string(jsonPostBody[utility::conversions::to_string_t("Artist")].as_string());
			auto title = utility::conversions::to_utf8string(jsonPostBody[utility::conversions::to_string_t("Title")].as_string());
			replyBytes(request, web::http::status_codes::NotFound, "Song \"" + artist + " - " + title + "\" was not found.");
			return;
		}
		else if (songPointer->loadStatus == Song::LoadStatus::PARSERERROR) {
			auto artist = utility::conversions::to_utf8string(jsonPostBody[utility::conversions::to_string_t("Artist")].as_string());
			auto title = utility::conversions::to_utf8string(jsonPostBody[utility::conversions::to_string_t("Title")].as_string());
			replyBytes(request, web::http::status_codes::NotFound, "Song \"" + artist + " - " + title + "\" Song load status is error. Please check what's wrong with it.");
			return;
		}
		else {
			SpdLogger::debug(LogSystem::WEBSERVER, "Adding {} - {} to the playlist.", songPointer->artist, songPointer->title);
			m_game.getCurrentPlayList().addSong(songPointer);
			ScreenPlaylist* m_pp = dynamic_cast<ScreenPlaylist*>(m_game.getScreen("Playlist"));
			m_pp->triggerSongListUpdate();

			replyBytes(request, web::http::status_codes::OK, "success");
			return;
		}
	}
	else if (path == "/api/remove") {
		if (m_game.getCurrentPlayList().isEmpty()) {
			replyBytes(request, web::http::status_codes::BadRequest, "Playlist is empty.");
			return;
		}
		try {
			unsigned songIdToDelete = jsonPostBody[utility::conversions::to_string_t("songId")].as_number().to_uint32();
			if (!m_game.getCurrentPlayList().removeSong(songIdToDelete)) {
				replyBytes(request, web::http::status_codes::BadRequest, "Unknown song id.");
				return;
			}
			ScreenPlaylist* m_pp = dynamic_cast<ScreenPlaylist*>(m_game.getScreen("Playlist"));
			m_pp->triggerSongListUpdate();

			replyBytes(request, web::http::status_codes::OK, "success");
			return;
		}
		catch (web::json::json_exception const& e) {
			std::string str = std::string("JSON Exception: ") + e.what();
			replyBytes(request, web::http::status_codes::BadRequest, str);
			return;
		}
	}
	else if (path == "/api/setposition") {
		if (m_game.getCurrentPlayList().isEmpty()) {
			replyBytes(request, web::http::status_codes::BadRequest, "Playlist is empty.");
			return;
		}
		try {
			unsigned songIdToMove = jsonPostBody[utility::conversions::to_string_t("songId")].as_number().to_uint32();
			unsigned positionToMoveTo = jsonPostBody[utility::conversions::to_string_t("position")].as_number().to_uint32();
			unsigned sizeOfPlaylist = static_cast<unsigned>(m_game.getCurrentPlayList().size());
			if (songIdToMove >= sizeOfPlaylist) {
				replyBytes(request, web::http::status_codes::BadRequest, "Not gonna move the unknown song you've provided \"" + std::to_string(songIdToMove + 1) + "\". Please make a valid request.");
				return;
			}
			if (positionToMoveTo < sizeOfPlaylist) {
				m_game.getCurrentPlayList().move(songIdToMove, positionToMoveTo);
				ScreenPlaylist* m_pp = dynamic_cast<ScreenPlaylist*>(m_game.getScreen("Playlist"));
				m_pp->triggerSongListUpdate();
				replyBytes(request, web::http::status_codes::OK, "success");
				return;
			}
			else {
				replyBytes(request, web::http::status_codes::BadRequest, "Not gonna move the song to \"" + std::to_string(positionToMoveTo + 1) + "\" since the list ain't that long. Please make a valid request.");
				return;
			}
		}
		catch (web::json::json_exception const& e) {
			std::string str = std::string("JSON Exception: ") + e.what();
			replyBytes(request, web::http::status_codes::BadRequest, str);
			return;
		}
	}
	else if (path == "/api/search") {
		auto query = utility::conversions::to_utf8string(jsonPostBody[utility::conversions::to_string_t("query")].as_string());
		auto lock = m_songs.lockBrowser();
		m_songs.setFilter(query);
		auto jsonRoot = SongsToJsonObject(std::move(lock), false);
		replyJson(request, jsonRoot);
		return;
	}
	else {
		replyBytes(request, web::http::status_codes::NotFound, "The path \"" + path + "\" was not found.");
		return;
	}
}

void RequestHandler::Delete(web::http::http_request request)
{
	request.reply(web::http::status_codes::OK);
}

void RequestHandler::Put(web::http::http_request request)
{
	request.reply(web::http::status_codes::OK);
}

web::json::value RequestHandler::ExtractJsonFromRequest(web::http::http_request request) {
	web::json::value jsonBody = web::json::value::null();
	request.extract_json().then([&jsonBody](pplx::task<web::json::value> task)
		{
			try
			{
				jsonBody = task.get();
			}
			catch (web::json::json_exception const& e)
			{
				SpdLogger::error(LogSystem::WEBSERVER, "CPPRest JSON ERROR. Exception={}", e.what());
			}
		}).wait();

		return jsonBody;
}


web::json::value RequestHandler::SongsToJsonObject(std::unique_lock<std::mutex> lock, bool includeName) {
	// The UI can reload a Song in place. Copy the response fields while
	// locked, then release the browser before allocating JSON objects.
	struct Item {
		std::string title, artist, edition, language, creator, providedBy, comment;
		bool error;
	};
	std::vector<Item> items;
	items.reserve(m_songs.size());
	for (std::size_t i = 0; i < m_songs.size(); ++i) {
		auto const& song = *m_songs[i];
		items.push_back({song.title, song.artist, song.edition, song.language, song.creator,
			song.providedBy, song.comment, song.loadStatus == Song::LoadStatus::PARSERERROR});
	}
	lock.unlock();

	web::json::value root = web::json::value::array(items.size());
	for (std::size_t i = 0; i < items.size(); ++i) {
		auto const& song = items[i];
		auto object = web::json::value::object();
		auto put = [&](std::string const& key, std::string const& text) {
			object[utility::conversions::to_string_t(key)] = web::json::value::string(utility::conversions::to_string_t(text));
		};
		put("Title", song.title);
		put("Artist", song.artist);
		put("Edition", song.edition);
		put("Language", song.language);
		put("Creator", song.creator);
		if (includeName) put("name", song.artist + " " + song.title);
		object[utility::conversions::to_string_t("HasError")] = web::json::value::boolean(song.error);
		put("ProvidedBy", song.providedBy);
		put("Comment", song.comment);
		root[i] = std::move(object);
	}
	return root;
}

std::shared_ptr<Song> RequestHandler::GetSongFromJSON(web::json::value jsonDoc) {
	m_songs.setFilter("");

	for (size_t i = 0; i < m_songs.size(); i++) {
		if (m_songs[i]->title == utility::conversions::to_utf8string(jsonDoc[utility::conversions::to_string_t("Title")].as_string()) &&
			m_songs[i]->artist == utility::conversions::to_utf8string(jsonDoc[utility::conversions::to_string_t("Artist")].as_string()) &&
			m_songs[i]->edition == utility::conversions::to_utf8string(jsonDoc[utility::conversions::to_string_t("Edition")].as_string()) &&
			m_songs[i]->language == utility::conversions::to_utf8string(jsonDoc[utility::conversions::to_string_t("Language")].as_string()) &&
			m_songs[i]->creator == utility::conversions::to_utf8string(jsonDoc[utility::conversions::to_string_t("Creator")].as_string()) &&
			m_songs[i]->providedBy == utility::conversions::to_utf8string(jsonDoc[utility::conversions::to_string_t("ProvidedBy")].as_string()) &&
			m_songs[i]->comment == utility::conversions::to_utf8string(jsonDoc[utility::conversions::to_string_t("Comment")].as_string())) {
				SpdLogger::info(LogSystem::WEBSERVER, "Found requested song, {} - {}", m_songs[i]->artist, m_songs[i]->title);
				return m_songs[i];
		}
	}
	SpdLogger::info(LogSystem::WEBSERVER, "Couldn't find requested song, {} - {}", utility::conversions::to_utf8string(jsonDoc[utility::conversions::to_string_t("Artist")].as_string()), utility::conversions::to_utf8string(jsonDoc[utility::conversions::to_string_t("Title")].as_string()));
	return std::shared_ptr<Song>();
}

std::map<std::string, std::string> RequestHandler::GenerateLocaleDict() {
	std::vector<std::string> translationKeys = GetTranslationKeys();
	std::map<std::string, std::string> localeMap;
	for (auto const& translationKey : translationKeys) {
		localeMap[translationKey] = _(translationKey);
	}
	return localeMap;
}

std::vector<std::string> RequestHandler::GetTranslationKeys() {
	std::vector<std::string> tranlationKeys = {
		translate_noop("Performous web frontend"),
		translate_noop("View database"),
		translate_noop("View playlist"),
		translate_noop("Search and add"),
		translate_noop("Sort by"),
		translate_noop("Artist"),
		translate_noop("Title"),
		translate_noop("Language"),
		translate_noop("Edition"),
		translate_noop("Creator"),
		translate_noop("Sort order"),
		translate_noop("Normal"),
		translate_noop("Inverted"),
		translate_noop("Update every 10 sec"),
		translate_noop("Refresh database"),
		translate_noop("Upcoming songs"),
		translate_noop("Refresh playlist"),
		translate_noop("Web interface by Niek Nooijens and Arjan Speiard, for full credits regarding Performous see /docs/Authors.txt"),
		translate_noop("Search"),
		translate_noop("Available songs"),
		translate_noop("Search for songs"),
		translate_noop("Yes"),
		translate_noop("No"),
		translate_noop("Move up"),
		translate_noop("Move down"),
		translate_noop("Set position"),
		translate_noop("Remove song"),
		translate_noop("Desired position of song"),
		translate_noop("Cancel"),
		translate_noop("Successfully removed song from playlist."),
		translate_noop("Failed removing song from playlist!"),
		translate_noop("Successfully changed position of song."),
		translate_noop("Failed changing position of song!"),
		translate_noop("Successfully moved song up."),
		translate_noop("Failed moving song up!"),
		translate_noop("Successfully moved song down."),
		translate_noop("Failed moving song down!"),
		translate_noop("Successfully added song to the playlist."),
		translate_noop("Failed adding song to the playlist!"),
		translate_noop("No songs found with current filter."),
		translate_noop("Has error")
	};

	return tranlationKeys;
}
#endif
