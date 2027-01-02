// Pure rules for encounter zones, XLCM modifiers, leveled lists, cell respawn,
// merchant restock schedules, and save/load snapshots (laws 66.1 to 66.4).
// Knows no console, draws nothing, reads no file, and allocates no heap memory.
#pragma once
#include <cstddef>
#include <cstdint>
#include <type_traits>

namespace play {

constexpr uint16_t NO_ZONE = 0xffffu;
constexpr uint16_t NO_CELL = 0xffffu;
constexpr uint16_t NO_GLOBAL = 0xffffu;

constexpr float DEFAULT_RESPAWN_HOURS = 72.0f;
constexpr int DEFAULT_MERCHANT_DAY_1 = 0;
constexpr int DEFAULT_MERCHANT_DAY_2 = 3;

constexpr uint32_t MAX_RESPAWN_ZONES = 16;
constexpr uint32_t MAX_RESPAWN_CELLS = 16;
constexpr uint32_t MAX_RESPAWN_ACTORS = 32;
constexpr uint32_t MAX_RESPAWN_CONTAINERS = 32;
constexpr uint32_t MAX_LEVELED_DEPTH = 16;
constexpr uint32_t MAX_LEVELED_PICKS = 64;

enum ZoneFlag : uint8_t {
    ZONE_NEVER_RESETS = 1u << 0,
    ZONE_MATCH_PC_BELOW_MIN = 1u << 1, // open: [hypothesis] in spec-notes
};

enum XlcmKind : uint8_t {
    XLCM_NONE = 0,
    XLCM_EASY = 1,
    XLCM_MEDIUM = 2,
    XLCM_HARD = 3,
    XLCM_BOSS = 4,
};

enum LeveledFlag : uint8_t {
    LVLF_ALL_LEVELS = 1u << 0,
    LVLF_EACH_ITEM = 1u << 1,
    LVLF_USE_ALL = 1u << 2,
};

enum CellRespawnFlag : uint8_t {
    CELL_VISITED = 1u << 0,
    CELL_PLAYER_INSIDE = 1u << 1,
    CELL_LEFT_ONCE = 1u << 2,
};

enum RespawnActorFlag : uint8_t {
    ACTOR_RESPAWN = 1u << 0,
    ACTOR_ESSENTIAL = 1u << 1,
    ACTOR_QUEST_IMPORTANT = 1u << 2,
};

enum RespawnContFlag : uint8_t {
    CONT_RESPAWNS = 1u << 0,
    CONT_PLAYER_SAFE = 1u << 1,
    CONT_MERCHANT = 1u << 2,
};

struct ZoneDef {
    uint16_t zone_id;
    int8_t min_level;
    uint8_t flags;
    int8_t owner_rank;
    uint8_t pad[3];
};

struct ZoneState {
    uint8_t level;
    uint8_t locked;
    uint8_t never_resets_override; // 0 = use def, 1 = force clear, 2 = force set
    uint8_t pad;
};

struct CellRespawn {
    uint16_t cell_id;
    uint16_t zone_idx; // NO_ZONE if unzoned
    float last_left_hour;
    float last_reset_hour;
    uint8_t flags; // CellRespawnFlag
    uint8_t pad[3];
};

struct RespawnActor {
    uint16_t actor_id;
    uint16_t cell_idx;
    uint16_t own_zone_idx; // NO_ZONE if none
    uint8_t flags;         // RespawnActorFlag
    uint8_t xlcm;          // XlcmKind
    uint8_t fixed_level;
    uint8_t alive;
    uint8_t corpse_quest_items;
    uint8_t reset_count;
};

struct RespawnContainer {
    uint16_t cont_id;
    uint16_t cell_idx;
    uint16_t own_zone_idx; // NO_ZONE if none
    uint8_t flags;         // RespawnContFlag
    uint8_t fixed_level;
    uint16_t item_count;
    int16_t last_restock_day; // -1 if never restocked
};

struct LeveledEntry {
    uint16_t item_or_list;
    uint16_t level;
    uint16_t count;
    uint8_t is_list;
    uint8_t pad;
};

struct LeveledList {
    uint16_t list_id;
    uint16_t first_entry;
    uint16_t entry_count;
    uint8_t chance_none;
    uint8_t flags; // LeveledFlag
    uint16_t global_id; // NO_GLOBAL if none
    uint8_t pad[2];
};

struct LeveledPick {
    uint16_t item_id;
    uint16_t count;
};

struct LeveledResult {
    LeveledPick picks[MAX_LEVELED_PICKS];
    uint32_t count;
    uint8_t overflow;
    uint8_t cycle_or_depth_hit;
    uint8_t pad[2];
};

struct RespawnWorld {
    ZoneDef zone_defs[MAX_RESPAWN_ZONES];
    ZoneState zone_states[MAX_RESPAWN_ZONES];
    uint32_t zone_count;
    uint16_t worldspace_zone_idx; // NO_ZONE if none
    uint16_t pad0;

