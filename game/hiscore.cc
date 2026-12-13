#include "hiscore.hh"

#include "configuration.hh"
#include "libxml++.hh"
#include "rust/cxx.h"

#include <stdexcept>

namespace {
	template <typename Indices>
	Hiscore::HiscoreVector collect(highscores::History const& history, Indices const& indices) {
		auto entries = history.entries();
		Hiscore::HiscoreVector scores;
		scores.reserve(indices.size());
		for (auto i: indices) {
			auto const& e = entries.at(i);
			scores.emplace_back(e.score, e.player, e.song, e.level,
				std::string(e.track), std::chrono::seconds(e.timestamp));
		}
		return scores;
	}
}

bool Hiscore::reachedHiscore(unsigned score, SongId songid, unsigned short level, std::string const& track) const {
	try {
		return m_hiscore->qualifies(score, songid, level, track, config["game/highscore_minimum"].ui());
	} catch (rust::Error const& e) {
		throw std::logic_error(e.what());
	}
}

void Hiscore::addHiscore(unsigned score, const PlayerId& playerid, SongId songid, unsigned short level, std::string const& track) {
	addHiscore({score, playerid, songid, level, track});
}

void Hiscore::addHiscore(HiscoreItem&& item) {
	try {
		m_hiscore->insert({item.score, item.playerid, item.songid, item.level, rust::String(item.track),
			item.unixtime.count()}, config["game/highscore_minimum"].ui());
	} catch (rust::Error const& e) {
		if (item.track.empty()) throw std::runtime_error(e.what());
		throw std::logic_error(e.what());
	}
}

Hiscore::HiscoreVector Hiscore::queryHiscore(std::optional<PlayerId> playerid, std::optional<SongId> songid, std::string const& track, std::optional<unsigned> max) const {
	highscores::Filter filter{currentLevel(), playerid.has_value(), playerid.value_or(0),
		songid.has_value(), songid.value_or(0), max.value_or(0)};
	return collect(*m_hiscore, m_hiscore->query(filter, track));
}

bool Hiscore::hasHiscore(const SongId& songid) const {
	return !m_hiscore->for_song(songid, currentLevel()).empty();
}

unsigned Hiscore::getHiscore(SongId songid) const {
	return m_hiscore->top(songid, currentLevel());
}

std::vector<HiscoreItem> Hiscore::getHiscores(SongId songid) const {
	return collect(*m_hiscore, m_hiscore->for_song(songid, currentLevel()));
}

void Hiscore::load(xmlpp::NodeSet const& nodes) {
	for (auto const& n: nodes) {
		xmlpp::Element& element = dynamic_cast<xmlpp::Element&>(*n);
		xmlpp::Attribute* a_playerid = element.get_attribute("playerid");
		if (!a_playerid) {
			throw std::runtime_error("Attribute playerid not found");
		}
		xmlpp::Attribute* a_songid = element.get_attribute("songid");
		if (!a_songid) {
			throw std::runtime_error("Attribute songid not found");
		}
		xmlpp::Attribute* a_track = element.get_attribute("track");
		xmlpp::Attribute* a_level = element.get_attribute("level");
		xmlpp::Attribute* a_time = element.get_attribute("unixtime");

		PlayerId playerid = stou(a_playerid->get_value());
		SongId songid = stou(a_songid->get_value());
		unsigned short level = 0;
		if (a_level) {
			level = static_cast<unsigned short>(stou(a_level->get_value()));
		}

		auto tn = xmlpp::get_first_child_text(element);
		if (!tn) {
			throw std::runtime_error("Score not found");
		}

		unsigned score = stou(tn->get_content());
		auto unixtime = std::chrono::seconds{};

		if(a_time) {
			unixtime = std::chrono::seconds(stou(a_time->get_value()));
		}

		addHiscore({score, playerid, songid, level, a_track ? a_track->get_value() : "vocals", unixtime});
	}
}

void Hiscore::save(xmlpp::Element *hiscores) {
	auto entries = m_hiscore->entries();
	for (auto i: m_hiscore->sorted()) {
		auto const& h = entries.at(i);
		xmlpp::Element* hiscore = xmlpp::add_child_element(hiscores, "hiscore");
		hiscore->set_attribute("playerid", std::to_string(h.player));
		hiscore->set_attribute("songid", std::to_string(h.song));
		hiscore->set_attribute("track", std::string(h.track));
		hiscore->set_attribute("level", std::to_string(h.level));
		hiscore->set_attribute("unixtime", std::to_string(h.timestamp));
		hiscore->add_child_text(std::to_string(h.score));
	}
}

unsigned short Hiscore::currentLevel() const {
	return config["game/difficulty"].ui();
}
