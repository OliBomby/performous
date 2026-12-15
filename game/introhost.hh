#pragma once

#include "rust/cxx.h"
#include <array>
#include <cstddef>
#include <cstdint>

namespace settings { struct Item; }
namespace menus {
	struct Row;
	struct IntroLabels {
		virtual ~IntroLabels() = default;
		virtual rust::Vec<std::uint8_t> formatted(settings::Item const&) const = 0;
	};
}

namespace settings { struct Control; }
namespace menus {
	struct Location;
	struct FolderHost {
		using Bytes = rust::Slice<std::uint8_t const>;
		virtual ~FolderHost() = default;
		virtual Location location(Bytes path) const = 0;
		virtual rust::String display_name(Bytes path) const = 0;
		virtual void warning(Bytes path, rust::Str message, bool display) const = 0;
		virtual settings::Control& folders() = 0;
		virtual bool hidden() const = 0;
		virtual void show_hidden(bool enabled) = 0;
		virtual void pause() = 0;
		virtual void intro() = 0;
		virtual void selected(rust::Str name) const = 0;
		virtual void background(float height) = 0;
		virtual void highlight(float x, float y) = 0;
		virtual void title(Row const&, rust::Str name, float x, float alpha) = 0;
		virtual void comment(rust::Str text) = 0;
	};
}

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
