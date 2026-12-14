#include "audio.hh"
#include "rust/cxx.h"

#include "chrono.hh"
#include "configuration.hh"
#include "libda/portaudio.hpp"
#include "log.hh"
#include "game.hh"
#include "analyzer.hh"
#include "util.hh"

#include "aubio/aubio.h"

#include <cmath>
#include <future>
#include <iostream>
#include <map>
#include <unordered_map>

int PaHostApiNameToHostApiTypeId (const std::string& name) {
	try { return devices::backend(name); }
	catch (rust::Error const& e) { throw std::runtime_error(e.what()); }
}

// Only the callback mutates the mixer. The UI and scoring threads can
// read or seek the transport without borrowing the callback's scratch buffers.
struct Music {
	std::unordered_map<std::string, std::unique_ptr<AudioBuffer>> tracks;
	std::shared_ptr<PreviewBeats> beats;
	rust::Box<playback::Transport> time;
	rust::Box<playback::Mixer> mixer;

	Music(Audio::Files const& files, unsigned rate, bool preview, double fadeTime, std::shared_ptr<PreviewBeats> timeline):
	  beats(std::move(timeline)),
	  time(playback::transport(rate, preview, config["audio/suppress_center_channel"].b())),
	  mixer(playback::mixer(rate, fadeTime)) {
		for (auto const& [name, path]: files) {
			if (!path.empty()) tracks.emplace(name, std::make_unique<AudioBuffer>(path, rate));
		}
		for (auto const& [name, track]: tracks) mixer->attach(*time, rust::String(name), track->stream());
	}

	bool prepare();
	bool operator()(float* begin, float* end) {
		auto volume = config[time->preview() ? "audio/preview_volume" : "audio/music_volume"].ui();
		return mixer->render(*time, {begin, static_cast<std::size_t>(end - begin)}, volume);
	}
};

namespace {
	constexpr uint_t previewHop = 768;
	constexpr uint_t previewWindow = 1536;
}

PreviewBeats::PreviewBeats(double start, bool hasBeats)
: m_tempo(new_aubio_tempo("default", previewWindow, previewHop, static_cast<uint_t>(Audio::getSR())), &del_aubio_tempo),
  m_timeline(playback::preview_beats(start, hasBeats)) {}

void PreviewBeats::analyze(AudioBuffer& buffer) {
	if (!m_tempo) return;
	auto samples = buffer.makePreviewBuffer();
	smpl_t value = 0.0f;
	fvec_t result{1, &value};
	std::vector<double> detected;
	double firstPeriod = 0.0;
	for (std::size_t offset = 0; offset + previewHop <= samples->length; offset += previewHop) {
		fvec_t input{previewHop, samples->data + offset};
		aubio_tempo_do(m_tempo.get(), &input, &result);
		if (value == 0) continue;
		if (detected.empty()) firstPeriod = aubio_tempo_get_period_s(m_tempo.get());
		detected.push_back(aubio_tempo_get_last_s(m_tempo.get()));
	}
	m_timeline->publish({detected.data(), detected.size()}, firstPeriod);
}

bool Music::prepare() {
	for (auto const& [name, track]: tracks) {
		auto status = time->prepare_track(track->stream(), name);
		if (status == playback::Preparation::Waiting) return false;
		if (status == playback::Preparation::Analyze && beats) {
			try {
				beats->analyze(*track);
			} catch (std::exception const& e) {
				SpdLogger::warn(LogSystem::AUDIO, "Preview analysis failed: {}", e.what());
			}
		}
	}
	return true;
}

struct Sample {
	AudioBuffer source;
	rust::Box<playback::Effect> effect = playback::effect();
	Sample(fs::path const& filename, unsigned sr): source(filename, sr) {}
};

struct Synth {
	std::vector<playback::Guide> notes;
	double rate;
	Synth(Notes const& track, unsigned sr): rate(sr) {
		notes.reserve(track.size());
		for (auto const& n: track) notes.push_back({n.begin, n.end, n.note, n.type == Note::Type::SLEEP});
	}
};

