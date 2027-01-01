#include "crc.h"
#include "lz4_pack.h"
#include "packed.h"

#include <string.h>

extern "C" {
bool lz4_block(const uint8_t *in, uint32_t packed, uint8_t *out, uint32_t size) {
    Lz4 z = lz4_start(in, packed, out, size);
    lz4_go(z, z.in_end, z.out_end);
    return lz4_done(z);
}

// How many bytes it takes to unpack a file of so many; 0: it is refused.
uint32_t packed_memory(const uint8_t *file, uint32_t bytes) {
    PackedHeader h;
    if (!packed_is(file, bytes)) return 0;
    memcpy(&h, file, sizeof h);
    return packed_check(h, bytes) ? 0 : packed_place(h) + bytes;
}
// The file arrives in `parts` parts at the end of `memory`; `most` bytes are made at a time. 0: unpacked; 2: damaged; 3: it waits for ever.
// `longest`: most bytes made at once.
int packed_whole(const uint8_t *file, uint8_t *memory, uint32_t bytes, uint32_t parts, uint32_t most, uint32_t *longest) {
    PackedHeader h;
    memcpy(&h, file, sizeof h);
    uint8_t *const place = memory + packed_place(h);
    Lz4 z = packed_start(h, place, memory);
    for (uint32_t i = 1, before = 0; i <= parts; ++i) {
        const uint32_t read = uint32_t(uint64_t(bytes) * i / parts);
        memcpy(place + before, file + before, read - before);
        before = read;
        for (;;) {
            const uint8_t *const from = z.in;
            const uint32_t made = uint32_t(z.out - z.first);
            packed_go(z, h, read, most);
            if (uint32_t(z.out - z.first) - made > *longest) *longest = uint32_t(z.out - z.first) - made;
            if (z.failed) return 2;
            if (z.in == from) break;
        }
    }
    return lz4_done(z) ? 0 : 3;
}
uint32_t crc_of(const void *from, uint32_t bytes) { return crc32(from, bytes); }
uint32_t lz4_pack_most(uint32_t size) { return lz4_most(size); }
uint32_t lz4_pack_whole(const uint8_t *in, uint32_t size, uint8_t *out) {
    static uint32_t table[LZ4_TABLE];
    for (uint32_t &t : table) t = 0xffffffff; // what was in it does not matter
    return lz4_pack(in, size, out, table);
}
}
