#pragma once

#ifdef USE_WEBSERVER
#include "requesthandler.hh"
#include <future>
#include <thread>

class Game;

class WebServer
{
public:
	WebServer(Game &game, Songs& songs);
	~WebServer();
	static bool enabled() { return true; }

private:
	void StartServer(int tried, bool fallbackPortInUse);
	void notify(std::string message);
	std::string getIPaddr();
	std::promise<void> m_stop;
	std::future<void> m_stopping = m_stop.get_future();
	std::thread m_serverThread;
	std::unique_ptr<RequestHandler> m_server;
	Game& m_game;
	Songs& m_songs;
};

#else
class Songs;
class Game;

class WebServer
{
public:
	WebServer(Game&, Songs&) {}
	static bool enabled() { return false; }
};
#endif
