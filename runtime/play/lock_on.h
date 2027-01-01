// Hold-L1 target lock (law 24.6).
// State names match proofs/tla/LockOn.tla so code and model can be read side by side.
#pragma once
#include "input.h"
#include "story.h"

namespace play {

struct Game;

// Tunables to be felt with a pad (20 deg, 4 rad/s, 1 s, 0.7 / 0.3, 0.25 s ray cadence).
namespace lock_tune {
constexpr float CONE_RAD = 20.0f * 3.14159265f / 180.0f;
constexpr float TURN_RATE = 4.0f;     // rad/s soft turn cap
constexpr float UNSEEN_DROP = 1.0f;   // s out of sight before drop
constexpr float WORLD_GRACE = 2.0f;   // s after world drop where flick may still switch (#62.1)
constexpr float FLICK_HIGH = 0.7f;    // right stick X magnitude to flick
constexpr float FLICK_LOW = 0.3f;     // right stick X magnitude to re-arm flick
constexpr float RAY_INTERVAL = 0.25f; // s between sight rays on locked target
constexpr float LEARN_HOLD = 0.5f;    // s held locked to count toward Hint 2 (twice)
constexpr float PITCH_LOW = 0.45f;    // fraction of height: belly
constexpr float PITCH_HIGH = 0.92f;   // fraction of height: head
} // namespace lock_tune

enum class AfterDrop : uint8_t { NONE, WORLD, HARD }; // LockOn.tla after_drop

struct Lock {
    story::Form who;        // LockOn.tla lock_who (0 = None)
    int8_t slot;            // LockOn.tla lock_slot (-1 = None)
    bool l1;                // LockOn.tla l1
    bool flick_armed;       // LockOn.tla flick_armed
    AfterDrop after_drop;   // LockOn.tla after_drop
    uint8_t seen_stage;     // LockOn.tla unseen (0 seen, 1 <1 s, 2 >=1 s)
    float unseen;           // seconds locked target has stayed out of sight
    float ray_wait;         // seconds until next sight ray
    float world_left;       // seconds left in after_drop == WORLD (#62.1)
    float aim_part;         // 0..1 belly to head
    float hold_learn;       // seconds held locked toward LEARN_HOLD
    bool learned_this_lock; // counts at most once per continuous lock hold
    story::Form vats_who;   // LockOn.tla vats_who captured on OpenVats (#62.3)
    bool has_target;        // eligible target inside cone (F3 Hint 2)
    bool has_second;        // second eligible target while locked (F3 Hint 3)
    bool vats_ready;        // cached aiming_could(g) (F3 Hint 4)
    uint8_t learn_pulse;    // bit 1: held 0.5 s, bit 2: switched by flick (for F3)
};

// Pure transition input matching LockOn.tla (used by lock_step and the randomized PC law test).
struct LockSlot {
    story::Form who;
    bool alive, enemy, in_reach, seen, in_cone;
    float angle; // rad from cross (for acquisition)
    float dist2; // tie-breaker
    float side;  // horizontal offset right of view / current lock (for flick)
};
struct LockIn {
    float dt;
    bool opt_lock, gun_ok, raising, reloading, alive, page, vats;
    bool l1_held;
    float stick_x;
    bool l2_pressed;
    bool load;
    const LockSlot *slots;
    int slot_count;
};

void lock_reset(Lock &);
void lock_drop_hard(Lock &, bool l1_held);
void lock_drop_load(Lock &, bool l1_held);
// Returns true if a stick flick switched the lock.
bool lock_update(Lock &, const LockIn &);
void lock_step(Game &, const Input &, float dt, bool busy, bool stands_still);

} // namespace play
