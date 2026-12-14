#include "song.hh"
#include "ffmpeg.hh"
#include "log.hh"

#include <cmath>

double Song::getDurationSeconds() {
	if (m_duration == 0.0 || m_duration < 1.0) {
		try {
			auto ffmpeg = std::make_unique<DurationFFmpeg>(music[TrackName::BGMUSIC]);
			m_duration = ffmpeg->duration();
			return m_duration;
		}
		catch (FFmpeg::Error const& e) {
			SpdLogger::warn(LogSystem::SONGS, "Couldn't open file for calculating duration. FFMPEG error={}", e.what());
			return 0.0;
		}
	}
	else { //duration is still in memmory that means we already loaded it
		return m_duration;
	}
}

double Song::getPreviewStart() {
	if (std::isnan(preview_start)) {
		preview_start = ((type == Type::INI || getDurationSeconds() < 50.0) ? 5.0 : 30.0);	// 5 s for band mode, 30 s for others
	}
	return preview_start;
}
