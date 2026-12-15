#include "song.hh"

#include "assets.hh"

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
  Song(h.restore_chart(randomIndex, locale())) {}

Song::Song(library::Chart&& data): chart(std::move(data)) {
#ifdef _WIN32
	m_nativeFolder = assets::path({chart.folder.data(), chart.folder.size()});
#endif
}

Song::Song(fs::path const& path, fs::path const& filename):
  chart(library::empty_chart(std::rand()))
{
	setSource(path, filename);
	load(library::LoadPass::Header, false);
}

Song::Song()
: chart(library::empty_chart(std::rand())) {
}

VocalTrack& Song::getVocalTrack(std::string vocalTrack) {
	return chart.vocals.at_index(chart.vocals.resolve(vocalTrack));
}

VocalTrack& Song::getVocalTrack(unsigned idx) {
	return chart.vocals.at_index(idx);
}

std::string Song::str() const { return std::string(chart.info.description()); }
