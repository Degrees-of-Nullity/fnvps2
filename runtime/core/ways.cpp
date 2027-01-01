#include "ways.h"

#include <math.h>
#include <string.h>

namespace {

constexpr uint16_t NEW = 0xffff, SETTLED = 0xfffe;
constexpr float REACH = 400.0f;  // how far from the map somebody or a goal may be
constexpr float LEVEL = 110.0f;  // a floor within this is the one that somebody stands on: maps are drawn roughly, but nobody fits between two floors nearer than that
constexpr float LIKE = 600.0f;   // until a way is known, one to a goal so near to it will do
constexpr float LARGEST = 1e6f;  // of a coordinate

template <class T> const T *table(const WaysHeader *f, uint32_t offset) { return reinterpret_cast<const T *>(reinterpret_cast<const uint8_t *>(f) + offset); }
const WaysTile *tiles(const Ways &w) { return table<WaysTile>(w.file, w.file->tile_offset); }
const float *point(const Ways &w, uint16_t i) { return table<float>(w.file, w.file->point_offset) + 3 * i; }

float clamp(float v, float low, float high) { return v < low ? low : v > high ? high : v; }
int after(int e) { return e == 2 ? 0 : e + 1; }

int next_of(const uint8_t *next, int tile) { return next[tile >> 2] >> (tile & 3) * 2 & 3; }

// Where on a triangle one is nearest to a point seen from above, with the height there. Returns the square of the distance; 0 inside. To what is no number nothing is near:
// far away, at the first corner.
float nearest(const Ways &w, const WaysTile &t, const float *at, float *on) {
    const float *a = point(w, t.corner[0]), *b = point(w, t.corner[1]), *c = point(w, t.corner[2]);
    const float ux = b[0] - a[0], uy = b[1] - a[1], vx = c[0] - a[0], vy = c[1] - a[1], x = at[0] - a[0], y = at[1] - a[1];
    const float size = ux * vy - uy * vx, s = x * vy - y * vx, r = ux * y - uy * x;
    if (size > 1e-3f && s >= 0.0f && r >= 0.0f && s + r <= size) {
        on[0] = at[0], on[1] = at[1], on[2] = a[2] + ((b[2] - a[2]) * s + (c[2] - a[2]) * r) / size;
        return 0.0f;
    }
    float best = 1e30f;
    const float *corner[3] = {a, b, c};
    memcpy(on, a, 3 * sizeof *on);
    for (int e = 0; e < 3; ++e) {
        const float *p = corner[e], *q = corner[after(e)], dx = q[0] - p[0], dy = q[1] - p[1], length = dx * dx + dy * dy;
        const float k = length > 0.0f ? clamp(((at[0] - p[0]) * dx + (at[1] - p[1]) * dy) / length, 0.0f, 1.0f) : 0.0f;
        const float px = p[0] + dx * k, py = p[1] + dy * k, d = (px - at[0]) * (px - at[0]) + (py - at[1]) * (py - at[1]);
        if (d >= best) continue;
        best = d;
        on[0] = px, on[1] = py, on[2] = p[2] + (q[2] - p[2]) * k;
    }
    return best;
}

float apart(const float *a, const float *b) {
    const float x = a[0] - b[0], y = a[1] - b[1], z = a[2] - b[2];
    return sqrtf(x * x + y * y + z * z);
}

// --- the search: from the goal outwards, the nearest first ---

void put(Ways &w, int i, uint16_t tile) { w.heap[i] = tile, w.place[tile] = uint16_t(i); }

void rise(Ways &w, int i, uint16_t tile) {
    for (; i > 0 && w.far[w.heap[(i - 1) / 2]] > w.far[tile]; i = (i - 1) / 2) put(w, i, w.heap[(i - 1) / 2]);
    put(w, i, tile);
}

uint16_t take(Ways &w) {
    const uint16_t first = w.heap[0], last = w.heap[--w.waiting];
    w.place[first] = SETTLED;
    if (w.waiting == 0) return first;
    int i = 0;
    for (int k; (k = 2 * i + 1) < w.waiting; i = k) {
        if (k + 1 < w.waiting && w.far[w.heap[k + 1]] < w.far[w.heap[k]]) ++k;
        if (w.far[w.heap[k]] >= w.far[last]) break;
        put(w, i, w.heap[k]);
    }
    put(w, i, last);
    return first;
}

void middle(const Ways &w, const WaysTile &t, int e, float *out) {
    const float *a = point(w, t.corner[e]), *b = point(w, t.corner[after(e)]);
    for (int k = 0; k < 3; ++k) out[k] = (a[k] + b[k]) * 0.5f;
}

void begin(Ways &w, int goal) {
    w.searches = goal;
    WayGoal &g = w.goals[goal];
    memset(g.next, 0xff, (w.file->tiles + 3) / 4);
    memset(w.place, 0xff, w.file->tiles * sizeof *w.place);
    w.waiting = 1;
    w.far[g.tile] = 0;
    w.edge[g.tile] = 3;
    put(w, 0, g.tile);
}

void go_on(Ways &w) {
    WayGoal &g = w.goals[w.searches];
    const WaysTile *all = tiles(w);
    for (int n = 0; n < WAYS_SETTLED && w.waiting; ++n) {
        const uint16_t i = take(w);
        const WaysTile &t = all[i];
        ++w.looked;
        const int out = w.edge[i];
        g.next[i >> 2] = uint8_t((g.next[i >> 2] & ~(3u << (i & 3) * 2)) | unsigned(out) << (i & 3) * 2);
        float from[3];
        if (out < 3) middle(w, t, out, from);
        else memcpy(from, g.at, sizeof from);
        for (int e = 0; e < 3; ++e) {
            const uint16_t k = t.beside[e];
            if (k == WAYS_NONE || w.place[k] == SETTLED) continue;
            const WaysTile &there = all[k];
            const int back = there.beside[0] == i ? 0 : there.beside[1] == i ? 1 : 2;
            float to[3];
            middle(w, there, back, to);
            const float far = w.far[i] + apart(from, to);
            const bool is_new = w.place[k] == NEW;
            if (!is_new && far >= w.far[k]) continue;
            w.far[k] = far;
            w.edge[k] = uint8_t(back);
            rise(w, is_new ? w.waiting++ : w.place[k], k);
        }
    }
    if (w.waiting == 0) w.searches = -1;
}

bool answered(const WayGoal &g, uint16_t tile) { return g.tile != WAYS_NONE && (g.tile == tile || next_of(g.next, tile) != 3); }

// The goal's table, if it has an answer for `tile`; otherwise it is asked for.
const WayGoal *ask(Ways &w, uint16_t tile, uint16_t to, const float *goal) {
    WayGoal *found = nullptr, *oldest = w.goals;
    for (WayGoal &g : w.goals) {
        if (g.tile == to) found = &g;
        if (g.tile == WAYS_NONE || (oldest->tile != WAYS_NONE && g.asked < oldest->asked)) oldest = &g;
    }
    if (found && answered(*found, tile)) {
        found->asked = w.step;
        return found;
    }
    // Until then, the way to where the goal was before.
    const WayGoal *like = nullptr;
    float least = LIKE;
    for (const WayGoal &g : w.goals)
        if (g.tile != WAYS_NONE && &g != found && answered(g, tile) && apart(g.at, goal) < least) least = apart(g.at, goal), like = &g;
    if (!found) {
        if (oldest->tile != WAYS_NONE && w.step - oldest->asked < 2) return like; // all are in use
        if (w.searches == oldest - w.goals) w.searches = -1;
        if (like == oldest) like = nullptr;
        found = oldest;
        found->tile = to;
        memcpy(found->at, goal, sizeof found->at);
        memset(found->next, 0xff, (w.file->tiles + 3) / 4);
        found->lacks = 0;
    }
    found->asked = w.step;
    if (found->lacks + 1 < w.step) found->since = w.step;
    found->lacks = w.step;
    return like;
}

struct Flat { float x, y; };
float turn(const Flat &a, const Flat &b) { return a.x * b.y - a.y * b.x; } // above 0: b is to the left of a

// The edge that one leaves a triangle by: its right end and its left one, and how far a body keeps from each.
struct Gate {
    Flat end[2];
    float clear[2];
};
void gate(const Ways &w, uint16_t tile, int e, Gate &out) {
    const WaysTile &t = tiles(w)[tile];
    const float *a = point(w, t.corner[e]), *b = point(w, t.corner[after(e)]);
    const float dx = b[0] - a[0], dy = b[1] - a[1], length = dx * dx + dy * dy;
    float from = 0.0f, to = 1.0f;
    if (t.bits & WAYS_SEAM << e && length > 0.0f) { // only where the other one's edge lies along it
        const WaysTile &there = tiles(w)[t.beside[e]];
        const int back = there.beside[0] == tile ? 0 : there.beside[1] == tile ? 1 : 2;
        const float *c = point(w, there.corner[after(back)]), *d = point(w, there.corner[back]);
        from = clamp(((c[0] - a[0]) * dx + (c[1] - a[1]) * dy) / length, 0.0f, 1.0f);
        to = clamp(((d[0] - a[0]) * dx + (d[1] - a[1]) * dy) / length, from, 1.0f);
    }
    const float clear = fminf(WAYS_CLEAR, 0.5f * (to - from) * sqrtf(length));
    out.end[0] = {a[0] + dx * from, a[1] + dy * from};
    out.end[1] = {a[0] + dx * to, a[1] + dy * to};
    out.clear[0] = t.bits & WAYS_RIM << e || from > 0.0f ? clear : 0.0f;
    out.clear[1] = t.bits & WAYS_RIM << after(e) || to < 1.0f ? clear : 0.0f;
}

// The direction from `at` that passes an end of a gate on its inner side, as far away as it should. side: 1 for the right end, -1 for the left.
Flat past(const Flat &at, const Flat &end, float clear, float side) {
    const float x = end.x - at.x, y = end.y - at.y, far = sqrtf(x * x + y * y);
    if (far < 1e-3f) return {0.0f, 0.0f};
    const float s = fminf(clear / far, 1.0f) * side, c = sqrtf(fmaxf(1.0f - s * s, 0.0f));
    return {(x * c - y * s) / far, (y * c + x * s) / far};
}

// Where to walk on the shortest line through the edges on the way: to `goal` when it can be seen, otherwise past the first corner.
// Each edge leaves a range of directions; the last one before they contradict each other leads around that corner.
void look_ahead(Ways &w, const WayGoal &g, uint16_t tile, const float *at, const float *goal, float *aim) {
    const Flat here = {at[0], at[1]};
    Flat right{}, left{}, to = {goal[0] - here.x, goal[1] - here.y};
    bool any = false;
    for (int n = 0;; ++n) {
        const int e = tile == g.tile ? 3 : next_of(g.next, tile);
        if (e == 3) break;
        Gate now;
        gate(w, tile, e, now);
        ++w.looked;
        Flat r = past(here, now.end[0], now.clear[0], 1.0f), l = past(here, now.end[1], now.clear[1], -1.0f);
        Flat middle = {(now.end[0].x + now.end[1].x) * 0.5f - here.x, (now.end[0].y + now.end[1].y) * 0.5f - here.y};
        const Flat edge = {now.end[1].x - now.end[0].x, now.end[1].y - now.end[0].y};
        const float wide = sqrtf(edge.x * edge.x + edge.y * edge.y), before = wide > 0.0f ? turn(edge, {here.x - now.end[0].x, here.y - now.end[0].y}) / wide : 0.0f;
        if (turn(r, l) <= 0.0f) { // too narrow, seen from here: through its middle, and not along it
            if (before < WAYS_CLEAR && wide > 0.0f) middle.x += edge.y / wide * WAYS_CLEAR, middle.y -= edge.x / wide * WAYS_CLEAR;
            r = l = middle;
        }
        if (before <= 0.0f && n == 0) { // through it already
        } else if (!any) {
            right = r, left = l, any = true;
        } else {
            // Who stands in an edge sees it over half a circle, so which side the next one is on has to be asked first.
            const float side = turn({right.x + left.x, right.y + left.y}, {r.x + l.x, r.y + l.y});
            if (side > 0.0f && turn(left, r) > 0.0f) { to = left; break; }
            if (side < 0.0f && turn(right, l) < 0.0f) { to = right; break; }
            const bool r_in = turn(right, r) > 0.0f && turn(r, left) > 0.0f, l_in = turn(right, l) > 0.0f && turn(l, left) > 0.0f;
            if (r_in) right = r;
            if (l_in) left = l;
        }
        if (n + 1 == WAYS_AHEAD) { to = middle; tile = g.tile; }
        else tile = tiles(w)[tile].beside[e];
    }
    if (any && turn(right, to) < 0.0f) to = right;
    else if (any && turn(left, to) > 0.0f) to = left;
    const float far = sqrtf(to.x * to.x + to.y * to.y), by = far > 0.0f ? 100.0f / far : 0.0f;
    aim[0] = here.x + to.x * by, aim[1] = here.y + to.y * by, aim[2] = at[2];
}

} // namespace

