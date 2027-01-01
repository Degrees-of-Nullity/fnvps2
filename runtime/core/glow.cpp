#include "glow.h"
#include "chain.h"

#include <math.h>
#include <string.h>

void glow_open(Glow &g, const RoomHeader *room) {
    g = {};
    if (!room->light_offset) return;
    g.room = room_table<RoomLight>(room, room->light_offset);
    g.spots = room_table<RoomSpot>(room, g.room->spot_offset);
}

void glow_even(Glow &g, const RoomSpot &spot) {
    g = {};
    g.even = spot;
}

namespace {

// Spots laid over each other. Where their directions differ, what they lose against each other becomes light from all
// sides: a strong light gives a body a quarter of itself on average, whichever way it comes.
struct Mix {
    float color[3] = {}, flat = 0.0f, strong = 0.0f, towards[3] = {};

    void add(const RoomSpot &s, float share) {
        const float part = float(s.flat) / 255.0f, rest = share * (1.0f - part);
        flat += share * part;
        strong += rest;
        for (int k = 0; k < 3; ++k) {
            color[k] += share * float(s.color[k]) / 128.0f;
            towards[k] += rest * float(s.towards[k]) / 127.0f;
        }
    }
    void out(Lit &lit) const {
        const float left = sqrtf(towards[0] * towards[0] + towards[1] * towards[1] + towards[2] * towards[2]);
        lit.flat = fminf(flat + fmaxf(strong - left, 0.0f) * 0.25f, 1.0f);
        for (int k = 0; k < 3; ++k) {
            lit.tint[k] = fminf(color[k], MOST_TINT);
            lit.towards[k] = towards[k];
        }
    }
};

void light_at(const Glow &g, const float at[3], float up, Lit &lit) {
    Mix mix;
    if (!g.room) {
        mix.add(g.even, 1.0f);
        return mix.out(lit);
    }
    const RoomLight &r = *g.room;
    uint32_t first[3];
    float part[3];
    for (int k = 0; k < 3; ++k) {
        float p = (at[k] + (k == 2 ? up : 0.0f) - r.origin[k]) / r.cell[k];
        const float most = float(r.size[k] - 1);
        if (!(p > 0.0f)) p = 0.0f;
        if (p > most) p = most;
        first[k] = uint32_t(p);
        part[k] = p - float(first[k]);
    }
    for (int i = 0; i < 8; ++i) {
        float share = 1.0f;
        uint32_t cell[3];
        for (int k = 0; k < 3; ++k) {
            const bool next = i >> k & 1;
            share *= next ? part[k] : 1.0f - part[k];
            cell[k] = first[k] + next;
        }
        // Past the last place the share is nothing, and there is nothing to read.
        if (share > 0.0f) mix.add(g.spots[(cell[2] * r.size[1] + cell[1]) * r.size[0] + cell[0]], share);
    }
    mix.out(lit);
}

} // namespace

void light(const Glow &g, const float feet[3], Lit &lit) {
    light_at(g, feet, CHEST, lit);
    const float most = fmaxf(fmaxf(lit.tint[0], lit.tint[1]), lit.tint[2]);
    const float more = most * BRIGHTER > MOST_TINT ? MOST_TINT / most : BRIGHTER; // the same for all three: the colour stays
    lit.flat += (1.0f - lit.flat) * BACK;
    for (int k = 0; k < 3; ++k) {
        lit.tint[k] = fminf(lit.tint[k] * more, MOST_TINT);
        lit.towards[k] *= 1.0f - BACK;
    }
}

float brightness(const Glow &g, const float feet[3]) {
    Lit lit;
    light_at(g, feet, CHEST, lit);
    return 100.0f * fminf(fmaxf(fmaxf(lit.tint[0], lit.tint[1]), lit.tint[2]), 1.0f);
}

void light(const Glow &g, const float at[3], float tint[3], float up) {
    Lit lit;
    light_at(g, at, up, lit);
    // The strong light is on about half of what one sees of a thing.
    const float strong = sqrtf(lit.towards[0] * lit.towards[0] + lit.towards[1] * lit.towards[1] + lit.towards[2] * lit.towards[2]);
    for (int k = 0; k < 3; ++k) tint[k] = lit.tint[k] * fminf(lit.flat + 0.5f * strong, 1.0f);
}
