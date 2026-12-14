#pragma once

#include "performous-core/src/vocals.rs.h"
#include "performous-core/src/playback.rs.h"
#include <vector>

class Audio;
class Database;
class VocalTrack;
struct Player;

/// performous engine
class Engine {
	rust::Box<vocals::Session> m_session;
	vocals::Updates m_updates;
	std::vector<Player*> m_players;
	rust::Box<microphone::Worker> m_worker;

  public:
	typedef std::vector<VocalTrack*> VocalTrackPtrs;
	/// Construct an engine thread with vocal tracks and players specified by parameters
	Engine(Audio& audio, VocalTrackPtrs vocals, Database& database);
	~Engine() { kill(); }
	void present();
	/// Terminates processing
	void kill();
};