const char *ways_check(const WaysHeader *f, uint32_t size) {
    const auto inside = [size](uint32_t offset, uint64_t count, uint32_t each) { return offset % 4 == 0 && offset >= sizeof(WaysHeader) && count <= size && offset + count * each <= size; };
    const auto good = [](float v) { return v >= -LARGEST && v <= LARGEST; };
    if (size < sizeof(WaysHeader) || memcmp(f->magic, "WAYS", 4) != 0) return "no ways file";
    if (f->version != 1) return "a ways file of another version";
    if (f->bytes != size) return "a ways file cut short";
    if (f->points >= WAYS_NONE || f->tiles >= SETTLED || !inside(f->point_offset, f->points, 12) || !inside(f->tile_offset, f->tiles, sizeof(WaysTile))) return "ways: triangles outside the file";
    if (!good(f->origin[0]) || !good(f->origin[1]) || !(f->cell >= 1.0f && f->cell <= LARGEST) || f->across - 1 > 4095 || f->down - 1 > 4095) return "ways: bad squares";
    const uint32_t squares = f->across * f->down;
    if (!inside(f->start_offset, squares + 1, 4)) return "ways: squares outside the file";
    const float *p = table<float>(f, f->point_offset);
    for (uint32_t i = 0; i < 3 * f->points; ++i)
        if (!good(p[i])) return "ways: a bad point";
    const WaysTile *t = table<WaysTile>(f, f->tile_offset);
    for (uint32_t i = 0; i < f->tiles; ++i)
        for (int e = 0; e < 3; ++e) {
            const uint16_t n = t[i].beside[e];
            if (t[i].corner[e] >= f->points) return "ways: a corner that is not there";
            if (n == WAYS_NONE) continue;
            if (n >= f->tiles || n == i || t[n].area != t[i].area) return "ways: a bad neighbour";
            if (t[n].beside[0] != i && t[n].beside[1] != i && t[n].beside[2] != i) return "ways: a neighbour that does not know it";
        }
    const uint32_t *start = table<uint32_t>(f, f->start_offset);
    if (start[0] != 0) return "ways: squares out of order";
    for (uint32_t i = 0; i < squares; ++i)
        if (start[i] > start[i + 1]) return "ways: squares out of order";
    if (!inside(f->index_offset, start[squares], 2)) return "ways: squares outside the file";
    const uint16_t *index = table<uint16_t>(f, f->index_offset);
    for (uint32_t i = 0; i < start[squares]; ++i)
        if (index[i] >= f->tiles) return "ways: a triangle that is not there";
    return nullptr;
}

