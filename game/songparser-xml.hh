#pragma once

#include "isongparser.hh"
#include "song.hh"

#include <string>

/// Parses the SingStar XML song format.
class XmlSongParser : public ISongParser {
public:
	explicit XmlSongParser(std::string content);
	void parse(Song&) override;

private:
	std::string m_content;
};
