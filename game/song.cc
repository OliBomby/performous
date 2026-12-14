#include "song.hh"

#include "performous-core/src/library.rs.h"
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
	library::Header h{};
	h.folder = path.u8string();
	h.filename = filename.u8string();
	h.title = title;
	h.artist = artist;
	h.edition = edition;
	h.tags = tags;
	h.version = version;
	h.year = year;
	h.language = language;
	h.creator = creator;
	h.provider = providedBy;
	h.comment = comment;
	h.genre = genre;
	h.cover = cover.u8string();
	h.background = background.u8string();
	h.midi = midifilename.u8string();
	h.video = video.u8string();
	h.start = start;
	h.end = end;
	h.video_gap = videoGap;
	h.preview_start = preview_start;
	for (std::size_t i = 0; i < musicTracks.size(); ++i) {
		auto it = music.find(*musicTracks[i]);
		if (it != music.end()) h.music[i] = it->second.u8string();
	}
	h.has_bpm = !m_bpms.empty();
	if (h.has_bpm) h.bpm = 15.0 / m_bpms.front().step;
	h.vocals = vocalTracks.size();
	h.keyboard = hasKeyboard();
	h.drums = hasDrums();
	h.dance = hasDance();
	h.guitars = hasGuitars();
	h.status = static_cast<int>(loadStatus);
	h.by_title = collateByTitle;
	h.title_only = collateByTitleOnly;
	h.by_artist = collateByArtist;
	h.artist_only = collateByArtistOnly;
	h.mtime = mtime;
	return h;
}

Song::Song(library::Header const& h, int randomIndex):
  dummyVocal(TrackName::VOCAL_LEAD), randomIdx(randomIndex) {
	path = fs::u8path(std::string(h.folder));
	filename = fs::u8path(std::string(h.filename));
	mtime = h.mtime;
	artist = std::string(h.artist);
	title = std::string(h.title);
	language = std::string(h.language);
	tags = std::string(h.tags);
	version = std::string(h.version);
	edition = std::string(h.edition);
	creator = std::string(h.creator);
	providedBy = std::string(h.provider);
	comment = std::string(h.comment);
	genre = std::string(h.genre);
	cover = fs::u8path(std::string(h.cover));
	background = fs::u8path(std::string(h.background));
	video = fs::u8path(std::string(h.video));
	midifilename = fs::u8path(std::string(h.midi));
	videoGap = h.video_gap;
	start = h.start;
	end = h.end;
	year = h.year;
	preview_start = h.preview_start;
	m_duration = h.duration;
	for (std::size_t i = 0; i < musicTracks.size(); ++i)
		music[*musicTracks[i]] = fs::u8path(std::string(h.music[i]));
	loadStatus = static_cast<LoadStatus>(h.status);
	for (std::size_t i = 0; i < h.vocals; ++i) {
		std::string track = "DummyTrack" + std::to_string(i);
		insertVocalTrack(track, VocalTrack(track));
	}

	if (h.keyboard) {
		instrumentTracks.insert(make_pair(TrackName::KEYBOARD, InstrumentTrack(TrackName::KEYBOARD)));
	}

	if (h.drums) {
		instrumentTracks.insert(make_pair(TrackName::DRUMS, InstrumentTrack(TrackName::DRUMS)));
		instrumentTracks.insert(make_pair(TrackName::DRUMS_SNARE, InstrumentTrack(TrackName::DRUMS_SNARE)));
		instrumentTracks.insert(make_pair(TrackName::DRUMS_CYMBALS, InstrumentTrack(TrackName::DRUMS_CYMBALS)));
		instrumentTracks.insert(make_pair(TrackName::DRUMS_TOMS, InstrumentTrack(TrackName::DRUMS_TOMS)));
	}
	if (h.dance) {
		DanceDifficultyMap danceDifficultyMap;
		danceTracks.insert(std::make_pair("dance-single", danceDifficultyMap));
	}
	if (h.guitars) {
		instrumentTracks.insert(std::make_pair(TrackName::GUITAR, InstrumentTrack(TrackName::GUITAR)));
	}
	if (h.has_bpm) {
		m_bpms.push_back(BPM(0, 0, static_cast<float>(h.bpm)));
	}
	collateUpdate();
}

