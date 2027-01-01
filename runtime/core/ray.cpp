#include "ray.h"
#include "solid.h"

#include <math.h>

#ifndef _EE
thread_local uint32_t ray_room_tri_tests = 0;
#endif

static int whole_z(float v) { return !(v > -16.0f) ? -16 : v > 65600.0f ? 65600 : int(v); }

static bool triangle(const Solids &solids, uint32_t idx, const float *from, const float *dir, float &best) {
    const RoomSolid &rs = solids.all[idx];
    float corner[3][3];
    for (int k = 0; k < 3; k++)
        for (int j = 0; j < 3; j++) corner[k][j] = solids.origin[j] + float(int(rs.corner[k][j])) * solids.step;
    float u[3], v[3], w[3];
    for (int i = 0; i < 3; i++) u[i] = corner[1][i] - corner[0][i], v[i] = corner[2][i] - corner[0][i], w[i] = from[i] - corner[0][i];
    const float p[3] = {dir[1] * v[2] - dir[2] * v[1], dir[2] * v[0] - dir[0] * v[2], dir[0] * v[1] - dir[1] * v[0]};
    const float det = u[0] * p[0] + u[1] * p[1] + u[2] * p[2];
    if (fabsf(det) < 1e-6f) return false;
    const float k = 1.0f / det, a = (w[0] * p[0] + w[1] * p[1] + w[2] * p[2]) * k;
    constexpr float EDGE = 1e-4f; // no cracks between neighbours
    if (a < -EDGE || a > 1.0f + EDGE) return false;
    const float q[3] = {w[1] * u[2] - w[2] * u[1], w[2] * u[0] - w[0] * u[2], w[0] * u[1] - w[1] * u[0]};
    const float b = (dir[0] * q[0] + dir[1] * q[1] + dir[2] * q[2]) * k;
    if (b < -EDGE || a + b > 1.0f + EDGE) return false;
    const float t = (v[0] * q[0] + v[1] * q[1] + v[2] * q[2]) * k;
    if (t < 0.0f || t >= best) return false;
    best = t;
    return true;
}

bool ray_room(const RoomHeader *room, const float from[3], const float dir[3], float reach, RayHit &hit) {
    const RoomGrid *g = room_table<RoomGrid>(room, room->grid_offset);
    const uint32_t *starts = room_table<uint32_t>(room, g->start_offset);
    const uint16_t *indices = room_table<uint16_t>(room, g->index_offset);
    const Solids solids(room);
    const int count[2] = {int(g->across), int(g->down)};

    // The part of the ray above the grid.
    float enter = 0.0f, leave = reach;
    for (int i = 0; i < 2; i++) {
        const float low = g->origin[i] - 1.0f, high = g->origin[i] + g->cell * float(count[i]) + 1.0f;
        if (fabsf(dir[i]) < 1e-6f) {
            if (from[i] < low || from[i] > high) return false;
            continue;
        }
        const float a = (low - from[i]) / dir[i], b = (high - from[i]) / dir[i];
        enter = fmaxf(enter, fminf(a, b));
        leave = fminf(leave, fmaxf(a, b));
    }
    if (!(enter <= leave)) return false;

    // From cell to cell along it.
    int cell[2], step[2];
    float next[2], width[2];
    for (int i = 0; i < 2; i++) {
        const float c = (from[i] + dir[i] * enter - g->origin[i]) / g->cell;
        cell[i] = !(c > 0.0f) ? 0 : c >= float(count[i]) ? count[i] - 1 : int(c); // also for what is no number
        step[i] = dir[i] < 0.0f ? -1 : 1;
        const bool still = fabsf(dir[i]) < 1e-6f;
        next[i] = still ? 1e30f : (g->origin[i] + g->cell * float(cell[i] + (step[i] > 0)) - from[i]) / dir[i];
        width[i] = still ? 0.0f : g->cell / fabsf(dir[i]);
    }
    float best = reach, t_cur = enter;
    int found = -1;
    // Pad Z interval for EDGE = 1e-4f over full uint16_t range (<= 13.11 steps) plus rounding/drift.
    constexpr int Z_PAD = 16;
    for (;;) {
        const uint32_t at = uint32_t(cell[1]) * g->across + uint32_t(cell[0]);
        const float t_end = fminf(fminf(next[0], next[1]), fminf(leave, best));
        const float rz0 = from[2] + dir[2] * t_cur, rz1 = from[2] + dir[2] * t_end;
        const bool z_cull = rz0 == rz0 && rz1 == rz1;
        const float drift = fabsf(dir[2]) * 1e-4f * fmaxf(t_end, 1.0f) + solids.step;
        const int r_lo = z_cull ? whole_z((fminf(rz0, rz1) - drift - solids.origin[2]) * solids.steps) - Z_PAD : -16;
        const int r_hi = z_cull ? whole_z((fmaxf(rz0, rz1) + drift - solids.origin[2]) * solids.steps) + Z_PAD : 65600;
        for (uint32_t i = starts[at]; i < starts[at + 1]; i++) {
            const uint32_t idx = indices[i];
            if (z_cull) {
                const RoomSolid &rs = solids.all[idx];
                const int a = rs.corner[0][2], b = rs.corner[1][2], c = rs.corner[2][2];
                if ((a < r_lo && b < r_lo && c < r_lo) || (a > r_hi && b > r_hi && c > r_hi)) continue;
            }
#ifndef _EE
            ++ray_room_tri_tests;
#endif
            if (triangle(solids, idx, from, dir, best)) found = int(idx);
        }
        const int i = next[0] < next[1] ? 0 : 1;
        if (next[i] > leave || best <= next[i]) break;
        t_cur = next[i];
        cell[i] += step[i];
        next[i] += width[i];
        if (cell[i] < 0 || cell[i] >= count[i]) break;
    }
    if (found < 0) return false;
    hit.distance = best;
    const RoomSolid &rs = solids.all[uint32_t(found)];
    const float n[3] = {float(int(rs.normal[0])), float(int(rs.normal[1])), float(int(rs.normal[2]))};
    const float side = (n[0] * dir[0] + n[1] * dir[1] + n[2] * dir[2] > 0.0f ? -1.0f : 1.0f) * (1.0f / 32767.0f);
    for (int i = 0; i < 3; i++) hit.normal[i] = n[i] * side;
    return true;
}

bool ray_clear(const RoomHeader *room, const float a[3], const float b[3]) {
    float d[3] = {b[0] - a[0], b[1] - a[1], b[2] - a[2]};
    const float far = sqrtf(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]);
    if (far < 1e-3f) return true;
    for (float &v : d) v /= far;
    RayHit hit;
    return !ray_room(room, a, d, far, hit);
}
