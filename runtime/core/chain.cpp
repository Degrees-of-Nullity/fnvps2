#include "chain.h"
#include "haze.h"
#include "style.h"
#include "writer.h"
#include "scratch.h"

#include <math.h>
#include <string.h>

#include <initializer_list>

namespace {

constexpr float DEPTH = 65500.0f / 32.0f; // half the range, before ftoi4 multiplies by 16
constexpr float BLEND_LIFT = 6.0f / 16.0f; // brings decals this many depth steps nearer
constexpr uint32_t PSM_16 = 2;
constexpr uint32_t CUT_BATCHES = 96; // full batches of cut triangles in a frame without the new land
constexpr uint32_t LAND_LIGHT_WORDS = 16;
constexpr uint32_t LAND_BATCH_WORDS = 2 * REF_WORDS + 4; // of the new land: a packet, and the place of its thing or an end of its own
constexpr uint32_t HAZE_BATCH_EXTRA = 8, HAZE_CONSTANT_EXTRA = 12, MAX_HAZE_SPLITS = 1536; // chain words and split cap when haze is on

struct DepthRange { float scale, offset, behind = 0; }; // behind: so much of its distance farther away than it is, and a little
constexpr DepthRange NORMAL_DEPTH{DEPTH, DEPTH}, LIFTED_DEPTH{DEPTH, DEPTH + BLEND_LIFT};
constexpr float BEHIND = 0.01f, BEHIND_STEPS = 1.5f / (16 * DEPTH); // what goes from the land stands behind what comes, which has almost the same shape
constexpr DepthRange BEHIND_DEPTH{DEPTH, DEPTH, BEHIND};
// view_matrix() has 2 * VIEW_NEAR / z - 1 for a depth.
inline void set_behind(float matrix[4][4], float part) {
    for (int i = 0; i < 4; ++i) matrix[i][2] -= BEHIND_STEPS * matrix[i][3];
    matrix[3][2] -= 2 * VIEW_NEAR * part;
}
// What lies on a surface, a sign or the stripes of a road, is brought so many steps nearer for each layer: near by that is nothing, and far away, where a step is long, enough.
constexpr float BEFORE = 2.5f / (16 * DEPTH);
inline void set_before(float matrix[4][4]) {
    for (int i = 0; i < 4; ++i) matrix[i][2] += BEFORE * matrix[i][3];
}
constexpr DepthRange HELD_DEPTH{DEPTH * 0.04f, DEPTH * 1.96f}; // nearer than anything the player can touch

inline float look_w(const Look &l, const float *p) {
    return l.offset[2] + l.view.ahead[0] * p[0] + l.view.ahead[1] * p[1] + l.view.ahead[2] * p[2];
}
inline bool vertices_need_haze(const Look &l, const RoomVertex *v, uint32_t n) {
    for (uint32_t i = 0; i < n; ++i) if (look_w(l, v[i].position) > HAZE_NEAR) return true;
    return false;
}
inline bool batch_needs_haze(const Look &l, const RoomBatch &b) {
    float w = l.offset[2];
    for (int k = 0; k < 3; ++k) {
        const float c = l.view.ahead[k];
        w += c * (c > 0.0f ? b.max[k] : b.min[k]);
    }
    return w > HAZE_NEAR;
}
inline bool actor_batch_needs_haze(const Look &l, const uint16_t *index, const float (*points)[4], uint32_t first, uint32_t count) {
    for (uint32_t k = first; k < first + count; ++k)
        if (look_w(l, points[index[k]]) > HAZE_NEAR) return true;
    return false;
}
void emit_batch(Writer &w, const void *file, const RoomBatch &b, bool blend, uint32_t program) {
    (void)blend;
    if (!program) {
        w.ref(batch_packet(file, b));
        return;
    }
    const Packet p = batch_packet(file, b);
    const auto *q = static_cast<const uint32_t *>(p.data);
    const uint32_t m = packet_tag(b.count) + 8, k = m / 4, rem = m % 4;
    w.ref({q, k});
    w.open();
    if (rem >= 3) w.word(0);
    if (rem >= 2) w.real(b.whole);
    if (rem >= 1) w.real(b.step);
    w.word(VIF_MSCAL | program);
    w.close();
}
inline uint32_t packed_haze_program(bool blend) { return blend ? PACKED_BLEND_HAZE_PROGRAM : PACKED_HAZE_PROGRAM; }
void fogcol(Writer &w, const uint8_t rgb[3]) {
    w.open();
    w.registers(1);
    w.reg(FOGCOL, uint64_t{rgb[0]} | uint64_t{rgb[1]} << 8 | uint64_t{rgb[2]} << 16);
    w.close();
}

// What the numbers above have to keep to; see "No overflow" in docs/invariants.md.
constexpr uint32_t VU_BATCH = 2 + 3 * BATCH_VERTICES; // quadwords that come in at most; one fewer goes out
static_assert(BATCH_VERTICES == 72, "runtime/vu1/world.vsm counts on it");
static_assert(VU_BASE >= 8 && VU_OFFSET >= 2 * VU_BATCH && VU_BASE + VU_OFFSET + 2 * VU_BATCH <= 1024, "the buffers overlap or do not fit");
static_assert(BATCH_VERTICES <= 255 && VU_BATCH <= 0x3ff, "VIF: vertices in one UNPACK, its address");
static_assert(CLIP_VERTICES <= int(BATCH_VERTICES), "a cut triangle has to fit in an empty batch");
static_assert((2048.0f + VIEW_REACH) * 16.0f < 65536.0f && (2048.0f - VIEW_REACH) * 16.0f >= 0.0f, "GS: a coordinate");
static_assert((LIFTED_DEPTH.offset + LIFTED_DEPTH.scale) * 16.0f < 65536.0f && (HELD_DEPTH.offset + HELD_DEPTH.scale) * 16.0f < 65536.0f, "GS: a depth");
static_assert((NORMAL_DEPTH.offset + BEFORE * DEPTH * 3 + NORMAL_DEPTH.scale) * 16.0f < 65536.0f, "GS: a depth of what lies on something");
static_assert(CALL_WORDS <= REF_WORDS, "a part that is called takes no more than one whose batches are listed");
static_assert(MODEL_BRIGHTEST * MOST_TINT < 256.0f && ACTOR_BRIGHTEST * MOST_TINT < 256.0f, "GS: a colour");

// Gathers cut triangles that share a texture and writes them in batches.
struct Cutter {
    Writer &w;
    FrameStats &stats;
    const Plane *planes;
    Sorter sorter;
    uint32_t purse; // words that it, the new land and the haze over it may still take
    RoomVertex pending[BATCH_VERTICES];
    uint32_t count = 0;
    bool blend = false;
    bool haze = false;
    Look look{};

