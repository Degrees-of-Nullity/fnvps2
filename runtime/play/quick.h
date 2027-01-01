// What the d-pad brings while one plays (laws 24.16 and 24.17, proofs/tla/Quick.tla): places for weapons on left and right, and one thing to take
// on up. The player chooses them in the bag; nothing fills by itself, and a place waits for what is gone. The functions are the steps of the model.
#pragma once
#include "story.h"

namespace play {

constexpr int QUICK = 5;
struct Quick {
    story::Form weapon[QUICK], aid; // 0: none is chosen
    uint8_t last;                   // the place that was used last
    uint8_t told;                   // what the player has been told: QUICK_TOLD_...
};
// In the bag, of weapons and of what one takes, when it was opened before; the same while it is open now; and that one can choose, when hurt.
enum : uint8_t { QUICK_TOLD_WEAPON = 1, QUICK_TOLD_AID = 2, QUICK_SEES = 4, QUICK_TOLD_HURT = 16 };
// The place of a weapon, -1: it has none.
int quick_at(const Quick &q, story::Form weapon);
// Whether a press can bring it now: the player has it, and it is not broken.
bool quick_usable(const story::Story &s, story::Form weapon);
// Where a press to the left (-1) or right (1) goes with `hand` in the hand; -1: no place can be used.
int quick_goes(const Quick &q, const story::Story &s, story::Form hand, int way);
// `weapon` was taken into the hand from the bag.
void quick_book(Quick &q, story::Form weapon);
// The button of the bag: gives a thing its place, or takes it away. False: all places are taken by what the player has.
bool quick_choose(Quick &q, const story::Story &s, story::Form thing);
// What was read from a save, without what cannot be: a thing of another kind, one twice, a place that is not there.
void quick_right(Quick &q, const story::Story &s);

} // namespace play
