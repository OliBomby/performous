#pragma once

#include "fs.hh"
#include "song_fwd.hh"
#include "i18n.hh"
#include "log.hh"
#include "notes.hh"
#include "performous-core/src/library.rs.h"
#include "util.hh"

#include <cstdint>
#include <memory>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

// Render borrowed UTF-8 directly. Rust strings need no temporary C string
// or heap allocation for a frame label or a parser diagnostic.
template <>
struct fmt::formatter<rust::String>: formatter<std::string_view> {
	template <typename FormatContext>
	auto format(rust::String const& value, FormatContext& ctx) const {
		return formatter<std::string_view>::format({value.data(), value.size()}, ctx);
	}
};

#if 0 // Translation keys used by Rust track selection
_("Guitar") _("Coop guitar") _("Rhythm guitar") _("Bass") _("Drums") _("Vocals") _("Harmonic 1") _("Harmonic 2") _("Harmonic 3")
#endif

// Song is the Rust chart. Native readers only need filesystem, locale
// and exception adapters while the remaining screens use C++.
fs::path songFilename(Song const& song);
fs::path songFolder(Song const& song);
library::ChartText const& chartLocale() noexcept;
void loadSong(Song& song, library::LoadPass pass, bool ignore = true);

/// Thrown by song parsers when there is an error
struct SongParserException: public std::runtime_error {
	/// constructor
	SongParserException(Song& s, std::string const& msg, unsigned int linenum = 1, bool showInGUI = true): runtime_error(msg), m_filename(songFilename(s)), m_linenum(linenum) {
		if (showInGUI) s.add_warning(msg);
	}
	~SongParserException() noexcept = default;
	fs::path const& file() const { return m_filename; } ///< file in which the error occured
	unsigned int line() const { return m_linenum; } ///< line in which the error occured
private:
	fs::path m_filename;
	unsigned int m_linenum;
};

using SongPtr = std::shared_ptr<Song>;

template <>
struct fmt::formatter<SongParserException>: formatter<std::string_view> {
	// Format function
	template <typename FormatContext>
	auto format(const SongParserException& e, FormatContext& ctx) const{
		std::string ret{fmt::format("Error parsing songfile={}", e.file())};
		if (e.line()) fmt::format_to(std::back_inserter(ret), ", line={}", e.line());
		fmt::format_to(std::back_inserter(ret), ":\n{}{}", SpdLogger::newLineDec, e.what());

		// Write the scancode name to the output
		return formatter<std::string_view>::format(ret, ctx);
	}
};
