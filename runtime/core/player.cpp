#include "player.h"
#include "solid.h"

#include <math.h>

constexpr float PI = 3.14159265f, PITCH_LIMIT = 1.3f, LAG_TIME = 0.1f, SINK_TIME = 0.2f, LONGEST_FRAME = 0.1f, LOST = 1000.0f;
constexpr float SLACK = 0.05f;    // a step of exactly PLAYER_STEP is still a step
constexpr float MARGIN = 0.01f;   // pushed this much further than needed, against rounding
constexpr int PASSES = 4;

static float least(float a, float b) { return a < b ? a : b; }
static float most(float a, float b) { return a > b ? a : b; }
static float clamp(float v, float low, float high) { return v < low ? low : v > high ? high : v; }

// Also safe for values that are no numbers.
static uint32_t cell_at(float v, uint32_t count) {
    if (!(v > 0.0f)) return 0;
    return v >= float(int(count - 1)) ? count - 1 : uint32_t(int(v));
}

// Calls f for the triangles near (x, y). One that lies in several cells comes several times.
template <class F> static void each_near(const RoomHeader *room, float x, float y, float reach, F f) {
    const RoomGrid *g = room_table<RoomGrid>(room, room->grid_offset);
    const uint32_t *starts = room_table<uint32_t>(room, g->start_offset);
    const uint16_t *indices = room_table<uint16_t>(room, g->index_offset);
    const Solids solids(room);
    const float low[2] = {x - reach, y - reach}, high[2] = {x + reach, y + reach};
    const SolidBox box(solids, low, high, 2);
    const uint32_t x0 = cell_at((x - reach - g->origin[0]) / g->cell, g->across), x1 = cell_at((x + reach - g->origin[0]) / g->cell, g->across);
    const uint32_t y0 = cell_at((y - reach - g->origin[1]) / g->cell, g->down), y1 = cell_at((y + reach - g->origin[1]) / g->cell, g->down);
    for (uint32_t cy = y0; cy <= y1; cy++)
        for (uint32_t cx = x0; cx <= x1; cx++) {
            const uint32_t cell = cy * g->across + cx;
            for (uint32_t i = starts[cell]; i < starts[cell + 1]; i++)
                if (!box.misses(solids.all[indices[i]])) f(solids.open(indices[i]));
        }
}

// Keeps the part of a polygon where sign * z >= limit.
static int cut_height(const float (*in)[3], int n, float sign, float limit, float (*out)[3]) {
    int m = 0;
    for (int i = 0; i < n; i++) {
        const float *a = in[i], *b = in[i + 1 < n ? i + 1 : 0];
        const float da = sign * a[2] - limit, db = sign * b[2] - limit;
        if (da >= 0.0f) {
            for (int k = 0; k < 3; k++) out[m][k] = a[k];
            m++;
        }
        if ((da > 0.0f && db < 0.0f) || (da < 0.0f && db > 0.0f)) {
            const float t = da / (da - db);
            for (int k = 0; k < 3; k++) out[m][k] = a[k] + (b[k] - a[k]) * t;
            m++;
        }
    }
    return m;
}

struct Push {
    float depth, x, y;
};

