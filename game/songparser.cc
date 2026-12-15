#include "song.hh"

#include "assets.hh"
#include "configuration.hh"
#include "unicode.hh"

namespace {
	using Bytes = rust::Slice<std::uint8_t const>;

	struct ChartLocale final: library::ChartText {
		std::int64_t folder_time(Bytes folder) const override {
			auto path = assets::path(folder);
			if (!fs::is_regular_file(path)) return 0;
			return static_cast<std::int64_t>(fs::last_write_time(path).time_since_epoch().count());
		}

		encoding::Codecs const& codecs() const noexcept override { return UnicodeUtil::codecs(); }
		settings::Registry const& settings() const noexcept override { return *config.live; }

		rust::String decimal(double value, bool single) const override {
			return single ? fmt::format("{}", static_cast<float>(value)) : fmt::format("{}", value);
		}

		rust::String together() const override { return _("Together"); }
		rust::String language() const override { return TranslationEngine::getIcuLocale()->getLanguage(); }
	};
}

fs::path songFolder(Song const& song) {
	return assets::path({song.folder.data(), song.folder.size()});
}

library::ChartText const& chartLocale() noexcept {
	static ChartLocale const instance;
	return instance;
}
