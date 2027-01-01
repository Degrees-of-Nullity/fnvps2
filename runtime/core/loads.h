// Loading pages shown while a place is read (format/loads.md, docs/invariants.md 25.1-25.5).
// Platform-free: tested directly on the PC.
#pragma once
#include "text.h"
#include <stdint.h>

constexpr uint32_t LOADS_SECTOR = 2048;
constexpr uint32_t LOADS_HEAD_SIZE = 80;
constexpr uint32_t LOADS_MAX_HEAD = 2048;
constexpr uint32_t LOADS_BLOCK_HEAD = 32;
constexpr uint32_t LOADS_TIP_ENTRY = 12;
constexpr uint32_t LOADS_PIC_ENTRY = 8;
constexpr uint32_t LOADS_REC_ENTRY = 2;
constexpr uint32_t LOADS_LOC_ENTRY = 12;
constexpr uint32_t LOADS_EMBLEM_HEAD = 16;
constexpr uint32_t LOADS_EMBLEM2_TEX = 8;
constexpr uint32_t LOADS_EMBLEM2_PIECE = 16;
constexpr uint32_t LOADS_MAX_EMBLEM_TEX = 4;
constexpr uint32_t LOADS_MAX_EMBLEM_PIECES = 8;
constexpr uint32_t LOADS_PAGE_W = 512;
constexpr uint32_t LOADS_PAGE_H = 256;
constexpr uint32_t LOADS_PALETTE_BYTES = 256 * 4;
constexpr uint32_t LOADS_PIXEL_BYTES = LOADS_PAGE_W * LOADS_PAGE_H;
constexpr int32_t LOADS_GRID_REACH = 2;
constexpr int32_t LOADS_TIP_PAD = 16;   // same INSIDE measure as runtime/play/menu_inner.h
constexpr int32_t LOADS_SAFE_LEFT = 38; // same 90% screen safe area as runtime/play/menu_inner.h
constexpr int32_t LOADS_SAFE_RIGHT = 602;
constexpr int32_t LOADS_SAFE_TOP = 28;
constexpr int32_t LOADS_SAFE_BOTTOM = 418;
constexpr uint32_t LOADS_DMA_WORDS = 4096; // 16 KiB temporary flat-piece chain buffer during load()

struct LoadsHead {
    char magic[4]; // LOAD
    uint32_t version;
    uint32_t head_bytes;
    uint32_t file_sectors;
    uint16_t pic_count;
    uint16_t generic_count;
    uint16_t rec_count;
    uint16_t loc_count;
    uint16_t tip_x, tip_y, tip_w, tip_h;
    uint32_t tip_color;
    uint8_t tip_align, tip_font, max_lines, flags;
    uint16_t pic_off, rec_off, loc_off, zero0;
    uint32_t emblem_sector, emblem_bytes;
    uint32_t film_sector, film_bytes, film_kind, film_reserved;
    uint32_t map_sector, map_bytes; // v2 only (must be 0 in v1): optional WMAP v1 tail (law 30.1)
};
struct LoadsPic {
    uint32_t sector, bytes;
};
struct LoadsRec {
    uint8_t pic, tip;
};
struct LoadsLoc {
    uint32_t id;
    int16_t x, y;
    uint16_t rec;
    uint8_t kind, zero;
};
struct LoadsBlock {
    char magic[4]; // LPAG
    uint16_t tip_count, width, height, zero0;
    uint32_t tips_off, palette_off, pixels_off, bytes, crc32;
};
struct LoadsTip {
    uint32_t form_id, offset;
    uint16_t length, lines;
};
struct LoadsEmblem {
    char magic[4]; // LEMB (plain mark, no ball/bars)
    uint16_t width, height;
    uint32_t bytes, crc32;
};
struct LoadsEmblem2 {
    char magic[4]; // LEM2 (multi-piece emblem from player's install)
    uint8_t tex_count, piece_count;
    uint16_t period_ms;
    uint32_t bytes, crc32;
};
struct LoadsEmblemTex {
    uint16_t width, height;
    uint32_t data_off;
};
struct LoadsEmblemPiece {
    uint8_t tex;
    int8_t spin;
    int16_t angle_q;
    int16_t cx_q, cy_q, px_q, py_q;
    uint16_t sw_q, sh_q;
};
static_assert(sizeof(LoadsHead) == LOADS_HEAD_SIZE);
static_assert(sizeof(LoadsPic) == LOADS_PIC_ENTRY);
static_assert(sizeof(LoadsRec) == LOADS_REC_ENTRY);
static_assert(sizeof(LoadsLoc) == LOADS_LOC_ENTRY);
static_assert(sizeof(LoadsBlock) == LOADS_BLOCK_HEAD);
static_assert(sizeof(LoadsTip) == LOADS_TIP_ENTRY);
static_assert(sizeof(LoadsEmblem) == LOADS_EMBLEM_HEAD);
static_assert(sizeof(LoadsEmblem2) == LOADS_EMBLEM_HEAD);
static_assert(sizeof(LoadsEmblemTex) == LOADS_EMBLEM2_TEX);
static_assert(sizeof(LoadsEmblemPiece) == LOADS_EMBLEM2_PIECE);

