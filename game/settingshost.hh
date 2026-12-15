#pragma once

#include "rust/cxx.h"

namespace settings {
	struct Item;
	struct BackendName;
	struct Labels {
		virtual ~Labels() = default;
		virtual rust::Vec<std::uint8_t> translate(rust::Slice<std::uint8_t const> key) const = 0;
		virtual rust::String item_count(std::size_t count) const = 0;
		virtual BackendName backend(std::int32_t id) const = 0;
	};
	struct SaveHost {
		virtual ~SaveHost() = default;
		virtual Item& setting(rust::Str name) = 0;
		virtual rust::String language() const = 0;
		virtual void change_language(rust::Str name) = 0;
		virtual void restart_audio() = 0;
	};
}
