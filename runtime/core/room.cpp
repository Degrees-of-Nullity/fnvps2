#include "packet.h"

#include <math.h>

static bool finite(float v) { return v - v == 0.0f; }

static bool side_ok(uint32_t side) { return side >= 8 && side <= 256 && (side & (side - 1)) == 0; }

// A power of two that the VU can count with.
static bool power(float v) {
    uint32_t bits;
    memcpy(&bits, &v, 4);
    return (bits & 0x807fffff) == 0 && v >= 1.0f / 65536.0f && v <= 65536.0f * 16.0f;
}

bool batches_right(const void *file, uint32_t size, uint32_t batch_offset, uint32_t batches, uint32_t textures, uint32_t packet_offset, uint32_t corners) {
    const auto *b = reinterpret_cast<const RoomBatch *>(static_cast<const uint8_t *>(file) + batch_offset);
    uint64_t end = packet_offset, sum = 0;
    if (packet_offset % 16 != 0 || packet_offset > size) return false;
    for (uint32_t i = 0; i < batches; i++, b++) {
        if (b->count == 0 || b->count > BATCH_VERTICES || b->count % 3 != 0 || b->texture >= textures) return false;
        if (b->packet % 16 != 0 || b->packet < end) return false;
        end = uint64_t(b->packet) + packet_qwords(b->count) * 16;
        if (end > size || !power(b->step) || !power(b->whole)) return false;
        for (int k = 0; k < 3; k++) {
            const float most = b->step * 8388608.0f; // up to here a float knows every step
            if (!(b->min[k] >= -most && b->max[k] <= most && b->max[k] - b->min[k] >= 0.0f && b->max[k] - b->min[k] <= b->step * float(MOST_STEPS))) return false;
        }
        sum += b->count;
    }
    return sum == corners;
}

