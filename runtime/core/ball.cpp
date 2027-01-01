#include "ball.h"
#include "solid.h"

#include <math.h>

namespace {

constexpr float TOUCHES = 0.05f; // nearer than this it is there
constexpr int STEPS = 32;        // along something the ball only creeps; then it stops early

float clamp(float v, float low, float high) { return v < low ? low : v > high ? high : v; }

// How far a point is from a triangle.
float apart(const float (*c)[3], const float *p) {
    float ab[3], ac[3], ap[3];
    for (int i = 0; i < 3; ++i) ab[i] = c[1][i] - c[0][i], ac[i] = c[2][i] - c[0][i], ap[i] = p[i] - c[0][i];
    const float d1 = dot(ab, ap), d2 = dot(ac, ap), bb = dot(ab, ab), bc = dot(ab, ac), cc = dot(ac, ac);
    const float whole = bb * cc - bc * bc, v = cc * d1 - bc * d2, w = bb * d2 - bc * d1;
    if (whole > 1e-6f * bb * cc && v >= 0.0f && w >= 0.0f && v + w <= whole) { // over its inside
        float far2 = 0.0f;
        for (int i = 0; i < 3; ++i) {
            const float d = ap[i] - (ab[i] * v + ac[i] * w) / whole;
            far2 += d * d;
        }
        return sqrtf(far2);
    }
    float least = 1e30f;
    for (int k = 0; k < 3; ++k) { // else the nearest is on an edge
        const float *a = c[k], *b = c[k < 2 ? k + 1 : 0];
        float e[3], to[3];
        for (int i = 0; i < 3; ++i) e[i] = b[i] - a[i], to[i] = p[i] - a[i];
        const float length = dot(e, e), t = length > 0.0f ? clamp(dot(e, to) / length, 0.0f, 1.0f) : 0.0f;
        for (int i = 0; i < 3; ++i) to[i] -= e[i] * t;
        least = fminf(least, dot(to, to));
    }
    return sqrtf(least);
}

// From a place where the nearest thing is `far` away, the ball may go far - radius in any direction. So it never goes too far.
template <class Far> float roll(const float *from, const float *dir, float reach, float radius, Far far) {
    float t = 0.0f;
    for (int i = 0; i < STEPS; ++i) {
        const float p[3] = {from[0] + dir[0] * t, from[1] + dir[1] * t, from[2] + dir[2] * t};
        const float free = far(p) - radius;
        if (!(free > TOUCHES)) return t;
        t += free;
        if (t >= reach) return reach;
    }
    return t;
}

} // namespace

float ball_room(const RoomHeader *room, const float from[3], const float dir[3], float reach, float radius) {
    const RoomGrid *g = room_table<RoomGrid>(room, room->grid_offset);
    const uint32_t *starts = room_table<uint32_t>(room, g->start_offset);
    const uint16_t *indices = room_table<uint16_t>(room, g->index_offset);
    const Solids solids(room);
    float low[3], high[3];
    for (int i = 0; i < 3; ++i) {
        const float to = from[i] + dir[i] * reach;
        low[i] = fminf(from[i], to) - radius;
        high[i] = fmaxf(from[i], to) + radius;
    }
    const SolidBox box(solids, low, high, 3);
    uint32_t cell[2][2]; // the squares of the grid below: from, to
    for (int i = 0; i < 2; ++i) {
        const float last = float(int((i ? g->down : g->across) - 1));
        cell[0][i] = uint32_t(int(clamp((low[i] - g->origin[i]) / g->cell, 0.0f, last)));
        cell[1][i] = uint32_t(int(clamp((high[i] - g->origin[i]) / g->cell, 0.0f, last)));
    }
    for (uint32_t y = cell[0][1]; y <= cell[1][1]; ++y)
        for (uint32_t x = cell[0][0]; x <= cell[1][0]; ++x) {
            const uint32_t at = y * g->across + x;
            for (uint32_t i = starts[at]; i < starts[at + 1]; ++i) {
                if (box.misses(solids.all[indices[i]])) continue;
                const Solid s = solids.open(indices[i]);
                const float(*c)[3] = s.corner;
                const float d[3] = {from[0] - c[0][0], from[1] - c[0][1], from[2] - c[0][2]};
                // Both ends on one side of its plane, and farther from it than the ball reaches. The normal is right to 0.00002.
                const float over = dot(s.normal, d);
                const float end = over + dot(s.normal, dir) * reach, away = radius + 2 * TOUCHES + 4e-5f * (fabsf(d[0]) + fabsf(d[1]) + fabsf(d[2]) + reach);
                if ((over > away && end > away) || (over < -away && end < -away)) continue;
                reach = roll(from, dir, reach, radius, [c](const float *p) { return apart(c, p); });
                if (reach <= 0.0f) return 0.0f;
            }
        }
    return reach;
}

float ball_box(const Frame &f, const float low[3], const float high[3], const float from[3], const float dir[3], float reach, float radius) {
    return roll(from, dir, reach, radius, [&](const float *p) {
        const float to[3] = {p[0] - f.at[0], p[1] - f.at[1], p[2] - f.at[2]};
        float far2 = 0.0f;
        for (int k = 0; k < 3; ++k) {
            const float at = dot(to, f.axis[k]), out = at - clamp(at, low[k], high[k]);
            far2 += out * out;
        }
        return sqrtf(far2);
    });
}
