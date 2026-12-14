#pragma once

#include "isongparser.hh"
#include "song.hh"

#include <sstream>
#include <string>

/// Parses the SingStar XML song format.
class XmlSongParser : public ISongParser {
public:
	explicit XmlSongParser(std::string content);
	void parse(Song&) override;

private:
	void xmlParseHeader(Song&);
	void xmlParse(Song&);

	std::stringstream m_ss;
	float m_bpm = 0.0f;
};
