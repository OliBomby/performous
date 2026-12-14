#include "portaudio.hpp"

namespace portaudio {

AudioDevices::AudioDevices(PaHostApiTypeId backend) {
	PaHostApiIndex backendIndex = Pa_HostApiTypeIdToHostApiIndex((backend == portaudio::AutoBackendType ? defaultBackEnd() : backend));
	if (backendIndex == paHostApiNotFound) backendIndex = Pa_HostApiTypeIdToHostApiIndex(defaultBackEnd());
	auto const* host = Pa_GetHostApiInfo(backendIndex);
	if (!host) return;
	rust::Vec<::devices::Device> detected;
	for (int i = 0; i < host->deviceCount; ++i) {
		auto index = Pa_HostApiDeviceIndexToDeviceIndex(backendIndex, i);
		auto info = Pa_GetDeviceInfo(index);
		if (!info || !info->name) continue;
		auto name = UnicodeUtil::convertToUTF8(info->name);
		detected.push_back({i, index, rust::String(name), {}, info->maxInputChannels, info->maxOutputChannels});
	}
	devices = ::devices::enumerate(std::move(detected));
}

}
