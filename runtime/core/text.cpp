#include "text.h"

#include <string.h>

template <class T> static const T *table(const FontHeader *f, uint32_t offset) {
    return reinterpret_cast<const T *>(reinterpret_cast<const uint8_t *>(f) + offset);
}

const char *font_check(const FontHeader *f, uint32_t size) {
    auto inside = [size](uint32_t offset, uint64_t count, uint32_t each, uint32_t align) {
        return offset % align == 0 && count <= size && offset + count * each <= size;
    };
    auto side_ok = [](uint32_t side, uint32_t most) { return side >= 8 && side <= most && (side & (side - 1)) == 0; };
    if (size < sizeof(FontHeader) || memcmp(f->magic, "FONT", 4) != 0 || f->version != 1) return "font: not a version 1 file";
    const RoomTexture &t = f->texture;
    if (!side_ok(t.width, 512) || !side_ok(t.height, 256) || !inside(t.palette_offset, 1024, 1, 16) || !inside(t.index_offset, uint32_t(t.width) * t.height, 1, 16)) return "font: bad texture";
    if (f->sizes < FONT_SIZES || !inside(f->size_offset, f->sizes, sizeof(FontSize), 4)) return "font: sizes are missing";
    const FontSize *s = table<FontSize>(f, f->size_offset);
    for (uint32_t i = 0; i < f->sizes; ++i) {
        if (s[i].line == 0 || s[i].line > 256 || s[i].base > s[i].line || !inside(s[i].glyph_offset, FONT_CHARACTERS, sizeof(FontGlyph), 2)) return "font: bad size";
        const FontGlyph *g = table<FontGlyph>(f, s[i].glyph_offset);
        for (uint32_t k = 0; k < FONT_CHARACTERS; ++k)
            if (g[k].x + g[k].width > t.width || g[k].y + g[k].height > t.height) return "font: a letter outside the texture";
    }
    return nullptr;
}

const FontSize &text_size(const Letters &l) { return table<FontSize>(l.font, l.font->size_offset)[l.size]; }

// What is no character, such as a tab, is a space.
static const FontGlyph &glyph_of(const FontGlyph *g, char c) {
    const uint32_t code = static_cast<unsigned char>(c);
    return g[code < FONT_FIRST ? 0 : code - FONT_FIRST];
}
static const FontGlyph *glyphs(const Letters &l) { return table<FontGlyph>(l.font, text_size(l).glyph_offset); }

int text_width(const Letters &l, const char *text, uint32_t length) {
    const FontGlyph *g = glyphs(l);
    int dots = 0;
    for (uint32_t i = 0; i < length && text[i]; ++i) dots += glyph_of(g, text[i]).advance;
    return (dots * 5 + 3) / 4;
}

uint32_t text_break(const Letters &l, const char *text, int width, Line *out, uint32_t most) {
    const FontGlyph *g = glyphs(l);
    const int room = width * 4 / 5; // dots
    uint32_t count = 0, i = 0;
    while (text[i]) {
        const uint32_t start = i;
        uint32_t end = start, next = start; // of the last word that fits, and where the line after it would begin
        int dots = 0;
        for (;; ++i) {
            const char c = text[i];
            if (c == 0 || c == '\n') {
                end = i;
                next = c ? i + 1 : i;
                break;
            }
            if (c == ' ') { // may stand out at the end, where it is not drawn
                if (i == start || text[i - 1] != ' ') end = i;
                next = i + 1;
            }
            dots += glyph_of(g, c).advance;
            if (dots > room && c != ' ') {
                if (end == start) end = next = i > start ? i : i + 1; // no word fits
                break;
            }
            if (c == '-') end = next = i + 1;
        }
        while (end > start && text[end - 1] == ' ') --end;
        if (count < most) out[count] = {start, end - start};
        ++count;
        i = next;
    }
    return count;
}

int text_write(Quads &q, const Letters &l, int x, int y, const char *text, uint32_t length, uint32_t color) {
    const FontGlyph *g = glyphs(l);
    int pen = dots_of(x);
    for (uint32_t i = 0; i < length && text[i]; ++i) {
        const FontGlyph &c = glyph_of(g, text[i]);
        if (c.width > 0) quad_add(q, {int16_t(pixels_of(pen + c.left)), int16_t(y + c.top), 0, 0, c.x, c.y, c.width, c.height, color, l.texture});
        pen += c.advance;
    }
    return pixels_of(pen);
}
