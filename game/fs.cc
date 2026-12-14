#include "assets.hh"

#include "configuration.hh"
#include "log.hh"
#include "platform.hh"
#include "util.hh"

#include <algorithm>
#include <cstdlib>
#include <fstream>
#include <mutex>
#include <set>
#include <sstream>
#include <regex>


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

	const fs::path performous = "performous";
	const fs::path configSchema = "config/schema.xml";
}

std::shared_ptr<assets::Roots const> assets::searchPath() {
	auto snapshot = std::atomic_load(&::roots);
	if (!snapshot) throw std::runtime_error("Performous data paths have not been initialized.");
	return snapshot;
}

Paths PathCache::pathExpand(fs::path p) {
	return nativePaths(assets::searchPath()->expand(assets::bytes(p.u8string())));
}

void PathCache::pathBootstrap() {
	if (!base.empty()) return;  // Only bootstrap once
	// Base (e.g. /usr/local), share (src or installed data files) and locale (built or installed .mo files)
	{
		Lock l(m_mutex);
		char const* root = getenv("PERFORMOUS_ROOT");
		switch (Platform::currentOS()) {
			case Platform::HostOS::OS_WIN:
				base = fs::canonical(root ? root : execname().parent_path());
				break;
			case Platform::HostOS::OS_MAC:
				if (const auto appFolder{execname().parent_path().parent_path().parent_path()}; appFolder.extension() == ".app") {
					base = fs::canonical(appFolder);
					break;
				}
				[[fallthrough]]; // if not running from .app bundle, handle like regular unix.
			default:
				base = fs::canonical(root ? root : execname().parent_path().parent_path());
				break;
		}
		std::set<fs::path> infixPaths{fs::path(SHARED_DATA_DIR), fs::path("data"),fs::path()};
		do {
			if (base.empty()) throw std::runtime_error("Unable to find Performous data files. Install properly or set environment variable PERFORMOUS_ROOT.");
			for (auto const& infix : infixPaths) {
				if (!fs::exists(base / infix / configSchema)) continue;
				share = base / infix;
				break; // Found
			}
			if (!share.empty()) {
				break; // Found
			}
			// The parent of the root folder is the root folder itself, so stop there: an empty base
			// makes the next iteration throw.
			base = (base == base.parent_path()) ? fs::path() : base.parent_path();
		} while (true);
		// Use locale .mo files from build folder?
		if (Platform::currentOS() == Platform::HostOS::OS_WIN) {
			auto folder = base.filename();
			auto reg = "x\\d{2}-([Dd]ebug|[Rr]elease)(-install)?"; // matches all build folders.
			if ((folder == "build" || std::regex_search(folder.string(), std::regex(reg))) && fs::exists(base / "lang")) {
				locale = base / "lang";
			}
		}
		else {
			if (base.filename() == "build" && fs::exists(base / "lang")) {
				locale = base / "lang";
			}
		}
		if (locale.empty() && fs::exists(base / LOCALE_DIR)) locale = base / LOCALE_DIR;
	}
	// System-wide config files
	{
		Lock l(m_mutex);
		switch (Platform::currentOS()) {
			case Platform::HostOS::OS_MAC:
				sysConf = "/Library/Preferences/Performous";
				break;
			case Platform::HostOS::OS_WIN:
				sysConf = execname().parent_path() / "config";
				break;
			default:
				sysConf = "/etc/xdg/performous";
		}
	}

	// Home
	{
	Lock l(m_mutex);
	char const* p = Platform::currentOS() == Platform::HostOS::OS_WIN ? getenv("USERPROFILE") : getenv("HOME");
		if (p) home = p;
	}
	// Config
	{
		Lock l(m_mutex);
#if (BOOST_OS_WINDOWS)
		PWSTR p;
		HRESULT hRes = SHGetKnownFolderPath(FOLDERID_RoamingAppData, KF_FLAG_CREATE, nullptr, &p);
		if (hRes != NOERROR) throw std::runtime_error("Unable to determine where Application Data is stored");
		conf = p;
		conf /= performous;
#else
		if (Platform::currentOS() == Platform::HostOS::OS_MAC) {
			conf = (home / "Library/Preferences/Performous");
		}
		else {
			char const* p = getenv("XDG_CONFIG_HOME");
			conf = (p ? p : home / ".config");
			conf /= performous;
		}
#endif
	}

	// Data
	{
		Lock l(m_mutex);
		switch (Platform::currentOS()) {
			case Platform::HostOS::OS_MAC:
				data = share;
				break;
			case Platform::HostOS::OS_WIN:
				data = conf;
				break;
			default:
				char const* p = getenv("XDG_DATA_HOME");
				data = (p ? p / performous : home / ".local" / performous);
		}
	}
	// Cache
	{
		Lock l(m_mutex);
		switch (Platform::currentOS()) {
			case Platform::HostOS::OS_MAC:
				cache = (home / "Library/Caches/Performous");
				break;
			case Platform::HostOS::OS_WIN:
				cache = data / "cache";
				break;
			default:
				char const* p = getenv("XDG_DATA_HOME");
				cache = (p ? p / performous : home / ".cache" / performous);
		}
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
	if (Platform::currentOS() == Platform::HostOS::OS_MAC) {
		Lock l(m_mutex);
		char const* p = getenv("XDG_CONFIG_HOME");
		fs::path oldConf = (p ? p : home / ".config/performous");
		if (fs::is_directory(oldConf)) {
			SpdLogger::info(LogSystem::FILESYSTEM, "Configuration files found in old location, path={}", oldConf);
			conf = home / "Library" / "Preferences" / "Performous";
			if (bootstrapping) {
				copyDirectoryRecursively(oldConf, conf);
				try {
					fs::remove_all(oldConf);
					fs::path oldCache = (home / ".cache/performous");
					fs::remove_all(oldCache);
					didMigrateConfig = true;
				}
				catch (fs::filesystem_error const& e) {
					throw std::runtime_error(fmt::format("There was an error migrating configuration to path={}. Exception={}", conf, e.what()));
				}
			}
		}
		if (didMigrateConfig) {
			SpdLogger::info(LogSystem::FILESYSTEM, "Successfully moved configuration files to their new location, path={}", conf);
			}
	}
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

void copyDirectoryRecursively(const fs::path& sourceDir, const fs::path& destinationDir) {
	if (!fs::exists(sourceDir) || !fs::is_directory(sourceDir)) {
		throw std::runtime_error("Source directory " + sourceDir.string() + " does not exist or is not a directory");
	}
	if (!fs::create_directory(destinationDir) && !fs::exists(destinationDir)) {
		throw std::runtime_error("Cannot create destination directory " + destinationDir.string());
	}
	for (const auto& dirEnt : fs::recursive_directory_iterator{sourceDir}) {
		const auto& path = dirEnt.path();
		auto relativePathStr = replaceFirst(path.string(), sourceDir.string(), "");

		try {
			if (!fs::is_directory(path)) {
				fs::copy_file(path, destinationDir / relativePathStr);
			}
			else {
				create_directory(destinationDir / relativePathStr, path);
			}
		} catch (...) {
			throw std::runtime_error("Cannot copy file " + path.string() + ", because it already exists in the destination folder.");
		}
	}
}

// void pathBootstrap() { Lock l(mutex); cache.pathBootstrap(); }
// void pathInit() { Lock l(mutex); cache.pathInit(); }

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

	constexpr unsigned maxRotate = 5;

	// Rotate profiler.(i-1).txt → profiler.i.txt
	for (unsigned i = maxRotate; i > 1; --i) {
		fs::path src = cache / fmt::format("profiler.{}.txt", i - 1);
		fs::path dst = cache / fmt::format("profiler.{}.txt", i);
		if (fs::exists(src)) {
			fs::remove(dst); // ignore if not exists
			fs::rename(src, dst);
		}
	}

	fs::path profilerTxt = cache / "profiler.txt";
	fs::path rotated = cache / "profiler.1.txt";

	if (fs::exists(profilerTxt)) {
		fs::copy_file(profilerTxt, rotated, fs::copy_options::overwrite_existing);
		std::ofstream(profilerTxt, std::ofstream::trunc); // truncate
	}

	return profilerTxt;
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

Paths PathCache::getPathsConfig(std::string const& confOption) {
	Lock l(m_mutex);
	Paths ret;
	for (auto const& str: config[confOption].sl()) {
		ret.splice(ret.end(), pathExpand(str)); // Add expanded paths to ret.
	}
	return ret;
}
