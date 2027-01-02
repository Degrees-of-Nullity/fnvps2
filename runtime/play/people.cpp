#include "gait.h"
#include "limbs.h"
#include "play.h"
#include "ray.h"
#include "scratch.h"

#include <math.h>
#include <string.h>

namespace play {

using story::Form;
using story::Kind;
using story::Package;
using story::PlacedNow;

namespace {

constexpr float PI = 3.14159265f, TURN = 5.0f, TALK_TURN = 16.0f, CLOSE = 22.0f, TALKING = 105.0f, BLEND = 0.25f, FALL = 0.6f, STUCK = 4.0f;
constexpr float SLOW = 80.0f, FAST = 210.0f; // where an actor file has no such animation
constexpr float WAITS_FOR = 420.0f;          // who leads somebody lets them come nearer than this
constexpr uint32_t RUNS = 0x2000;            // in Package::flags

float angle(float a) { return a > PI ? a - 2 * PI : a < -PI ? a + 2 * PI : a; }
float clamp(float v, float low, float high) { return v < low ? low : v > high ? high : v; }
float apart(const float *a, const float *b) {
    const float x = a[0] - b[0], y = a[1] - b[1];
    return sqrtf(x * x + y * y);
}

const Package &package(const Game &g, Form f) { return story::table<Package>(g.story.file, story::PACKAGES)[g.story.index(f)]; }
bool is_here(const Game &g, Form place) { return g.room && room_of(g, place) == g.number; }

const ActorHeader *body_of(const Game &g, Form who) {
    const Form base = g.story.base_of(who);
    if (!g.pack || !g.story.is(base, Kind::PERSON)) return nullptr;
    const uint16_t body = story::table<story::Person>(g.story.file, story::PERSONS)[g.story.index(base)].body;
    return body == story::NO_BODY ? nullptr : pack_body(g.pack, body);
}

float speed_of(const Walker &w, AnimationRole goes) {
    const ActorAnimation *a = actor_animation(w.file, goes);
    const float speed = a && a->poses ? sqrtf(a->travel[0] * a->travel[0] + a->travel[1] * a->travel[1]) * a->rate / float(int(a->poses)) : 0.0f;
    return speed > 10.0f ? speed : goes == ANIMATION_RUN ? FAST : SLOW;
}

// Takes the seat or bed. `stood`: where it goes when it gets up.
void sit(Game &g, Walker &w, Form seat, const float *stood) {
    const story::Placed &f = placed(g, seat);
    const PlacedNow &now = g.story.placed_now(seat);
    memmove(w.goal, stood, sizeof w.goal);
    for (int k = 0; k < 3; ++k) w.body.feet[k] = f.half[k] + now.at[k] - f.at[k];
    w.body.yaw = angle(turned(f.yaw));
    w.body.fall = 0;
    w.body.grounded = true;
    w.sits = f.count;
    g.story.person(w.who)->seat = seat;
}
bool is_seat(const Game &g, Form f) { return g.story.is(f, Kind::PLACED) && placed(g, f).type == story::PLACED_FURNITURE && placed(g, f).count; }

// One that nobody has or goes to, no farther than `radius`; 0: there is none. `use`: 1 to sit, 2 to lie.
Form free_seat(Game &g, const float *centre, float radius, int use) {
    const story::Placed *all = story::table<story::Placed>(g.story.file, story::PLACED);
    Form found = 0;
    int n = 0;
    for (int i = 0; i < g.here_count; ++i) {
        const story::Placed &p = all[g.here[i]];
        if (p.type != story::PLACED_FURNITURE || p.count != use || !g.story.visible(p.form)) continue;
        const float *at = g.story.placed[g.here[i]].at;
        if (apart(at, centre) > radius || fabsf(at[2] - centre[2]) > PLAYER_HEIGHT) continue;
        bool taken = false;
        for (int k = 0; k < g.story.persons_count && !taken; ++k) taken = g.story.persons[k].seat == p.form;
        for (const Walker &w : g.people.list) taken |= w.who && w.spot == p.form;
        if (!taken && g.story.random(++n) == 0) found = p.form;
    }
    return found;
}

// Finds the floor under the feet, if it is there. Who is above it falls from now on (people_step); who has none at all stays.
void stand(Game &g, Walker &w) {
    w.waits = !ground(g, w.body.feet);
    if (w.waits) return;
    if (w.strode) { // to the ground that the map is drawn after
        const float from[3] = {w.body.feet[0], w.body.feet[1], w.body.feet[2] + 110}, down[3] = {0, 0, -1};
        RayHit hit;
        if (ray_room(g.room, from, down, 400, hit)) w.body.feet[2] = from[2] - hit.distance;
        w.strode = false;
    }
    w.body.spared = true;
    player_move(w.body, g.room, {}, 0.001f);
    if (!w.body.grounded && !player_floor(w.body, g.room)) w.body.fall = 0, w.body.grounded = true;
}

// Moves a corpse off a solid chair seat onto the nearest open floor below it (only when surrounded by a lower floor within a step).
void off_chair(Game &g, Walker &w) {
    if (!g.room || w.waits) return;
    const float z0 = w.body.feet[2];
    const float down[3] = {0.0f, 0.0f, -1.0f};
    const float wall_from[3] = {w.body.feet[0], w.body.feet[1], z0 + 10.0f};
    static const float radii[] = {16.0f, 28.0f, 40.0f, 56.0f, 72.0f};
    for (float r : radii) {
        for (int k = 0; k < 8; ++k) {
            const float a = float(k) * (PI * 0.25f), dir[3] = {cosf(a), sinf(a), 0.0f};
            RayHit wall, floor;
            if (ray_room(g.room, wall_from, dir, r, wall)) continue;
            const float from[3] = {w.body.feet[0] + dir[0] * r, w.body.feet[1] + dir[1] * r, z0 + 10.0f};
            if (!ray_room(g.room, from, down, PLAYER_STEP + 20.0f, floor) || floor.normal[2] <= 0.5f) continue;
            const float fz = from[2] - floor.distance;
            if (fz >= z0 - 5.0f || z0 - fz > PLAYER_STEP + 5.0f) continue;
            Player probe = w.body;
            probe.feet[0] = from[0], probe.feet[1] = from[1], probe.feet[2] = fz;
            probe.fall = 0, probe.grounded = true;
            player_move(probe, g.room, {}, 0.001f);
            if (probe.feet[2] < z0 - 5.0f && fabsf(probe.feet[2] - fz) < 2.0f) {
                w.body = probe;
                return;
            }
        }
    }
}

Corpse *corpse_mut(People &, Form);
Corpse *corpse_alloc(People &, Form);
void corpse_forget(People &, Form);
void start_corpse_ragdoll(Game &, const Walker &, float dt, bool from_seat, const float pre_seen[4]);

void appear(Game &g, Walker &w, Form who, const ActorHeader *file) {
    const PlacedNow &now = g.story.placed_now(who);
    w = {};
    w.who = who;
    w.file = file;
    w.extent = actor_extent(file);
    memcpy(w.body.feet, now.at, sizeof now.at);
    w.body.yaw = angle(turned(now.yaw));
    w.gait_view = w.body.yaw;
    w.body.grounded = true;
    w.down = now.flags & (story::DEAD | story::ASLEEP) ? 1.0f : 0.0f;
    w.creature = story::table<story::Person>(g.story.file, story::PERSONS)[g.story.index(g.story.base_of(who))].flags & story::PERSON_CREATURE;
    w.mix = 1.0f;
    w.time = float(who % 16) * 0.7f; // not all in step
    w.game_mix = 1.0f;
    w.game_time = w.time;
    w.gait_flags |= GAIT_AIR_READY;
    const int idx = GAIT_ON ? pack_body_index(g.pack, file) : -1;
    w.gait_air_time = (idx >= 0 && uint32_t(idx) < PACK_AIR_FILES) ? gait_air_decode(file, g.people.pack_air[idx]) : -1.0f;
    Form &seat = g.story.person(who)->seat;
    bool dead_chair = false;
    if (is_seat(g, seat) && g.story.placed_now(seat).place == now.place) {
        if ((now.flags & story::DEAD) && placed(g, seat).count == 1) seat = 0, dead_chair = true;
        else { // nobody knows where they stood before. A bed is solid, and who got up in it would be pushed out through its top: beside it
            const float *const at = g.story.placed_now(seat).at;
            float on[3];
            const bool beside = placed(g, seat).count == 2 && ways_tile(g.ways, at, 200, WAYS_NONE, on) >= 0 && fabsf(on[2] - at[2]) < PLAYER_HEIGHT && ground(g, on);
            return sit(g, w, seat, beside ? on : at);
        }
    }
    seat = 0;
    float on[3];
    // Where it came by itself (aside) it need not be on the map.
    w.strode = g.land && memcmp(now.at, placed(g, who).at, sizeof now.at) != 0;
    if (w.strode && ways_tile(g.ways, now.at, 1000, WAYS_NONE, on) >= 0 && apart(on, now.at) > 1) memcpy(w.body.feet, on, sizeof on);
    stand(g, w);
    if (dead_chair) off_chair(g, w);
    if ((now.flags & story::DEAD) && !g.people.ragdoll_off) {
        if (Corpse *c = corpse_alloc(g.people, who)) c->state = Corpse::D1; // pre-dead / loaded save uses D1 (law 19.32)
    }
}

// From where somebody was seen until now to where they sit or stand from now on.
void glide(Walker &w, const float *seen) {
    for (int k = 0; k < 3; ++k) w.glide[k] = seen[k] - w.body.feet[k];
    w.glide[3] = angle(seen[3] - w.body.yaw);
    w.glides = 1;
}

void turn(Walker &w, float to, float dt, float rate = TURN) { w.body.yaw = angle(w.body.yaw + clamp(angle(to - w.body.yaw), -rate * dt, rate * dt)); }
void face(Walker &w, const float *at, float dt, float rate = TURN) {
    if (apart(at, w.body.feet) > 1.0f) turn(w, atan2f(at[1] - w.body.feet[1], at[0] - w.body.feet[0]), dt, rate);
}

// A closed door on the way is opened, but not by animals, and one waits until there is room. True: not yet, or it stays closed.
bool stopped(Game &g, Walker &w, const float *way, float dt) {
    Solid *door = door_ahead(g, w.body.feet, way, 90.0f);
    if (!door) return false;
    PlacedNow &d = g.story.placed_now(door->form);
    if (!w.creature && !(d.flags & (story::OPEN | story::LOCKED))) {
        g.story.activate(door->form, w.who);
        door->shuts = d.flags & story::OPEN;
    }
    if (!door_ahead(g, w.body.feet, way, 20.0f)) return false;
    if (!(d.flags & story::OPEN)) w.stuck += dt;
    return true;
}

// How fast somebody goes, on whichever ground, with the legs that they have.
float pace_of(const Game &g, const Walker &w, bool runs) { return fminf(speed_of(w, runs ? ANIMATION_RUN : ANIMATION_WALK), PLAYER_SPEED) * limb_speed(g, w.who); }

// Where no ground is loaded, and so nobody near to see it, one goes along the map alone. It is as high as the ground only more or less.
Walk stride(Game &g, Walker &w, const float *goal, bool runs, float dt) {
    float aim[3], on[3];
    if (ways_to(g.ways, w.travels, w.body.feet, goal, aim) != Way::FOUND) return Walk::GOES;
    const float far = apart(aim, w.body.feet), step = fminf(pace_of(g, w, runs) * dt, far);
    if (step < 1e-3f) return Walk::GOES;
    face(w, aim, dt);
    for (int k = 0; k < 2; ++k) w.body.feet[k] += (aim[k] - w.body.feet[k]) / far * step;
    if (ways_tile(g.ways, w.body.feet, 200, WAYS_NONE, on) >= 0) w.body.feet[2] = on[2];
    w.moves = w.strode = true;
    if (step > 1e-4f) w.gait_way = atan2f(aim[1] - w.body.feet[1], aim[0] - w.body.feet[0]), w.gait_flags |= GAIT_MOVE; // only used when moving
    w.role = uint8_t(runs && actor_animation(w.file, ANIMATION_RUN) ? ANIMATION_RUN : ANIMATION_WALK);
    return Walk::GOES;
}

// It gets no further: after a while it tries beside what is in the way.
void held_up(Walker &w, float dt) {
    w.stuck += dt;
    w.least = 0;
    if (w.around > 0 || w.stuck <= 0.3f) return;
    w.around = 0.6f;
    if (apart(w.body.feet, w.tried) < 6.0f) w.left = !w.left; // the last try led nowhere; one that got on goes on to the same side
    memcpy(w.tried, w.body.feet, sizeof w.tried);
}

} // namespace

Walk people_walk(Game &g, Walker &w, const float *goal, float within, bool runs, float dt, bool straight) {
    const float far = apart(goal, w.body.feet);
    // A seat or a door may stand deep in something solid: then it is reached where the map ends. Anything else is when one can get no nearer.
    const bool ended = w.travels.ended && memcmp(w.travels.goal, goal, sizeof w.travels.goal) == 0;
    const bool ends = (within >= 60.0f || w.stuck > 0.2f) && ended && far < 160.0f;
    // Some goals hang high in the air: then the height is that of the map's end below them.
    const float high = fabsf(goal[2] - w.body.feet[2]), low = ended ? fabsf(w.travels.end[2] - w.body.feet[2]) : high;
    if ((far <= within || ends) && fminf(high, low) < PLAYER_HEIGHT) {
        w.stuck = 0;
        return Walk::THERE;
    }
    if (w.waits) return stride(g, w, goal, runs, dt);
    if (w.stuck > STUCK) return Walk::STUCK;
    float aim[3] = {goal[0], goal[1], goal[2]}; // no way: straight on
    if (!straight && ways_to(g.ways, w.travels, w.body.feet, goal, aim) == Way::LATER) return Walk::GOES;
    float to = atan2f(aim[1] - w.body.feet[1], aim[0] - w.body.feet[0]);
    if (w.around > 0) w.around -= dt, to = angle(to + (w.left ? 1.2f : -1.2f));
    const float way[2] = {cosf(to), sinf(to)};
    turn(w, to, dt);
    if (fabsf(angle(to - w.body.yaw)) > 1.0f) return Walk::GOES;
    if (stopped(g, w, way, dt)) return Walk::GOES;
    const float speed = pace_of(g, w, runs), before[2] = {w.body.feet[0], w.body.feet[1]}, yaw = w.body.yaw;
    w.body.yaw = to;
    player_move(w.body, g.room, {speed / PLAYER_SPEED, 0.0f, 0.0f, 0.0f}, dt);
    w.body.yaw = yaw;
    const float moved_x = w.body.feet[0] - before[0], moved_y = w.body.feet[1] - before[1];
    if (moved_x * moved_x + moved_y * moved_y > 1e-4f) w.gait_way = atan2f(moved_y, moved_x), w.gait_flags |= GAIT_MOVE;
    w.least = 0.3f * speed * dt;
    memcpy(w.was, before, sizeof w.was);
    if (apart(w.body.feet, before) >= w.least) w.stuck = fmaxf(w.stuck - 0.2f * dt, 0.0f);
    else held_up(w, dt);
    w.moves = true;
    w.role = uint8_t(runs && actor_animation(w.file, ANIMATION_RUN) ? ANIMATION_RUN : ANIMATION_WALK);
    return Walk::GOES;
}

namespace {

// Somebody goes through a door of the story.
void pass(Game &g, Form who, Form door) {
    const story::Placed &d = placed(g, door);
    PlacedNow &now = g.story.placed_now(who);
    now.place = d.other;
    memcpy(now.at, d.half, sizeof now.at);
    now.yaw = d.yaw;
    g.story.person(who)->away = 0;
    g.people.next_gather = 0; // who is here has changed
}

// To accompany is to follow: the reference engine makes no difference between the two.
bool follows(const Package &k) { return k.type == story::PACKAGE_FOLLOW || k.type == story::PACKAGE_ACCOMPANY; }

struct Goal {
    Form place, spot;
    float at[3], facing;
};
// Where a package leads; false: it is carried out where one is.
bool goal_of(const Game &g, Form who, const Package &k, Goal &out) {
    const story::Story &s = g.story;
    const PlacedNow &me = s.placed_now(who);
    out = {me.place, 0, {me.at[0], me.at[1], me.at[2]}, NO_FACING};
    Form to = 0;
    if (k.where == story::WHERE_NEAR_PLACED) to = k.at;
    else if (k.where == story::WHERE_THING || k.where == story::WHERE_NONE) to = k.target;
    else if (k.where == story::WHERE_HOME) {
        const story::Placed &home = placed(g, who);
        out.place = home.place;
        memcpy(out.at, home.at, sizeof out.at);
        out.facing = turned(home.turn[2]);
        return true;
    } else if (k.where == story::WHERE_IN_PLACE && s.is(k.at, Kind::PLACE) && room_of(g, k.at) != room_of(g, me.place)) {
        out.place = k.at;
        // No spot is named: where one comes in, best from where one is. The numbers of the old place mean nothing there.
        const story::Placed *const all = story::table<story::Placed>(s.file, story::PLACED), *in = nullptr;
        for (int i = 0; i < g.door_count; ++i)
            if (const story::Placed &p = all[g.doors[i]]; p.other == k.at && (!in || s.placed[g.doors[i]].place == me.place)) in = &p;
        if (in) memcpy(out.at, in->half, sizeof out.at);
        return true;
    }
    if (!s.is(to, Kind::PLACED)) return false;
    const PlacedNow &there = s.placed_now(to);
    const uint8_t type = placed(g, to).type;
    out.place = there.place;
    out.spot = to;
    memcpy(out.at, there.at, sizeof out.at);
    if (type == story::PLACED_MARKER || type == story::PLACED_FURNITURE) out.facing = turned(there.yaw);
    return true;
}

// On the way to a goal, through doors too. THERE only in the goal's own room.
Walk go(Game &g, Walker &w, const Goal &goal, float within, bool runs, float dt) {
    if (is_here(g, goal.place)) return people_walk(g, w, goal.at, within, runs, dt);
    const Form door = door_to(g, goal.place, w.body.feet, area_at(g, w.body.feet));
    if (!door) return Walk::STUCK;
    if (people_walk(g, w, g.story.placed_now(door).at, 60.0f, runs, dt) != Walk::GOES) pass(g, w.who, door);
    return Walk::GOES;
}

void settle(Game &g, Walker &w, const float *at) {
    memcpy(w.body.feet, at, sizeof w.body.feet);
    w.body.fall = 0;
    w.body.grounded = true;
    w.stuck = 0;
    stand(g, w);
    w.moves = true;
}

} // namespace

void people_rise(Game &g, Walker &w) {
    g.story.person(w.who)->seat = 0;
    if (!w.sits) return;
    w.sits = 0;
    float stood[3], seen[4];
    people_seen(w, seen);
    memcpy(stood, w.goal, sizeof stood);
    settle(g, w, stood);
    glide(w, seen);
}

namespace {

// Who has just come into the list may be where the plan leads, or done with it: then it goes on with that, and does not begin.
bool goes_on(Game &g, Walker &w) {
    if (!g.story.is(w.plan, Kind::PACKAGE)) return false;
    const story::PersonNow &mind = *g.story.person(w.who);
    const Package &k = package(g, w.plan);
    const bool done = mind.done == w.plan;
    if (w.sits) {
        Goal goal;
        const bool rests = k.type == story::PACKAGE_SANDBOX && !g.people.arrives, visits = !follows(k) && k.type != story::PACKAGE_TALK && k.type != story::PACKAGE_WANDER;
        if (!rests && !(k.type == story::PACKAGE_SLEEP && w.sits == 2) && !(visits && goal_of(g, w.who, k, goal) && goal.spot == mind.seat)) return false;
        w.spot = mind.seat;
        w.wait = rests ? 25.0f + float(g.story.random(60)) : 0.0f;
    } else if (!done) return false;
    w.stage = done ? Walker::OVER : Walker::THERE;
    return true;
}

void begin(Game &g, Walker &w, Form plan) {
    const bool came = !w.plan;
    w.plan = plan;
    w.stage = Walker::BEGINS;
    w.wait = w.stuck = 0;
    w.spot = 0;
    w.facing = NO_FACING;
    memcpy(w.from, w.body.feet, sizeof w.from);
    if (came && goes_on(g, w)) return;
    people_rise(g, w);
    memcpy(w.from, w.body.feet, sizeof w.from);
}

// It does what it has a mind to: another plan, or the same once more when a script ordered it again while it still stood there.
void keep_up(Game &g, Walker &w, const story::PersonNow &mind) {
    const bool again = w.stage == Walker::OVER && mind.ordered == w.plan && mind.done != w.plan;
    if (mind.package != w.plan || again) begin(g, w, mind.package);
}

void over(Game &g, Walker &w) {
    w.stage = Walker::OVER;
    g.story.package_event(w.who, w.plan, story::ON_PACKAGE_DONE);
}

// Arrived: takes the seat, or turns as the spot is turned.
void take(Game &g, Walker &w, const Goal &goal) {
    w.stage = Walker::THERE;
    w.spot = goal.spot;
    w.facing = goal.facing;
    if (!is_seat(g, goal.spot)) return;
    if (g.story.persons[0].seat == goal.spot) { // the player has it: stands beside until it is free
        if (g.people.arrives) settle(g, w, g.stood);
        return;
    }
    float seen[4];
    people_seen(w, seen);
    sit(g, w, goal.spot, w.body.feet);
    if (!g.people.arrives) glide(w, seen);
}

// Goes there once and stays. True in the step in which it arrives.
bool visit(Game &g, Walker &w, const Package &k, float dt) {
    if (w.stage == Walker::THERE || w.stage == Walker::OVER) {
        if (is_seat(g, w.spot) && !w.sits && g.story.persons[0].seat != w.spot) {
            const PlacedNow &there = g.story.placed_now(w.spot);
            take(g, w, {there.place, w.spot, {there.at[0], there.at[1], there.at[2]}, w.facing});
        }
        if (w.facing != NO_FACING && !g.story.person(w.who)->seat) turn(w, w.facing, dt);
        return false;
    }
    Goal goal;
    if (!goal_of(g, w.who, k, goal)) {
        w.stage = Walker::THERE;
        return true;
    }
    if (k.type == story::PACKAGE_SLEEP && !is_seat(g, goal.spot) && is_here(g, goal.place)) { // in whatever bed is there
        if (w.stage == Walker::BEGINS) w.spot = free_seat(g, goal.at, fmaxf(k.radius, 600.0f), 2);
        if (w.spot) goal.spot = w.spot, memcpy(goal.at, g.story.placed_now(w.spot).at, sizeof goal.at);
    }
    w.stage = Walker::GOES;
    // Whoever comes in finds everybody where they belong; but whom a script has sent is on the way (law 10.47), unless hours have gone by.
    const bool sent = g.people.arrives && !g.people.hours && g.story.person(w.who)->ordered == w.plan;
    if (g.people.arrives && !sent && k.type != story::PACKAGE_ESCORT && k.type != story::PACKAGE_FLEE && is_here(g, goal.place)) {
        settle(g, w, goal.at);
        take(g, w, goal);
        return true;
    }
    // A seat stands in something solid, so one gets near it and no closer.
    const Walk how = go(g, w, goal, is_seat(g, goal.spot) ? 70.0f : CLOSE, k.flags & RUNS, dt);
    if (how == Walk::GOES || w.who == 0) return false;
    if (how == Walk::STUCK) {
        if (!is_here(g, goal.place)) return false;
        if (!w.creature) { // an animal may be behind a closed door
            ++g.people.helped;
            settle(g, w, goal.at);
        }
    }
    take(g, w, goal);
    return true;
}

void wander(Game &g, Walker &w, const Package &k, float dt) {
    const float radius = k.radius > 0 ? fminf(k.radius, 600.0f) : 250.0f;
    Goal centre;
    if (!goal_of(g, w.who, k, centre)) memcpy(centre.at, w.from, sizeof w.from);
    const bool here = is_here(g, centre.place), rests = k.type == story::PACKAGE_SANDBOX;
    if (w.stage == Walker::GOES && w.spot) { // to a seat
        const PlacedNow &seat = g.story.placed_now(w.spot);
        const Goal goal{seat.place, w.spot, {seat.at[0], seat.at[1], seat.at[2]}, NO_FACING};
        const Walk how = g.people.arrives ? Walk::STUCK : go(g, w, goal, 70.0f, false, dt);
        if (how == Walk::GOES) return;
        if (how == Walk::STUCK) settle(g, w, goal.at);
        take(g, w, goal);
        w.wait = 25.0f + float(g.story.random(60));
        return;
    }
    if (w.stage == Walker::BEGINS) {
        w.stage = Walker::THERE;
        w.wait = float(g.story.random(40)) * 0.1f;
        if (!here || apart(centre.at, w.body.feet) > radius || g.people.arrives) w.wait = 0;
    }
    if (w.stage == Walker::THERE) {
        if ((w.wait -= dt) > 0) return;
        const bool sat = w.sits;
        people_rise(g, w);
        w.spot = 0;
        w.stuck = 0;
        if (rests && here && !sat && g.story.random(100) < 60 && (w.spot = free_seat(g, centre.at, radius, 1)) != 0) {
            w.stage = Walker::GOES;
            if (g.people.arrives) wander(g, w, k, dt); // sits there already
            return;
        }
        const float a = float(g.story.random(628)) * 0.01f, r = radius * sqrtf(float(g.story.random(100)) * 0.01f);
        const float at[3] = {centre.at[0] + cosf(a) * r, centre.at[1] + sinf(a) * r, centre.at[2]};
        memcpy(w.goal, at, sizeof at);
        float on[3];
        const int mine = here ? ways_tile(g.ways, w.body.feet, 200.0f, WAYS_NONE, on) : -1;
        if (mine >= 0 && ways_tile(g.ways, at, 12.0f, ways_area(g.ways, mine), w.goal) < 0) return; // no floor: another one in the next step
        w.stage = Walker::GOES;
    }
    if (here) memcpy(centre.at, w.goal, sizeof w.goal);
    if (go(g, w, centre, CLOSE, false, dt) == Walk::GOES) return;
    w.stage = Walker::THERE;
    w.wait = 4.0f + float(g.story.random(80)) * 0.1f;
}

// Whether a talk with the player is what it was sent for, whoever began it: one about nothing in particular.
bool sent_to_talk(Game &g, const Walker &w) {
    if (w.stage == Walker::OVER || w.plan != g.story.person(w.who)->package || !g.story.is(w.plan, Kind::PACKAGE)) return false;
    const Package &k = package(g, w.plan);
    return k.type == story::PACKAGE_TALK && (!g.story.is(k.target, Kind::PLACED) || k.target == player(g)) &&
           (!k.topic || k.topic == story::table<Form>(g.story.file, story::KNOWN)[story::GREETING]);
}

void act(Game &g, Walker &w, float dt) {
    story::Story &s = g.story;
    const PlacedNow &now = s.placed_now(w.who);
    const Form me = player(g);
    const bool lies = now.flags & (story::DEAD | story::ASLEEP);
    if ((now.flags & story::DEAD) && w.sits == 1) {
        float seen[4];
        people_seen(w, seen);
        people_rise(g, w);
        off_chair(g, w);
        glide(w, seen);
        if (!g.people.ragdoll_off && !corpse_mut(g.people, w.who)) start_corpse_ragdoll(g, w, dt, true, seen);
    } else if ((now.flags & story::DEAD) && !g.people.ragdoll_off && !corpse_mut(g.people, w.who)) {
        const float seen_unused[4] = {};
        start_corpse_ragdoll(g, w, dt, false, seen_unused);
    } else if (!(now.flags & story::DEAD) && corpse_mut(g.people, w.who)) {
        corpse_forget(g.people, w.who);
    }
    w.down = clamp(w.down + (lies ? dt : -dt) / FALL, 0.0f, 1.0f);
    w.role = uint8_t(w.sits == 1 ? ANIMATION_SIT : w.sits == 2 ? ANIMATION_LIE : ANIMATION_IDLE);
    if (!actor_animation(w.file, AnimationRole(w.role))) w.role = ANIMATION_IDLE;
    if (w.down > 0) people_rest(g, w);
    else w.ground[2] = 0;
    if (lies || w.down > 0) return;
    story::PersonNow &mind = *s.person(w.who);
    if (s.state->talk.who == w.who) {
        if (!mind.seat) face(w, g.me.feet, dt, TALK_TURN);
        if (sent_to_talk(g, w)) w.stage = Walker::TALKS;
        return;
    }
    if (minds_lead(g, w, dt)) return;
    keep_up(g, w, mind);
    if (now.flags & story::HELD || !s.is(w.plan, Kind::PACKAGE)) return;
    const Package &k = package(g, w.plan);
    const Form target = s.is(k.target, Kind::PLACED) ? k.target : me;
    const PlacedNow &other = s.placed_now(target);
    const float *its = target == me ? g.me.feet : other.at;
    const bool near = is_here(g, other.place);
    switch (k.type) {
    case story::PACKAGE_FOLLOW:
    case story::PACKAGE_ACCOMPANY: {
        const float keep = fmaxf(k.radius, 130.0f), far = near ? apart(its, w.body.feet) : 0.0f;
        if (near && far < keep * (w.stage == Walker::GOES ? 1.0f : 1.5f)) {
            w.stage = Walker::THERE;
            face(w, its, dt);
            return;
        }
        Goal goal{other.place, 0, {its[0], its[1], its[2]}, NO_FACING};
        w.stage = Walker::GOES;
        w.wait = !near || far > keep + (w.wait > 0 ? 40.0f : 200.0f); // left behind: runs until nearly there
        if (go(g, w, goal, keep, w.wait > 0 || k.flags & RUNS, dt) == Walk::STUCK) w.stuck = 0;
        return;
    }
    case story::PACKAGE_ESCORT:
        if (w.stage != Walker::THERE && w.stage != Walker::OVER && (!near || apart(its, w.body.feet) > (w.wait > 0 ? 0.6f : 1.0f) * WAITS_FOR)) {
            w.wait = 1; // lets them come
            if (near) face(w, its, dt);
            return;
        }
        w.wait = 0;
        if (visit(g, w, k, dt)) over(g, w);
        return;
    case story::PACKAGE_TALK:
        if (w.stage == Walker::OVER) return;
        if (w.stage == Walker::TALKS) return over(g, w); // act() is not called this far while they talk
        if (w.wait > 0) {
            w.wait -= dt;
            face(w, its, dt);
            return;
        }
        w.stage = Walker::GOES;
        if (go(g, w, {other.place, 0, {its[0], its[1], its[2]}, NO_FACING}, TALKING, k.flags & RUNS, dt) != Walk::THERE) {
            if (w.stuck > STUCK && near) ++g.people.helped, w.stuck = 0, settle(g, w, its); // the push apart does the rest
            return;
        }
        if (target != me) {
            s.say(w.who, target, k.topic, story::TALKING);
            w.stage = Walker::TALKS;
        } else if (s.halted() || !s.talk_to(w.who, k.topic)) {
            w.wait = 1;
        } else {
            w.stage = Walker::TALKS;
        }
        return;
    case story::PACKAGE_WANDER:
    case story::PACKAGE_SANDBOX: return wander(g, w, k, dt);
    case story::PACKAGE_PATROL: {
        if (w.stage == Walker::OVER) return;
        Goal goal;
        if (!goal_of(g, w.who, k, goal)) return over(g, w);
        if (w.stage == Walker::BEGINS) w.spot = goal.spot, w.stage = Walker::GOES;
        const PlacedNow &there = s.placed_now(w.spot);
        goal = {there.place, w.spot, {there.at[0], there.at[1], there.at[2]}, NO_FACING};
        const Walk how = go(g, w, goal, CLOSE * 2, k.flags & RUNS, dt);
        if (how == Walk::GOES) return;
        w.stuck = 0;
        if (how == Walk::THERE) s.package_event(w.who, w.spot, story::ON_PACKAGE_DONE); // what is done at this point
        w.spot = placed(g, w.spot).link;
        if (!s.is(w.spot, Kind::PLACED)) over(g, w);
        return;
    }
    case story::PACKAGE_TRAVEL:
    case story::PACKAGE_FLEE:
    case story::PACKAGE_USE:
        if (visit(g, w, k, dt)) over(g, w);
        return;
    default: visit(g, w, k, dt);
    }
    if (w.look && !w.moves && !mind.seat && s.is(w.look, Kind::PLACED)) face(w, w.look == me ? g.me.feet : s.placed_now(w.look).at, dt);
}

static bool is_loco(uint8_t role) { return role == ANIMATION_WALK || role == ANIMATION_RUN || role == ANIMATION_CREEP; }

void animate(Walker &w, uint8_t role, float dt) {
    // From one weapon to another of another kind the hands go as from one movement to another; on the way the legs go on.
    const uint8_t was = w.held & 15u;
    const bool kind = w.role == role && was && was != w.holds, other = kind && role == ANIMATION_AIM, upper = kind && is_loco(role) && w.gait_mix > 0.0f;
    // What decides goes on as with the switch off: forward, BLEND, the old before.
    if (w.role != role || other) {
        w.game_before = role;
        w.game_time_before = w.game_time;
        w.game_time = w.game_mix = 0.0f;
    }
    if (w.down < 1.0f) {
        w.game_time += dt;
        w.game_time_before += dt;
        w.game_mix = fminf(w.game_mix + dt / BLEND, 1.0f);
    }
    // What is seen follows the new gait.
    w.held = uint8_t((w.held & 0xf0u) | w.holds);
    if (w.role != role || other || upper) {
        // In the new gait an interrupted blend starts from the stronger of the two poses it had, never from far away.
        const bool keep_before = GAIT_ON && w.mix < 0.5f && (w.gait_flags & (GAIT_WANT | GAIT_ACTIVE | GAIT_ARMED));
        if (!keep_before) {
            w.before = role;
            w.time_before = w.time;
            w.held = uint8_t(w.holds | was << 4);
        }
        w.mix = 0.0f;
        if (!upper) w.time = 0.0f;
    }
    if (w.down >= 1.0f) return; // it does not breathe
    const float blend = GAIT_ON && (w.gait_flags & (GAIT_WANT | GAIT_ACTIVE | GAIT_ARMED)) ? 0.30f : BLEND;
    const float dir = GAIT_ON && (w.gait_flags & GAIT_BACK) && (w.gait_flags & GAIT_WANT) ? -1.0f : 1.0f;
    w.time += dt * dir;
    w.time_before += dt * dir;
    w.mix = fminf(w.mix + dt / blend, 1.0f);
    w.glides = fmaxf(w.glides - dt / BLEND, 0.0f);
    if (GAIT_ON) {
        const float target = (w.gait_flags & GAIT_WANT) ? 1.0f : 0.0f, step = dt / blend;
        w.gait_mix = clamp(w.gait_mix + clamp(target - w.gait_mix, -step, step), 0.0f, 1.0f);
        if (w.body.grounded && w.gait_t < 1.0f) w.gait_t = fminf(1.0f, w.gait_t + dt / GAIT_HIP_TIME);
        if (w.gait_flags & GAIT_BLOCK) {
            w.gait_air = 0.0f;
        } else if (w.body.grounded) {
            w.gait_air = fmaxf(0.0f, w.gait_air - dt / GAIT_AIR_OUT);
        } else {
            if (!(w.gait_flags & GAIT_AIR_READY)) { // known from when it appeared; otherwise there is no held pose
                w.gait_flags |= GAIT_AIR_READY;
                w.gait_air_time = -1.0f;
            }
            w.gait_air = fminf(1.0f, w.gait_air + dt / GAIT_AIR_IN);
        }
        if (w.gait_flags & GAIT_WANT) {
            w.gait_flags |= GAIT_ACTIVE;
        } else if ((w.gait_flags & GAIT_ACTIVE) && w.gait_mix <= 0.0f) {
            w.gait_flags &= uint8_t(~GAIT_ACTIVE);
        }
    }
}

// Nobody stands in somebody else. Who walks gives way to who stands; the player to everybody.
void make_room(Game &g, float dt) {
    constexpr float WIDTH = 34.0f;
    for (Walker &w : g.people.list) {
        if (!w.who || w.waits || w.down > 0 || g.story.person(w.who)->seat) continue;
        for (const Walker &v : g.people.list) {
            const float far = apart(w.body.feet, v.body.feet);
            if (!v.who || &v == &w || !w.moves || v.down > 0 || far >= WIDTH || far < 0.01f || fabsf(v.body.feet[2] - w.body.feet[2]) > PLAYER_HEIGHT) continue;
            const float by = (WIDTH - far) * 0.5f / far;
            player_push(w.body, g.room, (w.body.feet[0] - v.body.feet[0]) * by, (w.body.feet[1] - v.body.feet[1]) * by);
        }
        if (w.moves && w.least > 0 && apart(w.body.feet, w.was) < w.least) held_up(w, 1.2f * dt); // pushed back by as much as it went, which had counted as getting on
        const float x = g.me.feet[0] - w.body.feet[0], y = g.me.feet[1] - w.body.feet[1], far = sqrtf(x * x + y * y);
        if (far >= WIDTH || fabsf(g.me.feet[2] - w.body.feet[2]) > PLAYER_HEIGHT || g.story.persons[0].seat) continue;
        const float by = far > 0.01f ? (WIDTH - far) * 0.5f / far : 1.0f;
        player_push(g.me, g.room, far > 0.01f ? x * by : by, y * by);
    }
}

// Doors that people opened close when nobody is near any more.
void close_doors(Game &g) {
    for (int i = 0; i < g.solid_count; ++i) {
        Solid &s = g.solids[i];
        if (!s.shuts) continue;
        PlacedNow &d = g.story.placed_now(s.form);
        const auto near = [&](const float *at) { return apart(at, d.at) < 140.0f && fabsf(at[2] - d.at[2]) < PLAYER_HEIGHT; };
        bool used = near(g.me.feet);
        for (const Walker &w : g.people.list) used |= w.who && near(w.body.feet);
        if (used && d.flags & story::OPEN) continue;
        d.flags &= uint16_t(~story::OPEN);
        s.shuts = false;
    }
}

// Who is outdoors, but too far away for a place in the list, still comes nearer to where they travel: straight on (law 10.10).
void aside(Game &g, story::PersonNow &mind, PlacedNow &now, float seconds) {
    if (now.flags & (story::DEAD | story::GONE | story::HELD | story::ASLEEP) || !g.story.visible(mind.placed) || !g.story.is(mind.package, Kind::PACKAGE)) return;
    const Package &k = package(g, mind.package);
    const bool after = follows(k);
    Goal goal;
    if (after) {
        const PlacedNow &it = g.story.placed_now(g.story.is(k.target, Kind::PLACED) ? k.target : player(g));
        goal = {it.place, 0, {it.at[0], it.at[1], it.at[2]}, NO_FACING};
    } else if (k.type != story::PACKAGE_TRAVEL || mind.done == mind.package || !goal_of(g, mind.placed, k, goal)) return;
    if (!is_here(g, goal.place)) return;
    const float far = apart(goal.at, now.at), left = far - (after ? fmaxf(k.radius, 130) : 0);
    const float part = fminf((after || k.flags & RUNS ? FAST : SLOW) * seconds, left) / fmaxf(far, 1);
    if (after && left < 40) return;
    if (!after && left < 200) { // the last steps, which nobody sees either (law 10.49)
        now.place = goal.place;
        memcpy(now.at, goal.at, sizeof now.at);
        if (goal.facing != NO_FACING) now.yaw = turned(goal.facing);
        mind.seat = is_seat(g, goal.spot) ? goal.spot : Form(0);
        return g.story.package_event(mind.placed, mind.package, story::ON_PACKAGE_DONE);
    }
    float on[3];
    for (int i = 0; i < 3; ++i) now.at[i] += (goal.at[i] - now.at[i]) * part;
    if (ways_tile(g.ways, now.at, 1000, WAYS_NONE, on) >= 0) now.at[2] = on[2];
    now.place = square_at(g, now.place, now.at);
}

// Those whom nobody sees go on with their plans too, without steps.
void unseen(Game &g, story::PersonNow &mind, float seconds) {
    story::Story &s = g.story;
    PlacedNow &now = s.placed_now(mind.placed);
    if (g.land && is_here(g, now.place) && !people_find(g, mind.placed)) return aside(g, mind, now, seconds);
    if (is_here(g, now.place) || now.flags & (story::DEAD | story::GONE | story::HELD | story::ASLEEP) || !s.visible(mind.placed) || !s.is(mind.package, Kind::PACKAGE)) {
        mind.away = 0;
        return;
    }
    const Package &k = package(g, mind.package);
    if (k.type == story::PACKAGE_ESCORT || k.type == story::PACKAGE_PATROL) return; // waits
    Goal goal;
    const Form target = s.is(k.target, Kind::PLACED) ? k.target : player(g);
    if (follows(k) || k.type == story::PACKAGE_TALK) {
        const PlacedNow &it = s.placed_now(target);
        goal = {it.place, 0, {it.at[0], it.at[1], it.at[2]}, NO_FACING};
        if (goal.place == now.place && apart(goal.at, now.at) < 300) return; // near enough
    } else if (!goal_of(g, mind.placed, k, goal)) return;
    if (goal.place == now.place && apart(goal.at, now.at) < 1.0f) return;
    mind.away = uint16_t(fminf(float(mind.away) + ceilf(seconds), 60000.0f));
    const bool comes = is_here(g, goal.place);
    const float far = goal.place == now.place ? apart(goal.at, now.at) : 1200.0f;
    if (float(mind.away) * SLOW < (comes ? 300.0f : far)) return;
    mind.away = 0;
    if (comes) {
        // Through the door on the other side of the one that leads to where it is now.
        const Form door = door_to(g, now.place, g.me.feet, area_at(g, goal.at));
        if (!door) return;
        const story::Placed *all = story::table<story::Placed>(s.file, story::PLACED), *in = &placed(g, door);
        for (int i = 0; i < g.door_count; ++i)
            if (&all[g.doors[i]] == in && g.pairs[i] != g.doors[i]) in = &all[g.pairs[i]];
        now.place = s.placed_now(door).place;
        memcpy(now.at, in->form == door ? s.placed_now(door).at : in->half, sizeof now.at);
        now.yaw = in->form == door ? s.placed_now(door).yaw : in->yaw;
        mind.seat = 0;
        g.people.next_gather = 0;
        return;
    }
    now.place = goal.place;
    memcpy(now.at, goal.at, sizeof now.at);
    if (goal.facing != NO_FACING) now.yaw = turned(goal.facing);
    mind.seat = is_seat(g, goal.spot) ? goal.spot : Form(0);
    if (k.type == story::PACKAGE_TRAVEL || k.type == story::PACKAGE_FLEE || k.type == story::PACKAGE_USE) s.package_event(mind.placed, mind.package, story::ON_PACKAGE_DONE);
}

// One of them is looked after in each step of the game.
void elsewhere(Game &g, float dt) {
    story::Story &s = g.story;
    if (s.persons_count < 2) return;
    story::State &state = *s.state; // so that nobody waits longer because the game was saved, or another room entered
    state.round_now += dt;
    if (++state.next_away >= s.persons_count) {
        state.next_away = 1;
        state.round = state.round_now;
        state.round_now = 0;
    }
    unseen(g, s.persons[state.next_away], state.round);
}

// The story hears where somebody is now.
void told(Game &g, const Walker &w) {
    if (!w.who || w.who >= story::count(g.story.file, story::FORMS) || !is_here(g, g.story.placed_now(w.who).place)) return;
    g.story.is_at(w.who, w.body.feet, turned(w.body.yaw));
    PlacedNow &now = g.story.placed_now(w.who);
    now.place = square_at(g, now.place, w.body.feet);
}

// An hour of somebody here. Who is there by then is there, as when the player comes in; who has farther to go is on the way. What goes by the player or by
// seconds of play (to follow, to lead, a round, a talk, a fight) goes on when time does, from where it was.
void an_hour(Game &g, Walker &w, float seconds) {
    story::Story &s = g.story;
    const story::PersonNow &mind = *s.person(w.who);
    const PlacedNow &now = s.placed_now(w.who);
    if (now.flags & (story::DEAD | story::GONE | story::HELD | story::ASLEEP) || !s.visible(w.who) || !is_here(g, now.place) || mind.enemy || !s.is(mind.package, Kind::PACKAGE)) return;
    const Package &k = package(g, mind.package);
    if (follows(k) || k.type == story::PACKAGE_ESCORT || k.type == story::PACKAGE_PATROL || k.type == story::PACKAGE_TALK || k.type == story::PACKAGE_FLEE) return;
    keep_up(g, w, mind);
    const bool strolls = k.type == story::PACKAGE_WANDER || k.type == story::PACKAGE_SANDBOX;
    Goal goal;
    if (w.stage != Walker::OVER && (strolls || w.stage != Walker::THERE) && goal_of(g, w.who, k, goal)) {
        if (!is_here(g, goal.place)) {
            const Form door = door_to(g, goal.place, w.body.feet, area_at(g, w.body.feet));
            if (door) people_rise(g, w), pass(g, w.who, door);
            return;
        }
        const float far = apart(goal.at, w.body.feet), reach = pace_of(g, w, k.flags & RUNS) * seconds;
        const bool away = strolls && far > (k.radius > 0 ? fminf(k.radius, 600.0f) : 250.0f);
        float at[3], on[3];
        if (far > reach && (!strolls || away)) {
            for (int i = 0; i < 3; ++i) at[i] = w.body.feet[i] + (goal.at[i] - w.body.feet[i]) * reach / far;
            if (ways_tile(g.ways, at, 1000, WAYS_NONE, on) >= 0) people_rise(g, w), settle(g, w, on);
            return told(g, w);
        }
        if (away) people_rise(g, w), settle(g, w, goal.at), w.stage = Walker::BEGINS, w.spot = 0;
    }
    g.people.arrives = g.people.hours = true;
    act(g, w, 0.001f);
    g.people.arrives = g.people.hours = false;
    w.moves = false;
    w.glides = 0;
    told(g, w);
}

} // namespace

void people_hour(Game &g, float seconds) {
    people_gather(g);
    for (int i = 1; i < g.story.persons_count; ++i) unseen(g, g.story.persons[i], seconds);
    for (Walker &w : g.people.list)
        if (w.who) an_hour(g, w, seconds);
    people_gather(g); // who came in or went
    g.people.next_gather = 0;
}

void people_clear(People &p) {
    const bool off = p.ragdoll_off;
    const bool soff = p.shadows_off;
    memset(static_cast<void *>(&p), 0, sizeof p);
    p.arrives = true;
    p.ragdoll_off = off;
    p.shadows_off = soff;
    for (uint16_t &c : p.pack_air) c = 0xffffu;
}

void people_shadows(Game &g, bool on) { g.people.shadows_off = !on; }

void people_ragdolls(Game &g, bool on) {
    g.people.ragdoll_off = !on;
    if (!on) {
        memset(g.people.ragdolls, 0, sizeof g.people.ragdolls);
        memset(g.people.corpses, 0, sizeof g.people.corpses);
        memset(g.people.corpse_data_used, 0, sizeof g.people.corpse_data_used);
        memset(g.people.rest_used, 0, sizeof g.people.rest_used);
        g.people.death_push_count = 0;
    }
}

int free_ragdoll_slot(const People &p) {
    for (uint32_t i = 0; i < RAGDOLL_SLOTS; ++i)
        if (!p.ragdolls[i].who) return int(i);
    return -1;
}

void people_push_death(Game &g, Form who, const float at[3], const float vel[3], float toss) {
    if (g.people.ragdoll_off || !g.room || !who || free_ragdoll_slot(g.people) < 0) return;
    // Ignore pushes for anyone who cannot start a ragdoll (player, creature, seated, no ground)
    // or already has a corpse / queued push this step.
    const Walker *w = people_find(g, who);
    if (!w || w->waits || w->creature || w->sits != 0) return;
    if (corpse_mut(g.people, who)) return;
    for (int i = 0; i < int(g.people.death_push_count); ++i)
        if (g.people.death_pushes[i].who == who) return;
    if (g.people.death_push_count >= RAGDOLL_SLOTS) return;
    DeathPush &dp = g.people.death_pushes[g.people.death_push_count++];
    dp.who = who;
    memcpy(dp.at, at, sizeof dp.at);
    memcpy(dp.vel, vel, sizeof dp.vel);
    dp.toss = toss;
}

const Corpse *people_corpse(const People &p, Form who) {
    if (!who) return nullptr;
    for (const Corpse &c : p.corpses)
        if (c.who == who) return &c;
    return nullptr;
}

namespace {

constexpr float FALLBACK_BLEND = 0.6f; // >= 0.5 s smooth blend when a seen body falls back to D1
constexpr float KNEE_ROLLS = 2.0f;     // how much a bent knee counts for the roll of its thigh, against the hips
constexpr float ROLLS = 0.4f;          // and by so much at most from one picture to the next

// Shared file-scope scratch buffers (never live simultaneously; cuts ~25 KiB BSS vs per-function SCRATCH locals).
SCRATCH RagdollBox rag_boxes[SOLIDS];
SCRATCH Joint scr_pose[2][ACTOR_BONES];
SCRATCH Bone scr_bones[2][ACTOR_BONES];

inline float rdot3(const float a[3], const float b[3]) { return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]; }
inline float rlen3(const float a[3]) { return sqrtf(rdot3(a, a)); }
inline void rsub3(const float a[3], const float b[3], float out[3]) { out[0] = a[0] - b[0], out[1] = a[1] - b[1], out[2] = a[2] - b[2]; }
inline void rcross3(const float a[3], const float b[3], float out[3]) {
    out[0] = a[1] * b[2] - a[2] * b[1];
    out[1] = a[2] * b[0] - a[0] * b[2];
    out[2] = a[0] * b[1] - a[1] * b[0];
}
inline bool rnorm3(const float v[3], float out[3], float min_len = 1e-5f) {
    const float l = rlen3(v);
    if (!(l > min_len)) return false;
    const float inv = 1.0f / l;
    out[0] = v[0] * inv, out[1] = v[1] * inv, out[2] = v[2] * inv;
    return true;
}
void q_norm(float q[4]) {
    const float l = sqrtf(q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]);
    if (l > 1e-6f) {
        const float inv = 1.0f / l;
        q[0] *= inv, q[1] *= inv, q[2] *= inv, q[3] *= inv;
    } else {
        q[0] = q[1] = q[2] = 0.0f, q[3] = 1.0f;
    }
}
inline void q_conj(const float q[4], float out[4]) { out[0] = -q[0], out[1] = -q[1], out[2] = -q[2], out[3] = q[3]; }
void q_mul(const float a[4], const float b[4], float out[4]) {
    const float x = a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1];
    const float y = a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0];
    const float z = a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3];
    const float w = a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2];
    out[0] = x, out[1] = y, out[2] = z, out[3] = w;
}
void q_rot(const float q[4], const float v[3], float out[3]) {
    const float tx = 2.0f * (q[1] * v[2] - q[2] * v[1]);
    const float ty = 2.0f * (q[2] * v[0] - q[0] * v[2]);
    const float tz = 2.0f * (q[0] * v[1] - q[1] * v[0]);
    out[0] = v[0] + q[3] * tx + (q[1] * tz - q[2] * ty);
    out[1] = v[1] + q[3] * ty + (q[2] * tx - q[0] * tz);
    out[2] = v[2] + q[3] * tz + (q[0] * ty - q[1] * tx);
}
void q_between(const float from_raw[3], const float to_raw[3], float out[4]) {
    float a[3], b[3];
    if (!rnorm3(from_raw, a) || !rnorm3(to_raw, b)) {
        out[0] = out[1] = out[2] = 0.0f, out[3] = 1.0f;
        return;
    }
    const float d = rdot3(a, b);
    if (d < -0.9999f) {
        float axis[3] = {1.0f, 0.0f, 0.0f}, ortho[3];
        if (fabsf(a[0]) > 0.9f) axis[0] = 0.0f, axis[1] = 1.0f;
        rcross3(a, axis, ortho);
        if (!rnorm3(ortho, out)) out[0] = 0.0f, out[1] = 1.0f, out[2] = 0.0f;
        out[3] = 0.0f;
        return;
    }
    rcross3(a, b, out);
    out[3] = 1.0f + d;
    q_norm(out);
}
void q_from_bone(const Bone &bn, float out[4]) {
    const float m00 = bn.column[0][0], m01 = bn.column[1][0], m02 = bn.column[2][0];
    const float m10 = bn.column[0][1], m11 = bn.column[1][1], m12 = bn.column[2][1];
    const float m20 = bn.column[0][2], m21 = bn.column[1][2], m22 = bn.column[2][2];
    const float tr = m00 + m11 + m22;
    if (tr > 0.0f) {
        const float s = sqrtf(tr + 1.0f) * 2.0f;
        out[3] = 0.25f * s;
        out[0] = (m21 - m12) / s;
        out[1] = (m02 - m20) / s;
        out[2] = (m10 - m01) / s;
    } else if (m00 > m11 && m00 > m22) {
        const float s = sqrtf(1.0f + m00 - m11 - m22) * 2.0f;
        out[3] = (m21 - m12) / s;
        out[0] = 0.25f * s;
        out[1] = (m01 + m10) / s;
        out[2] = (m02 + m20) / s;
    } else if (m11 > m22) {
        const float s = sqrtf(1.0f + m11 - m00 - m22) * 2.0f;
        out[3] = (m02 - m20) / s;
        out[0] = (m01 + m10) / s;
        out[1] = 0.25f * s;
        out[2] = (m12 + m21) / s;
    } else {
        const float s = sqrtf(1.0f + m22 - m00 - m11) * 2.0f;
        out[3] = (m10 - m01) / s;
        out[0] = (m02 + m20) / s;
        out[1] = (m12 + m21) / s;
        out[2] = 0.25f * s;
    }
    q_norm(out);
}

