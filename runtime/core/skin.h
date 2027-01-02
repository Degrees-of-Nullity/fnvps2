// The actor file, version 3, as it lies in memory: one skin over moving bones, and its animations.
// See format/actor.md. The EE moves the points and writes them into packets, so VU1 does the
// same as for a room, and multiplies by the light that comes with every place.
#pragma once
#include "model.h"
#include "room.h"

struct ActorHeader {
    char magic[4]; // ACTR
    uint32_t version, textures, batches, corners, points, weights, runs, bones, animations;
    uint32_t texture_offset, batch_offset, corner_offset, index_offset, weight_offset, run_offset, bone_offset, animation_offset;
    float reach;    // no point is ever farther from the feet
    float height;   // standing
    uint32_t id;    // the form it was made from
    uint32_t normal_offset; // for each point s8 x 4: where the skin faces, times 127, in the bone that its run names first
    uint32_t face_offset;   // ActorShift: first those that go with the mouth, then those that go with the eyes
    uint16_t opens, shuts;  // how many of each
};
struct ActorBatch {
    uint32_t texture, first, count, zero; // corners; every batch but a texture's last is full; zero: ACTOR_BATCH_*
};
// ActorBatch::zero layout for dismemberment (law 21.33); 0 on legacy files means body/always drawn.
constexpr uint32_t ACTOR_BATCH_PART_MASK = 0x07u;  // 0=body/BP_TORSOSECTION_X, 1=TORSO, 2=HEAD, 3=L_ARM, 4=R_ARM, 5=L_LEG, 6=R_LEG
constexpr uint32_t ACTOR_BATCH_TORSO_CAP = 0x08u;  // body-side cap: drawn only when its part is gone
constexpr uint32_t ACTOR_BATCH_PIECE_CAP = 0x10u;  // severed-piece cap: drawn only on SeverPiece
constexpr uint32_t ACTOR_BATCH_UNLIT = 0x20u;      // self-lit/unlit batch: ignores shade and place/night tint
constexpr uint32_t ACTOR_BATCH_HAIR = 0x40u;       // player hair batch: hidden when wearing a hair-covering hat
constexpr uint32_t ACTOR_BATCH_VALID_MASK = 0x7fu; // bits 7..=31 must be 0
constexpr uint8_t ACTOR_GONE_HAIR = 0x40u;         // Actor::gone_mask bit hiding ACTOR_BATCH_HAIR batches
constexpr uint32_t ACTOR_BATCH_MAX_PART = 6u;
struct ActorCorner {
    float uv[2];
    uint8_t color[4];
};
// How far a point of the face goes when the mouth is wide open, or the eyes are shut: times FACE_UNIT, as the head's bone sees it.
struct ActorShift {
    uint16_t point; // each once, in rising order
    int16_t by[3];
};
constexpr float FACE_UNIT = 1.0f / 4096.0f;
// Points next to each other that hang on the same bones.
struct ActorRun {
    uint8_t bone, second; // NO_BONE: all of the weight is on `bone`
    uint16_t points;
};
struct ActorBone {
    uint32_t parent; // comes earlier; NO_PARENT: the actor itself
    uint32_t role;
    float at[3];     // its place in its parent, where an animation says nothing else
    float size;      // no point that hangs on it is farther from its origin, as this bone sees it; 0: none hangs there
    int8_t ahead[3]; // where that is for it, times 127, when the body stands straight; 0: not known
    uint8_t name;    // its number among ACT_BONES, from 1 (acts.h); 0: none
    int8_t up[3];    // as `ahead`
    uint8_t zero;
};
struct ActorAnimation {
    uint32_t role, poses, loops;
    float rate;      // poses a second
    float travel[2]; // how far one round carries the actor: ahead, left
    float unit;      // what 1 means in the table of places
    uint32_t movers; // bones whose place changes
    uint32_t turn_offset, move_offset, mover_offset;
    uint32_t box_offset; // for each pose, what the skin takes up: s16 low[3], high[3]; 0: not known
};
static_assert(sizeof(ActorHeader) == 96 && sizeof(ActorBatch) == 16 && sizeof(ActorCorner) == 12);
static_assert(sizeof(ActorShift) == 8 && sizeof(ActorRun) == 4 && sizeof(ActorBone) == 32 && sizeof(ActorAnimation) == 48);

enum BoneRole : uint32_t { BONE_PLAIN = 0, BONE_HEAD = 1, BONE_WEAPON = 2, BONE_NECK = 3, BONE_ROLES };
enum AnimationRole : uint32_t { ANIMATION_IDLE = 0, ANIMATION_WALK = 1, ANIMATION_RUN = 2, ANIMATION_AIM = 3, ANIMATION_SIT = 4, ANIMATION_LIE = 5, ANIMATION_STRIKE = 6, ANIMATION_HIT = 7,
    ANIMATION_CROUCH = 8, ANIMATION_CREEP = 9,
    ANIMATION_HOLD = 10, // and the nine behind it: with a weapon out, one for each kind from story::WEAPON_HANDS on
    ANIMATION_ROLES = 20 };

