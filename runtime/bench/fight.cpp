// The demo's fight, played by the engine's own code: 600 steps, then the frame with the most triangles.
#include "bench.h"
#include "show.h"

#include <graph.h>
#include <gs_psm.h>
#include <malloc.h>
#include <string.h>

extern "C" u8 kiln_room[], kiln_models[], kiln_models_end[];

namespace {

constexpr int STEPS = 600;
Combat combat, peak;
Nav nav;
Glow glow;
Scene scene;
Seen seen;
u64 tex0[512 + MODEL_TEXTURES], tiny[512 + MODEL_TEXTURES];
uint32_t *chain;
bool ready;

// The same places in graphics memory as in renderer.cpp, but for the picture of the results in front.
bool textures(const void *file, const RoomTexture *t, u32 count, u64 *out) {
    const auto *bytes = static_cast<const u8 *>(file);
    for (u32 i = 0; i < count; ++i, ++t) {
        const int row = t->width < 128 ? 128 : t->width;
        const int pixels = graph_vram_allocate(row, t->height, GS_PSM_8, GRAPH_ALIGN_BLOCK), palette = graph_vram_allocate(16, 16, GS_PSM_32, GRAPH_ALIGN_BLOCK);
        if (pixels < 0 || palette < 0) return false;
        List l;
        auto send = [&](int to, int psm, int pitch, int w, int h, const u8 *data, u32 size) {
            l.open();
            l.reg(gs::BITBLTBUF, u64(to / 64) << 32 | u64(pitch / 64) << 48 | u64(psm) << 56);
            l.reg(gs::TRXPOS, 0);
            l.reg(gs::TRXREG, u64(w) | u64(h) << 32);
            l.reg(gs::TRXDIR, 0);
            l.close();
            l.tag(size / 16, gs::IMAGE, 0, 0);
            for (u32 k = 0; k < size / 8; ++k) { u64 v; memcpy(&v, data + k * 8, 8); l.put(v); }
        };
        send(pixels, GS_PSM_8, row, t->width, t->height, bytes + t->index_offset, u32{t->width} * t->height);
        send(palette, GS_PSM_32, 64, 16, 16, bytes + t->palette_offset, 1024);
        l.open();
        l.reg(gs::TEXFLUSH, 0);
        l.close();
        l.send();
        auto log2_of = [](u32 v) { return static_cast<u64>(31 - __builtin_clz(v)); };
        out[i] = u64(pixels / 64) | u64(row / 64) << 14 | u64{GS_PSM_8} << 20 | log2_of(t->width) << 26 | log2_of(t->height) << 30 | u64{1} << 34 | u64(palette / 64) << 37 | u64{1} << 61;
    }
    return true;
}

// The place of the scissor's value in a chain, to narrow it to one pixel.
u64 *scissor_of(uint32_t *words) {
    for (u32 i = 0; i < 256; i += 4) if (words[i + 2] == gs::SCISSOR && words[i + 3] == 0) return reinterpret_cast<u64 *>(words + i);
    return nullptr;
}

} // namespace

void fight_redraw() { if (ready) chain_time(chain); }

