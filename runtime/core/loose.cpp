#include "loose.h"
#include "packet.h"

namespace {

constexpr uint8_t SHOWN = 128, HIDDEN = 0;

const RoomRun *runs_of(const RoomPicture &p, const RoomLoose &t) {
    const auto *table = room_table<RoomLooseTable>(p.room, p.room->loose_offset);
    return reinterpret_cast<const RoomRun *>(reinterpret_cast<const RoomLoose *>(table + 1) + table->things) + t.first;
}

// The colour of a corner of a batch, for VU1 and for the cutter.
uint8_t *corner(const RoomPicture &p, uint32_t batch, uint32_t k) {
    const RoomBatch &b = room_table<RoomBatch>(p.room, p.room->batch_offset)[batch];
    return reinterpret_cast<uint8_t *>(const_cast<uint32_t *>(packet_of(p.room, b)) + packet_colors(b.count) + k);
}

} // namespace

LooseList loose_list(const RoomHeader *room) {
    if (!room->loose_offset) return {nullptr, 0};
    const auto *table = room_table<RoomLooseTable>(room, room->loose_offset);
    return {reinterpret_cast<const RoomLoose *>(table + 1), table->things};
}

bool loose_shown(const RoomPicture &p, const RoomLoose &t) {
    const RoomRun &r = *runs_of(p, t);
    return corner(p, r.batch, r.from * 3u)[3] != HIDDEN;
}

void loose_show(const RoomPicture &p, const RoomLoose &t, bool shown) {
    if (loose_shown(p, t) == shown) return;
    const RoomRun *r = runs_of(p, t);
    for (uint32_t i = 0; i < t.runs; ++i)
        for (uint32_t k = r[i].from * 3u; k < (r[i].from + r[i].count) * 3u; ++k)
            corner(p, r[i].batch, k)[3] = shown ? SHOWN : HIDDEN;
}
