// Shared by the tests. Times are EE cycles (294.912 MHz) unless a test says otherwise.
#pragma once
#include "chain.h"
#include <kernel.h>
#include <stdlib.h>
#include <tamtypes.h>

// ---- Results -----------------------------------------------------------------------------------
// tools/bench.py finds this by its symbol, or reads the same lines from the screen.
constexpr u32 MAX_LINES = 160, MOST = 9999999; // seven digits on the screen
struct Result { // one line of them
    char id[4]; // a letter and two digits
    u32 min, median, max;
};
struct Results {
    u32 magic;     // BNCH
    u32 version, state; // state: 0 measuring, 1 done
    u32 count, pages;
    u32 hold;      // written by a test: n shows page n - 1 and keeps it; pages + 1 the picture of R03
    u32 shown;     // the page on the screen
    char rom[20], model[20];
    Result line[MAX_LINES];
};
extern "C" volatile Results bench_results;

void record(const char *id, u32 a, u32 b, u32 c); // facts: three numbers that belong together
void record_sorted(const char *id, u32 *times, int count);
void progress(const char *id); // on the screen, so that a person sees where it hangs

inline u32 cycles() {
    u32 c;
    asm volatile("mfc0 %0, $9" : "=r"(c));
    return c;
}

// Runs `f`, which returns its own time, once to warm up and then `times` times.
template <class F> void measure(const char *id, int times, F f) {
    u32 t[63];
    progress(id);
    f();
    for (int i = 0; i < times; ++i) t[i] = f();
    record_sorted(id, t, times);
}
constexpr int RUNS = 21;

// ---- GS ----------------------------------------------------------------------------------------
constexpr u32 PAGE = 8192; // bytes; a page of 16-bit pixels is 64 x 64
constexpr u32 DISPLAY = 0, FRAME = 70, DEPTH = 126, TEXTURES = 182, PAGES = 512; // in pages
constexpr int WIDE = 640; // of the pages of results; the tests run in the engine's own 512

namespace gs {
enum : u64 {
    PRIM = 0x00, RGBAQ = 0x01, ST = 0x02, UV = 0x03, XYZ2 = 0x05, TEX0 = 0x06, CLAMP = 0x08, NOP = 0x0f, TEX1 = 0x14, XYOFFSET = 0x18,
    PRMODECONT = 0x1a, TEXFLUSH = 0x3f, SCISSOR = 0x40, ALPHA = 0x42, DTHE = 0x45, COLCLAMP = 0x46, TEST = 0x47, FRAME_1 = 0x4c, ZBUF = 0x4e,
    BITBLTBUF = 0x50, TRXPOS = 0x51, TRXREG = 0x52, TRXDIR = 0x53, FINISH = 0x61,
};
constexpr u64 PACKED = 0, REGLIST = 1, IMAGE = 2;
constexpr u64 GOURAUD = 8, TEXTURED = 16, FOG = 32, BLENDED = 64, BY_UV = 256;
}

// A buffer of GIF packets.
class List {
public:
    List();
    void tag(u32 loops, u64 kind, u32 regs, u64 names, u64 prim = ~0ull);
    void put(u64 v) { *p++ = v; }
    void open();              // registers, one a quadword
    void reg(u64 r, u64 v) { put(v); put(r); ++n; }
    void close();
    u32 time();               // adds FINISH, sends it through PATH3, returns the cycles until the GS is done
    void send() { time(); }
    u32 quadwords() const { return static_cast<u32>(p - start) / 2; }
    u64 *data() const { return start; }

private:
    u64 *start, *p, *head = nullptr;
    u32 n = 0;
};

struct Draw {
    bool depth = false, write_depth = true, bilinear = true;
    u64 blend = 0;
    u64 tex0 = 0;
};
void environment(List &l, const Draw &d); // engine's registers for a frame of 512 x 448
constexpr u64 at(int x, int y) { return static_cast<u64>(x * 16) | static_cast<u64>(y * 16) << 16 | 1ull << 32; }
u64 make_texture(u32 page, int log_size, u32 palette_page); // 8 bits; returns TEX0
bool wait_finish(u32 from);
void arm_finish();
u32 chain_time(const void *chain); // VIF1; the chain has to end with FINISH
bool lost(); // something did not finish within a second

void screen_start();
void screen_tests();                 // 512 wide, as the engine shows it
[[noreturn]] void screen_results();  // shows the pages for ever
void show_frame(bool on);            // the picture that the tests draw into, instead of the pages
void output(bool on);

// ---- Groups of tests ---------------------------------------------------------------------------
void draw_tests();   // N F P B T U K
void vu_tests();     // V D S
void answer_tests(); // A
void work_tests();   // M C
void pack_tests();   // L
void fight_tests();  // R
void disc_tests();   // W
void fight_redraw(); // draws the picture of R03 again

void program_load();
[[gnu::noinline]] u32 walk(const u8 *memory, u32 bytes, u32 step); // reads a word every `step` bytes; the same code wherever it is used
extern u8 arena[4 * 1024 * 1024];                // work memory, 64-byte aligned
