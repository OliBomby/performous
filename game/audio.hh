#pragma once

#include "configuration.hh"
#include "fs.hh"
#include "performous-core/src/playback.rs.h"
#include "notes.hh"
#include "libda/portaudio.hpp"
#include "performous-core/src/library.rs.h"
#include <cstddef>
#include <cstdint>
#include <optional>
#include <string>

const unsigned AUDIO_MAX_ANALYZERS = 11;

int PaHostApiNameToHostApiTypeId (const std::string& name);

namespace browser { struct Screen; }
extern int getBackend();
class ConfigItem;

/** @short High level audio playback API **/
class Audio {
	friend int getBackend();
	std::optional<rust::Box<devices::Session>> m_session;
	friend class ScreenSongs;
  public:
	using Files = library::Music;
	static ConfigItem& backendConfig();
	Audio();
	~Audio();
	void restart();
	void close();
	microphone::Inputs const& inputs() const;
	bool isOpen() const;
	bool hasPlayback() const;
	/** Play a song beginning at startPos (defaults to 0)
	 * @param filename the track filename
	 * @param preview if the song preview is to play
	 * @param fadeTime time to fade
	 * @param startPos starting position
	 */
	void playMusic(Game&, fs::path const& filename, bool preview = false, double fadeTime = 0.5, double startPos = 0.0);
	/** Plays a list of songs **/
	void playMusic(Game&, Files const& filenames, bool preview = false, double fadeTime = 0.5, double startPos = 0.0);
	void playPreview(browser::Screen& picker, library::Chart& chart);
	/** Loads/plays/unloads a sample **/
	void loadSample(std::string const& streamId, fs::path const& filename);
	void playSample(std::string const& streamId);
	void unloadSample(std::string const& streamId);
	/** Stops music **/
	void stopMusic(Game&);
	/** Fades music out **/
	void fadeout(Game&, double time = 1.0);
	/** Fades out the currently playing music in place, keeping its position readable until it ends **/
	void fadeoutCurrent(double time = 1.0);
	/** Get the length of the currently playing song, in seconds. **/
	double getLength() const;
	/**
	 * This methods seek forward in the stream (backwards if
	 * argument is negative), and continues playing.
	 * @param seek_dist number of seconds to seek from current position
	 */
	void seek(double seek_dist);
	/** Seek to specific time **/
	void seekPos(double pos);
	/** Is the music playing (loaded and not at EOF yet, pause doesn't matter) **/
	bool isPlaying() const;
	/** Get the current position. If not known or nothing is playing, NaN is returned. **/
	playback::Output const& output() const;
	double getPosition() const;
	void togglePause() { pause(!isPaused()); }
	void pause(bool state = true);
	bool isPaused() const;
	/** Get sample rate */
	static float getSR() { return 48000.0f; }
};
