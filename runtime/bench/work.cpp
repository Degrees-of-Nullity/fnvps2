// What the EE takes: memory, caches, and the parts of building a chain, by the engine's own code.
#include "bench.h"

#include <string.h>

extern "C" u8 kiln_room[], kiln_models[];

namespace {

template <class F> u32 alone(F f) { // without interrupts, from an empty cache, as after renderer_draw()
    FlushCache(0);
    const int on = DIntr();
    const u32 from = cycles();
    f();
    const u32 took = cycles() - from;
    if (on) EIntr();
    return took;
}

void memory() {
    constexpr u32 LINES = 4096;
    // Every line of 256 KiB once, in a random order that forms one ring: nothing can be fetched ahead.
    auto *next = reinterpret_cast<u32 *>(arena);
    u32 random = 12345;
    for (u32 i = 0; i < LINES; ++i) next[i * 16] = i;
    for (u32 i = LINES - 1; i > 0; --i) {
        random = random * 1664525 + 1013904223;
        const u32 k = (random >> 8) % i, s = next[i * 16];
        next[i * 16] = next[k * 16];
        next[k * 16] = s;
    }
    measure("M01", RUNS, [&] { return alone([&] {
        u32 at = 0;
        for (u32 i = 0; i < LINES; ++i) at = *const_cast<volatile u32 *>(next + at * 16);
        asm volatile("" : : "r"(at));
    }); });
    measure("M02", RUNS, [] { return alone([] { walk(arena, 256 * 1024, 64); }); });
    // Boxes of batches: 48 bytes each, six numbers read, as the plane tests do.
    measure("M03", RUNS, [] { return alone([] {
        const auto *b = reinterpret_cast<const RoomBatch *>(arena);
        float sum = 0;
        for (int i = 0; i < 4096; ++i) sum += b[i].min[0] + b[i].min[1] + b[i].min[2] + b[i].max[0] + b[i].max[1] + b[i].max[2];
        asm volatile("" : : "f"(sum));
    }); });
    measure("M04", RUNS, [] { return alone([] { memcpy(arena + 0x100000, arena, 65536); }); });
    measure("M05", RUNS, [] { return alone([] { for (int i = 0; i < 64; ++i) { memcpy(arena + 0x100000, arena, 2048); asm volatile("" : : : "memory"); } }); });
    auto dirty = [] { for (u32 i = 0; i < 8192; i += 64) *reinterpret_cast<volatile u32 *>(arena + i) = i; };
    measure("M06", RUNS, [] { return alone([] { FlushCache(0); }); });
    auto flush = [&](bool read_again) {
        FlushCache(0);
        const int on = DIntr();
        dirty();
        const u32 from = cycles();
        FlushCache(0);
        if (read_again) walk(arena, 8192, 64);
        const u32 took = cycles() - from;
        if (on) EIntr();
        return took;
    };
    measure("M07", RUNS, [&] { return flush(false); });
    measure("M08", RUNS, [&] { return flush(true); });
    measure("M09", RUNS, [] { return alone([] { memset(arena + 0x100000, 1, 256 * 1024); }); });
}

// A room made for one purpose: `count` batches of 72 corners, all with the same texture; `own`: each has a packet of its own.
RoomHeader *room_of(u32 count, bool own) {
    memset(arena, 0, 0x100000);
    auto *r = reinterpret_cast<RoomHeader *>(arena);
    r->textures = 1;
    r->batches = r->opaque_batches = count;
    r->texture_offset = sizeof(RoomHeader);
    r->batch_offset = 128;
    r->packet_offset = 128 + ((count * sizeof(RoomBatch) + 63) & ~63u);
    auto *b = reinterpret_cast<RoomBatch *>(arena + r->batch_offset);
    for (u32 i = 0; i < count; ++i) b[i] = {0, r->packet_offset + (own ? i * packet_qwords(72) * 16 : 0), 72, 256, {100, -20, -20}, 0.25f, {110, 20, 20}, 0};
    return r;
}

Scene scene;

void chains() {
    static Run runs[PARTS + 1];
    static uint32_t run_words[256 * 24] __attribute__((aligned(64)));
    const auto *file = reinterpret_cast<const ModelHeader *>(kiln_models);
    const Run *called = nullptr;
    static u64 tex0[64];
    auto *out = reinterpret_cast<uint32_t *>(arena + 0x200000);
    FrameStats stats{};
    memset(static_cast<void *>(&scene), 0, sizeof scene);
    auto build = [&](const char *id, RoomHeader *room) {
        const Stage stage{room, chain_first_add(room), tex0, DEPTH * 2048, {file, called, room->textures}};
        measure(id, RUNS, [&] {
            stats = {};
            return alone([&] { chain_build(out, stage, scene, FRAME * 2048, stats); });
        });
    };
    build("C00", room_of(0, false));
    build("C01", room_of(1024, false)); // all visible
    RoomHeader *r = room_of(1024, false);
    auto *b = reinterpret_cast<RoomBatch *>(arena + r->batch_offset);
    for (int i = 0; i < 1024; ++i) { // half behind the eye: the first plane says so; half too low: the last one
        if (i & 1) b[i].min[0] = -110, b[i].max[0] = -100;
        else b[i].min[2] = 480, b[i].max[2] = 500;
    }
    build("C02", r);
    // 32 batches whose boxes reach behind the eye. First no triangle does, then all do.
    for (int cut = 0; cut < 2; ++cut) {
        r = room_of(32, true);
        b = reinterpret_cast<RoomBatch *>(arena + r->batch_offset);
        for (int i = 0; i < 32; ++i) {
            b[i].min[0] = -20;
            auto *words = const_cast<uint32_t *>(packet_of(r, b[i]));
            auto *place = reinterpret_cast<int16_t *>(words + PACKET_PLACES);
            for (int k = 0; k < 72; ++k) {
                const int at[3] = {cut && k % 3 == 0 ? -20 : 105, k % 3 == 1 ? 9 : 0, k % 3 == 2 ? 9 : 0};
                for (int j = 0; j < 3; ++j) *place++ = static_cast<int16_t>(at[j] * 4 - packet_begin(b[i], j));
                words[packet_colors(72) + static_cast<u32>(k)] = 0x80646464;
            }
        }
        build(cut ? "C04" : "C03", r);
    }
    const u32 cut = stats.clipped, lost_cuts = stats.clip_lost;
    r = room_of(0, false);
    scene.placed_count = MAX_PLACED;
    for (u32 i = 0; i < MAX_PLACED; ++i) scene.placed[i] = {LIMB_PART[i % LIMBS], {{{1, 0, 0}, {0, 1, 0}, {0, 0, 1}}, {400, static_cast<float>(i) * 3.0f - 72.0f, 0}}, {1, 1, 1}};
    build("C05", r);
    record("C09", stats.batches, cut, lost_cuts); // batches in those 48 parts; triangles cut in C04 and left out
    if (file->parts <= PARTS && runs_words(file) <= sizeof run_words / 4) { // the same parts, their batches called and not listed
        runs_build(run_words, runs, file, tex0);
        called = runs;
        build("C10", r);
        called = nullptr;
    }
    scene.placed_count = 0;
    scene.sprite_count = 48;
    for (u32 i = 0; i < 48; ++i) scene.sprites[i] = {{200, static_cast<float>(i), 0}, 5, static_cast<float>(i), TEXTURE_PUFF, {100, 100, 100, 60}, false};
    build("C06", r);
    scene.sprite_count = 0;
    for (int i = 0; i < 256; ++i) quad_plain(scene.quads, i, 10, 5, 5, 0x80ffffff);
    build("C07", r);
}

} // namespace

void work_tests() {
    memory();
    chains();
}
