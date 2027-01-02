// Pure rules implementation for combat door pursuit (laws 66.5 to 66.8).
#include "wider_pursuit.h"

#include <algorithm>
#include <cmath>

namespace play {
namespace {

constexpr float TIME_EPS = 1e-4f;

float flat_distance(float ax, float ay, float bx, float by) {
    const float dx = ax - bx;
    const float dy = ay - by;
    return std::sqrt(dx * dx + dy * dy);
}

bool slot_occupied(const PursuitWorld &w, uint16_t dest_room, uint16_t ignore_idx, float x, float y) {
    for (uint32_t i = 0; i < w.actor_count; ++i) {
        if (i == ignore_idx) continue;
        const PursuitActor &other = w.actors[i];
        if (other.room_id != dest_room) continue;
        if (flat_distance(other.pos_x, other.pos_y, x, y) < DOOR_PURSUIT_APART_U) {
            return true;
        }
    }
    return false;
}

// Law 66.6: pick destination marker or alternate left/right lateral offsets in 64 u steps.
void pick_arrival_pos(const PursuitWorld &w, const PursuitDoor &door, uint16_t actor_idx,
                      float &out_x, float &out_y, float &out_z) {
    out_x = door.dest_x;
    out_y = door.dest_y;
    out_z = door.dest_z;
    if (!slot_occupied(w, door.dest_room, actor_idx, out_x, out_y)) return;

    const float side_x = -std::sin(door.dest_yaw);
    const float side_y = std::cos(door.dest_yaw);
    for (uint32_t probe = 1; probe <= MAX_ARRIVAL_PROBES; ++probe) {
        const uint32_t step = (probe + 1u) / 2u;
        const float sign = (probe % 2u) == 1u ? -1.0f : 1.0f;
        const float dist = sign * static_cast<float>(step) * DOOR_PURSUIT_APART_U;
        const float cx = door.dest_x + side_x * dist;
        const float cy = door.dest_y + side_y * dist;
        if (!slot_occupied(w, door.dest_room, actor_idx, cx, cy)) {
            out_x = cx;
            out_y = cy;
            return;
        }
    }
}

bool actor_still_pursuing(const PursuitActor &a, const PursuitDoor &d) {
    constexpr uint8_t REQUIRED = PA_ALIVE | PA_ENABLED | PA_IN_COMBAT | PA_TARGET_PLAYER;
    constexpr uint8_t BLOCKING = PA_RESTRAINED | PA_FLEEING | PA_TEAMMATE;
    if ((a.flags & REQUIRED) != REQUIRED) return false;
    if ((a.flags & BLOCKING) != 0u) return false;
    if ((a.flags2 & (PA2_CANT_OPEN_DOORS | PA2_GUARD_CONTINUE)) != 0u) return false;
    if (d.locked != 0u && (a.flags2 & PA2_HAS_DOOR_KEY) == 0u) return false;
    return true;
}

} // namespace

void pursuit_init(PursuitWorld &w) {
    w = PursuitWorld{};
    w.player_room = 1u;
}

// Law 66.5: all eligibility guards at the moment the player crosses a load door.
bool pursuit_is_eligible(const PursuitWorld &w, const PursuitActor &a, const PursuitDoor &d) {
    if (a.room_id != d.origin_room) return false;
    if (!actor_still_pursuing(a, d)) return false;
    if ((a.flags & PA_DETECTED_PLAYER) == 0u) return false;
    if (!std::isfinite(w.now_s) || !std::isfinite(a.last_crossed_time)) return false;
    if ((w.now_s - a.last_crossed_time) + TIME_EPS < DOOR_PURSUIT_COOLDOWN_S) return false;
    if (!std::isfinite(a.pos_x) || !std::isfinite(a.pos_y)) return false;
    if (flat_distance(a.pos_x, a.pos_y, d.origin_x, d.origin_y) > DOOR_PURSUIT_SEARCH_DIST) return false;
    return true;
}

// Law 66.5 & 66.8: note eligible actors without removing them from their origin room yet.
uint32_t pursuit_player_cross_door(PursuitWorld &w, uint16_t door_idx, float now_s) {
    if (door_idx >= w.door_count || !std::isfinite(now_s)) return 0u;
    w.now_s = now_s;
    const PursuitDoor &d = w.doors[door_idx];
    w.player_room = d.dest_room;

    uint32_t noted = 0u;
    for (uint32_t i = 0; i < w.actor_count; ++i) {
        PursuitActor &a = w.actors[i];
        if (!pursuit_is_eligible(w, a, d)) continue;
        if (w.pending_count >= MAX_PENDING_PURSUITS) break;

        const float dist = flat_distance(a.pos_x, a.pos_y, d.origin_x, d.origin_y);
        a.dist_to_door = dist;

        PendingPursuit &p = w.pending[w.pending_count++];
        p = PendingPursuit{};
        p.actor_idx = static_cast<uint16_t>(i);
        p.door_idx = door_idx;
        p.origin_room = d.origin_room;
        p.dest_room = d.dest_room;
        p.active = 1u;
        p.reached_door = dist <= DOOR_PURSUIT_REACH_U ? 1u : 0u;
        p.cross_time = now_s;
        p.max_due_time = now_s + DOOR_PURSUIT_DELAY_S + (dist / DOOR_PURSUIT_RUN_SPEED);
        ++noted;
    }
    return noted;
}

// Law 66.7: moving the player out of a pursuit's destination room cancels that pursuit.
void pursuit_player_set_room(PursuitWorld &w, uint16_t new_room, float now_s) {
    if (!std::isfinite(now_s)) return;
    w.now_s = now_s;
    w.player_room = new_room;
    for (uint32_t i = 0; i < w.pending_count; ++i) {
        if (w.pending[i].active != 0u && w.pending[i].dest_room != new_room) {
            w.pending[i].active = 0u;
        }
    }
}

// Law 66.6, 66.7 & 66.8: step pending pursuits; ready valid ones move atomically to dest_room.
uint32_t pursuit_step(PursuitWorld &w, float now_s) {
    if (!std::isfinite(now_s) || now_s < w.now_s) return 0u;
    w.now_s = now_s;

    uint32_t crossed = 0u;
    uint32_t write_idx = 0u;
    for (uint32_t i = 0; i < w.pending_count; ++i) {
        PendingPursuit p = w.pending[i];
        if (p.active == 0u || p.actor_idx >= w.actor_count || p.door_idx >= w.door_count) {
            continue;
        }
        PursuitActor &a = w.actors[p.actor_idx];
        const PursuitDoor &d = w.doors[p.door_idx];

        // Cancel if player left destination, actor invalidated, room changed, or door locked without key.
        if (w.player_room != p.dest_room || a.room_id != p.origin_room || !actor_still_pursuing(a, d)) {
            continue;
        }

        const float dist = flat_distance(a.pos_x, a.pos_y, d.origin_x, d.origin_y);
        if (dist <= DOOR_PURSUIT_REACH_U) p.reached_door = 1u;

        const float due = p.reached_door != 0u ? (p.cross_time + DOOR_PURSUIT_DELAY_S) : p.max_due_time;
        if (now_s + TIME_EPS >= due) {
            float ax = d.dest_x;
            float ay = d.dest_y;
            float az = d.dest_z;
            pick_arrival_pos(w, d, p.actor_idx, ax, ay, az);
            // Atomic room transition preserves exactly-one-room invariant (law 66.8).
            a.room_id = d.dest_room;
            a.pos_x = ax;
            a.pos_y = ay;
            a.pos_z = az;
            a.last_crossed_time = now_s;
            a.flags2 |= PA2_CLEARED_ORIGIN_FOES;
            ++crossed;
            continue;
        }

        w.pending[write_idx++] = p;
    }
    w.pending_count = write_idx;
    return crossed;
}

// Law 66.8: fixed-size plain-data snapshot copy.
void pursuit_save(const PursuitWorld &w, PursuitSnapshot &snap) {
    snap = PursuitSnapshot{};
    snap.door_count = std::min<uint32_t>(w.door_count, MAX_PURSUIT_DOORS);
    snap.actor_count = std::min<uint32_t>(w.actor_count, MAX_PURSUIT_ACTORS);
    snap.pending_count = std::min<uint32_t>(w.pending_count, MAX_PENDING_PURSUITS);
    for (uint32_t i = 0; i < snap.door_count; ++i) snap.doors[i] = w.doors[i];
    for (uint32_t i = 0; i < snap.actor_count; ++i) snap.actors[i] = w.actors[i];
    for (uint32_t i = 0; i < snap.pending_count; ++i) snap.pending[i] = w.pending[i];
    snap.player_room = w.player_room;
    snap.now_s = w.now_s;
}

void pursuit_load(PursuitWorld &w, const PursuitSnapshot &snap) {
    w.door_count = std::min<uint32_t>(snap.door_count, MAX_PURSUIT_DOORS);
    w.actor_count = std::min<uint32_t>(snap.actor_count, MAX_PURSUIT_ACTORS);
    w.pending_count = std::min<uint32_t>(snap.pending_count, MAX_PENDING_PURSUITS);
    for (uint32_t i = 0; i < w.door_count; ++i) w.doors[i] = snap.doors[i];
    for (uint32_t i = 0; i < w.actor_count; ++i) w.actors[i] = snap.actors[i];
    for (uint32_t i = 0; i < w.pending_count; ++i) w.pending[i] = snap.pending[i];
    w.player_room = snap.player_room;
    w.now_s = snap.now_s;
}

} // namespace play
