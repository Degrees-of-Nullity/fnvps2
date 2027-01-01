// Things that are part of a room's picture and can be taken out of it: the room's file says which triangles are whose.
// Hidden is what has the alpha 0 at its corners, which the GS leaves out; nothing moves and nothing has to be kept for the way back.
#pragma once
#include "chain.h"

struct RoomPicture {
    const RoomHeader *room;
};
// In the order of their numbers.
struct LooseList {
    const RoomLoose *things;
    uint32_t count;
};
LooseList loose_list(const RoomHeader *room);
bool loose_shown(const RoomPicture &p, const RoomLoose &thing);
// Not while the picture is drawn. Costs nothing when it is so already.
void loose_show(const RoomPicture &p, const RoomLoose &thing, bool shown);
