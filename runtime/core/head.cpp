#include "head.h"
#include <math.h>
#include <string.h>

namespace {

constexpr float PI = 3.14159265f;
constexpr float LEAN_FREE = 0.52359878f, LEAN_NONE = 1.22173048f; // 30, 70 degrees: looks fully aside up to here, not at all from here
constexpr float LIES_UP = 0.5f;                                   // the cosine of 60 degrees
constexpr float BEHIND = 2.61799388f;                             // 150 degrees
constexpr float PULL = 2.0f / LOOK_TIME;                          // the natural frequency of the spring that moves a head
constexpr float REACH = LOOK_SPEED * LOOK_TIME;                   // pulled from no farther than this, its speed levels off at LOOK_SPEED
constexpr float ARRIVED = 1e-5f;                                  // radians: nobody sees less

float clamp(float v, float low, float high) { return v < low ? low : v > high ? high : v; }
float wrap(float a) { return a > PI ? a - 2 * PI : a <= -PI ? a + 2 * PI : a; }
float dot(const float *a, const float *b) { return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]; }

// First b, then a.
void after(const float *a, const float *b, float *out) {
    const float x = a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1], y = a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0];
    const float z = a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3], w = a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2];
    out[0] = x, out[1] = y, out[2] = z, out[3] = w;
}
void back(const float *q, float *out) { out[0] = -q[0], out[1] = -q[1], out[2] = -q[2], out[3] = q[3]; }
void turned(const float *q, const float *v, float *out) {
    const float u[3] = {2 * (q[1] * v[2] - q[2] * v[1]), 2 * (q[2] * v[0] - q[0] * v[2]), 2 * (q[0] * v[1] - q[1] * v[0])};
    const float x = v[0] + q[3] * u[0] + q[1] * u[2] - q[2] * u[1], y = v[1] + q[3] * u[1] + q[2] * u[0] - q[0] * u[2];
    const float z = v[2] + q[3] * u[2] + q[0] * u[1] - q[1] * u[0];
    out[0] = x, out[1] = y, out[2] = z;
}
void unit(float *q) {
    const float k = 1.0f / sqrtf(q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]);
    for (int i = 0; i < 4; ++i) q[i] *= k;
}

// Takes the way ahead to that yaw and pitch without rolling, as the bone that carries the neck sees it.
void towards(const Neck &n, float yaw, float pitch, float *out) {
    const float sy = sinf(yaw * 0.5f), cy = cosf(yaw * 0.5f), sp = -sinf(pitch * 0.5f), cp = cosf(pitch * 0.5f);
    const float *left = n.axis[1], *up = n.axis[2];
    const float a[4] = {up[0] * sy, up[1] * sy, up[2] * sy, cy}, b[4] = {left[0] * sp, left[1] * sp, left[2] * sp, cp};
    after(a, b, out);
}
void angles(const Neck &n, const float *v, float *yaw, float *pitch) {
    const float x = dot(v, n.axis[0]), y = dot(v, n.axis[1]), z = dot(v, n.axis[2]);
    *yaw = atan2f(y, x);
    *pitch = atan2f(z, sqrtf(x * x + y * y));
}
bool axes(const ActorBone &b, float out[3][3]) {
    for (int k = 0; k < 3; ++k) out[0][k] = b.ahead[k], out[2][k] = b.up[k];
    const float a = dot(out[0], out[0]), u = dot(out[2], out[2]);
    if (!(a > 0.0f && u > 0.0f)) return false;
    for (int k = 0; k < 3; ++k) out[0][k] /= sqrtf(a);
    const float lean = dot(out[0], out[2]);
    for (int k = 0; k < 3; ++k) out[2][k] -= lean * out[0][k];
    const float v = 1.0f / sqrtf(dot(out[2], out[2]));
    for (int k = 0; k < 3; ++k) out[2][k] *= v;
    const float *x = out[0], *z = out[2];
    out[1][0] = z[1] * x[2] - z[2] * x[1], out[1][1] = z[2] * x[0] - z[0] * x[2], out[1][2] = z[0] * x[1] - z[1] * x[0];
    return true;
}

// One step of a critically damped spring, solved exactly, so that it starts and ends softly at any rate of pictures. It never goes past its end.
float ease(float value, float target, float &speed, float dt) {
    const float gap = target - value, pull = clamp(gap, -REACH, REACH);
    // What is left of the pull after t is (pull + bend * t) * exp(-PULL * t); the speed is how fast that shrinks.
    const float bend = PULL * pull - speed, fade = expf(-PULL * dt);
    const float left = (pull + bend * dt) * fade, rest = gap - pull + left;
    if (rest * gap <= 0.0f || fabsf(rest) < ARRIVED) {
        speed = 0.0f;
        return target;
    }
    speed = PULL * left - bend * fade;
    return target - rest; // from the target's side, so that rounding cannot carry it past
}

// How far this body may look as its back is now: who leans forward looks farther up, who leans back farther down.
void limits(Neck &n) {
    float ahead[3], up[3];
    turned(n.turn, n.axis[0], ahead);
    turned(n.turn, n.axis[2], up);
    const float lean = asinf(clamp(ahead[2], -1.0f, 1.0f));
    n.side = LOOK_YAW * clamp((LEAN_NONE - fabsf(lean)) / (LEAN_NONE - LEAN_FREE), 0.0f, 1.0f);
    n.up = clamp(LOOK_UP - lean, LOOK_UP, NECK_UP);
    n.down = clamp(LOOK_DOWN + lean, LOOK_DOWN, NECK_DOWN);
    n.lies = up[2] < LIES_UP;
}

