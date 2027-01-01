// Saves as the player meets them: what title and pause choose (menu.h) is done with what is in a save (save.h) and in which order cards are
// used (keeper.h). Whoever has the cards does what keeper_next asks, in their own time.
#pragma once
#include "keeper.h"
#include "menu.h"

namespace play {

struct Game;

struct Saves {
    Keeper keeper;
    const story::Header *file;
    void *memory; // of the story, as for play_begin
    void *made;   // a save is put together here, on 64
    uint32_t story;
    Choice pending;
    uint8_t pending_pick;
};
struct SaveIcon { // for the console's own list of what is on a card; null: there is none
    const void *icon, *sys;
    uint32_t icon_bytes, sys_bytes;
};

uint32_t saves_needs(const story::Header *); // bytes at `made`, and at `there`
// `there`: what is read from a card, on 64.
void saves_start(Saves &, const story::Header *, void *memory, void *made, void *there, const SaveIcon &);
// After each play_step, with what was chosen in it. True: another game is there now; its room is to be loaded.
// When `pic_busy`, any card choice is retained until the background title picture read finishes (#180.3).
bool saves_step(Saves &, Game &, Choice, bool pic_busy = false);

} // namespace play
