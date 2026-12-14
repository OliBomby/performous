#pragma once

#include "fs.hh"
#include "unicode.hh"
#include "performous-core/src/charts.rs.h"
#include "performous-core/src/database.rs.h"
#include "rust/cxx.h"

inline std::string readXmlText(fs::path const& file) {
	auto path = file.u8string();
	auto bytes = saved::read_xml({reinterpret_cast<std::uint8_t const*>(path.data()), path.size()});
	std::string_view text(reinterpret_cast<char const*>(bytes.data()), bytes.size());
	auto encoding = charts::xml_encoding({bytes.data(), bytes.size()});
	if (encoding.empty()) return std::string(text);
	std::string converted;
	Converter(std::string(encoding)).convertToUTF16(text).toUTF8String(converted);
	return converted;
}
