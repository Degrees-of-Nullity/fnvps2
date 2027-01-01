// Letters in the menus: the font file, version 1, as it lies in memory (format/font.md), and lines of text as quads.
// A text is bytes of Windows-1252; it ends at a zero or where the caller says.
#pragma once
#include "quads.h"
#include "room.h"

struct FontHeader {
    char magic[4]; // FONT
    uint32_t version, sizes, size_offset;
    RoomTexture texture;
};
struct FontSize {
    uint32_t line; // pixels from one line to the next
    uint32_t base; // from a line's top down to where its letters stand
    uint32_t glyph_offset, zero;
};
// Across in dots of the picture, not in pixels.
struct FontGlyph {
    uint16_t x; // in the texture
    uint8_t y, width, height;
    int8_t left, top; // from the pen and from the line's top
    uint8_t advance;
};
static_assert(sizeof(FontHeader) == 32 && sizeof(FontSize) == 16 && sizeof(FontGlyph) == 8);
constexpr uint32_t FONT_FIRST = 32, FONT_CHARACTERS = 224;
constexpr uint32_t FONT_SMALL = 0, FONT_LARGE = 1, FONT_SIZES = 2;

// A message when a font of `size` bytes is damaged, otherwise null.
const char *font_check(const FontHeader *font, uint32_t size);

// A font in one of its sizes, and what the renderer calls its texture.
struct Letters {
    const FontHeader *font;
    uint32_t size;
    uint16_t texture;
};
constexpr uint32_t WHOLE_TEXT = 0xffffffff;

const FontSize &text_size(const Letters &l);
// Pixels across, rounded up. Of a text with several lines, as if they were one.
int text_width(const Letters &l, const char *text, uint32_t length = WHOLE_TEXT);

struct Line {
    uint32_t start, length; // without the spaces at its end
};
// Breaks a text into lines of at most `width` pixels: at every \n, else at spaces and after hyphens, and within a word only
// if it is longer than a line. A line has at least one character, however narrow it is. Fills in the first `most` and
// returns how many there are.
uint32_t text_break(const Letters &l, const char *text, int width, Line *out, uint32_t most);

// Writes one line with its upper left corner at x, y; an alpha of 0x80 in `color` covers. Returns where the next
// character would stand. Letters that find the list full are left out.
int text_write(Quads &q, const Letters &l, int x, int y, const char *text, uint32_t length, uint32_t color);
