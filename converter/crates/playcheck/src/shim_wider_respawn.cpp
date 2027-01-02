// C ABI shim exposing runtime/play/wider_respawn.h to converter/crates/playcheck tests.
#include "wider_respawn.h"

extern "C" {

uint16_t wr_resolve_zone(const play::RespawnWorld *w, uint16_t ref_zone_idx, uint16_t cell_idx) {
    return play::respawn_resolve_zone(*w, ref_zone_idx, cell_idx);
}

uint8_t wr_zone_level_on_entry(const play::ZoneDef *def, uint8_t player_level) {
    return play::respawn_zone_level_on_entry(*def, player_level);
}

uint8_t wr_zone_effective_level(const play::RespawnWorld *w, uint16_t zone_idx) {
    return play::respawn_zone_effective_level(*w, zone_idx);
}

uint8_t wr_zone_never_resets(const play::RespawnWorld *w, uint16_t zone_idx) {
    return play::respawn_zone_never_resets(*w, zone_idx) ? 1 : 0;
}

uint8_t wr_apply_xlcm(uint8_t base_level, uint8_t xlcm, uint8_t *force_all_levels) {
    return play::respawn_apply_xlcm(base_level, xlcm, force_all_levels);
}

void wr_resolve_leveled(const play::LeveledList *lists, uint32_t list_count,
                        const play::LeveledEntry *entries, uint32_t entry_count,
                        const int32_t *globals, uint32_t global_count,
                        uint16_t root_idx, uint8_t level, uint32_t count,
                        uint8_t force_all_levels, uint64_t seed,
                        play::LeveledResult *out) {
    *out = play::respawn_resolve_leveled(lists, list_count, entries, entry_count, globals, global_count,
                                         root_idx, level, count, force_all_levels, seed);
}

void wr_init_world(play::RespawnWorld *w) {
    play::respawn_init_world(*w);
}

uint8_t wr_enter_cell(play::RespawnWorld *w, uint16_t cell_idx, float now_hour, uint8_t player_level,
                      uint16_t *reset_actors_out, uint16_t *reset_conts_out) {
    return play::respawn_enter_cell(*w, cell_idx, now_hour, player_level, reset_actors_out, reset_conts_out) ? 1 : 0;
}

uint8_t wr_leave_cell(play::RespawnWorld *w, uint16_t cell_idx, float now_hour) {
    return play::respawn_leave_cell(*w, cell_idx, now_hour) ? 1 : 0;
}

void wr_advance_hour(play::RespawnWorld *w, float now_hour) {
    play::respawn_advance_hour(*w, now_hour);
}

uint8_t wr_actor_can_reset(const play::RespawnActor *a) {
    return play::respawn_actor_can_reset(*a) ? 1 : 0;
}

uint8_t wr_container_can_reset(const play::RespawnContainer *c) {
    return play::respawn_container_can_reset(*c) ? 1 : 0;
}

uint8_t wr_is_merchant_restock_day(int32_t day, int32_t day_1, int32_t day_2) {
    return play::respawn_is_merchant_restock_day(day, day_1, day_2) ? 1 : 0;
}

uint32_t wr_restock_merchants(play::RespawnWorld *w, int32_t prev_day, int32_t new_day, uint16_t default_item_count) {
    return play::respawn_restock_merchants(*w, prev_day, new_day, default_item_count);
}

void wr_save(const play::RespawnWorld *w, play::RespawnSnapshot *snap) {
    play::respawn_save(*w, *snap);
}

void wr_load(play::RespawnWorld *w, const play::RespawnSnapshot *snap) {
    play::respawn_load(*w, *snap);
}

uint32_t wr_sizeof_world() { return uint32_t(sizeof(play::RespawnWorld)); }
uint32_t wr_sizeof_snapshot() { return uint32_t(sizeof(play::RespawnSnapshot)); }

} // extern "C"
