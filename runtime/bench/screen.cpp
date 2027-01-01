// The display: the tests' progress, then the results in pages to be photographed.
#include "bench.h"

#include <debug.h>
#include <graph.h>
#include <gs_privileged.h>
#include <gs_psm.h>
#include <stdio.h>
#include <string.h>

extern "C" u8 msx[]; // the 8 x 8 letters of ps2sdk

namespace {

constexpr int HIGH = 448, LINES = 16, ROW = 20; // lines of results a page
int width = 512;
volatile u32 fields;
u32 field_at;
volatile u32 field_length;

s32 on_field(s32) {
    const u32 now = cycles();
    field_length = now - field_at;
    field_at = now;
    fields = fields + 1;
    ExitHandler();
    return 0;
}

int top() { return graph_get_region() == GRAPH_MODE_PAL ? 32 : 0; } // as in renderer.cpp

void area(List &l) {
    l.open();
    l.reg(gs::PRMODECONT, 1);
    l.reg(gs::FRAME_1, DISPLAY | u64(width / 64) << 16 | u64{GS_PSM_16} << 24);
    l.reg(gs::ZBUF, DEPTH | u64{GS_PSM_16} << 24 | 1ull << 32);
    l.reg(gs::XYOFFSET, 0);
    l.reg(gs::SCISSOR, u64(width - 1) << 16 | u64{HIGH - 1} << 48);
    l.reg(gs::TEST, 1 << 16 | 1 << 17);
    l.reg(gs::PRIM, 6);
}

// Letters twice their size: thick enough for an interlaced television and a photo.
void write(List &l, int x, int y, const char *t, u32 color) {
    l.reg(gs::RGBAQ, color | 0x80000000u);
    for (; *t; ++t, x += 16) for (int row = 0; row < 8; ++row) {
        const u8 bits = msx[static_cast<u8>(*t) * 8 + row];
        for (int c = 0; c < 8; ++c) {
            if (!(bits >> (7 - c) & 1)) continue;
            int end = c;
            while (end < 8 && (bits >> (7 - end) & 1)) ++end;
            l.reg(gs::XYZ2, at(x + c * 2, y + row * 2));
            l.reg(gs::XYZ2, at(x + end * 2, y + row * 2 + 2));
            c = end;
        }
    }
}

void clear(List &l) {
    l.reg(gs::RGBAQ, 0x80200c08u);
    for (int x = 0; x < width; x += 32) { l.reg(gs::XYZ2, at(x, 0)); l.reg(gs::XYZ2, at(x + 32, HIGH)); }
}

// ISO 7064, MOD 97-10, as in bank account numbers: letters count as 10 to 35, other signs as 36. It
// finds every single wrong digit and every swap of two neighbours. tools/bench.py has the same.
u32 check(const char *t) {
    u32 r = 0;
    for (; *t; ++t) {
        const u32 v = *t >= '0' && *t <= '9' ? *t - '0' : *t >= 'A' && *t <= 'Z' ? *t - 'A' + 10 : *t >= 'a' && *t <= 'z' ? *t - 'a' + 10 : 36;
        r = (r * (v < 10 ? 10 : 100) + v) % 97;
    }
    return 98 - r * 100 % 97;
}

void named(List &l, int y, const char *what, const volatile char *value) {
    char v[20], t[40];
    int i = 0;
    for (; value[i] && i < 19; ++i) v[i] = value[i];
    v[i] = 0;
    if (!i) strcpy(v, "UNKNOWN");
    char both[32];
    snprintf(both, sizeof both, "%s%s", what, v);
    snprintf(t, sizeof t, "%s %s %02u", what, v, static_cast<unsigned>(check(both)));
    write(l, 80, y, t, 0xffffff);
}

void page(u32 number) {
    List l;
    area(l);
    clear(l);
    char t[48];
    snprintf(t, sizeof t, "FNV-PS2 BENCH %u   PAGE %u OF %u", static_cast<unsigned>(bench_results.version), static_cast<unsigned>(number + 1), static_cast<unsigned>(bench_results.pages));
    write(l, 80, 30, t, 0x40c0ff);
    named(l, 54, "ROM", bench_results.rom);
    named(l, 74, "MODEL", bench_results.model);
    l.close();
    l.send();
    List lines;
    area(lines);
    for (u32 i = 0; i < LINES; ++i) {
        const u32 k = number * LINES + i;
        if (k >= bench_results.count) break;
        const volatile Result &r = bench_results.line[k];
        char id[4] = {r.id[0], r.id[1], r.id[2], 0}, all[32];
        const unsigned a = r.min, b = r.median, c = r.max;
        snprintf(all, sizeof all, "%s%07u%07u%07u", id, a, b, c);
        snprintf(t, sizeof t, "%s %7u %7u %7u %02u", id, a, b, c, static_cast<unsigned>(check(all)));
        write(lines, 80, 100 + static_cast<int>(i) * ROW, t, i & 1 ? 0xffffff : 0xb0ffd0);
    }
    lines.close();
    lines.send();
}

void set_width(int w) {
    width = w;
    graph_wait_vsync();
    graph_set_screen(0, top(), w, HIGH);
    graph_set_framebuffer_filtered(DISPLAY * PAGE / 4, w, GS_PSM_16, 0, 0);
}

} // namespace