    bool pay(uint32_t words) {
        if (words > purse) return false;
        purse -= words;
        return true;
    }
    // Makes room for so many corners. A batch is paid in full before its first one, and what it did not need comes back when it is written.
    bool holds(uint32_t corners) {
        if (count + corners > BATCH_VERTICES) flush();
        if (count || pay(batch_words(BATCH_VERTICES))) return true;
        ++stats.clip_lost;
        return false;
    }
    void flush() {
        if (count == 0) return;
        uint32_t program = 0;
        if (haze && vertices_need_haze(look, pending, count)) program = blend ? HAZE_BLEND_PROGRAM : HAZE_PROGRAM;
        const uint32_t *const from = w.at();
        w.open();
        vertices(w, pending, count, blend, program);
        w.close();
        const uint32_t took = static_cast<uint32_t>(w.at() - from);
        stats.cut_words += took;
        purse += batch_words(BATCH_VERTICES) - took;
        count = 0;
    }
    void within(const Plane *safe) { planes = safe; sorter = view_sorter(safe); }
    void set_haze(const Look &l, bool on) {
        if (count && (haze != on)) flush();
        look = l, haze = on;
    }
    void add(const void *file, const RoomBatch &b) {
        const PacketReader corners(file, b);
        for (uint32_t i = 0; i < b.count; i += 3) {
            RoomVertex v[3];
            for (uint32_t k = 0; k < 3; ++k) corners.place(i + k, v[k]);
            if (view_side(sorter, v) != Side::UNSURE) continue; // VU1 draws it, or nobody has to
            for (uint32_t k = 0; k < 3; ++k) corners.rest(i + k, v[k]);
            triangle(v);
        }
    }
    // Whether what is left of it will be drawn from here.
    bool triangle(const RoomVertex *v) {
        RoomVertex out[CLIP_VERTICES];
        const int n = clip_triangle(v, planes, CLIP_PLANES, out);
        if (n <= 0) return false;
        if (!holds(static_cast<uint32_t>(n))) return false;
        memcpy(pending + count, out, static_cast<uint32_t>(n) * sizeof(RoomVertex));
        count += static_cast<uint32_t>(n);
        ++stats.clipped;
        return true;
    }
    void emit_unclipped(const RoomVertex *v) {
        if (!holds(3)) return;
        memcpy(pending + count, v, 3u * sizeof(RoomVertex));
        count += 3u;
    }
    void emit(const RoomVertex *v) {
        RoomVertex out[CLIP_VERTICES];
        const int n = clip_triangle(v, planes, CLIP_PLANES, out);
        if (n == 0) return;
        const RoomVertex *src = n == CLIP_UNTOUCHED ? v : out;
        const uint32_t m = n == CLIP_UNTOUCHED ? 3u : static_cast<uint32_t>(n);
        if (!holds(m)) return;
        memcpy(pending + count, src, m * sizeof(RoomVertex));
        count += m;
        if (n != CLIP_UNTOUCHED) ++stats.clipped;
    }
};

// Waits only for the VU to finish: the GS may still be drawing. `over`: the land's program for the haze, which has one tag for all, mixes what it draws.
void constants(Writer &w, const Look &l, const DepthRange &depth, const float *tint, bool haze, bool over = false) {
    float matrix[4][4];
    view_matrix(l, matrix);
    if (depth.behind > 0) set_behind(matrix, depth.behind);
    w.open();
    w.word(VIF_NOP); w.word(VIF_NOP); w.word(VIF_FLUSHE); w.word(vif(V4_32, 8, 0));
    for (auto &column : matrix) for (float f : column) w.real(f);
    const float row6[4] = {haze ? 255.0f : 0.0f, 0.0f, haze ? 16.0f : 1.0f, 0.0f};
    for (float f : {VIEW_REACH, VIEW_REACH, depth.scale, haze ? HAZE_SLOPE : 0.0f,
                     2048.0f, 2048.0f, depth.offset, haze ? HAZE_BASE : 0.0f,
                     row6[0], row6[1], row6[2], row6[3],
                     tint[0], tint[1], tint[2], 1.0f}) w.real(f);
    if (haze) {
        w.word(vif(V4_32, 2, HAZE_TAG_QWORD));
        w.pair(uint64_t{0} | uint64_t{haze_tag_high(over)} << 32);
        w.pair(uint64_t{HAZE_REGISTERS});
        w.pair(uint64_t{0} | uint64_t{haze_tag_high(true)} << 32);
        w.pair(uint64_t{HAZE_REGISTERS});
    }
    w.close();
}

// Of the constants only how near things are: so many layers of BEFORE. The room's own constants have to be there.
constexpr uint32_t LAYER_WORDS = 4 + 4 + 4;
void layer(Writer &w, uint32_t layers, bool haze) {
    w.open();
    w.word(VIF_NOP); w.word(VIF_NOP); w.word(VIF_FLUSHE); w.word(vif(V4_32, 1, 5));
    for (float f : {2048.0f, 2048.0f, NORMAL_DEPTH.offset + BEFORE * DEPTH * float(layers), haze ? HAZE_BASE : 0.0f}) w.real(f);
    w.close();
}

// From here on, things are drawn over the picture: covering it or adding light, tested against the
// depth or not, and leaving the depth alone or not.
void mode(Writer &w, const Stage &g, uint64_t alpha, uint64_t test, bool keep_depth) {
    w.open();
    w.registers(3);
    w.reg(ALPHA_1, alpha);
    w.reg(TEST_1, test);
    w.reg(ZBUF_1, g.depth_address / 2048 | uint64_t{PSM_16} << 24 | uint64_t{keep_depth} << 32);
    w.close();
}

// Cleared in columns, each as wide as half a page of the frame buffer: across a wider one the GS
// may have to change pages on every pair of lines (docs/cost-model.md).
constexpr int CLEAR_WIDTH = 32;
constexpr uint32_t BEGIN_REGISTERS = 14 + 2 * (SCREEN_WIDTH / CLEAR_WIDTH);
static_assert(SCREEN_WIDTH % CLEAR_WIDTH == 0);

// What the GS adds to a dot before it cuts the colour to 5 bits, by the dot's place in 4 x 4: -4 to 3, each twice, and never two alike side by side.
// Without it, light weaker than one step of 8 is lost, in one colour sooner than in another.
constexpr uint64_t dither() {
    constexpr int ORDER[4][4] = {{0, 8, 2, 10}, {12, 4, 14, 6}, {3, 11, 1, 9}, {15, 7, 13, 5}};
    uint64_t all = 0;
    for (int y = 0; y < 4; ++y)
        for (int x = 0; x < 4; ++x) all |= uint64_t((ORDER[y][x] / 2 - 4) & 7) << (16 * y + 4 * x);
    return all;
}
constexpr uint64_t DITHER = dither();

constexpr uint8_t BARE[3] = {16, 12, 8};
void begin(Writer &w, const Stage &g, uint32_t frame_address, bool bare, const uint8_t *bg) {
    w.open();
    w.registers(BEGIN_REGISTERS, VIF_FLUSHA); // the end of a texture may still be in the GIF
    w.reg(PRMODECONT, 1);
    w.reg(FRAME_1, frame_address / 2048 | uint64_t{SCREEN_WIDTH / 64} << 16 | uint64_t{PSM_16} << 24);
    w.reg(ZBUF_1, g.depth_address / 2048 | uint64_t{PSM_16} << 24);
    w.reg(XYOFFSET_1, uint64_t{(2048 - SCREEN_WIDTH / 2) << 4} | uint64_t{(2048 - SCREEN_HEIGHT / 2) << 4} << 32);
    w.reg(SCISSOR_1, uint64_t{SCREEN_WIDTH - 1} << 16 | uint64_t{SCREEN_HEIGHT - 1} << 48);
    w.reg(COLCLAMP, 1);
    w.reg(DTHE, 1);
    w.reg(DIMX, DITHER);
    w.reg(CLAMP_1, 0);
    w.reg(TEX1_1, 1 << 5 | 1 << 6); // bilinear
    w.reg(TEST_1, TEST_ALWAYS);
    w.reg(PRIM, 6);
    const uint8_t *const ground = bare ? BARE : bg ? bg : g.room->background;
    w.reg(RGBAQ, uint32_t{ground[0]} | uint32_t{ground[1]} << 8 | uint32_t{ground[2]} << 16 | 0x80000000);
    for (int x = 0; x < SCREEN_WIDTH; x += CLEAR_WIDTH) {
        w.reg(XYZ2, screen_at(x, 0));
        w.reg(XYZ2, screen_at(x + CLEAR_WIDTH, SCREEN_HEIGHT));
    }
    w.reg(TEST_1, TEST_WORLD);
    w.close();
}

// Where the clear panes of a part begin: its last batches. They are drawn after everything solid.
uint32_t panes_of(const ModelHeader *file, const ModelPart &p) {
    const auto *b = model_table<RoomBatch>(file, file->batch_offset);
    const auto *t = model_table<RoomTexture>(file, file->texture_offset);
    uint32_t at = p.first + p.count;
    while (at > p.first && t[b[at - 1].texture].kind == BLEND) --at;
    return at;
}

// What is before the eyes is in the camera's own space: x ahead, y left, z up.
constexpr float ORIGIN[3] = {};
View forward(const View &v) { return {{0, -1, 0}, {0, 0, 1}, {1, 0, 0}, v.scale_x, v.scale_y}; }

struct Drawing {
    Writer &w;
    const Stage &g;
    FrameStats &stats;
    Cutter &cut;
    const View &view;
    const float *eye;
    const Plane *screen, *limits;
    uint32_t texture = ~0u;
    bool picked = false;
    bool haze = false;
    const Bone *before = nullptr; // where an actor stands that is held before the eyes; then the view is that of the camera's own space
    uint32_t haze_splits = 0;
    static constexpr uint32_t LAND_FIRST = 1u << 16; // its textures have numbers of their own

    // Whether the end of one more packet can be written anew, with the program for the haze.
    bool splits() { return g.with_land ? cut.pay(HAZE_BATCH_EXTRA) : haze_splits++ < MAX_HAZE_SPLITS; }
    void use(uint32_t index) {
        if (index == texture) return;
        cut.flush();
        texture = index;
        use_texture(w, g.tex0[index]);
    }

    void room_batches(uint32_t from, uint32_t to, const Seen *seen, int sky_mode = 0) {
        // sky_mode: 0 all, 1 skip sky textures (land pass), 2 sky textures only (sky pass).
        const auto *b = room_table<RoomBatch>(g.room, g.room->batch_offset);
        const Look room_look = view_look(view, eye, nullptr);
        cut.within(limits);
        uint32_t on = 0; // the layer whose constants are there; what is blended has its own, and the land another way
        for (uint32_t i = from; i < to; ++i) {
            if ((seen && !seen_batch(*seen, i)) || !view_shows(b[i], screen)) continue;
            const bool is_sky = g.sky.has(b[i].texture);
            if (sky_mode == 1 ? is_sky : sky_mode == 2 ? !is_sky : false) continue;
            if (g.with_land && !cut.pay(REF_WORDS + (b[i].texture != texture ? registers_words(1) : 0))) { ++stats.clip_lost; continue; }
            use(b[i].texture);
            const bool blend = i >= g.room->opaque_batches;
            if (const uint32_t own = blend || g.outdoors ? 0 : room_layer(b[i]); own != on) {
                cut.flush();
                layer(w, on = own, haze);
            }
            const bool hazed = haze && !is_sky && batch_needs_haze(room_look, b[i]) && splits();
            cut.set_haze(room_look, haze && !is_sky);
            if (hazed) { emit_batch(w, g.room, b[i], blend, packed_haze_program(blend)); }
            else w.ref(batch_packet(g.room, b[i]));
            if (view_leaves(b[i], limits)) cut.add(g.room, b[i]);
            ++stats.batches;
            stats.triangles += b[i].count / 3;
        }
        cut.flush();
        if (on) layer(w, 0, haze);
    }

