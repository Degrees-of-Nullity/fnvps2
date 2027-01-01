// A batch as the packet that VU1 gets, which is how it lies in a room's or a models file (format/room.md). Its numbers come from the file;
// all that orders something is written by packets_ready() (chain.h), so that no file can give the VIF or the GS an order.
//
// Words from its start, for n corners; P is 3 n / 2, rounded up:
//   0  STROW, and where the numbers of its places begin: x y z -
//   5  STMOD, UNPACK V3_16, P words of places: whole steps, counted from there. The VIF adds, so VU1 gets the same number for a corner
//      from every batch that has it, and no gap opens between two of them
//   7 + P  STMOD, UNPACK V2_16, n words of u v: whole steps, counted from any whole picture
//   9 + P + n  UNPACK V4_8, n words of colours
//  10 + P + 2 n  UNPACK V4_32, the GIF tag, and - - whole step as in the batch
//  19 + P + 2 n  MSCAL, and zeros up to 16 bytes
#pragma once
#include "room.h"

#include <string.h>

constexpr uint32_t PACKET_PLACES = 7;
constexpr uint32_t packet_uv(uint32_t n) { return PACKET_PLACES + (3 * n + 1) / 2 + 2; }
constexpr uint32_t packet_colors(uint32_t n) { return packet_uv(n) + n + 1; }
constexpr uint32_t packet_tag(uint32_t n) { return packet_colors(n) + n + 1; }
constexpr uint32_t packet_qwords(uint32_t n) { return (packet_tag(n) + 8 + 1 + 3) / 4; }
static_assert(packet_qwords(BATCH_VERTICES) * 16 == 1088);

inline const uint32_t *packet_of(const void *file, const RoomBatch &b) { return reinterpret_cast<const uint32_t *>(static_cast<const uint8_t *>(file) + b.packet); }

// The middle of its box, in steps: from there every corner is less than 32,768 steps away, because the box is at most MOST_STEPS wide.
constexpr int32_t MOST_STEPS = 65534;
inline int32_t packet_begin(const RoomBatch &b, int axis) {
    const float steps = 1.0f / b.step; // a power of two, as the step
    return (int32_t(b.min[axis] * steps) + int32_t(b.max[axis] * steps)) >> 1;
}

// Reads corners back out of a packet.
struct PacketReader {
    const int16_t *places, *uv;
    const uint8_t *colors;
    float begin[3], step, picture;

    PacketReader(const void *file, const RoomBatch &b) : step(b.step), picture(1.0f / b.whole) {
        const uint32_t *p = packet_of(file, b);
        places = reinterpret_cast<const int16_t *>(p + PACKET_PLACES);
        uv = reinterpret_cast<const int16_t *>(p + packet_uv(b.count));
        colors = reinterpret_cast<const uint8_t *>(p + packet_colors(b.count));
        for (int i = 0; i < 3; ++i) begin[i] = float(packet_begin(b, i)) * step;
    }
    void place(uint32_t k, RoomVertex &v) const {
        for (int i = 0; i < 3; ++i) v.position[i] = begin[i] + float(places[3 * k + uint32_t(i)]) * step; // exact
    }
    void rest(uint32_t k, RoomVertex &v) const {
        for (int i = 0; i < 2; ++i) v.uv[i] = float(uv[2 * k + uint32_t(i)]) * picture;
        memcpy(v.color, colors + 4 * k, 4);
    }
};