Corpse *corpse_mut(People &p, Form who) {
    if (!who) return nullptr;
    for (Corpse &c : p.corpses)
        if (c.who == who) return &c;
    return nullptr;
}

bool pack_rest_pose(const Joint in[ACTOR_BONES], uint32_t nbones, PackedJoint out[ACTOR_BONES]) {
    for (uint32_t i = 0; i < nbones; ++i) {
        for (int k = 0; k < 3; ++k) {
            const float v = in[i].at[k];
            if (!(fabsf(v) < 511.0f)) return false;
            out[i].at[k] = int16_t(v * 64.0f + (v >= 0.0f ? 0.5f : -0.5f));
        }
        for (int k = 0; k < 4; ++k) {
            const float q = in[i].turn[k] < -1.0f ? -1.0f : in[i].turn[k] > 1.0f ? 1.0f : in[i].turn[k];
            out[i].turn[k] = int16_t(q * 32767.0f + (q >= 0.0f ? 0.5f : -0.5f));
        }
    }
    return true;
}

void release_corpse_data(People &p, Corpse &c) {
    if (c.data_slot < CORPSE_DATA_SLOTS) {
        p.corpse_data_used[c.data_slot] = 0;
        c.data_slot = 0xff;
    }
}

uint8_t alloc_corpse_data(People &p) {
    for (uint32_t k = 0; k < CORPSE_DATA_SLOTS; ++k) {
        if (!p.corpse_data_used[k]) {
            p.corpse_data_used[k] = 1;
            memset(&p.corpse_data[k], 0, sizeof p.corpse_data[k]);
            return uint8_t(k);
        }
    }
    return 0xff;
}

