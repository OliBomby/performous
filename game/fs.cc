#include "assets.hh"

#include "configuration.hh"
#include "log.hh"
#include "platform.hh"

#include <algorithm>
#include <mutex>
#include <set>

#if (BOOST_OS_WINDOWS)
#ifndef NOMINMAX
#define NOMINMAX
#endif
#include <windows.h>  // Before the other Windows headers, which need its types
#include <shlobj.h>
#endif

namespace {
	std::shared_ptr<assets::Roots const> roots;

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

	const fs::path configSchema = "config/schema.xml";
}

std::shared_ptr<assets::Roots const> assets::searchPath() {
	auto snapshot = std::atomic_load(&::roots);
	if (!snapshot) throw std::runtime_error("Performous data paths have not been initialized.");
	return snapshot;
}

void PathCache::pathBootstrap() {
	{
		Lock lock(m_mutex);
		if (!base.empty()) return;
		std::string roaming;
#if (BOOST_OS_WINDOWS)
		PWSTR folder = nullptr;
		auto result = SHGetKnownFolderPath(FOLDERID_RoamingAppData, KF_FLAG_CREATE, nullptr, &folder);
		std::unique_ptr<WCHAR, decltype(&CoTaskMemFree)> cleanup(folder, CoTaskMemFree);
		if (FAILED(result) || !folder) throw std::runtime_error("Unable to determine where Application Data is stored");
		roaming = fs::path(folder).u8string();
#endif
		auto dirs = assets::system_paths(SHARED_DATA_DIR, LOCALE_DIR, assets::bytes(roaming));
		base = assets::path(dirs.base);
		share = assets::path(dirs.share);
		locale = assets::path(dirs.locale);
		sysConf = assets::path(dirs.system);
		home = assets::path(dirs.home);
		conf = assets::path(dirs.config);
		data = assets::path(dirs.data);
		cache = assets::path(dirs.cache);
		didMigrateConfig = dirs.migrated;
	}
	pathInit();
}

void PathCache::pathInit() {
	auto previous = std::atomic_load(&::roots);
	bool bootstrapping = !previous;  // The first run (during bootstrap)
	if (!bootstrapping) {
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
		base, share, locale, sysConf, home, conf, data, cache, SpdLogger::newLineDec
		)};
		SpdLogger::info(LogSystem::FILESYSTEM, logmsg);
		fs::path testPath = "";
		SpdLogger::info(LogSystem::FILESYSTEM, "Testing a blank path: {}", testPath);
	}
	if (didMigrateConfig && !bootstrapping)
		SpdLogger::info(LogSystem::FILESYSTEM, "Successfully moved configuration files to their new location, path={}", conf);
	// Data dirs
	std::string logmsg{"Determining data dirs (search path):"};
	{
		Lock l(m_mutex);
		rust::Vec<assets::Name> extra;
		if (previous) {
			for (auto const& dir: config["paths/system"].sl()) extra.push_back(nameOf(dir));
		}
		auto homeBytes = home.u8string();
		auto initial = assets::roots(assets::bytes(homeBytes), {});
		auto& source = previous ? *previous : *initial;
		auto dirs = source.directories(assets::bytes(data.u8string()), assets::bytes(share.u8string()), std::move(extra));
		std::set<fs::path> used;
		rust::Vec<assets::Name> unique;
		for (auto const& raw: dirs) {
			auto dir = fs::weakly_canonical(assets::path(raw));
			if (!used.insert(dir).second) continue;
			fmt::format_to(std::back_inserter(logmsg), "\n{}{}", SpdLogger::newLineDec, dir);
			unique.push_back(nameOf(dir.u8string()));
		}
		// Hold a stable set of search paths for each caller, including workers
		// that are still loading a previous theme during reconfiguration.
		auto storage = std::make_shared<rust::Box<assets::Roots>>(assets::roots(assets::bytes(homeBytes), std::move(unique)));
		std::atomic_store(&::roots, std::shared_ptr<assets::Roots const>(storage, &**storage));
	}
	if (!bootstrapping) {
		SpdLogger::info(LogSystem::FILESYSTEM, logmsg);
	}
}

