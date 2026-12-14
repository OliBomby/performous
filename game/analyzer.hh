#pragma once

#include "ringbuffer.hh"
#include <string>

static const unsigned FFT_P = 10;
static const std::size_t FFT_N = 1 << FFT_P;

 /** class to analyze input audio and transform it to frequency domain to get tone data */
class Analyzer {
  public:
	Analyzer(const Analyzer&) = delete;
	const Analyzer& operator=(const Analyzer&) = delete;
	/// constructor
	Analyzer(double rate, std::string id, unsigned step = 200);
	/** Add input data to buffer. This is thread-safe (against other functions). **/
	template <typename InIt> void input(InIt begin, InIt end) {
		m_buf.insert(begin, end);
		m_passthrough.insert(begin, end);
	}
	/** Call this to process all data input so far. **/
	void process();
	void practice(std::size_t index, microphone::Practice& frame);
	vocals::Reading reading(double tuning) { return m_analyzer->reading(tuning); }
	auto getTones() const { return m_analyzer->tones(); }
	double getPeak() const { return m_analyzer->peak(); }
	/** Give data away for mic pass-through */
	void output(float* begin, float* end, double rate);
	/** Returns the id (color name) of the mic */
	std::string const& getId() const { return m_id; }

  private:
	std::string m_id;
	RingBuffer<2 * FFT_N> m_buf;
	RingBuffer<4096> m_passthrough;
	rust::Box<microphone::Monitor> m_monitor;
	rust::Box<microphone::Analyzer> m_analyzer;
};
