#include "terrain.h"
#include "gsmem.h"
#include "writer.h"

#include <math.h>
#include <string.h>

#include <initializer_list>

namespace {

float dot3(const float *a, const float *b) { return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]; }

const ShapesUnit *units_of(const ShapesHeader *f) { return reinterpret_cast<const ShapesUnit *>(reinterpret_cast<const uint8_t *>(f) + f->unit_offset); }
const ShapesModel *models_of(const ShapesHeader *f) { return reinterpret_cast<const ShapesModel *>(reinterpret_cast<const uint8_t *>(f) + f->model_offset); }

// A batch whose packet gets its light from the normals: VU1 is started by what comes after it (LandThing::block).
void shape_packet(uint8_t *memory, RoomBatch &b, bool blend, float red, float green) {
    packet_ready(memory, b, blend);
    const_cast<uint32_t *>(packet_of(memory, b))[packet_colors(b.count) - 1] = vif(V4_8, b.count, FROM_TOP | (2 + 2 * BATCH_VERTICES)); // a normal has signs
    auto *const end = const_cast<uint32_t *>(packet_of(memory, b)) + packet_tag(b.count);
    memcpy(end + 4, &red, 4);
    memcpy(end + 5, &green, 4);
    end[8] = VIF_NOP;
}
bool blends(const uint8_t *memory, const RoomBatch &b) { return packet_of(memory, b)[packet_tag(b.count) + 1] >> (47 + 6 - 32) & 1; }

// The first of `count` sorted things that is not below `key`.
template <class Get> uint32_t lower(uint32_t count, uint64_t key, Get get) {
    uint32_t a = 0;
    for (uint32_t n = count; n > 0;) {
        const uint32_t half = n / 2;
        if (get(a + half) < key) a += half + 1, n -= half + 1;
        else n = half;
    }
    return a;
}
uint64_t rank_of(const ShapesUnit &u) { return uint64_t(u.kind) << 40 | uint64_t(u.key) << 8 | u.level; }

void frame_of(const ShapesThing &t, const float origin[3], Frame &f) {
    const float s = 1.0f / 32767.0f, x = t.quat[0] * s, y = t.quat[1] * s, z = t.quat[2] * s, w = t.quat[3] * s;
    const float m[3][3] = {{1 - 2 * (y * y + z * z), 2 * (x * y + w * z), 2 * (x * z - w * y)},
                           {2 * (x * y - w * z), 1 - 2 * (x * x + z * z), 2 * (y * z + w * x)},
                           {2 * (x * z + w * y), 2 * (y * z - w * x), 1 - 2 * (x * x + y * y)}};
    for (int i = 0; i < 3; ++i) {
        for (int k = 0; k < 3; ++k) f.axis[i][k] = m[i][k] * t.scale;
        f.at[i] = t.at[i] - origin[i];
    }
}

// Two boards that cross, each a whole step wide and high, for a thing whose axes are as long as its box. Its picture was made of two halves: the
// left or upper one is seen from the south, the other from the west. A tree's (`kind` 2) shows all of its picture on both. The light is in the
// picture already, so the one that falls on everything is taken out again.
void card_make(uint8_t *memory, uint32_t kind, const float ambient[3]) {
    constexpr float WHOLE = 4096.0f;
    auto &b = *reinterpret_cast<RoomBatch *>(memory);
    b = {0, uint32_t(sizeof b), LAND_CARD_CORNERS, WHOLE, {0, 0, 0}, 0.5f, {1, 1, 1}, 0};
    auto *const p = const_cast<uint32_t *>(packet_of(memory, b));
    auto *places = reinterpret_cast<int16_t *>(p + PACKET_PLACES), *uv = reinterpret_cast<int16_t *>(p + packet_uv(b.count));
    auto *colors = reinterpret_cast<int8_t *>(p + packet_colors(b.count));
    const float mean = (ambient[0] + ambient[1] + ambient[2]) / 3, bright = 64.0f / mean;
    for (int side = 0; side < 2; ++side)
        for (int i : {0, 1, 2, 0, 2, 3}) {
            const int s = i == 1 || i == 2, up = i >= 2;
            int at[3] = {1, 1, 2 * up}; // in steps of a half
            at[side] = 2 * s;
            for (int k = 0; k < 3; ++k) *places++ = int16_t(at[k] - 1); // from the middle, packet_begin
            const auto inner = [side](int v) { return (float(side) + 0.02f + float(v) * 0.96f) / 2; };
            const float u = kind == 0 ? inner(s) : kind == 1 ? 0.01f + float(s) * 0.98f : float(s);
            const float v = kind == 0 ? 0.99f - float(up) * 0.98f : kind == 1 ? inner(1 - up) : 0.999f - float(up) * 0.998f;
            *uv++ = int16_t(u * WHOLE), *uv++ = int16_t(v * WHOLE);
            const int8_t four[4] = {0, 0, 0, int8_t(bright < 127 ? bright : 127.0f)};
            memcpy(colors, four, 4), colors += 4;
        }
    float hue[3] = {1, 1, 1}, sum = 0;
    for (int k = 0; k < 3; ++k) sum += hue[k] = mean / ambient[k];
    shape_packet(memory, b, false, hue[0] * 3 / sum, hue[1] * 3 / sum);
}

void ball(LandThing &x) {
    float half = 0;
    for (int k = 0; k < 3; ++k) {
        const float w = (x.high[k] - x.low[k]) / 2;
        half += w * w * dot3(x.frame.axis[k], x.frame.axis[k]);
    }
    for (int i = 0; i < 3; ++i) {
        x.middle[i] = x.frame.at[i];
        for (int k = 0; k < 3; ++k) x.middle[i] += x.frame.axis[k][i] * (x.low[k] + x.high[k]) / 2;
    }
    x.reach = sqrtf(half); // the axes are at right angles
}

bool add_batch(LandTable &t, uint32_t at, uint32_t thing, uint32_t texture) {
    if (t.batch_count >= LAND_BATCHES) return false;
    t.batches[t.batch_count++] = {at, uint16_t(thing & 0xfff), 0, uint16_t(texture)};
    return true;
}

// Patches of the ground beside each other can have corners every so many steps, one more than the other; then the finer one's corners between
// two of the coarser one's have to lie on the line between those, or one looks through the gap. The file has all patches as they are, because
// which one lies beside which depends on the place. So each keeps the heights along its edges (west, east, south, north), and what was done.
struct Edges {
    uint64_t done; // three bits for each eighth of a cell: the logarithm of the step beside it, when that is longer than its own
    uint32_t many, zero; // heights of an edge
};
constexpr float NO_HEIGHT = 1e9f, GROUND_CORNER = 128;
constexpr float HEIGHT = 8;
constexpr uint32_t WHOLE_CELL = SHAPES_WHOLE;
int32_t cell_of(uint32_t key, int axis) { return int32_t((axis == 0 ? key >> 16 : key >> 24) & 255) - 128; }
const ShapesCoarseCell *coarse_cell(const ShapesHeader *file, uint32_t key) {
    if (!file->coarse_offset) return nullptr;
    const auto &t = *reinterpret_cast<const ShapesCoarse *>(reinterpret_cast<const uint8_t *>(file) + file->coarse_offset);
    const uint32_t x = uint32_t(cell_of(key, 0) - t.low[0]), y = uint32_t(cell_of(key, 1) - t.low[1]);
    if (x >= t.across || y >= t.down) return nullptr;
    const auto &c = reinterpret_cast<const ShapesCoarseCell *>(&t + 1)[y * t.across + x];
    return c.there ? &c : nullptr;
}
uint32_t ground_step(uint32_t key) { return key >> 1 & 7; } // its logarithm
uint32_t ground_patch(uint32_t key) { return key >> 8 & 31; }
// The grain of distant ground begins again after 16 squares; a square in 4096ths of it. What a step of its brightness is worth, before and after.
constexpr int32_t GRAIN = 256, GRAIN_LEVEL = 3200, GRAIN_DEEP = 16;