std::string formatPath(const fs::path& target) {
	if (target.empty()) {
		return "<blank>";
	}
	// Normalize the paths by resolving symlinks and removing redundant elements.
	// But, if just a filename, keep it as is.
	fs::path canonicalTarget = target.has_parent_path() ? fs::weakly_canonical(target) : target;
	if (canonicalTarget == PathCache::getBaseDir()) {
	// Return the absolute path if referring to the base directory.
		return PathCache::getBaseDir().string();
	}
	// Check if the target is a descendant of base.
	if (std::mismatch(PathCache::getBaseDir().begin(), PathCache::getBaseDir().end(), canonicalTarget.begin(), canonicalTarget.end()).first == PathCache::getBaseDir().end()) {
		// If target is a descendant of base, return the relative path starting from base's parent.
		return fs::relative(canonicalTarget, PathCache::getBaseDir().parent_path()).string();
	} else {
		// Otherwise, return the absolute path to target.
		return canonicalTarget.string();
	}
}

const fs::path PathCache::getLogFilename() { Lock l(m_mutex); return cache / "infolog.txt"; }
const fs::path PathCache::getProfilerLogFilename() {
	Lock l(m_mutex);
	return assets::path(assets::profiler_log(assets::bytes(cache.u8string())));
}

std::mutex PathCache::m_mutex;

fs::path PathCache::base;
fs::path PathCache::share;
fs::path PathCache::locale;
fs::path PathCache::sysConf;
fs::path PathCache::home;
fs::path PathCache::conf;
fs::path PathCache::data;
fs::path PathCache::cache;

const fs::path PathCache::getSchemaFilename() { Lock l(PathCache::m_mutex); return share / configSchema; }
fs::path const& PathCache::getBaseDir() { return base; }
fs::path const& PathCache::getHomeDir() { Lock l(PathCache::m_mutex); return home; }
fs::path const& PathCache::getShareDir() { Lock l(PathCache::m_mutex); return share; }
fs::path const& PathCache::getLocaleDir() { Lock l(PathCache::m_mutex); return locale; }
fs::path const& PathCache::getConfigDir() { Lock l(PathCache::m_mutex); return conf; }
fs::path const& PathCache::getSysConfigDir() { Lock l(PathCache::m_mutex); return sysConf; }
fs::path const& PathCache::getDataDir() { Lock l(PathCache::m_mutex); return data; }
fs::path const& PathCache::getCacheDir() { Lock l(PathCache::m_mutex); return cache; }

fs::path findFile(fs::path const& filename) {
	if (filename.empty()) throw std::logic_error("findFile expects a filename.");
	if (filename.is_absolute()) throw std::logic_error("findFile expects a filename without path.");
	auto result = assets::searchPath()->lookup(config["game/theme"].getEnumName(), assets::bytes(filename.u8string()));
	if (!result.found.bytes.empty()) return assets::path(result.found);
	std::string logmsg{"Unable to locate data file, tried:"};
	for (auto const& p: result.tried) fmt::format_to(std::back_inserter(logmsg), "\n{}", assets::path(p));
	SpdLogger::error(LogSystem::FILESYSTEM, logmsg);
	throw std::runtime_error("Cannot find file \"" + filename.string() + "\" in Performous theme or data folders");
}

Paths listFiles(fs::path const& dir) {
	if (dir.is_absolute()) throw std::logic_error("listFiles expects a folder name without path.");
	return nativePaths(assets::searchPath()->files(config["game/theme"].getEnumName(), assets::bytes(dir.u8string())));
}

std::list<std::string> getThemes() {
	std::list<std::string> themes;
	for (auto const& name: assets::searchPath()->themes()) themes.push_back(assets::path(name).u8string());
	return themes;
}

Paths PathCache::songFolders(std::vector<std::string> const& system, std::vector<std::string> const& user) {
	auto names = [](std::vector<std::string> const& folders) {
		rust::Vec<assets::Name> result;
		result.reserve(folders.size());
		for (auto const& dir: folders) result.push_back(nameOf(fs::path(dir).u8string()));
		return result;
	};
	auto shared = names(system);
	auto local = names(user);
	return nativePaths(assets::searchPath()->song_folders({shared.data(), shared.size()}, {local.data(), local.size()}));
}
