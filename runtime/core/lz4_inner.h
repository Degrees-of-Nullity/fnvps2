// The unpacker, for lz4.cpp and for the bench, which compares ways to copy.
#pragma once
#include "lz4.h"

#include <string.h>

namespace lz4 {

// 8 bytes, where they are not aligned: two instructions to load them, two to store them. (With memcpy, GCC stores them once more on the stack.)
#ifdef __GNUC__
struct [[gnu::packed, gnu::may_alias]] Word { uint64_t v; };
inline uint64_t load8(const uint8_t *from) { return reinterpret_cast<const Word *>(from)->v; }
inline void store8(uint8_t *to, uint64_t v) { reinterpret_cast<Word *>(to)->v = v; }
#else
inline uint64_t load8(const uint8_t *from) {
    uint64_t v;
    memcpy(&v, from, 8);
    return v;
}
inline void store8(uint8_t *to, uint64_t v) { memcpy(to, &v, 8); }
#endif
inline void copy8(uint8_t *to, const uint8_t *from) { store8(to, load8(from)); }

// Runs of any length, 8 bytes at a time. Forwards, so that a copy may read what it has written, 8 bytes before at the least.
struct Wide {
    static constexpr bool WORDS = true;
    static void run(uint8_t *to, const uint8_t *from, uint32_t n) {
        if (n < 8) {
            for (; n; --n) *to++ = *from++;
            return;
        }
        const uint8_t *const last = from + n - 8;
        uint8_t *const to_last = to + n - 8;
        for (; from < last; from += 8, to += 8) copy8(to, from);
        copy8(to_last, last);
    }
};

// What is not there whole is left as it was, and nothing is written for it: `out` may be about to run over it.
template <class Copy> void go(Lz4 &z, const uint8_t *const there, const uint8_t *const stop) {
    const uint8_t *in = z.in;
    uint8_t *out = z.out, *const first = z.first, *const out_end = z.out_end;
    // Before these a short sequence can be copied in whole words without looking: a token, 16 bytes and a distance are there to be read,
    // and 14 + 18 may be written.
    const uint8_t *const in_free = there - in > 19 ? there - 19 : in;
    const uint8_t *const out_free = out_end - out > 34 ? (stop < out_end - 34 ? stop : out_end - 34) : out;
    const auto more = [&](uint32_t &n) { // 15 is followed by bytes that are added, until one is not 255
        for (;;) {
            if (in == there) return false;
            const uint32_t b = *in++;
            n += b;
            if (b != 255) return true;
        }
    };
    const auto rest = [&](const uint8_t *at, uint32_t half) { // later; or never, if this is all of the block
        z.in = at, z.out = out, z.half = uint8_t(half);
        z.failed = there == z.in_end;
    };
    for (uint32_t half = z.half; out < stop || stop == out_end; half = 0) {
        uint32_t length; // of the copy, as the token has it
        if (half) length = half - 1;
        else if (Copy::WORDS && in < in_free && out < out_free && *in < 0xf0) [[likely]] {
            const uint64_t v = load8(in); // the token, letters, the distance: often all of a sequence
            const uint32_t letters = v >> 4 & 15;
            uint32_t distance;
            length = v & 15;
            if (letters <= 5) [[likely]] {
                store8(out, v >> 8);
                distance = uint32_t(v >> (8 * letters + 8)) & 0xffff;
            } else {
                copy8(out, in + 1), copy8(out + 8, in + 9);
                distance = in[letters + 1] | uint32_t(in[letters + 2]) << 8;
            }
            in += letters + 1, out += letters;
            if (length != 15 && distance >= 8 && distance <= uint32_t(out - first)) [[likely]] {
                const uint8_t *const from = out - distance;
                copy8(out, from), copy8(out + 8, from + 8);
                out[16] = from[16], out[17] = from[17];
                in += 2, out += length + 4;
                continue;
            }
        } else {
            const uint8_t *const token = in;
            if (in == there) return rest(token, 0); // also at the end: it must end with letters
            uint32_t letters = *in >> 4;
            length = *in++ & 15;
            if (letters == 15 && !more(letters)) return rest(token, 0);
            if (letters > uint32_t(out_end - out)) return void(z.failed = true);
            if (letters > uint32_t(there - in)) return rest(token, 0);
            Copy::run(out, in, letters);
            in += letters, out += letters;
            if (in == z.in_end) { // the last sequence has no copy
                z.in = in, z.out = out;
                return void(z.failed = out != out_end);
            }
        }
        const uint8_t *const at = in;
        if (there - in < 2) return rest(at, length + 1);
        const uint32_t distance = in[0] | uint32_t(in[1]) << 8;
        const uint32_t token = length;
        in += 2;
        if (length == 15 && !more(length)) return rest(at, token + 1);
        length += 4;
        if (!distance || distance > uint32_t(out - first) || length > uint32_t(out_end - out)) return void(z.failed = true);
        const uint8_t *from = out - distance;
        uint32_t n = length;
        if (distance < 8 && Copy::WORDS) { // the first 8 one at a time; then from as many repeats before as make 8
            uint8_t *to = out;
            for (uint32_t i = n < 8 ? n : 8; i; --i, --n) *to++ = *from++;
            static constexpr uint8_t REPEATS[8] = {0, 8, 4, 3, 2, 2, 2, 2};
            if (n) Copy::run(to, to - distance * REPEATS[distance], n);
        } else Copy::run(out, from, n);
        out += length;
    }
    z.in = in, z.out = out, z.half = 0;
}

} // namespace lz4
