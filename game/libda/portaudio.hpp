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
}
