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

double Song::getPreviewStart() {
	bool const band = chart.format == charts::Format::Ini;
	double duration = chart.timeline.needs_preview_duration(band) ? getDurationSeconds() : chart.timeline.duration;
	return chart.timeline.preview_start(band, duration);
}
