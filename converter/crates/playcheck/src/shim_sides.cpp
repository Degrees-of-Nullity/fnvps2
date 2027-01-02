// C ABI shim exposing runtime/play/sides.h to converter/crates/playcheck tests.
#include "sides.h"

extern "C" {

void sd_init(play::DisguiseState *st) { play::sides_init(*st); }
uint8_t sd_has_enemy_faction(uint8_t side) { return play::side_has_enemy_faction(side) ? 1 : 0; }
uint8_t sd_enemy_membership(const play::DisguiseState *st) { return play::sides_enemy_membership(*st); }
uint8_t sd_is_friend_armour(const play::DisguiseState *st, uint8_t side) { return play::sides_is_friend_armour(*st, side) ? 1 : 0; }

void sd_equip(play::DisguiseState *st, play::PlayerReps *reps, uint8_t slot, uint8_t side,
              play::DisguiseActor *actors, uint32_t actor_count, uint8_t witness_sees_change) {
    play::sides_equip(*st, *reps, slot, side, actors, actor_count, witness_sees_change);
}

void sd_unequip(play::DisguiseState *st, play::PlayerReps *reps, uint8_t slot,
                play::DisguiseActor *actors, uint32_t actor_count, uint8_t witness_sees_change) {
    play::sides_unequip(*st, *reps, slot, actors, actor_count, witness_sees_change);
}

void sd_tick_pulse(play::DisguiseState *st, float dt,
                   play::DisguiseActor *actors, uint32_t actor_count,
                   const float *distances, const uint8_t *has_los) {
    play::sides_tick_pulse(*st, dt, actors, actor_count, distances, has_los);
}

uint32_t sd_sniffer_alarm(const play::DisguiseState *st, const play::DisguiseActor *sniffer,
                          play::DisguiseActor *actors, uint32_t actor_count,
                          const float *distances) {
    return play::sides_sniffer_alarm(*st, *sniffer, actors, actor_count, distances);
}

uint8_t sd_eval_relation(const play::DisguiseState *st, const play::DisguiseActor *actor,
                         const uint16_t *enemy_ids, uint32_t enemy_count,
                         const uint16_t *ally_ids, uint32_t ally_count) {
    return play::sides_eval_relation(*st, *actor, enemy_ids, enemy_count, ally_ids, ally_count);
}

uint8_t sd_actor_is_hostile(const play::DisguiseState *st, const play::DisguiseActor *actor,
                            const play::PlayerReps *reps, uint16_t hostile_infamy_threshold,
                            const uint16_t *enemy_ids, uint32_t enemy_count,
                            const uint16_t *ally_ids, uint32_t ally_count) {
    return play::sides_actor_is_hostile(*st, *actor, *reps, hostile_infamy_threshold,
                                        enemy_ids, enemy_count, ally_ids, ally_count) ? 1 : 0;
}

void sd_record_crime(play::DisguiseState *st, uint8_t side, uint8_t crime_kind, uint8_t witnessed) {
    play::sides_record_crime(*st, side, crime_kind, witnessed);
}

uint32_t sd_sizeof_state() { return uint32_t(sizeof(play::DisguiseState)); }
uint32_t sd_sizeof_actor() { return uint32_t(sizeof(play::DisguiseActor)); }

} // extern "C"
