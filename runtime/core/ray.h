#pragma once
#include "room.h"

struct RayHit {
    float distance;
    float normal[3]; // towards where the ray came from
};

// The nearest collision triangle, from either side, within `reach`. `dir` has length one.
bool ray_room(const RoomHeader *room, const float from[3], const float dir[3], float reach, RayHit &hit);
// Whether nothing lies between two points.
bool ray_clear(const RoomHeader *room, const float a[3], const float b[3]);
