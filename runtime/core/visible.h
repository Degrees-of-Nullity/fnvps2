#pragma once
#include "room.h"

constexpr uint32_t SEEN_BATCHES = 16384;

// The batches that may be seen from where the feet are.
struct Seen {
    uint32_t set;                    // which one is unpacked in `bits`
    uint8_t bits[SEEN_BATCHES / 8];  // the lowest bit first
};
void seen_reset(Seen &seen);         // for a new room: everything
// Unpacks the set of a new place; keeps the last one where nobody can stand.
void seen_from(Seen &seen, const RoomHeader *room, const float feet[3]);
// Whether it is known what is seen from there.
bool seen_known(const RoomHeader *room, const float feet[3]);
inline bool seen_batch(const Seen &seen, uint32_t batch) { return batch >= SEEN_BATCHES || (seen.bits[batch >> 3] >> (batch & 7) & 1); }