uint32_t ground_many(uint32_t key) { return ((ground_patch(key) == WHOLE_CELL ? 32u : 8u) >> ground_step(key)) + 1; }
Edges &edges_of(uint8_t *payload, const ShapesUnit &u) { return *reinterpret_cast<Edges *>(payload + ((u.ram_bytes + 15) & ~15u)); }
float *heights_of(Edges &e, uint32_t edge) { return reinterpret_cast<float *>(&e + 1) + edge * e.many; }

// Calls `corner(edge, k, z)` for each corner on an edge: `k` counted in steps of the ground from its beginning; z may be changed, in the batch's steps.
template <class F> void on_edges(uint8_t *memory, const RoomBatch &b, const float low[2], uint32_t span, F corner) {
    int32_t begin[3], from[2], to[2];
    for (int a = 0; a < 3; ++a) begin[a] = packet_begin(b, a);
    const float steps = 1.0f / b.step;
    const float side = float(span) * GROUND_CORNER;
    for (int a = 0; a < 2; ++a) from[a] = int32_t(low[a] * steps) - begin[a], to[a] = int32_t((low[a] + side) * steps) - begin[a];
    if (b.min[0] > low[0] && b.max[0] < low[0] + side && b.min[1] > low[1] && b.max[1] < low[1] + side) return;
    auto *p = reinterpret_cast<int16_t *>(const_cast<uint32_t *>(packet_of(memory, b)) + PACKET_PLACES);
    const float back = b.step / GROUND_CORNER;
    for (uint32_t i = 0; i < b.count; ++i, p += 3) {
        if (p[0] == from[0] || p[0] == to[0]) corner(p[0] == from[0] ? 0u : 1u, uint32_t(float(p[1] - from[1]) * back + 0.5f), p[2], begin[2]);
        if (p[1] == from[1] || p[1] == to[1]) corner(p[1] == from[1] ? 2u : 3u, uint32_t(float(p[0] - from[0]) * back + 0.5f), p[2], begin[2]);
    }
}
void ground_low(uint32_t key, float cell_side, const float origin[3], float low[2]) {
    const uint32_t patch = ground_patch(key);
    const float part = patch == WHOLE_CELL ? 0 : cell_side / 4;
    low[0] = float(cell_of(key, 0)) * cell_side + float(patch & 3) * part - origin[0];
    low[1] = float(cell_of(key, 1)) * cell_side + float(patch >> 2 & 3) * part - origin[1];
}

} // namespace

uint32_t terrain_bytes(const ShapesUnit &u) {
    return u.kind == SHAPES_GROUND && ground_patch(u.key) <= SHAPES_WHOLE ? ((u.ram_bytes + 15) & ~15u) + uint32_t(sizeof(Edges)) + 16 * ground_many(u.key) : u.ram_bytes;
}

uint32_t terrain_list(const ShapesHeader *file, int32_t x, int32_t y) {
    const uint32_t key = uint32_t((y >> 2) + 32768) << 16 | uint32_t((x >> 2) + 32768);
    const ShapesUnit *u = units_of(file);
    const uint64_t rank = uint64_t(SHAPES_LIST) << 40 | uint64_t(key) << 8;
    const uint32_t i = lower(file->unit_count, rank, [u](uint32_t k) { return rank_of(u[k]); });
    return i < file->unit_count && rank_of(u[i]) == rank ? i : SHAPES_NONE;
}

bool terrain_place(const uint8_t *list, int32_t x, int32_t y, LandPlace &out) {
    const auto &l = *reinterpret_cast<const ShapesList *>(list);
    const auto *offset = reinterpret_cast<const uint32_t *>(list + sizeof l);
    for (uint32_t i = 0; i < l.count; ++i) {
        const uint8_t *const p = list + offset[i];
        int16_t at[2];
        uint16_t count[2];
        memcpy(at, p, 4);
        memcpy(count, p + 4, 4);
        if (at[0] != x || at[1] != y) continue;
        out = {p + 8, list + offset[i + 1] - 4 * count[1], count[0], count[1]};
        return true;
    }
    return false;
}

void terrain_ready(const ShapesHeader *file, uint8_t *memory, uint32_t at, uint32_t unit, const float origin[3]) {
    const ShapesUnit &u = units_of(file)[unit];
    uint8_t *const p = memory + at;
    if (u.kind == SHAPES_SHAPE || u.kind == SHAPES_FAR) {
        const auto &head = *reinterpret_cast<const ShapesShape *>(p);
        auto *b = reinterpret_cast<RoomBatch *>(p + sizeof head + head.groups * sizeof(ShapesGroup));
        const float mean = (file->ambient[0] + file->ambient[1] + file->ambient[2]) / 3;
        for (uint32_t i = 0; i < head.batches; ++i) {
            uint32_t own;
            memcpy(&own, &b[i].zero, 4);
            float hue[3] = {float(own >> 8 & 255) / 64, float(own >> 16 & 255) / 64, 0};
            hue[2] = 3 - hue[0] - hue[1];
            b[i].packet += at;
            if (own & 1) { // it shines by itself: without a normal it gets the light from all sides alone, so it is made brighter by as much as that is dark
                auto *const color = const_cast<uint8_t *>(reinterpret_cast<const uint8_t *>(packet_of(memory, b[i]) + packet_colors(b[i].count)));
                for (uint32_t k = 0; k < b[i].count; ++k) {
                    const float bright = float(color[4 * k + 3]) / mean;
                    color[4 * k] = color[4 * k + 1] = color[4 * k + 2] = 0;
                    color[4 * k + 3] = uint8_t(bright < 127 ? bright : 127);
                }
                float sum = 0;
                for (int k = 0; k < 3; ++k) sum += hue[k] *= mean / file->ambient[k];
                for (float &h : hue) h *= 3 / sum;
            }
            shape_packet(memory, b[i], false, hue[0], hue[1]);
        }
    } else if (u.kind == SHAPES_CARD) { // its palette on 16 bytes: it is followed by at least eight that are not used
        memmove(p + 32, p + sizeof(ShapesCard), u.ram_bytes - 32);
    } else if (u.kind == SHAPES_GROUND && ground_patch(u.key) <= SHAPES_WHOLE) {
        const auto &head = *reinterpret_cast<const ShapesGround *>(p);
        auto *b = reinterpret_cast<RoomBatch *>(p + sizeof head);
        for (uint32_t i = 0; i < head.batches; ++i) {
            b[i].packet += at;
            for (int k = 0; k < 3; ++k) b[i].min[k] -= origin[k], b[i].max[k] -= origin[k];
            packet_ready(memory, b[i], false);
        }
        Edges &e = edges_of(p, u);
        e = {0, ground_many(u.key), 0};
        for (uint32_t i = 0; i < 4 * e.many; ++i) heights_of(e, 0)[i] = NO_HEIGHT;
        float low[2];
        ground_low(u.key, file->cell_side, origin, low);
        const uint32_t span = ground_patch(u.key) == WHOLE_CELL ? 32 : 8, step = ground_step(u.key);
        for (uint32_t i = 0; i < head.batches; ++i)
            on_edges(memory, b[i], low, span, [&](uint32_t edge, uint32_t k, int16_t &z, int32_t begin) {
                if (k >> step < e.many) heights_of(e, edge)[k >> step] = float(begin + z) * b[i].step;
            });
    }
}

