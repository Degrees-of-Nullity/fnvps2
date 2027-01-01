#include "loads.h"
#include "writer.h"

#include <math.h>
#include <string.h>

namespace {

constexpr uint32_t PSM_16 = 2;
constexpr uint32_t SPRITE = 6, STRIP = 4, TEXTURED = 1 << 4, BLENDED = 1 << 6, BY_TEXEL = 1 << 8;
constexpr uint32_t BAND_ALPHA = 0x5f; // ~0.74 black, matching ~0.26 pass-through of loading_text_bar
constexpr uint32_t MAX_TIP_LINES = 16;

constexpr uint32_t NIBBLE[16] = {
    0x00000000u, 0x1db71064u, 0x3b6e20c8u, 0x26d930acu,
    0x76dc4190u, 0x6b6b51f4u, 0x4db26158u, 0x5005713cu,
    0xedb88320u, 0xf00f9344u, 0xd6d6a3e8u, 0xcb61b38cu,
    0x9b64c2b0u, 0x86d3d2d4u, 0xa00ae278u, 0xbdbdf21cu,
};

uint32_t crc_byte(uint32_t crc, uint8_t b) {
    crc ^= b;
    crc = (crc >> 4) ^ NIBBLE[crc & 15];
    crc = (crc >> 4) ^ NIBBLE[crc & 15];
    return crc;
}

uint16_t u16_at(const uint8_t *p) { return uint16_t(p[0] | uint16_t(p[1]) << 8); }
int16_t i16_at(const uint8_t *p) { return int16_t(u16_at(p)); }
uint32_t u32_at(const uint8_t *p) {
    return uint32_t(p[0]) | uint32_t(p[1]) << 8 | uint32_t(p[2]) << 16 | uint32_t(p[3]) << 24;
}

#ifdef _EE
#define LOADS_ERR(msg) "e"
#else
#define LOADS_ERR(msg) (msg)
#endif

constexpr uint64_t DEFAULT_DITHER = 0x6273041573621504ull;
constexpr float ASPECT_4_3 = 128.0f / 149.33333f;
constexpr float PI_F = 3.14159265f;
constexpr float COS_45 = 0.70710678f;

int32_t abs_i32(int32_t v) { return v < 0 ? -v : v; }

bool span_end(uint32_t sec, uint32_t bytes, uint32_t min_bytes, uint32_t file_sectors, uint64_t *end_out) {
    if (sec == 0 || bytes < min_bytes) return false;
    const uint64_t secs = (uint64_t(bytes) + LOADS_SECTOR - 1) / LOADS_SECTOR;
    const uint64_t end = uint64_t(sec) + secs;
    if (end > file_sectors) return false;
    *end_out = end;
    return true;
}

bool loc_matches(const LoadsLoc &loc, uint32_t interior, uint32_t world, int32_t gx, int32_t gy) {
    if (loc.kind == 0) return (interior && loc.id == interior) || (world && loc.id == world);
    if (loc.kind == 1) return world && loc.id == world && abs_i32(gx - loc.x) <= LOADS_GRID_REACH && abs_i32(gy - loc.y) <= LOADS_GRID_REACH;
    return false;
}

#ifndef _EE
struct Range {
    uint64_t start, end;
};

void sort_ranges(Range *r, uint32_t n) {
    for (uint32_t i = 1; i < n; ++i) {
        const Range key = r[i];
        uint32_t j = i;
        while (j > 0 && r[j - 1].start > key.start) {
            r[j] = r[j - 1];
            --j;
        }
        r[j] = key;
    }
}
#endif

uint64_t screen_at_f(float x, float y) {
    int32_t sx = int32_t((2048.0f - float(SCREEN_WIDTH / 2) + x) * 16.0f + 0.5f);
    int32_t sy = int32_t((2048.0f - float(SCREEN_HEIGHT / 2) + y) * 16.0f + 0.5f);
    if (sx < 0) sx = 0;
    if (sx > 65535) sx = 65535;
    if (sy < 0) sy = 0;
    if (sy > 65535) sy = 65535;
    return uint64_t(sx) | uint64_t(sy) << 16;
}

} // namespace

