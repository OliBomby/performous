#include "portaudio.hpp"

namespace portaudio {
namespace {
	struct HostApis final : devices::Discovery {
		std::int32_t api_count() const noexcept override { return Pa_GetHostApiCount(); }

		devices::Lookup lookup(std::int32_t type) const noexcept override {
			// Auto isn't an enum value. Newer PortAudio releases add host
			// types (including PulseAudio) beyond the legacy enum range.
			if (type == 1337 || type < 0) return {paHostApiNotFound, true};
			if (type > paAudioScienceHPI) {
				auto count = Pa_GetHostApiCount();
				for (int i = 0; i < count; ++i) {
					auto info = Pa_GetHostApiInfo(i);
					if (info && info->type == type) return {i, false};
				}
				return {paHostApiNotFound, true};
			}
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
	};
}

devices::Discovery const& apis() noexcept {
	static HostApis catalog;
	return catalog;
}
}
