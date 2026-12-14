#pragma once

/**
 * @file portaudio.hpp OOP / RAII wrappers & utilities for PortAudio library.
 */

#include "performous-core/src/devices.rs.h"
#include "../log.hh"
#include "../platform.hh"
#include "../unicode.hh"

#include <fmt/format.h>
#include <portaudio.h>

#include <cstddef>
#include <cstdint>
#include <cstdlib>
#include <future>
#include <iostream>
#include <list>
#include <set>
#include <stdexcept>
#include <vector>

#define PORTAUDIO_CHECKED(func, args) portaudio::internal::check(func args, #func)

namespace portaudio {

#if defined(__GNUC__)
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wconversion"
	inline const PaHostApiTypeId AutoBackendType = PaHostApiTypeId(1337);
#pragma GCC diagnostic pop
#else
#pragma warning(push)
#pragma warning(disable: 4244)  // C4244  "possible loss of data"
	inline const PaHostApiTypeId AutoBackendType = PaHostApiTypeId(1337);
#pragma warning(pop)
#endif

	class Error: public std::runtime_error {
	public:
		Error(PaError code_, char const* func_):
		  runtime_error(std::string(func_) + " failed: " + Pa_GetErrorText(code_)),
		  m_code(code_),
		  m_func(func_)
		{}
		PaError code() const { return m_code; }
		std::string func() const { return m_func; }
	private:
		PaError m_code;
		char const* m_func;
	};

	namespace internal {
		void inline check(PaError code, char const* func) { if (code != paNoError) throw Error(code, func); }
	}

	struct AudioDevices {
		explicit AudioDevices(PaHostApiTypeId backend = portaudio::AutoBackendType);
		rust::Vec<::devices::Device> devices;
	};

	rust::Vec<rust::String> backendNames();
	std::string backendReport();

	struct Init {
		Init() { PORTAUDIO_CHECKED(Pa_Initialize, ()); }
		~Init() { Pa_Terminate(); }
	};

	struct Params {
		PaStreamParameters params;
		Params(PaStreamParameters const& init = PaStreamParameters()): params(init) {
			// Some useful defaults so that things just work (channel count must be set by user anyway)
			if (params.channelCount == 0) sampleFormat(paFloat32).suggestedLatency(0.05);
		}
		Params& channelCount(int val) { params.channelCount = val; return *this; }
		Params& device(PaDeviceIndex val) { params.device = val; return *this; }
		Params& sampleFormat(PaSampleFormat val) { params.sampleFormat = val; return *this; }
		Params& suggestedLatency(PaTime val) { params.suggestedLatency = val; return *this; }
		Params& hostApiSpecificStreamInfo(void* val) { params.hostApiSpecificStreamInfo = val; return *this; }
		operator PaStreamParameters const*() const { return params.channelCount > 0 ? &params : nullptr; }
	};

	template <typename Functor> static int functorCallback(void const* input, void* output, unsigned long frameCount,
                                                               const PaStreamCallbackTimeInfo*, PaStreamCallbackFlags, void* userData) {
		auto &callback = *reinterpret_cast<Functor*>(userData);
		return callback(reinterpret_cast<float const*>(input), reinterpret_cast<float*>(output), static_cast<std::int64_t>(frameCount));
	}

	class Stream {
		static void shutdownPaStream(PaStream *s) {
			try { PORTAUDIO_CHECKED(Pa_CloseStream, (s)); }
			catch(const std::exception &e) {
				SpdLogger::error(LogSystem::AUDIO, "Stream id={} failed to close. Exception={}", fmt::ptr(s), e.what());
			}
		}

		std::unique_ptr<PaStream, decltype(&shutdownPaStream)> m_handle{nullptr, &shutdownPaStream};
	public:
		/// Construct stream using a C++ functor as callback
		template <typename Functor> Stream(
		  Functor& functor,
		  PaStreamParameters const* input,
		  PaStreamParameters const* output,
		  double sampleRate,
		  unsigned long framesPerBuffer = paFramesPerBufferUnspecified,
		  PaStreamFlags flags = paNoFlag
		) {
			if (output != nullptr) {
				if (output->channelCount > 0) { flags = paPrimeOutputBuffersUsingStreamCallback; }
			}
			PaStream *new_stream;
			PORTAUDIO_CHECKED(Pa_OpenStream, (&new_stream, input, output, sampleRate, framesPerBuffer, flags, functorCallback<Functor>, (void*)(intptr_t)&functor));
			m_handle.reset(new_stream);

		}
		operator PaStream*() { return m_handle.get(); }
	};

}