inline const LoadsPic *loads_pics(const LoadsHead *h) {
    return reinterpret_cast<const LoadsPic *>(reinterpret_cast<const uint8_t *>(h) + h->pic_off);
}
inline const LoadsRec *loads_recs(const LoadsHead *h) {
    return reinterpret_cast<const LoadsRec *>(reinterpret_cast<const uint8_t *>(h) + h->rec_off);
}
inline const LoadsLoc *loads_locs(const LoadsHead *h) {
    return reinterpret_cast<const LoadsLoc *>(reinterpret_cast<const uint8_t *>(h) + h->loc_off);
}

// IEEE CRC-32 with a tiny 16-entry nibble table (64 B rodata).
uint32_t loads_crc32(const uint8_t *bytes, uint32_t len, uint32_t crc_off = 0xffffffffu);

// Null when valid, otherwise a short error message (law 25.3).
const char *loads_check_head(const uint8_t *head, uint32_t head_buf_bytes, uint32_t file_size);
const char *loads_check_block(const LoadsHead *head, const uint8_t *block, uint32_t block_bytes, uint32_t pic_index);
const char *loads_check_emblem(const uint8_t *block, uint32_t block_bytes);

// Pointer to the NUL-terminated tip text inside a validated block.
const char *loads_block_tip(const uint8_t *block, uint32_t tip_index);

// Independent selector counter: never touches the play RNG or digest (laws 25.1, 25.5).
struct LoadsSelector {
    uint32_t counter;
    uint16_t last_rec;
    uint8_t has_last;
    uint8_t pad;
};
// Returns record index in 0..head->rec_count, or -1 if none matches.
int32_t loads_choose(LoadsSelector &sel, const LoadsHead *head, uint32_t interior_form, uint32_t world_form, int32_t gx, int32_t gy);

// Law 25.2 order state machine: page ready -> reading -> page finished -> textures of the new place -> first picture.
struct LoadsHooks {
    void (*page_draw)(void *ctx, float angle);
    void (*page_wait)(void *ctx);
    void (*read_place)(void *ctx, void (*tick)(float angle));
    void (*upload_textures)(void *ctx);
    void (*first_frame)(void *ctx);
};
void loads_run(bool page_ready, const LoadsHooks &hooks, void *ctx);

// Builds a standalone flat-piece DMA chain for one loading-page frame into `at` (up to `max_words`).
// Does not use Stage or renderer_draw. Returns the end pointer.
// Resolved texture + geometry for one LEM2 piece drawn on the console.
struct LoadsLayer {
    uint64_t tex0;
    uint16_t tex_w, tex_h;
    LoadsEmblemPiece piece;
};

struct LoadsDraw {
    const LoadsHead *head;
    const FontHeader *font;
    const char *tip;
    uint64_t sheet_tex0;
    uint64_t page_tex0;
    uint64_t emblem_tex0; // plain LEMB mark when layer_count == 0; 0: geometric ring fallback (no ball)
    const LoadsLayer *layers;
    uint32_t frame_address;
    float angle;          // radians, clockwise loop angle (1 rev per period_ms)
    uint16_t emblem_w, emblem_h;
    uint8_t layer_count;
    uint8_t pad;
};
uint32_t *loads_chain_build(uint32_t *at, uint32_t max_words, const LoadsDraw &d);
