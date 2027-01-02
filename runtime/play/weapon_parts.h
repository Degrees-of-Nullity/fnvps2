// Pure rules for weapon parts (docs/weapon-parts.md, docs/invariants.md chapter 62).
// Knows no console, draws nothing, reads no file, and allocates no heap memory.
#pragma once
#include "story.h"

namespace play {

constexpr int WEAPON_MOD_SLOTS = 3;
constexpr int WEAPON_MOD_MASK_MAX = 7;
constexpr int WEAPON_QUICK_SLOTS = 5;

enum WeaponModEffect : uint8_t {
    MOD_NONE = 0,
    MOD_DAMAGE = 1,
    MOD_CLIP = 2,
    MOD_SPREAD = 3,
    MOD_WEIGHT = 4,
    MOD_CONDITION = 5,
    MOD_RATE = 6,
    MOD_ZOOM = 7,
    MOD_SPLIT_BEAM = 8,
    MOD_SILENCE = 9,
    MOD_SUPPRESSOR = 10,
    MOD_PROJECTILE_SPEED = 11,
    MOD_REGEN_SHOTS = 12,
    MOD_REGEN_SECONDS = 13,
    MOD_EQUIP_TIME = 14,
    MOD_VATS_BONUS = 15,
};

enum WeaponScopeFlag : uint8_t {
    SCOPE_HAS = 1,
    SCOPE_NIGHT_VISION = 2,
    SCOPE_FROM_MOD = 4,
};

enum WeaponModSoundMode : uint8_t {
    MOD_SOUND_PLAIN = 0,
    MOD_SOUND_MOD_NO_DIST = 1,
    MOD_SOUND_MOD_WITH_DIST = 2,
};

struct WeaponModSlot {
    story::Form item;
    uint8_t effect; // WeaponModEffect
    uint8_t pad;
    float value_a;
    float value_b;
    uint32_t item_value;
};
static_assert(sizeof(WeaponModSlot) == 16 && alignof(WeaponModSlot) <= 4);

struct WeaponModDef {
    story::Form weapon;
    uint8_t scope_flags; // WeaponScopeFlag
    uint8_t pad;
    WeaponModSlot slot[WEAPON_MOD_SLOTS];
    uint8_t has_mod_sound;
    uint8_t has_mod_dist_sound;
    uint8_t has_mod_reload;
    uint8_t pad2;
};
static_assert(sizeof(WeaponModDef) == 56 && alignof(WeaponModDef) <= 4);

struct WeaponBaseStats {
    float damage;
    float min_spread;
    float weight;
    float max_condition;
    float fire_rate;
    float sight_fov;
    float projectile_speed;
    float regen_seconds; // > 0 means recharging weapon
    uint16_t clip_size;
    uint16_t base_sound; // story::WeaponSound
    uint8_t pellets;
    uint8_t hitscan;
    uint8_t pad[2];
};
static_assert(sizeof(WeaponBaseStats) == 40 && alignof(WeaponBaseStats) <= 4);

struct WeaponModResult {
    float damage;
    float min_spread;
    float weight;
    float max_condition;
    float fire_rate;
    float sight_fov;
    float projectile_speed;
    float regen_seconds;
    uint16_t clip_size;
    uint16_t sound; // story::WeaponSound
    uint8_t pellets;
    uint8_t sound_mode; // WeaponModSoundMode
    uint8_t reload_anim_mod;
    uint8_t scoped;
    uint8_t regen_every_4th;
    uint8_t valid_mask;
    uint8_t pad[2];
};
static_assert(sizeof(WeaponModResult) == 44 && alignof(WeaponModResult) <= 4);

struct WeaponBagRow {
    story::Form item;
    uint16_t count;
    uint8_t mods;
    uint8_t worn;
    uint16_t cond_q;
};
static_assert(sizeof(WeaponBagRow) == 8 && alignof(WeaponBagRow) <= 4);

struct WeaponModPreview {
    WeaponModResult before;
    WeaponModResult after;
    uint32_t value_before;
    uint32_t value_after;
    uint8_t slot_index;
    uint8_t effect;
    uint8_t new_mask;
    uint8_t ok;
};
static_assert(sizeof(WeaponModPreview) == 100 && alignof(WeaponModPreview) <= 4);

struct WeaponMendChoice {
    int32_t donor_row;
    uint8_t loses_mods;
    uint8_t loses_hand;
    uint8_t pad[2];
};
static_assert(sizeof(WeaponMendChoice) == 8 && alignof(WeaponMendChoice) <= 4);

struct WeaponBag {
    WeaponBagRow *rows;
    uint16_t count;
    uint16_t capacity;
};

struct WeaponQuick {
    story::Form weapon[WEAPON_QUICK_SLOTS];
    uint8_t mods[WEAPON_QUICK_SLOTS];
    uint8_t last;
};
static_assert(sizeof(WeaponQuick) == 16 && alignof(WeaponQuick) <= 4);

// 62.1: mask validity and slot matching.
bool weapon_mod_mask_valid(int mods);
int weapon_mod_slot_for(const WeaponModDef &def, story::Form part);
bool weapon_mod_fits(const WeaponModDef &def, int mods, story::Form part);

// 62.2: apply all attached effects in additive-then-multiplicative order.
WeaponModResult weapon_parts_apply(const WeaponBaseStats &base, const WeaponModDef &def, int mods);

// 62.3: reduced weight (>= 0) and condition-adjusted weapon value + full attached mod values.
float weapon_parts_weight(float base_weight, const WeaponModDef &def, int mods);
uint32_t weapon_parts_value(uint32_t base_value_at_cond, const WeaponModDef &def, int mods);

// 62.4: scope night vision and sway radius (degrees).
bool weapon_parts_night_vision(const WeaponModDef &def, int mods, bool is_interior, bool is_night);
float weapon_parts_scope_sway_radius(float player_spread, bool is_attacking);

// 62.5: preview what attaching a part changes before doing it (attaching cannot be undone).
WeaponModPreview weapon_parts_preview(const WeaponBaseStats &base, uint32_t base_value_at_cond, const WeaponModDef &def, int mods, story::Form part);

// 62.5, 62.6: pure bag and quick-slot operations.
bool weapon_bag_same_row(const WeaponBagRow &a, const WeaponBagRow &b, bool is_weapon);
int weapon_bag_find(const WeaponBag &bag, story::Form item, uint8_t mods, uint16_t cond_q, bool is_weapon);
bool weapon_bag_attach(WeaponBag &bag, const WeaponModDef &def, int weapon_row, int part_row, int *out_weapon_row);
WeaponMendChoice weapon_bag_pick_mend_donor(const WeaponBag &bag, int target_row);
bool weapon_bag_mend(WeaponBag &bag, int target_row, int donor_row, uint16_t repaired_cond_q, bool confirm_lose_mods, bool confirm_lose_hand, int *out_target_row);
int weapon_quick_pick(const WeaponQuick &q, story::Form weapon, int mods);
bool weapon_quick_on_mod_change(WeaponQuick &q, story::Form weapon, int old_mods, int new_mods);

} // namespace play
