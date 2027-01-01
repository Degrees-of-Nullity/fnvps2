#include "wmap.h"
#include "loads.h"

#include <math.h>
#include <string.h>

namespace {

uint16_t u16_at(const uint8_t *p) { return uint16_t(p[0] | uint16_t(p[1]) << 8); }
uint32_t u32_at(const uint8_t *p) {
    return uint32_t(p[0]) | uint32_t(p[1]) << 8 | uint32_t(p[2]) << 16 | uint32_t(p[3]) << 24;
}
float f32_at(const uint8_t *p) {
    uint32_t u = u32_at(p);
    float f = 0.0f;
    memcpy(&f, &u, sizeof f);
    return f;
}

#ifdef _EE
#define WMAP_ERR(msg) "m"
#else
#define WMAP_ERR(msg) (msg)
#endif

bool pow2_in(uint32_t v, uint32_t hi) { return v >= 16 && v <= hi && (v & (v - 1)) == 0; }

bool ranges_overlap(uint64_t a0, uint64_t a1, uint64_t b0, uint64_t b1) {
    return a0 < a1 && b0 < b1 && a0 < b1 && b0 < a1;
}

} // namespace

const char *wmap_check(const uint8_t *buf, uint32_t bytes) {
    if (!buf || bytes < WMAP_HEAD_SIZE || bytes > WMAP_MAX_BYTES) return WMAP_ERR("wmap: bad size");
    if (memcmp(buf, "WMAP", 4) != 0) return WMAP_ERR("wmap: bad magic");
    if (u16_at(buf + 4) != 1 || u16_at(buf + 6) != 0 || u32_at(buf + 60) != 0) return WMAP_ERR("wmap: bad version or flags");
    const uint32_t total = u32_at(buf + 52);
    if (total != bytes || loads_crc32(buf, total, 56) != u32_at(buf + 56)) return WMAP_ERR("wmap: bad length or CRC");
    const float min_x = f32_at(buf + 12), min_y = f32_at(buf + 16), max_x = f32_at(buf + 20), max_y = f32_at(buf + 24);
    if (!(fabsf(min_x) < 1e7f && fabsf(min_y) < 1e7f && fabsf(max_x) < 1e7f && fabsf(max_y) < 1e7f)) return WMAP_ERR("wmap: non-finite bounds");
    if (!(min_x < max_x && min_y < max_y)) return WMAP_ERR("wmap: empty bounds");
    const uint32_t w = u16_at(buf + 28), h = u16_at(buf + 30);
    const bool has_img = w != 0 || h != 0;
    if (has_img && (!pow2_in(w, WMAP_MAX_W) || !pow2_in(h, WMAP_MAX_H))) return WMAP_ERR("wmap: bad dimensions");
    const uint32_t mcount = u16_at(buf + 32), nbytes = u16_at(buf + 34);
    if (mcount > WMAP_MAX_MARKERS || nbytes > WMAP_MAX_NAMES) return WMAP_ERR("wmap: table too large");
    const uint32_t pal_off = u32_at(buf + 36), pix_off = u32_at(buf + 40), mk_off = u32_at(buf + 44), nm_off = u32_at(buf + 48);
    const uint64_t pal_len = has_img ? WMAP_PALETTE_BYTES : 0;
    const uint64_t pix_len = has_img ? uint64_t(w) * h / 2 : 0;
    const uint64_t mk_len = uint64_t(mcount) * WMAP_MARKER_SIZE;
    const uint64_t nm_len = nbytes;
    if ((has_img && ((pal_off & 15) || (pix_off & 15) || pal_off < WMAP_HEAD_SIZE || pix_off < WMAP_HEAD_SIZE))) return WMAP_ERR("wmap: bad image alignment");
    if ((mk_off & 3) || (mk_len && mk_off < WMAP_HEAD_SIZE) || (nm_len && nm_off < WMAP_HEAD_SIZE)) return WMAP_ERR("wmap: bad table alignment");
    const uint64_t segs[4][2] = {
        {pal_off, uint64_t(pal_off) + pal_len},
        {pix_off, uint64_t(pix_off) + pix_len},
        {mk_off, uint64_t(mk_off) + mk_len},
        {nm_off, uint64_t(nm_off) + nm_len},
    };
    for (int i = 0; i < 4; ++i) {
        if (segs[i][1] > total) return WMAP_ERR("wmap: section out of bounds");
        for (int j = i + 1; j < 4; ++j)
            if (ranges_overlap(segs[i][0], segs[i][1], segs[j][0], segs[j][1])) return WMAP_ERR("wmap: overlapping sections");
    }
    if (has_img) {
        for (uint32_t i = 0; i < 16; ++i)
            if (buf[pal_off + i * 4 + 3] > 0x80) return WMAP_ERR("wmap: palette alpha > 0x80");
    }
    for (uint32_t i = 0; i < mcount; ++i) {
        const uint8_t *m = buf + mk_off + i * WMAP_MARKER_SIZE;
        const float mx = f32_at(m + 4), my = f32_at(m + 8);
        const uint32_t noff = u16_at(m + 12);
        const uint8_t kind = m[14];
        if (!(fabsf(mx) < 1e7f && fabsf(my) < 1e7f) || kind > 15) return WMAP_ERR("wmap: bad marker");
        if (nbytes == 0) {
            if (noff != 0) return WMAP_ERR("wmap: bad marker name offset");
        } else {
            if (noff >= nbytes) return WMAP_ERR("wmap: marker name offset out of range");
            bool nul = false;
            for (uint32_t k = noff; k < nbytes; ++k) {
                if (buf[nm_off + k] == 0) {
                    nul = true;
                    break;
                }
            }
            if (!nul) return WMAP_ERR("wmap: unterminated marker name");
        }
    }
    return nullptr;
}

