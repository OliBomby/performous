#pragma once

#include "config.hh"

#include <fmt/format.h>

#include <cstdint>
#include <filesystem>
#include <fstream>
#include <list>
#include <mutex>
#include <string_view>
#include <vector>

namespace fs {
	using namespace std::filesystem;
	using std::ifstream;
	using std::fstream;
	using std::ofstream;
}

using Paths = std::list<fs::path>;

struct PathCache {
	/// Determine where the important system paths and most importantly the config schema are. Must be run before any of the functions below.
	static void pathBootstrap();

	static fs::path getHomeDir();  ///< Get user's home folder.
	static fs::path getConfigDir();  ///< Get user-writable Performous config folder.
	static fs::path getLocaleDir();  ///< Get the system local folder.
};

std::string formatPath(const fs::path& target);

// Make std::filesystem::path formattable.
template <>
struct fmt::formatter<std::filesystem::path>: formatter<std::string_view>
{
	template <typename FormatContext>
	auto format(const std::filesystem::path& path, FormatContext& ctx) const 
	{
		return formatter<std::string_view>::format(formatPath(path), ctx);
	}
};

fs::path findFile(fs::path const& filename);  ///< Look for the specified file in theme and data folders.

Paths listFiles(fs::path const& dir);  ///< List contents of specified folder in theme and data folders (omit duplicates).

struct FsPathHash {
	size_t operator()(const fs::path& path) const noexcept {
		return fs::hash_value(path);
	}
};