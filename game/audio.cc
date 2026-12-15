#include "performous-core/src/settings.rs.h"
#include "audio.hh"
#include "rust/cxx.h"

#include "chrono.hh"
#include "configuration.hh"
#include "libda/portaudio.hpp"
#include "log.hh"
#include "game.hh"
#include "assets.hh"
#include "performous-core/src/browser.rs.h"
#include "util.hh"

#include <algorithm>
#include <deque>
#include <unordered_map>
#include <unordered_set>

int PaHostApiNameToHostApiTypeId (const std::string& name) {
	try { return devices::backend(name); }
	catch (rust::Error const& e) { throw std::runtime_error(e.what()); }
}

namespace {
	auto openAudio(rust::Slice<std::uint8_t const> path, unsigned rate) {
		try {
			return playback::open_audio(path, rate);
		} catch (rust::Error const& error) {
			throw std::runtime_error(error.what());
		}
	}

	auto stemOrder(Audio::Files const& files) {
		// Native hash iteration order affects rounding when several stems play.
		std::unordered_map<std::string, std::size_t> tracks;
		for (std::size_t i = 0; i < files.stems.size(); ++i)
			if (!files.stems[i].file.empty()) tracks.emplace(std::string(files.stems[i].name), i);
		std::vector<std::size_t> order;
		order.reserve(tracks.size());
		for (auto const& track: tracks) order.push_back(track.second);
		return order;
	}

	auto loadMusic(Audio::Files const& files, unsigned rate, bool preview, double fade, double start) {
		auto order = stemOrder(files);
		try {
			return playback::read_music(files, {order.data(), order.size()}, rate, preview,
				config["audio/suppress_center_channel"].b(), fade, start);
		} catch (rust::Error const& error) {
			throw std::runtime_error(error.what());
		}
	}
}

namespace {
	struct Device {
		const std::size_t channels;
		const double rate;
		const PaDeviceIndex dev;
		rust::Box<microphone::Capture> capture;
		playback::Output const* outptr = nullptr;
		// Close PortAudio before destroying the capture routes.
		portaudio::Stream stream;

		Device(int in, int out, double rate, PaDeviceIndex dev);
		void start();
		void stop();
		int operator()(float const* input, float* output, std::ptrdiff_t frames);
	};
}

Device::Device(int in, int out, double rate, PaDeviceIndex dev):
  channels(static_cast<std::size_t>(in)), rate(rate), dev(dev), capture(microphone::capture(channels)),
  stream(*this,
  portaudio::Params().channelCount(in).device(dev).suggestedLatency(config["audio/latency"].f()),
  portaudio::Params().channelCount(out).device(dev).suggestedLatency(config["audio/latency"].f()), rate)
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
	auto count = static_cast<std::size_t>(frames);
	if (inbuf) capture->receive({inbuf, count * channels});
	if (outptr && outbuf) outptr->render_block({outbuf, count * 2}, rate);
	return paContinue;
} catch (std::exception& e) {

	SpdLogger::error(LogSystem::AUDIO, "Exception={}, in audio callback.", e.what());
	return paAbort;
}

struct Audio::Impl final : ::devices::StreamHost {
	// Preserve native hash iteration order for sample mixing.
	std::unordered_set<std::string> sampleOrder;
	rust::Box<playback::Output> bus = playback::output();
	rust::Box<microphone::Inputs> inputs = microphone::inputs();
	std::deque<Device> devices;

	rust::Vec<::devices::Device> available(std::int32_t backend) override {
		return portaudio::AudioDevices(PaHostApiTypeId(backend)).devices;
	}

	void open_stream(::devices::Request const& request, std::int32_t index) override {
		devices.emplace_back(request.inputs, request.outputs, request.rate, index);
	}

	void connect(::devices::Routing const& routing) override {
		auto& device = devices.back();
		inputs->connect(*device.capture, device.dev, device.rate, routing);
		if (routing.playback) device.outptr = &*bus;
	}

	// Keep an opened device until teardown even if Pa_StartStream fails.
	// Closing such a stream immediately can hang in Pa_CloseStream.
	void start_stream() override { devices.back().start(); }

	Impl() {
		auto selected = Audio::backendConfig().getValue();
		SpdLogger::info(LogSystem::AUDIO, portaudio::backendReport());
		auto const& rules = config["audio/devices"].listControl().text;
		::devices::start_streams(*this, selected, {rules.data(), rules.size()}, AUDIO_MAX_ANALYZERS);
		inputs->activate(*bus);
	}
	~Impl() {
		// Stop all callbacks before releasing any of their resources.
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
	return self->inputs->playback();
}

void Audio::loadSample(std::string const& streamId, fs::path const& filename) {
	auto& orderSet = self->sampleOrder;
	auto reader = openAudio(assets::bytes(filename.u8string()), static_cast<unsigned>(getSR()));
	if (!orderSet.insert(streamId).second) return;
	rust::Vec<rust::String> order;
	order.reserve(orderSet.size());
	for (auto const& name: orderSet) order.push_back(rust::String(name));
	self->bus->load_sample(rust::String(streamId), std::move(reader), std::move(order));
}

void Audio::playSample(std::string const& streamId) {
	self->bus->trigger(rust::String(streamId));
}

void Audio::unloadSample(std::string const& streamId) {
	self->bus->remove_sample(streamId);
	self->sampleOrder.erase(streamId);
}

void Audio::playMusic(Game&, Audio::Files const& filenames, bool preview, double fadeTime, double startPos) {
	output().play_music(loadMusic(filenames, static_cast<unsigned>(getSR()), preview, fadeTime, startPos));
}

void Audio::playPreview(browser::Screen& picker, library::Chart& chart) {
	auto order = stemOrder(picker.playing());
	try {
		picker.play_preview(chart, output(), {order.data(), order.size()}, static_cast<unsigned>(getSR()),
			config["audio/suppress_center_channel"].b());
	} catch (rust::Error const& error) {
		throw std::runtime_error(error.what());
	}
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
	self->bus->stop_synth();
}

void Audio::fadeoutCurrent(double fadeTime) {
	self->bus->fade_out(getSR(), fadeTime);
}

playback::Output const& Audio::output() const { return *self->bus; }
double Audio::getPosition() const { return output().position(); }
double Audio::getLength() const { return self->bus->duration(); }
bool Audio::isPlaying() const { return self->bus->playing(); }
void Audio::seek(double offset) { self->bus->seek_all(offset, true); }
void Audio::seekPos(double pos) { self->bus->seek_all(pos, false); }
void Audio::pause(bool state) { self->bus->pause(state); }
bool Audio::isPaused() const { return self->bus->paused(); }

microphone::Inputs const& Audio::inputs() const { return *self->inputs; }
