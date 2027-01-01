// Fixed-size Verlet ragdoll solver (Jakobsen, "Advanced Character Physics", 2001).
// Platform-free: no PS2 headers, no heap allocation, no exceptions, no RTTI.
// Laws: docs/invariants.md 19.25 to 19.32.
#pragma once
#include "ball.h"
#include "room.h"

constexpr int RAGDOLL_POINTS = 16;
constexpr int RAGDOLL_STICKS = 24;
constexpr int RAGDOLL_HINGES = 4;
constexpr int RAGDOLL_STRENGTH_STICKS = 7;
constexpr int RAGDOLL_MIN_STICKS = 5;        // #216.2: CHEST-L/R_KNEE, HEAD-L/R_FOOT, HEAD-HIPS (<= 6 max)
constexpr int RAGDOLL_STRETCH_STICKS = 4;    // #216.3: CHEST-L/R_KNEE, HIPS-L/R_FOOT weak lie-long pull
constexpr int RAGDOLL_MAX_ACTIVE = 2;
constexpr int RAGDOLL_MAX_BAD_STICK_STEPS = 3;
constexpr float RAGDOLL_HIP_LIMIT = 40.0f; // horizontal (XY) tether from story anchor (law 19.32)
constexpr float RAGDOLL_MAX_TIME = 8.0f;   // settles for good at or before 8 s (law 19.29)

// Whether the strength of the standing pose leaves the body little by little (law 19.34).
inline bool RAGDOLL_STRENGTH_ON = true;
// With it: which of the two ways is taken, the later one or the first.
inline bool RAGDOLL_B4_ON = true;

// Canonical 16-point humanoid skeleton topology.
// Unused points in smaller skeletons pass mass == 0.0f in RagdollInput.
// Point 0 (RAGDOLL_HIPS) is the root, swept first from `middle` and tethered to `anchor` in XY.
enum RagdollNode : uint8_t {
    RAGDOLL_HIPS = 0,
    RAGDOLL_SPINE = 1,
    RAGDOLL_CHEST = 2,
    RAGDOLL_HEAD = 3,
    RAGDOLL_L_SHOULDER = 4,
    RAGDOLL_L_ELBOW = 5,
    RAGDOLL_L_HAND = 6,
    RAGDOLL_R_SHOULDER = 7,
    RAGDOLL_R_ELBOW = 8,
    RAGDOLL_R_HAND = 9,
    RAGDOLL_L_HIP = 10,
    RAGDOLL_L_KNEE = 11,
    RAGDOLL_L_FOOT = 12,
    RAGDOLL_R_HIP = 13,
    RAGDOLL_R_KNEE = 14,
    RAGDOLL_R_FOOT = 15,
};

// An oriented solid box obstacle (closed door or switchable room fixture), matching ball_box().
// `frame.axis` vectors must have length 1; `low[k] <= high[k]` in local frame space.
struct RagdollBox {
    Frame frame;
    float low[3];
    float high[3];
};

// Non-owning view of solid boxes for the current room. {nullptr, 0} means room geometry only.
struct RagdollSolids {
    const RagdollBox *boxes;
    int count;
};

// One skeleton point passed to ragdoll_start(). Units are game units and seconds.
// - `at`: current world position (from the death animation frame).
// - `speed`: initial velocity in game units/second (e.g. from the last two animation frames; {0, 0, 0} if none).
// - `radius`: collision ball radius (> 0 for active points, e.g. 4..10 game units).
// - `mass`: > 0 for an active point; 0 marks an unused slot (its sticks and hinges are disabled).
struct RagdollInput {
    float at[3];
    float speed[3];
    float radius;
    float mass;
};

// Velocity impulse applied to the active point nearest `at` when the body begins falling.
// Units: `at` in world game units; `speed` in game units/second ({0, 0, 0} means no push).
struct RagdollPush {
    float at[3];
    float speed[3];
};

// Readable state of one simulated point.
struct RagdollPoint {
    float at[3];  // world position (guaranteed clear of room solids and `solids` boxes)
    float radius; // collision ball radius in game units
};

// Distance constraint between points `a` and `b`.
// `structural`: 1 for skeleton limbs/torso bones (subject to laws 19.27 and 19.30), 0 for bracing sticks.
// `length` is computed from the standing input `points[i].at` handed to ragdoll_start(), never from
// the clamped positions after law 19.26 stops a limb against a wall.
struct RagdollStick {
    uint8_t a, b;
    uint8_t structural;
    uint8_t pad;
    float length; // rest distance between `a` and `b` (> 0)
};

// Anatomical hinge constraint over `(a, b, c)` = (parent, joint, child):
// - Knee (`bend_sign == -1`): forbids forward hyperextension beyond straight (calf bends away from thigh front).
// - Elbow (`bend_sign == +1`): forbids backward hyperextension beyond straight (forearm bends toward upper-arm front).
// `max_bend`: maximum flexion angle in radians in (0, pi]; 0 disables the hinge.
struct RagdollHinge {
    uint8_t a, b, c;
    int8_t bend_sign;
    float max_bend;
};

