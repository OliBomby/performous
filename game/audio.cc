#include "performous-core/src/settings.rs.h"
#include "audio.hh"
#include "rust/cxx.h"

#include "chrono.hh"
#include "configuration.hh"
#include "libda/portaudio.hpp"
#include "log.hh"
#include "game.hh"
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

		explicit Device(::devices::StreamSpec const& request):
		  rate(request.rate), inputs(static_cast<std::size_t>(request.inputs)), outputs(static_cast<std::size_t>(request.outputs)) {
			PaStreamParameters in{request.index, request.inputs, paFloat32, request.latency, nullptr};
			PaStreamParameters out{request.index, request.outputs, paFloat32, request.latency, nullptr};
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

	struct HostApis final : devices::Discovery {
		std::int32_t api_count() const noexcept override { return Pa_GetHostApiCount(); }

		devices::Lookup lookup(std::int32_t type) const noexcept override {
			static_assert(paAudioScienceHPI == 14);
			if (type < 0 || type > paAudioScienceHPI) return {paHostApiNotFound, true};
			auto index = Pa_HostApiTypeIdToHostApiIndex(PaHostApiTypeId(type));
			return {index, index == paHostApiNotFound};
		}

		devices::Api describe(std::int32_t index, bool with_name) const override {
			auto info = Pa_GetHostApiInfo(index);
			if (!info) return {};
			devices::Api api{info->type, {}, info->deviceCount};
			if (with_name && info->deviceCount > 0) api.name = UnicodeUtil::convertToUTF8(info->name);
			return api;
		}

		devices::Device device(std::int32_t api, std::int32_t local) const override {
			auto index = Pa_HostApiDeviceIndexToDeviceIndex(api, local);
			auto info = Pa_GetDeviceInfo(index);
			if (!info || !info->name) return {};
			return {local, index, rust::String(UnicodeUtil::convertToUTF8(info->name)), {},
				info->maxInputChannels, info->maxOutputChannels};
		}

		std::unique_ptr<::devices::NativeStream> open_stream(::devices::StreamSpec const& request) const override {
			return std::make_unique<Device>(request);
		}
	};
}

devices::Discovery const& portaudio::apis() noexcept {
	static HostApis catalog;
	return catalog;
}

rust::Box<devices::Session> openAudio() {
	return devices::open_audio(portaudio::apis(), config["audio/backend"], configLabels(), *config.live);
}

void restartAudio(devices::Session& audio) {
	audio.restart_audio(portaudio::apis(), configLabels(), *config.live);
}
