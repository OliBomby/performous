#pragma once

#include <boost/locale/generator.hpp>
#include <boost/locale/message.hpp>
#include <unicode/locid.h>

#include <iostream>
#include <string>
#include <utility>
#include <map>
#include <memory>
#include <vector>

#define _(x) boost::locale::translate(x).str()
#define translate_noop(x) x

class TranslationEngine {
public:
	TranslationEngine();

	static void setLanguage(const std::string& language, bool fromSettings = false);
	static std::string const& currentName() { return m_currentName; }
	static std::shared_ptr<icu::Locale const> getIcuLocale() { return std::atomic_load(&m_icuLocale); }

private:
	static std::vector<std::string> getLocalePaths();
	static std::string m_currentName;
	static boost::locale::generator m_gen;
	static std::shared_ptr<icu::Locale const> m_icuLocale;
};
