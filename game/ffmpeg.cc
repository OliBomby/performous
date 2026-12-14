#include "performous-core/src/settings.rs.h"
#include "ffmpeg.hh"

#include "chrono.hh"
#include "config.hh"
#include "log.hh"
#include "util.hh"

#include "aubio/aubio.h"

#include <array>
#include <iostream>
#include <memory>
#include <stdexcept>
#include <system_error>
#include <string_view>
#include <thread>
#include <cstdlib>
#include <cstddef>

#if defined(__GNUC__)
#pragma GCC diagnostic push
#pragma GCC diagnostic ignored "-Wdeprecated-declarations"
#endif

extern "C" {
#include <libavcodec/avcodec.h>
#include <libavformat/avformat.h>
#include <libswscale/swscale.h>
#include <libswresample/swresample.h>
#include <libavutil/avutil.h>
#include <libavutil/opt.h>
#include <libavutil/mathematics.h>
#include <libavutil/error.h>
#include <libavutil/replaygain.h>
#include <libavutil/channel_layout.h>
#include <libavutil/samplefmt.h>
}

#define AUDIO_CHANNELS 2

namespace {
	std::string ffversion(unsigned ver) {
		unsigned major = ver >> 16;
		unsigned minor = (ver >> 8) & 0xFF;
		unsigned micro = ver & 0xFF;
		return fmt::format("{}.{}.{}", major, minor, micro);
	}
}

AudioBuffer::uFvec AudioBuffer::makePreviewBuffer() {
	uFvec fvec(new_fvec(static_cast<uint_t>(m_size / 2)));
	if (!fvec) throw std::bad_alloc();
	m_stream->preview({fvec->data, fvec->length}, float(settings::music_volume(true)) / 100.0f);
	return fvec;
}

void AudioBuffer::operator()(const std::int16_t *data, std::int64_t count, std::int64_t position) {
	if (position < 0) {
		SpdLogger::warn(LogSystem::FFMPEG, "Negative audio sample_position={} seconds, frame ignored.", position);
		return;
	}
	if (!data || count <= 0) return;
	auto expected = m_stream->write({data, static_cast<size_t>(count)}, position);
	if (expected != position)
		SpdLogger::debug(LogSystem::FFMPEG, "Audio gap: expected={}, received={}.", expected, position);
}

AudioBuffer::AudioBuffer(fs::path const& file, unsigned rate, size_t size):
	m_size(size), m_stream(playback::stream(size, rate)) {
	auto ffmpeg = std::make_unique<AudioFFmpeg>(file, rate, std::ref(*this));
	auto duration = ffmpeg->duration();
	m_stream->configure(duration, ffmpeg->gain());
	reader_thread = std::async(std::launch::async, [this, ffmpeg = std::move(ffmpeg)] {
		bool eof = false;
		for (;;) {
			auto request = m_stream->request(eof);
			if (request.action == playback::Action::Stop) return;
			eof = false;
			try {
				if (request.action == playback::Action::Seek) ffmpeg->seek(request.seconds);
				else ffmpeg->handleOneFrame();
			} catch (FFmpeg::Eof const&) {
				eof = true;
			} catch (std::exception const& e) {
				SpdLogger::error(LogSystem::FFMPEG, "Error={}.", e.what());
				eof = ffmpeg->failed(request.action == playback::Action::Seek);
			}
		}
	});
}

AudioBuffer::~AudioBuffer() {
	m_stream->stop();
	reader_thread.wait();
}

static void printFFmpegInfo() {
	bool matches = LIBAVUTIL_VERSION_INT == avutil_version() &&
		LIBAVCODEC_VERSION_INT == avcodec_version() &&
		LIBAVFORMAT_VERSION_INT == avformat_version() &&
		LIBSWSCALE_VERSION_INT == swscale_version();
	if (matches) {
		SpdLogger::info(LogSystem::FFMPEG,
			"\n{5}libavutil: {0}\n"
			"{5}libavcodec: {1}\n"
			"{5}libavformat: {2}\n"
			"{5}libswresample: {3}\n"
			"{5}libswscale: {4}",
			ffversion(LIBAVUTIL_VERSION_INT),
			ffversion(LIBAVCODEC_VERSION_INT),
			ffversion(LIBAVFORMAT_VERSION_INT),
			ffversion(LIBSWRESAMPLE_VERSION_INT),
			ffversion(LIBSWSCALE_VERSION_INT),
			SpdLogger::newLineDec
		);
	}
	else {
		SpdLogger::info(LogSystem::FFMPEG,
			"\n{10}libavutil: {0}/{1}\n"
			"{10}libavcodec: {2}/{3}\n"
			"{10}libavformat: {4}/{5}\n"
			"{10}libswresample: {6}/{7}\n"
			"{10}libswscale: {8}/{9}",
			ffversion(LIBAVUTIL_VERSION_INT), ffversion(avutil_version()),
			ffversion(LIBAVCODEC_VERSION_INT), ffversion(avcodec_version()),
			ffversion(LIBAVFORMAT_VERSION_INT), ffversion(avformat_version()),
			ffversion(LIBSWRESAMPLE_VERSION_INT), ffversion(swresample_version()),
			ffversion(LIBSWSCALE_VERSION_INT), ffversion(swscale_version()),
			SpdLogger::newLineDec
		);
	}
#if (LIBAVFORMAT_VERSION_INT) < (AV_VERSION_INT(58,0,0))
	av_register_all();
#endif
}

