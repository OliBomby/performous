#pragma once

#include "platform.hh"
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

	void load(saved::Records const& records);
	void save(saved::Records& records) const;
	void update();
	std::optional<PlayerId> lookup(std::string const& name) const;
	std::optional<std::string> lookup(PlayerId const& id) const;
	void addPlayer(std::string const& name, std::string const& picture = "", std::optional<PlayerId> id = std::nullopt);
	PlayerItem operator[](ssize_t pos) const;
	unsigned count() const { return static_cast<unsigned>(m_profiles->count()); }
	bool isEmpty() const { return count() == 0; }
	void advance(std::ptrdiff_t diff);
	std::optional<PlayerId> currentId() const { return static_cast<PlayerId>(m_profiles->selection()); }
	double currentPosition() { return math_cover.getValue(); }
	double currentVelocity() const { return math_cover.getVelocity(); }
	void setAnimMargins(double left, double right) { math_cover.setMargins(left, right); }
	PlayerItem current() const { return (*this)[static_cast<ssize_t>(m_profiles->selection())]; }
	void setFilter(std::string const& filter);

private:
	void filter_internal();
	rust::Box<profiles::Profiles> m_profiles = profiles::new_profiles();
	std::map<PlayerId, fs::path> m_picturePaths;
	std::string m_filter;
	AnimAcceleration math_cover;
};