uint32_t ways_needs(const WaysHeader *f) {
    if (!f) return 0;
    const uint32_t n = (f->tiles + 15) & ~15u; // each part on 16
    return n * (sizeof(float) + 2 * sizeof(uint16_t) + 1) + WAYS_GOALS * ((n / 4 + 15) & ~15u);
}

void ways_open(Ways &w, const WaysHeader *f, void *memory) {
    const uint32_t number = w.number + 1;
    memset(static_cast<void *>(&w), 0, sizeof w);
    w.number = number;
    w.file = f && f->tiles ? f : nullptr;
    w.searches = -1;
    w.step = 2;
    for (WayGoal &g : w.goals) g.tile = WAYS_NONE;
    if (!w.file) return;
    const uint32_t n = (f->tiles + 15) & ~15u;
    uint8_t *at = static_cast<uint8_t *>(memory);
    w.far = reinterpret_cast<float *>(at), at += n * sizeof(float);
    w.heap = reinterpret_cast<uint16_t *>(at), at += n * sizeof(uint16_t);
    w.place = reinterpret_cast<uint16_t *>(at), at += n * sizeof(uint16_t);
    w.edge = at, at += n;
    for (WayGoal &g : w.goals) g.next = at, at += (n / 4 + 15) & ~15u;
}

