// Writes chains for VIF1 by hand.
#pragma once
#include "bench.h"

#include <initializer_list>
#include <string.h>

namespace {

constexpr u32 NOP = 0, FLUSH = 0x11000000, FLUSHE = 0x10000000, MSCAL = 0x14000000;

// Words for VIF1. The memory comes from the arena.
struct Words {
    u32 *start, *p, *tag = nullptr;
    explicit Words(void *at) : start(static_cast<u32 *>(at)), p(start) {}
    void word(u32 v) { *p++ = v; }
    void real(float v) { memcpy(p++, &v, 4); }
    void open() { tag = p; p += 4; }
    void close() { while (reinterpret_cast<u32>(p) & 15) word(NOP); tag[0] = 1u << 28 | static_cast<u32>(p - tag - 4) / 4; tag[1] = tag[2] = tag[3] = 0; }
    void ref(const void *data, u32 qwords) { word(3u << 28 | qwords); word(reinterpret_cast<u32>(data)); word(0); word(0); }
    void constants(const float *tint) {
        open();
        word(NOP); word(NOP); word(FLUSHE); word(0x6c080000);
        // Positions are screen positions already, in units of 2,048 pixels around the middle.
        const float m[32] = {1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 256, 224, 100, 0, 256, 224, 200, 0, 0, 0, 1, 0, tint[0], tint[1], tint[2], 1};
        for (float f : m) real(f);
        close();
    }
    void registers(std::initializer_list<u64> values) { // value, register, value, register ...
        open();
        const u32 n = static_cast<u32>(values.size()) / 2;
        word(NOP); word(NOP); word(FLUSH); word(0x50000000 | (n + 1));
        word(n | 1 << 15); word(1u << 28); word(0xe); word(0);
        for (u64 v : values) { word(static_cast<u32>(v)); word(static_cast<u32>(v >> 32)); }
        close();
    }
    void finish() {
        registers({0, gs::FINISH});
        word(7u << 28); word(0); word(0); word(0);
    }
};

} // namespace
