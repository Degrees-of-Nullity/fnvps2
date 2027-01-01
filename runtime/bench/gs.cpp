// Packets for the GS, and timing until it has drawn them.
#include "bench.h"

#include <dma.h>
#include <gs_privileged.h>
#include <gs_psm.h>

namespace {

constexpr u32 ROOM = 640 * 1024; // bytes of a list
alignas(64) u8 buffer[ROOM];
bool hung;

volatile u32 &reg32(u32 a) { return *reinterpret_cast<volatile u32 *>(a); }
constexpr u32 VIF1 = 0x10009000, GIF = 0x1000a000; // DMA channels: CHCR, then MADR, QWC, TADR at 0x10 each
constexpr u32 START = 0x101, CHAIN = 4;            // from memory

} // namespace

bool lost() { return hung; }
void arm_finish() { *GS_REG_CSR = 2; }

bool wait_finish(u32 from) {
    while (!(*GS_REG_CSR & 2)) if (cycles() - from > 294912000u) { hung = true; return false; }
    return true;
}

List::List() : start(reinterpret_cast<u64 *>(buffer)), p(start) {}

void List::tag(u32 loops, u64 kind, u32 regs, u64 names, u64 prim) {
    put(loops | 1u << 15 | (prim == ~0ull ? 0 : 1ull << 46 | prim << 47) | kind << 58 | u64{regs & 15} << 60);
    put(names);
}
void List::open() { head = p; p += 2; n = 0; }
void List::close() {
    u64 *end = p;
    p = head;
    tag(n, gs::PACKED, 1, 0xe);
    p = end;
}

u32 List::time() {
    open();
    reg(gs::FINISH, 0);
    close();
    if (reinterpret_cast<u8 *>(p) > buffer + ROOM || quadwords() > 0xffff) { hung = true; return 0; }
    FlushCache(0);
    // No interrupt may come between: a field's handler would be counted. The GS still reads the
    // picture for the television; how much that costs is test K.
    const int on = DIntr();
    arm_finish();
    reg32(GIF + 0x10) = reinterpret_cast<u32>(start);
    reg32(GIF + 0x20) = quadwords();
    asm volatile("sync.l");
    const u32 from = cycles();
    reg32(GIF) = START;
    wait_finish(from);
    const u32 took = cycles() - from;
    if (on) EIntr();
    return took;
}

u32 chain_time(const void *chain) {
    FlushCache(0);
    const int on = DIntr();
    arm_finish();
    reg32(VIF1 + 0x20) = 0;
    reg32(VIF1 + 0x30) = reinterpret_cast<u32>(chain);
    asm volatile("sync.l");
    const u32 from = cycles();
    reg32(VIF1) = START | CHAIN;
    wait_finish(from);
    const u32 took = cycles() - from;
    if (on) EIntr();
    return took;
}

// The registers that runtime/core/chain.cpp sets, with the picture at its own place.
void environment(List &l, const Draw &d) {
    l.open();
    l.reg(gs::PRMODECONT, 1);
    l.reg(gs::FRAME_1, FRAME | u64{SCREEN_WIDTH / 64} << 16 | u64{GS_PSM_16} << 24);
    l.reg(gs::ZBUF, DEPTH | u64{GS_PSM_16} << 24 | u64{!(d.depth && d.write_depth)} << 32);
    l.reg(gs::XYOFFSET, 0);
    l.reg(gs::SCISSOR, u64{SCREEN_WIDTH - 1} << 16 | u64{SCREEN_HEIGHT - 1} << 48);
    l.reg(gs::COLCLAMP, 1);
    l.reg(gs::DTHE, 1);
    l.reg(gs::CLAMP, 0);
    l.reg(gs::TEX1, d.bilinear ? 1 << 5 | 1 << 6 : 0);
    l.reg(gs::TEST, 1ull << 16 | (d.depth ? 2ull : 1ull) << 17);
    l.reg(gs::ALPHA, d.blend);
    if (d.tex0) { l.reg(gs::TEXFLUSH, 0); l.reg(gs::TEX0, d.tex0); }
    l.reg(gs::RGBAQ, 0x3f80000080406080ull);
    l.close();
}

static void image(List &l, u32 page, int psm, int row, int w, int h, u32 bytes) {
    l.open();
    l.reg(gs::BITBLTBUF, u64{page * 32} << 32 | u64(row / 64) << 48 | u64(psm) << 56);
    l.reg(gs::TRXPOS, 0);
    l.reg(gs::TRXREG, u64(w) | u64(h) << 32);
    l.reg(gs::TRXDIR, 0);
    l.close();
    l.tag(bytes / 16, gs::IMAGE, 0, 0);
    for (u32 i = 0; i < bytes / 8; ++i) l.put(0x0123456789abcdefull * (i + 1));
}

u64 make_texture(u32 page, int log_size, u32 palette_page) {
    const int side = 1 << log_size, row = side < 128 ? 128 : side;
    List l;
    image(l, page, GS_PSM_8, row, side, side, static_cast<u32>(side * side));
    image(l, palette_page, GS_PSM_32, 64, 16, 16, 1024);
    l.open();
    l.reg(gs::TEXFLUSH, 0);
    l.close();
    l.send();
    return u64{page * 32} | u64(row / 64) << 14 | u64{GS_PSM_8} << 20 | u64(log_size) << 26 | u64(log_size) << 30 | 1ull << 34 | u64{palette_page * 32} << 37 | 1ull << 61;
}
