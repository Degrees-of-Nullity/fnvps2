#include "framed.h"

#include "play.h"

#include <math.h>
#include <string.h>

namespace play {

namespace {

constexpr float FILLS = 0.6f, FILLS_LAST = 0.7f; // of the picture's height
constexpr float HIGH = 0.6f, LOW = 0.35f;        // of their height: where the camera stands
constexpr float ROOM = 40.0f, NEAREST = 70.0f;   // units: around the camera, and between it and them
constexpr float CUT = 0.025f, CLOSES = 0.3f, FALLS = 0.3f; // seconds of the world: the flash is still seen from behind; the lens closes in; the view sinks with who falls
constexpr int WAYS = 3;
constexpr float TURNS[WAYS][2] = {{0.259f, 0.966f}, {0.707f, 0.707f}, {-0.342f, 0.94f}}; // from the line to the player: 75, 45 and 110 degrees, as cosine and sine

float smooth(float t) { return t * t * (3 - 2 * t); }
float height(const Walker &w) { return fmaxf(w.sits ? w.file->height * 0.72f : w.file->height, 1.0f); }
// Of a camera without its lens: from how far away something so tall fills that part of the picture.
float distance(const Camera &c, float tall, float fills) { return tall * view_of(c).scale_y / (1 + c.closer) / (fills * float(SCREEN_HEIGHT)); }
float lens(float far, float wanted) { return fminf(fmaxf(far / wanted - 1, 0.0f), LENS); }
// How far it is, and which way.
float way_to(const float from[3], const float to[3], float dir[3]) {
    for (int k = 0; k < 3; ++k) dir[k] = to[k] - from[k];
    const float far = fmaxf(sqrtf(dot(dir, dir)), 1.0f);
    for (int k = 0; k < 3; ++k) dir[k] /= far;
    return far;
}
bool falls(const Game &g, const Framed &f) {
    const Walker &w = g.people.list[f.place];
    return f.how == Framed::LAST && (w.who != f.who || w.down > 0.0f || (g.story.placed_now(f.who).flags & story::DEAD) != 0);
}
void turn_to(Camera &c, const float at[3]) {
    const float x = at[0] - c.eye[0], y = at[1] - c.eye[1];
    c.yaw = atan2f(y, x), c.pitch = atan2f(at[2] - c.eye[2], fmaxf(sqrtf(x * x + y * y), 1.0f));
}

// Whether all that can be seen from there is in memory, and it is known what that is (#104.1).
bool is_held(const Game &g, const float eye[3], float floor) {
    const float feet[3] = {eye[0], eye[1], floor};
    return (!g.land || land_beyond(g.land->file, g.land->now, eye) <= 0) && seen_known(g.room, feet);
}

bool has_room(Game &g, const float eye[3], const float along[2], story::Form who, const float mid[3], const float struck[3]) {
    float dir[3] = {-along[1], along[0], 0};
    if (behind_free(g, eye, dir, ROOM) < ROOM) return false;
    dir[0] = along[1], dir[1] = -along[0];
    if (behind_free(g, eye, dir, ROOM) < ROOM) return false;
    const auto apart = [&](const float *feet) { return (feet[0] - eye[0]) * (feet[0] - eye[0]) + (feet[1] - eye[1]) * (feet[1] - eye[1]) > ROOM * ROOM; };
    for (const Walker &w : g.people.list)
        if (w.who && w.file && w.down < 0.5f && !apart(w.body.feet)) return false;
    if (!apart(g.me.feet) || hits_walker(g, eye, mid, who)) return false;
    const float far = way_to(eye, struck, dir);
    const Struck s = strike(g, eye, dir, far, player(g)); // where it hit is to be seen, whoever stands about
    return s.what == Struck::PERSON ? s.form == who : s.what == Struck::NOTHING || s.distance > far - 8;
}

// The next way to stand beside them. Several in one picture would be too long for it.
void tries(Game &g, Framed &f) {
    const bool last = f.how == Framed::LAST;
    const float (&turn)[2] = TURNS[WAYS - f.tries--];
    const float mid[3] = {f.at[0], f.at[1], f.at[2] + f.tall * 0.5f};
    const float far = fmaxf(distance({}, f.tall, last ? FILLS_LAST : FILLS), NEAREST);
    const float level[3] = {g.me.feet[0], g.me.feet[1], f.at[2]};
    float way[3], eye[2][3], along[2][3], room[2];
    way_to(f.at, level, way);
    const float up = f.tall * ((last ? LOW : HIGH) - 0.5f), all = sqrtf(far * far + up * up);
    for (int k = 0; k < 2; ++k) {
        const float s = k ? -turn[1] : turn[1];
        const float to[3] = {(way[0] * turn[0] - way[1] * s) * far, (way[1] * turn[0] + way[0] * s) * far, up};
        for (int i = 0; i < 3; ++i) along[k][i] = to[i] / all, eye[k][i] = mid[i] + to[i];
        room[k] = behind_free(g, mid, along[k], 2 * far + ROOM);
    }
    const int more = room[1] > room[0];
    for (int t = 0; t < 2 && !f.beside; ++t) {
        const int k = t ? 1 - more : more;
        if (room[k] < far + ROOM || !is_held(g, eye[k], f.at[2]) || !has_room(g, eye[k], along[k], f.who, mid, f.struck)) continue;
        memcpy(f.eye, eye[k], sizeof f.eye);
        f.beside = true, f.tries = 0;
    }
}

} // namespace

void framed_leaves(Framed &f) { f.how = Framed::LEAVES, f.beside = false, f.tries = 0, f.since = 0; }

void framed_hits(Game &g, const Walker &w, const float struck[3], bool last) {
    Framed &f = g.aiming.framed;
    f = {};
    f.how = last ? Framed::LAST : Framed::HITS, f.who = w.who, f.place = uint8_t(&w - g.people.list), f.tall = height(w);
    memcpy(f.at, w.body.feet, sizeof f.at);
    memcpy(f.struck, struck, sizeof f.struck);
    f.tries = g.aims->view & AIM_BEHIND && g.behind.body.file ? WAYS : 0;
}

void framed_step(Game &g, float dt) {
    Framed &f = g.aiming.framed;
    f.since += dt;
    if (const Walker &w = g.people.list[f.place]; f.who && w.who == f.who) memcpy(f.at, w.body.feet, sizeof f.at);
    f.sinks = falls(g, f) ? f.sinks + dt : 0;
    if (f.tries) tries(g, f);
}

bool framed_hit(const Game &g) { return aiming_plays(g.aiming) && g.aiming.framed.how != Framed::LEAVES && g.aiming.framed.since >= CUT && !g.aiming.framed.tries; }

void framed_view(const Game &g, Camera &c) {
    const Framed &f = g.aiming.framed;
    if (!framed_hit(g)) {
        if (g.behind.on) c.closer = f.how == Framed::LEAVES ? CLOSEST * smooth(fminf(f.since / CLOSES, 1.0f)) : CLOSEST;
        return;
    }
    const bool last = f.how == Framed::LAST;
    float high = last ? 0.55f : 0.5f;
    if (f.beside && g.behind.on) {
        const float dx = f.at[0] - f.eye[0], dy = f.at[1] - f.eye[1], d = sqrtf(dx * dx + dy * dy);
        const float far = fmaxf(distance({}, f.tall, last ? FILLS_LAST : FILLS), NEAREST);
        if (d < far) high += 0.15f * (1.0f - d / far);
    }
    // Some stand a while after the last shot, and fall then: from there on, and not from the shot.
    const float down = smooth(fminf(f.sinks / FALLS, 1.0f));
    float at[3] = {f.at[0], f.at[1], f.at[2] + f.tall * (high + (0.3f - high) * down)};
    if (last)
        for (const RagdollSlot &r : g.people.ragdolls)
            if (r.who == f.who && r.started && r.body.active) {
                for (int k = 0; k < 3; ++k) at[k] += (r.body.points[RAGDOLL_HIPS].at[k] - at[k]) * down;
                break;
            }
    // What was cut off stays in the picture, too.
    if (const SeverPiece &p = g.sever.piece; last && p.active && p.who == f.who && sever_mask(g, f.who))
        for (int k = 0; k < 3; ++k) at[k] += (p.pos[0][k] - at[k]) * 0.35f;
    // `behind_step` may have had a reason not to go there: controls that a script holds.
    const bool beside = f.beside && g.behind.on;
    if (!beside) head_of(g, c.eye);
    turn_to(c, at);
    float d[3];
    c.closer = beside ? 0.0f : lens(way_to(c.eye, at, d), distance(c, f.tall, last ? FILLS_LAST : FILLS));
}

void framed_page(const Game &g, Camera &c) {
    const Aiming &a = g.aiming;
    const AimEnemy &e = a.enemies[a.enemy];
    const Walker &w = g.people.list[e.place];
    if (w.who != e.who || !w.file) return;
    const float tall = height(w), t = smooth(a.open);
    const float mid[3] = {w.body.feet[0], w.body.feet[1], w.body.feet[2] + tall * 0.5f};
    float start[3], dir[3];
    head_of(g, start);
    const float d = way_to(start, mid, dir), near = distance(c, tall, FILLS) * (1 + c.closer); // with the lens as it is
    float go = fmaxf(d - fmaxf(near, ROOM), 0.0f);
    if (go > 0) go = behind_free(g, start, dir, go);
    const float there[3] = {start[0] + dir[0] * go, start[1] + dir[1] * go, start[2] + dir[2] * go};
    if (!is_held(g, there, w.body.feet[2])) go = 0; // never where the land does not hold (#104.1): the lens
    for (int k = 0; k < 3; ++k) c.eye[k] = start[k] + dir[k] * go * t;
    const Camera from = c;
    turn_to(c, mid);
    const float apart = (c.yaw - from.yaw) / 6.2831853f;
    c.yaw = from.yaw + (apart - floorf(apart + 0.5f)) * 6.2831853f * t, c.pitch = from.pitch + (c.pitch - from.pitch) * t;
    c.closer += fmaxf(lens(d - go, distance(c, tall, FILLS)) - c.closer, 0.0f) * t; // whatever is missing
}

float framed_floor(const Game &g) {
    const Aiming &a = g.aiming;
    if (framed_hit(g) && g.behind.on) return a.framed.at[2];
    if (a.state == Aiming::CHOOSES && a.enemy < a.count) return g.people.list[a.enemies[a.enemy].place].body.feet[2];
    return g.me.feet[2];
}

} // namespace play
