#include "visible.h"

#include <math.h>
#include <string.h>

void seen_reset(Seen &seen) {
    seen.set = 0xffffffff;
    memset(seen.bits, 0xff, sizeof seen.bits);
}

// The set of that place; 0xffff: there is none.
static uint32_t set_at(const RoomHeader *room, const float feet[3]) {
    const RoomVisible *v = room_table<RoomVisible>(room, room->visible_offset);
    uint32_t at = 0;
    for (int i = 2; i >= 0; i--) {
        const float c = floorf((feet[i] - v->origin[i]) / v->place[i]);
        if (!(c >= 0.0f && c < float(v->size[i]))) return 0xffff;
        at = at * v->size[i] + uint32_t(c);
    }
    return room_table<uint16_t>(room, v->place_offset)[at];
}

bool seen_known(const RoomHeader *room, const float feet[3]) { return room && (room->visible_offset == 0 || set_at(room, feet) != 0xffff); }

void seen_from(Seen &seen, const RoomHeader *room, const float feet[3]) {
    if (room->visible_offset == 0) return;
    const RoomVisible *v = room_table<RoomVisible>(room, room->visible_offset);
    const uint32_t set = set_at(room, feet);
    if (set == 0xffff || set == seen.set) return;
    seen.set = set;
    const uint32_t *offsets = room_table<uint32_t>(room, v->set_offset);
    const uint8_t *from = room_table<uint8_t>(room, offsets[set]), *end = room_table<uint8_t>(room, offsets[set + 1]);
    uint8_t *to = seen.bits, *const last = seen.bits + sizeof seen.bits;
    while (from < end && to < last) {
        const uint8_t b = *from++;
        if (b != 0) {
            *to++ = b;
            continue;
        }
        if (from == end) break;
        uint32_t run = *from++;
        if (run > uint32_t(last - to)) run = uint32_t(last - to);
        memset(to, 0, run);
        to += run;
    }
}
