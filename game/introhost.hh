#pragma once

#include "rust/cxx.h"
#include <array>
#include <cstddef>
#include <cstdint>

namespace settings { struct Item; }

namespace menus {
	struct Preferences {
		virtual ~Preferences() = default;
		virtual settings::Item& item(rust::Str binding) = 0;
		virtual rust::String display(rust::Str binding) const = 0;
		virtual void language(rust::Str binding) = 0;
		virtual void reset_shaders() = 0;
		virtual void save(bool system) = 0;
		virtual void reset_paths(bool system) = 0;
		virtual void pause() = 0;
		virtual void activate(rust::Str name) = 0;
		virtual void finish() = 0;
	};
}
