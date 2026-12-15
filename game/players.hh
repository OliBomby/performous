#pragma once

#include "performous-core/src/profiles.rs.h"

namespace profiles {
	Resources const& resources();
	/// Match display names with the same ICU collator as the song browser.
	void filter(Profiles& players, rust::Str text);
}
