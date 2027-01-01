// Measures what docs/cost-model.md assumes. Needs no controller, writes to no memory card and no EEPROM.
// The numbers go to the screen in pages and to `bench_results`.
#include "bench.h"

#include <iopcontrol.h>
#include <libcdvd.h>
#include <rom0_info.h>
#include <sifrpc.h>
#include <initializer_list>
#include <string.h>

volatile Results bench_results{};
alignas(64) u8 arena[4 * 1024 * 1024];

void record(const char *id, u32 a, u32 b, u32 c) {
    if (bench_results.count >= MAX_LINES) return;
    volatile Result &l = bench_results.line[bench_results.count];
    for (int i = 0; i < 4; ++i) l.id[i] = i < 3 ? id[i] : 0;
    l.min = a < MOST ? a : MOST;
    l.median = b < MOST ? b : MOST;
    l.max = c < MOST ? c : MOST;
    bench_results.count = bench_results.count + 1;
}

void record_sorted(const char *id, u32 *t, int count) {
    for (int i = 1; i < count; ++i) for (int k = i; k > 0 && t[k] < t[k - 1]; --k) { const u32 s = t[k]; t[k] = t[k - 1]; t[k - 1] = s; }
    record(id, t[0], t[count / 2], t[count - 1]);
}

extern "C" u8 _ftext[], _etext[], kiln_room[], kiln_models[], kiln_models_end[];

// Which build this is: results of different ones must not be compared as if they were the same.
static u32 sum(const u8 *p, const u8 *end) {
    u32 s = 1;
    for (; p < end; p += 4) s = s * 31 + *reinterpret_cast<const u32 *>(p);
    return s % MOST;
}

static void text(volatile char *to, const char *from, int room) {
    int i = 0;
    for (; i < room - 1 && from[i] > ' ' && from[i] < 127; ++i) to[i] = from[i];
    to[i] = 0;
}

int main() {
    SifInitRpc(0);
    while (!SifIopReset("", 0)) {}
    while (!SifIopSync()) {}
    SifInitRpc(0);
    sceCdInit(SCECdINIT);

    char name[32] = {};
    GetRomName(name);
    text(bench_results.rom, name, sizeof bench_results.rom);
    memset(name, 0, sizeof name);
    u32 status = 0;
    // Reads the model's name, eight letters at a time, as sceCdRM() of newer modules does. That one, too, asks
    // for the drive controller's version first: before 1.5 there is no such command, and the name stays empty.
    u8 version[16] = {}, first = 0;
    if (!sceCdApplySCmd(3, &first, 1, version) || (version[1] << 16 | version[2] << 8 | version[3]) < 0x10500) status = 1;
    for (u8 part = 0; part < 16 && !status; part += 8) {
        u8 answer[16] = {};
        if (!sceCdApplySCmd(0x17, &part, 1, answer) || answer[0]) status = 1;
        else memcpy(name + part, answer + 1, 8);
    }
    text(bench_results.model, name, sizeof bench_results.model);
    for (volatile char *c = bench_results.model; *c; ++c) if (*c == ' ') *c = '-';

    bench_results.version = 1;
    bench_results.magic = 0x48434e42; // BNCH
    screen_start();
    record("Z02", sum(_ftext, _etext), sum(kiln_room, kiln_models), sum(kiln_models, kiln_models_end));
    u32 ms = 0; // added up in parts, because the counter starts again after 14 seconds
    for (auto *group : {draw_tests, vu_tests, answer_tests, work_tests, pack_tests, fight_tests}) {
        const u32 from = cycles();
        group();
        ms += (cycles() - from) / 294912;
    }
    record("Z01", ms, static_cast<u32>(GetMemorySize()) >> 20, lost()); // ms, MiB, 1: something hung
    disc_tests();
    screen_results();
}
