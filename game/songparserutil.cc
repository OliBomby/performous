#include "midiparser.hh"
#include "performous-core/src/charts.rs.h"
#include "songparserutil.hh"

#include "unicode.hh"
#include "util.hh"

#include <boost/range/adaptor/reversed.hpp>
#include <fmt/format.h>

#include <algorithm>
#include <cmath>
#include "performous-core/src/library.rs.h"
#include <array>
#include <stdexcept>
#include <string>

namespace SongParserUtil {

	void importMetadata(Song& song, charts::Metadata const& meta) {
		song.title = std::string(meta.title);
		song.artist = std::string(meta.artist);
		song.edition = std::string(meta.edition);
		song.genre = std::string(meta.genre);
		song.creator = std::string(meta.creator);
		song.language = std::string(meta.language);
		song.providedBy = std::string(meta.provider);
		song.comment = std::string(meta.comment);
		song.tags = std::string(meta.tags);
		song.year = meta.year;
		song.start = meta.start;
		song.end = meta.end;
		song.videoGap = meta.video_gap;
		song.preview_start = meta.preview_start;
		auto file = [&](rust::String const& name) { return absolute(fs::u8path(std::string(name)), song.path); };
		if (!meta.cover.empty()) song.cover = file(meta.cover);
		if (!meta.video.empty()) song.video = file(meta.video);
		if (!meta.background.empty()) song.background = file(meta.background);
		if (!meta.audio.empty()) song.music[TrackName::BGMUSIC] = file(meta.audio);
		if (!meta.instrumental.empty()) song.music[TrackName::INSTRUMENTAL] = file(meta.instrumental);
		if (!meta.vocals.empty()) song.music[TrackName::VOCAL_LEAD] = file(meta.vocals);
	}

	void importNotes(VocalTrack& track, charts::Voice const& voice) {
		track.noteMin = voice.low;
		track.noteMax = voice.high;
		track.notes.reserve(voice.notes.size());
		for (auto const& syllable: voice.notes) {
			auto& n = track.notes.emplace_back();
			n.type = static_cast<Note::Type>(syllable.kind);
			n.begin = syllable.begin;
			n.end = syllable.end;
			n.note = n.notePrev = syllable.pitch;
			n.syllable = std::string(syllable.text);
		}
	}

	void assign (int& var, std::string const& str) {
		try {
			var = std::stoi (str);
		} catch (...) {
			throw std::runtime_error ("\"" + str + "\" is not valid integer value");
		}
	}
	void assign (unsigned& var, std::string const& str) {
		try {
			var = stou(str);
		} catch (...) {
			throw std::runtime_error ("\"" + str + "\" is not valid unsigned integer value");
		}
	}
	void assign (float& var, std::string const& str) {
		try {
			var = sconv<float>(str);  // Locale-independent, accepts ',' as decimal separator
		} catch (...) {
			throw std::runtime_error ("\"" + str + "\" is not valid floating point value");
		}
	}
	void assign (double& var, std::string const& str) {
		try {
			var = sconv<double>(str);  // Locale-independent, accepts ',' as decimal separator
		} catch (...) {
			throw std::runtime_error ("\"" + str + "\" is not valid floating point value");
		}
	}
	void assign (bool& var, std::string const& str) {
		auto lowerStr = UnicodeUtil::toLower(str);
		auto is_yes = lowerStr == "yes" || str == "1";
		auto is_no = lowerStr == "no" || str == "0";
		if (!is_yes && !is_no) { throw std::runtime_error ("Invalid boolean value: " + str); }
		var = is_yes;
	}
	void eraseLast (std::string& s, char ch) {
		if (!s.empty() && (*s.rbegin() == ch)) {s.erase (s.size() - 1); }
	}

	bool getLine(std::istream& stream, std::string& line, unsigned& linenum) {
		++linenum;
		return static_cast<bool>(std::getline(stream, line));
	}

	Song::BPM getBPM(Song const& song, double ts) {
		for (auto& itb : reverse(song.m_bpms)) {
			if (itb.begin <= ts)
				return itb;
		}
		throw std::runtime_error("No BPM definition prior to this note...");
	}

	double tsTime(Song const& song, double ts, double gap) {
		if (song.m_bpms.empty()) {
			if (ts != 0) { throw std::runtime_error("BPM data missing"); }
			return gap;
		}
		for (std::vector<Song::BPM>::const_reverse_iterator it = song.m_bpms.rbegin(); it != song.m_bpms.rend(); ++it) {
			if (it->ts <= ts) { return it->begin + (ts - it->ts) * it->step; }
		}
		throw std::logic_error("INTERNAL ERROR: BPM data invalid");
	}

