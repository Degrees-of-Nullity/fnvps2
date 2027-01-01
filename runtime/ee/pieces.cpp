#include "pieces.h"
#include "disc.h"
#include "region.h"
#include "system.h"

#include <malloc.h>
#include <stdlib.h>

volatile Pieces pieces{};

namespace {

constexpr u32 BUILT = 400; // batches whose packets are made ready in a picture: 12 words each, on 5 lines of the cache
// Unpacking in a picture: another slice is begun until so much time has gone. A slice takes 0.27 ms at most, so it is 2 ms in all.
constexpr u32 SLICE = 8 * 1024, UNPACK_US = 1700;

LandHeader *index;
u32 first_sector;
Land land;
bool outdoors;
struct Half {
    RoomHeader *room;
} halves[2];
int drawn;
u32 built, ticket, since; // of the other half
Coming coming;
bool came; // it has been read, but not unpacked

void longest(volatile u32 &most, u32 start) {
    const u32 us = (cycles() - start) / EE_MHZ;
    if (us > most) most = us;
}

const LandPiece &piece(int i) { return land_pieces(index)[i]; }
u32 on_disc(const LandPiece &p) { return p.packed ? p.packed : p.bytes; }

Ground ground() { return {halves[drawn].room, piece(land.now).origin}; }

void listen(Half &beside) {
    if (land.beside == Beside::READING || land.beside == Beside::LEAVING) {
        u32 size = 0;
        bool damaged = false;
        const LandPiece &p = piece(land.other);
        const u32 there = came ? p.packed : disc_there();
        const Disc state = came ? Disc::READ : disc_done(ticket, &size);
        if (land.beside == Beside::READING && state != Disc::FAILED) {
            const u32 start = cycles();
            int result;
            const uint8_t *made;
            do {
                made = coming.z.out;
                result = coming_go(coming, p, state == Disc::READ ? on_disc(p) : there, SLICE);
            } while (!result && coming.z.out != made && (cycles() - start) / EE_MHZ < UNPACK_US);
            longest(pieces.unpack_us, start);
            came = state == Disc::READ;
            if (result < 0 && !came) disc_leave(ticket);
            if (!came || !result) return;
            damaged = result < 0;
        } else if (state == Disc::BUSY) return;
        came = false;
        LandNews news = LandNews::FAILED;
        if (state == Disc::READ && land.beside == Beside::READING) {
            pieces.read_us = (cycles() - since) / EE_MHZ;
            longest(pieces.most_read_us, since);
            const u32 start = cycles();
            if (!damaged && !land_piece_check(index, beside.room, p.bytes) && renderer_fits(beside.room)) news = LandNews::READ;
            longest(pieces.check_us, start);
        }
        if (news == LandNews::FAILED && land.beside == Beside::READING) pieces.failed = pieces.failed + 1;
        built = 0;
        land_told(land, news);
    } else if (land.beside == Beside::BUILDING) {
        const u32 start = cycles();
        packets_ready(beside.room, built, built + BUILT);
        built += BUILT;
        longest(pieces.build_us, start);
        if (built >= beside.room->batches) {
            land_told(land, LandNews::BUILT);
            pieces.ready = pieces.ready + 1;
            pieces.ready_us = pieces.ready_us + (cycles() - since) / EE_MHZ;
            longest(pieces.most_ready_us, since);
        }
    }
}

} // namespace

bool pieces_open(const char *name, const char **problem) {
    u32 size;
    *problem = nullptr;
    if (!disc_find(name, &first_sector, &size)) return false;
    *problem = "the land's index could not be read from the disc";
    auto *start = static_cast<LandHeader *>(memalign(64, SECTOR));
    if (!start || size < SECTOR || !disc_read_sectors(first_sector, 1, start)) return false;
    const u32 bytes = start->bytes;
    free(start);
    if (bytes < sizeof(LandHeader) || bytes > size || bytes > 1024 * 1024) return false;
    const u32 sectors = (bytes + SECTOR - 1) / SECTOR;
    index = static_cast<LandHeader *>(memalign(64, sectors * SECTOR));
    if (!index || !disc_read_sectors(first_sector, sectors, index)) return false;
    if ((*problem = land_check(index, sectors * SECTOR))) return false;
    return true;
}

