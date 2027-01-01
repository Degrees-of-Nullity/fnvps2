#include "shapeland.h"
#include "disc.h"
#include "pieces.h"
#include "region.h"
#include "system.h"

#include <malloc.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include <initializer_list>

volatile ShapeLand shapeland{};

namespace {

constexpr u32 SLICE = 8 * 1024, UNPACK_US = 1700, TABLE_US = 1500, TURN_US = 3000, LAST_US = 400;

ShapesHeader *index;
u32 first_sector, most_sectors; // of the file; that any one unit has on the disc
Roam roam;
Pool *pool;
RoamTables tables;

// Two reads: while one is unpacked the drive works on the other.
struct Staging {
    u8 *memory;
    RoamRead read;
    enum : u8 { FREE, READING, FULL } state;
    u32 next; // the unit that is unpacked now
    Lz4 z;
    bool begun;
} staging[2];
u32 head_sector;

const ShapesUnit &unit_of(u32 i) { return reinterpret_cast<const ShapesUnit *>(reinterpret_cast<const u8 *>(index) + index->unit_offset)[i]; }

void longest(volatile u32 &most, u32 start) {
    const u32 us = (cycles() - start) / EE_MHZ;
    if (us > most) most = us;
}

void give_up(Staging &s) {
    for (u32 i = s.next; i < s.read.count; ++i) pool_drop(*pool, s.read.of[i].unit);
    s.state = Staging::FREE;
}

// Goes on with the unit that is unpacked now. True: it is there, or it never will be.
bool unpack(Staging &s) {
    const auto &of = s.read.of[s.next];
    const ShapesUnit &u = unit_of(of.unit);
    const u8 *const from = s.memory + of.from;
    u8 *const to = pool->memory + pool->blocks[pool->block[of.unit]].at;
    if (!(u.flags & SHAPES_PACKED)) memcpy(to, from, u.ram_bytes);
    else {
        if (!s.begun) {
            PackedHeader h;
            memcpy(&h, from, sizeof h);
            if (packed_check(h, of.bytes) || h.size != u.ram_bytes) {
                pool_drop(*pool, of.unit);
                shapeland.why[0] = shapeland.why[0] + 1;
                shapeland.failed = shapeland.failed + 1;
                return true;
            }
            s.z = lz4_start(from + sizeof h, h.packed - sizeof h, to, h.size);
            s.begun = true;
        }
        const u8 *const stop = u32(s.z.out_end - s.z.out) > SLICE ? s.z.out + SLICE : s.z.out_end;
        lz4_go(s.z, s.z.in_end, stop);
        if (!s.z.failed && !lz4_done(s.z)) return false;
        if (s.z.failed) {
            pool_drop(*pool, of.unit);
            shapeland.why[1] = shapeland.why[1] + 1;
            shapeland.failed = shapeland.failed + 1;
            return true;
        }
    }
    terrain_ready(index, pool->memory, u32(to - pool->memory), of.unit, tables.drawn.origin);
    roam_came(roam, of.unit);
    shapeland.units = shapeland.units + 1;
    return true;
}

void unpack_some(u32 us) {
    const u32 start = cycles();
    for (Staging &s : staging) {
        if (s.state != Staging::FULL) continue;
        while (s.next < s.read.count) {
            if (unpack(s)) ++s.next, s.begun = false;
            if ((cycles() - start) / EE_MHZ >= us) return;
        }
        s.state = Staging::FREE;
    }
    while (roam_make(roam, pool->picture - 2)) {
        shapeland.made = shapeland.made + 1;
        if ((cycles() - start) / EE_MHZ >= us) return;
    }
}

void read_some() {
    for (Staging &s : staging) {
        if (s.state != Staging::READING) continue;
        const Disc d = disc_land_done();
        if (d == Disc::BUSY) return;
        if (d == Disc::READ) {
            s.state = Staging::FULL;
            continue;
        }
        give_up(s);
        shapeland.why[2] = shapeland.why[2] + 1;
        shapeland.failed = shapeland.failed + 1;
    }
    for (Staging &s : staging) {
        if (s.state != Staging::FREE) continue;
        if (!roam_next(roam, head_sector, most_sectors, pool->picture - 2, s.read)) return;
        s.next = 0, s.begun = false, s.state = Staging::READING;
        disc_land_begin(first_sector + s.read.sector, s.read.sectors, s.memory);
        head_sector = s.read.sector + s.read.sectors;
        shapeland.reads = shapeland.reads + 1;
        shapeland.sectors = shapeland.sectors + s.read.sectors;
        return;
    }
}

// Draws the place where one is from now on, when all of it is there. Its table is made beside the one that is drawn, some at each picture.
void show_place(bool at_once) {
    const u32 begun = cycles();
    const char *problem;
    RoamMakes makes;
    do makes = roam_table(roam, tables, 16, problem);
    while (makes == RoamMakes::GOES_ON && (at_once || (cycles() - begun) / EE_MHZ < TABLE_US));
    longest(shapeland.build_us, begun);
    if (problem) {
        printf("%s: %d %d\n", problem, int(roam.place[0]), int(roam.place[1]));
        shapeland.why[3] = shapeland.why[3] + 1;
        shapeland.failed = shapeland.failed + 1;
    }
    if (makes != RoamMakes::DONE) return;
    if (!at_once && (cycles() - begun) / EE_MHZ > LAST_US) return; // it is made: to change to it takes as long again, and waits for the next picture
    u32 start = cycles();
    renderer_wait();
    longest(shapeland.wait_us, start);
    start = cycles();
    roam_change(roam, tables);
    if (shapeland.at_once) tables.drawn.fading = false, terrain_fade(tables.drawn);
    longest(shapeland.end_us, start);
    start = cycles();
    shapeland.vram_kib = renderer_land(tables.drawn, *pool);
    longest(shapeland.upload_us, start);
    shapeland.shown = shapeland.shown + 1;
    if (tables.drawn.fading) {
        shapeland.fades = shapeland.fades + 1;
        if (tables.drawn.going_count > shapeland.going) shapeland.going = tables.drawn.going_count;
    }
    shapeland.things = tables.drawn.thing_count;
    shapeland.batches = tables.drawn.batch_count;
    shapeland.textures = tables.drawn.texture_count;
}

template <class T> T *take(u32 count) { return static_cast<T *>(region_take(count * sizeof(T))); }

} // namespace