// Where the bone that carries the neck sees the point from the head's origin; false: nowhere in particular.
bool sight(const Neck &n, const float *to, float *yaw, float *pitch) {
    constexpr float TOO_NEAR = 1e-3f;
    const float way[3] = {to[0] - n.at[0], to[1] - n.at[1], to[2] - n.at[2]};
    if (!(dot(way, way) > TOO_NEAR * TOO_NEAR)) return false;
    float into[4], seen[3];
    back(n.turn, into);
    turned(into, way, seen);
    angles(n, seen, yaw, pitch);
    return true;
}

// How much of the look the i-th bone of the chain has, from 0; the last one is the head.
float share(const Neck &n, uint32_t i) {
    const uint32_t necks = n.bones - 1;
    return i == necks ? 1.0f : NECK_SHARE * float(i + 1) / float(necks);
}

} // namespace

bool neck_read(const ActorHeader *a, const Joint *pose, Neck &n) {
    n.bones = 0;
    const ActorBone *bone = actor_table<ActorBone>(a, a->bone_offset);
    uint32_t head = 0;
    while (head < a->bones && bone[head].role != BONE_HEAD) ++head;
    if (head == a->bones) return false;
    uint32_t count = 1, carries = bone[head].parent;
    n.bone[NECKS] = head;
    while (carries != NO_PARENT && bone[carries].role == BONE_NECK && count <= NECKS) n.bone[NECKS - count++] = carries, carries = bone[carries].parent;
    if (carries == NO_PARENT || !axes(bone[carries], n.axis)) return false;
    float own[3][3];
    if (!axes(bone[head], own)) return false;
    for (uint32_t i = 0; i < count; ++i) n.bone[i] = n.bone[NECKS + 1 - count + i];

    // From the head's origin down to the feet.
    memcpy(n.at, pose[head].at, sizeof n.at);
    memcpy(n.turn, pose[carries].turn, sizeof n.turn);
    for (uint32_t b = bone[head].parent; b != NO_PARENT; b = bone[b].parent) {
        turned(pose[b].turn, n.at, n.at);
        for (int k = 0; k < 3; ++k) n.at[k] += pose[b].at[k];
        if (b < carries) after(pose[b].turn, n.turn, n.turn);
    }
    unit(n.turn);
    float q[4] = {0, 0, 0, 1};
    for (uint32_t i = 0; i < count; ++i) after(q, pose[n.bone[i]].turn, q);
    float ahead[3], up[3];
    turned(q, own[0], ahead);
    turned(q, own[2], up);
    angles(n, ahead, &n.yaw, &n.pitch);
    // A face that is bent over past straight down points backwards with its top below: the same direction, named from the front.
    if (dot(up, n.axis[2]) < 0.0f) n.yaw = wrap(n.yaw + PI), n.pitch = (n.pitch < 0.0f ? -PI : PI) - n.pitch;
    limits(n);
    n.bones = count;
    return true;
}

void gaze_step(Gaze &g, const Neck &n, const float *to, float dt) {
    if (!(dt > 0.0f)) return;
    float yaw = 0.0f, pitch = 0.0f;
    if (to && !n.lies && sight(n, to, &yaw, &pitch)) {
        // Who walks past behind somebody must not make the head swing from one shoulder to the other.
        if (fabsf(yaw) > BEHIND && yaw * g.side < 0.0f) yaw -= copysignf(2 * PI, yaw);
        g.side = yaw;
        yaw = wrap(clamp(yaw, -n.side, n.side) - n.yaw);
        pitch = clamp(pitch, -n.down, n.up) - n.pitch;
    } else {
        g.side = 0.0f;
    }
    g.yaw = ease(g.yaw, yaw, g.yaw_speed, dt);
    g.pitch = ease(g.pitch, pitch, g.pitch_speed, dt);
}

void gaze_turn(const Gaze &l, const Neck &n, float *yaw, float *pitch) {
    // An animation may bend a neck farther than anybody looks; that is left as it is.
    const auto within = [](float from, float by, float low, float high) { return clamp(from + by, fminf(from, low), fmaxf(from, high)) - from; };
    *yaw = within(n.yaw, l.yaw, -n.side, n.side);
    *pitch = within(n.pitch, l.pitch, -n.down, n.up);
}

void gaze_apply(const Gaze &g, const Neck &n, Joint *pose) {
    if (n.bones == 0) return;
    float yaw, pitch;
    gaze_turn(g, n, &yaw, &pitch);
    if (fabsf(yaw) < ARRIVED && fabsf(pitch) < ARRIVED) return;
    float level[4]; // takes the animation's face back to straight ahead
    towards(n, n.yaw, n.pitch, level);
    back(level, level);
    // How each bone stands as the one that carries them sees it, going up: as animated, and as it becomes.
    float was[4] = {0, 0, 0, 1}, now[4] = {0, 0, 0, 1};
    for (uint32_t i = 0; i < n.bones; ++i) {
        float *turn = pose[n.bone[i]].turn, more[4], parent[4];
        const float part = share(n, i);
        towards(n, n.yaw + yaw * part, n.pitch + pitch * part, more);
        after(more, level, more);
        after(was, turn, was); // before `turn` is written: the next bone needs the animation's
        back(now, parent);
        after(more, was, now);
        after(parent, now, turn);
        unit(turn);
    }
}
