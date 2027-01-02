// C ABI shim exposing runtime/play/wider_pursuit.h to converter/crates/playcheck tests.
#include "wider_pursuit.h"

extern "C" {

void dp_init(play::PursuitWorld *w) { play::pursuit_init(*w); }
uint8_t dp_is_eligible(const play::PursuitWorld *w, const play::PursuitActor *a, const play::PursuitDoor *d) {
    return play::pursuit_is_eligible(*w, *a, *d) ? 1 : 0;
}
uint32_t dp_player_cross_door(play::PursuitWorld *w, uint16_t door_idx, float now_s) {
    return play::pursuit_player_cross_door(*w, door_idx, now_s);
}
void dp_player_set_room(play::PursuitWorld *w, uint16_t new_room, float now_s) {
    play::pursuit_player_set_room(*w, new_room, now_s);
}
uint32_t dp_step(play::PursuitWorld *w, float now_s) {
    return play::pursuit_step(*w, now_s);
}
void dp_save(const play::PursuitWorld *w, play::PursuitSnapshot *snap) {
    play::pursuit_save(*w, *snap);
}
void dp_load(play::PursuitWorld *w, const play::PursuitSnapshot *snap) {
    play::pursuit_load(*w, *snap);
}
uint32_t dp_sizeof_world() { return uint32_t(sizeof(play::PursuitWorld)); }
uint32_t dp_sizeof_snapshot() { return uint32_t(sizeof(play::PursuitSnapshot)); }

} // extern "C"
