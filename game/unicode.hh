#pragma once

#include "encodinghost.hh"
#include <memory>
#include <string>
#include <string_view>
#include <utility>
#include <unicode/errorcode.h>
#include <unicode/tblcoll.h>

class UnicodeUtil {
	public:
	UnicodeUtil() = delete;
	~UnicodeUtil() = delete;
	static std::pair<std::string, std::string> collate(std::string_view artist, std::string_view title);
	static encoding::Codecs const& codecs() noexcept;
	static std::string convertToUTF8(std::string_view text, std::string_view filename = {});
	static bool caseEqual (std::string_view lhs, std::string_view rhs, bool assumeUTF8 = false);
	static bool isRTL(std::string_view str); ///< FIXME: This won't be used for now, but it might be useful if we eventually implement RTL translations. As-is, at least on my mac, Performous is refusing to render Arabic text, although it might be a font issue.
	static std::string toLower (std::string_view str);
	static std::string toUpper (std::string_view str);
	static std::string toTitle (std::string_view str);

	static std::unique_ptr<icu::RuleBasedCollator> m_searchCollator;
	static std::unique_ptr<icu::RuleBasedCollator> m_sortCollator;
};

class UnicodeSearch final: public encoding::Search {
	icu::UnicodeString term;
	icu::ErrorCode error;
public:
	encoding::Codecs const& codecs() const noexcept override { return UnicodeUtil::codecs(); }
	void set_term(rust::Str text) override;
	bool matches(encoding::Bytes bytes) override;
};
