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
		switch (charts::format({bytes.data(), bytes.size()}, text)) {
			case Format::Xml:
				song.type = Song::Type::XML;
				return std::make_unique<XmlSongParser>(std::string(raw));
			case Format::Sm:
				song.type = Song::Type::SM;
				return std::make_unique<SmSongParser>(std::move(text));
			case Format::Txt:
				song.type = Song::Type::TXT;
				return std::make_unique<TxtSongParser>(std::move(text));
			case Format::Ini:
				song.type = Song::Type::INI;
				return std::make_unique<IniSongParser>(std::move(text));
		}
	} catch (rust::Error const& e) {
		throw SongParserException(song, e.what(), std::string_view(e.what()) == "Could not open song file" ? 0 : 1);
	} catch (std::invalid_argument const&) {
		throw SongParserException(song, "Does not look like a song file (binary)");
	}
	throw SongParserException(song, "Does not look like a song file (wrong header)");
}
