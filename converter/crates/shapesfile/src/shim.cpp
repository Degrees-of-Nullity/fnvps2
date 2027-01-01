// The reader of the shapes land file under names that Rust can call, with nothing in front of it.
#include "packet.h"
#include "shapes.h"
#include "terrain.h"

extern "C" {
const char *shapesfile_index(const uint8_t *file, uint64_t size, uint64_t file_size) { return shapes_check(reinterpret_cast<const ShapesHeader *>(file), size, file_size); }
const char *shapesfile_unit(const uint8_t *file, uint32_t at, const uint8_t *payload, uint64_t size) {
    return shapes_unit_check(reinterpret_cast<const ShapesHeader *>(file), at, payload, size);
}
uint64_t shapesfile_work(const uint8_t *file) { return shapes_work_bytes(reinterpret_cast<const ShapesHeader *>(file)); }
const char *shapesfile_whole(const uint8_t *file, uint64_t file_size, uint8_t *work) { return shapes_whole_check(file, file_size, work); }
// Unpacks copy `replica` of a unit as the console does, into `memory`: false when its head is refused or it does not come out whole.
bool shapesfile_unpack(const uint8_t *file, uint32_t at, uint32_t replica, uint8_t *memory) {
    const auto &h = *reinterpret_cast<const ShapesHeader *>(file);
    const auto &copy = reinterpret_cast<const ShapesReplica *>(file + h.replica_offset)[replica];
    const uint8_t *const disc = file + uint64_t(copy.sector) * SHAPES_SECTOR;
    PackedHeader head;
    memcpy(&head, disc, sizeof head);
    if (shapes_head_check(&h, at, replica, head)) return false;
    // Read to the end of its room and unpacked to the beginning, over itself, as it is on the console.
    uint8_t *const from = memory + packed_place(head);
    memcpy(from, disc, head.packed);
    Lz4 z = packed_start(head, from, memory);
    packed_go(z, head, head.packed, head.room);
    return lz4_done(z);
}
// Makes a patch of the ground as the console does, from the unpacked unit `from` or, for a whole cell, from the index.
bool shapesfile_make(const uint8_t *file, uint32_t at, const uint8_t *from, uint8_t *to) {
    const auto &h = *reinterpret_cast<const ShapesHeader *>(file);
    return terrain_make(&h, reinterpret_cast<const ShapesUnit *>(file + h.unit_offset)[at], from, to);
}
// A corner of a batch as the engine reads it back.
void shapesfile_corner(const uint8_t *payload, const uint8_t *batch, uint32_t k, float *position, float *uv, uint8_t *color) {
    RoomBatch b;
    memcpy(&b, batch, sizeof b);
    const PacketReader r(payload, b);
    RoomVertex v;
    r.place(k, v);
    r.rest(k, v);
    memcpy(position, v.position, 12);
    memcpy(uv, v.uv, 8);
    memcpy(color, v.color, 4);
}
}