namespace {

// The ground of a cell wherever it comes from: heights and colours at the points of a square, and what texture lies where.
struct Earth {
    const uint8_t *height, *color, *squares; // `squares` null: no textures
    const ShapesNearTexture *textures;
    uint32_t kinds, side, every; // points along a side; steps of the ground between two of them, a logarithm

    int32_t z(uint32_t i, uint32_t j) const {
        int16_t v;
        memcpy(&v, height + 2 * ((j >> every) * side + (i >> every)), 2);
        return v * int32_t(HEIGHT);
    }
    const uint8_t *hue(uint32_t i, uint32_t j) const { return color + 3 * ((j >> every) * side + (i >> every)); }
    uint32_t kind(uint32_t step, uint32_t i, uint32_t j) const {
        if (!squares) return 0;
        static constexpr uint32_t FIRST[4] = {0, 512, 640, 672};
        const uint32_t at = (j >> step) * (32u >> step) + (i >> step);
        return squares[FIRST[step] + at / 2] >> (at & 1) * 4 & 15;
    }
};

} // namespace

bool terrain_make(const ShapesHeader *file, const ShapesUnit &u, const uint8_t *from, uint8_t *to) {
    constexpr uint32_t SQUARES = BATCH_VERTICES / 6;
    const uint32_t patch = ground_patch(u.key), step = ground_step(u.key), span = patch == SHAPES_WHOLE ? 32 : 8, across = span >> step;
    Earth e = {};
    if (patch == SHAPES_WHOLE) {
        const ShapesCoarseCell *const c = coarse_cell(file, u.key);
        if (!c || step < 4) return false;
        e = {reinterpret_cast<const uint8_t *>(c->height), c->color[0], nullptr, nullptr, 1, 3, 4};
    } else if (!from) return false;
    else if (u.key & 1) {
        if (step < 1 || step > 3) return false;
        e = {from + 16, from + 16 + 2 * 17 * 17, nullptr, nullptr, 1, 17, 1};
    } else {
        if (step > 3) return false;
        const auto &near = *reinterpret_cast<const ShapesNear *>(from);
        const uint8_t *const height = from + sizeof near + near.textures * sizeof(ShapesNearTexture), *const color = height + 2 * 33 * 33;
        e = {height, color, color + 3 * 33 * 33, reinterpret_cast<const ShapesNearTexture *>(from + sizeof near), near.textures, 33, 0};
    }
    const uint32_t x0 = patch == SHAPES_WHOLE ? 0 : (patch & 3) * 8, y0 = patch == SHAPES_WHOLE ? 0 : (patch >> 2) * 8;
    uint32_t many[16] = {}, batches = 0;
    for (uint32_t j = 0; j < across; ++j)
        for (uint32_t i = 0; i < across; ++i) ++many[e.kind(step, x0 + (i << step), y0 + (j << step))];
    for (uint32_t k = 0; k < 16; ++k) batches += (many[k] + SQUARES - 1) / SQUARES;
    memset(to, 0, u.ram_bytes);
    auto &head = *reinterpret_cast<ShapesGround *>(to);
    memcpy(head.magic, "GRND", 4);
    head.version = 1, head.cell[0] = int16_t(cell_of(u.key, 0)), head.cell[1] = int16_t(cell_of(u.key, 1));
    head.patch = uint8_t(patch), head.step = uint8_t(1u << step), head.distant = uint8_t(u.key & 1);
    head.batches = batches, head.corners = across * across * 6, head.packet_offset = uint32_t(sizeof head + batches * sizeof(RoomBatch));
    auto *b = reinterpret_cast<RoomBatch *>(to + sizeof head);
    uint32_t at = head.packet_offset;
    const int32_t cell = int32_t(file->cell_side), low[2] = {cell_of(u.key, 0) * cell, cell_of(u.key, 1) * cell};
    for (uint32_t kind = 0; kind < e.kinds; ++kind) {
        uint8_t square[SQUARES][2];
        uint32_t n = 0, left = many[kind];
        for (uint32_t k = 0; left; ++k) {
            const uint32_t i = x0 + (k % across << step), j = y0 + (k / across << step);
            if (e.kind(step, i, j) != kind) continue;
            square[n][0] = uint8_t(i), square[n][1] = uint8_t(j), ++n, --left;
            if (n < SQUARES && left) continue;
            const uint32_t s = 1u << step, corners = 6 * n;
            int32_t lowest[3] = {1 << 30, 1 << 30, 1 << 30}, highest[3] = {-(1 << 30), -(1 << 30), -(1 << 30)};
            for (uint32_t q = 0; q < n; ++q)
                for (uint32_t c = 0; c < 4; ++c) {
                    const uint32_t ci = square[q][0] + (c & 1) * s, cj = square[q][1] + (c >> 1) * s;
                    const int32_t p[3] = {low[0] + int32_t(ci) * int32_t(GROUND_CORNER), low[1] + int32_t(cj) * int32_t(GROUND_CORNER), e.z(ci, cj)};
                    for (int a = 0; a < 3; ++a) lowest[a] = p[a] < lowest[a] ? p[a] : lowest[a], highest[a] = p[a] > highest[a] ? p[a] : highest[a];
                }
            if (at + packet_qwords(corners) * 16 > u.ram_bytes) return false;
            *b = {};
            b->texture = e.squares ? e.textures[kind].key : SHAPES_NONE, b->packet = at, b->count = corners, b->whole = 4096, b->step = 1;
            for (int a = 0; a < 3; ++a) b->min[a] = float(lowest[a]), b->max[a] = float(highest[a]);
            auto *const p = reinterpret_cast<uint32_t *>(to + at);
            auto *place = reinterpret_cast<int16_t *>(p + PACKET_PLACES), *uv = reinterpret_cast<int16_t *>(p + packet_uv(corners));
            auto *color = reinterpret_cast<uint8_t *>(p + packet_colors(corners));
            int32_t begin[3];
            for (int a = 0; a < 3; ++a) begin[a] = (lowest[a] + highest[a]) >> 1;
            for (uint32_t q = 0; q < n; ++q)
                for (uint32_t c : {0u, 1u, 3u, 0u, 3u, 2u}) {
                    const uint32_t ci = square[q][0] + (c & 1) * s, cj = square[q][1] + (c >> 1) * s;
                    *place++ = int16_t(low[0] + int32_t(ci) * int32_t(GROUND_CORNER) - begin[0]);
                    *place++ = int16_t(low[1] + int32_t(cj) * int32_t(GROUND_CORNER) - begin[1]);
                    *place++ = int16_t(e.z(ci, cj) - begin[2]);
                    *uv++ = int16_t(e.squares ? int32_t(ci - x0) * 2048 - 8192 : int32_t(ci) * GRAIN - 16 * GRAIN);
                    *uv++ = int16_t(e.squares ? int32_t(cj - y0) * 2048 - 8192 : int32_t(cj) * GRAIN - 16 * GRAIN);
                    const uint8_t *const hue = e.hue(ci, cj);
                    for (int a = 0; a < 3; ++a) {
                        const uint32_t v = e.squares ? (hue[a] * uint32_t(e.textures[kind].factor[a]) + 128) >> 8 : hue[a];
                        *color++ = uint8_t(v < 255 ? v : 255);
                    }
                    *color++ = 128;
                }
            at += packet_qwords(corners) * 16;
            ++b, n = 0;
        }
    }
    return at == u.ram_bytes;
}