    // The new land. What is to be seen of it: the block of each turned thing, jumped over by the chain, and a mark for each batch.
    // `own`, `from` and the planes are in the land's space.
    void land_look(const Plane *own_screen, const Plane *own_limits, const Look &own, const float *from) {
        LandTable &t = *g.land;
        memset(t.seen, 0, t.batch_count);
        uint32_t *const jump = w.at();
        w.word(2u << 28), w.word(0), w.word(0), w.word(0); // NEXT
        for (uint32_t i = 0; i < t.thing_count; ++i) {
            LandThing &x = t.things[i];
            if (x.gone || t.hide >> uint32_t(x.kind) & 1 || (x.goes && !t.fade[t.batches[x.first].fade])) continue;
            if (view_misses_ball(own_screen, x.middle, x.reach)) continue;
            const bool holds = view_holds_ball(own_limits, x.middle, x.reach), whole = x.count < 3 || view_holds_ball(own_screen, x.middle, x.reach);
            uint32_t seen = 0;
            if (whole && (holds || x.kind == LandKind::CARD)) {
                for (uint32_t k = x.first; k < x.first + x.count; ++k) t.seen[t.turn[k]] = 1;
                seen = x.count;
            } else {
                Plane near[CLIP_PLANES], safe[CLIP_PLANES];
                const Plane *s = own_screen, *l = own_limits;
                if (x.kind != LandKind::GROUND) {
                    view_local(own_screen, x.frame, near, CLIP_PLANES), s = near;
                    if (!holds) view_local(own_limits, x.frame, safe, CLIP_PLANES), l = safe;
                }
                for (uint32_t k = x.first; k < x.first + x.count; ++k) {
                    const RoomBatch &b = *reinterpret_cast<const RoomBatch *>(t.memory + t.batches[k].at);
                    if (!whole && !view_shows(b, s)) continue;
                    t.seen[t.turn[k]] = !holds && view_leaves(b, l) ? 3 : 1;
                    ++seen;
                }
            }
            if (!seen) continue;
            x.haze = haze && (t.fading || look_w(own, x.middle) + x.reach > HAZE_NEAR); // while something fades the GS is told once for all of it
            if (x.kind == LandKind::GROUND) continue;
            x.block = nullptr;
            const uint32_t blocks = 1 + x.layers;
            if (!cut.pay(LAND_BLOCK_QWORDS * 4 * blocks)) { ++stats.clip_lost; continue; }
            x.block = w.at();
            float matrix[4][4];
            view_matrix(view_look(view, from, &x.frame), matrix);
            if (x.goes) set_behind(matrix, BEHIND);
            for (uint32_t k = 0; k < blocks; ++k) { // behind the first block is one for each layer of what lies on its surface
                if (k) set_before(matrix);
                w.word(vif(V4_32, 5, FROM_TOP | LAND_MATRIX_QWORD));
                for (auto &column : matrix) for (float f : column) w.real(f);
                for (float f : x.towards) w.real(f);
                w.word(0);
                w.word(VIF_MSCAL | (x.haze ? LAND_HAZE_PROGRAM : LAND_PROGRAM));
                w.align();
            }
        }
        jump[1] = static_cast<uint32_t>(reinterpret_cast<uintptr_t>(w.at()));
    }
    // The place on the way to the eye that looks the same and is as many steps nearer as set_before() says.
    static void nearer(const Look &own, float *p, uint32_t layer) {
        const float more = look_w(own, p) * BEFORE * float(layer) / (2 * VIEW_NEAR), part = more / (1 + more);
        const float to[3] = {dot(own.view.right, p) + own.offset[0], dot(own.view.up, p) + own.offset[1], dot(own.view.ahead, p) + own.offset[2]};
        for (int a = 0; a < 3; ++a) p[a] -= part * (to[0] * own.view.right[a] + to[1] * own.view.up[a] + to[2] * own.view.ahead[a]);
    }
    // Its triangles that VU1 leaves out, with the light that it would have given them.
    void land_cut(const LandThing &x, const RoomBatch &b, const Look &look, uint32_t layer) {
        const LandTable &t = *g.land;
        const PacketReader corners(t.memory, b);
        const uint32_t *const end = packet_of(t.memory, b) + packet_tag(b.count);
        float hue[3];
        memcpy(hue, end + 4, 8);
        hue[2] = 3 - hue[0] - hue[1];
        for (uint32_t i = 0; i < b.count; i += 3) {
            RoomVertex v[3];
            for (uint32_t k = 0; k < 3; ++k) {
                RoomVertex own;
                corners.place(i + k, own);
                for (int a = 0; a < 3; ++a) v[k].position[a] = x.frame.at[a] + own.position[0] * x.frame.axis[0][a] + own.position[1] * x.frame.axis[1][a] + own.position[2] * x.frame.axis[2][a];
            }
            if (view_side(cut.sorter, v) != Side::UNSURE) continue;
            for (uint32_t k = 0; k < 3; ++k) {
                if (layer) nearer(look, v[k].position, layer);
                corners.rest(i + k, v[k]);
                int8_t n[4];
                memcpy(n, v[k].color, 4);
                const float s = fmaxf(0.0f, float(n[0]) * x.towards[0] + float(n[1]) * x.towards[1] + float(n[2]) * x.towards[2]);
                for (int a = 0; a < 3; ++a) v[k].color[a] = uint8_t(fminf(255.0f, (t.light.ambient[a] + t.light.sun[a] * s) * hue[a] * float(n[3])));
                v[k].color[3] = 128;
            }
            cut.triangle(v);
        }
    }
    // Which of it: what is whole, but not the ground that goes; that ground, which needs constants of its own; or what is mixed now, of one kind.
    static constexpr uint32_t LAND_WHOLE = 0, LAND_GOING = 1, LAND_MIXED = 2; // + 2 * LandBatch::fade, + 1 for ground
    void land(uint32_t from, uint32_t to, const Look &own, uint32_t which = LAND_WHOLE) {
        const LandTable &t = *g.land;
        const bool mixed = which >= LAND_MIXED;
        for (uint32_t i = from; i < to; ++i) {
            if (!t.seen[i]) continue;
            const LandBatch &d = t.batches[t.order[i]];
            const LandThing &x = t.things[d.thing];
            if (x.kind != LandKind::GROUND && !x.block) continue;
            if (d.fade && !mixed && t.fade[d.fade] != FADE_WHOLE) continue;
            if (which != (mixed ? LAND_MIXED + 2 * d.fade + (x.kind == LandKind::GROUND) : uint32_t(x.goes && x.kind == LandKind::GROUND))) continue;
            const bool other = texture != LAND_FIRST + d.texture;
            if (other) cut.flush();
            if (!cut.pay(LAND_BATCH_WORDS + (other ? registers_words(1) : 0))) { ++stats.clip_lost; continue; }
            if (other) {
                texture = LAND_FIRST + d.texture;
                use_texture(w, g.land_tex0[d.texture]);
            }
            cut.set_haze(own, x.haze);
            const uint8_t *const file = x.kind == LandKind::CARD ? t.cards + d.at : t.memory;
            const RoomBatch &b = *reinterpret_cast<const RoomBatch *>(x.kind == LandKind::CARD ? file : file + d.at);
            if (x.kind == LandKind::GROUND) {
                emit_batch(w, file, b, cut.blend, x.haze && (mixed || batch_needs_haze(own, b)) ? packed_haze_program(cut.blend) : 0);
                if (t.seen[i] & 2 && !mixed) cut.add(file, b);
            } else {
                const uint32_t layer = land_layer(b);
                w.ref(batch_packet(file, b));
                w.ref({x.block + layer * LAND_BLOCK_QWORDS * 4, LAND_BLOCK_QWORDS});
                if (t.seen[i] & 2 && !mixed) land_cut(x, b, own, layer);
            }
            ++stats.batches;
            stats.triangles += b.count / 3;
        }
        cut.flush();
    }
    // What fades now, over all that is whole: first what comes, then what goes. What would have to be cut is left out for as long. `to`: solid batches.
    void land_fades(uint32_t to, const Look &own, const float *tint) {
        const LandTable &t = *g.land;
        const auto part = [&t](uint32_t f) { return t.fade[f] > 0 && t.fade[f] < FADE_WHOLE; };
        bool any = false;
        for (uint32_t f = 1; f < FADES; ++f) any |= part(f);
        if (!any) return;
        constants(w, own, NORMAL_DEPTH, tint, haze);
        w.open();
        w.registers(5);
        w.reg(TEST_1, TEST_WORLD);
        w.reg(ZBUF_1, g.depth_address / 2048 | uint64_t{PSM_16} << 24);
        w.reg(PRMODECONT, 0); // what the packets say of mixing does not count, but this
        w.reg(PRMODE, 1 << 3 | 1 << 4 | uint64_t{haze} << 5 | 1 << 6);
        w.reg(ALPHA_1, alpha_fixed(0));
        w.close();
        for (uint32_t f = 1; f < FADES; ++f) {
            if (!part(f)) continue;
            w.open();
            w.registers(1);
            w.reg(ALPHA_1, alpha_fixed(t.fade[f]));
            w.close();
            land(0, to, own, LAND_MIXED + 2 * f);
            if (f > FADE_TURNS) constants(w, own, BEHIND_DEPTH, tint, haze);
            land(0, to, own, LAND_MIXED + 2 * f + 1);
        }
        w.open();
        w.registers(2);
        w.reg(PRMODECONT, 1);
        w.reg(ALPHA_1, ALPHA_OVER);
        w.close();
    }