struct Command {
	enum class Type { TRACK_FADE, TRACK_PITCHBEND, SAMPLE_RESET, MUSIC_FADEOUT } type;
	std::string track;
	double factor;
};

/// Audio output callback wrapper. The playback Device calls this when it needs samples.
struct Output {
	std::mutex mutex;
	std::mutex samples_mutex;
	std::mutex synth_mutex;
	std::unique_ptr<Synth> synth;
	double phase = 0.0;
	std::unique_ptr<Music> preloading;
	std::vector<std::unique_ptr<Music>> playing, disposing;
	std::vector<Analyzer*> mics;  // Used for audio pass-through
	// An output stream can start before the last capture device has opened.
	std::atomic<bool> monitorsReady{false};
	std::unordered_map<std::string, std::unique_ptr<Sample>> samples;
	std::vector<Command> commands;
	std::atomic<bool> paused{ false };
	Output(): paused(false) {}

	void callbackUpdate() {
		std::unique_lock<std::mutex> l(mutex, std::try_to_lock);
		if (!l.owns_lock()) return;  // No update now, try again later (cannot stop and wait for mutex to be released)
		// Move from preloading to playing, if ready
		if (preloading && preloading->prepare()) {
			SpdLogger::debug(LogSystem::AUDIO, "preload done -> playing: {}", fmt::ptr(preloading.get()));
			if (!playing.empty()) playing[0]->mixer->crossfade(*preloading->mixer);  // Fade out the old music
			playing.insert(playing.begin(), std::move(preloading));
		}
		// A sample can be unloaded on the main thread. Defer the batch if a
		// reset would race that operation, without blocking the audio callback.
		std::unique_lock<std::mutex> sampleLock(samples_mutex, std::defer_lock);
		for (auto const& cmd: commands) {
			if (cmd.type == Command::Type::SAMPLE_RESET) {
				if (!sampleLock.try_lock()) return;
				break;
			}
		}
		for (auto const& cmd: commands) {
			switch (cmd.type) {
			case Command::Type::TRACK_FADE:
				if (!playing.empty()) playing[0]->mixer->track_level(cmd.track, cmd.factor);
				break;
			case Command::Type::TRACK_PITCHBEND:
				if (!playing.empty()) playing[0]->mixer->pitch_bend(cmd.track, cmd.factor);
				break;
			case Command::Type::MUSIC_FADEOUT:
				if (!playing.empty()) playing[0]->mixer->fade_out(cmd.factor);
				break;
			case Command::Type::SAMPLE_RESET:
				auto it = samples.find(cmd.track);
				if (it != samples.end())
					it->second->effect->trigger();
				break;
			}
		}
		commands.clear();
	}

	void callback(float* begin, float* end, double rate) {
		callbackUpdate();
		std::fill(begin, end, 0.0f);
		if (paused) return;
		// Mix in from the streams currently playing
		auto arrayEnd = playing.end();
		for (auto i = playing.begin(); i != arrayEnd;) {
			bool keep = (*i->get())(begin, end);  // Do the actual mixing
			std::unique_lock<std::mutex> l(mutex, std::defer_lock);
			if (!keep && l.try_lock()) {
				// Dispose streams no longer needed by moving them to another container (that will be cleared by another thread).
				disposing.push_back(std::move(*i));
				i = playing.erase(i);
				arrayEnd = playing.end();
			}
			else { ++i; }
		}
		// Mix in microphones (if pass-through is enabled)
		if (monitorsReady.load(std::memory_order_acquire) && config["audio/pass-through"].b()) {
			// Decrease music volume
			float amp = 1.0f / config["audio/pass-through_ratio"].f();
			if (amp != 1.0f) 
				for (auto& s : make_iterator_range(begin, end)) 
					s *= amp;
			// Do the mixing
			for (auto& m: mics) if (m) m->output(begin, end, rate);
		}
		// Mix in the samples currently playing
		{
			// samples should not be created/destroyed on the fly
			std::unique_lock<std::mutex> l(samples_mutex, std::defer_lock);
			if(l.try_lock()) {
				auto volume = config["audio/fail_volume"].ui();
				for (auto const& item: samples) {
					auto& sample = *item.second;
					sample.effect->render_effect(sample.source.stream(), {begin, static_cast<std::size_t>(end - begin)}, volume);
				}
			}
		}
		// Mix synth if available (should be done at the end)
		{
			std::unique_lock<std::mutex> l(synth_mutex, std::defer_lock);
			if(l.try_lock() && synth.get() && !playing.empty()) {
				playback::synth({begin, static_cast<size_t>(end - begin)}, {synth->notes.data(), synth->notes.size()},
					playing[0]->time->position(), phase, synth->rate);
			}
		}
	}
};


