#pragma once

#include "song.hh"
#include "texture.hh"
#include "performous-core/src/browser.rs.h"

#include <unordered_map>

// Each screen keeps its original texture lifetime and reload order.
class SongCovers {
public:
	void reload() {
		m_singing = std::make_unique<Texture>(findFile("no_cover.svg"));
		m_instrument = std::make_unique<Texture>(findFile("instrument_cover.svg"));
		m_band = std::make_unique<Texture>(findFile("band_cover.svg"));
		m_dance = std::make_unique<Texture>(findFile("dance_cover.svg"));
	}

	void clear() {
		m_loaded.clear();
		m_singing.reset();
		m_instrument.reset();
		m_dance.reset();
		m_band.reset();
	}

	Texture& load(fs::path const& path) {
		auto it = m_loaded.find(path);
		if (it == m_loaded.end()) it = m_loaded.emplace(path, std::make_unique<Texture>(path)).first;
		return *it->second;
	}

	Texture& get(Song const& song) {
		using browser::CoverArt;
		switch (browser::cover_art(!song.cover.empty(), !song.background.empty(), song.hasDance(),
			song.hasDrums(), !song.instrumentTracks.parts.empty())) {
			case CoverArt::Cover: return load(song.cover);
			case CoverArt::Background: return load(song.background);
			case CoverArt::Dance: return *m_dance;
			case CoverArt::Band: return *m_band;
			case CoverArt::Instrument: return *m_instrument;
			case CoverArt::Singing: return *m_singing;
		}
		throw std::logic_error("Unknown cover type");
	}

private:
	std::unordered_map<fs::path, std::unique_ptr<Texture>, FsPathHash> m_loaded;
	std::unique_ptr<Texture> m_singing, m_instrument, m_band, m_dance;
};
