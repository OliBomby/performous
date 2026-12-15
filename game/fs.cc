#include "assets.hh"

#include "configuration.hh"
#include "log.hh"
#include "platform.hh"

#include <algorithm>
#include <set>

#if (BOOST_OS_WINDOWS)
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>  // Before the other Windows headers, which need its types
#include <shlobj.h>
#endif

namespace {
	assets::Name nameOf(std::string const& path) {
		assets::Name name;
		name.bytes.reserve(path.size());
		for (auto c: assets::bytes(path)) name.bytes.push_back(c);
		return name;
	}

	Paths nativePaths(rust::Vec<assets::Name> const& entries) {
		Paths paths;
		for (auto const& entry: entries) paths.push_back(assets::path(entry));
		return paths;
	}

	void refreshPaths(rust::Vec<assets::Name> extra, bool report) {
		auto& app = assets::installation();
		auto dirs = app.candidates(std::move(extra));
		std::set<fs::path> used;
		rust::Vec<assets::Name> unique;
		std::string logmsg{"Determining data dirs (search path):"};
		for (auto const& raw: dirs) {
			auto dir = fs::weakly_canonical(assets::path(raw));
			if (!used.insert(dir).second) continue;
			if (report) fmt::format_to(std::back_inserter(logmsg), "\n{}{}", SpdLogger::newLineDec, dir);
			unique.push_back(nameOf(dir.u8string()));
		}
		app.publish(std::move(unique));
		if (report) SpdLogger::info(LogSystem::FILESYSTEM, logmsg);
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
	if (assets::bootstrap(SHARED_DATA_DIR, LOCALE_DIR, assets::bytes(roaming)))
		refreshPaths({}, false);
}

void PathCache::pathInit() {
	std::string logmsg{fmt::format(
	"Found system paths:\n"
	"{8}base:          {0}\n"
	"{8}share:         {1}\n"
	"{8}locale:        {2}\n"
	"{8}sysConf:       {3}\n"
	"{8}home           {4}\n"
	"{8}config:        {5}\n"
	"{8}data:          {6}\n"
	"{8}cache:         {7}",
	getBaseDir(), getShareDir(), getLocaleDir(), getSysConfigDir(), getHomeDir(),
	getConfigDir(), getDataDir(), getCacheDir(), SpdLogger::newLineDec
	)};
	SpdLogger::info(LogSystem::FILESYSTEM, logmsg);
	fs::path testPath = "";
	SpdLogger::info(LogSystem::FILESYSTEM, "Testing a blank path: {}", testPath);
	if (assets::locations().migrated)
		SpdLogger::info(LogSystem::FILESYSTEM, "Successfully moved configuration files to their new location, path={}", getConfigDir());
	rust::Vec<assets::Name> extra;
	for (auto const& dir: config["paths/system"].sl()) extra.push_back(nameOf(dir));
	refreshPaths(std::move(extra), true);
}

std::string formatPath(const fs::path& target) {
	if (target.empty()) {
		return "<blank>";
	}
	// Normalize the paths by resolving symlinks and removing redundant elements.
	// But, if just a filename, keep it as is.
	fs::path canonicalTarget = target.has_parent_path() ? fs::weakly_canonical(target) : target;
	auto base = PathCache::getBaseDir();
	if (canonicalTarget == base) {
	// Return the absolute path if referring to the base directory.
		return base.string();
	}
	// Check if the target is a descendant of base.
	if (std::mismatch(base.begin(), base.end(), canonicalTarget.begin(), canonicalTarget.end()).first == base.end()) {
		// If target is a descendant of base, return the relative path starting from base's parent.
		return fs::relative(canonicalTarget, base.parent_path()).string();
	} else {
		// Otherwise, return the absolute path to target.
		return canonicalTarget.string();
	}
}

fs::path PathCache::getLogFilename() { return getCacheDir() / "infolog.txt"; }
fs::path PathCache::getProfilerLogFilename() { return getCacheDir() / "profiler.txt"; }
fs::path PathCache::getSchemaFilename() { return getShareDir() / "config/schema.xml"; }
fs::path PathCache::getBaseDir() { return assets::path(assets::locations().base); }
fs::path PathCache::getHomeDir() { return assets::path(assets::locations().home); }
fs::path PathCache::getShareDir() { return assets::path(assets::locations().share); }
fs::path PathCache::getLocaleDir() { return assets::path(assets::locations().locale); }
fs::path PathCache::getConfigDir() { return assets::path(assets::locations().config); }
fs::path PathCache::getSysConfigDir() { return assets::path(assets::locations().system); }
fs::path PathCache::getDataDir() { return assets::path(assets::locations().data); }
fs::path PathCache::getCacheDir() { return assets::path(assets::locations().cache); }

fs::path findFile(fs::path const& filename) {
	if (filename.empty()) throw std::logic_error("findFile expects a filename.");
	if (filename.is_absolute()) throw std::logic_error("findFile expects a filename without path.");
	auto result = assets::installation().lookup(config["game/theme"].getEnumName(), assets::bytes(filename.u8string()));
	if (!result.found.bytes.empty()) return assets::path(result.found);
	std::string logmsg{"Unable to locate data file, tried:"};
	for (auto const& p: result.tried) fmt::format_to(std::back_inserter(logmsg), "\n{}", assets::path(p));
	SpdLogger::error(LogSystem::FILESYSTEM, logmsg);
	throw std::runtime_error("Cannot find file \"" + filename.string() + "\" in Performous theme or data folders");
}

Paths listFiles(fs::path const& dir) {
	if (dir.is_absolute()) throw std::logic_error("listFiles expects a folder name without path.");
	return nativePaths(assets::installation().files(config["game/theme"].getEnumName(), assets::bytes(dir.u8string())));
}

std::list<std::string> getThemes() {
	std::list<std::string> themes;
	for (auto const& name: assets::installation().themes()) themes.push_back(assets::path(name).u8string());
	return themes;
}

rust::Vec<assets::Name> assets::songFolders(std::vector<std::string> const& system, std::vector<std::string> const& user) {
	auto names = [](std::vector<std::string> const& folders) {
		rust::Vec<assets::Name> result;
		result.reserve(folders.size());
		for (auto const& dir: folders) result.push_back(nameOf(fs::path(dir).u8string()));
		return result;
	};
	auto shared = names(system);
	auto local = names(user);
	return installation().song_folders({shared.data(), shared.size()}, {local.data(), local.size()});
}