// How the body at `feet` has to move to leave a triangle; depth 0 when they do not touch.
// `from` is where it came from: that side of a wall is the right one.
static Push push_from(const Solid &s, const float feet[3], float height, const float from[2]) {
    const Push none = {0.0f, 0.0f, 0.0f};
    const float low = feet[2] + PLAYER_STEP + SLACK, high = feet[2] + height;
    const float(*c)[3] = s.corner;
    if (most(c[0][2], most(c[1][2], c[2][2])) <= low || least(c[0][2], least(c[1][2], c[2][2])) >= high) return none;
    float half[4][3], poly[5][3];
    int n = cut_height(c, 3, 1.0f, low, half);
    n = cut_height(half, n, -1.0f, -high, poly);

    float best = 1e30f, qx = 0.0f, qy = 0.0f;   // from the axis to the nearest point
    bool left = true, right = true;
    for (int i = 0; i < n; i++) {
        const float *a = poly[i], *b = poly[i + 1 < n ? i + 1 : 0];
        const float ax = a[0] - feet[0], ay = a[1] - feet[1], ex = b[0] - a[0], ey = b[1] - a[1];
        const float turn = ex * ay - ey * ax, length = ex * ex + ey * ey;
        left = left && turn < 0.0f;
        right = right && turn > 0.0f;
        const float t = length > 0.0f ? clamp(-(ax * ex + ay * ey) / length, 0.0f, 1.0f) : 0.0f;
        const float x = ax + ex * t, y = ay + ey * t, d = x * x + y * y;
        if (d < best) best = d, qx = x, qy = y;
    }
    if (n == 0) return none;
    const bool within = n >= 3 && (left || right);
    const float distance = sqrtf(best);
    if (!within && distance >= PLAYER_RADIUS) return none;
    if (!within && distance > 1e-3f) return {PLAYER_RADIUS - distance, -qx / distance, -qy / distance};

    const float flat = sqrtf(s.normal[0] * s.normal[0] + s.normal[1] * s.normal[1]);
    if (flat > 0.1f) {
        float x = s.normal[0] / flat, y = s.normal[1] / flat;
        float way = x * (from[0] - feet[0]) + y * (from[1] - feet[1]);
        if (fabsf(way) < 1e-3f) {
            // It came from above or below: go downhill from a slope, uphill from a ceiling.
            const float z = c[0][2] + (s.normal[0] * (c[0][0] - feet[0]) + s.normal[1] * (c[0][1] - feet[1])) / (fabsf(s.normal[2]) > 1e-3f ? s.normal[2] : 1.0f);
            way = (z < (low + high) * 0.5f ? 1.0f : -1.0f) * (s.normal[2] < 0.0f ? -1.0f : 1.0f);
        }
        if (way < 0.0f) x = -x, y = -y;
        float reach = 0.0f;
        for (int i = 0; i < n; i++) reach = most(reach, (poly[i][0] - feet[0]) * x + (poly[i][1] - feet[1]) * y);
        return {PLAYER_RADIUS + reach, x, y};
    }
    if (distance > 1e-3f) return {PLAYER_RADIUS + distance, qx / distance, qy / distance};
    return {PLAYER_RADIUS, 1.0f, 0.0f};
}

// Moves the body out of what it touches, the deepest first. False when it still touches something.
static bool push_out(float feet[3], float height, const RoomHeader *room, const float from[2], int passes) {
    for (int pass = 0;; pass++) {
        Push deepest = {0.0f, 0.0f, 0.0f};
        each_near(room, feet[0], feet[1], PLAYER_RADIUS, [&](const Solid &s) {
            const Push p = push_from(s, feet, height, from);
            if (p.depth > deepest.depth) deepest = p;
        });
        if (deepest.depth <= 0.0f) return true;
        if (pass == passes) return false;
        const float by = least(deepest.depth, PLAYER_RADIUS) + MARGIN;
        feet[0] += deepest.x * by;
        feet[1] += deepest.y * by;
    }
}

// The highest floor under the feet that a step can reach.
static bool find_floor(const float feet[3], const RoomHeader *room, float &height) {
    constexpr float R = PLAYER_RADIUS * 0.5f;
    static const float points[5][2] = {{0.0f, 0.0f}, {R, 0.0f}, {-R, 0.0f}, {0.0f, R}, {0.0f, -R}};
    const float limit = feet[2] + PLAYER_STEP + SLACK;
    bool found = false;
    each_near(room, feet[0], feet[1], R, [&](const Solid &s) {
        if (!(fabsf(s.normal[2]) > 0.5f)) return;
        const float(*c)[3] = s.corner;
        const float bottom = least(c[0][2], least(c[1][2], c[2][2])), top = most(c[0][2], most(c[1][2], c[2][2]));
        if (bottom > limit || (found && top <= height)) return;
        // The plane from the corners: the normal in the file is right to 0.00002, which is 0.1 at the far side of a wide floor.
        const float ax = c[1][0] - c[0][0], ay = c[1][1] - c[0][1], az = c[1][2] - c[0][2], bx = c[2][0] - c[0][0], by = c[2][1] - c[0][1], bz = c[2][2] - c[0][2];
        const float nx = ay * bz - az * by, ny = az * bx - ax * bz, nz = ax * by - ay * bx;
        if (!(fabsf(nz) > 0.0f)) return;
        for (const float *point : points) {
            const float x = feet[0] + point[0], y = feet[1] + point[1];
            bool left = true, right = true;
            for (int i = 0; i < 3; i++) {
                const float *a = c[i], *b = c[i < 2 ? i + 1 : 0];
                const float turn = (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]);
                left = left && turn >= -SLACK;   // no gaps between neighbours
                right = right && turn <= SLACK;
            }
            if (!left && !right) continue;
            const float z = clamp(c[0][2] - (nx * (x - c[0][0]) + ny * (y - c[0][1])) / nz, bottom, top);
            if (z <= limit && (!found || z > height)) height = z, found = true;
        }
    });
    return found;
}