// These three call sites all follow the same pattern: build a fresh SongParserFactory, ask it for a
// parser (it reads/sniffs song.filename and picks TxtSongParser/IniSongParser/XmlSongParser/SmSongParser),
// then call parse() once. A new parser instance is created every time rather than kept around, so no
// per-format state (e.g. a TXT song's GAP) can leak between calls or between unrelated songs.
Song::Song(fs::path const& path, fs::path const& filename):
  dummyVocal(TrackName::VOCAL_LEAD), path(path), filename(filename), randomIdx(rand())
{
	if (fs::is_regular_file(path)) {
		mtime = static_cast<int64_t>(fs::last_write_time(path).time_since_epoch().count());  // .count() can return __int128
	}
	SongParserFactory().create(*this)->parse(*this);
	collateUpdate();
}

Song::Song()
: dummyVocal(TrackName::VOCAL_LEAD), randomIdx(rand()) {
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
	for (auto& trk : vocalTracks) trk.second.notes.clear();
	for (auto& trk : instrumentTracks) trk.second.nm.clear();
	for (auto& trk : danceTracks) trk.second.clear();
	b0rked.clear();
	loadStatus = LoadStatus::HEADER;
}

void Song::collateUpdate() {
	songMetadata collateInfo{ {"artist", artist}, {"title", title} };
	UnicodeUtil::collate(collateInfo);

	collateByTitle = collateInfo["title"] + "__" + collateInfo["artist"] + "__" + filename.string();
	collateByTitleOnly = collateInfo["title"];

	collateByArtist = collateInfo["artist"] + "__" + collateInfo["title"] + "__" + filename.string();
	collateByArtistOnly = collateInfo["artist"];
}

bool Song::getNextSection(double pos, SongSection& section) {
	for (auto& sect : songsections) {
		if (sect.begin > pos) {
			section = sect;
			return true;
		}
	}
	// returning false here will jump forward 5s (see screen_sing.cc)
	return false;
}

bool Song::getPrevSection(double pos, SongSection& section) {
	for (auto it = songsections.rbegin(); it != songsections.rend(); ++it) {
		// subtract 1 second so we can jump across a section
		if (it->begin < pos - 1.0) {
			section = *it;
			return true;
		}
	}
	// returning false here will jump backwards by 5s (see screen_sing.cc)
	return false;
}

bool Song::isBroken() const {
	return m_broken;
}

void Song::setBroken(bool broken) {
	m_broken = broken;
}

void Song::insertVocalTrack(std::string vocalTrack, VocalTrack track) {
	eraseVocalTrack(vocalTrack);
	vocalTracks.emplace(std::move(vocalTrack), std::move(track));
}

void Song::eraseVocalTrack(std::string vocalTrack) {
	vocalTracks.erase(vocalTrack);
}

VocalTrack& Song::getVocalTrack(std::string vocalTrack) {
	VocalTracks::iterator it = vocalTracks.find(vocalTrack);
	if (it != vocalTracks.end()) {
		return it->second;
	}
	else {
		it = vocalTracks.find(TrackName::VOCAL_LEAD);
		if (it != vocalTracks.end()) return it->second;
		else if (!vocalTracks.empty()) return vocalTracks.begin()->second;
		else return dummyVocal;
	}
}

VocalTrack& Song::getVocalTrack(unsigned idx) {
	if (idx >= static_cast<unsigned>(vocalTracks.size())) {
		return dummyVocal;
	}
	else {
		VocalTracks::iterator it = vocalTracks.begin();
		std::advance(it, idx);
		return it->second;
	}
}

std::string Song::str() const { return title + "  by  " + artist; }

std::string Song::strFull() const {
	return fmt::format(
		"{}\n"
		"{}\n"
		"{}\n"
		"{}\n"
		"{}",
		title, artist, genre, edition, path
	);
}

std::vector<std::string> Song::getVocalTrackNames() const {
	std::vector<std::string> result;
	for (auto const& kv : vocalTracks) result.push_back(kv.first);
	return result;
}
