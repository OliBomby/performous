#include "song.hh"

#include "assets.hh"
#include "unicode.hh"

namespace {
	using Bytes = rust::Slice<std::uint8_t const>;

	std::string_view text(Bytes bytes) {
		return {reinterpret_cast<char const*>(bytes.data()), bytes.size()};
	}

	struct ChartLocale final: library::ChartText {
		std::int64_t folder_time(Bytes folder) const override {
			auto path = assets::path(folder);
			if (!fs::is_regular_file(path)) return 0;
			return static_cast<std::int64_t>(fs::last_write_time(path).time_since_epoch().count());
		}

		void collate_chart(library::Chart& chart) const override {
			auto [artist, title] = UnicodeUtil::collate({chart.info.artist.data(), chart.info.artist.size()},
				{chart.info.title.data(), chart.info.title.size()});
#ifdef _WIN32
			auto filename = assets::path({chart.filename.data(), chart.filename.size()}).string();
			chart.collate(assets::bytes(artist), assets::bytes(title), assets::bytes(filename));
#else
			chart.collate(assets::bytes(artist), assets::bytes(title), {chart.filename.data(), chart.filename.size()});
#endif
		}

		static rust::Vec<std::uint8_t> bytes(std::string const& value) {
			rust::Vec<std::uint8_t> result;
			result.reserve(value.size());
			for (auto b: value) result.push_back(static_cast<std::uint8_t>(b));
			return result;
		}

		rust::Vec<std::uint8_t> chart_label(Bytes filename) const override {
			try {
				return bytes(formatPath(assets::path(filename)));
			} catch (rust::Error const&) {
				return bytes(std::string(text(filename)));
			} catch (fs::filesystem_error const&) {
				return bytes(std::string(text(filename)));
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
		return chart.read_source(locale(), report);
	} catch (rust::Error const& e) {
		throw SongParserException(*this, e.what(), report.line, report.warn);
	}
}

void Song::parseChart(charts::Format format, std::string_view bytes) {
	library::ParseReport report{};
	try {
		chart.parse_song(locale(), format,
			{reinterpret_cast<std::uint8_t const*>(bytes.data()), bytes.size()}, report);
	} catch (rust::Error const& e) {
		throw SongParserException(*this, e.what(), report.line, report.warn);
	}
}

library::ChartText const& Song::locale() noexcept {
	static ChartLocale const instance;
	return instance;
}

void Song::load(library::LoadPass pass, bool ignore) {
	library::ParseReport report{};
	try {
		chart.update_chart(locale(), pass, report);
	} catch (rust::Error const& e) {
		// Filesystem and collation failures still abort a scan.
		if (report.platform_error) {
			if (!ignore) throw std::runtime_error(e.what());
			return;
		}
		// Ignoring an exception still appends visible warnings to the chart.
		SongParserException error(*this, e.what(), report.line, report.warn);
		if (!ignore) throw error;
	}
}