    // Untextured Gouraud horizon gradient ring at DAY_BAND_FAR (0 VRAM, skipped at 15:30/off/indoors).
    void horizon_band(const uint8_t band[4]) {
        constexpr float PI2 = 6.2831853f, LOW = -6.0f * 0.0174532925f, HIGH = 18.0f * 0.0174532925f;
        const float z0 = sinf(LOW) * DAY_BAND_FAR, r0 = cosf(LOW) * DAY_BAND_FAR;
        const float z1 = sinf(HIGH) * DAY_BAND_FAR, r1 = cosf(HIGH) * DAY_BAND_FAR;
        SCRATCH RoomVertex pending[BATCH_VERTICES];
        uint32_t count = 0, batches = 0;
        const auto flush = [&] {
            if (count == 0) return;
            w.open();
            band_vertices(w, pending, count);
            w.close();
            ++stats.batches;
            count = 0;
            ++batches;
        };
        const auto emit = [&](const RoomVertex tri[3]) {
            RoomVertex out[CLIP_VERTICES];
            const int n = clip_triangle(tri, limits, CLIP_PLANES, out);
            if (n == 0) return;
            const RoomVertex *src = n == CLIP_UNTOUCHED ? tri : out;
            const uint32_t m = n == CLIP_UNTOUCHED ? 3u : static_cast<uint32_t>(n);
            if (count + m > BATCH_VERTICES) flush();
            if (batches >= DAY_BAND_MAX_BATCHES) return;
            memcpy(pending + count, src, m * sizeof(RoomVertex));
            count += m;
            stats.triangles += m / 3;
        };
        const auto make = [&](float c, float s, bool top) {
            RoomVertex v{};
            v.position[0] = eye[0] + c * (top ? r1 : r0);
            v.position[1] = eye[1] + s * (top ? r1 : r0);
            v.position[2] = eye[2] + (top ? z1 : z0);
            v.color[0] = band[0];
            v.color[1] = band[1];
            v.color[2] = band[2];
            v.color[3] = top ? uint8_t(0) : band[3];
            return v;
        };
        for (uint32_t i = 0; i < DAY_HORIZON_SIDES; ++i) {
            const float a0 = PI2 * float(i) / float(DAY_HORIZON_SIDES);
            const float a1 = PI2 * float(i + 1) / float(DAY_HORIZON_SIDES);
            const RoomVertex b0 = make(cosf(a0), sinf(a0), false), b1 = make(cosf(a1), sinf(a1), false);
            const RoomVertex t0 = make(cosf(a0), sinf(a0), true), t1 = make(cosf(a1), sinf(a1), true);
            const RoomVertex tri0[3] = {b0, b1, t1}, tri1[3] = {b0, t1, t0};
            emit(tri0);
            emit(tri1);
        }
        flush();
    }

    // Everything is drawn in the room's own coordinates: far from the world's origin its numbers are too coarse.
    void part(const ModelSet &set, const Placed &placed, bool held, bool panes = false) {
        Placed p = placed;
        for (int k = 0; k < 3 && !held; ++k) p.frame.at[k] -= g.origin[k];
        if (!set.file || p.part >= set.file->parts) return;
        const ModelPart &m = model_table<ModelPart>(set.file, set.file->part_offset)[p.part];
        const uint32_t middle = panes_of(set.file, m), from = panes ? middle : m.first, to = panes ? m.first + m.count : middle;
        if (from == to) return;
        if (!held && view_misses(screen, p.frame, m.reach)) return;
        const View own = held ? forward(view) : view;
        const Look part_look = view_look(own, held ? ORIGIN : eye, &p.frame);
        const bool hz = haze && !held;
        constants(w, part_look, held ? HELD_DEPTH : NORMAL_DEPTH, p.tint, hz);
        const auto *b = model_table<RoomBatch>(set.file, set.file->batch_offset);
        const auto *tex = model_table<RoomTexture>(set.file, set.file->texture_offset);
        if (!panes && set.runs && set.runs[p.part].chain && !hz && (held || view_holds(limits, p.frame, m.reach))) {
            use(set.texture + b[m.first].texture);
            w.call(set.runs[p.part].chain);
            texture = set.texture + set.runs[p.part].last;
            stats.batches += to - from;
            stats.triangles += set.runs[p.part].triangles;
            return;
        }
        Plane local[CLIP_PLANES];
        if (!held) view_local(limits, p.frame, local, CLIP_PLANES);
        cut.within(local);
        for (uint32_t i = from; i < to; ++i) {
            use(set.texture + b[i].texture);
            const bool blend = tex[b[i].texture].kind == BLEND;
            const bool hazed = hz && batch_needs_haze(part_look, b[i]) && splits();
            cut.set_haze(part_look, hz);
            if (hazed) { emit_batch(w, set.file, b[i], blend, packed_haze_program(blend)); }
            else w.ref(batch_packet(set.file, b[i]));
            if (!held && view_leaves(b[i], local)) cut.add(set.file, b[i]);
            ++stats.batches;
            stats.triangles += b[i].count / 3;
        }
        cut.flush();
    }

    static bool actor_batch_drawn(uint32_t zero, uint8_t gone_mask) {
        if (zero & ACTOR_BATCH_PIECE_CAP) return false;
        if ((zero & ACTOR_BATCH_HAIR) && (gone_mask & ACTOR_GONE_HAIR)) return false;
        const uint32_t part = zero & ACTOR_BATCH_PART_MASK;
        const uint8_t bit = part ? uint8_t(1u << (part - 1u)) : uint8_t(0);
        if (zero & ACTOR_BATCH_TORSO_CAP) return (gone_mask & bit) != 0;
        return !(bit && (gone_mask & bit));
    }

    void clip_actor_batch(const ActorBatch &b, const uint8_t *code, const uint16_t *index, const ActorCorner *corner, uint32_t *moving) {
        for (uint32_t k = b.first; k < b.first + b.count; k += 3) {
            const uint8_t x = code[index[k]], y = code[index[k + 1]], z = code[index[k + 2]];
            if ((x | y | z) == 0 || (x & y & z & CODE_BEHIND)) continue; // VU1 draws it, or nobody has to
            RoomVertex v[3];
            for (uint32_t n = 0; n < 3; ++n) {
                memcpy(v[n].position, g.points[index[k + n]], 12);
                memcpy(v[n].uv, corner[k + n].uv, 12);
                // The pieces are drawn as a room's are, so they bring the light in their colours.
                for (int j = 0; j < 3; ++j) v[n].color[j] = uint8_t(float(v[n].color[j]) * g.points[index[k + n]][3]);
            }
            if (!cut.triangle(v)) continue;
            // VU1 may think it just inside its limits. A corner behind the eye makes it leave this one out, so
            // that it is not drawn twice.
            auto *at = moving + 4 + (k - b.first) * 4;
            for (int j = 0; j < 3; ++j) {
                const float behind = eye[j] - view.ahead[j] * 100.0f;
                memcpy(at + j, &behind, 4);
            }
        }
    }

