#pragma once

#include "configuration.hh"
#include "fs.hh"
#include "performous-core/src/playback.rs.h"
#include "notes.hh"
#include "libda/portaudio.hpp"
#include "aubio/aubio.h"
#include <cstddef>
#include <cstdint>
#include <deque>
#include <map>
#include <memory>
#include <mutex>
#include <string>
#include <unordered_map>
#include <vector>

const unsigned AUDIO_MAX_ANALYZERS = 11;

int PaHostApiNameToHostApiTypeId (const std::string& name);

struct Output;

class Analyzer;

struct Device {
	// Init
	const int in, out;
	const double rate;
	const PaDeviceIndex dev;
	portaudio::Stream stream;
	std::vector<Analyzer*> mics;
	Output* outptr;

	Device(int in, int out, double rate, PaDeviceIndex dev);
	/// Start
	void start();
	/// Stop
	void stop();
	/// Callback
	int operator()(float const* input, float* output, std::ptrdiff_t frames);
	/// Returns true if this device is opened for output
	bool isOutput() const { return outptr != nullptr; }

};

extern int getBackend();
class ConfigItem;

/// The detector belongs to one preview stream. Only the audio callback
/// uses aubio, and only the UI drains the resulting Rust timeline.
class PreviewBeats {
public:
	PreviewBeats(double start, bool hasBeats);
	void analyze(rust::Vec<float> samples);
	rust::Vec<double> take() const { return m_timeline->take_beats(); }
private:
	std::unique_ptr<aubio_tempo_t, decltype(&del_aubio_tempo)> m_tempo;
	rust::Box<playback::Preview> m_timeline;
};

/** @short High level audio playback API **/
class Audio {
	friend int getBackend();
	struct Impl;
	std::unique_ptr<Impl> self;
	friend class ScreenSongs;
  public:
	typedef std::map<std::string, fs::path> Files;
	static ConfigItem& backendConfig();
	Audio();
	~Audio();
	void restart();
	void close();
	std::deque<Analyzer>& analyzers();
	std::deque<Device>& devices();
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
	void playMusic(Game&, Files const& filenames, bool preview = false, double fadeTime = 0.5, double startPos = 0.0, std::shared_ptr<PreviewBeats> beats = {});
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
	/** Toggle synth playback **/
	void toggleSynth(Notes const&);
	/** Toggle center channel suppressor **/
	void toggleCenterChannelSuppressor();
	/** Adjust volume level of a single track (used for muting incorrectly played instruments). Range 0.0 to 1.0. **/
	void streamFade(std::string track, double volume);
	/** Do a pitch shift - used for guitar whammy bar */
	void streamBend(std::string track, double pitchFactor);
	/** Get sample rate */
	static float getSR() { return 48000.0f; }
};
