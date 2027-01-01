#include "style.h"

#include <string.h>

const char *style_check(const StyleHeader *s, uint32_t size) {
    const auto inside = [size](uint32_t offset, uint64_t count, uint32_t each, uint32_t align) { return offset % align == 0 && count <= size && offset + count * each <= size; };
    if (size < sizeof(StyleHeader) || memcmp(s->magic, "STYL", 4) != 0 || s->version != 1) return "style: not a version 1 file";
    if (!inside(s->palette_offset, 256 + 16, 4, 16) || !inside(s->color_offset, STYLE_COLORS, 4, 4) || !inside(s->piece_offset, STYLE_PARTS, sizeof(StylePiece), 4)) return "style: a table is missing";
    if (!inside(s->picture_offset, s->pictures, sizeof(StylePicture), 4) || !inside(s->texel_offset, s->cuts, PICTURE_BYTES, 16)) return "style: pictures are missing";
    if (!inside(s->name_offset, STYLE_NAMES, STYLE_NAME, 1)) return "style: names are missing";
    for (uint32_t i = 0; i < STYLE_NAMES; ++i)
        if (style_name(s, i)[STYLE_NAME - 1]) return "style: a name without an end";
    if (!inside(s->font_offset, s->font_size, 1, 16)) return "style: the letters are missing";
    if (const char *problem = font_check(style_font(s), s->font_size)) return problem;
    const RoomTexture &sheet = style_font(s)->texture;
    if (sheet.width != SHEET_WIDTH || sheet.height != SHEET_HEIGHT) return "style: a sheet of another size";
    // Once the sheet is in the graphics memory only what lies before it is kept.
    const uint64_t kept = uint64_t(s->font_offset) + sheet.palette_offset;
    const auto before = [kept](uint32_t offset, uint64_t bytes) { return offset + bytes <= kept; };
    if (!before(s->palette_offset, 1088) || !before(s->name_offset, STYLE_NAMES * STYLE_NAME) || !before(s->color_offset, STYLE_COLORS * 4) || !before(s->piece_offset, STYLE_PARTS * sizeof(StylePiece)) ||
        !before(s->picture_offset, uint64_t(s->pictures) * sizeof(StylePicture)) || !before(s->texel_offset, uint64_t(s->cuts) * PICTURE_BYTES)) return "style: the sheet is not last";
    if (s->title_offset) {
        if (!inside(s->title_offset, 1, sizeof(StyleTitle), 4) || !before(s->title_offset, sizeof(StyleTitle))) return "style: the title is missing";
        for (uint32_t i = 0; i < 2; ++i) {
            const RoomTexture &a = style_title(s)->texture[i];
            const uint32_t width = i ? 256 : 512, height = i ? 64 : 256;
            if (a.width != width || a.height != height || !inside(a.palette_offset, 1024, 1, 16) || !inside(a.index_offset, width * height, 1, 16)) return "style: a picture of the title is missing";
            if (!before(a.palette_offset, 1024) || !before(a.index_offset, width * height)) return "style: the sheet is not last";
        }
    }
    // What the disc says before its film. A sentence is letters of the file, from 32 to 126, with a 0 at its end before the sheet, where memory is kept.
    if ((s->pages_offset == 0) != (s->pages == 0) || s->pages > STYLE_PAGES || !inside(s->pages_offset, s->pages, sizeof(StylePage), 4) || !before(s->pages_offset, uint64_t(s->pages) * sizeof(StylePage))) return "style: the pages are missing";
    const uint32_t words_from = s->pages_offset + uint32_t(s->pages * sizeof(StylePage));
    for (uint32_t i = 0; i < s->pages; ++i) {
        const StylePage &a = style_page(s, i);
        if (a.tenths < STYLE_PAGE_LEAST || a.tenths > STYLE_PAGE_MOST) return "style: a page without a time";
        for (uint32_t k = 0; k < 2; ++k) {
            const uint32_t at = k ? a.small : a.large;
            if (at < words_from || at >= kept) return "style: the words of a page are missing"; // header, tables, or behind the sheet
            const char *t = style_words(s, at);
            uint32_t n = 0;
            while (at + n < kept && static_cast<unsigned char>(t[n]) >= 32 && static_cast<unsigned char>(t[n]) < 127) ++n;
            if (at + n >= kept || t[n]) return "style: words that cannot be read";
            if (!k && !n) return "style: a page without words";
        }
    }
    if (s->aim_name_offset) {
        const uint32_t at = s->aim_name_offset;
        if (at >= kept) return "style: the aim name is missing";
        const char *t = style_words(s, at);
        uint32_t n = 0;
        while (at + n < kept && n < STYLE_AIM_NAME && static_cast<unsigned char>(t[n]) >= 32 && static_cast<unsigned char>(t[n]) < 127) ++n;
        if (!n || n >= STYLE_AIM_NAME || at + n >= kept || t[n]) return "style: an aim name that cannot be read";
    }
    const FontSize *sizes = reinterpret_cast<const FontSize *>(reinterpret_cast<const uint8_t *>(style_font(s)) + style_font(s)->size_offset);
    if (!before(s->font_offset + style_font(s)->size_offset, FONT_SIZES * sizeof(FontSize))) return "style: the sheet is not last";
    for (uint32_t i = 0; i < FONT_SIZES; ++i)
        if (!before(s->font_offset + sizes[i].glyph_offset, FONT_CHARACTERS * sizeof(FontGlyph))) return "style: the sheet is not last";
    for (uint32_t i = 0; i < STYLE_COLORS; ++i)
        if (style_color(s, i) >> 24 > 0x80) return "style: a colour that covers more than all";
    for (uint32_t i = 0; i < STYLE_PARTS; ++i) {
        const StylePiece &p = style_piece(s, StylePart(i));
        if (!p.width || !p.height || p.x + p.width > SHEET_WIDTH || p.y + p.height > SHEET_HEIGHT) return "style: a piece outside the sheet";
    }
    const auto *p = reinterpret_cast<const StylePicture *>(reinterpret_cast<const uint8_t *>(s) + s->picture_offset);
    for (uint32_t i = 0; i < s->pictures; ++i)
        if (!p[i].width || !p[i].height || p[i].cut >= s->cuts || (i && p[i].of <= p[i - 1].of)) return "style: bad pictures";
    return nullptr;
}

const StylePicture *style_picture(const StyleHeader *s, uint32_t of, const uint8_t *&texels) {
    const auto *p = reinterpret_cast<const StylePicture *>(reinterpret_cast<const uint8_t *>(s) + s->picture_offset);
    uint32_t low = 0, high = s->pictures;
    while (low < high) {
        const uint32_t half = (low + high) / 2;
        if (p[half].of < of) low = half + 1;
        else high = half;
    }
    if (low == s->pictures || p[low].of != of) return nullptr;
    texels = reinterpret_cast<const uint8_t *>(s) + s->texel_offset + p[low].cut * PICTURE_BYTES;
    return p + low;
}
