#pragma once

class Game;
class Songs;

#ifdef USE_WEBSERVER
#include "performous-core/src/http.rs.h"
#include "performous-core/src/web.rs.h"
#include <optional>
#include <thread>

class WebServer final: private remote::Host {
public:
	WebServer(Game& game, Songs& songs);
	~WebServer() override;
	static bool enabled() { return true; }

private:
	void notify(rust::Str message) const override;
	rust::Vec<std::uint8_t> asset(rust::Str path) const override;
	rust::Vec<remote::Translation> language() const override;
	rust::Vec<remote::Song> browse(rust::Str query, bool refresh, browser::WebOrder const& order) const override;
	rust::Vec<remote::Song> playlist() const override;
	std::size_t queue_size() const override;
	remote::Added add(remote::Song const& song) const override;
	bool remove_song(std::uint32_t index) const override;
	void move_song(std::uint32_t index, std::uint32_t position) const override;
	void edited() const override;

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
