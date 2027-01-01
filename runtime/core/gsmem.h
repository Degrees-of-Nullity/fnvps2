// How much graphics memory a picture takes. Touches no hardware, so the PC counts with the same numbers.
#pragma once
#include <stdint.h>

constexpr uint32_t GS_BLOCK = 256; // bytes; a texture begins on one

// Blocks from the first to the last that a texture of 8 bits touches; both sides are powers of two. A page of 128 x 64 texels has its
// 32 blocks of 16 x 16 in the order 0 1 4 5 16 17 20 21 / 2 3 6 7 ..., so a low, wide texture reaches farther than its size says.
constexpr uint32_t gs_blocks(uint32_t width, uint32_t height) {
    const uint32_t across = (width + 15) / 16 - 1, down = (height + 15) / 16 - 1; // the last block, which lies farthest
    const uint32_t row = width <= 128 ? 1 : width / 128;
    const uint32_t x = across % 8, y = down % 4;
    return (down / 4 * row + across / 8) * 32 + ((x & 1) | (y & 1) << 1 | (x & 2) << 1 | (y & 2) << 2 | (x & 4) << 2) + 1;
}
constexpr uint32_t GS_PALETTE_BLOCKS = 4; // 256 colours
// The same for 4 bits, 16 colours, whose palette takes one block: a page of 128 x 128 has its blocks of 32 x 16 in the order 0 2 8 10 / 1 3 9 11 /
// 4 6 12 14 / 5 7 13 15 / 16 ...
constexpr uint32_t gs_blocks4(uint32_t width, uint32_t height) {
    const uint32_t across = (width + 31) / 32 - 1, down = (height + 15) / 16 - 1;
    const uint32_t row = width <= 128 ? 1 : width / 128, x = across % 4, y = down % 8;
    return (down / 8 * row + across / 4) * 32 + ((y & 1) | (x & 1) << 1 | (y & 2) << 1 | (x & 2) << 2 | (y & 4) << 2) + 1;
}
static_assert(gs_blocks4(128, 128) == 32 && gs_blocks4(64, 64) == 8 && gs_blocks4(64, 32) == 4 && gs_blocks4(32, 64) == 6 && gs_blocks4(16, 16) == 1);
static_assert(gs_blocks(128, 64) == 32 && gs_blocks(256, 256) == 256 && gs_blocks(64, 64) == 16 && gs_blocks(128, 32) == 24);
