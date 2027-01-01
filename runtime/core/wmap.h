// World map block (WMAP v1) behind LOADS.DAT v2 (format/loads.md, laws 30.1-30.4).
// Platform-free: tested directly on the PC.
#pragma once
#include <stdint.h>

constexpr uint32_t WMAP_HEAD_SIZE = 64;
constexpr uint32_t WMAP_MARKER_SIZE = 16;
constexpr uint32_t WMAP_PALETTE_BYTES = 16 * 4;
constexpr uint32_t WMAP_MAX_W = 256;
constexpr uint32_t WMAP_MAX_H = 128;
constexpr uint32_t WMAP_MAX_MARKERS = 186;
constexpr uint32_t WMAP_MAX_NAMES = 2048;
constexpr uint32_t WMAP_MAX_BYTES = 24 * 1024;
constexpr uint32_t WMAP_META_MAX_BYTES = WMAP_HEAD_SIZE + WMAP_MAX_MARKERS * WMAP_MARKER_SIZE + WMAP_MAX_NAMES;
constexpr float WMAP_DISCOVER_DIST = 4096.0f;

constexpr uint8_t WMAP_FLAG_VISIBLE = 1;
constexpr uint8_t WMAP_FLAG_DISCOVERED = 2;

struct WmapHead {
    char magic[4]; // WMAP
    uint16_t version;
    uint16_t flags;
    uint32_t world_form;
    float min_x, min_y, max_x, max_y;
    uint16_t width, height;
    uint16_t marker_count, names_bytes;
    uint32_t palette_off, pixels_off, markers_off, names_off;
    uint32_t bytes, crc32, zero0;
};
struct WmapMarker {
    uint32_t id;
    float x, y;
    uint16_t name_off;
    uint8_t kind, flags;
};
static_assert(sizeof(WmapHead) == WMAP_HEAD_SIZE);
static_assert(sizeof(WmapMarker) == WMAP_MARKER_SIZE);

// Read-only view passed to menu_map.cpp while TAB_MAP is open (0 B stored in Game/Menus).
struct WmapView {
    uint32_t world_form;
    float min_x, min_y, max_x, max_y;
    uint16_t width, height;
    uint16_t marker_count, names_bytes;
    const WmapMarker *markers;
    const char *names;
    bool has_texture; // true only when VRAM holds SHEET_MAP
};

// Null when valid, otherwise a short error message (law 30.1).
const char *wmap_check(const uint8_t *buf, uint32_t bytes);

// Builds a metadata-only WmapView from a validated block whose head/markers/names were compacted or kept in RAM.
inline const WmapMarker *wmap_markers(const uint8_t *buf) {
    const auto *h = reinterpret_cast<const WmapHead *>(buf);
    return reinterpret_cast<const WmapMarker *>(buf + h->markers_off);
}
inline const char *wmap_names(const uint8_t *buf) {
    const auto *h = reinterpret_cast<const WmapHead *>(buf);
    return reinterpret_cast<const char *>(buf + h->names_off);
}
inline const char *wmap_marker_name(const WmapView &v, uint32_t i) {
    if (!v.markers || !v.names || i >= v.marker_count || v.markers[i].name_off >= v.names_bytes) return "";
    return v.names + v.markers[i].name_off;
}

// Projects world (wx, wy) monotonically into screen box [bx, bx+bw] x [by, by+bh] (Y up in world, Y down on screen).
// Clamps outside bounds and returns true when inside the active view rectangle.
bool wmap_project(float min_x, float min_y, float max_x, float max_y, float wx, float wy, int bx, int by, int bw, int bh, int &ox, int &oy);

// Copies only head + markers + names into `dst` (up to WMAP_META_MAX_BYTES) so raw texels can be released after VRAM upload.
uint32_t wmap_compact_meta(const uint8_t *src, uint8_t *dst, uint32_t dst_cap, WmapView &out, bool has_texture);

// Lifecycle state machine matching proofs/tla/MapLoad.tla (law 30.2).
enum class MapPhase : uint8_t { CLOSED, LOADING, READY, VECTOR, CLOSING };

struct MapLifecycle {
    MapPhase phase;
    uint32_t ram_bytes;
    bool vram_held;
    bool dma_drawn;
};

struct MapHooks {
    bool (*read_and_check)(void *ctx, uint32_t *out_bytes, bool *out_has_vram);
    void (*wait_dma)(void *ctx);
    void (*free_vram)(void *ctx);
    void (*free_ram)(void *ctx);
};

// Opens on demand if CLOSED (no-op otherwise). Falls back cleanly to VECTOR on missing/bad data, RAM, or VRAM.
void map_life_open(MapLifecycle &s, bool disc_busy, const MapHooks &hooks, void *ctx);
// Closes from READY or VECTOR, waiting for in-flight DMA before releasing VRAM and RAM.
void map_life_close(MapLifecycle &s, const MapHooks &hooks, void *ctx);