uint32_t loads_crc32(const uint8_t *bytes, uint32_t len, uint32_t crc_off) {
    uint32_t crc = 0xffffffffu;
    for (uint32_t i = 0; i < len; ++i) {
        const bool zero = crc_off != 0xffffffffu && i >= crc_off && i < crc_off + 4;
        crc = crc_byte(crc, zero ? 0 : bytes[i]);
    }
    return ~crc;
}

const char *loads_check_head(const uint8_t *buf, uint32_t buf_bytes, uint32_t file_size) {
    if (!buf || buf_bytes < LOADS_HEAD_SIZE || file_size < LOADS_HEAD_SIZE) return LOADS_ERR("loads: truncated head");
    if (memcmp(buf, "LOAD", 4) != 0) return LOADS_ERR("loads: bad magic");
    const uint32_t version = u32_at(buf + 4);
    if (version != 1 && version != 2) return LOADS_ERR("loads: unknown version");
    const uint32_t head_bytes = u32_at(buf + 8);
    const uint32_t file_sectors = u32_at(buf + 12);
    if (head_bytes < LOADS_HEAD_SIZE || head_bytes > LOADS_MAX_HEAD || head_bytes > buf_bytes || head_bytes > file_size) return LOADS_ERR("loads: head size out of range");
    if (file_sectors == 0 || uint64_t(file_sectors) * LOADS_SECTOR > file_size) return LOADS_ERR("loads: file shorter than header says");
    const uint32_t pic_count = u16_at(buf + 16);
    const uint32_t generic_count = u16_at(buf + 18);
    const uint32_t rec_count = u16_at(buf + 20);
    const uint32_t loc_count = u16_at(buf + 22);
    if (pic_count == 0 || pic_count > 255 || rec_count == 0 || generic_count > rec_count) return LOADS_ERR("loads: bad table counts");
    const uint32_t tip_x = u16_at(buf + 24), tip_y = u16_at(buf + 26), tip_w = u16_at(buf + 28), tip_h = u16_at(buf + 30);
    const uint32_t tip_color = u32_at(buf + 32);
    const uint8_t tip_align = buf[36], tip_font = buf[37], max_lines = buf[38], flags = buf[39];
    if (flags != 0 || tip_font > 1 || max_lines == 0 || tip_w == 0 || tip_h == 0 || tip_x + tip_w > UI_WIDTH || tip_y + tip_h > UI_HEIGHT || (tip_color >> 24) > 0x80) return LOADS_ERR("loads: bad tip box");
    if (tip_align != 1 && tip_align != 2 && tip_align != 4) return LOADS_ERR("loads: bad tip align");
    const uint32_t pic_off = u16_at(buf + 40), rec_off = u16_at(buf + 42), loc_off = u16_at(buf + 44);
    const uint32_t map_sector = u32_at(buf + 72), map_bytes = u32_at(buf + 76);
    if (u16_at(buf + 46) != 0 || u32_at(buf + 68) != 0) return LOADS_ERR("loads: non-zero reserved field");
    if (version == 1 && (map_sector != 0 || map_bytes != 0)) return LOADS_ERR("loads: non-zero reserved field");
    const uint64_t pic_end = uint64_t(pic_off) + uint64_t(pic_count) * LOADS_PIC_ENTRY;
    const uint64_t rec_end = uint64_t(rec_off) + uint64_t(rec_count) * LOADS_REC_ENTRY;
    const uint64_t loc_end = uint64_t(loc_off) + uint64_t(loc_count) * LOADS_LOC_ENTRY;
    if ((pic_off & 3) || (rec_off & 1) || (loc_off & 3) || pic_off < LOADS_HEAD_SIZE || rec_off < pic_end || loc_off < rec_end || loc_end > head_bytes) return LOADS_ERR("loads: bad table offsets");

#ifndef _EE
    Range ranges[256];
    uint32_t rcount = 0;
#endif
    uint64_t last_load_end = 1;
    for (uint32_t i = 0; i < pic_count; ++i) {
        const uint8_t *p = buf + pic_off + i * LOADS_PIC_ENTRY;
        const uint32_t sec = u32_at(p), bytes = u32_at(p + 4);
        uint64_t end = 0;
        if (!span_end(sec, bytes, LOADS_BLOCK_HEAD, file_sectors, &end)) return LOADS_ERR("loads: bad picture entry");
        if (end > last_load_end) last_load_end = end;
#ifndef _EE
        ranges[rcount++] = {sec, end};
#endif
    }
    const uint32_t emblem_sector = u32_at(buf + 48), emblem_bytes = u32_at(buf + 52);
    if ((emblem_sector == 0) != (emblem_bytes == 0)) return LOADS_ERR("loads: bad emblem fields");
    if (emblem_sector != 0) {
        uint64_t end = 0;
        if (!span_end(emblem_sector, emblem_bytes, LOADS_EMBLEM_HEAD, file_sectors, &end)) return LOADS_ERR("loads: bad emblem span");
        if (end > last_load_end) last_load_end = end;
#ifndef _EE
        ranges[rcount++] = {emblem_sector, end};
#endif
    }
#ifndef _EE
    sort_ranges(ranges, rcount);
    for (uint32_t i = 1; i < rcount; ++i)
        if (ranges[i - 1].end > ranges[i].start) return LOADS_ERR("loads: overlapping blocks");
#endif

    const uint32_t film_sector = u32_at(buf + 56), film_bytes = u32_at(buf + 60), film_kind = u32_at(buf + 64);
    if ((film_sector == 0) != (film_bytes == 0) || (film_sector == 0) != (film_kind == 0) || film_kind > 2) return LOADS_ERR("loads: bad film tail fields");
    uint64_t last_tail_end = last_load_end;
    if (film_sector != 0) {
        uint64_t end = 0;
        if (!span_end(film_sector, film_bytes, 1, file_sectors, &end) || uint64_t(film_sector) < last_load_end) return LOADS_ERR("loads: film tail out of range");
        if (end > last_tail_end) last_tail_end = end;
    }
    if ((map_sector == 0) != (map_bytes == 0)) return LOADS_ERR("loads: bad map tail fields");
    if (map_sector != 0) {
        uint64_t end = 0;
        if (!span_end(map_sector, map_bytes, 64, file_sectors, &end) || uint64_t(map_sector) < last_tail_end || map_bytes > 24576u) return LOADS_ERR("loads: map tail out of range");
    }
    for (uint32_t i = 0; i < rec_count; ++i) {
        if (buf[rec_off + i * LOADS_REC_ENTRY] >= pic_count) return LOADS_ERR("loads: record picture out of range");
    }
    for (uint32_t i = 0; i < loc_count; ++i) {
        const uint8_t *l = buf + loc_off + i * LOADS_LOC_ENTRY;
        const int16_t x = i16_at(l + 4), y = i16_at(l + 6);
        const uint16_t rec = u16_at(l + 8);
        const uint8_t kind = l[10], zero = l[11];
        if (zero != 0 || kind > 1 || (kind == 0 && (x != 0 || y != 0)) || rec < generic_count || rec >= rec_count) return LOADS_ERR("loads: bad location entry");
    }
    return nullptr;
}

