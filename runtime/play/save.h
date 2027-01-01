// A save: all that the story has come to, where the player stands, what is in the hand, and the options (format/save.md). Knows no card:
// keeper.h says when it is written where.
#pragma once
#include <stdint.h>

#include "lz4_pack.h"
#include "quick.h"
#include "story.h"

namespace play {

struct Game;

constexpr uint32_t SAVE_VERSION = 10; // which release wrote which: format/save.md
struct SaveTitle { // what the player is shown of a save
    char name[32];    // of the player, with a zero at the end
    uint32_t seconds; // played
    story::Form place;
    uint16_t level;
    story::Form quick[QUICK], aid; // what left, right and up bring (quick.h); 0 in saves from before one could choose
    uint8_t last, told;
    uint8_t zero[10];
};
struct SaveHeader { // behind it the state of the story, packed: what differs from a new game
    char magic[4]; // SAVE
    uint32_t version;
    uint32_t sum;   // CRC-32 of all behind this number
    uint32_t bytes; // of the file
    uint32_t serial; // the higher, the newer
    uint32_t story, state; // CRC-32 of the story file; bytes of the state
    float feet[3], yaw, pitch;
    uint8_t turning, swapped, subtitles, out; // out: the weapon is in the hand
    uint8_t effects, music; // 1 more than their loudness; 0: a save from before there was a choice
    uint8_t zero[10];
    SaveTitle title;
};
static_assert(sizeof(SaveTitle) == 64 && sizeof(SaveHeader) == 128);

// No save is larger. `state`: story::Story::needs of the file.
constexpr uint32_t save_most(uint32_t state) { return uint32_t(sizeof(SaveHeader)) + lz4_most(state); }

// The story can be left now and gone on with: nobody speaks or fights, no page is open, nothing flies.
bool save_can(const Game &);
// Between two steps. `story`: CRC-32 of the story file. `to`: save_most bytes on 64; `work`: as many as the state has, on 16; `table`: LZ4_TABLE
// numbers. Returns the bytes of the file. It has no number yet.
uint32_t save_make(const Game &, uint32_t story, void *to, void *work, uint32_t *table);
void save_number(SaveHeader &, uint32_t serial);
// Whether what was read is a whole save, of whatever version: magic, version, sum, bytes, serial and title stay where they are in every one.
bool save_whole(const void *from, uint32_t bytes);
// The same, and of this version and this story. There may be more behind it.
bool save_good(const void *from, uint32_t bytes, uint32_t story, uint32_t state);
// A game that goes on from there; `from` is good. `memory` as for play_begin. Afterwards the room is to be loaded.
void save_take(Game &, const story::Header *file, void *memory, const void *from, void *work);

// The state of the story as one goes on from it: the doors that somebody would still shut are shut. For keep.cpp, too.
void save_copy(const Game &, void *to);

} // namespace play
