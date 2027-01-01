// What the player has put down, in the picture and under the cross (the rules: story/laid.cpp).
#include "play.h"

#include <math.h>
#include <string.h>

namespace play {

using story::Form;

namespace {
constexpr float REACH = 150, BESIDE = 14, FAR = 3000; // to take it up: from the head, and beside the middle of the picture; and to be seen at all
constexpr float AT_FEET = 45, ROUND_FEET = 36;        // nobody can look straight down: what lies so near is meant by a look that passes it wider

// It looks like itself when its model has come with the room: any weapon, and what lies about here, too. Everything else is a small bag.
uint16_t part_of(const Game &g, Form item) {
    if (const story::Weapon *w = g.story.weapon(item); w && w->part != story::NO_BODY) return w->part;
    const story::Placed *all = story::table<story::Placed>(g.story.file, story::PLACED);
    for (int i = 0; i < g.here_count; ++i)
        if (const story::Placed &p = all[g.here[i]]; p.base == item && p.model != story::NO_BODY) return p.model;
    return uint16_t(story::table<float>(g.story.file, story::SETTINGS)[story::SACK]);
}
} // namespace

int laid_look(const Game &g) {
    float eye[3], head[3];
    eye_of(g, eye);
    head_of(g, head);
    const float c = cosf(g.me.pitch), ahead[3] = {cosf(g.me.yaw) * c, sinf(g.me.yaw) * c, sinf(g.me.pitch)};
    int best = -1;
    float least = 1;
    for (int i = 0; i < g.story.state->laid; ++i) {
        const story::LaidNow &l = g.story.state->laid_now[i];
        float at[3];
        story::laid_at(l, at);
        at[2] += 4;
        const float to[3] = {at[0] - eye[0], at[1] - eye[1], at[2] - eye[2]}, from[3] = {at[0] - head[0], at[1] - head[1], at[2] - head[2]};
        const float along = dot(to, ahead), off = sqrtf(fmaxf(dot(to, to) - along * along, 0.0f)) / (from[0] * from[0] + from[1] * from[1] < AT_FEET * AT_FEET ? ROUND_FEET : BESIDE);
        if (!g.story.laid_near(i) || along <= 0 || dot(from, from) > REACH * REACH || off >= least || !free_way(g, eye, at, 6)) continue;
        best = i, least = off;
    }
    return best;
}

void laid_show(const Game &g, Scene &out) {
    if (!g.models) return;
    for (int i = 0; i < g.story.state->laid && out.thing_count < MAX_THINGS; ++i) {
        const story::LaidNow &l = g.story.state->laid_now[i];
        float at[3];
        story::laid_at(l, at);
        const float x = at[0] - g.me.feet[0], y = at[1] - g.me.feet[1];
        if (!g.story.laid_near(i) || x * x + y * y > FAR * FAR) continue;
        const uint16_t part = part_of(g, l.item);
        if (part >= g.models->parts) continue;
        at[2] += 1.5f; // a weapon lies on its side
        ::Placed &p = out.things[out.thing_count++];
        p.part = part;
        const float turn[3] = {0, 0, float((l.at[0] * 7 + l.at[1] * 13) & 63) * 0.1f};
        p.frame = standing(at, turn);
        memcpy(p.frame.at, at, sizeof at);
        light(g.glow, at, p.tint);
    }
}

} // namespace play
