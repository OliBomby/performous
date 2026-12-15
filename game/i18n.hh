#pragma once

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

namespace settings { struct LocaleHost; }
namespace i18n {
	std::unique_ptr<settings::LocaleHost> catalog();
	std::shared_ptr<icu::Locale const> locale();
}
