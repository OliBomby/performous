#pragma once

#include "isongparser.hh"
#include "song.hh"

#include <string>

/// Parses the StepMania SM format.
class SmSongParser : public ISongParser {
public:
	explicit SmSongParser(std::string content);
	void parse(Song&) override;

private:
	std::string m_content;
};