void terrain_grain(uint8_t *pixels, uint32_t *palette) {
    static int32_t dots[GRAIN_SIDE * GRAIN_SIDE];
    int64_t sum = 0;
    for (uint32_t y = 0; y < GRAIN_SIDE; ++y)
        for (uint32_t x = 0; x < GRAIN_SIDE; ++x) {
            int32_t v = 0;
            // Points by chance 16, 8, 4 and 2 dots apart, and what lies between them.
            for (uint32_t k = 4, much = 5; k; --k, much = k == 1 ? 3 : 4) {
                const uint32_t wide = 1u << k, mask = (GRAIN_SIDE >> k) - 1, i = x >> k, j = y >> k;
                const int32_t u = int32_t(x & (wide - 1)), w = int32_t(y & (wide - 1)), full = int32_t(wide);
                const auto at = [&](uint32_t a, uint32_t b) {
                    uint32_t h = (a & mask) * 0x9e3779b1u ^ (b & mask) * 0x85ebca77u ^ k * 0xc2b2ae3du;
                    h = (h ^ h >> 15) * 0x2c1b3c6du, h = (h ^ h >> 12) * 0x297a2d39u;
                    return int32_t((h ^ h >> 15) & 255);
                };
                v += int32_t(much) * 16 * ((at(i, j) * (full - u) + at(i + 1, j) * u) * (full - w) + (at(i, j + 1) * (full - u) + at(i + 1, j + 1) * u) * w) / (full * full);
            }
            dots[y * GRAIN_SIDE + x] = v, sum += v;
        }
    const int32_t mean = int32_t(sum / int64_t(GRAIN_SIDE * GRAIN_SIDE));
    for (uint32_t i = 0; i < GRAIN_SIDE * GRAIN_SIDE; ++i) {
        const int32_t v = (dots[i] - mean + 8 * GRAIN_LEVEL) / GRAIN_LEVEL;
        const uint32_t level = uint32_t(v < 0 ? 0 : v > 15 ? 15 : v);
        pixels[i / 2] = uint8_t(i & 1 ? pixels[i / 2] | level << 4 : level);
    }
    for (uint32_t i = 0; i < 16; ++i) palette[i] = 0x80000000u | uint32_t(128 + (2 * int32_t(i) - 15) * GRAIN_DEEP / 2) * 0x10101u;
}

void terrain_begin(LandTable &t, const ShapesHeader *file) {
    float ambient[3], sun[3];
    memcpy(ambient, file->ambient, 12), memcpy(sun, file->sun, 12);
    t.light = land_light(ambient, sun);
    for (uint32_t k = 0; k < 3; ++k) card_make(t.cards + k * (LAND_CARDS_BYTES / 3), k, file->ambient);
}

