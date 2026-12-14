#include "song.hh"

#include "assets.hh"
#include "unicode.hh"

namespace {
	using Bytes = rust::Slice<std::uint8_t const>;

	std::string_view text(Bytes bytes) {
		return {reinterpret_cast<char const*>(bytes.data()), bytes.size()};
	}

	struct ChartLocale final: library::ChartText {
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

	void reportCorrection(Song const& song, charts::Summary const& result, float low) {
		if (result.corrections.empty() && result.shift == 0.0f) return;
		auto msg = fmt::format("SongParser, processing song={} - {}({}).", song.chart.info.artist, song.chart.info.title, song.filename);
		for (auto const& c: result.corrections) {
			fmt::format_to(std::back_inserter(msg), "Overlapping notes=({}, {}). After changing duration, end={}, length={}",
				std::string(c.first), std::string(c.second), c.end, c.length);
			if (c.join) fmt::format_to(std::back_inserter(msg), "\n{}Resulting note too short, will combine them instead.", SpdLogger::newLineDec);
		}
		if (result.shift != 0.0f) fmt::format_to(std::back_inserter(msg),
			"\n{}Negative notes found, minimum pitch={}. Will transpose the entire song by {} octaves to compensate.",
			SpdLogger::newLineDec, low - result.shift, result.shift / 12);
		SpdLogger::debug(LogSystem::SONGPARSER, msg);
	}

	void reportFiles(Song const& song, library::Discovery const& files) {
		if (!files.scanned) return;
		std::string logMissing, logFound;
		for (auto const& asset: files.missing) {
			auto path = assets::path({asset.file.data(), asset.file.size()});
			fmt::format_to(std::back_inserter(logMissing), "\n    {}{}", SpdLogger::newLineDec, path.filename());
		}
		for (auto const& asset: files.found) {
			auto path = assets::path({asset.file.data(), asset.file.size()});
			fmt::format_to(std::back_inserter(logFound), "\n    {}{}", SpdLogger::newLineDec, path.filename());
		}

		if (logFound.empty() && logMissing.empty()) {
			return;
		}
		if (!logMissing.empty()) {
			logMissing.insert(0, fmt::format("SongParser, processing song={} - {}({}).\n  {}Missing files:", song.chart.info.artist, song.chart.info.title, song.filename, SpdLogger::newLineDec));
			SpdLogger::notice(LogSystem::SONGPARSER, logMissing);
		}
		if (!logFound.empty()) {
			logFound.insert(0, fmt::format("SongParser, processing song={} - {}({}).\n  {}Autodetected files:", song.chart.info.artist, song.chart.info.title, song.filename, SpdLogger::newLineDec));
			SpdLogger::debug(LogSystem::SONGPARSER, logFound);
		}
	}

	void diagnostics(Song const& song, library::ParseReport const& parsed) {
		if (parsed.audio_missing) {
			auto audio = assets::path({parsed.audio_path.data(), parsed.audio_path.size()});
			SpdLogger::error(LogSystem::SONGPARSER, "TXT Parser ({}) -- Required song file is not available at path={}", song.filename, audio.string());
		}
		reportFiles(song, parsed.files);
		if (parsed.read_midi)
			SpdLogger::debug(LogSystem::SONGPARSER, "MIDI Parser --  Got a BPM: {}", parsed.bpm);
		for (auto n: parsed.short_notes)
			SpdLogger::info(LogSystem::SONGPARSER, "TXT Parser ({}, line {}) -- Notes must have positive durations.", song.filename, n);
		for (auto const& warning: parsed.warnings) {
			SpdLogger::notice(LogSystem::SONGPARSER, "TXT Parser ({}) -- {}.", song.filename, warning);
		}
		for (unsigned i = 0; i < parsed.skipped_breaks; ++i)
			SpdLogger::info(LogSystem::SONGPARSER, "TXT Parser ({}) -- Phrase formed by a single syllable is most likely our fault, We'll skip the break.", song.filename);
		for (unsigned i = 0; i < parsed.overlaps; ++i)
			SpdLogger::info(LogSystem::SONGPARSER, "TXT Parser ({}) -- Will try to fix overlap (most likely between both singers) with a linebreak.", song.filename);
		for (auto const& c: parsed.changes) reportCorrection(song, c.summary, c.low);
		if (parsed.reversed)
			SpdLogger::notice(LogSystem::SONGPARSER, "MIDI Parser -- Skipping {} reversed notes in {}", parsed.reversed, assets::path(song.chart.midi).string());
	}
}

library::Source Song::readChart() {
	try {
		return chart.read_source(ChartLocale{}, assets::bytes(filename.u8string()));
	} catch (rust::Error const& e) {
		throw SongParserException(*this, e.what(), std::string_view(e.what()) == "Could not open song file" ? 0 : 1);
	}
}

void Song::parseChart(charts::Format format, std::string_view bytes) {
	library::ParseReport report{};
	try {
		chart.parse_song(ChartLocale{}, assets::bytes(path.u8string()), format,
			{reinterpret_cast<std::uint8_t const*>(bytes.data()), bytes.size()}, report);
	} catch (rust::Error const& e) {
		diagnostics(*this, report);
		throw SongParserException(*this, e.what(), report.line, report.warn);
	}
	diagnostics(*this, report);
}

void Song::parseChart() {
	auto source = readChart();
	parseChart(source.format, text({source.bytes.data(), source.bytes.size()}));
}