const char *loads_check_block(const LoadsHead *head, const uint8_t *block, uint32_t block_bytes, uint32_t pic_index) {
    if (!head || !block || pic_index >= head->pic_count) return LOADS_ERR("loads: bad picture index");
    const LoadsPic &entry = loads_pics(head)[pic_index];
    if (block_bytes < entry.bytes || entry.bytes < LOADS_BLOCK_HEAD) return LOADS_ERR("loads: block truncated");
    if (memcmp(block, "LPAG", 4) != 0 || u16_at(block + 10) != 0 || u32_at(block + 24) != entry.bytes) return LOADS_ERR("loads: bad block header");
    if (loads_crc32(block, entry.bytes, 28) != u32_at(block + 28)) return LOADS_ERR("loads: block CRC mismatch");
    const uint32_t tip_count = u16_at(block + 4), w = u16_at(block + 6), h = u16_at(block + 8);
    if (tip_count == 0 || w != LOADS_PAGE_W || h != LOADS_PAGE_H) return LOADS_ERR("loads: bad block size");
    const uint32_t tips_off = u32_at(block + 12), pal_off = u32_at(block + 16), pix_off = u32_at(block + 20);
    const uint64_t entries_end = uint64_t(LOADS_BLOCK_HEAD) + uint64_t(tip_count) * LOADS_TIP_ENTRY;
    if (tips_off != entries_end || (pal_off & 15) || (pix_off & 15) || pal_off < tips_off || uint64_t(pal_off) + LOADS_PALETTE_BYTES > pix_off || uint64_t(pix_off) + LOADS_PIXEL_BYTES != entry.bytes) return LOADS_ERR("loads: bad block offsets");
    for (uint32_t i = 0; i < tip_count; ++i) {
        const uint8_t *t = block + LOADS_BLOCK_HEAD + i * LOADS_TIP_ENTRY;
        const uint32_t rel = u32_at(t + 4);
        const uint32_t tlen = u16_at(t + 8), lines = u16_at(t + 10);
        const uint64_t t0 = uint64_t(tips_off) + rel;
        const uint64_t t1 = t0 + tlen;
        if (tlen == 0 || t1 >= pal_off || block[t1] != 0 || lines == 0 || lines > head->max_lines) return LOADS_ERR("loads: bad tip entry");
    }
    const LoadsRec *recs = loads_recs(head);
    for (uint32_t i = 0; i < head->rec_count; ++i)
        if (recs[i].pic == pic_index && recs[i].tip >= tip_count) return LOADS_ERR("loads: record tip out of range");
    return nullptr;
}

