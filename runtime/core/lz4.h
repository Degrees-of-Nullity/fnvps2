// Unpacks a block of LZ4 (format/packed.md), at once or bit by bit. The disc's files are packed by converter/crates/pack.
#pragma once
#include <stdint.h>

// Whatever the block says, nothing is read outside of `in` to `in_end` or written outside of `first` to `out_end`.
// `in` may lie in the same memory behind `out`: format/packed.md says how far.
struct Lz4 {
    const uint8_t *in, *in_end;     // the next bytes; where the block ends
    uint8_t *first, *out, *out_end; // where the first byte went; where the next one goes; where the last one must end
    uint8_t half;                   // the letters of a sequence are done, its copy is not: 1 and what the token says of its length
    bool failed;                    // the block is damaged
};
inline Lz4 lz4_start(const uint8_t *in, uint32_t packed, uint8_t *out, uint32_t size) { return {in, in + packed, out, out, out + size, 0, false}; }
// Goes on until `stop` is reached or passed, or until the next letters or copy are not there whole: the bytes before `there` are. Not after
// it has failed.
void lz4_go(Lz4 &z, const uint8_t *there, const uint8_t *stop);
inline bool lz4_done(const Lz4 &z) { return z.in == z.in_end && !z.failed; }
