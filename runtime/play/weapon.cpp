// The player's weapon: drawn and put away, shot, loaded, swung; and what is seen of it and of what flies about.
#include "hands.h"
#include "limbs.h"
#include "play.h"
#include "aiming.h"
#include "menu.h"

#include <math.h>
#include <string.h>

namespace play {

using story::Form;

namespace {

constexpr float DRAW = 0.35f, HOLD = 0.45f, AIM = 0.18f, KEEPS = 0.2f, GUARD = 0.12f; // seconds; KEEPS: a press while it cannot shoot yet
constexpr float LOWERS = 0.25f; // seconds that arms take a weapon down for, to load it, and up again
constexpr float FAR = 2000; // units: what is thrown goes to what lies under the cross, or so far away
constexpr uint16_t NO_FIGHTING = 4;                                    // story::Player::held_controls

float toward(float v, float to, float by) { return v < to ? fminf(v + by, to) : fmaxf(v - by, to); }

const float *settings(const Game &g) { return story::table<float>(g.story.file, story::SETTINGS); }

int spare(const Game &g) { return g.story.count_of(player(g), g.battle.arms.rounds); }

// What is in the weapon, as the story keeps it.
void fill(Game &g, int loaded) {
    g.battle.arms.loaded = loaded;
    if (story::Held *h = g.story.held_by(player(g), g.battle.arms.item)) h->loaded = uint8_t(loaded < 254 ? loaded + 1 : 255);
}

void load(Game &g) {
    Arms &a = g.battle.arms;
    const story::Item *item = g.story.item(a.item);
    a.rounds = g.story.rounds_of(player(g), a.item);
    const int all = a.rounds ? spare(g) : 0, most = item && item->rounds ? item->rounds : 1;
    fill(g, all < most ? all : most);
}

// Another weapon comes into the hand, with what was in it when it was put away.
void take(Game &g, Form item) {
    Arms &a = g.battle.arms;
    a.item = item;
    const story::Held *h = g.story.held_by(player(g), item);
    if (!h || !h->loaded) return load(g);
    a.rounds = g.story.rounds_of(player(g), item);
    const int all = a.rounds ? spare(g) : 0;
    fill(g, h->loaded - 1 < all ? h->loaded - 1 : all);
}

// How fast hands are with a weapon; 1 for an agility of 5.
float quick(const Game &g) { return 0.5f + 0.1f * g.story.value(player(g), story::AGILITY); }
// `rate`: times as often or as fast as the weapon alone; perks change it.
float rate_of(const Game &g, story::Point point, Form weapon) {
    const story::Change c = g.story.odds(point, weapon);
    const float rate = c.times + c.plus;
    return rate > 0 ? rate : 1;
}

float reload_takes(const Game &g, Form weapon) { return g.story.weapon(weapon)->reload / (quick(g) * rate_of(g, story::POINT_RELOAD, weapon)); }

void reload(Game &g) {
    Arms &a = g.battle.arms;
    const story::Item *item = g.story.item(a.item);
    if (a.reload > 0 || !item || !item->ammo) return;
    const Form fits = g.story.rounds_of(player(g), a.item);
    if (!fits || (fits == a.rounds && (a.loaded >= item->rounds || a.loaded >= spare(g)))) return;
    a.reload = reload_takes(g, a.item);
    happens(g, Cue::RELOADS, number_of(g, a.item), nullptr);
}

// The weapon of another place, as the cross of buttons to the right and left asks for (24.16).
void change(Game &g, int way) {
    Quick &q = g.menus.quick;
    const Form worn = g.story.wields(player(g));
    const int to = quick_goes(q, g.story, worn, way);
    if (to < 0) {
        bool chose = false;
        for (const Form w : q.weapon) chose |= w != 0;
        return menus_refuse(g.menus, g.story, chose ? TOLD_NONE_USABLE : TOLD_NO_PLACES);
    }
    q.last = uint8_t(to);
    if (q.weapon[to] != worn) g.story.use(q.weapon[to]);
}

// What the player chose for up, and never anything else (24.17).
void take_aid(Game &g) {
    const Form aid = g.menus.quick.aid;
    if (!aid) return menus_refuse(g.menus, g.story, TOLD_NO_AID);
    switch (menus_up(g.story, aid)) {
    case Up::TAKES: g.story.use(aid); break;
    case Up::WELL: break;
    case Up::NONE_LEFT: return menus_refuse(g.menus, g.story, TOLD_NONE_LEFT);
    case Up::LAST: return menus_refuse(g.menus, g.story, TOLD_LAST_ONE);
    case Up::TOO_MANY: return menus_refuse(g.menus, g.story, TOLD_TOO_MANY);
    }
}

// Somebody hurt who has something to take and never chose hears once that one can.
void tell_aid(Game &g) {
    Quick &q = g.menus.quick;
    const story::State &s = *g.story.state;
    const Form me = player(g);
    if (q.aid || q.told & QUICK_TOLD_HURT || !menus_wounded(g.story)) return;
    for (int i = 0; i < s.held; ++i) {
        const story::Item *it = s.item[i].who == me && s.item[i].count ? g.story.item(s.item[i].item) : nullptr;
        if (it && it->type == story::ITEM_AID && g.story.heals(s.item[i].item) > 0) return q.told |= QUICK_TOLD_HURT, menus_tell(g.menus, g.story, TOLD_NO_AID);
    }
}

// What one shot takes, and what is seen and heard of it.
void leaves(Game &g, const story::Weapon &w) {
    Battle &b = g.battle;
    Arms &a = b.arms;
    const int uses = w.uses ? w.uses : 1;
    const float costs = g.story.shot_costs(a.item, a.rounds);
    g.story.give(player(g), a.rounds, -uses);
    fill(g, a.loaded - uses);
    worn_told(g, g.story.wear_out(player(g), a.item, costs), false);
    ++b.shots;
    a.kick = 1;
    a.wanted = 0;
    shake_fire(g.shake);
    a.wait = fmaxf(g.story.item(a.item)->seconds / rate_of(g, story::POINT_RATE, a.item), 0.05f);
    happens(g, Cue::FIRES, number_of(g, a.item), nullptr);
    minds_hear(g, g.me.feet, loudness(settings(g), w.sound), player(g));
}

void shoot(Game &g, const story::Weapon &w, bool from_pad) {
    Battle &b = g.battle;
    Arms &a = b.arms;
    const Form me = player(g);
    const int uses = w.uses ? w.uses : 1;
    if (a.loaded < uses) {
        reload(g);
        if (a.wanted > 0 && a.reload <= 0) happens(g, Cue::EMPTY, number_of(g, a.item), nullptr);
        a.wanted = 0;
        return;
    }
    const story::Item *item = g.story.item(a.item);
    const story::Ammo *rounds = g.story.rounds(a.rounds);
    const float reach = w.range > 0 ? float(w.range) : 10000.0f;
    float eye[3], ahead[3];
    weapon_line(g, reach, eye, ahead);
    const int pellets = rounds && rounds->pellets ? rounds->pellets : w.pellets;
    // 37.4: a little help without the lock. The middle of the shot goes to the nearest place of an enemy's body that can be seen; the spread stays as it is.
    float helped[3];
    if (!g.story.thrown(a.item) && weapon_helped(g, from_pad, eye, ahead, reach, pellets > 1 ? 0.0f : 3.0f, helped)) {
        const float way[3] = {helped[0] - eye[0], helped[1] - eye[1], helped[2] - eye[2]};
        const float far = sqrtf(dot(way, way));
        if (far > 1.0f) for (int k = 0; k < 3; ++k) ahead[k] = way[k] / far;
        ++b.helped;
    }
    const float skill = item->skill ? g.story.value(me, item->skill) : 50.0f;
    const Stance s{a.aim > 0.5f, moves(g), runs(g), g.me.low, !g.me.grounded, skill, g.story.value(me, story::STRENGTH), g.story.odds(story::POINT_SPREAD, a.item), limb_spread(g, me, w)};
    const float cone = cone_of(settings(g), w, rounds, s);
    for (int i = 0; i < pellets; ++i) {
        float dir[3];
        scatter(ahead, cone, chance(b), chance(b), dir);
        // Sticks are no mouse: what passes very near to somebody hits.
        if (const story::Throw *t = g.story.thrown(a.item)) blast_throw(g, a.item, me, eye, dir, t->speed);
        else strike_hits(g, strike(g, eye, dir, reach, me, pellets > 1 ? 0.0f : 3.0f), me, w, rounds);
    }
    leaves(g, w);
}

} // namespace

// --- 37.4: a little help without the lock ---
constexpr float HELP_WITHIN = 1.5f * 0.0174532925f; // degrees: so near to the crosshair an enemy's body draws the middle of a shot to it
constexpr int PLACES = 8;                           // of the nearest places of a body, the most that are tried for one that can be seen
constexpr float APART = 6.0f;                      // units: how far the places tried are from one another, that not all lie behind the same edge
constexpr float INSIDE = 0.5f;                      // of a shot of many pellets: how far of the way from the nearest place to the middle of the body the middle goes

// Whether somebody's body, taken as a ball, comes within `HELP_WITHIN` of the line from `eye` along `ahead`: else it is not looked at closer.
bool near_line(const Walker &w, const float *eye, const float *ahead) {
    float feet[4];
    people_seen(w, feet);
    const float half = w.file->height * 0.5f, size = sqrtf(w.file->reach * w.file->reach + half * half) + 12.0f + w.down * half;
    const float v[3] = {feet[0] - eye[0], feet[1] - eye[1], feet[2] + half * (1.0f - w.down) - eye[2]};
    const float along = dot(v, ahead), wide = size + fmaxf(along, 0.0f) * tanf(HELP_WITHIN);
    return along > -size && dot(v, v) - along * along < wide * wide;
}

// Whether the place `at` of the body of `who` can be seen from `eye`, so that a pellet sent there meets them: what the line to it meets first is they
// themselves; or, where a pellet that passes within `spare` of a point of the skin hits, nothing before them.
bool place_seen(Game &g, Form me, const float eye[3], Form who, const float at[3], float spare, float to[3]) {
    float way[3] = {at[0] - eye[0], at[1] - eye[1], at[2] - eye[2]};
    const float far = sqrtf(dot(way, way));
    if (far < 1.0f) return false;
    for (float &d : way) d /= far;
    const Struck s = strike(g, eye, way, far, me, spare);
    const bool them = s.what == Struck::PERSON && s.form == who, clear = spare > 0.0f && s.what == Struck::NOTHING && s.distance > far - 1.0f;
    if (!them && !clear) return false;
    memcpy(to, at, sizeof way);
    return true;
}

// The lines that are cast to find the place are the player's own shot's business: as its pellets, they are not among the 24 of a step (11.38).
struct OwnLines {
    uint32_t &rays;
    const uint32_t before;
    OwnLines(uint32_t &rays) : rays(rays), before(rays) {}
    ~OwnLines() { rays = before; }
};

// 37.4. Without the lock, for who has the option of the lock on and plays with a pad: where the middle of a shot from `eye` along `ahead` goes. An
// enemy's body within 1.5 degrees of the line and in reach, and nobody else and nothing nearer to the line in front of them: to the nearest place of
// their body that can be seen. False: it stays where the crosshair is. Never to a friend, never through a wall, never to who is no enemy yet, and not
// while the world stands still. The spread is not asked.
bool weapon_helped(Game &g, bool from_pad, const float eye[3], const float ahead[3], float reach, float spare, float to[3]) {
    if (!from_pad || !g.menus.options.lock || g.lock.who || g.aiming.state != Aiming::OFF || g.menus.page != Page::NONE) return false;
    const OwnLines own(g.battle.rays);
    const Form me = player(g);
    // What the crosshair is on. What is solid and met there stands in front of who is behind it: nothing is done for them.
    const Struck first = strike(g, eye, ahead, reach, me, spare);
    const float solid = first.what == Struck::ROOM || first.what == Struck::THING ? first.distance : reach;
    const float within = sinf(HELP_WITHIN) * sinf(HELP_WITHIN);
    float aside[PEOPLE], along[PEOPLE], places[PLACES][3], off[PLACES], body[PLACES][3];
    int body_count = 0, best = -1;
    for (uint32_t i = 0; i < PEOPLE; ++i) aside[i] = 2.0f;
    for (uint32_t i = 0; i < PEOPLE; ++i) {
        const Walker &w = g.people.list[i];
        if (!w.who || !w.file || !g.story.visible(w.who) || !near_line(w, eye, ahead)) continue;
        const int n = strike_nearest(w, i, eye, ahead, within, fminf(reach, solid), APART, places, off, PLACES);
        if (!n) continue;
        aside[i] = off[0];
        along[i] = dot(places[0], ahead) - dot(eye, ahead);
        // A living enemy who is nearest to the line so far.
        if (best >= 0 && off[0] >= aside[best]) continue;
        if (g.story.placed_now(w.who).flags & story::DEAD || !minds_me(g, w)) continue;
        best = int(i), body_count = n;
        memcpy(body, places, sizeof body);
    }
    if (best < 0) return false;
    // The crosshair is on them already: the middle stays where the player put it.
    if (first.what == Struck::PERSON && first.form == g.people.list[best].who) return false;
    // Nobody else is nearer to the line in front of them: not a friend, not who is no enemy yet, not a body. Nor a thing.
    for (uint32_t j = 0; j < PEOPLE; ++j)
        if (int(j) != best && aside[j] < aside[best] && along[j] < along[best]) return false;
    if (thing_nearer(g, eye, ahead, aside[best], along[best])) return false;
    const Form who = g.people.list[best].who;
    // Of a shot of many pellets none has the spare, and the line to the nearest place of the skin only grazes it: the middle goes half of the
    // way from there to the middle of the body, where a pellet is met.
    if (spare <= 0.0f) {
        float middle[3];
        if (strike_middle(g.people.list[best], uint32_t(best), middle))
            for (int k = 0; k < body_count; ++k)
                for (int c = 0; c < 3; ++c) body[k][c] += (middle[c] - body[k][c]) * INSIDE;
    }
    // The nearest place of their body that can be seen.
    for (int k = 0; k < body_count; ++k)
        if (place_seen(g, me, eye, who, body[k], spare, to)) return true;
    return false;
}

float throw_speed(const Game &g, const story::Throw &t) {
    const story::Change c = g.story.odds(story::POINT_THROW, t.item);
    return fmaxf(float(t.speed) * c.times + c.plus, 0.0f);
}
namespace {
// It is out of the hand: one less, and the arm needs its time.
void tossed(Game &g) {
    Arms &a = g.battle.arms;
    const story::Item *item = g.story.item(a.item);
    a.swing = 1, a.wait = fmaxf(item ? item->seconds : 0.0f, 0.4f) / rate_of(g, story::POINT_RATE, a.item);
    ++g.battle.shots;
    happens(g, Cue::ATTACKS, number_of(g, a.item), nullptr);
    g.story.give(player(g), a.item, -1, true);
}
// What was drawn back leaves the hand; the longer it was, the faster.
void toss(Game &g, const story::Throw &t) {
    Arms &a = g.battle.arms;
    const float *set = settings(g), all = set[story::THROW_WIND_UP], part = t.flags & story::THROW_WOUND && all > 0 ? fminf(a.winds / all, 1.0f) : 1.0f;
    float eye[3], ahead[3];
    weapon_line(g, FAR, eye, ahead);
    a.winds = 0;
    if (!blast_throw(g, a.item, player(g), eye, ahead, throw_speed(g, t) * (set[story::THROW_LEAST] + (1 - set[story::THROW_LEAST]) * part))) return;
    tossed(g);
}

// The arm goes back for a blow: seconds until it lands.
float swings(Game &g) {
    Arms &a = g.battle.arms;
    const story::Item *item = g.story.item(a.item);
    const float beat = fmaxf(item ? item->seconds : 0.0f, 0.4f) / rate_of(g, story::POINT_RATE, a.item);
    a.wait = beat, a.swing = 1, a.wanted = 0;
    happens(g, Cue::ATTACKS, number_of(g, a.item), nullptr);
    return beat * 0.45f;
}

// The nearest in front of the player that a blow reaches, or what the eyes rest on.
void land(Game &g, const story::Weapon &w) {
    const Form me = player(g);
    const float reach = reach_of(settings(g), w);
    float eye[3], ahead[3];
    weapon_line(g, reach, eye, ahead);
    Struck s = strike(g, eye, ahead, reach, me, 8);
    if (s.what != Struck::PERSON) {
        const Walker *best = nullptr;
        float least = reach;
        for (const Walker &v : g.people.list) {
            if (!v.who || v.down > 0 || !g.story.visible(v.who)) continue;
            const float x = v.body.feet[0] - g.me.feet[0], y = v.body.feet[1] - g.me.feet[1], far = sqrtf(x * x + y * y);
            if (far >= least || fabsf(v.body.feet[2] - g.me.feet[2]) > BLOW_HIGH || (x * cosf(g.me.yaw) + y * sinf(g.me.yaw)) < 0.8f * far) continue;
            const float to[3] = {v.body.feet[0], v.body.feet[1], v.body.feet[2] + v.file->height * 0.5f};
            if (free_way(g, eye, to, 20)) least = far, best = &v;
        }
        if (best) {
            s = {Struck::PERSON, false, best->who, least, {best->body.feet[0], best->body.feet[1], best->body.feet[2] + best->file->height * 0.6f}, {-ahead[0], -ahead[1], -ahead[2]}};
        }
    }
    strike_hits(g, s, me, w, nullptr);
    if (s.what != Struck::NOTHING) worn_told(g, g.story.wear_out(me, w.item, g.story.shot_costs(w.item, 0)), false);
    minds_hear(g, g.me.feet, loudness(settings(g), story::SOUND_SILENT), me); // a blow itself has no number in the file
}

void fly(Battle &b, float dt) {
    for (Spark &s : b.sparks) {
        if (s.life <= 0) continue;
        s.age += dt;
        if (s.age >= s.life) {
            s.life = 0;
            continue;
        }
        if (s.kind != Spark::SMOKE) s.speed[2] -= 240 * dt;
        for (int k = 0; k < 3; ++k) s.at[k] += s.speed[k] * dt;
        s.size += s.grow * dt;
    }
}

} // namespace

// Who is no enemy and could still be hurt.
bool weapon_spares(Game &g, const Struck &s) {
    const Walker *w = s.what == Struck::PERSON ? people_find(g, s.form) : nullptr;
    return w && !(g.story.placed_now(s.form).flags & story::DEAD) && !minds_me(g, *w);
}

void weapon_aimed(Game &g, const Struck &meant, const float eye[3], bool hits, float critical) {
    Battle &b = g.battle;
    const Form me = player(g);
    const story::Weapon &w = *g.story.weapon(b.arms.item);
    const story::Ammo *rounds = g.story.rounds(b.arms.rounds);
    const float reach = w.range > 0 ? float(w.range) : 10000.0f;
    const int pellets = rounds && rounds->pellets ? rounds->pellets : w.pellets;
    for (int i = 0; i < pellets; ++i) {
        if (hits) {
            strike_hits(g, meant, me, w, rounds, critical);
            continue;
        }
        // A miss may meet a wall or another enemy. Before a friend it goes another way, at last into the ground before the one it was meant for.
        const Walker *whom = people_find(g, meant.form);
        for (int tries = 0; tries < 6; ++tries) {
            float beside[3], dir[3];
            const float a = chance(b), c = chance(b);
            aim_miss(eye, meant.at, a, c, beside);
            if (tries == 5 && whom)
                for (int k = 0; k < 3; ++k) beside[k] = whom->body.feet[k] + (k < 2 ? 0.2f * (eye[k] - whom->body.feet[k]) : -1.0f);
            for (int k = 0; k < 3; ++k) dir[k] = beside[k] - eye[k];
            const float far = fmaxf(sqrtf(dot(dir, dir)), 1e-3f);
            for (float &d : dir) d /= far;
            const Struck s = strike(g, eye, dir, reach, me, 0, true, meant.form);
            if (weapon_spares(g, s)) {
                if (i) break; // of the pellets of one shot only the first asks again: the others are lost
                continue;
            }
            strike_hits(g, s, me, w, rounds, 0.0f);
            break;
        }
    }
    leaves(g, w);
}

float weapon_swings(Game &g) { return swings(g); }

void weapon_strikes(Game &g, const Struck &meant, bool hits, float critical, float times, bool fells) {
    const Form me = player(g);
    if (hits) {
        strike_hits(g, meant, me, *g.story.weapon(g.battle.arms.item), nullptr, critical, times);
        if (fells) limb_fells(g, meant.form);
        const Form item = g.battle.arms.item;
        worn_told(g, g.story.wear_out(me, item, g.story.shot_costs(item, 0)), false);
    }
    minds_hear(g, g.me.feet, loudness(settings(g), story::SOUND_SILENT), me);
}

bool weapon_sends(Game &g, const float eye[3], const float at[3]) {
    const Form item = g.battle.arms.item;
    const story::Throw &t = *g.story.thrown(item);
    const bool hand = leaves_hand(*g.story.weapon(item));
    const float speed = hand ? throw_speed(g, t) : float(t.speed), x = at[0] - eye[0], y = at[1] - eye[1], flat = fmaxf(sqrtf(x * x + y * y), 1e-3f);
    float slope;
    if (!lob(speed, t.falls * settings(g)[story::THROW_FALLS], flat, at[2] - eye[2], slope)) slope = 1; // too far: as far as it goes
    const float level = 1 / sqrtf(1 + slope * slope), dir[3] = {x / flat * level, y / flat * level, slope * level};
    if (!blast_throw(g, item, player(g), eye, dir, speed)) return false;
    if (hand) tossed(g);
    else leaves(g, *g.story.weapon(item));
    return true;
}

void weapon_line(Game &g, float reach, float eye[3], float ahead[3]) {
    const Camera c = camera_of(g);
    const float level = cosf(c.pitch);
    memcpy(eye, c.eye, sizeof c.eye);
    ahead[0] = cosf(c.yaw) * level, ahead[1] = sinf(c.yaw) * level, ahead[2] = sinf(c.pitch);
    if (!g.behind.on) return;
    // Seen from behind it still begins at the head. What stands between the camera and the player does not count.
    float from[3], to[3], past = 0;
    head_of(g, eye);
    for (int k = 0; k < 3; ++k) past += (eye[k] - c.eye[k]) * ahead[k];
    for (int k = 0; k < 3; ++k) from[k] = c.eye[k] + ahead[k] * fmaxf(past, 0.0f);
    const Struck s = strike(g, from, ahead, reach, player(g));
    for (int k = 0; k < 3; ++k) to[k] = s.at[k] - eye[k];
    const float far = sqrtf(dot(to, to));
    if (far < 1.0f) return;
    for (int k = 0; k < 3; ++k) ahead[k] = to[k] / far;
}

bool weapon_can(const Game &g) {
    return !(g.story.state->player.held_controls & NO_FIGHTING) && !g.eyes.sight && !g.story.persons[0].seat && !g.story.state->talk.who && g.story.value(player(g), story::HEALTH) > 0;
}

void weapon_resume(Game &g, bool out) {
    take(g, g.story.wields(player(g)));
    g.battle.arms.out = out, g.battle.arms.raise = out;
}

void weapon_step(Game &g, const Input &in, float dt, bool busy) {
    Arms &a = g.battle.arms;
    fly(g.battle, dt);
    fireballs_step(g.battle, dt);
    a.hurt = fmaxf(a.hurt - dt * 2, 0.0f);
    if (a.hurt <= 0.0f) a.hurt_dir[0] = a.hurt_dir[1] = 0.0f, a.hurt_has_dir = false;
    if (g.battle.target_left > 0.0f) {
        g.battle.target_left = fmaxf(g.battle.target_left - dt, 0.0f);
        if (g.battle.target_left <= 0.0f) g.battle.target = 0, g.battle.target_dead = false, g.battle.target_health = 0.0f;
    }
    if (g.battle.hit_tag_left > 0.0f) {
        g.battle.hit_tag_left = fmaxf(g.battle.hit_tag_left - dt, 0.0f);
        if (g.battle.hit_tag_left <= 0.0f) g.battle.hit_tag = 0, g.battle.hit_limb = 0;
    }
    a.kick = fmaxf(a.kick - dt * 6, 0.0f);
    a.reels = fmaxf(a.reels - dt, 0.0f);
    // What the player sold or dropped is no longer in it.
    int all = a.rounds ? spare(g) : 0;
    if (a.loaded > all) fill(g, all);
    if (busy && !g.story.state->talk.who) return;
    if (!weapon_can(g)) a.wanted = 0, a.out = a.out && g.story.state->talk.who; // lowered while they talk, not put away
    const bool use = weapon_can(g) && !busy;

    // SQUARE loads; held, it draws or puts away.
    if (use && in.held & BUTTON_SQUARE) {
        a.held += dt;
        if (a.held >= HOLD && !a.turned) a.turned = true, a.out = !a.out;
    } else {
        if (use && a.held > 0 && !a.turned && a.out) reload(g);
        a.held = 0, a.turned = false;
    }
    if (use && in.pressed & (BUTTON_LEFT | BUTTON_RIGHT)) change(g, in.pressed & BUTTON_RIGHT ? 1 : -1);
    if (use && in.pressed & BUTTON_UP) take_aid(g);
    if (use) tell_aid(g);
    if (use && in.pressed & BUTTON_R1) a.wanted = KEEPS, a.out = true;
    else a.wanted = fmaxf(a.wanted - dt, 0.0f);

    const float raised = a.raise, drawn = quick(g) * rate_of(g, story::POINT_DRAW, a.item);
    const Form worn = g.story.wields(player(g)), held = a.item;
    if (worn != a.item && a.lands <= 0) {
        a.reload = 0;
        a.raise = toward(a.raise, 0, dt / DRAW * drawn);
        if (a.raise <= 0) take(g, worn);
    } else a.raise = toward(a.raise, a.out && weapon_can(g) ? 1.0f : 0.0f, dt / DRAW * drawn);
    if (raised <= 0 && a.raise > 0) happens(g, Cue::DRAWN, number_of(g, a.item), nullptr);
    if (raised >= 1 && a.raise < 1 && weapon_can(g)) happens(g, Cue::PUT_AWAY, number_of(g, held), nullptr);
    g.story.state->player.armed = a.out;
    const story::Weapon &w = *g.story.weapon(a.item);
    a.aim = toward(a.aim, use && a.out && in.held & BUTTON_L1 && shoots(w) && a.reload <= 0 ? 1.0f : 0.0f, dt / AIM);

    // The guard comes up when no blow is under way, and a blow begins when the guard is down.
    const bool guards = use && a.out && a.raise >= 1 && in.held & BUTTON_L1 && is_blow(w) && a.lands <= 0 && a.swing <= 0;
    a.guard = toward(a.guard, guards ? 1.0f : 0.0f, dt / GUARD);

    all = a.rounds ? spare(g) : 0;
    a.wait = fmaxf(a.wait - dt, 0.0f);
    if (a.reload > 0 && (a.reload -= dt) <= 0) a.reload = 0, load(g);
    if (!a.out) a.reload = 0;

    const story::Item *item = g.story.item(a.item);
    const story::Throw *thrown = leaves_hand(w) ? g.story.thrown(a.item) : nullptr;
    if (!use || !thrown || !a.out || a.raise < 1) a.winds = 0;
    if (a.swing > 0) a.swing = fmaxf(a.swing - dt * 2.6f, 0.0f);
    if (a.lands > 0 && (a.lands -= dt) <= 0) a.lands = 0, land(g, w);
    if (use && a.out && a.raise >= 1 && a.wait <= 0 && a.reload <= 0 && a.guard <= 0) {
        if (thrown) {
            if (a.winds > 0 && !(in.held & BUTTON_R1)) toss(g, *thrown);
            else if (a.winds > 0 || a.wanted > 0) a.winds += dt, a.wanted = 0;
        }
        const bool again = in.held & BUTTON_R1 && (w.flags & story::WEAPON_AUTOMATIC || is_blow(w));
        if (a.wanted > 0 || again) {
            if (shoots(w)) shoot(g, w, in.from_pad);
            else if (is_blow(w)) a.lands = swings(g);
        } else if (shoots(w) && a.loaded == 0 && all > 0) reload(g);
    }

    all = a.rounds ? spare(g) : 0;
    const bool counts = item && item->ammo;
    g.hud.rounds = counts ? a.loaded : thrown ? g.story.count_of(player(g), a.item) : -1;
    // Keep spare hidden while holstered and empty so menu_draw.cpp:636 does not prompt Reload when SQUARE cannot reload.
    g.hud.spare = counts && (a.out || a.loaded > 0) ? all - a.loaded : -1;
    g.hud.hurt = a.hurt;
    g.hud.hurt_dir[0] = a.hurt_dir[0];
    g.hud.hurt_dir[1] = a.hurt_dir[1];
    g.hud.hurt_has_dir = a.hurt_has_dir;
}

void weapon_show(const Game &g, Scene &out) {
    const Battle &b = g.battle;
    const Arms &a = b.arms;
    const story::Weapon &w = *g.story.weapon(a.item);
    const Placed *seen = nullptr; // in the hand of the player's body
    if (g.behind.on) {
        if (a.raise > 0.5f && w.part && g.behind.far >= BEHIND_HIDES) seen = people_hold(g, g.behind.body, w.part, out);
    } else if (a.raise > 0 && !g.eyes.sight && !g.story.state->talk.who && !framed_hit(g) && g.models && (w.part < g.models->parts || (w.kind == story::WEAPON_HANDS && hands_hold(g, w.kind)))) {
        const bool there = w.part < g.models->parts; // not of bare hands
        // Barrels lie along x with the sights up y, clubs and blades along y. The hand is right of and below the eye; who aims looks
        // over the highest point.
        const float away = 1 - a.raise, k = a.aim * a.aim * (3 - 2 * a.aim), long_one = shoots(w) && w.kind >= story::WEAPON_RIFLE ? 1.0f : 0.0f, blow = shoots(w) ? 0.0f : 1.0f;
        const float winds = fminf(a.winds * 3, 1.0f);
        const ModelPart *part = there ? model_table<ModelPart>(g.models, g.models->part_offset) + w.part : nullptr;
        float top = 0;
        for (uint32_t i = there ? part->first : 0; there && i < part->first + part->count; ++i) top = fmaxf(top, model_table<RoomBatch>(g.models, g.models->batch_offset)[i].max[1]);
        // Arms hold a rifle as low as in the game, and take a weapon down to load it: tilted as it was without them, the elbows would come up.
        const float armed = shoots(w) && hands_hold(g, w.kind) ? 1.0f : 0.0f, loads = a.reload > 0 ? 1.0f : 0.0f;
        const float down = armed > 0 && a.reload > 0 ? fminf(fminf(a.reload, fmaxf(reload_takes(g, a.item) - a.reload, 0.0f)) / LOWERS, 1.0f) : 0.0f;
        const float tilt = a.kick * 0.12f - away * 1.1f - (armed > 0 ? 0.1f * down : 0.5f * loads);
        const float swing = a.swing > 0 ? sinf(a.swing * 3.1415927f) : 0.0f;
        const float bob = sinf(g.walked * 0.0805f) * (1 - k) * 0.35f;
        const float up = tilt + winds * 0.5f + blow * (-0.35f - 1.1f * swing), side = blow * (0.35f - 0.5f * swing);
        const float cu = cosf(up), su = sinf(up), cs = cosf(side), ss = sinf(side);
        out.has_held = out.held_came = there;
        out.held.part = w.part;
        const float ahead[3] = {cu * cs, cu * ss, su};
        float left[3] = {-ss, cs, 0}, over[3] = {-su * cs, -su * ss, cu};
        const float cg = cosf(a.guard * 1.25f), sg = sinf(a.guard * 1.25f); // held across against blows
        for (int i = 0; i < 3; ++i) {
            const float l = left[i], o = over[i];
            over[i] = o * cg + l * sg, left[i] = l * cg - o * sg;
        }
        for (int i = 0; i < 3; ++i) out.held.frame.axis[0][i] = ahead[i], out.held.frame.axis[1][i] = over[i], out.held.frame.axis[2][i] = -left[i];
        out.held.frame.at[0] = (18 + 4 * long_one + 8 * blow) * (1 - k) + 18 * k - a.kick * 2.5f + swing * 9 - winds * 7;
        out.held.frame.at[1] = (-8.5f - 2.5f * blow) * (1 - k) + swing * 5 + bob;
        out.held.frame.at[2] = (-9.5f - 5.5f * blow) * (1 - k) - (top + 0.7f) * k - armed * (long_one * 3.5f * (1 - k) + down * 7) - away * 14 - fabsf(bob) + (a.guard + winds) * 7;
        if (hands_hold(g, w.kind)) {
            if (shoots(w)) hands_show(g, w.kind, k, out.held.frame, out);
            else {
                // A blow goes ahead and to the left from the shoulder; a guard comes up.
                const float rise = winds * 0.25f - away * 0.6f - swing * 0.1f, turn = swing * 0.45f - a.guard * 0.2f;
                const float cr = cosf(rise), sr = sinf(rise), ct = cosf(turn), st = sinf(turn);
                const Frame moved{{{cr * ct, cr * st, sr}, {-st, ct, 0}, {-sr * ct, -sr * st, cr}}, {swing * 9 - winds * 4, bob, a.guard * 4 - away * 14 - fabsf(bob)}};
                hands_carry(g, w.kind, moved, out.held.frame, out);
            }
        }
        light(g.glow, g.me.feet, out.held.tint, CHEST);
        for (float &t : out.held.tint) t = fminf(t * BRIGHTER, MOST_TINT); // as people are
    }
    static const float ember[3] = {1.9f, 0.95f, 0.35f}, dust[3] = {0.86f, 0.7f, 0.52f}, red[3] = {0.6f, 0.1f, 0.07f};
    const auto sprite = [&](const float *at, float size, float turn, uint32_t texture, const float *color, float alpha, bool add) {
        if (out.sprite_count >= MAX_SPRITES) return;
        Sprite &p = out.sprites[out.sprite_count++];
        for (int i = 0; i < 3; ++i) p.at[i] = at[i], p.color[i] = uint8_t(fminf(color[i] * 128, 255.0f));
        p.color[3] = uint8_t(fminf(fmaxf(alpha, 0.0f) * 128, 255.0f));
        p.size = size, p.turn = turn, p.texture = texture, p.add = add;
    };
    for (int i = 0; i < SPARKS; ++i) {
        const Spark &s = b.sparks[i];
        if (s.life <= 0) continue;
        const float left = 1 - s.age / s.life, turn = float(i) * 1.7f;
        if (s.kind == Spark::EMBER) {
            sprite(s.at, s.size, turn, TEXTURE_GLOW, ember, left * 1.5f, true);
            continue;
        }
        float color[3];
        light(g.glow, s.at, color);
        for (int k = 0; k < 3; ++k) color[k] *= s.kind == Spark::DUST ? dust[k] : s.kind == Spark::RED ? red[k] : 0.72f;
        sprite(s.at, s.size, turn + s.age * 0.5f, TEXTURE_PUFF, color, left * (s.kind == Spark::RED ? 0.9f : 0.55f), false);
    }
    if (a.kick > 0.7f && out.has_held) {
        const Camera &c = out.camera;
        const bool rifle = w.kind >= story::WEAPON_RIFLE;
        const float cp = cosf(c.pitch), sp = sinf(c.pitch), sy = sinf(c.yaw), cy = cosf(c.yaw), far = rifle ? 62.0f : 42.0f;
        const float side = 8.5f * (1 - a.aim) + 1.5f * a.aim;
        const float down = 7.0f * (1 - a.aim) + (rifle ? 6.0f : 5.2f) * a.aim;
        const float at[3] = {c.eye[0] + cy * cp * far + sy * side + cy * sp * down, c.eye[1] + sy * cp * far - cy * side + sy * sp * down, c.eye[2] + sp * far - cp * down};
        sprite(at, rifle ? 5.5f : 4.5f, a.kick * 9, TEXTURE_GLOW, ember, 0.75f, true);
    }
    float low[3], high[3];
    if (a.kick > 0.7f && seen && shoots(w) && part_bounds(g.models, w.part, low, high)) {
        float at[3];
        for (int k = 0; k < 3; ++k) at[k] = seen->frame.at[k] + seen->frame.axis[0][k] * high[0];
        sprite(at, 5.5f, a.kick * 9, TEXTURE_GLOW, ember, 0.85f, true);
    }
}

} // namespace play