Corpse *corpse_alloc(People &p, Form who) {
    if (Corpse *c = corpse_mut(p, who)) return c;
    for (Corpse &c : p.corpses) {
        if (!c.who) {
            c = {};
            c.who = who;
            c.slot = 0xff;
            c.data_slot = 0xff;
            c.rest_slot = 0xff;
            return &c;
        }
    }
    return nullptr;
}

void corpse_release_slot(People &p, Corpse &c) {
    if (c.slot < RAGDOLL_SLOTS) {
        p.ragdolls[c.slot] = {};
        c.slot = 0xff;
    }
    release_corpse_data(p, c);
    if (c.rest_slot < REST_POSE_SLOTS) {
        p.rest_used[c.rest_slot] = 0;
        c.rest_slot = 0xff;
    }
}

void corpse_forget(People &p, Form who) {
    Corpse *c = corpse_mut(p, who);
    if (!c) return;
    corpse_release_slot(p, *c);
    *c = {};
}

// How far a thigh along `u` is to be rolled whose front now shows to `front`. The points say which way a leg points, but not how it is rolled, and the shortest way from
// the hips to a leg that is folded up rolls it to any side. So: as the hinge of the knee has it (`solve_hinge`), and the more after the knee the more it is bent.
// Both say little of a straight leg that points to its side: it stays as it was in the last picture, and never turns over from one to the next.
float thigh_roll(const float right[3], const float u[3], const float shin[3], const float front[3], float last[3]) {
    float r[3], v[3], want[3], from[3], x[3];
    if (!rnorm3(right, r) || !rnorm3(shin, v)) return 0.0f;
    rcross3(r, u, want);
    const float bent = rdot3(v, u), along = rdot3(last, u);
    for (int k = 0; k < 3; ++k) want[k] += (u[k] * bent - v[k]) * KNEE_ROLLS, from[k] = last[k] - u[k] * along;
    const bool first = !rnorm3(from, from);
    if (first) memcpy(from, front, sizeof from);
    rcross3(from, want, x);
    float turn = atan2f(rdot3(u, x), rdot3(from, want) - rdot3(from, u) * rdot3(want, u));
    const float most = ROLLS * fminf(rlen3(want), 1.0f);
    if (!first) turn = fmaxf(-most, fminf(turn, most));
    rcross3(front, from, x);
    return turn + atan2f(rdot3(u, x), rdot3(front, from) - rdot3(front, u) * rdot3(from, u));
}

