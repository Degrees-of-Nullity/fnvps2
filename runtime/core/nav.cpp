#include "nav.h"

#include <math.h>
#include <string.h>

static const int DX[4] = {1, 0, -1, 0}, DY[4] = {0, 1, 0, -1};

int nav_cell(const Nav &n, const float at[3]) {
    const float x = (at[0] - n.origin[0]) / n.cell, y = (at[1] - n.origin[1]) / n.cell;
    return x >= 0.0f && y >= 0.0f && x < float(n.across) && y < float(n.down) ? int(y) * n.across + int(x) : -1; // also for what is no number
}

void nav_centre(const Nav &n, int cell, float out[3]) {
    out[0] = n.origin[0] + (float(cell % n.across) + 0.5f) * n.cell;
    out[1] = n.origin[1] + (float(cell / n.across) + 0.5f) * n.cell;
    out[2] = n.height[cell];
}

static int beside(const Nav &n, int cell, int way) {
    const int x = cell % n.across + DX[way], y = cell / n.across + DY[way];
    return x < 0 || y < 0 || x >= n.across || y >= n.down ? -1 : y * n.across + x;
}

static bool walk(Player &p, const RoomHeader *room, const float to[3]) {
    for (int i = 0; i < 12; i++) {
        const float x = to[0] - p.feet[0], y = to[1] - p.feet[1], far = sqrtf(x * x + y * y);
        if (far < 2.0f) return p.grounded;
        p.yaw = atan2f(y, x);
        const float dt = fminf(far / PLAYER_SPEED, 0.09f), before[2] = {p.feet[0], p.feet[1]};
        player_move(p, room, {1.0f, 0.0f, 0.0f, 0.0f}, dt);
        const float mx = p.feet[0] - before[0], my = p.feet[1] - before[1];
        if (!p.grounded || mx * mx + my * my < 0.25f * PLAYER_SPEED * dt * PLAYER_SPEED * dt) return false;
    }
    return false;
}

void nav_build(Nav &n, const RoomHeader *room, const float *from) {
    if (!from) from = room->spawn;
    const RoomGrid *g = room_table<RoomGrid>(room, room->grid_offset);
    const float w = g->cell * float(g->across), h = g->cell * float(g->down);
    n.cell = 36.0f;
    while ((ceilf(w / n.cell) + 1.0f) * (ceilf(h / n.cell) + 1.0f) > float(NAV_CELLS)) n.cell *= 1.1f;
    n.across = int(ceilf(w / n.cell)) + 1;
    n.down = int(ceilf(h / n.cell)) + 1;
    n.reached = 0;
    memset(n.known, 0, sizeof n.known);
    memset(n.links, 0, sizeof n.links);
    memset(n.distance, 0xff, sizeof n.distance);
    // The squares are laid so that the start is the centre of one.
    for (int i = 0; i < 2; i++) n.origin[i] = from[i] - (floorf((from[i] - g->origin[i]) / n.cell) + 0.5f) * n.cell;
    Player start{};
    for (int i = 0; i < 3; i++) start.feet[i] = from[i];
    start.grounded = true;
    player_move(start, room, {}, 0.001f); // settles on the floor
    const int first = nav_cell(n, start.feet);
    if (first < 0) return;
    n.known[first] = 1;
    n.height[first] = start.feet[2];
    n.queue[n.reached++] = uint16_t(first);
    for (int i = 0; i < n.reached; i++) {
        const int cell = n.queue[i];
        for (int way = 0; way < 4; way++) {
            const int to = beside(n, cell, way);
            if (to < 0 || (n.links[cell] & 1 << way)) continue;
            Player p{};
            nav_centre(n, cell, p.feet);
            p.grounded = true;
            float goal[3];
            nav_centre(n, to, goal);
            if (!walk(p, room, goal)) continue;
            if (n.known[to] && fabsf(n.height[to] - p.feet[2]) > PLAYER_STEP) continue; // another floor
            n.links[cell] |= uint8_t(1 << way);
            n.links[to] |= uint8_t(1 << ((way + 2) & 3));
            if (n.known[to]) continue;
            n.known[to] = 1;
            n.height[to] = p.feet[2];
            n.queue[n.reached++] = uint16_t(to);
        }
    }
}

// The square at a point or, when one cannot stand at its centre, the nearest one around it.
static int near_cell(const Nav &n, const float at[3]) {
    const int cell = nav_cell(n, at);
    if (cell < 0 || n.known[cell]) return cell;
    int best = -1;
    float least = 1e30f;
    for (int y = -1; y <= 1; y++)
        for (int x = -1; x <= 1; x++) {
            const int cx = cell % n.across + x, cy = cell / n.across + y;
            if (cx < 0 || cy < 0 || cx >= n.across || cy >= n.down) continue;
            const int c = cy * n.across + cx;
            if (!n.known[c]) continue;
            float m[3];
            nav_centre(n, c, m);
            const float d = (m[0] - at[0]) * (m[0] - at[0]) + (m[1] - at[1]) * (m[1] - at[1]);
            if (d < least) least = d, best = c;
        }
    return best;
}

bool nav_goal(Nav &n, const float goal[3], uint16_t *distance) {
    const int first = near_cell(n, goal);
    if (first < 0) return false;
    memset(distance, 0xff, sizeof(uint16_t) * size_t(n.across) * size_t(n.down));
    int head = 0, tail = 0;
    distance[first] = 0;
    n.queue[tail++] = uint16_t(first);
    while (head < tail) {
        const int cell = n.queue[head++];
        for (int way = 0; way < 4; way++) {
            if (!(n.links[cell] & 1 << way)) continue;
            const int to = beside(n, cell, way);
            if (distance[to] != NAV_FAR) continue;
            distance[to] = uint16_t(distance[cell] + 1);
            n.queue[tail++] = uint16_t(to);
        }
    }
    return true;
}

bool nav_way(const Nav &n, const uint16_t *distance, const float at[3], float dir[2]) {
    const int cell = near_cell(n, at);
    if (cell < 0 || distance[cell] == NAV_FAR) return false;
    int best = cell;
    if (cell == nav_cell(n, at)) {
        for (int way = 0; way < 4; way++) {
            if (!(n.links[cell] & 1 << way)) continue;
            const int a = beside(n, cell, way), turn = (way + 1) & 3;
            if (distance[a] < distance[best]) best = a;
            // Across a corner when both ways around it are open.
            const int b = beside(n, cell, turn);
            if (b < 0 || !(n.links[cell] & 1 << turn) || !(n.links[a] & 1 << turn) || !(n.links[b] & 1 << way)) continue;
            const int c = beside(n, a, turn);
            if (distance[c] < distance[best]) best = c;
        }
    }
    float to[3];
    nav_centre(n, best, to);
    const float x = to[0] - at[0], y = to[1] - at[1], far = sqrtf(x * x + y * y);
    if (far < 1.0f) return false;
    dir[0] = x / far;
    dir[1] = y / far;
    return true;
}