namespace {

// Lays the edges of the ground of a place on those beside them. Which patch lies where is looked up in a square of cells around it.
constexpr int32_t AROUND = 32;
constexpr uint32_t MOST_CELLS = 1024;
struct Beside {
    uint8_t *memory;
    uint16_t cell[2 * AROUND][2 * AROUND]; // where a cell's patches are listed, + 1
    uint16_t patch[MOST_CELLS][16];        // + 1; of a cell that is one patch only the first is there
    uint8_t step[MOST_CELLS][16];
    bool whole[MOST_CELLS];
};

// `waits`: what the place before has too is not touched yet. Whether there is such a one.
template <class Unit, class Waits> bool fit_edges(Beside &s, const ShapesHeader *file, const Pool &pool, const float origin[3], const int32_t middle[2], uint32_t count, Unit unit, Waits waits, uint32_t &fitted) {
    const ShapesUnit *const units = units_of(file);
    memset(s.cell, 0, sizeof s.cell);
    uint32_t cells = 0, last = SHAPES_NONE;
    bool open = false;
    const auto across = [&](uint32_t key, int a) { return cell_of(key, a) - middle[a] + AROUND; };
    const auto cell_at = [&](int32_t x, int32_t y) { return x < 0 || y < 0 || x >= 2 * AROUND || y >= 2 * AROUND ? 0u : uint32_t(s.cell[y][x]); };
    for (uint32_t i = 0; i < count; ++i) { // in the order of their keys: a cell's together
        const uint32_t key = units[unit(i)].key;
        const int32_t x = across(key, 0), y = across(key, 1);
        if (x < 0 || y < 0 || x >= 2 * AROUND || y >= 2 * AROUND) continue;
        if (key >> 16 != last) {
            if (cells == MOST_CELLS) break;
            last = key >> 16;
            memset(s.patch[cells], 0, sizeof s.patch[cells]);
            s.whole[cells] = ground_patch(key) == WHOLE_CELL;
            s.cell[y][x] = uint16_t(++cells);
        }
        if (ground_patch(key) > WHOLE_CELL) continue;
        const uint32_t p = ground_patch(key) & 15; // 0 for a whole one
        s.patch[cells - 1][p] = uint16_t(i + 1), s.step[cells - 1][p] = uint8_t(ground_step(key));
    }
    for (uint32_t i = 0; i < count; ++i) {
        const ShapesUnit &u = units[unit(i)];
        const int32_t x = across(u.key, 0), y = across(u.key, 1);
        const uint32_t own = cell_at(x, y);
        if (!own) continue;
        const uint32_t patch = ground_patch(u.key), step = ground_step(u.key);
        if (patch > WHOLE_CELL) continue;
        const bool whole = patch == WHOLE_CELL;
        uint64_t want = 0;
        for (uint32_t edge = 0; edge < 4; ++edge)
            for (uint32_t part = 0; part < (whole ? 4u : 1u); ++part) {
                int32_t px = whole ? (edge == 0 ? 0 : edge == 1 ? 3 : int32_t(part)) : int32_t(patch & 3), py = whole ? (edge == 2 ? 0 : edge == 3 ? 3 : int32_t(part)) : int32_t(patch >> 2);
                int32_t cx = x, cy = y;
                (edge < 2 ? px : py) += edge & 1 ? 1 : -1;
                if (px < 0) px = 3, --cx;
                if (px > 3) px = 0, ++cx;
                if (py < 0) py = 3, --cy;
                if (py > 3) py = 0, ++cy;
                const uint32_t other = cell_at(cx, cy);
                if (!other) continue;
                const uint32_t p = s.whole[other - 1] ? 0 : uint32_t(py * 4 + px);
                if (s.patch[other - 1][p] && s.step[other - 1][p] > step) want |= uint64_t(s.step[other - 1][p]) << (3 * (4 * edge + part));
            }
        uint8_t *const g = pool_find(pool, unit(i));
        if (!g) continue; // the table says so
        Edges &e = edges_of(g, u);
        if (e.done == want) continue;
        if (waits(unit(i))) {
            open = true;
            continue;
        }
        e.done = want;
        ++fitted;
        const auto &head = *reinterpret_cast<const ShapesGround *>(g);
        const auto *b = reinterpret_cast<const RoomBatch *>(g + sizeof head);
        float low[2];
        ground_low(u.key, file->cell_side, origin, low);
        for (uint32_t n = 0; n < head.batches; ++n) {
            const float steps = 1.0f / b[n].step;
            // A corner of the patch lies on two edges: the first that moves it counts, and only when none does it is where the file has it.
            on_edges(pool.memory, b[n], low, whole ? 32 : 8, [&](uint32_t edge, uint32_t k, int16_t &z, int32_t begin) {
                const uint32_t many = e.many - 1, at = k >> step;
                if (at > many) return;
                float h = heights_of(e, edge)[at];
                const auto beside = [&](uint32_t on, uint32_t along) { return uint32_t(want >> (3 * (4 * on + (whole ? (along < 32 ? along / 8 : 3) : 0)))) & 7; };
                // What lies beside is wider than a patch and runs along the whole cell: this moves the patch's own corners, too.
                const auto cell_line = [&](uint32_t on, uint32_t along, float &out) {
                    const uint32_t wide = whole ? 0 : beside(on, along);
                    if (wide <= 3) return false;
                    const uint32_t all = (on < 2 ? patch >> 2 : patch & 3) * 8 + along, from = all >> wide << wide;
                    const ShapesCoarseCell *const c9 = from == all ? nullptr : coarse_cell(file, u.key);
                    if (!c9) return false;
                    const auto point = [&](uint32_t k) {
                        const uint32_t at_edge = on & 1 ? 2 : 0;
                        return float(c9->height[on < 2 ? k / 16 * 3 + at_edge : at_edge * 3 + k / 16]) * HEIGHT - origin[2];
                    };
                    const float a = point(from), c = point(from + (1u << wide));
                    out = a + (c - a) * (float(all - from) / float(1u << wide));
                    return true;
                };
                const auto line = [&](uint32_t on, uint32_t along, float &out) {
                    if (cell_line(on, along, out)) return true;
                    const uint32_t wide = beside(on, along);
                    if (!wide || (!whole && wide > 3)) return false;
                    const uint32_t all = (whole ? 0 : (on < 2 ? patch >> 2 : patch & 3) * 8) + along, from = all >> wide << wide;
                    if (from == all) return false;
                    float a, c;
                    if (whole) {
                        a = heights_of(e, on)[from >> step], c = heights_of(e, on)[(from + (1u << wide)) >> step];
                    } else { // from one point to another of its own, which may be a corner that the edge around it moves
                        const auto own = [&](uint32_t f) {
                            float moved = heights_of(e, on)[f];
                            if (f == 0 || f == many) cell_line(on < 2 ? (f ? 3u : 2u) : (f ? 1u : 0u), on & 1 ? 8 : 0, moved);
                            return moved;
                        };
                        const uint32_t f = (along >> wide << wide) >> step;
                        a = own(f), c = own(f + ((1u << wide) >> step));
                    }
                    if (a == NO_HEIGHT || c == NO_HEIGHT) return false;
                    out = a + (c - a) * (float(all - from) / float(1u << wide));
                    return true;
                };
                if (!line(edge, k, h) && (at == 0 || at == many)) { // the other edge that has this corner
                    const uint32_t on = edge < 2 ? (at == 0 ? 2u : 3u) : (at == 0 ? 0u : 1u), along = edge & 1 ? many << step : 0;
                    line(on, along, h);
                }
                if (h != NO_HEIGHT) z = int16_t(int32_t(floorf(h * steps + 0.5f)) - begin);
            });
        }
    }
    return open;
}

uint32_t grounds(const LandTable &t) { // they stand before all others, by their units
    uint32_t n = 0;
    while (n < t.thing_count && t.things[n].kind == LandKind::GROUND && !t.things[n].goes) ++n;
    return n;
}

} // namespace

uint32_t terrain_stand(const ShapesHeader *file, const Pool &pool, uint32_t unit) {
    const ShapesUnit *const units = units_of(file);
    const ShapesUnit &u = units[unit];
    if (u.kind != SHAPES_SHAPE && u.kind != SHAPES_FAR && u.kind != SHAPES_TEXTURE) return SHAPES_NONE;
    const auto same = [&](uint32_t i) { return i < file->unit_count && units[i].kind == u.kind && units[i].key == u.key; };
    // All levels lie beside each other. Of shapes the first is the finest, of pictures the coarsest; what is better comes first.
    const uint32_t finer = u.kind == SHAPES_TEXTURE ? 1u : ~0u;
    for (const uint32_t way : {finer, 0u - finer})
        for (uint32_t i = unit + way; same(i); i += way)
            if (pool_find(pool, i)) return i;
    return SHAPES_NONE;
}

namespace {

int32_t cell_down(int32_t a, int32_t b) { return a >= 0 ? a / b : -((b - 1 - a) / b); }

constexpr uint32_t WHITE = LAND_TEXTURES, STANDING = 1u << 31; // a thing's id; those of ground are its units, which are fewer
constexpr uint32_t MERGED = 0xfe000000; // from here on they are merged tiles: (y + 2048) << 12 | (x + 2048), in cells
uint8_t cell_number(int32_t x, int32_t y) { return uint8_t((y & 15) << 4 | (x & 15)); }
const char *const MISSING = "the land: a unit of the place is not there", *const MANY = "the land: more in a place than there is room for";

} // namespace

uint32_t terrain_number(const LandThing &x) { return x.kind != LandKind::GROUND && x.id < MERGED ? x.id & ~STANDING : 0; }

