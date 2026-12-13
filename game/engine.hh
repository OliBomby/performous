#pragma once

#include "performous-core/src/vocals.rs.h"
#include <atomic>
#include <memory>
#include <thread>
#include <vector>

class Audio;
class Database;
class VocalTrack;
struct Player;

/// performous engine
class Engine {
	Audio& m_audio;
	rust::Box<vocals::Session> m_session;
	vocals::Updates m_updates;
	std::vector<Player*> m_players;
	std::atomic<bool> m_quit{ false };
	Database& m_database;
	std::unique_ptr<std::thread> m_thread;

  public:
	typedef std::vector<VocalTrack*> VocalTrackPtrs;
	static const double TIMESTEP;  ///< The duration of one engine time step in seconds
	/// Construct an engine thread with vocal tracks and players specified by parameters
	Engine(Audio& audio, VocalTrackPtrs vocals, Database& database);
	~Engine() { kill(); }
	void present();
	/// Terminates processing
	void kill() {
		m_quit = true;
		if (m_thread->joinable()) m_thread->join();
	}
	/** Used internally for std::thread. Do not call this yourself. (std::thread requires this to be public). **/
	void operator()();
};