// Complete self-contained ragdoll state (<= 2 KiB, single-body cache-friendly layout).
// All fields are read-only outside ragdoll_* functions.
struct Ragdoll {
    RagdollPoint points[RAGDOLL_POINTS];         // current clear positions and radii (readable)
    float prev[RAGDOLL_POINTS][3];               // previous Verlet positions
    float window_start[RAGDOLL_POINTS][3];       // positions at start of the current calm window
    float inv_mass[RAGDOLL_POINTS];              // 0 = unused point; > 0 = 1 / mass
    RagdollStick sticks[RAGDOLL_STICKS];         // distance constraints (tree + torso braces)
    RagdollHinge hinges[RAGDOLL_HINGES];         // knee and elbow hinge limits
    uint8_t stick_bad_steps[RAGDOLL_STICKS];     // consecutive falling steps each stick hit a solid (law 19.27)
    float anchor[3];                             // story anchor (middle[0], middle[1], middle[2]); hips stay within RAGDOLL_HIP_LIMIT in XY
    float age;                                   // elapsed simulation time in seconds (<= RAGDOLL_MAX_TIME)
    float calm_time;                             // consecutive seconds under calm speed threshold
    float window_time;                           // elapsed seconds in current calm measurement window
    float accum;                                 // fixed-substep time accumulator
    uint32_t stick_hits;                         // sticks intersecting solids on the most recent step
    uint32_t steps;                              // fixed substeps taken since start
    uint8_t point_count;                         // active point slots checked (RAGDOLL_POINTS)
    uint8_t stick_count;                         // active sticks built from valid point pairs
    uint8_t hinge_count;                         // active hinges built from valid triples
    uint8_t resting;                             // 1 when asleep/settled (no further work in ragdoll_step)
    uint8_t active;                              // 1 when valid to draw (falling or settled cleanly); 0 on failed start or D1 fallback (timeout failing 19.27/19.29/19.30, trembling > 60 u/s for 1 s after 4 s, or hips > 128 below anchor)
    uint8_t fast_steps;                          // consecutive substeps after 4 s with any active point moving > 60 u/s (ANSWERS.md #39.2)
    uint8_t strength_on;                         // 0=off (today), 1=B3 (#195.1), 2=B4 (#216)
    uint8_t tossed;                              // 1: a blast threw it up, so nothing holds its feet and legs
    float strength_len[RAGDOLL_STRENGTH_STICKS]; // standing-pose rest lengths for soft sticks (0 disables stick)
    float foot_anchor[2][3];                     // clear starting L_FOOT / R_FOOT anchors held softly
    float min_len[RAGDOLL_MIN_STICKS];           // #216.2: one-sided minimum distance bounds from skeleton.nif
    float stretch_len[RAGDOLL_STRETCH_STICKS];   // #216.3: 90% standing length for lie-long pull
    float tip_age;                               // #216.1: age when trunk first reached >=35 deg lean or 0.50 s (<0: not yet)
    float chest_down_age;                        // #216.3: age when chest first dropped <40 above ground (<0: not yet)
};

static_assert(sizeof(Ragdoll) <= 2048);

// Initializes `r` from a standing body's clear `middle` position (law 3.1), sweeping along the skeleton
// hierarchy to each point via ball_room and ball_box (law 19.26). Applies `push` to the active point
// nearest `push.at`. Sets `r.anchor` from `middle` (hips stay within RAGDOLL_HIP_LIMIT in XY, law 19.32).
// Returns false and leaves `r` inactive and resting on null/NaN/inf/degenerate inputs.
bool ragdoll_start(Ragdoll &r, const RoomHeader *room, const RagdollSolids &solids, const float middle[3],
                   const RagdollInput points[RAGDOLL_POINTS], const RagdollPush &push);

// Right after ragdoll_start(): a blast throws the whole body up, so fast (units in a second), as well as over. Law 19.36.
void ragdoll_toss(Ragdoll &r, float up);

// Advances `r` by `dt` seconds using fixed substeps: solves stick lengths and hinges on proposed targets,
// sweeps each point ONCE from its previous clear place via ball_room and ball_box (law 19.25), and checks
// structural sticks against thin solids (law 19.27) using bounded [start, next] rollback and at most 2
// LocalSolids-only single-endpoint normal nudges per substep (no escape search); unrecoverable crossings
// fall back to D1 (`!ragdoll_good(r)`) so step cost stays bounded (ANSWERS.md #44.3).
// Does nothing once ragdoll_rests(r) is true (law 19.29).
// Non-positive, non-finite, or huge `dt` values are clamped safely with no endless loops.
void ragdoll_step(Ragdoll &r, const RoomHeader *room, const RagdollSolids &solids, float dt);

// Same as ragdoll_step(), but runs at most `max_steps` fixed 1/60 s substeps (<= 0 means unlimited),
// keeping any unrun time in `r.accum` (clamped to MAX_DT = 0.25 s) for the next picture (ANSWERS.md #68.1).
// Returns the number of substeps executed.
int ragdoll_step_limited(Ragdoll &r, const RoomHeader *room, const RagdollSolids &solids, float dt, int max_steps);

// True when the ragdoll has settled (or is inactive) and costs nothing further to step.
bool ragdoll_rests(const Ragdoll &r);

// True when `r` is valid to draw (either falling or resting with laws 19.27, 19.29, 19.30, and drop limit intact).
// False after a failed ragdoll_start() or when a fall fell back to D1.
inline bool ragdoll_good(const Ragdoll &r) { return r.active != 0; }
