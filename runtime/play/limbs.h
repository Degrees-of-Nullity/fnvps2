// Limbs: each part of somebody has a condition (100 when it is whole), a hit there takes from it, and at 0 it is broken. What that does is here, and
// who asks for it are those who shoot, strike and walk. Its numbers come with the table for aimed fire (aimed.h): without it nothing breaks.
#pragma once
#include "battle.h"

namespace play {

// Which condition a hit takes from, as the number of its actor value; 0: none.
uint8_t limb_hit(Game &, const Struck &);
uint8_t limb_part(Game &, const Struck &); // its place in the parts of that body in the table; NO_PART: unknown
// A hit there: `harm` is what it took from the health, without what the part itself counts. True: it broke now.
bool limb_hurt(Game &, story::Form who, story::Form by, uint8_t limb, float harm, story::Form weapon);
void limbs_blast(Game &, story::Form who, float harm);
void battle_set_limbs(Battle &, uint8_t mask); // #214 (24.3): replaces hit_limb with newly broken bitmask (1.5 s)
void limbs_fall(Game &, story::Form who, float harm);
void limb_fells(Game &, story::Form who); // somebody else stands still for a moment, as when a limb breaks
// Everything about one hit is known now, and whoever died of it is falling already. The one place where a part of somebody can be cut off or burst
// (docs/invariants.md 21.23): called once for each hit on a person, dead or alive, and for each person that a blast reaches.
void limb_after(Game &, const LimbHit &);
// What is broken: more spread, how good the arms are for a blow with it (1: healthy), and the part of the speed that is left.
float limb_spread(const Game &, story::Form who, const story::Weapon &);
float broken_spread(const AimLimbs &, uint8_t broken, const story::Weapon &); // the same, from the bits of Story::broken
float broken_arm(uint8_t broken, const story::Weapon &);
// What a hit takes from a condition: `harm` without the part's own factor, `limbs` the weapon's in hundredths; `mine` and `odds`: of the player, what they feel of it and
// their perks; `most` all health, `share` the part's percent of it.
float limb_loses(float harm, int limbs, float mine, const story::Change &odds, float most, int share);
float limb_arm(const Game &, story::Form who, const story::Weapon &);
float limb_speed(const Game &, story::Form who);
// The player's hand trembles while they aim with a broken arm: how far the view goes aside in this step, in radians.
void limb_sway(Game &, float seconds, float &yaw, float &pitch);

} // namespace play
