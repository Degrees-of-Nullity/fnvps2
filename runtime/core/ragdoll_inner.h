// Internal declarations shared between ragdoll.cpp (-Os) and ragdoll_step.cpp (-O2).
// Platform-free: no PS2 headers, no heap allocation, no exceptions, no RTTI.
#pragma once

#include "ragdoll.h"
#include "ray.h"
#include "solid.h"

#include <math.h>
#include <string.h>

namespace ragdoll_internal {

constexpr float GRAVITY = 686.7f; // matches PLAYER_GRAVITY in player.h
constexpr float SUBSTEP = 1.0f / 60.0f;
constexpr float MAX_DT = 0.25f;
constexpr float MAX_SPEED = 1200.0f;
constexpr float MAX_COORD = 1e7f;
constexpr float SLIDE_BACKOFF = 0.10f; // queried as reach + SLIDE_BACKOFF so points stay > ball.cpp's TOUCHES (0.05) and never weld to solids
constexpr float FLOOR_CUSHION = 0.10f; // aligned with SLIDE_BACKOFF so resting points do not bounce upward off contact planes
constexpr float BASE_DAMPING = 0.992f; // light air drag only; resting comes from contact friction, not global air damping
constexpr float GROUND_MU = 1.0f;      // Coulomb kinetic friction coefficient while touching a solid
constexpr float CONTACT_TAN_KEEP = 0.80f; // tangent drag on grounded points (complements Coulomb friction; no global air damping)
constexpr float DROP_LIMIT = 128.0f;   // hips > 128 below death anchor fall back to D1 (ANSWERS.md §17.4)
constexpr float FAST_CHECK_AGE = 4.0f;   // give up early if trembling > 60 u/s for 1 s past 4 s (ANSWERS.md #39.2)
constexpr float FAST_SPEED_LIMIT = 60.0f;
constexpr uint8_t FAST_HOLD_STEPS = 60;  // 1.0 s continuous at 60 Hz
constexpr float MAX_UPRIGHT_DZ = 30.0f; // resting |HEAD.z - HIPS.z| > 30 counts as still upright (§18/§19)
constexpr float MAX_UPRIGHT_CHEST_DZ = 25.0f; // resting |CHEST.z - HIPS.z| > 25 catches slouched-upright torsos
constexpr float HIP_CLAMP = RAGDOLL_HIP_LIMIT - 0.1f;
constexpr float CALM_WINDOW = 0.25f;   // net motion window (suppresses micro-shiver checks)
constexpr float CALM_MOVE = 1.5f;      // units per window (6 units/s)
constexpr float CALM_HOLD = 0.75f;     // seconds of calm windows before rest
constexpr float MIN_STICK = 0.5f;
constexpr float MIN_PAIR_DIST = 2.0f;  // minimum distance between active points at rest (§17.2)
constexpr float MAX_KNEE_FWD_RAD = 0.26f; // ~15 deg strict inner limit under §17.3's 20 deg bar
constexpr float MAX_HIP_FLEX_COS = -0.615661f;      // cos(128 deg) inner limit under #19.4's 130 deg bar
constexpr float MAX_HIP_FLEX_REST_COS = -0.642787f; // cos(130 deg) strict rest-gate limit (#19.4, avoids 130.0001 rounding)
constexpr int SOLVE_ROUNDS = 8;

// #195.1 B3 standing-pose strength decay (reports/fall-clip.md, law 19.34):
// exact group mapping from proto190.cpp: trunk/trunk-knee (0.65 s, 0.92), hips-foot (0.25 s, 0.75),
// arms (0.35 s, 0.55); feet hold softly for 0.28 s (0.95).
inline constexpr uint8_t STRENGTH_PAIRS[RAGDOLL_STRENGTH_STICKS][2] = {
    {RAGDOLL_HIPS, RAGDOLL_HEAD},
    {RAGDOLL_CHEST, RAGDOLL_L_KNEE},
    {RAGDOLL_CHEST, RAGDOLL_R_KNEE},
    {RAGDOLL_HIPS, RAGDOLL_L_FOOT},
    {RAGDOLL_HIPS, RAGDOLL_R_FOOT},
    {RAGDOLL_HIPS, RAGDOLL_L_HAND},
    {RAGDOLL_HIPS, RAGDOLL_R_HAND},
};
inline constexpr float STRENGTH_T[RAGDOLL_STRENGTH_STICKS] = {0.65f, 0.65f, 0.65f, 0.25f, 0.25f, 0.35f, 0.35f};
inline constexpr float STRENGTH_K[RAGDOLL_STRENGTH_STICKS] = {0.92f, 0.92f, 0.92f, 0.75f, 0.75f, 0.55f, 0.55f};
constexpr float STRENGTH_MAX_T = 0.65f;
constexpr float STRENGTH_FOOT_T = 0.28f;
constexpr float STRENGTH_FOOT_K = 0.95f;

// #216 B4 constants grounded in docs/spec-notes/ragdoll.md (skeleton.nif bounds).
inline constexpr uint8_t MIN_PAIRS[RAGDOLL_MIN_STICKS][2] = {
    {RAGDOLL_CHEST, RAGDOLL_L_KNEE},
    {RAGDOLL_CHEST, RAGDOLL_R_KNEE},
    {RAGDOLL_HEAD, RAGDOLL_L_FOOT},
    {RAGDOLL_HEAD, RAGDOLL_R_FOOT},
    {RAGDOLL_HEAD, RAGDOLL_HIPS},
};
inline constexpr uint8_t STRETCH_PAIRS[RAGDOLL_STRETCH_STICKS][2] = {
    {RAGDOLL_CHEST, RAGDOLL_L_KNEE},
    {RAGDOLL_CHEST, RAGDOLL_R_KNEE},
    {RAGDOLL_HIPS, RAGDOLL_L_FOOT},
    {RAGDOLL_HIPS, RAGDOLL_R_FOOT},
};
constexpr float B4_TIP_COS = 0.819152f;         // cos(35 deg): trunk lean that releases legs (#216.1)
constexpr float B4_TIP_MAX_T = 0.50f;           // max seconds legs hold before releasing (#216.1)
constexpr float B4_HEAD_SPEED_BASE = 155.0f;    // linear blow speed at head for standard shot (#216.1: 150..220)
constexpr float B4_LEG_RELEASE_T = 0.12f;       // seconds after tip for leg hold to decay to 0
constexpr float B4_FOOT_RELEASE_T = 0.08f;      // seconds after tip for foot anchor to decay to 0
constexpr float B4_TRUNK_RELEASE_T = 0.25f;     // seconds after tip for trunk/arm sticks to decay to 0
constexpr float B4_MIN_CHEST_THIGH_COS = 0.156434f; // cos(81 deg): 180 - (45 hip + 54 spine) from skeleton.nif (#216.2)
constexpr float B4_STRETCH_FRAC = 0.90f;        // 85..95% standing length (#216.3)
constexpr float B4_STRETCH_T = 0.50f;           // pull lasts 0.5 s after chest < 40 (#216.3)
constexpr float B4_STRETCH_K = 0.14f;           // weak pull strength (#216.3)
constexpr float B4_MAX_REST_HIGH = 30.0f;       // max height above ground at rest except shoulders/hips (#216.3)

// Body-scoped solid cache (ANSWERS.md #44.4): collects triangles in exact room order once per step
// so collect_planes / sweep_ball / stick_hit never re-walk RoomGrid. Overflows fall back to ball_room / ray_room.
constexpr float BALL_TOUCHES = 0.05f;
constexpr int BALL_STEPS = 32;
constexpr float RAY_EDGE = 1e-4f;
constexpr int MAX_LOCAL_TRIS = 128;
constexpr int MAX_LOCAL_BOXES = 8;
constexpr int LOCAL_HASH = 256; // power of 2, >= 2 * MAX_LOCAL_TRIS

constexpr int MAX_CONTACT_PLANES = 4;
constexpr float PLANE_CACHE_PAD = 1.5f; // cache planes slightly farther than FLOOR_CUSHION so SOLVE_ROUNDS cannot shove a near point through them

struct LocalTri {
    float c[3][3];
    float n[3];
    float lo[3];
    float hi[3];
};

struct LocalBox {
    const RagdollBox *box;
    float lo[3];
    float hi[3];
};

struct LocalSolids {
    float lo[3], hi[3];
    LocalTri tris[MAX_LOCAL_TRIS];
    LocalBox boxes[MAX_LOCAL_BOXES];
    int tri_count;
    int box_count;
    bool tris_valid;
    bool boxes_valid;
};

struct ContactPlanes {
    float n[MAX_CONTACT_PLANES][3];
    float min_off[MAX_CONTACT_PLANES]; // required minimum dot(want - start, n)
    int count;
    bool near_solid;
};

inline bool finite1(float v) { return (v - v == 0.0f) && fabsf(v) <= MAX_COORD; }
inline bool finite3(const float v[3]) { return finite1(v[0]) && finite1(v[1]) && finite1(v[2]); }
inline float dot3(const float a[3], const float b[3]) { return a[0] * b[0] + a[1] * b[1] + a[2] * b[2]; }
inline float len3(const float a[3]) { return sqrtf(dot3(a, a)); }
inline void sub3(const float a[3], const float b[3], float out[3]) {
    out[0] = a[0] - b[0];
    out[1] = a[1] - b[1];
    out[2] = a[2] - b[2];
}
inline void cross3(const float a[3], const float b[3], float out[3]) {
    out[0] = a[1] * b[2] - a[2] * b[1];
    out[1] = a[2] * b[0] - a[0] * b[2];
    out[2] = a[0] * b[1] - a[1] * b[0];
}
inline float dist3(const float a[3], const float b[3]) {
    const float d[3] = {a[0] - b[0], a[1] - b[1], a[2] - b[2]};
    return len3(d);
}
inline bool norm3(const float v[3], float out[3], float min_len = 1e-5f) {
    const float l = len3(v);
    if (!(l > min_len)) return false;
    const float inv = 1.0f / l;
    out[0] = v[0] * inv;
    out[1] = v[1] * inv;
    out[2] = v[2] * inv;
    return true;
}
inline float clamp1(float v, float lo, float hi) { return v < lo ? lo : v > hi ? hi : v; }

inline void box_world_aabb(const RagdollBox &bx, float lo[3], float hi[3]) {
    float center[3], half[3];
    for (int k = 0; k < 3; ++k) {
        center[k] = 0.5f * (bx.low[k] + bx.high[k]);
        half[k] = 0.5f * (bx.high[k] - bx.low[k]);
    }
    for (int i = 0; i < 3; ++i) {
        const float c = bx.frame.at[i] + bx.frame.axis[0][i] * center[0] + bx.frame.axis[1][i] * center[1] + bx.frame.axis[2][i] * center[2];
        const float e = fabsf(bx.frame.axis[0][i]) * half[0] + fabsf(bx.frame.axis[1][i]) * half[1] + fabsf(bx.frame.axis[2][i]) * half[2];
        lo[i] = c - e;
        hi[i] = c + e;
    }
}

inline bool aabb_hits(const float alo[3], const float ahi[3], const float blo[3], const float bhi[3]) {
    return alo[0] <= bhi[0] && ahi[0] >= blo[0] && alo[1] <= bhi[1] && ahi[1] >= blo[1] && alo[2] <= bhi[2] && ahi[2] >= blo[2];
}

inline bool local_covers(const LocalSolids &ls, const float qlo[3], const float qhi[3]) {
    return qlo[0] >= ls.lo[0] && qhi[0] <= ls.hi[0] && qlo[1] >= ls.lo[1] && qhi[1] <= ls.hi[1] && qlo[2] >= ls.lo[2] && qhi[2] <= ls.hi[2];
}

// Callers ensure `room && room->grid_offset` so `g` is non-null; guards against corrupted grid headers.
inline const RoomGrid *valid_grid(const RoomHeader *room) {
    const RoomGrid *g = room_table<RoomGrid>(room, room->grid_offset);
    return (g->across > 0 && g->down > 0 && g->cell > 0.0f && finite1(g->cell)) ? g : nullptr;
}

// Cold setup/validation helpers defined in ragdoll.cpp (-Os).
bool valid_box(const RagdollBox &b);
void build_local_solids(const RoomHeader *room, const RagdollSolids &solids, const float lo[3], const float hi[3], LocalSolids &ls);
bool ray_box(const RagdollBox &bx, const float a[3], const float b[3], float &hit_t, float normal[3]);
void clear_rest(Ragdoll &r);
void fail_to_d1(Ragdoll &r);
bool ragdoll_valid_rest(const Ragdoll &r, const RoomHeader *room, const RagdollSolids &solids, uint32_t hits, float max_stick_err,
                        const LocalSolids *ls = nullptr);

// Hot solver routines defined in ragdoll_step.cpp (-O2).
bool stick_hit(const RoomHeader *room, const RagdollSolids &solids, const float a[3], const float b[3], float normal[3],
               const LocalSolids *ls = nullptr, float min_t = 1e-4f, float max_t = 1.0f - 1e-4f);
void sweep_ball(const RoomHeader *room, const RagdollSolids &solids, const float from[3], const float to[3], float radius, float out[3], bool &hit,
                const LocalSolids &ls);
void collect_planes(const RoomHeader *room, const RagdollSolids &solids, const float start[3], float radius, ContactPlanes &cp,
                    const LocalSolids &ls);
void clamp_hips(const float anchor[3], float hips[3]);
void step_once(Ragdoll &r, const RoomHeader *room, const RagdollSolids &solids, LocalSolids &local, bool &local_ready);

} // namespace ragdoll_internal
