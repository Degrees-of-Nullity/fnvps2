#include "disc.h"
#include "flow.h"
#include "iso_dir.h"
#include "packed.h"
#include "region.h"
#include "system.h"

#include <kernel.h>
#include <libcdvd.h>
#include <malloc.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

namespace {

Reads queue;
void (*meanwhile)();
void (*meanwhile_also)();
bool reading; // the drive is at work for the queue

// The file of disc_begin. It is looked for when the drive is free: looking uses the drive too.
struct {
    char name[24];
    u8 *memory;
    u32 most, size;
    u32 ticket;
    bool wanted, found; // wanted: its result has not been told yet
    Disc state;
} file;

// Lazy cache for the optional second root directory sector (law 52.1, #184.1).
bool root_checked = false;
bool root_has_second = false;
bool root_sec1_loaded = false;
u32 root_lba = 0;
alignas(64) u8 root_sec1[SECTOR];

// Called only when the drive is idle (disc_find or look_for_file inside disc_turn).
bool read_sector_sync(u32 sector, void *to) {
    sceCdRMode mode{};
    mode.trycount = 0;
    mode.spindlctrl = SCECdSpinNom;
    mode.datapattern = SCECdSecS2048;
    SyncDCache(to, static_cast<u8 *>(to) + SECTOR);
    if (!sceCdRead(sector, 1, to, &mode)) return false;
    sceCdSync(0);
    if (sceCdGetError() != SCECdErNO) {
        flow.errors = flow.errors + 1;
        return false;
    }
    return true;
}

bool find(const char *name, sceCdlFILE &f) {
    char path[32];
    snprintf(path, sizeof path, "\\%s;1", name);
    if (sceCdSearchFile(&f, path) != 0) return true;
    if (!root_checked) {
        if (!read_sector_sync(16, root_sec1)) return false;
        uint32_t lba = 0, size = 0;
        root_checked = true;
        if (iso_pvd_root(root_sec1, SECTOR, lba, size) && size == 2u * ISO_SECTOR) {
            root_lba = lba;
            root_has_second = true;
        }
    }
    if (!root_has_second) return false;
    if (!root_sec1_loaded) {
        if (!read_sector_sync(root_lba + 1, root_sec1)) return false;
        root_sec1_loaded = true;
    }
    uint32_t lba = 0, size = 0;
    if (!iso_dir_find(root_sec1, SECTOR, name, lba, size)) return false;
    memset(&f, 0, sizeof f);
    f.lsn = lba;
    f.size = size;
    return true;
}

void look_for_file() {
    file.found = true;
    file.state = Disc::FAILED;
    sceCdlFILE f;
    if (!find(file.name, f)) return;
    const u32 sectors = (f.size + SECTOR - 1) / SECTOR, bytes = sectors * SECTOR;
    if (bytes > file.most) return;
    file.size = f.size;
    file.state = sectors > 0 ? Disc::BUSY : Disc::READ;
    if (sectors > 0) reads_ask(queue, READ_FILE, {f.lsn, sectors, file.memory});
}

} // namespace

void disc_wait() {
    disc_turn();
    if (meanwhile) meanwhile();
    if (meanwhile_also) meanwhile_also();
}

void disc_start() { sceCdInit(SCECdINIT); }

void disc_turn() {
    if (sceCdSync(1)) return;
    if (reading) {
        reading = false;
        const bool good = sceCdGetError() == SCECdErNO;
        if (!good) flow.errors = flow.errors + 1;
        reads_ended(queue, good);
    }
    if (file.wanted && !file.found) look_for_file();
    Read piece;
    if (!reads_next(queue, piece)) return;
    sceCdRMode mode{};
    mode.trycount = 0;
    mode.spindlctrl = SCECdSpinNom;
    mode.datapattern = SCECdSecS2048;
    SyncDCache(piece.to, piece.to + piece.sectors * SECTOR);
    if (sceCdRead(piece.sector, piece.sectors, piece.to, &mode)) reading = true;
    else reads_refused(queue);
}

void disc_begin(const char *name, void *memory, u32 most) {
    disc_stop();
    snprintf(file.name, sizeof file.name, "%s", name);
    file.memory = static_cast<u8 *>(memory);
    file.most = most;
    file.found = false;
    file.state = Disc::BUSY;
    file.wanted = true;
    ++file.ticket;
    disc_turn();
}

u32 disc_begin_at(u32 sector, u32 bytes, void *memory) {
    disc_stop();
    file.memory = static_cast<u8 *>(memory);
    file.size = bytes;
    file.found = file.wanted = true;
    file.state = Disc::BUSY;
    reads_ask(queue, READ_FILE, {sector, (bytes + SECTOR - 1) / SECTOR, file.memory});
    disc_turn();
    return ++file.ticket;
}

Disc disc_done(u32 ticket, u32 *size) { return ticket == file.ticket ? disc_done(size) : Disc::FAILED; }

