// Pure rules for faction disguises (laws 68.1 to 68.4):
// outfit activation, reputation stashing, sniffer pulse and alarm, multi-faction
// precedence, witnessed vs unseen crimes, witnessed changes, and mid-fight swaps.
// Knows no console, draws nothing, reads no file, and allocates no heap memory.
#pragma once
#include <cstdint>
#include <type_traits>

namespace play {

constexpr uint8_t SIDE_COUNT = 6;
constexpr uint32_t MAX_ACTOR_FACTIONS = 6;

constexpr float PULSE_INTERVAL_S = 1.0f;
constexpr float PULSE_DURATION_S = 5.0f;
constexpr float PULSE_RANGE_UNITS = 533.0f;
constexpr float ALARM_RANGE_UNITS = 1900.0f;

enum SideId : uint8_t {
    SIDE_NCR = 0,
    SIDE_LEGION = 1,
    SIDE_BROTHERHOOD = 2,
    SIDE_KHANS = 3,
    SIDE_POWDER = 4,
    SIDE_WHITE_GLOVE = 5,
    SIDE_NONE = 0xffu,
};

enum EquipSlot : uint8_t {
    EQUIP_BODY = 0,
    EQUIP_MASK = 1,
    EQUIP_HELMET = 2, // standalone helmets do not trigger a faction disguise (law 68.1)
};

enum DisguiseActorFlag : uint8_t {
    ACTOR_SNIFFER = 1u << 0,
    ACTOR_IGNORES_CRIME = 1u << 1,
    ACTOR_DEAD = 1u << 2,
};

enum FactionRel : uint8_t {
    REL_NEUTRAL = 0,
    REL_ENEMY = 1,
    REL_ALLY = 2,
    REL_FRIEND = 3,
};

enum CrimeKind : uint8_t {
    CRIME_KILL = 0,
    CRIME_ASSAULT = 1,
    CRIME_THEFT = 2,
    CRIME_LOCKPICK = 3,
    CRIME_PICKPOCKET = 4,
};

struct SideFactionSlot {
    uint16_t faction_id;
    uint8_t base_rel;          // FactionRel
    uint8_t is_armour_faction; // 1 = disguise armour faction for actor.side
};

struct DisguiseActor {
    uint16_t actor_id;
    uint8_t side;          // SideId or SIDE_NONE
    uint8_t flags;         // DisguiseActorFlag
    uint8_t faction_count; // <= MAX_ACTOR_FACTIONS
    uint8_t has_grudge;
    uint8_t in_combat;
    uint8_t pad;
    float pulse_timer; // > 0 means sniffer is currently stripped from armour faction
    SideFactionSlot factions[MAX_ACTOR_FACTIONS];
};

struct DisguiseState {
    uint8_t active_sides;         // bitmask (1u << SideId)
    uint8_t blown_sides;          // bitmask (1u << SideId) for witnessed crime / blow cover
    uint8_t equipped_body_side;   // SideId or SIDE_NONE
    uint8_t equipped_mask_side;   // SideId or SIDE_NONE
    uint8_t rep_stashed;          // 1 while real reputations are stashed
    uint8_t story_bos_allied_ncr; // 1 if BoS allied with NCR
    uint8_t story_khans_allied_ncr; // 1 if Great Khans allied with NCR
    uint8_t pad;
    float pulse_cooldown;
    uint16_t stashed_fame[SIDE_COUNT];
    uint16_t stashed_infamy[SIDE_COUNT];
};

struct PlayerReps {
    uint16_t fame[SIDE_COUNT];
    uint16_t infamy[SIDE_COUNT];
};

static_assert(sizeof(SideFactionSlot) == 4 && alignof(SideFactionSlot) <= 4);
static_assert(sizeof(DisguiseActor) == 36 && alignof(DisguiseActor) <= 4);
static_assert(sizeof(DisguiseState) == 36 && alignof(DisguiseState) <= 4);
static_assert(std::is_trivially_copyable_v<DisguiseActor>);
static_assert(std::is_trivially_copyable_v<DisguiseState>);

// Law 68.1: Lifecycle, outfit slots, allied armour factions, and reputation stash/restore.
void sides_init(DisguiseState &st);
bool side_has_enemy_faction(uint8_t side);
uint8_t sides_enemy_membership(const DisguiseState &st);
bool sides_is_friend_armour(const DisguiseState &st, uint8_t side);
void sides_equip(DisguiseState &st, PlayerReps &reps, uint8_t slot, uint8_t side,
                 DisguiseActor *actors, uint32_t actor_count,
                 uint8_t witness_sees_change);
void sides_unequip(DisguiseState &st, PlayerReps &reps, uint8_t slot,
                   DisguiseActor *actors, uint32_t actor_count,
                   uint8_t witness_sees_change);

// Law 68.2: Sniffer pulse, expiry, alarm range, and Wave 6D-8 multi-faction relation lookup.
void sides_tick_pulse(DisguiseState &st, float dt,
                      DisguiseActor *actors, uint32_t actor_count,
                      const float *distances, const uint8_t *has_los);
uint32_t sides_sniffer_alarm(const DisguiseState &st, const DisguiseActor &sniffer,
                             DisguiseActor *actors, uint32_t actor_count,
                             const float *distances);
uint8_t sides_eval_relation(const DisguiseState &st, const DisguiseActor &actor,
                            const uint16_t *enemy_faction_ids, uint32_t enemy_faction_count,
                            const uint16_t *ally_faction_ids, uint32_t ally_faction_count);
bool sides_actor_is_hostile(const DisguiseState &st, const DisguiseActor &actor,
                            const PlayerReps &reps, uint16_t hostile_infamy_threshold,
                            const uint16_t *enemy_faction_ids, uint32_t enemy_faction_count,
                            const uint16_t *ally_faction_ids, uint32_t ally_faction_count);

// Law 68.3: Witnessed vs unseen crimes.
void sides_record_crime(DisguiseState &st, uint8_t side, uint8_t crime_kind, uint8_t witnessed);

} // namespace play