static void settle(Player &p, float floor) {
    p.eye_lag = clamp(p.eye_lag + p.feet[2] - floor, -PLAYER_STEP, PLAYER_STEP);
    p.feet[2] = floor;
    p.fall = 0.0f;
    p.grounded = true;
}

static void move_down(Player &p, bool found, float floor, float dt) {
    if (p.grounded && found && p.feet[2] - floor <= PLAYER_STEP + SLACK) return settle(p, floor);
    p.grounded = false;
    const float z = p.feet[2] - (p.fall + 0.5f * PLAYER_GRAVITY * dt) * dt; // exact, so a jump is as high at any rate
    p.fall += PLAYER_GRAVITY * dt;
    // The floor was looked for from the old height, so a fast fall cannot pass it. On the way up a step does not end a jump.
    if (found && z <= floor && p.fall >= 0.0f) {
        settle(p, floor);
    } else {
        p.feet[2] = z;
    }
}

void player_place(Player &p, const RoomHeader *room) {
    for (int i = 0; i < 3; i++) p.feet[i] = room->spawn[i];
    p.yaw = room->yaw;
    p.pitch = p.fall = p.eye_lag = p.drop = 0.0f;
    float floor = 0.0f;
    p.grounded = find_floor(p.feet, room, floor) && p.feet[2] - floor <= PLAYER_STEP + SLACK;
    if (p.grounded) p.feet[2] = floor;
}

void player_look(Player &p, const Wish &wish, float dt) {
    p.yaw -= wish.turn_right * PLAYER_TURN * dt;
    if (p.yaw > PI) p.yaw -= 2.0f * PI;
    if (p.yaw < -PI) p.yaw += 2.0f * PI;
    p.pitch = clamp(p.pitch + wish.up * PLAYER_TURN * dt, -PITCH_LIMIT, PITCH_LIMIT);
}

