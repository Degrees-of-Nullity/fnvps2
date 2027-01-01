// The room file, version 3, as it lies in memory. See format/room.md. No PS2 headers here: the
// files in core/ are also compiled and tested on the PC.
#pragma once
#include <stdint.h>
#include <string.h>

struct RoomHeader {
    char magic[4];
    uint32_t version, textures, batches, corners;
    uint32_t texture_offset, batch_offset, packet_offset; // the packets are the last in the file, one after the other
    float spawn[3];
    float yaw;
    uint32_t grid_offset, opaque_batches;
    uint8_t background[4];
    uint32_t id, doors, door_offset;
    uint32_t visible_offset; // 0: none
    uint32_t light_offset;   // 0: none
    uint32_t loose_offset;   // of the things that can be taken out of the picture; 0: there are none
    uint32_t zero[3];
};
struct RoomLooseTable {
    uint32_t things, runs;   // so many RoomLoose follow, then the runs
};
struct RoomLoose {
    uint32_t id;             // of what is placed there; the lowest first
    uint16_t first, runs;
};
struct RoomRun {             // triangles of a batch
    uint16_t batch;
    uint8_t from, count;
};
// The light on whoever stands at a place: a body turned towards `towards` has all of `color` there, one turned away only the part `flat`.
struct RoomSpot {
    uint8_t color[3], flat; // 128 leaves a texture as it is; 255: all of it
    int8_t towards[3], zero; // times 127
};
// Such places in rows, columns and layers, for what is between them to be mixed from.
struct RoomLight {
    float origin[3], cell[3]; // the first place, and how far apart they are
    uint32_t size[3], spot_offset;
    uint32_t zero[2];
};
struct RoomVisible {
    float origin[3], place[3];
    uint32_t size[3], sets;
    uint32_t place_offset, set_offset;
};
struct RoomDoor {
    float at[3];      // its middle
    uint32_t target;  // the id of the room behind it
    float arrival[3]; // where one's feet come to be there
    float yaw;
};
enum TextureKind : uint32_t { OPAQUE = 0, CUTOUT = 1, BLEND = 2, ADD = 3 };
struct RoomTexture {
    uint16_t width, height;
    uint32_t kind, palette_offset, index_offset;
};
struct RoomBatch {
    uint32_t texture, packet, count; // where its packet (packet.h) lies in the file; corners
    float whole;                     // so many steps of u v are a whole picture
    float min[3], step;              // what 1 is in a place; the box is in whole steps
    float max[3], zero;              // room_layer()
};
// So many surfaces lie under all of a batch, as the wall under a picture; for each it is drawn 2.5 steps of the depth nearer than it is.
inline uint32_t room_layer(const RoomBatch &b) {
    uint32_t own;
    memcpy(&own, &b.zero, 4);
    return own >> 1 & 3;
}
// A corner outside of files, as what is made anew for each picture has it.
struct RoomVertex {
    float position[3];
    float uv[2];
    uint8_t color[4];
};
struct RoomGrid {
    float origin[2], cell;
    uint32_t across, down, triangles;
    uint32_t start_offset, index_offset, triangle_offset;
    float low, step; // origin[0], origin[1] and low are where corners are counted from, in steps
    uint32_t zero;
};
struct RoomSolid {
    uint16_t corner[3][3];
    int16_t normal[3]; // times 32,767
};
static_assert(sizeof(RoomHeader) == 96 && sizeof(RoomTexture) == 16 && sizeof(RoomBatch) == 48);
static_assert(sizeof(RoomSpot) == 8 && sizeof(RoomLight) == 48);
static_assert(sizeof(RoomVertex) == 24 && sizeof(RoomGrid) == 48 && sizeof(RoomSolid) == 24 && sizeof(RoomDoor) == 32);
static_assert(sizeof(RoomLooseTable) == 8 && sizeof(RoomLoose) == 8 && sizeof(RoomRun) == 4);

constexpr uint32_t BATCH_VERTICES = 72;

template <class T> const T *room_table(const RoomHeader *room, uint32_t offset) {
    return reinterpret_cast<const T *>(reinterpret_cast<const uint8_t *>(room) + offset);
}

// A message when a room of `size` bytes is damaged, otherwise null.
const char *room_check(const RoomHeader *room, uint32_t size);
// Whether the batches of a file and their packets are right: nothing outside of it, no two packets in one place, nothing else where they are.
bool batches_right(const void *file, uint32_t size, uint32_t batch_offset, uint32_t batches, uint32_t textures, uint32_t packet_offset, uint32_t corners);
