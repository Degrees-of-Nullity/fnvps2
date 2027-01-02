// The new land as it is drawn: everything once in the store (pool.h), and for the place where one is a table of what is to be seen from
// there (docs/map.md, design C; format/shapes.md). The table is made when one comes to another place; a picture only looks through it.
#pragma once
#include "combat.h"
#include "land_light.h"
#include "packet.h"
#include "pool.h"
#include "shapes.h"

constexpr uint32_t LAND_STANDS = 1024; // units of a place for which others stand in
constexpr uint32_t LAND_THINGS = 1536, LAND_BATCHES = 4608, LAND_TEXTURES = 320; // of a place
constexpr uint32_t LAND_BLOCK_QWORDS = 6;  // of a thing: its matrix, the way to the sun, and the order to begin
constexpr uint32_t LAND_CARD_CORNERS = 12, LAND_CARDS_BYTES = 3 * (48 + 16 * packet_qwords(LAND_CARD_CORNERS));

enum class LandKind : uint8_t { SHAPE, GROUND, CARD };
struct LandThing {
    Frame frame; // from its own space to that of the land, whose zero is LandTable::origin
    float low[3], high[3], towards[3];
    float middle[3], reach; // a ball around it, in the land
    uint32_t first, count; // of its batches
    const uint32_t *block; // of this picture, when it is seen and turned; behind it lies one more for each of its layers
    LandKind kind;
    bool haze : 1, goes : 1; // goes: it is of the place before this one, and is drawn until it has faded
    bool gone : 1;         // it was taken or switched off (play_loose): nothing of it is drawn
    uint8_t layers : 2;    // the most that a batch of it has (land_layer)
    uint8_t cell;          // where it stands: two cells have the same number only when they are 16 apart
    uint32_t id;           // the same in the tables of all places: ground first, then what stands on it
};
// What is not the same in the place before it does not change at once: what comes fades in over what was there, and only then that goes. They take
// turns, so that only two of them are drawn twice at the same moment. What stands in for each other has the same turn: a thing's own shapes, and all of
// a cell that is merged in one of the two places. The ground that was there goes in the last turn, when all that comes is there: its edges fit no other.
constexpr uint32_t FADE_TURNS = 7, FADES = 1 + 2 * FADE_TURNS; // 0: it stays; then those that come, by their turn; then those that go
constexpr uint32_t FADE_PART = 5, FADE_ALL = (FADE_TURNS + 1) * FADE_PART; // pictures: of coming or going, and of all of it
constexpr uint8_t FADE_WHOLE = 128;
struct LandBatch {
    uint32_t at;      // in the store: a RoomBatch, whose packet is counted from the store's beginning too. Of a card: in LandTable::cards
    uint16_t thing : 12, fade : 4;
    uint16_t texture;
};
static_assert(LAND_THINGS <= 1 << 12 && FADES <= 1 << 4);
// So many surfaces lie under it, as the wall under a sign; for each it is drawn a little nearer than it is.
inline uint32_t land_layer(const RoomBatch &b) {
    uint32_t own;
    memcpy(&own, &b.zero, 4);
    return own >> 1 & 3;
}
struct LandTable {
    LandThing *things;
    LandBatch *batches;   // of each thing together
    uint16_t *order, *turn; // the batch that is drawn as the n-th, and when each is: solid ones, then those that cover, then those that add light; each by texture
    uint8_t *seen;        // of the n-th that is drawn, in this picture: 1, and 2 when some of it may have to be cut
    uint32_t *textures;   // the units; a card is its own. `textures[i]` belongs to the i-th place in graphics memory
    uint32_t fitted;      // patches of ground whose edges were changed for this table
    bool edges_wait;      // some still fit the ground of the place before, which is drawn until all that comes is whole
    uint8_t *cards;       // the three that all are made of (LAND_CARDS_BYTES, on 16 bytes): with the picture's halves beside or above each other, and a tree
    uint32_t thing_count, batch_count, texture_count, first_cover, first_add;
    uint32_t hide;        // for tests: a bit for each LandKind that is not drawn
    uint32_t *stands;     // the units that stand in for one that is not there yet, and how many
    uint32_t stand_count;
    uint32_t *going;      // the units of the place before it that this one does not have: they stay in the store while something fades (LAND_STANDS)
    uint32_t going_count;
    uint8_t fade[FADES];  // of what is drawn how: 0 not at all, FADE_WHOLE as if nothing were, between them mixed with what is behind it
    uint32_t clock;       // pictures since it is shown
    bool fading;
    uint32_t room;        // blocks of graphics memory for its pictures. What goes needs its own: when they do not fit all changes at once
    int32_t place[2];
    float origin[3];
    LandLight light;
    const uint8_t *memory; // the store's
};

