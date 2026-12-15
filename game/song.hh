#pragma once

#include "fs.hh"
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

namespace TrackName {
	const std::string BGMUSIC = "background";
	const std::string INSTRUMENTAL = "Instrumental";
	const std::string PREVIEW = "Preview";
	const std::string GUITAR = "Guitar";
	const std::string GUITAR_COOP = "Coop guitar";
	const std::string GUITAR_RHYTHM = "Rhythm guitar";
	const std::string BASS = "Bass";
	const std::string KEYBOARD = "Keyboard";
	const std::string DRUMS = "Drums";
	const std::string DRUMS_SNARE = "Drums snare";
	const std::string DRUMS_CYMBALS = "Drums cymbals";
	const std::string DRUMS_TOMS = "Drums toms";
	const std::string VOCAL_LEAD = "Vocals";
	const std::string DUET_BOTH = "Both singers";
	const std::string VOCAL_BACKING = "Vocals backing";
	#if 0 // Here is some dummy gettext calls to populate the dictionary
	_("Guitar") _("Coop guitar") _("Rhythm guitar") _("Bass") _("Drums") _("Vocals")  _("Harmonic 1") _("Harmonic 2") _("Harmonic 3")
	#endif
}


/**
* Represents one song: its metadata (title, artist, BPM, file paths, ...) and, once loaded, its notes.
*
* Loading happens in two phases, tracked by chart.status:
*   - Header: metadata only. Cheap enough to do for every song in the library on startup (see Songs),
*     which is why the constructors and reload() only ever load up to this point.
*   - Full: metadata + notes, loaded on demand via loadNotes() right before a song is actually sung,
*     since notes can be large and aren't needed just to list a song in the browser.
* ParserError marks a song whose header failed some late validation (e.g. its audio file is missing)
* but that should still show up in the browser (as broken) rather than be silently dropped.
*
* Rust identifies the source, runs both passes and imports the notes.
* The native adapter supplies localized labels, charset conversion and logging.
*/
class Song {
public:
	library::Chart chart;
	void setSource(fs::path const& folder, fs::path const& filename = {});
	fs::path filename() const;
#ifdef _WIN32
	fs::path const& folder() const { return m_nativeFolder; }
#else
	fs::path folder() const;
#endif
	Song(library::Header const& cached, int randomIndex);
	Song(fs::path const& path, fs::path const& filename);  ///< Parse a song file's header from disk.
	Song();  ///< Empty, unparsed song; callers populate fields directly (used by tests).

	library::Source readChart();
	void parseChart(charts::Format format, std::string_view bytes);
	void parseChart() { load(library::LoadPass::Parse, false); }
	void reload(bool errorIgnore = true) { load(library::LoadPass::Reload, errorIgnore); }  ///< Re-run the parser from scratch (e.g. after the file on disk has changed).
	void loadNotes(bool errorIgnore = true) { load(library::LoadPass::Notes, errorIgnore); }  ///< Load note data (called when entering singing screen, headers preloaded).
	void dropNotes() { chart.drop_notes(); }  ///< Remove note data (when exiting singing screen), to conserve RAM
	std::string str() const;  ///< Return "title by artist" string for UI
	// Get a selected track, or VOCAL_LEAD if not found or the first one if not found
	VocalTrack& getVocalTrack(std::string vocalTrack = TrackName::VOCAL_LEAD);
	VocalTrack& getVocalTrack(unsigned idx = 0);
	double getDurationSeconds() { return chart.duration_seconds(); }
	bool hasDance() const { return !chart.dance.tracks.empty(); }
	bool hasDrums() const { return chart.band.has(TrackName::DRUMS); }
	bool hasKeyboard() const { return chart.band.has(TrackName::KEYBOARD); }
	bool hasGuitars() const { return chart.band.has_guitars(); }
	bool hasVocals() const { return !chart.vocals.tracks.empty(); }
	bool hasDuet() const { return chart.vocals.tracks.size() > 1; }
	bool hasControllers() const { return chart.has_controllers(); }

private:
#ifdef _WIN32
	// Preserve std::filesystem's drive and separator comparisons without
	// converting the same path to UTF-16 for every sort comparison.
	fs::path m_nativeFolder;
#endif
	void load(library::LoadPass pass, bool ignore);
	void collateUpdate();   ///< Rebuild collate variables (used for sorting) from other strings
};

/// Thrown by song parsers when there is an error
struct SongParserException: public std::runtime_error {
	/// constructor
	SongParserException(Song& s, std::string const& msg, unsigned int linenum = 1, bool showInGUI = true): runtime_error(msg), m_filename(s.filename()), m_linenum(linenum) {
		if (showInGUI) s.chart.add_warning(msg);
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