const char *loads_check_emblem(const uint8_t *block, uint32_t block_bytes) {
    if (!block || block_bytes < LOADS_EMBLEM_HEAD) return LOADS_ERR("loads: bad emblem header");
    const uint32_t bytes = u32_at(block + 8);
    if (bytes != block_bytes || loads_crc32(block, bytes, 12) != u32_at(block + 12)) return LOADS_ERR("loads: bad emblem CRC or length");
    if (memcmp(block, "LEMB", 4) == 0) {
        const uint32_t w = u16_at(block + 4), h = u16_at(block + 6);
        if (w < 16 || w > 256 || h < 16 || h > 256 || (w & (w - 1)) || (h & (h - 1))) return LOADS_ERR("loads: bad emblem size");
        if (uint64_t(LOADS_EMBLEM_HEAD) + uint64_t(w) * h / 2 != bytes) return LOADS_ERR("loads: bad emblem length");
        return nullptr;
    }
    if (memcmp(block, "LEM2", 4) == 0) {
        const uint32_t tex_count = block[4], piece_count = block[5], period_ms = u16_at(block + 6);
        if (tex_count == 0 || tex_count > LOADS_MAX_EMBLEM_TEX || piece_count == 0 || piece_count > LOADS_MAX_EMBLEM_PIECES || period_ms < 100 || period_ms > 60000) return LOADS_ERR("loads: bad LEM2 header");
        const uint32_t piece_off = LOADS_EMBLEM_HEAD + tex_count * LOADS_EMBLEM2_TEX;
        const uint32_t data_min = (piece_off + piece_count * LOADS_EMBLEM2_PIECE + 3u) & ~3u;
        if (data_min > bytes) return LOADS_ERR("loads: LEM2 table truncated");
        for (uint32_t i = 0; i < tex_count; ++i) {
            const uint8_t *t = block + LOADS_EMBLEM_HEAD + i * LOADS_EMBLEM2_TEX;
            const uint32_t w = u16_at(t), h = u16_at(t + 2), off = u32_at(t + 4);
            if (w < 16 || w > 256 || h < 16 || h > 256 || (w & (w - 1)) || (h & (h - 1)) || (off & 3) || off < data_min) return LOADS_ERR("loads: bad LEM2 texture");
            if (uint64_t(off) + uint64_t(w) * h / 2 > bytes) return LOADS_ERR("loads: LEM2 texture out of bounds");
        }
        for (uint32_t i = 0; i < piece_count; ++i) {
            const uint8_t *p = block + piece_off + i * LOADS_EMBLEM2_PIECE;
            const uint32_t tex = p[0], sw = u16_at(p + 12), sh = u16_at(p + 14);
            const int8_t spin = static_cast<int8_t>(p[1]);
            if (tex >= tex_count || spin < -8 || spin > 8 || sw == 0 || sh == 0) return LOADS_ERR("loads: bad LEM2 piece");
        }
        return nullptr;
    }
    return LOADS_ERR("loads: unknown emblem magic");
}