void fight_tests() {
    progress("R01");
    auto *room = reinterpret_cast<RoomHeader *>(kiln_room);
    auto *models = reinterpret_cast<ModelHeader *>(kiln_models);
    if (model_check(models, static_cast<u32>(kiln_models_end - kiln_models))) return;
    graph_vram_clear();
    const bool placed = graph_vram_allocate(WIDE, SCREEN_HEIGHT, GS_PSM_16, GRAPH_ALIGN_PAGE) == static_cast<int>(DISPLAY * 2048) &&
                        graph_vram_allocate(SCREEN_WIDTH, SCREEN_HEIGHT, GS_PSM_16, GRAPH_ALIGN_PAGE) == static_cast<int>(FRAME * 2048) &&
                        graph_vram_allocate(SCREEN_WIDTH, SCREEN_HEIGHT, GS_PSMZ_16, GRAPH_ALIGN_PAGE) == static_cast<int>(DEPTH * 2048);
    if (!placed || room->textures > 512 || !textures(room, room_table<RoomTexture>(room, room->texture_offset), room->textures, tex0) ||
        !textures(models, model_table<RoomTexture>(models, models->texture_offset), models->textures, tex0 + room->textures)) return;
    packets_ready(room, 0, room->batches);
    packets_ready(models);
    auto *runs = static_cast<Run *>(memalign(64, (models->parts + 1) * sizeof(Run)));
    auto *run_words = static_cast<uint32_t *>(memalign(64, runs_words(models) * 4 + 64));
    if (!runs || !run_words) return;
    runs_build(run_words, runs, models, tex0 + room->textures);
    const Stage stage{room, chain_first_add(room), tex0, DEPTH * 2048, {models, runs, room->textures}};
    chain = static_cast<uint32_t *>(memalign(64, chain_words(stage) * 4));
    if (!chain) return;
    program_load();

    glow_open(glow, room);
    seen_reset(seen);
    scene.seen = &seen;
    nav_build(nav, room);
    combat_start(combat, room, nav, FIGHTERS);
    combat.safe = true;
    static u32 step_time[STEPS], build_time[STEPS];
    FrameStats stats{}, most{};
    u32 peak_step = 0;
    for (int i = 0; i < STEPS; ++i) {
        FlushCache(0); // renderer_draw() has just emptied it
        int on = DIntr();
        u32 from = cycles();
        combat_step(combat, room, nav, combat_bot(combat, room, nav), 1.0f / 30.0f);
        step_time[i] = cycles() - from;
        from = cycles();
        stats = {};
        seen_from(seen, room, combat.me.feet);
        show(scene, combat, glow, false, stats, nullptr);
        chain_build(chain, stage, scene, FRAME * 2048, stats);
        build_time[i] = cycles() - from;
        if (on) EIntr();
        if (stats.triangles > most.triangles) { most = stats; peak = combat; peak_step = static_cast<u32>(i); }
    }
    record_sorted("R01", step_time, STEPS);
    record_sorted("R02", build_time, STEPS);

    seen_from(seen, room, peak.me.feet);
    show(scene, peak, glow, false, stats, nullptr);
    const u32 sprites = scene.sprite_count, quads = scene.quads.count, parts = scene.placed_count;
    // Batches of the room whose triangles have to be tested one by one.
    const View view = view_of(scene.camera);
    Plane screen[CLIP_PLANES], limits[CLIP_PLANES];
    view_screen(view, scene.camera.eye, screen);
    view_safe(view, scene.camera.eye, limits);
    u32 tested = 0;
    const auto *b = room_table<RoomBatch>(room, room->batch_offset);
    for (u32 i = 0; i < room->batches; ++i) tested += seen_batch(seen, i) && view_shows(b[i], screen) && view_leaves(b[i], limits);
    auto build = [&](const Stage &s) { stats = {}; chain_build(chain, s, scene, FRAME * 2048, stats); };
    // Every texture replaced by one of 8 x 8: what stays is no change of texture page.
    const u64 one = make_texture(PAGES - 2, 3, PAGES - 1);
    for (u64 &t : tiny) t = one;
    Stage small = stage;
    small.tex0 = tiny;
    small.models.runs = nullptr; // they hold the real textures
    build(small);
    measure("R04", RUNS, [] { return chain_time(chain); });
    build(stage);
    if (u64 *s = scissor_of(chain)) { // one pixel: all but the drawing
        const u64 whole = *s;
        *s = 0;
        measure("R05", RUNS, [] { return chain_time(chain); });
        *s = whole;
    }
    measure("R03", RUNS, [] { return chain_time(chain); });
    ready = true;
    // The EE reads 128 KiB while this frame is drawn: S04 is the same alone.
    measure("R12", RUNS, [] {
        FlushCache(0);
        const int on = DIntr();
        arm_finish();
        *reinterpret_cast<volatile u32 *>(0x10009020) = 0;
        *reinterpret_cast<volatile u32 *>(0x10009030) = reinterpret_cast<u32>(chain);
        asm volatile("sync.l");
        const u32 from = cycles();
        *reinterpret_cast<volatile u32 *>(0x10009000) = 0x105;
        const u32 took = walk(arena + 0x200000, 0x20000, 64);
        wait_finish(from);
        if (on) EIntr();
        return took;
    });
    auto quiet = [](auto f) {
        FlushCache(0);
        const int on = DIntr();
        const u32 from = cycles();
        f();
        const u32 took = cycles() - from;
        if (on) EIntr();
        return took;
    };
    measure("R06", RUNS, [&] { return quiet([&] { build(stage); }); });
    static Combat nobody;
    nobody = peak;
    for (Fighter &f : nobody.fighters) f.doing = Doing::AWAY;
    measure("R07", RUNS, [&] { return quiet([&] { show(scene, nobody, glow, false, stats, nullptr); }); });
    measure("R08", RUNS, [&] { return quiet([&] { show(scene, peak, glow, false, stats, nullptr); }); });
    // Facts. If they differ from another run's, the fight went another way there, and R01 to R08 are not
    // about the same work: consoles and emulators round differently.
    record("R20", stats.triangles, stats.batches, sprites);
    record("R21", quads, stats.clipped, parts);
    record("R22", static_cast<u32>(combat.broken), static_cast<u32>(combat.shots), static_cast<u32>(combat.hits));
    record("R24", tested, room->batches, room->textures);
    record("R23", peak_step, static_cast<u32>(peak.me.feet[0] + 100000.0f), static_cast<u32>(peak.me.feet[1] + 100000.0f));
}
