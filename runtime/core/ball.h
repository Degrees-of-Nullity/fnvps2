// How far a ball can go through what is solid: for a camera, which must see through nothing near it either.
#pragma once
#include "clip.h"
#include "view.h"

// Seen from the eye, the corners of the near plane lie this far away: 6 x |(1, 256 / 333.6, 224 / 389.2)| = 8.32.
constexpr float BALL_NEAR = 9.0f;

// The way that a ball of `radius` goes from `from` along `dir`, which has length one, before it touches a solid triangle of the room:
// at most `reach`, and 0 when it touches one at the start. It may stop a little early, never late.
float ball_room(const RoomHeader *room, const float from[3], const float dir[3], float reach, float radius);
// The same for a box that stands as `f` says, whose axes have length one.
float ball_box(const Frame &f, const float low[3], const float high[3], const float from[3], const float dir[3], float reach, float radius);
