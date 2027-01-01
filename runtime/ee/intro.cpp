#include "intro.h"
#include "film.h"
#include "disc.h"
#include "pad.h"
#include "region.h"
#include "renderer.h"
#include "report.h"
#include "sound.h"
#include "system.h"
#include "writer.h"

#include <dma_tags.h>
#include <gif_tags.h>
#include <graph.h>
#include <gs_gp.h>
#include <gs_psm.h>
#include <kernel.h>
#include <malloc.h>
#include <string.h>

namespace {

constexpr u32 FILM_FIFO_BYTES = 128 * 1024; // ~9.3 s per channel at 24 kHz SPU2 ADPCM
constexpr u32 ADPCM_BLOCK = 16;
constexpr u32 ADPCM_SAMPLES = 28;
constexpr u8 SPU_END = 1, SPU_REPEAT = 2, SPU_START = 4;
// Hint and two subtitle lines with at most 255 letters fill at most ~3,500 words (12 words a quad, 20 a run).
constexpr u32 OVL_SCRATCH_WORDS = 4096; // 16 KiB DMA chain scratch for overlays
constexpr int HINT_Y = 16; // band above the 336-line picture (lines 0..55)
constexpr int TV_BOTTOM = 425; // television cuts below this line
constexpr int FILM_RAISE = 12; // the picture stands this much above the middle, so that two lines of words fit below it
constexpr u32 LOADS_HEAD_SIZE = 80;

// PS2 EE IPU registers, DMAC CH3 (fromIPU) / CH4 (toIPU), D_STAT, D_ENABLE*, and INTC_STAT (EE Manual / ps2tek).
auto *const IPU_CMD = reinterpret_cast<volatile u32 *>(0x10002000u);
auto *const IPU_CTRL = reinterpret_cast<volatile u32 *>(0x10002010u);
auto *const CH3_CHCR = reinterpret_cast<volatile u32 *>(0x1000B000u);
auto *const CH3_MADR = reinterpret_cast<volatile u32 *>(0x1000B010u);
auto *const CH3_QWC = reinterpret_cast<volatile u32 *>(0x1000B020u);
auto *const CH4_CHCR = reinterpret_cast<volatile u32 *>(0x1000B400u);
auto *const CH4_MADR = reinterpret_cast<volatile u32 *>(0x1000B410u);
auto *const CH4_QWC = reinterpret_cast<volatile u32 *>(0x1000B420u);
auto *const D_STAT = reinterpret_cast<volatile u32 *>(0x1000E010u);
auto *const INTC_STAT = reinterpret_cast<volatile u32 *>(0x1000F000u);
auto *const D_ENABLER = reinterpret_cast<volatile u32 *>(0x1000F520u);
auto *const D_ENABLEW = reinterpret_cast<volatile u32 *>(0x1000F590u);

constexpr u32 D_ENABLE_CPND = 1u << 16;
constexpr u32 D_STAT_CH3_CH4 = (1u << 3) | (1u << 4);
constexpr u32 INTC_IPU_BIT = 1u << 8; // INTC_IPU from <kernel.h>
constexpr u32 IPU_CTRL_ECD = 1u << 14;
constexpr u32 IPU_CTRL_PCT_I = 1u << 24; // IDP=0 (8-bit DC), AS=0 (zig-zag), IVF=0 (B.14), QST=0 (linear), MP1=0 (MPEG-2), PCT=1 (I)
constexpr u32 IPU_CTRL_RST = 1u << 30;
constexpr u32 IPU_CTRL_BUSY = 1u << 31;
constexpr u32 DMA_STR = 1u << 8;
constexpr u32 SLICE_TIMEOUT_US = 50 * 1000;
constexpr u32 SLICE_BUF_BYTES = 32 * 1024;
constexpr u32 ES_BUF_BYTES = 1024 * 1024; // holds one 0.5 s 8 Mbit/s chunk (<= 768 KiB) plus partial frame
constexpr u32 ES_LOW_WATER = 256 * 1024;
constexpr u32 AUDIO_CHUNK_RESERVE = 32 * 1024;

// ISO/IEC 13818-2 default intra quantiser matrix in zig-zag scan order (matches converter/crates/film/src/mpeg2.rs).
constexpr u8 DEFAULT_INTRA_IQ[64] = {
     8, 16, 16, 19, 16, 19, 22, 22,
    22, 22, 22, 22, 26, 24, 26, 27,
    27, 27, 26, 26, 26, 26, 27, 27,
    27, 29, 29, 29, 34, 34, 34, 29,
    29, 29, 27, 27, 29, 29, 32, 32,
    34, 34, 37, 38, 37, 35, 35, 34,
    35, 38, 38, 40, 40, 40, 48, 48,
    46, 46, 56, 56, 58, 69, 69, 83,
};

u32 u32_le(const u8 *p) { return u32(p[0]) | u32(p[1]) << 8 | u32(p[2]) << 16 | u32(p[3]) << 24; }
u32 dma_phys(const void *p) { return static_cast<u32>(reinterpret_cast<uintptr_t>(p) & 0x0fffffffu); }

u32 ceil_log2(u32 v) {
    u32 l = 0;
    while ((1u << l) < v) ++l;
    return l;
}

bool wait_clear(volatile u32 *reg, u32 mask, u32 timeout_us) {
    const u32 t0 = cycles();
    while (*reg & mask) {
        if ((cycles() - t0) / EE_MHZ > timeout_us) return false;
    }
    return true;
}

// Safely pauses the EE DMAC via D_ENABLEW (EE Manual §4.3.2) before stopping CH3/CH4 and clearing D_STAT.
void dma_stop_ch3_ch4() {
    DI();
    asm volatile("sync.l");
    const u32 prev_en = *D_ENABLER;
    *D_ENABLEW = prev_en | D_ENABLE_CPND;
    asm volatile("sync.l");
    *CH3_CHCR = 0;
    *CH3_QWC = 0;
    *CH3_MADR = 0;
    *CH4_CHCR = 0;
    *CH4_QWC = 0;
    *CH4_MADR = 0;
    *D_STAT = D_STAT_CH3_CH4;
    *D_ENABLEW = prev_en;
    asm volatile("sync.l");
    EI();
}

// Single stop/reset path for IPU + CH3/CH4 + D_STAT + INTC_IPU (V-FILM #3, #4, #5).
bool ipu_stop_all(bool clear_fifo) {
    dma_stop_ch3_ch4();
    *IPU_CTRL = IPU_CTRL_RST;
    asm volatile("sync.l");
    const bool rst_ok = wait_clear(IPU_CTRL, IPU_CTRL_BUSY, SLICE_TIMEOUT_US);
    *INTC_STAT = INTC_IPU_BIT;
    if (!rst_ok || !clear_fifo) return rst_ok;
    *IPU_CMD = 0u; // BCLR(0)
    asm volatile("sync.l");
    return wait_clear(IPU_CTRL, IPU_CTRL_BUSY, SLICE_TIMEOUT_US);
}

bool ipu_reset_and_load_iq(u8 *slice_buf) {
    if (!ipu_stop_all(true)) return false;
    memcpy(slice_buf, DEFAULT_INTRA_IQ, 64);
    SyncDCache(slice_buf, slice_buf + 64);
    *CH4_MADR = dma_phys(slice_buf);
    *CH4_QWC = 4;
    *CH4_CHCR = 0x101u; // toIPU normal mode, DIR=1, STR=1
    *IPU_CMD = 5u << 28; // SETIQ(IQM=0 intra, FB=0)
    asm volatile("sync.l");
    const bool ok = wait_clear(CH4_CHCR, DMA_STR, SLICE_TIMEOUT_US) && wait_clear(IPU_CTRL, IPU_CTRL_BUSY, SLICE_TIMEOUT_US);
    if (!ok) {
        ipu_stop_all(false);
        return false;
    }
    *CH4_CHCR = 0;
    *IPU_CTRL = IPU_CTRL_PCT_I;
    return true;
}

bool ipu_decode_slice(const u8 *slice, u32 slice_len, u32 mb_w, u8 *dst_mb, u8 *slice_buf) {
    const u32 qsc = film_slice_qsc(slice, slice_len);
    const u32 body_len = slice_len > 4 ? slice_len - 4 : 0;
    if (qsc == 0 || body_len + 24 > SLICE_BUF_BYTES) return false;
    u32 fb = FILM_IDEC_SKIP_BITS;
    if ((slice[4] & 1u) != 0) {
        // Prepend 1 skipped bit + ISO/IEC 13818-2 Table B.2 mb_type=01 (Intra+Quant) + 5-bit qsc (8 bits)
        // so IDEC applies QST=0 linear 2*qsc scaling even when initial IDEC QSC is not doubled.
        slice_buf[0] = static_cast<u8>(0x20u | qsc);
        if (body_len > 1) memcpy(slice_buf + 1, slice + 5, body_len - 1);
        fb = 1u;
    } else {
        memcpy(slice_buf, slice + 4, body_len);
    }
    // Append sequence end code + 16 zero bytes so IDEC always stops cleanly on SCD.
    slice_buf[body_len + 0] = 0x00;
    slice_buf[body_len + 1] = 0x00;
    slice_buf[body_len + 2] = 0x01;
    slice_buf[body_len + 3] = 0xb7;
    const u32 padded = (body_len + 20 + 15) & ~15u;
    memset(slice_buf + body_len + 4, 0, padded - (body_len + 4));
    SyncDCache(slice_buf, slice_buf + padded);

    if ((*CH3_CHCR | *CH4_CHCR) & DMA_STR) dma_stop_ch3_ch4();
    *IPU_CMD = 0u; // BCLR(0)
    asm volatile("sync.l");
    if (!wait_clear(IPU_CTRL, IPU_CTRL_BUSY, SLICE_TIMEOUT_US)) {
        ipu_reset_and_load_iq(slice_buf);
        return false;
    }
    *IPU_CTRL = IPU_CTRL_PCT_I;
    *CH4_MADR = dma_phys(slice_buf);
    *CH4_QWC = padded >> 4;
    *CH4_CHCR = 0x101u;
    *CH3_MADR = dma_phys(dst_mb);
    *CH3_QWC = mb_w * 64u;
    *CH3_CHCR = 0x100u; // fromIPU normal mode, DIR=0, STR=1
    // IDEC: OFM=0 (RGB32), DTE=0, SGN=0, DTD=0 (frame DCT), QSC=qsc, FB=fb.
    *IPU_CMD = (1u << 28) | (qsc << 16) | fb;
    asm volatile("sync.l");
    const bool ok = wait_clear(CH3_CHCR, DMA_STR, SLICE_TIMEOUT_US) && wait_clear(IPU_CTRL, IPU_CTRL_BUSY, SLICE_TIMEOUT_US) && !(*IPU_CTRL & IPU_CTRL_ECD);
    if (!ok) {
        ipu_reset_and_load_iq(slice_buf);
        return false;
    }
    if (*CH4_CHCR & DMA_STR) dma_stop_ch3_ch4();
    else *CH4_CHCR = 0;
    return true;
}

bool ipu_decode_frame(const u8 *frame, u32 len, u32 mb_w, u32 mb_h, u8 *frame_buf, u8 *slice_buf) {
    u32 pos = 0, slices = 0;
    while (pos + 5 < len) {
        if (frame[pos] == 0 && frame[pos + 1] == 0 && frame[pos + 2] == 1 && frame[pos + 3] >= 1 && frame[pos + 3] <= mb_h) {
            const u32 row = frame[pos + 3] - 1u;
            u32 end = pos + 4;
            while (end + 3 < len && !(frame[end] == 0 && frame[end + 1] == 0 && frame[end + 2] == 1)) ++end;
            if (end + 3 >= len) end = len;
            if (!ipu_decode_slice(frame + pos, end - pos, mb_w, frame_buf + row * mb_w * 1024u, slice_buf)) return false;
            ++slices;
            pos = end;
        } else {
            ++pos;
        }
    }
    return slices == mb_h;
}

u32 find_frame_end(const u8 *buf, u32 len, bool &seq_end) {
    seq_end = false;
    if (len < 8) return 0;
    for (u32 i = 4; i + 3 < len; ++i) {
        if (buf[i] == 0 && buf[i + 1] == 0 && buf[i + 2] == 1) {
            if (buf[i + 3] == 0xb3) return i;
            if (buf[i + 3] == 0xb7) {
                seq_end = true;
                return i + 4;
            }
        }
    }
    return 0;
}

bool read_film_location(u32 &abs_sector, u32 &film_bytes, FilmHeader &head) {
    u32 loads_sector = 0, loads_size = 0;
    if (!disc_find("LOADS.DAT", &loads_sector, &loads_size) || loads_size < LOADS_HEAD_SIZE) return false;
    alignas(64) u8 sec[SECTOR];
    if (!disc_read_sectors(loads_sector, 1, sec)) return false;
    const u32 rel_sector = u32_le(sec + 56);
    const u32 bytes = u32_le(sec + 60);
    const u32 kind = u32_le(sec + 64);
    const u32 reserved = u32_le(sec + 68);
    if (rel_sector == 0 || reserved != 0 || kind != FILM_KIND_MPEG2 || bytes < SECTOR) return false;
    const u64 loads_sectors = (u64(loads_size) + SECTOR - 1) / SECTOR;
    const u64 need_sectors = (u64(bytes) + SECTOR - 1) / SECTOR;
    if (u64(rel_sector) + need_sectors > loads_sectors) return false;
    abs_sector = loads_sector + rel_sector;
    film_bytes = bytes;
    if (!disc_read_sectors(abs_sector, 1, sec)) return false;
    return film_check_header(sec, SECTOR, bytes, &head) == nullptr && head.kind == kind;
}

struct ChannelFifo {
    u8 *buf;
    u32 head, tail;
    FilmAudioChan st;

