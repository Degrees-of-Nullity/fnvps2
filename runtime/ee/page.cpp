#include "page.h"
#include "disc.h"
#include "region.h"
#include "renderer.h"
#include "system.h"

#include <kernel.h>
#include <string.h>

namespace {

constexpr float DEFAULT_TURN_SECONDS = 5.333f;
constexpr float TAU = 6.2831853f;
constexpr u32 DMA_BYTES = LOADS_DMA_WORDS * 4;
constexpr u32 TIP_BYTES = 320;
constexpr u32 LAYERS_BYTES = LOADS_MAX_EMBLEM_PIECES * sizeof(LoadsLayer);

// Permanent RAM while playing: 2 KiB head buffer + tiny state (~2.1 KiB total BSS).
alignas(64) u8 head_buf[LOADS_MAX_HEAD];
u32 file_sector;
u32 file_size;
bool opened;
LoadsSelector selector;

// Active only inside load() between page_prepare() and page_finish().
bool active;
uint64_t sheet_tex0;
uint64_t page_tex0;
uint64_t emblem_tex0;
u16 emblem_w, emblem_h;
u16 period_ms;
u8 layer_count;
const FontHeader *font_ptr;
u32 start_cycles;
uint32_t *dma_buf;
char *tip_buf;
LoadsLayer *layers_buf;

void tick_draw() {
    if (!active || !dma_buf || !renderer_page_free()) return;
    const float secs = static_cast<float>(cycles() - start_cycles) / (EE_MHZ * 1e6f);
    const float turn_s = period_ms >= 100 ? float(period_ms) * 0.001f : DEFAULT_TURN_SECONDS;
    const float angle = secs * (TAU / turn_s);
    const LoadsDraw d{
        reinterpret_cast<const LoadsHead *>(head_buf),
        font_ptr,
        tip_buf,
        sheet_tex0,
        page_tex0,
        emblem_tex0,
        layers_buf,
        renderer_next_frame(),
        angle,
        emblem_w,
        emblem_h,
        layer_count,
        0,
    };
    loads_chain_build(dma_buf, LOADS_DMA_WORDS, d);
    FlushCache(0);
    renderer_send_flat(dma_buf);
}

bool upload_4bit_tex(const u8 *src, u32 w, u32 h, uint64_t *out_tex0) {
    const u32 mark = region_mark();
    auto *idx = static_cast<u8 *>(region_take(w * h));
    auto *pal = static_cast<u8 *>(region_take(LOADS_PALETTE_BYTES));
    if (!idx || !pal) {
        region_back(mark);
        return false;
    }
    for (u32 i = 0; i < w * h; ++i) {
        const u8 b = src[i >> 1];
        idx[i] = (i & 1) ? (b >> 4) : (b & 15);
    }
    memset(pal, 0, LOADS_PALETTE_BYTES);
    for (u32 i = 0; i < 16; ++i) {
        const u32 sw = (i & 8) ? (i ^ 0x18) : i;
        u8 *p = pal + sw * 4;
        p[0] = p[1] = p[2] = 0x80;
        p[3] = static_cast<u8>((i * 0x80u + 7u) / 15u);
    }
    const bool ok = renderer_upload_page(idx, w, h, pal, out_tex0);
    region_back(mark);
    return ok;
}

bool upload_emblem(const LoadsHead *head) {
    emblem_tex0 = 0;
    emblem_w = emblem_h = 0;
    period_ms = 5333;
    layer_count = 0;
    if (!head->emblem_sector || !head->emblem_bytes) return false;
    const u32 secs = (head->emblem_bytes + LOADS_SECTOR - 1) / LOADS_SECTOR;
    if (secs > 32) return false;
    auto *raw = static_cast<u8 *>(region_take(secs * LOADS_SECTOR));
    if (!raw || !disc_read_sectors(file_sector + head->emblem_sector, secs, raw)) return false;
    if (loads_check_emblem(raw, head->emblem_bytes)) return false;
    if (memcmp(raw, "LEMB", 4) == 0) {
        const u32 w = raw[4] | u32(raw[5]) << 8;
        const u32 h = raw[6] | u32(raw[7]) << 8;
        if (!upload_4bit_tex(raw + LOADS_EMBLEM_HEAD, w, h, &emblem_tex0)) return false;
        emblem_w = static_cast<u16>(w);
        emblem_h = static_cast<u16>(h);
        return true;
    }
    if (memcmp(raw, "LEM2", 4) == 0 && layers_buf) {
        const auto *hdr = reinterpret_cast<const LoadsEmblem2 *>(raw);
        const auto *texs = reinterpret_cast<const LoadsEmblemTex *>(raw + LOADS_EMBLEM_HEAD);
        const auto *pieces = reinterpret_cast<const LoadsEmblemPiece *>(raw + LOADS_EMBLEM_HEAD + hdr->tex_count * LOADS_EMBLEM2_TEX);
        uint64_t t0[LOADS_MAX_EMBLEM_TEX] = {};
        for (u32 i = 0; i < hdr->tex_count; ++i) {
            if (!upload_4bit_tex(raw + texs[i].data_off, texs[i].width, texs[i].height, &t0[i])) return false;
        }
        for (u32 i = 0; i < hdr->piece_count; ++i) {
            const LoadsEmblemPiece &p = pieces[i];
            layers_buf[i] = {t0[p.tex], texs[p.tex].width, texs[p.tex].height, p};
        }
        period_ms = hdr->period_ms;
        layer_count = hdr->piece_count;
        return true;
    }
    return false;
}

} // namespace

