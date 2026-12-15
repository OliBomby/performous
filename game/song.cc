#include "song.hh"

#include "assets.hh"
#include "unicode.hh"

#include <cstdlib>

void Song::setSource(fs::path const& folder, fs::path const& filename) {
	chart.set_source(assets::bytes(folder.u8string()), assets::bytes(filename.u8string()));
#ifdef _WIN32
	m_nativeFolder = folder;
#endif
}

fs::path Song::filename() const { return assets::path({chart.filename.data(), chart.filename.size()}); }
#ifndef _WIN32
fs::path Song::folder() const { return assets::path({chart.folder.data(), chart.folder.size()}); }
#endif

Song::Song(library::Header const& h, int randomIndex):
  chart(h.restore(randomIndex)) {
#ifdef _WIN32
	m_nativeFolder = fs::u8path(std::string(h.folder));
#endif
	collateUpdate();
}

Song::Song(fs::path const& path, fs::path const& filename):
  chart(library::empty_chart(std::rand()))
{
	setSource(path, filename);
	if (fs::is_regular_file(path)) {
		chart.mtime = static_cast<int64_t>(fs::last_write_time(path).time_since_epoch().count());  // .count() can return __int128
	}
	parseChart();
	collateUpdate();
}

Song::Song()
: chart(library::empty_chart(std::rand())) {
}

void Song::reload(bool errorIgnore) {
	try {
		*this = Song(folder(), filename());
		parseChart();
		collateUpdate();
	} catch (...) {
		if (!errorIgnore)
			throw;
	}
}

// Parses the notes on top of an already-loaded header; a no-op if they're
// already loaded. Called when entering the sing screen, since notes aren't needed just to browse songs.
void Song::loadNotes(bool errorIgnore) {
	if (chart.status == library::LoadStatus::Full)
		return;
	try {
		parseChart();
	} catch (...) {
		if (!errorIgnore) throw;
	}
}

void Song::dropNotes() {
	chart.drop_notes();
}

void Song::collateUpdate() {
	auto [artist, title] = UnicodeUtil::collate({chart.info.artist.data(), chart.info.artist.size()},
		{chart.info.title.data(), chart.info.title.size()});
#ifdef _WIN32
	chart.collate(assets::bytes(artist), assets::bytes(title), assets::bytes(filename().string()));
#else
	chart.collate(assets::bytes(artist), assets::bytes(title), {chart.filename.data(), chart.filename.size()});
#endif
}

VocalTrack& Song::getVocalTrack(std::string vocalTrack) {
	return chart.vocals.at_index(chart.vocals.resolve(vocalTrack));
}

VocalTrack& Song::getVocalTrack(unsigned idx) {
	return chart.vocals.at_index(idx);
}

std::string Song::str() const { return std::string(chart.info.description()); }
