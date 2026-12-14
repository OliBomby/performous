#include "song.hh"
#include "ffmpeg.hh"
#include "log.hh"

double Song::getDurationSeconds() {
	if (timeline.needs_duration()) {
		try {
			FFmpeg ffmpeg(music[TrackName::BGMUSIC]);
			ffmpeg.openAudio();
			timeline.duration = ffmpeg.duration();
		} catch (FFmpeg::Error const& e) {
			SpdLogger::warn(LogSystem::SONGS, "Couldn't open file for calculating duration. FFMPEG error={}", e.what());
			return 0.0;
		}
	}
	return timeline.duration;
}

double Song::getPreviewStart() {
	bool band = type == Type::INI;
	double duration = timeline.needs_preview_duration(band) ? getDurationSeconds() : timeline.duration;
	return timeline.preview_start(band, duration);
}
