#include "ways.h"

#include <stdlib.h>
#include <string.h>

namespace {
constexpr uint32_t GUARD = 256;
struct Trial {
    Ways w;
    Traveller who[16];
    uint8_t *memory;
    uint32_t bytes;
};
} // namespace

extern "C" {
const char *law_ways_check(const WaysHeader *f, uint32_t size) { return ways_check(f, size); }
Trial *law_ways(const WaysHeader *f) {
    Trial *t = new Trial{};
    t->bytes = ways_needs(f);
    t->memory = static_cast<uint8_t *>(malloc(t->bytes + 2 * GUARD));
    memset(t->memory, 0xa5, t->bytes + 2 * GUARD);
    ways_open(t->w, f, t->memory + GUARD);
    return t;
}
void law_ways_end(Trial *t) {
    free(t->memory);
    delete t;
}
bool law_ways_whole(const Trial *t) {
    for (uint32_t i = 0; i < GUARD; ++i)
        if (t->memory[i] != 0xa5 || t->memory[GUARD + t->bytes + i] != 0xa5) return false;
    return true;
}
void law_ways_step(Trial *t) { ways_step(t->w); }
uint32_t law_ways_looked(const Trial *t) { return t->w.looked; }
int law_ways_to(Trial *t, int who, const float *at, const float *goal, float *aim) { return int(ways_to(t->w, t->who[who], at, goal, aim)); }
int law_ways_tile(Trial *t, const float *at, float reach, float *on) { return ways_tile(t->w, at, reach, WAYS_NONE, on); }
// How many triangles the table for `who`'s goal leads over from `tile`; -1: it has no answer, -2: it goes in circles.
int law_ways_hops(const Trial *t, int who, int tile) {
    const auto *all = reinterpret_cast<const WaysTile *>(reinterpret_cast<const uint8_t *>(t->w.file) + t->w.file->tile_offset);
    for (const WayGoal &g : t->w.goals) {
        if (g.tile != t->who[who].to) continue;
        for (uint32_t n = 0; n <= t->w.file->tiles; ++n) {
            if (tile == g.tile) return int(n);
            const int e = g.next[tile >> 2] >> (tile & 3) * 2 & 3;
            if (e == 3) return -1;
            tile = all[tile].beside[e];
        }
        return -2;
    }
    return -1;
}
}