Device::Device(int in, int out, double rate, PaDeviceIndex dev):
  in(in), out(out), rate(rate), dev(dev),
  stream(*this,
  portaudio::Params().channelCount(in).device(dev).suggestedLatency(config["audio/latency"].f()),
  portaudio::Params().channelCount(out).device(dev).suggestedLatency(config["audio/latency"].f()), rate),
  mics(static_cast<size_t>(in), nullptr),
  outptr()
{}

void Device::start() {
	PaError err = Pa_StartStream(stream);
	if (err != paNoError) throw std::runtime_error(std::string("Pa_StartStream: ") + Pa_GetErrorText(err));
}

void Device::stop() {
	PORTAUDIO_CHECKED(Pa_AbortStream, (stream));
}

int Device::operator()(float const* inbuf, float* outbuf, std::ptrdiff_t frames) try {
	for (std::size_t i = 0; i < mics.size(); ++i) {
		if (!inbuf || !mics[i]) continue;  // No analyzer? -> Channel not used
		da::sample_const_iterator it = da::sample_const_iterator(inbuf + i, in);
		mics[i]->input(it, it + frames);
	}
	if (outptr && outbuf) outptr->callback(outbuf, outbuf + 2 * frames, rate);
	return paContinue;
} catch (std::exception& e) {

	SpdLogger::error(LogSystem::AUDIO, "Exception={}, in audio callback.", e.what());
	return paAbort;
}

