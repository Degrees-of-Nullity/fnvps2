#pragma once
#include "room.h"

// Points with dot(n, p) + d >= 0 are inside.
struct Plane {
    float n[3], d;
};

constexpr int CLIP_PLANES = 5;
constexpr int CLIP_VERTICES = (3 + CLIP_PLANES - 2) * 3;
constexpr int CLIP_UNTOUCHED = -1;

// Cuts a triangle by up to CLIP_PLANES planes. Returns CLIP_UNTOUCHED when it is wholly inside
// (out is not written), otherwise the number of vertices of the triangles in out, 0 when nothing
// is left.
int clip_triangle(const RoomVertex in[3], const Plane *planes, int count, RoomVertex out[CLIP_VERTICES]);
