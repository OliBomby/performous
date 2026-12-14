#pragma once

#include "performous-core/src/dance.rs.h"
#include <algorithm>

namespace dance {
	/// The original platform sort decides which simultaneous note is hit first.
	inline rust::Vec<Step> ordered_steps(charts::Steps const& notes) {
		auto steps = playable(notes);
		std::sort(steps.begin(), steps.end(), [](auto const& a, auto const& b) { return a.end < b.end; });
		return steps;
	}
}
