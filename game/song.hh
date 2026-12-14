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
	const std::string VOCAL_BACKING = "Vocals backing";
	#if 0 // Here is some dummy gettext calls to populate the dictionary
	_("Guitar") _("Coop guitar") _("Rhythm guitar") _("Bass") _("Drums") _("Vocals")  _("Harmonic 1") _("Harmonic 2") _("Harmonic 3")
	#endif
}


/**
* Represents one song: its metadata (title, artist, BPM, file paths, ...) and, once loaded, its notes.
*
* Loading happens in two phases, tracked by loadStatus:
*   - HEADER: metadata only. Cheap enough to do for every song in the library on startup (see Songs),
*     which is why the constructors and reload() only ever load up to this point.
*   - FULL: metadata + notes, loaded on demand via loadNotes() right before a song is actually sung,
*     since notes can be large and aren't needed just to list a song in the browser.
* PARSERERROR marks a song whose header failed some late validation (e.g. its audio file is missing)
* but that should still show up in the browser (as broken) rather than be silently dropped.
*
* Rust reads and detects the chart, parses the metadata and tracks, resolves
* companion files and normalizes vocal notes. SongParserFactory and ISongParser
* adapters handle character conversion, translation and importing these values
* into the shared song object. INI songs use the companion MIDI reader.
*
* Duration probing lives in song_playback.cc so parser tests can link song.cc
* without the FFmpeg stack.
*/
class Song {
public:
	/// Is the song parsed from the file yet?
	enum class LoadStatus { NONE = 0, HEADER = 1, FULL = 2, PARSERERROR = -1 } loadStatus = LoadStatus::NONE;
	/// status of song
	enum class Type { NONE, TXT, XML, INI, SM } type = Type::NONE;  ///< Set by SongParserFactory once the file format is known.
	library::Chart chart = library::empty_chart();
	fs::path path; ///< path of songfile
	fs::path filename; ///< name of songfile
	fs::path midifilename; ///< name of midi file in FoF format
	using MusicFiles = std::map<std::string, fs::path>;
	MusicFiles music; ///< music files (background, guitar, rhythm/bass, drums, vocals)
	fs::path cover; ///< cd cover
	fs::path background; ///< background image
	fs::path video; ///< video
	std::string collateByTitle;  ///< String for sorting by title, artist
	std::string collateByTitleOnly;  ///< String for sorting by title only
	std::string collateByArtist;  ///< String for sorting by artist, title
	std::string collateByArtistOnly;  ///< String for sorting by artist only
	bool hasBRE = false; ///< is there a Big Rock Ending? (used for drums only)
	std::string b0rked; ///< Is something broken? (so that user can be notified)
	int randomIdx = 0; ///< sorting index used for random order
	std::int64_t mtime = 0; ///< modification time of song file (for cache invalidation)

	// Functions only below this line
	Song(library::Header const& cached, int randomIndex);
	library::Header cacheHeader() const;
	Song(fs::path const& path, fs::path const& filename);  ///< Parse a song file's header from disk via SongParserFactory.
	Song();  ///< Empty, unparsed song; callers populate fields directly (used by tests).

	void reload(bool errorIgnore = true);  ///< Re-run the parser from scratch (e.g. after the file on disk has changed).
	void loadNotes(bool errorIgnore = true);  ///< Load note data (called when entering singing screen, headers preloaded).
	void dropNotes();  ///< Remove note data (when exiting singing screen), to conserve RAM
	std::string str() const;  ///< Return "title by artist" string for UI
	// Get a selected track, or VOCAL_LEAD if not found or the first one if not found
	VocalTrack& getVocalTrack(std::string vocalTrack = TrackName::VOCAL_LEAD);
	VocalTrack& getVocalTrack(unsigned idx = 0);
	double getDurationSeconds();
	bool hasDance() const { return !chart.dance.tracks.empty(); }
	bool hasDrums() const { return chart.band.has(TrackName::DRUMS); }
	bool hasKeyboard() const { return chart.band.has(TrackName::KEYBOARD); }
	bool hasGuitars() const { return chart.band.has_guitars(); }
	bool hasVocals() const { return !chart.vocals.tracks.empty(); }
	bool hasDuet() const { return chart.vocals.tracks.size() > 1; }
	bool hasControllers() const { return !chart.dance.tracks.empty() || !chart.band.parts.empty(); }
	double getPreviewStart();

	bool isBroken() const;
	void setBroken(bool broken = true);

private:
	void collateUpdate();   ///< Rebuild collate variables (used for sorting) from other strings

	bool m_broken = false;
};

/// Thrown by song parsers when there is an error
struct SongParserException: public std::runtime_error {
	/// constructor
	SongParserException(Song& s, std::string const& msg, unsigned int linenum = 1, bool showInGUI = true): runtime_error(msg), m_filename(s.filename), m_linenum(linenum) {
		if (showInGUI) {
			fmt::format_to(std::back_inserter(s.b0rked), fmt::runtime("{}{}"), !s.b0rked.empty() ? "\n" : "", msg);
		}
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