void player_move(Player &p, const RoomHeader *room, const Wish &wish, float dt) {
    if (!(dt > 0.0f)) return;
    dt = least(dt, LONGEST_FRAME);
    player_look(p, wish, dt);
    if (p.grounded) p.drop = 0.0f; // whoever put them on the ground
    const float from = p.feet[2];
    p.eye_lag *= expf(-dt / LAG_TIME);
    p.sinks = clamp(p.sinks + (p.low ? dt : -dt) / SINK_TIME, 0.0f, 1.0f);
    const float high = player_height(p);

    const float c = cosf(p.yaw), s = sinf(p.yaw), size = sqrtf(wish.ahead * wish.ahead + wish.right * wish.right);
    const float speed = PLAYER_SPEED / most(size, 1.0f);
    const float vx = (c * wish.ahead + s * wish.right) * speed, vy = (s * wish.ahead - c * wish.right) * speed;
    // Short enough for the body to touch a wall before its axis is past it, also a steep one below it in a fall.
    const float sideways = least(size, 1.0f) * PLAYER_SPEED * dt, down = (p.fall + PLAYER_GRAVITY * dt) * dt;
    const int steps = 1 + int(most(sideways / (PLAYER_RADIUS * 0.5f), down / PLAYER_RADIUS));
    const float h = dt / float(steps);
    // Two things stay true once they are (docs/invariants.md, 3): nothing touches the body, and there is a floor below it.
    bool clear = push_out(p.feet, high, room, p.feet, 0);
    for (int i = 0; i < steps; i++) {
        const Player before = p;
        float floor = 0.0f, other;
        p.feet[0] += vx * h;
        p.feet[1] += vy * h;
        bool now = push_out(p.feet, high, room, before.feet, PASSES), floored = find_floor(p.feet, room, floor);
        // Wedged in a corner, or nothing at all to fall on: not that way.
        if ((clear && !now) || (!floored && find_floor(before.feet, room, other))) {
            p.feet[0] = before.feet[0];
            p.feet[1] = before.feet[1];
            floored = find_floor(p.feet, room, floor);
        }
        const float at[2] = {p.feet[0], p.feet[1]}, z = p.feet[2];
        move_down(p, floored, floor, h);
        if (p.feet[2] == z && clear) continue;
        now = push_out(p.feet, high, room, at, PASSES);
        // Around `at` everything is clear for PLAYER_RADIUS; farther away, a wall may lie between.
        const float mx = p.feet[0] - at[0], my = p.feet[1] - at[1], moved = mx * mx + my * my;
        if (moved >= PLAYER_RADIUS * PLAYER_RADIUS) now = false;
        // No room for the body up or down there: it rests as high as it was, even above a gap, and goes on sideways. From under a ceiling it falls again.
        const bool rises = before.fall < 0.0f;
        if ((!now && (clear || rises)) || (floored && moved > 0.0f && !find_floor(p.feet, room, other))) {
            // Not up a step that is too low to stand on; but who fell, or stands lower than such a place already after a jump, would never get away.
            const bool on = clear && (p.feet[2] < z || (find_floor(before.feet, room, other) && other > z + SLACK));
            p = before;
            if (on) p.feet[0] = at[0], p.feet[1] = at[1]; // there the body was clear at this height
            p.fall = 0.0f;
            p.grounded = !rises;
            continue;
        }
        clear = now;
    }
    if (float floor; !p.grounded && p.feet[2] < room->spawn[2] - LOST && !find_floor(p.feet, room, floor)) return player_place(p, room);
    p.drop = p.spared ? 0.0f : most(p.drop + from - p.feet[2], 0.0f);
    if (!p.grounded) return;
    if (p.drop > PLAYER_STEP) p.landed = most(p.landed, p.drop); // less is a step
    p.drop = 0.0f, p.spared = false;
}

bool player_floor(const Player &p, const RoomHeader *room) {
    float floor;
    return find_floor(p.feet, room, floor);
}

void player_jump(Player &p) {
    if (!p.grounded) return;
    p.grounded = false;
    p.fall = -sqrtf(2.0f * PLAYER_GRAVITY * PLAYER_JUMP);
}

void player_push(Player &p, const RoomHeader *room, float x, float y) {
    const float far = sqrtf(x * x + y * y), yaw = p.yaw;
    if (!(far > 1e-3f)) return;
    p.yaw = atan2f(y, x);
    player_move(p, room, {1.0f, 0.0f, 0.0f, 0.0f}, far / PLAYER_SPEED);
    p.yaw = yaw;
}

bool player_crouch(Player &p, const RoomHeader *room, bool low) {
    if (!low && p.low) {
        float feet[3] = {p.feet[0], p.feet[1], p.feet[2]};
        // Who touches something already, crouched too, is not held down by it.
        if (!push_out(feet, PLAYER_HEIGHT, room, feet, 0) && push_out(feet, PLAYER_LOW, room, feet, 0)) return false;
    }
    p.low = low;
    return true;
}

void player_eye(const Player &p, float eye[3]) {
    eye[0] = p.feet[0];
    eye[1] = p.feet[1];
    eye[2] = p.feet[2] + PLAYER_EYE - p.sinks * (PLAYER_EYE - PLAYER_LOW_EYE) + p.eye_lag;
}