void reconstruct_ragdoll_pose(const Walker &w, CorpseData &d, const float seen[4], Joint out[ACTOR_BONES]);

bool cache_rest_pose(Game &g, Corpse &c, const Walker &w, const float seen[4]) {
    if (c.data_slot >= CORPSE_DATA_SLOTS || !w.file || w.file->bones > ACTOR_BONES) return false;
    for (uint32_t k = 0; k < REST_POSE_SLOTS; ++k) {
        if (!g.people.rest_used[k]) {
            Joint tmp[ACTOR_BONES];
            reconstruct_ragdoll_pose(w, g.people.corpse_data[c.data_slot], seen, tmp);
            if (!pack_rest_pose(tmp, w.file->bones, g.people.rest_poses[k])) return false;
            g.people.rest_used[k] = 1;
            c.rest_slot = uint8_t(k);
            release_corpse_data(g.people, c);
            return true;
        }
    }
    return false;
}

void finish_ragdoll_slot(Game &g, RagdollSlot &sl, Corpse &c, const Walker &w) {
    if (ragdoll_good(sl.body) && c.data_slot < CORPSE_DATA_SLOTS) {
        CorpseData &d = g.people.corpse_data[c.data_slot];
        for (int i = 0; i < RAGDOLL_POINTS; ++i)
            memcpy(d.pts[i], sl.body.points[i].at, 12);
        c.state = Corpse::REST;
        c.rest_slot = 0xff;
        // Cache resting pose once (packed 14 B/joint) and free CorpseData.
        // Defer while gliding so the cached pose never bakes a transient root transform.
        if (w.glides <= 0.0f) {
            float seen[4];
            people_seen_visual(w, seen);
            cache_rest_pose(g, c, w, seen);
        }
    } else if (c.data_slot < CORPSE_DATA_SLOTS) {
        // Keep last pre-abort pose so > 128 cliff drops never flash underground before blending.
        memcpy(g.people.corpse_data[c.data_slot].pts, sl.prev_pts, sizeof sl.prev_pts);
        if (c.seen_last || sl.seen_last) {
            c.state = Corpse::BLEND_D1;
            c.blend = 0.0f;
        } else {
            c.state = Corpse::D1;
            release_corpse_data(g.people, c);
        }
    } else {
        c.state = Corpse::D1;
    }
    sl = {};
    c.slot = 0xff;
}

int fill_ragdoll_solids(const Game &g, RagdollBox boxes[SOLIDS]) {
    int n = 0;
    for (int i = 0; i < g.solid_count && n < SOLIDS; ++i) {
        const Solid &s = g.solids[i];
        if (s.open > 0.4f || !g.story.visible(s.form)) continue;
        boxes[n].frame = frame_of(g, s);
        memcpy(boxes[n].low, s.low, 12);
        memcpy(boxes[n].high, s.high, 12);
        ++n;
    }
    return n;
}

// Finds local centroids of up to 5 bones in one pass over the skin runs (computed once at fall start).
void bone_local_centers_5(const ActorHeader *a, const uint8_t bone_idx[5], float out[5][3]) {
    float sum[5][3] = {};
    int cnt[5] = {};
    for (int k = 0; k < 5; ++k) out[k][0] = out[k][1] = out[k][2] = 0.0f;
    if (!a) return;
    const ActorRun *run = actor_table<ActorRun>(a, a->run_offset);
    const float(*w)[4] = actor_table<float[4]>(a, a->weight_offset);
    for (uint32_t i = 0; i < a->runs; ++i) {
        const bool two = run[i].second != NO_BONE;
        int match = -1;
        if (!two) {
            for (int k = 0; k < 5; ++k)
                if (run[i].bone == bone_idx[k] && bone_idx[k] < a->bones) {
                    match = k;
                    break;
                }
        }
        if (match >= 0) {
            for (uint32_t n = 0; n < run[i].points; ++n) {
                sum[match][0] += w[0][0], sum[match][1] += w[0][1], sum[match][2] += w[0][2];
                ++cnt[match];
                w += 1;
            }
        } else {
            w += run[i].points * (two ? 2u : 1u);
        }
    }
    for (int k = 0; k < 5; ++k) {
        if (cnt[k] > 0) {
            const float inv = 1.0f / float(cnt[k]);
            out[k][0] = sum[k][0] * inv, out[k][1] = sum[k][1] * inv, out[k][2] = sum[k][2] * inv;
        }
    }
}

uint8_t longest_child(const ActorBone *b, uint32_t nbones, uint32_t parent) {
    uint8_t best = NO_BONE;
    float best_d2 = 25.0f; // > 5 units
    for (uint32_t i = 0; i < nbones; ++i) {
        if (b[i].parent != parent || b[i].role == BONE_WEAPON) continue;
        const float d2 = b[i].at[0] * b[i].at[0] + b[i].at[1] * b[i].at[1] + b[i].at[2] * b[i].at[2];
        if (d2 > best_d2) best_d2 = d2, best = uint8_t(i);
    }
    return best;
}

bool map_humanoid_bones(const Walker &w, uint8_t map[RAGDOLL_POINTS], uint8_t &pelvis_bone, uint8_t &neck_bone) {
    memset(map, NO_BONE, RAGDOLL_POINTS);
    pelvis_bone = neck_bone = NO_BONE;
    if (w.creature || !w.file || w.file->bones == 0 || w.file->bones > ACTOR_BONES) return false;
    const ActorBone *b = actor_table<ActorBone>(w.file, w.file->bone_offset);
    uint8_t spine = NO_BONE;
    for (uint32_t i = 0; i < w.file->bones; ++i) {
        if (b[i].role == BONE_HEAD) map[RAGDOLL_HEAD] = uint8_t(i);
        if (b[i].role == BONE_NECK) neck_bone = uint8_t(i);
        switch (b[i].name) {
        case 1: spine = uint8_t(i); break;
        case 3: map[RAGDOLL_CHEST] = uint8_t(i); break;
        case 5: if (neck_bone == NO_BONE) neck_bone = uint8_t(i); break;
        case 6: map[RAGDOLL_HEAD] = uint8_t(i); break;
        case 8: map[RAGDOLL_L_SHOULDER] = uint8_t(i); break;
        case 9: map[RAGDOLL_L_ELBOW] = uint8_t(i); break;
        case 10: map[RAGDOLL_L_HAND] = uint8_t(i); break;
        case 12: map[RAGDOLL_R_SHOULDER] = uint8_t(i); break;
        case 13: map[RAGDOLL_R_ELBOW] = uint8_t(i); break;
        case 14: map[RAGDOLL_R_HAND] = uint8_t(i); break;
        default: break;
        }
    }
    if (map[RAGDOLL_CHEST] == NO_BONE || map[RAGDOLL_HEAD] == NO_BONE ||
        map[RAGDOLL_L_SHOULDER] == NO_BONE || map[RAGDOLL_L_ELBOW] == NO_BONE ||
        map[RAGDOLL_R_SHOULDER] == NO_BONE || map[RAGDOLL_R_ELBOW] == NO_BONE)
        return false;
    map[RAGDOLL_SPINE] = spine;

    // Identify pelvis: sibling of Spine with >= 2 child legs (CAST*.DAT), else parent of Chest (clay::person).
    if (spine != NO_BONE && b[spine].parent != NO_PARENT) {
        const uint32_t root = b[spine].parent;
        for (uint32_t i = 0; i < w.file->bones; ++i) {
            if (b[i].parent != root || b[i].name != 0) continue;
            int kids = 0;
            for (uint32_t k = 0; k < w.file->bones; ++k)
                if (b[k].parent == i && b[k].name == 0) ++kids;
            if (kids >= 2) {
                pelvis_bone = uint8_t(i);
                break;
            }
        }
    }
    if (pelvis_bone == NO_BONE && b[map[RAGDOLL_CHEST]].parent != NO_PARENT) pelvis_bone = uint8_t(b[map[RAGDOLL_CHEST]].parent);
    if (pelvis_bone == NO_BONE) return false;
    map[RAGDOLL_HIPS] = pelvis_bone;

    // Sample idle pose 0 at yaw 0 (+x ahead, +y left) to assign L_HIP/R_HIP unambiguously.
    const ActorAnimation *idle = actor_animation(w.file, ANIMATION_IDLE);
    if (!idle) return false;
    Joint *jp = scr_pose[0];
    Bone *bn = scr_bones[0];
    const float zero[3] = {0.0f, 0.0f, 0.0f};
    actor_sample(w.file, idle, 0.0f, jp);
    actor_bones(w.file, jp, actor_place(zero, 0.0f), bn);
    uint8_t legs[2] = {NO_BONE, NO_BONE};
    float leg_y[2] = {0.0f, 0.0f};
    int found = 0;
    for (uint32_t i = 0; i < w.file->bones && found < 2; ++i) {
        if (b[i].parent != pelvis_bone || b[i].name != 0 || b[i].role != BONE_PLAIN) continue;
        if (longest_child(b, w.file->bones, i) == NO_BONE) continue;
        legs[found] = uint8_t(i);
        leg_y[found] = bn[i].column[3][1] - bn[pelvis_bone].column[3][1];
        ++found;
    }
    if (found < 2) return false;
    if (leg_y[0] >= leg_y[1]) map[RAGDOLL_L_HIP] = legs[0], map[RAGDOLL_R_HIP] = legs[1];
    else map[RAGDOLL_L_HIP] = legs[1], map[RAGDOLL_R_HIP] = legs[0];
    map[RAGDOLL_L_KNEE] = longest_child(b, w.file->bones, map[RAGDOLL_L_HIP]);
    map[RAGDOLL_R_KNEE] = longest_child(b, w.file->bones, map[RAGDOLL_R_HIP]);
    if (map[RAGDOLL_L_KNEE] == NO_BONE || map[RAGDOLL_R_KNEE] == NO_BONE) return false;
    map[RAGDOLL_L_FOOT] = longest_child(b, w.file->bones, map[RAGDOLL_L_KNEE]);
    map[RAGDOLL_R_FOOT] = longest_child(b, w.file->bones, map[RAGDOLL_R_KNEE]);
    return true;
}

