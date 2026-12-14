#include "performous-core/src/settings.rs.h"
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

#include <algorithm>
#include <atomic>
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

	bool prepare(playback::Ticket const& ticket);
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

bool Music::prepare(playback::Ticket const& ticket) {
	for (auto const& [name, track]: tracks) {
		auto status = ticket.prepare(track->stream(), name);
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

/// Native decoders must be stopped and joined outside the device callback.
struct Output {
	struct Decoders {
		std::unique_ptr<Music> music;
		rust::Box<playback::Ticket> ticket;
	};
	std::mutex mutex;
	std::vector<Decoders> decoders;
	bool preloading = false;
	bool ready = false;
	std::vector<Analyzer*> mics;
	std::atomic<bool> monitorsReady{false};
	std::unordered_map<std::string, std::unique_ptr<AudioBuffer>> samples;
	rust::Box<playback::Output> bus = playback::output();

	void enqueue(std::unique_ptr<Music> song) {
		std::lock_guard<std::mutex> lock(mutex);
		if (preloading) SpdLogger::debug(LogSystem::AUDIO, "earlier music still preloading, disposing {}", fmt::ptr(decoders.back().music.get()));
		decoders.reserve(decoders.size() + 1);
		auto ticket = bus->enqueue(std::move(song->time), std::move(song->mixer));
		decoders.erase(std::remove_if(decoders.begin(), decoders.end(),
			[](auto const& d) { return d.ticket->expired(); }), decoders.end());
		decoders.push_back({std::move(song), std::move(ticket)});
		preloading = true;
		ready = false;
	}

	void callbackUpdate() {
		std::unique_lock<std::mutex> lock(mutex, std::try_to_lock);
		if (!lock.owns_lock()) return;
		if (preloading && !ready) ready = decoders.back().music->prepare(*decoders.back().ticket);
		if (bus->update(ready)) {
			SpdLogger::debug(LogSystem::AUDIO, "preload done -> playing: {}", fmt::ptr(decoders.back().music.get()));
			preloading = ready = false;
		}
	}

	void callback(float* begin, float* end, double rate) {
		callbackUpdate();
		rust::Slice<float> block{begin, static_cast<std::size_t>(end - begin)};
		if (!bus->music(block)) return;
		if (monitorsReady.load(std::memory_order_acquire) && settings::attenuate(block)) {
			for (auto* mic: mics) if (mic) mic->output(begin, end, rate);
		}
		bus->finish_block(block);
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
	if (frames <= 0) return paContinue;
	for (std::size_t i = 0; i < mics.size(); ++i) {
		if (!inbuf || !mics[i]) continue;  // No analyzer? -> Channel not used
		mics[i]->input({inbuf, static_cast<std::size_t>(frames) * mics.size()}, mics.size(), i);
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
	auto& output = self->output;
	auto [it, added] = output.samples.emplace(streamId, std::make_unique<AudioBuffer>(filename, static_cast<unsigned>(getSR())));
	if (!added) return;
	rust::Vec<rust::String> order;
	order.reserve(output.samples.size());
	for (auto const& sample: output.samples) order.push_back(rust::String(sample.first));
	output.bus->add_sample(rust::String(streamId), it->second->stream(), std::move(order));
}

void Audio::playSample(std::string const& streamId) {
	self->output.bus->trigger(rust::String(streamId));
}

void Audio::unloadSample(std::string const& streamId) {
	self->output.bus->remove_sample(streamId);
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
	o.enqueue(std::move(m));
}

void Audio::playMusic(Game& game, fs::path const& filename, bool preview, double fadeTime, double startPos) {
	Audio::Files m;
	m["MAIN"] = filename;
	playMusic(game, m, preview, fadeTime, startPos);
}

void Audio::stopMusic(Game& game) {
	fadeout(game, 0.0);
}

void Audio::fadeout(Game& game, double fadeTime) {
	playMusic(game, Audio::Files(), false, fadeTime);
	self->output.bus->stop_synth();
}

void Audio::fadeoutCurrent(double fadeTime) {
	self->output.bus->fade_out(getSR(), fadeTime);
}

playback::Output const& Audio::output() const { return *self->output.bus; }
double Audio::getPosition() const { return output().position(); }
double Audio::getLength() const { return self->output.bus->duration(); }
bool Audio::isPlaying() const { return self->output.bus->playing(); }
void Audio::seek(double offset) { self->output.bus->seek_all(offset, true); }
void Audio::seekPos(double pos) { self->output.bus->seek_all(pos, false); }
void Audio::pause(bool state) { self->output.bus->pause(state); }
bool Audio::isPaused() const { return self->output.bus->paused(); }

void Audio::streamFade(std::string track, double fadeLevel) {
	self->output.bus->track_level(rust::String(track), fadeLevel);
}

void Audio::streamBend(std::string track, double pitchFactor) {
	self->output.bus->pitch_bend(rust::String(track), pitchFactor);
}

void Audio::toggleSynth(Notes const& notes) {
	rust::Vec<playback::Guide> guide;
	guide.reserve(notes.size());
	for (auto const& n: notes) guide.push_back({n.begin, n.end, n.note, n.type == Note::Type::SLEEP});
	self->output.bus->toggle_synth(std::move(guide), getSR());
}

void Audio::toggleCenterChannelSuppressor() {
	self->output.bus->toggle_center();
}

std::deque<Analyzer>& Audio::analyzers() {
	return self->analyzers;
}

std::deque<Device>& Audio::devices() {
	return self->devices;
}
