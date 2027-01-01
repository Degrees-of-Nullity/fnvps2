// Where those who shoot stand (docs/fighters.md): never with a friend or a wall in the line of their shot, not long in one place in the
// open, and behind something when there is something. Every look costs a line through the solids, so there are only so many of them
// in a step, for all together: who gets none asks again in the next one.
#include "play.h"

#include <math.h>
#include <string.h>

namespace play {

using story::Form;

namespace {

constexpr float FRIEND_NEAR = 18;    // so near beside somebody of one's own a shot is not begun
constexpr float APART = 130;         // two of one side do not choose places nearer to each other
constexpr float LONG = 2.5f, NARROW = 10, CROWDED = 110; // who has not shot for so long is content with less than those two
constexpr float TOO_NEAR = 250;      // to the enemy: nothing is cover any more
constexpr float COVER_FAR = 420;     // so far one looks for some
constexpr float SILENT = 2.0f;       // seconds without a shot, after which one stops for it on the way to a post
constexpr float HEAD = 1.38f;        // so much higher than what is aimed at first
constexpr float LEVEL = 60;          // higher or lower a place is not beside another
constexpr int SIDES = 12, COVERS = 56;
constexpr float CHEST = 0.6f, MUZZLE = 0.8f, EYE = 0.9f, KNEE = 45;

float apart(const float *a, const float *b) {
    const float x = a[0] - b[0], y = a[1] - b[1];
    return sqrtf(x * x + y * y);
}
// So many lines, if they are left; who asks for a shot's line too, which counts itself, says how many of them are others.
bool look(Game &g, int lines, int others) {
    if (g.battle.looks < lines || g.battle.rays - g.battle.cast + uint32_t(lines) > RAYS_MOST) return false;
    g.battle.looks -= lines, g.battle.rays += uint32_t(others);
    return true;
}
float tenths(Game &g, const uint8_t *of) { return (float(of[0]) + float(of[1] - of[0]) * chance(g.battle)) / 10; }
const story::Manner &manner(const Game &g, Form who) { return story::table<story::Manner>(g.story.file, story::MANNERS)[g.story.index(g.story.base_of(who))]; }

bool lives(const Game &g, Form who) { return !(g.story.placed_now(who).flags & (story::DEAD | story::ASLEEP)); }
// Fights the same enemy, or at least not this one.
bool comrade(const Game &g, const Walker &w, const Foe &f, const Walker &v) {
    return v.who && v.who != w.who && v.who != f.enemy && lives(g, v.who) && g.story.person(v.who)->enemy != w.who && !g.story.likes(w.who, v.who, story::ENEMY);
}

// Somebody of one's own stands at this place, or is on the way there.
bool taken(const Game &g, const Walker &w, const Foe &f, const float *at) {
    const float least = f.strike > LONG ? CROWDED : APART;
    for (const Walker &v : g.people.list) {
        if (!comrade(g, w, f, v)) continue;
        const Foe &o = g.battle.foes[&v - g.people.list];
        if (apart(v.body.feet, at) < least || (o.post != Foe::FREE && (apart(o.spot, at) < least || apart(o.peek, at) < least))) return true;
    }
    return f.enemy != player(g) && apart(g.me.feet, at) < least;
}

// The place on the map beside `at`; false: there is none, or it is on another floor.
bool on_map(Game &g, const Walker &w, const float *at, float *on) {
    return ways_tile(g.ways, at, 40, WAYS_NONE, on) >= 0 && fabsf(on[2] - w.body.feet[2]) < LEVEL && ground(g, on);
}
bool walks_straight(const Game &g, const float *a, const float *b) {
    const float from[3] = {a[0], a[1], a[2] + KNEE}, to[3] = {b[0], b[1], b[2] + KNEE};
    return free_way(g, from, to, 0);
}

// One step along a line that was looked at before.
bool reaches(Game &g, Walker &w, Foe &f, const float *to, bool straight, float dt) {
    if (apart(to, w.body.feet) < 16) return true;
    const Walk how = people_walk(g, w, to, 14, true, dt, straight);
    if (how == Walk::GOES) return false;
    if (how == Walk::STUCK) f.post = Foe::FREE, w.stuck = 0;
    return true;
}

// On the way to its post it stops for a shot when it has not shot for a while and the line is free (law 11.41).
bool halts(Game &g, const Walker &w, Foe &f, const float *at, float high, float dt) {
    f.asks = fmaxf(f.asks - dt, 0.0f);
    if (f.halts > 0) {
        f.halts -= dt;
        if (f.sees && f.loaded && (f.burst || f.strike > SILENT)) return true;
        f.halts = 0;
        return false;
    }
    if (!f.sees || !f.loaded || f.reload > 0 || f.strike < SILENT || f.asks > 0 || g.battle.rays - g.battle.cast + 4 > RAYS_MOST || !look(g, 1, 0)) return false;
    f.asks = 0.3f;
    if (stand_aims(g, w, f, at, high) != Blocked::NO) return false;
    f.halts = 1.5f;
    return true;
}

// To one side and the other, near and far, then ahead and back, until the shot is free from there.
void look_aside(Game &g, const Walker &w, Foe &f, const float *at, float high) {
    static const float FAR[SIDES] = {230, 230, 150, 150, 160, 160, 160, 160, 90, 90, 0, 0}, AHEAD[SIDES] = {0, 0, 0, 0, 160, 160, -160, -160, 0, 0, 150, -150};
    if (!look(g, 2, 1)) return;
    const float *me = w.body.feet, x = at[0] - me[0], y = at[1] - me[1], n = fmaxf(sqrtf(x * x + y * y), 1.0f);
    const float side = ((f.tries & 1) != 0) == f.left ? FAR[f.tries] : -FAR[f.tries], ahead = AHEAD[f.tries];
    const float to[3] = {me[0] + (x * ahead - y * side) / n, me[1] + (y * ahead + x * side) / n, me[2]};
    float on[3];
    if ((ahead <= 0 || n > ahead + TOO_NEAR) && on_map(g, w, to, on) && !taken(g, w, f, on) && walks_straight(g, me, on) && stand_line(g, w, f, on, at, high) == Blocked::NO) {
        memcpy(f.spot, on, sizeof on), memcpy(f.peek, on, sizeof on);
        f.post = Foe::ASIDE, f.stays = 2.5f, f.wants = Foe::NOTHING, f.left = !f.left;
        return;
    }
    if (++f.tries < SIDES) return;
    if (f.wants == Foe::LINE) f.nears = 0.8f; // no place beside: from nearer it may be free
    f.wants = Foe::NOTHING;
}

// Places round about, the nearest first, until the enemy does not see one, but does one beside it.
void look_for_cover(Game &g, const Walker &w, Foe &f, const float *at) {
    const float *me = w.body.feet, tall = w.file->height;
    const Walker *other = people_find(g, f.enemy);
    const float eye[3] = {at[0], at[1], at[2] + (other ? other->file->height * EYE : player_height(g.me) * EYE)};
    float on[3];
    if (!f.hides) {
        const float turn = f.turn + float(f.tries) * 2.39996f, far = 55 * sqrtf(float(f.tries)), to[3] = {me[0] + cosf(turn) * far, me[1] + sinf(turn) * far, me[2]};
        if (far > COVER_FAR || f.tries >= COVERS) {
            f.wants = f.stood > 0 ? Foe::STEP : Foe::NOTHING, f.tries = 0, f.none = 6; // there is none
            return;
        }
        if (!on_map(g, w, to, on) || apart(on, at) < TOO_NEAR + 100 || taken(g, w, f, on)) {
            ++f.tries;
            return;
        }
        if (!look(g, 2, 2)) return;
        const float chest[3] = {on[0], on[1], on[2] + tall * CHEST}, head[3] = {on[0], on[1], on[2] + tall};
        if (free_way(g, eye, chest, 0) || free_way(g, eye, head, 0)) {
            ++f.tries;
            return;
        }
        memcpy(f.spot, on, sizeof on);
        f.hides = 1;
        return;
    }
    static const float BESIDE[4] = {75, -75, 125, -125};
    const float x = at[0] - f.spot[0], y = at[1] - f.spot[1], n = fmaxf(sqrtf(x * x + y * y), 1.0f), side = BESIDE[f.hides - 1];
    const float to[3] = {f.spot[0] - y / n * side, f.spot[1] + x / n * side, f.spot[2]};
    if (on_map(g, w, to, on) && !taken(g, w, f, on)) {
        if (!look(g, 2, 2)) return;
        const float muzzle[3] = {on[0], on[1], on[2] + tall * MUZZLE};
        if (free_way(g, eye, muzzle, 0) && walks_straight(g, f.spot, on)) {
            memcpy(f.peek, on, sizeof on);
            f.post = Foe::HIDES, f.there = false, f.wants = Foe::NOTHING, f.hides = 0;
            f.stays = 6;
            return;
        }
    }
    if (++f.hides > 4) f.hides = 0, ++f.tries;
}

} // namespace

void muzzle_of(const Walker &w, const float *feet, const float *at, float *out) {
    const float x = at[0] - feet[0], y = at[1] - feet[1], n = fmaxf(sqrtf(x * x + y * y), 1.0f);
    out[0] = feet[0] + x / n * 14, out[1] = feet[1] + y / n * 14, out[2] = feet[2] + w.file->height * MUZZLE;
}

Blocked stand_line(Game &g, const Walker &w, const Foe &f, const float *feet, const float *at, float high) {
    float from[3];
    muzzle_of(w, feet, at, from);
    float dir[3] = {at[0] - from[0], at[1] - from[1], at[2] + high - from[2]};
    const float far = sqrtf(dot(dir, dir));
    if (far < 30) return Blocked::NO;
    for (float &d : dir) d /= far;
    const Struck s = strike(g, from, dir, far - 12, w.who, f.strike > LONG ? NARROW : FRIEND_NEAR);
    if (s.what == Struck::NOTHING || s.form == f.enemy) return Blocked::NO;
    if (s.what != Struck::PERSON) return far - s.distance > 20 ? Blocked::WALL : Blocked::NO;
    if (s.form == player(g)) return g.story.likes(w.who, s.form, story::ENEMY) ? Blocked::NO : Blocked::FRIEND;
    const Walker *v = people_find(g, s.form);
    if (v && comrade(g, w, f, *v)) return Blocked::FRIEND;
    // Beside somebody else it goes past, and there may be a friend behind them.
    if (g.battle.rays - g.battle.cast >= RAYS_MOST) return Blocked::FRIEND; // not known in this step
    const Struck t = strike(g, from, dir, far - 12, w.who, 8);
    if (t.what == Struck::ROOM || t.what == Struck::THING) return far - t.distance > 20 ? Blocked::WALL : Blocked::NO;
    v = t.what == Struck::PERSON && t.form != f.enemy ? people_find(g, t.form) : nullptr;
    return v && comrade(g, w, f, *v) ? Blocked::FRIEND : Blocked::NO;
}

Blocked stand_aims(Game &g, const Walker &w, const Foe &f, const float *at, float &high) {
    const Blocked by = stand_line(g, w, f, w.body.feet, at, high);
    if (by != Blocked::WALL || stand_line(g, w, f, w.body.feet, at, high * HEAD) != Blocked::NO) return by;
    high *= HEAD;
    return Blocked::NO;
}

void stand_blocked(Foe &f) {
    if (f.post != Foe::FREE) f.post = Foe::FREE;
    if (f.wants != Foe::LINE) f.wants = Foe::LINE, f.tries = 0, f.hides = 0;
}

// Looks for cover, if there may be some and this one uses it, else for a step aside.
void stand_moves_on(Game &g, const Walker &w, Foe &f, bool aside) {
    if (f.post != Foe::FREE || f.wants != Foe::NOTHING) return;
    const story::Manner &m = manner(g, w.who);
    f.wants = f.none <= 0 && chance(g.battle) * 100 < float(m.cover) ? Foe::COVER : aside ? Foe::STEP : Foe::NOTHING;
    f.tries = 0, f.hides = 0, f.turn = chance(g.battle) * 6.2832f;
}

bool stand_step(Game &g, Walker &w, Foe &f, const float *at, float high, float dt) {
    f.none = fmaxf(f.none - dt, 0.0f), f.nears = fmaxf(f.nears - dt, 0.0f);
    const story::Manner &m = manner(g, w.who);
    switch (f.post) {
    case Foe::FREE:
        if (f.wants == Foe::COVER)
            for (int i = 0; i < 3 && f.wants == Foe::COVER; ++i) look_for_cover(g, w, f, at);
        else if (f.wants != Foe::NOTHING) look_aside(g, w, f, at, high);
        return false;
    case Foe::ASIDE:
        if (halts(g, w, f, at, high, dt)) return false;
        if (!reaches(g, w, f, f.spot, true, dt) && (f.stays -= dt) > 0) return true;
        f.post = Foe::FREE;
        return false;
    case Foe::HIDES:
        if (apart(at, w.body.feet) < TOO_NEAR) break;
        if (!f.there) {
            if (halts(g, w, f, at, high, dt)) return false;
            f.stays -= dt;
            if (!reaches(g, w, f, f.spot, f.back, dt)) {
                if (f.stays <= 0) break;
                return true;
            }
            if (f.post != Foe::HIDES) return false;
            f.there = true, f.seen = 0, f.stays = tenths(g, m.hides);
        }
        minds_face(w, at, dt);
        // It is no cover when the other sees one there.
        f.seen = f.sees ? f.seen + dt : 0;
        if (f.seen > 0.5f) {
            f.none = 4;
            break;
        }
        f.stays -= dt;
        if (f.stays <= 0 && f.reload <= 0 && f.loaded) f.post = Foe::PEEKS, f.there = false, f.stays = 2;
        return true;
    case Foe::PEEKS:
        if (apart(at, w.body.feet) < TOO_NEAR) break;
        f.stays -= dt;
        if (!f.there) {
            if (!reaches(g, w, f, f.peek, true, dt)) {
                if (f.stays <= 0) break;
                return true;
            }
            if (f.post != Foe::PEEKS) return false;
            f.there = true, f.stays = fmaxf(tenths(g, m.fires), 1.0f), f.seen = 0;
        }
        if ((f.seen = f.sees ? 0 : f.seen + dt) > 1) break; // nobody is there any more
        if (f.stays <= 0 || !f.loaded) {
            f.post = Foe::HIDES, f.there = false, f.back = true, f.stays = 2;
            return true;
        }
        return false;
    }
    f.post = Foe::FREE, f.back = false;
    return false;
}

} // namespace play
