// The usual CRC-32, as zip files have it. Bytes that were changed by chance do not keep it.
#pragma once
#include <stdint.h>

inline uint32_t crc32(const void *from, uint32_t bytes) {
    static constexpr uint32_t HALF[16] = {0x00000000, 0x1db71064, 0x3b6e20c8, 0x26d930ac, 0x76dc4190, 0x6b6b51f4, 0x4db26158, 0x5005713c,
                                          0xedb88320, 0xf00f9344, 0xd6d6a3e8, 0xcb61b38c, 0x9b64c2b0, 0x86d3d2d4, 0xa00ae278, 0xbdbdf21c};
    uint32_t c = ~0u;
    for (const uint8_t *p = static_cast<const uint8_t *>(from), *const end = p + bytes; p != end; ++p) {
        c ^= *p;
        c = c >> 4 ^ HALF[c & 15];
        c = c >> 4 ^ HALF[c & 15];
    }
    return ~c;
}
