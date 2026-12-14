#include "song.hh"
#include "ffmpeg.hh"
#include "log.hh"
#include "assets.hh"

double Song::getDurationSeconds() {
	if (chart.timeline.needs_duration()) {
		try {
			FFmpeg ffmpeg(assets::path(chart.music.backing_audio()));
			ffmpeg.openAudio();
			chart.timeline.duration = ffmpeg.duration();
		} catch (FFmpeg::Error const& e) {
			SpdLogger::warn(LogSystem::SONGS, "Couldn't open file for calculating duration. FFMPEG error={}", e.what());
			return 0.0;
		}
	}
	return chart.timeline.duration;
}
