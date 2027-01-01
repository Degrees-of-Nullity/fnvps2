// The rules of one hit: from what a weapon does to the health that is lost, and where a shot goes. Only numbers; who hits whom,
// and with what luck, is asked for by others. The order is the original's as the reference engine measured it.
#pragma once
#include "file.h"

namespace play {

struct Attacker {
    float skill, strength, luck, hands; // hands: the skill without a weapon
    float arm;                          // 1: healthy, 0: cannot be used
    bool sneaks, creature;
};
struct Target {
    float threshold, resistance; // of its armour; the second in percent
    float resist;                // against this kind of damage, in percent
    bool safe, unaware;          // safe: nothing hurts it
};
struct Odds { // what perks of both sides change
    story::Change damage = {1, 0}, critical = {1, 0}, threshold = {1, 0};
    float chance = 0; // of a critical hit, before the weapon's own part
    float cut = 0;    // attacker's DT subtracted from the target's (POINT_THRESHOLD_ATK)
};
struct Hit {
    const story::Weapon *weapon;
    const story::Ammo *rounds;   // null: they change nothing
    float damage, condition;     // of the weapon; the second from 0 to 1
    int pellets;
    float part;                  // what a hit there counts
    bool head;
    Odds odds = {};
    float aimed = 0;             // percent more for a critical hit, after everything else (aimed.h)
    float times = 1;             // of a special blow: everything before perks
};
struct Hurt {
    float health;
    bool critical, through;      // through: the armour stopped only a part
};
// `settings`: the table SETTINGS; `roll`: from 0 to 1.
Hurt hurt_by(const float *settings, const Hit &, const Attacker &, const Target &, float roll);
// What the level of difficulty makes of a hit: how much of it the player deals, and bears. 1 at the usual level.
float level_deals(uint8_t level);
float level_bears(uint8_t level);
float critical_chance(const float *settings, const story::Weapon &, float luck, float more = 0); // in percent
// It leaves the hand itself; what other weapons with an entry in THROWS shoot flies as that says.
inline bool leaves_hand(const story::Weapon &w) { return w.kind >= story::WEAPON_THROWN; }
inline bool shoots(const story::Weapon &w) { return w.kind >= story::WEAPON_PISTOL && w.kind <= story::WEAPON_LAUNCHER; }
constexpr float BLOW_HIGH = 90; // units: nobody strikes at who stands so much higher or lower
inline bool is_blow(const story::Weapon &w) { return w.kind >= story::WEAPON_HANDS && w.kind <= story::WEAPON_LONG_BLOW; }

// What is left of a blow when a raised guard stops it, and whether one who looks along `facing` is struck from in front by a blow
// that goes along `dir`; only level.
float blocked(const float *settings, float health);
bool from_front(const float facing[2], const float dir[2]);
// What a blast takes from somebody `far` from its middle. Of the armour both numbers, of the perks what they do to a weapon's damage and to the first of them.
float blast_hurt(const float *settings, float damage, float radius, float far, const Odds &, float threshold, float resistance);
// What a fall so deep takes from somebody. `of_falls`: the three numbers from FALL_FROM on. No armour helps.
float fall_hurts(const float *of_falls, float deep);
// Seconds until something that waited goes off, once somebody with this skill has come too near. `mine`: the player; `creature`: they have no skill.
float fuse_of(const float *settings, float fuse, float skill, bool mine, bool creature);

struct Stance {
    bool aims, moves, runs, sneaks, flies;
    float skill, strength;
    story::Change odds = {1, 0}; // of perks
    float broken = 0;            // more spread, of limbs (limbs.h)
};
// Half the angle of the cone in which a shot leaves, in radians.
float cone_of(const float *settings, const story::Weapon &, const story::Ammo *, const Stance &);
// A direction in that cone, all of it alike. `a`, `b`: from 0 to 1.
void scatter(const float ahead[3], float cone, float a, float b, float out[3]);
// A weapon that is a part of a body: how near and how far away it is of use (`most` 0: anywhere), how far its shots burst, damage in a second.
struct Grown {
    float least, most, blast, a_second;
};
// Which of them is for somebody so far away. `now`: the one in use, -1: none; `spent`: it is empty, and another may take its turn.
int grown_for(const Grown *all, int n, float far, int now, bool spent);
// How far a blow reaches, from body to body.
inline float reach_of(const float *settings, const story::Weapon &w) { return settings[story::REACH] * float(w.reach) / 100; }

} // namespace play
