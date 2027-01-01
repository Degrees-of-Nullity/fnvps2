// What the camera sees: planes, tests against them, and the matrix for VU1. Only sums, so that the
// PC can test them. What must hold is in docs/invariants.md.
#pragma once
#include "clip.h"
#include "combat.h"

constexpr int SCREEN_WIDTH = 512, SCREEN_HEIGHT = 448;
constexpr float VIEW_NEAR = 6.0f; // nothing is too far away
constexpr float CLOSEST = 0.3f; // who aims; play::LENS is more
constexpr float VIEW_REACH = 2047.0f; // VU1 draws up to this many pixels from the middle

struct Camera {
    float eye[3];
    float yaw, pitch;
    float roll = 0.0f; // to the right shoulder
    float closer = 0.0f; // 0 to play::LENS: things look so much larger
};
struct View {
    float right[3], up[3], ahead[3];
    float scale_x, scale_y; // pixels for one unit at distance one
};
// The view of something in its own space.
struct Look {
    View view;
    float offset[3]; // right, up, ahead of its origin
};

inline float dot(const float *a, const float *b) { return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]; }

View view_of(const Camera &c);
// The planes of the screen's edges, the near one first.
void view_screen(const View &v, const float *eye, Plane out[CLIP_PLANES]);
// Inside these, VU1 draws a triangle itself. They lie a little inside the limits it tests, so that
// none falls between the two. One in the narrow space between is drawn twice, which shows only if it
// is blended.
void view_safe(const View &v, const float *eye, Plane out[CLIP_PLANES]);
// The same planes for points in the space of `f`, whose axes may have any length.
void view_local(const Plane *in, const Frame &f, Plane *out, int count);
// The safe planes once more, as three sums: how far ahead of the near one a point is, and how far to
// the right and up, scaled so that the limit is the distance itself. Most triangles near the eye are
// wholly safe or wholly behind it, and these tell with fewer sums than five planes do.
struct Sorter {
    float ahead[4], right[4], up[4], near; // a normal and what to add
};
enum class Side { SAFE, BEHIND, UNSURE };
// `safe` as view_safe() or view_local() made it.
Sorter view_sorter(const Plane *safe);
inline Side view_side(const Sorter &s, const RoomVertex *v) {
    auto along = [v](const float *n, int i) { return n[0] * v[i].position[0] + n[1] * v[i].position[1] + n[2] * v[i].position[2] + n[3]; };
    const float a = along(s.ahead, 0), b = along(s.ahead, 1), c = along(s.ahead, 2);
    if (a < 0.0f && b < 0.0f && c < 0.0f) return Side::BEHIND;
    if (!(a >= 0.0f && b >= 0.0f && c >= 0.0f)) return Side::UNSURE;
    const float z[3] = {a + s.near, b + s.near, c + s.near};
    for (int i = 0; i < 3; ++i) {
        const float x = along(s.right, i), y = along(s.up, i);
        if (!(x <= z[i] && -x <= z[i] && y <= z[i] && -y <= z[i])) return Side::UNSURE;
    }
    return Side::SAFE;
}
// view_side() for a point that several triangles share. All three BEHIND: so is the triangle; all three 0: it is
// safe; anything else is unsure.
constexpr uint8_t CODE_BEHIND = 1, CODE_ASIDE = 2;
inline uint8_t view_code(const Sorter &s, const float *p) {
    auto along = [p](const float *n) { return n[0] * p[0] + n[1] * p[1] + n[2] * p[2] + n[3]; };
    const float a = along(s.ahead);
    if (!(a >= 0.0f)) return CODE_BEHIND;
    const float z = a + s.near, x = along(s.right), y = along(s.up);
    return x <= z && -x <= z && y <= z && -y <= z ? 0 : CODE_ASIDE;
}
// `f` null: the room itself.
Look view_look(const View &v, const float *eye, const Frame *f);
// Columns for VU1: x, y and depth times distance, and the distance. The depth is 1 at the near plane
// and falls towards -1, which it never reaches, so that VU1 has no far plane to drop triangles at.
void view_matrix(const Look &l, float out[4][4]);
// Whether a part whose vertices are at most `reach` from its origin is wholly off the screen.
bool view_misses(const Plane *screen, const Frame &f, float reach);
// The same for a ball in the room, and whether it lies wholly inside planes of either kind.
bool view_misses_ball(const Plane *planes, const float middle[3], float reach);
bool view_holds_ball(const Plane *planes, const float middle[3], float reach);
// Whether such a part lies wholly inside the safe planes, so that VU1 draws all of it. No axis of `f`
// may be longer than one.
bool view_holds(const Plane *safe, const Frame &f, float reach);

// Whether a box may be on the screen.
inline bool view_shows(const RoomBatch &b, const Plane *screen) {
    for (int i = 0; i < CLIP_PLANES; ++i) {
        const Plane &p = screen[i];
        float far = p.d;
        for (int k = 0; k < 3; ++k) far += p.n[k] * (p.n[k] > 0 ? b.max[k] : b.min[k]);
        if (far < 0) return false;
    }
    return true;
}
// Whether a box may reach outside the safe planes.
inline bool view_leaves(const RoomBatch &b, const Plane *safe) {
    for (int i = 0; i < CLIP_PLANES; ++i) {
        float near = safe[i].d;
        for (int k = 0; k < 3; ++k) near += safe[i].n[k] * (safe[i].n[k] > 0 ? b.min[k] : b.max[k]);
        if (near < 0) return true;
    }
    return false;
}