std::string FFmpeg::Error::msgFmt(const FFmpeg &self, int errorValue, const char *func) {
		char message[AV_ERROR_MAX_STRING_SIZE];
		av_strerror(errorValue, message, AV_ERROR_MAX_STRING_SIZE);
		return fmt::format("Error processing file={}, error={}({}), in function={}.", self.m_filename, errorValue, message, func);
}

FFmpeg::FFmpeg(fs::path const& _filename, int mediaType) : m_filename(_filename) {
	static std::once_flag static_infos;
	std::call_once(static_infos, &printFFmpegInfo);

	av_log_set_level(AV_LOG_ERROR);
	{
		AVFormatContext *avfctx = nullptr;
		FFMPEG_CHECKED(avformat_open_input, (&avfctx, m_filename.u8string().c_str(), nullptr, nullptr), __PRETTY_FUNCTION__);
		m_formatContext.reset(avfctx);
	}
	FFMPEG_CHECKED(avformat_find_stream_info, (m_formatContext.get(), nullptr), __PRETTY_FUNCTION__);
	m_formatContext->flags |= AVFMT_FLAG_GENPTS;
	// Find a track and open the codec
#if (LIBAVFORMAT_VERSION_INT) >= (AV_VERSION_INT(59, 0, 100))
	const
#endif
	AVCodec* codec = nullptr;
	m_streamId = av_find_best_stream(m_formatContext.get(), static_cast<AVMediaType>(mediaType), -1, -1, &codec, 0);
	if (m_streamId < 0) throw Error(*this, m_streamId, __PRETTY_FUNCTION__);

	if (settings::normalize_songs()) readGain(*m_formatContext->streams[m_streamId]);

	decltype(m_codecContext) pCodecCtx{avcodec_alloc_context3(codec), avcodec_free_context};
	if (!pCodecCtx) throw std::bad_alloc();
	check(avcodec_parameters_to_context(pCodecCtx.get(), m_formatContext->streams[m_streamId]->codecpar),
		"avcodec_parameters_to_context");
	{
		static std::mutex s_avcodec_mutex;
		// ffmpeg documentation is clear on the fact that avcodec_open2 is not thread safe.
		std::lock_guard<std::mutex> l(s_avcodec_mutex);
		FFMPEG_CHECKED(avcodec_open2, (pCodecCtx.get(), codec, nullptr), __PRETTY_FUNCTION__);
	}
	pCodecCtx->workaround_bugs = FF_BUG_AUTODETECT;
	m_codecContext = std::move(pCodecCtx);
}


void FFmpeg::readGain(AVStream const& stream) {
	auto* tag = av_dict_get(stream.metadata, "R128_TRACK_GAIN", nullptr, 0);
	double r128 = tag && tag->value ? std::strtod(tag->value, nullptr) : 0.0;
	// FFmpeg stores track_gain first. Pass the original bytes so even a
	// truncated or unaligned side-data block is safe to inspect.
	static_assert(offsetof(AVReplayGain, track_gain) == 0 && sizeof(AVReplayGain::track_gain) == 4);
	rust::Slice<std::uint8_t const> bytes{};
#if LIBAVFORMAT_VERSION_MAJOR < 61
#if LIBAVFORMAT_VERSION_MAJOR <= 58
	int size = 0;
#else
	std::size_t size = 0;
#endif
	auto* data = av_stream_get_side_data(&stream, AV_PKT_DATA_REPLAYGAIN, &size);
	if (data && size > 0) bytes = {data, static_cast<std::size_t>(size)};
#else
	auto const& params = *stream.codecpar;
	auto* data = av_packet_side_data_get(params.coded_side_data, params.nb_coded_side_data, AV_PKT_DATA_REPLAYGAIN);
	if (data && data->data) bytes = {data->data, data->size};
#endif
	m_gain = playback::gain(r128, bytes);
	if (m_gain.source == playback::GainSource::R128) {
		SpdLogger::debug(LogSystem::FFMPEG, "R128 Audio Gain is [{0:.2f}] dB, Linear Gain is [{1:.2f}]", m_gain.db, m_gain.factor);
	} else {
		SpdLogger::debug(LogSystem::FFMPEG, "No R128 Audio Gain in file");
		if (m_gain.source == playback::GainSource::Replay)
			SpdLogger::debug(LogSystem::FFMPEG, "REPLAY Audio Gain is [{0:.2f}] dB, Linear Gain is [{1:.2f}]", m_gain.db, m_gain.factor);
		else SpdLogger::debug(LogSystem::FFMPEG, "No REPLAY Audio Gain in file");
	}
}

