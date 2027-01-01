// What is thrown: how it flies, bounces, rolls, waits and is taken up again; and what a blast does. Which weapon does what is in the
// table THROWS; how it moves and whom a blast reaches follows what NVForever measured.
#include "limbs.h"
#include "play.h"
#include "ray.h"

#include <math.h>
#include <string.h>

namespace play {

using story::Form;
using story::Throw;

namespace {

constexpr float STEP = 1.0f / 30; // seconds; longer ones are cut: between two of them the way is straight
constexpr float OFF = 0.5f, STICKS_OUT = 4;   // units from a surface
constexpr float AHEAD = 2;                    // units looked at past the end of a step
constexpr float LEVEL = 0.7f, RESTS = 40;     // how upright the normal of a ground is; below this speed it lies
constexpr float CLATTERS = 80, NO_WAY = 1e-4f; // above this speed one hears it; a shorter way is none
constexpr float LIFT = 16;                    // a blast looks out from so far above, too
constexpr float LASTS = 60;                   // seconds until something that never came down is gone
constexpr int SURFACES = 4;                   // that it meets in one step
constexpr float REACH = 150, BESIDE = 14;     // to take something up: from the head, and beside the middle of the picture

const float *settings(const Game &g) { return story::table<float>(g.story.file, story::SETTINGS); }
bool dead(const Game &g, Form who) { return g.story.placed_now(who).flags & story::DEAD; }

bool outdoors(const Game &g) {
    const Form at = g.story.state->place;
    return g.story.is(at, story::Kind::PLACE) && story::table<story::Place>(g.story.file, story::PLACES)[g.story.index(at)].world;
}

// Up to the end of the land that is loaded, where the wall is; `ground` ends a little before it.
bool loaded(const Game &g, const float *at) { return !g.land || land_beyond(g.land->file, g.land->now, at) <= g.land->file->reach; }

// It is the player's again, if it was; else it is gone.
void give_back(Game &g, Flying &f) {
    const Form item = f.item;
    f.item = 0;
    if (f.by == player(g) && leaves_hand(*g.story.weapon(item))) g.story.give(f.by, item, 1);
}

// Whether something would stand so near to a surface, `past` beyond its place on the way, that rounding decides on which side it is.
bool too_near(float past, const float *dir, const float *normal) { return past * fabsf(dot(dir, normal)) < 0.02f; }

// From where it was, `at`, to a little off the surface that it met; it stays where it was when something else is close there, for a corner may
// be narrower than that. So each place that it comes to is reached on a free line from the one before.
void off(const Game &g, const float *point, const float *normal, float far, float *at) {
    float to[3];
    for (int k = 0; k < 3; ++k) to[k] = point[k] + normal[k] * far - at[k];
    const float all = sqrtf(dot(to, to));
    if (all < 1e-4f) return;
    for (float &v : to) v /= all;
    RayHit hit;
    if (ray_room(g.room, at, to, all + AHEAD, hit) && too_near(hit.distance - all, to, hit.normal)) return;
    for (int k = 0; k < 3; ++k) at[k] += to[k] * all;
}

// What it meets on its way; the land ends in a wall where nothing is loaded.
Struck meets(Game &g, const Flying &f, const Throw &t, const float *dir, float step) {
    const float far = step + AHEAD;
    const bool sticks = t.way == story::THROW_HITS;
    Struck s = strike(g, f.at, dir, far, f.by, sticks && f.by == player(g) ? 3.0f : 0.0f, sticks);
    if (s.what == Struck::NOTHING && s.distance < far) {
        const float flat = fmaxf(sqrtf(dir[0] * dir[0] + dir[1] * dir[1]), 1e-3f);
        s.what = Struck::ROOM, s.normal[0] = -dir[0] / flat, s.normal[1] = -dir[1] / flat, s.normal[2] = 0;
    }
    if (!too_near(s.distance - step, dir, s.normal)) s.what = Struck::NOTHING;
    return s;
}

// It hits like a shot. It stays in who was hit, or sticks where it came to.
void sticks(Game &g, Flying &f, const Throw &t, const Struck &s, const float *dir) {
    const Flying was = f;
    const bool kept = t.flags & story::THROW_KEPT;
    if (s.what == Struck::PERSON || !kept) f.item = 0;
    else {
        f.state = Flying::LIES;
        off(g, s.at, s.normal, STICKS_OUT, f.at);
        memcpy(f.speed, dir, sizeof f.speed);
    }
    if (s.what == Struck::PERSON && kept) g.story.give(s.form, was.item, 1);
    strike_hits(g, s, was.by, *g.story.weapon(was.item), nullptr);
}

void lies(Flying &f) { f.state = Flying::LIES, f.speed[0] = f.speed[1] = f.speed[2] = 0; }

float length(const float *v) { return sqrtf(dot(v, v)); }
void scale(float *v, float times) {
    for (int k = 0; k < 3; ++k) v[k] *= times;
}
void add(float *v, const float *more, float times) {
    for (int k = 0; k < 3; ++k) v[k] += more[k] * times;
}

void bounces(Flying &f, const float *normal, float keeps) {
    add(f.speed, normal, -2 * dot(f.speed, normal));
    scale(f.speed, keeps);
    if (length(f.speed) < RESTS) lies(f);
}

// Of what runs along the surface the share `along` is left, and of what runs into it `back` comes out again.
void deflects(float *speed, const float *normal, float along, float back) {
    const float out = dot(speed, normal);
    add(speed, normal, -out);
    scale(speed, along);
    add(speed, normal, out < 0 ? -out * back : out);
}

// The speed and the rest of the way go on along the surface; false when it came to lie.
bool rolls_on(const float *set, Flying &f, const Struck &s, float step, float *way) {
    const float along = f.state == Flying::ROLLS ? 1 : set[story::THROW_ALONG]; // asked before this surface makes it roll
    deflects(f.speed, s.normal, along, set[story::THROW_INTO]);
    if (s.normal[2] >= LEVEL) f.state = Flying::ROLLS;
    add(way, s.normal, -fminf(dot(way, s.normal), 0));
    scale(way, along * fmaxf(1 - s.distance / step, 0));
    if (f.state != Flying::ROLLS || length(f.speed) >= RESTS) return true;
    lies(f);
    return false;
}

// One step of the flight.
void goes(Game &g, Flying &f, const Throw &t, float dt) {
    const float *set = settings(g), gravity = t.falls * set[story::THROW_FALLS];
    float came = length(f.speed); // for the sound: without what gravity adds in this step
    if (f.state == Flying::ROLLS && came > 0) scale(f.speed, fmaxf(came - set[story::THROW_SLOWS] * dt, 0) / came);
    float way[3] = {f.speed[0] * dt, f.speed[1] * dt, (f.speed[2] - 0.5f * gravity * dt) * dt};
    f.speed[2] -= gravity * dt;
    for (int met = 0; met < SURFACES; ++met) {
        const float step = length(way);
        if (step < NO_WAY) return;
        const float dir[3] = {way[0] / step, way[1] / step, way[2] / step};
        const Struck s = meets(g, f, t, dir, step);
        if (s.what == Struck::NOTHING) return add(f.at, way, 1);
        if (t.way == story::THROW_HITS) return sticks(g, f, t, s, dir);
        off(g, s.at, s.normal, OFF, f.at);
        if (t.way == story::THROW_BURSTS) {
            const Form item = f.item;
            f.item = 0;
            return blast_at(g, item, f.by, s.at, s.normal);
        }
        if (f.state == Flying::FLIES && came > CLATTERS) happens(g, Cue::HITS, number_of(g, f.item), f.at, 0, s.normal);
        if (t.way != story::THROW_ROLLS) return bounces(f, s.normal, set[story::THROW_BOUNCES] * t.jumps);
        if (!rolls_on(set, f, s, step, way)) return;
        came = length(f.speed);
    }
}

// Somebody has come too near to what waits.
void feels(Game &g, Flying &f, const Throw &t) {
    const float *set = settings(g), near = float(t.near) * (outdoors(g) ? set[story::MINE_OUTDOORS] : 1.0f);
    const story::Item *item = g.story.item(f.item);
    const auto by = [&](Form who, const float *feet, float high, bool creature) {
        const float to[3] = {feet[0] - f.at[0], feet[1] - f.at[1], feet[2] + high * 0.5f - f.at[2]};
        if (dot(to, to) > near * near) return;
        f.lit = true, f.left = fuse_of(set, t.fuse, item && item->skill ? g.story.value(who, item->skill) : 0, who == player(g), creature);
    };
    const bool mine = f.by == player(g);
    if (!mine && !g.dying) by(player(g), g.me.feet, player_height(g.me), false);
    for (const Walker &w : g.people.list)
        if (!f.lit && w.who && w.who != f.by && g.story.visible(w.who) && !(g.story.placed_now(w.who).flags & (story::DEAD | (mine ? story::MATE : 0)))) by(w.who, w.body.feet, w.file->height, is_creature(g, w.who));
}

// How far a body is, at its nearest, and whether the blast reaches it.
struct Blast {
    const float *middle;
    float from[2][3];
    int looks; // of `from`
};
bool reaches(const Game &g, const Blast &b, const float *feet, float high) {
    for (float part = 0.25f; part < 1; part += 0.3f)
        for (int i = 0; i < b.looks; ++i) {
            const float to[3] = {feet[0], feet[1], feet[2] + high * part};
            if (free_way(g, b.from[i], to, 0)) return true;
        }
    return false;
}
float far_from(const float *at, const float *feet, float yaw, const float *low, const float *high) {
    const float c = cosf(yaw), s = sinf(yaw), x = at[0] - feet[0], y = at[1] - feet[1], own[3] = {c * x + s * y, c * y - s * x, at[2] - feet[2]};
    float sum = 0;
    for (int k = 0; k < 3; ++k) {
        const float off = fmaxf(fmaxf(low[k] - own[k], own[k] - high[k]), 0.0f);
        sum += off * off;
    }
    return sqrtf(sum);
}

void harms(Game &g, Form item, Form by, Form who, float far, const Throw &t, const float *at) {
    story::Story &st = g.story;
    const Form me = player(g);
    Odds odds;
    if (by == me) odds.damage = st.odds(story::POINT_DAMAGE, item), odds.cut = st.odds(story::POINT_THRESHOLD_ATK, item, who).plus;
    if (who == me) odds.threshold = st.odds(story::POINT_THRESHOLD, item);
    float threshold, resistance;
    st.protection(who, threshold, resistance);
    const float health = blast_hurt(settings(g), t.damage, t.radius, far, odds, threshold, resistance) * (who == me ? aiming_borne(g) : 1.0f) * level_of(g, by, who);
    if (health <= 0) return;
    if (by == me && who != me) ++g.battle.hits, g.battle.met = who;
    if (who == me) hurt_from(g, at);
    const Walker *wk = who == me ? nullptr : people_find(g, who);
    const float *feet = wk ? wk->body.feet : g.me.feet, up = feet[2] + 45.0f - at[2], dx = feet[0] - at[0], dy = feet[1] - at[1], len = fmaxf(sqrtf(dx * dx + dy * dy + up * up), 1.0f);
    LimbHit after{who, by, item, 0xff, NO_PART, 0, false, false, false, true, false, health, st.value(who, story::HEALTH), {feet[0], feet[1], feet[2] + 45.0f}, {dx / len, dy / len, up / len}};
    g.battle.limb = after;
    g.sever.death_pending = 1;
    g.sever.death_handled = 0;
    st.hurt(who, health, by, item);
    if (who == me) worn_told(g, st.armour_struck(me, health, threshold, story::COVERS_HEAD | story::COVERS_BODY), true);
    if (by == me && who != me) hit_target(g, who);
    minds_struck(g, who, by, health);
    const uint8_t before_broken = st.broken(who);
    limbs_blast(g, who, health);
    const uint8_t newly_broken = uint8_t(st.broken(who) & ~before_broken);
    if (by == me && who != me && newly_broken) battle_set_limbs(g.battle, newly_broken);
    after.dies = dead(g, who);
    if (after.dies && who != me) {
        if (wk) {
            const float f = fminf(fmaxf(float(t.force) * 2.5f, 120.0f), 260.0f) * (1.0f - fminf(far / fmaxf(t.radius, 1.0f), 1.0f) * 0.5f);
            const float pvel[3] = {after.way[0] * f, after.way[1] * f, after.way[2] * f + 60.0f};
            // Up as well, and higher than the game has it: near the middle by about a metre with the weakest, and half as high again with
            // the strongest; hardly at the edge.
            people_push_death(g, who, at, pvel, (270.0f + 0.2f * fminf(float(t.force), 400.0f)) * (1.0f - 0.6f * fminf(far / fmaxf(t.radius, 1.0f), 1.0f)));
        }
    }
    limb_after(g, after);
}

} // namespace

bool lob(float speed, float falls, float far, float up, float &slope) {
    if (falls <= 0 || far < 1e-3f) return slope = far < 1e-3f ? 0 : up / far, true;
    const float v2 = speed * speed, left = v2 * v2 - falls * (falls * far * far + 2 * up * v2);
    if (left < 0) return false;
    slope = (v2 - sqrtf(left)) / (falls * far);
    return true;
}

bool blast_throw(Game &g, Form item, Form by, const float from[3], const float dir[3], float speed) {
    const Throw *t = g.story.thrown(item);
    Flying *f = g.battle.flying;
    while (f < g.battle.flying + FLYING && f->item) ++f;
    if (!t || f == g.battle.flying + FLYING) return false;
    *f = {item, by, Flying::FLIES, t->fuse > 0 && (t->way == story::THROW_ROLLS || t->way == story::THROW_JUMPS), t->fuse, {from[0], from[1], from[2]}, {dir[0] * speed, dir[1] * speed, dir[2] * speed}, 0, 0};
    return true;
}

void blast_step(Game &g, float dt) {
    for (Flying &f : g.battle.flying) {
        const Throw *t = f.item ? g.story.thrown(f.item) : nullptr;
        if (t && (f.lit || f.state != Flying::LIES) && !loaded(g, f.at)) {
            // The land under it is no longer there, and nobody is.
            if (!f.lit) give_back(g, f);
            else if ((f.left -= dt) <= 0) f.item = 0, ++g.battle.blasts;
            continue;
        }
        for (float left = dt; t && f.item && left > 0 && loaded(g, f.at);) {
            float now = fminf(left, STEP);
            if (f.lit) now = fminf(now, f.left);
            left -= now;
            if (f.state != Flying::LIES) {
                f.age += now;
                f.turn += now * (f.state == Flying::ROLLS ? 0.05f : 0.015f) * sqrtf(dot(f.speed, f.speed));
                goes(g, f, *t, now);
                if (f.item && !f.lit && f.age > LASTS) give_back(g, f);
            } else if (t->way == story::THROW_WAITS && !f.lit) feels(g, f, *t);
            if (f.item && f.lit && (f.left -= now) <= 1e-5f) {
                const Flying was = f;
                f.item = 0;
                blast_at(g, was.item, was.by, was.at, nullptr);
            }
        }
    }
}

void blast_at(Game &g, Form item, Form by, const float at[3], const float normal[3]) {
    const Throw *t = g.story.thrown(item);
    if (!t) return;
    ++g.battle.blasts;
    static const float up[3] = {0, 0, 1}, none[3] = {};
    const float middle[3] = {at[0], at[1], at[2]}, radius = t->radius;
    sparks(g, Spark::EMBER, middle, none, 1, 0, 0.16f, fminf(radius * 0.2f, 130.0f), 60);
    sparks(g, Spark::EMBER, middle, up, 12, 230, 0.6f, 4, 0);
    sparks(g, Spark::SMOKE, middle, up, 8, 60, 1.6f, 28, 50);
    fireball_at(g.battle, middle, t->damage);
    happens(g, Cue::BURSTS, number_of(g, item), middle);
    minds_hear(g, middle, loudness(settings(g), uint8_t(t->sound)), by);

    Blast b{middle, {}, 1};
    // It looks out from a little off the surface that it burst on, and from LIFT above that too, over a kerb, when nothing is in between.
    for (float (&from)[3] : b.from) memcpy(from, middle, sizeof from), add(from, normal ? normal : none, OFF);
    b.from[1][2] += LIFT;
    if (free_way(g, b.from[0], b.from[1], 0)) b.looks = 2;
    // Who is hurt may fall, or call somebody: all are looked for before anybody is.
    float far[PEOPLE], mine = -1;
    for (uint32_t i = 0; i < PEOPLE; ++i) {
        const Walker &w = g.people.list[i];
        far[i] = -1;
        if (!w.who || !g.story.visible(w.who) || dead(g, w.who)) continue;
        float low[3] = {-15, -15, 0}, high[3] = {15, 15, w.file->height}, feet[4]; // and the turn, as they are seen
        people_seen(w, feet);
        people_box(w, low, high);
        const float d = far_from(middle, feet, feet[3], low, high);
        if (d < radius && reaches(g, b, feet, w.sits || w.down > 0.5f ? high[2] : w.file->height)) far[i] = d;
    }
    const float tall = player_height(g.me), low[3] = {-15, -15, 0}, high[3] = {15, 15, tall}, d = far_from(middle, g.me.feet, 0, low, high);
    if (!(g.dying > 0) && radius > 0.0f) shake_blast(g.shake, 1.0f - d / (radius * 2.5f));
    if (d < radius && !(g.dying > 0) && reaches(g, b, g.me.feet, tall)) mine = d;
    for (uint32_t i = 0; i < PEOPLE; ++i)
        if (far[i] >= 0) harms(g, item, by, g.people.list[i].who, far[i], *t, middle);
    if (mine >= 0) harms(g, item, by, player(g), mine, *t, middle);

    // Loose things fly off.
    const story::Placed *all = story::table<story::Placed>(g.story.file, story::PLACED);
    for (int i = 0; i < g.here_count; ++i) {
        const story::Placed &p = all[g.here[i]];
        if (p.type != story::PLACED_ITEM || !g.story.visible(p.form)) continue;
        const float *there = g.story.placed[g.here[i]].at, to[3] = {there[0] - middle[0], there[1] - middle[1], there[2] + 2 - middle[2]}, away = sqrtf(dot(to, to));
        if (away >= radius || !free_way(g, b.from[b.looks - 1], there, 4)) continue;
        const float how = float(t->force) * 3 * (1 - away / radius) / fmaxf(away, 1.0f);
        const float speed[3] = {to[0] * how, to[1] * how, to[2] * how + 90};
        fling(g, p.form, speed);
    }
}

bool blast_waits(const Game &g) {
    for (const Flying &f : g.battle.flying)
        if (f.item && (f.lit || f.state != Flying::LIES)) return true;
    return false;
}

Flying *blast_look(Game &g) {
    float eye[3], head[3];
    eye_of(g, eye);
    head_of(g, head);
    const float c = cosf(g.me.pitch), ahead[3] = {cosf(g.me.yaw) * c, sinf(g.me.yaw) * c, sinf(g.me.pitch)};
    Flying *best = nullptr;
    float least = 1;
    for (Flying &f : g.battle.flying) {
        if (!f.item || f.by != player(g) || f.lit || f.state != Flying::LIES) continue;
        const float to[3] = {f.at[0] - eye[0], f.at[1] - eye[1], f.at[2] - eye[2]}, from[3] = {f.at[0] - head[0], f.at[1] - head[1], f.at[2] - head[2]};
        const float along = dot(to, ahead), off = sqrtf(fmaxf(dot(to, to) - along * along, 0.0f)) / BESIDE;
        if (along <= 0 || dot(from, from) > REACH * REACH || off >= least || !free_way(g, eye, f.at, 6)) continue;
        best = &f, least = off;
    }
    return best;
}

void blast_leave(Game &g) {
    for (Flying &f : g.battle.flying) {
        if (!f.item) continue;
        const Throw *t = g.story.thrown(f.item);
        const bool goes_off = f.lit || (f.state != Flying::LIES && t && t->way != story::THROW_WAITS && !(t->flags & story::THROW_KEPT));
        if (goes_off) f.item = 0, ++g.battle.blasts; // behind the player, where nobody is
        else give_back(g, f);
    }
}

void blast_keep(const Game &g, story::State &copy) {
    const Form me = player(g);
    for (const Flying &f : g.battle.flying) {
        if (!f.item || f.by != me || !leaves_hand(*g.story.weapon(f.item))) continue;
        int i = 0;
        while (i < copy.held && !(copy.item[i].who == me && copy.item[i].item == f.item)) ++i;
        if (i == copy.held && copy.held == story::HELD_MAX) continue;
        if (i == copy.held) copy.item[copy.held++] = {me, f.item, 0, 0, 0};
        ++copy.item[i].count;
    }
}

void blast_show(const Game &g, Scene &out) {
    if (!g.models) return;
    for (const Flying &f : g.battle.flying) {
        const uint16_t part = f.item ? g.story.weapon(f.item)->part : story::NO_BODY;
        if (part >= g.models->parts || out.thing_count >= MAX_THINGS) continue;
        ::Placed &p = out.things[out.thing_count++];
        p.part = part;
        const Throw *t = g.story.thrown(f.item);
        const float fast = sqrtf(dot(f.speed, f.speed));
        float (&axis)[3][3] = p.frame.axis;
        if (t && t->way == story::THROW_HITS && fast > 0) { // its length, y, points ahead
            for (int k = 0; k < 3; ++k) axis[1][k] = f.speed[k] / fast;
            const float flat = fmaxf(sqrtf(axis[1][0] * axis[1][0] + axis[1][1] * axis[1][1]), 1e-3f);
            axis[0][0] = axis[1][1] / flat, axis[0][1] = -axis[1][0] / flat, axis[0][2] = 0;
            axis[2][0] = axis[0][1] * axis[1][2], axis[2][1] = -axis[0][0] * axis[1][2], axis[2][2] = axis[0][0] * axis[1][1] - axis[0][1] * axis[1][0];
        } else {
            const float turn[3] = {f.turn, 0, f.turn * 0.3f};
            p.frame = standing(f.at, turn);
        }
        memcpy(p.frame.at, f.at, sizeof f.at);
        light(g.glow, f.at, p.tint);
    }
}

} // namespace play
