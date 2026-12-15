#pragma once

#include "assets.hh"
#include "unicode.hh"
#include "performous-core/src/xml.rs.h"

struct IcuXmlDecoder final: xml::Decoder {
	rust::Vec<std::uint8_t> display_path(rust::Slice<std::uint8_t const> filename) const override {
		auto name = formatPath(assets::path(filename));
		rust::Vec<std::uint8_t> result;
		result.reserve(name.size());
		for (auto byte: name) result.push_back(static_cast<std::uint8_t>(byte));
		return result;
	}

	rust::String transcode(rust::Slice<std::uint8_t const> bytes, rust::Str encoding) const override {
		std::string_view text(reinterpret_cast<char const*>(bytes.data()), bytes.size());
		std::string converted;
		Converter(std::string(encoding)).convertToUTF16(text).toUTF8String(converted);
		return converted;
	}
};

inline rust::String readXmlText(fs::path const& file) {
	auto path = file.u8string();
	return xml::read_document({reinterpret_cast<std::uint8_t const*>(path.data()), path.size()}, IcuXmlDecoder{});
}
