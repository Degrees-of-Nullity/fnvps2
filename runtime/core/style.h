// How the interface looks: the style file, version 1, as it lies in memory (format/style.md). Letters, the pieces of the frame, colours and
// pictures of things. The converter writes one from the player's own copy, roomtool one for Kilnlight; nobody here asks which it is.
#pragma once
#include "text.h"

enum StyleColor : uint32_t {
    STYLE_TEXT, STYLE_SECOND, STYLE_LOW, // what is read, what is beside it, what is out of reach
    STYLE_WRONG, STYLE_GOOD, STYLE_ACCENT, STYLE_RULE,
    STYLE_PAGE, STYLE_PLATE, STYLE_DEEP, // behind a page, behind a key, where something is entered
    STYLE_CHOSEN, STYLE_ON, STYLE_ON_SECOND, // the bar of what is selected, and the letters on it
    STYLE_SHADE, STYLE_BLOOD,            // behind what is read while walking; from the side of a blow
    STYLE_CROSS, STYLE_CIRCLE, STYLE_SQUARE, STYLE_TRIANGLE, STYLE_KEY, STYLE_KEY_TEXT, // signs of the controller
    STYLE_COLORS
};
enum StylePart : uint32_t {
    PART_FADES_RIGHT, PART_FADES_LEFT, PART_FADES_DOWN, PART_FADES_UP, PART_SHADE_RIGHT, PART_SHADE_LEFT, // from full to nothing, made as large as wanted
    PART_CROSS, PART_CIRCLE, PART_SQUARE, PART_TRIANGLE,
    PART_SIGHT, PART_TICK, PART_STRIP, // the cross; one piece of the bar of health; the compass, once around from the north
    PART_LEFT, PART_RIGHT,             // the frames of health and of rounds
    STYLE_PARTS
};
struct StyleHeader {
    char magic[4]; // STYL
    uint32_t version, font_offset, font_size;
    uint32_t palette_offset; // 256 colours for letters without their dark edge, 16 for the pictures of things
    uint32_t color_offset, piece_offset;
    uint32_t picture_offset, pictures, texel_offset, cuts;
    uint32_t name_offset; // STYLE_NAMES names of the game for its title, each of 64 bytes with a 0 at its end
    uint32_t title_offset;            // 0: no pictures for the title
    uint32_t pages_offset, pages;     // what the disc says before its opening film: offset of table, or 0 with no pages (48.1)
    uint32_t aim_name_offset;         // #213.2: offset of short aimed-fire mode name (NUL-terminated ASCII, < 12 B), or 0 when absent
};
struct StylePiece { uint16_t x, y, width, height; }; // of the sheet, in texels
struct StylePicture {
    uint32_t of;            // the number of a form, or STYLE_VALUE and that of an attribute or a skill; ascending
    uint16_t width, height; // of the thing itself: its texels are stretched to PICTURE_WIDTH x PICTURE_HEIGHT
    uint16_t cut, zero;     // which texels: many things share them
};
// A page before the opening film: how long it stands, in tenths of a second from STYLE_PAGE_LEAST to STYLE_PAGE_MOST; and where its two sentences
// lie, offsets from the style's beginning to bytes of 32 to 126 with a 0 at the end. The small one under the large one may be empty.
struct StylePage { uint32_t tenths, large, small; };
static_assert(sizeof(StyleHeader) == 64 && sizeof(StylePiece) == 8 && sizeof(StylePicture) == 12 && sizeof(StylePage) == 12);
constexpr uint32_t STYLE_VALUE = 0xfffe0000;
constexpr uint32_t SHEET_WIDTH = 512, SHEET_HEIGHT = 256;
constexpr uint32_t STYLE_PAGES = 4, STYLE_PAGE_LEAST = 10, STYLE_PAGE_MOST = 600;

// The menus' textures, by their numbers for a Quad: the sheet, the same without dark edges, and the one place for the picture of a thing.
// The last ones are there only while the title or map tab is shown.
enum : uint16_t { SHEET, SHEET_FLAT, SHEET_PICTURE, SHEET_TITLE, SHEET_LOGO, SHEET_MAP, SHEET_SHADOW, SHEETS };
constexpr uint32_t STYLE_NAMES = 2, STYLE_NAME = 64, STYLE_AIM_NAME = 12;

// What lies behind the title, and the name of the game as a picture: a part of the style, where there are such pictures.
struct StyleTitle { RoomTexture texture[2]; }; // 512 x 256 and 256 x 64; their offsets count from the style's beginning
static_assert(sizeof(StyleTitle) == 32);

// A message when a style of `size` bytes is damaged, otherwise null.
const char *style_check(const StyleHeader *style, uint32_t size);

inline const FontHeader *style_font(const StyleHeader *s) { return reinterpret_cast<const FontHeader *>(reinterpret_cast<const uint8_t *>(s) + s->font_offset); }
inline Letters style_small(const StyleHeader *s) { return {style_font(s), FONT_SMALL, SHEET}; }
inline Letters style_large(const StyleHeader *s) { return {style_font(s), FONT_LARGE, SHEET}; }
inline uint32_t style_color(const StyleHeader *s, uint32_t which) { return reinterpret_cast<const uint32_t *>(reinterpret_cast<const uint8_t *>(s) + s->color_offset)[which]; }
inline const StylePiece &style_piece(const StyleHeader *s, StylePart which) { return reinterpret_cast<const StylePiece *>(reinterpret_cast<const uint8_t *>(s) + s->piece_offset)[which]; }
inline const StyleTitle *style_title(const StyleHeader *s) { return s->title_offset ? reinterpret_cast<const StyleTitle *>(reinterpret_cast<const uint8_t *>(s) + s->title_offset) : nullptr; }
inline const char *style_name(const StyleHeader *s, uint32_t which) { return reinterpret_cast<const char *>(s) + s->name_offset + which * STYLE_NAME; }
// The pages before the film, which `style_check` has found whole: `style_page(s, i)` for i below `s->pages`, and its sentences by
// `style_words`. Null when there are none.
inline const StylePage *style_pages(const StyleHeader *s) { return s->pages_offset ? reinterpret_cast<const StylePage *>(reinterpret_cast<const uint8_t *>(s) + s->pages_offset) : nullptr; }
inline const StylePage &style_page(const StyleHeader *s, uint32_t which) { return style_pages(s)[which]; }
inline const char *style_words(const StyleHeader *s, uint32_t offset) { return reinterpret_cast<const char *>(s) + offset; }
inline const char *style_aim_name(const StyleHeader *s) { return s->aim_name_offset ? style_words(s, s->aim_name_offset) : ""; }
// The picture of a form or a value; null: there is none.
const StylePicture *style_picture(const StyleHeader *s, uint32_t of, const uint8_t *&texels);
