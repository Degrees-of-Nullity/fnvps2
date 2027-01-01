// Packed files (format/packed.md): unpacked where they lie, as fast as they come from the disc, or a little in every picture.
#pragma once
#include "lz4.h"

struct PackedHeader {
    char magic[4];
    uint32_t size, room, packed;
};
constexpr uint32_t PACKED_MOST = 64u << 20;

bool packed_is(const void *start, uint32_t bytes); // whether a file that begins so is packed
const char *packed_check(const PackedHeader &h, uint32_t bytes); // of a file so long; null: it may be used

// How far behind the beginning of what it makes the file has to lie, at least: a multiple of 64, where a drive can write.
inline uint32_t packed_place(const PackedHeader &h) { return (h.room - h.packed + 63) & ~63u; }
Lz4 packed_start(const PackedHeader &h, const uint8_t *file, uint8_t *memory);
// Goes on with what is there when `read` bytes of the file have been read, and stops when about `most` more have been made.
void packed_go(Lz4 &z, const PackedHeader &h, uint32_t read, uint32_t most);
