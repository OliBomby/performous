#include "analyzer.hh"

Analyzer::Analyzer(double rate, std::string id, unsigned step):
  m_id(std::move(id)), m_mic(microphone::microphone(rate, step)), m_monitor(microphone::new_monitor(rate)) {}

void Analyzer::output(float* begin, float* end, double rate) {
	if (end > begin) m_monitor->mix_capture(*m_mic, {begin, static_cast<size_t>(end - begin)}, rate);
}
