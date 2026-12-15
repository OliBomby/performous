#include "unicode.hh"
#include "assets.hh"
#include "performous-core/src/encoding.rs.h"
#include <gtest/gtest.h>
#include <thread>
#include <future>

namespace {
	std::string mapped(std::string const& input, encoding::Mapping mode) {
		return std::string(encoding::map_case(UnicodeUtil::codecs(), assets::bytes(input), mode));
	}
}

TEST(SongText, BomAndEmbeddedNul) {
	std::string bom = "\xef\xbb\xbf";
	std::string name("a\0b", 3);
	EXPECT_EQ(UnicodeUtil::convertToUTF8(bom + name), name);
	EXPECT_EQ(UnicodeUtil::convertToUTF8(bom + bom + name), bom + name);
	EXPECT_EQ(mapped(bom + bom + name, encoding::Mapping::Upper), std::string("A\0B", 3));
	EXPECT_EQ(UnicodeUtil::convertToUTF8(bom + "\xff"), "\xff");
	EXPECT_TRUE(encoding::case_equal(UnicodeUtil::codecs(), assets::bytes(bom + name), assets::bytes(std::string("A\0B", 3)), true));
	EXPECT_FALSE(encoding::case_equal(UnicodeUtil::codecs(), assets::bytes(bom + name), assets::bytes("a"), true));
}

TEST(SongText, IcuCaseAndDirection) {
	std::string bom = "\xef\xbb\xbf";
	std::string street = "Stra\xc3\x9f" "e";
	EXPECT_TRUE(encoding::case_equal(UnicodeUtil::codecs(), assets::bytes(bom + street), assets::bytes("STRASSE"), false));
	EXPECT_EQ(mapped(bom + street, encoding::Mapping::Upper), "STRASSE");
	EXPECT_EQ(mapped(bom + "red BLUE", encoding::Mapping::Title), "Red Blue");
	EXPECT_EQ(mapped(bom + "ABC", encoding::Mapping::Lower), "abc");
	EXPECT_FALSE(encoding::right_to_left(UnicodeUtil::codecs(), assets::bytes(bom + "abc")));
	EXPECT_TRUE(encoding::right_to_left(UnicodeUtil::codecs(), assets::bytes(bom + "\xd7\x90\xd7\x91")));
	EXPECT_TRUE(encoding::right_to_left(UnicodeUtil::codecs(), assets::bytes(bom + "a \xd7\x90")));
}

TEST(SongText, ConcurrentLegacyConversion) {
	auto decode = [] {
		std::string raw("\xff\xfe" "a\0b\0c\0", 8);
		for (int i = 0; i != 100; ++i)
			if (UnicodeUtil::convertToUTF8(raw) != "abc") return false;
		return true;
	};
	auto other = std::async(std::launch::async, decode);
	EXPECT_TRUE(decode());
	EXPECT_TRUE(other.get());
}

TEST(SongText, DeclaredEncodingsSurviveInterleavedAndFailedOpens) {
	auto decode = [] {
		std::string wide("a\0b\0c\0", 6);
		for (int i = 0; i != 30; ++i) {
			if (std::string(encoding::transcode(UnicodeUtil::codecs(), assets::bytes("\x80"), "windows-1252")) != "\xe2\x82\xac") return false;
			if (std::string(encoding::transcode(UnicodeUtil::codecs(), assets::bytes(wide), "UTF-16LE")) != "abc") return false;
		}
		return true;
	};
	auto other = std::async(std::launch::async, decode);
	EXPECT_THROW(encoding::transcode(UnicodeUtil::codecs(), assets::bytes("abc"), "unknown-performous-encoding"), rust::Error);
	EXPECT_TRUE(decode());
	EXPECT_TRUE(other.get());
}