const char *loads_block_tip(const uint8_t *block, uint32_t tip_index) {
    const uint32_t tips_off = u32_at(block + 12);
    const uint32_t rel = u32_at(block + LOADS_BLOCK_HEAD + tip_index * LOADS_TIP_ENTRY + 4);
    return reinterpret_cast<const char *>(block + tips_off + rel);
}

int32_t loads_choose(LoadsSelector &sel, const LoadsHead *head, uint32_t interior, uint32_t world, int32_t gx, int32_t gy) {
    if (!head || head->rec_count == 0) return -1;
    // Match Rust Selector::choose: sorted deduplicated own records matching destination, and 0..generic_count.
    const LoadsLoc *locs = loads_locs(head);
    uint16_t own[256];
    uint32_t own_count = 0;
    for (uint32_t i = 0; i < head->loc_count && own_count < 256; ++i) {
        if (!loc_matches(locs[i], interior, world, gx, gy)) continue;
        const uint16_t r = locs[i].rec;
        bool dup = false;
        for (uint32_t k = 0; k < own_count; ++k) dup = dup || own[k] == r;
        if (!dup) own[own_count++] = r;
    }
    for (uint32_t i = 1; i < own_count; ++i) {
        const uint16_t key = own[i];
        uint32_t j = i;
        while (j > 0 && own[j - 1] > key) {
            own[j] = own[j - 1];
            --j;
        }
        own[j] = key;
    }
    const uint32_t gen_count = head->generic_count;
    if (!own_count && !gen_count) return -1;
    const bool use_own = !gen_count || (own_count && (sel.counter & 1) == 0);
    const uint32_t primary_len = use_own ? own_count : gen_count;
    const uint32_t slot = (sel.counter >> 1) % primary_len;
    const auto primary_at = [&](uint32_t idx) -> uint16_t { return use_own ? own[idx] : uint16_t(idx); };
    uint16_t pick = primary_at(slot);
    if (sel.has_last && pick == sel.last_rec) {
        if (primary_len > 1) {
            pick = primary_at((slot + 1) % primary_len);
        } else {
            const uint32_t sec_len = use_own ? gen_count : own_count;
            for (uint32_t k = 0; k < sec_len; ++k) {
                const uint16_t cand = use_own ? uint16_t(k) : own[k];
                if (cand != sel.last_rec) {
                    pick = cand;
                    break;
                }
            }
        }
    }
    sel.counter += 1;
    sel.last_rec = pick;
    sel.has_last = 1;
    return int32_t(pick);
}

void loads_run(bool page_ready, const LoadsHooks &hooks, void *ctx) {
    struct State {
        const LoadsHooks *hooks;
        void *ctx;
        bool page_ready;
        bool finished;
    };
    static State *current = nullptr;
    State st{&hooks, ctx, page_ready, false};
    State *const prev = current;
    current = &st;
    const auto tick = [](float angle) {
        if (current && current->page_ready && !current->finished && current->hooks->page_draw) current->hooks->page_draw(current->ctx, angle);
    };
    if (page_ready && hooks.page_draw) hooks.page_draw(ctx, 0.0f);
    if (hooks.read_place) hooks.read_place(ctx, tick);
    if (page_ready && hooks.page_wait) hooks.page_wait(ctx);
    st.finished = true;
    if (hooks.upload_textures) hooks.upload_textures(ctx);
    if (hooks.first_frame) hooks.first_frame(ctx);
    current = prev;
}

