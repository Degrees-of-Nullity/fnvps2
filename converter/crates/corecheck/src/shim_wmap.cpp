// Plain C wrappers for testing runtime/core/wmap.cpp directly on the PC (laws 30.1-30.3).
#include "loads.h"
#include "wmap.h"

#include <string.h>

extern "C" {
const char *core_wmap_check(const uint8_t *buf, uint32_t bytes) {
    return wmap_check(buf, bytes);
}

bool core_wmap_project(float min_x, float min_y, float max_x, float max_y, float wx, float wy, int bx, int by, int bw, int bh, int *ox, int *oy) {
    return wmap_project(min_x, min_y, max_x, max_y, wx, wy, bx, by, bw, bh, *ox, *oy);
}

uint32_t core_wmap_compact(const uint8_t *src, uint8_t *dst, uint32_t dst_cap, uint32_t *out_markers, uint32_t *out_names_bytes, uint8_t *out_has_tex) {
    WmapView v{};
    const uint32_t n = wmap_compact_meta(src, dst, dst_cap, v, *out_has_tex != 0);
    *out_markers = v.marker_count;
    *out_names_bytes = v.names_bytes;
    *out_has_tex = v.has_texture ? 1 : 0;
    return n;
}

struct LifeLog {
    uint32_t events[16];
    uint32_t count;
    uint32_t ram_bytes;
    uint8_t phase;
    uint8_t vram_held;
    uint8_t dma_drawn;
    uint8_t pad;
};
// Events: 1=read_ok_vram, 2=read_ok_novram, 3=read_fail, 4=wait_dma, 5=free_vram, 6=free_ram.
static void push_ev(LifeLog *l, uint32_t e) {
    if (l->count < 16) l->events[l->count++] = e;
}

struct Ctx {
    LifeLog *log;
    int mode; // 0=ok+vram, 1=ok+novram, 2=fail
};

void core_wmap_lifecycle_run(int mode, bool disc_busy, bool dma_drawn_before_close, LifeLog *out) {
    *out = {};
    Ctx ctx{out, mode};
    MapLifecycle st{};
    const MapHooks hooks{
        [](void *c, uint32_t *bytes, bool *has_vram) {
            auto &x = *static_cast<Ctx *>(c);
            if (x.mode == 0) {
                *bytes = 20480;
                *has_vram = true;
                push_ev(x.log, 1);
                return true;
            }
            if (x.mode == 1) {
                *bytes = 5120;
                *has_vram = false;
                push_ev(x.log, 2);
                return true;
            }
            push_ev(x.log, 3);
            return false;
        },
        [](void *c) { push_ev(static_cast<Ctx *>(c)->log, 4); },
        [](void *c) { push_ev(static_cast<Ctx *>(c)->log, 5); },
        [](void *c) { push_ev(static_cast<Ctx *>(c)->log, 6); },
    };
    map_life_open(st, disc_busy, hooks, &ctx);
    if (dma_drawn_before_close && st.phase == MapPhase::READY) st.dma_drawn = true;
    map_life_close(st, hooks, &ctx);
    out->phase = static_cast<uint8_t>(st.phase);
    out->ram_bytes = st.ram_bytes;
    out->vram_held = st.vram_held ? 1 : 0;
    out->dma_drawn = st.dma_drawn ? 1 : 0;
}

const char *core_loads_check_v2(const uint8_t *head, uint32_t head_buf_bytes, uint32_t file_size) {
    return loads_check_head(head, head_buf_bytes, file_size);
}

bool core_wmap_marker_name_guards() {
    const char names[] = "Alpha\0";
    const WmapMarker mk[2] = {
        {1, 0.0f, 0.0f, 0, 1, 1},
        {2, 0.0f, 0.0f, 99, 1, 1},
    };
    const WmapView ok{0, 0, 0, 1, 1, 0, 0, 2, 6, mk, names, false};
    if (strcmp(wmap_marker_name(ok, 0), "Alpha") != 0) return false;
    if (wmap_marker_name(ok, 1)[0] != 0) return false;
    if (wmap_marker_name(ok, 2)[0] != 0) return false;
    const WmapView no_mk{0, 0, 0, 1, 1, 0, 0, 1, 6, nullptr, names, false};
    if (wmap_marker_name(no_mk, 0)[0] != 0) return false;
    const WmapView no_nm{0, 0, 0, 1, 1, 0, 0, 1, 6, mk, nullptr, false};
    if (wmap_marker_name(no_nm, 0)[0] != 0) return false;
    return true;
}

bool core_wmap_lifecycle_edge_guards() {
    // 1. Open while already READY is a no-op; close with dma_drawn/vram_held/ram_bytes and null hooks clears state safely.
    MapLifecycle st{MapPhase::CLOSED, 0, false, false};
    const MapHooks ok_hooks{
        [](void *, uint32_t *bytes, bool *has_vram) { *bytes = 1024; *has_vram = true; return true; },
        nullptr,
        nullptr,
        nullptr,
    };
    map_life_open(st, false, ok_hooks, nullptr);
    if (st.phase != MapPhase::READY) return false;
    map_life_open(st, false, ok_hooks, nullptr); // already open
    if (st.phase != MapPhase::READY) return false;
    st.dma_drawn = true;
    map_life_close(st, ok_hooks, nullptr); // null wait_dma, free_vram, free_ram with ram_bytes > 0
    if (st.phase != MapPhase::CLOSED || st.vram_held || !st.dma_drawn || st.ram_bytes != 0) return false;
    st.dma_drawn = false;

    // 2. Open with null read_and_check and null free_ram falls back cleanly to VECTOR; close with ram_bytes == 0 and null free_ram.
    const MapHooks empty_hooks{nullptr, nullptr, nullptr, nullptr};
    map_life_open(st, false, empty_hooks, nullptr);
    if (st.phase != MapPhase::VECTOR || st.ram_bytes != 0 || st.vram_held) return false;
    map_life_close(st, empty_hooks, nullptr);
    if (st.phase != MapPhase::CLOSED) return false;

    // 3. Close while already CLOSED is a no-op.
    map_life_close(st, empty_hooks, nullptr);
    return st.phase == MapPhase::CLOSED;
}
}
