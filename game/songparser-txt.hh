#pragma once

#include "isongparser.hh"
#include "song.hh"

#include <string>

/// Parses the UltraStar TXT song format.
class TxtSongParser : public ISongParser {
public:
	explicit TxtSongParser(std::string content);
	void parse(Song&) override;

private:
	std::string m_content;
};
