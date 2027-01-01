// Packs what the console writes itself, such as saves: quick, and a little larger than what the PC makes (crates/pack).
#pragma once
#include <stdint.h>

constexpr uint32_t LZ4_TABLE = 4096;
// No block needs more.
constexpr uint32_t lz4_most(uint32_t size) { return size + size / 255 + 16; }
// `out`: lz4_most(size) bytes. `table`: LZ4_TABLE numbers to work with. Returns the bytes of the block.
uint32_t lz4_pack(const uint8_t *in, uint32_t size, uint8_t *out, uint32_t *table);