    void push(const u8 *src, u32 n) {
        for (u32 i = 0; i < n && st.len < FILM_FIFO_BYTES; ++i) {
            buf[tail] = src[i];
            tail = (tail + 1) % FILM_FIFO_BYTES;
            ++st.len;
        }
    }

    void peek(u8 *dst, u32 want) const {
        u32 idx = head;
        for (u32 i = 0; i < want; ++i) {
            dst[i] = buf[idx];
            idx = (idx + 1) % FILM_FIFO_BYTES;
        }
    }

    void drop(u32 n) {
        head = (head + n) % FILM_FIFO_BYTES;
    }
};

struct StereoAudio {
    ChannelFifo ch[2];
    u32 rate;
    int next_ch;
    bool has_sound;
    bool order_start[2];
    u32 last_cycles;

    bool init(u32 sample_rate) {
        rate = sample_rate;
        next_ch = 0;
        has_sound = sound_ready();
        last_cycles = cycles();
        for (int i = 0; i < 2; ++i) {
            ch[i] = {};
            ch[i].buf = static_cast<u8 *>(memalign(64, FILM_FIFO_BYTES));
            if (!ch[i].buf) return false;
            order_start[i] = false;
        }
        if (has_sound) sound_film_begin();
        return true;
    }

    void destroy() {
        if (has_sound) sound_film_end(ch[0].st.begun || ch[1].st.begun);
        for (int i = 0; i < 2; ++i) {
            free(ch[i].buf);
            ch[i].buf = nullptr;
        }
    }