bool wmap_project(float min_x, float min_y, float max_x, float max_y, float wx, float wy, int bx, int by, int bw, int bh, int &ox, int &oy) {
    if (bw <= 0 || bh <= 0 || !(max_x > min_x) || !(max_y > min_y)) {
        ox = bx;
        oy = by;
        return false;
    }
    const float tx = (wx - min_x) / (max_x - min_x);
    const float ty = (max_y - wy) / (max_y - min_y); // world +Y is north (up), screen +Y is down
    if (!isfinite(tx) || !isfinite(ty)) {
        ox = bx;
        oy = by;
        return false;
    }
    const bool inside = tx >= 0.0f && tx <= 1.0f && ty >= 0.0f && ty <= 1.0f;
    const float cx = tx < 0.0f ? 0.0f : tx > 1.0f ? 1.0f : tx;
    const float cy = ty < 0.0f ? 0.0f : ty > 1.0f ? 1.0f : ty;
    ox = bx + int(cx * float(bw) + 0.5f);
    oy = by + int(cy * float(bh) + 0.5f);
    return inside;
}

uint32_t wmap_compact_meta(const uint8_t *src, uint8_t *dst, uint32_t dst_cap, WmapView &out, bool has_texture) {
    const auto *h = reinterpret_cast<const WmapHead *>(src);
    const uint32_t mk_bytes = uint32_t(h->marker_count) * WMAP_MARKER_SIZE;
    const uint32_t nm_bytes = h->names_bytes;
    const uint32_t mk_from = h->markers_off, nm_from = h->names_off;
    const uint32_t need = WMAP_HEAD_SIZE + mk_bytes + nm_bytes;
    out = {};
    if (need > dst_cap) return 0;
    WmapHead copy = *h;
    copy.palette_off = 0;
    copy.pixels_off = 0;
    copy.markers_off = WMAP_HEAD_SIZE;
    copy.names_off = WMAP_HEAD_SIZE + mk_bytes;
    copy.bytes = need;
    memcpy(dst, &copy, WMAP_HEAD_SIZE);
    if (mk_bytes) memmove(dst + WMAP_HEAD_SIZE, src + mk_from, mk_bytes);
    if (nm_bytes) memmove(dst + WMAP_HEAD_SIZE + mk_bytes, src + nm_from, nm_bytes);
    out.world_form = copy.world_form;
    out.min_x = copy.min_x;
    out.min_y = copy.min_y;
    out.max_x = copy.max_x;
    out.max_y = copy.max_y;
    out.width = copy.width;
    out.height = copy.height;
    out.marker_count = copy.marker_count;
    out.names_bytes = copy.names_bytes;
    out.markers = mk_bytes ? reinterpret_cast<const WmapMarker *>(dst + WMAP_HEAD_SIZE) : nullptr;
    out.names = nm_bytes ? reinterpret_cast<const char *>(dst + WMAP_HEAD_SIZE + mk_bytes) : nullptr;
    out.has_texture = has_texture;
    return need;
}

void map_life_open(MapLifecycle &s, bool disc_busy, const MapHooks &hooks, void *ctx) {
    if (s.phase != MapPhase::CLOSED || disc_busy) return;
    s.phase = MapPhase::LOADING;
    uint32_t ram = 0;
    bool has_vram = false;
    const bool ok = hooks.read_and_check && hooks.read_and_check(ctx, &ram, &has_vram);
    if (ok && has_vram) {
        s.ram_bytes = ram;
        s.vram_held = true;
        s.phase = MapPhase::READY;
    } else if (ok) {
        s.ram_bytes = ram;
        s.vram_held = false;
        s.phase = MapPhase::VECTOR;
    } else {
        if (hooks.free_ram) hooks.free_ram(ctx);
        s.ram_bytes = 0;
        s.vram_held = false;
        s.phase = MapPhase::VECTOR;
    }
}

void map_life_close(MapLifecycle &s, const MapHooks &hooks, void *ctx) {
    if (s.phase == MapPhase::CLOSED) return;
    s.phase = MapPhase::CLOSING;
    if (s.dma_drawn && hooks.wait_dma) {
        hooks.wait_dma(ctx);
        s.dma_drawn = false;
    }
    if (s.vram_held) {
        if (hooks.free_vram) hooks.free_vram(ctx);
        s.vram_held = false;
    }
    if (s.ram_bytes || hooks.free_ram) {
        if (hooks.free_ram) hooks.free_ram(ctx);
        s.ram_bytes = 0;
    }
    s.phase = MapPhase::CLOSED;
}