bool shapeland_open(const char *name, const char **problem) {
    u32 size;
    *problem = nullptr;
    if (!disc_find(name, &first_sector, &size)) return false;
    *problem = "the index of the land's shapes could not be read from the disc";
    auto *start = static_cast<ShapesHeader *>(memalign(64, SECTOR));
    if (!start || size < SECTOR || !disc_read_sectors(first_sector, 1, start)) return false;
    const u32 bytes = start->index_bytes;
    free(start);
    if (bytes < sizeof(ShapesHeader) || bytes > size || bytes > 16 * 1024 * 1024) return false;
    const u32 sectors = (bytes + SECTOR - 1) / SECTOR;
    index = static_cast<ShapesHeader *>(memalign(64, sectors * SECTOR));
    if (!index || !disc_read_sectors(first_sector, sectors, index)) return false;
    if ((*problem = shapes_check(index, sectors * SECTOR, size))) return false;
    const auto *c = reinterpret_cast<const ShapesReplica *>(reinterpret_cast<const u8 *>(index) + index->replica_offset);
    most_sectors = ROAM_SPAN;
    for (u32 i = 0; i < index->replica_count; ++i) {
        const u32 n = (c[i].disc_bytes + SECTOR - 1) / SECTOR;
        if (n > most_sectors) most_sectors = n;
    }
    return true;
}

