#include "songparser-xml.hh"

#include "i18n.hh"
#include "performous-core/src/charts.rs.h"
#include "libxml++.hh"
#include "songparserutil.hh"
#include "util.hh"

#include <boost/algorithm/string.hpp>
#include <fmt/format.h>

#include <stdexcept>

/// @file
/// Functions used for parsing the SingStar XML song format

using namespace SongParserUtil;

XmlSongParser::XmlSongParser(std::string content) : m_ss(std::move(content)) {}

void XmlSongParser::parse(Song& song) {
	try {
		SongParserUtil::parseSong(song,
			[this](Song& s) { xmlParseHeader(s); },
			[this](Song& s) { xmlParse(s); SongParserUtil::finalize(s, 0, 0, 0.0); });
	}
	catch (SongParserException&) {
		throw;
	}
	catch (std::exception& e) {
		throw SongParserException(song, fmt::format("Caught exception={}", e.what()), 0, false);
	}
}

/// 'Magick' to check if this file looks like correct format
bool XmlSongParser::check(std::string const& data) {
	static const std::string header = "<?";
	return data.compare(0, header.size(), header) == 0;
}

namespace {
	/// Value of a mandatory attribute; throws (instead of dereferencing null) when a song file omits it
	std::string requiredAttribute(xmlpp::Element const& elem, char const* name) {
		auto const* attr = elem.get_attribute(name);
		if (!attr) throw std::runtime_error(std::string("Missing XML attribute ") + name + " in element " + std::string(elem.get_name()));
		return attr->get_value();
	}

	struct SSDom: public xmlpp::DomParser {
		xmlpp::Node::PrefixNsMap nsmap;
		SSDom(std::stringstream const& _ss) {
			load(_ss.str());
		}
		void load(std::string const& buf) {
			set_substitute_entities();
			parse_memory(buf);
			if (!get_document() || !get_document()->get_root_node()) throw std::runtime_error("Missing XML root element");
			nsmap["ss"] = get_document()->get_root_node()->get_namespace_uri();
		}
		bool find(xmlpp::Element const& elem, std::string xpath, xmlpp::const_NodeSet& n) {
			if (nsmap["ss"].empty()) boost::erase_all(xpath, "ss:");
			n = elem.find(xpath, nsmap);
			return !n.empty();
		}
		bool find(std::string const& xpath, xmlpp::const_NodeSet& n) {
			return find(*get_document()->get_root_node(), xpath, n);
		}
	};

	/// Parse str (from XML comment node) for header/value and store cleaned up value in result.
	bool parseComment(std::string const& str, std::string const& header, std::string& result) {
		if (!boost::starts_with(str, header)) return false;
		result = boost::replace_all_copy(
		  boost::trim_left_copy(str.substr(header.size())),
		  "&amp;", "&");
		return true;
	}

}

/// Parse header data for Songs screen
void XmlSongParser::xmlParseHeader(Song& song) {
	// Parse notes.xml
	SSDom dom(m_ss);
	// Extract artist and title from XML comments
	{
		xmlpp::const_NodeSet comments;
		// Comments inside or before root element
		dom.find("/ss:MELODY/comment()", comments) || dom.find("/ss:MELODY/../comment()", comments);
		for (auto const& node: comments) {
			std::string str = dynamic_cast<xmlpp::CommentNode const&>(*node).get_content();
			trim(str);
			parseComment(str, "Artist:", song.artist) || parseComment(str, "Title:", song.title);
		}
		if (song.title.empty() || song.artist.empty()) throw std::runtime_error("Required header fields missing");
	}

	// Extract tempo
	{
		xmlpp::const_NodeSet n;
		if (!dom.find("/ss:MELODY", n)) throw std::runtime_error("Unable to find BPM info");
		auto const& e = dynamic_cast<xmlpp::Element const&>(*n[0]);
		std::string res = requiredAttribute(e, "Resolution");
		SongParserUtil::assign(m_bpm, requiredAttribute(e, "Tempo").c_str());
		if (res == "Semiquaver") {}
		else if (res == "Demisemiquaver") m_bpm *= 2.0f;
		else throw std::runtime_error("Unknown tempo resolution: " + res);
	}
	addBPM(song, 0, m_bpm, 0.0);

	// Read TRACK elements (singer names), if available
	std::string singers;  // Only used for "Together" track
	xmlpp::const_NodeSet tracks;
	dom.find("/ss:MELODY/ss:TRACK", tracks);
	if (!song.vocalTracks.empty()) { song.vocalTracks.clear(); }
	for (auto const& elem: tracks) {
		auto const& trackNode = dynamic_cast<xmlpp::Element const&>(*elem);
		std::string name = requiredAttribute(trackNode, "Name");  // "Player1" or "Player2"
		auto attr = trackNode.get_attribute("Artist");
		std::string artist = attr ? std::string(attr->get_value()) : name;  // Singer name
		if (attr) singers += (singers.empty() ? "" : " & ") + artist;
		song.insertVocalTrack(name, VocalTrack(artist));
	}
	// If no tracks are specified, we can assume that it isn't duet
	if (tracks.empty()) song.insertVocalTrack("Player1", VocalTrack(song.artist));
	else if (tracks.size() > 1) song.insertVocalTrack("Together", VocalTrack(singers.empty() ? _("Together") : singers));
}

