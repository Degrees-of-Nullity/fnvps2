#include "map.h"
#include "menu_inner.h"
#include "page.h"
#include "disc.h"
#include "region.h"
#include "renderer.h"
#include "wmap.h"

#include <string.h>

namespace {

// Zero map payload or VRAM outdoors while closed (law 30.2); only this tiny FSM state lives in BSS.
MapLifecycle life;
WmapView view;
uint8_t *raw_buf;

bool open_hook(void *, uint32_t *out_bytes, bool *out_has_vram) {
    *out_bytes = 0;
    *out_has_vram = false;
    view = {};
    uint32_t file_sec = 0, map_sec = 0, map_bytes = 0;
    if (!page_map_span(&file_sec, &map_sec, &map_bytes)) return false;
    if (map_bytes < WMAP_HEAD_SIZE || map_bytes > WMAP_MAX_BYTES) return false;
    const uint32_t secs = (map_bytes + LOADS_SECTOR - 1) / LOADS_SECTOR;
    const uint32_t alloc_bytes = secs * LOADS_SECTOR;
    if (alloc_bytes > WMAP_MAX_BYTES) return false;
    raw_buf = static_cast<uint8_t *>(region_top_take(alloc_bytes));
    if (!raw_buf) return false;
    if (!disc_read_sectors(file_sec + map_sec, secs, raw_buf) || wmap_check(raw_buf, map_bytes)) {
        region_top_free();
        raw_buf = nullptr;
        return false;
    }
    const auto *h = reinterpret_cast<const WmapHead *>(raw_buf);
    const uint32_t meta_need = WMAP_HEAD_SIZE + uint32_t(h->marker_count) * WMAP_MARKER_SIZE + h->names_bytes;
    bool has_tex = false;
    if (h->width > 0 && h->height > 0) {
        const uint32_t strip_bytes = uint32_t(h->width) * 8u;
        const uint32_t mark = region_mark();
        auto *strip = static_cast<uint8_t *>(region_take(strip_bytes));
        if (strip) {
            has_tex = renderer_map_upload(raw_buf + h->pixels_off, h->width, h->height, raw_buf + h->palette_off, strip);
            region_back(mark);
        }
    }
    uint32_t kept_bytes = 0;
    const uint32_t mark = region_mark();
    auto *tmp = static_cast<uint8_t *>(region_take(meta_need));
    const uint32_t meta = tmp ? wmap_compact_meta(raw_buf, tmp, meta_need, view, has_tex) : 0;
    if (meta) {
        region_top_free();
        raw_buf = static_cast<uint8_t *>(region_top_take(meta));
        if (raw_buf) {
            memcpy(raw_buf, tmp, meta);
            wmap_compact_meta(raw_buf, raw_buf, meta, view, has_tex);
            kept_bytes = (meta + 63u) & ~63u;
        }
    }
    if (tmp) region_back(mark);
    if (!kept_bytes) {
        if (has_tex) renderer_map_free();
        if (raw_buf) {
            region_top_free();
            raw_buf = nullptr;
        }
        view = {};
        return false;
    }
    *out_bytes = kept_bytes;
    *out_has_vram = has_tex;
    return true;
}

void wait_hook(void *) { renderer_wait(); }
void free_vram_hook(void *) { renderer_map_free(); }
void free_ram_hook(void *) {
    if (raw_buf) {
        region_top_free();
        raw_buf = nullptr;
    }
    view = {};
}

constexpr MapHooks HOOKS{open_hook, wait_hook, free_vram_hook, free_ram_hook};

} // namespace

void map_sync(play::Game &game) {
    const bool want = game.story.file && game.story.state && menu::is_map_tab(game.menus, game.story);
    if (want) {
        if (life.phase == MapPhase::CLOSED) map_life_open(life, false, HOOKS, nullptr);
        game.hud.map = (life.phase == MapPhase::READY || (life.phase == MapPhase::VECTOR && raw_buf)) ? &view : nullptr;
        if (life.phase == MapPhase::READY) life.dma_drawn = true;
    } else {
        map_close(game);
    }
}

void map_close(play::Game &game) {
    game.hud.map = nullptr;
    if (life.phase != MapPhase::CLOSED) map_life_close(life, HOOKS, nullptr);
}
