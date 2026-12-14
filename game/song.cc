#include "song.hh"

#include "log.hh"
#include "songparserfactory.hh"
#include "unicode.hh"
#include "util.hh"

#include <algorithm>
#include <limits>
#include <optional>

namespace {
	// Keep in sync with MUSIC in src/library/cache.rs.
	std::array<std::string const*, 14> const musicTracks = {
		&TrackName::BGMUSIC, &TrackName::INSTRUMENTAL, &TrackName::VOCAL_LEAD, &TrackName::VOCAL_BACKING,
		&TrackName::PREVIEW, &TrackName::GUITAR, &TrackName::BASS, &TrackName::DRUMS,
		&TrackName::DRUMS_SNARE, &TrackName::DRUMS_CYMBALS, &TrackName::DRUMS_TOMS,
		&TrackName::KEYBOARD, &TrackName::GUITAR_COOP, &TrackName::GUITAR_RHYTHM
	};
}

library::Header Song::cacheHeader() const {
	auto h = chart.cache_header(static_cast<int>(loadStatus), mtime);
	h.folder = path.u8string();
	h.filename = filename.u8string();
	h.cover = cover.u8string();
	h.background = background.u8string();
	h.midi = midifilename.u8string();
	h.video = video.u8string();
	for (std::size_t i = 0; i < musicTracks.size(); ++i) {
		auto it = music.find(*musicTracks[i]);
		if (it != music.end()) h.music[i] = it->second.u8string();
	}
	h.by_title = collateByTitle;
	h.title_only = collateByTitleOnly;
	h.by_artist = collateByArtist;
	h.artist_only = collateByArtistOnly;
	return h;
}

Song::Song(library::Header const& h, int randomIndex):
  chart(h.restore()), randomIdx(randomIndex) {
	path = fs::u8path(std::string(h.folder));
	filename = fs::u8path(std::string(h.filename));
	mtime = h.mtime;
	cover = fs::u8path(std::string(h.cover));
	background = fs::u8path(std::string(h.background));
	video = fs::u8path(std::string(h.video));
	midifilename = fs::u8path(std::string(h.midi));
	for (std::size_t i = 0; i < musicTracks.size(); ++i)
		music[*musicTracks[i]] = fs::u8path(std::string(h.music[i]));
	loadStatus = static_cast<LoadStatus>(h.status);
	collateUpdate();
}

// These three call sites all follow the same pattern: build a fresh SongParserFactory, ask it for a
// parser (it reads/sniffs song.filename and picks TxtSongParser/IniSongParser/XmlSongParser/SmSongParser),
// then call parse() once. A new parser instance is created every time rather than kept around, so no
// per-format state (e.g. a TXT song's GAP) can leak between calls or between unrelated songs.
Song::Song(fs::path const& path, fs::path const& filename):
  path(path), filename(filename), randomIdx(rand())
{
	if (fs::is_regular_file(path)) {
		mtime = static_cast<int64_t>(fs::last_write_time(path).time_since_epoch().count());  // .count() can return __int128
	}
	SongParserFactory().create(*this)->parse(*this);
	collateUpdate();
}

Song::Song()
: randomIdx(rand()) {
}

void Song::reload(bool errorIgnore) {
	try {
		*this = Song(path, filename);
		SongParserFactory().create(*this)->parse(*this);
		collateUpdate();
	} catch (...) {
		if (!errorIgnore)
			throw;
	}
}

// Parses the notes on top of an already-loaded header (loadStatus == HEADER); a no-op if they're
// already loaded. Called when entering the sing screen, since notes aren't needed just to browse songs.
void Song::loadNotes(bool errorIgnore) {
	if (loadStatus == LoadStatus::FULL)
		return;
	try {
		SongParserFactory().create(*this)->parse(*this);
	} catch (...) {
		if (!errorIgnore) throw;
	}
}

void Song::dropNotes() {
	chart.drop_notes();
	b0rked.clear();
	loadStatus = LoadStatus::HEADER;
}

void Song::collateUpdate() {
	songMetadata collateInfo{ {"artist", std::string(chart.info.artist)}, {"title", std::string(chart.info.title)} };
	UnicodeUtil::collate(collateInfo);

	collateByTitle = collateInfo["title"] + "__" + collateInfo["artist"] + "__" + filename.string();
	collateByTitleOnly = collateInfo["title"];

	collateByArtist = collateInfo["artist"] + "__" + collateInfo["title"] + "__" + filename.string();
	collateByArtistOnly = collateInfo["artist"];
}

bool Song::isBroken() const {
	return m_broken;
}

void Song::setBroken(bool broken) {
	m_broken = broken;
}

VocalTrack& Song::getVocalTrack(std::string vocalTrack) {
	return chart.vocals.at_index(chart.vocals.resolve(vocalTrack));
}

VocalTrack& Song::getVocalTrack(unsigned idx) {
	return chart.vocals.at_index(idx);
}

std::string Song::str() const { return std::string(chart.info.description()); }
