#pragma once

#include "rust/cxx.h"

namespace settings {
	struct Item;
	struct SaveHost {
		virtual ~SaveHost() = default;
		virtual Item& setting(rust::Str name) = 0;
		virtual rust::String language() const = 0;
		virtual void change_language(rust::Str name) = 0;
		virtual void restart_audio() = 0;
	};
}