void sample_ragdoll_pts(const ActorHeader *file, const Bone bones[ACTOR_BONES], const uint8_t map[RAGDOLL_POINTS],
                        const float head_off[3], const float l_hand_off[3], const float r_hand_off[3],
                        const float l_foot_off[3], const float r_foot_off[3], float out[RAGDOLL_POINTS][3]) {
    for (int i = 0; i < RAGDOLL_POINTS; ++i) {
        if (map[i] < file->bones) memcpy(out[i], bones[map[i]].column[3], 12);
        else out[i][0] = out[i][1] = out[i][2] = 0.0f;
    }
    const auto shift_centroid = [&](int pt, const float off[3]) {
        if (map[pt] >= file->bones) return;
        const Bone &bn = bones[map[pt]];
        for (int k = 0; k < 3; ++k)
            out[pt][k] += bn.column[0][k] * off[0] + bn.column[1][k] * off[1] + bn.column[2][k] * off[2];
    };
    shift_centroid(RAGDOLL_HEAD, head_off);
    shift_centroid(RAGDOLL_L_HAND, l_hand_off);
    shift_centroid(RAGDOLL_R_HAND, r_hand_off);
    shift_centroid(RAGDOLL_L_FOOT, l_foot_off);
    shift_centroid(RAGDOLL_R_FOOT, r_foot_off);
    if (map[RAGDOLL_SPINE] == NO_BONE) {
        for (int k = 0; k < 3; ++k) out[RAGDOLL_SPINE][k] = 0.5f * (out[RAGDOLL_HIPS][k] + out[RAGDOLL_CHEST][k]);
    }
    const auto extend = [&](int prev_i, int cur_i, int out_i, float len) {
        if (map[out_i] != NO_BONE) return;
        float d[3], u[3];
        rsub3(out[cur_i], out[prev_i], d);
        if (!rnorm3(d, u)) u[0] = 0.0f, u[1] = 0.0f, u[2] = -1.0f;
        for (int k = 0; k < 3; ++k) out[out_i][k] = out[cur_i][k] + u[k] * len;
    };
    extend(RAGDOLL_L_SHOULDER, RAGDOLL_L_ELBOW, RAGDOLL_L_HAND, 20.0f);
    extend(RAGDOLL_R_SHOULDER, RAGDOLL_R_ELBOW, RAGDOLL_R_HAND, 20.0f);
    extend(RAGDOLL_L_HIP, RAGDOLL_L_KNEE, RAGDOLL_L_FOOT, 26.0f);
    extend(RAGDOLL_R_HIP, RAGDOLL_R_KNEE, RAGDOLL_R_FOOT, 26.0f);
}

void start_corpse_ragdoll(Game &g, const Walker &w, float dt, bool from_seat, const float pre_seen[4]) {
    Corpse *c = corpse_alloc(g.people, w.who);
    if (!c) return;
    if (!g.room || w.waits || w.creature || w.sits == 2 || g.people.ragdoll_off) {
        c->state = Corpse::D1;
        return;
    }
    // Enforce max RAGDOLL_SLOTS (2) falling bodies at a time: additional concurrent deaths use D1 immediately (law 19.35).
    const int rag_slot = free_ragdoll_slot(g.people);
    if (rag_slot < 0) {
        c->state = Corpse::D1;
        return;
    }
    const uint8_t data_slot = alloc_corpse_data(g.people);
    if (data_slot >= CORPSE_DATA_SLOTS) {
        c->state = Corpse::D1;
        return;
    }
    uint8_t map[RAGDOLL_POINTS], pelvis_bone = NO_BONE, neck_bone = NO_BONE;
    if (!map_humanoid_bones(w, map, pelvis_bone, neck_bone)) {
        g.people.corpse_data_used[data_slot] = 0;
        c->state = Corpse::D1;
        return;
    }

    Joint *pose_now = scr_pose[0], *pose_prev = scr_pose[1];
    Bone *bn_now = scr_bones[0], *bn_prev = scr_bones[1];
    const ActorAnimation *anim = people_movement(w, from_seat ? uint8_t(ANIMATION_SIT) : w.role);
    if (!anim) anim = actor_animation(w.file, ANIMATION_IDLE);
    if (!anim) {
        g.people.corpse_data_used[data_slot] = 0;
        c->state = Corpse::D1;
        return;
    }
    actor_sample(w.file, anim, w.time, pose_now);
    actor_sample(w.file, anim, fmaxf(0.0f, w.time - dt), pose_prev);
    const float use_at[3] = {from_seat ? pre_seen[0] : w.body.feet[0], from_seat ? pre_seen[1] : w.body.feet[1], from_seat ? pre_seen[2] : w.body.feet[2]};
    const float use_yaw = from_seat ? pre_seen[3] : w.body.yaw;
    actor_bones(w.file, pose_now, actor_place(use_at, use_yaw), bn_now);
    actor_bones(w.file, pose_prev, actor_place(use_at, use_yaw), bn_prev);

    float offs[5][3], p_now[RAGDOLL_POINTS][3], p_prev[RAGDOLL_POINTS][3];
    const uint8_t center_bones[5] = {map[RAGDOLL_HEAD], map[RAGDOLL_L_HAND], map[RAGDOLL_R_HAND], map[RAGDOLL_L_FOOT], map[RAGDOLL_R_FOOT]};
    bone_local_centers_5(w.file, center_bones, offs);
    const float *h_off = offs[0], *lh_off = offs[1], *rh_off = offs[2], *lf_off = offs[3], *rf_off = offs[4];
    sample_ragdoll_pts(w.file, bn_now, map, h_off, lh_off, rh_off, lf_off, rf_off, p_now);
    sample_ragdoll_pts(w.file, bn_prev, map, h_off, lh_off, rh_off, lf_off, rf_off, p_prev);

    static constexpr float MASS[RAGDOLL_POINTS] = {
        4.0f, 3.0f, 4.0f, 2.0f,
        1.5f, 1.0f, 0.7f,
        1.5f, 1.0f, 0.7f,
        2.0f, 1.5f, 1.0f,
        2.0f, 1.5f, 1.0f,
    };
    RagdollInput in[RAGDOLL_POINTS];
    const float inv_dt = !from_seat && dt > 1e-4f ? 1.0f / dt : 0.0f;
    for (int i = 0; i < RAGDOLL_POINTS; ++i) {
        memcpy(in[i].at, p_now[i], 12);
        for (int k = 0; k < 3; ++k) in[i].speed[k] = (p_now[i][k] - p_prev[i][k]) * inv_dt;
        in[i].radius = PEOPLE_RAGDOLL_RADII[i];
        in[i].mass = MASS[i];
    }

    float toss = 0;
    RagdollPush push = {{w.body.feet[0], w.body.feet[1], w.body.feet[2] + 62.0f}, {0.0f, 0.0f, 0.0f}};
    if (from_seat) {
        push.at[0] = p_now[RAGDOLL_HEAD][0], push.at[1] = p_now[RAGDOLL_HEAD][1], push.at[2] = p_now[RAGDOLL_HEAD][2];
        push.speed[0] = cosf(use_yaw) * 110.0f, push.speed[1] = sinf(use_yaw) * 110.0f, push.speed[2] = 0.0f;
    }
    for (int i = 0; i < int(g.people.death_push_count); ++i) {
        if (g.people.death_pushes[i].who != w.who) continue;
        memcpy(push.at, g.people.death_pushes[i].at, 12);
        memcpy(push.speed, g.people.death_pushes[i].vel, 12);
        toss = g.people.death_pushes[i].toss;
        g.people.death_pushes[i] = g.people.death_pushes[--g.people.death_push_count];
        break;
    }

    // `middle` is guaranteed clear by law 3.1 (standing capsule center after off_chair if seated).
    const float middle[3] = {w.body.feet[0], w.body.feet[1], w.body.feet[2] + 62.0f};
    const RagdollSolids solids{rag_boxes, fill_ragdoll_solids(g, rag_boxes)};
    RagdollSlot &sl = g.people.ragdolls[rag_slot];
    if (!ragdoll_start(sl.body, g.room, solids, middle, in, push)) {
        sl = {};
        g.people.corpse_data_used[data_slot] = 0;
        c->state = Corpse::D1;
        return;
    }
    ragdoll_toss(sl.body, toss);
    sl.who = w.who;
    sl.born = ++g.people.ragdoll_born;
    memcpy(sl.map, map, sizeof map);
    sl.pelvis_bone = pelvis_bone;
    sl.neck_bone = neck_bone;
    sl.seen_last = 0;
    sl.started = 1; // defer first ragdoll_step until next picture so start + step never share a frame
    CorpseData &d = g.people.corpse_data[data_slot];
    for (int i = 0; i < RAGDOLL_POINTS; ++i) {
        memcpy(sl.prev_pts[i], sl.body.points[i].at, 12);
        memcpy(d.pts[i], sl.body.points[i].at, 12);
    }
    c->state = Corpse::FALLING;
    c->slot = uint8_t(rag_slot);
    c->data_slot = data_slot;
    c->rest_slot = 0xff;
    c->blend = 0.0f;
    d.pelvis_bone = pelvis_bone;
    d.neck_bone = neck_bone;
    d.toes[0] = d.toes[1] = 0;
    memset(d.fronts, 0, sizeof d.fronts);
    memcpy(d.head_off, h_off, sizeof d.head_off);
    memcpy(d.l_hand_off, lh_off, sizeof d.l_hand_off);
    memcpy(d.r_hand_off, rh_off, sizeof d.r_hand_off);
    memcpy(d.l_foot_off, lf_off, sizeof d.l_foot_off);
    memcpy(d.r_foot_off, rf_off, sizeof d.r_foot_off);
    memcpy(d.map, map, sizeof map);
}

void reconstruct_ragdoll_pose(const Walker &w, CorpseData &c, const float seen[4], Joint out[ACTOR_BONES]) {
    const ActorAnimation *idle = actor_animation(w.file, ANIMATION_IDLE);
    if (!idle) return;
    Joint *base_pose = scr_pose[0];
    Bone *base_bones = scr_bones[0];
    actor_sample(w.file, idle, 0.0f, base_pose);
    actor_bones(w.file, base_pose, actor_place(seen, seen[3]), base_bones);

    float base_pts[RAGDOLL_POINTS][3];
    sample_ragdoll_pts(w.file, base_bones, c.map, c.head_off, c.l_hand_off, c.r_hand_off, c.l_foot_off, c.r_foot_off, base_pts);

    float nw_q[ACTOR_BONES][4], nw_p[ACTOR_BONES][3];
    float bw_q[ACTOR_BONES][4];
    const ActorBone *b = actor_table<ActorBone>(w.file, w.file->bone_offset);
    for (uint32_t i = 0; i < w.file->bones; ++i) q_from_bone(base_bones[i], bw_q[i]);

    // Build pelvis frame alignment from (base_up, base_right) -> (rag_up, rag_right).
    float b_up[3], b_right[3], r_up[3], r_right[3];
    rsub3(base_pts[RAGDOLL_CHEST], base_pts[RAGDOLL_HIPS], b_up);
    rsub3(base_pts[RAGDOLL_R_HIP], base_pts[RAGDOLL_L_HIP], b_right);
    rsub3(c.pts[RAGDOLL_CHEST], c.pts[RAGDOLL_HIPS], r_up);
    rsub3(c.pts[RAGDOLL_R_HIP], c.pts[RAGDOLL_L_HIP], r_right);
    float q1[4], q2[4], d_root[4] = {0.0f, 0.0f, 0.0f, 1.0f};
    q_between(b_up, r_up, q1);
    float r_up_n[3], br_rot[3];
    if (rnorm3(r_up, r_up_n)) {
        q_rot(q1, b_right, br_rot);
        const float p1 = rdot3(br_rot, r_up_n), p2 = rdot3(r_right, r_up_n);
        const float br_p[3] = {br_rot[0] - r_up_n[0] * p1, br_rot[1] - r_up_n[1] * p1, br_rot[2] - r_up_n[2] * p1};
        const float rr_p[3] = {r_right[0] - r_up_n[0] * p2, r_right[1] - r_up_n[1] * p2, r_right[2] - r_up_n[2] * p2};
        q_between(br_p, rr_p, q2);
        q_mul(q2, q1, d_root);
    } else {
        memcpy(d_root, q1, sizeof d_root);
    }

    static constexpr int SEG_CHILD[RAGDOLL_POINTS] = {
        -1, RAGDOLL_CHEST, RAGDOLL_HEAD, -1,
        RAGDOLL_L_ELBOW, RAGDOLL_L_HAND, -1,
        RAGDOLL_R_ELBOW, RAGDOLL_R_HAND, -1,
        RAGDOLL_L_KNEE, RAGDOLL_L_FOOT, -1,
        RAGDOLL_R_KNEE, RAGDOLL_R_FOOT, -1,
    };
    int bone_to_pt[ACTOR_BONES];
    for (uint32_t i = 0; i < w.file->bones; ++i) bone_to_pt[i] = -1;
    for (int p = 0; p < RAGDOLL_POINTS; ++p)
        if (c.map[p] < w.file->bones) bone_to_pt[c.map[p]] = p;

    for (uint32_t i = 0; i < w.file->bones; ++i) {
        const uint32_t par = b[i].parent;
        if (par == NO_PARENT) {
            q_mul(d_root, bw_q[i], nw_q[i]);
            memcpy(nw_p[i], c.pts[RAGDOLL_HIPS], 12);
            continue;
        }
        q_mul(nw_q[par], base_pose[i].turn, nw_q[i]);
        float off[3];
        q_rot(nw_q[par], base_pose[i].at, off);
        for (int k = 0; k < 3; ++k) nw_p[i][k] = nw_p[par][k] + off[k];
        if (int(i) == int(c.pelvis_bone)) {
            q_mul(d_root, bw_q[i], nw_q[i]);
            memcpy(nw_p[i], c.pts[RAGDOLL_HIPS], 12);
            continue;
        }
        const int pt = bone_to_pt[i];
        if (pt < 0) continue;
        if (pt == RAGDOLL_HEAD || pt == RAGDOLL_L_HAND || pt == RAGDOLL_R_HAND) {
            const float *off_l = (pt == RAGDOLL_HEAD) ? c.head_off : (pt == RAGDOLL_L_HAND) ? c.l_hand_off : c.r_hand_off;
            float lc[3];
            q_rot(nw_q[i], off_l, lc);
            for (int k = 0; k < 3; ++k) nw_p[i][k] = c.pts[pt][k] - lc[k];
            continue;
        }
        if (pt == RAGDOLL_L_FOOT || pt == RAGDOLL_R_FOOT) {
            // Flatten downward-pointing boot toes onto the horizontal plane and center on the cached float foot centroid (law 19.28).
            const float *toe_l = (pt == RAGDOLL_L_FOOT) ? c.l_foot_off : c.r_foot_off;
            float toe_w[3];
            q_rot(nw_q[i], toe_l, toe_w);
            if (fabsf(toe_w[2]) > 0.5f) {
                const float flat[3] = {toe_w[0], toe_w[1], 0.0f};
                float dq[4], tmp_q[4];
                if (rlen3(flat) > 0.5f) {
                    q_between(toe_w, flat, dq);
                    q_mul(dq, nw_q[i], tmp_q);
                    memcpy(nw_q[i], tmp_q, sizeof tmp_q);
                    q_rot(nw_q[i], toe_l, toe_w);
                }
            }
            for (int k = 0; k < 3; ++k) nw_p[i][k] = c.pts[pt][k] - toe_w[k];
            continue;
        }
        if (pt != RAGDOLL_L_HIP && pt != RAGDOLL_R_HIP) memcpy(nw_p[i], c.pts[pt], 12);
        const int ch = SEG_CHILD[pt];
        if (ch < 0) continue;
        float b_dir[3], b_local[3], cur_dir[3], target_dir[3], bq_inv[4], dq[4], tmp_q[4];
        rsub3(base_pts[ch], base_pts[pt], b_dir);
        q_conj(bw_q[i], bq_inv);
        q_rot(bq_inv, b_dir, b_local);
        q_rot(nw_q[i], b_local, cur_dir);
        rsub3(c.pts[ch], nw_p[i], target_dir);
        q_between(cur_dir, target_dir, dq);
        q_mul(dq, nw_q[i], tmp_q);
        memcpy(nw_q[i], tmp_q, sizeof tmp_q);
        float axis[3];
        const bool has_axis = rnorm3(target_dir, axis);
        const float b_fwd[3] = {cosf(seen[3]), sinf(seen[3]), 0.0f};
        float fwd_l[3], fwd_w[3];
        q_rot(bq_inv, b_fwd, fwd_l);
        q_rot(nw_q[i], fwd_l, fwd_w);
        if ((pt == RAGDOLL_L_HIP || pt == RAGDOLL_R_HIP) && has_axis) {
            float shin[3], *last = c.fronts[pt == RAGDOLL_R_HIP];
            rsub3(c.pts[ch + 1], c.pts[ch], shin);
            const float roll = 0.5f * thigh_roll(r_right, axis, shin, fwd_w, last), s = sinf(roll);
            const float rq[4] = {axis[0] * s, axis[1] * s, axis[2] * s, cosf(roll)};
            q_mul(rq, nw_q[i], tmp_q);
            memcpy(nw_q[i], tmp_q, sizeof tmp_q);
            q_rot(nw_q[i], fwd_l, last);
        }
        // Rigs without foot bones (e.g. clay::person) carry rigid boots on the shin; roll around the shin axis
        // so a downward-pointing boot toe lies flat instead of stabbing through the floor (law 19.28).
        if ((pt == RAGDOLL_L_KNEE || pt == RAGDOLL_R_KNEE) && c.map[ch] == NO_BONE) {
            if (has_axis && fabsf(axis[2]) < 0.75f && fwd_w[2] < -0.2f) {
                const float p = rdot3(fwd_w, axis);
                const float perp[3] = {fwd_w[0] - axis[0] * p, fwd_w[1] - axis[1] * p, fwd_w[2] - axis[2] * p};
                float side[3] = {axis[1], -axis[0], 0.0f};
                if (rnorm3(side, side)) {
                    // Most toes point nearly straight down: without the side of the last picture the shin would turn over from one to the next.
                    int8_t &toe = c.toes[pt == RAGDOLL_R_KNEE];
                    if (rdot3(perp, side) * float(toe) <= (toe ? -0.7f * rlen3(perp) : 0.0f)) toe = rdot3(perp, side) < 0.0f ? -1 : 1;
                    side[0] *= float(toe), side[1] *= float(toe);
                    float rq[4];
                    q_between(perp, side, rq);
                    q_mul(rq, nw_q[i], tmp_q);
                    memcpy(nw_q[i], tmp_q, sizeof tmp_q);
                }
            }
        }
    }

    const float half_y = seen[3] * 0.5f;
    const float place_q[4] = {0.0f, 0.0f, sinf(half_y), cosf(half_y)};
    float place_qi[4];
    q_conj(place_q, place_qi);
    for (uint32_t i = 0; i < w.file->bones; ++i) {
        const uint32_t par = b[i].parent;
        const float *pq = par == NO_PARENT ? place_q : nw_q[par];
        const float *pp = par == NO_PARENT ? seen : nw_p[par];
        float pqi[4], rel[3];
        if (par == NO_PARENT) memcpy(pqi, place_qi, sizeof pqi);
        else q_conj(pq, pqi);
        q_mul(pqi, nw_q[i], out[i].turn);
        q_norm(out[i].turn);
        rsub3(nw_p[i], pp, rel);
        q_rot(pqi, rel, out[i].at);
        out[i].at[3] = 0.0f;
    }
}

} // namespace