    void push(const u8 *left, u32 left_bytes, const u8 *right, u32 right_bytes) {
        ch[0].push(left, left_bytes);
        ch[1].push(right, right_bytes);
    }

    bool space_for(u32 bytes) const {
        return ch[0].st.len + bytes <= FILM_FIFO_BYTES && ch[1].st.len + bytes <= FILM_FIFO_BYTES;
    }

    bool pending() const {
        return ch[0].st.len > 0 || ch[1].st.len > 0 || ch[0].st.heard < ch[0].st.sent || ch[1].st.heard < ch[1].st.sent;
    }

    void pump(FilmPlayer &fp, bool eof, bool abort) {
        const u32 now = cycles();
        const float dt = static_cast<float>(now - last_cycles) / (EE_MHZ * 1e6f);
        last_cycles = now;
        if (!has_sound) {
            film_audio_advance(fp, fp.audio_seconds + (dt < 0.25f ? dt : 0.25f));
            return;
        }
        VoicesAnswer ans{};
        if (sound_film_poll(ans)) {
            for (int i = 0; i < 2; ++i) {
                FilmAudioChan &c = ch[i].st;
                if (!c.begun || order_start[i] || ans.at[i] > STREAM_RING) continue;
                const u32 step = (ans.at[i] - c.heard) % STREAM_RING;
                if (step <= c.sent - c.heard) c.heard += step;
            }
            const u32 min_heard = ch[0].st.heard < ch[1].st.heard ? ch[0].st.heard : ch[1].st.heard;
            if (rate > 0) film_audio_advance(fp, static_cast<float>(min_heard / ADPCM_BLOCK) * static_cast<float>(ADPCM_SAMPLES) / static_cast<float>(rate));
        }
        if (!sound_film_can_send()) return;
        FilmAudioChan state[2] = {ch[0].st, ch[1].st};
        const FilmAudioPlan plan = film_audio_plan(state, next_ch, STREAM_PART, STREAM_RING, eof, abort);
        VoicesOrder order{};
        if (plan.upload_bytes > 0) {
            const uint32_t idx = plan.upload_ch;
            ChannelFifo &up = ch[idx];
            const u32 to = up.st.sent % STREAM_RING;
            const u32 ring_base = idx == 0 ? STREAM_FIRST : MUSIC_FIRST;
            up.peek(order.data, plan.upload_bytes);
            const u32 whole = (plan.upload_bytes + 63) & ~63u;
            if (whole > plan.upload_bytes) memset(order.data + plan.upload_bytes, 0, whole - plan.upload_bytes);
            for (u32 off = 1; off < whole; off += ADPCM_BLOCK) order.data[off] = 0;
            if (to == 0) order.data[1] = SPU_START;
            if (eof && up.st.len == plan.upload_bytes) order.data[plan.upload_bytes - ADPCM_BLOCK + 1] |= SPU_END;
            else if (to + plan.upload_bytes == STREAM_RING) order.data[plan.upload_bytes - ADPCM_BLOCK + 1] |= SPU_END | SPU_REPEAT;
            order.to = ring_base + to;
            order.bytes = whole;
        }
        const u16 pitch = static_cast<u16>(rate * VOICES_PITCH / 48000u);
        for (int i = 0; i < 2; ++i) {
            order.stream[i].left = i == 0 ? VOICES_LOUDEST : 0;
            order.stream[i].right = i == 1 ? VOICES_LOUDEST : 0;
            order.stream[i].pitch = plan.hold[i] ? 0 : pitch;
            order.stream[i].start = plan.act[i] == FAUD_START;
            order.stream[i].stop = plan.act[i] == FAUD_STOP;
        }
        if (sound_film_send(order)) {
            if (plan.upload_bytes > 0) {
                ch[plan.upload_ch].drop(plan.upload_bytes);
                next_ch = int(plan.upload_ch) ^ 1;
            }
            film_audio_commit(state, plan);
            ch[0].st = state[0];
            ch[1].st = state[1];
            order_start[0] = plan.act[0] == FAUD_START;
            order_start[1] = plan.act[1] == FAUD_START;
        }
    }
};

void build_overlay(Quads &q, const StyleHeader &style, const FilmPlayer &fp, bool subtitles) {
    q = {};
    const Letters font = style_small(&style);
    const int line_h = static_cast<int>(text_size(font).line);
    if (fp.hint_left > 0.0f) {
        static constexpr const char HINT[] = "Press X or Start to skip";
        const int w = text_width(font, HINT);
        const int x = (UI_WIDTH - w) / 2;
        quad_plain(q, x - 12, HINT_Y - 4, w + 24, line_h + 8, 0x60000000u);
        text_write(q, font, x, HINT_Y, HINT, WHOLE_TEXT, style_color(&style, STYLE_TEXT));
    }
    if (!subtitles) return;
    FilmWordShown shown{};
    if (!film_words_now(fp, font, &shown)) return;
    // Picture 336 lines of 448 stands at y 44..379; the band below it begins at 380.
    // Keep the real letter boxes inside the band and above the television's cut at line 425.
    const int picture_bottom = (SCREEN_HEIGHT + static_cast<int>(fp.head.height)) / 2 - FILM_RAISE;
    const int safe_height = TV_BOTTOM - picture_bottom;
    const int lines = static_cast<int>(shown.line_count);
    const FontSize &size = text_size(font);
    const auto *glyphs = reinterpret_cast<const FontGlyph *>(reinterpret_cast<const uint8_t *>(font.font) + size.glyph_offset);
    int glyph_top = 0, glyph_bottom = 0;
    bool have_glyph = false;
    int most = 0;
    for (uint32_t k = 0; k < shown.line_count; ++k) {
        const Line &line = shown.lines[k];
        const int w = text_width(font, shown.text + line.start, line.length);
        if (w > most) most = w;
        for (uint32_t i = 0; i < line.length; ++i) {
            const uint8_t c = static_cast<uint8_t>(shown.text[line.start + i]);
            const FontGlyph &g = glyphs[c < FONT_FIRST ? 0 : c - FONT_FIRST];
            if (g.width == 0 || g.height == 0) continue;
            if (!have_glyph || g.top < glyph_top) glyph_top = g.top;
            if (!have_glyph || g.top + g.height > glyph_bottom) glyph_bottom = g.top + g.height;
            have_glyph = true;
        }
    }
    if (!have_glyph || glyph_bottom <= glyph_top) return;
    const int extent = glyph_bottom - glyph_top;
    // Lines stand at least the height of a letter and 3 apart, so that they never touch.
    int step = extent + 4;
    if (step > line_h) step = line_h;
    if (lines > 1 && extent + (lines - 1) * step > safe_height) step = (safe_height - extent) / (lines - 1);
    if (step < extent + 3) step = extent + 3;
    const int total = extent + (lines - 1) * step;
    int glyph_start = picture_bottom + (safe_height - total) / 2;
    if (glyph_start + total > TV_BOTTOM) glyph_start = TV_BOTTOM - total;
    if (glyph_start < picture_bottom) glyph_start = picture_bottom; // never on the picture
    const int first_y = glyph_start - glyph_top;
    const int left = (UI_WIDTH - most) / 2;
    quad_plain(q, left - 12, picture_bottom, most + 24, safe_height, 0x60000000u);
    const uint32_t color = style_color(&style, STYLE_TEXT);
    for (uint32_t k = 0; k < shown.line_count; ++k) {
        const Line &line = shown.lines[k];
        const int w = text_width(font, shown.text + line.start, line.length);
        const int x = (UI_WIDTH - w) / 2;
        text_write(q, font, x, first_y + static_cast<int>(k) * step, shown.text + line.start, line.length, color);
    }
}

void build_draw_pkt(qword_t *pkt, u32 tex_addr, u32 w, u32 h, u32 &out_qwc) {
    const u32 tbw = (w + 63) >> 6;
    const int x0 = (UI_WIDTH - static_cast<int>(w)) / 2;
    const int y0 = (SCREEN_HEIGHT - static_cast<int>(h)) / 2 - FILM_RAISE;
    qword_t *q = pkt;
    PACK_GIFTAG(q, GIF_SET_TAG(7, 1, 0, 0, 0, 1), GIF_REG_AD);
    ++q;
    PACK_GIFTAG(q, 0, GS_REG_TEXFLUSH);
    ++q;
    PACK_GIFTAG(q, GS_SET_TEX0(tex_addr >> 6, tbw, GS_PSM_32, ceil_log2(w), ceil_log2(h), 1, 1, 0, 0, 0, 0, 0), GS_REG_TEX0_1);
    ++q;
    PACK_GIFTAG(q, GS_SET_PRIM(6, 0, 1, 0, 0, 0, 1, 0, 0), GS_REG_PRIM); // abe=0: ignores IPU alpha=0x00
    ++q;
    PACK_GIFTAG(q, GS_SET_UV(8, 8), GS_REG_UV);
    ++q;
    PACK_GIFTAG(q, screen_at(x0, y0), GS_REG_XYZ2);
    ++q;
    PACK_GIFTAG(q, GS_SET_UV((w << 4) + 8, (h << 4) + 8), GS_REG_UV);
    ++q;
    PACK_GIFTAG(q, screen_at(x0 + static_cast<int>(w), y0 + static_cast<int>(h)), GS_REG_XYZ2);
    ++q;
    out_qwc = static_cast<u32>(q - pkt);
}

void build_mb_upload(qword_t *pkt, u32 tex_addr, u8 *frame_buf, u32 w, u32 h) {
    const u32 tbw = (w + 63) >> 6;
    const u32 tex_base = tex_addr >> 6;
    u8 *img = frame_buf;
    qword_t *q = pkt;
    DMATAG_CNT(q, 3, 0, 0, 0);
    ++q;
    PACK_GIFTAG(q, GIF_SET_TAG(2, 0, 0, 0, 0, 1), GIF_REG_AD);
    ++q;
    PACK_GIFTAG(q, GS_SET_TRXREG(16, 16), GS_REG_TRXREG);
    ++q;
    PACK_GIFTAG(q, GS_SET_BITBLTBUF(0, 0, 0, tex_base, tbw, GS_PSM_32), GS_REG_BITBLTBUF);
    ++q;
    for (u32 y = 0; y < h; y += 16) {
        for (u32 x = 0; x < w; x += 16, img += 1024) {
            DMATAG_CNT(q, 4, 0, 0, 0);
            ++q;
            PACK_GIFTAG(q, GIF_SET_TAG(2, 0, 0, 0, 0, 1), GIF_REG_AD);
            ++q;
            PACK_GIFTAG(q, GS_SET_TRXPOS(0, 0, x, y, 0), GS_REG_TRXPOS);
            ++q;
            PACK_GIFTAG(q, GS_SET_TRXDIR(0), GS_REG_TRXDIR);
            ++q;
            PACK_GIFTAG(q, GIF_SET_TAG(64, 1, 0, 0, 2, 0), 0);
            ++q;
            DMATAG_REF(q, 64, dma_phys(img), 0, 0, 0);
            ++q;
        }
    }
    DMATAG_END(q, 0, 0, 0, 0);
    ++q;
    SyncDCache(pkt, q);
}

void poll_pad(FilmPlayer &fp, u32 &last_cycles) {
    const u32 now = cycles();
    const float dt = static_cast<float>(now - last_cycles) / (EE_MHZ * 1e6f);
    last_cycles = now;
    const PadState pad = pad_read();
    film_input(fp, pad.input.pressed != 0, (pad.input.pressed & (BUTTON_CROSS | BUTTON_START)) != 0, dt < 0.25f ? dt : 0.25f);
}

void play_mpeg2(FilmPlayer &fp, StereoAudio &audio, const StyleHeader &style, u32 tex_addr, uint32_t *ovl_scratch, bool subtitles) {
    const u32 w = fp.head.width, h = fp.head.height;
    const u32 mb_w = w >> 4, mb_h = h >> 4;
    const u32 frame_bytes = w * h * 4;
    auto *frame_buf = static_cast<u8 *>(memalign(64, frame_bytes));
    auto *slice_buf = static_cast<u8 *>(memalign(64, SLICE_BUF_BYTES));
    auto *es_buf = static_cast<u8 *>(memalign(64, ES_BUF_BYTES));
    auto *xfer_pkt = static_cast<qword_t *>(memalign(64, (8 + 6 * mb_w * mb_h) * sizeof(qword_t)));
    auto *draw_pkt = static_cast<qword_t *>(memalign(64, 16 * sizeof(qword_t)));
    if (!frame_buf || !slice_buf || !es_buf || !xfer_pkt || !draw_pkt || !ipu_reset_and_load_iq(slice_buf)) {
        fp.bad_data = true;
        ipu_stop_all(true);
        free(frame_buf);
        free(slice_buf);
        free(es_buf);
        free(xfer_pkt);
        free(draw_pkt);
        return;
    }

    memset(frame_buf, 0, frame_bytes);
    SyncDCache(frame_buf, frame_buf + frame_bytes);
    build_mb_upload(xfer_pkt, tex_addr, frame_buf, w, h);
    u32 draw_qwc = 0;
    build_draw_pkt(draw_pkt, tex_addr, w, h, draw_qwc);
    SyncDCache(draw_pkt, draw_pkt + draw_qwc);

    FilmEsBuf es{es_buf, ES_BUF_BYTES, 0, 0, 0};
    u32 frame_idx = 0, last_cycles = cycles(), wall_cycles = last_cycles;
    float wall_s = 0.0f;
    bool seq_end = false;
    Quads overlay{};
    while ((fp.state == FILM_PLAYING || film_es_len(es) > 0) && !fp.skipped && !fp.read_failed && !fp.bad_data && !seq_end) {
        poll_pad(fp, last_cycles);
        const u32 wc = cycles();
        wall_s += static_cast<float>(wc - wall_cycles) / (EE_MHZ * 1e6f);
        wall_cycles = wc;
        disc_turn();
        film_step_io(fp, disc_queue(), fp.state == FILM_PLAYING);
        audio.pump(fp, fp.state != FILM_PLAYING, fp.skipped || fp.read_failed || fp.bad_data);
        if (fp.skipped || fp.read_failed || fp.bad_data) break;

        if (fp.state == FILM_PLAYING && film_es_len(es) <= ES_LOW_WATER && audio.space_for(AUDIO_CHUNK_RESERVE)) {
            FilmChunkView view{};
            if (film_decode_begin(fp, &view)) {
                audio.push(view.audio_left, view.head.audio_left_bytes, view.audio_right, view.head.audio_right_bytes);
                if (!film_es_append(es, view.video, view.head.video_bytes)) {
                    film_decode_end(fp);
                    fp.bad_data = true;
                    break;
                }
                film_decode_end(fp);
            }
        }

        const u32 frame_end = find_frame_end(film_es_data(es), film_es_len(es), seq_end);
        if (frame_end == 0) {
            if (fp.state != FILM_PLAYING) break;
            if (film_es_len(es) > ES_LOW_WATER) {
                fp.bad_data = true;
                break;
            }
            continue;
        }
        if (seq_end && fp.state == FILM_PLAYING) fp.bad_data = true;
        const float pts_s = static_cast<float>(frame_idx) * static_cast<float>(fp.head.fps_den) / static_cast<float>(fp.head.fps_num);
        ++frame_idx;
        FilmTiming act = FILM_WAIT;
        while (act == FILM_WAIT && !fp.skipped && !fp.read_failed && !fp.bad_data) {
            const u32 now = cycles();
            wall_s += static_cast<float>(now - wall_cycles) / (EE_MHZ * 1e6f);
            wall_cycles = now;
            act = film_timing(fp, pts_s, wall_s);
            if (act != FILM_WAIT) break;
            poll_pad(fp, last_cycles);
            disc_turn();
            film_step_io(fp, disc_queue(), fp.state == FILM_PLAYING);
            audio.pump(fp, fp.state != FILM_PLAYING, fp.skipped || fp.read_failed || fp.bad_data);
        }
        if (fp.skipped || fp.read_failed || fp.bad_data) break;
        if (act == FILM_SHOW) {
            if (!ipu_decode_frame(film_es_data(es), frame_end, mb_w, mb_h, frame_buf, slice_buf)) {
                fp.bad_data = true;
                break;
            }
            audio.pump(fp, fp.state != FILM_PLAYING, false);
            build_overlay(overlay, style, fp, subtitles);
            renderer_film_show(xfer_pkt, draw_pkt, draw_qwc, overlay, ovl_scratch);
        }
        film_es_consume(es, frame_end);
        report.people = fp.shown_frames;
        report.page = fp.dropped_frames;
    }

    report.people = fp.shown_frames;
    report.page = fp.dropped_frames;
    ipu_stop_all(true);
    free(frame_buf);
    free(slice_buf);
    free(es_buf);
    free(xfer_pkt);
    free(draw_pkt);
}

} // namespace

