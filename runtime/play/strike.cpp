// What a shot or a blow meets, and what it does there.
#include "limbs.h"
#include "play.h"
#include "ray.h"
#include "scratch.h"

#include <math.h>
#include <string.h>

namespace play {

using story::Form;
using story::Kind;

float chance(Battle &b) {
    b.random ^= b.random << 13;
    b.random ^= b.random >> 17;
    b.random ^= b.random << 5;
    return float(b.random >> 8) / 16777216.0f;
}

void sparks(Game &g, Spark::Kind kind, const float at[3], const float normal[3], int count, float speed, float life, float size, float grow) {
    Battle &b = g.battle;
    const auto around = [&] { return (chance(b) * 2 - 1) * speed; };
    for (int i = 0; i < count; ++i) {
        Spark &s = b.sparks[b.next_spark];
        b.next_spark = (b.next_spark + 1) % SPARKS;
        s = {kind, {}, {}, 0, life * (0.7f + 0.6f * chance(b)), size * (0.7f + 0.6f * chance(b)), grow};
        for (int k = 0; k < 3; ++k) s.at[k] = at[k], s.speed[k] = normal[k] * speed * 0.6f + around();
    }
}

namespace {

// Where a line goes into a box about `low` to `high`; beyond `reach`: it does not.
float into_box(const float *from, const float *dir, const float *low, const float *high, float reach, int &side) {
    float enter = 0, leave = reach;
    side = -1;
    for (int k = 0; k < 3; ++k) {
        if (fabsf(dir[k]) < 1e-6f) {
            if (from[k] < low[k] || from[k] > high[k]) return reach + 1;
            continue;
        }
        const float a = (low[k] - from[k]) / dir[k], b = (high[k] - from[k]) / dir[k], near = fminf(a, b);
        if (near > enter) enter = near, side = k;
        leave = fminf(leave, fmaxf(a, b));
    }
    return enter <= leave ? enter : reach + 1;
}

// How far along the line a ball begins, or 0 from inside; beyond `reach`: it is not met.
float into_ball(const float *from, const float *dir, const float *middle, float size, float reach) {
    const float to[3] = {middle[0] - from[0], middle[1] - from[1], middle[2] - from[2]};
    const float along = dot(to, dir), off2 = dot(to, to) - along * along, size2 = size * size;
    if (off2 > size2 || along < -size) return reach + 1;
    return fmaxf(along - sqrtf(size2 - off2), 0.0f);
}

void at_distance(Struck &s, const float *from, const float *dir, float distance) {
    s.distance = distance;
    for (int k = 0; k < 3; ++k) s.at[k] = from[k] + dir[k] * distance;
}

// Whether somebody who walks is stopped by it, too.
bool in_the_way(const Game &g, const story::Placed &p) {
    if (p.type == story::PLACED_DOOR) return true;
    for (int i = 0; i < g.solid_count; ++i)
        if (g.solids[i].form == p.form) return true;
    return false;
}

void meet_things(const Game &g, const float *from, const float *dir, bool loose, Struck &best) {
    const story::Placed *all = story::table<story::Placed>(g.story.file, story::PLACED);
    for (int i = 0; i < g.here_count; ++i) {
        const story::Placed &p = all[g.here[i]];
        if (p.size <= 0 || p.model == story::NO_BODY || p.type < story::PLACED_DOOR) continue;
        const story::PlacedNow &now = g.story.placed[g.here[i]];
        const float middle[3] = {p.middle[0] + now.at[0] - p.at[0], p.middle[1] + now.at[1] - p.at[1], p.middle[2] + now.at[2] - p.at[2]};
        if (into_ball(from, dir, middle, p.size, best.distance) > best.distance || !g.story.visible(p.form)) continue;
        if (p.type == story::PLACED_DOOR && now.flags & story::OPEN) continue;
        if (!loose && !in_the_way(g, p)) continue;
        float low[3], high[3], own[3], way[3];
        if (!part_bounds(g.models, p.model, low, high)) continue;
        const float turn[3] = {p.turn[0], p.turn[1], now.yaw};
        const Frame f = standing(now.at, turn);
        const float to[3] = {from[0] - f.at[0], from[1] - f.at[1], from[2] - f.at[2]};
        for (int k = 0; k < 3; ++k) own[k] = dot(to, f.axis[k]), way[k] = dot(dir, f.axis[k]);
        int side;
        const float far = into_box(own, way, low, high, best.distance, side);
        if (far > best.distance || side < 0) continue; // what begins inside a thing's box leaves it
        at_distance(best, from, dir, far);
        best.what = Struck::THING, best.form = p.form, best.head = false;
        for (int k = 0; k < 3; ++k) best.normal[k] = f.axis[side][k] * (way[side] > 0 ? -1.0f : 1.0f);
    }
}

uint8_t bone_of(const ActorHeader *a, uint32_t point) {
    const ActorRun *runs = actor_table<ActorRun>(a, a->run_offset);
    for (uint32_t i = 0; i < a->runs; point -= runs[i++].points)
        if (point < runs[i].points) return uint8_t(runs[i].bone);
    return 0xff;
}
bool in_head(const ActorHeader *a, uint32_t bone) {
    const ActorBone *bones = actor_table<ActorBone>(a, a->bone_offset);
    for (uint32_t b = bone; b < a->bones; b = bones[b].parent)
        if (bones[b].role == BONE_HEAD) return true;
    return false;
}

// How far along the line somebody may be met; beyond `reach`: not at all. Quick, and never too far.
float near_walker(const Walker &w, const float *from, const float *dir, float spare, float reach) {
    const float more = (w.down > 0 ? fmaxf(10.0f, fabsf(w.ground[3])) : 10.0f) + spare; // the feet of somebody who lies are not on the floor
    float feet[4]; // and the turn
    people_seen(w, feet);
    const float ball = into_ball(from, dir, feet, w.file->reach + more, reach);
    float low[3], high[3];
    if (ball > reach || !people_box(w, low, high)) return ball;
    const float c = cosf(feet[3]), s = sinf(feet[3]), x = from[0] - feet[0], y = from[1] - feet[1];
    const float own[3] = {c * x + s * y, c * y - s * x, from[2] - feet[2]}, way[3] = {c * dir[0] + s * dir[1], c * dir[1] - s * dir[0], dir[2]};
    for (int k = 0; k < 3; ++k) low[k] -= spare + 1, high[k] += spare + 1;
    int side;
    return into_box(own, way, low, high, reach, side);
}

// Skins as they were last posed: many shots of one step meet the same few. Everybody's bones, and the points of some.
struct Posed {
    alignas(16) Bone bones[ACTOR_BONES];
    Walker as; // it is posed anew when anything about it is different
};
struct Points {
    alignas(16) float at[ACTOR_POINTS][4];
    const Posed *of;
};
constexpr int POINTS = 2;
SCRATCH Points skins[POINTS];
SCRATCH StrikeCache *extra_cache = nullptr;
} // namespace

StrikeCache::StrikeCache() : prev(extra_cache) { extra_cache = this; }
StrikeCache::~StrikeCache() { extra_cache = prev; }

namespace {
const Posed *bones_of(const Walker &w, uint32_t place) {
    if (place >= PEOPLE) return nullptr;
    SCRATCH Posed posed[PEOPLE];
    Posed &p = posed[place];
    if (p.as.file && !memcmp(&p.as, &w, sizeof w)) return &p;
    for (Points &s : skins)
        if (s.of == &p) s.of = nullptr;
    if (extra_cache)
        for (const void *&o : extra_cache->of)
            if (o == &p) o = nullptr;
    p.as.file = nullptr;
    if (!people_bones(w, p.bones)) return nullptr;
    memcpy(static_cast<void *>(&p.as), &w, sizeof w);
    return &p;
}
const float (*points_of(const Posed &p))[4] {
    SCRATCH int next = 0;
    for (const Points &s : skins)
        if (s.of == &p) return s.at;
    if (extra_cache)
        for (int k = 0; k < 2; ++k)
            if (extra_cache->of[k] == &p) return extra_cache->at[k];
    const int slots = extra_cache ? POINTS + 2 : POINTS;
    if (next >= slots) next = 0;
    const int slot = next;
    next = (next + 1) % slots;
    if (slot < POINTS) {
        Points &s = skins[slot];
        actor_points(p.as.file, p.bones, s.at);
        s.of = &p;
        return s.at;
    }
    const int k = slot - POINTS;
    actor_points(p.as.file, p.bones, extra_cache->at[k]);
    extra_cache->of[k] = &p;
    return extra_cache->at[k];
}

// A line seen along itself: how far aside, on two axes, something is.
struct Along {
    float a[3], b[3], a0, b0;
    Along(const float *from, const float *dir) {
        const float flat = sqrtf(dir[0] * dir[0] + dir[1] * dir[1]);
        a[0] = flat > 0.01f ? -dir[1] / flat : 1.0f, a[1] = flat > 0.01f ? dir[0] / flat : 0.0f, a[2] = 0; // level
        b[0] = -dir[2] * a[1], b[1] = dir[2] * a[0], b[2] = dir[0] * a[1] - dir[1] * a[0];
        a0 = dot(from, a), b0 = dot(from, b);
    }
};
constexpr float EDGE = 0.05f; // rounding

// On which sides of the line something lies that reaches `r` around `u`, `v`; EDGE makes up for rounding.
uint32_t sides_of(float u, float v, float r) { return uint32_t(u > r) | uint32_t(u < -r) << 1 | uint32_t(v > r) << 2 | uint32_t(v < -r) << 3; }

// All points hang between balls around the bones. When those are all on one side of the line, it misses. `sides`: of each ball.
bool bones_miss(const ActorHeader *a, const Bone *bones, const Along &line, float spare, uint8_t *sides) {
    const ActorBone *b = actor_table<ActorBone>(a, a->bone_offset);
    float low[4] = {1e9f, 1e9f, 1e9f, 1e9f}, high[4] = {-1e9f, -1e9f, -1e9f, -1e9f};
    for (uint32_t i = 0; i < a->bones; ++i) {
        const float *at = bones[i].column[3], u = dot(at, line.a) - line.a0, v = dot(at, line.b) - line.b0, r = b[i].size * 1.01f;
        sides[i] = uint8_t(sides_of(u, v, r + 2 * EDGE));
        if (!(b[i].size > 0)) continue;
        const float to[4] = {u, v, (u + v) * 0.70711f, (u - v) * 0.70711f};
        for (int k = 0; k < 4; ++k) low[k] = fminf(low[k], to[k] - r), high[k] = fmaxf(high[k], to[k] + r);
    }
    const float more = spare + 2 * EDGE;
    for (int k = 0; k < 4; ++k)
        if (low[k] < 1e9f && (low[k] > more || high[k] < -more)) return true;
    return false;
}

// The skin as it is now, triangle by triangle.
void meet_walker(const Walker &w, uint32_t place, const float *from, const float *dir, float spare, Struck &best) {
    const ActorHeader *a = w.file;
    const Along line(from, dir);
    const Posed *posed = bones_of(w, place);
    uint8_t balls[ACTOR_BONES];
    if (!posed || bones_miss(a, posed->bones, line, spare, balls)) return;
    const float(*points)[4] = points_of(*posed);
    // On which sides of the line each point is: a triangle with all three on one side is not met. Where the balls of its bones
    // say it already, that will do.
    SCRATCH uint8_t sides[ACTOR_POINTS];
    const float ax = line.a[0], ay = line.a[1], bx = line.b[0], by = line.b[1], bz = line.b[2], a0 = line.a0, b0 = line.b0;
    const ActorRun *run = actor_table<ActorRun>(a, a->run_offset);
    for (uint32_t r = 0, i = 0; r < a->runs; ++r) {
        const uint32_t end = i + run[r].points;
        if (const uint8_t both = run[r].second == NO_BONE ? balls[run[r].bone] : balls[run[r].bone] & balls[run[r].second]) {
            memset(sides + i, both, run[r].points);
            i = end;
        }
        for (; i < end; ++i) {
            const float *p = points[i];
            sides[i] = uint8_t(sides_of(p[0] * ax + p[1] * ay - a0, p[0] * bx + p[1] * by + p[2] * bz - b0, EDGE));
        }
    }
    const uint16_t *index = actor_table<uint16_t>(a, a->index_offset);
    int point = -1;
    float far = best.distance;
    for (uint32_t c = 0; c + 2 < a->corners; c += 3) {
        if (sides[index[c]] & sides[index[c + 1]] & sides[index[c + 2]]) continue;
        const float *p = points[index[c]], *q = points[index[c + 1]], *r = points[index[c + 2]];
        float u[3], v[3], to[3];
        for (int k = 0; k < 3; ++k) u[k] = q[k] - p[k], v[k] = r[k] - p[k], to[k] = from[k] - p[k];
        const float x[3] = {dir[1] * v[2] - dir[2] * v[1], dir[2] * v[0] - dir[0] * v[2], dir[0] * v[1] - dir[1] * v[0]};
        const float d = dot(u, x);
        if (fabsf(d) < 1e-6f) continue;
        const float s = dot(to, x) / d;
        if (s < 0 || s > 1) continue;
        const float y[3] = {to[1] * u[2] - to[2] * u[1], to[2] * u[0] - to[0] * u[2], to[0] * u[1] - to[1] * u[0]};
        const float t = dot(dir, y) / d, at = dot(v, y) / d;
        if (t < 0 || s + t > 1 || at < 0 || at >= far) continue;
        far = at;
        point = index[c];
    }
    if (point < 0 && spare > 0)
        for (uint32_t i = 0; i < a->points; ++i) {
            const float to[3] = {points[i][0] - from[0], points[i][1] - from[1], points[i][2] - from[2]};
            const float along = dot(to, dir);
            if (along > 0 && along < far && dot(to, to) - along * along < spare * spare) far = along, point = int(i);
        }
    if (point < 0) return;
    at_distance(best, from, dir, far);
    best.what = Struck::PERSON, best.form = w.who, best.bone = bone_of(a, uint32_t(point)), best.head = in_head(a, best.bone);
    for (int k = 0; k < 3; ++k) best.normal[k] = -dir[k];
}

void meet_player(const Game &g, const float *from, const float *dir, Struck &best) {
    const float *f = g.me.feet;
    const float low[3] = {f[0] - 15, f[1] - 15, f[2]}, high[3] = {f[0] + 15, f[1] + 15, f[2] + player_height(g.me)};
    int side;
    const float far = into_box(from, dir, low, high, best.distance, side);
    if (far > best.distance) return;
    at_distance(best, from, dir, far);
    best.what = Struck::PERSON, best.form = player(g), best.head = best.at[2] > f[2] + player_height(g.me) * 0.85f;
    for (int k = 0; k < 3; ++k) best.normal[k] = -dir[k];
}

// Whether a blow of `by` meets the raised guard of `who`: only from in front of it.
bool guarded(Game &g, Form who, Form by) {
    const bool mine = who == player(g), his = by == player(g);
    const Foe *f = mine ? nullptr : minds_of(g, who);
    if (mine ? g.battle.arms.guard < 1 : !f || f->guard <= 0) return false;
    const Walker *w = mine ? nullptr : people_find(g, who), *v = his ? nullptr : people_find(g, by);
    if ((!mine && !w) || (!his && !v)) return false;
    const float *to = mine ? g.me.feet : w->body.feet, *from = his ? g.me.feet : v->body.feet, yaw = mine ? g.me.yaw : w->body.yaw;
    const float facing[2] = {cosf(yaw), sinf(yaw)}, dir[2] = {to[0] - from[0], to[1] - from[1]};
    return from_front(facing, dir);
}

// Loose things fly off when they are hit.
void knock(Game &g, const Struck &s, float how) {
    if (placed(g, s.form).type != story::PLACED_ITEM) return;
    float speed[3];
    for (int i = 0; i < 3; ++i) speed[i] = -s.normal[i] * how * (0.8f + 0.4f * chance(g.battle));
    speed[2] = 90 + 60 * chance(g.battle);
    fling(g, s.form, speed);
}

} // namespace

void fling(Game &g, Form thing, const float speed[3]) {
    Knocked *k = g.battle.knocked;
    while (k < g.battle.knocked + KNOCKED && k->form && k->form != thing) ++k;
    if (k == g.battle.knocked + KNOCKED) return;
    if (k->form != thing) memcpy(k->from, g.story.placed_now(thing).at, sizeof k->from);
    k->form = thing, k->age = 0;
    memcpy(k->speed, speed, sizeof k->speed);
}

void knocked_step(Game &g, float dt) {
    dt = fminf(dt, 0.05f);
    for (Knocked &k : g.battle.knocked) {
        if (!k.form) continue;
        story::PlacedNow &now = g.story.placed_now(k.form);
        k.age += dt;
        k.speed[2] -= 600 * dt;
        float dir[3];
        const float fast = sqrtf(dot(k.speed, k.speed)), far = fast * dt;
        if (far < 1e-3f) continue;
        for (int i = 0; i < 3; ++i) dir[i] = k.speed[i] / fast;
        const float from[3] = {now.at[0], now.at[1], now.at[2] + 0.1f}; // or what it stands on would hold it
        RayHit hit;
        if (!ray_room(g.room, from, dir, far + 2, hit)) {
            for (int i = 0; i < 3; ++i) now.at[i] += dir[i] * far;
            now.yaw += 9 * dt;
            if (k.age < 3) continue;
            memcpy(now.at, k.from, sizeof now.at); // out of the world: as if it had not been hit
            k.form = 0;
        } else if (hit.normal[2] > 0.6f) { // lies
            for (int i = 0; i < 3; ++i) now.at[i] = from[i] + dir[i] * hit.distance;
            sparks(g, Spark::DUST, now.at, hit.normal, 2, 20, 0.5f, 4, 10);
            k.form = 0;
        } else { // off a wall
            const float in = dot(k.speed, hit.normal);
            for (int i = 0; i < 3; ++i) k.speed[i] = 0.4f * (k.speed[i] - 2 * in * hit.normal[i]);
        }
    }
}

bool aim_is_head(const ActorHeader *a, const AimBody &body, uint8_t part) {
    const ActorBone *bones = actor_table<ActorBone>(a, a->bone_offset);
    for (uint32_t i = 0; i < a->bones; ++i)
        if (bones[i].role == BONE_HEAD) return body.of[i] == part;
    return false;
}

uint8_t strike_parts(const Walker &w, uint32_t place, const AimBody &body, float at[AIM_PARTS][3]) {
    const Posed *posed = bones_of(w, place);
    if (!posed) return 0;
    const float(*points)[4] = points_of(*posed);
    const ActorRun *run = actor_table<ActorRun>(w.file, w.file->run_offset);
    uint32_t many[AIM_PARTS] = {};
    memset(at, 0, sizeof(float) * 3 * AIM_PARTS);
    for (uint32_t r = 0, i = 0; r < w.file->runs; i += run[r++].points) {
        const uint8_t part = body.of[run[r].bone];
        if (part == NO_PART) continue;
        many[part] += run[r].points;
        for (uint32_t k = i; k < i + run[r].points; ++k)
            for (int c = 0; c < 3; ++c) at[part][c] += points[k][c];
    }
    uint8_t there = 0;
    for (uint32_t p = 0; p < AIM_PARTS; ++p) {
        if (!many[p]) continue;
        there |= uint8_t(1 << p);
        for (int c = 0; c < 3; ++c) at[p][c] /= float(many[p]);
    }
    // The middle of something bent lies beside it: what is aimed at is the point of the skin that is nearest to it.
    float least[AIM_PARTS];
    const float *best[AIM_PARTS] = {};
    for (uint32_t r = 0, i = 0; r < w.file->runs; i += run[r++].points) {
        const uint8_t part = body.of[run[r].bone];
        if (part == NO_PART) continue;
        for (uint32_t k = i; k < i + run[r].points; ++k) {
            const float d[3] = {points[k][0] - at[part][0], points[k][1] - at[part][1], points[k][2] - at[part][2]}, far = dot(d, d);
            if (!best[part] || far < least[part]) best[part] = points[k], least[part] = far;
        }
    }
    for (uint32_t p = 0; p < AIM_PARTS; ++p)
        if (best[p]) memcpy(at[p], best[p], sizeof at[p]);
    return there;
}

// 37.4. Places of the skin of somebody that are near to the line from `from` along `dir`, the nearest first: at most `most`, and none within
// `apart` of a place before it, so that not all lie behind the same edge when they are tried for one that can be seen. A place counts that
// is not farther aside than the angle `within` (as a sine squared) and not beyond `reach`. `off`: how far aside each is, as the sine squared.
// How many.
int strike_nearest(const Walker &w, uint32_t place, const float *from, const float *dir, float within, float reach, float apart, float at[][3], float *off, int most) {
    const Posed *posed = bones_of(w, place);
    if (!posed || most <= 0) return 0;
    const float(*points)[4] = points_of(*posed);
    int n = 0;
    for (; n < most; ++n) {
        int best = -1;
        float sine = within + 1.0f;
        for (uint32_t i = 0; i < w.file->points; ++i) {
            const float v[3] = {points[i][0] - from[0], points[i][1] - from[1], points[i][2] - from[2]};
            const float all = dot(v, v), along = dot(v, dir);
            if (along <= 0 || along > reach) continue;
            const float s = (all - along * along) / all;
            if (s > within || s >= sine) continue;
            bool taken = false; // within `apart` of a place that is taken already
            for (int j = 0; j < n && !taken; ++j) {
                const float d[3] = {points[i][0] - at[j][0], points[i][1] - at[j][1], points[i][2] - at[j][2]};
                taken = dot(d, d) < apart * apart;
            }
            if (!taken) best = int(i), sine = s;
        }
        if (best < 0) break;
        memcpy(at[n], points[best], sizeof at[n]), off[n] = sine;
    }
    return n;
}

// 37.4. The middle of the skin of somebody as it is posed: the mean of its points.
bool strike_middle(const Walker &w, uint32_t place, float middle[3]) {
    const Posed *posed = bones_of(w, place);
    if (!posed || !w.file->points) return false;
    const float (*points)[4] = points_of(*posed);
    for (int k = 0; k < 3; ++k) middle[k] = 0.0f;
    for (uint32_t i = 0; i < w.file->points; ++i)
        for (int k = 0; k < 3; ++k) middle[k] += points[i][k];
    for (int k = 0; k < 3; ++k) middle[k] /= float(w.file->points);
    return true;
}

bool thing_nearer(const Game &g, const float *from, const float *dir, float aside, float along) {
    const story::Placed *all = story::table<story::Placed>(g.story.file, story::PLACED);
    for (int i = 0; i < g.here_count; ++i) {
        const story::Placed &p = all[g.here[i]];
        if (p.size <= 0 || p.model == story::NO_BODY || p.type < story::PLACED_DOOR) continue;
        const story::PlacedNow &now = g.story.placed[g.here[i]];
        if ((p.type == story::PLACED_DOOR && now.flags & story::OPEN) || !g.story.visible(p.form)) continue;
        const float to[3] = {p.middle[0] + now.at[0] - p.at[0] - from[0], p.middle[1] + now.at[1] - p.at[1] - from[1], p.middle[2] + now.at[2] - p.at[2] - from[2]};
        const float away = dot(to, to), on = dot(to, dir);
        if (on <= 0 || on >= along) continue; // not in front of them
        const float edge = fmaxf(sqrtf(away - on * on) - p.size, 0.0f); // the nearest that the ball about the thing comes to the line
        if (edge * edge < aside * away) return true;
    }
    return false;
}

Struck strike(Game &g, const float from[3], const float dir[3], float reach, Form by, float spare, bool loose, Form never) {
    if (g.land) reach = land_sees(*g.land, from, dir, reach);
    Struck best{};
    at_distance(best, from, dir, reach);
    RayHit hit;
    ++g.battle.rays;
    if (ray_room(g.room, from, dir, reach, hit)) {
        at_distance(best, from, dir, hit.distance);
        best.what = Struck::ROOM;
        memcpy(best.normal, hit.normal, sizeof best.normal);
    }
    meet_things(g, from, dir, loose, best);
    // The nearest first: who is behind somebody that is hit need not be posed.
    float begins[PEOPLE];
    for (uint32_t i = 0; i < PEOPLE; ++i) {
        const Walker &w = g.people.list[i];
        begins[i] = w.who && w.who != by && w.who != never && g.story.visible(w.who) ? near_walker(w, from, dir, spare, best.distance) : reach + 1;
    }
    for (;;) {
        uint32_t i = 0;
        for (uint32_t k = 1; k < PEOPLE; ++k)
            if (begins[k] < begins[i]) i = k;
        if (begins[i] > best.distance) break;
        begins[i] = reach + 1;
        meet_walker(g.people.list[i], i, from, dir, spare, best);
    }
    if (by != player(g)) meet_player(g, from, dir, best);
    return best;
}

void hurt_from(Game &g, const float *source) {
    Arms &a = g.battle.arms;
    a.hurt = 1;
    ++g.battle.borne;
    if (!source) {
        a.hurt_dir[0] = a.hurt_dir[1] = 0;
        a.hurt_has_dir = false;
        return;
    }
    const float dx = source[0] - g.me.feet[0], dy = source[1] - g.me.feet[1], d2 = dx * dx + dy * dy;
    if (d2 > 1e-4f) {
        const float inv = 1.0f / sqrtf(d2);
        a.hurt_dir[0] = dx * inv, a.hurt_dir[1] = dy * inv;
        a.hurt_has_dir = true;
    } else {
        a.hurt_dir[0] = a.hurt_dir[1] = 0;
        a.hurt_has_dir = false;
    }
}

void hit_target(Game &g, Form who, bool critical, bool hides) {
    Battle &b = g.battle;
    const story::Story &st = g.story;
    if (b.target != who) b.hit_tag = 0, b.hit_limb = 0, b.hit_tag_left = 0.0f;
    const float now_hp = st.value(who, story::HEALTH), max_hp = st.health_most(who);
    const bool killed = (st.placed_now(who).flags & story::DEAD) != 0 || now_hp <= 0.0f;
    b.target = who;
    b.target_dead = killed;
    b.target_health = killed || max_hp <= 0.0f ? 0.0f : fmaxf(0.0f, fminf(1.0f, now_hp / max_hp));
    b.target_left = killed ? 1.0f : 3.0f;
    const uint8_t tag = uint8_t((critical ? 1 : 0) | (hides ? 2 : 0));
    if (tag) b.hit_tag = tag, b.hit_tag_left = 1.5f;
}

// One line when something is worn so far that it does less, and when it is no good any more.
void worn_told(Game &g, story::Story::Worn now, bool clothes) {
    using Worn = story::Story::Worn;
    if (now != Worn::SAME) menus_refuse(g.menus, g.story, clothes ? TOLD_THIN : now == Worn::LESS ? TOLD_WORN : TOLD_USELESS);
}

float level_of(const Game &g, Form by, Form who) {
    const Form me = player(g);
    return who == me ? level_bears(g.story.level) : by == me ? level_deals(g.story.level) : 1.0f;
}

void strike_hits(Game &g, const Struck &s, Form by, const story::Weapon &w, const story::Ammo *rounds, float aimed, float times) {
    const Form me = player(g);
    if (by == me) g.battle.met = s.form;
    static const float up[3] = {0, 0, 1};
    if (s.what == Struck::NOTHING) return;
    if (s.what != Struck::PERSON) {
        sparks(g, is_blow(w) ? Spark::DUST : Spark::SMOKE, s.at, s.normal, 4, 40, 0.5f, 5, 14);
        if (!is_blow(w)) sparks(g, Spark::EMBER, s.at, s.normal, 2, 110, 0.25f, 2.5f, 0);
        happens(g, Cue::HITS, number_of(g, w.item), s.at, s.what == Struck::THING ? number_of_kind(g, s.form) : 0, s.normal);
        if (s.what == Struck::THING) {
            g.story.hurt(s.form, 0, by, w.item);
            knock(g, s, is_blow(w) ? 130.0f : 220.0f);
        }
        return;
    }
    story::Story &st = g.story;
    const float *set = story::table<float>(st.file, story::SETTINGS);
    const auto value = [&](Form who, int v) { return st.value(who, v); };
    const Form base = st.base_of(by);
    const story::Person *kind = st.is(base, Kind::PERSON) ? story::table<story::Person>(st.file, story::PERSONS) + st.index(base) : nullptr;
    const story::Item *item = st.item(w.item);
    const bool creature = by != me && kind && kind->flags & story::PERSON_CREATURE;
    Hit hit{&w, rounds, item ? float(item->damage) : 0.0f, by == me ? st.condition(me, w.item) : 1.0f, rounds && rounds->pellets ? rounds->pellets : w.pellets, s.head ? 2.0f : 1.0f, s.head};
    if (creature && w.kind == story::WEAPON_HANDS) hit.damage = float(kind->damage);
    if (by == me) hit.odds.damage = st.odds(story::POINT_DAMAGE, w.item, s.form), hit.odds.critical = st.odds(story::POINT_CRITICAL, w.item, s.form), hit.odds.cut = st.odds(story::POINT_THRESHOLD_ATK, w.item, s.form).plus;
    if (s.form == me) hit.odds.threshold = st.odds(story::POINT_THRESHOLD, w.item, by);
    hit.odds.chance = value(by, story::CRITICAL);
    hit.aimed = aimed, hit.times = times;
    const int skill = item && item->skill ? int(item->skill) : int(story::SKILL_LAST);
    const bool dead = st.placed_now(s.form).flags & story::DEAD;
    const Walker *who = s.form == me || dead ? nullptr : people_find(g, s.form);
    const bool hides = by == me && g.me.low && who && !minds_see_me(g, *who);
    const Attacker from{value(by, skill), value(by, story::STRENGTH), value(by, story::LUCK), value(by, story::SKILL_LAST), limb_arm(g, by, w), hides, creature};
    const Foe *foe = s.form == me ? nullptr : minds_of(g, s.form);
    Target to{};
    st.protection(s.form, to.threshold, to.resistance);
    to.resist = w.resist ? value(s.form, w.resist) : 0.0f;
    to.safe = st.placed_now(s.form).flags & story::GHOST;
    to.unaware = foe && !foe->enemy;
    Hurt h = hurt_by(set, hit, from, to, chance(g.battle));
    h.health *= level_of(g, by, s.form);
    if (s.form == me) h.health *= aiming_borne(g);
    const float past = h.health / hit.part; // before the guard
    const bool stopped = !dead && is_blow(w) && guarded(g, s.form, by);
    if (stopped) {
        h.health = blocked(set, h.health);
        sparks(g, Spark::EMBER, s.at, s.normal, 3, 90, 0.2f, 2.5f, 0);
        if (by != me) minds_stopped(g, by);
    }
    sparks(g, Spark::RED, s.at, s.normal, h.critical ? 7 : 4, 45, 0.45f, 4, 10);
    happens(g, Cue::HITS, creature && w.kind == story::WEAPON_HANDS ? number_of_body(g, by) : number_of(g, w.item), s.form == me ? nullptr : s.at, number_of_body(g, s.form), s.normal);
    LimbHit after{s.form, by, w.item, s.bone, limb_part(g, s), limb_hit(g, s), dead, false, false, false, h.critical, h.health, value(s.form, story::HEALTH), {s.at[0], s.at[1], s.at[2]}, {-s.normal[0], -s.normal[1], -s.normal[2]}};
    after.broken = after.limb && value(s.form, after.limb) <= 0;
    if (dead) return limb_after(g, after);
    if (by == me) ++g.battle.hits, g.battle.hidden += hides;
    if (s.form == me) {
        const Walker *src = by != me ? people_find(g, by) : nullptr;
        const float *at = src ? src->body.feet : by != me && st.is(by, Kind::PLACED) ? st.placed_now(by).at : nullptr;
        hurt_from(g, at);
        shake_hit(g.shake, st.health_most(me) > 0.0f ? h.health / st.health_most(me) : 0.5f);
    }
    g.battle.limb = after;
    g.sever.death_pending = 1;
    g.sever.death_handled = 0;
    st.hurt(s.form, h.health, by, w.item);
    if (s.form == me && past > 0.0f) worn_told(g, st.armour_struck(me, past, to.threshold, s.head ? story::COVERS_HEAD : story::COVERS_BODY), true);
    if (by == me && s.form != me) hit_target(g, s.form, h.critical, hides);
    minds_struck(g, s.form, by, h.health);
    after.harm = h.health;
    limb_hurt(g, s.form, by, after.limb, h.health / hit.part, w.item);
    if ((after.dies = st.placed_now(s.form).flags & story::DEAD)) {
        sparks(g, Spark::DUST, s.at, up, 4, 30, 0.8f, 8, 16);
        const float f = is_blow(w) ? 140.0f : 110.0f;
        const float pvel[3] = {-s.normal[0] * f, -s.normal[1] * f, -s.normal[2] * f + 20.0f};
        people_push_death(g, s.form, s.at, pvel);
    }
    limb_after(g, after);
}

} // namespace play