    // Its points are in the room's own space, so everything here is as for the room but for the light.
    void actor(const Actor &who) {
        Actor a = who;
        if (a.gone_mask & 1u) return; // torso explosion hides the whole body (law 21.32)
        for (int k = 0; k < 3; ++k) a.feet[k] = before ? 0.0f : a.feet[k] - g.origin[k];
        const Cast &c = g.cast[a.who];
        const ActorHeader *file = c.body->file;
        if (file->batches == 0) return;
        const Frame stands{{{1, 0, 0}, {0, 1, 0}, {0, 0, 1}}, {a.feet[0], a.feet[1], a.feet[2]}};
        if (!before && view_misses(screen, stands, c.body->extent)) return;
        Bone bones[ACTOR_BONES];
        actor_bones(file, a.pose, before ? *before : actor_place(a.feet, a.yaw), bones);
        actor_points(file, bones, g.points);
        actor_face(file, bones, a.open, a.shut, g.points);
        actor_light(file, bones, a.lit, g.points);
        if (a.parts) actor_pick(file, a.parts, a.part, g.points);
        const auto *b = actor_table<ActorBatch>(file, file->batch_offset);
        const auto *index = actor_table<uint16_t>(file, file->index_offset);
        const Look actor_look = view_look(view, eye, nullptr);
        uint32_t *moving = c.moving;
        uint32_t drawn_batches = 0, drawn_corners = 0;
        for (uint32_t i = 0; i < file->batches; ++i) {
            if (actor_batch_drawn(b[i].zero, a.gone_mask)) {
                actor_moving(file, b[i], g.points, moving);
                if (haze && actor_batch_needs_haze(actor_look, index, g.points, b[i].first, b[i].count))
                    moving[4 + 4 * b[i].count] = VIF_MSCAL | PEOPLE_HAZE_PROGRAM;
                ++drawn_batches;
                drawn_corners += b[i].count;
            }
            moving += actor_moving_qwords(b[i].count) * 4;
        }
        if (drawn_batches == 0) return;
        ++stats.actors;
        stats.batches += drawn_batches;
        stats.triangles += drawn_corners / 3;
        constants(w, actor_look, before ? HELD_DEPTH : NORMAL_DEPTH, a.lit.tint, haze);
        const bool has_pick_tint = !picked && a.parts != nullptr && (a.pick_rgb[0] | a.pick_rgb[1] | a.pick_rgb[2]) != 0;
        if (has_pick_tint) picked = true;
        if (!before && a.gone_mask == 0 && !has_pick_tint && c.chain && view_holds(limits, stands, c.body->extent)) {
            w.call(c.chain);
            texture = ~0u;
            return;
        }
        // Near the eye or far to its side. A corner is one of a few points, so those are judged first.
        uint8_t code[ACTOR_POINTS];
        cut.within(limits);
        cut.set_haze(actor_look, haze);
        for (uint32_t i = 0; i < file->points; ++i) code[i] = view_code(cut.sorter, g.points[i]);
        const auto *corner = actor_table<ActorCorner>(file, file->corner_offset);
        const uint32_t *still = c.body->still;
        moving = c.moving;
        if (!has_pick_tint) {
            bool any_unlit = false;
            for (uint32_t i = 0; i < file->batches; ++i) {
                const uint32_t s = actor_still_qwords(b[i].count), m = actor_moving_qwords(b[i].count);
                if (actor_batch_drawn(b[i].zero, a.gone_mask)) {
                    if (b[i].zero & ACTOR_BATCH_UNLIT) any_unlit = true;
                    else {
                        use(c.body->texture + b[i].texture);
                        w.ref({still, s});
                        w.ref({moving, m});
                        clip_actor_batch(b[i], code, index, corner, moving);
                    }
                }
                still += s * 4;
                moving += m * 4;
            }
            cut.flush();
            if (any_unlit) {
                static constexpr float WHITE_TINT[3] = {1.0f, 1.0f, 1.0f};
                constants(w, actor_look, before ? HELD_DEPTH : NORMAL_DEPTH, WHITE_TINT, haze);
                still = c.body->still;
                moving = c.moving;
                for (uint32_t i = 0; i < file->batches; ++i) {
                    const uint32_t s = actor_still_qwords(b[i].count), m = actor_moving_qwords(b[i].count);
                    if (actor_batch_drawn(b[i].zero, a.gone_mask) && (b[i].zero & ACTOR_BATCH_UNLIT)) {
                        use(c.body->texture + b[i].texture);
                        w.ref({still, s});
                        w.ref({moving, m});
                        clip_actor_batch(b[i], code, index, corner, moving);
                    }
                    still += s * 4;
                    moving += m * 4;
                }
                cut.flush();
            }
            return;
        }
        bool any_picked = false;
        uint16_t chosen_of[64];
        for (uint32_t i = 0; i < file->batches; ++i) {
            const uint32_t s = actor_still_qwords(b[i].count), m = actor_moving_qwords(b[i].count);
            if (actor_batch_drawn(b[i].zero, a.gone_mask)) {
                uint32_t chosen_corners = 0;
                for (uint32_t k = b[i].first; k < b[i].first + b[i].count; ++k)
                    chosen_corners += g.points[index[k]][3] > 0.75f;
                if (i < 64) chosen_of[i] = static_cast<uint16_t>(chosen_corners);
                if (chosen_corners > 0) any_picked = true;
                if (chosen_corners < b[i].count) {
                    use(c.body->texture + b[i].texture);
                    w.ref({still, s});
                    w.ref({moving, m});
                    clip_actor_batch(b[i], code, index, corner, moving);
                }
            } else if (i < 64) {
                chosen_of[i] = 0;
            }
            still += s * 4;
            moving += m * 4;
        }
        cut.flush();
        if (!any_picked) return;
        const float pick_tint[3] = {
            fminf(float(a.pick_rgb[0]) * (1.0f / 128.0f), MOST_TINT),
            fminf(float(a.pick_rgb[1]) * (1.0f / 128.0f), MOST_TINT),
            fminf(float(a.pick_rgb[2]) * (1.0f / 128.0f), MOST_TINT),
        };
        constants(w, actor_look, NORMAL_DEPTH, pick_tint, haze);
        still = c.body->still;
        moving = c.moving;
        for (uint32_t i = 0; i < file->batches; ++i) {
            const uint32_t s = actor_still_qwords(b[i].count), m = actor_moving_qwords(b[i].count);
            if (actor_batch_drawn(b[i].zero, a.gone_mask)) {
                uint32_t chosen_corners = 0;
                if (i < 64) chosen_corners = chosen_of[i];
                else {
                    for (uint32_t k = b[i].first; k < b[i].first + b[i].count; ++k)
                        chosen_corners += g.points[index[k]][3] > 0.75f;
                }
                if (chosen_corners == b[i].count) {
                    use(c.body->texture + b[i].texture);
                    w.ref({still, s});
                    w.ref({moving, m});
                    clip_actor_batch(b[i], code, index, corner, moving);
                } else if (chosen_corners > 0) {
                    use(c.body->texture + b[i].texture);
                    for (uint32_t k = b[i].first; k < b[i].first + b[i].count; k += 3) {
                        if (!(g.points[index[k]][3] > 0.75f || g.points[index[k + 1]][3] > 0.75f || g.points[index[k + 2]][3] > 0.75f)) continue;
                        const uint8_t x = code[index[k]], y = code[index[k + 1]], z = code[index[k + 2]];
                        if (x & y & z & CODE_BEHIND) continue;
                        RoomVertex v[3];
                        for (uint32_t n = 0; n < 3; ++n) {
                            memcpy(v[n].position, g.points[index[k + n]], 12);
                            memcpy(v[n].uv, corner[k + n].uv, 12);
                            for (int j = 0; j < 3; ++j) v[n].color[j] = uint8_t(float(v[n].color[j]) * g.points[index[k + n]][3]);
                        }
                        if ((x | y | z) == 0) cut.emit_unclipped(v);
                        else cut.emit(v);
                    }
                }
            }
            still += s * 4;
            moving += m * 4;
        }
        cut.flush();
    }