const char *terrain_begin_table(LandBuilding &g, LandTable &t, const ShapesHeader *file, const Pool &pool, const LandPlace &p, const LandTable *before) {
    g = {};
    g.file = file, g.pool = &pool, g.p = p, g.t = &t, g.before = before;
    t.fading = false, t.going_count = 0, t.clock = 0;
    g.last_id = g.last_key = SHAPES_NONE, g.last_place = WHITE;
    t.memory = pool.memory;
    t.thing_count = t.batch_count = t.texture_count = t.stand_count = 0;
    // Its units come in the order of their kinds: shapes, cards, textures, ground, ...
    for (uint32_t k = 0; k <= 8; ++k) g.first[k] = lower(p.unit_count, uint64_t(k) << 40, [&](uint32_t i) { return rank_of(units_of(file)[terrain_unit(p, i)]); });
    g.cards = g.first[SHAPES_CARD + 1] - g.first[SHAPES_CARD], g.pictures = g.first[SHAPES_TEXTURE + 1] - g.first[SHAPES_TEXTURE];
    if (g.cards + g.pictures > LAND_TEXTURES) return MANY;
    // Everything that a place draws is in the cell unit of the place itself.
    const int32_t across = int32_t(file->cell_side / file->place_side);
    const int32_t cx = cell_down(t.place[0], across) - file->cell_low[0], cy = cell_down(t.place[1], across) - file->cell_low[1];
    if (cx < 0 || cy < 0 || uint32_t(cx) >= file->cell_across || uint32_t(cy) >= file->cell_down) return MISSING;
    const uint32_t cell_unit = reinterpret_cast<const uint32_t *>(reinterpret_cast<const uint8_t *>(file) + file->cell_offset)[uint32_t(cy) * file->cell_across + uint32_t(cx)];
    const uint8_t *const cell = cell_unit == SHAPES_NONE ? nullptr : pool_find(pool, cell_unit);
    if (!cell && p.use_count) return MISSING;
    g.standing = cell ? reinterpret_cast<const ShapesCell *>(cell)->things : 0;
    g.things = cell ? reinterpret_cast<const ShapesThing *>(cell + sizeof(ShapesCell)) : nullptr;
    return nullptr;
}

uint32_t terrain_blocks(const uint8_t *p) {
    uint16_t side[2];
    memcpy(side, p + 8, 4);
    return p[0] == 'C' || p[12] == 4 ? gs_blocks4(side[0], side[1]) + 1 : gs_blocks(side[0], side[1]) + GS_PALETTE_BLOCKS;
}

namespace {

uint32_t picture_of(const LandTable &t, const LandBatch &b) { return b.texture == WHITE ? SHAPES_NONE : t.textures[b.texture]; }

void fades_begin(LandBuilding &g) {
    LandTable &t = *g.t;
    g.part = g.before ? LandBuilding::FADING : LandBuilding::READY;
    g.next = g.old = 0;
    g.own_things = t.thing_count, g.own_batches = t.batch_count, g.own_textures = t.texture_count;
    if (!g.before) return;
    g.blocks = 2; // the white one
    for (uint32_t i = 0; i < t.texture_count; ++i) g.blocks += terrain_blocks(pool_find(*g.pool, t.textures[i]));
    if (g.blocks > t.room) {
        g.part = LandBuilding::READY;
        return;
    }
    memset(g.place_of_old, 0xff, sizeof g.place_of_old);
    memset(g.merged, 0, sizeof g.merged);
    for (const LandTable *of : {static_cast<const LandTable *>(g.t), g.before})
        for (uint32_t i = 0; i < of->thing_count; ++i)
            if (const LandThing &x = of->things[i]; !x.goes && x.kind != LandKind::GROUND && x.id >= MERGED) g.merged[x.cell / 32] |= 1u << x.cell % 32;
}
uint32_t fades_turn(const LandBuilding &g, const LandThing &x) {
    const uint32_t what = x.kind == LandKind::GROUND ? units_of(g.file)[x.id].key >> 8 : g.merged[x.cell / 32] >> x.cell % 32 & 1 ? x.cell : x.id; // of ground: its patch
    return (what * 0x9e3779b1u >> 16) * FADE_TURNS >> 16;
}

// Where a picture of the table before is in the new one, behind its own if it has it not. SHAPES_NONE: there is no room for it.
uint32_t fades_picture(LandBuilding &g, uint32_t old) {
    if (old == WHITE) return WHITE;
    LandTable &t = *g.t;
    uint16_t &place = g.place_of_old[old];
    if (place != 0xffff) return place;
    const uint32_t unit = g.before->textures[old];
    for (uint32_t i = 0; i < t.texture_count; ++i)
        if (t.textures[i] == unit) return place = uint16_t(i);
    const uint8_t *const picture = pool_find(*g.pool, unit);
    if (!picture || t.texture_count == LAND_TEXTURES) return SHAPES_NONE;
    g.blocks += terrain_blocks(picture);
    if (g.blocks > t.room) return SHAPES_NONE;
    g.stage[t.texture_count] = 0;
    t.textures[t.texture_count] = unit;
    return place = uint16_t(t.texture_count++);
}

// All that has the next number in one of the tables. Both have them in rising order.
void fades_go(LandBuilding &g) {
    LandTable &t = *g.t;
    const LandTable &was = *g.before;
    const uint32_t before = g.next < g.own_things ? t.things[g.next].id : ~0u;
    const uint32_t after = g.old < was.thing_count && !was.things[g.old].goes ? was.things[g.old].id : ~0u; // what goes from it already stands behind the others
    const uint32_t id = before < after ? before : after;
    if (id == ~0u) {
        g.part = LandBuilding::READY;
        return;
    }
    uint32_t to = g.next, old_to = g.old;
    while (to < g.own_things && t.things[to].id == id) ++to;
    while (old_to < was.thing_count && !was.things[old_to].goes && was.things[old_to].id == id) ++old_to;
    const auto same = [&](const LandBatch &a, const LandBatch &b) { return a.at == b.at && picture_of(t, a) == picture_of(was, b); };
    for (uint32_t i = g.next; i < to; ++i) {
        const uint32_t turn = fades_turn(g, t.things[i]);
        for (uint32_t k = t.things[i].first; k < t.things[i].first + t.things[i].count; ++k) {
            LandBatch &b = t.batches[k];
            bool there = b.texture != WHITE && g.stage[b.texture]; // what is mixed with what is behind it anyway does not fade
            for (uint32_t j = g.old; j < old_to && !there; ++j)
                for (uint32_t n = was.things[j].first; n < was.things[j].first + was.things[j].count && !there; ++n) there = same(b, was.batches[n]);
            if (!there) b.fade = 1 + turn, t.fading = true;
        }
    }
    for (uint32_t j = g.old; j < old_to; ++j) {
        const uint32_t turn = was.things[j].kind == LandKind::GROUND ? FADE_TURNS - 1 : fades_turn(g, was.things[j]);
        LandThing *copy = nullptr;
        for (uint32_t n = was.things[j].first; n < was.things[j].first + was.things[j].count; ++n) {
            const LandBatch &b = was.batches[n];
            bool there = was.turn[n] >= was.first_cover;
            for (uint32_t i = g.next; i < to && !there; ++i)
                for (uint32_t k = t.things[i].first; k < t.things[i].first + t.things[i].count && !there; ++k) there = same(t.batches[k], b);
            if (there) continue;
            const uint32_t picture = fades_picture(g, b.texture);
            if (picture == SHAPES_NONE || (!copy && t.thing_count == LAND_THINGS) || !add_batch(t, b.at, copy ? t.thing_count - 1 : t.thing_count, picture)) {
                t.thing_count = g.own_things, t.batch_count = g.own_batches, t.texture_count = g.own_textures, t.fading = false;
                g.part = LandBuilding::READY;
                return;
            }
            t.batches[t.batch_count - 1].fade = 1 + FADE_TURNS + turn;
            if (!copy) {
                copy = &t.things[t.thing_count++];
                *copy = was.things[j];
                copy->first = t.batch_count - 1, copy->count = 0, copy->goes = true;
            }
            ++copy->count;
            t.fading = true;
        }
    }
    g.next = to, g.old = old_to;
}

} // namespace