Walker *people_find(Game &g, Form who) {
    for (Walker &w : g.people.list)
        if (w.who == who && who) return &w;
    return nullptr;
}

// Who comes first when there are more people than bodies (proofs/tla/Bodies.tla). Nobody vanishes near and before the player's eyes; who fights is not
// left out for somebody who only is nearer, or only is seen; and who comes nearer in front has a body before one can see that they had none.
enum Turn : uint8_t { TURN_KEEPS, TURN_FIGHTS, TURN_COMES, TURN_SEEN, TURN_OTHERS };
constexpr float NEAR_SEEN = 2500.0f, COMING = 3500.0f; // who walks comes on until the next look, a second later; measured on ten lists, 10.46

// In front of the player and not only a dot, whatever stands between. Not asked of the picture: a game that is not drawn must go the same way.
bool in_sight(const Game &g, const float at[3]) {
    constexpr float BEHIND = 300.0f, FAR = 6000.0f, WIDE = 0.7f; // the eye may be behind the player; WIDE: the cosine of a little more than half the picture
    const float ahead[2] = {cosf(g.me.yaw), sinf(g.me.yaw)};
    const float d[2] = {at[0] - g.me.feet[0] + ahead[0] * BEHIND, at[1] - g.me.feet[1] + ahead[1] * BEHIND};
    const float far = sqrtf(d[0] * d[0] + d[1] * d[1]);
    return far < FAR && d[0] * ahead[0] + d[1] * ahead[1] > WIDE * far;
}

Turn turn_of(const Game &g, const PlacedNow &now, bool has, bool fights) {
    if (has && g.people.moment) return TURN_KEEPS;
    const float far = apart(now.at, g.me.feet);
    const bool seen = in_sight(g, now.at);
    if (has && seen && far < NEAR_SEEN) return TURN_KEEPS;
    if (fights && !(now.flags & story::DEAD)) return TURN_FIGHTS;
    return seen && far < COMING ? TURN_COMES : has && seen ? TURN_SEEN : TURN_OTHERS;
}

void people_gather(Game &g) {
    People &p = g.people;
    story::Story &s = g.story;
    struct Near {
        Form who;
        const ActorHeader *file;
        float far;
        Turn turn;
        bool before(const Near &o) const { return turn != o.turn ? turn < o.turn : far < o.far; }
    } best[PEOPLE];
    int n = 0;
    p.missing = 0;
    for (int i = 1; i < s.persons_count; ++i) {
        const Form who = s.persons[i].placed;
        const PlacedNow &now = s.placed_now(who);
        if (!is_here(g, now.place) || !s.visible(who) || (g.resumes && !s.persons[i].near)) continue;
        const ActorHeader *file = body_of(g, who);
        if (!file) {
            ++p.missing;
            continue;
        }
        const Turn turn = turn_of(g, now, people_find(g, who), s.persons[i].enemy);
        const Near one = {who, file, apart(now.at, g.me.feet) * (s.persons[i].near ? 0.8f : 1.0f), turn}; // no quick changes
        int k = n < int(PEOPLE) ? n++ : n;
        if (k == n && !one.before(best[n - 1])) {
            ++p.missing;
            continue;
        }
        if (k == n) --k, ++p.missing;
        for (; k > 0 && one.before(best[k - 1]); --k) best[k] = best[k - 1];
        best[k] = one;
    }
    for (Walker &w : p.list) {
        bool stays = false;
        for (int i = 0; i < n; ++i) stays |= best[i].who == w.who;
        if (stays) continue;
        if (w.who) corpse_forget(p, w.who);
        w = {};
        for (int i = 0; i < g.trigger_count; ++i) g.triggers[i].inside &= uint16_t(~(2u << (&w - p.list))); // whoever comes next has not stood there
    }
    for (int i = 0; i < n; ++i) {
        if (people_find(g, best[i].who)) continue;
        for (Walker &w : p.list) {
            if (w.who) continue;
            appear(g, w, best[i].who, best[i].file);
            break;
        }
    }
    for (int i = 1; i < s.persons_count; ++i) s.persons[i].near = people_find(g, s.persons[i].placed) != nullptr;
    p.moment = false;
}

void people_moved(Game &g, Form who) {
    Walker *w = people_find(g, who);
    g.people.next_gather = 0;
    if (!w) return;
    const PlacedNow &now = g.story.placed_now(who);
    if (apart(now.at, w->body.feet) < 0.5f && fabsf(now.at[2] - w->body.feet[2]) < PLAYER_STEP) return; // only switched
    g.story.person(who)->seat = 0;
    w->sits = 0;
    w->glides = 0;
    settle(g, *w, now.at);
    w->body.yaw = angle(turned(now.yaw));
    w->stage = Walker::BEGINS;
    corpse_forget(g.people, who);
}

void people_step(Game &g, float dt) {
    People &p = g.people;
    const bool stands = g.story.state->menu || g.story.state->boxes; // time does
    if ((p.next_gather -= dt) <= 0) {
        p.next_gather = 1.0f;
        people_gather(g);
    }
    for (Walker &w : p.list) {
        if (!w.who) continue;
        const uint8_t role = w.role;
        w.moves = false;
        w.least = 0;
        w.gait_flags &= uint8_t(~GAIT_MOVE);
        if (w.waits != !ground(g, w.body.feet)) {
            if (w.sits) w.waits = !w.waits;
            else stand(g, w);
        }
        if (!stands) {
            act(g, w, dt);
            if (!w.body.grounded && !w.moves && !w.sits && !w.waits) player_move(w.body, g.room, {}, dt);
        }
        if (GAIT_ON) {
            const bool fight = g.story.person(w.who)->enemy != 0;
            const bool armed = fight && g.story.weapon(g.story.wields(w.who))->kind > story::WEAPON_HANDS;
            if (armed) w.gait_flags |= GAIT_ARMED | GAIT_OUT; else w.gait_flags &= uint8_t(~GAIT_OUT);
            const bool loco = w.role == ANIMATION_WALK || w.role == ANIMATION_RUN || w.role == ANIMATION_CREEP;
            const bool moving = (w.gait_flags & GAIT_MOVE) != 0 && loco;
            const bool gesture = g.life.list[&w - g.people.list].gesture.weight > 0.0f;
            const bool block = sever_mask(g, w.who) != 0 || gesture;
            float view = w.gait_view;
            if (!fight) {
                if (w.gait_mix <= 0.0f) view = w.body.yaw;
                else view = angle(w.gait_view + clamp(angle(w.body.yaw - w.gait_view), -7.0f * dt, 7.0f * dt));
            }
            people_gait(w, armed && !block, moving, w.gait_way, view, block);
        }
        animate(w, role, dt);
    }
    if (stands) return;
    if (!p.ragdoll_off) {
        const RagdollSolids solids{rag_boxes, fill_ragdoll_solids(g, rag_boxes)};
        int total_budget = int(RAGDOLL_SLOTS) * RAGDOLL_FRAME_STEPS;
        for (Corpse &c : p.corpses) {
            if (!c.who) continue;
            const Walker *w = people_find(g, c.who);
            if (!w) {
                corpse_release_slot(p, c);
                c = {};
                continue;
            }
            if (c.state == Corpse::FALLING && c.slot < RAGDOLL_SLOTS) {
                RagdollSlot &sl = p.ragdolls[c.slot];
                if (!g.room || w->waits) {
                    sl = {};
                    c.slot = 0xff;
                    if (c.seen_last && c.data_slot < CORPSE_DATA_SLOTS) {
                        c.state = Corpse::BLEND_D1;
                        c.blend = 0.0f;
                    } else {
                        c.state = Corpse::D1;
                        release_corpse_data(p, c);
                    }
                    continue;
                }
                if (sl.started) {
                    sl.started = 0;
                    continue; // defer first step of this body only (never starve the other falling body)
                }
                if (ragdoll_rests(sl.body)) {
                    finish_ragdoll_slot(g, sl, c, *w);
                    continue;
                }
                const int per_body = total_budget < RAGDOLL_FRAME_STEPS ? total_budget : RAGDOLL_FRAME_STEPS;
                if (per_body <= 0) continue;
                for (int i = 0; i < RAGDOLL_POINTS; ++i) memcpy(sl.prev_pts[i], sl.body.points[i].at, 12);
                const int ran = ragdoll_step_limited(sl.body, g.room, solids, dt, per_body);
                total_budget -= ran;
                // Defer finish_ragdoll_slot (reconstruct + pack) to the next picture when substeps ran;
                // skip copying points on a D1 abort so cliff drops keep sl.prev_pts until finish runs.
                if (c.data_slot < CORPSE_DATA_SLOTS && (!ragdoll_rests(sl.body) || ragdoll_good(sl.body))) {
                    for (int i = 0; i < RAGDOLL_POINTS; ++i) memcpy(p.corpse_data[c.data_slot].pts[i], sl.body.points[i].at, 12);
                }
            } else if (c.state == Corpse::BLEND_D1) {
                c.blend = fminf(c.blend + dt / FALLBACK_BLEND, 1.0f);
                if (c.blend >= 1.0f || !c.seen_last) {
                    c.state = Corpse::D1;
                    release_corpse_data(p, c);
                }
            }
        }
    }
    p.death_push_count = 0; // drain any unconsumed pushes at the end of each step
    p.arrives = false;
    make_room(g, dt);
    close_doors(g);
    for (const Walker &w : p.list) told(g, w);
    elsewhere(g, dt);
}

float people_hip(const Walker &w) { return w.gait_from + (w.gait_to - w.gait_from) * clamp(w.gait_t, 0.0f, 1.0f); }

void people_gait(Walker &w, bool want, bool moving, float way, float view, bool block) {
    if (!GAIT_ON) {
        w.gait_flags &= uint8_t(~(GAIT_WANT | GAIT_MOVE | GAIT_BACK | GAIT_BLOCK));
        return;
    }
    if (block) want = moving = false;
    if (want) w.gait_flags |= GAIT_WANT; else w.gait_flags &= uint8_t(~GAIT_WANT);
    if (block) w.gait_flags |= GAIT_BLOCK; else w.gait_flags &= uint8_t(~GAIT_BLOCK);
    if (!block) w.gait_view = view;
    if (moving) {
        w.gait_flags |= GAIT_MOVE;
        w.gait_way = way;
    } else if (w.body.grounded) {
        w.gait_flags &= uint8_t(~(GAIT_MOVE | GAIT_BACK));
    }
    float target = 0.0f;
    if (w.body.grounded) {
        if (want && moving) {
            const float delta = angle(way - view);
            if (!(w.gait_flags & GAIT_BACK) && fabsf(delta) > GAIT_BACK_IN) w.gait_flags |= GAIT_BACK;
            else if ((w.gait_flags & GAIT_BACK) && fabsf(delta) < GAIT_BACK_OUT) w.gait_flags &= uint8_t(~GAIT_BACK);
            const float eff = (w.gait_flags & GAIT_BACK) ? angle(delta - (delta >= 0.0f ? PI : -PI)) : delta;
            target = clamp(eff, -GAIT_HIP_MAX, GAIT_HIP_MAX);
        }
    } else {
        target = want ? w.gait_to : 0.0f;
    }
    if (fabsf(target - w.gait_to) > 1e-4f) {
        w.gait_from = people_hip(w);
        w.gait_to = target;
        w.gait_t = 0.0f;
    }
}

// Turns a pose over around the feet: 1 lies. People fall on their backs, creatures on their side.
static void lay(const ActorHeader *file, Joint *pose, float how, bool creature) {
    const float half = (creature ? 0.25f : -0.25f) * PI * how, y = sinf(half), c = cosf(half), sn = 2 * y * c, cs = 1 - 2 * y * y;
    const float up = (creature ? 0.16f * file->height : 9.0f) * how; // the thickness of a back
    const int a = creature ? 0 : 1, b = (a + 1) % 3, d = (a + 2) % 3; // around a, from b to d
    const ActorBone *bones = actor_table<ActorBone>(file, file->bone_offset);
    for (uint32_t i = 0; i < file->bones; ++i) {
        if (bones[i].parent != NO_PARENT) continue;
        Joint &j = pose[i];
        const float t[4] = {j.turn[0], j.turn[1], j.turn[2], j.turn[3]}, m = j.at[b], n = j.at[d];
        j.turn[a] = c * t[a] + y * t[3];
        j.turn[b] = c * t[b] - y * t[d];
        j.turn[d] = c * t[d] + y * t[b];
        j.turn[3] = c * t[3] - y * t[a];
        j.at[b] = cs * m - sn * n;
        j.at[d] = cs * n + sn * m;
        if (creature) j.at[1] += 0.5f * file->height * sn;
        j.at[2] += up;
    }
}