uint32_t *loads_chain_build(uint32_t *at, uint32_t max_words, const LoadsDraw &d) {
    if (!at || max_words < 128 || !d.head || !d.font) return at;
    uint32_t *const limit = at + max_words - 24; // room for closing tag + FINISH + END
    Writer w(at);

    // 1. Setup + full-screen 512x256 background stretched to 512x448.
    w.open();
    w.registers(19, VIF_FLUSHA);
    w.reg(PRMODECONT, 1);
    w.reg(FRAME_1, d.frame_address / 2048 | uint64_t{SCREEN_WIDTH / 64} << 16 | uint64_t{PSM_16} << 24);
    w.reg(XYOFFSET_1, uint64_t{(2048 - SCREEN_WIDTH / 2) << 4} | uint64_t{(2048 - SCREEN_HEIGHT / 2) << 4} << 32);
    w.reg(SCISSOR_1, uint64_t{SCREEN_WIDTH - 1} << 16 | uint64_t{SCREEN_HEIGHT - 1} << 48);
    w.reg(COLCLAMP, 1);
    w.reg(DTHE, 1);
    w.reg(DIMX, DEFAULT_DITHER);
    w.reg(CLAMP_1, 5); // CLAMP in S and T
    w.reg(TEX1_1, 1 << 5 | 1 << 6);
    w.reg(TEST_1, TEST_ALWAYS);
    w.reg(ALPHA_1, ALPHA_OVER);
    w.reg(TEXFLUSH, 0);
    w.reg(TEX0_1, d.page_tex0);
    w.reg(PRIM, SPRITE | TEXTURED | BY_TEXEL);
    w.reg(RGBAQ, 0x80808080u);
    w.reg(UV, 8 | 8 << 16);
    w.reg(XYZ2, screen_at(0, 0));
    w.reg(UV, (uint64_t{LOADS_PAGE_W} * 16 + 8) | (uint64_t{LOADS_PAGE_H} * 16 + 8) << 16);
    w.reg(XYZ2, screen_at(SCREEN_WIDTH, SCREEN_HEIGHT));
    w.close();

    // 2. Tip band + wrapped text (layout from loading-screens.md §4 scaled to 640x448).
    const Letters letters{d.font, d.head->tip_font, 0};
    const FontSize &fsize = text_size(letters);
    Line lines[MAX_TIP_LINES];
    uint32_t line_count = d.tip && d.tip[0] ? text_break(letters, d.tip, d.head->tip_w, lines, MAX_TIP_LINES) : 0;
    if (line_count > d.head->max_lines) line_count = d.head->max_lines;
    if (line_count > MAX_TIP_LINES) line_count = MAX_TIP_LINES;

    if (line_count > 0 && w.at() + 40 < limit) {
        const int bx0 = dots_of(int(d.head->tip_x) - LOADS_TIP_PAD);
        const int bx1 = dots_of(int(d.head->tip_x + d.head->tip_w) + LOADS_TIP_PAD);
        const int by0 = int(d.head->tip_y) - LOADS_TIP_PAD;
        const int by1 = int(d.head->tip_y) + int(line_count * fsize.line) + LOADS_TIP_PAD;
        w.open();
        w.registers(4);
        w.reg(PRIM, SPRITE | BLENDED);
        w.reg(RGBAQ, uint64_t{BAND_ALPHA} << 24);
        w.reg(XYZ2, screen_at(bx0 < 0 ? 0 : bx0, by0 < 0 ? 0 : by0));
        w.reg(XYZ2, screen_at(bx1 > SCREEN_WIDTH ? SCREEN_WIDTH : bx1, by1 > SCREEN_HEIGHT ? SCREEN_HEIGHT : by1));
        w.close();

        // Glyphs directly as GS sprite reglist (no static Quads buffer!).
        const auto *glyphs = reinterpret_cast<const FontGlyph *>(reinterpret_cast<const uint8_t *>(d.font) + fsize.glyph_offset);
        uint32_t glyph_count = 0;
        for (uint32_t li = 0; li < line_count; ++li) {
            for (uint32_t k = 0; k < lines[li].length; ++k) {
                const uint32_t code = uint8_t(d.tip[lines[li].start + k]);
                if (glyphs[code < FONT_FIRST ? 0 : code - FONT_FIRST].width > 0) ++glyph_count;
            }
        }
        const uint32_t room_glyphs = w.at() + 24 < limit ? uint32_t(limit - (w.at() + 24)) / 12 : 0;
        if (glyph_count > room_glyphs) glyph_count = room_glyphs;
        if (glyph_count > 0) {
            uint32_t *const run = w.at();
            w.open();
            w.word(VIF_NOP), w.word(VIF_NOP), w.word(VIF_NOP), w.word(0);
            w.pair(1 | uint64_t{1} << 60);
            w.pair(0xe);
            w.reg(TEX0_1, d.sheet_tex0);
            w.pair(uint64_t{glyph_count} | uint64_t{1} << 58 | uint64_t{6} << 60);
            w.pair(0x535310);
            uint32_t written = 0;
            for (uint32_t li = 0; li < line_count && written < glyph_count; ++li) {
                const int lw = text_width(letters, d.tip + lines[li].start, lines[li].length);
                const int x_px = d.head->tip_align == 1 ? int(d.head->tip_x)
                               : d.head->tip_align == 4 ? int(d.head->tip_x + d.head->tip_w) - lw
                               : int(d.head->tip_x) + (int(d.head->tip_w) - lw) / 2;
                int pen = dots_of(x_px);
                const int y = int(d.head->tip_y) + int(li * fsize.line);
                for (uint32_t k = 0; k < lines[li].length && written < glyph_count; ++k) {
                    const uint32_t code = uint8_t(d.tip[lines[li].start + k]);
                    const FontGlyph &g = glyphs[code < FONT_FIRST ? 0 : code - FONT_FIRST];
                    if (g.width > 0) {
                        const int left = pen + g.left, top = y + g.top;
                        w.pair(SPRITE | TEXTURED | BLENDED | BY_TEXEL);
                        w.pair(d.head->tip_color);
                        w.pair((g.x * 16u + 8u) | (g.y * 16u + 8u) << 16);
                        w.pair(screen_at(left, top));
                        w.pair(((g.x + g.width) * 16u + 8u) | ((g.y + g.height) * 16u + 8u) << 16);
                        w.pair(screen_at(left + g.width, top + g.height));
                        ++written;
                    }
                    pen += g.advance;
                }
            }
            run[7] = vif(0x50, 0, 3 + written * 3);
            run[16] = written | 1u << 15;
            w.close();
        }
    }

    // 3. Turning emblem at bottom centre (0.5 W, 0.794 H), ring diameter 0.172 H, circular on 4:3.
    const float cx = float(SCREEN_WIDTH) * 0.5f;
    const float cy = float(SCREEN_HEIGHT) * 0.794f;
    const float diam_y = float(SCREEN_HEIGHT) * 0.172f;
    const float diam_x = diam_y * ASPECT_4_3;
    constexpr float ux[4] = {-0.5f, 0.5f, -0.5f, 0.5f};
    constexpr float uy[4] = {-0.5f, -0.5f, 0.5f, 0.5f};

    if (d.layer_count > 0 && d.layers) {
        for (uint32_t li = 0; li < d.layer_count && w.at() + 48 < limit; ++li) {
            const LoadsLayer &layer = d.layers[li];
            const LoadsEmblemPiece &p = layer.piece;
            if (!layer.tex0 || !layer.tex_w || !layer.tex_h) continue;
            const float turn = d.angle * float(p.spin);
            const float ct = cosf(turn), st = sinf(turn);
            const float px = float(p.px_q) * (1.0f / 256.0f);
            const float py = float(p.py_q) * (1.0f / 256.0f);
            const float dx = float(p.cx_q) * (1.0f / 256.0f) - px;
            const float dy = float(p.cy_q) * (1.0f / 256.0f) - py;
            const float ncx = px + dx * ct - dy * st;
            const float ncy = py + dx * st + dy * ct;
            const float pa = float(p.angle_q) * (PI_F / 32768.0f) + turn;
            const float ca = cosf(pa), sa = sinf(pa);
            const float sw = float(p.sw_q) * (1.0f / 256.0f);
            const float sh = float(p.sh_q) * (1.0f / 256.0f);
            const uint32_t tw = uint32_t(layer.tex_w) * 16u - 8u;
            const uint32_t th = uint32_t(layer.tex_h) * 16u - 8u;
            const uint32_t tu[4] = {8u, tw, 8u, tw};
            const uint32_t tv[4] = {8u, 8u, th, th};
            w.open();
            w.registers(11);
            w.reg(TEX0_1, layer.tex0);
            w.reg(PRIM, STRIP | TEXTURED | BLENDED | BY_TEXEL);
            w.reg(RGBAQ, d.head->tip_color);
            for (int i = 0; i < 4; ++i) {
                const float lx = ux[i] * sw, ly = uy[i] * sh;
                const float wx = cx + (ncx + lx * ca - ly * sa) * diam_x;
                const float wy = cy + (ncy + lx * sa + ly * ca) * diam_y;
                w.reg(UV, tu[i] | tv[i] << 16);
                w.reg(XYZ2, screen_at_f(wx, wy));
            }
            w.close();
        }
    } else {
        // Plain fallback / Kilnlight turning mark: no ball and no bars (#63.1).
        const float ry = diam_y * 0.5f;
        const float rx = diam_x * 0.5f;
        const float c = cosf(d.angle), s = sinf(d.angle);
        if (d.emblem_tex0 != 0 && d.emblem_w > 0 && d.emblem_h > 0 && w.at() + 48 < limit) {
            const uint32_t tw = uint32_t(d.emblem_w) * 16u - 8u;
            const uint32_t th = uint32_t(d.emblem_h) * 16u - 8u;
            const uint32_t tu[4] = {8u, tw, 8u, tw};
            const uint32_t tv[4] = {8u, 8u, th, th};
            w.open();
            w.registers(11);
            w.reg(TEX0_1, d.emblem_tex0);
            w.reg(PRIM, STRIP | TEXTURED | BLENDED | BY_TEXEL);
            w.reg(RGBAQ, d.head->tip_color);
            for (int i = 0; i < 4; ++i) {
                const float wx = cx + (ux[i] * 2.0f * c - uy[i] * 2.0f * s) * rx;
                const float wy = cy + (ux[i] * 2.0f * s + uy[i] * 2.0f * c) * ry;
                w.reg(UV, tu[i] | tv[i] << 16);
                w.reg(XYZ2, screen_at_f(wx, wy));
            }
            w.close();
        } else if (w.at() + 128 < limit) {
            constexpr int SPOKES = 8;
            w.open();
            w.registers(2 + SPOKES * 2);
            w.reg(PRIM, SPRITE | BLENDED);
            w.reg(RGBAQ, d.head->tip_color);
            float rc = c, rs = s;
            for (int i = 0; i < SPOKES; ++i) {
                const float px = cx + rc * rx * 0.85f;
                const float py = cy + rs * ry * 0.85f;
                w.reg(XYZ2, screen_at_f(px - 2.0f, py - 2.0f));
                w.reg(XYZ2, screen_at_f(px + 2.0f, py + 2.0f));
                const float nr = rc * COS_45 - rs * COS_45;
                rs = rc * COS_45 + rs * COS_45;
                rc = nr;
            }
            w.close();
        }
    }

    w.open();
    w.registers(1);
    w.reg(FINISH, 0);
    w.close();
    w.end();
    return w.at();
}