bool film_available() {
    u32 abs_sector = 0, bytes = 0;
    FilmHeader head{};
    return read_film_location(abs_sector, bytes, head);
}

void film_play(const StyleHeader &style, bool subtitles) {
    u32 abs_sector = 0, bytes = 0;
    FilmHeader head{};
    if (!read_film_location(abs_sector, bytes, head)) return;
    const int tex = renderer_film_vram(head.width, head.height);
    if (tex < 0) return;

    auto *slot0 = static_cast<u8 *>(memalign(64, head.max_chunk_bytes));
    auto *slot1 = static_cast<u8 *>(memalign(64, head.max_chunk_bytes));
    auto *ovl = static_cast<uint32_t *>(memalign(64, OVL_SCRATCH_WORDS * sizeof(uint32_t)));
    StereoAudio audio{};
    if (!slot0 || !slot1 || !ovl || !audio.init(head.sample_rate)) {
        audio.destroy();
        free(slot0);
        free(slot1);
        free(ovl);
        renderer_film_done();
        return;
    }

    // Words live in their own sectors behind the head. A bad or missing table leaves the film playing without them.
    u8 *word_buf = nullptr;
    u32 word_bytes = 0;
    if (head.word_count > 0 && head.words_sector > 0 && head.words_bytes > 0) {
        word_buf = static_cast<u8 *>(memalign(64, head.words_bytes));
        if (word_buf && disc_read_sectors(abs_sector + head.words_sector, head.words_bytes / SECTOR, word_buf)) {
            word_bytes = head.words_bytes;
        } else {
            free(word_buf);
            word_buf = nullptr;
            word_bytes = 0;
        }
    }

    FilmPlayer fp{};
    film_start(fp, head, abs_sector, slot0, slot1);
    film_set_words(fp, word_buf, word_bytes);
    play_mpeg2(fp, audio, style, static_cast<u32>(tex), ovl, subtitles);

    // Strictly drain any in-flight READ_FILE piece before freeing slot buffers (Film.tla LeaveEarly / NoWriteToFreed).
    // No timeout here because freed memory must never receive a late DMA write.
    const bool aborted = fp.skipped || fp.read_failed || fp.bad_data;
    film_leave(fp, disc_queue());
    while (!film_memory_free(fp)) {
        disc_turn();
        film_step_io(fp, disc_queue(), false);
        audio.pump(fp, true, aborted);
    }
    if (!aborted && audio.has_sound) {
        u32 last_heard = audio.ch[0].st.heard + audio.ch[1].st.heard, stall_c = cycles();
        while (audio.pending()) {
            audio.pump(fp, true, false);
            const u32 h = audio.ch[0].st.heard + audio.ch[1].st.heard;
            if (h != last_heard) {
                last_heard = h;
                stall_c = cycles();
            } else if ((cycles() - stall_c) / EE_MHZ > 200 * 1000) {
                break;
            }
        }
    }
    audio.destroy();
    renderer_film_done();
    free(word_buf);
    free(slot0);
    free(slot1);
    free(ovl);
}
