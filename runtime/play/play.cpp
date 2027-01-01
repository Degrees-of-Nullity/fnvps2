#include "limbs.h"
#include "haze.h"
#include "play.h"
#include "ball.h"
#include "ray.h"
#include "scratch.h"

#include <algorithm>
#include <math.h>
#include <new>
#include <string.h>

namespace play {

using story::Do;
using story::Form;
using story::Kind;
using story::PlacedNow;
using story::Wanted;

namespace {

constexpr float PI = 3.14159265f, SWING_TIME = 0.5f, SQUARE = 4096.0f;
constexpr float SEATED_EYE = 82.0f, STRIDE = 78.0f;
enum Held : uint16_t { NO_WALKING = 1, NO_CHANGING = 8, NO_LOOKING = 16, NO_NAMES = 32, NO_SNEAKING = 64 }; // story::Player::held_controls

float angle(float a) { return a > PI ? a - 2 * PI : a < -PI ? a + 2 * PI : a; }
float clamp(float v, float low, float high) { return v < low ? low : v > high ? high : v; }

const story::Place *place_of(const Game &g, Form f) { return g.story.is(f, Kind::PLACE) ? story::table<story::Place>(g.story.file, story::PLACES) + g.story.index(f) : nullptr; }

float game_hour(const story::Story &s) {
    const Form hour = story::table<Form>(s.file, story::KNOWN)[story::HOUR];
    return s.is(hour, Kind::GLOBAL) ? day_wrap_hour(s.globals[s.index(hour)]) : DAY_REF_HOUR;
}

// --- what is in the room ---

void gather(Game &g) {
    const story::Placed *all = story::table<story::Placed>(g.story.file, story::PLACED);
    SCRATCH Trigger before[TRIGGERS];
    const int befores = g.trigger_count;
    memcpy(before, g.triggers, sizeof(Trigger) * size_t(befores));
    SCRATCH Solid stood[SOLIDS];
    const int stoods = g.solid_count;
    memcpy(stood, g.solids, sizeof(Solid) * size_t(stoods));
    g.here_count = g.trigger_count = g.solid_count = 0;
    g.loose = true;
    for (uint32_t i = 0; i < story::count(g.story.file, story::PLACED); ++i) {
        const PlacedNow &now = g.story.placed[i];
        if (all[i].type == story::PLACED_PERSON || now.flags & story::GONE || room_of(g, now.place) != g.number) continue;
        if (g.here_count == HERE) {
            ++g.lost;
            break;
        }
        g.here[g.here_count++] = uint16_t(i);
        if (all[i].type == story::PLACED_TRIGGER && all[i].instance != story::NO_INSTANCE) {
            if (g.trigger_count == TRIGGERS) {
                ++g.lost;
                continue;
            }
            Trigger &t = g.triggers[g.trigger_count++];
            t = {all[i].form, 0};
            for (int k = 0; k < befores; ++k)
                if (before[k].form == t.form) t.inside = before[k].inside;
        }
        const bool door = all[i].type == story::PLACED_DOOR && !all[i].other;
        Solid s{all[i].form, now.flags & story::OPEN ? 1.0f : 0.0f, false, {}, {}};
        if (!(door || all[i].flags & story::PLACED_SOLID) || !part_bounds(g.models, all[i].model, s.low, s.high)) continue;
        for (int k = 0; k < stoods; ++k)
            if (stood[k].form == s.form) s.open = stood[k].open, s.shuts = stood[k].shuts;
        if (g.solid_count == SOLIDS) ++g.lost;
        else g.solids[g.solid_count++] = s;
    }
}

Frame frame_of(const Game &g, Form f) {
    const PlacedNow &now = g.story.placed_now(f);
    const story::Placed &p = placed(g, f);
    const float turn[3] = {p.turn[0], p.turn[1], now.yaw};
    return standing(now.at, turn);
}

void swing(Game &g, float dt) {
    for (int i = 0; i < g.solid_count; ++i) {
        Solid &s = g.solids[i];
        if (placed(g, s.form).type != story::PLACED_DOOR) continue;
        const float was = s.open;
        s.open = clamp(s.open + (g.story.placed_now(s.form).flags & story::OPEN ? dt : -dt) / SWING_TIME, 0.0f, 1.0f);
        if ((was <= 0.0f || was >= 1.0f) && s.open != was) happens(g, was <= 0.0f ? Cue::OPENS : Cue::CLOSES, number_of_kind(g, s.form), g.story.placed_now(s.form).at);
    }
}

// Whether a body of this height would touch any of them.
bool beside_things(const Game &g, float height) {
    for (int i = 0; i < g.solid_count; ++i) {
        const Solid &s = g.solids[i];
        if (s.open > 0.4f || !g.story.visible(s.form)) continue;
        const Frame f = frame_of(g, s);
        const float x = g.me.feet[0] - f.at[0], y = g.me.feet[1] - f.at[1], z = g.me.feet[2] - f.at[2];
        if (z + PLAYER_STEP > s.high[2] || z + height < s.low[2]) continue;
        const float px = x * f.axis[0][0] + y * f.axis[0][1], py = x * f.axis[1][0] + y * f.axis[1][1];
        const float dx = px - clamp(px, s.low[0], s.high[0]), dy = py - clamp(py, s.low[1], s.high[1]);
        if (dx * dx + dy * dy < (PLAYER_RADIUS - 1) * (PLAYER_RADIUS - 1)) return true;
    }
    return false;
}

// Down or up again. Who has no room to stand stays down, also when the story has forbidden it.
void sneak(Game &g, bool low) {
    if (low == g.me.low || (!low && beside_things(g, PLAYER_HEIGHT) && !beside_things(g, PLAYER_LOW))) return;
    player_crouch(g.me, g.room, low);
}

// Out of doors and other solid things of the cast. They stand upright.
void push_out(Game &g) {
    for (int i = 0; i < g.solid_count; ++i) {
        const Solid &s = g.solids[i];
        if (s.open > 0.4f || !g.story.visible(s.form)) continue;
        const Frame f = frame_of(g, s);
        const float x = g.me.feet[0] - f.at[0], y = g.me.feet[1] - f.at[1], z = g.me.feet[2] - f.at[2];
        if (z + PLAYER_STEP > s.high[2] || z + player_height(g.me) < s.low[2]) continue;
        const float px = x * f.axis[0][0] + y * f.axis[0][1], py = x * f.axis[1][0] + y * f.axis[1][1];
        float dx = px - clamp(px, s.low[0], s.high[0]), dy = py - clamp(py, s.low[1], s.high[1]);
        const float far = sqrtf(dx * dx + dy * dy);
        if (far >= PLAYER_RADIUS) continue;
        if (far > 0.01f) {
            const float by = (PLAYER_RADIUS - far) / far;
            dx *= by, dy *= by;
        } else { // inside: out by the nearest side
            const float out[4] = {s.high[0] - px, px - s.low[0], s.high[1] - py, py - s.low[1]};
            int least = 0;
            for (int k = 1; k < 4; ++k)
                if (out[k] < out[least]) least = k;
            const float by = (out[least] + PLAYER_RADIUS) * (least & 1 ? -1.0f : 1.0f);
            dx = least < 2 ? by : 0.0f, dy = least < 2 ? 0.0f : by;
        }
        player_push(g.me, g.room, f.axis[0][0] * dx + f.axis[1][0] * dy, f.axis[0][1] * dx + f.axis[1][1] * dy);
    }
}

// --- the player ---

void put(Game &g, const float *at, float yaw) {
    g.me = {};
    memcpy(g.me.feet, at, sizeof g.me.feet);
    g.me.yaw = angle(yaw);
    g.me.grounded = g.me.spared = true;
    g.me.low = g.story.state->player.sneaks, g.me.sinks = g.me.low; // goes on sneaking behind a door
    player_move(g.me, g.room, {}, 0.001f);
    g.me.eye_lag = 0;
    g.story.persons[0].seat = 0;
}

} // namespace

bool taken(const Game &g, Form seat) {
    for (int i = 1; i < g.story.persons_count; ++i)
        if (g.story.persons[i].seat == seat) return true;
    return false;
}

namespace {

void sit(Game &g, Form seat) {
    const PlacedNow &s = g.story.placed_now(seat);
    const story::Placed &p = placed(g, seat);
    if (!p.count || taken(g, seat)) return; // one stands at it
    memcpy(g.stood, g.me.feet, sizeof g.stood);
    for (int k = 0; k < 3; ++k) g.me.feet[k] = p.half[k] + s.at[k] - p.at[k];
    g.me.yaw = angle(turned(p.yaw));
    g.me.pitch = g.me.eye_lag = 0;
    g.me.low = false, g.me.sinks = 0;
    g.story.persons[0].seat = seat;
    if (p.count == 2 && !(g.story.state->player.held_controls & NO_WALKING)) rest_ask(g); // whoever a script lays there has not asked
}

bool inside(const Game &g, Form trigger, const Player &who) {
    const story::Placed &p = placed(g, trigger);
    // Most are far away, and turning is dear: farther than the way to a corner can be.
    const float *at = g.story.placed_now(trigger).at, reach = p.half[0] + p.half[1] + p.half[2] + PLAYER_RADIUS + PLAYER_HEIGHT;
    if (fabsf(who.feet[0] - at[0]) > reach || fabsf(who.feet[1] - at[1]) > reach || fabsf(who.feet[2] - at[2]) > reach) return false;
    const Frame f = frame_of(g, trigger);
    static const float heights[3] = {10.0f, 62.0f, 114.0f};
    for (float up : heights) {
        const float to[3] = {who.feet[0] - f.at[0], who.feet[1] - f.at[1], who.feet[2] + fminf(up, player_height(who) - 10) - f.at[2]};
        if (p.flags & story::PLACED_SPHERE) {
            const float near = p.half[0] + PLAYER_RADIUS;
            if (dot(to, to) < near * near) return true;
            continue;
        }
        if (fabsf(dot(to, f.axis[0])) < p.half[0] + PLAYER_RADIUS && fabsf(dot(to, f.axis[1])) < p.half[1] + PLAYER_RADIUS && fabsf(dot(to, f.axis[2])) < p.half[2] + 5.0f) return true;
    }
    return false;
}

// The player stands at `arrival` in the place `to`, whose room is loaded.
void come(Game &g) {
    const Form me = player(g);
    aiming_off(g);
    g.travels = false;
    g.aim = 0;
    put(g, g.arrival, g.arrival_yaw);
    g.me.pitch = g.arrival_pitch;
    g.arrival_pitch = 0;
    g.behind.far = BEHIND_FAR; // the new place is seen from as far as it can be
    g.story.placed_now(me).place = g.to;
    g.story.is_at(me, g.me.feet, turned(g.me.yaw));
    g.story.enter(g.to);
    gather(g);
    if (g.resumes) { // they go on from where they were, and have stood before in what they stand in now
        g.people.arrives = false;
        people_gather(g);
        for (int i = 0; i < g.trigger_count; ++i)
            for (uint32_t k = 0; k <= PEOPLE && g.story.visible(g.triggers[i].form); ++k)
                if ((!k || g.people.list[k - 1].who) && inside(g, g.triggers[i].form, k ? g.people.list[k - 1].body : g.me)) g.triggers[i].inside |= uint16_t(1u << k);
    }
    g.again = g.resumes;
    g.resumes = false;
    g.people.next_gather = 0;
    g.people.moment = g.again;
    g.save = true;
}

} // namespace

bool play_go(Game &g, Form place, const float *at, float yaw) {
    const uint16_t room = room_of(g, place);
    if (room == story::NO_ROOM) return false;
    g.to = place;
    memcpy(g.arrival, at, sizeof g.arrival);
    g.arrival_yaw = yaw;
    g.travels = !g.room || room != g.number || !ground(g, at);
    g.to_room = room;
    if (g.travels) {
        shake_clear(g.shake);
        day_fade_reset(g.day_fade);
    } else come(g);
    return true;
}

namespace {

void used(Game &g, Form f) {
    if (!g.story.is(f, Kind::PLACED)) return;
    const story::Placed &p = placed(g, f);
    const PlacedNow &now = g.story.placed_now(f);
    if (now.flags & story::LOCKED) return;
    if (p.type == story::PLACED_DOOR && p.other) {
        if (play_go(g, p.other, p.half, turned(p.yaw))) return happens(g, Cue::OPENS, number_of_kind(g, f), nullptr);
        g.story.placed_now(f).flags &= uint16_t(~story::OPEN);
        menus_tell(g.menus, g.story, TOLD_OFF_DISC);
    }
    else if (p.type == story::PLACED_FURNITURE) sit(g, f);
    // The menus open containers and the dead.
}

// A step that led out of the land: the player falls where they are, if they do, and goes along the border as far as the step did.
void along(Game &g, const Player &before, const float *to, const Wish &wish, float dt) {
    g.me = before;
    player_move(g.me, g.room, {0, 0, wish.turn_right, wish.up}, dt);
    for (int k = 0; k < 2; ++k) {
        const Player was = g.me;
        const float by = to[k] - before.feet[k];
        player_push(g.me, g.room, k ? 0 : by, k ? by : 0);
        push_out(g);
        if (land_keep(*g.land, g.me.feet, was.feet)) g.me = was;
    }
}

// Who has come down from too high is hurt for it, by nobody.
void lands(Game &g, Form who, Player &body) {
    const float deep = body.landed;
    body.landed = 0;
    if (deep == 0) return;
    story::Story &s = g.story;
    const float lost = fall_hurts(story::table<float>(s.file, story::SETTINGS) + story::FALL_FROM, deep) * level_of(g, 0, who);
    if (lost <= 0 || !s.is(who, Kind::PLACED) || s.placed_now(who).flags & (story::DEAD | story::GHOST)) return;
    if (who == player(g)) hurt_from(g, nullptr), shake_hit(g.shake, lost / fmaxf(s.health_most(who), 1.0f));
    s.hurt(who, lost, 0);
    limbs_fall(g, who, lost);
}

// Twice a second, as the reference engine: it goes through all that there is.
void weigh(Game &g, float dt) {
    if ((g.weighed_in -= dt) > 0) return;
    g.weighed_in = 0.5f;
    const bool before = g.heavy;
    g.heavy = g.story.burdened(player(g));
    if (g.heavy && !before) menus_heavy(g.menus, g.story);
}

// --- the cross while L1 is held and a gun is out (law 37.2) ---
constexpr float CROSS_SLOW = 6.0f * PI / 180.0f, CROSS_FAST = 20.0f * PI / 180.0f, CROSS_AFTER = 0.4f; // a second, and when it goes from the one to the other

// Whether the cross aims in this step: a pad holds L1, a gun is out, and nothing else has the hand: no page, no sight, no aimed shots,
// no talk, and the player is alive. What a bot writes is not from a pad: the errands keep their ways.
bool cross_aims(const Game &g, const Input &in) {
    if (!in.from_pad || !(in.held & BUTTON_L1) || g.aiming.state != Aiming::OFF || g.menus.page != Page::NONE) return false;
    const story::Weapon &w = *g.story.weapon(g.battle.arms.item);
    return g.battle.arms.out && w.kind >= story::WEAPON_PISTOL && w.kind <= story::WEAPON_LAUNCHER && weapon_can(g) && !g.story.halted() && g.dying <= 0;
}

// How long each way of the cross has been held; and without a lock, how far it turns: 6 degrees a second, and after 0.4 s, 20,
// whatever the option says of the speed of turning. It comes to what the stick asks. `play_step` begins the time of a way again that is
// not held just now, whatever stopped the aiming.
void cross_turn(Cross &c, float dt, Wish &wish, bool free, bool swapped) {
    for (int d = 0; d < 4; ++d) {
        if (!(c.live & (BUTTON_UP << d))) continue;
        if (c.since[d] += dt; free) { // up and down, left and right: one number of `Wish` each
            const float rate = (c.since[d] < CROSS_AFTER ? CROSS_SLOW : CROSS_FAST) / PLAYER_TURN;
            wish.turn_right += d == 3 ? rate : d == 2 ? -rate : 0.0f;
            wish.up += (d == 0 ? rate : d == 1 ? -rate : 0.0f) * (swapped ? -1.0f : 1.0f);
        }
    }
}

// --- running and walking by R3 (law 37.3) ---
constexpr float WALKS_WITH = 0.5f;  // walking is as with the stick pushed half way
constexpr float RUNS_SAID = 2.0f;   // seconds the short line says that it runs again

void steer(Game &g, const Input &in, float dt, bool busy) {
    g.pace = 0;
    if (g.eyes.sight) return;
    const story::State &s = *g.story.state;
    const uint16_t held = s.player.held_controls;
    Wish wish{};
    if (!busy) {
        if (in.pressed & BUTTON_R3) g.walking = !g.walking, g.said_running = g.walking ? 0.0f : RUNS_SAID; // R3: running or walking
        if (!(held & NO_WALKING)) wish.ahead = in.move_y, wish.right = in.move_x;
        const float quick = 0.2f * float(int(g.menus.options.turning)) * (1 - 0.45f * g.battle.arms.aim); // a steady hand
        if (!(held & NO_LOOKING) && !g.lock.who) wish.turn_right = in.look_x * quick, wish.up = in.look_y * (g.menus.options.swapped ? -quick : quick);
        cross_turn(g.cross, dt, wish, !(held & NO_LOOKING) && !g.lock.who, g.menus.options.swapped); // it aims, unless the lock has the view
    }
    if (float yaw, pitch; !busy) {
        limb_sway(g, dt, yaw, pitch);
        g.me.yaw = angle(g.me.yaw + yaw), g.me.pitch = clamp(g.me.pitch + pitch, -1.3f, 1.3f);
    }
    const Walker *with = s.talk.who ? people_find(g, s.talk.who) : nullptr;
    if (with) { // the eyes go to who speaks
        float eye[3], face[3];
        head_of(g, eye);
        people_face(*with, face);
        const float x = face[0] - eye[0], y = face[1] - eye[1], z = face[2] - eye[2], how = 1.0f - expf(-dt * 5.0f);
        g.me.yaw = angle(g.me.yaw + angle(atan2f(y, x) - g.me.yaw) * how);
        g.me.pitch += (atan2f(z, sqrtf(x * x + y * y)) - g.me.pitch) * how;
    }
    if (seat_of(g)) {
        player_look(g.me, wish, dt);
        if (fabsf(wish.ahead) + fabsf(wish.right) < 0.5f) return;
        const float yaw = g.me.yaw;
        put(g, g.stood, yaw);
        return;
    }
    if (held & NO_SNEAKING) sneak(g, false);
    else if (!busy && in.pressed & BUTTON_L3) sneak(g, !g.me.low);
    if (g.walking && !g.heavy) { // R3: as with a stick pushed half way, whatever the stick says; a smaller push stays as it is. Who carries too much walks already
        const float size = sqrtf(wish.ahead * wish.ahead + wish.right * wish.right);
        if (size > WALKS_WITH) wish.ahead *= WALKS_WITH / size, wish.right *= WALKS_WITH / size;
    }
    if (g.me.low || g.heavy || limb_speed(g, player(g)) < 1) { // of what the stick asks, not of what is cut off; and who walks anyway with too much is not slower for it
        const float slow = slowness(g) / fmaxf(sqrtf(wish.ahead * wish.ahead + wish.right * wish.right), g.heavy ? PLAYER_WALKS / PLAYER_SPEED : 1.0f);
        wish.ahead *= slow, wish.right *= slow;
    }
    if (!busy && in.pressed & BUTTON_TRIANGLE && !(held & NO_WALKING)) player_jump(g.me);
    const Player was = g.me;
    const float *const before = was.feet;
    player_move(g.me, g.room, wish, dt);
    if (dt > 0) g.pace = sqrtf((g.me.feet[0] - before[0]) * (g.me.feet[0] - before[0]) + (g.me.feet[1] - before[1]) * (g.me.feet[1] - before[1])) / dt;
    push_out(g);
    const float to[3] = {g.me.feet[0], g.me.feet[1], g.me.feet[2]};
    if (g.land && land_keep(*g.land, g.me.feet, before)) {
        ++g.taken_back;
        if (land_ends(g.land->file, to)) along(g, was, to, wish, dt), menus_tell(g.menus, g.story, TOLD_BORDER);
    }
    const float x = g.me.feet[0] - before[0], y = g.me.feet[1] - before[1];
    if (g.me.grounded && !was.grounded) g.walked = STRIDE; // it is heard where somebody lands
    if (!g.me.grounded || (g.walked += sqrtf(x * x + y * y)) < STRIDE) return;
    g.walked = 0;
    happens(g, ++g.noisy.foot & 1 ? Cue::STEP_RIGHT : Cue::STEP, 0, nullptr);
}

// Where the player's eyes are `age` seconds after a sight began.
void sight_at(const Game &g, const story::Sight &s, float age, float at[3], float turn[4]) {
    const story::SightPoint *p = story::table<story::SightPoint>(g.story.file, story::SIGHT_POINTS) + s.first;
    const float all = float(s.points), t = s.again ? fmodf(age * float(s.rate), all) : fminf(age * float(s.rate), all - 1);
    const int i = int(t), next = i + 1 < s.points ? i + 1 : s.again ? 0 : i;
    const story::SightPoint &a = p[i], &b = p[next];
    const float k = t - float(i);
    float side = 0;
    for (int n = 0; n < 4; ++n) side += float(a.turn[n]) * float(b.turn[n]);
    for (int n = 0; n < 3; ++n) at[n] = (float(a.at[n]) * (1 - k) + float(b.at[n]) * k) / 16;
    for (int n = 0; n < 4; ++n) turn[n] = (float(a.turn[n]) * (1 - k) + float(b.turn[n]) * (side < 0 ? -k : k)) / 32767;
}

void look_by(Game &g, const story::Sight *next) {
    Eyes &e = g.eyes;
    if (e.sight && !next) { // goes on from what was seen last
        const Camera c = camera_of(g);
        g.me.yaw = c.yaw, g.me.pitch = clamp(c.pitch, -1.3f, 1.3f);
    }
    e.mix = e.sight ? 0.0f : 1.0f;
    memcpy(e.was_at, e.at, sizeof e.at);
    memcpy(e.was_turn, e.turn, sizeof e.turn);
    e.sight = next;
    e.age = 0;
}

// A package that a script gave the player may have their eyes move by themselves.
void eyes_go(Game &g, float dt) {
    Eyes &e = g.eyes;
    const story::Sight *all = story::table<story::Sight>(g.story.file, story::SIGHTS), *end = all + story::count(g.story.file, story::SIGHTS);
    if (const Form package = g.story.persons[0].ordered; package != e.package) {
        e.package = package;
        const story::Sight *next = all;
        while (next != end && (!package || next->package != package)) ++next;
        if (next != end) look_by(g, next);
        else if (e.sight && e.sight->again) look_by(g, nullptr);
    }
    if (!e.sight) return;
    e.age += dt;
    if (!e.sight->again && e.age * float(e.sight->rate) >= float(e.sight->points)) {
        const story::Sight *next = e.sight + 1;
        if (e.sight->package != e.package) return look_by(g, nullptr);
        if (next != end && next->package == e.package) look_by(g, next);
    }
    e.mix = fminf(e.mix + dt * 3.0f, 1.0f);
    sight_at(g, *e.sight, e.age, e.at, e.turn);
    float side = 0;
    const float k = e.mix * e.mix * (3 - 2 * e.mix);
    for (int i = 0; i < 4; ++i) side += e.turn[i] * e.was_turn[i];
    for (int i = 0; i < 3; ++i) e.at[i] = e.was_at[i] * (1 - k) + e.at[i] * k;
    for (int i = 0; i < 4; ++i) e.turn[i] = e.was_turn[i] * (side < 0 ? k - 1 : 1 - k) + e.turn[i] * k;
}

// Which square of the land it is now.
void cross(Game &g) {
    const Form now = g.story.state->place, to = square_at(g, now, g.me.feet);
    if (to != now) g.story.enter(to);
}

void touch(Game &g) {
    for (int i = 0; i < g.trigger_count && !g.travels; ++i) {
        Trigger &t = g.triggers[i];
        const bool on = g.story.visible(t.form);
        for (uint32_t k = 0; k <= PEOPLE && !g.travels; ++k) {
            const Walker *w = k ? &g.people.list[k - 1] : nullptr;
            if (w && !w->who) continue;
            const uint16_t bit = uint16_t(1u << k), was = t.inside & bit;
            const Form who = w ? w->who : player(g);
            if (on && inside(g, t.form, w ? w->body : g.me)) {
                t.inside |= bit;
                if (!was) g.story.touch(t.form, who, story::Story::TOUCH_BEGINS);
                g.story.touch(t.form, who, story::Story::TOUCHES);
            } else if (was) {
                t.inside &= uint16_t(~bit);
                g.story.touch(t.form, who, story::Story::TOUCH_ENDS);
            }
        }
    }
}

// --- what the story wants ---

void carry_out(Game &g, const Wanted &w) {
    const Form me = player(g);
    switch (w.what_to_do) {
    case Do::SPEAK:
        g.talker = w.who;
        return hear_line(g, Heard::LINE, w.who, w.clip);
    case Do::HUSH: return hear_line(g, Heard::HUSH, w.who, 0);
    case Do::CHANGED:
        if (w.who == me) {
            const PlacedNow &now = g.story.placed_now(me);
            if (!g.travels && ground(g, now.at)) put(g, now.at, turned(now.yaw));
            else if (!g.travels) play_go(g, now.place, now.at, turned(now.yaw)); // far away in the same land
        } else if (g.story.person(w.who)) people_moved(g, w.who);
        else g.gathers = true;
        return;
    case Do::TRAVEL: {
        const PlacedNow &now = g.story.placed_now(me);
        play_go(g, w.what, now.at, turned(now.yaw));
        return;
    }
    case Do::USED:
        if (w.who == me) used(g, w.what);
        return;
    case Do::LOOK:
        if (Walker *who = people_find(g, w.who)) who->look = w.what;
        return;
    case Do::DIED:
    case Do::ROSE:
        g.people.next_gather = 0;
        return;
    case Do::GOAL:
        if ((int(w.seconds) & (story::GOAL_SHOWN | story::GOAL_DONE)) == story::GOAL_SHOWN) follow(g.story, w.what);
        [[fallthrough]];
    case Do::QUEST:
    case Do::KEEP: g.save = true, g.again = false; return;
    default: return;
    }
}

} // namespace

Frame frame_of(const Game &g, const Solid &s) {
    Frame f = frame_of(g, s.form);
    if (s.open <= 0.0f) return f;
    const float how = s.open * s.open * (3 - 2 * s.open) * 1.6f, c = cosf(how), n = sinf(how);
    for (int k = 0; k < 3; ++k) {
        const float x = f.axis[0][k], y = f.axis[1][k];
        f.axis[0][k] = c * x + n * y;
        f.axis[1][k] = c * y - n * x;
    }
    return f;
}

bool part_bounds(const ModelHeader *m, uint32_t part, float *low, float *high) {
    if (!m || part >= m->parts) return false;
    const ModelPart &p = model_table<ModelPart>(m, m->part_offset)[part];
    const RoomBatch *b = model_table<RoomBatch>(m, m->batch_offset) + p.first;
    for (uint32_t i = 0; i < p.count; ++i)
        for (int k = 0; k < 3; ++k) {
            low[k] = i ? fminf(low[k], b[i].min[k]) : b[i].min[k];
            high[k] = i ? fmaxf(high[k], b[i].max[k]) : b[i].max[k];
        }
    return p.count > 0;
}

// A closed door on the line.
static bool door_between(const Game &g, const float *from, const float *dir, float far) {
    for (int i = 0; i < g.solid_count; ++i) {
        const Solid &s = g.solids[i];
        if (placed(g, s.form).type != story::PLACED_DOOR || s.open > 0.4f || !g.story.visible(s.form)) continue;
        const Frame f = frame_of(g, s);
        const float to[3] = {from[0] - f.at[0], from[1] - f.at[1], from[2] - f.at[2]};
        float begin = 0, end = far;
        for (int k = 0; k < 3; ++k) {
            const float at = dot(to, f.axis[k]), go = dot(dir, f.axis[k]), by = 1 / (fabsf(go) < 1e-6f ? 1e-6f : go);
            const float a = (s.low[k] - at) * by, b = (s.high[k] - at) * by;
            begin = fmaxf(begin, fminf(a, b));
            end = fminf(end, fmaxf(a, b));
        }
        if (begin <= end) return true;
    }
    return false;
}

bool free_way(const Game &g, const float *eye, const float *to, float spare) {
    float dir[3] = {to[0] - eye[0], to[1] - eye[1], to[2] - eye[2]};
    const float far = sqrtf(dot(dir, dir));
    if (far - spare < 1.0f) return true;
    for (float &d : dir) d /= far;
    if (g.land && land_sees(*g.land, eye, dir, far - spare) < far - spare) return false;
    RayHit hit;
    return !door_between(g, eye, dir, far - spare) && !ray_room(g.room, eye, dir, far - spare, hit);
}

Camera camera_of(const Game &g) {
    Camera c{};
    const Eyes &e = g.eyes;
    if (!e.sight) {
        if (g.behind.on) memcpy(c.eye, g.behind.eye, sizeof c.eye);
        else head_of(g, c.eye);
        c.yaw = g.me.yaw, c.pitch = g.me.pitch;
        c.closer = CLOSEST * g.battle.arms.aim;
        if (aiming_shows(g.aiming)) aiming_view(g, c.yaw, c.pitch, c.closer);
        if (aiming_plays(g.aiming)) framed_view(g, c);
        c.pitch += g.battle.arms.kick * 0.012f;
        if (const float falls = fminf(g.dying * 1.4f, 1.0f); !g.behind.on) c.eye[2] -= 80 * falls * falls, c.roll = 0.6f * falls * falls;
        return c;
    }
    const float sy = sinf(g.me.yaw), cy = cosf(g.me.yaw), all = dot(e.turn, e.turn) + e.turn[3] * e.turn[3], n = all > 1e-6f ? 2 / all : 0;
    const float x = e.turn[0], y = e.turn[1], z = e.turn[2], w = e.turn[3];
    const float axis[3][3] = {{1 - n * (y * y + z * z), n * (x * y + w * z), n * (x * z - w * y)}, {n * (x * y - w * z), 1 - n * (x * x + z * z), n * (y * z + w * x)}, {}};
    float out[3][3]; // in the room: to the right, ahead, and where the eyes are
    for (int i = 0; i < 3; ++i) {
        const float *v = i == 2 ? e.at : axis[i];
        out[i][0] = sy * v[0] + cy * v[1], out[i][1] = sy * v[1] - cy * v[0], out[i][2] = v[2];
    }
    for (int i = 0; i < 3; ++i) c.eye[i] = g.me.feet[i] + out[2][i];
    c.yaw = atan2f(out[1][1], out[1][0]);
    c.pitch = asinf(clamp(out[1][2], -1, 1));
    const View level = view_of(c);
    c.roll = -atan2f(dot(out[0], level.up), dot(out[0], level.right));
    return c;
}

Solid *door_ahead(Game &g, const float from[3], const float way[2], float far) {
    for (int i = 0; i < g.solid_count; ++i) {
        Solid &s = g.solids[i];
        if (placed(g, s.form).type != story::PLACED_DOOR || s.open > 0.4f || !g.story.visible(s.form)) continue;
        const Frame f = frame_of(g, s);
        const float x = from[0] - f.at[0], y = from[1] - f.at[1], z = from[2] - f.at[2];
        if (z + PLAYER_STEP > s.high[2] || z + PLAYER_HEIGHT < s.low[2]) continue;
        // Its box, wider by a body, and the line in the door's own space.
        float begin = 0.0f, end = far;
        for (int k = 0; k < 2; ++k) {
            const float at = x * f.axis[k][0] + y * f.axis[k][1], go = way[0] * f.axis[k][0] + way[1] * f.axis[k][1];
            const float low = s.low[k] - PLAYER_RADIUS - at, high = s.high[k] + PLAYER_RADIUS - at;
            if (fabsf(go) < 1e-4f) {
                if (low > 0.0f || high < 0.0f) end = -1.0f;
                continue;
            }
            begin = fmaxf(begin, fminf(low / go, high / go));
            end = fminf(end, fmaxf(low / go, high / go));
        }
        if (begin <= end) return &s;
    }
    return nullptr;
}

void eye_of(const Game &g, float eye[3]) {
    const Camera c = camera_of(g);
    memcpy(eye, c.eye, sizeof c.eye);
}

void head_of(const Game &g, float eye[3]) {
    if (g.eyes.sight) return eye_of(g, eye);
    player_eye(g.me, eye);
    if (seat_of(g)) eye[2] = g.me.feet[2] + SEATED_EYE;
}

uint16_t room_of(const Game &g, Form place) {
    const story::Place *p = place_of(g, place);
    return p ? p->room : story::NO_ROOM;
}

Form square_at(const Game &g, Form place, const float feet[3]) {
    const story::Place *now = place_of(g, place);
    if (!now || !now->world) return place;
    const int x = int(floorf(feet[0] / SQUARE)), y = int(floorf(feet[1] / SQUARE));
    if (x == now->x && y == now->y) return place;
    const story::Place *all = story::table<story::Place>(g.story.file, story::PLACES);
    for (uint32_t i = 0; i < story::count(g.story.file, story::PLACES); ++i)
        if (all[i].world == now->world && all[i].x == x && all[i].y == y)
            return all[i].room == story::NO_ROOM && now->room != story::NO_ROOM ? place : all[i].form; // beyond the border one stands on the ground of the last square
    return place;
}

Form door_to(const Game &g, Form place, const float from[3], uint16_t area) {
    const story::Placed *all = story::table<story::Placed>(g.story.file, story::PLACED);
    const uint16_t room = room_of(g, place);
    Form best = 0;
    float least = 1e30f;
    for (int i = 0; i < g.door_count; ++i) {
        const story::Placed &p = all[g.doors[i]];
        if (room_of(g, g.story.placed[g.doors[i]].place) != g.number || !g.story.visible(p.form)) continue;
        const story::Place *behind = place_of(g, p.other);
        const float x = p.at[0] - from[0], y = p.at[1] - from[1];
        const bool there = p.other == place || (room != story::NO_ROOM && behind->room == room);
        const bool locked = g.story.placed_now(p.form).flags & story::LOCKED;
        const float far = x * x + y * y + (there ? 0.0f : behind->world ? 1e12f : 1e14f) + (locked ? 1e13f : 0.0f) + (far_from(area, g.areas[i]) ? 3e13f : 0.0f);
        if (far < least) least = far, best = p.form;
    }
    return best;
}

// First about z, then y, then x, all clockwise.
Frame standing(const float at[3], const float turn[3]) {
    const float cx = cosf(turn[0]), sx = sinf(turn[0]), cy = cosf(turn[1]), sy = sinf(turn[1]), cz = cosf(turn[2]), sz = sinf(turn[2]);
    Frame f;
    const float axis[3][3] = {
        {cy * cz, -cx * sz + sx * sy * cz, sx * sz + cx * sy * cz},
        {cy * sz, cx * cz + sx * sy * sz, -sx * cz + cx * sy * sz},
        {-sy, sx * cy, cx * cy},
    };
    memcpy(f.axis, axis, sizeof axis);
    memcpy(f.at, at, sizeof f.at);
    return f;
}

void hear_line(Game &g, Heard::Kind kind, Form who, uint32_t clip) {
    if (g.heard_count == HEARD) {
        ++g.lost;
        return;
    }
    Heard &h = g.heard[g.heard_count++];
    h = {kind, 0, clip, {}};
    if (!g.story.is(who, Kind::PLACED)) return;
    if (const Walker *w = people_find(g, who)) {
        h.who = who;
        people_face(*w, h.at);
    } else if (room_of(g, g.story.placed_now(who).place) == g.number) {
        h.who = who;
        memcpy(h.at, g.story.placed_now(who).at, sizeof h.at);
    } // whoever speaks from elsewhere is heard everywhere
}

void play_open(Game &g, const story::Header *file, void *memory) {
    const ActsHeader *acts = g.life.acts; // told once by the outside, for every game
    const AimHeader *aims = g.aims;       // the same
    const uint32_t maps = g.ways.number;  // whoever outlives the game may still know a triangle of its map: bot.h does
    new (&g) Game();
    g.life.acts = acts;
    g.aims = aims;
    g.ways.number = maps;
    g.number = g.to_room = story::NO_ROOM;
    people_clear(g.people);
    sever_clear(g.sever);
    g.battle.random = 0x2545f491;
    g.noisy.random = 0x5bd1e995;
    g.story.open(file, memory);
    g.story.before_death = sever_before_death;
    g.story.before_death_to = &g;
    g.story.aims = aims != nullptr;
    g.kept = static_cast<uint8_t *>(memory) + story::Story::needs(file);
    doors_find(g);
    g.story.begin();
    g.story.look_every = 1.0f;
    menus_start(g.menus);
    hints_reset(g.hints);
    lock_reset(g.lock);
    g.hud.rounds = g.hud.spare = -1;
}

void play_resume(Game &g, const float *at, float yaw, float pitch) {
    g.trigger_count = g.solid_count = 0; // nobody is in them, and they stand as the story says
    g.resumes = true;
    g.arrival_pitch = pitch;
    play_go(g, g.story.placed_now(player(g)).place, at, yaw);
}

void play_begin(Game &g, const story::Header *file, void *memory) {
    play_open(g, file, memory);
    const Form *known = story::table<Form>(file, story::KNOWN);
    if (room_of(g, known[story::START_PLACE]) != story::NO_ROOM) g.story.placed_now(known[story::PLAYER]).place = known[story::START_PLACE];
    const Form first = known[story::START_QUEST];
    g.story.start_quest(first);
    // The original does this from the title: what the quest does at its stage 0 is how a new game begins.
    if (g.story.is(first, Kind::QUEST)) {
        const story::Quest &q = story::table<story::Quest>(file, story::QUESTS)[g.story.index(first)];
        if (q.stages && story::table<story::Stage>(file, story::STAGES)[q.first_stage].number == 0) g.story.set_stage(first, 0);
    }
    // It may have said where, too.
    const PlacedNow &now = g.story.placed_now(known[story::PLAYER]);
    g.travels = true;
    play_go(g, now.place, now.at, turned(now.yaw));
    eyes_go(g, 0);
    // Who dies before the first calm moment begins again (law 12.29).
    memcpy(g.kept, static_cast<const void *>(g.story.state), story::Story::needs(file));
    g.keeps = 1;
}

// A new game over one that was begun (49.1): the same, and exactly the options that the title showed are the game's again, the view
// among them. They are the player's, as they are over a death (keep.cpp), not the story's.
void play_again(Game &g, Menus &m, const story::Header *file, void *memory) {
    const Options options = m.options;
    const bool behind = g.story.state->player.behind;
    play_begin(g, file, memory);
    m.options = options;
    g.story.state->player.behind = behind;
}

void play_arrive(Game &g, const RoomHeader *room, const PackHeader *pack, void *memory, const Land *land) {
    for (int i = 0; i < g.solid_count; ++i)
        if (g.solids[i].shuts) g.story.placed_now(g.solids[i].form).flags &= uint16_t(~story::OPEN);
    g.room = room;
    g.land = land;
    g.pack = pack;
    g.models = pack ? pack_models(pack) : nullptr;
    g.number = g.to_room;
    g.trigger_count = g.solid_count = 0;
    if (land) glow_even(g.glow, land->file->light); // its vertices may be packets already
    else glow_open(g.glow, room);
    seen_reset(g.seen);
    ways_open(g.ways, pack_ways(pack), memory);
    doors_here(g);
    minds_leave(g);
    people_clear(g.people);
    people_pack_air(g.people, pack);
    sever_clear(g.sever);
    g.behind = {};
    minds_clear(g.battle);
    aiming_off(g);
    shake_clear(g.shake);
    hints_clear_fight(g.hints);
    lock_drop_load(g.lock, g.lock.l1);
    day_fade_reset(g.day_fade);
    g.calm_since = 0.0f;
    g.ending_won = ending_check(g.story);
    come(g);
}

int play_look(const Game &g) {
    const story::Story &s = g.story;
    int n = 0;
    Form race = s.state->player.race;
    bool female = s.state->player.female != 0;
    menus_looks(g.menus, race, female);
    for (uint32_t i = 1; i < story::count(s.file, story::FORMS) && i != race; ++i) n += s.is(Form(i), Kind::RACE) && s.forms[i].flags & story::RACE_OFFERED;
    return 2 * n + female;
}

void play_dress(Game &g, const ActorHeader *file, const ActorHeader *hands) {
    g.hands = hands;
    Walker &w = g.behind.body;
    w = {};
    w.who = player(g);
    w.file = file;
    w.extent = file ? actor_extent(file) : 0.0f;
    w.body = g.me;
    w.mix = 1.0f;
    w.game_mix = 1.0f;
    w.game_time = w.time;
    w.gait_view = w.body.yaw;
    people_air_dress(w);
}

void play_ground(Game &g, const RoomHeader *room) {
    g.room = room;
    seen_reset(g.seen);
    g.loose = true;
}

void play_loose(Game &g, const RoomPicture &picture, LandTable *land) {
    g.loose = false;
    const story::Placed *all = story::table<story::Placed>(g.story.file, story::PLACED);
    const uint16_t *known = story::table<uint16_t>(g.story.file, story::LOOSE), *const end = known + story::count(g.story.file, story::LOOSE);
    const auto number = [&](const uint16_t *k) { return g.story.forms[all[*k].form].id; };
    for (uint32_t i = 0; land && i < land->thing_count; ++i) {
        LandThing &thing = land->things[i];
        const uint32_t id = terrain_number(thing);
        const uint16_t *const k = std::lower_bound(known, end, id, [&](const uint16_t &a, uint32_t b) { return number(&a) < b; });
        thing.gone = k != end && number(k) == id && !g.story.visible(all[*k].form);
    }
    const LooseList list = loose_list(picture.room);
    for (uint32_t i = 0; i < list.count; ++i) { // both are in the order of the numbers
        const RoomLoose &thing = list.things[i];
        while (known != end && number(known) < thing.id) ++known;
        if (known == end) return;
        if (number(known) == thing.id) loose_show(picture, thing, g.story.visible(all[*known].form));
    }
}

// #192.2 (24.2): living enemy under the cross with a free line (display-only, 1 ray / 0.1 s, immediate on change).
Form enemy_under_cross(Game &g, bool active, float dt) {
    CrossEnemy &ce = g.cross_enemy;
    if (!active) {
        ce.who = 0;
        ce.seen = false;
        ce.ray_wait = 0.0f;
        return 0;
    }
    constexpr float REACH = 3500.0f, RAY_INTERVAL = 0.1f;
    float eye[3], head[3];
    eye_of(g, eye);
    head_of(g, head);
    const float cp = cosf(g.me.pitch), ahead[3] = {cosf(g.me.yaw) * cp, sinf(g.me.yaw) * cp, sinf(g.me.pitch)};
    const float past = (head[0] - eye[0]) * ahead[0] + (head[1] - eye[1]) * ahead[1] + (head[2] - eye[2]) * ahead[2];
    if (past > 0.0f)
        for (int k = 0; k < 3; ++k) eye[k] += ahead[k] * past;
    Form cand = 0;
    float best_t = REACH, hit_pt[3] = {};
    for (uint32_t i = 0; i < PEOPLE; ++i) {
        const Walker &w = g.people.list[i];
        if (!w.who || !aiming_alive(g, int(i), w.who)) continue;
        float feet[4];
        people_seen(w, feet);
        const float r = fmaxf(w.file->reach, 18.0f), h = w.file->height;
        const float lo[3] = {feet[0] - r, feet[1] - r, feet[2]}, hi[3] = {feet[0] + r, feet[1] + r, feet[2] + h};
        float enter = 0.0f, leave = best_t;
        bool miss = false;
        for (int k = 0; k < 3; ++k) {
            if (fabsf(ahead[k]) < 1e-6f) {
                if (eye[k] < lo[k] || eye[k] > hi[k]) { miss = true; break; }
                continue;
            }
            const float inv = 1.0f / ahead[k], a = (lo[k] - eye[k]) * inv, b = (hi[k] - eye[k]) * inv;
            enter = fmaxf(enter, fminf(a, b));
            leave = fminf(leave, fmaxf(a, b));
        }
        if (miss || enter > leave || enter >= best_t) continue;
        best_t = enter;
        cand = w.who;
        for (int k = 0; k < 3; ++k) hit_pt[k] = eye[k] + ahead[k] * enter;
    }
    if (!cand) {
        ce.who = 0;
        ce.seen = false;
        ce.ray_wait = 0.0f;
        return 0;
    }
    if (cand != ce.who) {
        ce.who = cand;
        ce.seen = free_way(g, eye, hit_pt, 4.0f);
        ce.ray_wait = RAY_INTERVAL;
        ++ce.rays;
    } else if ((ce.ray_wait -= dt) <= 0.0f) {
        ce.seen = free_way(g, eye, hit_pt, 4.0f);
        ce.ray_wait = RAY_INTERVAL;
        ++ce.rays;
    }
    return ce.seen ? ce.who : Form(0);
}

void play_step(Game &g, const Input &pad, float real) {
    g.heard_count = g.happen_count = 0;
    if (g.travels || !g.room) return shake_clear(g.shake), lock_drop_load(g.lock, (pad.held & BUTTON_L1) != 0);
    StrikeCache strike_cache;
    ++g.steps;
    story::Story &s = g.story;
    const Form me = player(g);
    // While aimed shots leave the world goes slower, and only what opens the pause is heard.
    const bool plays = aiming_plays(g.aiming);
    Input in = plays ? Input{0, g.aiming.runs ? 1.0f : 0.0f, 0, 0, uint16_t(pad.held & BUTTON_START), uint16_t(pad.pressed & BUTTON_START)} : pad;
    // While L1 is held and a gun is out, the cross aims, and nothing else (law 37.2): its ways are taken out of this step, so that
    // they change no weapon, eat nothing and wait for nothing. Let go of L1, and a way still held does not come back by itself.
    Cross &key = g.cross;
    key.live = cross_aims(g, in) ? uint16_t(in.held & (BUTTON_UP | BUTTON_DOWN | BUTTON_LEFT | BUTTON_RIGHT)) : 0;
    key.fresh = uint16_t(key.live & in.pressed);
    in.pressed = uint16_t(in.pressed & ~key.live);
    for (int d = 0; d < 4; ++d)
        if (!(key.live & (BUTTON_UP << d))) key.since[d] = 0.0f; // its time counts only while it aims: a page, a halt, the eyes or an aimed shot begin it again
    const float dt = plays ? real * aiming_speed(g.aiming) : real;
    const bool busy = menus_step(g.menus, s, in, real) || s.halted() || g.dying > 0;
    g.said_running = fmaxf(g.said_running - dt, 0.0f); // the line that says it runs again goes away by itself
    s.level = g.menus.options.level;
    const bool was_still = menus_hold(g.menus), page_still = was_still || s.state->menu || s.state->boxes, flies_still = page_still || s.state->talk.who;
    if (!was_still) weigh(g, dt);
    steer(g, in, was_still ? 0 : dt, busy); // who opens a page in the air hangs there
    ways_step(g.ways);
    if (!flies_still) knocked_step(g, dt), blast_step(g, dt), sever_step(g, dt);
    if (!page_still) swing(g, dt);
    if (!was_still) minds_step(g, dt), people_step(g, dt);
    if (!was_still) {
        lands(g, me, g.me);
        for (Walker &w : g.people.list)
            if (w.who) lands(g, w.who, w.body);
    }
    Input as_pushed = in; // the page of looks turns one's own body by the stick as it is pushed, as ever: a page is no look that begins slowly (37.1)
    as_pushed.look_x = pushed_x(in), as_pushed.look_y = pushed_y(in);
    behind_turn(g, as_pushed, dt);
    if (!was_still || behind_front(g)) behind_body(g, dt);
    if (!busy && in.pressed & BUTTON_R2 && !(s.state->player.held_controls & NO_CHANGING)) s.state->player.behind ^= 1;
    behind_step(g, dt);
    aiming_step(g, pad, dt, busy, was_still);
    g.menus.quiet = aiming_plays(g.aiming);
    const bool stands_still = menus_hold(g.menus);
    const bool froze = !was_still && stands_still;
    if (pad.pressed & BUTTON_L2 && g.aims) g.hints.l2_pressed = true;
    // The lock takes the cross as it takes the stick (law 37.2): one way, the next enemy on that side; held up or down, along the body.
    Input held = in;
    if (key.fresh & BUTTON_RIGHT) held.push_x = held.look_x = 1.0f; // one picture, a whole push
    else if (key.fresh & BUTTON_LEFT) held.push_x = held.look_x = -1.0f;
    if (key.live & BUTTON_UP) held.look_y += 1.0f;
    if (key.live & BUTTON_DOWN) held.look_y -= 1.0f;
    lock_step(g, held, stands_still ? 0 : dt, busy, stands_still);
    if (!stands_still) weapon_step(g, in, dt, busy); // after the camera: the shot goes to what lies under the cross
    s.state->player.sneaks = g.me.low;
    // Everybody is where this picture shows them; now what follows from it.
    s.is_at(me, g.me.feet, turned(g.me.yaw));
    s.stands = g.me.grounded && !g.travels;
    cross(g);
    if (!busy && !froze) touch(g);
    g.aim = busy || froze || plays || g.eyes.sight || s.state->player.held_controls & NO_NAMES ? Form(0) : look_for(g);
    const Camera looked = camera_of(g);
    // Who may not walk may not use anything: a door would lead away from the script that gives the walking back.
    // Nor is a press meant for the world that comes right after a page: who hurried through a talk would begin it again.
    const bool uses = !froze && (in.pressed & BUTTON_CROSS) && menus_uses(g.menus, g.aim);
    g.used = uses && !(s.state->player.held_controls & NO_WALKING) ? g.aim : Form(0);
    if (g.used) menus_activate(g.menus, s, g.used, me);
    Flying *const lies = busy || g.aim || g.eyes.sight || s.state->player.held_controls & NO_NAMES ? nullptr : blast_look(g);
    const int pile = busy || g.aim || lies || g.eyes.sight || s.state->player.held_controls & NO_NAMES ? -1 : laid_look(g);
    const char *const lying = lies ? s.name_of(lies->item) : pile >= 0 ? s.name_of(s.state->laid_now[pile].item) : nullptr;
    if (lies && uses && s.give(me, lies->item, 1)) lies->item = 0;
    if (pile >= 0 && uses) s.take_laid(pile);
    const bool asks = !busy && !plays && in.pressed & BUTTON_DOWN, lies_down = rest_in_bed(g);
    if (!stands_still) {
        s.voice(g.voice_left); // what the console said before this step (39.1)
        s.tick(dt);
    }
    if (asks) rest_ask(g); // after the tick: a talk or a box may have begun in it
    rest_step(g, real);
    // The clock of a rest jumps every half second. The light waits for its end: one dark moment, not one for each hour.
    const bool rests = g.menus.own == Page::REST && g.menus.hours.goes;
    day_fade_step(g.day_fade, rests ? g.day_fade.last_hour : game_hour(s), g.land != nullptr && g.menus.options.day_night, real);
    bool took_item = false;
    for (Wanted w; s.next(w);) {
        if (w.what_to_do == story::Do::BELONGINGS && w.who == me && w.number > 0) took_item = true;
        menus_told(g.menus, s, w);
        noises_told(g, w);
        carry_out(g, w);
    }
    if (!stands_still) eyes_go(g, dt);
    if (!stands_still) life_step(g, dt);
    if (g.gathers && !g.travels) gather(g);
    g.gathers = false;
    behind_step(g, 0); // the story may have moved the player, a thing, or the view
    const Camera now = camera_of(g);
    if (g.aim && (!s.visible(g.aim) || memcmp(looked.eye, now.eye, sizeof now.eye) || looked.yaw != now.yaw || looked.pitch != now.pitch)) g.aim = 0; // not under the cross any more
    g.hud.name = g.aim ? s.name_of(g.aim) : lying;
    g.hud.useless = g.aim && useless(g, g.aim);
    g.hud.verb = g.aim ? verb(g, g.aim, g.label, sizeof g.label) : lying ? "Take" : nullptr;
    g.hud.yaw = g.me.yaw;
    g.hud.away = g.eyes.sight != nullptr || s.state->player.held_controls & NO_WALKING;
    g.hud.sight = !busy && !(aiming_plays(g.aiming) && g.aiming.behind);
    g.hud.known = g.me.low ? 1 + int(minds_know(g)) : 0;
    g.hud.sneak = g.me.low && g.menus.options.hints ? uint8_t(1 + int(minds_sneak(g))) : 0;
    g.hud.walks = !g.menus.options.hints ? 0 : g.walking ? 1 : g.said_running > 0.0f ? 2 : 0; // R3: the line says which (law 37.3)
    aiming_tell(g);
    g.hud.locked = g.lock.who != 0;
    const Form shot_at = aiming_whom(g);
    const bool cross_on = !shot_at && !g.lock.who && g.battle.arms.out && weapon_can(g) && !busy && !g.hud.away && g.menus.page == Page::NONE;
    const Form under_cross = enemy_under_cross(g, cross_on, stands_still ? 0.0f : dt);
    const Form bar_who = shot_at ? shot_at : g.lock.who ? g.lock.who : under_cross ? under_cross : (g.battle.target_left > 0.0f ? g.battle.target : Form(0));
    if (bar_who && s.is(bar_who, Kind::PLACED)) {
        const bool is_lock = shot_at || bar_who == g.lock.who || bar_who != g.battle.target;
        const bool dead_now = !is_lock && ((s.placed_now(bar_who).flags & story::DEAD) != 0 || s.value(bar_who, story::HEALTH) <= 0.0f);
        const float most = s.health_most(bar_who);
        const float hp = dead_now ? 0.0f : (most > 0.0f ? clamp(s.value(bar_who, story::HEALTH) / most, 0.0f, 1.0f) : 0.0f);
        if (!is_lock) {
            if (dead_now && !g.battle.target_dead) g.battle.target_dead = true, g.battle.target_left = fminf(g.battle.target_left, 1.0f);
            g.battle.target_health = hp;
        }
        g.hud.hit_name = s.name_of(bar_who);
        g.hud.hit_health = hp;
        g.hud.hit_dead = !is_lock && g.battle.target_dead;
        const bool anatomy = s.odds(story::POINT_SEE_HEALTH, 0).plus > 0.0f;
        g.hud.hit_anatomy = anatomy;
        if (anatomy) {
            float threshold = 0.0f, resistance = 0.0f;
            s.protection(bar_who, threshold, resistance);
            g.hud.hit_hp = dead_now ? 0.0f : fmaxf(s.value(bar_who, story::HEALTH), 0.0f);
            g.hud.hit_dt = fmaxf(threshold, 0.0f);
        } else {
            g.hud.hit_hp = 0.0f;
            g.hud.hit_dt = 0.0f;
        }
        const bool show_tag = bar_who == g.battle.target && g.battle.hit_tag_left > 0.0f && g.battle.hit_tag != 0;
        g.hud.hit_tag = show_tag ? g.battle.hit_tag : 0;
        g.hud.hit_limb = show_tag ? g.battle.hit_limb : 0;
        g.hud.hit_tag_fade = show_tag && g.battle.hit_tag_left < 0.3f ? uint8_t((1.0f - g.battle.hit_tag_left / 0.3f) * 255.0f + 0.5f) : uint8_t(0);
    } else {
        g.hud.hit_name = nullptr;
        g.hud.hit_health = 0.0f;
        g.hud.hit_dead = false;
        g.hud.hit_anatomy = false;
        g.hud.hit_hp = 0.0f;
        g.hud.hit_dt = 0.0f;
        g.hud.hit_tag = 0;
        g.hud.hit_limb = 0;
        g.hud.hit_tag_fade = 0;
    }
    if (g.menus.page == Page::BOOK) {
        g.hud.map_has_pos = g.hud.map_has_goal = 0;
        const auto *places = story::table<story::Place>(s.file, story::PLACES);
        const story::Placed *all_placed = story::table<story::Placed>(s.file, story::PLACED);
        const auto exterior_link = [&](uint16_t from_room, float &ox, float &oy) -> bool {
            for (int i = 0; i < g.door_count; ++i) {
                const uint16_t idx = g.doors[i];
                const story::Placed &dp = all_placed[idx];
                if (room_of(g, s.placed[idx].place) != from_room || !s.is(dp.other, Kind::PLACE)) continue;
                if (!s.visible(dp.form) || s.refuses(dp.form)) continue;
                if (!places[s.index(dp.other)].world) continue;
                if ((dp.flags & story::PLACED_ONE_LOCK) && dp.link && s.is(dp.link, Kind::PLACED)) {
                    const story::Placed &out = placed(g, dp.link);
                    ox = out.at[0], oy = out.at[1];
                } else {
                    ox = dp.half[0], oy = dp.half[1];
                }
                return true;
            }
            return false;
        };
        if (g.land) g.hud.map_px = g.me.feet[0], g.hud.map_py = g.me.feet[1], g.hud.map_has_pos = 1;
        else if (exterior_link(g.number, g.hud.map_px, g.hud.map_py)) g.hud.map_has_pos = 1;
        if (const Form qf = followed(s)) {
            const story::Quest &q = story::table<story::Quest>(s.file, story::QUESTS)[s.index(qf)];
            const story::Goal *goals = story::table<story::Goal>(s.file, story::GOALS);
            const story::Target *targets = story::table<story::Target>(s.file, story::TARGETS);
            for (int k = q.first_goal + q.goals - 1; k >= q.first_goal && !g.hud.map_has_goal; --k) {
                if ((s.goals[k] & (story::GOAL_SHOWN | story::GOAL_DONE)) != story::GOAL_SHOWN) continue;
                for (int m = goals[k].first_target; m < goals[k].first_target + goals[k].targets; ++m) {
                    const Form to = targets[m].placed;
                    if (!s.is(to, Kind::PLACED) || (targets[m].condition && !s.holds(targets[m].condition, to, 0))) continue;
                    const story::PlacedNow &tnow = s.placed_now(to);
                    if ((tnow.flags & story::GONE) || !s.visible(to)) continue;
                    if (s.is(tnow.place, Kind::PLACE) && places[s.index(tnow.place)].world) {
                        g.hud.map_gx = tnow.at[0], g.hud.map_gy = tnow.at[1], g.hud.map_has_goal = 1;
                        break;
                    }
                    const uint16_t tr = room_of(g, tnow.place);
                    if (tr != story::NO_ROOM && exterior_link(tr, g.hud.map_gx, g.hud.map_gy)) {
                        g.hud.map_has_goal = 1;
                        break;
                    }
                }
            }
        }
    }
    if (g.steps % 8 == 1) marks_find(g), g.ending_won = ending_check(s);
    g.shake.enabled = g.menus.options.shake;
    shake_step(g.shake, real, busy || stands_still || g.menus.page != Page::NONE || (aiming_sees(g.aiming) && !aiming_plays(g.aiming)) || g.travels);
    const bool talking = s.state->talk.who != 0 || s.state->speeches > 0;
    const bool need_fighting = (!g.menus.ended && g.ending_won) || g.menus.options.hints || g.menus.quick.aid;
    bool fighting = false;
    if (need_fighting) {
        for (uint32_t i = 0; i < PEOPLE; ++i) {
            const Walker &w = g.people.list[i];
            if (!w.who || !s.visible(w.who)) continue;
            if (s.placed_now(w.who).flags & (story::DEAD | story::GHOST | story::ASLEEP)) continue;
            if (s.value(w.who, story::HEALTH) <= 0.0f) continue;
            const Foe &f = g.battle.foes[i];
            if (s.person(w.who)->enemy == me || (f.who == w.who && f.enemy == me && f.doing != Foe::CALM)) {
                fighting = true;
                break;
            }
        }
    }
    g.hud.fights = fighting;
    g.hints.enabled = g.menus.options.hints;
    g.hints.lock_enabled = g.menus.options.lock && g.aims != nullptr;
    const bool draw_cond = fighting && !g.battle.arms.out && weapon_can(g);
    const story::Weapon &hw = *g.story.weapon(g.battle.arms.item);
    const bool gun_out = g.battle.arms.out && hw.kind >= story::WEAPON_PISTOL && hw.kind <= story::WEAPON_LAUNCHER;
    const bool lock_cond = g.hints.lock_enabled && gun_out && !g.lock.who && !g.lock.l1 && g.lock.has_target;
    const bool flick_cond = g.hints.lock_enabled && g.lock.who != 0 && g.lock.has_second;
    const uint8_t hint_done = uint8_t((g.battle.arms.out ? 1u : 0u) | (g.lock.learn_pulse & 6u) | (g.aiming.state >= Aiming::CHOOSES ? 1u << 3 : 0u) | (asks ? (lies_down ? 1u << 5 : 1u << 4) : 0u));
    const bool aimed = g.aiming.state != Aiming::OFF;
    const bool bar_blocks = !g.lock.who && g.hud.hit_name && *g.hud.hit_name;
    const bool hint_blocked = busy || aimed || stands_still || g.menus.page != Page::NONE || g.hud.away || g.menus.notes > 0 || talking ||
                              g.aim != 0 || bar_blocks || (g.hud.rounds == 0 && g.hud.spare > 0);
    const uint8_t vats_cond = hints_vats_possible(g) ? uint8_t(1u << 3) : 0u;
    const bool player_still = fabsf(in.move_x) < 1e-4f && fabsf(in.move_y) < 1e-4f &&
                              fabsf(in.look_x) < 1e-4f && fabsf(in.look_y) < 1e-4f &&
                              fabsf(pushed_x(in)) < 1e-4f && fabsf(pushed_y(in)) < 1e-4f &&
                              fabsf(g.pace) < 1.0f;
    const uint8_t rest_cond = fighting ? 0 : lies_down ? uint8_t(1u << 5) : (g.me.grounded && player_still) ? uint8_t(1u << 4) : 0;
    const uint8_t cond = uint8_t((draw_cond ? 1u : 0u) | (lock_cond ? 2u : 0u) | (flick_cond ? 4u : 0u) | vats_cond | rest_cond);
    g.hud.fight_hint = hints_step(g.hints, {stands_still ? 0.0f : dt, fighting, hint_blocked, cond, hint_done, hint_done});
    if (!g.menus.ended) {
        if (g.ending_won && !took_item && !busy && !aimed && !stands_still && g.menus.page == Page::NONE && !s.state->boxes && !s.state->menu && !talking && !fighting) {
            g.calm_since += dt;
            if (g.calm_since >= 20.0f) g.menus.ended = true, g.calm_since = 0.0f, menus_open(g.menus, Page::ENDING);
        } else {
            g.calm_since = 0.0f;
        }
    }
    if (g.aiming.state == Aiming::CHOOSES) g.noisy.vats_pulse += real;
    else g.noisy.vats_pulse = 0.0f;
    noises_step(g, in, dt, stands_still);
    keep_step(g, dt);
}

bool ending_check(const story::Story &s) {
    const story::Quest *qs = story::table<story::Quest>(s.file, story::QUESTS);
    for (uint32_t i = 0; i < story::count(s.file, story::QUESTS); ++i) {
        const uint32_t fid = s.forms[qs[i].form].id;
        if ((fid == 0x00104EAEu || fid == 0x0015EC5Bu) && (s.quests[i].flags & story::COMPLETED) && !(s.quests[i].flags & story::FAILED)) return true;
    }
    return false;
}

bool hints_vats_possible(Game &g) { return g.aims != nullptr && !g.hints.l2_pressed && g.lock.vats_ready; } // #79.4: gated on lock/first hint inside hints.cpp

uint32_t play_digest(const Game &g) {
    const story::Story &s = g.story;
    uint32_t sum = 2166136261u;
    const auto add = [&](uint32_t v) {
        for (int i = 0; i < 4; ++i, v >>= 8) sum = (sum ^ (v & 255)) * 16777619u;
    };
    const auto land = [&](Form at) { // all squares of a land are one: people walk about in it
        const Form world = s.is(at, Kind::PLACE) ? story::table<story::Place>(s.file, story::PLACES)[s.index(at)].world : Form(0);
        return world ? world : at;
    };
    for (uint32_t i = 0; i < story::count(s.file, story::QUESTS); ++i) add(uint32_t(s.quests[i].flags) << 16 | s.quests[i].stage);
    for (uint32_t i = 0; i < story::count(s.file, story::GOALS); ++i) add(s.goals[i]);
    // Not where people are: they walk by themselves, and how far they have come depends on every tenth of a second.
    const story::Placed *all = story::table<story::Placed>(s.file, story::PLACED);
    for (uint32_t i = 0; i < story::count(s.file, story::PLACED); ++i)
        add(uint32_t(s.placed[i].flags & (story::OFF | story::GONE | story::DEAD | story::LOCKED | story::BROKEN)) << 16 | (all[i].type == story::PLACED_PERSON ? 0 : land(s.placed[i].place)));
    uint32_t held = 0; // in any order; how many shots and bandages a fight takes is chance
    for (int i = 0; i < s.state->held; ++i)
        if (const story::Item *item = s.item(s.state->item[i].item); !item || (item->type != story::ITEM_AMMO && item->type != story::ITEM_AID)) held += (uint32_t(s.state->item[i].who) * 65599u + s.state->item[i].item) * 65599u * s.state->item[i].count;
    add(held);
    return sum;
}

// A thing so many times farther away than it is large is not drawn: it would be 8 pixels across.
constexpr float SMALL = 100.0f;
// From so many times its size on it is shown with fewer triangles, if it has a part for that: 40 pixels across.
constexpr float COARSE = 20.0f;

// Visual-only dialogue camera framing: dodges third persons and lifts the speaker's face above the talk plate without altering g.me.
bool hits_walker(const Game &g, const float *from, const float *to, story::Form skip) {
    const float dx = to[0] - from[0], dy = to[1] - from[1], len2 = dx * dx + dy * dy;
    if (len2 < 1e-4f) return false;
    for (const Walker &w : g.people.list) {
        if (!w.who || w.who == skip || w.down > 0.5f || !w.file) continue;
        const float t = clamp(((w.body.feet[0] - from[0]) * dx + (w.body.feet[1] - from[1]) * dy) / len2, 0.02f, 0.98f);
        const float px = from[0] + dx * t - w.body.feet[0], py = from[1] + dy * t - w.body.feet[1];
        const float pz = from[2] + (to[2] - from[2]) * t, h = w.sits ? w.file->height * 0.72f : w.file->height;
        if (px * px + py * py < 18.0f * 18.0f && pz >= w.body.feet[2] && pz <= w.body.feet[2] + h) return true;
    }
    return false;
}
static void talk_camera(const Game &g, const Quads &quads, Camera &cam) {
    const story::Form who = g.story.state->talk.who;
    if (!who || g.eyes.sight || behind_front(g)) return;
    const Walker *with = people_find(const_cast<Game &>(g), who);
    if (!with || !with->file) return;
    float face[3];
    people_face(*with, face);
    const float orig[3] = {cam.eye[0], cam.eye[1], cam.eye[2]};
    bool moved = false;
    if (hits_walker(g, orig, face, who)) {
        const float dx = face[0] - orig[0], dy = face[1] - orig[1], flat = sqrtf(dx * dx + dy * dy);
        if (flat > 1.0f) {
            const float sx = -dy / flat, sy = dx / flat;
            const auto try_cand = [&](const float *cand) {
                if (!free_way(g, orig, cand, BALL_NEAR) || !free_way(g, cand, face, BALL_NEAR) || hits_walker(g, cand, face, who)) return false;
                memcpy(cam.eye, cand, sizeof cam.eye);
                return moved = true;
            };
            static const float sides[] = {28.0f, -28.0f, 48.0f, -48.0f, 68.0f, -68.0f, 92.0f, -92.0f, 118.0f, -118.0f};
            for (float s : sides) {
                const float cand[3] = {orig[0] + sx * s, orig[1] + sy * s, orig[2]};
                if (try_cand(cand)) break;
            }
            if (!moved) {
                static const float steps[] = {0.3f, 0.5f, 0.7f};
                static const float narrows[] = {0.0f, 24.0f, -24.0f, 44.0f, -44.0f};
                for (float f : steps) {
                    if (flat * (1.0f - f) < 40.0f) break;
                    for (float s : narrows) {
                        const float cand[3] = {orig[0] + dx * f + sx * s, orig[1] + dy * f + sy * s, orig[2] + (face[2] - orig[2]) * f};
                        if (try_cand(cand)) break;
                    }
                    if (moved) break;
                }
            }
        }
    }
    int plate_top = SCREEN_HEIGHT;
    for (uint32_t i = 0; i < quads.count; ++i) {
        const Quad &q = quads.list[i];
        if (q.x == 0 && q.y > 0 && q.width == UI_WIDTH && q.height > 2 && q.height < UI_HEIGHT && q.y < plate_top) plate_top = q.y;
    }
    if (!moved && plate_top >= SCREEN_HEIGHT) return;
    const float vx = face[0] - cam.eye[0], vy = face[1] - cam.eye[1], vz = face[2] - cam.eye[2];
    const float horiz = sqrtf(vx * vx + vy * vy);
    if (horiz < 1.0f) return;
    const float aim_yaw = atan2f(vy, vx), aim_pitch = atan2f(vz, horiz);
    cam.yaw = aim_yaw;
    if (plate_top < SCREEN_HEIGHT) {
        const float top = float(plate_top);
        const float target_y = clamp(top * 0.5f, 60.0f, fminf(180.0f, top - 45.0f));
        const float scale_y = view_of(cam).scale_y;
        cam.pitch = clamp(aim_pitch - atanf((SCREEN_HEIGHT * 0.5f - target_y) / scale_y), -1.2f, 1.2f);
    } else {
        cam.pitch = aim_pitch;
    }
}

// Visual-only behind-camera slide forward along v.ahead so the crosshair stays on the exact line of the shot (ANSWERS.md #8).
static void behind_camera(const Game &g, Camera &cam) {
    if (!g.room || !g.behind.on || g.story.state->talk.who || behind_front(g)) return;
    float head[3];
    head_of(g, head);
    const View v = view_of(cam);
    const float orig[3] = {cam.eye[0], cam.eye[1], cam.eye[2]};
    const float max_adv = fminf(104.0f, fmaxf(0.0f, (head[0] - orig[0]) * v.ahead[0] + (head[1] - orig[1]) * v.ahead[1] + (head[2] - orig[2]) * v.ahead[2]));
    if (max_adv <= 0.0f) return;
    float limit = ball_room(g.room, orig, v.ahead, max_adv, BALL_NEAR);
    for (int i = 0; i < g.solid_count && limit > 0.0f; ++i)
        if (g.story.visible(g.solids[i].form)) limit = ball_box(frame_of(g, g.solids[i]), g.solids[i].low, g.solids[i].high, orig, v.ahead, limit, BALL_NEAR);
    if (limit <= 0.0f) return;
    constexpr float HALF = 16.0f + BALL_NEAR;
    float push = 0.0f;
    for (const Walker &w : g.people.list) {
        if (!w.who || w.down > 0.5f || !w.file) continue;
        const float h = w.sits ? w.file->height * 0.72f : w.file->height;
        const float low[3] = {w.body.feet[0] - HALF, w.body.feet[1] - HALF, w.body.feet[2] - BALL_NEAR};
        const float high[3] = {w.body.feet[0] + HALF, w.body.feet[1] + HALF, w.body.feet[2] + h + BALL_NEAR};
        float t0 = 0.0f, t1 = limit;
        for (int k = 0; k < 3; ++k) {
            const float d = v.ahead[k];
            if (fabsf(d) < 1e-6f) {
                if (orig[k] < low[k] || orig[k] > high[k]) t1 = -1.0f;
            } else {
                const float a = (low[k] - orig[k]) / d, b = (high[k] - orig[k]) / d;
                t0 = fmaxf(t0, fminf(a, b));
                t1 = fminf(t1, fmaxf(a, b));
            }
        }
        if (t0 <= t1 && t1 > push) push = fminf(t1 + 0.5f, limit);
    }
    if (push > 0.0f)
        for (int k = 0; k < 3; ++k) cam.eye[k] = orig[k] + v.ahead[k] * push;
}

// A page that covers the whole picture with a menu of its own hides the world; the rest
// (talk, aimed fire, boxes, trade, rest, pause, ending) leave it seen behind their panels. The page of
// looks stands the body alone above the place, so it hides the world as well.
static bool page_hides_world(Page page) {
    switch (page) {
    case Page::TITLE: case Page::BOOK: case Page::CONTAINER: case Page::LEARN: case Page::PERKS:
    case Page::NAME: case Page::LOOKS: case Page::ATTRIBUTES: case Page::SKILLS: case Page::TRAITS:
    case Page::RECIPES: case Page::LOCK: case Page::HACK:
        return true;
    default:
        return false;
    }
}

void play_show(Game &g, Scene &out, const StyleHeader &style) {
    out.placed_count = out.thing_count = out.actor_count = out.sprite_count = out.shadow_count = out.quads.count = out.head_count = 0;
    out.quads.picture = nullptr;
    out.has_held = out.held_came = out.has_hands = out.has_other = false;
    out.has_sever = false;
    out.day_active = false;
    out.haze_active = false;
    out.haze_color[0] = out.haze_color[1] = out.haze_color[2] = 0;
    out.bare = behind_front(g);
    const DayLight dl = day_eval(g.day_fade.shown_hour, g.menus.options.day_night, g.land != nullptr && !out.bare, g.room ? g.room->background : nullptr);
    if (g.land != nullptr && !out.bare && HAZE_ON && !page_hides_world(g.menus.page)) {
        out.haze_active = true;
        day_haze_color(g.day_fade.shown_hour, out.haze_color);
    }
    const RoomSpot saved_even = g.glow.even;
    if (dl.active) {
        out.day_active = true;
        memcpy(out.day_land, dl.land, sizeof out.day_land);
        memcpy(out.day_sky, dl.sky, sizeof out.day_sky);
        memcpy(out.day_bg, dl.bg, sizeof out.day_bg);
        memcpy(out.day_band, dl.band, sizeof out.day_band);
        for (int k = 0; k < 3; ++k) g.glow.even.color[k] = uint8_t(clamp(float(saved_even.color[k]) * dl.actor[k] + 0.5f, 0.0f, 255.0f));
    }
    const bool vats = g.aiming.state == Aiming::CHOOSES && g.aiming.enemy < g.aiming.count && !behind_front(g);
    out.camera = behind_front(g) ? behind_mirror(g) : camera_of(g);
    if (vats) {
        framed_page(g, out.camera);
        quad_plain(out.quads, 0, 0, UI_WIDTH, UI_HEIGHT, 0x2c000000);
    }
    menus_draw(g.menus, g.story, g.hud, style, out.quads);
    if (!vats) {
        talk_camera(g, out.quads, out.camera);
        if (!framed_hit(g)) behind_camera(g, out.camera);
    }
    // Who looks from behind the player may be in another place than the feet are.
    const float from[3] = {out.camera.eye[0], out.camera.eye[1], framed_floor(g)};
    seen_from(g.seen, g.room, from);
    out.seen = &g.seen;
    const View view = view_of(out.camera);
    Plane screen[CLIP_PLANES];
    view_screen(view, out.camera.eye, screen);
    people_show(g, out, screen);
    if (vats) {
        const uint8_t place = g.aiming.enemies[g.aiming.enemy].place;
        const Walker &w = g.people.list[place];
        const float wave = 0.5f + 0.5f * sinf(g.noisy.vats_pulse * 6.0f);
        const uint32_t accent = style_color(&style, STYLE_ACCENT);
        const float r = float(accent & 0xffu), gr = float((accent >> 8) & 0xffu), bl = float((accent >> 16) & 0xffu);
        const float top = fmaxf(fmaxf(r, gr), fmaxf(bl, 1.0f));
        const float gain = (1.10f + 0.65f * wave) * 128.0f / top;
        const uint8_t pr = uint8_t(clamp(r * gain + 0.5f, 1.0f, 224.0f));
        const uint8_t pg = uint8_t(clamp(gr * gain + 0.5f, 1.0f, 224.0f));
        const uint8_t pb = uint8_t(clamp(bl * gain + 0.5f, 1.0f, 224.0f));
        for (uint32_t k = 0; k < out.actor_count; ++k) {
            if (out.actors[k].who != place) continue;
            light(g.glow, w.body.feet, out.actors[k].lit);
            for (float &t : out.actors[k].lit.tint) t = fminf(fmaxf(t * 0.85f, 0.50f), 1.0f);
            out.actors[k].pick_rgb[0] = pr;
            out.actors[k].pick_rgb[1] = pg;
            out.actors[k].pick_rgb[2] = pb;
        }
    } else behind_show(g, out, screen);
    people_shadows_show(g, out);

    // The things: when more are on the screen than can be drawn, the nearest.
    const story::Placed *all = story::table<story::Placed>(g.story.file, story::PLACED);
    SCRATCH float far[MAX_THINGS]; // as they look: the lens counts, but not the little of who aims
    const float nearer = out.camera.closer > CLOSEST ? 1 / ((1 + out.camera.closer) * (1 + out.camera.closer)) : 1;
    const uint32_t parts = g.models ? g.models->parts : 0;
    const ModelPart *part = parts ? model_table<ModelPart>(g.models, g.models->part_offset) : nullptr;
    for (int i = 0; i < g.here_count; ++i) {
        const story::Placed &p = all[g.here[i]];
        if (p.model >= parts || !g.story.visible(p.form)) continue;
        const PlacedNow &now = g.story.placed[g.here[i]];
        const uint16_t shown = uint16_t(p.model + (p.type == story::PLACED_OTHER ? (now.flags & story::PICTURE) / story::GHOST : 0));
        if (shown >= parts) continue;
        ::Placed thing{shown, {{{1, 0, 0}, {0, 1, 0}, {0, 0, 1}}, {now.at[0], now.at[1], now.at[2]}}, {}};
        if (view_misses(screen, thing.frame, part[shown].reach)) continue;
        const float x = now.at[0] - out.camera.eye[0], y = now.at[1] - out.camera.eye[1], z = now.at[2] - out.camera.eye[2], d = (x * x + y * y + z * z) * nearer;
        if (d > SMALL * SMALL * part[shown].reach * part[shown].reach) continue;
        uint32_t k = out.thing_count;
        if (k == MAX_THINGS) {
            k = 0;
            for (uint32_t m = 1; m < MAX_THINGS; ++m)
                if (far[m] > far[k]) k = m;
            if (far[k] <= d) continue;
        } else ++out.thing_count;
        const float turn[3] = {p.turn[0], p.turn[1], now.yaw};
        thing.frame = standing(now.at, turn);
        light(g.glow, now.at, thing.tint);
        out.things[k] = thing;
        far[k] = d;
    }
    for (int i = 0; i < g.solid_count; ++i) { // doors stand as far open as they are
        const Solid &s = g.solids[i];
        if (s.open <= 0.0f) continue;
        const Frame f = frame_of(g, s);
        for (uint32_t k = 0; k < out.thing_count; ++k)
            if (out.things[k].part == placed(g, s.form).model && memcmp(out.things[k].frame.at, f.at, sizeof f.at) == 0) out.things[k].frame = f;
    }
    for (uint32_t k = 0; part && k < out.thing_count; ++k) {
        const ModelPart &p = part[out.things[k].part];
        if (p.coarse && far[k] > COARSE * COARSE * p.reach * p.reach) out.things[k].part = p.coarse;
    }
    if (!behind_front(g)) {
        minds_show(g, out), blast_show(g, out), laid_show(g, out);
        if (!vats) weapon_show(g, out);
        fireballs_show(g.battle, g.glow, out);
    }
    sever_show(g, out, screen); // after weapon_show so scr_pose[0] stays live through chain_build
    g.glow.even = saved_even; // restore gameplay light before minds.cpp brightness() runs (law 34.5)
    if (const float df = day_fade_alpha(g.day_fade); df > 0.0f) quad_plain(out.quads, 0, 0, UI_WIDTH, UI_HEIGHT, uint32_t(fminf(df, 1.0f) * 128.0f) << 24);
    if (const float dark = keep_dark(g)) quad_plain(out.quads, 0, 0, UI_WIDTH, UI_HEIGHT, uint32_t(dark * 128) << 24);
}

} // namespace play