    // Separate DMA path for one detached severed part (bypasses drawn |= 1<<who, bounded by SEVER_*_MAX, law 21.34).
    void sever(const ActorSever &in) {
        if (in.who >= g.cast_count || in.part < 1u || in.part > ACTOR_BATCH_MAX_PART || !g.sever_moving) return;
        const Cast &c = g.cast[in.who];
        const ActorHeader *file = c.body->file;
        if (file->batches == 0) return;
        ActorSever sv = in;
        for (int k = 0; k < 3; ++k) sv.feet[k] -= g.origin[k];
        const Frame stands{{{1, 0, 0}, {0, 1, 0}, {0, 0, 1}}, {sv.feet[0], sv.feet[1], sv.feet[2]}};
        if (view_misses(screen, stands, c.body->extent)) return;
        Bone bones[ACTOR_BONES];
        actor_bones(file, sv.pose, actor_place(sv.feet, sv.yaw), bones);
        actor_points(file, bones, g.points);
        actor_light(file, bones, sv.lit, g.points);

        const auto *b = actor_table<ActorBatch>(file, file->batch_offset);
        const auto *index = actor_table<uint16_t>(file, file->index_offset);
        const Look sev_look = view_look(view, eye, nullptr);
        uint32_t sel_idx[SEVER_BATCHES_MAX];
        const uint32_t *sel_still[SEVER_BATCHES_MAX];
        uint32_t *sel_mov[SEVER_BATCHES_MAX];
        uint32_t used_b = 0, used_c = 0;
        uint32_t *dst = g.sever_moving;
        // Pass 0: primary part batches; Pass 1: matching piece caps (never overflow SEVER_*_MAX).
        for (int pass = 0; pass < 2; ++pass) {
            const uint32_t *still = c.body->still;
            for (uint32_t i = 0; i < file->batches; ++i) {
                const uint32_t s = actor_still_qwords(b[i].count);
                const uint32_t part = b[i].zero & ACTOR_BATCH_PART_MASK;
                const bool is_tcap = (b[i].zero & ACTOR_BATCH_TORSO_CAP) != 0;
                const bool is_pcap = (b[i].zero & ACTOR_BATCH_PIECE_CAP) != 0;
                const bool match = part == sv.part && (pass == 0 ? (!is_tcap && !is_pcap) : is_pcap);
                if (match && used_b < SEVER_BATCHES_MAX && used_c + b[i].count <= SEVER_CORNERS_MAX) {
                    actor_moving(file, b[i], g.points, dst);
                    if (haze && actor_batch_needs_haze(sev_look, index, g.points, b[i].first, b[i].count))
                        dst[4 + 4 * b[i].count] = VIF_MSCAL | PEOPLE_HAZE_PROGRAM;
                    sel_idx[used_b] = i;
                    sel_still[used_b] = still;
                    sel_mov[used_b] = dst;
                    dst += actor_moving_qwords(b[i].count) * 4;
                    used_c += b[i].count;
                    ++used_b;
                }
                still += s * 4;
            }
        }
        if (used_b == 0) return;
        stats.batches += used_b;
        stats.triangles += used_c / 3;
        constants(w, sev_look, NORMAL_DEPTH, sv.lit.tint, haze);
        uint8_t code[ACTOR_POINTS];
        cut.within(limits);
        cut.set_haze(sev_look, haze);
        for (uint32_t i = 0; i < file->points; ++i) code[i] = view_code(cut.sorter, g.points[i]);
        const auto *corner = actor_table<ActorCorner>(file, file->corner_offset);
        bool any_unlit = false;
        for (uint32_t k = 0; k < used_b; ++k) {
            const ActorBatch &bi = b[sel_idx[k]];
            if (bi.zero & ACTOR_BATCH_UNLIT) {
                any_unlit = true;
                continue;
            }
            const uint32_t s = actor_still_qwords(bi.count), m = actor_moving_qwords(bi.count);
            use(c.body->texture + bi.texture);
            w.ref({sel_still[k], s});
            w.ref({sel_mov[k], m});
            clip_actor_batch(bi, code, index, corner, sel_mov[k]);
        }
        cut.flush();
        if (any_unlit) {
            static constexpr float WHITE_TINT[3] = {1.0f, 1.0f, 1.0f};
            constants(w, sev_look, NORMAL_DEPTH, WHITE_TINT, haze);
            for (uint32_t k = 0; k < used_b; ++k) {
                const ActorBatch &bi = b[sel_idx[k]];
                if (!(bi.zero & ACTOR_BATCH_UNLIT)) continue;
                const uint32_t s = actor_still_qwords(bi.count), m = actor_moving_qwords(bi.count);
                use(c.body->texture + bi.texture);
                w.ref({sel_still[k], s});
                w.ref({sel_mov[k], m});
                clip_actor_batch(bi, code, index, corner, sel_mov[k]);
            }
            cut.flush();
        }
    }

    void shadows(const Scene &scene) {
        if (scene.shadow_count == 0 || !g.pictures || SHEET_SHADOW >= g.picture_count || !g.pictures[SHEET_SHADOW]) return;
        SCRATCH RoomVertex pending[BATCH_VERTICES];
        static_assert(MAX_ACTORS * 6 <= BATCH_VERTICES);
        uint32_t count = 0;
        bool used = false;
        const Look shadow_look = view_look(view, eye, nullptr);
        cut.within(limits);
        cut.set_haze(shadow_look, haze);
        const auto use_shadow = [&] {
            if (used) return;
            used = true;
            if (texture != ~1u) {
                cut.flush();
                texture = ~1u;
                use_texture(w, g.pictures[SHEET_SHADOW]);
            }
        };
        const uint32_t n_shadows = scene.shadow_count < MAX_ACTORS ? scene.shadow_count : MAX_ACTORS;
        for (uint32_t i = 0; i < n_shadows; ++i) {
            const Shadow &sh = scene.shadows[i];
            if (sh.alpha == 0 || !(sh.radius > 0.0f)) continue;
            const float nlen = sqrtf(dot(sh.normal, sh.normal));
            if (!(nlen > 1e-4f)) continue;
            const float n[3] = {sh.normal[0] / nlen, sh.normal[1] / nlen, sh.normal[2] / nlen};
            const float mid[3] = {sh.at[0] - g.origin[0] + n[0] * 0.5f, sh.at[1] - g.origin[1] + n[1] * 0.5f, sh.at[2] - g.origin[2] + n[2] * 0.5f};
            const float rel[3] = {mid[0] - eye[0], mid[1] - eye[1], mid[2] - eye[2]};
            if (dot(view.ahead, rel) < -sh.radius * 1.5f) continue;
            bool out = false;
            for (int k = 1; k < 5; ++k) out |= dot(screen[k].n, mid) + screen[k].d < -2.0f * sh.radius;
            if (out) continue;
            const bool flat_ref = fabsf(n[2]) < 0.9f;
            const float ref[3] = {flat_ref ? 0.0f : 1.0f, 0.0f, flat_ref ? 1.0f : 0.0f};
            float u[3] = {ref[1] * n[2] - ref[2] * n[1], ref[2] * n[0] - ref[0] * n[2], ref[0] * n[1] - ref[1] * n[0]};
            const float ulen = sqrtf(dot(u, u));
            if (!(ulen > 1e-4f)) continue;
            for (float &x : u) x /= ulen;
            const float v[3] = {n[1] * u[2] - n[2] * u[1], n[2] * u[0] - n[0] * u[2], n[0] * u[1] - n[1] * u[0]};
            RoomVertex corners[4];
            for (int k = 0; k < 4; ++k) {
                const float sx = k & 1 ? 1.0f : -1.0f, sy = k & 2 ? 1.0f : -1.0f;
                for (int j = 0; j < 3; ++j) corners[k].position[j] = mid[j] + (u[j] * sx + v[j] * sy) * sh.radius;
                corners[k].uv[0] = sx * 0.47f + 0.5f;
                corners[k].uv[1] = sy * 0.47f + 0.5f;
                corners[k].color[0] = corners[k].color[1] = corners[k].color[2] = 0;
                corners[k].color[3] = sh.alpha;
            }
            static constexpr int ORDER[2][3] = {{0, 1, 2}, {2, 1, 3}};
            for (int t = 0; t < 2; ++t) {
                RoomVertex tri[3] = {corners[ORDER[t][0]], corners[ORDER[t][1]], corners[ORDER[t][2]]};
                const Side side = view_side(cut.sorter, tri);
                if (side == Side::BEHIND) continue;
                use_shadow();
                if (side == Side::SAFE) {
                    memcpy(pending + count, tri, 3 * sizeof(RoomVertex));
                    count += 3;
                    ++stats.triangles;
                } else if (cut.triangle(tri)) {
                    ++stats.triangles;
                }
            }
        }
        cut.flush();
        if (count > 0) {
            const uint32_t program = haze && vertices_need_haze(shadow_look, pending, count) ? HAZE_BLEND_PROGRAM : 0;
            w.open();
            vertices(w, pending, count, true, program);
            w.close();
            ++stats.batches;
        }
    }

    void sprites(const Scene &scene, bool add) {
        if (!g.models.file || scene.sprite_count == 0) return;
        SCRATCH RoomVertex pending[BATCH_VERTICES];
        uint32_t count = 0;
        const Look sprite_look = view_look(view, eye, nullptr);
        auto flush = [&] {
            if (count == 0) return;
            const uint32_t program = haze && vertices_need_haze(sprite_look, pending, count) ? HAZE_BLEND_PROGRAM : 0;
            w.open();
            vertices(w, pending, count, true, program);
            w.close();
            ++stats.batches;
            count = 0;
        };
        for (uint32_t i = 0; i < scene.sprite_count; ++i) {
            if (scene.sprites[i].add != add) continue;
            Sprite s = scene.sprites[i];
            for (int k = 0; k < 3; ++k) s.at[k] -= g.origin[k];
            const float at[3] = {s.at[0] - eye[0], s.at[1] - eye[1], s.at[2] - eye[2]};
            if (dot(view.ahead, at) < VIEW_NEAR * 1.5f) continue;
            bool out = false;
            for (int k = 1; k < 5; ++k) out |= dot(screen[k].n, s.at) + screen[k].d < -2.6f * s.size;
            if (out) continue;
            if (g.models.texture + s.texture != texture || count + 6 > BATCH_VERTICES) flush();
            use(g.models.texture + s.texture);
            const float c = cosf(s.turn) * s.size, n = sinf(s.turn) * s.size;
            RoomVertex corners[4];
            for (int k = 0; k < 4; ++k) {
                const float x = k & 1 ? 1.0f : -1.0f, y = k & 2 ? 1.0f : -1.0f, r = x * c - y * n, u = x * n + y * c;
                for (int j = 0; j < 3; ++j) corners[k].position[j] = s.at[j] + view.right[j] * r + view.up[j] * u;
                corners[k].uv[0] = x * 0.48f + 0.5f;
                corners[k].uv[1] = y * 0.48f + 0.5f;
                memcpy(corners[k].color, s.color, 4);
            }
            for (int k : {0, 1, 2, 2, 1, 3}) pending[count++] = corners[k];
            stats.triangles += 2;
        }
        flush();
    }
};

} // namespace

