#include "backgrounds.hh"

#include <algorithm>
#include <random>

fs::path Backgrounds::getRandom() {
	auto range = m_images->collect_ready();
	if (range.size() > 1) {
		std::shuffle(range.data(), range.data() + range.size(), std::mt19937(std::random_device()()));
	}
	return assets::path(m_images->advance());
}