void ways_step(Ways &w) {
    w.looked = 0;
    if (!w.file) return;
    // Work is done only while somebody waits for it, first for who has waited longest.
    const auto waits = [&](const WayGoal &g) { return g.tile != WAYS_NONE && g.lacks == w.step; };
    if (w.searches < 0 || !waits(w.goals[w.searches])) {
        int next = -1;
        for (int i = 0; i < WAYS_GOALS; ++i)
            if (waits(w.goals[i]) && (next < 0 || w.goals[i].since < w.goals[next].since)) next = i;
        if (next >= 0) begin(w, next);
    }
    if (w.searches >= 0 && waits(w.goals[w.searches])) go_on(w);
    ++w.step;
}

int ways_tile(const Ways &w, const float at[3], float reach, uint16_t area, float on[3]) {
    if (!w.file) return -1;
    const WaysHeader &f = *w.file;
    const uint32_t *start = table<uint32_t>(&f, f.start_offset);
    const uint16_t *index = table<uint16_t>(&f, f.index_offset);
    const int across = int(f.across), down = int(f.down);
    const int cx = int(clamp((at[0] - f.origin[0]) / f.cell, -1.0f, float(across))), cy = int(clamp((at[1] - f.origin[1]) / f.cell, -1.0f, float(down)));
    int found = -1;
    float best = reach;
    // Rings of squares around the point, until nothing nearer can come.
    for (int ring = 0; ring == 0 || float(ring - 1) * f.cell < best; ++ring) {
        for (int y = cy - ring; y <= cy + ring; ++y) {
            if (y < 0 || y >= down) continue;
            for (int x = cx - ring; x <= cx + ring; x += y == cy - ring || y == cy + ring || ring == 0 ? 1 : 2 * ring) {
                if (x < 0 || x >= across) continue;
                const uint32_t square = uint32_t(y * across + x);
                for (uint32_t i = start[square]; i < start[square + 1]; ++i) {
                    const WaysTile &t = tiles(w)[index[i]];
                    if (area != WAYS_NONE && t.area != area) continue;
                    ++w.looked;
                    float p[3];
                    const float flat = nearest(w, t, at, p), high = fabsf(p[2] - at[2]);
                    // Another floor is as far as the way there is long, more or less.
                    const float far = sqrtf(flat) + (high < LEVEL ? high * 0.1f : LEVEL * 0.1f + (high - LEVEL) * 3.0f);
                    if (far >= best) continue;
                    best = far;
                    found = index[i];
                    memcpy(on, p, sizeof p);
                }
            }
        }
        if (ring > across + down) break;
    }
    return found;
}

