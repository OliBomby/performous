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
#include <optional>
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
	struct Device final: ::devices::NativeStream {
		Device(Device const&) = delete;
		Device& operator=(Device const&) = delete;
		double rate;
		std::size_t inputs;
		std::size_t outputs;
		std::optional<rust::Box<::devices::Callback>> callback;
		PaStream* stream = nullptr;

		Device(::devices::Request const& request, PaDeviceIndex index):
		  rate(request.rate), inputs(static_cast<std::size_t>(request.inputs)), outputs(static_cast<std::size_t>(request.outputs)) {
			auto latency = config["audio/latency"].f();
			PaStreamParameters in{index, request.inputs, paFloat32, latency, nullptr};
			PaStreamParameters out{index, request.outputs, paFloat32, latency, nullptr};
			PORTAUDIO_CHECKED(Pa_OpenStream, (&stream, request.inputs > 0 ? &in : nullptr,
				request.outputs > 0 ? &out : nullptr, rate, paFramesPerBufferUnspecified,
				request.outputs > 0 ? paPrimeOutputBuffersUsingStreamCallback : paNoFlag, process, this));
		}

		~Device() override {
			try { PORTAUDIO_CHECKED(Pa_CloseStream, (stream)); }
			catch (std::exception const& e) {
				SpdLogger::error(LogSystem::AUDIO, "Stream id={} failed to close. Exception={}", fmt::ptr(stream), e.what());
			}
		}

		void start_stream(rust::Box<::devices::Callback> state) override {
			callback.emplace(std::move(state));
			PaError err = Pa_StartStream(stream);
			if (err != paNoError) throw std::runtime_error(std::string("Pa_StartStream: ") + Pa_GetErrorText(err));
		}
		void stop_stream() override { PORTAUDIO_CHECKED(Pa_AbortStream, (stream)); }

		static int process(void const* inbuf, void* outbuf, unsigned long frames, PaStreamCallbackTimeInfo const*,
			PaStreamCallbackFlags, void* context) {
			auto const& device = *static_cast<Device const*>(context);
			if (!frames) return paContinue;
			if (!device.callback) return paAbort;
			// End the capture borrow before lending out the output buffer.
			auto const& callback = **device.callback;
			if (inbuf) callback.receive({static_cast<float const*>(inbuf), frames * device.inputs});
			if (outbuf) callback.render({static_cast<float*>(outbuf), frames * device.outputs});
			return paContinue;
		}
	};

	struct StreamFactory final: ::devices::StreamHost {
		rust::Vec<::devices::Device> available(std::int32_t backend) override {
			return portaudio::AudioDevices(PaHostApiTypeId(backend)).devices;
		}
		std::unique_ptr<::devices::NativeStream> open_stream(::devices::Request const& request, std::int32_t index) override {
			return std::make_unique<Device>(request, index);
		}
	};

	auto openDevices() {
		auto selected = Audio::backendConfig().getValue();
		SpdLogger::info(LogSystem::AUDIO, portaudio::backendReport());
		auto const& rules = config["audio/devices"].listControl().text;
		StreamFactory factory;
		return ::devices::start_streams(factory, selected, {rules.data(), rules.size()}, AUDIO_MAX_ANALYZERS);
	}
}

struct Audio::Impl {
	// Preserve native hash iteration order for sample mixing.
	std::unordered_set<std::string> sampleOrder;
	rust::Box<::devices::Session> session = openDevices();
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
	return self->session->is_open();
}

bool Audio::hasPlayback() const {
	return inputs().playback();
}

void Audio::loadSample(std::string const& streamId, fs::path const& filename) {
	auto& orderSet = self->sampleOrder;
	auto reader = openAudio(assets::bytes(filename.u8string()), static_cast<unsigned>(getSR()));
	if (!orderSet.insert(streamId).second) return;
	rust::Vec<rust::String> order;
	order.reserve(orderSet.size());
	for (auto const& name: orderSet) order.push_back(rust::String(name));
	output().load_sample(rust::String(streamId), std::move(reader), std::move(order));
}

void Audio::playSample(std::string const& streamId) {
	output().trigger(rust::String(streamId));
}

void Audio::unloadSample(std::string const& streamId) {
	output().remove_sample(streamId);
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
	output().stop_synth();
}

void Audio::fadeoutCurrent(double fadeTime) {
	output().fade_out(getSR(), fadeTime);
}

playback::Output const& Audio::output() const { return playback::stream_output(*self->session); }
double Audio::getPosition() const { return output().position(); }
double Audio::getLength() const { return output().duration(); }
bool Audio::isPlaying() const { return output().playing(); }
void Audio::seek(double offset) { output().seek_all(offset, true); }
void Audio::seekPos(double pos) { output().seek_all(pos, false); }
void Audio::pause(bool state) { output().pause(state); }
bool Audio::isPaused() const { return output().paused(); }

microphone::Inputs const& Audio::inputs() const { return microphone::stream_inputs(*self->session); }