void output(bool on) { if (on) graph_enable_output(); else graph_disable_output(); }

void show_frame(bool on) {
    graph_wait_vsync();
    if (on) graph_set_screen(0, top(), SCREEN_WIDTH, HIGH);
    graph_set_framebuffer_filtered((on ? FRAME : DISPLAY) * PAGE / 4, on ? SCREEN_WIDTH : width, GS_PSM_16, 0, 0);
    if (!on) graph_set_screen(0, top(), width, HIGH);
}

void screen_start() {
    const int region = graph_get_region(); // from the ROM
    graph_set_mode(GRAPH_MODE_INTERLACED, region, GRAPH_MODE_FIELD, GRAPH_ENABLE);
    graph_set_bgcolor(0, 0, 0);
    screen_tests();
    graph_enable_output();
    AddIntcHandler(INTC_VBLANK_S, on_field, 0);
    EnableIntc(INTC_VBLANK_S);
    // How long a field is, in EE cycles: the EE's clock against the television's.
    u32 t[31];
    for (int i = -2; i < 31; ++i) {
        const u32 f = fields;
        while (fields == f) {}
        if (i >= 0) t[i] = field_length;
    }
    record_sorted("N00", t, 31);
    record("N02", region == GRAPH_MODE_PAL, static_cast<u32>(*GS_REG_CSR >> 16 & 0xff), static_cast<u32>(*GS_REG_CSR >> 24 & 0xff)); // PAL, GS revision, GS id
}

void screen_tests() { set_width(512); }

void progress(const char *id) {
    static char group;
    if (id[0] == group) return; // drawing it changes nothing in the tests, but takes time
    group = id[0];
    List l;
    area(l);
    clear(l);
    char t[40];
    snprintf(t, sizeof t, "MEASURING %c", id[0]);
    write(l, 160, 200, t, 0xffffff);
    write(l, 64, 240, "TAKES UNDER 3 MINUTES", 0x40c0ff);
    l.close();
    l.send();
}

void screen_results() {
    set_width(WIDE);
    bench_results.pages = (bench_results.count + LINES - 1) / LINES;
    bench_results.state = 1;
    const u32 stay = graph_get_region() == GRAPH_MODE_PAL ? 400 : 480; // eight seconds
    for (u32 number = 0;; number = number + 1) {
        const u32 pages = bench_results.pages, hold = bench_results.hold;
        if (hold) number = hold - 1;
        if (number > pages) number = 0;
        const bool picture = number == pages; // last, what the engine drew for R03
        show_frame(picture);
        if (picture) fight_redraw(); else page(number);
        bench_results.shown = number + 1;
        const u32 from = fields;
        while (fields - from < stay && bench_results.hold == hold) if (picture) { graph_wait_vsync(); fight_redraw(); }
        while (bench_results.hold == hold && hold) if (picture) { graph_wait_vsync(); fight_redraw(); }
    }
}
