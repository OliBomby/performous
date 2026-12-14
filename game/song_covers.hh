#pragma once

#include "assets.hh"
#include "song.hh"
#include "texture.hh"
#include "performous-core/src/browser.rs.h"

#include <vector>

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
		m_art->clear();
		m_loaded.clear();
		m_singing.reset();
		m_instrument.reset();
		m_dance.reset();
		m_band.reset();
	}

	Texture& load(assets::Name const& path) {
		auto slot = m_art->slot({path.bytes.data(), path.bytes.size()});
		if (slot >= m_loaded.size()) m_loaded.resize(slot + 1);
		auto& texture = m_loaded[slot];
		if (!texture) texture = std::make_unique<Texture>(assets::path(path));
		return *texture;
	}

	Texture& get(Song const& song) {
		using browser::CoverArt;
		switch (browser::cover_art(!song.chart.cover.bytes.empty(), !song.chart.background.bytes.empty(), song.hasDance(),
			song.hasDrums(), !song.chart.band.parts.empty())) {
			case CoverArt::Cover: return load(song.chart.cover);
			case CoverArt::Background: return load(song.chart.background);
			case CoverArt::Dance: return *m_dance;
			case CoverArt::Band: return *m_band;
			case CoverArt::Instrument: return *m_instrument;
			case CoverArt::Singing: return *m_singing;
		}
		throw std::logic_error("Unknown cover type");
	}

private:
	rust::Box<browser::Artwork> m_art = browser::artwork();
	std::vector<std::unique_ptr<Texture>> m_loaded;
	std::unique_ptr<Texture> m_singing, m_instrument, m_band, m_dance;
};
