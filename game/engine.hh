#pragma once

#include "notes.hh"
#include "performous-core/src/playback.rs.h"

class Audio;
class Database;

/// performous engine
class Engine {
	rust::Box<vocals::Session> m_session;
	charts::VocalParts& m_vocals;
	vocals::Singers& m_players;
	rust::Box<microphone::Worker> m_worker;

  public:
	/// Construct an engine thread with vocal tracks and players specified by parameters
	Engine(Audio& audio, charts::VocalParts& vocals, rust::Slice<std::uint16_t const> selected, Database& database);
	~Engine() { kill(); }
	void present();
	/// Terminates processing
	void kill();
};
