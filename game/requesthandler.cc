#include "performous-core/src/settings.rs.h"
#include "requesthandler.hh"
#include "unicode.hh"
#include "game.hh"

#include <cstdint>
#include <string_view>

#ifdef USE_WEBSERVER
namespace {
	// cpprest's string reply overloads reinterpret a char stream buffer as
	// an unsigned-char buffer. Build a byte stream with the correct type.
	void replyBytes(web::http::http_request const& request, web::http::status_code status,
		std::string_view text, std::string const& mime = "text/plain; charset=utf-8") {
		std::vector<unsigned char> bytes(text.begin(), text.end());
		auto body = concurrency::streams::bytestream::open_istream(std::move(bytes));
		request.reply(status, body, text.size(), utility::conversions::to_string_t(mime));
	}

	std::string_view view(rust::String const& value) {
		return {value.data(), value.size()};
	}

	void replyJson(web::http::http_request const& request, rust::String const& value) {
		replyBytes(request, web::http::status_codes::OK, view(value), "application/json");
	}

	remote::Song snapshot(Song const& song, double duration = 0.0) {
		return {rust::String(song.title), rust::String(song.artist), rust::String(song.edition),
			rust::String(song.language), rust::String(song.creator), rust::String(song.providedBy),
			rust::String(song.comment), song.loadStatus == Song::LoadStatus::PARSERERROR, duration};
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
		auto content_type = std::string(remote::mime(path));
		if (content_type.empty()) content_type = getImageMimeType(path);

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

void RequestHandler::Get(web::http::http_request request) {
	auto path = utility::conversions::to_utf8string(request.relative_uri().path());
	auto query = utility::conversions::to_utf8string(request.relative_uri().query());
	SpdLogger::debug(LogSystem::WEBSERVER, "RequestHandler GET request, path={}", path + (query.empty() ? "" : "?" + query));
	using Get = remote::Get;
	switch (remote::get(path)) {
		case Get::Index: HandleFile(request, "index.html"); break;
		case Get::File: HandleFile(request); break;
		case Get::Library: {
			auto lock = m_songs.lockBrowser();
			m_songs.setFilter("");
			auto sort = browser::web_order(query);
			if (sort.valid) m_songs.sortSpecificChange(static_cast<unsigned short>(sort.order), sort.descending);
			m_songs.update();
			replyJson(request, songs(std::move(lock), remote::List::Library));
			break;
		}
		case Get::Language: {
			rust::Vec<remote::Translation> items;
			for (auto const& [key, text]: GenerateLocaleDict())
				items.push_back({rust::String(UnicodeUtil::toLower(key)), rust::String(text)});
			replyJson(request, remote::translations(std::move(items)));
			break;
		}
		case Get::Playlist: {
			auto queue = m_game.getCurrentPlayList().snapshot();
			rust::Vec<remote::Song> items;
			items.reserve(queue->size());
			for (auto const& song: *queue) {
				auto lock = m_songs.lockBrowser();
				items.push_back(snapshot(*song, song->getDurationSeconds()));
			}
			replyJson(request, remote::songs(remote::List::Playlist, std::move(items)));
			break;
		}
		case Get::Timeout:
			replyBytes(request, web::http::status_codes::OK, std::to_string(settings::playlist_timeout()));
			break;
	}
}

void RequestHandler::Post(web::http::http_request request) {
	auto path = utility::conversions::to_utf8string(request.relative_uri().path());
	SpdLogger::debug(LogSystem::WEBSERVER, "RequestHandler POST request, path={}", utility::conversions::to_utf8string(request.relative_uri().to_string()));
	std::string body;
	try {
		body = request.extract_utf8string().get();
	} catch (std::exception const& e) {
		SpdLogger::error(LogSystem::WEBSERVER, "Cannot read POST body: {}", e.what());
	}
	auto& queue = m_game.getCurrentPlayList();
	auto command = remote::post(path, {reinterpret_cast<std::uint8_t const*>(body.data()), body.size()}, queue.size());
	using Op = remote::Operation;
	switch (command.operation) {
		case Op::Reply:
			replyBytes(request, command.status, view(command.message));
			return;
		case Op::Search: {
			auto lock = m_songs.lockBrowser();
			m_songs.setFilter(std::string(command.query));
			replyJson(request, songs(std::move(lock), remote::List::Search));
			return;
		}
		case Op::Add: {
			auto lock = m_songs.lockBrowser();
			auto song = findSong(command.song);
			if (!song || song->loadStatus == Song::LoadStatus::PARSERERROR) {
				replyBytes(request, web::http::status_codes::NotFound, view(command.song.unavailable(bool(song))));
				return;
			}
			SpdLogger::debug(LogSystem::WEBSERVER, "Adding {} - {} to the playlist.", song->artist, song->title);
			queue.addSong(song);
			break;
		}
		case Op::Remove:
			if (!queue.removeSong(command.index)) {
				replyBytes(request, web::http::status_codes::BadRequest, "Unknown song id.");
				return;
			}
			break;
		case Op::Move:
			queue.move(command.index, command.position);
			break;
	}
	{
		auto lock = m_songs.lockBrowser();
		if (auto screen = dynamic_cast<ScreenPlaylist*>(m_game.getScreen("Playlist"))) screen->triggerSongListUpdate();
	}
	replyBytes(request, command.status, view(command.message));
}

void RequestHandler::Delete(web::http::http_request request)
{
	request.reply(web::http::status_codes::OK);
}

void RequestHandler::Put(web::http::http_request request)
{
	request.reply(web::http::status_codes::OK);
}

rust::String RequestHandler::songs(std::unique_lock<std::mutex> lock, remote::List list) {
	// Copy mutable metadata under the browser lock. Serialize after releasing it.
	rust::Vec<remote::Song> items;
	items.reserve(m_songs.size());
	for (std::size_t i = 0; i < m_songs.size(); ++i) items.push_back(snapshot(*m_songs[i]));
	lock.unlock();
	return remote::songs(list, std::move(items));
}

std::shared_ptr<Song> RequestHandler::findSong(remote::Song const& wanted) {
	m_songs.setFilter("");
	for (std::size_t i = 0; i < m_songs.size(); ++i) {
		auto const& song = *m_songs[i];
		if (song.title == view(wanted.title) && song.artist == view(wanted.artist) &&
			song.edition == view(wanted.edition) && song.language == view(wanted.language) &&
			song.creator == view(wanted.creator) && song.providedBy == view(wanted.provided_by) &&
			song.comment == view(wanted.comment)) return m_songs[i];
	}
	return {};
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
