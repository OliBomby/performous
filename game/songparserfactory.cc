#include "songparserfactory.hh"

#include "song.hh"
#include "songparser-ini.hh"
#include "songparser-sm.hh"
#include "songparser-txt.hh"
#include "songparser-xml.hh"
#include "unicode.hh"
#include "performous-core/src/charts.rs.h"
#include "rust/cxx.h"

std::unique_ptr<ISongParser> SongParserFactory::create(Song& song) const {
	using charts::Format;
	auto name = song.filename.u8string();
	try {
		auto bytes = charts::read_chart({reinterpret_cast<std::uint8_t const*>(name.data()), name.size()});
		std::string_view raw(reinterpret_cast<char const*>(bytes.data()), bytes.size());
		auto text = UnicodeUtil::convertToUTF8(raw, name);
		switch (song.chart.detect({bytes.data(), bytes.size()}, text)) {
			case Format::Unknown: break;
			case Format::Xml:
				return std::make_unique<XmlSongParser>(std::string(raw));
			case Format::Sm:
				return std::make_unique<SmSongParser>(std::move(text));
			case Format::Txt:
				return std::make_unique<TxtSongParser>(std::move(text));
			case Format::Ini:
				return std::make_unique<IniSongParser>(std::move(text));
		}
	} catch (rust::Error const& e) {
		throw SongParserException(song, e.what(), std::string_view(e.what()) == "Could not open song file" ? 0 : 1);
	} catch (std::invalid_argument const&) {
		throw SongParserException(song, "Does not look like a song file (binary)");
	}
	throw SongParserException(song, "Does not look like a song file (wrong header)");
}
