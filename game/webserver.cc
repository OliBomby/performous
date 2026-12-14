#include "webserver.hh"

#ifdef USE_WEBSERVER
#include "game.hh"
#include "log.hh"
#include "songs.hh"

WebServer::WebServer(Game& game, Songs& songs): m_game(game), m_songs(songs) {
	auto access = config["game/webserver_access"].ui();
	if (!access) {
		SpdLogger::notice(LogSystem::WEBSERVER, "Not starting webserver.");
		return;
	}
	try {
		m_listener.emplace(remote::listener(access == 1, config["game/webserver_port"].ui(),
			config["game/webserver_fallback_port"].ui()));
		m_dispatch = std::thread([this] { dispatch(); });
	} catch (std::exception const& e) {
		m_listener.reset();
		SpdLogger::error(LogSystem::WEBSERVER, "Error starting webserver. Exception={}.", e.what());
	}
}

WebServer::~WebServer() {
	if (m_listener) (*m_listener)->stop();
	if (m_dispatch.joinable()) m_dispatch.join();
}

void WebServer::dispatch() {
	using Kind = remote::Kind;
	for (;;) {
		auto event = (*m_listener)->receive();
		try {
			switch (event.kind) {
				case Kind::Closed: return;
				case Kind::Starting:
					SpdLogger::notice(LogSystem::WEBSERVER, "{}", std::string(event.path));
					break;
				case Kind::Error:
					SpdLogger::error(LogSystem::WEBSERVER, "{}", std::string(event.path));
					[[fallthrough]];
				case Kind::Ready: {
					auto lock = m_songs.lockBrowser();
					m_game.notificationFromWebserver(std::string(event.path));
					break;
				}
				case Kind::Get: get(event); break;
				case Kind::Post: post(event); break;
			}
		} catch (std::exception const& e) {
			SpdLogger::error(LogSystem::WEBSERVER, "Request failed: {}", e.what());
			event.reply->text(500, "INTERNAL ERROR: Unknown Exception");
		}
	}
}
#endif