	void addBPM(Song& song, double ts, float bpm, double gap) {
		if (!((bpm >= 1.0f) && (bpm < 1e12))) { throw std::runtime_error("Invalid BPM value"); }
		if (!song.m_bpms.empty() && (song.m_bpms.back().ts >= ts)) {
			if (song.m_bpms.back().ts < ts) { throw std::runtime_error("Invalid BPM timestamp"); }
			song.m_bpms.pop_back();	// Some ITG songs contain repeated BPM definitions...
		}
		song.m_bpms.push_back(Song::BPM(tsTime(song, ts, gap), ts, bpm));
	}

	void guessFiles(Song& song) {
		using namespace TrackName;
		std::array<fs::path*, 17> fields = {
			&song.cover, &song.background, &song.video, &song.midifilename,
			&song.music[PREVIEW], &song.music[GUITAR], &song.music[BASS], &song.music[DRUMS],
			&song.music[DRUMS_SNARE], &song.music[DRUMS_CYMBALS], &song.music[DRUMS_TOMS],
			&song.music[KEYBOARD], &song.music[GUITAR_COOP], &song.music[GUITAR_RHYTHM],
			&song.music[VOCAL_LEAD], &song.music[VOCAL_BACKING], &song.music[BGMUSIC]
		};
		auto bytes = [](std::string const& s) {
			return rust::Slice<std::uint8_t const>(reinterpret_cast<std::uint8_t const*>(s.data()), s.size());
		};
		std::array<std::string, 17> names;
		std::array<library::MediaPath, 17> paths;
		for (std::size_t i = 0; i < fields.size(); ++i) {
			names[i] = fields[i]->u8string();
			paths[i].bytes = bytes(names[i]);
		}
		auto files = library::discover(bytes(song.path.u8string()), {paths.data(), paths.size()});
		if (!files.scanned) return;
		std::string logMissing, logFound;
		for (auto slot: files.missing)
			fmt::format_to(std::back_inserter(logMissing), "\n    {}{}", SpdLogger::newLineDec, fields.at(slot)->filename());
		for (auto const& asset: files.found) {
			auto& field = *fields.at(asset.slot);
			field = fs::u8path(std::string(reinterpret_cast<char const*>(asset.file.data()), asset.file.size()));
			fmt::format_to(std::back_inserter(logFound), "\n    {}{}", SpdLogger::newLineDec, field.filename());
		}
		// The audio backend does not play preview tracks yet.
		song.music[PREVIEW].clear();

		if (logFound.empty() && logMissing.empty()) {
			return;
		}
		if (!logMissing.empty()) {
			logMissing.insert(0, fmt::format("SongParser, processing song={} - {}({}).\n  {}Missing files:", song.artist, song.title, song.filename, SpdLogger::newLineDec));
			SpdLogger::notice(LogSystem::SONGPARSER, logMissing);
		}
		if (!logFound.empty()) {
			logFound.insert(0, fmt::format("SongParser, processing song={} - {}({}).\n  {}Autodetected files:", song.artist, song.title, song.filename, SpdLogger::newLineDec));
			SpdLogger::debug(LogSystem::SONGPARSER, logFound);
		}
	}

	void vocalsTogether(Song& song) {
		auto togetherIt = song.vocalTracks.find("Together");
		if (togetherIt == song.vocalTracks.end()) { return; }
		Notes& together = togetherIt->second.notes;
		if (!together.empty()) { return; }
		Notes notes;
		// Collect usable vocal tracks
		struct TrackInfo {
			typedef Notes::const_iterator It;
			It it, end;
			TrackInfo(It begin, It end) :
				it(begin), end(end) {}
		};
		std::vector<TrackInfo> tracks;
		for (auto& nt : song.vocalTracks) {
			togetherIt->second.noteMin = std::min(togetherIt->second.noteMin, nt.second.noteMin);
			togetherIt->second.noteMax = std::max(togetherIt->second.noteMax, nt.second.noteMax);

			Notes& n = nt.second.notes;
			if (!n.empty()) { tracks.push_back(TrackInfo(n.begin(), n.end())); }
		}
		if (tracks.empty()) { return; }
		// Combine notes
		// FIXME: This should do combining on sentence level rather than note-by-note
		TrackInfo* trk = &tracks.front();
		while (trk) {
			Note const& n = *trk->it;
			notes.push_back(n);
			++trk->it;
			trk = nullptr;
			// Iterate all tracks past the processed note and find the new earliest track
			for (TrackInfo& trk2 : tracks) {
				// Skip until a sentence that begins after the note ended
				while (trk2.it != trk2.end && trk2.it->begin < n.end) { ++trk2.it; }
				if (trk2.it == trk2.end) { continue; }
				if (!trk || (trk2.it->begin < trk->it->begin)) { trk = &trk2; }
			}
		}
		together.swap(notes);
	}

