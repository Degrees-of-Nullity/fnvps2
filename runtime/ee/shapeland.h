// The new land on the console: its shapes, grounds and pictures come from the disc into a store while one walks (core/roam.h, core/pool.h), and
// what is seen from a place is drawn as soon as all of it is there (core/terrain.h). The land in pieces (pieces.h) stays beside it for all that
// is not drawn: what one walks on, the doors, the light on people, and the sky.
#pragma once
#include "renderer.h"
#include "roam.h"

// Finds the file and keeps its index, for good. Once, before region_start. False: there is none; a message: it is damaged.
bool shapeland_open(const char *name, const char **problem);
// Somebody comes to stand at `feet`. Takes memory from the region, waits until the place is there, and joins it to the set. Then renderer_load,
// and shapeland_turn. Nothing when there is no such file.
const char *shapeland_enter(const float feet[3], float yaw, RoomSet &set);
// Once a picture, after pieces_turn and before the picture is made. True: it draws another table than before, which knows nothing of what is gone.
bool shapeland_turn(const float feet[3], float yaw);
LandTable *shapeland_table(); // that is drawn; null: there is none
// Before region_reset.
void shapeland_leave();

// For tests on the PC, beside report.h; found by the symbol `shapeland`.
struct ShapeLand {
    u32 on, reads, sectors, units, failed;
    u32 shown, waits;     // changes of the place that is drawn; pictures made while the place where one is was not there yet
    u32 store_kib, used_kib, thrown;
    u32 things, batches, textures, vram_kib; // of the place that is drawn
    u32 build_us, upload_us, unpack_us, rank_us; // the longest
    u32 enter_us, made, end_us, wait_us;
    u32 hold, hide; // from the PC: 1: the place held_at is drawn, wherever one stands; a bit for each LandKind that is not drawn
    int held_at[2];
    u32 why[4]; // of the last table that failed: the message's tenth letter, the part, how far, stand-ins
    u32 fades, going;  // changes in which something faded; most units of the place before that stayed for it
    u32 clock_most;    // from the PC: the fade stops one picture before this one; 0: it does not
    u32 at_once;       // from the PC: 1: nothing fades, to compare
    u32 turn_us;       // the longest time for all of it in one picture
    u32 off, off_most; // pictures made while one stands where the file has no list (57.11), and how many places away the one that is drawn is, at most
};
extern "C" volatile ShapeLand shapeland;
