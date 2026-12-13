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

Analyzer::fft_t Analyzer::getFFT() const {
	fft_t result;
	result.reserve(m_analyzer->fft().size());
	for (auto const& bin: m_analyzer->fft()) result.emplace_back(bin.real, bin.imag);
	return result;
}

void Analyzer::process() {
	m_analyzer->process(m_buf.samples());
	auto tones = m_analyzer->tones();
	m_tones.resize(tones.size());
	for (size_t i = 0; i < tones.size(); ++i) {
		auto& out = m_tones[i];
		auto const& in = tones[i];
		out.freq = in.freq;
		out.db = in.db;
		out.stabledb = in.stabledb;
		out.age = in.age;
		std::copy(in.harmonics.begin(), in.harmonics.end(), out.harmonics);
	}
}

Tone const* Analyzer::findTone(double minfreq, double maxfreq) const {
	auto i = m_analyzer->find(minfreq, maxfreq);
	return i < m_tones.size() ? &m_tones[i] : nullptr;
}
