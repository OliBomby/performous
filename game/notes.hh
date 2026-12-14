#pragma once

#include <cstdint>
#include <map>
#include <string>
#include "performous-core/src/charts.rs.h"
#include "performous-core/src/vocals.rs.h"

namespace Note {
	enum class Type { FREESTYLE = 'F', NORMAL = ':', GOLDEN = '*', GOLDENRAP = 'G', SLIDE = '+', SLEEP = '-', RAP = 'R',
	  TAP = '1', HOLDBEGIN = '2', HOLDEND = '3', ROLL = '4', MINE = 'M', LIFT = 'L'};
}

double thresholdForFullScore(); /// Threshold to award perfect score for a note
double thresholdForNonzeroScore(); /// Threshold to award nonzero score for a note


using Notes = rust::Vec<charts::SungNote>;

class VocalTrack {
public:
	VocalTrack(std::string name);
	void reload();
	std::string name;
	charts::VocalLine line;
	mutable vocals::Highlights highlights;
	void dropNotes();
	float noteMin, noteMax; ///< lowest and highest note
	double beginTime, endTime; ///< the period where there are notes
	double m_scoreFactor; ///< normalization factor for the scoring system
	double tuning = 440.0; ///< A4 frequency in Hz
};

typedef std::map<std::string, VocalTrack> VocalTracks;

enum class GameDifficulty {
	NORMAL,
	HARD,
	PERFECT
};

enum class DanceDifficulty : int {
	BEGINNER,
	EASY,
	MEDIUM,
	HARD,
	CHALLENGE,
	COUNT
};
