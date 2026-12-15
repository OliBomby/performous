#include "song.hh"

#include "assets.hh"
#include "configuration.hh"
#include "unicode.hh"

namespace {
	using Bytes = rust::Slice<std::uint8_t const>;

	struct ChartLocale final: library::ChartText {
		// Existing caches use the filesystem clock of the native standard library.
		std::int64_t write_time(Bytes path) const override {
			return static_cast<std::int64_t>(fs::last_write_time(assets::path(path)).time_since_epoch().count());
		}

		encoding::Codecs const& codecs() const noexcept override { return UnicodeUtil::codecs(); }
		settings::Registry const& settings() const noexcept override { return *config.live; }

		rust::String decimal(double value, bool single) const override {
			return single ? fmt::format("{}", static_cast<float>(value)) : fmt::format("{}", value);
		}

		rust::String together() const override { return _("Together"); }
		rust::String language() const override { return i18n::locale()->getLanguage(); }
	};
}

fs::path songFolder(Song const& song) {
	return assets::path({song.folder.data(), song.folder.size()});
}

library::ChartText const& chartLocale() noexcept {
	static ChartLocale const instance;
	return instance;
}
