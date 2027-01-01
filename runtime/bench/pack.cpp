// Three ways to copy in the engine's unpacker (docs/packing.md): a byte, 8 bytes, and 16 with the EE's 128-bit instructions.
#include "bench.h"
#include "lz4_inner.h"
#include "packed.h"

#include <string.h>

extern "C" const u8 kiln_packed[], kiln_packed_end[];

namespace {

struct Bytes {
    static constexpr bool WORDS = false;
    static void run(u8 *to, const u8 *from, u32 n) {
        for (; n; --n) *to++ = *from++;
    }
};

// Long runs 16 bytes at a time. A quadword can only be read and written where it is aligned: the place is brought to that by
// a first copy, and what is read is put together from two.
struct Sixteen {
    static constexpr bool WORDS = true;
    static void run(u8 *to, const u8 *from, u32 n) { // reads up to 32 ahead: not from what is still to be written
        if (n < 64 || static_cast<u32>(to - from) < 48) lz4::Wide::run(to, from, n);
        else long_run(to, from, n);
    }
    [[gnu::noinline]] static void long_run(u8 *to, const u8 *from, u32 n) {
        lz4::copy8(to, from), lz4::copy8(to + 8, from + 8);
        const u32 first = 16 - (reinterpret_cast<u32>(to) & 15);
        to += first, from += first, n -= first;
        const u32 whole = (n - 16) & ~31u; // the rest, 16 to 47 bytes, as before
        const u8 *const end = to + whole;
        const u8 *p = from;
        u8 *q = to;
        asm volatile(
            ".set push\n .set noreorder\n"
            "mtsab %[p], 0\n"
            "lq $8, 0(%[p])\n" // the lowest four bits of an address do not count
            "1: lq $9, 16(%[p])\n"
            "addiu %[q], %[q], 32\n"
            "lq $10, 32(%[p])\n"
            "addiu %[p], %[p], 32\n"
            "qfsrv $11, $9, $8\n"
            "qfsrv $12, $10, $9\n"
            "sq $11, -32(%[q])\n"
            "por $8, $10, $0\n"
            "bne %[q], %[end], 1b\n"
            "sq $12, -16(%[q])\n"
            ".set pop\n"
            : [p] "+r"(p), [q] "+r"(q) : [end] "r"(end) : "$8", "$9", "$10", "$11", "$12", "memory");
        lz4::Wide::run(to + whole, from + whole, n - whole);
    }
};

// Each on its own, as in the engine, so that the compiler treats them alike.
template <class Copy> [[gnu::noinline]] void whole(Lz4 &z) { lz4::go<Copy>(z, z.in_end, z.out_end); }

// The file into the arena.
template <class Copy> u32 unpack(u32 *check) {
    PackedHeader h;
    memcpy(&h, kiln_packed, sizeof h);
    Lz4 z = lz4_start(kiln_packed + sizeof h, h.packed - sizeof h, arena, h.size);
    FlushCache(0);
    const int on = DIntr();
    const u32 from = cycles();
    whole<Copy>(z);
    const u32 took = cycles() - from;
    if (on) EIntr();
    if (check) {
        u32 s = lz4_done(z);
        for (const u8 *p = arena; p < arena + h.size; ++p) s = s * 31 + *p;
        *check = s;
    }
    return took / (h.size >> 10); // cycles for a KiB
}

} // namespace

void pack_tests() {
    PackedHeader h;
    memcpy(&h, kiln_packed, sizeof h);
    if (h.size > sizeof arena || packed_check(h, static_cast<u32>(kiln_packed_end - kiln_packed))) return;
    constexpr int TIMES = 7;
    u32 sum[3];
    unpack<Bytes>(sum), unpack<lz4::Wide>(sum + 1), unpack<Sixteen>(sum + 2);
    measure("L01", TIMES, [] { return unpack<Bytes>(nullptr); });
    measure("L02", TIMES, [] { return unpack<lz4::Wide>(nullptr); });
    measure("L03", TIMES, [] { return unpack<Sixteen>(nullptr); });
    record("L04", h.size, h.packed, (sum[0] != sum[1]) + (sum[0] != sum[2]) * 2); // bytes, packed bytes, 0: the three made the same
}
