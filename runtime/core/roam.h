// What of the new land has to be in the store while one walks, and what is read next (docs/map.md, M4). Reads and draws nothing.
#pragma once
#include "terrain.h"

constexpr uint32_t ROAM_WISHES = 8192;
constexpr uint32_t ROAM_STORE = 6 * 1024 * 1024; // the console's: law 57.9; with 5 one waits up to two minutes for a place, with 7 not less often than with 6
constexpr uint8_t ROAM_LATER = 10; // a rank is this much later when something stands in for the unit
constexpr uint32_t ROAM_AGAIN = 20; // pictures before a table is made again only because it can be better
constexpr uint32_t ROAM_SPAN = 64, ROAM_GAP = 40, ROAM_AT_ONCE = 128; // sectors read at a time, those between two units that are read for nothing; units

struct Roam {
    const ShapesHeader *file;
    Pool *pool;
    int32_t place[2], shown[2]; // where one is; whose table is drawn
    bool showing;
    struct Wish { uint32_t unit, sector, bytes; }; // which of its copies on the disc is read: the one that lies next to the list of the place
    Wish *wished;                                  // the units that have a rank
    uint32_t count;
    uint32_t ready;             // so many units of the place are known to be there, or to have a stand-in
    const LandTable *table;     // what is drawn: its stand-ins stay
    uint32_t since;             // the picture when it was made
    bool better;                // something has come that a stand-in is drawn for
    uint8_t full;               // for this rank and those after it there is no room
    uint8_t way;                // which of eight ways one goes
    uint32_t span, gap;
    uint8_t turns[10];
    float origin[3];
    bool make;                  // something may be there now from which ground can be made
    bool changed;               // the ranks have to be given anew
};
struct RoamRead {
    uint32_t sector, sectors, count;
    struct { uint32_t unit, from, bytes; } of[ROAM_AT_ONCE]; // from: bytes after the beginning of the read
};

void roam_start(Roam &r, const ShapesHeader *file, Pool &pool, Roam::Wish *wished, const LandTable &table); // ROAM_WISHES; the table that is drawn, with its origin
// Before each picture: where one is, and which way one goes.
void roam_at(Roam &r, const float feet[3], float yaw);
// How many places the one that is drawn, or will be, is away from somebody who stands where the file has no list; 0: it has one.
uint32_t roam_off(const Roam &r, const float feet[3]);
// A unit has come from the disc.
void roam_came(Roam &r, uint32_t unit);
// Makes one patch of ground whose cell has come. False: there is none, for now.
bool roam_make(Roam &r, uint32_t drawn);
// Whether the table is to be made anew: for the place where one is there is all, or a stand-in, and it is not shown; or it is shown with stand-ins,
// and better things have come.
bool roam_ready(Roam &r, LandPlace &place);
// It is shown from now on.
void roam_shown(Roam &r);
// The table that is drawn and the one that is made beside it, and of which places they are.
struct RoamTables {
    LandTable drawn, made;
    LandPlace place, coming;
    LandBuilding building;
    bool making, hurry; // hurry: the next one is ready, and waits only until this one has faded in
};
enum class RoamMakes : uint8_t { NOTHING, GOES_ON, DONE };
// Goes on with `most` more things of the table of the place where one is, when roam_ready says so. DONE: then roam_change, as soon as nobody draws
// from the table before it. With a `problem` nothing changes, and it is begun again the next time.
RoamMakes roam_table(Roam &r, RoamTables &t, uint32_t most, const char *&problem);
void roam_change(Roam &r, RoamTables &t);
// Before each picture, and before anything is thrown out of the store for it: `pictures` more have gone since the last (1; 0 for a test that looks
// at one moment). What fades stays in the store, and what a table that is being made draws from.
constexpr uint32_t ROAM_HURRY = 3; // so much faster when the next one waits
void roam_fade(RoamTables &t, Pool &pool, uint32_t pictures);
// After roam_fade: all ground that comes is whole and what was there begins to go, so the edges of what stays turn from that to this. Not while
// somebody draws.
bool roam_edges_due(const RoamTables &t);
void roam_edges(const Roam &r, RoamTables &t);
// The next read, with room in the store for all of its units, which are coming from now on. `head`: the sector where the drive is; `most`:
// sectors that one read may have; `drawn` as for pool_take. False: nothing is missing, or there is no room.
bool roam_next(Roam &r, uint32_t head, uint32_t most, uint32_t drawn, RoamRead &out);
