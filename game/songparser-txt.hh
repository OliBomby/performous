#pragma once

#include "isongparser.hh"
#include "song.hh"

#include <sstream>
#include <string>

/// Parses the UltraStar TXT song format.
class TxtSongParser : public ISongParser {
public:
	explicit TxtSongParser(std::string content);
	void parse(Song&) override;

	/// 'Magick' to check if the data looks like this format
	static bool check(std::string const& data);

private:
	void txtParseHeader(Song&);
	void txtParse(Song&);
	bool txtParseField(Song&, std::string const& line);
	bool getline(std::string& line);

	std::stringstream m_ss;
	unsigned m_linenum = 0;
	bool m_relative = false;
	double m_gap = 0.0;
	float m_bpm = 0.0f;
};
