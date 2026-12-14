#include "analyzer.hh"

#include <stdexcept>

Analyzer::Analyzer(double rate, std::string id, unsigned step):
  m_id(std::move(id)), m_monitor(microphone::new_monitor(rate)),
  m_analyzer(microphone::new_analyzer(rate, step)) {
	if (step == 0) throw std::logic_error("Analyzer step cannot be zero.");
	if (step > FFT_N) throw std::logic_error("Analyzer step is larger that FFT_N (ideally it should be less than a fourth of FFT_N).");
}

void Analyzer::output(float* begin, float* end, double rate) {
	if (end > begin) m_monitor->mix(m_passthrough.samples(), {begin, static_cast<size_t>(end - begin)}, rate);
}

void Analyzer::process() {
	m_analyzer->process(m_buf.samples());
}

void Analyzer::practice(std::size_t index, microphone::Practice& frame) {
	m_analyzer->practice(m_buf.samples(), index, frame);
}
