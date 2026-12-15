#pragma once

#include "rust/cxx.h"
#include <array>
#include <cstddef>
#include <cstdint>

namespace settings { struct Item; struct Labels; }

namespace menus {
	struct Preferences {
		virtual ~Preferences() = default;
		virtual settings::Item& item(rust::Str binding) = 0;
		virtual settings::Labels const& labels() const noexcept = 0;
		virtual void language(rust::Str name) = 0;
		virtual void reset_shaders() = 0;
		virtual void save(bool system) = 0;
		virtual void pause() = 0;
		virtual void activate(rust::Str name) = 0;
		virtual void finish() = 0;
	};
}