constexpr uint8_t NO_BONE = 0xff;
constexpr uint32_t NO_PARENT = 0xffffffff;
// 1,000 points of 16 bytes fit the scratchpad.
constexpr uint32_t ACTOR_BONES = 40, ACTOR_POINTS = 1000, ACTOR_TEXTURES = 8;
constexpr uint32_t ACTOR_BRIGHTEST = 145; // as MODEL_BRIGHTEST
constexpr uint32_t PEOPLE_PROGRAM = 98;    // where VU1 starts for people: people_start in world.vsm, which test_world_vsm.py compares
constexpr uint32_t PEOPLE_HAZE_PROGRAM = 572; // where VU1 starts for people with haze: people_haze_start

template <class T> const T *actor_table(const ActorHeader *a, uint32_t offset) {
    return reinterpret_cast<const T *>(reinterpret_cast<const uint8_t *>(a) + offset);
}
// A message when an actor of `size` bytes is damaged, otherwise null.
const char *actor_check(const ActorHeader *actor, uint32_t size);
// Behind the player's own body its entry of MEnn.DAT may hold the arms that the player sees before the own eyes: an actor file of its own
// whose animation has a pose for each way to hold a weapon. The last 16 bytes of the entry say where.
struct HandsNote {
    char magic[4]; // HAND
    uint32_t version, offset, bytes; // on 16 bytes, up to the note
};
constexpr uint32_t HANDS_VERSION = 1;
// Null when there are none. `size` is that of the entry, and becomes that of the body.
const ActorHeader *actor_hands(const void *entry, uint32_t &size, uint32_t &hands_size);
// The first animation of that role, or null.
const ActorAnimation *actor_animation(const ActorHeader *actor, AnimationRole role);
inline bool actor_has_unlit(const ActorHeader *a) {
    const ActorBatch *b = actor_table<ActorBatch>(a, a->batch_offset);
    for (uint32_t i = 0; i < a->batches; ++i)
        if (b[i].zero & ACTOR_BATCH_UNLIT) return true;
    return false;
}

// A bone in its parent: a turn (x y z w, of length 1) and a place.
struct Joint {
    float turn[4];
    float at[4];
};
// Where a bone's own x, y, z and origin are; each column on 16 bytes, for the VU.
struct alignas(16) Bone {
    float column[4][4];
};

#ifndef _EE
// Test counter: how many animations are sampled on this machine.
extern uint32_t actor_sample_calls;
#endif
// The pose `seconds` after the animation's start. Looping ones go round; others keep their last pose.
void actor_sample(const ActorHeader *actor, const ActorAnimation *animation, float seconds, Joint *out);
// Makes a box larger, so that the skin is in it then. False: not known.
bool actor_box(const ActorHeader *actor, const ActorAnimation *animation, float seconds, float low[3], float high[3]);
// Moves `pose` towards `other`: 0 leaves it, 1 makes them equal.
void actor_blend(const ActorHeader *actor, Joint *pose, const Joint *other, float weight);
// No point is ever farther from the feet than this, however the bones are turned and whatever the face does, as long as their places are those of
// the animations or between them. `reach` in the file holds only for the animations as they are.
float actor_extent(const ActorHeader *actor);
// `feet` and `yaw` as a player's: anticlockwise from +x.
Bone actor_place(const float feet[3], float yaw);
void actor_bones(const ActorHeader *actor, const Joint *pose, const Bone &place, Bone *out);
// Where the points are now, as x y z 1.
void actor_points(const ActorHeader *actor, const Bone *bones, float (*out)[4]);

// Moves the face: `open` how far the mouth is open, `shut` how far the eyes are closed, 0 to 1. With 0 nothing is touched.
void actor_face(const ActorHeader *actor, const Bone *bones, float open, float shut, float (*points)[4]);

// The light on an actor. A point that faces along n has `tint` times (flat + the part of `towards` along n, if that is more than
// nothing), and never more than `tint`. `towards` is as long as the light that comes from there is strong.
struct Lit {
    float tint[3], flat; // flat: 0 to 1
    float towards[3];
};
// Writes how bright each point is, 0 to 1, in place of the 1 that actor_points() leaves.
void actor_light(const ActorHeader *actor, const Bone *bones, const Lit &lit, float (*points)[4]);
// What hangs on bones with this number is as bright as it can be, all else dark. After actor_light().
void actor_pick(const ActorHeader *actor, const uint8_t *numbers, uint8_t number, float (*points)[4]);

// Combines a top-half hat (group 0, indices 0..127) and a bottom-half face item (group 1, indices 128..255)
// into a single 2-part, 1-texture (32x32, 2.00 KiB GS VRAM) MODL v2 file in `out`. Returns nullptr on error.
inline uint32_t hats_combined_bytes(uint32_t hat_bytes, uint32_t face_bytes) { return hat_bytes + face_bytes + 64u; }
ModelHeader *hats_combine(const ModelHeader *hat, uint32_t hat_bytes, const ModelHeader *face, uint32_t face_bytes, void *out, uint32_t cap, uint32_t *out_bytes = nullptr);

// What VU1 gets, for each batch: the still packet (GIF tag, texture coordinates, colours), made once,
// then the moving one (positions and the light there), which also starts the program. Both on 16 bytes, in quadwords.
constexpr uint32_t actor_still_qwords(uint32_t corners) { return 2 + (3 * corners + 5) / 4; }
constexpr uint32_t actor_moving_qwords(uint32_t corners) { return 2 + corners; }
void actor_still(const ActorHeader *actor, const ActorBatch &batch, uint32_t *out);
void actor_moving(const ActorHeader *actor, const ActorBatch &batch, const float (*points)[4], uint32_t *out);
