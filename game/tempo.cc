#include "tempo.hh"

#include "performous-core/src/playback.rs.h"
#include <aubio/aubio.h>
#include <stdexcept>

namespace {
	class Detector final: public playback::Tempo {
		std::unique_ptr<aubio_tempo_t, decltype(&del_aubio_tempo)> m_tempo;
		std::uint32_t m_hop;
	public:
		Detector(std::uint32_t rate, std::uint32_t hop):
			m_tempo(new_aubio_tempo("default", 2 * hop, hop, rate), &del_aubio_tempo),
			m_hop(hop) {
			if (!m_tempo) throw std::runtime_error("Cannot initialize preview tempo detection");
		}

		playback::Beat detect(rust::Slice<float> samples) override {
			if (samples.size() != m_hop) throw std::invalid_argument("Invalid preview block size");
			smpl_t value = 0.0f;
			fvec_t input{m_hop, samples.data()}, result{1, &value};
			aubio_tempo_do(m_tempo.get(), &input, &result);
			if (value == 0) return {};
			return {true, aubio_tempo_get_last_s(m_tempo.get()), aubio_tempo_get_period_s(m_tempo.get())};
		}
	};
}

std::unique_ptr<playback::Tempo> playback::make_tempo(std::uint32_t rate, std::uint32_t hop) {
	if (rate == 0 || hop == 0 || hop > 65536) throw std::invalid_argument("Invalid preview tempo settings");
	return std::make_unique<Detector>(rate, hop);
}
