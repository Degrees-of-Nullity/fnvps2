#include "weapon_parts.h"

extern "C" {

int wp_mask_valid(int mods) { return play::weapon_mod_mask_valid(mods) ? 1 : 0; }
int wp_slot_for(const play::WeaponModDef *def, uint16_t part) { return play::weapon_mod_slot_for(*def, part); }
int wp_fits(const play::WeaponModDef *def, int mods, uint16_t part) { return play::weapon_mod_fits(*def, mods, part) ? 1 : 0; }

void wp_apply(const play::WeaponBaseStats *base, const play::WeaponModDef *def, int mods, play::WeaponModResult *out) {
    *out = play::weapon_parts_apply(*base, *def, mods);
}
float wp_weight(float base_weight, const play::WeaponModDef *def, int mods) { return play::weapon_parts_weight(base_weight, *def, mods); }
uint32_t wp_value(uint32_t base_value_at_cond, const play::WeaponModDef *def, int mods) { return play::weapon_parts_value(base_value_at_cond, *def, mods); }
int wp_night_vision(const play::WeaponModDef *def, int mods, int is_interior, int is_night) {
    return play::weapon_parts_night_vision(*def, mods, is_interior != 0, is_night != 0) ? 1 : 0;
}
float wp_scope_sway_radius(float player_spread, int is_attacking) { return play::weapon_parts_scope_sway_radius(player_spread, is_attacking != 0); }
uint8_t wp_npc_roll(int enabled, uint8_t level, uint8_t available_mask, uint8_t current_mods, uint32_t seed) {
    return play::weapon_parts_npc_roll(enabled != 0, level, available_mask, current_mods, seed);
}

int wp_bag_same_row(const play::WeaponBagRow *a, const play::WeaponBagRow *b, int is_weapon) {
    return play::weapon_bag_same_row(*a, *b, is_weapon != 0) ? 1 : 0;
}
int wp_bag_find(const play::WeaponBagRow *rows, uint16_t count, uint16_t capacity, int allow_detach, uint16_t item, uint8_t mods, uint16_t cond_q, int is_weapon) {
    play::WeaponBag bag{const_cast<play::WeaponBagRow *>(rows), count, capacity, uint8_t(allow_detach != 0), {}};
    return play::weapon_bag_find(bag, item, mods, cond_q, is_weapon != 0);
}
int wp_bag_attach(play::WeaponBagRow *rows, uint16_t *count, uint16_t capacity, int allow_detach, const play::WeaponModDef *def, int weapon_row, int part_row, int *out_weapon_row) {
    play::WeaponBag bag{rows, *count, capacity, uint8_t(allow_detach != 0), {}};
    const bool ok = play::weapon_bag_attach(bag, *def, weapon_row, part_row, out_weapon_row);
    *count = bag.count;
    return ok ? 1 : 0;
}
int wp_bag_detach(play::WeaponBagRow *rows, uint16_t *count, uint16_t capacity, int allow_detach, const play::WeaponModDef *def, int weapon_row, int slot_index, int *out_weapon_row) {
    play::WeaponBag bag{rows, *count, capacity, uint8_t(allow_detach != 0), {}};
    const bool ok = play::weapon_bag_detach(bag, *def, weapon_row, slot_index, out_weapon_row);
    *count = bag.count;
    return ok ? 1 : 0;
}
int wp_bag_mend(play::WeaponBagRow *rows, uint16_t *count, uint16_t capacity, int allow_detach, int target_row, int donor_row, uint16_t repaired_cond_q, int *out_target_row) {
    play::WeaponBag bag{rows, *count, capacity, uint8_t(allow_detach != 0), {}};
    const bool ok = play::weapon_bag_mend(bag, target_row, donor_row, repaired_cond_q, out_target_row);
    *count = bag.count;
    return ok ? 1 : 0;
}
int wp_quick_pick(const play::WeaponQuick *q, uint16_t weapon, int mods) { return play::weapon_quick_pick(*q, weapon, mods); }
int wp_quick_on_mod_change(play::WeaponQuick *q, uint16_t weapon, int old_mods, int new_mods) {
    return play::weapon_quick_on_mod_change(*q, weapon, old_mods, new_mods) ? 1 : 0;
}

} // extern "C"