u32 disc_there() { return file.state == Disc::BUSY ? static_cast<u32>(queue.of[READ_FILE].left.to - file.memory) : file.size; }

void disc_leave(u32 ticket) {
    if (ticket == file.ticket && file.wanted && file.state == Disc::BUSY && reads_drop(queue, READ_FILE)) file.state = Disc::FAILED;
}

Disc disc_done(u32 *size) {
    if (!file.wanted) return Disc::FAILED;
    if (file.found && file.state == Disc::BUSY) {
        if (const int result = reads_result(queue, READ_FILE)) file.state = result > 0 ? Disc::READ : Disc::FAILED;
    }
    if (file.state == Disc::BUSY) return Disc::BUSY;
    file.wanted = false;
    if (file.state == Disc::READ) *size = file.size;
    return file.state;
}

void disc_stop() {
    if (!file.wanted) return;
    file.wanted = false;
    if (!file.found || file.state != Disc::BUSY || reads_drop(queue, READ_FILE)) return;
    while (!reads_result(queue, READ_FILE)) disc_wait();
}

void disc_land_begin(u32 sector, u32 sectors, void *memory) {
    reads_ask(queue, READ_LAND, {sector, sectors, static_cast<u8 *>(memory)});
    disc_turn();
}

Disc disc_land_done() {
    const int result = reads_result(queue, READ_LAND);
    return result > 0 ? Disc::READ : result < 0 ? Disc::FAILED : Disc::BUSY;
}

void disc_land_stop() {
    if (reads_drop(queue, READ_LAND)) return;
    while (!reads_result(queue, READ_LAND)) disc_wait();
}

bool disc_find(const char *name, u32 *sector, u32 *size) {
    disc_stop();
    while (reading) disc_wait();
    sceCdlFILE f;
    if (!find(name, f)) return false;
    *sector = f.lsn;
    *size = f.size;
    return true;
}

bool disc_read_sectors(u32 sector, u32 sectors, void *memory) {
    disc_stop();
    reads_ask(queue, READ_FILE, {sector, sectors, static_cast<u8 *>(memory)});
    for (;;) {
        if (const int result = reads_result(queue, READ_FILE)) return result > 0;
        disc_wait();
    }
}

void disc_meanwhile(void (*work)()) { meanwhile = work; }
void disc_meanwhile_also(void (*work)()) { meanwhile_also = work; }
void disc_meanwhile_tick() { if (meanwhile_also) meanwhile_also(); }
Reads &disc_queue() { return queue; }

// Waits for the whole file. If it is packed (format/packed.md) it is unpacked while it comes.
static void *read_whole(const char *name, u32 *size, bool into_region) {
    constexpr u32 SLICE = 64 * 1024; // unpacked before the drive and the speech are looked after again: 1.5 ms
    const u32 start = cycles();
    alignas(64) static u8 first[SECTOR];
    u32 sector, bytes;
    sceCdDiskReady(0);
    if (!disc_find(name, &sector, &bytes) || !bytes || !disc_read_sectors(sector, 1, first)) return nullptr;
    PackedHeader head{};
    const bool packed = packed_is(first, bytes);
    if (packed) memcpy(&head, first, sizeof head);
    if (packed && packed_check(head, bytes)) return nullptr;
    const u32 sectors = (bytes + SECTOR - 1) / SECTOR, at = packed ? packed_place(head) : 0, all = at + sectors * SECTOR;
    const u32 mark = into_region ? region_mark() : 0;
    auto *memory = static_cast<u8 *>(into_region ? region_take(all) : memalign(64, all));
    if (!memory) return nullptr;
    u8 *const to = memory + at;
    memcpy(to, first, SECTOR);
    Lz4 z = packed_start(head, to, memory);
    int result = sectors > 1 ? 0 : 1;
    if (!result) reads_ask(queue, READ_FILE, {sector + 1, sectors - 1, to + SECTOR});
    while (!result) {
        disc_wait();
        // What the drive writes lies in other lines of the cache than what has come: pieces are whole sectors, and begin at a multiple of 64.
        if (packed) packed_go(z, head, static_cast<u32>(queue.of[READ_FILE].left.to - to), SLICE);
        result = reads_result(queue, READ_FILE);
    }
    while (packed && result > 0 && !lz4_done(z)) {
        packed_go(z, head, bytes, SLICE);
        if (z.failed) result = -1;
        disc_wait();
    }
    if (result < 0) {
        if (!into_region) free(memory);
        return nullptr;
    }
    if (packed) {
        if (into_region) region_back(mark + ((head.size + 63) & ~63u));
        else if (void *shrunk = realloc(memory, head.size)) memory = static_cast<u8 *>(shrunk);
    }
    *size = packed ? head.size : bytes;
    flow.file_kib = bytes / 1024;
    flow.file_us = (cycles() - start) / EE_MHZ;
    return memory;
}
void *disc_read(const char *name, u32 *size) { return read_whole(name, size, false); }
void *disc_read_room(const char *name, u32 *size) { return read_whole(name, size, true); }
