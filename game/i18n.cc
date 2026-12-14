#include "i18n.hh"

#include "config.hh"
#include "configuration.hh"
#include "fs.hh"
#include "log.hh"
#include "unicode.hh"

#include <boost/locale/util.hpp>
#include <unicode/locid.h>

std::string TranslationEngine::m_currentName = "English";
boost::locale::generator TranslationEngine::m_gen{};
std::shared_ptr<icu::Locale const> TranslationEngine::m_icuLocale = std::make_shared<icu::Locale>(icu::Locale::getEnglish());

TranslationEngine::TranslationEngine() {
	for(auto const& path : getLocalePaths()) {
		SpdLogger::debug(LogSystem::I18N, "Add locale path={}", path);
		m_gen.add_messages_path(path);
	}
        
	m_gen.add_messages_domain(PACKAGE);
	m_gen.locale_cache_enabled(true);

	auto languages = settings::languages();
	for (auto const& language: languages) {
		if (language.key != "None") m_gen(std::string(language.key));
	}
	populateLanguages({languages.data(), languages.size()});
	auto pref = config["game/language"].getEnumName();
	auto key = settings::language_key(pref, pref == "Auto" ? boost::locale::util::get_system_locale(true) : "");
	SpdLogger::debug(LogSystem::I18N, "Checking if language is set in config... Language={}", std::string(key));
	setLanguage(std::string(key));
}

void TranslationEngine::setLanguage(const std::string& language, bool fromSettings) {
	SpdLogger::notice(LogSystem::I18N, "Setting language to: {}.", language);
	auto system = language == (fromSettings ? "Auto" : "None") ? boost::locale::util::get_system_locale(true) : "";
	auto chosen = settings::select_language(language, fromSettings, system);
	m_currentName = std::string(chosen.name);
	auto searchLocale = icu::Locale::createCanonical("en_US.UTF-8");
	auto sortLocale = icu::Locale::createCanonical("en_US.UTF-8");
	icu::ErrorCode error;
	try {
		searchLocale = icu::Locale::createCanonical(chosen.key.c_str());
		sortLocale = icu::Locale::createCanonical(chosen.key.c_str());
#if U_ICU_VERSION_MAJOR_NUM >= 63
		sortLocale.setUnicodeKeywordValue("co","standard", error);
#else
		sortLocale.setKeywordValue("collation","standard", error);
#endif
		if (error.isFailure()) throw std::runtime_error("Error " + std::to_string(error.get()) + " creating sorting locale: " + error.errorName());
		error.reset();
#if U_ICU_VERSION_MAJOR_NUM >= 63
		searchLocale.setUnicodeKeywordValue("co","search", error);
#else
		sortLocale.setKeywordValue("collation","search", error);
#endif
		if (error.isFailure()) throw std::runtime_error("Error " + std::to_string(error.get()) + " creating search locale: " + error.errorName());
		std::locale::global(m_gen(std::string(chosen.key)));
		SpdLogger::notice(LogSystem::I18N, "Current language: {}.", m_currentName);
	}
	catch (std::runtime_error& e) {
		SpdLogger::warning(LogSystem::I18N, "Unable to configure locale, will try to fallback to en_US.UTF-8. Exception={}", e.what());
		std::locale::global(m_gen("en_US.UTF-8"));
	}

	icu::RuleBasedCollator* search;
	icu::RuleBasedCollator* sort;

	error.reset();
	search = dynamic_cast<icu::RuleBasedCollator*>(icu::RuleBasedCollator::createInstance(searchLocale, error));
	if (!search || error.isFailure()) throw std::runtime_error("Unable to create search collator. error: " + std::to_string(error.get()) + ": " + error.errorName());

	error.reset();
	sort = dynamic_cast<icu::RuleBasedCollator*>(icu::RuleBasedCollator::createInstance(sortLocale, error));
	if (!sort || error.isFailure()) throw std::runtime_error("Unable to create search collator. error: " + 
std::to_string(error.get()) + ": " + error.errorName());

	UnicodeUtil::m_searchCollator.reset(search);
	UnicodeUtil::m_sortCollator.reset(sort);
	UnicodeUtil::m_searchCollator->setStrength(icu::Collator::PRIMARY);
	UnicodeUtil::m_sortCollator->setStrength(icu::Collator::SECONDARY);

	// The loading thread may still be converting a chart in the old locale.
	auto locale = icu::Locale::createCanonical(chosen.key.c_str());
	std::atomic_store(&m_icuLocale, std::make_shared<icu::Locale const>(locale));
}

std::vector<std::string> TranslationEngine::getLocalePaths() {
	auto paths = std::vector<std::string>{ ".", "./lang" };
        
	auto const* root = getenv("PERFORMOUS_ROOT");
        
	if(root) {
		paths.emplace_back(root);
		paths.emplace_back(root + std::string{"/lang"});
	}
        
	auto const path = PathCache::getLocaleDir().string();
        
	if(!path.empty())
		paths.emplace_back(path);
        
	return paths;
}

