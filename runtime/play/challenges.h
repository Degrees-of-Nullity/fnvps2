// Pure rules for challenges (docs/challenges.md, docs/invariants.md chapter 63).
// Knows no console, draws nothing, reads no file, and allocates no heap memory.
#pragma once
#include "story.h"

namespace play {

constexpr int CHALLENGE_TYPES = 14;
constexpr int CHALLENGE_NOTICE_MAX = 8;
constexpr uint32_t CHALLENGE_COMBAT_COOLDOWN_MS = 2500u;
constexpr uint16_t CHALLENGE_STAT_COMPLETED = 27u;
constexpr uint8_t CHALLENGE_NO_CREATURE = 255u;
constexpr uint8_t CHALLENGE_NO_ANIM = 255u;

enum ChallengeType : uint8_t {
    CHAL_KILL_LIST = 0,
    CHAL_KILL_FORM = 1,
    CHAL_KILL_CATEGORY = 2,
    CHAL_HIT_ENEMY = 3,
    CHAL_DISCOVER_MARKER = 4,
    CHAL_USE_ITEM = 5,
    CHAL_ACQUIRE_ITEM = 6,
    CHAL_USE_SKILL = 7, // unused no-op
    CHAL_DO_DAMAGE = 8,
    CHAL_USE_ITEM_LIST = 9,
    CHAL_ACQUIRE_ITEM_LIST = 10,
    CHAL_MISC_STAT = 11,
    CHAL_CRAFT_INGREDIENT = 12,
    CHAL_SCRIPTED = 13,
};

enum ChallengeFlag : uint8_t {
    CHAL_START_DISABLED = 1,
    CHAL_RECURRING = 2,
    CHAL_SHOW_ZERO = 4,
};

enum ChallengeStateFlag : uint8_t {
    CHAL_STATE_UNLOCKED = 1,
    CHAL_STATE_COMPLETED = 2,
    CHAL_STATE_NO_RECURRING = 4,
};

enum ChallengeHitKind : uint8_t {
    CHAL_HIT_DAMAGE = 0,
    CHAL_HIT_CRIT = 1,
    CHAL_HIT_KNOCKDOWN = 2,
    CHAL_HIT_CRIPPLE = 3,
};

enum ChallengeNoticeKind : uint8_t {
    CHAL_NOTICE_NONE = 0,
    CHAL_NOTICE_PROGRESS = 1,
    CHAL_NOTICE_COMPLETED = 2,
};

struct ChallengeDef {
    story::Form form;
    story::Form form1;       // SNAM
    story::Form form2;       // XNAM
    uint16_t reward_script;  // 0: none
    uint32_t threshold;      // 0 completes at 1
    uint32_t interval;       // 0: no progress notices
    uint16_t value1;         // body part (3, 8) or misc stat code (11)
    uint16_t value2;         // skill (0, 1, 8), creature_type+1 (2), hit_kind (3)
    uint16_t value3;         // weapon_anim+1 (0: any)
    uint8_t type;            // ChallengeType
    uint8_t flags;           // ChallengeFlag
};
static_assert(sizeof(ChallengeDef) == 24 && alignof(ChallengeDef) <= 4);

struct ChallengeState {
    uint32_t progress;
    uint16_t frac_milli;     // thousandths of a damage point (0..999)
    uint16_t times_completed;
    uint8_t state_flags;     // ChallengeStateFlag
    uint8_t pending_rewards;
    uint8_t pad[2];
};
static_assert(sizeof(ChallengeState) == 12 && alignof(ChallengeState) <= 4);

struct ChallengeNotice {
    story::Form form;
    uint8_t kind;            // ChallengeNoticeKind
    uint8_t pad;
    uint32_t progress;
    uint32_t threshold;
};
static_assert(sizeof(ChallengeNotice) == 12 && alignof(ChallengeNotice) <= 4);

struct ChallengeReward {
    story::Form challenge;
    uint16_t reward_script;
    uint16_t times_completed;
    uint8_t valid;
    uint8_t pad;
};
static_assert(sizeof(ChallengeReward) == 8 && alignof(ChallengeReward) <= 4);

using ChallengeListHas = bool (*)(const void *ctx, story::Form list, story::Form member);

struct ChallengeTable {
    const ChallengeDef *defs;
    uint16_t count;
    uint16_t bucket_start[CHALLENGE_TYPES + 1];
};

struct ChallengeTracker {
    ChallengeState *states;
    uint16_t count;
    uint8_t notice_count;
    uint8_t has_last_combat_notice;
    uint32_t last_combat_notice_ms;
    ChallengeNotice notices[CHALLENGE_NOTICE_MAX];
    ChallengeListHas list_has;
    const void *list_ctx;
    uint32_t inspected; // diagnostic counter for bucketed lookup verification (law 63.6)
};

struct ChallengeKillEvent {
    uint8_t by_player;
    uint8_t victim_is_player;
    uint8_t creature_type; // CHALLENGE_NO_CREATURE if not a creature
    uint8_t weapon_anim;   // CHALLENGE_NO_ANIM if none/fists fallback handled by caller
    uint16_t weapon_skill; // 0 if unknown
    story::Form victim_ref;
    story::Form victim_base;
    story::Form weapon_form;
};

struct ChallengeHitEvent {
    uint8_t by_player;
    uint8_t victim_is_player;
    uint8_t hit_kind;      // ChallengeHitKind
    uint8_t body_part;     // 1..6; 0 unknown
    uint16_t weapon_skill;
    uint8_t weapon_anim;
    uint8_t pad;
    story::Form victim_ref;
    story::Form victim_base;
    story::Form weapon_form;
    float damage;
};

// 63.6: validate sorted defs and bucket_start[0..14].
bool challenge_table_valid(const ChallengeTable &table);

// 63.2: lock state and control operations.
bool challenge_is_locked(const ChallengeDef &def, const ChallengeState &state);
bool challenge_unlock(const ChallengeTable &table, ChallengeTracker &tr, story::Form form);
bool challenge_remove_recurring(const ChallengeTable &table, ChallengeTracker &tr, story::Form form);

// 63.1, 63.2, 63.5, 63.6: event entry points (inspect only matching buckets).
void challenge_on_kill(const ChallengeTable &table, ChallengeTracker &tr, const ChallengeKillEvent &ev);
void challenge_on_hit(const ChallengeTable &table, ChallengeTracker &tr, const ChallengeHitEvent &ev);
void challenge_on_discover(const ChallengeTable &table, ChallengeTracker &tr, story::Form marker);
void challenge_on_use_item(const ChallengeTable &table, ChallengeTracker &tr, story::Form item, bool by_player);
void challenge_on_acquire_item(const ChallengeTable &table, ChallengeTracker &tr, story::Form item, uint32_t amount, bool by_player);
void challenge_on_misc_stat(const ChallengeTable &table, ChallengeTracker &tr, uint16_t stat_code, uint32_t amount);
void challenge_on_craft(const ChallengeTable &table, ChallengeTracker &tr, story::Form ingredient, uint32_t amount);
bool challenge_on_scripted(const ChallengeTable &table, ChallengeTracker &tr, story::Form form);

// 63.3: throttled notification draining (suppresses progress & throttles completions in combat).
bool challenge_pop_notice(ChallengeTracker &tr, bool in_combat, uint32_t now_ms, ChallengeNotice *out);

// 63.4: deferred single-delivery reward draining (only while player is alive).
ChallengeReward challenge_pop_reward(const ChallengeTable &table, ChallengeTracker &tr, bool player_alive);

} // namespace play