// Somebody who was on a triangle is on it still or on one beside it, even where the map lies far above or below the ground.
static int follow(Ways &w, const Traveller &who, const float *at, float *on) {
    if (who.of != w.number) return -1;
    const WaysTile &t = tiles(w)[who.tile];
    for (int e = -1; e < 3; ++e) {
        const int i = e < 0 ? who.tile : t.beside[e];
        if (i == WAYS_NONE) continue;
        ++w.looked;
        if (nearest(w, tiles(w)[i], at, on) == 0.0f && fabsf(on[2] - at[2]) < 2.0f * LEVEL) return i;
    }
    return -1;
}

Way ways_to(Ways &w, Traveller &who, const float at[3], const float goal[3], float aim[3]) {
    if (!w.file) return Way::NONE;
    float on[3], there[3];
    int tile = follow(w, who, at, on);
    if (tile < 0) tile = ways_tile(w, at, REACH, WAYS_NONE, on);
    if (tile < 0) return Way::NONE;
    const uint16_t area = tiles(w)[tile].area;
    if (who.of != w.number || memcmp(who.goal, goal, sizeof who.goal) != 0 || tiles(w)[who.to].area != area) {
        const int to = ways_tile(w, goal, REACH, area, there);
        if (to < 0) return Way::NONE;
        who.of = w.number;
        who.to = uint16_t(to);
        memcpy(who.goal, goal, sizeof who.goal);
        who.ended = false;
        // On the rim there may be no room for a body: a step towards the middle of the triangle.
        const WaysTile &t = tiles(w)[to];
        float x = there[0] - goal[0], y = there[1] - goal[1];
        memcpy(who.end, there, sizeof there);
        if (x * x + y * y > 1.0f) {
            const float *a = point(w, t.corner[0]), *b = point(w, t.corner[1]), *c = point(w, t.corner[2]);
            x = (a[0] + b[0] + c[0]) / 3.0f - there[0], y = (a[1] + b[1] + c[1]) / 3.0f - there[1];
            const float far = sqrtf(x * x + y * y), by = far > 0.0f ? fminf(WAYS_CLEAR / far, 1.0f) : 0.0f;
            who.end[0] += x * by, who.end[1] += y * by;
        }
    }
    who.tile = uint16_t(tile);
    const float x = on[0] - at[0], y = on[1] - at[1], ex = who.end[0] - at[0], ey = who.end[1] - at[1];
    if (who.to == tile && ex * ex + ey * ey < 100.0f) who.ended = true;
    const float gx = goal[0] - at[0], gy = goal[1] - at[1], tx = goal[0] - who.end[0], ty = goal[1] - who.end[1];
    if (sqrtf(gx * gx + gy * gy) > sqrtf(tx * tx + ty * ty) + 60.0f) who.ended = false; // pushed away again
    if (who.ended) {
        memcpy(aim, goal, sizeof on);
        return Way::FOUND;
    }
    if (who.to != tile && x * x + y * y > WAYS_CLEAR * WAYS_CLEAR) { // back to the map first
        memcpy(aim, on, sizeof on);
        return Way::FOUND;
    }
    if (who.to == tile) {
        memcpy(aim, who.end, sizeof on);
        return Way::FOUND;
    }
    const WayGoal *g = ask(w, who.tile, who.to, goal);
    if (!g || (g->tile != who.to && g->tile == tile)) return Way::LATER; // or already where the goal was
    look_ahead(w, *g, who.tile, at, g->tile == who.to ? who.end : g->at, aim);
    return Way::FOUND;
}