const char *shapeland_enter(const float feet[3], float yaw, RoomSet &set) {
    static const char *const FULL = "the new land does not fit in memory";
    if (!index) return nullptr;
    const u32 since = cycles();
    pool = take<Pool>(1);
    auto *block = take<uint16_t>(index->unit_count);
    auto *rank = take<uint8_t>(index->unit_count);
    auto *wished = take<Roam::Wish>(ROAM_WISHES);
    tables = {};
    auto *const cards = take<uint8_t>(LAND_CARDS_BYTES);
    bool fit = pool && block && rank && wished && cards;
    for (LandTable *t : {&tables.drawn, &tables.made}) {
        *t = {};
        t->things = take<LandThing>(LAND_THINGS);
        t->batches = take<LandBatch>(LAND_BATCHES);
        t->order = take<uint16_t>(LAND_BATCHES);
        t->turn = take<uint16_t>(LAND_BATCHES);
        t->seen = take<uint8_t>(LAND_BATCHES);
        t->textures = take<uint32_t>(LAND_TEXTURES);
        t->stands = take<uint32_t>(LAND_STANDS);
        t->going = take<uint32_t>(LAND_STANDS);
        t->cards = cards;
        fit = fit && t->things && t->batches && t->order && t->turn && t->seen && t->textures && t->stands && t->going;
    }
    for (Staging &s : staging) {
        s.state = Staging::FREE;
        s.memory = take<u8>(most_sectors * SECTOR);
        if (!s.memory) return FULL;
    }
    const u32 bytes = index->store_bytes < ROAM_STORE ? index->store_bytes : ROAM_STORE;
    auto *memory = take<u8>(bytes);
    if (!fit || !memory) return FULL;
    LandTable &table = tables.drawn;
    // Counted from the middle of the whole land, a multiple of a cell, so that all steps of the ground stay whole.
    for (int k = 0; k < 2; ++k) {
        const int32_t many = int32_t(k == 0 ? index->cell_across : index->cell_down);
        table.origin[k] = float(index->cell_low[k] + many / 2) * index->cell_side;
    }
    table.origin[2] = float(int32_t(feet[2] / 4096.0f)) * 4096.0f;
    pool_make(*pool, memory, bytes, block, rank, index->unit_count);
    pool->picture = 3;
    terrain_begin(table, index);
    table.memory = memory;
    memcpy(tables.made.origin, table.origin, sizeof table.origin);
    tables.made.light = table.light, tables.made.memory = memory;
    roam_start(roam, index, *pool, wished, table);
    roam_at(roam, feet, yaw);
    head_sector = 0;
    LandPlace p;
    constexpr u32 TRIES = 10; // what a read or a unit that failed is given: each time it is asked for again
    const u32 failed = shapeland.failed;
    for (u32 idle = 0; !roam_ready(roam, p);) {
        disc_wait(); // speech and music go on
        const u32 units = shapeland.units, reads = shapeland.reads;
        read_some();
        unpack_some(20000);
        if (roam.changed) roam_at(roam, feet, yaw);
        const bool works = staging[0].state != Staging::FREE || staging[1].state != Staging::FREE || units != shapeland.units || reads != shapeland.reads;
        if (works) idle = 0;
        else ++idle;
        if (idle > 100 || shapeland.failed - failed > TRIES) return "the first place of the new land could not be read";
    }
    shapeland.on = 1;
    shapeland.store_kib = bytes / 1024;
    shapeland.enter_us = (cycles() - since) / EE_MHZ;
    set.terrain = &table, set.store = pool;
    return nullptr;
}

bool shapeland_turn(const float feet[3], float yaw) {
    if (!shapeland.on) return false;
    const u32 tables_before = shapeland.shown;
    ++pool->picture;
    const u32 start = cycles();
    const float side = index->place_side, held[3] = {(float(shapeland.held_at[0]) + 0.5f) * side, (float(shapeland.held_at[1]) + 0.5f) * side, 0};
    roam_at(roam, shapeland.hold ? held : feet, yaw);
    tables.drawn.hide = shapeland.hide;
    tables.drawn.room = tables.made.room = renderer_land_room();
    roam_fade(tables, *pool, shapeland.clock_most == 0 ? 1 : tables.drawn.clock + 1 < shapeland.clock_most ? 1 : 0);
    longest(shapeland.rank_us, start);
    if (roam_edges_due(tables)) {
        const u32 since = cycles();
        renderer_wait();
        roam_edges(roam, tables);
        longest(shapeland.end_us, since);
    }
    read_some();
    // To look for what is wanted, to unpack, to make a table and to change to it: each may take some milliseconds, and they are not all done
    // in one picture. The table first, the unpacking with what is left; when one is nowhere yet, all of it.
    const auto left = [start] { const u32 us = (cycles() - start) / EE_MHZ; return us < TURN_US ? TURN_US - us : 0; };
    if (!roam.showing || left() >= TABLE_US) show_place(!roam.showing);
    if (const u32 us = roam.showing ? left() : UNPACK_US) {
        const u32 since = cycles();
        unpack_some(us < UNPACK_US ? us : UNPACK_US);
        longest(shapeland.unpack_us, since);
    }
    longest(shapeland.turn_us, start);
    if (!tables.making && (roam.place[0] != roam.shown[0] || roam.place[1] != roam.shown[1])) shapeland.waits = shapeland.waits + 1;
    if (const u32 off = roam_off(roam, feet)) {
        shapeland.off = shapeland.off + 1;
        if (off > shapeland.off_most) shapeland.off_most = off;
    }
    shapeland.used_kib = pool->used / 1024;
    shapeland.thrown = pool->thrown;
    return shapeland.shown != tables_before;
}

LandTable *shapeland_table() { return shapeland.on ? &tables.drawn : nullptr; }

void shapeland_leave() {
    if (!shapeland.on) return;
    disc_land_stop();
    shapeland.on = 0;
}
