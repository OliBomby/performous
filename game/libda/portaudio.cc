#include "portaudio.hpp"

namespace portaudio {

AudioDevices::AudioDevices(PaHostApiTypeId backend) {
	auto preferred = static_cast<PaHostApiTypeId>(Platform::defaults().backend);
	auto backendIndex = Pa_HostApiTypeIdToHostApiIndex(backend == AutoBackendType ? preferred : backend);
	if (backendIndex == paHostApiNotFound) backendIndex = Pa_HostApiTypeIdToHostApiIndex(preferred);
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

static rust::Vec<devices::Backend> backends(bool includeDevices) {
	auto count = Pa_GetHostApiCount();
	if (count <= 0) throw std::runtime_error("No suitable audio backends found.");
	rust::Vec<devices::Backend> result;
	for (int i = 0; i < count; ++i) {
		auto const* info = Pa_GetHostApiInfo(i);
		if (!info || info->deviceCount < 1) continue;
		devices::Backend row{i, rust::String(UnicodeUtil::convertToUTF8(info->name)), info->deviceCount, {}};
		if (includeDevices) row.devices = AudioDevices(info->type).devices;
		result.push_back(std::move(row));
	}
	return result;
}

rust::Vec<rust::String> backendNames() {
	return devices::backend_names(backends(false));
}

std::string backendReport() {
	auto rows = backends(true);
	return std::string(devices::backend_report({rows.data(), rows.size()}));
}

}