// Computes tight local bounds of a posed skin without allocating a full point buffer.
static void skin_bounds(const ActorHeader *a, const Bone *bones, float low[3], float high[3]) {
    for (int k = 0; k < 3; ++k) low[k] = 1e9f, high[k] = -1e9f;
    const ActorRun *run = actor_table<ActorRun>(a, a->run_offset);
    const float(*w)[4] = actor_table<float[4]>(a, a->weight_offset);
    for (uint32_t i = 0; i < a->runs; ++i) {
        const float(*m1)[4] = bones[run[i].bone].column;
        const bool two = run[i].second != NO_BONE;
        const float(*m2)[4] = two ? bones[run[i].second].column : nullptr;
        for (uint32_t n = 0; n < run[i].points; ++n) {
            float p[3];
            if (!two) {
                const float x = w[0][0], y = w[0][1], z = w[0][2];
                for (int k = 0; k < 3; ++k) p[k] = m1[0][k] * x + m1[1][k] * y + m1[2][k] * z + m1[3][k];
                ++w;
            } else {
                const float x1 = w[0][0], y1 = w[0][1], z1 = w[0][2], o1 = w[0][3];
                const float x2 = w[1][0], y2 = w[1][1], z2 = w[1][2], o2 = w[1][3];
                for (int k = 0; k < 3; ++k)
                    p[k] = m1[0][k] * x1 + m1[1][k] * y1 + m1[2][k] * z1 + m1[3][k] * o1 +
                           m2[0][k] * x2 + m2[1][k] * y2 + m2[2][k] * z2 + m2[3][k] * o2;
                w += 2;
            }
            for (int k = 0; k < 3; ++k) low[k] = fminf(low[k], p[k]), high[k] = fmaxf(high[k], p[k]);
        }
    }
}

// Target lying pose at `how == 1`: ANIMATION_LIE for people that have it, else idle rotated by lay().
static void lying_target(const Walker &w, Joint *out) {
    const ActorAnimation *lying = !w.creature ? actor_animation(w.file, ANIMATION_LIE) : nullptr;
    if (lying) {
        actor_sample(w.file, lying, 0.0f, out);
        return;
    }
    const ActorAnimation *idle = actor_animation(w.file, ANIMATION_IDLE);
    if (!idle) idle = actor_table<ActorAnimation>(w.file, w.file->animation_offset);
    actor_sample(w.file, idle, 0.0f, out);
    lay(w.file, out, 1.0f, w.creature);
}

void people_rest(const Game &g, Walker &w) {
    if (!g.room || w.waits || w.ground[2] || w.sits || !w.body.grounded) return;
    Joint *pose = scr_pose[0];
    Bone *bones = scr_bones[0];
    const float zero[3] = {0.0f, 0.0f, 0.0f};
    lying_target(w, pose);
    actor_bones(w.file, pose, actor_place(zero, 0.0f), bones);
    float low[3], high[3];
    skin_bounds(w.file, bones, low, high);

    // Sample up to 15 downward rays across the lying footprint (11 along major axis to catch stair nosings, 4 on the sides).
    const float cx = 0.5f * (low[0] + high[0]), cy = 0.5f * (low[1] + high[1]);
    const float rx = 0.5f * (high[0] - low[0]), ry = 0.5f * (high[1] - low[1]);
    const bool along_x = rx >= ry;
    const float major = fmaxf(along_x ? rx : ry, 10.0f), minor = fmaxf(along_x ? ry : rx, 6.0f);
    const auto ray_off = [&](int i, float &ox, float &oy) {
        if (i < 11) {
            const float m = major * (float(i) * 0.2f - 1.0f);
            ox = along_x ? m : 0.0f, oy = along_x ? 0.0f : m;
        } else {
            const float m = (i == 11 || i == 12) ? -major * 0.5f : major * 0.5f;
            const float s = (i == 11 || i == 13) ? -minor : minor;
            ox = along_x ? m : s, oy = along_x ? s : m;
        }
    };
    const float *feet = w.body.feet, c = cosf(w.body.yaw), s = sinf(w.body.yaw);
    const float down[3] = {0.0f, 0.0f, -1.0f};
    constexpr float STEP_LIMIT = 22.0f; // catches slopes <= 0.5 and stair risers, rejects adjacent tables/counters/ledges
    double sx = 0, sy = 0, sz = 0, sxx = 0, sxy = 0, syy = 0, sxz = 0, syz = 0;
    float hits[15][3], hit_n[15][3], spine_z[11];
    bool spine_ok[11] = {};
    int n = 0;
    bool has_center = false;
    float center_n[3] = {0.0f, 0.0f, 1.0f}, center_z = feet[2], center_dx = 0.0f, center_dy = 0.0f;
    const auto sample = [&](int i, float ref_z, float up, float range, bool &ok, float &dx_out, float &dy_out, float &hz_out, float *hn_out) {
        float ox, oy;
        ray_off(i, ox, oy);
        const float lx = cx + ox, ly = cy + oy;
        dx_out = c * lx - s * ly, dy_out = s * lx + c * ly;
        const float from[3] = {feet[0] + dx_out, feet[1] + dy_out, ref_z + up};
        RayHit hit;
        ok = ray_room(g.room, from, down, range, hit) && hit.normal[2] > 0.5f;
        if (!ok) return;
        hz_out = from[2] - hit.distance;
        memcpy(hn_out, hit.normal, 12);
        hits[n][0] = dx_out, hits[n][1] = dy_out, hits[n][2] = hz_out;
        memcpy(hit_n[n], hit.normal, sizeof hit_n[n]);
        ++n;
        sx += dx_out, sy += dy_out, sz += hz_out;
        sxx += double(dx_out) * dx_out, sxy += double(dx_out) * dy_out, syy += double(dy_out) * dy_out;
        sxz += double(dx_out) * hz_out, syz += double(dy_out) * hz_out;
    };
    float dx = 0, dy = 0, hz = 0, hn[3];
    // Center ray first, then walk outward along both halves of the spine so a nearby counter/crate breaks that branch.
    sample(5, feet[2], PLAYER_STEP, 2.0f * PLAYER_STEP, has_center, dx, dy, hz, hn);
    if (has_center) memcpy(center_n, hn, sizeof center_n), center_z = hz, center_dx = dx, center_dy = dy, spine_z[5] = hz, spine_ok[5] = true;
    for (int dir = -1; dir <= 1; dir += 2) {
        float prev_z = has_center ? center_z : feet[2];
        for (int step = 1; step <= 5; ++step) {
            const int i = 5 + dir * step;
            bool ok = false;
            sample(i, prev_z, STEP_LIMIT, 2.0f * STEP_LIMIT, ok, dx, dy, hz, hn);
            if (!ok) break;
            spine_z[i] = prev_z = hz, spine_ok[i] = true;
        }
    }
    // Side rays reference their adjacent spine sample (indices 3 and 7) so slopes don't falsely reject them.
    for (int i = 11; i < 15; ++i) {
        const int sp = (i == 11 || i == 12) ? 3 : 7;
        const float ref_z = spine_ok[sp] ? spine_z[sp] : (has_center ? center_z : feet[2]);
        bool ok = false;
        sample(i, ref_z, STEP_LIMIT, 2.0f * STEP_LIMIT, ok, dx, dy, hz, hn);
    }

    float nx = center_n[0], ny = center_n[1], nz = center_n[2];
    float a_z = has_center ? center_z + (center_n[0] * center_dx + center_n[1] * center_dy) / center_n[2] : center_z;
    int on_center_slope = 0;
    if (has_center && center_n[2] < 0.995f) {
        for (int i = 0; i < n; ++i) {
            const float align = hit_n[i][0] * center_n[0] + hit_n[i][1] * center_n[1] + hit_n[i][2] * center_n[2];
            const float plane_z = a_z - (center_n[0] * hits[i][0] + center_n[1] * hits[i][1]) / center_n[2];
            if (align > 0.99f && fabsf(hits[i][2] - plane_z) < 1.0f) ++on_center_slope;
        }
    }
    if (on_center_slope >= 3) {
        // Smooth slope: keep the center ray's exact plane without letting an adjacent flat floor skew it.
    } else if (n >= 3) {
        // Fit z = a + b * dx + c * dy by least squares in double precision.
        const double dn = double(n);
        const double m00 = dn, m01 = sx, m02 = sy;
        const double m11 = sxx, m12 = sxy, m22 = syy;
        const double c00 = m11 * m22 - m12 * m12;
        const double c01 = m02 * m12 - m01 * m22;
        const double c02 = m01 * m12 - m02 * m11;
        const double det = m00 * c00 + m01 * c01 + m02 * c02;
        if (fabs(det) > 1e-6) {
            const double c11 = m00 * m22 - m02 * m02;
            const double c12 = m01 * m02 - m00 * m12;
            const double c22 = m00 * m11 - m01 * m01;
            const double a = (c00 * sz + c01 * sxz + c02 * syz) / det;
            const double b = (c01 * sz + c11 * sxz + c12 * syz) / det;
            const double d = (c02 * sz + c12 * sxz + c22 * syz) / det;
            if (b * b + d * d < 3.0) {
                const double inv = 1.0 / sqrt(1.0 + b * b + d * d);
                nx = float(-b * inv), ny = float(-d * inv), nz = float(inv);
                double bump = 0.0; // lift onto top of stair edges instead of cutting through risers
                for (int i = 0; i < n; ++i) {
                    const double over = double(hits[i][2]) - (a + b * hits[i][0] + d * hits[i][1]);
                    if (over > bump) bump = over;
                }
                a_z = float(a + bump);
            }
        }
    } else if (!has_center && n > 0) {
        a_z = hits[0][2], nx = 0.0f, ny = 0.0f, nz = 1.0f;
    }
    w.ground[0] = nx, w.ground[1] = ny, w.ground[2] = nz;
    // Perpendicular distance from feet to the fitted ground plane minus lowest skin point keeps the body flush on any slope.
    w.ground[3] = nz * (a_z - feet[2]) - low[2];
}

// Turns a pose over around the feet, from upright to the ground's normal.
static void lean(const Walker &w, Joint *pose, float how) {
    const float c = cosf(w.body.yaw), s = sinf(w.body.yaw), nx = c * w.ground[0] + s * w.ground[1], ny = c * w.ground[1] - s * w.ground[0];
    float x = -ny * how, y = nx * how, r = 1.0f + w.ground[2];
    const float one = 1.0f / sqrtf(x * x + y * y + r * r);
    x *= one, y *= one, r *= one;
    const float lift = w.ground[3] * how;
    const ActorBone *bones = actor_table<ActorBone>(w.file, w.file->bone_offset);
    for (uint32_t i = 0; i < w.file->bones; ++i) {
        if (bones[i].parent != NO_PARENT) continue;
        Joint &j = pose[i];
        const float t[4] = {j.turn[0], j.turn[1], j.turn[2], j.turn[3]}, p[3] = {j.at[0], j.at[1], j.at[2]};
        j.turn[0] = r * t[0] + x * t[3] + y * t[2];
        j.turn[1] = r * t[1] + y * t[3] - x * t[2];
        j.turn[2] = r * t[2] + x * t[1] - y * t[0];
        j.turn[3] = r * t[3] - x * t[0] - y * t[1];
        const float u = 2 * y * p[2], v = -2 * x * p[2], q = 2 * (x * p[1] - y * p[0]); // twice the axis across the place
        j.at[0] = p[0] + r * u + y * q + nx * lift;
        j.at[1] = p[1] + r * v - x * q + ny * lift;
        j.at[2] = p[2] + r * q + x * v - y * u + w.ground[2] * lift;
    }
}

static bool pose_of_clock(const Walker &w, float time, float time_before, float mix, uint8_t before_role, Joint *pose) {
    Joint *other = scr_pose[1];
    const ActorAnimation *now = people_movement(w, w.role);
    if (!now) now = actor_animation(w.file, ANIMATION_IDLE);
    if (!now) return false;
    actor_sample(w.file, now, time, pose);
    if (mix < 1.0f)
        if (const ActorAnimation *before = people_movement(w, before_role, true)) {
            actor_sample(w.file, before, time_before, other);
            actor_blend(w.file, pose, other, 1.0f - mix);
        }
    if (w.down > 0 && !w.sits) {
        const float how = w.down * w.down;
        const ActorAnimation *lying = !w.creature ? actor_animation(w.file, ANIMATION_LIE) : nullptr;
        if (lying) {
            actor_sample(w.file, lying, 0.0f, other);
            actor_blend(w.file, pose, other, how);
            if (w.ground[2]) lean(w, pose, how);
            else {
                float low[3] = {1e9f, 1e9f, 1e9f}, high[3] = {-1e9f, -1e9f, -1e9f};
                if (actor_box(w.file, lying, 0.0f, low, high)) {
                    const ActorBone *bones = actor_table<ActorBone>(w.file, w.file->bone_offset);
                    for (uint32_t i = 0; i < w.file->bones; ++i)
                        if (bones[i].parent == NO_PARENT) pose[i].at[2] -= low[2] * how;
                }
            }
        } else {
            const ActorAnimation *idle = actor_animation(w.file, ANIMATION_IDLE);
            actor_sample(w.file, idle ? idle : now, 0.0f, other);
            actor_blend(w.file, pose, other, how);
            lay(w.file, pose, how, w.creature);
            if (w.ground[2]) lean(w, pose, how);
        }
    }
    return true;
}

static bool pose_of_old(const Walker &w, Joint *pose) {
    return pose_of_clock(w, w.time, w.time_before, w.mix, w.before, pose);
}

static bool pose_of_decided(const Walker &w, Joint *pose) {
    return pose_of_clock(w, w.game_time, w.game_time_before, w.game_mix, w.game_before, pose);
}

static bool gait_split_sample(const Walker &w, AnimationRole role, float aim_seconds, float loco_seconds, float mix, const Joint *shared_upper, Joint *out, bool before = false) {
    const ActorAnimation *loco = actor_animation(w.file, role);
    if (!loco) return false;
    actor_sample(w.file, loco, loco_seconds, out);
    const ActorAnimation *aim = people_movement(w, ANIMATION_AIM, before);
    if (!aim || !(mix > 0.0f)) return true;
    Joint lower[ACTOR_BONES], upper[ACTOR_BONES], joined[ACTOR_BONES];
    memcpy(lower, out, sizeof(Joint) * w.file->bones);
    if (shared_upper) memcpy(upper, shared_upper, sizeof(Joint) * w.file->bones);
    else actor_sample(w.file, aim, aim_seconds, upper);
    if (!gait_join(w.file, lower, upper, people_hip(w), joined)) return true;
    if (mix >= 1.0f) {
        memcpy(out, joined, sizeof(Joint) * w.file->bones);
    } else {
        actor_blend(w.file, joined, lower, 1.0f - clamp(mix, 0.0f, 1.0f));
        memcpy(out, joined, sizeof(Joint) * w.file->bones);
    }
    return true;
}

