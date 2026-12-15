#include "unicode.hh"
#include "assets.hh"
#include "performous-core/src/encoding.rs.h"
#include <gtest/gtest.h>
#include <thread>
#include <future>

TEST(SongText, BomAndEmbeddedNul) {
	std::string bom = "\xef\xbb\xbf";
	std::string name("a\0b", 3);
	EXPECT_EQ(UnicodeUtil::convertToUTF8(bom + name), name);
	EXPECT_EQ(UnicodeUtil::convertToUTF8(bom + bom + name), bom + name);
	EXPECT_EQ(UnicodeUtil::toUpper(bom + bom + name), std::string("A\0B", 3));
	EXPECT_EQ(UnicodeUtil::convertToUTF8(bom + "\xff"), "\xff");
	EXPECT_TRUE(UnicodeUtil::caseEqual(bom + name, std::string("A\0B", 3), true));
	EXPECT_FALSE(UnicodeUtil::caseEqual(bom + name, "a", true));
}

TEST(SongText, IcuCaseAndDirection) {
	std::string bom = "\xef\xbb\xbf";
	std::string street = "Stra\xc3\x9f" "e";
	EXPECT_TRUE(UnicodeUtil::caseEqual(bom + street, "STRASSE"));
	EXPECT_EQ(UnicodeUtil::toUpper(bom + street), "STRASSE");
	EXPECT_EQ(UnicodeUtil::toTitle(bom + "red BLUE"), "Red Blue");
	EXPECT_EQ(UnicodeUtil::toLower(bom + "ABC"), "abc");
	EXPECT_FALSE(UnicodeUtil::isRTL(bom + "abc"));
	EXPECT_TRUE(UnicodeUtil::isRTL(bom + "\xd7\x90\xd7\x91"));
	EXPECT_TRUE(UnicodeUtil::isRTL(bom + "a \xd7\x90"));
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
