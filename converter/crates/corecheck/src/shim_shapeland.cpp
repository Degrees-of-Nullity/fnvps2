#include "chain.h"
#include "haze.h"
#include "land_light.h"
#include "packed.h"
#include "roam.h"
#include "turns.h"
#include "view.h"
#include "writer.h"

#include <stdlib.h>

#include <math.h>
#include <memory>
#include <mutex>
#include <unordered_map>
#include <vector>

static std::mutex scratch; // the engine's scratch memory is there once

// The new land without a drive and without a screen: what is wished for, what is read, and the table of a place.
uint32_t rests_every = 0;
struct LandTest {
    const uint8_t *file;
    const ShapesHeader *head;
    Pool pool;
    Roam roam;
    RoamTables tables;
    uint32_t slice; // things of a table that are made at each picture
    RoamRead read;
    uint32_t at, most;
    uint8_t *memory;
};
extern "C" {
uint32_t land_store() { return ROAM_STORE; }
LandTest *land_new(const uint8_t *file, uint32_t size, uint32_t store) {
    const auto *head = reinterpret_cast<const ShapesHeader *>(file);
    if (shapes_check(head, head->index_bytes, size)) return nullptr;
    auto *t = static_cast<LandTest *>(calloc(1, sizeof(LandTest)));
    t->file = file, t->head = head, t->most = ROAM_SPAN, t->slice = 150;
    t->memory = static_cast<uint8_t *>(malloc(store + head->unit_count * 3 + (4 << 20)));
    uint8_t *next = t->memory;
    const auto take = [&next](size_t n) {
        next = reinterpret_cast<uint8_t *>((reinterpret_cast<uintptr_t>(next) + 63) & ~uintptr_t{63}); // as the console has it
        void *const at = next;
        next += n;
        return at;
    };
    auto *const cards = static_cast<uint8_t *>(take(LAND_CARDS_BYTES));
    for (LandTable *x : {&t->tables.drawn, &t->tables.made}) {
        x->things = static_cast<LandThing *>(take(LAND_THINGS * sizeof(LandThing)));
        x->batches = static_cast<LandBatch *>(take(LAND_BATCHES * sizeof(LandBatch)));
        x->order = static_cast<uint16_t *>(take(LAND_BATCHES * 2));
        x->turn = static_cast<uint16_t *>(take(LAND_BATCHES * 2));
        x->seen = static_cast<uint8_t *>(take(LAND_BATCHES));
        x->textures = static_cast<uint32_t *>(take(LAND_TEXTURES * 4));
        x->stands = static_cast<uint32_t *>(take(LAND_STANDS * 4));
        x->going = static_cast<uint32_t *>(take(LAND_STANDS * 4));
        x->room = 4 * 1024 * 1024 / 256;
        x->cards = cards;
    }
    for (int k = 0; k < 2; ++k) t->tables.drawn.origin[k] = float(head->cell_low[k] + int32_t(k == 0 ? head->cell_across : head->cell_down) / 2) * head->cell_side;
    auto *memory = static_cast<uint8_t *>(take(store));
    pool_make(t->pool, memory, store, static_cast<uint16_t *>(take(head->unit_count * 2)), static_cast<uint8_t *>(take(head->unit_count)), head->unit_count);
    t->pool.picture = 3;
    terrain_begin(t->tables.drawn, head);
    t->tables.drawn.memory = memory;
    memcpy(t->tables.made.origin, t->tables.drawn.origin, sizeof t->tables.drawn.origin);
    t->tables.made.light = t->tables.drawn.light, t->tables.made.memory = memory;
    roam_start(t->roam, head, t->pool, static_cast<Roam::Wish *>(take(ROAM_WISHES * sizeof(Roam::Wish))), t->tables.drawn);
    const auto *c = reinterpret_cast<const ShapesReplica *>(file + head->replica_offset);
    for (uint32_t i = 0; i < head->replica_count; ++i) t->most = t->most > (c[i].disc_bytes + 2047) / 2048 ? t->most : (c[i].disc_bytes + 2047) / 2048;
    return t;
}
void land_rules(LandTest *t, uint32_t span, uint32_t gap, const char *turns) {
    t->roam.span = span, t->roam.gap = gap;
    for (int i = 0; i < 10; ++i) t->roam.turns[i] = uint8_t(turns[i] - '0');
}
void land_slice(LandTest *t, uint32_t slice) { t->slice = slice; }
// How many places lie between the one where one is and the one that is drawn.
uint32_t land_behind(const LandTest *t) {
    const int32_t x = abs(t->roam.place[0] - t->roam.shown[0]), y = abs(t->roam.place[1] - t->roam.shown[1]);
    return uint32_t(x > y ? x : y);
}
void land_free(LandTest *t) {
    free(t->memory);
    free(t);
}
void land_at(LandTest *t, const float *feet, float yaw) {
    ++t->pool.picture, roam_at(t->roam, feet, yaw), roam_fade(t->tables, t->pool, 1);
    if (!roam_edges_due(t->tables)) return;
    const std::lock_guard<std::mutex> alone(scratch);
    roam_edges(t->roam, t->tables);
}
uint32_t land_off(const LandTest *t, const float *feet) { return roam_off(t->roam, feet); }
// The next read: its first sector, how many, and how many units. False: none.
bool land_read(LandTest *t, uint32_t *out) {
    if (!roam_next(t->roam, t->at, t->most, t->pool.picture - 2, t->read)) return false;
    out[0] = t->read.sector, out[1] = t->read.sectors, out[2] = t->read.count, out[3] = t->at;
    t->at = t->read.sector + t->read.sectors;
    return true;
}
// All of it has come and is unpacked. A message, or null.
const char *land_came(LandTest *t) {
    const auto *units = reinterpret_cast<const ShapesUnit *>(t->file + t->head->unit_offset);
    for (uint32_t i = 0; i < t->read.count; ++i) {
        const auto &of = t->read.of[i];
        const ShapesUnit &u = units[of.unit];
        uint8_t *const to = t->pool.memory + t->pool.blocks[t->pool.block[of.unit]].at;
        const uint8_t *const from = t->file + t->read.sector * SHAPES_SECTOR + of.from;
        if (u.flags & SHAPES_PACKED) {
            PackedHeader h;
            memcpy(&h, from, sizeof h);
            if (packed_check(h, of.bytes) || h.size != u.ram_bytes) return "a unit is not packed as it says";
            Lz4 z = lz4_start(from + sizeof h, h.packed - sizeof h, to, h.size);
            lz4_go(z, z.in_end, z.out_end);
            if (z.failed || !lz4_done(z)) return "a unit cannot be unpacked";
        } else memcpy(to, from, u.ram_bytes);
        terrain_ready(t->head, t->pool.memory, uint32_t(to - t->pool.memory), of.unit, t->tables.drawn.origin);
        const auto &made = reinterpret_cast<const ShapesUnit *>(t->file + t->head->unit_offset)[of.unit];
        if (rests_every && (made.kind == SHAPES_SHAPE || made.kind == SHAPES_FAR)) {
            const auto &shape = *reinterpret_cast<const ShapesShape *>(to);
            auto *b = reinterpret_cast<RoomBatch *>(to + sizeof shape + shape.groups * sizeof(ShapesGroup));
            for (uint32_t n = 0; n < shape.batches; n += rests_every) {
                uint32_t own;
                memcpy(&own, &b[n].zero, 4);
                own = (own & ~6u) | (n / rests_every % 3 + 1) << 1;
                memcpy(&b[n].zero, &own, 4);
            }
        }
        roam_came(t->roam, of.unit);
    }
    return nullptr;
}
// What the table that is being made draws in place of something else: how much of it could be thrown out for the next read, or is gone.
// `all`: how much there is.
uint32_t land_loose(const LandTest *t, uint32_t *all) {
    uint32_t loose = 0;
    *all = t->tables.making ? t->tables.made.stand_count : 0;
    for (uint32_t i = 0; i < *all; ++i) {
        const uint32_t unit = t->tables.made.stands[i];
        loose += !pool_has(t->pool, unit) || t->pool.blocks[t->pool.block[unit]].drawn <= t->pool.picture - 2;
    }
    return loose;
}
// Makes so many patches of ground at most. How many.
uint32_t land_make(LandTest *t, uint32_t most) {
    uint32_t n = 0;
    while (n < most && roam_make(t->roam, t->pool.picture - 2)) ++n;
    return n;
}
// A patch as the console makes it: 0 as the file says, 1 other bytes, 2 it cannot be made. `from`: the payload of what it is made from.
uint32_t land_made(const uint8_t *file, uint32_t unit, const uint8_t *from, uint8_t *to) {
    const auto *head = reinterpret_cast<const ShapesHeader *>(file);
    return terrain_make(head, reinterpret_cast<const ShapesUnit *>(file + head->unit_offset)[unit], from, to) ? 0 : 2;
}
// What the place where one is waits for: units, bytes, the largest; and the longest piece of the store that nobody wants, that is wanted for a later
// place, and all that is free.
void land_missing(const LandTest *t, uint32_t *out) {
    const auto *units = reinterpret_cast<const ShapesUnit *>(t->file + t->head->unit_offset);
    LandPlace p;
    for (int i = 0; i < 8; ++i) out[i] = 0;
    const uint32_t list = terrain_list(t->head, t->roam.place[0], t->roam.place[1]);
    out[7] = list;
    if (!pool_find(t->pool, list) || !terrain_place(pool_find(t->pool, list), t->roam.place[0], t->roam.place[1], p)) return;
    for (uint32_t i = 0; i < p.unit_count; ++i) {
        const uint32_t u = terrain_unit(p, i);
        if (units[u].kind == SHAPES_SOLID || pool_find(t->pool, u) || terrain_stand(t->head, t->pool, u) != SHAPES_NONE) continue;
        const uint32_t b = terrain_bytes(units[u]);
        ++out[0], out[1] += b;
        if (b > out[2]) out[2] = b, out[6] = u;
    }
    for (int kind = 0; kind < 2; ++kind) {
        uint32_t begin = 0;
        for (uint16_t b = t->pool.blocks[0].after;; b = t->pool.blocks[b].after) {
            const uint32_t end = b == POOL_NONE ? t->pool.bytes : t->pool.blocks[b].at;
            const bool may = b != POOL_NONE && t->pool.blocks[b].there && (t->pool.rank[t->pool.blocks[b].unit] > (kind ? 1 : 254));
            if (may) continue;
            if (end - begin > out[3 + kind] && end > begin) out[3 + kind] = end - begin;
            if (b == POOL_NONE) break;
            begin = t->pool.blocks[b].at + t->pool.blocks[b].bytes;
        }
    }
    out[5] = t->pool.bytes - t->pool.used;
}
// 0: the place is not there, its table is not done, or it is shown already; 1: it is shown now; 2: it cannot be, and `why` says it.
uint32_t land_show(LandTest *t, const char **why) {
    const RoamMakes makes = roam_table(t->roam, t->tables, t->roam.showing ? t->slice : ~0u, *why);
    if (*why) return 2;
    if (makes != RoamMakes::DONE) return 0;
    const std::lock_guard<std::mutex> alone(scratch);
    roam_change(t->roam, t->tables);
    return 1;
}
// Whether the place where one is, is not the one that is drawn.
bool land_waits(const LandTest *t) { return t->roam.place[0] != t->roam.shown[0] || t->roam.place[1] != t->roam.shown[1]; }
void land_counts(const LandTest *t, uint32_t *out) {
    const LandTable &x = t->tables.drawn;
    out[0] = x.thing_count, out[1] = x.batch_count, out[2] = x.texture_count, out[3] = x.fitted, out[4] = t->pool.used, out[5] = t->pool.thrown, out[6] = t->roam.count, out[7] = t->roam.full, out[8] = x.stand_count, out[9] = 0;
    for (uint16_t b = t->pool.blocks[0].after; b != POOL_NONE; b = t->pool.blocks[b].after) ++out[9];
}
// The corners of all the ground that is drawn whole now, three numbers each. How many.
uint32_t land_ground(const LandTest *t, float *out, uint32_t most) {
    uint32_t n = 0;
    for (uint32_t i = 0; i < t->tables.drawn.thing_count; ++i) {
        const LandThing &x = t->tables.drawn.things[i];
        if (x.kind != LandKind::GROUND) continue;
        for (uint32_t k = x.first; k < x.first + x.count; ++k) {
            if (t->tables.drawn.fade[t->tables.drawn.batches[k].fade] != FADE_WHOLE) continue;
            const auto &b = *reinterpret_cast<const RoomBatch *>(t->pool.memory + t->tables.drawn.batches[k].at);
            const PacketReader r(t->pool.memory, b);
            for (uint32_t c = 0; c < b.count && n < most; ++c, ++n) {
                RoomVertex v;
                r.place(c, v);
                memcpy(out + 3 * n, v.position, 12);
            }
        }
    }
    return n;
}
// What the table that is drawn has, as four numbers each: the thing, the unit that its batch lies in, where in it, and the unit of its picture.
// 0: of the place itself; 1: of the one before, or of both; 2: what is drawn whole now; 3: what is drawn at all now; 4: what is mixed with what is behind it.
// How many; ~0: a batch lies in nothing that is there.
uint32_t land_set(const LandTest *t, uint32_t which, uint32_t *out, uint32_t most) {
    const LandTable &x = t->tables.drawn;
    const PoolBlock *blocks[POOL_BLOCKS]; // in the order of their places
    uint32_t many = 0, n = 0;
    for (uint16_t c = t->pool.blocks[0].after; c != POOL_NONE; c = t->pool.blocks[c].after) blocks[many++] = &t->pool.blocks[c];
    for (uint32_t i = 0; i < x.thing_count; ++i)
        for (uint32_t k = x.things[i].first; k < x.things[i].first + x.things[i].count; ++k) {
            const LandBatch &b = x.batches[k];
            const uint8_t part = x.fade[b.fade];
            const bool goes = b.fade > FADE_TURNS;
            if (b.thing != i || goes != x.things[i].goes) return ~0u;
            if (which == 4 ? x.turn[k] < x.first_cover : which == 0 ? goes : which == 1 ? b.fade && !goes : which == 2 ? part != FADE_WHOLE : !part) continue;
            const uint32_t picture = b.texture == LAND_TEXTURES ? ~0u : x.textures[b.texture];
            uint32_t unit = ~0u, from = b.at;
            if (x.things[i].kind != LandKind::CARD) {
                uint32_t low = 0, high = many;
                while (low < high) (blocks[(low + high) / 2]->at <= b.at ? low : high) = (low + high) / 2 + (blocks[(low + high) / 2]->at <= b.at ? 1 : 0);
                if (low == 0 || b.at >= blocks[low - 1]->at + blocks[low - 1]->bytes || !blocks[low - 1]->there) return ~0u;
                unit = blocks[low - 1]->unit, from = b.at - blocks[low - 1]->at;
            }
            if (picture != ~0u && !pool_find(t->pool, picture)) return ~0u;
            if (n < most) out[4 * n] = x.things[i].id, out[4 * n + 1] = unit, out[4 * n + 2] = from, out[4 * n + 3] = picture;
            ++n;
        }
    return n;
}
bool land_fading(const LandTest *t) { return t->tables.drawn.fading; }
// Each thing of the table that is drawn, as three numbers: its id, the cell of the world it is in, and 0, or 1 for ground, or 2 for what is merged there.
uint32_t land_cells(const LandTest *t, uint32_t *out, uint32_t most) {
    const LandTable &x = t->tables.drawn;
    const auto cell = [](int32_t cx, int32_t cy) { return uint32_t(cy + 32768) << 16 | uint32_t(cx + 32768); };
    const auto *const units = reinterpret_cast<const ShapesUnit *>(t->file + t->head->unit_offset);
    std::unordered_map<uint32_t, uint32_t> stands; // as the cells in the store say, for the frame of a card begins at the corner of its box
    for (uint16_t c = t->pool.blocks[0].after; c != POOL_NONE; c = t->pool.blocks[c].after) {
        const PoolBlock &b = t->pool.blocks[c];
        if (!b.there || units[b.unit].kind != SHAPES_CELL) continue;
        const auto *const head = reinterpret_cast<const ShapesCell *>(x.memory + b.at);
        const auto *const things = reinterpret_cast<const ShapesThing *>(head + 1);
        for (uint32_t i = 0; i < head->things; ++i) stands[things[i].id] = cell(int32_t(floorf(things[i].at[0] / t->head->cell_side)), int32_t(floorf(things[i].at[1] / t->head->cell_side)));
    }
    for (uint32_t i = 0; i < x.thing_count && i < most; ++i, out += 3) {
        const LandThing &a = x.things[i];
        const uint32_t key = a.kind == LandKind::GROUND ? units[a.id].key : 0;
        const bool merged = a.kind != LandKind::GROUND && a.id >= 0xfe000000;
        out[0] = a.id, out[2] = a.kind == LandKind::GROUND ? 1 : merged ? 2 : 0;
        out[1] = a.kind == LandKind::GROUND ? cell(int32_t(key >> 16 & 255) - 128, int32_t(key >> 24) - 128)
                 : merged ? cell(int32_t(a.id & 4095) - 2048, int32_t(a.id >> 12 & 4095) - 2048) : stands[a.id & ~(1u << 31)];
    }
    return x.thing_count;
}
// The parts of all kinds at a moment of a fade.
bool land_fade_at(uint32_t clock, uint8_t *out) {
    LandTable x{};
    x.clock = clock, x.fading = true;
    terrain_fade(x);
    memcpy(out, x.fade, FADES);
    return x.fading;
}
uint32_t land_blocks(const LandTest *t) { // of graphics memory, for all pictures of the table that is drawn and the white one
    uint32_t n = 2;
    for (uint32_t i = 0; i < t->tables.drawn.texture_count; ++i) n += terrain_blocks(pool_find(t->pool, t->tables.drawn.textures[i]));
    return n;
}
static thread_local uint32_t purse = 0;
// From here on every n-th batch of a shape that comes says that it lies on one surface, or two, or three, whatever the file says; 0: as the file says.
void land_rests_every(uint32_t n) { rests_every = n; }
uint32_t land_purse_full() { return OPEN_WORDS; }
uint32_t land_aside(uint32_t batches, uint32_t changes) { // words that are set aside when the heaviest piece of the old land has so many
    const RoomHeader room{};
    Stage stage{&room, 0, nullptr, 0, {}};
    stage.outdoors = stage.with_land = true;
    return chain_words(stage, {batches, changes});
}
void land_purse(uint32_t words) { purse = words; } // of the pictures from here on; 0: the console's
// Writes the chain of a picture that has nothing but the land, and reads it from its first word to its last, as the console's DMA would. What is wrong
// with it, or null. `out`: batches drawn whole, batches mixed, batches of cut triangles, words, words that are set aside, what was left out for room, triangles, batches.
const char *land_draw(LandTest *t, const float *eye, float yaw, float pitch, bool haze, uint32_t *out) {
    LandTable &x = t->tables.drawn;
    uint64_t tex0[LAND_TEXTURES + 1];
    for (uint32_t i = 0; i <= LAND_TEXTURES; ++i) tex0[i] = i + 1;
    const RoomHeader room{};
    const auto scene = std::make_unique<Scene>();
    memcpy(scene->camera.eye, eye, 12);
    scene->camera.yaw = yaw, scene->camera.pitch = pitch;
    scene->day_active = true, scene->haze_active = haze;
    for (int k = 0; k < 3; ++k) scene->day_land[k] = scene->day_sky[k] = 1.0f;
    Stage stage{&room, 0, tex0, 0, {}};
    stage.outdoors = true, stage.land = &x, stage.land_tex0 = tex0, stage.with_land = true;
    if (purse) stage.open = purse;
    const uint32_t bound = chain_words(stage);
    std::vector<uint32_t> memory(bound + 4 + 64, 0xabadcafe);
    auto *const chain = reinterpret_cast<uint32_t *>((reinterpret_cast<uintptr_t>(memory.data()) + 15) & ~uintptr_t{15});
    FrameStats stats{};
    const uint32_t *end;
    {
        const std::lock_guard<std::mutex> alone(scratch);
        end = chain_build(chain, stage, *scene, 0, stats);
    }
    const uint32_t words = uint32_t(end - chain);
    for (uint32_t i = 0; i < 8; ++i) out[i] = 0;
    out[3] = words, out[4] = bound, out[5] = stats.clip_lost, out[6] = stats.triangles, out[7] = stats.batches;
    if (words > bound) return "the chain is longer than what is set aside";
    for (uint32_t i = bound; i < bound + 48; ++i) if (chain[i] != 0xabadcafe) return "something is written behind the chain";

    const auto low = [](const void *p) { return uint32_t(reinterpret_cast<uintptr_t>(p)); };
    struct Known { uint32_t thing, batch; };
    std::unordered_map<uint32_t, std::vector<Known>> known; // a shape stands in several places
    const auto batch = [&](uint32_t k) -> const RoomBatch & { return *reinterpret_cast<const RoomBatch *>((x.things[x.batches[k].thing].kind == LandKind::CARD ? x.cards : x.memory) + x.batches[k].at); };
    const auto packet = [&](uint32_t k) { return batch_packet(x.things[x.batches[k].thing].kind == LandKind::CARD ? x.cards + x.batches[k].at : x.memory, batch(k)); };
    for (uint32_t i = 0; i < x.thing_count; ++i)
        for (uint32_t k = x.things[i].first; k < x.things[i].first + x.things[i].count; ++k) known[low(packet(k).data)].push_back({i, k});

    const View view = view_of(scene->camera);
    float from[3], own[4][4];
    for (int k = 0; k < 3; ++k) from[k] = eye[k] - x.origin[k];
    view_matrix(view_look(view, from, nullptr), own);
    // What lies on a surface: 57.14.
    const auto layer = [&](uint32_t k) {
        uint32_t own = 0;
        if (x.things[x.batches[k].thing].kind == LandKind::SHAPE) memcpy(&own, &batch(k).zero, 4);
        return own >> 1 & 3;
    };
    // 0: as far as it is; 1: farther, whatever lies before the eye, and else the same; 2: another place.
    const auto depth = [](const float is[4][4], const float should[4][4]) {
        float off[4], most = 0, steps = 0; // what is taken from the depth: so much for each unit of distance, and a part that is always the same
        bool same = true;
        for (int i = 0; i < 4; ++i) {
            for (int k = 0; k < 4; ++k) if (k != 2 && is[i][k] != should[i][k]) return 2;
            off[i] = should[i][2] - is[i][2], same &= off[i] == 0;
            if (i < 3 && fabsf(should[i][3]) > most) most = fabsf(should[i][3]), steps = off[i] / should[i][3];
        }
        if (same) return 0;
        for (int i = 0; i < 3; ++i) if (fabsf(off[i] - steps * should[i][3]) > 3e-7f * fabsf(should[i][3]) + 1e-6f) return 2; // but for the last bits
        return steps >= 0 && off[3] - steps * should[3][3] > 0 ? 1 : 2;
    };
    std::vector<uint8_t> whole(x.batch_count), mixed(x.batch_count);
    float matrix[4][4] = {};
    uint64_t alpha = 0, picture = 0, mixes = 0;
    bool packets = false; // what they say of mixing counts
    uint32_t hazed_tag = 0; // what the land's program for the haze says of mixing: the same for all, whatever a packet says
    uint32_t block_from = 0, block_to = 0, wants_block = 0, programs[2] = {LAND_PROGRAM, LAND_HAZE_PROGRAM};
    const std::vector<Known> *last = nullptr;
    // `i`: the thing whose matrix was sent with it; ~0: ground, which has none, so any that has this packet may be meant.
    const auto drawn = [&](const std::vector<Known> &of, uint32_t i, bool behind, uint32_t program, uint32_t nearer = 0) -> const char * {
        const char *why = "it is drawn where it does not stand";
        for (const Known &a : of) { // the same packet can be there twice: coming with one size of its picture, and going with another
            if (i != ~0u && a.thing != i) continue;
            const LandBatch &b = x.batches[a.batch];
            const uint8_t part = x.fade[b.fade];
            const bool hazed = program == LAND_HAZE_PROGRAM || program == PACKED_HAZE_PROGRAM || program == PACKED_BLEND_HAZE_PROGRAM;
            uint8_t &n = (packets ? whole : mixed)[a.batch];
            if (tex0[b.texture] != picture) why = "it has the picture of another";
            else if (nearer != layer(a.batch)) why = "it is brought nearer by more or less than its layers";
            else if (behind != x.things[a.thing].goes) why = "what goes does not stand behind what comes";
            else if (packets ? hazed && !haze : hazed != haze) why = "what is mixed has no haze, or haze without any";
            else if (!packets && (mixes != (1u << 3 | 1u << 4 | uint64_t{haze} << 5 | 1u << 6) || alpha != alpha_fixed(part) || part == 0 || part == FADE_WHOLE)) why = "it is mixed with another part than its own";
            else if (packets && part != FADE_WHOLE) why = "what should be mixed is drawn whole";
            else if (packets && program == LAND_HAZE_PROGRAM && hazed_tag != haze_tag_high(x.turn[a.batch] >= x.first_cover)) why = "in the haze it is not mixed as its picture wants it";
            else if (n) why = "it is drawn twice";
            else return ++n, nullptr;
        }
        return why;
    };
    bool jumped = false;
    for (const uint32_t *p = chain;;) {
        if (p < chain || p + 4 > end) return "the chain leads out of itself";
        const uint32_t id = p[0] >> 28 & 7, count = p[0] & 0xffff;
        if (id == 7) {
            if (p + 4 != end) return "words after the end";
            break;
        }
        if (id == 2) {
            if (jumped || count) return "it jumps twice";
            jumped = true, block_from = low(p + 4), block_to = p[1];
            if (block_to - low(p) > words * 4 || (block_to - block_from) % (LAND_BLOCK_QWORDS * 16)) return "it jumps to nowhere";
            p += (block_to - low(p)) / 4;
            continue;
        }
        if (id == 3) {
            const uint32_t at = p[1];
            p += 4;
            if (last && wants_block) {
                wants_block = 0;
                if (count != LAND_BLOCK_QWORDS || at - block_from >= block_to - block_from || (at - block_from) % (LAND_BLOCK_QWORDS * 16)) return "a turned thing without its matrix";
                const uint32_t *const b = chain + (at - low(chain)) / 4;
                const auto from_block = [&](const Known &a) { return at - low(x.things[a.thing].block); };
                const uint32_t i = [&] { for (const Known &a : *last) if (x.seen[x.turn[a.batch]] && from_block(a) == layer(a.batch) * LAND_BLOCK_QWORDS * 16) return a.thing; return ~0u; }();
                if (i == ~0u) return "the matrix of another thing";
                float is[4][4], should[4][4];
                if (b[0] != vif(V4_32, 5, FROM_TOP | LAND_MATRIX_QWORD)) return "a matrix that goes elsewhere";
                memcpy(is, b + 1, 64);
                view_matrix(view_look(view, from, &x.things[i].frame), should);
                const uint32_t nearer = (at - low(x.things[i].block)) / (LAND_BLOCK_QWORDS * 16);
                for (uint32_t n = 0; n < nearer; ++n) for (auto &column : should) column[2] += 2.5f / (65500.0f / 2) * column[3]; // so many of the 65,500 steps from the eye to the end
                const int d = depth(is, should);
                if (d == 2 || memcmp(b + 17, x.things[i].towards, 12)) return "a turned thing in another place";
                const uint32_t program = b[21] & 0xffff;
                if (b[21] >> 24 != 0x14 || (program != programs[0] && program != programs[1])) return "no program begins there";
                if (const char *why = drawn(*last, i, d == 1, program, nearer)) return why;
                continue;
            }
            const auto a = known.find(at);
            if (a == known.end()) return "it draws what is not in its table";
            last = &a->second;
            const uint32_t k = last->front().batch, i = last->front().thing;
            const uint32_t full = packet_qwords(batch(k).count);
            if (x.things[i].kind != LandKind::GROUND) {
                if (count != full) return "a packet of another length";
                wants_block = 1;
                continue;
            }
            uint32_t program = PACKED_PROGRAM;
            if (count != full) { // its last words are in the chain, with another program
                if (count >= full || p[0] >> 28 != 1) return "a packet of another length";
                const uint32_t *q = p + 4 + (p[0] & 0xffff) * 4;
                while (q > p + 4 && !q[-1]) --q;
                if (q[-1] >> 24 != 0x14) return "a batch that no program draws";
                program = q[-1] & 0xffff, p += 4 + (p[0] & 0xffff) * 4;
            }
            const int d = depth(matrix, own);
            if (d == 2) return "the ground in another place";
            if (const char *why = drawn(*last, ~0u, d == 1, program)) return why;
            continue;
        }
        if (id != 1) return "a tag that nobody writes";
        const uint32_t *q = p + 4, *const stop = q + count * 4;
        p = stop;
        while (q < stop) {
            const uint32_t code = *q++, command = code >> 24 & 0x7f, num = code >> 16 & 0xff, immediate = code & 0xffff;
            if (command == 0x14) { ++out[2]; if (!packets) return "something cut is mixed"; }
            else if (command == 0x30) q += 4;
            else if (command == 0x6c) { if (num == 8 && immediate == 0) memcpy(matrix, q, 64); if (immediate == HAZE_TAG_QWORD) hazed_tag = q[1]; q += num * 4; }
            else if (command == 0x68) q += num * 3;
            else if (command == 0x64) q += num * 2;
            else if (command == 0x6e) q += num;
            else if (command == 0x50) {
                for (const uint32_t *r = q + 4; r < q + immediate * 4 && q[2] == 0xe; r += 4) {
                    const uint64_t v = r[0] | uint64_t{r[1]} << 32;
                    if (r[2] == PRMODECONT) packets = v & 1;
                    else if (r[2] == PRMODE) mixes = v;
                    else if (r[2] == ALPHA_1) alpha = v;
                    else if (r[2] == TEX0_1) picture = v;
                }
                q += immediate * 4;
            } else if (command != 0 && command != 0x01 && command != 0x05 && command != 0x10 && command != 0x11 && command != 0x13) return "an unknown word";
        }
        if (q != stop) return "a tag ends within what it sends";
    }
    if (!packets) return "the mixing of the fade stays on";
    if (wants_block) return "a turned thing without its matrix";
    // Everything that is to be seen, and nothing else.
    for (uint32_t k = 0; k < x.batch_count; ++k) {
        const uint8_t part = x.fade[x.batches[k].fade], seen = x.seen[x.turn[k]] ? 1 : 0;
        const bool lost = stats.clip_lost != 0;
        if (part != FADE_WHOLE && x.turn[k] >= x.first_cover) return "what mixes by itself fades";
        const uint8_t w = seen && part == FADE_WHOLE, m = seen && part && part != FADE_WHOLE;
        if (whole[k] > w || mixed[k] > m || (!lost && (whole[k] != w || mixed[k] != m))) return "what is seen is not drawn, or drawn though it is not seen";
        out[0] += whole[k], out[1] += mixed[k];
    }
    // The sum that a picture is guarded with (law of the picture that is drawn ahead) goes through all of it.
    const auto find = [&](uint32_t at) -> const uint32_t * {
        if (at - low(chain) < words * 4) return chain + (at - low(chain)) / 4;
        const auto a = known.find(at);
        return a == known.end() ? nullptr : static_cast<const uint32_t *>(packet(a->second.front().batch).data);
    };
    const uint32_t sum = chain_sum(chain, find);
    chain[words - 1] ^= 1;
    return chain_sum(chain, find) == sum ? "the sum of the chain does not reach its end" : nullptr;
}
// Which batches of the table were seen in the last picture that was drawn, or have gone for good: a mark for each, set and never taken back.
uint32_t land_seen(const LandTest *t, uint8_t *marks) {
    const LandTable &x = t->tables.drawn;
    for (uint32_t k = 0; k < x.batch_count; ++k) if (x.seen[x.turn[k]] || (x.things[x.batches[k].thing].goes && !x.fade[x.batches[k].fade])) marks[k] = 1;
    return x.batch_count;
}
// A batch of the table: its thing, that thing's kind and batches; and in the land's space or the thing's own its box, and where the thing's middle is
// and how far it reaches.
void land_batch(const LandTest *t, uint32_t k, uint32_t *of, float *out) {
    const LandTable &x = t->tables.drawn;
    const LandThing &a = x.things[x.batches[k].thing];
    const auto &b = *reinterpret_cast<const RoomBatch *>((a.kind == LandKind::CARD ? x.cards : x.memory) + x.batches[k].at);
    of[0] = a.id, of[1] = uint32_t(a.kind), of[2] = a.count, of[3] = b.count;
    memcpy(out, b.min, 12), memcpy(out + 3, b.max, 12), memcpy(out + 6, a.middle, 12);
    for (int i = 0; i < 3; ++i) out[6 + i] += x.origin[i];
    out[9] = a.reach;
}
// Each `every`-th thing that has a number is gone from here on, 0: none. How many are.
uint32_t land_take(LandTest *t, uint32_t every) {
    LandTable &x = t->tables.drawn;
    uint32_t gone = 0;
    for (uint32_t i = 0, k = 0; i < x.thing_count; ++i) gone += x.things[i].gone = every && terrain_number(x.things[i]) && ++k % every == 0;
    return gone;
}
// What the last picture draws: for each batch 1, and 2 more when its thing is gone.
void land_draws(const LandTest *t, uint8_t *of) {
    const LandTable &x = t->tables.drawn;
    for (uint32_t k = 0; k < x.batch_count; ++k) of[k] = uint8_t((x.seen[x.turn[k]] != 0) + 2 * x.things[x.batches[k].thing].gone);
}
void land_room(LandTest *t, uint32_t blocks) { t->tables.drawn.room = t->tables.made.room = blocks; }
// The keys of the ground of the place that is shown. How many.
uint32_t land_keys(const LandTest *t, uint32_t *out, uint32_t most) {
    const auto *units = reinterpret_cast<const ShapesUnit *>(t->file + t->head->unit_offset);
    uint32_t n = 0;
    for (uint32_t i = 0; i < t->tables.place.unit_count && n < most; ++i)
        if (const ShapesUnit &u = units[terrain_unit(t->tables.place, i)]; u.kind == SHAPES_GROUND) out[n++] = u.key;
    return n;
}
}