const LandHeader *pieces_index() { return index; }
const Land *pieces_land() { return outdoors ? &land : nullptr; }

const char *pieces_enter(const float feet[3], RoomSet &set) {
    const int at = land_home(index, feet);
    if (at < 0) return "nobody can stand there outdoors";
    const u32 bytes = land_memory(index);
    for (Half &h : halves) {
        h.room = static_cast<RoomHeader *>(region_take(bytes));
        if (!h.room) return "the land does not fit in memory";
    }
    drawn = 0;
    const Half &h = halves[0];
    const LandPiece &p = piece(at);
    coming = coming_start(p, reinterpret_cast<u8 *>(h.room));
    came = false;
    if (!disc_read_sectors(first_sector + p.sector, (on_disc(p) + SECTOR - 1) / SECTOR, const_cast<u8 *>(coming.to))) return "a piece of the land could not be read from the disc";
    disc_meanwhile_tick();
    int result = 0;
    const uint8_t *made;
    do {
        made = coming.z.out;
        result = coming_go(coming, p, on_disc(p), 256 * 1024);
        disc_meanwhile_tick();
    } while (!result && coming.z.out != made);
    if (result < 1) return "a piece of the land is damaged";
    if (const char *problem = land_piece_check(index, h.room, p.bytes)) return problem;
    for (u32 b = 0; b < h.room->batches; b += BUILT) {
        disc_meanwhile_tick();
        packets_ready(h.room, b, b + BUILT);
    }
    land_start(land, index, at, feet);
    outdoors = true;
    pieces.outdoors = 1;
    pieces.now = static_cast<u32>(at);
    pieces_show(set);
    return nullptr;
}

void pieces_show(RoomSet &set) {
    if (!outdoors) return;
    set.room = halves[drawn].room;
    set.ground = ground();
    set.land = index;
}

const RoomHeader *pieces_turn(const float feet[3], float yaw, float dt) {
    if (!outdoors) return nullptr;
    Half &beside = halves[1 - drawn];
    listen(beside);
    switch (land_step(land, feet, yaw, dt)) {
    case LandDo::NOTHING: break;
    case LandDo::READ: {
        const LandPiece &p = piece(land.other);
        since = cycles();
        coming = coming_start(p, reinterpret_cast<u8 *>(beside.room));
        came = false;
        ticket = disc_begin_at(first_sector + p.sector, on_disc(p), const_cast<u8 *>(coming.to));
        pieces.reads = pieces.reads + 1;
        break;
    }
    case LandDo::LEAVE:
        disc_leave(ticket);
        pieces.left = pieces.left + 1;
        break;
    case LandDo::EXCHANGE: {
        const u32 start = cycles();
        drawn = 1 - drawn;
        renderer_exchange(ground());
        longest(pieces.exchange_us, start);
        pieces.exchanges = pieces.exchanges + 1;
        break;
    }
    }
    pieces.now = static_cast<u32>(land.now);
    pieces.other = static_cast<u32>(land.other);
    pieces.state = static_cast<u32>(land.beside);
    if (feet[2] < halves[drawn].room->spawn[2] - 200.0f) pieces.fallen = pieces.fallen + 1;
    pieces.beyond = land_beyond(index, land.now, feet);
    if (pieces.beyond > pieces.most_beyond) pieces.most_beyond = pieces.beyond;
    return halves[drawn].room;
}

bool pieces_keep(float feet[3], const float before[3]) {
    if (!outdoors || !land_keep(land, feet, before)) return false;
    pieces.kept = pieces.kept + 1;
    return true;
}

void pieces_leave() {
    if (!outdoors) return;
    disc_stop();
    outdoors = false;
    pieces.outdoors = 0;
}
