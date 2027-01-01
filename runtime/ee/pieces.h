// The land outdoors on the console: two of its pieces in memory, one drawn, the other read and built while the game
// goes on. What happens when is decided in core/land.h. The whole land is one room for everybody else.
#pragma once
#include "land.h"
#include "renderer.h"

// Finds the file and keeps its index, for good. Once, before region_start. False: there is none; a message: it is damaged.
bool pieces_open(const char *name, const char **problem);
const LandHeader *pieces_index();
const Land *pieces_land(); // which piece is drawn and where there is ground; null: nobody is outdoors

// Someone comes to stand at `feet`, outdoors. Takes memory for two pieces from the region, waits for the first, and makes it the
// set's room. Then load the rest of the set, and renderer_load. A message when it does not work.
const char *pieces_enter(const float feet[3], RoomSet &set);
// Makes the drawn piece the set's room. Nothing when nobody is outdoors.
void pieces_show(RoomSet &set);
// Once a picture, after everybody has moved and before the picture is made. Returns the room to use from now on. When it is
// another one than before, its solids have taken the place of the old ones; nobody has moved.
const RoomHeader *pieces_turn(const float feet[3], float yaw, float dt);
// For everybody who has moved outdoors, `before` being where he was: takes back a step to where there is no ground.
bool pieces_keep(float feet[3], const float before[3]);
// Before region_reset. Waits, at most for the piece of a file that is on its way. No harm when nobody is outdoors.
void pieces_leave();

// For tests on the PC, beside report.h; found by the symbol `pieces`.
struct Pieces {
    u32 outdoors, now, other, state; // state: of `other`, as Beside
    u32 exchanges, reads, failed, left, kept; // left: given up; kept: steps taken back
    u32 read_us, most_read_us;   // of a piece, the last and the longest
    u32 unpack_us;               // the longest share of the unpacking in one picture
    u32 check_us, build_us, exchange_us; // the longest: one check, one picture's share of the building, one exchange
    u32 fallen;                  // pictures in which the player is far below all ground
    float beyond, most_beyond;   // how far the player is outside of the drawn square
    u32 ready, ready_us, most_ready_us; // how many could be drawn, and the time from asking for one until then: all together, and the longest
};
extern "C" volatile Pieces pieces;
