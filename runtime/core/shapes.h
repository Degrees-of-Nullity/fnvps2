// The shapes land file, version 1, as it lies in memory (format/shapes.md): the index, which stays in memory, and
// the payloads of its units, which come and go. No PS2 headers here: the files in core/ are also compiled and
// tested on the PC.
#pragma once
#include "packed.h"
#include "room.h"

constexpr uint32_t SHAPES_SECTOR = 2048;

struct ShapesHeader {
    char magic[4];
    uint32_t version, index_bytes;
    float place_side, cell_side, reach;
    int32_t place_low[2];
    uint32_t place_across, place_down;
    int32_t cell_low[2];
    uint32_t cell_across, cell_down;
    uint32_t store_bytes, max_unit_memory;
    uint32_t unit_count, unit_offset;
    uint32_t replica_count, replica_offset;
    uint32_t model_count, model_offset;
    uint32_t list_blocks, list_offset;
    uint32_t cell_offset, thing_count;
    float start[3];
    float yaw;
    RoomSpot light;
    // The light of the day that the file was made for, after its grade: on a surface that faces along the unit vector n it is
    // ambient + sun * max(0, n . towards). 1 leaves a texture as it is; towards is a unit vector to the sun in the world.
    float ambient[3], sun[3], towards[3];
    uint32_t coarse_offset, zero[2]; // ShapesCoarse
};

enum ShapesKind : uint8_t { SHAPES_SHAPE = 0, SHAPES_CARD, SHAPES_TEXTURE, SHAPES_GROUND, SHAPES_SOLID, SHAPES_CELL, SHAPES_LIST, SHAPES_FAR };
constexpr uint32_t SHAPES_NONE = 0xffffffff;
constexpr uint16_t SHAPES_PACKED = 1, SHAPES_RESIDENT_BASE = 2;
constexpr uint16_t SHAPES_MADE = 4; // a patch of ground: it has no copy on the disc, the engine makes it (terrain_make) from `fallback_unit`, or from the table below

struct ShapesUnit {
    uint8_t kind, level;
    uint16_t flags;
    uint32_t key, ram_bytes, room_bytes;
    uint32_t fallback_unit, first_replica, replica_count, crc;
};
struct ShapesReplica {
    uint32_t sector, disc_bytes;
};
struct ShapesModel {
    float low[3], high[3];
    uint16_t shape_count;
    uint8_t flags, has_solid;
    uint32_t solid_unit;
};
// The sixth byte of a use in a list: in its lower half the level of the shape, or that it is a card; in its upper half how many
// bytes of mask follow, 1 to 8, so that a list can be read before the shapes are there. A card has one, of value 1.
constexpr uint8_t SHAPES_CARD_LEVEL = 15;

struct ShapesListBlock {
    int16_t bx, by;
    uint32_t unit;
    uint16_t present, zero;
    uint32_t rest;
};