struct Audio::Impl {
	Output output;
	std::deque<Analyzer> analyzers;
	std::deque<Device> devices;
	bool playback = false;
	std::string selectedBackend = Audio::backendConfig().getValue();
	Impl() {
		SpdLogger::info(LogSystem::AUDIO, portaudio::AudioBackends().dump()); // Dump PortAudio backends and devices to log.
		auto routes = ::devices::streams();
		for (auto const& line: config["audio/devices"].sl()) {
			try {
				auto params = ::devices::parse(line);
				portaudio::AudioDevices ad{PaHostApiTypeId(PaHostApiNameToHostApiTypeId(selectedBackend))};
				if (!params.name.empty()) {
					SpdLogger::debug(LogSystem::AUDIO, "Will try to find device matching dev: {}", std::string(params.name));
				} else {
					SpdLogger::info(LogSystem::AUDIO, "Device string empty; will look for a device with at least {} {} channels.",
						params.inputs ? params.inputs : params.outputs, params.inputs ? "input" : "output");
				}
				auto index = params.select({ad.devices.data(), ad.devices.size()});
				if (index == ad.devices.size()) throw portaudio::DeviceNotFoundError{"No such device."};
				auto const& info = ad.devices[index];
				SpdLogger::info(LogSystem::AUDIO, "Found: {}, in: {}, out: {}.", std::string(info.name), info.inputs, info.outputs);
				if (info.outputs < params.outputs) throw std::runtime_error("Device doesn't have enough output channels");

				auto& d = devices.emplace_back(params.inputs, params.outputs, params.rate, info.index);
				auto routing = routes->route(params, AUDIO_MAX_ANALYZERS);
				for (auto const& mic: routing.mics) {
					auto& analyzer = analyzers.emplace_back(d.rate, std::string(mic.name));
					d.mics.at(mic.channel) = &analyzer;
				}
				if (routing.playback) { d.outptr = &output; playback = true; }
				auto assigned_mics = routing.mics.size();
				auto msg = fmt::format("Using audio device: {}; channels assigned:", std::string(info.description()));
				if (assigned_mics > 0) fmt::format_to(std::back_inserter(msg), " input={}", assigned_mics);
				if (assigned_mics > 0 && params.outputs > 0) msg.append(",");
				if (params.outputs > 0) fmt::format_to(std::back_inserter(msg), " output={}", params.outputs);
				SpdLogger::info(LogSystem::AUDIO, msg);
	
				// Start capture/playback on this device (likely to throw due to audio system errors)
				// NOTE: When it throws we want to keep the device in devices to avoid calling ~Device
				// which often would hit the Pa_CloseStream hang bug and terminate the application.
				d.start();
			}
			catch (portaudio::DeviceNotFoundError const& e) {
				SpdLogger::warn(LogSystem::AUDIO, "Audio device={}, exception={}", line, e.what());
			}
			catch(std::exception const& e) {
				SpdLogger::error(LogSystem::AUDIO, "Audio device={}, exception={}", line, e.what());
			}
		}
		// Assign mic buffers to the output for pass-through
		for (size_t i = 0; i < analyzers.size(); ++i)
			output.mics.push_back(&analyzers[i]);
		output.monitorsReady.store(!output.mics.empty(), std::memory_order_release);
	}
	~Impl() {
		// stop all audio streams befor destoying the object.
		// else portaudio will keep sending data to those destroyed
		// objects.
		for (auto& device: devices) {
			try {
				device.stop();
			}
			catch (const std::exception &e) {
				SpdLogger::error(LogSystem::AUDIO, "Error stopping audio device={}, exception={}", device.dev, e.what());
			}
		}
	}
};

Audio::Audio() {
	populateBackends(portaudio::AudioBackends().getBackends());
	self = std::make_unique<Impl>();
}

Audio::~Audio() {
	close();
}

ConfigItem& Audio::backendConfig() {
	static ConfigItem& backend = config["audio/backend"];
	return backend;
}

void Audio::restart() {
	close();
	self = std::make_unique<Impl>();
}

void Audio::close() {
	self.reset();
}

bool Audio::isOpen() const {
	return !self->devices.empty();
}

bool Audio::hasPlayback() const {
	for (size_t i = 0; i < self->devices.size(); ++i)
		if (self->devices[i].isOutput()) return true;
	return false;
}

void Audio::loadSample(std::string const& streamId, fs::path const& filename) {
	std::lock_guard<std::mutex> l(self->output.samples_mutex);
	self->output.samples.emplace(streamId, std::unique_ptr<Sample>(new Sample(filename, static_cast<unsigned>(getSR()))));
}

void Audio::playSample(std::string const& streamId) {
	Output& o = self->output;
	std::lock_guard<std::mutex> l(o.mutex);
	Command cmd = { Command::Type::SAMPLE_RESET, streamId, 0.0 };
	o.commands.push_back(cmd);
}

void Audio::unloadSample(std::string const& streamId) {
	std::lock_guard<std::mutex> l(self->output.samples_mutex);
	self->output.samples.erase(streamId);
}

void Audio::playMusic(Game&, Audio::Files const& filenames, bool preview, double fadeTime, double startPos, std::shared_ptr<PreviewBeats> beats) {
	Output& o = self->output;
	auto m = std::make_unique<Music>(filenames, getSR(), preview, fadeTime, std::move(beats));
	m->time->seek(startPos);
	// Format debug message
	std::string logmsg{"audio/debug: playMusic("};
	for (auto& kv: filenames) fmt::format_to(std::back_inserter(logmsg), fmt::runtime("{}={}{}"), kv.first, kv.second.filename().string(), filenames.size() > 1 ? ", " : "");
	fmt::format_to(std::back_inserter(logmsg), ") -> {}", fmt::ptr(m.get()));
	SpdLogger::debug(LogSystem::AUDIO, logmsg);
	// Send to audio playback thread
	std::lock_guard<std::mutex> l(o.mutex);
	if (o.preloading) SpdLogger::debug(LogSystem::AUDIO, "earlier music still preloading, disposing {}", fmt::ptr(o.preloading.get()));
	o.preloading = std::move(m);
	o.disposing.clear();  // Delete disposed streams
	o.commands.clear();  // Remove old unprocessed commands (they should not apply to the new music)
}

