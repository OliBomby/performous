#pragma once

#include <cstddef>
#include "player.hh"
#include "animvalue.hh"
#include "performous-core/src/database.rs.h"
#include "performous-core/src/profiles.rs.h"

#include <map>
#include <optional>
#include <stdexcept>
#include <string>

struct PlayersException: public std::runtime_error {
	using std::runtime_error::runtime_error;
};

/// Saved profiles and the filtered player picker on the score screen.
class Players {
public:
	Players(const Players&) = delete;
	Players& operator=(const Players&) = delete;
	Players() = default;

	void load(rust::Vec<saved::Player> players);
	void save(saved::Records& records) const;
	void update();
	std::optional<PlayerId> lookup(std::string const& name) const;
	std::optional<std::string> lookup(PlayerId const& id) const;
	void addPlayer(std::string const& name, std::string const& picture = "", std::optional<PlayerId> id = std::nullopt);
	PlayerItem operator[](std::ptrdiff_t pos) const;
	unsigned count() const { return static_cast<unsigned>(m_profiles->count()); }
	bool isEmpty() const { return count() == 0; }
	void advance(std::ptrdiff_t diff);
	std::optional<PlayerId> currentId() const { return static_cast<PlayerId>(m_profiles->selection()); }
	double currentPosition() const { return static_cast<double>(m_profiles->selection()); }
	PlayerItem current() const { return (*this)[static_cast<std::ptrdiff_t>(m_profiles->selection())]; }
	void setFilter(std::string const& filter);

private:
	void filter_internal();
	void resolvePicture(profiles::Profile const& player);
	rust::Box<profiles::Profiles> m_profiles = profiles::new_profiles();
	std::map<PlayerId, fs::path> m_picturePaths;
	std::string m_filter;
};