bool page_open() {
    opened = false;
    file_sector = file_size = 0;
    selector = {};
    if (!disc_find("LOADS.DAT", &file_sector, &file_size) || file_size < LOADS_SECTOR) return false;
    if (!disc_read_sectors(file_sector, 1, head_buf)) return false;
    if (loads_check_head(head_buf, LOADS_MAX_HEAD, file_size)) return false;
    opened = true;
    return true;
}

bool page_ready() { return opened; }

bool page_map_span(uint32_t *out_file_sector, uint32_t *out_map_sector, uint32_t *out_map_bytes) {
    if (!opened) return false;
    const auto *head = reinterpret_cast<const LoadsHead *>(head_buf);
    if (!head->map_sector || !head->map_bytes) return false;
    if (out_file_sector) *out_file_sector = file_sector;
    if (out_map_sector) *out_map_sector = head->map_sector;
    if (out_map_bytes) *out_map_bytes = head->map_bytes;
    return true;
}

bool page_prepare(const StyleHeader &style, uint32_t interior_form, uint32_t world_form, int32_t gx, int32_t gy) {
    page_finish();
    if (!opened) return false;
    const auto *head = reinterpret_cast<const LoadsHead *>(head_buf);
    const int32_t rec_idx = loads_choose(selector, head, interior_form, world_form, gx, gy);
    if (rec_idx < 0) return false;
    const LoadsRec rec = loads_recs(head)[rec_idx];
    const LoadsPic pic = loads_pics(head)[rec.pic];
    const u32 secs = (pic.bytes + LOADS_SECTOR - 1) / LOADS_SECTOR;
    region_reset();
    auto *blk = static_cast<u8 *>(region_take(secs * LOADS_SECTOR));
    if (!blk || !disc_read_sectors(file_sector + pic.sector, secs, blk) || loads_check_block(head, blk, pic.bytes, rec.pic)) {
        region_reset();
        return false;
    }
    dma_buf = static_cast<uint32_t *>(region_top_take(DMA_BYTES + TIP_BYTES + LAYERS_BYTES));
    if (!dma_buf) {
        region_reset();
        return false;
    }
    tip_buf = reinterpret_cast<char *>(dma_buf + LOADS_DMA_WORDS);
    layers_buf = reinterpret_cast<LoadsLayer *>(tip_buf + TIP_BYTES);
    const char *tip = loads_block_tip(blk, rec.tip);
    u32 tlen = 0;
    while (tlen + 1 < TIP_BYTES && tip[tlen]) {
        tip_buf[tlen] = tip[tlen];
        ++tlen;
    }
    tip_buf[tlen] = 0;

    const auto *hdr = reinterpret_cast<const LoadsBlock *>(blk);
    renderer_wait();
    renderer_reset_vram();
    if (!renderer_upload_page(blk + hdr->pixels_off, LOADS_PAGE_W, LOADS_PAGE_H, blk + hdr->palette_off, &page_tex0)) {
        region_reset();
        dma_buf = nullptr;
        tip_buf = nullptr;
        layers_buf = nullptr;
        region_top_free();
        return false;
    }
    upload_emblem(head);
    region_reset(); // free the temporary LPAG/LEMB buffers; top reservation holds dma_buf + tip_buf

    sheet_tex0 = renderer_sheet_tex0();
    font_ptr = style_font(&style);
    start_cycles = cycles();
    active = true;
    disc_meanwhile_also(tick_draw);
    return true;
}

void page_draw_now() {
    if (!active) return;
    renderer_seen();
    tick_draw();
}

void page_finish() {
    disc_meanwhile_also(nullptr);
    if (!active) return;
    renderer_wait();
    active = false;
    dma_buf = nullptr;
    tip_buf = nullptr;
    layers_buf = nullptr;
    layer_count = 0;
    region_top_free();
}