void packets_ready(RoomHeader *room, uint32_t from, uint32_t to) {
    const auto *b = room_table<RoomBatch>(room, room->batch_offset);
    for (uint32_t i = from; i < to && i < room->batches; ++i) packet_ready(room, b[i], i >= room->opaque_batches);
}

void packets_ready(ModelHeader *models) {
    const auto *b = model_table<RoomBatch>(models, models->batch_offset);
    const auto *t = model_table<RoomTexture>(models, models->texture_offset);
    for (uint32_t i = 0; i < models->batches; ++i) packet_ready(models, b[i], t[b[i].texture].kind == BLEND);
}

uint32_t runs_words(const ModelHeader *models) {
    const auto *p = model_table<ModelPart>(models, models->part_offset);
    uint32_t batches = 0; // counted a part at a time, because parts may share them
    for (uint32_t i = 0; i < models->parts; ++i) batches += p[i].count;
    return models->parts * RET_WORDS + batches * (REF_WORDS + registers_words(1));
}

void runs_build(uint32_t *at, Run *list, const ModelHeader *models, const uint64_t *tex0) {
    const auto *p = model_table<ModelPart>(models, models->part_offset);
    const auto *b = model_table<RoomBatch>(models, models->batch_offset);
    Writer w(at);
    for (uint32_t i = 0; i < models->parts; ++i) {
        const uint32_t first = p[i].first, end = panes_of(models, p[i]);
        list[i] = {nullptr, 0, 0};
        if (first == end) continue;
        list[i] = {w.at(), b[end - 1].texture, 0};
        for (uint32_t k = first; k < end; ++k) {
            if (k != first && b[k].texture != b[k - 1].texture) use_texture(w, tex0[b[k].texture]);
            w.ref(batch_packet(models, b[k]));
            list[i].triangles += b[k].count / 3;
        }
        w.ret();
    }
}

uint32_t chain_first_add(const RoomHeader *room) {
    const auto *t = room_table<RoomTexture>(room, room->texture_offset);
    const auto *b = room_table<RoomBatch>(room, room->batch_offset);
    uint32_t i = room->opaque_batches;
    while (i < room->batches && t[b[i].texture].kind != ADD) ++i;
    return i;
}

// The part that takes most: its constants, its batches, and a texture before the first and at each change.
static uint32_t part_words(const ModelHeader *file, bool haze_slack = false) {
    if (!file) return 0;
    const auto *p = model_table<ModelPart>(file, file->part_offset);
    const auto *b = model_table<RoomBatch>(file, file->batch_offset);
    uint32_t most = 0;
    for (uint32_t i = 0; i < file->parts; ++i) {
        uint32_t words = CONSTANTS_WORDS + (haze_slack ? HAZE_CONSTANT_EXTRA : 0);
        for (uint32_t k = p[i].first; k < p[i].first + p[i].count; ++k)
            words += REF_WORDS + (k == p[i].first || b[k].texture != b[k - 1].texture ? registers_words(1) : 0);
        if (words > most) most = words;
    }
    return most;
}

static bool has_panes(const ModelHeader *file) {
    const auto *t = file ? model_table<RoomTexture>(file, file->texture_offset) : nullptr;
    for (uint32_t i = 0; t && i < file->textures; ++i)
        if (t[i].kind == BLEND) return true;
    return false;
}

RoomLoad room_load(const RoomHeader *room) {
    const auto *b = room_table<RoomBatch>(room, room->batch_offset);
    const uint32_t first_add = chain_first_add(room);
    RoomLoad load{room->batches, 0};
    for (uint32_t i = 0; i < room->opaque_batches; ++i) load.layers += room_layer(b[i]) != 0; // each may need its own and the one after it
    for (uint32_t i = 0; i < room->batches; ++i)
        load.changes += i == 0 || i == room->opaque_batches || i == first_add || b[i].texture != b[i - 1].texture;
    return load;
}

uint32_t sever_chain_words() {
    return CONSTANTS_WORDS + SEVER_BATCHES_MAX * (2u * REF_WORDS + registers_words(1));
}

uint32_t chain_words(const Stage &g, const RoomLoad &most) {
    // The room, in three runs. Leaving out batches that are not seen never makes more changes. Of a piece of land behind the new one only the sky is
    // drawn, and the purse pays for it.
    const uint32_t haze_extra = g.outdoors ? HAZE_CONSTANT_EXTRA : 0;
    uint32_t words = g.with_land ? 0 : most.batches * REF_WORDS + most.changes * registers_words(1) + 2 * most.layers * LAYER_WORDS;
    const uint32_t own = part_words(g.models.file, g.outdoors), came = part_words(g.things.file, g.outdoors);
    words += MAX_PLACED * own + MAX_THINGS * came + 2 * (own > came ? own : came);
    if (g.head.file) words += 2u * part_words(g.head.file, g.outdoors);
    // Their panes are drawn apart, and what the room has of light afterwards. The change to a pane's texture is counted with its part.
    if (has_panes(g.things.file)) words += (MAX_THINGS + 1) * (CONSTANTS_WORDS + haze_extra);
    if (has_panes(g.head.file)) words += 3u * (CONSTANTS_WORDS + haze_extra);
    uint32_t most_actor_batches = 0;
    bool any_unlit = g.cast_unlit;
    for (uint32_t i = 0; i < g.cast_count; ++i) any_unlit |= actor_has_unlit(g.cast[i].body->file);
    const uint32_t unlit_extra = any_unlit ? (CONSTANTS_WORDS + haze_extra + registers_words(1)) : 0;
    for (uint32_t i = 0; i < g.cast_count; ++i) {
        words += CONSTANTS_WORDS + haze_extra + unlit_extra + cast_listed_words(g.cast[i].body->file);
        if (g.cast[i].body->file->batches > most_actor_batches) most_actor_batches = g.cast[i].body->file->batches;
    }
    if (g.cast_count > 0) words += sever_chain_words() + (any_unlit ? CONSTANTS_WORDS + haze_extra : 0) + CONSTANTS_WORDS + 2 * haze_extra + most_actor_batches * registers_words(1);
    words += g.with_land ? g.open : CUT_BATCHES * batch_words(BATCH_VERTICES);
    if (g.picture_count > SHEET_SHADOW && g.pictures && g.pictures[SHEET_SHADOW]) words += registers_words(1) + batch_words(MAX_ACTORS * 6);
    // Two triangles, a packet and a texture for each sprite is the worst; mostly they share them.
    words += MAX_SPRITES * (batch_words(6) + registers_words(1));
    // begin(), constants() for what is covered and what is blended, mode() four times, FINISH, plus day/night/haze slack outdoors only.
    const uint32_t day_words = g.outdoors ? (4 + 4) * CONSTANTS_WORDS + 4 * haze_extra + (DAY_MAX_SKY_TEX + 1) * registers_words(1) + 8 * registers_words(3) + DAY_BAND_MAX_BATCHES * batch_words(BATCH_VERTICES) : 0;
    const uint32_t haze_words = g.outdoors ? (g.with_land ? 0 : MAX_HAZE_SPLITS * HAZE_BATCH_EXTRA) + 5 * registers_words(1) : 0;
    // 2 constants below (held etc.) may also be hazed outdoors.
    if (g.with_land) words += REF_WORDS + (FADES + 3) * registers_words(5) + (FADES + 11) * (CONSTANTS_WORDS + haze_extra) + LAND_LIGHT_WORDS;
    return words + day_words + haze_words + registers_words(BEGIN_REGISTERS) + 2 * (CONSTANTS_WORDS + haze_extra) + 4 * registers_words(3) + quads_words() + registers_words(1) + END_WORDS;
}