VideoFFmpeg::VideoFFmpeg(fs::path const& filename, VideoCb videoCb):
	FFmpeg(filename, AVMEDIA_TYPE_VIDEO), handleVideoData(std::move(videoCb)) {}

AudioFFmpeg::AudioFFmpeg(fs::path const& filename, int rate, AudioCb audioCb) :
	FFmpeg(filename, AVMEDIA_TYPE_AUDIO), m_rate(rate), handleAudioData(audioCb) {
		// setup resampler
		m_resampleContext.reset(swr_alloc());
		if (!m_resampleContext) throw std::runtime_error("Cannot create resampling context");

#if (LIBAVUTIL_VERSION_INT) >= (AV_VERSION_INT(57,28,100)) // ffmpeg 5.1
	struct Layout: AVChannelLayout {
		Layout(): AVChannelLayout{} {}
		~Layout() { av_channel_layout_uninit(this); }
	};
	Layout inLayout, outLayout;
	if (m_codecContext->ch_layout.order != AV_CHANNEL_ORDER_UNSPEC) {
		FFMPEG_CHECKED(av_channel_layout_copy, (&inLayout, &m_codecContext->ch_layout), __PRETTY_FUNCTION__);
	}
	else {
		av_channel_layout_default(&inLayout, m_codecContext->ch_layout.nb_channels);
	}
	av_channel_layout_default(&outLayout, AUDIO_CHANNELS);
	FFMPEG_CHECKED(av_opt_set_chlayout, (m_resampleContext.get(), "in_chlayout", &inLayout, 0), __PRETTY_FUNCTION__);
	FFMPEG_CHECKED(av_opt_set_chlayout, (m_resampleContext.get(), "out_chlayout", &outLayout, 0), __PRETTY_FUNCTION__);
#else
	FFMPEG_CHECKED(av_opt_set_int, (m_resampleContext.get(), "in_channel_layout", m_codecContext->channel_layout ? static_cast<std::int64_t>(m_codecContext->channel_layout) : av_get_default_channel_layout(m_codecContext->channels), 0), __PRETTY_FUNCTION__);
	FFMPEG_CHECKED(av_opt_set_int, (m_resampleContext.get(), "out_channel_layout", av_get_default_channel_layout(AUDIO_CHANNELS), 0), __PRETTY_FUNCTION__);
#endif
	FFMPEG_CHECKED(av_opt_set_int, (m_resampleContext.get(), "in_sample_rate", m_codecContext->sample_rate, 0), __PRETTY_FUNCTION__);
	FFMPEG_CHECKED(av_opt_set_int, (m_resampleContext.get(), "out_sample_rate", static_cast<int>(m_rate), 0), __PRETTY_FUNCTION__);
	FFMPEG_CHECKED(av_opt_set_sample_fmt, (m_resampleContext.get(), "in_sample_fmt", m_codecContext->sample_fmt, 0), __PRETTY_FUNCTION__);
	FFMPEG_CHECKED(av_opt_set_sample_fmt, (m_resampleContext.get(), "out_sample_fmt", AV_SAMPLE_FMT_S16, 0), __PRETTY_FUNCTION__);
	FFMPEG_CHECKED(swr_init, (m_resampleContext.get()), __PRETTY_FUNCTION__);
	}

double FFmpeg::duration() const { return double(m_formatContext->duration) / double(AV_TIME_BASE); }

void FFmpeg::avformat_close_input(AVFormatContext *fctx) {
	if (fctx) ::avformat_close_input(&fctx);
}
void FFmpeg::avcodec_free_context(AVCodecContext *avctx) {
	if (avctx == nullptr) return;
	::avcodec_free_context(&avctx);
}