// Where the things of a place are listed. Null: nobody can be there. `list` is the payload of the unit that terrain_list names.
struct LandPlace {
    const uint8_t *uses, *units;
    uint32_t use_count, unit_count;
};
uint32_t terrain_list(const ShapesHeader *file, int32_t x, int32_t y); // the unit, or SHAPES_NONE
bool terrain_place(const uint8_t *list, int32_t x, int32_t y, LandPlace &out);
inline uint32_t terrain_unit(const LandPlace &p, uint32_t i) {
    uint32_t v;
    memcpy(&v, p.units + 4 * i, 4);
    return v;
}

// The bytes that a unit takes in the store: ground keeps the heights along its edges behind what the file has.
uint32_t terrain_bytes(const ShapesUnit &u);
// Once: the light and the cards.
void terrain_begin(LandTable &t, const ShapesHeader *file);
// Makes a patch of ground (SHAPES_MADE), as the file would have it; `to` has the unit's ram_bytes, `from` is the payload of the unit that it is made
// from, or null for a whole cell. False: it cannot be made from that.
bool terrain_make(const ShapesHeader *file, const ShapesUnit &u, const uint8_t *from, uint8_t *to);
// Makes a unit that has just come ready to be drawn. `at`: where it lies in the store.
void terrain_ready(const ShapesHeader *file, uint8_t *memory, uint32_t at, uint32_t unit, const float origin[3]);
// The unit that can be shown in place of one that is not there: the same shape or picture, finer or coarser. SHAPES_NONE: none is there.
uint32_t terrain_stand(const ShapesHeader *file, const Pool &pool, uint32_t unit);
// The number that the game gave to a thing of a table; 0: it has none, for it is ground or merged.
uint32_t terrain_number(const LandThing &x);
// The table for a place, all of whose units are there or have a stand-in. It is made in parts: what one part of it has to know from the last.
struct LandBuilding {
    enum Part : uint8_t { TEXTURES, GROUND, THINGS, FADING, READY } part;
    const LandTable *before; // what is drawn until then, or null: nothing fades
    uint32_t own_things, own_batches, own_textures, blocks, old; // without what goes; of graphics memory; of the things before
    uint16_t place_of_old[LAND_TEXTURES];
    uint32_t merged[8]; // a bit for each number of a cell: something is merged there, in this place or in the one before
    const ShapesHeader *file;
    const Pool *pool;
    LandPlace p;
    LandTable *t;
    uint32_t first[9], cards, pictures; // where each kind begins among the units of the place, and how many
    uint32_t next, use_at;              // of the part
    uint32_t last_id, last_key, last_place;
    const ShapesThing *things, *thing;
    uint32_t standing;
    uint8_t stage[LAND_TEXTURES + 1]; // 0 solid, 1 covers, 2 adds light
};
// Its place is in the table already. A message: a unit is not there, or it has too many.
const char *terrain_begin_table(LandBuilding &g, LandTable &t, const ShapesHeader *file, const Pool &pool, const LandPlace &p, const LandTable *before);
// Goes on with the next `most` of its pictures, patches and things. True: all are in the table, or `problem` says why not.
bool terrain_go(LandBuilding &g, uint32_t most, const char *&problem);
// The rest, when nobody draws from the table before it any more: the edges of the ground, which that one may share, and the order. Its scratch
// memory is there once.
void terrain_end(LandBuilding &g);
// Lays the edges of the table's ground on those beside them. Of a patch that `before` has as well they stay as they are, and `edges_wait` says so:
// that one goes only in the last turn. Nobody may draw from the store meanwhile.
void terrain_edges(LandTable &t, const ShapesHeader *file, const Pool &pool, const LandTable *before);
// How much of each kind is to be seen at LandTable::clock.
void terrain_fade(LandTable &t);
// The blocks of graphics memory that a picture takes with its palette.
uint32_t terrain_blocks(const uint8_t *picture);

// The grain of the ground far away, which has no picture of its own: brightness alone, 1 on the average, and no edge where it begins again.
constexpr uint32_t GRAIN_SIDE = 64, GRAIN_BYTES = GRAIN_SIDE * GRAIN_SIDE / 2; // 4 bits a dot
void terrain_grain(uint8_t pixels[GRAIN_BYTES], uint32_t palette[16]);
// Says of all that is drawn from that a picture is made of it.
void terrain_drawn(const LandTable &t, const LandPlace &p, Pool &pool);