void terrain_fade(LandTable &t) {
    const auto part = [&](uint32_t turn) {
        const uint32_t begin = turn * FADE_PART;
        return t.clock <= begin ? 0u : t.clock >= begin + FADE_PART ? uint32_t(FADE_WHOLE) : (t.clock - begin) * FADE_WHOLE / FADE_PART;
    };
    t.fade[0] = FADE_WHOLE;
    if (t.clock >= FADE_ALL) t.fading = false;
    for (uint32_t i = 0; i < FADE_TURNS; ++i) {
        t.fade[1 + i] = uint8_t(t.fading ? part(i) : FADE_WHOLE);
        t.fade[1 + FADE_TURNS + i] = uint8_t(t.fading ? FADE_WHOLE - part(i + 1) : 0);
    }
}

bool terrain_go(LandBuilding &g, uint32_t most, const char *&problem) {
    problem = nullptr;
    LandTable &t = *g.t;
    const LandPlace &p = g.p;
    const Pool &pool = *g.pool;
    const ShapesHeader *const file = g.file;
    const ShapesUnit *const units = units_of(file);
    const ShapesModel *const models = models_of(file);
    uint8_t *const memory = pool.memory, *const stage = g.stage;
    const uint32_t *const first = g.first, cards = g.cards, pictures = g.pictures;
    const auto rank = [&](uint32_t i) { return rank_of(units[terrain_unit(p, i)]); };
    // The payload of a unit of the place, or of its stand-in.
    const auto payload = [&](uint32_t unit, bool &stand) -> uint8_t * {
        uint8_t *at = pool_find(pool, unit);
        stand = !at;
        if (at) return at;
        const uint32_t other = terrain_stand(file, pool, unit);
        if (other == SHAPES_NONE || t.stand_count >= LAND_STANDS) return nullptr;
        if (!t.stand_count || t.stands[t.stand_count - 1] != other) t.stands[t.stand_count++] = other;
        return pool_find(pool, other);
    };
    const auto stop = [&](const char *why) { return problem = why, true; };
    for (; g.part == LandBuilding::TEXTURES; --most) {
        if (!most) return false;
        const uint32_t i = g.next++;
        if (i == cards + pictures) {
            t.texture_count = i, g.part = LandBuilding::GROUND, g.next = first[SHAPES_GROUND];
            break;
        }
        uint32_t unit = terrain_unit(p, first[SHAPES_CARD] + i);
        bool stand;
        const uint8_t *const picture = payload(unit, stand);
        if (!picture) return stop(MISSING);
        if (stand) unit = t.stands[t.stand_count - 1];
        t.textures[i] = unit;
        const uint8_t kind = i < cards ? uint8_t(CUTOUT) : reinterpret_cast<const ShapesTexture *>(picture)->kind;
        stage[i] = kind == BLEND ? 1 : kind == ADD ? 2 : 0;
    }
    // The place of a texture in graphics memory, by its key. The level is not asked: a place has one of each.
    const auto place_of = [&](uint32_t key) {
        if (key == g.last_key) return g.last_place;
        const uint32_t at = first[SHAPES_TEXTURE] + lower(pictures, uint64_t(SHAPES_TEXTURE) << 40 | uint64_t(key) << 8, [&](uint32_t i) { return rank(first[SHAPES_TEXTURE] + i); });
        if (at >= first[SHAPES_TEXTURE + 1] || units[terrain_unit(p, at)].key != key) return SHAPES_NONE;
        g.last_key = key;
        return g.last_place = at - first[SHAPES_CARD];
    };
    // Another level may show pictures that the place's own does not: any size of them that is there, behind the others.
    const auto other_place = [&](uint32_t key) {
        const uint32_t own = place_of(key);
        if (own != SHAPES_NONE) return own;
        for (uint32_t i = cards + pictures; i < t.texture_count; ++i)
            if (units[t.textures[i]].key == key) return i;
        for (uint32_t i = lower(file->unit_count, uint64_t(SHAPES_TEXTURE) << 40 | uint64_t(key) << 8, [&](uint32_t n) { return rank_of(units[n]); });
             i < file->unit_count && units[i].kind == SHAPES_TEXTURE && units[i].key == key; ++i) {
            const uint8_t *const picture = pool_find(pool, i);
            if (!picture || t.texture_count >= LAND_TEXTURES || t.stand_count >= LAND_STANDS) continue;
            const uint8_t kind = reinterpret_cast<const ShapesTexture *>(picture)->kind;
            stage[t.texture_count] = kind == BLEND ? 1 : kind == ADD ? 2 : 0;
            t.stands[t.stand_count++] = t.textures[t.texture_count] = i;
            return t.texture_count++;
        }
        return SHAPES_NONE;
    };

    for (; g.part == LandBuilding::GROUND; --most) {
        if (!most) return false;
        const uint32_t i = g.next++;
        if (i == first[SHAPES_GROUND + 1]) {
            g.part = LandBuilding::THINGS, g.next = 0;
            break;
        }
        if (ground_patch(units[terrain_unit(p, i)].key) > SHAPES_WHOLE) continue;
        if (t.thing_count >= LAND_THINGS) return stop(MANY);
        const uint8_t *const patch = pool_find(pool, terrain_unit(p, i));
        if (!patch) return stop(MISSING);
        const auto &head = *reinterpret_cast<const ShapesGround *>(patch);
        const auto *b = reinterpret_cast<const RoomBatch *>(patch + sizeof head);
        LandThing &x = t.things[t.thing_count];
        x = {{{{1, 0, 0}, {0, 1, 0}, {0, 0, 1}}, {0, 0, 0}}, {1e9f, 1e9f, 1e9f}, {-1e9f, -1e9f, -1e9f}, {}, {}, 0, t.batch_count, head.batches, nullptr, LandKind::GROUND, false, false, false, 0, 0, terrain_unit(p, i)};
        for (uint32_t k = 0; k < head.batches; ++k) {
            for (int a = 0; a < 3; ++a) x.low[a] = fminf(x.low[a], b[k].min[a]), x.high[a] = fmaxf(x.high[a], b[k].max[a]);
            const uint32_t place = head.distant ? WHITE : place_of(b[k].texture);
            if (place == SHAPES_NONE) return stop(MISSING);
            if (!add_batch(t, uint32_t(reinterpret_cast<const uint8_t *>(b + k) - memory), t.thing_count, place)) return stop(MANY);
        }
        ball(x);
        ++t.thing_count;
    }

    for (; g.part == LandBuilding::THINGS; ++g.next, --most) {
        if (!most) return false;
        if (g.next == p.use_count) {
            fades_begin(g);
            break;
        }
        const uint8_t *use = p.uses + g.use_at;
        uint32_t id;
        memcpy(&id, use, 4);
        const uint32_t shape = use[4], level = use[5] & 15, bytes = use[5] >> 4;
        uint64_t mask = 0;
        memcpy(&mask, use + 6, bytes);
        g.use_at += 6 + bytes;
        const bool card = level == SHAPES_CARD_LEVEL;
        if (id != g.last_id || card) {
            const uint32_t k = lower(g.standing, id, [&g](uint32_t n) { return g.things[n].id; });
            if (k >= g.standing || g.things[k].id != id) return stop(MISSING);
            g.thing = g.things + k;
            if (t.thing_count >= LAND_THINGS) return stop(MANY);
            LandThing &x = t.things[t.thing_count++];
            frame_of(*g.thing, t.origin, x.frame);
            const ShapesModel &m = models[g.thing->model];
            memcpy(x.low, m.low, 12), memcpy(x.high, m.high, 12);
            for (int a = 0; a < 3; ++a) x.towards[a] = dot3(x.frame.axis[a], file->towards) / g.thing->scale / 127;
            x.first = t.batch_count, x.count = 0, x.block = nullptr, x.haze = false;
            x.kind = card ? LandKind::CARD : LandKind::SHAPE, x.goes = x.gone = false, x.layers = 0, x.id = STANDING | id;
            const float *const at = g.thing->at;
            x.cell = x.id >= MERGED ? cell_number(int32_t(id & 4095) - 2048, int32_t(id >> 12 & 4095) - 2048) : cell_number(int32_t(floorf(at[0] / file->cell_side)), int32_t(floorf(at[1] / file->cell_side)));
            ball(x);
            g.last_id = card ? SHAPES_NONE : id;
        }
        const ShapesThing *const thing = g.thing;
        LandThing &x = t.things[t.thing_count - 1];
        if (card) {
            const uint64_t key = uint64_t(SHAPES_CARD) << 40 | uint64_t(thing->model) << 8;
            const uint32_t at = first[SHAPES_CARD] + lower(cards, key, [&](uint32_t n) { return rank(first[SHAPES_CARD] + n); });
            if (at >= first[SHAPES_CARD + 1] || units[terrain_unit(p, at)].key != thing->model) return stop(MISSING);
            float size[3];
            for (int k = 0; k < 3; ++k) size[k] = x.high[k] - x.low[k];
            const uint32_t kind = models[thing->model].shape_count == 0 ? 2 : size[2] > fmaxf(size[0], size[1]) ? 0 : 1;
            for (int k = 0; k < 3; ++k) // its axes become as long as its box
                for (int c = 0; c < 3; ++c) x.frame.at[c] += x.frame.axis[k][c] * x.low[k], x.frame.axis[k][c] *= size[k];
            for (int k = 0; k < 3; ++k) x.low[k] = 0, x.high[k] = 1;
            if (!add_batch(t, kind * (LAND_CARDS_BYTES / 3), t.thing_count - 1, at - first[SHAPES_CARD])) return stop(MANY);
            x.count = 1;
            continue;
        }
        const uint64_t key = uint64_t(SHAPES_SHAPE) << 40 | uint64_t(thing->model << 8 | shape) << 8 | level;
        const uint32_t at = lower(first[SHAPES_SHAPE + 1], key, rank);
        if (at >= first[SHAPES_SHAPE + 1] || rank(at) != key) return stop(MISSING);
        bool stand;
        uint8_t *const s = payload(terrain_unit(p, at), stand);
        if (!s) return stop(MISSING);
        if (stand) mask = ~uint64_t{0}; // its parts are others: all of them
        const auto &head = *reinterpret_cast<const ShapesShape *>(s);
        const auto *group = reinterpret_cast<const ShapesGroup *>(s + sizeof head);
        auto *b = reinterpret_cast<RoomBatch *>(s + sizeof head + head.groups * sizeof(ShapesGroup));
        for (uint32_t n = 0; n < head.groups; ++n) {
            if (!(mask >> n & 1)) continue;
            for (uint32_t k = group[n].first_batch; k < group[n].first_batch + group[n].batches; ++k) {
                const uint32_t place = stand ? other_place(b[k].texture) : place_of(b[k].texture);
                if (place == SHAPES_NONE && stand) continue;
                if (place == SHAPES_NONE) return stop(MISSING);
                if (stage[place] && !blends(memory, b[k])) {
                    const uint32_t *const end = packet_of(memory, b[k]) + packet_tag(b[k].count);
                    float hue[2];
                    memcpy(hue, end + 4, 8);
                    shape_packet(memory, b[k], true, hue[0], hue[1]);
                }
                if (!add_batch(t, uint32_t(reinterpret_cast<const uint8_t *>(b + k) - memory), t.thing_count - 1, place)) return stop(MANY);
                if (const uint32_t on = land_layer(b[k]); on > x.layers) x.layers = on & 3;
                ++x.count;
            }
        }
    }
    for (; g.part == LandBuilding::FADING; --most) {
        if (!most) return false;
        fades_go(g);
    }
    return true;
}

