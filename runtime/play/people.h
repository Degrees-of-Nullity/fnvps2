// Everybody else in the room: who is here, what their plans make them do, how they walk, stand, sit and lie. What they want
// comes from the story (its packages); where the walls are, from the room.
#pragma once
#include "chain.h"
#include "player.h"
#include "ragdoll.h"
#include "story.h"
#include "ways.h"

struct PackHeader;

namespace play {

struct Game;

struct Walker {
    const ActorHeader *file;
    Player body;            // walks as the player does
    Traveller travels;
    float extent;           // actor_extent of it
    float wait, stuck;      // seconds
    float goal[3], facing;  // goal: where it wanders to; while it sits, where it stood before. facing: how it stands there; NO_FACING: as it came
    float from[3];          // where it was when it began with the package
    float time, time_before, mix; // of the seen animations; mix 1: only the new one
    float game_time, game_time_before, game_mix; // the same clock as with the gait switch off, for every decision
    float down;             // 0 stands, 1 lies
    float ground[4];        // under who lies: its normal, and how far it is above the feet; no normal: not looked for yet
    float glide[4], glides; // who sits down or gets up is at once where they will be, and is only seen to go there: how far back, and turned; 1 to 0
    float around;           // seconds for which it still walks to a side, because something stood in the way
    float tried[2];         // where it last began to
    float was[2], least;    // of this step on foot: where it began, and how far it has to get to have got on; 0: that is settled
    // Movement of laws 36.1-36.6: all visual, kept apart from what the story and the fight read.
    float gait_mix;         // 0: as before, 1: lower from walk and upper from aim
    float gait_from, gait_to, gait_t; // hips turning to gait_to over GAIT_HIP_TIME
    float gait_way;         // where the feet are going, radians
    float gait_view;        // where the trunk and weapon look, radians
    float gait_air;         // 0 ground, 1 held RUN pose in the air
    float gait_air_time;    // moment of RUN with the feet farthest apart; < 0: none
    story::Form who;        // placed; 0: nobody
    story::Form plan;       // the package it carries out
    story::Form spot;       // the placed thing it goes to
    story::Form look;       // whom it looks at
    enum Stage : uint8_t { BEGINS, GOES, THERE, TALKS, OVER } stage;
    uint8_t role, before;   // of the animation now, and of the one it comes from
    uint8_t sits;           // 0 stands, 1 sits, 2 lies in a bed
    uint8_t game_before;    // the role that game_time_before is of
    uint8_t gait_flags;     // GAIT_* bits
    bool moves, creature;
    bool waits : 1;         // where it is there is no ground yet (play::ground): it cannot fall, and goes along the map alone
    bool strode : 1;        // it did
    bool left : 1;
    uint8_t holds;          // what kind of weapon it has out, story::WEAPON_*; 0: none so far
    uint8_t held;           // the kind of which its hands are seen now, and times 16 the one of `before`
};
constexpr float NO_FACING = 100.0f;
enum : uint8_t { GAIT_WANT = 1, GAIT_MOVE = 2, GAIT_BACK = 4, GAIT_AIR_READY = 8, GAIT_ACTIVE = 16, GAIT_BLOCK = 32, GAIT_ARMED = 64, GAIT_OUT = 128 };

constexpr uint32_t PEOPLE = MAX_ACTORS - 1; // the last one that can be drawn is the player
constexpr uint32_t PACK_AIR_FILES = 48;     // compact air-moment codes for every body in CAST*.DAT (law 36.7)
constexpr uint32_t RAGDOLL_SLOTS = 2;       // up to two bodies fall at a time (law 19.35)
constexpr int RAGDOLL_FRAME_STEPS = 2;      // 1/60 s substeps per falling body per picture (up to 4 total across RAGDOLL_SLOTS)
constexpr uint32_t CORPSE_DATA_SLOTS = 3;   // 1 falling + up to 2 blending/gliding
constexpr uint32_t REST_POSE_SLOTS = 8;     // cached resting poses: 8 * 40 * 14 = 4,480 B

// Quantized local bone joint (at: 1/64 u, ±511 u; turn: unit quat * 32767).
struct PackedJoint {
    int16_t at[3];
    int16_t turn[4];
};
inline void unpack_packed_joint(const PackedJoint &pj, Joint &j) {
    constexpr float INV_AT = 1.0f / 64.0f;
    constexpr float INV_Q = 1.0f / 32767.0f;
    j.at[0] = float(pj.at[0]) * INV_AT;
    j.at[1] = float(pj.at[1]) * INV_AT;
    j.at[2] = float(pj.at[2]) * INV_AT;
    j.at[3] = 0.0f;
    j.turn[0] = float(pj.turn[0]) * INV_Q;
    j.turn[1] = float(pj.turn[1]) * INV_Q;
    j.turn[2] = float(pj.turn[2]) * INV_Q;
    j.turn[3] = float(pj.turn[3]) * INV_Q;
}

// Monotonically non-increasing radii along PARENT (law 19.26/19.28).
inline constexpr float PEOPLE_RAGDOLL_RADII[RAGDOLL_POINTS] = {
    8.5f, 8.5f, 8.5f, 8.5f, // HIPS, SPINE, CHEST, HEAD
    5.5f, 5.5f, 5.5f,       // L_SHOULDER, L_ELBOW, L_HAND
    5.5f, 5.5f, 5.5f,       // R_SHOULDER, R_ELBOW, R_HAND
    6.0f, 5.5f, 5.5f,       // L_HIP, L_KNEE, L_FOOT
    6.0f, 5.5f, 5.5f,       // R_HIP, R_KNEE, R_FOOT
};

struct RagdollSlot {
    Ragdoll body;
    float prev_pts[RAGDOLL_POINTS][3]; // pre-step pose so > 128 drop blends from last clear pose
    story::Form who;
    uint32_t born;
    uint8_t map[RAGDOLL_POINTS];
    uint8_t pelvis_bone, neck_bone, seen_last, started;
};

struct CorpseData {
    float pts[RAGDOLL_POINTS][3];
    float head_off[3];   // cached bone-local skull centroid in float
    float l_hand_off[3]; // cached bone-local L_HAND centroid in float
    float r_hand_off[3]; // cached bone-local R_HAND centroid in float
    float l_foot_off[3]; // cached bone-local L_FOOT centroid in float
    float r_foot_off[3]; // cached bone-local R_FOOT centroid in float
    float fronts[2][3];  // where the front of each thigh was drawn last; 0: not yet
    uint8_t map[RAGDOLL_POINTS];
    uint8_t pelvis_bone, neck_bone;
    int8_t toes[2]; // to which side the boot of each shin was drawn lying last, 1 or -1; 0: not yet
};

struct Corpse {
    enum State : uint8_t { NONE = 0, FALLING = 1, REST = 2, BLEND_D1 = 3, D1 = 4 };
    story::Form who;
    State state;
    uint8_t slot, data_slot, rest_slot; // 0xff = none
    uint8_t seen_last, pad[3];
    float blend; // 0..1 blending ragdoll pose into D1 pose over >= 0.5 s
};

struct DeathPush {
    story::Form who;
    float at[3], vel[3], toss; // toss: a blast throws them up so fast
};

struct ShadowCache {
    const RoomHeader *room;
    float at[3];
    float z;
    float normal[3];
    uint8_t valid;
    uint8_t hit;
};

struct People {
    Walker list[PEOPLE];
    uint32_t missing, helped; // missing: here, but without a body or a free place; helped: put where they could not walk
    bool arrives;           // the first step in a room: who has a place in it is there already
    bool hours;             // ... because hours have gone by, not because the player comes in
    bool ragdoll_off;       // single visual switch (default false = ON); preserved across people_clear
    bool shadows_off;       // single visual switch (default false = ON); preserved across people_clear (laws 31.1-31.4)
    bool moment; // it was just loaded: those who were here when it was saved are looked at as if they were seen
    float next_gather;
    RagdollSlot ragdolls[RAGDOLL_SLOTS];
    Corpse corpses[PEOPLE];
    CorpseData corpse_data[CORPSE_DATA_SLOTS];
    PackedJoint rest_poses[REST_POSE_SLOTS][ACTOR_BONES]; // 4,480 B for 8 cached resting corpses
    uint8_t corpse_data_used[CORPSE_DATA_SLOTS];
    uint8_t rest_used[REST_POSE_SLOTS];
    uint32_t ragdoll_born;
    DeathPush death_pushes[RAGDOLL_SLOTS];
    uint8_t death_push_count;
    ShadowCache shadow_cache[MAX_ACTORS];
    uint16_t pack_air[PACK_AIR_FILES]; // gait_air_code per PackBody in the loaded pack (0xffff: none)
};

// For another room.
void people_clear(People &);
// Finds out who is here. When there are too many: first whoever has a body and is in sight, then who fights, then the nearest
// (proofs/tla/Bodies.tla). Whoever was here before keeps their place in the list. When one comes
// back to a moment (Game::resumes): those who were in it then, and nobody else.
void people_gather(Game &);
void people_step(Game &, float seconds);
// Of a rest: everybody is as far as so many seconds take them, without steps.
void people_hour(Game &, float seconds);
// The story has put somebody somewhere, or switched them on or off.
void people_moved(Game &, story::Form who);
// Those who may be on the screen, whose edges are `screen`.
void people_show(Game &, Scene &, const Plane *screen);
Walker *people_find(Game &, story::Form who); // null: not here
// One step towards a goal in this room.
enum class Walk { GOES, THERE, STUCK };
Walk people_walk(Game &, Walker &, const float *goal, float within, bool runs, float seconds, bool straight = false);
// Gets up from a seat or a bed.
void people_rise(Game &, Walker &);
// The bones as they are now, in the room. False: it has no animation.
// The ground under who lies, looked for once: one ray.
void people_rest(const Game &, Walker &);
// What the skin takes up now, about the feet and turned as the body is. False: not known.
bool people_box(const Walker &, float low[3], float high[3]); // as the game decides with
bool people_box_visual(const Walker &, float low[3], float high[3]); // as the picture shows
bool people_bones(const Walker &, Bone out[ACTOR_BONES]); // as the game decides with
bool people_bones_visual(const Walker &, Bone out[ACTOR_BONES]); // as the picture shows
// Where the game decides they are: the feet, and as the last one the turn, with the old clock.
void people_seen(const Walker &, float out[4]);
// Where they are seen in the picture.
void people_seen_visual(const Walker &, float out[4]);
// The place in the middle of somebody's face.
void people_face(const Walker &, float out[3]);
// For the player's own body (behind.h): its movement goes on, `rate` times as fast as the file has it, after its role was `before`;
// how fast that movement carries it; its pose. False: it has none.
void people_animate(Walker &, uint8_t before, float seconds, float rate);
// Tells the pose where the feet go and where it aims; `block`: today's pose takes precedence (missing limb).
void people_gait(Walker &, bool want, bool moving, float way, float view, bool block);
float people_hip(const Walker &);
float people_speed(const Walker &, AnimationRole goes);
constexpr float GUARD_AT = 0.2f; // seconds: here a blow (ANIMATION_STRIKE) has its arms raised, and who guards themselves stays
bool people_pose(const Walker &, Joint *);
const ActorAnimation *people_movement(const Walker &, uint8_t role, bool before = false); // what it does in that role, with what it holds; null: nothing

// Precomputes the held RUN air-pose code for every body file of the loaded pack, and for the player when dressed;
// appear() only decodes it, so no step after loading searches for an air pose (law 36.7).
void people_pack_air(People &, const PackHeader *);
void people_air_dress(Walker &);
Joint *people_scratch_pose(); // valid until the next people_* call (used by sever_show after weapon_show)
// Puts a part of the models into somebody's hand; gloves on both. Where it is in the scene; null: nowhere.
const Placed *people_hold(const Game &, const Walker &, uint32_t part, Scene &);
// Single visual switch for ragdolls (default ON). Purely visual (law 19.31).
void people_ragdolls(Game &, bool on);
// Single visual switch for soft ground shadows (default ON). Purely visual (laws 31.1-31.4).
void people_shadows(Game &, bool on);
void people_shadows_show(Game &, Scene &);
// Records a visual-only kill impulse for `who` (no-op when ragdolls are off).
void people_push_death(Game &, story::Form who, const float at[3], const float vel[3], float toss = 0);
// True when `who` has a ragdoll slot or corpse visual record.
const Corpse *people_corpse(const People &, story::Form who);

} // namespace play
