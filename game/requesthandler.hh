#pragma once
#ifdef USE_WEBSERVER

#include <cpprest/http_listener.h>
#include <cpprest/filestream.h>

#include "screen_playlist.hh"
#include "performous-core/src/web.rs.h"

class RequestHandler
{
  public:
	RequestHandler(Game &game, Songs& songs);
	RequestHandler(Game &game, std::string url, Songs& songs);
	virtual ~RequestHandler() = default;

	pplx::task<void>open() { return m_listener.open(); }
	pplx::task<void>close() { return m_listener.close(); }

  private:
	void Get(web::http::http_request request);
	void Put(web::http::http_request request);
	void Post(web::http::http_request request);
	void Delete(web::http::http_request request);
	void Error(pplx::task<void>& t);

	void HandleFile(web::http::http_request request, std::string filePath = "");
	rust::String songs(std::unique_lock<std::mutex> lock, remote::List list);
	std::map<std::string, std::string> GenerateLocaleDict();
	std::vector<std::string> GetTranslationKeys();
	std::shared_ptr<Song> findSong(remote::Song const& song);

	web::http::experimental::listener::http_listener m_listener;

	Game& m_game;
	Songs& m_songs;
};
#else
class Songs;
class Game;

class RequestHandler
{
  public:
	RequestHandler(Game&, Songs&) {}
};
#endif
