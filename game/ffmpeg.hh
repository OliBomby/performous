#pragma once

#include "chrono.hh"
#include "performous-core/src/playback.rs.h"
#include "texture.hh"
#include "util.hh"
#include "aubio/aubio.h"

#include <cstdint>
#include <memory>
#include <stdexcept>

// ffmpeg forward declarations
extern "C" {
  #include <libavutil/avutil.h> // For AVMediaType

  struct AVChannelLayout;
  struct AVCodecContext;
  struct AVFormatContext;
  struct AVFrame;
  struct AVPacket;
  void av_packet_free(AVPacket **);
  struct AVStream;
  void av_frame_free(AVFrame **);
  struct SwrContext;
  void swr_free(struct SwrContext **);
  void swr_close(struct SwrContext *);
  struct SwsContext;
  void sws_freeContext(struct SwsContext *);
}

/// Native FFmpeg handles used exclusively by the owning decoder.
class FFmpeg final: public playback::Codec {
  public:
	// Exceptions thrown by class
	class Error : public std::runtime_error {
	  public:
		Error(const FFmpeg &self, int errorValue, const char *func): std::runtime_error(msgFmt(self, errorValue, func)) {}
		friend struct fmt::formatter<FFmpeg::Error>;
	  private:
		static std::string msgFmt(const FFmpeg &self, int errorValue, const char *func);
	};
	friend Error;

	void inline check(int errorCode, const char* func = "") {
		if (errorCode < 0) throw Error(*this, errorCode, func);
	};
	explicit FFmpeg(fs::path const& filename): m_filename(filename) {}
	explicit FFmpeg(rust::Slice<std::uint8_t const> filename):
		FFmpeg(fs::u8path(std::string(reinterpret_cast<char const*>(filename.data()), filename.size()))) {}
	void openAudio(int rate = 0);
	double duration() const;
	float gain() const { return static_cast<float>(m_gain.factor); }

  private:
	void open(AVMediaType mediaType);
	playback::AudioInfo open_audio(std::uint32_t rate) override {
		openAudio(static_cast<int>(rate));
		return {duration(), gain()};
	}
	void open_video() override { open(AVMEDIA_TYPE_VIDEO); }
	bool seek(std::int64_t timestamp) override;
	playback::Packet read_packet() override;
	playback::Status send_packet(bool retry) override;
	playback::Status receive(playback::Timeline& time, AVMediaType type);
	playback::Status receive_audio(playback::Timeline& time, playback::Stream const& out) override;
	playback::Status receive_video(playback::Timeline& time, playback::Video const& out) override;
	void report(rust::Str message) const override;
	void readGain(AVStream const& stream);

	static void avformat_close_input(AVFormatContext *fctx);
	static void avcodec_free_context(AVCodecContext *avctx);

	fs::path m_filename;
	playback::Gain m_gain = playback::gain(0.0, {});
	// libav-specific variables
	int m_streamId = -1;
	std::unique_ptr<AVFormatContext, decltype(&avformat_close_input)> m_formatContext{nullptr, avformat_close_input};
	std::unique_ptr<AVCodecContext, decltype(&avcodec_free_context)> m_codecContext{nullptr, avcodec_free_context};
	std::unique_ptr<AVPacket, void(*)(AVPacket*)> m_packet{nullptr, [](auto p) { av_packet_free(&p); }};
	std::unique_ptr<AVFrame, void(*)(AVFrame*)> m_frame{nullptr, [](auto p) { av_frame_free(&p); }};
	decltype(m_frame) m_converted{nullptr, m_frame.get_deleter()};
	int m_capacity = 0;
	std::unique_ptr<SwrContext, void(*)(SwrContext*)> m_resampleContext{nullptr, [](auto p) { swr_close(p); swr_free(&p); }};
	std::unique_ptr<SwsContext, void(*)(SwsContext*)> m_swsContext{nullptr, sws_freeContext};
	int m_rate = 0;
};

#if !defined(__PRETTY_FUNCTION__) && defined(_MSC_VER)
#define __PRETTY_FUNCTION__ __FUNCSIG__
#endif

#define FFMPEG_CHECKED(func, args, caller) FFmpeg::check(func args, caller)

class AudioBuffer {
  public:
	using uFvec = std::unique_ptr<fvec_t, std::integral_constant<decltype(&del_fvec), &del_fvec>>;

	AudioBuffer(fs::path const& file, unsigned rate, size_t size = 4320256);
	uFvec makePreviewBuffer();
	playback::Stream const& stream() const { return m_reader->samples(); }

  private:
	size_t m_size;
	rust::Box<playback::AudioReader> m_reader;
};
