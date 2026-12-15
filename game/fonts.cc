#include "texthost.hh"

#include <fontconfig/fontconfig.h>
#include <pango/pangocairo.h>
#include <string>

namespace notegraph {
	bool add_font(FontConfig& db, rust::Slice<std::uint8_t const> file) {
		std::string name(file.begin(), file.end());
		return FcConfigAppFontAddFile(&db, reinterpret_cast<FcChar8 const*>(name.c_str())) == FcTrue;
	}
	bool build_fonts(FontConfig& db) noexcept { return FcConfigBuildFonts(&db); }
	void use_fonts(FontConfig& db) noexcept { FcConfigSetCurrent(&db); }
	rust::String font_map() { return G_OBJECT_TYPE_NAME(pango_cairo_font_map_get_default()); }
	bool uses_freetype() noexcept {
		return pango_cairo_font_map_get_font_type(PANGO_CAIRO_FONT_MAP(pango_cairo_font_map_get_default())) == CAIRO_FONT_TYPE_FT;
	}
	rust::String switch_to_freetype() {
		auto map = pango_cairo_font_map_new_for_font_type(CAIRO_FONT_TYPE_FT);
		if (!map) return {};
		pango_cairo_font_map_set_default(PANGO_CAIRO_FONT_MAP(map));
		g_object_unref(map); // The thread's default map retains a reference.
		return font_map();
	}
}
