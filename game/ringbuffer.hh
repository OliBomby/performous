#pragma once

#include "performous-core/src/audio.rs.h"
#include <algorithm>
#include <array>
#include <cstddef>

/// Adapter for the interleaved audio device iterators. On overflow only the
/// newest SIZE samples survive. Publish the entire batch in one operation.
template <std::ptrdiff_t SIZE> class RingBuffer {
	static_assert(SIZE > 0);
	rust::Box<microphone::Samples> m_samples = microphone::new_samples(SIZE);
  public:
	static constexpr std::ptrdiff_t capacity = SIZE;
	template <typename InIt> void insert(InIt begin, InIt end) {
		auto count = end - begin;
		if (count <= 0) return;
		if (count > SIZE) begin = begin + (count - SIZE);
		std::array<float, SIZE> batch;
		size_t n = 0;
		while (begin != end) batch[n++] = *begin++;
		m_samples->insert({batch.data(), n});
	}
	template <typename OutIt> bool read(OutIt begin, OutIt end) const {
		auto count = end - begin;
		if (count < 0 || count > SIZE) return false;
		std::array<float, SIZE> batch;
		if (!m_samples->read({batch.data(), static_cast<size_t>(count)})) return false;
		std::copy_n(batch.begin(), count, begin);
		return true;
	}
	void pop(std::ptrdiff_t n) { if (n > 0) m_samples->pop(static_cast<size_t>(n)); }
	std::ptrdiff_t size() const { return static_cast<std::ptrdiff_t>(m_samples->available()); }
	microphone::Samples const& samples() const { return *m_samples; }
};