// The heads of the payloads; what follows each is said in format/shapes.md.
struct ShapesShape { // SHPL
    char magic[4];
    uint32_t version, groups, batches, corners, packet_offset;
    float error;
    uint32_t zero;
};
struct ShapesGroup {
    uint32_t first_batch, batches;
    float min[3], max[3];
};
struct ShapesCard {
    char magic[4];
    uint32_t version;
    uint16_t width, height;
    float half_width, height_z;
    uint32_t zero;
};
struct ShapesTexture {
    char magic[4];
    uint32_t version;
    uint16_t width, height;
    uint8_t bpp, kind;
    uint16_t zero;
};
struct ShapesGround {
    char magic[4];
    uint32_t version;
    int16_t cell[2];
    uint8_t patch, step, distant, zero;
    uint32_t batches, corners, packet_offset;
    uint32_t rest; // zero
};
// What patches are made from. Number 16 is a whole cell with steps of 16 or 32, from a table that is always there; the others from a unit of their
// cell: 17 for those with textures, 18 for distant ones. Heights count 8 units.
constexpr uint32_t SHAPES_WHOLE = 16, SHAPES_NEAR = 17, SHAPES_DISTANT = 18;
struct ShapesCoarse {
    int32_t low[2];
    uint32_t across, down; // cells, row by row behind this
};
struct ShapesCoarseCell {
    int16_t height[9];  // at the points (0, 16, 32) x (0, 16, 32), y first
    uint8_t color[9][3];
    uint8_t there, zero[2];
};
struct ShapesNear {
    char magic[4]; // GNEA
    int16_t cell[2];
    uint8_t textures, zero[7]; // so many ShapesNearTexture; then 33 x 33 heights, as many colours, and which texture each square has for steps of 1, 2, 4 and 8, in 4 bits
};
struct ShapesNearTexture {
    uint32_t key;
    uint16_t factor[3], zero; // a corner's colour is its own times this / 256
};
struct ShapesDistant {
    char magic[4]; // GFAR
    int16_t cell[2];
    uint32_t zero[2]; // then 17 x 17 heights at every second point, and as many colours
};
static_assert(sizeof(ShapesCoarse) == 16 && sizeof(ShapesCoarseCell) == 48 && sizeof(ShapesNear) == 16 && sizeof(ShapesNearTexture) == 12 && sizeof(ShapesDistant) == 16);
struct ShapesSolid {
    char magic[4];
    uint32_t version, grid_bytes, zero;
};
struct ShapesCell {
    char magic[4];
    uint32_t version;
    int16_t cell[2];
    uint32_t things;
    uint8_t has_heights, zero[3];
    uint32_t heights_offset;
};
struct ShapesThing {
    uint32_t id, model;
    float at[3], scale;
    int16_t quat[4];
};
struct ShapesList {
    char magic[4];
    uint32_t version;
    uint16_t count, zero;
    uint32_t offsets_end;
};
constexpr uint32_t SHAPES_HEIGHTS = 33 * 33 * 2 + 2; // the heights of a cell, padded to 4 bytes as the format says

static_assert(sizeof(ShapesHeader) == 176 && sizeof(ShapesUnit) == 32 && sizeof(ShapesReplica) == 8);
static_assert(sizeof(ShapesModel) == 32 && sizeof(ShapesListBlock) == 16);
static_assert(sizeof(ShapesShape) == 32 && sizeof(ShapesGroup) == 32 && sizeof(ShapesCard) == 24);
static_assert(sizeof(ShapesTexture) == 16 && sizeof(ShapesGround) == 32 && sizeof(ShapesSolid) == 16);
static_assert(sizeof(ShapesCell) == 24 && sizeof(ShapesThing) == 32 && sizeof(ShapesList) == 16);


// Group counts for LIST uses when a list unit is checked by itself: model of each placed thing, and groups of a shape level.
struct ShapesShapeGroup {
    uint32_t model, shape;
    uint8_t level, groups;
};
struct ShapesGroups {
    const uint32_t *thing_models;
    uint32_t things;
    const ShapesShapeGroup *shapes;
    uint32_t shape_count;
};

// A message when the first `size` bytes of the file, its index, are damaged (rules 1 to 8), otherwise null. The index
// lies in memory whose address is a multiple of 4, as does every payload; `file_size` is how long the file is on the disc.
const char *shapes_check(const ShapesHeader *file, uint64_t size, uint64_t file_size);
// A message when the first bytes of a packed unit on the disc do not say what its entry says (rule 4), otherwise
// null. It comes before anything is unpacked: the unpacker believes the head, so the head is compared with the index.
const char *shapes_head_check(const ShapesHeader *file, uint32_t at, uint32_t replica, const PackedHeader &head);
// A message when the payload of unit `at`, unpacked in a buffer of `size` bytes, is damaged (rule 9), otherwise null.
// The index must have passed shapes_check.
const char *shapes_unit_check(const ShapesHeader *file, uint32_t at, const uint8_t *payload, uint64_t size,
                              const ShapesGroups *groups = nullptr);
// How many bytes of work shapes_whole_check needs for a file whose index passed shapes_check.
uint64_t shapes_work_bytes(const ShapesHeader *file);
// The converter's, on a file that is whole in memory: the index, every copy of every unit as the disc has it, what
// the uses of every place say (rule 9), and whether every place with its neighbours fits in the store (rule 10). A
// message, or null when the file may be used.
// `work` has shapes_work_bytes(file) bytes, with anything in them.
const char *shapes_whole_check(const uint8_t *file, uint64_t file_size, uint8_t *work);