void terrain_edges(LandTable &t, const ShapesHeader *file, const Pool &pool, const LandTable *before) {
    static Beside beside;
    const int32_t across = int32_t(file->cell_side / file->place_side), middle[2] = {cell_down(t.place[0], across), cell_down(t.place[1], across)};
    const uint32_t old = before ? grounds(*before) : 0;
    uint32_t k = 0;
    const auto waits = [&](uint32_t unit) { // both rise
        while (k < old && before->things[k].id < unit) ++k;
        return k < old && before->things[k].id == unit;
    };
    t.edges_wait = fit_edges(beside, file, pool, t.origin, middle, grounds(t), [&t](uint32_t i) { return t.things[i].id; }, waits, t.fitted);
}

void terrain_end(LandBuilding &g) {
    LandTable &t = *g.t;
    const uint8_t *const stage = g.stage;
    t.fitted = 0;
    terrain_edges(t, g.file, *g.pool, t.fading ? g.before : nullptr);

    // In the order in which they are drawn: counted, then laid down.
    static uint16_t begin[3 * (LAND_TEXTURES + 1) + 1];
    memset(begin, 0, sizeof begin);
    const auto slot = [&](const LandBatch &b) { return stage[b.texture] * (LAND_TEXTURES + 1) + b.texture; };
    for (uint32_t i = 0; i < t.batch_count; ++i) ++begin[slot(t.batches[i]) + 1];
    for (uint32_t i = 1; i < 3 * (LAND_TEXTURES + 1) + 1; ++i) begin[i] = uint16_t(begin[i] + begin[i - 1]);
    t.first_cover = begin[LAND_TEXTURES + 1], t.first_add = begin[2 * (LAND_TEXTURES + 1)];
    for (uint32_t i = 0; i < t.batch_count; ++i) t.order[t.turn[i] = begin[slot(t.batches[i])]++] = uint16_t(i);
    memset(t.seen, 0, t.batch_count);
}

void terrain_drawn(const LandTable &t, const LandPlace &p, Pool &pool) {
    for (uint32_t i = 0; i < t.stand_count; ++i)
        if (pool_has(pool, t.stands[i])) pool_drawn(pool, t.stands[i]);
    for (uint32_t i = 0; i < p.unit_count; ++i)
        if (pool_has(pool, terrain_unit(p, i))) pool_drawn(pool, terrain_unit(p, i));
}
