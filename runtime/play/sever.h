// Severed and exploded body parts (laws 21.30 to 21.37).
// Platform-free: no PS2 headers, no heap allocation, no exceptions, no RTTI.
#pragma once
#include "chain.h"
#include "story.h"

namespace play {

struct Game;
struct LimbHit;

enum SeverPart : uint8_t {
    SEVER_TORSO = 0, // loc 0 (explodable torso takes whole body: {0,1,3,5,7,10})
    SEVER_HEAD = 1,  // loc 1
    SEVER_L_ARM = 2, // loc 3
    SEVER_R_ARM = 3, // loc 5
    SEVER_L_LEG = 4, // loc 7
    SEVER_R_LEG = 5, // loc 10
    SEVER_PARTS = 6
};
enum SeverWay : uint8_t { SEVER_CUT = 0, SEVER_BURST = 1 };
enum SeverOnHit : uint8_t { ON_HIT_NORMAL = 0, ON_HIT_DISMEMBER = 1, ON_HIT_EXPLODE = 2, ON_HIT_NEITHER = 3 };

// Flags for SeverBlow::flags and SeverBlow::part_flags.
constexpr uint8_t SEVER_BLOW_CORPSE = 1u << 0;
constexpr uint8_t SEVER_BLOW_CRIPPLED = 1u << 1;
constexpr uint8_t SEVER_BLOW_BLOODY_MESS = 1u << 2;
constexpr uint8_t SEVER_BLOW_SOLE_PART = 1u << 3;

constexpr uint8_t SEVER_PART_SEVERABLE = 1u << 0;
constexpr uint8_t SEVER_PART_EXPLODABLE = 1u << 1;
constexpr uint8_t SEVER_PART_ABSOLUTE = 1u << 2;

struct SeverBlow {
    SeverOnHit on_hit;
    uint8_t flags;       // SEVER_BLOW_*
    uint8_t part_flags;  // SEVER_PART_*
    uint8_t explode_pct; // BPND explodable_chance_percent (0..100)
};

// One flying detached limb or head (~148 B, single slot, exempt from >= 3 contact resting and 40 u tether).
struct SeverPiece {
    story::Form who;
    SeverPart part;
    uint8_t count;          // 1 for SEVER_HEAD, 3 for arm/leg
    uint8_t active;         // 1 while valid to draw (falling or settled)
    uint8_t resting;        // 1 once calm_time >= 0.75 s or age >= 5.0 s
    uint8_t bone_id[3];     // ACTOR_BONES indices (NO_BONE = unused)
    uint8_t pad;
    float pos[3][3];        // current clear positions
    float prev[3][3];       // previous Verlet positions
    float len[2];           // stick rest lengths (arm/leg)
    float q[4];             // world orientation (head) or cut-axis base quaternion (arm/leg)
    float omega[3];         // angular velocity rad/s (head)
    float local_off[3];     // bone-local centroid (head) or bind direction (arm/leg)
    float radius;
    float age;
    float calm_time;
};
static_assert(sizeof(SeverPiece) <= 160);

struct SeverState {
    SeverPiece piece;
    uint32_t random;           // dedicated PRNG (law 21.37: never consumes chance(g.battle))
    uint8_t off;               // single switch (default 0 = ON)
    uint8_t dropped_weapons;   // weapons removed/dropped on L_ARM/R_ARM loss (last sever_hit)
    uint8_t dropped_head_gear; // worn head items removed on HEAD loss (last sever_hit)
    uint8_t skipped_batches;   // batches skipped by sever_moving C_MAX/B_MAX guard
    uint8_t death_pending;     // staged by strike/blast before st.hurt()
    uint8_t death_handled;     // set by sever_before_death so limb_after() does not double-roll
};

// Returns GetHitLocation index (0, 1, 3, 5, 7, 10) for `part`.
int sever_part_location(SeverPart part);
// Maps GetHitLocation {0,1,3,5,7,10} to SeverPart; returns false for {2,4,6,8,9,11..14} and out-of-range.
bool sever_location_to_part(int location, SeverPart &out_part);

// The chances, in percent, that the blow bursts the part and that it cuts it off (law 21.31).
void sever_chances(SeverPart part, const SeverBlow &b, float &out_explode, float &out_sever);
// What one roll in [0, 1) comes to: whether the part goes, and how.
bool sever_decide(SeverPart part, const SeverBlow &b, float roll, SeverWay &out_way);

// Single runtime entrance (for strike.cpp / tests).
// Refuses living actors with health > 0 (law 21.30) and already-gone parts.
// Updates PersonNow::zero[0] synchronously before OnDeath (law 21.35).
// Skips weapon drop when `transferred_on_death` is true.
bool sever_hit(Game &g, story::Form who, SeverPart part, SeverWay way, const float dir[3], bool transferred_on_death = false);

// Stores killing blow location (0..14 -> 1..15; anything else -> 0 meaning -1) in PersonNow::zero[1] bits 0..=3.
void sever_record_killing_limb(Game &g, story::Form who, int location);

// 6-bit gone mask from PersonNow::zero[0] (bits 0..=5).
uint8_t sever_mask(const Game &g, story::Form who);
// True when `location` (0..14) is gone per laws 21.32 and 21.35.
bool sever_gone(const Game &g, story::Form who, int location);

// Clears any gone-part bits from matching AimEnemy::skin entries (and zeroes their chance).
void sever_apply_aim_mask(Game &g, story::Form who);

// Called from Story::before_death (before kill()/OnDeath) and limb_after() for corpse hits.
void sever_from_limb_hit(Game &g, const LimbHit &h);
void sever_before_death(void *ctx, story::Form who, story::Form by, story::Form weapon);

void sever_clear(SeverState &s);
void sever_step(Game &g, float dt);
void sever_show(Game &g, Scene &out, const Plane *screen);

} // namespace play