static bool pose_of(const Walker &w, Joint *pose) {
    // A blow, a hit, a gesture, a missing limb and a fall keep today's pose and precedence, also while blending in.
    const bool old_role = w.role == ANIMATION_STRIKE || w.role == ANIMATION_HIT ||
                          (w.mix < 1.0f && (w.before == ANIMATION_STRIKE || w.before == ANIMATION_HIT));
    if (!GAIT_ON || w.down > 0.0f || (w.gait_flags & GAIT_BLOCK) || old_role) return pose_of_old(w, pose);
    const bool split = w.gait_mix > 0.0f;
    const bool cur_loco = is_loco(w.role), bef_loco = w.mix < 1.0f && is_loco(w.before);
    const bool air = w.gait_air > 0.0f && w.gait_air_time >= 0.0f;
    if (!air && !(split && (cur_loco || bef_loco))) return pose_of_old(w, pose);
    const ActorAnimation *now = people_movement(w, w.role);
    if (!now) now = actor_animation(w.file, ANIMATION_IDLE);
    if (!now) return false;
    Joint cur_upper[ACTOR_BONES];
    bool have_cur_upper = false;
    if (split && cur_loco) {
        if (air) {
            if (const ActorAnimation *aim = people_movement(w, ANIMATION_AIM)) {
                actor_sample(w.file, aim, w.time, cur_upper);
                have_cur_upper = true;
            }
        }
        if (!gait_split_sample(w, AnimationRole(w.role), w.time, w.time, w.gait_mix, have_cur_upper ? cur_upper : nullptr, pose)) return false;
    } else {
        actor_sample(w.file, now, w.time, pose);
    }
    if (w.mix < 1.0f) {
        if (const ActorAnimation *before = people_movement(w, w.before, true)) {
            Joint other[ACTOR_BONES];
            if (split && bef_loco) {
                if (!gait_split_sample(w, AnimationRole(w.before), w.time_before, w.time_before, w.gait_mix, have_cur_upper && w.held >> 4 == (w.held & 15) ? cur_upper : nullptr, other, true)) return false;
            } else {
                actor_sample(w.file, before, w.time_before, other);
            }
            actor_blend(w.file, pose, other, 1.0f - w.mix);
        }
    }
    if (air) {
        if (const ActorAnimation *run = actor_animation(w.file, ANIMATION_RUN)) {
            Joint held[ACTOR_BONES], mixed[ACTOR_BONES];
            actor_sample(w.file, run, w.gait_air_time, held);
            const float upper = clamp(w.gait_mix, 0.0f, 1.0f);
            if (upper > 0.0f && gait_join(w.file, held, pose, people_hip(w), mixed)) {
                actor_blend(w.file, mixed, held, 1.0f - upper);
                actor_blend(w.file, pose, mixed, w.gait_air);
            } else {
                actor_blend(w.file, pose, held, w.gait_air);
            }
        }
    }
    return true;
}

bool people_box(const Walker &w, float low[3], float high[3]) {
    if (w.down > 0) return false;
    const ActorAnimation *now = people_movement(w, w.role);
    if (!now) now = actor_animation(w.file, ANIMATION_IDLE);
    for (int i = 0; i < 3; ++i) low[i] = 1e9f, high[i] = -1e9f;
    if (!now || !actor_box(w.file, now, w.game_time, low, high)) return false;
    const ActorAnimation *before = w.game_mix < 1.0f ? people_movement(w, w.game_before, true) : nullptr;
    if (!before) return true;
    const auto low_down = [](uint8_t role) { return role == ANIMATION_SIT || role == ANIMATION_LIE; };
    if (low_down(w.role) != low_down(w.game_before) || !actor_box(w.file, before, w.game_time_before, low, high)) return false;
    for (int i = 0; i < 3; ++i) low[i] -= 15, high[i] += 15; // an arm goes in a bow from one to the other
    return true;
}

bool people_box_visual(const Walker &w, float low[3], float high[3]) {
    if (w.down > 0) return false;
    if (GAIT_ON && (w.gait_mix > 0.0f || w.gait_air > 0.0f) && !(w.gait_flags & GAIT_BLOCK) && w.file && w.file->bones <= ACTOR_BONES) {
        Joint pose[ACTOR_BONES];
        if (!pose_of(w, pose)) return false;
        Bone bones[ACTOR_BONES];
        const float zero[3] = {0.0f, 0.0f, 0.0f};
        actor_bones(w.file, pose, actor_place(zero, 0.0f), bones);
        skin_bounds(w.file, bones, low, high);
        for (int i = 0; i < 3; ++i) low[i] -= 0.5f, high[i] += 0.5f;
        return true;
    }
    const ActorAnimation *now = people_movement(w, w.role);
    if (!now) now = actor_animation(w.file, ANIMATION_IDLE);
    for (int i = 0; i < 3; ++i) low[i] = 1e9f, high[i] = -1e9f;
    if (!now || !actor_box(w.file, now, w.time, low, high)) return false;
    const ActorAnimation *before = w.mix < 1.0f ? people_movement(w, w.before, true) : nullptr;
    if (!before) return true;
    const auto low_down = [](uint8_t role) { return role == ANIMATION_SIT || role == ANIMATION_LIE; };
    if (low_down(w.role) != low_down(w.before) || !actor_box(w.file, before, w.time_before, low, high)) return false;
    for (int i = 0; i < 3; ++i) low[i] -= 15, high[i] += 15; // an arm goes in a bow from one to the other
    return true;
}

void people_seen(const Walker &w, float out[4]) {
    for (int k = 0; k < 3; ++k) out[k] = w.body.feet[k] + w.glide[k] * w.glides;
    out[3] = w.body.yaw + w.glide[3] * w.glides;
}

void people_seen_visual(const Walker &w, float out[4]) {
    for (int k = 0; k < 3; ++k) out[k] = w.body.feet[k] + w.glide[k] * w.glides;
    const float yaw = GAIT_ON && w.gait_mix > 0.0f && !(w.gait_flags & GAIT_BLOCK) ? w.gait_view : w.body.yaw;
    out[3] = yaw + w.glide[3] * w.glides;
}

bool people_bones(const Walker &w, Bone out[ACTOR_BONES]) {
    Joint *pose = scr_pose[0];
    if (!pose_of_decided(w, pose)) return false;
    float at[4];
    people_seen(w, at);
    actor_bones(w.file, pose, actor_place(at, at[3]), out);
    return true;
}

bool people_bones_visual(const Walker &w, Bone out[ACTOR_BONES]) {
    Joint *pose = scr_pose[0];
    if (!pose_of(w, pose)) return false;
    float at[4];
    people_seen_visual(w, at);
    actor_bones(w.file, pose, actor_place(at, at[3]), out);
    return true;
}

void people_face(const Walker &w, float out[3]) {
    memcpy(out, w.body.feet, sizeof w.body.feet);
    out[2] += w.down > 0.5f ? 20.0f : w.file->height * 0.92f;
    if (!w.sits && w.down <= 0.0f) return;
    Bone *bones = scr_bones[0];
    if (!people_bones(w, bones)) return;
    const ActorBone *b = actor_table<ActorBone>(w.file, w.file->bone_offset);
    for (uint32_t i = 0; i < w.file->bones; ++i)
        if (b[i].role == BONE_HEAD) memcpy(out, bones[i].column[3], sizeof w.body.feet);
}

// Each kind of weapon is held in its own way (law 55.31). Whoever has no such movements has one for them all, or only that of a rifle.
const ActorAnimation *people_movement(const Walker &w, uint8_t role, bool before) {
    if (role == ANIMATION_AIM) {
        const uint32_t known = before ? w.held >> 4 : w.held & 15u, kind = known ? known : uint32_t(story::WEAPON_RIFLE);
        if (const ActorAnimation *own = actor_animation(w.file, AnimationRole(uint32_t(ANIMATION_HOLD) + kind - uint32_t(story::WEAPON_HANDS)))) return own;
    }
    return actor_animation(w.file, AnimationRole(role));
}

void people_animate(Walker &w, uint8_t before, float dt, float rate) {
    animate(w, before, dt);
    const float dir = GAIT_ON && (w.gait_flags & GAIT_BACK) && (w.gait_flags & GAIT_WANT) ? -1.0f : 1.0f;
    w.time += dt * (rate - 1.0f) * dir;
}
float people_speed(const Walker &w, AnimationRole goes) { return speed_of(w, goes); }
bool people_pose(const Walker &w, Joint *pose) { return pose_of(w, pose); }

void people_pack_air(People &p, const PackHeader *pack) {
    for (uint16_t &c : p.pack_air) c = 0xffffu;
    if (!GAIT_ON || !pack) return;
    const uint32_t count = pack_body_count(pack) < PACK_AIR_FILES ? pack_body_count(pack) : PACK_AIR_FILES;
    for (uint32_t i = 0; i < count; ++i) {
        const ActorHeader *file = pack_body_file(pack, i);
        bool copied = false;
        for (uint32_t j = 0; j < i; ++j)
            if (pack_body_file(pack, j) == file) {
                p.pack_air[i] = p.pack_air[j];
                copied = true;
                break;
            }
        if (!copied) p.pack_air[i] = gait_air_code(file);
    }
}

void people_air_dress(Walker &w) {
    w.gait_flags |= GAIT_AIR_READY;
    w.gait_air_time = -1.0f;
    if (!GAIT_ON || !w.file) return;
    float at = 0.0f;
    if (gait_air_moment(w.file, at)) w.gait_air_time = at;
}
Joint *people_scratch_pose() { return scr_pose[0]; }

const Placed *people_hold(const Game &g, const Walker &w, uint32_t part, Scene &out) {
    Bone *bones = scr_bones[0];
    if (!g.models || part >= g.models->parts || out.thing_count >= MAX_THINGS || !people_bones_visual(w, bones)) return nullptr;
    const ActorBone *b = actor_table<ActorBone>(w.file, w.file->bone_offset);
    const auto put = [&](uint32_t bone, uint32_t what) -> ::Placed & {
        ::Placed &p = out.things[out.thing_count++];
        p.part = what;
        for (int a = 0; a < 3; ++a) memcpy(p.frame.axis[a], bones[bone].column[a], sizeof p.frame.axis[a]);
        memcpy(p.frame.at, bones[bone].column[3], sizeof p.frame.at);
        light(g.glow, w.body.feet, p.tint, CHEST);
        return p;
    };
    if (const auto *worn = model_worn(g.models, part)) { // one on each hand, whatever the hands do
        const Placed *last = nullptr;
        for (uint32_t k = 0; k < w.file->bones && out.thing_count < MAX_THINGS; ++k)
            if (const uint32_t glove = b[k].name == BONE_RIGHT_HAND ? worn->right : b[k].name == BONE_LEFT_HAND ? worn->left : 0) last = &put(k, glove);
        return last;
    }
    for (uint32_t k = 0; k < w.file->bones; ++k) {
        if (b[k].role != BONE_WEAPON) continue;
        ::Placed &p = put(k, part);
        // Some strike animations pull BONE_WEAPON far from R Hand (name == 14); keep it anchored at its grip offset.
        const uint32_t par = b[k].parent;
        if (par != NO_PARENT && b[par].name == BONE_RIGHT_HAND) {
            const float *hand = bones[par].column[3];
            const float dx = p.frame.at[0] - hand[0], dy = p.frame.at[1] - hand[1], dz = p.frame.at[2] - hand[2];
            const float blen = sqrtf(b[k].at[0] * b[k].at[0] + b[k].at[1] * b[k].at[1] + b[k].at[2] * b[k].at[2]);
            if (dx * dx + dy * dy + dz * dz > fmaxf(blen * blen * 2.25f, 100.0f)) {
                for (int a = 0; a < 3; ++a)
                    p.frame.at[a] = hand[a] + bones[par].column[0][a] * b[k].at[0] + bones[par].column[1][a] * b[k].at[1] + bones[par].column[2][a] * b[k].at[2];
            }
        }
        return &p;
    }
    return nullptr;
}

void people_show(Game &g, Scene &out, const Plane *screen) {
    SCRATCH Joint pose[PEOPLE][ACTOR_BONES];
    for (Corpse &c : g.people.corpses) c.seen_last = 0;
    for (RagdollSlot &sl : g.people.ragdolls) sl.seen_last = 0;
    for (uint32_t i = 0; i < PEOPLE; ++i) {
        const Walker &w = g.people.list[i];
        if (!w.who) continue;
        Corpse *c = g.people.ragdoll_off ? nullptr : corpse_mut(g.people, w.who);
        const bool uses_rag = c && (c->state == Corpse::FALLING || c->state == Corpse::REST || c->state == Corpse::BLEND_D1);
        float seen[4];
        people_seen_visual(w, seen);
        if (g.behind.on && !behind_front(g)) {
            const float h = w.down > 0.5f ? 30.0f : w.sits ? w.file->height * 0.72f : w.file->height;
            const float *e = out.camera.eye;
            const float dx = seen[0] - e[0], dy = seen[1] - e[1];
            const float dz = e[2] < seen[2] ? seen[2] - e[2] : e[2] > seen[2] + h ? e[2] - (seen[2] + h) : 0.0f;
            if (dx * dx + dy * dy + dz * dz < 20.0f * 20.0f) continue;
        }
        const Frame at{{{1, 0, 0}, {0, 1, 0}, {0, 0, 1}}, {seen[0], seen[1], seen[2]}};
        const float reach = uses_rag ? w.extent + RAGDOLL_HIP_LIMIT + 40.0f : (w.down > 0 ? w.extent + fabsf(w.ground[3]) : w.extent);
        if (view_misses(screen, at, reach)) continue;
        if (c) {
            c->seen_last = 1;
            if (c->slot < RAGDOLL_SLOTS) g.people.ragdolls[c->slot].seen_last = 1;
        }
        if (uses_rag) {
            if (c->state == Corpse::REST && w.glides <= 0.0f) {
                if (c->rest_slot == 0xff) cache_rest_pose(g, *c, w, seen);
                if (c->rest_slot < REST_POSE_SLOTS) {
                    for (uint32_t j = 0; j < w.file->bones; ++j)
                        unpack_packed_joint(g.people.rest_poses[c->rest_slot][j], pose[i][j]);
                } else if (c->data_slot < CORPSE_DATA_SLOTS) {
                    reconstruct_ragdoll_pose(w, g.people.corpse_data[c->data_slot], seen, pose[i]);
                } else if (!pose_of(w, pose[i])) continue;
            } else if (c->data_slot < CORPSE_DATA_SLOTS) {
                reconstruct_ragdoll_pose(w, g.people.corpse_data[c->data_slot], seen, pose[i]);
                if (c->state == Corpse::BLEND_D1) {
                    if (pose_of(w, scr_pose[0])) actor_blend(w.file, pose[i], scr_pose[0], c->blend);
                }
            } else if (!pose_of(w, pose[i])) continue;
        } else if (!pose_of(w, pose[i])) continue;
        Actor &a = out.actors[out.actor_count++];
        a.who = i;
        a.pose = pose[i];
        memcpy(a.feet, seen, sizeof a.feet);
        a.yaw = seen[3];
        a.gone_mask = sever_mask(g, w.who);
        a.pick_rgb[0] = a.pick_rgb[1] = a.pick_rgb[2] = 0;
        life_show(g, i, pose[i], a);
        light(g.glow, w.body.feet, a.lit);
        aiming_show(g, i, a);
    }
}

void people_shadows_show(Game &g, Scene &out) {
    out.shadow_count = 0;
    if (g.people.shadows_off || out.bare || !g.room || !g.room->grid_offset) return;
    constexpr float SHADOW_REACH = 200.0f;
    static constexpr float DOWN[3] = {0.0f, 0.0f, -1.0f};
    for (uint32_t k = 0; k < out.actor_count && out.shadow_count < MAX_ACTORS; ++k) {
        const Actor &a = out.actors[k];
        if ((a.gone_mask & 1u) || a.who > PEOPLE) continue;
        const Walker &w = a.who == PEOPLE ? g.behind.body : g.people.list[a.who];
        if (!w.who || !w.file || w.waits || w.sits == 2) continue;
        ShadowCache &sc = g.people.shadow_cache[a.who];
        const bool still = w.body.grounded || w.down > 0.5f;
        const float dx = a.feet[0] - sc.at[0], dy = a.feet[1] - sc.at[1], dz = a.feet[2] - sc.at[2];
        const bool reuse = sc.valid && sc.room == g.room && still && (dx * dx + dy * dy < 36.0f) && (fabsf(dz) < 2.0f);
        if (!reuse) {
            sc.room = g.room;
            memcpy(sc.at, a.feet, sizeof sc.at);
            sc.valid = still ? 1 : 0;
            const float from[3] = {a.feet[0], a.feet[1], a.feet[2] + 8.0f};
            RayHit hit{};
            if (ray_room(g.room, from, DOWN, SHADOW_REACH + 8.0f, hit) && hit.normal[2] >= 0.35f) {
                sc.hit = 1;
                sc.z = from[2] - hit.distance;
                memcpy(sc.normal, hit.normal, sizeof sc.normal);
            } else {
                sc.hit = 0;
            }
        }
        if (!sc.hit) continue;
        const float drop = a.feet[2] - sc.z;
        if (drop < -8.0f || drop > SHADOW_REACH) continue;
        const float fade = 1.0f - fmaxf(drop, 0.0f) / SHADOW_REACH;
        const float base_a = w.down > 0.5f ? 26.0f : 52.0f;
        const uint8_t alpha = uint8_t(base_a * fade + 0.5f);
        if (alpha < 4) continue;
        Shadow &sh = out.shadows[out.shadow_count++];
        sh.at[0] = a.feet[0], sh.at[1] = a.feet[1], sh.at[2] = sc.z;
        sh.radius = clamp(w.file->height * 0.22f, 12.0f, 36.0f);
        memcpy(sh.normal, sc.normal, sizeof sh.normal);
        sh.alpha = alpha;
        sh.pad[0] = sh.pad[1] = sh.pad[2] = 0;
    }
}

} // namespace play
