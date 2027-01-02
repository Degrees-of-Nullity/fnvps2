// Pure rules for combat door pursuit (laws 66.5 to 66.8):
// eligibility, timing, side-stepped arrival placement, cancellation,
// exactly-one-room partition invariant, and save/load snapshot.
// Knows no console, draws nothing, reads no file, and allocates no heap memory.
#pragma once
#include <cstdint>
#include <type_traits>

namespace play {

constexpr float DOOR_PURSUIT_SEARCH_DIST = 1536.0f; // fCombatSearchCheckDoorDistance (open)
constexpr float DOOR_PURSUIT_DELAY_S = 1.7f;
constexpr float DOOR_PURSUIT_REACH_U = 128.0f;
constexpr float DOOR_PURSUIT_RUN_SPEED = 300.0f;
constexpr float DOOR_PURSUIT_COOLDOWN_S = 3.0f;
constexpr float DOOR_PURSUIT_APART_U = 64.0f;
constexpr uint32_t MAX_ARRIVAL_PROBES = 16;

constexpr uint32_t MAX_PURSUIT_DOORS = 16;
constexpr uint32_t MAX_PURSUIT_ACTORS = 32;
constexpr uint32_t MAX_PENDING_PURSUITS = 16;

enum PursuitActorFlag : uint8_t {
    PA_ALIVE = 1u << 0,
    PA_ENABLED = 1u << 1,
    PA_IN_COMBAT = 1u << 2,
    PA_TARGET_PLAYER = 1u << 3,
    PA_DETECTED_PLAYER = 1u << 4,
    PA_RESTRAINED = 1u << 5,
    PA_FLEEING = 1u << 6,
    PA_TEAMMATE = 1u << 7,
};

enum PursuitActorFlag2 : uint8_t {
    PA2_CANT_OPEN_DOORS = 1u << 0,
    PA2_GUARD_CONTINUE = 1u << 1,
    PA2_HAS_DOOR_KEY = 1u << 2,
    PA2_CLEARED_ORIGIN_FOES = 1u << 3,
};

struct PursuitDoor {
    uint16_t door_id;
    uint16_t origin_room;
    uint16_t dest_room;
    uint8_t locked;
    uint8_t pad;
    float origin_x;
    float origin_y;
    float dest_x;
    float dest_y;
    float dest_z;
    float dest_yaw;
};

struct PursuitActor {
    uint16_t actor_id;
    uint16_t room_id; // scalar room id: enforces exactly-one-room partition (law 66.8)
    uint8_t flags;    // PursuitActorFlag
    uint8_t flags2;   // PursuitActorFlag2
    uint8_t pad[2];
    float pos_x;
    float pos_y;
    float pos_z;
    float last_crossed_time; // -1000.0f if never crossed
    float dist_to_door;
};

struct PendingPursuit {
    uint16_t actor_idx;
    uint16_t door_idx;
    uint16_t origin_room;
    uint16_t dest_room;
    uint8_t active;
    uint8_t reached_door;
    uint8_t pad[2];
    float cross_time;
    float max_due_time;
};

struct PursuitWorld {
    PursuitDoor doors[MAX_PURSUIT_DOORS];
    uint32_t door_count;
    PursuitActor actors[MAX_PURSUIT_ACTORS];
    uint32_t actor_count;
    PendingPursuit pending[MAX_PENDING_PURSUITS];
    uint32_t pending_count;
    uint16_t player_room;
    uint16_t pad;
    float now_s;
};

struct PursuitSnapshot {
    PursuitDoor doors[MAX_PURSUIT_DOORS];
    uint32_t door_count;
    PursuitActor actors[MAX_PURSUIT_ACTORS];
    uint32_t actor_count;
    PendingPursuit pending[MAX_PENDING_PURSUITS];
    uint32_t pending_count;
    uint16_t player_room;
    uint16_t pad;
    float now_s;
};

static_assert(sizeof(PursuitDoor) == 32 && alignof(PursuitDoor) <= 4);
static_assert(sizeof(PursuitActor) == 28 && alignof(PursuitActor) <= 4);
static_assert(sizeof(PendingPursuit) == 20 && alignof(PendingPursuit) <= 4);
static_assert(std::is_trivially_copyable_v<PursuitWorld>);
static_assert(std::is_trivially_copyable_v<PursuitSnapshot>);

void pursuit_init(PursuitWorld &w);
// Law 66.5: Check eligibility and note pursuers when player crosses a load door.
bool pursuit_is_eligible(const PursuitWorld &w, const PursuitActor &a, const PursuitDoor &d);
uint32_t pursuit_player_cross_door(PursuitWorld &w, uint16_t door_idx, float now_s);
void pursuit_player_set_room(PursuitWorld &w, uint16_t new_room, float now_s);
// Law 66.6 & 66.7: Advance clock, cancel invalid pursuits, move ready pursuers without stacking.
uint32_t pursuit_step(PursuitWorld &w, float now_s);
// Law 66.8: Save/load snapshot roundtrip.
void pursuit_save(const PursuitWorld &w, PursuitSnapshot &snap);
void pursuit_load(PursuitWorld &w, const PursuitSnapshot &snap);

} // namespace play