	void finalize(Song& song, unsigned tsPerBeat, unsigned tsEnd, double gap) {
		vocalsTogether(song);
		std::string fixUpMsg;
		for (auto& nt : song.vocalTracks) {
			VocalTrack& vocal = nt.second;
			// Normalize breaks and fix overlapping notes.
			{
				for (auto itn = vocal.notes.begin(); itn != vocal.notes.end();) {
					if (itn->type == Note::Type::SLEEP) { itn->end = itn->begin; ++itn; continue; }
					auto next = (itn + 1);

					// Try to fix overlapping syllables.
					if (next != vocal.notes.end() && Note::overlapping(*itn, *next)) {
						double beatDur = getBPM(song, itn->begin).step;
						double newEnd = (next->begin - beatDur);
						fmt::format_to(std::back_inserter(fixUpMsg), "Overlapping notes=({}, {}). After changing duration, end={}, length={}", itn->syllable, next->syllable, newEnd, newEnd - itn->begin);
						if ((newEnd - itn->begin) >= beatDur) {
							itn->end = newEnd;
						}
						else if (next->type != Note::Type::SLEEP) {
							fmt::format_to(std::back_inserter(fixUpMsg), "\n{}Resulting note too short, will combine them instead.", SpdLogger::newLineDec);
							fmt::format_to(std::back_inserter(itn->syllable), "-{}", next->syllable);
							itn->end = next->end;
							vocal.notes.erase(next);
						}
						else {
							next->begin = next->end = itn->end;
						}
					}
					++itn;
				}
			}
			// Adjust negative notes
			if (vocal.noteMin <= 0) {
				float shift = (1.0f - std::floor(vocal.noteMin / 12.0f)) * 12.0f;
				vocal.noteMin += shift;
				vocal.noteMax += shift;
				fmt::format_to(std::back_inserter(fixUpMsg), "\n{}Negative notes found, minimum pitch={}. Will transpose the entire song by {} octaves to compensate.", SpdLogger::newLineDec, vocal.noteMin - shift, shift / 12);
				for (auto& elem : vocal.notes) {
					elem.note += shift;
					elem.notePrev += shift;
				}
			}
			// Set begin/end times
			if (!vocal.notes.empty()) {
				vocal.beginTime = vocal.notes.front().begin;
				vocal.endTime = vocal.notes.back().end;
			}
			else {
				vocal.beginTime = vocal.endTime = 0.0;
			}
			// Compute maximum score
			double max_score = 0.0;
			for (auto& note : vocal.notes) { max_score += note.maxScore(); }
			vocal.m_scoreFactor = 1.0 / max_score;
		}
		if (!fixUpMsg.empty()) {
			fixUpMsg.insert(0, fmt::format("SongParser, processing song={} - {}({}).", song.artist, song.title, song.filename));
			SpdLogger::debug(LogSystem::SONGPARSER, fixUpMsg);
		}
		if (tsPerBeat) {
			// Add song beat markers
			for (unsigned ts = 0; ts < tsEnd; ts += tsPerBeat) { song.beats.push_back(tsTime(song, static_cast<double>(ts), gap)); }
		}
	}

	void prepareNotes(Song& song) {
		guessFiles(song);
		if (!song.m_bpms.empty()) {
			double gap = song.m_bpms.front().begin;
			float bpm = static_cast<float>(15.0 / song.m_bpms.front().step);
			song.m_bpms.clear();
			addBPM(song, 0, bpm, gap);
		}
	}

	void finishHeader(Song& song) {
		guessFiles(song);
		if (!song.midifilename.empty()) MidiParser::parseHeader(song);
		if (song.loadStatus != Song::LoadStatus::PARSERERROR) song.loadStatus = Song::LoadStatus::HEADER;
	}

	void parseSong(Song& song, std::function<void(Song&)> const& parseHeader, std::function<void(Song&)> const& parseNotes) {
		if (song.loadStatus != Song::LoadStatus::HEADER) {
			parseHeader(song);
			finishHeader(song);
			return;
		}
		prepareNotes(song);
		parseNotes(song);
		song.loadStatus = Song::LoadStatus::FULL;
	}
}
