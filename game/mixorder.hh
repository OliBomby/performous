#pragma once

#include "rust/cxx.h"
#include "performous-core/src/library.rs.h"
#include <memory>
#include <string>
#include <unordered_map>
#include <unordered_set>

namespace playback {
	// Floating point summation must follow the platform STL's traversal.
	// Keep only the names here. All sources and lifetimes belong to Rust.
	inline rust::Vec<std::size_t> native_order(library::Music const& files) {
		std::unordered_map<std::string, std::size_t> tracks;
		for (std::size_t i = 0; i < files.stems.size(); ++i)
			if (!files.stems[i].file.empty()) tracks.emplace(std::string(files.stems[i].name), i);
		rust::Vec<std::size_t> indices;
		indices.reserve(tracks.size());
		for (auto const& track: tracks) indices.push_back(track.second);
		return indices;
	}

	class SampleOrder {
		std::unordered_set<std::string> names;
	public:
		rust::Vec<rust::String> insert(rust::Str name) {
			rust::Vec<rust::String> order;
			if (!names.emplace(name.data(), name.size()).second) return order;
			order.reserve(names.size());
			for (auto const& key: names) order.emplace_back(key);
			return order;
		}
		void erase(rust::Str name) { names.erase(std::string(name)); }
	};

	inline std::unique_ptr<SampleOrder> sample_order() { return std::make_unique<SampleOrder>(); }
}
