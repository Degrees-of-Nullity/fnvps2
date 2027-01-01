#include "lz4_pack.h"

#include <string.h>

static uint32_t four(const uint8_t *p) {
    uint32_t v;
    memcpy(&v, p, sizeof v);
    return v;
}

static uint8_t *longer(uint8_t *out, uint32_t n) {
    for (; n >= 255; n -= 255) *out++ = 255;
    *out++ = uint8_t(n);
    return out;
}

static uint8_t *sequence(uint8_t *out, const uint8_t *letters, uint32_t count, uint32_t copy) {
    *out++ = uint8_t((count < 15 ? count : 15) << 4 | (copy < 15 ? copy : 15));
    if (count >= 15) out = longer(out, count - 15);
    memcpy(out, letters, count);
    return out + count;
}

uint32_t lz4_pack(const uint8_t *in, uint32_t size, uint8_t *const first, uint32_t *table) {
    // The format's rules for an end: no copy begins in the last 12 bytes, and the last 5 are letters.
    const uint32_t begins = size > 12 ? size - 12 : 0, ends = size > 5 ? size - 5 : 0;
    memset(table, 0, LZ4_TABLE * sizeof *table); // places, and 1; 0: none
    uint8_t *out = first;
    uint32_t done = 0;
    for (uint32_t at = 0; at < begins;) {
        const uint32_t v = four(in + at);
        uint32_t &seen = table[v * 2654435761u >> 20];
        const uint32_t distance = at + 1 - seen;
        const bool same = seen && distance < 65536 && four(in + at - distance) == v;
        seen = at + 1;
        if (!same) {
            ++at;
            continue;
        }
        uint32_t n = 4;
        while (at + n < ends && in[at + n] == in[at + n - distance]) ++n;
        out = sequence(out, in + done, at - done, n - 4);
        *out++ = uint8_t(distance), *out++ = uint8_t(distance >> 8);
        if (n - 4 >= 15) out = longer(out, n - 19);
        done = at += n;
    }
    return uint32_t(sequence(out, in + done, size - done, 0) - first);
}
