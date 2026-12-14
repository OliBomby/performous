#include "songparser-xml.hh"
#include "performous-core/src/charts.rs.h"
#include "songparserutil.hh"
#include "unicode.hh"

XmlSongParser::XmlSongParser(std::string content) : m_content(std::move(content)) {}

void XmlSongParser::parse(Song& song) {
	using namespace SongParserUtil;
	try {
		auto encoding = charts::xml_encoding({reinterpret_cast<std::uint8_t const*>(m_content.data()), m_content.size()});
		std::string converted;
		if (!encoding.empty()) {
			Converter(std::string(encoding)).convertToUTF16(m_content).toUTF8String(converted);
		}
		auto const& xml = encoding.empty() ? m_content : converted;
		if (song.chart.status != library::LoadStatus::Header) {
			song.chart.read_xml_header(xml, _("Together"));
			finishHeader(song);
			return;
		}

		prepareNotes(song);
		importVocals(song, [&](auto& changes) { song.chart.read_xml_notes(xml, changes); });
	} catch (SongParserException const&) {
		throw;
	} catch (std::exception const& e) {
		throw SongParserException(song, fmt::format("Caught exception={}", e.what()), 0, false);
	}
}
