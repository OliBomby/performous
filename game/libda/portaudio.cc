#include "portaudio.hpp"

namespace portaudio {
namespace {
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
	};
}

devices::Discovery const& apis() noexcept {
	static HostApis catalog;
	return catalog;
}
}
