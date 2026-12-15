#include "unicode.hh"

#include "configuration.hh"
#include "i18n.hh"
#include "log.hh"

#include "performous-core/src/encoding.rs.h"
#include <stdexcept>
#include <unicode/unistr.h>
#include <unicode/stsearch.h>
#include <unicode/ucnv.h>
#include <unicode/ubidi.h>
#include "compact_enc_det/compact_enc_det.h"

std::unique_ptr<icu::RuleBasedCollator> UnicodeUtil::m_searchCollator;
std::unique_ptr<icu::RuleBasedCollator> UnicodeUtil::m_sortCollator;

struct encoding::Converter {
	std::unique_ptr<UConverter, decltype(&ucnv_close)> handle{nullptr, &ucnv_close};

	explicit Converter(rust::Str name) {
		icu::ErrorCode error;
		handle.reset(ucnv_open(std::string(name).c_str(), error));
		if (error.isFailure()) throw std::runtime_error("unicode/error: " + std::to_string(error.get()) + ": " + error.errorName());
	}
	icu::UnicodeString convert(std::string_view text) const {
		icu::ErrorCode error;
		icu::UnicodeString result(text.data(), static_cast<int>(text.size()), handle.get(), error);
		if (error.isFailure()) throw std::runtime_error("Couldn't convert string: " + std::string(text) + " to UTF-8. Error: " + std::to_string(error.get()) + ": " + error.errorName());
		return result;
	}
};

namespace {
	using encoding::Bytes;
	using encoding::Mapping;
	using encoding::Decoder;
	using encoding::Converter;

	Bytes raw(std::string_view text) {
		return {reinterpret_cast<std::uint8_t const*>(text.data()), text.size()};
	}

	std::string_view view(Bytes bytes) {
		return {reinterpret_cast<char const*>(bytes.data()), bytes.size()};
	}

	icu::UnicodeString unicode(Bytes bytes, Decoder const& decoder) {
		if (!decoder) return icu::UnicodeString::fromUTF8(view(bytes));
		return decoder->convert(view(bytes));
	}

	struct Icu final: encoding::Codecs {
		rust::String guess(Bytes bytes, bool& reliable) const override {
			int consumed;
			auto charset = CompactEncDet::DetectEncoding(view(bytes).data(), static_cast<int>(bytes.size()),
				nullptr, nullptr, nullptr, UNKNOWN_ENCODING, UNKNOWN_LANGUAGE,
				CompactEncDet::WEB_CORPUS, true, &consumed, &reliable);
			return MimeEncodingName(charset);
		}

		Decoder open(rust::Str name) const override { return std::make_shared<Converter>(name); }
		rust::String decode(Bytes bytes, Converter const& decoder) const override {
			std::string out;
			decoder.convert(view(bytes)).toUTF8String(out);
			return out;
		}
		void mapped(Bytes bytes, Decoder const& decoder, Mapping mapping, std::string& out) const override {
			auto text = unicode(bytes, decoder);
			switch (mapping) {
				case Mapping::Lower: text.toLower(*TranslationEngine::getIcuLocale()); break;
				case Mapping::Upper: text.toUpper(*TranslationEngine::getIcuLocale()); break;
				case Mapping::Title: text.toTitle(nullptr, *TranslationEngine::getIcuLocale(), 0); break;
				case Mapping::Keep: break;
			}
			text.toUTF8String(out);
		}

		bool equal(Bytes left, Decoder const& a, Bytes right, Decoder const& b) const override {
			auto lhs = unicode(left, a);
			return lhs.caseCompare(unicode(right, b), U_FOLD_CASE_DEFAULT) == 0;
		}

		bool rtl(Bytes bytes, Converter const& decoder) const override {
			auto text = decoder.convert(view(bytes));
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

encoding::Codecs const& UnicodeUtil::codecs() noexcept {
	static Icu const icu;
	return icu;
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

void UnicodeSearch::set_term(rust::Str text) {
	error.reset();
	term = icu::UnicodeString::fromUTF8({text.data(), static_cast<std::int32_t>(text.size())});
}

bool UnicodeSearch::matches(encoding::Bytes bytes) {
	auto text = icu::UnicodeString::fromUTF8(view(bytes));
	icu::StringSearch search(term, text, UnicodeUtil::m_searchCollator.get(), nullptr, error);
	return search.first(error) != USEARCH_DONE;
}
