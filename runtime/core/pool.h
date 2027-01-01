// The store of the new land: units of many sizes that come from the disc and go, in one piece of memory (docs/map.md, design C). It keeps
// the laws of proofs/tla/Store.tla: nothing overlaps, and nothing is thrown out that a picture may still be drawn from or that is wanted
// sooner than what comes. Unlike the store that is made word for word after the model it never looks at every unit: for the console.
#pragma once
#include <stdint.h>

constexpr uint32_t POOL_ALIGN = 64, POOL_BLOCKS = 3072;
constexpr uint32_t POOL_LARGE = 24 * 1024; // from here on a unit is laid behind Pool::large, when there is room
constexpr uint16_t POOL_NONE = 0xffff;
constexpr uint8_t POOL_UNWANTED = 255;

struct PoolBlock {
    uint32_t at, bytes, unit;
    uint32_t drawn;         // the last picture that was made from it; 0: none
    uint16_t before, after; // in the order of their places
    bool there;             // false: it is still coming
};
struct Pool {
    uint8_t *memory;
    uint32_t bytes, units;
    uint16_t *block; // of each unit, or POOL_NONE
    uint8_t *rank;   // of each unit: 0 is wanted first, POOL_UNWANTED by nobody. The outside sets it
    PoolBlock blocks[POOL_BLOCKS];
    uint16_t empty;  // the first of those that are not used, linked by `after`
    uint16_t hand;   // the block after which one looks for room next. Block 0 has no bytes and lies at the beginning
    uint32_t picture; // the one that is being made
    uint32_t used, thrown, large;
    uint32_t kept;    // from here to the end are two places, each for one unit that is taken with `first`
};

// `memory` on POOL_ALIGN bytes; `block` and `rank` have one for each unit.
void pool_make(Pool &p, uint8_t *memory, uint32_t bytes, uint16_t *block, uint8_t *rank, uint32_t units);
// Room for a unit that is not there; from now on it is coming. For it others go that are wanted later and that no picture after `drawn` was
// made from; those that nobody wants first. Null: there is no such place, and nothing has changed. `first`: without it nothing else can come, so
// it may also lie in one of the two places behind Pool::kept, where nothing small that stays breaks up the room.
uint8_t *pool_take(Pool &p, uint32_t unit, uint32_t bytes, uint32_t drawn, bool first = false);
// Sets the two places aside, each with so many bytes; before anything is taken.
void pool_keep(Pool &p, uint32_t bytes);
// It has come.
inline void pool_there(Pool &p, uint32_t unit) { p.blocks[p.block[unit]].there = true; }
// It does not come after all.
void pool_drop(Pool &p, uint32_t unit);
inline bool pool_has(const Pool &p, uint32_t unit) { return p.block[unit] != POOL_NONE; }
inline uint8_t *pool_find(const Pool &p, uint32_t unit) {
    const uint16_t b = p.block[unit];
    return b != POOL_NONE && p.blocks[b].there ? p.memory + p.blocks[b].at : nullptr;
}
// The picture that is being made is drawn from it.
inline void pool_drawn(Pool &p, uint32_t unit) { p.blocks[p.block[unit]].drawn = p.picture; }
