#include "door.h"

#include <math.h>

const RoomDoor *door_ahead(const RoomHeader *room, const Player &p) {
    const RoomDoor *doors = room_table<RoomDoor>(room, room->door_offset), *best = nullptr;
    float least = DOOR_REACH;
    for (uint32_t i = 0; i < room->doors; i++) {
        const float x = doors[i].at[0] - p.feet[0], y = doors[i].at[1] - p.feet[1], z = doors[i].at[2] - p.feet[2];
        const float far = sqrtf(x * x + y * y);
        if (far >= least || z < -PLAYER_HEIGHT || z > 2.0f * PLAYER_HEIGHT) continue;
        // Within 45 degrees of straight ahead, or so close that it does not matter.
        if (far > PLAYER_RADIUS * 2.0f && x * cosf(p.yaw) + y * sinf(p.yaw) < 0.707f * far) continue;
        least = far;
        best = &doors[i];
    }
    return best;
}

void door_enter(Player &p, const RoomHeader *room, const RoomDoor &door) {
    p = {};
    for (int i = 0; i < 3; i++) p.feet[i] = door.arrival[i];
    p.yaw = door.yaw;
    p.grounded = true; // so that it settles on the floor at once
    player_move(p, room, {}, 0.001f);
    p.eye_lag = 0.0f;
}
