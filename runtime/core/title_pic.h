// Checks, selection, and save-place lookup for TITLES.DAT version 2 (laws 47.2, 51.1, 51.2, #181).
// Platform-free: also compiled on PC by corecheck.
#pragma once
#include <stdint.h>

constexpr uint32_t TITLE_PIC_SECTOR = 2048;
constexpr uint32_t TITLE_PIC_VERSION = 2;
constexpr uint32_t TITLE_PIC_MAX_COUNT = 32;
constexpr uint32_t TITLE_PIC_MAX_PLACES = 443;
constexpr uint32_t TITLE_PIC_ENTRIES_OFFSET = 16;
constexpr uint32_t TITLE_PIC_PLACES_OFFSET = 272;
constexpr uint32_t TITLE_PIC_PLACE_TABLE_OFFSET = 276;
constexpr uint32_t TITLE_PIC_WIDTH = 512;
constexpr uint32_t TITLE_PIC_HEIGHT = 256;
constexpr uint32_t TITLE_PIC_PAL_BYTES = 256 * 4;
constexpr uint32_t TITLE_PIC_PIX_BYTES = TITLE_PIC_WIDTH * TITLE_PIC_HEIGHT;
constexpr uint32_t TITLE_PIC_DATA_BYTES = TITLE_PIC_PAL_BYTES + TITLE_PIC_PIX_BYTES; // 132,096 B
constexpr uint32_t TITLE_PIC_SECTORS = (TITLE_PIC_DATA_BYTES + TITLE_PIC_SECTOR - 1) / TITLE_PIC_SECTOR; // 65
constexpr uint32_t TITLE_PIC_FADE_FRAMES = 10; // 1/3 s at 30 fps

struct TitlePicEntry {
    uint32_t first_sector;
    uint32_t crc32;
};

struct TitlePlaceEntry {
    uint16_t place;
    uint8_t picture;
    uint8_t zero;
};

struct TitlePicHeader {
    uint32_t count;
    uint32_t title_count;
    uint16_t place_count;
    uint16_t zero;
    TitlePicEntry entries[TITLE_PIC_MAX_COUNT];
    TitlePlaceEntry places[TITLE_PIC_MAX_PLACES];
};

// Validates sector 0 of TITLES.DAT v2 against `file_bytes`. Returns null if valid, or a short error string.
const char *title_pic_check_header(const uint8_t *sector0, uint32_t sector0_bytes, uint32_t file_bytes, TitlePicHeader &out);

// Validates the 132,096-byte palette + pixels buffer of a single picture against its expected CRC-32.
bool title_pic_check_data(const uint8_t *data, uint32_t bytes, uint32_t expected_crc);

// Binary search for `place` in `header.places[0..place_count]`. Returns picture index [0, count) or -1.
int32_t title_pic_for_place(const TitlePicHeader &header, uint16_t place);

// Picks a random title picture index in [0, title_count). When `deterministic` is true (bot/tests), returns 0.
// When `title_count > 1` and `deterministic` is false, never returns `last_shown` twice in a row.
// Returns 0 when `title_count == 0`.
uint32_t title_pic_pick(uint32_t title_count, uint32_t clock, int32_t last_shown, bool deterministic);

// #181 / #177 title save-place selection and 1/3 s fade math (laws 51.1, 51.2).
struct TitleSaveTarget {
    bool has_place;
    uint16_t place;
};

TitleSaveTarget title_pic_pick_save_place(
    bool on_title, bool ask_load_listed, uint32_t cursor,
    bool has_waiting, uint16_t waiting_place,
    bool has_newest, uint16_t newest_place,
    bool pick_good, uint16_t pick_place);

struct TitlePicFade {
    bool active;
    uint8_t frame;
};

// Maps frame in 1..TITLE_PIC_FADE_FRAMES monotonically to alpha in 1..0x80 (never 0, which menu_draw treats as opaque).
uint8_t title_pic_fade_alpha(uint32_t frame);
void title_pic_fade_start(TitlePicFade &fade);
uint8_t title_pic_fade_step(TitlePicFade &fade);
