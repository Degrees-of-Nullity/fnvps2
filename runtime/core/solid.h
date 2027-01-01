// The solids of a room, as those who walk and look see them. In the file they are whole steps (format/room.md).
#pragma once
#include "room.h"

struct Solid {
    float corner[3][3];
    float normal[3];
};

struct Solids {
    const RoomSolid *all;
    float origin[3], step, steps; // steps in a unit

    explicit Solids(const RoomHeader *room) {
        const RoomGrid *g = room_table<RoomGrid>(room, room->grid_offset);
        all = room_table<RoomSolid>(room, g->triangle_offset);
        origin[0] = g->origin[0], origin[1] = g->origin[1], origin[2] = g->low;
        step = g->step, steps = 1.0f / g->step;
    }
    Solid open(uint32_t i) const {
        const RoomSolid &s = all[i];
        Solid o;
        for (int k = 0; k < 3; ++k)
            for (int j = 0; j < 3; ++j) o.corner[k][j] = origin[j] + float(int(s.corner[k][j])) * step; // exact
        for (int j = 0; j < 3; ++j) o.normal[j] = float(int(s.normal[j])) * (1.0f / 32767.0f);
        return o;
    }
};

// A box, to pass over the solids outside of it without opening them. It is a step wider than asked for, so rounding leaves none out.
struct SolidBox {
    int low[3], high[3];

    SolidBox(const Solids &s, const float from[3], const float to[3], int axes) : axes(axes) {
        for (int i = 0; i < axes; ++i) low[i] = whole((from[i] - s.origin[i]) * s.steps) - 1, high[i] = whole((to[i] - s.origin[i]) * s.steps) + 2;
    }
    bool misses(const RoomSolid &s) const {
        for (int i = 0; i < axes; ++i) {
            const int a = s.corner[0][i], b = s.corner[1][i], c = s.corner[2][i];
            if ((a > high[i] && b > high[i] && c > high[i]) || (a < low[i] && b < low[i] && c < low[i])) return true;
        }
        return false;
    }

private:
    int axes;
    // Also safe for values that are no numbers.
    static int whole(float v) { return !(v > -16.0f) ? -16 : v > 65600.0f ? 65600 : int(v); }
};
