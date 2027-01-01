#include "hands.h"
#include "scratch.h"

#include <string.h>

namespace play {

namespace {

constexpr float LOWER = 1.2f; // units: through the sights no thumb stands beside the cross
constexpr float KICKED = 2.6f; // as much more while a shot throws the barrel up
uint32_t weapon_bone(const ActorHeader *file) {
    const auto *b = actor_table<ActorBone>(file, file->bone_offset);
    for (uint32_t i = 0; i < file->bones; ++i)
        if (b[i].role == BONE_WEAPON) return i;
    return NO_PARENT;
}

} // namespace

const char *hands_check(const ActorHeader *file, uint32_t size) {
    if (const char *wrong = actor_check(file, size)) return wrong;
    if (weapon_bone(file) == NO_PARENT) return "hands: they hold nothing";
    if (file->animations != 1 || actor_table<ActorAnimation>(file, file->animation_offset)->poses != HOLDS + HOLDS_AIMED) return "hands: other poses than there are weapons";
    return nullptr;
}

// The pose for a weapon, in the camera's space as the game has it: where all bones are.
static const Bone *posed(const Game &g, uint8_t kind, float sights, Joint *pose) {
    SCRATCH Joint aimed[ACTOR_BONES];
    SCRATCH Bone bones[ACTOR_BONES];
    const auto *holds = actor_table<ActorAnimation>(g.hands, g.hands->animation_offset); // a pose a second
    actor_sample(g.hands, holds, float(kind - story::WEAPON_HANDS) / holds->rate, pose);
    if (sights > 0 && kind >= story::WEAPON_PISTOL && kind < story::WEAPON_PISTOL + HOLDS_AIMED) {
        actor_sample(g.hands, holds, float(HOLDS + kind - story::WEAPON_PISTOL) / holds->rate, aimed);
        actor_blend(g.hands, pose, aimed, sights);
    }
    static constexpr Bone UNMOVED{{{1, 0, 0, 0}, {0, 1, 0, 0}, {0, 0, 1, 0}, {0, 0, 0, 1}}};
    actor_bones(g.hands, pose, UNMOVED, bones);
    return bones;
}
static const Bone &hold(const Game &g, uint8_t kind, float sights, Joint *pose) { return posed(g, kind, sights, pose)[weapon_bone(g.hands)]; }

static void show(const Game &g, const Joint *pose, Scene &out) {
    Actor &a = out.hands;
    a = {};
    a.who = PEOPLE;
    a.pose = pose;
    light(g.glow, g.me.feet, a.lit);
    const View v = view_of(out.camera);
    const float from[3] = {a.lit.towards[0], a.lit.towards[1], a.lit.towards[2]};
    a.lit.towards[0] = dot(from, v.ahead), a.lit.towards[1] = -dot(from, v.right), a.lit.towards[2] = dot(from, v.up);
    out.has_hands = true;
}

bool hands_hold(const Game &g, uint8_t kind) { return g.hands && kind >= story::WEAPON_HANDS && kind <= story::WEAPON_MINE; }

void hands_show(const Game &g, uint8_t kind, float sights, const Frame &weapon, Scene &out) {
    SCRATCH Joint pose[ACTOR_BONES];
    // They stand so that the bone of the weapon is where the weapon is: its frame after the bone's own, undone.
    const auto &b = hold(g, kind, sights, pose).column;
    Bone &at = out.hands_at;
    for (int c = 0; c < 3; ++c) {
        for (int r = 0; r < 3; ++r) at.column[c][r] = weapon.axis[0][r] * b[0][c] + weapon.axis[1][r] * b[1][c] + weapon.axis[2][r] * b[2][c];
        at.column[c][3] = 0.0f;
    }
    for (int r = 0; r < 3; ++r) at.column[3][r] = weapon.at[r] - at.column[0][r] * b[3][0] - at.column[1][r] * b[3][1] - at.column[2][r] * b[3][2];
    at.column[3][2] -= (LOWER + g.battle.arms.kick * KICKED) * sights;
    at.column[3][3] = 1.0f;
    show(g, pose, out);
}

void hands_carry(const Game &g, uint8_t kind, const Frame &moved, Frame &weapon, Scene &out) {
    SCRATCH Joint pose[ACTOR_BONES];
    const Bone *bones = posed(g, kind, 0, pose);
    Bone &at = out.hands_at;
    for (int c = 0; c < 3; ++c) memcpy(at.column[c], moved.axis[c], sizeof moved.axis[c]), at.column[c][3] = 0.0f;
    memcpy(at.column[3], moved.at, sizeof moved.at), at.column[3][3] = 1.0f;
    const auto turned = [&](const float v[3], float to[3]) {
        for (int r = 0; r < 3; ++r) to[r] = moved.axis[0][r] * v[0] + moved.axis[1][r] * v[1] + moved.axis[2][r] * v[2];
    };
    const auto put = [&](uint32_t bone, Frame &to) {
        for (int c = 0; c < 3; ++c) turned(bones[bone].column[c], to.axis[c]);
        turned(bones[bone].column[3], to.at);
        for (int r = 0; r < 3; ++r) to.at[r] += moved.at[r];
    };
    put(weapon_bone(g.hands), weapon);
    if (const auto *worn = out.has_held ? model_worn(g.models, out.held.part) : nullptr) { // one on each hand
        out.held.part = worn->right;
        const auto *b = actor_table<ActorBone>(g.hands, g.hands->bone_offset);
        for (uint32_t i = 0; i < g.hands->bones; ++i)
            if (b[i].name == BONE_RIGHT_HAND) put(i, weapon);
            else if (b[i].name == BONE_LEFT_HAND && worn->left) out.has_other = true, out.other.part = worn->left, put(i, out.other.frame);
    }
    show(g, pose, out);
}

} // namespace play
