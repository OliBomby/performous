#include "webserver.hh"

#ifdef USE_WEBSERVER
#include "performous-core/src/settings.rs.h"
#include "songs.hh"
#include "log.hh"
#include "unicode.hh"
#include "game.hh"

#include <string_view>

namespace {
	std::string_view view(rust::String const& value) {
		return {value.data(), value.size()};
	}

	remote::Song snapshot(Song const& song, double duration = 0.0) {
		return {rust::String(song.title), rust::String(song.artist), rust::String(song.edition),
			rust::String(song.language), rust::String(song.creator), rust::String(song.providedBy),
			rust::String(song.comment), song.loadStatus == Song::LoadStatus::PARSERERROR, duration};
	}
}

void WebServer::file(remote::Event& event, std::string const& path) {
	try {
		auto name = fs::path(path).filename().string();
		auto lock = m_songs.lockBrowser();
		auto filename = findFile(name).u8string();
		lock.unlock();
		auto mime = std::string(remote::mime(path));
		if (mime.empty()) mime = getImageMimeType(path);
		event.reply->file({reinterpret_cast<std::uint8_t const*>(filename.data()), filename.size()}, mime);
	} catch (std::exception const& e) {
		SpdLogger::error(LogSystem::WEBSERVER, "HandleFile() File Not Found. {}", e.what());
		event.reply->text(404, rust::String(std::string("INTERNAL ERROR, MISSING FILE: ") + e.what()));
	}
}

void WebServer::get(remote::Event& event) {
	auto path = std::string(event.path);
	auto query = std::string(event.query);
	SpdLogger::debug(LogSystem::WEBSERVER, "RequestHandler GET request, path={}", path + (query.empty() ? "" : "?" + query));
	using Get = remote::Get;
	switch (remote::get(path)) {
		case Get::Index: file(event, "index.html"); break;
		case Get::File: file(event, path); break;
		case Get::Library: {
			auto lock = m_songs.lockBrowser();
			m_songs.setFilter("");
			auto sort = browser::web_order(query);
			if (sort.valid) m_songs.sortSpecificChange(static_cast<unsigned short>(sort.order), sort.descending);
			m_songs.update();
			event.reply->json(songs(std::move(lock), remote::List::Library));
			break;
		}
		case Get::Language: {
			rust::Vec<remote::Translation> items;
			auto lock = m_songs.lockBrowser();
			for (auto const& [key, text]: GenerateLocaleDict())
				items.push_back({rust::String(UnicodeUtil::toLower(key)), rust::String(text)});
			lock.unlock();
			event.reply->json(remote::translations(std::move(items)));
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
			event.reply->json(remote::songs(remote::List::Playlist, std::move(items)));
			break;
		}
		case Get::Timeout:
			event.reply->text(200, rust::String(std::to_string(settings::playlist_timeout())));
			break;
	}
}

void WebServer::post(remote::Event& event) {
	SpdLogger::debug(LogSystem::WEBSERVER, "RequestHandler POST request, path={}", std::string(event.path));
	auto& queue = m_game.getCurrentPlayList();
	auto command = remote::post(event.path, {event.body.data(), event.body.size()}, queue.size());
	using Op = remote::Operation;
	switch (command.operation) {
		case Op::Reply:
			event.reply->text(command.status, std::move(command.message));
			return;
		case Op::Search: {
			auto lock = m_songs.lockBrowser();
			m_songs.setFilter(std::string(command.query));
			event.reply->json(songs(std::move(lock), remote::List::Search));
			return;
		}
		case Op::Add: {
			auto lock = m_songs.lockBrowser();
			auto song = findSong(command.song);
			if (!song || song->loadStatus == Song::LoadStatus::PARSERERROR) {
				event.reply->text(404, command.song.unavailable(bool(song)));
				return;
			}
			SpdLogger::debug(LogSystem::WEBSERVER, "Adding {} - {} to the playlist.", song->artist, song->title);
			queue.addSong(song);
			break;
		}
		case Op::Remove:
			if (!queue.removeSong(command.index)) {
				event.reply->text(400, "Unknown song id.");
				return;
			}
			break;
		case Op::Move:
			queue.move(command.index, command.position);
			break;
	}
	queue.notifyRemoteEdit();
	event.reply->text(command.status, std::move(command.message));
}

rust::String WebServer::songs(std::unique_lock<std::mutex> lock, remote::List list) {
	// Copy mutable metadata under the browser lock. Serialize after releasing it.
	rust::Vec<remote::Song> items;
	items.reserve(m_songs.size());
	for (std::size_t i = 0; i < m_songs.size(); ++i) items.push_back(snapshot(*m_songs[i]));
	lock.unlock();
	return remote::songs(list, std::move(items));
}

std::shared_ptr<Song> WebServer::findSong(remote::Song const& wanted) {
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

std::map<std::string, std::string> WebServer::GenerateLocaleDict() {
	std::vector<std::string> translationKeys = GetTranslationKeys();
	std::map<std::string, std::string> localeMap;
	for (auto const& translationKey : translationKeys) {
		localeMap[translationKey] = _(translationKey);
	}
	return localeMap;
}

std::vector<std::string> WebServer::GetTranslationKeys() {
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