void Audio::playMusic(Game& game, fs::path const& filename, bool preview, double fadeTime, double startPos) {
	Audio::Files m;
	m["MAIN"] = filename;
	playMusic(game, m, preview, fadeTime, startPos);
}

void Audio::stopMusic(Game& game) {
	playMusic(game, Audio::Files(), false, 0.0);
	{
		Output& o = self->output;
		// stop synth when music is stopped
		std::lock_guard<std::mutex> l(o.synth_mutex);
		o.synth.reset();
	}
}

void Audio::fadeout(Game& game, double fadeTime) {
	playMusic(game, Audio::Files(), false, fadeTime);
	{
		Output& o = self->output;
		// stop synth when music is stopped
		std::lock_guard<std::mutex> l(o.synth_mutex);
		o.synth.reset();
	}
}

void Audio::fadeoutCurrent(double fadeTime) {
	Output& o = self->output;
	std::lock_guard<std::mutex> l(o.mutex);
	Command cmd = { Command::Type::MUSIC_FADEOUT, "", 1.0 / getSR() / fadeTime };
	o.commands.push_back(cmd);
}

double Audio::getPosition() const {
	Output& o = self->output;
	std::lock_guard<std::mutex> l(o.mutex);
	return (o.playing.empty() || o.preloading.get()) ? getNaN() : o.playing[0]->time->position();
}

double Audio::getLength() const {
	Output& o = self->output;
	std::lock_guard<std::mutex> l(o.mutex);
	return (o.playing.empty() || o.preloading.get()) ? getNaN() : o.playing[0]->time->duration();
}

bool Audio::isPlaying() const {
	Output& o = self->output;
	std::lock_guard<std::mutex> l(o.mutex);
	return o.preloading || !o.playing.empty();
}

void Audio::seek(double offset) {
	Output& o = self->output;
	std::lock_guard<std::mutex> l(o.mutex);
	for (auto& trk: o.playing) trk->time->skip(offset);
	pause(false);
}

void Audio::seekPos(double pos) {
	Output& o = self->output;
	std::lock_guard<std::mutex> l(o.mutex);
	for (auto& trk: o.playing) trk->time->seek(pos);
	pause(false);
}

void Audio::pause(bool state) { self->output.paused = state; }
bool Audio::isPaused() const { return self->output.paused; }

void Audio::streamFade(std::string track, double fadeLevel) {
	Output& o = self->output;
	std::lock_guard<std::mutex> l(o.mutex);
	Command cmd = { Command::Type::TRACK_FADE, track, fadeLevel };
	o.commands.push_back(cmd);
}

void Audio::streamBend(std::string track, double pitchFactor) {
	Output& o = self->output;
	std::lock_guard<std::mutex> l(o.mutex);
	Command cmd = { Command::Type::TRACK_PITCHBEND, track, pitchFactor };
	o.commands.push_back(cmd);
}

void Audio::toggleSynth(Notes const& notes) {
	Output& o = self->output;
	std::lock_guard<std::mutex> l(o.synth_mutex);
	if (o.synth.get()) o.synth.reset();
	else o.synth = std::make_unique<Synth>(notes, getSR());
}

void Audio::toggleCenterChannelSuppressor() {
	Output& o = self->output;
	std::lock_guard<std::mutex> l(o.mutex);
	for (auto& song: o.playing) song->time->toggle_center();
}

std::deque<Analyzer>& Audio::analyzers() {
	return self->analyzers;
}

std::deque<Device>& Audio::devices() {
	return self->devices;
}
