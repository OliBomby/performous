#include "songitems.hh"
#include "unicode.hh"

namespace {
	struct CatalogText final: catalog::Text {
		catalog::Keys collate(rust::Str artist, rust::Str title) const override {
			auto [a, t] = UnicodeUtil::collate({artist.data(), artist.size()}, {title.data(), title.size()});
			return {rust::String(a), rust::String(t)};
		}

		bool equal(rust::Slice<std::uint8_t const> key, rust::Str value) const override {
			return UnicodeUtil::caseEqual({reinterpret_cast<char const*>(key.data()), key.size()}, {value.data(), value.size()}, true);
		}
	};
}

catalog::Text const& catalog::locale() noexcept {
	static CatalogText const instance;
	return instance;
}