void FFmpeg::handleOneFrame() {
	bool read_one = false;
	do {
		std::unique_ptr<AVPacket, std::function<void(AVPacket*)>> pkt(av_packet_alloc(), [] (auto *pkt) { av_packet_free(&pkt); });
		if (!pkt) throw std::bad_alloc();
		auto ret = av_read_frame(m_formatContext.get(), pkt.get());
		if(ret == AVERROR_EOF) {
			// End of file: no more data to read.
			throw Eof();
		} else if(ret < 0) {
			throw Error(*this, ret, __PRETTY_FUNCTION__);
		}

		if (pkt->stream_index != m_streamId) continue;

		if (!m_timeline.accept_packet((pkt->flags & AV_PKT_FLAG_KEY) != 0)) continue;

		ret = avcodec_send_packet(m_codecContext.get(), pkt.get());
		if (ret == AVERROR_EOF) throw Eof();
		if (ret == AVERROR(EAGAIN)) {
			handleSomeFrames();
			ret = avcodec_send_packet(m_codecContext.get(), pkt.get());
		}
		check(ret, "avcodec_send_packet");
		handleSomeFrames();
		m_timeline.errors = 0;
		read_one = true;
	} while (!read_one);
}

void FFmpeg::seek(double time) {
	auto timestamp = playback::seek_timestamp(time);
	check(av_seek_frame(m_formatContext.get(), -1, timestamp, AVSEEK_FLAG_BACKWARD), "av_seek_frame");
	bool video = m_codecContext->codec_type == AVMEDIA_TYPE_VIDEO;
	if (video) avcodec_flush_buffers(m_codecContext.get());
	else m_timeline.errors = 0;
	m_timeline.after_seek(video, m_formatContext->iformat->name);
}

void FFmpeg::handleSomeFrames() {
		int ret;
		do {
		uFrame frame{av_frame_alloc()};
		if (!frame) throw std::bad_alloc();
		ret = avcodec_receive_frame(m_codecContext.get(), frame.get());
		if (ret == AVERROR_EOF) {
			// End of file: no more data.
			throw Eof();
		} else if (ret == AVERROR(EAGAIN)) {
			// not enough data to decode a frame, go read more and feed more to the decoder
			break;
		} else if (ret < 0) {
			throw Error(*this, ret, __PRETTY_FUNCTION__);
		}
		auto const& stream = *m_formatContext->streams[m_streamId];
		m_timeline.timestamp(frame->pts, stream.start_time, av_q2d(stream.time_base));
		processFrame(std::move(frame));
	} while (ret >= 0);
}

void VideoFFmpeg::processFrame(uFrame frame) {
	auto rgb = playback::rgb_frame(frame->width, frame->height, m_timeline.position);
	// A decoder can change format or dimensions mid-stream. The cached
	// converter consumes the previous context, including on failure.
	auto format = static_cast<AVPixelFormat>(frame->format);
	if (!frame->data[0] || !sws_isSupportedInput(format))
		throw std::runtime_error("Invalid video pixel format");
	m_swsContext.reset(sws_getCachedContext(m_swsContext.release(),
		frame->width, frame->height, format, frame->width, frame->height,
		AV_PIX_FMT_RGB24, SWS_POINT, nullptr, nullptr, nullptr));
	if (!m_swsContext) throw std::runtime_error("Cannot initialize video conversion");
	std::array<std::uint8_t*, 4> planes{rgb.pixels.data()};
	std::array<int, 4> strides{static_cast<int>(rgb.width * 3)};
	int rows = sws_scale(m_swsContext.get(), frame->data, frame->linesize, 0,
		frame->height, planes.data(), strides.data());
	check(rows, "sws_scale");
	if (rows != frame->height) throw std::runtime_error("Incomplete video frame");
	handleVideoData(std::move(rgb));
}

void AudioFFmpeg::processFrame(uFrame frame) {
	int capacity = swr_get_out_samples(m_resampleContext.get(), frame->nb_samples);
	check(capacity, "swr_get_out_samples");
	if (capacity == 0) return;
	std::uint8_t* output = nullptr;
	check(av_samples_alloc(&output, nullptr, AUDIO_CHANNELS, capacity, AV_SAMPLE_FMT_S16, 0), "av_samples_alloc");
	std::unique_ptr<std::uint8_t, decltype(&av_free)> storage(output, av_free);
	int count = swr_convert(m_resampleContext.get(), &output, capacity,
		const_cast<const std::uint8_t**>(frame->extended_data), frame->nb_samples);
	check(count, "swr_convert");
	auto position = m_timeline.audio_block(m_rate, frame->nb_samples, count,
		av_q2d(m_formatContext->streams[m_streamId]->time_base));
	handleAudioData(reinterpret_cast<const std::int16_t*>(output), std::int64_t(count) * AUDIO_CHANNELS, position);
}


#if defined(__GNUC__)
#pragma GCC diagnostic pop
#endif
