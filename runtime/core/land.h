// The land outdoors: squares, each with a room file of all that can be seen from inside it (format/land.md). One of
// these pieces is drawn, another one is read ahead or was drawn before. This decides which; it reads and draws nothing.
#pragma once
#include "packed.h"
#include "room.h"

struct LandHeader {
    char magic[4]; // LAND
    uint32_t version, bytes; // of the index: the header and the table after it
    uint32_t across, down;
    float low[2], side; // of the first square, and of each
    float reach;        // the solids of things go this far beyond a square; ground goes farther
    float start[3], yaw;
    uint32_t most_bytes, most_batches, most_vertices, most_textures, most_changes; // of any piece; changes of texture
    uint32_t most_memory; // that any piece takes, whole sectors; packed ones need a little more than their bytes. 0: most_bytes
    RoomSpot light;       // on people and things that move
    uint32_t zero[3];
};
struct LandPiece {
    uint32_t sector, bytes; // from the start of the file; bytes 0: nobody can be there
    float origin[3];        // the places of its batches and vertices are counted from here, all others from the world's
    uint32_t packed, room;  // as PackedHeader has them (packed.h); 0: it is not packed
    uint32_t zero;
};
static_assert(sizeof(LandHeader) == 96 && sizeof(LandPiece) == 32);

// A message when the first `size` bytes of the file are damaged, otherwise null.
const char *land_check(const LandHeader *file, uint32_t size);
inline const LandPiece *land_pieces(const LandHeader *file) { return reinterpret_cast<const LandPiece *>(file + 1); }
// The piece of the square one is in; -1: there is none.
int land_square(const LandHeader *file, const float at[3]);
// The piece to begin with for whoever comes to stand there: beyond the last squares there is ground for a while, of the nearest one. -1: there is none.
int land_home(const LandHeader *file, const float at[3]);
// How far a place is outside of a piece's square.
float land_beyond(const LandHeader *file, int piece, const float at[3]);

// The memory that any piece needs, covering whole 2,048-byte sector reads of packed pieces.
uint32_t land_memory(const LandHeader *file);

// A piece on its way from the disc: it is read to the end of its memory and unpacked to the beginning.
struct Coming {
    PackedHeader head;
    const uint8_t *to; // where it is read to
    Lz4 z;
    bool looked; // whether its header is what the index says
};
Coming coming_start(const LandPiece &p, uint8_t *memory);
// Goes on when `read` bytes are there, and stops after about `most` more. 1: the piece is there whole, -1: it is damaged.
int coming_go(Coming &c, const LandPiece &p, uint32_t read, uint32_t most);

// A piece that has just been read, `size` bytes of it: a message when it is damaged or not what the index says.
const char *land_piece_check(const LandHeader *file, const RoomHeader *room, uint32_t size);

// What happens in the other half of the memory. LEAVING: a read is given up, but not over yet.
enum class Beside : uint8_t { EMPTY, READING, LEAVING, BUILDING, READY };
struct Land {
    const LandHeader *file;
    int now, other; // the piece that is drawn, and the one beside it; -1: none
    Beside beside;
    float last[3], way[2]; // where one was, and the way one goes: units a second, smoothed
    int wish;              // the piece that is wanted next
    float wished, pause;   // since when; how long nothing is read after a read that failed
};
// What the caller has to do now. READ: read `other` into the free half; what was in it is lost. LEAVE: stop reading.
// EXCHANGE: `now` and `other` have just changed places; from this picture on `now` is drawn.
enum class LandDo : uint8_t { NOTHING, READ, LEAVE, EXCHANGE };
enum class LandNews : uint8_t { READ, FAILED, BUILT }; // FAILED: also the end of a read that was given up

void land_start(Land &land, const LandHeader *file, int piece, const float feet[3]);
// Once a picture, after everybody has moved. `yaw`: where one looks.
LandDo land_step(Land &land, const float feet[3], float yaw, float dt);
void land_told(Land &land, LandNews news);
// Whether the drawn piece has all that is solid around a place. Whoever is where it has not must wait and not fall.
bool land_ground(const Land &land, const float at[3]);
// How far one sees along `dir` (of length 1) from a place that has ground, at most `far`: no farther than the solids of things go. Beyond
// that a hill or a house may be drawn that nothing knows of.
float land_sees(const Land &land, const float from[3], const float dir[3], float far);
// Whether the land ends there: no piece of it has ground at this place, whichever is loaded.
bool land_ends(const LandHeader *file, const float at[3]);
// After moving: takes back a step that leads farther from the drawn piece than its solids go, and returns true then.
// That happens at the end of the world, and where the disc has failed for long.
bool land_keep(const Land &land, float feet[3], const float before[3]);
