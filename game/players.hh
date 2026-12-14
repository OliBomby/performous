#pragma once

#include "performous-core/src/profiles.rs.h"

namespace profiles {
	/// Resolve the saved picture names against the active theme and user paths.
	void load(Profiles& players, rust::Vec<saved::Player> records);
	/// Match display names with the same ICU collator as the song browser.
	void filter(Profiles& players, rust::Str text);
}
