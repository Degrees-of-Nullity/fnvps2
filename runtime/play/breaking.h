// Pure rules for destructible objects, damage stages, Cap Damage, burning self-damage,
// FIFO blast chains, once-only firing termination, and save/load snapshots (laws 68.7 to 68.10).
// Knows no console, draws nothing, reads no file, and allocates no heap memory.
#pragma once
#include <cstdint>
#include <type_traits>

namespace play {

constexpr uint32_t MAX_BREAK_OBJECTS = 32;
constexpr uint32_t MAX_STAGES_PER_OBJ = 8;
constexpr uint32_t MAX_BLAST_QUEUE = 64;

enum DestrStageFlag : uint8_t {
    STAGE_CAP_DAMAGE = 1u << 0,
    STAGE_DISABLE = 1u << 1,
    STAGE_DESTROY = 1u << 2,
};

struct DestrStage {
    uint8_t health_pct;      // 0..100
    uint8_t damage_stage;    // 0..8 model damage stage
    uint8_t flags;           // DestrStageFlag
    uint8_t pad;
    uint16_t model_id;       // DMDL replacement model id; 0 = keep previous
    uint16_t pad2;
    float self_damage_per_s; // burning self-damage per second
    float blast_damage;      // 0 = no explosion
    float blast_radius;
};

struct BreakObject {
    uint16_t obj_id;
    uint8_t stage_count;        // 0 = non-destructible
    uint8_t fired_mask;         // bit i set when stage i has fired (law 68.9)
    int8_t current_stage;       // -1 = undamaged or non-destructible
    uint8_t model_damage_stage; // 0..8
    uint8_t destroyed;
    uint8_t disabled;
    uint16_t active_model_id;
    uint16_t pad;
    float max_health;
    float damage;
    float pos_x;
    float pos_y;
    float pos_z;
};

struct BlastEvent {
    uint16_t emitter_idx;
    uint16_t pad;
    float damage;
    float radius;
};

struct BreakWorld {
    BreakObject objects[MAX_BREAK_OBJECTS];
    DestrStage stages[MAX_BREAK_OBJECTS][MAX_STAGES_PER_OBJ];
    uint32_t object_count;
    uint32_t total_blasts_fired;
    uint32_t last_order[MAX_BREAK_OBJECTS]; // ascending order log of objects fired in last call
    uint32_t last_order_count;
};

struct BreakSnapshot {
    BreakObject objects[MAX_BREAK_OBJECTS];
    uint32_t object_count;
    uint32_t total_blasts_fired;
};

static_assert(sizeof(DestrStage) == 20 && alignof(DestrStage) <= 4);
static_assert(sizeof(BreakObject) == 32 && alignof(BreakObject) <= 4);
static_assert(sizeof(BlastEvent) == 12 && alignof(BlastEvent) <= 4);
static_assert(std::is_trivially_copyable_v<BreakWorld>);
static_assert(std::is_trivially_copyable_v<BreakSnapshot>);

void break_init(BreakWorld &w);
// Law 68.7: Threshold helper max_health * (100 - health_pct) / 100.
float break_stage_threshold(float max_health, uint8_t health_pct);
// Law 68.7, 68.8 & 68.9: Apply external hit and drain resulting FIFO blast chain. Returns blasts fired.
uint32_t break_damage_object(BreakWorld &w, uint16_t obj_idx, float amount);
// Law 68.7, 68.8 & 68.9: Tick burning self-damage in ascending index order and drain FIFO blast chain.
uint32_t break_tick(BreakWorld &w, float dt);
// Law 68.7: ClearDestruction resets an object back to intact.
void break_clear_destruction(BreakWorld &w, uint16_t obj_idx);
// Law 68.10: Save/load snapshot preserving fired_mask and blast counts.
void break_save(const BreakWorld &w, BreakSnapshot &snap);
void break_load(BreakWorld &w, const BreakSnapshot &snap);

} // namespace play
