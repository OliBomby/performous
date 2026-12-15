#include "database.hh"

#include "configuration.hh"
#include "assets.hh"
#include "fs.hh"
#include "unicode.hh"

Database::Database(fs::path const& filename)
: m_data(highscores::open_store(assets::bytes(filename.u8string()), catalog::locale(), profiles::resources(), UnicodeUtil::codecs())) {}

bool Database::submit(SongPtr const& song, profiles::ScoreEntry& entry) {
	auto rows = m_data->scores().rows();
	bool missingTrack = !rows.empty() && rows.front().track.empty();
	try {
		return m_data->award(entry, song, catalog::locale(), *config.live);
	} catch (rust::Error const& e) {
		if (missingTrack) throw std::runtime_error(e.what());
		throw std::logic_error(e.what());
	}
}

bool Database::reachedHiscore(SongPtr const& song) const {
	try { return m_data->qualifies(song, catalog::locale(), *config.live); }
	catch (rust::Error const& e) { throw std::logic_error(e.what()); }
}
