// Plain C names for the tests of skin.cpp and for the actor preview.
#include "skin.h"

extern "C" {
const char *core_actor_check(const ActorHeader *a, uint32_t size) { return actor_check(a, size); }
// Bones at `seconds` of animation `first`, moved by `weight` towards `other_seconds` of `other` when that is not negative.
void core_actor_bones(const ActorHeader *a, int first, float seconds, int other, float other_seconds, float weight, const float *feet, float yaw, Bone *out) {
    const ActorAnimation *m = actor_table<ActorAnimation>(a, a->animation_offset);
    Joint pose[ACTOR_BONES], more[ACTOR_BONES];
    actor_sample(a, m + first, seconds, pose);
    if (other >= 0) {
        actor_sample(a, m + other, other_seconds, more);
        actor_blend(a, pose, more, weight);
    }
    actor_bones(a, pose, actor_place(feet, yaw), out);
}
void core_actor_points(const ActorHeader *a, const Bone *bones, float (*out)[4]) { actor_points(a, bones, out); }
void core_actor_face(const ActorHeader *a, const Bone *bones, float open, float shut, float (*points)[4]) { actor_face(a, bones, open, shut, points); }
void core_actor_light(const ActorHeader *a, const Bone *bones, const Lit *lit, float (*points)[4]) { actor_light(a, bones, *lit, points); }
int core_actor_animation(const ActorHeader *a, uint32_t role) {
    const ActorAnimation *m = actor_animation(a, AnimationRole(role));
    return m ? int(m - actor_table<ActorAnimation>(a, a->animation_offset)) : -1;
}
uint32_t core_actor_still(const ActorHeader *a, uint32_t batch, uint32_t *out) {
    const ActorBatch &b = actor_table<ActorBatch>(a, a->batch_offset)[batch];
    actor_still(a, b, out);
    return actor_still_qwords(b.count);
}
uint32_t core_actor_moving(const ActorHeader *a, uint32_t batch, const float (*points)[4], uint32_t *out) {
    const ActorBatch &b = actor_table<ActorBatch>(a, a->batch_offset)[batch];
    actor_moving(a, b, points, out);
    return actor_moving_qwords(b.count);
}
uint32_t core_hats_combine(const ModelHeader *hat, uint32_t hat_bytes, const ModelHeader *face, uint32_t face_bytes, void *out, uint32_t cap) {
    uint32_t total = 0;
    return hats_combine(hat, hat_bytes, face, face_bytes, out, cap, &total) ? total : 0;
}
}
