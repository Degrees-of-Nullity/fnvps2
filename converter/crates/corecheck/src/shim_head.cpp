// For actor/tests/life.rs: heads that turn, as runtime/play/life.cpp turns them.
#include "acts.h"
#include "head.h"

struct Turned {
    float yaw, pitch;             // of the face as the animation has it
    float side, up, down;         // how far it may
    float turn[2];                // what the look adds
    float then_yaw, then_pitch;   // of the face afterwards
    float at[3];                  // the head's origin
    uint32_t bones, lies;
};

extern "C" {
void core_turn_between(const float *a, const float *b, float part, float *out) { turn_between(a, b, part, out); }
void core_pose(const ActorHeader *a, int first, float seconds, int other, float other_seconds, float weight, Joint *out) {
    const ActorAnimation *m = actor_table<ActorAnimation>(a, a->animation_offset);
    Joint more[ACTOR_BONES];
    actor_sample(a, m + first, seconds, out);
    if (other < 0) return;
    actor_sample(a, m + other, other_seconds, more);
    actor_blend(a, out, more, weight);
}
void core_pose_bones(const ActorHeader *a, const Joint *pose, const float *feet, float yaw, Bone *out) { actor_bones(a, pose, actor_place(feet, yaw), out); }
float core_actor_extent(const ActorHeader *a) { return actor_extent(a); }
bool core_gaze(const ActorHeader *a, Joint *pose, Gaze *g, const float *to, float dt, Turned *out) {
    Neck n;
    if (!neck_read(a, pose, n)) return false;
    gaze_step(*g, n, to, dt);
    *out = {n.yaw, n.pitch, n.side, n.up, n.down, {}, 0, 0, {n.at[0], n.at[1], n.at[2]}, n.bones, n.lies};
    gaze_turn(*g, n, &out->turn[0], &out->turn[1]);
    gaze_apply(*g, n, pose);
    neck_read(a, pose, n);
    out->then_yaw = n.yaw, out->then_pitch = n.pitch;
    return true;
}
}
