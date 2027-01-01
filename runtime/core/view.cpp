#include "view.h"

#include <math.h>

// 75 degrees across, on a 4:3 screen.
constexpr float SCALE_X = SCREEN_WIDTH / 2.0f / 0.76732699f, SCALE_Y = SCALE_X * (SCREEN_HEIGHT / 3.0f) / (SCREEN_WIDTH / 4.0f);
// No normal of the screen's planes is longer than this. The longest are those of the upper and lower
// edge: ahead +- up * KY.
constexpr float LONGEST = 2.01f, KY = SCALE_Y / (SCREEN_HEIGHT / 2.0f), KX = SCALE_X / (SCREEN_WIDTH / 2.0f);
// The same for the safe planes.
constexpr float SAFE_REACH = VIEW_REACH * 0.98f, LONGEST_SAFE = 1.032f, /* up to CLOSEST */ SY = (1 + CLOSEST) * SCALE_Y / SAFE_REACH, SX = (1 + CLOSEST) * SCALE_X / SAFE_REACH;
static_assert(1.0f + SY * SY < LONGEST_SAFE * LONGEST_SAFE && 1.0f + SX * SX < LONGEST_SAFE * LONGEST_SAFE);
static_assert(1.0f + KY * KY < LONGEST * LONGEST && 1.0f + KX * KX < LONGEST * LONGEST);

View view_of(const Camera &c) {
    const float sy = sinf(c.yaw), cy = cosf(c.yaw), sp = sinf(c.pitch), cp = cosf(c.pitch), sr = sinf(c.roll), cr = cosf(c.roll);
    const float right[3] = {sy, -cy, 0}, up[3] = {-cy * sp, -sy * sp, cp};
    View v{{}, {}, {cy * cp, sy * cp, sp}, SCALE_X * (1 + c.closer), SCALE_Y * (1 + c.closer)};
    for (int i = 0; i < 3; ++i) {
        v.right[i] = right[i] * cr - up[i] * sr;
        v.up[i] = up[i] * cr + right[i] * sr;
    }
    return v;
}

void view_screen(const View &v, const float *eye, Plane out[CLIP_PLANES]) {
    // The planes at the sides may have any length: from closer by they are shorter, not longer than LONGEST.
    constexpr float kx = KX, ky = KY;
    const float how = SCALE_X / v.scale_x;
    for (int i = 0; i < 3; ++i) {
        const float ahead = v.ahead[i] * how;
        out[0].n[i] = v.ahead[i];
        out[1].n[i] = ahead + v.right[i] * kx;
        out[2].n[i] = ahead - v.right[i] * kx;
        out[3].n[i] = ahead + v.up[i] * ky;
        out[4].n[i] = ahead - v.up[i] * ky;
    }
    for (int i = 0; i < CLIP_PLANES; ++i) out[i].d = -dot(out[i].n, eye) - (i == 0 ? VIEW_NEAR : 0.0f);
}

void view_safe(const View &v, const float *eye, Plane out[CLIP_PLANES]) {
    constexpr float LIMIT = SAFE_REACH;
    for (int i = 0; i < 3; ++i) {
        out[0].n[i] = v.ahead[i];
        out[1].n[i] = v.ahead[i] + v.right[i] * v.scale_x / LIMIT;
        out[2].n[i] = v.ahead[i] - v.right[i] * v.scale_x / LIMIT;
        out[3].n[i] = v.ahead[i] + v.up[i] * v.scale_y / LIMIT;
        out[4].n[i] = v.ahead[i] - v.up[i] * v.scale_y / LIMIT;
    }
    for (int i = 0; i < CLIP_PLANES; ++i) out[i].d = -dot(out[i].n, eye) - (i == 0 ? VIEW_NEAR * 1.02f : 0.0f);
}

void view_local(const Plane *in, const Frame &f, Plane *out, int count) {
    for (int i = 0; i < count; ++i) {
        for (int k = 0; k < 3; ++k) out[i].n[k] = dot(in[i].n, f.axis[k]);
        out[i].d = in[i].d + dot(in[i].n, f.at);
    }
}

Sorter view_sorter(const Plane *safe) {
    Sorter s;
    auto half = [](const Plane &a, const Plane &b, float *out) {
        for (int k = 0; k < 3; ++k) out[k] = (a.n[k] - b.n[k]) * 0.5f;
        out[3] = (a.d - b.d) * 0.5f;
    };
    for (int k = 0; k < 3; ++k) s.ahead[k] = safe[0].n[k];
    s.ahead[3] = safe[0].d;
    half(safe[1], safe[2], s.right);
    half(safe[3], safe[4], s.up);
    s.near = VIEW_NEAR * 1.02f;
    return s;
}

Look view_look(const View &v, const float *eye, const Frame *f) {
    if (!f) return {v, {-dot(v.right, eye), -dot(v.up, eye), -dot(v.ahead, eye)}};
    Look l;
    l.view.scale_x = v.scale_x;
    l.view.scale_y = v.scale_y;
    for (int i = 0; i < 3; ++i) {
        l.view.right[i] = dot(v.right, f->axis[i]);
        l.view.up[i] = dot(v.up, f->axis[i]);
        l.view.ahead[i] = dot(v.ahead, f->axis[i]);
    }
    const float at[3] = {f->at[0] - eye[0], f->at[1] - eye[1], f->at[2] - eye[2]};
    l.offset[0] = dot(v.right, at);
    l.offset[1] = dot(v.up, at);
    l.offset[2] = dot(v.ahead, at);
    return l;
}

void view_matrix(const Look &l, float out[4][4]) {
    const View &v = l.view;
    for (int i = 0; i < 4; ++i) {
        const float x = i < 3 ? v.right[i] : l.offset[0], y = i < 3 ? v.up[i] : l.offset[1], z = i < 3 ? v.ahead[i] : l.offset[2];
        out[i][0] = x * v.scale_x / VIEW_REACH;
        out[i][1] = -y * v.scale_y / VIEW_REACH;
        out[i][2] = (i == 3 ? 2 * VIEW_NEAR : 0.0f) - z;
        out[i][3] = z;
    }
}

bool view_misses(const Plane *screen, const Frame &f, float reach) {
    for (int i = 0; i < CLIP_PLANES; ++i)
        if (dot(screen[i].n, f.at) + screen[i].d < -LONGEST * reach) return true;
    return false;
}

bool view_holds(const Plane *safe, const Frame &f, float reach) {
    for (int i = 0; i < CLIP_PLANES; ++i) { // with more lens than CLOSEST a normal is longer
        const float all = dot(safe[i].n, safe[i].n), longest = all > LONGEST_SAFE * LONGEST_SAFE ? 1.001f * sqrtf(all) : LONGEST_SAFE;
        if (dot(safe[i].n, f.at) + safe[i].d < longest * reach) return false;
    }
    return true;
}

bool view_misses_ball(const Plane *planes, const float middle[3], float reach) {
    for (int i = 0; i < CLIP_PLANES; ++i)
        if (dot(planes[i].n, middle) + planes[i].d < -LONGEST * reach) return true;
    return false;
}

bool view_holds_ball(const Plane *planes, const float middle[3], float reach) {
    for (int i = 0; i < CLIP_PLANES; ++i)
        if (dot(planes[i].n, middle) + planes[i].d < LONGEST * reach) return false;
    return true;
}
