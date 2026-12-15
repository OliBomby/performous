#include "i18n.hh"

#include "assets.hh"
#include "config.hh"
#include "configuration.hh"
#include "unicode.hh"

#include <boost/locale/generator.hpp>
#include <boost/locale/util.hpp>
#include <cstdlib>
#include <stdexcept>

std::shared_ptr<icu::Locale const> TranslationEngine::m_icuLocale = std::make_shared<icu::Locale>(icu::Locale::getEnglish());

namespace {
	boost::locale::generator generator;

	void check(icu::ErrorCode& error, std::string const& operation) {
		if (error.isFailure())
			throw std::runtime_error("Error " + std::to_string(error.get()) + " creating " + operation + " locale: " + error.errorName());
	}

	std::unique_ptr<icu::RuleBasedCollator> collator(icu::Locale const& locale) {
		icu::ErrorCode error;
		std::unique_ptr<icu::Collator> base(icu::Collator::createInstance(locale, error));
		auto* rules = dynamic_cast<icu::RuleBasedCollator*>(base.get());
		if (!rules || error.isFailure())
			throw std::runtime_error("Unable to create search collator. error: " + std::to_string(error.get()) + ": " + error.errorName());
		base.release();
		return std::unique_ptr<icu::RuleBasedCollator>(rules);
	}

	struct Catalog final: settings::LocaleHost {
		explicit Catalog(std::shared_ptr<icu::Locale const>& current): active(current) {}
		std::shared_ptr<icu::Locale const>& active;
		icu::Locale search;
		icu::Locale sort;

		void add_path(rust::Slice<std::uint8_t const> path) override { generator.add_messages_path(nativeText(path)); }
		void start_catalog() override {
			generator.add_messages_domain(PACKAGE);
			generator.locale_cache_enabled(true);
		}
		void preload(rust::Str key) override { generator(std::string(key)); }
		rust::String system_locale() const override { return boost::locale::util::get_system_locale(true); }

		void configure(rust::Str key) override {
			auto name = std::string(key);
			search = icu::Locale::createCanonical(name.c_str());
			sort = icu::Locale::createCanonical(name.c_str());
			icu::ErrorCode error;
#if U_ICU_VERSION_MAJOR_NUM >= 63
			sort.setUnicodeKeywordValue("co", "standard", error);
			check(error, "sorting");
			error.reset();
			search.setUnicodeKeywordValue("co", "search", error);
#else
			sort.setKeywordValue("collation", "standard", error);
			check(error, "sorting");
			error.reset();
			sort.setKeywordValue("collation", "search", error);
#endif
			check(error, "search");
			std::locale::global(generator(name));
		}

		void fallback(rust::Str key) override { std::locale::global(generator(std::string(key))); }
		void collators(rust::Str key) override {
			auto primary = collator(search);
			auto secondary = collator(sort);
			primary->setStrength(icu::Collator::PRIMARY);
			secondary->setStrength(icu::Collator::SECONDARY);
			UnicodeUtil::m_searchCollator = std::move(primary);
			UnicodeUtil::m_sortCollator = std::move(secondary);
			// A chart may still be converting text with the previous locale.
			auto locale = icu::Locale::createCanonical(std::string(key).c_str());
			std::atomic_store(&active, std::make_shared<icu::Locale const>(locale));
		}
	};
}

TranslationEngine::TranslationEngine() {
	Catalog catalog(m_icuLocale);
	auto const* root = std::getenv("PERFORMOUS_ROOT");
	settings::open_catalog(catalog, config["game/language"], root != nullptr,
		assets::bytes(root ? root : ""), assets::bytes(PathCache::getLocaleDir().string()));
}

void TranslationEngine::setLanguage(std::string const& language, bool fromSettings) {
	Catalog catalog(m_icuLocale);
	settings::set_language(catalog, language, fromSettings);
}