/// Parse notes
void XmlSongParser::xmlParse(Song& song) {
	// Parse notes.xml
	SSDom dom(m_ss);

	// Parse each track...
	xmlpp::const_NodeSet tracks;
	// First try version 1 (MELODY/SENTENCE), fallback to version 2/4 (MELODY/TRACK/SENTENCE).
	dom.find("/ss:MELODY[ss:SENTENCE]", tracks) || dom.find("/ss:MELODY/ss:TRACK[ss:SENTENCE]", tracks);
	if (tracks.empty()) throw std::runtime_error("No valid tracks or sentences found");
	// Process each vocalTrack separately; use the same XML (version 1) track twice if needed
	unsigned players = clamp<unsigned>(static_cast<unsigned>(song.vocalTracks.size()), 1, 2);  // Don't count "Together" track
	std::vector<charts::Tempo> tempos;
	for (auto const& t: song.m_bpms) tempos.push_back({t.ts, t.begin, t.step});
	auto vocalIt = song.vocalTracks.begin();
	for (unsigned player = 0; player < players; ++player, ++vocalIt) {
		if (vocalIt == song.vocalTracks.end()) throw std::logic_error("SongParser-xml vocalIt past the end");
		VocalTrack& vocal = vocalIt->second;
		auto const& trackElem = dynamic_cast<xmlpp::Element const&>(*tracks[player % tracks.size()]);
		xmlpp::const_NodeSet sentences;
		dom.find(trackElem, "ss:SENTENCE", sentences);
		rust::Vec<charts::Sentence> rows;
		rows.reserve(sentences.size());
		for (auto const& node: sentences) {
			auto const& element = dynamic_cast<xmlpp::Element const&>(*node);
			charts::Sentence row{};
			if (auto part = element.get_attribute("Part")) {
				row.has_section = true;
				row.section = std::string(part->get_value());
			}
			if (auto singer = element.get_attribute("Singer")) {
				row.has_singer = true;
				row.singer = std::string(singer->get_value());
			}
			xmlpp::const_NodeSet notes;
			dom.find(element, "ss:NOTE", notes);
			row.notes.reserve(notes.size());
			for (auto const& elem: notes) {
				auto const& note = dynamic_cast<xmlpp::Element const&>(*elem);
				charts::XmlNote value{};
				value.lyric = requiredAttribute(note, "Lyric");
				assign(value.pitch, requiredAttribute(note, "MidiNote"));
				assign(value.duration, requiredAttribute(note, "Duration"));
				value.freestyle = note.get_attribute("FreeStyle") != nullptr;
				value.bonus = note.get_attribute("Bonus") != nullptr;
				row.notes.push_back(std::move(value));
			}
			rows.push_back(std::move(row));
		}
		auto melody = charts::singstar(std::move(rows), {tempos.data(), tempos.size()}, player, players);
		importNotes(vocal, melody.voice);
		for (auto const& part: melody.sections)
			song.songsections.emplace_back(std::string(part.name), part.begin);
	}
}
