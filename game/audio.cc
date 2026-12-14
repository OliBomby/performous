#include "performous-core/src/settings.rs.h"
#include "audio.hh"
#include "rust/cxx.h"

#include "chrono.hh"
#include "configuration.hh"
#include "libda/portaudio.hpp"
#include "log.hh"
#include "game.hh"
#include "analyzer.hh"
#include "assets.hh"
#include "util.hh"

#include <algorithm>
#include <atomic>
#include <unordered_map>
#include <unordered_set>

int PaHostApiNameToHostApiTypeId (const std::string& name) {
	try { return devices::backend(name); }
	catch (rust::Error const& e) { throw std::runtime_error(e.what()); }
}

namespace {
	auto openAudio(rust::Slice<std::uint8_t const> path, unsigned rate) {
		try {
			return playback::audio_reader(path, 4320256, rate);
		} catch (rust::Error const& error) {
			throw std::runtime_error(error.what());
		}
	}

	auto loadMusic(Audio::Files const& files, unsigned rate, bool preview, double fade, double start) {
		auto song = playback::music(rate, preview, config["audio/suppress_center_channel"].b(), fade, start);
		// Open in file order. Keep the platform's hash iteration order for
		// floating-point summation, then transfer each reader to Rust.
		std::unordered_map<std::string, rust::Box<playback::AudioReader>> tracks;
		for (auto const& stem: files.stems)
			if (!stem.file.empty()) tracks.emplace(std::string(stem.name), openAudio({stem.file.data(), stem.file.size()}, rate));
		for (auto& [name, reader]: tracks) song->attach(rust::String(name), std::move(reader));
		return song;
	}
}

struct Output {
	std::vector<Analyzer*> mics;
	std::atomic<bool> monitorsReady{false};
	// Only the iteration order of the native hash table is needed here.
	std::unordered_set<std::string> sampleOrder;
	rust::Box<playback::Output> bus = playback::output();

	void callback(float* begin, float* end, double rate) {
		rust::Slice<float> block{begin, static_cast<std::size_t>(end - begin)};
		if (!bus->begin_block(block)) return;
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

struct Audio::Impl final : ::devices::StreamHost {
	Output output;
	std::deque<Analyzer> analyzers;
	std::deque<Device> devices;

	rust::Vec<::devices::Device> available(std::int32_t backend) override {
		return portaudio::AudioDevices(PaHostApiTypeId(backend)).devices;
	}

	void open_stream(::devices::Request const& request, std::int32_t index) override {
		devices.emplace_back(request.inputs, request.outputs, request.rate, index);
	}

	void connect(::devices::Routing const& routing) override {
		auto& device = devices.back();
		for (auto const& mic: routing.mics) {
			auto& analyzer = analyzers.emplace_back(device.rate, std::string(mic.name));
			device.mics.at(mic.channel) = &analyzer;
		}
		if (routing.playback) device.outptr = &output;
	}

	// Keep an opened device until teardown even if Pa_StartStream fails.
	// Closing such a stream immediately can hang in Pa_CloseStream.
	void start_stream() override { devices.back().start(); }

	Impl() {
		auto selected = Audio::backendConfig().getValue();
		SpdLogger::info(LogSystem::AUDIO, portaudio::backendReport());
		auto const& rules = config["audio/devices"].listControl().text;
		::devices::start_streams(*this, selected, {rules.data(), rules.size()}, AUDIO_MAX_ANALYZERS);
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
	populateBackends(portaudio::backendNames());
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
	auto reader = openAudio(assets::bytes(filename.u8string()), static_cast<unsigned>(getSR()));
	if (!output.sampleOrder.insert(streamId).second) return;
	rust::Vec<rust::String> order;
	order.reserve(output.sampleOrder.size());
	for (auto const& name: output.sampleOrder) order.push_back(rust::String(name));
	output.bus->load_sample(rust::String(streamId), std::move(reader), std::move(order));
}

void Audio::playSample(std::string const& streamId) {
	self->output.bus->trigger(rust::String(streamId));
}

void Audio::unloadSample(std::string const& streamId) {
	self->output.bus->remove_sample(streamId);
	self->output.sampleOrder.erase(streamId);
}

void Audio::playMusic(Game&, Audio::Files const& filenames, bool preview, double fadeTime, double startPos, playback::Preview const* beats) {
	Output& o = self->output;
	auto m = loadMusic(filenames, static_cast<unsigned>(getSR()), preview, fadeTime, startPos);
	// Format debug message
	std::string logmsg{"audio/debug: playMusic("};
	for (auto const& stem: filenames.stems) {
		auto path = assets::path({stem.file.data(), stem.file.size()});
		fmt::format_to(std::back_inserter(logmsg), "{}={}{}", std::string(stem.name), path.filename().string(), filenames.stems.size() > 1 ? ", " : "");
	}
	fmt::format_to(std::back_inserter(logmsg), ") -> {}", fmt::ptr(&*m));
	SpdLogger::debug(LogSystem::AUDIO, logmsg);
	if (beats) m->analyze_preview(*beats, static_cast<unsigned>(getSR()));
	o.bus->play_music(std::move(m));
}

void Audio::playMusic(Game& game, fs::path const& filename, bool preview, double fadeTime, double startPos) {
	Audio::Files m;
	m.set_track("MAIN", assets::bytes(filename.u8string()));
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

void Audio::toggleSynth(Notes const& notes) {
	self->output.bus->toggle_voice({notes.data(), notes.size()}, getSR());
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
