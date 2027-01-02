#include "weapon_parts.h"
#include <math.h>
#include <stdint.h>

namespace play {
namespace {

constexpr float MAX_STAT = 1e9f;
constexpr float SPLIT_BEAM_DAMAGE_MULT = 1.30f;
constexpr float SCOPE_SWAY_DEG_PER_SPREAD = 5.955f;
constexpr float SCOPE_WOBBLE_MULT = 1.0f;
constexpr float NON_ATTACK_WOBBLE_MULT = 0.5f;
constexpr float REGEN_SECONDS_MIN = 0.1f;

float finite_clamp(float v, float lo, float hi) {
    if (!isfinite(v)) return (v > 0.0f) ? hi : lo;
    return v < lo ? lo : v > hi ? hi : v;
}

float finite_or(float v, float fallback) { return isfinite(v) ? v : fallback; }

uint64_t splitmix64(uint64_t &state) {
    state += 0x9e3779b97f4a7c15ULL;
    uint64_t z = state;
    z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9ULL;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebULL;
    return z ^ (z >> 31);
}

void remove_row(WeaponBag &bag, int idx, int *track_a, int *track_b) {
    for (int i = idx + 1; i < int(bag.count); ++i) bag.rows[i - 1] = bag.rows[i];
    --bag.count;
    if (track_a && *track_a > idx) --(*track_a);
    if (track_b && *track_b > idx) --(*track_b);
}

} // namespace

// 62.1: masks must lie strictly in 0..=7; no silent & 7 truncation.
bool weapon_mod_mask_valid(int mods) { return mods >= 0 && mods <= WEAPON_MOD_MASK_MAX; }

int weapon_mod_slot_for(const WeaponModDef &def, story::Form part) {
    if (!part) return -1;
    for (int i = 0; i < WEAPON_MOD_SLOTS; ++i) {
        if (def.slot[i].item == part) return i;
    }
    return -1;
}

bool weapon_mod_fits(const WeaponModDef &def, int mods, story::Form part) {
    if (!weapon_mod_mask_valid(mods)) return false;
    const int s = weapon_mod_slot_for(def, part);
    return s >= 0 && (mods & (1 << s)) == 0;
}

// 62.2: two-pass additive-then-multiplicative reckoning with finite clamping.
WeaponModResult weapon_parts_apply(const WeaponBaseStats &base, const WeaponModDef &def, int mods) {
    const bool valid = weapon_mod_mask_valid(mods);
    const uint8_t mask = valid ? uint8_t(mods) : uint8_t(0);

    float damage = finite_clamp(base.damage, 0.0f, MAX_STAT);
    double clip = double(base.clip_size);
    float spread = finite_clamp(base.min_spread, 0.0f, MAX_STAT);
    float weight = finite_clamp(base.weight, 0.0f, MAX_STAT);
    float max_cond = finite_clamp(base.max_condition, 0.0f, MAX_STAT);
    float fire_rate = finite_clamp(base.fire_rate, 0.0f, MAX_STAT);
    float sight_fov = finite_clamp(base.sight_fov, 1.0f, MAX_STAT);
    float proj_speed = finite_clamp(base.projectile_speed, 0.0f, MAX_STAT);
    const bool recharging = isfinite(base.regen_seconds) && base.regen_seconds > 0.0f;
    float regen = recharging ? finite_clamp(base.regen_seconds, REGEN_SECONDS_MIN, MAX_STAT) : 0.0f;
    float pellets = float(base.pellets > 0 ? base.pellets : 1);

    bool has_clip = false;
    bool has_zoom = false;
    bool has_silence = false;
    bool has_suppressor = false;
    bool has_regen_shots = false;

    // Pass 1: additive adjustments and flags.
    for (int i = 0; i < WEAPON_MOD_SLOTS; ++i) {
        if ((mask & (1u << i)) == 0) continue;
        const WeaponModSlot &s = def.slot[i];
        if (!s.item) continue;
        const float a = finite_or(s.value_a, 0.0f);
        switch (s.effect) {
        case MOD_DAMAGE: damage += a; break;
        case MOD_CLIP:
            clip += double(a);
            has_clip = true;
            break;
        case MOD_SPREAD: spread -= a; break;
        case MOD_WEIGHT: weight -= a; break;
        case MOD_CONDITION: max_cond += a; break;
        case MOD_ZOOM:
            sight_fov -= a;
            has_zoom = true;
            break;
        case MOD_SPLIT_BEAM: pellets += a; break;
        case MOD_SILENCE: has_silence = true; break;
        case MOD_SUPPRESSOR: has_suppressor = true; break;
        case MOD_REGEN_SHOTS: has_regen_shots = true; break;
        case MOD_REGEN_SECONDS:
            if (recharging) regen += a;
            break;
        case MOD_RATE:
        case MOD_PROJECTILE_SPEED:
        case MOD_EQUIP_TIME: // no-op
        case MOD_VATS_BONUS: // no-op
        case MOD_NONE:
        default: break;
        }
    }

    // Pass 2: multiplicative adjustments (after all additive bonuses).
    for (int i = 0; i < WEAPON_MOD_SLOTS; ++i) {
        if ((mask & (1u << i)) == 0) continue;
        const WeaponModSlot &s = def.slot[i];
        if (!s.item) continue;
        switch (s.effect) {
        case MOD_RATE:
            if (isfinite(s.value_a)) {
                const float mult = 1.0f + s.value_a;
                fire_rate *= (mult > 0.0f ? mult : 0.0f);
            }
            break;
        case MOD_PROJECTILE_SPEED:
            if (!base.hitscan && isfinite(s.value_a)) {
                proj_speed *= (s.value_a > 0.0f ? s.value_a : 0.0f);
            }
            break;
        case MOD_SPLIT_BEAM:
            damage *= SPLIT_BEAM_DAMAGE_MULT;
            if (isfinite(s.value_b) && s.value_b != 0.0f) {
                spread *= (s.value_b > 0.0f ? s.value_b : 0.0f);
            }
            break;
        default: break;
        }
    }

    const uint16_t sound = has_silence      ? uint16_t(story::SOUND_SILENT)
                           : has_suppressor ? uint16_t(story::SOUND_NORMAL)
                                            : base.base_sound;
    uint8_t sound_mode = MOD_SOUND_PLAIN;
    if ((has_silence || has_suppressor) && def.has_mod_sound) {
        sound_mode = def.has_mod_dist_sound ? MOD_SOUND_MOD_WITH_DIST : MOD_SOUND_MOD_NO_DIST;
    }
    const bool scoped = (def.scope_flags & SCOPE_HAS) != 0 && ((def.scope_flags & SCOPE_FROM_MOD) == 0 || has_zoom);

    WeaponModResult out{};
    out.damage = finite_clamp(damage, 0.0f, MAX_STAT);
    out.min_spread = finite_clamp(spread, 0.0f, MAX_STAT);
    out.weight = finite_clamp(weight, 0.0f, MAX_STAT);
    out.max_condition = finite_clamp(max_cond, 0.0f, MAX_STAT);
    out.fire_rate = finite_clamp(fire_rate, 0.0f, MAX_STAT);
    out.sight_fov = finite_clamp(sight_fov, 1.0f, MAX_STAT);
    out.projectile_speed = finite_clamp(proj_speed, 0.0f, MAX_STAT);
    out.regen_seconds = recharging ? finite_clamp(regen, REGEN_SECONDS_MIN, MAX_STAT) : 0.0f;
    if (!isfinite(clip) || clip < 0.0) out.clip_size = 0;
    else if (clip > 65535.0) out.clip_size = 65535;
    else out.clip_size = uint16_t(clip);
    out.sound = sound;
    out.pellets = uint8_t(finite_clamp(pellets, 1.0f, 255.0f));
    out.sound_mode = sound_mode;
    out.reload_anim_mod = (has_clip && def.has_mod_reload) ? 1 : 0;
    out.scoped = scoped ? 1 : 0;
    out.regen_every_4th = has_regen_shots ? 1 : 0;
    out.valid_mask = valid ? 1 : 0;
    return out;
}

// 62.3: carried weight after MOD_WEIGHT reductions, clamped >= 0.
float weapon_parts_weight(float base_weight, const WeaponModDef &def, int mods) {
    float weight = finite_clamp(base_weight, 0.0f, MAX_STAT);
    if (!weapon_mod_mask_valid(mods)) return weight;
    for (int i = 0; i < WEAPON_MOD_SLOTS; ++i) {
        if ((mods & (1 << i)) == 0) continue;
        const WeaponModSlot &s = def.slot[i];
        if (s.item && s.effect == MOD_WEIGHT) weight -= finite_or(s.value_a, 0.0f);
    }
    return finite_clamp(weight, 0.0f, MAX_STAT);
}

// 62.3: condition-adjusted base value + full attached mod values, saturating at UINT32_MAX.
uint32_t weapon_parts_value(uint32_t base_value_at_cond, const WeaponModDef &def, int mods) {
    if (!weapon_mod_mask_valid(mods)) return base_value_at_cond;
    uint64_t total = uint64_t(base_value_at_cond);
    for (int i = 0; i < WEAPON_MOD_SLOTS; ++i) {
        if ((mods & (1 << i)) == 0) continue;
        if (def.slot[i].item) total += uint64_t(def.slot[i].item_value);
    }
    return total > UINT32_MAX ? UINT32_MAX : uint32_t(total);
}

// 62.4: night vision requires active scope, SCOPE_NIGHT_VISION, and interior or night.
bool weapon_parts_night_vision(const WeaponModDef &def, int mods, bool is_interior, bool is_night) {
    if (!weapon_mod_mask_valid(mods)) return false;
    if ((def.scope_flags & SCOPE_HAS) == 0 || (def.scope_flags & SCOPE_NIGHT_VISION) == 0) return false;
    if (!is_interior && !is_night) return false;
    if ((def.scope_flags & SCOPE_FROM_MOD) == 0) return true;
    for (int i = 0; i < WEAPON_MOD_SLOTS; ++i) {
        if ((mods & (1 << i)) != 0 && def.slot[i].item && def.slot[i].effect == MOD_ZOOM) return true;
    }
    return false;
}

// 62.4: scope sway radius in degrees.
float weapon_parts_scope_sway_radius(float player_spread, bool is_attacking) {
    const float spread = finite_clamp(player_spread, 0.0f, MAX_STAT);
    const float mult = is_attacking ? 1.0f : NON_ATTACK_WOBBLE_MULT;
    return 0.5f * spread * SCOPE_SWAY_DEG_PER_SPREAD * SCOPE_WOBBLE_MULT * mult;
}

// 62.7: optional deterministic NPC random weapon mods (off by default).
uint8_t weapon_parts_npc_roll(bool enabled, uint8_t level, uint8_t available_mask, uint8_t current_mods, uint32_t seed) {
    if (!enabled || current_mods != 0) return current_mods;
    const uint8_t avail = uint8_t(available_mask & WEAPON_MOD_MASK_MAX);
    if (!avail) return 0;

    uint8_t bits[WEAPON_MOD_SLOTS] = {};
    int n = 0;
    for (int i = 0; i < WEAPON_MOD_SLOTS; ++i) {
        if (avail & (1u << i)) bits[n++] = uint8_t(1u << i);
    }

    const uint32_t eff_level = level < 1 ? 1u : uint32_t(level);
    uint32_t chance = eff_level * 2u;
    if (chance < 10u) chance = 10u;
    if (chance > 60u) chance = 60u;

    uint64_t rng = uint64_t(seed) ^ (uint64_t(level) << 32) ^ (uint64_t(avail) << 40) ^ 0x517cc1b727220a95ULL;
    if (uint32_t(splitmix64(rng) % 100u) >= chance) return 0;

    int pick = 1;
    const uint32_t r = uint32_t(splitmix64(rng) % 100u);
    if (n == 2) pick = (r < 80u) ? 1 : 2;
    else if (n == 3) pick = (r < 75u) ? 1 : (r < 95u) ? 2 : 3;

    // Fisher-Yates shuffle over available slot bits.
    for (int i = n - 1; i > 0; --i) {
        const int j = int(splitmix64(rng) % uint64_t(i + 1));
        const uint8_t tmp = bits[i];
        bits[i] = bits[j];
        bits[j] = tmp;
    }

    uint8_t out = 0;
    for (int i = 0; i < pick; ++i) out |= bits[i];
    return out;
}

// 62.6: bag rows for weapons are keyed by (Form, mods, cond_q); non-weapons by Form.
bool weapon_bag_same_row(const WeaponBagRow &a, const WeaponBagRow &b, bool is_weapon) {
    if (a.item != b.item) return false;
    return is_weapon ? (a.mods == b.mods && a.cond_q == b.cond_q) : true;
}

int weapon_bag_find(const WeaponBag &bag, story::Form item, uint8_t mods, uint16_t cond_q, bool is_weapon) {
    if (!bag.rows || (is_weapon && !weapon_mod_mask_valid(mods))) return -1;
    const WeaponBagRow key{item, 0, is_weapon ? mods : uint8_t(0), 0, is_weapon ? cond_q : uint16_t(0)};
    for (int i = 0; i < int(bag.count); ++i) {
        if (bag.rows[i].count > 0 && weapon_bag_same_row(bag.rows[i], key, is_weapon)) return i;
    }
    return -1;
}

// 62.5: attach consumes 1 unit of the matching part and sets the slot bit atomically.
bool weapon_bag_attach(WeaponBag &bag, const WeaponModDef &def, int weapon_row, int part_row, int *out_weapon_row) {
    if (!bag.rows || bag.count > bag.capacity) return false;
    if (weapon_row < 0 || weapon_row >= int(bag.count) || part_row < 0 || part_row >= int(bag.count) || weapon_row == part_row) return false;

    const WeaponBagRow w = bag.rows[weapon_row];
    const WeaponBagRow p = bag.rows[part_row];
    if (w.item != def.weapon || w.count == 0 || p.count == 0 || !weapon_mod_mask_valid(w.mods)) return false;

    const int slot = weapon_mod_slot_for(def, p.item);
    if (slot < 0) return false;
    const uint8_t bit = uint8_t(1u << slot);
    if ((w.mods & bit) != 0) return false;

    const uint8_t new_mods = uint8_t(w.mods | bit);
    int merge_idx = weapon_bag_find(bag, def.weapon, new_mods, w.cond_q, true);
    if (merge_idx >= 0 && bag.rows[merge_idx].count == UINT16_MAX) return false;

    const bool part_gone = (p.count == 1);
    const bool weap_single = (w.count == 1);
    int row_delta = part_gone ? -1 : 0;
    if (weap_single) {
        if (merge_idx >= 0) --row_delta;
    } else if (merge_idx < 0) {
        ++row_delta;
    }
    if (int(bag.count) + row_delta > int(bag.capacity)) return false;

    int out_idx = -1;
    bool remove_w = false;
    if (weap_single) {
        if (merge_idx >= 0) {
            ++bag.rows[merge_idx].count;
            if (w.worn) bag.rows[merge_idx].worn = 1;
            out_idx = merge_idx;
            remove_w = true;
        } else {
            bag.rows[weapon_row].mods = new_mods;
            out_idx = weapon_row;
        }
    } else {
        --bag.rows[weapon_row].count;
        if (merge_idx >= 0) {
            ++bag.rows[merge_idx].count;
            out_idx = merge_idx;
        }
    }

    --bag.rows[part_row].count;
    if (part_gone) {
        remove_row(bag, part_row, &weapon_row, &out_idx);
    }
    if (remove_w) {
        remove_row(bag, weapon_row, &out_idx, nullptr);
    }
    if (out_idx < 0) {
        bag.rows[bag.count] = WeaponBagRow{def.weapon, 1, new_mods, 0, w.cond_q};
        out_idx = int(bag.count++);
    }
    if (out_weapon_row) *out_weapon_row = out_idx;
    return true;
}

// 62.5: detach is gated by allow_detach and refused atomically if bag lacks room.
bool weapon_bag_detach(WeaponBag &bag, const WeaponModDef &def, int weapon_row, int slot_index, int *out_weapon_row) {
    if (!bag.allow_detach || !bag.rows || bag.count > bag.capacity) return false;
    if (weapon_row < 0 || weapon_row >= int(bag.count)) return false;
    if (slot_index < 0 || slot_index >= WEAPON_MOD_SLOTS) return false;

    const WeaponBagRow w = bag.rows[weapon_row];
    const story::Form part_item = def.slot[slot_index].item;
    if (!part_item || w.item != def.weapon || w.count == 0 || !weapon_mod_mask_valid(w.mods)) return false;
    const uint8_t bit = uint8_t(1u << slot_index);
    if ((w.mods & bit) == 0) return false;

    const uint8_t new_mods = uint8_t(w.mods & ~bit);
    int merge_idx = weapon_bag_find(bag, def.weapon, new_mods, w.cond_q, true);
    int part_idx = weapon_bag_find(bag, part_item, 0, 0, false);
    if (merge_idx >= 0 && bag.rows[merge_idx].count == UINT16_MAX) return false;
    if (part_idx >= 0 && bag.rows[part_idx].count == UINT16_MAX) return false;

    const bool weap_single = (w.count == 1);
    int row_delta = (part_idx >= 0) ? 0 : 1;
    if (weap_single) {
        if (merge_idx >= 0) --row_delta;
    } else if (merge_idx < 0) {
        ++row_delta;
    }
    if (int(bag.count) + row_delta > int(bag.capacity)) return false;

    int out_idx = -1;
    bool remove_w = false;
    if (weap_single) {
        if (merge_idx >= 0) {
            ++bag.rows[merge_idx].count;
            if (w.worn) bag.rows[merge_idx].worn = 1;
            out_idx = merge_idx;
            remove_w = true;
        } else {
            bag.rows[weapon_row].mods = new_mods;
            out_idx = weapon_row;
        }
    } else {
        --bag.rows[weapon_row].count;
        if (merge_idx >= 0) {
            ++bag.rows[merge_idx].count;
            out_idx = merge_idx;
        }
    }

    if (part_idx >= 0) {
        ++bag.rows[part_idx].count;
    }
    if (remove_w) {
        remove_row(bag, weapon_row, &out_idx, nullptr);
    }
    if (out_idx < 0) {
        bag.rows[bag.count] = WeaponBagRow{def.weapon, 1, new_mods, 0, w.cond_q};
        out_idx = int(bag.count++);
    }
    if (part_idx < 0) {
        bag.rows[bag.count++] = WeaponBagRow{part_item, 1, 0, 0, 0};
    }
    if (out_weapon_row) *out_weapon_row = out_idx;
    return true;
}

// 62.6: mending keeps target's mods and consumes 1 unit of donor (donor's mods are lost).
bool weapon_bag_mend(WeaponBag &bag, int target_row, int donor_row, uint16_t repaired_cond_q, int *out_target_row) {
    if (!bag.rows || bag.count > bag.capacity) return false;
    if (target_row < 0 || target_row >= int(bag.count) || donor_row < 0 || donor_row >= int(bag.count) || target_row == donor_row) return false;

    const WeaponBagRow t = bag.rows[target_row];
    const WeaponBagRow d = bag.rows[donor_row];
    if (t.count == 0 || d.count == 0 || t.item != d.item || !weapon_mod_mask_valid(t.mods) || !weapon_mod_mask_valid(d.mods)) return false;

    int merge_idx = weapon_bag_find(bag, t.item, t.mods, repaired_cond_q, true);
    if (merge_idx == target_row) merge_idx = -1; // same condition: in-place no-op for row count
    if (merge_idx >= 0 && bag.rows[merge_idx].count == UINT16_MAX) return false;

    const bool donor_gone = (d.count == 1);
    const bool target_single = (t.count == 1);
    int row_delta = donor_gone ? -1 : 0;
    if (target_single) {
        if (merge_idx >= 0) --row_delta;
    } else if (merge_idx < 0) {
        ++row_delta;
    }
    if (int(bag.count) + row_delta > int(bag.capacity)) return false;

    int out_idx = -1;
    bool remove_t = false;
    if (target_single) {
        if (merge_idx >= 0) {
            ++bag.rows[merge_idx].count;
            if (t.worn) bag.rows[merge_idx].worn = 1;
            out_idx = merge_idx;
            remove_t = true;
        } else {
            bag.rows[target_row].cond_q = repaired_cond_q;
            out_idx = target_row;
        }
    } else {
        --bag.rows[target_row].count;
        if (merge_idx >= 0) {
            ++bag.rows[merge_idx].count;
            out_idx = merge_idx;
        }
    }

    --bag.rows[donor_row].count;
    if (donor_gone) {
        remove_row(bag, donor_row, &target_row, &out_idx);
    }
    if (remove_t) {
        remove_row(bag, target_row, &out_idx, nullptr);
    }
    if (out_idx < 0) {
        bag.rows[bag.count] = WeaponBagRow{t.item, 1, t.mods, 0, repaired_cond_q};
        out_idx = int(bag.count++);
    }
    if (out_target_row) *out_target_row = out_idx;
    return true;
}

// 62.6: quick buttons match (Form, mods) exactly.
int weapon_quick_pick(const WeaponQuick &q, story::Form weapon, int mods) {
    if (!weapon || !weapon_mod_mask_valid(mods)) return -1;
    for (int i = 0; i < WEAPON_QUICK_SLOTS; ++i) {
        if (q.weapon[i] == weapon && q.mods[i] == uint8_t(mods)) return i;
    }
    return -1;
}

// 62.6: update quick slot mask in place when the slotted weapon is modded.
bool weapon_quick_on_mod_change(WeaponQuick &q, story::Form weapon, int old_mods, int new_mods) {
    if (!weapon_mod_mask_valid(old_mods) || !weapon_mod_mask_valid(new_mods)) return false;
    const int idx = weapon_quick_pick(q, weapon, old_mods);
    if (idx < 0) return false;
    q.mods[idx] = uint8_t(new_mods);
    return true;
}

} // namespace play