const char *room_check(const RoomHeader *room, uint32_t size) {
    if (size < sizeof(RoomHeader)) return "room: shorter than its header";
    if (memcmp(room->magic, "ROOM", 4) != 0) return "room: not a room file";
    if (room->version != 3) return "room: unknown version";
    // The engine writes into the packets, so nothing else may lie there.
    const uint32_t tables = room->packet_offset;
    if (tables < sizeof(RoomHeader) || tables > size) return "room: packets out of range";
    // 64 bits, so that no sum of file values can wrap around.
    auto inside = [tables](uint32_t offset, uint64_t count, uint32_t each, uint32_t align) {
        return offset % align == 0 && count <= tables && offset + count * each <= tables;
    };
    if (!inside(room->texture_offset, room->textures, sizeof(RoomTexture), 4)) return "room: texture table out of range";
    if (!inside(room->batch_offset, room->batches, sizeof(RoomBatch), 4)) return "room: batch table out of range";
    if (!batches_right(room, size, room->batch_offset, room->batches, room->textures, room->packet_offset, room->corners)) return "room: a batch is damaged";
    if (!inside(room->grid_offset, 1, sizeof(RoomGrid), 4)) return "room: collision grid out of range";
    if (room->opaque_batches > room->batches) return "room: more opaque batches than batches";
    if (!finite(room->spawn[0]) || !finite(room->spawn[1]) || !finite(room->spawn[2]) || !(fabsf(room->yaw) < 100.0f)) return "room: bad start";

    if (!inside(room->door_offset, room->doors, sizeof(RoomDoor), 4)) return "room: door table out of range";
    const RoomDoor *doors = room_table<RoomDoor>(room, room->door_offset);
    for (uint32_t i = 0; i < room->doors; i++) {
        bool good = fabsf(doors[i].yaw) < 100.0f; // turning it into a half round takes a step for each round
        for (int k = 0; k < 3; k++) good = good && finite(doors[i].at[k]) && finite(doors[i].arrival[k]);
        if (!good) return "room: bad door";
    }

    if (room->visible_offset != 0) {
        if (!inside(room->visible_offset, 1, sizeof(RoomVisible), 4)) return "room: visibility out of range";
        const RoomVisible *v = room_table<RoomVisible>(room, room->visible_offset);
        for (int i = 0; i < 3; i++)
            if (!finite(v->origin[i]) || !finite(v->place[i]) || !(v->place[i] > 0.0f) || v->size[i] == 0 || v->size[i] > 4096) return "room: bad visibility";
        const uint64_t places = uint64_t(v->size[0]) * v->size[1] * v->size[2];
        if (!inside(v->place_offset, places, 2, 2) || !inside(v->set_offset, uint64_t(v->sets) + 1, 4, 4)) return "room: visibility out of range";
        const uint16_t *place = room_table<uint16_t>(room, v->place_offset);
        for (uint64_t i = 0; i < places; i++)
            if (place[i] != 0xffff && place[i] >= v->sets) return "room: no such visible set";
        const uint32_t *set = room_table<uint32_t>(room, v->set_offset);
        for (uint32_t i = 0; i < v->sets; i++)
            if (set[i] > set[i + 1] || set[i + 1] > tables) return "room: visible sets out of order";
    }

    if (room->light_offset != 0) {
        if (!inside(room->light_offset, 1, sizeof(RoomLight), 4)) return "room: light out of range";
        const RoomLight *l = room_table<RoomLight>(room, room->light_offset);
        for (int i = 0; i < 3; i++)
            if (!finite(l->origin[i]) || !finite(l->cell[i]) || !(l->cell[i] >= 1.0f) || l->size[i] == 0 || l->size[i] > 256) return "room: bad light";
        if (!inside(l->spot_offset, uint64_t(l->size[0]) * l->size[1] * l->size[2], sizeof(RoomSpot), 4)) return "room: light out of range";
    }

    const RoomTexture *textures = room_table<RoomTexture>(room, room->texture_offset);
    for (uint32_t i = 0; i < room->textures; i++) {
        const RoomTexture &t = textures[i];
        if (!side_ok(t.width) || !side_ok(t.height)) return "room: bad texture size";
        if (t.kind > ADD) return "room: unknown texture kind";
        if (!inside(t.palette_offset, 1024, 1, 16)) return "room: palette out of range";
        if (!inside(t.index_offset, uint32_t(t.width) * t.height, 1, 16)) return "room: texture out of range";
    }
    const RoomBatch *batches = room_table<RoomBatch>(room, room->batch_offset);

    if (room->loose_offset != 0) {
        if (!inside(room->loose_offset, 1, sizeof(RoomLooseTable), 4)) return "room: loose things out of range";
        const RoomLooseTable *table = room_table<RoomLooseTable>(room, room->loose_offset);
        const uint32_t at = room->loose_offset + sizeof(RoomLooseTable);
        if (!inside(at, table->things, sizeof(RoomLoose), 4)) return "room: loose things out of range";
        const RoomLoose *things = room_table<RoomLoose>(room, at);
        const uint32_t runs_at = at + table->things * sizeof(RoomLoose);
        if (!inside(runs_at, table->runs, sizeof(RoomRun), 4)) return "room: loose things out of range";
        const RoomRun *runs = room_table<RoomRun>(room, runs_at);
        for (uint32_t i = 0; i < table->things; i++) {
            if (things[i].id == 0 || (i > 0 && things[i].id <= things[i - 1].id)) return "room: loose things out of order";
            if (things[i].runs == 0 || uint32_t(things[i].first) + things[i].runs > table->runs) return "room: a loose thing without triangles";
        }
        for (uint32_t i = 0; i < table->runs; i++)
            if (runs[i].batch >= room->batches || runs[i].count == 0 || (uint32_t(runs[i].from) + runs[i].count) * 3 > batches[runs[i].batch].count) return "room: a loose thing outside of its batch";
    }

    const RoomGrid *grid = room_table<RoomGrid>(room, room->grid_offset);
    if (!(grid->cell > 0.0f) || !finite(grid->cell) || !finite(grid->origin[0]) || !finite(grid->origin[1])) return "room: bad collision cell";
    if (!finite(grid->low) || !power(grid->step)) return "room: bad steps of the solids";
    if (grid->across == 0 || grid->down == 0) return "room: empty collision grid";
    const uint64_t cells = uint64_t(grid->across) * grid->down;
    if (cells >= tables || !inside(grid->start_offset, cells + 1, 4, 4)) return "room: collision cells out of range";
    if (!inside(grid->triangle_offset, grid->triangles, sizeof(RoomSolid), 4)) return "room: collision triangles out of range";
    const uint32_t *starts = room_table<uint32_t>(room, grid->start_offset);
    for (uint32_t i = 0; i < uint32_t(cells); i++)
        if (starts[i] > starts[i + 1]) return "room: collision cells out of order";
    const uint32_t count = starts[cells];
    if (!inside(grid->index_offset, count, 2, 4)) return "room: collision indices out of range";
    const uint16_t *indices = room_table<uint16_t>(room, grid->index_offset);
    for (uint32_t i = 0; i < count; i++)
        if (indices[i] >= grid->triangles) return "room: no such collision triangle";
    return nullptr;
}
