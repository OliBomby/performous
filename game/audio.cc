#include "performous-core/src/settings.rs.h"
#include "audio.hh"
#include "rust/cxx.h"

#include "chrono.hh"
#include "configuration.hh"
#include "libda/portaudio.hpp"
#include "log.hh"
#include "game.hh"
#include "assets.hh"
#include "util.hh"

#include <algorithm>
#include <optional>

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
		std::string selected = displayValue(config["audio/backend"]);
		rust::Slice<settings::Field const> rules() const {
			auto const& fields = stringList(config["audio/devices"]).text;
			return {fields.data(), fields.size()};
		}
		rust::String description() const override {
			return devices::discover_report(portaudio::apis());
		}
		rust::Vec<::devices::Device> available(std::int32_t backend) override {
			return ::devices::detect(portaudio::apis(), backend);
		}
		std::unique_ptr<::devices::NativeStream> open_stream(::devices::Request const& request, std::int32_t index) override {
			return std::make_unique<Device>(request, index);
		}
	};
}

rust::Box<devices::Session> openAudio() {
	populateBackends(devices::discover_names(portaudio::apis()));
	StreamFactory factory;
	return devices::start_streams(factory, factory.selected, factory.rules(), AUDIO_MAX_ANALYZERS);
}

void restartAudio(devices::Session& audio) {
	StreamFactory factory;
	audio.restart_streams(factory, factory.selected, factory.rules(), AUDIO_MAX_ANALYZERS);
}

void playTheme(devices::Session const& audio, fs::path const& path, bool preview) {
	try { audio.play_theme(assets::bytes(path.u8string()), preview, config["audio/suppress_center_channel"].b()); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}

void fadeMusic(devices::Session const& audio, double seconds) {
	try { audio.output().fade_to_silence(seconds, config["audio/suppress_center_channel"].b()); }
	catch (rust::Error const& error) { throw std::runtime_error(error.what()); }
}
