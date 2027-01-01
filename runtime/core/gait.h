// Movement of people who walk with a weapon: lower body from the walk, upper body from aim, and the air pose.
// One switch; a test may override it to check laws 36.1 to 36.6.
#pragma once
#include "skin.h"

inline bool GAIT_ON = true;

constexpr float GAIT_HIP_MAX = 1.04719755f;   // 60 degrees
constexpr float GAIT_BACK_IN = 1.74532925f;   // 100 degrees
constexpr float GAIT_BACK_OUT = 1.39626340f;  // 80 degrees
constexpr float GAIT_HIP_TIME = 0.15f;
constexpr float GAIT_AIR_IN = 0.10f, GAIT_AIR_OUT = 0.15f;

// A pose that takes lower from `lower` and spine/arms/neck/head from `upper`, with `hip` extra turn of the
// hips about the vertical (radians), joined over the spine bones with rising shares. False: no spine bone.
bool gait_join(const ActorHeader *actor, const Joint *lower, const Joint *upper, float hip, Joint *out);
// The time in RUN where the feet are farthest apart. False: no RUN or no two feet.
bool gait_air_moment(const ActorHeader *actor, float &seconds);
// Lossless compact code for that moment (0xffff: none), and exact decode without searching poses (#169).
uint16_t gait_air_code(const ActorHeader *actor);
float gait_air_decode(const ActorHeader *actor, uint16_t code);
#ifndef _EE
// Test counter: poses with bones worked out inside gait_air_moment (law 36.7).
extern uint32_t gait_air_bones;
#endif