    CellRespawn cells[MAX_RESPAWN_CELLS];
    uint32_t cell_count;

    RespawnActor actors[MAX_RESPAWN_ACTORS];
    uint32_t actor_count;

    RespawnContainer containers[MAX_RESPAWN_CONTAINERS];
    uint32_t container_count;

    float respawn_hours;
    float current_hour;
    int32_t restock_day_1;
    int32_t restock_day_2;
    uint8_t player_level;
    uint8_t no_lock_zone_levels;
    uint8_t pad1[2];
};

struct RespawnSnapshot {
    ZoneState zone_states[MAX_RESPAWN_ZONES];
    CellRespawn cells[MAX_RESPAWN_CELLS];
    RespawnActor actors[MAX_RESPAWN_ACTORS];
    RespawnContainer containers[MAX_RESPAWN_CONTAINERS];
    uint32_t zone_count;
    uint32_t cell_count;
    uint32_t actor_count;
    uint32_t container_count;
    float current_hour;
    uint8_t player_level;
    uint8_t no_lock_zone_levels;
    uint8_t pad[2];
};

static_assert(sizeof(ZoneDef) == 8 && alignof(ZoneDef) <= 4);
static_assert(sizeof(ZoneState) == 4 && alignof(ZoneState) <= 4);
static_assert(sizeof(CellRespawn) == 16 && alignof(CellRespawn) <= 4);
static_assert(sizeof(RespawnActor) == 12 && alignof(RespawnActor) <= 4);
static_assert(sizeof(RespawnContainer) == 12 && alignof(RespawnContainer) <= 4);
static_assert(sizeof(LeveledEntry) == 8 && alignof(LeveledEntry) <= 4);
static_assert(sizeof(LeveledList) == 12 && alignof(LeveledList) <= 4);
static_assert(sizeof(LeveledPick) == 4 && alignof(LeveledPick) <= 4);
static_assert(std::is_trivially_copyable_v<RespawnWorld>);
static_assert(std::is_trivially_copyable_v<RespawnSnapshot>);

// Law 66.1: Zone precedence and effective level calculation.
uint16_t respawn_resolve_zone(const RespawnWorld &w, uint16_t ref_zone_idx, uint16_t cell_idx);
uint8_t respawn_zone_level_on_entry(const ZoneDef &def, uint8_t player_level);
uint8_t respawn_zone_effective_level(const RespawnWorld &w, uint16_t zone_idx);
bool respawn_zone_never_resets(const RespawnWorld &w, uint16_t zone_idx);

// Law 66.2: XLCM modifiers and leveled list resolution.
uint8_t respawn_apply_xlcm(uint8_t base_level, uint8_t xlcm, uint8_t *force_all_levels);
LeveledResult respawn_resolve_leveled(const LeveledList *lists, uint32_t list_count,
                                      const LeveledEntry *entries, uint32_t entry_count,
                                      const int32_t *globals, uint32_t global_count,
                                      uint16_t root_idx, uint8_t level, uint32_t count,
                                      uint8_t force_all_levels, uint64_t seed);

// Law 66.3: Cell respawn and merchant weekday restock.
void respawn_init_world(RespawnWorld &w);
bool respawn_enter_cell(RespawnWorld &w, uint16_t cell_idx, float now_hour, uint8_t player_level,
                        uint16_t *reset_actors_out, uint16_t *reset_conts_out);
bool respawn_leave_cell(RespawnWorld &w, uint16_t cell_idx, float now_hour);
void respawn_advance_hour(RespawnWorld &w, float now_hour);
bool respawn_actor_can_reset(const RespawnActor &a);
bool respawn_container_can_reset(const RespawnContainer &c);
bool respawn_is_merchant_restock_day(int32_t day, int32_t day_1, int32_t day_2);
uint32_t respawn_restock_merchants(RespawnWorld &w, int32_t prev_day, int32_t new_day, uint16_t default_item_count);

// Law 66.4: Save/load snapshot roundtrip.
void respawn_save(const RespawnWorld &w, RespawnSnapshot &snap);
void respawn_load(RespawnWorld &w, const RespawnSnapshot &snap);

} // namespace play
