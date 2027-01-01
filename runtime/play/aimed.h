// Aimed fire: the world stands, a part of an enemy's body is chosen, and the shots leave one after another. Here are its numbers, chance,
// cost and queue, and the table that they come from (format/aim.md). Only sums; who aims at whom is asked for by others.
#pragma once
#include "fight.h"
#include "skin.h"

#include <math.h>

namespace play {

struct AimRules {
    float far;      // units: nobody farther away is chosen
    float most;     // percent: no chance is higher
    float chance;   // times every chance
    float spread;   // times the cone
    float critical; // percent more for a critical hit
    float borne;    // the part of a hit on the player that counts while the shots leave
    float back;     // the part of all action points that comes back in a second
    float blow_times, blow_most; // of a blow: times its reach; units at most
};
struct AimLimbs { // what a broken limb does (limbs.h)
    float arm_short, arm_long, arms_short, arms_long; // more spread with one arm broken, and with both; with what one hand holds, and with what needs two
    float head;      // the same, for the head
    float leg, legs; // the part of the speed that is left with one leg broken, and with two
    float mine;      // the part of the harm to a limb that the player feels
    float falls;     // the part of the harm of a fall that one leg takes
    float rests;     // seconds between two staggers of who has a broken trunk
    float zero[2];
};
struct AimHeader { // behind it the weapons, the parts and the bodies
    char magic[4]; // AIMD
    uint32_t version, bytes;
    uint32_t weapons, parts, bodies;
    AimRules rules;
    uint32_t view; // how the shots are seen: a sum of AimView
    AimLimbs limbs;
};
enum AimView : uint32_t { AIM_EYES = 0, AIM_BEHIND = 1 }; // EYES: the shots are seen from the eyes alone, with the lens; BEHIND: as framed.h has it
struct AimWeapon { // in the order of `id`
    uint32_t id; // its number in the game
    float cost;  // action points
    uint16_t limbs;  // how much of its damage a limb feels, in hundredths
    uint16_t times;  // of its special blow: times the damage, in hundredths; 0: it has none
    uint16_t points; // what that costs, in tenths of a point
    uint8_t skill;   // and the skill that it asks for
    uint8_t fells;   // it does more than hurt: who is struck staggers
};
constexpr uint32_t AIM_VERSION = 2, AIM_PARTS = 8;
struct AimPart {
    char name[16];  // with a zero at the end
    uint8_t base;   // percent: the chance before everything else
    uint8_t size;   // of a trunk's, in hundredths
    uint8_t limb;   // the actor value of its condition; 0: none
    uint8_t hurts;  // what a hit there counts, in hundredths. Nothing asks for it: the head counts double everywhere
    uint8_t share;       // percent of all health that it can lose before it is broken
    uint8_t sever_flags; // SEVER_PART_SEVERABLE=1, EXPLODABLE=2, ABSOLUTE=4
    uint8_t explode_pct; // BPND explodable_chance_percent (0..=100)
    uint8_t zero;
};
constexpr uint8_t NO_PART = 0xff;
struct AimBody { // in the order of `id`
    uint32_t id;    // ActorHeader::id
    uint16_t first; // of its parts
    uint8_t parts, bones;
    uint8_t of[ACTOR_BONES]; // for each bone the part that its skin belongs to; NO_PART: to none
};
static_assert(sizeof(AimHeader) == 112 && sizeof(AimWeapon) == 16 && sizeof(AimPart) == 24 && sizeof(AimBody) == 48);

// The table behind a story of `size` bytes, which becomes what the story itself has. Null: there is none.
const AimHeader *aim_behind(const void *story, uint32_t &size);
// A message when a table of `size` bytes is damaged, otherwise null.
const char *aim_check(const AimHeader *, uint32_t size);
inline const AimWeapon *aim_weapons(const AimHeader *f) { return reinterpret_cast<const AimWeapon *>(f + 1); }
inline const AimPart *aim_parts(const AimHeader *f) { return reinterpret_cast<const AimPart *>(aim_weapons(f) + f->weapons); }
inline const AimBody *aim_bodies(const AimHeader *f) { return reinterpret_cast<const AimBody *>(aim_parts(f) + f->parts); }
const AimWeapon *aim_weapon(const AimHeader *, uint32_t id); // null: it cannot be aimed with
const AimBody *aim_body(const AimHeader *, uint32_t id, uint32_t bones); // null: it is not there, or has another number of bones

// The cone of an aimed shot, in radians: as of somebody who stands and has not raised the sights, whatever they do.
float aim_cone(const float *settings, const story::Weapon &, const story::Ammo *, float skill, float strength, const story::Change &odds, float broken = 0);
struct Aimed {
    float base, size; // of the part: percent; a trunk is 1
    float far;        // units
    float cone;       // of aim_cone; below 0: a blow, whose chance follows `skill`
    float skill;
};
// The chance to hit, in percent: what is shown, and what is rolled.
float aim_chance(const AimRules &, const Aimed &, const story::Change &odds);
// Rounds that leave for one choice: 1, or a burst. `seconds`: between two of them.
int aim_burst(const story::Weapon &, float seconds);
// Where a shot goes that misses `at`: beside it or above. `a`, `b`: from 0 to 1.
void aim_miss(const float eye[3], const float at[3], float a, float b, float out[3]);
// How far a blow reaches then.
float aim_reach(const float *settings, const AimRules &, const story::Weapon &);
// The place on the ground that a throw goes to which misses `at`: beside it, on any side. `a`, `b`: from 0 to 1.
void aim_beside(const float at[3], float a, float b, float out[3]);
// What is still missing of the action points after some seconds.
inline float aim_back(const AimRules &r, float missing, float all, float seconds) { return fmaxf(missing - fmaxf(all, 0.0f) * r.back * seconds, 0.0f); }

struct AimShot {
    story::Form who;
    uint8_t part, rounds; // rounds: how often it shoots
    float chance, cost;
    bool special;         // the special blow of the weapon (AimWeapon::times)
};
constexpr int AIM_QUEUE = 16;
struct AimQueue {
    AimShot shot[AIM_QUEUE];
    int count;
};
enum class AimNo : uint8_t { NOTHING, POINTS, ROUNDS, FULL }; // why nothing more can be queued
// How often the next choice would shoot. `loaded`: rounds in the weapon, `uses`: for one shot, `burst`: shots at most.
int aim_rounds(const AimQueue &, int loaded, int uses, int burst);
float aim_reserved(const AimQueue &);
AimNo aim_add(AimQueue &, AimShot, float points, int loaded, int uses, int burst); // sets AimShot::rounds

} // namespace play
