#include "assets.hh"

#include "configuration.hh"
#include "platform.hh"

#if (BOOST_OS_WINDOWS)
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>  // Before the other Windows headers, which need its types
#include <shlobj.h>
#endif

namespace {
	Paths nativePaths(rust::Vec<assets::Name> const& entries) {
		Paths paths;
		for (auto const& entry: entries) paths.push_back(assets::path(entry));
		return paths;
	}
}

void PathCache::pathBootstrap() {
	std::string roaming;
#if (BOOST_OS_WINDOWS)
	PWSTR folder = nullptr;
	auto result = SHGetKnownFolderPath(FOLDERID_RoamingAppData, KF_FLAG_CREATE, nullptr, &folder);
	std::unique_ptr<WCHAR, decltype(&CoTaskMemFree)> cleanup(folder, CoTaskMemFree);
	if (FAILED(result) || !folder) throw std::runtime_error("Unable to determine where Application Data is stored");
	roaming = fs::path(folder).u8string();
#endif
	assets::bootstrap(SHARED_DATA_DIR, LOCALE_DIR, assets::bytes(roaming));
}

std::string formatPath(const fs::path& target) {
	auto const& base = assets::locations().base.bytes;
	auto label = assets::display_path(assets::bytes(target.u8string()), {base.data(), base.size()});
	return assets::path(label).string();
}

fs::path PathCache::getHomeDir() { return assets::path(assets::locations().home); }
fs::path PathCache::getLocaleDir() { return assets::path(assets::locations().locale); }
fs::path PathCache::getConfigDir() { return assets::path(assets::locations().config); }

fs::path findFile(fs::path const& filename) {
	if (filename.empty()) throw std::logic_error("findFile expects a filename.");
	if (filename.is_absolute()) throw std::logic_error("findFile expects a filename without path.");
	auto file = assets::installation().resource(config["game/theme"].enum_name(), assets::bytes(filename.u8string()));
	if (!file.bytes.empty()) return assets::path(file);
	throw std::runtime_error("Cannot find file \"" + filename.string() + "\" in Performous theme or data folders");
}

Paths listFiles(fs::path const& dir) {
	if (dir.is_absolute()) throw std::logic_error("listFiles expects a folder name without path.");
	return nativePaths(assets::installation().files(config["game/theme"].enum_name(), assets::bytes(dir.u8string())));
}
