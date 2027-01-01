#include "roam.h"
#include "chain.h"
#include "gsmem.h"
#include "land.h"
#include "nav.h"
#include "pack.h"

#include <algorithm>
#include <string.h>
#include <vector>

extern "C" {

const char *cast_check(const void *file, uint32_t size) { return pack_check(static_cast<const PackHeader *>(file), size); }

int cast_body(const void *file, int body) {
    const ActorHeader *a = pack_body(static_cast<const PackHeader *>(file), uint16_t(body));
    return a ? int(reinterpret_cast<const uint8_t *>(a) - static_cast<const uint8_t *>(file)) : -1;
}


const char *room_wrong(const void *file, uint32_t size) { return room_check(static_cast<const RoomHeader *>(file), size); }

uint32_t texture_memory(uint32_t width, uint32_t height) { return (gs_blocks(width, height) + GS_PALETTE_BLOCKS) * GS_BLOCK; }

// A whole file of land: its index and every piece, read and unpacked as the console does it.
const char *land_wrong(const void *file, uint32_t size) {
    const auto *land = static_cast<const LandHeader *>(file);
    if (const char *problem = land_check(land, size)) return problem;
    const uint32_t limit = land_memory(land);
    std::vector<uint8_t> memory(limit + 4096, 0xa5);
    auto *const start = memory.data() + (64 - reinterpret_cast<uintptr_t>(memory.data()) % 64);
    for (uint32_t i = 0; i < land->across * land->down; ++i) {
        const LandPiece &p = land_pieces(land)[i];
        if (!p.bytes) continue;
        const uint32_t bytes = p.packed ? p.packed : p.bytes;
        const uint32_t sectors = (bytes + 2047) & ~2047u;
        if (uint64_t(p.sector) * 2048 + bytes > size) return "land: a piece lies outside of the file";
        Coming coming = coming_start(p, start);
        const uint64_t at = uint64_t(coming.to - start);
        if (at + sectors > limit) return "land: a piece writes beyond its memory";
        const uint32_t copy = uint64_t(p.sector) * 2048 + sectors <= size ? sectors : bytes;
        memcpy(const_cast<uint8_t *>(coming.to), static_cast<const uint8_t *>(file) + uint64_t(p.sector) * 2048, copy);
        if (sectors > copy) memset(const_cast<uint8_t *>(coming.to) + copy, 0, sectors - copy);
        if (coming_go(coming, p, sectors, p.bytes) != 1) return "land: a piece cannot be unpacked";
        for (uint32_t k = 0; k < 2048; ++k)
            if (start[limit + k] != 0xa5) return "land: a piece writes beyond its memory";
        if (const char *problem = land_piece_check(land, reinterpret_cast<const RoomHeader *>(start), p.bytes)) return problem;
    }
    return nullptr;
}

// What the new land takes beside that: its index, and what shapeland_enter() (runtime/ee/shapeland.cpp) takes from the region.
uint32_t terrain_memory(const void *shapes_file) {
    const auto *f = static_cast<const ShapesHeader *>(shapes_file);
    uint32_t sum = f->index_bytes, sectors = ROAM_SPAN;
    const auto take = [&](uint32_t bytes) { sum += (bytes + 63) & ~63u; };
    const auto *c = reinterpret_cast<const ShapesReplica *>(static_cast<const uint8_t *>(shapes_file) + f->replica_offset);
    for (uint32_t i = 0; i < f->replica_count; ++i) sectors = std::max(sectors, (c[i].disc_bytes + 2047) / 2048);
    take(sizeof(Pool)), take(f->unit_count * 2), take(f->unit_count), take(ROAM_WISHES * sizeof(Roam::Wish)), take(LAND_CARDS_BYTES);
    for (int table = 0; table < 2; ++table) {
        take(LAND_THINGS * sizeof(LandThing)), take(LAND_BATCHES * sizeof(LandBatch));
        take(LAND_BATCHES * 2), take(LAND_BATCHES * 2), take(LAND_BATCHES);
        take(LAND_TEXTURES * 4), take(LAND_STANDS * 4), take(LAND_STANDS * 4);
    }
    for (int s = 0; s < 2; ++s) take(sectors * 2048);
    take(std::min(f->store_bytes, ROAM_STORE));
    return sum;
}

// `land_file` not null: outdoors, two of its largest pieces lie in memory with their packets in them, and `room` is not used. Only its index is read: the pieces may be packed.
// As renderer_load() takes it, with the sizes that pointers have there. Everybody drawn is as large as the largest.
uint32_t room_memory(const void *land_file, const void *room_file, const void *cast_file, const void *own, uint32_t people, const void *mine, uint32_t mine_size) {
    constexpr uint32_t RUN = 12;
    uint32_t sum = 0;
    const auto take = [&](uint32_t bytes) { sum += (bytes + 63) & ~63u; };
    const auto *land = static_cast<const LandHeader *>(land_file);
    const auto *room = static_cast<const RoomHeader *>(room_file);
    const auto *pack = static_cast<const PackHeader *>(cast_file);
    for (int i = 0; i < 2 && land; ++i) take(land_memory(land));
    Stage stage{room, 0, nullptr, 0, {static_cast<const ModelHeader *>(own), nullptr, 0}}; // how much it is hangs on neither
    if (const ModelHeader *m = pack_models(pack)) {
        take((m->parts + 1) * RUN);
        take(runs_words(m) * 4);
        stage.things = {m, nullptr, 0};
    }
    const auto *b = reinterpret_cast<const PackBody *>(static_cast<const uint8_t *>(cast_file) + pack->body_offset);
    const auto *npc_largest = static_cast<const ActorHeader *>(nullptr);
    if (mine) take(body_words(static_cast<const ActorHeader *>(mine)) * 4);
    uint32_t hands_size = 0;
    if (const ActorHeader *hands = mine ? actor_hands(mine, mine_size, hands_size) : nullptr) take(body_words(hands) * 4); // its packets need less than the body's
    for (uint32_t i = 0; i < pack->bodies; ++i) {
        const auto *a = reinterpret_cast<const ActorHeader *>(static_cast<const uint8_t *>(cast_file) + b[i].offset);
        take(body_words(a) * 4);
        if (!npc_largest || cast_words(a) > cast_words(npc_largest)) npc_largest = a;
    }
    const auto *largest = static_cast<const ActorHeader *>(mine);
    if (npc_largest && (!largest || cast_words(npc_largest) > cast_words(largest))) largest = npc_largest;
    const bool split = mine && pack->bodies > 0 && std::min(people, MAX_ACTORS) > 1;
    const Body npc_body{npc_largest ? npc_largest : largest, nullptr, 0, 0.0f};
    const Body all_body{largest, nullptr, 0, 0.0f};
    Cast cast[MAX_ACTORS];
    if (largest) stage.cast_count = std::min(people, MAX_ACTORS);
    for (uint32_t i = 0; i < stage.cast_count; ++i) {
        const bool last = split && i + 1 == stage.cast_count;
        const Body &use = last ? all_body : (split ? npc_body : all_body);
        for (int k = 0; k < 2; ++k) take(cast_words(use.file) * 4); // turns_make
        cast[i] = {&use, nullptr, nullptr};
    }
    stage.cast = cast;
    const RoomLoad load = land ? RoomLoad{land->most_batches, land->most_changes} : room_load(room);
    for (int i = 0; i < 2; ++i) take(chain_words(stage, load) * 4);
    take(ways_needs(pack_ways(pack)));
    return sum;
}

// Squares of floor (nav.h): how many each way; origin and side; for each the height, far below when nobody can stand there, and its links.
void room_squares(const void *room, int32_t *count, float *place, float *height, uint8_t *links) {
    Nav *n = new Nav;
    nav_build(*n, static_cast<const RoomHeader *>(room));
    count[0] = n->across, count[1] = n->down;
    place[0] = n->origin[0], place[1] = n->origin[1], place[2] = n->cell;
    for (int i = 0; i < n->across * n->down; ++i) height[i] = n->known[i] ? n->height[i] : -2e30f, links[i] = n->links[i];
    delete n;
}

} // extern "C"
