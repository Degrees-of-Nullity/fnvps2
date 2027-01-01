// Single walks in a room, for Rust: does somebody who goes from here to there arrive?
#include "playing.h"

#include <math.h>
#include <string.h>

using story::Form;

struct Trip { // as in trips.rs
    int32_t how; // 0 arrived, 1 stuck, 2 not within the time, 3 the room has no floor there, 4 the map has no way
    float seconds, length, end[3];
};
struct Standing {
    uint32_t id;
    int32_t type, count, room, visible, leads; // leads: the number of the room behind a door; -1: nowhere else
    float at[3], half[3];
};

extern "C" {
// Something placed; false: there are no more.
int trips_placed(const Playing *p, int i, Standing *out) {
    const story::Story &s = p->game.story;
    if (uint32_t(i) >= story::count(s.file, story::PLACED)) return 0;
    const story::Placed &q = story::table<story::Placed>(s.file, story::PLACED)[i];
    *out = {s.forms[q.form].id, q.type, q.count, play::room_of(p->game, q.place), s.visible(q.form), q.other ? int(play::room_of(p->game, q.other)) : -1, {}, {}};
    memcpy(out->at, q.at, sizeof q.at);
    memcpy(out->half, q.half, sizeof q.half);
    return 1;
}
// The number in the table PLACED of what a package leads to; -1: nothing. False: there are no more.
int trips_plan(const Playing *p, int i, int *placed) {
    const story::Story &s = p->game.story;
    if (uint32_t(i) >= story::count(s.file, story::PACKAGES)) return 0;
    const story::Package &k = story::table<story::Package>(s.file, story::PACKAGES)[i];
    const Form to = k.where == story::WHERE_NEAR_PLACED ? k.at : k.where == story::WHERE_THING || k.where == story::WHERE_NONE ? k.target : Form(0);
    *placed = s.is(to, story::Kind::PLACED) && to != play::player(p->game) ? int(s.index(to)) : -1;
    return 1;
}
// Into the room `n`, where one enters it at `at`. False: no place of the story is there.
int trips_enter(Playing *p, int n, const float *at) {
    play::Game &g = p->game;
    const story::Place *all = story::table<story::Place>(g.story.file, story::PLACES);
    for (uint32_t i = 0; i < story::count(g.story.file, story::PLACES); ++i) {
        if (all[i].room != n) continue;
        g.to = all[i].form, g.to_room = uint16_t(n);
        memcpy(g.arrival, at, sizeof g.arrival);
        playing_load(p);
        return 1;
    }
    return 0;
}
// Whether there is something to stand on, not far below.
static bool floored(const RoomHeader *room, const float *at) {
    Player p{};
    memcpy(p.feet, at, sizeof p.feet);
    p.feet[2] += 60.0f; // doors may stand a little in the ground
    for (int i = 0; i < 30 && !p.grounded; ++i) player_move(p, room, {}, 1.0f / 60.0f);
    return p.grounded && fabsf(at[2] - p.feet[2]) < 100.0f && fabsf(at[0] - p.feet[0]) + fabsf(at[1] - p.feet[1]) < 100.0f; // who falls out comes back at the start
}
// Whether the room has walls and floors as far as that: the land's end somewhere.
static bool solid(const RoomHeader *room, const float *at) {
    const RoomGrid *g = room_table<RoomGrid>(room, room->grid_offset);
    const float x = (at[0] - g->origin[0]) / g->cell, y = (at[1] - g->origin[1]) / g->cell;
    return x > -1.0f && y > -1.0f && x < float(g->across) + 1.0f && y < float(g->down) + 1.0f;
}
void trips_go(Playing *p, const float *from, const float *to, float within, float most, Trip *out) {
    constexpr float DT = 1.0f / 30.0f;
    play::Game &g = p->game;
    play::Walker w{};
    for (int i = 0; i < p->files + (p->land_file != nullptr) && !w.file; ++i) // anybody's legs
        if (const auto *pack = static_cast<const PackHeader *>(p->casts[i]))
            for (uint16_t b = 0; b < 256 && !w.file; ++b) w.file = pack_body(pack, b);
    const bool there = playing_stand(p, to) && solid(g.room, to), here = playing_stand(p, from) && floored(g.room, from);
    memcpy(w.body.feet, from, sizeof w.body.feet);
    w.body.grounded = true;
    player_move(w.body, g.room, {}, 0.001f);
    *out = {2, 0, 0, {}};
    float aim[3];
    if (!here || !there) out->how = 3;
    else if (g.ways.file && ways_to(g.ways, w.travels, w.body.feet, to, aim) == Way::NONE) out->how = 4;
    if (out->how != 2) return;
    for (; out->seconds < most; out->seconds += DT) {
        const float x = w.body.feet[0], y = w.body.feet[1];
        ways_step(g.ways);
        for (int i = 0; i < g.solid_count; ++i) // doors take their time, as in play_step
            if (g.story.placed_now(g.solids[i].form).flags & story::OPEN) g.solids[i].open = fminf(g.solids[i].open + 2 * DT, 1.0f);
        playing_stand(p, w.body.feet);
        const play::Walk how = play::people_walk(g, w, to, within, true, DT);
        out->length += sqrtf((w.body.feet[0] - x) * (w.body.feet[0] - x) + (w.body.feet[1] - y) * (w.body.feet[1] - y));
        if (how == play::Walk::GOES) continue;
        out->how = how == play::Walk::STUCK;
        break;
    }
    memcpy(out->end, w.body.feet, sizeof out->end);
}
} // extern "C"
