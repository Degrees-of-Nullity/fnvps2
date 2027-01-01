// Where one can walk, as triangles that know their neighbours, and the way from anywhere to a goal: in CASTnn.DAT, read
// together with the room. See format/ways.md. One search from a goal serves everybody who goes there, and it may take
// several steps: who is nearer to the goal has the answer first.
#pragma once
#include <stdint.h>

struct WaysHeader {
    char magic[4]; // WAYS
    uint32_t version, bytes, points, tiles, areas;
    uint32_t point_offset, tile_offset;
    float origin[2], cell; // squares, to find the triangles at a point
    uint32_t across, down, start_offset, index_offset, zero;
};
struct WaysTile {
    uint16_t corner[3]; // anticlockwise seen from above
    uint16_t beside[3]; // behind the edges 0-1, 1-2, 2-0; WAYS_NONE: nothing
    uint16_t area;      // all with the same number hang together
    uint16_t bits;
};
static_assert(sizeof(WaysHeader) == 64 && sizeof(WaysTile) == 16);
constexpr uint16_t WAYS_NONE = 0xffff;
constexpr uint32_t WAYS_RIM = 1;  // shifted by a corner: it lies on the rim of the map
constexpr uint32_t WAYS_SEAM = 8; // shifted by an edge: what is behind it has corners of its own there

constexpr int WAYS_GOALS = 16;    // at once: one for each of a room's people, the player of code, and some just left
constexpr int WAYS_SETTLED = 96;  // triangles that a search goes on by in a step
constexpr int WAYS_AHEAD = 32;    // edges that a walker looks ahead
constexpr float WAYS_CLEAR = 21.0f; // kept from the rim: a body and a little

// A message when a file of `size` bytes is damaged, otherwise null.
const char *ways_check(const WaysHeader *file, uint32_t size);

struct WayGoal {
    uint16_t tile;          // WAYS_NONE: free
    float at[3];
    uint32_t asked;         // in which step last
    uint32_t lacks, since;  // in which step last without an answer, and since when
    uint8_t *next;          // for each triangle, in 2 bits: the edge that leads on; 3: no answer
};
struct Ways {
    const WaysHeader *file; // null: nothing is known
    WayGoal goals[WAYS_GOALS];
    int searches;           // for which goal; -1: none
    uint32_t number;        // another one with every file
    uint32_t step;
    mutable uint32_t looked; // triangles since the step began
    // Of the search.
    float *far;             // the way from a triangle's edge to the goal
    uint16_t *heap, *place; // the nearest first; where in the heap, or one of two marks
    uint8_t *edge;
    int waiting;            // in the heap
};
// What a walker keeps between two steps. All zero at first.
struct Traveller {
    uint16_t tile, to;      // where it is, and its goal
    uint32_t of;            // Ways::number when the rest was found out
    bool ended;             // was at `end`: straight on from there
    float goal[3], end[3];  // end: where the map comes nearest to the goal
};
enum class Way : uint8_t {
    NONE,  // the map has no way
    LATER, // not known yet
    FOUND
};

uint32_t ways_needs(const WaysHeader *file); // bytes; 0 for null
void ways_open(Ways &, const WaysHeader *file, void *memory); // on 16
// Once before everybody asks.
void ways_step(Ways &);
// Where somebody at `at` who wants to go to `goal` walks to now, in a straight line. A goal beside the map is reached over the place
// where the map comes nearest to it.
Way ways_to(Ways &, Traveller &, const float at[3], const float goal[3], float aim[3]);
// The triangle at a point, on the floor nearest in height; of those in `area` only, if it is not WAYS_NONE. When there is none,
// the nearest one within `reach`. `on`: the nearest point of it.
int ways_tile(const Ways &, const float at[3], float reach, uint16_t area, float on[3]);
inline uint16_t ways_area(const Ways &w, int tile) { return reinterpret_cast<const WaysTile *>(reinterpret_cast<const uint8_t *>(w.file) + w.file->tile_offset)[tile].area; }
