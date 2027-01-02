// C ABI shim exposing runtime/play/breaking.h to converter/crates/playcheck tests.
#include "breaking.h"

extern "C" {

void br_init(play::BreakWorld *w) { play::break_init(*w); }
float br_stage_threshold(float max_health, uint8_t health_pct) { return play::break_stage_threshold(max_health, health_pct); }
uint32_t br_damage_object(play::BreakWorld *w, uint16_t obj_idx, float amount) { return play::break_damage_object(*w, obj_idx, amount); }
uint32_t br_tick(play::BreakWorld *w, float dt) { return play::break_tick(*w, dt); }
void br_clear_destruction(play::BreakWorld *w, uint16_t obj_idx) { play::break_clear_destruction(*w, obj_idx); }
void br_save(const play::BreakWorld *w, play::BreakSnapshot *snap) { play::break_save(*w, *snap); }
void br_load(play::BreakWorld *w, const play::BreakSnapshot *snap) { play::break_load(*w, *snap); }
uint32_t br_sizeof_world() { return uint32_t(sizeof(play::BreakWorld)); }
uint32_t br_sizeof_snapshot() { return uint32_t(sizeof(play::BreakSnapshot)); }

} // extern "C"
