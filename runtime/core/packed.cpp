#include "packed.h"

#include <string.h>

bool packed_is(const void *start, uint32_t bytes) { return bytes >= sizeof(PackedHeader) && !memcmp(start, "PACK", 4); }

const char *packed_check(const PackedHeader &h, uint32_t bytes) {
    if (memcmp(h.magic, "PACK", 4)) return "not a packed file";
    if (!h.size || h.size > PACKED_MOST || h.packed != bytes || h.packed <= sizeof h) return "a packed file has the wrong size";
    if (h.room % 64 || h.room < h.size || h.room < h.packed || h.room > h.size + h.packed + 128) return "a packed file asks for the wrong room";
    return nullptr;
}

Lz4 packed_start(const PackedHeader &h, const uint8_t *file, uint8_t *memory) { return lz4_start(file + sizeof h, h.packed - sizeof h, memory, h.size); }

void packed_go(Lz4 &z, const PackedHeader &h, uint32_t read, uint32_t most) {
    if (z.failed || lz4_done(z)) return;
    const uint8_t *const there = read < h.packed ? z.in_end - (h.packed - read) : z.in_end;
    if (there < z.in) return; // not even all of the header
    lz4_go(z, there, most < uint32_t(z.out_end - z.out) ? z.out + most : z.out_end);
}
