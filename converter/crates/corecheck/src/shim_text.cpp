// Plain C names for the tests of quads.cpp and text.cpp.
#include "style.h"

extern "C" {
const char *law_style_check(const StyleHeader *s, uint32_t size) { return style_check(s, size); }
// Which of the pictures belongs to `of`; -1: none.
int law_style_picture(const StyleHeader *s, uint32_t of) {
    const uint8_t *texels = nullptr;
    return style_picture(s, of, texels) ? int((texels - reinterpret_cast<const uint8_t *>(s) - s->texel_offset) / PICTURE_BYTES) : -1;
}
const char *law_font_check(const FontHeader *f, uint32_t size) { return font_check(f, size); }
int law_text_width(const FontHeader *f, uint32_t size, const char *text, uint32_t length) { return text_width({f, size, 0}, text, length); }
uint32_t law_text_break(const FontHeader *f, uint32_t size, const char *text, int width, Line *out, uint32_t most) { return text_break({f, size, 0}, text, width, out, most); }
int law_text_write(Quads *q, const FontHeader *f, uint32_t size, uint16_t texture, int x, int y, const char *text, uint32_t length, uint32_t color) {
    return text_write(*q, {f, size, texture}, x, y, text, length, color);
}
bool law_quad_add(Quads *q, const Quad *quad) { return quad_add(*q, *quad); }
int law_dots(int pixels) { return dots_of(pixels); }
int law_pixels(int dots) { return pixels_of(dots); }
void law_quad_span(const Quad *a, bool full_width, int *left, int *right) { quad_span(*a, full_width, *left, *right); }
}