uint32_t *chain_build(uint32_t *at, const Stage &g, const Scene &scene, uint32_t frame_address, FrameStats &stats) {
    static const float white[3] = {1, 1, 1};
    const RoomHeader *room = g.room;
    Camera camera = scene.camera;
    for (int k = 0; k < 3; ++k) camera.eye[k] -= g.origin[k];
    const View view = view_of(camera);
    Plane screen[CLIP_PLANES], limits[CLIP_PLANES];
    view_screen(view, camera.eye, screen);
    view_safe(view, camera.eye, limits);
    const Look whole = view_look(view, camera.eye, nullptr);

    const bool day = scene.day_active && g.outdoors;
    const bool haze = scene.haze_active;
    static const uint8_t black[3] = {0, 0, 0};
    Writer w(at);
    begin(w, g, frame_address, scene.bare, day ? scene.day_bg : nullptr);
    if (haze) fogcol(w, scene.haze_color);
    Cutter cut{w, stats, limits, {}, g.with_land ? g.open : CUT_BATCHES * batch_words(BATCH_VERTICES), {}};
    Drawing d{w, g, stats, cut, view, camera.eye, screen, limits};
    d.haze = haze;
    // The new land is counted from a place of its own. Its solid part comes first, so that little of the sky is drawn.
    LandTable *const land = g.land;
    Look land_own{};
    Plane land_limits[CLIP_PLANES];
    const float *const land_tint = day ? scene.day_land : white;
    if (land) {
        float from[3];
        for (int k = 0; k < 3; ++k) from[k] = scene.camera.eye[k] - land->origin[k];
        Plane land_screen[CLIP_PLANES];
        view_screen(view, from, land_screen);
        view_safe(view, from, land_limits);
        land_own = view_look(view, from, nullptr);
        d.land_look(land_screen, land_limits, land_own, from);
        constants(w, land_own, NORMAL_DEPTH, land_tint, haze);
        w.open();
        w.word(VIF_NOP), w.word(VIF_NOP), w.word(VIF_FLUSHE), w.word(vif(V4_32, 2, LAND_AMBIENT_QWORD));
        for (float f : land->light.ambient) w.real(f);
        for (float f : land->light.sun) w.real(f);
        w.close();
        cut.within(land_limits);
        d.land(0, land->first_cover, land_own);
        if (land->fading) {
            constants(w, land_own, BEHIND_DEPTH, land_tint, haze);
            d.land(0, land->first_cover, land_own, Drawing::LAND_GOING);
        }
    }
    const auto land_over = [&](uint32_t from, uint32_t to) { // what covers or adds light; leaves the room's constants behind
        if (!land || from == to) return;
        constants(w, land_own, LIFTED_DEPTH, land_tint, haze, true);
        cut.within(land_limits);
        d.land(from, to, land_own);
        constants(w, whole, LIFTED_DEPTH, land_tint, haze);
    };
    constants(w, whole, NORMAL_DEPTH, day ? scene.day_land : white, haze);
    if (day) {
        if (g.sky.count > 0) {
            d.room_batches(0, room->opaque_batches, scene.seen, 1);
            constants(w, whole, NORMAL_DEPTH, scene.day_sky, false);
            d.room_batches(0, room->opaque_batches, scene.seen, 2);
        } else {
            d.room_batches(0, room->opaque_batches, scene.seen);
        }
        if (scene.day_band[3] > 0) {
            constants(w, whole, NORMAL_DEPTH, white, false);
            mode(w, g, ALPHA_OVER, TEST_BLEND, true);
            d.horizon_band(scene.day_band);
            mode(w, g, ALPHA_OVER, TEST_WORLD, false);
        }
        constants(w, whole, NORMAL_DEPTH, scene.day_land, haze);
    } else {
        d.room_batches(0, room->opaque_batches, scene.seen);
    }
    for (uint32_t i = 0; i < scene.placed_count; ++i) d.part(g.models, scene.placed[i], false);
    for (uint32_t i = 0; i < scene.thing_count; ++i) d.part(g.things, scene.things[i], false);
    uint32_t drawn = 0; // a bit for each of the cast: a second one would need packets of its own
    for (uint32_t i = 0; i < scene.actor_count; ++i) {
        const uint32_t who = scene.actors[i].who;
        if (who >= g.cast_count || drawn >> who & 1) continue;
        drawn |= 1u << who;
        d.actor(scene.actors[i]);
    }
    if (scene.has_sever) d.sever(scene.sever);
    for (uint32_t i = 0; i < scene.head_count && i < 2; ++i) d.part(g.head, scene.head[i], false);
    if (land && land->fading) d.land_fades(land->first_cover, land_own, land_tint);

    if (day) {
        constants(w, whole, LIFTED_DEPTH, scene.day_land, haze);
        cut.blend = true;
        mode(w, g, ALPHA_OVER, TEST_BLEND, true);
        if (land) land_over(land->first_cover, land->first_add);
        d.room_batches(room->opaque_batches, g.first_add, scene.seen);
        if (has_panes(g.things.file) || has_panes(g.head.file)) {
            if (has_panes(g.things.file))
                for (uint32_t i = 0; i < scene.thing_count; ++i) d.part(g.things, scene.things[i], false, true);
            if (has_panes(g.head.file))
                for (uint32_t i = 0; i < scene.head_count && i < 2; ++i) d.part(g.head, scene.head[i], false, true);
            constants(w, whole, LIFTED_DEPTH, scene.day_land, haze);
        }
        mode(w, g, ALPHA_ADD, TEST_BLEND, true);
        if (haze) fogcol(w, black);
        if (land) land_over(land->first_add, land->batch_count);
        d.room_batches(g.first_add, room->batches, scene.seen);
        if (scene.shadow_count > 0 || scene.sprite_count > 0) {
            constants(w, whole, LIFTED_DEPTH, white, haze);
            mode(w, g, ALPHA_OVER, TEST_BLEND, true);
            if (haze) fogcol(w, scene.haze_color);
            d.shadows(scene);
            d.sprites(scene, false);
            mode(w, g, ALPHA_ADD, TEST_BLEND, true);
            if (haze) fogcol(w, black);
            d.sprites(scene, true);
        }
        if (haze) fogcol(w, scene.haze_color);
        cut.blend = false;
    } else {
        constants(w, whole, LIFTED_DEPTH, white, haze);
        cut.blend = true;
        mode(w, g, ALPHA_OVER, TEST_BLEND, true);
        if (land) land_over(land->first_cover, land->first_add);
        d.room_batches(room->opaque_batches, g.first_add, scene.seen);
        if (has_panes(g.things.file) || has_panes(g.head.file)) {
            if (has_panes(g.things.file))
                for (uint32_t i = 0; i < scene.thing_count; ++i) d.part(g.things, scene.things[i], false, true);
            if (has_panes(g.head.file))
                for (uint32_t i = 0; i < scene.head_count && i < 2; ++i) d.part(g.head, scene.head[i], false, true);
            constants(w, whole, LIFTED_DEPTH, white, haze);
        }
        d.shadows(scene);
        d.sprites(scene, false);
        mode(w, g, ALPHA_ADD, TEST_BLEND, true);
        if (haze) fogcol(w, black);
        if (land) land_over(land->first_add, land->batch_count);
        d.room_batches(g.first_add, room->batches, scene.seen);
        d.sprites(scene, true);
        if (haze) fogcol(w, scene.haze_color);
        cut.blend = false;
    }

    if (scene.has_held) {
        mode(w, g, ALPHA_OVER, TEST_WORLD, false);
        d.part(scene.held_came ? g.things : g.models, scene.held, true);
        if (scene.has_other) {
            Placed other = scene.other;
            memcpy(other.tint, scene.held.tint, sizeof other.tint);
            d.part(scene.held_came ? g.things : g.models, other, true);
        }
    }
    if (scene.has_hands && scene.hands.who < g.cast_count && !(drawn >> scene.hands.who & 1)) {
        if (!scene.has_held) mode(w, g, ALPHA_OVER, TEST_WORLD, false);
        const View own = forward(view);
        view_screen(own, ORIGIN, screen);
        view_safe(own, ORIGIN, limits);
        Drawing arms{w, g, stats, cut, own, ORIGIN, screen, limits, d.texture, false, false, &scene.hands_at};
        arms.haze = false;
        arms.actor(scene.hands);
    }
    mode(w, g, ALPHA_OVER, TEST_ALWAYS, true);
    quads_write(w, scene.quads, g.pictures, g.picture_count, stats);
    w.open();
    w.registers(1);
    w.reg(FINISH, 0);
    w.close();
    w.end();
    stats.words = static_cast<uint32_t>(w.at() - at);
    return w.at();
}

uint32_t program_words(uint32_t pairs) { return pairs * 2 + pairs / 128 + 64; }

void program_build(uint32_t *at, const uint32_t *code, uint32_t pairs) {
    Writer w(at);
    w.open();
    w.word(VIF_FLUSH);
    w.word(VIF_STCYCL);
    w.word(vif(0x03, 0, VU_BASE));
    w.word(vif(0x02, 0, VU_OFFSET));
    // MPG takes at most 256 instruction pairs (written as 0), and its data starts on 8 bytes.
    for (uint32_t first = 0; first < pairs; first += 256) {
        const uint32_t n = pairs - first < 256 ? pairs - first : 256;
        w.word(VIF_NOP);
        w.word(vif(0x4a, n & 0xff, first));
        for (uint32_t i = 0; i < n * 2; ++i) w.word(code[first * 2 + i]);
    }
    w.close();
    w.end();
}
