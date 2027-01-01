// Where somebody looks: the head turns towards a point, on top of whatever the animation does, and the neck takes a share.
// How far and how fast: numbers that NVForever found. Angles are measured against the bone that carries
// the neck: yaw anticlockwise, pitch up.
#pragma once
#include "skin.h"

constexpr float LOOK_YAW = 1.04719755f, LOOK_UP = 0.52359878f, LOOK_DOWN = 0.43633231f;
constexpr float NECK_UP = 1.30899694f, NECK_DOWN = 1.04719755f; // against a back that leans
constexpr float LOOK_TIME = 0.25f, LOOK_SPEED = 4.1887902f;     // seconds, radians a second
constexpr float NECK_SHARE = 0.4f;
constexpr uint32_t NECKS = 2;

// How the animation has the head, read from a pose.
struct Neck {
    uint32_t bone[NECKS + 1], bones; // of the neck from below, then the head; 0: this body turns no head
    float turn[4];                   // of the bone that carries them, in the actor
    float axis[3][3];                // ahead, left and up as that bone sees them
    float yaw, pitch;                // where the face points
    float side, up, down;            // how far it may; never less than nothing
    bool lies;
    float at[3];                     // the head's origin, in the actor
};
bool neck_read(const ActorHeader *actor, const Joint *pose, Neck &out); // false: it turns no head

// How far the head is turned away from its animation, and how fast it moves.
struct Gaze {
    float yaw, pitch, yaw_speed, pitch_speed;
    float side; // where the point was the last time; 0: there was none
};
// `to`: the point, in the actor; null: nowhere, so the head goes back.
void gaze_step(Gaze &gaze, const Neck &neck, const float to[3], float seconds);
// What of the turn is within the limits now.
void gaze_turn(const Gaze &gaze, const Neck &neck, float *yaw, float *pitch);
// Turns the head in the pose. A look that is all 0 leaves every joint as it was.
void gaze_apply(const Gaze &gaze, const Neck &neck, Joint *pose);
