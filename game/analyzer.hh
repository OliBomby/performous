#pragma once

#include "performous-core/src/playback.rs.h"
#include <string>

class Analyzer {
  public:
	Analyzer(double rate, std::string id, unsigned step = 200);
	microphone::Microphone const& microphone() const { return *m_mic; }
	void input(rust::Slice<float const> samples, std::size_t channels = 1, std::size_t channel = 0) {
		m_mic->capture(samples, channels, channel);
	}
	void process() { m_mic->process(); }
	void practice(std::size_t index, microphone::Practice& frame) { m_mic->practice(index, frame); }
	vocals::Reading reading(double tuning) { return m_mic->reading(tuning); }
	auto getTones() const { return m_mic->tones(); }
	double getPeak() const { return m_mic->peak(); }
	void output(float* begin, float* end, double rate);
	std::string const& getId() const { return m_id; }

  private:
	std::string m_id;
	rust::Box<microphone::Microphone> m_mic;
	rust::Box<microphone::Monitor> m_monitor;
};
