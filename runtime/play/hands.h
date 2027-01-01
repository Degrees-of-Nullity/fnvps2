// The player's own arms in the picture from the eyes. They hang on the weapon that is shown there and go wherever it goes: raised, kicked by a
// shot, tilted to be loaded. What must hold is in docs/invariants.md, 9.60 to 9.65.
#pragma once
#include "play.h"

namespace play {

// The poses in the file: one for each kind of weapon from story::WEAPON_HANDS to story::WEAPON_MINE, then for pistol, rifle and repeater the one
// through the sights.
constexpr uint32_t HOLDS = 10, HOLDS_AIMED = 3;

// A message when a file is no such arms, otherwise null.
const char *hands_check(const ActorHeader *file, uint32_t size);
// Whether there are arms for this kind of weapon.
bool hands_hold(const Game &, uint8_t kind);
// Puts them into the scene, on `weapon`, a frame before the eyes: of guns, which lie as the line of sight does. `sights`: 0 at the hip, 1 at the eye.
void hands_show(const Game &, uint8_t kind, float sights, const Frame &weapon, Scene &);

// The same of all else: arms and weapon as the game holds them, moved by `moved`; tells where the weapon is then. Gloves become one on each hand: `held`, which has to be
// set before, and `other`.
void hands_carry(const Game &, uint8_t kind, const Frame &moved, Frame &weapon, Scene &);

} // namespace play
