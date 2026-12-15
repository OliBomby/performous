#include "unicode.hh"

#include "configuration.hh"
#include "i18n.hh"
#include "log.hh"

#include "performous-core/src/encoding.rs.h"
#include <stdexcept>
#include <unicode/unistr.h>
#include <unicode/ustream.h>
#include <unicode/ubidi.h>
#include "compact_enc_det/compact_enc_det.h"

std::unique_ptr<icu::RuleBasedCollator> UnicodeUtil::m_searchCollator;
std::unique_ptr<icu::RuleBasedCollator> UnicodeUtil::m_sortCollator;

Converter::Converter(std::string const& codepage): m_codepage(codepage), m_converter(nullptr, &ucnv_close) {
	m_converter = std::unique_ptr<UConverter, decltype(&ucnv_close)>(ucnv_open(m_codepage.c_str(), m_error), &ucnv_close);
	if (m_error.isFailure()) throw std::runtime_error("unicode/error: " + std::to_string(m_error.get()) + ": " + std::string(m_error.errorName()));
}

icu::UnicodeString Converter::convertToUTF16(std::string_view sv) {
	std::scoped_lock l(m_lock);
	icu::UnicodeString ret(sv.data(), static_cast<int>(sv.length()), m_converter.get(), m_error);
	if (m_error.isFailure()) throw std::runtime_error("Couldn't convert string: " + std::string(sv) + " to UTF-8. Error: " + std::to_string(m_error.get()) + ": " + m_error.errorName());
	return ret;
}

namespace {
	using encoding::Bytes;
	using encoding::Mapping;

	Bytes raw(std::string_view text) {
		return {reinterpret_cast<std::uint8_t const*>(text.data()), text.size()};
	}

	std::string_view view(Bytes bytes) {
		return {reinterpret_cast<char const*>(bytes.data()), bytes.size()};
	}

	Converter& converter(rust::Str name) {
		static std::map<std::string, Converter> converters;
		static std::mutex guard;
		std::scoped_lock lock(guard);
		auto key = std::string(name);
		return converters.try_emplace(key, key).first->second;
	}

	icu::UnicodeString unicode(Bytes bytes, rust::Str name) {
		if (std::string_view(name.data(), name.size()) == "UTF-8") return icu::UnicodeString::fromUTF8(view(bytes));
		return converter(name).convertToUTF16(view(bytes));
	}

	struct Icu final: encoding::Codecs {
		rust::String guess(Bytes bytes, bool& reliable) const override {
			int consumed;
			auto charset = CompactEncDet::DetectEncoding(view(bytes).data(), static_cast<int>(bytes.size()),
				nullptr, nullptr, nullptr, UNKNOWN_ENCODING, UNKNOWN_LANGUAGE,
				CompactEncDet::WEB_CORPUS, true, &consumed, &reliable);
			return MimeEncodingName(charset);
		}

		void mapped(Bytes bytes, rust::Str name, Mapping mapping, std::string& out) const override {
			auto text = unicode(bytes, name);
			switch (mapping) {
				case Mapping::Lower: text.toLower(*TranslationEngine::getIcuLocale()); break;
				case Mapping::Upper: text.toUpper(*TranslationEngine::getIcuLocale()); break;
				case Mapping::Title: text.toTitle(nullptr, *TranslationEngine::getIcuLocale(), 0); break;
				case Mapping::Keep: break;
			}
			text.toUTF8String(out);
		}

		bool equal(Bytes left, rust::Str a, Bytes right, rust::Str b) const override {
			auto lhs = unicode(left, a);
			return lhs.caseCompare(unicode(right, b), U_FOLD_CASE_DEFAULT) == 0;
		}

		bool rtl(Bytes bytes, rust::Str name) const override {
			auto text = converter(name).convertToUTF16(view(bytes));
			icu::ErrorCode error;
			std::unique_ptr<UBiDi, decltype(&ubidi_close)> bidi(ubidi_open(), &ubidi_close);
			ubidi_setPara(bidi.get(), text.getBuffer(), text.length(), UBIDI_DEFAULT_LTR, nullptr, error);
			if (error.isSuccess()) return ubidi_getDirection(bidi.get()) != UBIDI_LTR;
			SpdLogger::warning(LogSystem::I18N, "Error determining text direction. Will assume LTR. Text='{}', error={}: {}", view(bytes), static_cast<int>(error.get()), error.errorName());
			return false;
		}
	};

	std::string mappedText(std::string_view text, Mapping mapping, std::string_view filename = {}) {
		std::string out;
		encoding::convert(Icu{}, raw(text), raw(filename), mapping, out);
		return out;
	}
}

std::string UnicodeUtil::convertToUTF8(std::string_view text, std::string_view filename) {
	return mappedText(text, Mapping::Keep, filename);
}

bool UnicodeUtil::caseEqual(std::string_view lhs, std::string_view rhs, bool assumeUTF8) {
	return encoding::case_equal(Icu{}, raw(lhs), raw(rhs), assumeUTF8);
}

bool UnicodeUtil::isRTL(std::string_view text) {
	return encoding::right_to_left(Icu{}, raw(text));
}

std::string UnicodeUtil::toLower(std::string_view text) { return mappedText(text, Mapping::Lower); }
std::string UnicodeUtil::toUpper(std::string_view text) { return mappedText(text, Mapping::Upper); }
std::string UnicodeUtil::toTitle(std::string_view text) { return mappedText(text, Mapping::Title); }

std::pair<std::string, std::string> UnicodeUtil::collate(std::string_view artist, std::string_view title) {
	std::pair<std::string, std::string> keys;
	encoding::sort_keys(Icu{}, *config.live, raw(artist), raw(title), keys.first, keys.second);
	return keys;
}
