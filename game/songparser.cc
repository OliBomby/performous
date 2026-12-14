#include "song.hh"

#include "assets.hh"
#include "unicode.hh"

namespace {
	using Bytes = rust::Slice<std::uint8_t const>;

	std::string_view text(Bytes bytes) {
		return {reinterpret_cast<char const*>(bytes.data()), bytes.size()};
	}

	struct ChartLocale final: library::ChartText {
		fs::path const& m_filename;
		explicit ChartLocale(fs::path const& file) : m_filename(file) {}

		static rust::Vec<std::uint8_t> bytes(std::string const& value) {
			rust::Vec<std::uint8_t> result;
			result.reserve(value.size());
			for (auto b: value) result.push_back(static_cast<std::uint8_t>(b));
			return result;
		}

		rust::Vec<std::uint8_t> chart_label() const override {
			try {
				return bytes(formatPath(m_filename));
			} catch (fs::filesystem_error const&) {
				return bytes(m_filename.u8string());
			}
		}
		rust::Vec<std::uint8_t> asset_label(Bytes path, bool basename) const override {
			auto file = assets::path(path);
			return bytes(basename ? formatPath(file.filename()) : file.string());
		}
		rust::String decimal(double value, bool single) const override {
			return single ? fmt::format("{}", static_cast<float>(value)) : fmt::format("{}", value);
		}

		rust::String decode(Bytes bytes, Bytes filename) const override {
			try {
				return UnicodeUtil::convertToUTF8(text(bytes), std::string(text(filename)));
			} catch (std::invalid_argument const&) {
				if (filename.empty()) throw;
				throw std::runtime_error("Does not look like a song file (binary)");
			}
		}

		rust::String transcode(Bytes bytes, rust::Str encoding) const override {
			std::string converted;
			Converter(std::string(encoding)).convertToUTF16(text(bytes)).toUTF8String(converted);
			return converted;
		}

		rust::String section_title(Bytes bytes) const override { return UnicodeUtil::toTitle(text(bytes)); }
		rust::String together() const override { return _("Together"); }
		bool turkic() const override {
			auto locale = TranslationEngine::getIcuLocale();
			auto language = std::string_view(locale->getLanguage());
			return language == "tr" || language == "az";
		}
	};
}

library::Source Song::readChart() {
	library::ParseReport report{};
	try {
		return chart.read_source(ChartLocale{filename}, assets::bytes(filename.u8string()), report);
	} catch (rust::Error const& e) {
		throw SongParserException(*this, e.what(), report.line, report.warn);
	}
}

void Song::parseChart(charts::Format format, std::string_view bytes) {
	library::ParseReport report{};
	try {
		chart.parse_song(ChartLocale{filename}, assets::bytes(path.u8string()), format,
			{reinterpret_cast<std::uint8_t const*>(bytes.data()), bytes.size()}, report);
	} catch (rust::Error const& e) {
		throw SongParserException(*this, e.what(), report.line, report.warn);
	}
}

void Song::parseChart() {
	library::ParseReport report{};
	try {
		chart.load_chart(ChartLocale{filename}, assets::bytes(path.u8string()), assets::bytes(filename.u8string()), report);
	} catch (rust::Error const& e) {
		throw SongParserException(*this, e.what(), report.line, report.warn);
	}
}
