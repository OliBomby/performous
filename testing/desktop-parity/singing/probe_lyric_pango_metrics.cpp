#include <fontconfig/fontconfig.h>
#include <pango/pangocairo.h>
#include <pango/pangofc-font.h>
#include <cairo.h>
#include <algorithm>
#include <cstdint>
#include <iostream>
#include <string>
#include <vector>
int main() {
  FcConfig* cfg = FcInitLoadConfig();
  for (const char* name : {"FreeSans.ttf", "FreeSansBold.ttf", "FreeSansOblique.ttf", "FreeSansBoldOblique.ttf", "GoblinOne.otf", "DroidSansMono.ttf", "NewRocker-Regular.otf"}) {
    std::string path = std::string("/src/data/fonts/") + name;
    if (!FcConfigAppFontAddFile(cfg, (const FcChar8*)path.c_str())) std::cerr << "font add failed " << path << "\n";
  }
  if (!FcConfigBuildFonts(cfg)) return 2;
  FcConfigSetCurrent(cfg);
  PangoContext* ctx = pango_font_map_create_context(pango_cairo_font_map_get_default());
  for (const char* sample : {"lyrics", "Active", "next", "gyp", " ", "AV To", "jazz", "I", "gyp ", "lyrics "}) {
    PangoFontDescription* desc = pango_font_description_new();
    pango_font_description_set_family(desc, "Goblin");
    pango_font_description_set_weight(desc, PANGO_WEIGHT_BOLD);
    pango_font_description_set_style(desc, PANGO_STYLE_NORMAL);
    pango_font_description_set_absolute_size(desc, 40 * PANGO_SCALE * 3);
    PangoLayout* layout = pango_layout_new(ctx);
    pango_layout_set_font_description(layout, desc);
    pango_layout_set_text(layout, sample, -1);
    PangoRectangle ink{}, logical{};
    pango_layout_get_extents(layout, &ink, &logical);
    PangoRectangle pixink{}, pixlogical{};
    pango_layout_get_pixel_extents(layout, &pixink, &pixlogical);
    PangoLayoutIter* iter = pango_layout_get_iter(layout);
    PangoLayoutRun* run = pango_layout_iter_get_run_readonly(iter);
    PangoFont* font = run ? run->item->analysis.font : nullptr;
    pango_layout_iter_free(iter);
    PangoFontDescription* actual = pango_font_describe(font);
    char* actualstr = pango_font_description_to_string(actual);
    FcPattern* pattern = PANGO_FC_FONT(font)->font_pattern;
    FcChar8* fontfile = nullptr;
    if (!pattern || FcPatternGetString(pattern, FC_FILE, 0, &fontfile) != FcResultMatch) fontfile = (FcChar8*)"unknown";
    const int pad = 8;
    const int border = 9; // CSS stroke-width 3px at production quality multiplier 3.
    const int origin_x = pad - pixink.x + border / 2;
    const int origin_y = pad - pixink.y + border / 2;
    cairo_surface_t* surface = cairo_image_surface_create(CAIRO_FORMAT_ARGB32,
        std::max(1, pixink.width + std::abs(pixink.x) + 2 * pad + border),
        std::max(1, pixink.height + std::abs(pixink.y) + 2 * pad + border));
    cairo_t* cr = cairo_create(surface);
    cairo_set_operator(cr, CAIRO_OPERATOR_CLEAR);
    cairo_paint(cr);
    cairo_set_operator(cr, CAIRO_OPERATOR_OVER);
    cairo_set_antialias(cr, CAIRO_ANTIALIAS_FAST);
    cairo_move_to(cr, origin_x, origin_y);
    pango_cairo_layout_path(cr, layout);
    cairo_set_source_rgba(cr, 1, 1, 1, 1);
    cairo_fill_preserve(cr);
    cairo_set_line_join(cr, CAIRO_LINE_JOIN_MITER);
    cairo_set_line_cap(cr, CAIRO_LINE_CAP_BUTT);
    cairo_set_miter_limit(cr, 4.0);
    cairo_set_line_width(cr, border);
    cairo_set_source_rgba(cr, 0, 0, 0, 1);
    cairo_stroke(cr);
    cairo_surface_flush(surface);
    int minx=surface ? cairo_image_surface_get_width(surface) : 0;
    int miny=surface ? cairo_image_surface_get_height(surface) : 0;
    int maxx=-1,maxy=-1;
    auto* data=cairo_image_surface_get_data(surface);
    int stride=cairo_image_surface_get_stride(surface);
    for(int y=0;y<cairo_image_surface_get_height(surface);y++)
      for(int x=0;x<cairo_image_surface_get_width(surface);x++)
        if(((uint32_t*)(data+y*stride))[x]>>24) {minx=std::min(minx,x);miny=std::min(miny,y);maxx=std::max(maxx,x);maxy=std::max(maxy,y);}
    if (maxx >= 0) {
      minx -= origin_x; maxx -= origin_x; miny -= origin_y; maxy -= origin_y;
    } else {
      minx = miny = maxx = maxy = 0;
    }
    std::cout << "{\"text\":\""<<sample<<"\",\"font\":\""<<actualstr<<"\",\"fontfile\":\""<<fontfile<<"\",\"pango_ink_40px\":["<<ink.x/(double)PANGO_SCALE/3<<","<<ink.y/(double)PANGO_SCALE/3<<","<<ink.width/(double)PANGO_SCALE/3<<","<<ink.height/(double)PANGO_SCALE/3<<"],\"logical_advance_40px\":"<<logical.width/(double)PANGO_SCALE/3<<",\"pixel_ink_rect_scaled3\":["<<pixink.x<<","<<pixink.y<<","<<pixink.width<<","<<pixink.height<<"],\"pixel_logical_rect_scaled3\":["<<pixlogical.x<<","<<pixlogical.y<<","<<pixlogical.width<<","<<pixlogical.height<<"],\"layout_baseline_scaled3\":"<<pango_layout_get_baseline(layout)/(double)PANGO_SCALE<<",\"raster_ink_scaled3\":["<<minx<<","<<miny<<","<<maxx<<","<<maxy<<"]}\n";
    cairo_destroy(cr); cairo_surface_destroy(surface); g_free(actualstr); pango_font_description_free(actual); g_object_unref(layout); pango_font_description_free(desc);
  }
  g_object_unref(ctx); FcConfigDestroy(cfg);
}
