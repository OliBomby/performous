#pragma once

class Game;
class Songs;

#ifdef USE_WEBSERVER
#include "performous-core/src/http.rs.h"
#include "performous-core/src/web.rs.h"
#include <map>
#include <memory>
#include <mutex>
#include <optional>
#include <thread>
#include <vector>

class Song;

class WebServer {
public:
	WebServer(Game& game, Songs& songs);
	~WebServer();
	static bool enabled() { return true; }

private:
	void dispatch();
	void get(remote::Event& event);
	void post(remote::Event& event);
	void file(remote::Event& event, std::string const& path);
	rust::String songs(std::unique_lock<std::mutex> lock, remote::List list);
	std::shared_ptr<Song> findSong(remote::Song const& song);
	std::map<std::string, std::string> GenerateLocaleDict();
	std::vector<std::string> GetTranslationKeys();

	Game& m_game;
	Songs& m_songs;
	std::optional<rust::Box<remote::Listener>> m_listener;
	std::thread m_dispatch;
};
#else
class WebServer {
public:
	WebServer(Game&, Songs&) {}
	static bool enabled() { return false; }
};
#endif
