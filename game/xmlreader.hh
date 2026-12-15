#pragma once

#include "assets.hh"
#include "unicode.hh"
#include "performous-core/src/xml.rs.h"

struct IcuXmlDecoder final: xml::Decoder {
	rust::String transcode(rust::Slice<std::uint8_t const> bytes, rust::Str encoding) const override {
		std::string_view text(reinterpret_cast<char const*>(bytes.data()), bytes.size());
		return UnicodeUtil::transcode(text, encoding);
	}
};

inline rust::String readXmlText(fs::path const& file) {
	auto path = file.u8string();
	return xml::read_document({reinterpret_cast<std::uint8_t const*>(path.data()), path.size()}, IcuXmlDecoder{});
}
