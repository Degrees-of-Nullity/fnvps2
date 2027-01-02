// Pure rules implementation for faction disguises (laws 68.1 to 68.4).
#include "sides.h"

#include <algorithm>
#include <cmath>

namespace play {
namespace {

bool contains_id(const uint16_t *ids, uint32_t count, uint16_t id) {
    if (ids == nullptr) return false;
    for (uint32_t i = 0; i < count; ++i) {
        if (ids[i] == id) return true;
    }
    return false;
}

uint8_t compute_active_sides(const DisguiseState &st) {
    uint8_t active = 0u;
    if (st.equipped_body_side < SIDE_WHITE_GLOVE) {
        active |= static_cast<uint8_t>(1u << st.equipped_body_side);
    } else if (st.equipped_body_side == SIDE_WHITE_GLOVE && st.equipped_mask_side == SIDE_WHITE_GLOVE) {
        active |= static_cast<uint8_t>(1u << SIDE_WHITE_GLOVE);
    }
    return active;
}

void apply_rep_transition(DisguiseState &st, PlayerReps &reps, uint8_t prev_active, uint8_t new_active) {
    // Law 68.1: stash and zero real reps only on 0 -> non-zero; restore only on non-zero -> 0.
    if (prev_active == 0u && new_active != 0u && st.rep_stashed == 0u) {
        for (uint8_t i = 0; i < SIDE_COUNT; ++i) {
            st.stashed_fame[i] = reps.fame[i];
            st.stashed_infamy[i] = reps.infamy[i];
            reps.fame[i] = 0u;
            reps.infamy[i] = 0u;
        }
        st.rep_stashed = 1u;
    } else if (prev_active != 0u && new_active == 0u && st.rep_stashed != 0u) {
        for (uint8_t i = 0; i < SIDE_COUNT; ++i) {
            reps.fame[i] = st.stashed_fame[i];
            reps.infamy[i] = st.stashed_infamy[i];
            st.stashed_fame[i] = 0u;
            st.stashed_infamy[i] = 0u;
        }
        st.rep_stashed = 0u;
    }
    st.active_sides = new_active;
}

void mark_change_blown(DisguiseState &st, const DisguiseActor *actors, uint32_t actor_count,
                       uint8_t witness_sees_change) {
    if (actors == nullptr) return;
    // Law 68.3: changing disguise in front of witnesses or mid-fight blows cover; never clears combat/grudges.
    for (uint32_t i = 0; i < actor_count; ++i) {
        const DisguiseActor &a = actors[i];
        if ((a.flags & ACTOR_DEAD) != 0u || a.side >= SIDE_COUNT) continue;
        if (witness_sees_change != 0u || a.in_combat != 0u) {
            st.blown_sides |= static_cast<uint8_t>(1u << a.side);
        }
    }
}

} // namespace

void sides_init(DisguiseState &st) {
    st = DisguiseState{};
    st.equipped_body_side = SIDE_NONE;
    st.equipped_mask_side = SIDE_NONE;
    st.pulse_cooldown = PULSE_INTERVAL_S;
}

bool side_has_enemy_faction(uint8_t side) {
    return side < SIDE_WHITE_GLOVE;
}

uint8_t sides_enemy_membership(const DisguiseState &st) {
    uint8_t mask = 0u;
    for (uint8_t s = 0; s < SIDE_COUNT; ++s) {
        if ((st.active_sides & (1u << s)) != 0u && side_has_enemy_faction(s)) {
            mask |= static_cast<uint8_t>(1u << s);
        }
    }
    return mask;
}

// Law 68.1: allied BoS / Khans extend armour friendship while NCR disguise is active.
bool sides_is_friend_armour(const DisguiseState &st, uint8_t side) {
    if (side >= SIDE_COUNT) return false;
    if ((st.active_sides & (1u << side)) != 0u) return true;
    if ((st.active_sides & (1u << SIDE_NCR)) != 0u) {
        if (side == SIDE_BROTHERHOOD && st.story_bos_allied_ncr != 0u) return true;
        if (side == SIDE_KHANS && st.story_khans_allied_ncr != 0u) return true;
    }
    return false;
}

void sides_equip(DisguiseState &st, PlayerReps &reps, uint8_t slot, uint8_t side,
                 DisguiseActor *actors, uint32_t actor_count,
                 uint8_t witness_sees_change) {
    if (slot == EQUIP_HELMET) return;
    if (side >= SIDE_COUNT && side != SIDE_NONE) return;

    const uint8_t prev_active = st.active_sides;
    if (slot == EQUIP_BODY) {
        st.equipped_body_side = side;
    } else if (slot == EQUIP_MASK) {
        st.equipped_mask_side = side;
    } else {
        return;
    }

    const uint8_t new_active = compute_active_sides(st);
    apply_rep_transition(st, reps, prev_active, new_active);
    mark_change_blown(st, actors, actor_count, witness_sees_change);
}

void sides_unequip(DisguiseState &st, PlayerReps &reps, uint8_t slot,
                   DisguiseActor *actors, uint32_t actor_count,
                   uint8_t witness_sees_change) {
    if (slot == EQUIP_HELMET) return;

    const uint8_t prev_active = st.active_sides;
    if (slot == EQUIP_BODY) {
        st.equipped_body_side = SIDE_NONE;
    } else if (slot == EQUIP_MASK) {
        st.equipped_mask_side = SIDE_NONE;
    } else {
        return;
    }

    const uint8_t new_active = compute_active_sides(st);
    apply_rep_transition(st, reps, prev_active, new_active);
    mark_change_blown(st, actors, actor_count, witness_sees_change);
}

// Law 68.2: 1 s pulse affecting only sniffers within 533 u with LOS for 5 s.
void sides_tick_pulse(DisguiseState &st, float dt,
                      DisguiseActor *actors, uint32_t actor_count,
                      const float *distances, const uint8_t *has_los) {
    if (!std::isfinite(dt) || dt <= 0.0f) return;

    if (actors != nullptr) {
        for (uint32_t i = 0; i < actor_count; ++i) {
            if (actors[i].pulse_timer > 0.0f) {
                actors[i].pulse_timer = std::max(0.0f, actors[i].pulse_timer - dt);
            }
        }
    }

    if (st.active_sides == 0u) return;

    st.pulse_cooldown -= dt;
    if (st.pulse_cooldown <= 0.0f) {
        st.pulse_cooldown = PULSE_INTERVAL_S;
        if (actors == nullptr || distances == nullptr || has_los == nullptr) return;
        for (uint32_t i = 0; i < actor_count; ++i) {
            DisguiseActor &a = actors[i];
            if ((a.flags & ACTOR_DEAD) != 0u || (a.flags & ACTOR_SNIFFER) == 0u) continue;
            if (std::isfinite(distances[i]) && distances[i] <= PULSE_RANGE_UNITS && has_los[i] != 0u) {
                a.pulse_timer = PULSE_DURATION_S;
            }
        }
    }
}

// Law 68.2: sniffer holding an active pulse alarms alive faction members within 1,900 u.
uint32_t sides_sniffer_alarm(const DisguiseState &st, const DisguiseActor &sniffer,
                             DisguiseActor *actors, uint32_t actor_count,
                             const float *distances) {
    (void)st;
    if (actors == nullptr || distances == nullptr) return 0u;
    if ((sniffer.flags & ACTOR_DEAD) != 0u || (sniffer.flags & ACTOR_SNIFFER) == 0u) return 0u;
    if (sniffer.pulse_timer <= 0.0f) return 0u;

    uint32_t alarmed = 0u;
    for (uint32_t i = 0; i < actor_count; ++i) {
        DisguiseActor &a = actors[i];
        if (a.actor_id == sniffer.actor_id) continue;
        if ((a.flags & (ACTOR_DEAD | ACTOR_IGNORES_CRIME)) != 0u) continue;
        if (a.side != sniffer.side) continue;
        if (std::isfinite(distances[i]) && distances[i] <= ALARM_RANGE_UNITS) {
            a.in_combat = 1u;
            ++alarmed;
        }
    }
    return alarmed;
}

// Law 68.2: Wave 6D-8 multi-faction relation precedence.
uint8_t sides_eval_relation(const DisguiseState &st, const DisguiseActor &actor,
                            const uint16_t *enemy_faction_ids, uint32_t enemy_faction_count,
                            const uint16_t *ally_faction_ids, uint32_t ally_faction_count) {
    const uint32_t n = std::min<uint32_t>(actor.faction_count, MAX_ACTOR_FACTIONS);

    // Unflagged Ally wins regardless of SNAM order; Ally + PCEnemy on the same faction falls through to Enemy.
    for (uint32_t i = 0; i < n; ++i) {
        const SideFactionSlot &slot = actor.factions[i];
        if (slot.is_armour_faction != 0u) continue;
        const bool is_enemy_flag = contains_id(enemy_faction_ids, enemy_faction_count, slot.faction_id);
        const bool is_ally = slot.base_rel == REL_ALLY || contains_id(ally_faction_ids, ally_faction_count, slot.faction_id);
        if (is_ally && !is_enemy_flag) return REL_ALLY;
    }

    for (uint32_t i = 0; i < n; ++i) {
        const SideFactionSlot &slot = actor.factions[i];
        if (slot.is_armour_faction != 0u) {
            if (actor.pulse_timer > 0.0f) continue;
            if (actor.side < SIDE_COUNT && (st.blown_sides & (1u << actor.side)) != 0u) return REL_ENEMY;
            if (sides_is_friend_armour(st, actor.side)) return REL_FRIEND;
            continue;
        }
        if (contains_id(enemy_faction_ids, enemy_faction_count, slot.faction_id)) return REL_ENEMY;
        if (slot.base_rel == REL_ENEMY) return REL_ENEMY;
        if (slot.base_rel == REL_FRIEND) return REL_FRIEND;
    }
    return REL_NEUTRAL;
}

bool sides_actor_is_hostile(const DisguiseState &st, const DisguiseActor &actor,
                            const PlayerReps &reps, uint16_t hostile_infamy_threshold,
                            const uint16_t *enemy_faction_ids, uint32_t enemy_faction_count,
                            const uint16_t *ally_faction_ids, uint32_t ally_faction_count) {
    if ((actor.flags & ACTOR_DEAD) != 0u) return false;
    if (actor.in_combat != 0u || actor.has_grudge != 0u) return true;
    const uint8_t rel = sides_eval_relation(st, actor, enemy_faction_ids, enemy_faction_count,
                                            ally_faction_ids, ally_faction_count);
    if (rel == REL_ENEMY) return true;
    if (rel == REL_FRIEND || rel == REL_ALLY) return false;
    if (actor.side < SIDE_COUNT && reps.infamy[actor.side] >= hostile_infamy_threshold) return true;
    return false;
}

// Law 68.3: only witnessed crimes blow cover for that side.
void sides_record_crime(DisguiseState &st, uint8_t side, uint8_t crime_kind, uint8_t witnessed) {
    (void)crime_kind;
    if (witnessed == 0u || side >= SIDE_COUNT) return;
    st.blown_sides |= static_cast<uint8_t>(1u << side);
}

} // namespace play
