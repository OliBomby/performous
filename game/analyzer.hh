#pragma once

#include "ringbuffer.hh"
#include "tone.hh"

#include <cstdint>
#include <complex>
#include <vector>
#include <string>
#include <algorithm>
#include <cmath>

static const unsigned FFT_P = 10;
static const std::size_t FFT_N = 1 << FFT_P;

 /** class to analyze input audio and transform it to frequency domain to get tone data */
class Analyzer {
  public:
	Analyzer(const Analyzer&) = delete;
	const Analyzer& operator=(const Analyzer&) = delete;
	/// fast fourier transform vector
	using fft_t = std::vector<std::complex<float>>;
	/// list of tones
	using tones_t = std::vector<Tone>;
	/// constructor
	Analyzer(double rate, std::string id, unsigned step = 200);
	/** Add input data to buffer. This is thread-safe (against other functions). **/
	template <typename InIt> void input(InIt begin, InIt end) {
		m_buf.insert(begin, end);
		m_passthrough.insert(begin, end);
	}
	/** Call this to process all data input so far. **/
	void process();
	/** Get the raw FFT. **/
	fft_t getFFT() const;
	/** Get the peak level in dB (negative value, 0.0 = clipping). **/
	double getPeak() const { return m_analyzer->peak(); }
	/** Get a list of all tones detected. **/
	tones_t const& getTones() const { return m_tones; }
	/** Find a tone within the singing range; prefers strong tones around 200-400 Hz. **/
	Tone const* findTone(double minfreq = 65.0, double maxfreq = 1000.0) const;
	/** Give data away for mic pass-through */
	void output(float* begin, float* end, double rate);
	/** Returns the id (color name) of the mic */
	std::string const& getId() const { return m_id; }

  private:
	std::string m_id;
	RingBuffer<2 * FFT_N> m_buf;
	RingBuffer<4096> m_passthrough;
	rust::Box<microphone::Monitor> m_monitor;
	mutable rust::Box<microphone::Analyzer> m_analyzer;
	tones_t m_tones;
};
