// The drive: sequential speed at both edges and in the middle, seeks by distance, two streams at once.
// Only reads, about 40 MiB and 90 seeks in all: less than a game does while it loads. Times are microseconds.
#include "bench.h"

#include <libcdvd.h>
#include <string.h>

namespace {

// tools/bench.py writes images with PADDING sectors before the padding, each of which begins with its own number.
constexpr u32 SECTOR = 2048, PADDING = 8192, CHUNK = 1024; // sectors; a chunk is 2 MiB
u32 errors, wrong, retries;
alignas(64) u8 volume[SECTOR];

u32 microseconds(u32 c) { return static_cast<u32>(u64{c} * 1000 / 294912); }

bool wait_drive(u32 from, u32 limit_ms) {
    while (sceCdSync(1)) if (microseconds(cycles() - from) > limit_ms * 1000) { sceCdBreak(); return false; }
    return true;
}

// Reads and returns how long it took; 0 when it failed after three tries.
u32 read(u32 sector, u32 count, u8 *to, bool stamped = true) {
    if (errors > 2) return 0; // a bad disc: enough
    for (int i = 0; i < 3; ++i) {
        SyncDCache(to, to + count * SECTOR);
        InvalidDCache(to, to + count * SECTOR);
        sceCdRMode mode{};
        mode.spindlctrl = SCECdSpinNom; // as in runtime/ee/system.cpp
        mode.datapattern = SCECdSecS2048;
        const u32 from = cycles();
        if (sceCdRead(sector, count, to, &mode) && wait_drive(from, 8000) && sceCdGetError() == SCECdErNO) {
            const u32 took = microseconds(cycles() - from);
            // The numbers prove that the right sectors came from the disc.
            if (stamped) for (u32 k = 0; k < count; ++k) wrong += *reinterpret_cast<const volatile u32 *>(reinterpret_cast<u32>(to + k * SECTOR) | 0x20000000) != sector + k;
            return took;
        }
        ++retries;
    }
    ++errors;
    return 0;
}

int disc_type() {
    const u32 from = cycles();
    while (microseconds(cycles() - from) < 9000000) {
        const int t = sceCdGetDiskType();
        if (t >= SCECdPSCD || t < 0) return t;
        if (t == SCECdNODISC && microseconds(cycles() - from) > 3000000) return 0;
    }
    return 0;
}

void sequential(const char *id, u32 at) {
    constexpr int TIMES = 5;
    u32 t[TIMES];
    progress(id);
    read(at, CHUNK, arena); // the seek and the start
    for (int i = 0; i < TIMES; ++i) t[i] = read(at + CHUNK * static_cast<u32>(i + 1), CHUNK, arena);
    record_sorted(id, t, TIMES);
}

// There and back, always to sectors not read before. A read of 16 sectors: what arrives with the first block.
void seek(const char *id, u32 low, u32 distance) {
    constexpr int TIMES = 8;
    static u32 fresh;
    u32 t[TIMES];
    progress(id);
    read(low + fresh, 16, arena);
    for (int i = 0; i < TIMES; ++i) {
        // Not always the same part of a turn between the end of one read and the next.
        for (u32 from = cycles(); cycles() - from < 294912u * (3 + static_cast<u32>(i) * 5 % 13);) {}
        fresh += 16;
        t[i] = read(low + fresh + (i & 1 ? 0 : distance), 16, arena);
    }
    record_sorted(id, t, TIMES);
    fresh += 16;
}

} // namespace

void disc_tests() {
    progress("W00");
    const int type = disc_type();
    const bool readable = type == SCECdPS2CD || type == SCECdPS2CDDA || type == SCECdPS2DVD;
    u32 sectors = 0;
    if (readable && read(16, 1, arena, false)) {
        memcpy(volume, arena, SECTOR);
        if (memcmp(volume, "\1CD001", 6) == 0) memcpy(&sectors, volume + 80, 4);
    }
    // The number of the disc's kind (20: DVD), its size in MiB, and 1 when it is ours and large enough.
    bool ours = sectors >= PADDING * 4 && read(PADDING, 1, arena, false) && *reinterpret_cast<u32 *>(arena) == PADDING;
    record("W00", static_cast<u32>(type & 0xff), sectors / 512, ours);
    if (!ours) return;
    errors = wrong = retries = 0;
    const u32 last = sectors - CHUNK * 8, middle = (PADDING + sectors) / 2;
    sequential("W01", PADDING + 4096);
    sequential("W02", middle);
    sequential("W03", last);
    const u32 base = PADDING + 16384, room = sectors - base - 8192;
    constexpr struct { const char *id; u32 distance; } SEEKS[] = {{"W11", 64}, {"W12", 4096}, {"W13", 14000}, {"W14", 65536}, {"W15", 524288}};
    for (const auto &s : SEEKS) if (s.distance < room) seek(s.id, base, s.distance);
    seek("W16", base, room); // nearly the whole disc
    // The EE reads memory for about 30 ms, alone and while the drive fills other memory.
    auto work = [] { u32 sum = 0; for (int i = 0; i < 40; ++i) sum += walk(arena + 0x300000, 0x40000, 64); return sum; };
    measure("W21", 5, work);
    progress("W22");
    u32 t[5];
    for (int i = 0; i < 5; ++i) {
        sceCdRMode mode{};
        mode.spindlctrl = SCECdSpinNom;
        const u32 from = cycles();
        SyncDCache(arena, arena + CHUNK * SECTOR);
        InvalidDCache(arena, arena + CHUNK * SECTOR);
        if (!sceCdRead(middle + 16384 + static_cast<u32>(i) * CHUNK, CHUNK, arena, &mode)) ++errors;
        while (microseconds(cycles() - from) < 200000) {} // until it has found the place
        t[i] = work();
        wait_drive(from, 8000);
        if (sceCdGetError() != SCECdErNO) ++errors;
    }
    record_sorted("W22", t, 5);
    // A pack of 1 MiB and 64 KiB of sound in turn, far apart: one round.
    progress("W23");
    const u32 far = 524288 < room ? 524288 : room / 2;
    for (int i = 0; i < 5; ++i) {
        const u32 k = static_cast<u32>(i);
        t[i] = read(base + 8192 + k * 512, 512, arena) + read(base + far + 8192 + k * 32, 32, arena);
    }
    record_sorted("W23", t, 5);
    record("W30", errors, retries, wrong);
    sceCdStop(); // it need not turn while the pages are photographed
    sceCdSync(0);
}
