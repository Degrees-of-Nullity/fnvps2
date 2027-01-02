// Writes DMA chains: tags, VIF codes and GS registers one after another. For what is in core/ only.
#pragma once
#include "chain.h"
#include "packet.h"

#include <string.h>

constexpr uint32_t vif(uint32_t command, uint32_t num, uint32_t immediate) { return command << 24 | num << 16 | immediate; }
constexpr uint32_t VIF_NOP = 0;
constexpr uint32_t VIF_FLUSH = vif(0x11, 0, 0);
constexpr uint32_t VIF_FLUSHA = vif(0x13, 0, 0); // waits for uploads too
constexpr uint32_t VIF_FLUSHE = vif(0x10, 0, 0);
constexpr uint32_t VIF_STCYCL = vif(0x01, 0, 0x0101);
constexpr uint32_t VIF_MSCAL = vif(0x14, 0, 0);
constexpr uint32_t V4_32 = 0x6c, V3_32 = 0x68, V2_32 = 0x64, V4_8 = 0x6e, V3_16 = 0x69, V2_16 = 0x65;
constexpr uint32_t VIF_STROW = vif(0x30, 0, 0); // four numbers follow
constexpr uint32_t VIF_ADD = vif(0x05, 0, 1), VIF_PLAIN = vif(0x05, 0, 0); // whether they are added to what is unpacked
constexpr uint32_t PACKED_PROGRAM = 166; // where VU1 starts for whole numbers: packed_start in world.vsm, which test_world_vsm.py compares
constexpr uint32_t HAZE_PROGRAM = 280; // haze_start in world.vsm
constexpr uint32_t HAZE_BLEND_PROGRAM = 426; // haze_blend_start
constexpr uint32_t PACKED_HAZE_PROGRAM = 664; // packed_haze_start
constexpr uint32_t PACKED_BLEND_HAZE_PROGRAM = 826; // packed_blend_haze_start
constexpr uint32_t LAND_PROGRAM = 988; // land_start: packed, but lit by a normal in each corner, and with its matrix in its own buffer (land_light.h)
constexpr uint32_t LAND_HAZE_PROGRAM = 1089; // land_haze_start
constexpr uint32_t FROM_TOP = 1 << 15, UNSIGNED = 1 << 14;

enum GsRegister : uint32_t {
    PRIM = 0x00, RGBAQ = 0x01, UV = 0x03, XYZ2 = 0x05, TEX0_1 = 0x06, CLAMP_1 = 0x08, FOG = 0x0a, TEX1_1 = 0x14, XYOFFSET_1 = 0x18,
    PRMODECONT = 0x1a, PRMODE = 0x1b, FOGCOL = 0x3d, TEXFLUSH = 0x3f, SCISSOR_1 = 0x40, ALPHA_1 = 0x42, DIMX = 0x44, DTHE = 0x45, COLCLAMP = 0x46, TEST_1 = 0x47, FRAME_1 = 0x4c, ZBUF_1 = 0x4e, BITBLTBUF = 0x50, TRXPOS = 0x51, TRXREG = 0x52, TRXDIR = 0x53, FINISH = 0x61,
};
constexpr uint64_t TEST_ALWAYS = uint64_t{1} << 16 | uint64_t{1} << 17;
// Texels at less than half alpha are skipped; nearer or equal depth wins.
constexpr uint64_t TEST_WORLD = 1 | 5 << 1 | 64 << 4 | uint64_t{1} << 16 | uint64_t{2} << 17;

constexpr uint64_t TEST_BLEND = 1 | 6 << 1 | uint64_t{1} << 16 | uint64_t{2} << 17; // alpha above zero
constexpr uint64_t ALPHA_OVER = 0 | 1 << 2 | 0 << 4 | 1 << 6; // (source - behind) * alpha + behind
constexpr uint64_t alpha_fixed(uint32_t part) { return 0 | 1 << 2 | 2 << 4 | 1 << 6 | uint64_t{part} << 32; } // the same for all of it; 128: whole
constexpr uint64_t ALPHA_ADD = 0 | 2 << 2 | 0 << 4 | 1 << 6;  // source * alpha + behind

// Writes DMA tags, VIF codes and GS registers one after another.
class Writer {
public:
    explicit Writer(uint32_t *at) : p(at) {}
    void word(uint32_t v) { *p++ = v; }
    void real(float v) { memcpy(p++, &v, 4); }
    void pair(uint64_t v) { word(static_cast<uint32_t>(v)); word(static_cast<uint32_t>(v >> 32)); }
    bool aligned() const { return (reinterpret_cast<uintptr_t>(p) & 15) == 0; }
    void align() { while (!aligned()) word(VIF_NOP); }
    uint32_t *at() const { return p; }

    // A tag whose data follows it; close() fills in the length.
    void open() { tag = p; word(0); word(0); word(0); word(0); }
    void close() { align(); *tag = 1u << 28 | static_cast<uint32_t>(p - tag - 4) / 4; }
    void ref(const Packet &d) { word(3u << 28 | d.qwords); word(static_cast<uint32_t>(reinterpret_cast<uintptr_t>(d.data))); word(0); word(0); }
    void call(const uint32_t *chain) { word(5u << 28); word(static_cast<uint32_t>(reinterpret_cast<uintptr_t>(chain))); word(0); word(0); }
    void ret() { word(6u << 28); word(0); word(0); word(0); }
    void end() { word(7u << 28); word(0); word(0); word(0); }

    // GS registers through the VIF, after everything before them has been drawn.
    void registers(uint32_t count, uint32_t wait = VIF_FLUSH) {
        word(VIF_NOP); word(VIF_NOP); word(wait); word(vif(0x50, 0, count + 1));
        pair(uint64_t{count} | 1 << 15 | uint64_t{1} << 60);
        pair(0xe);
    }
    void reg(GsRegister r, uint64_t v) { pair(v); pair(r); }

private:
    uint32_t *p, *tag = nullptr;
};

// PRIM: Gouraud, textured triangles; registers ST, RGBAQ, XYZ2.
constexpr uint64_t batch_tag(uint32_t n, bool blend) { return uint64_t{n} | 1 << 15 | uint64_t{1} << 46 | uint64_t{3u | 1 << 3 | 1 << 4 | uint32_t{blend} << 6} << 47 | uint64_t{3} << 60; }
// Untextured Gouraud blended triangles for the outdoor horizon gradient band (0 VRAM).
constexpr uint64_t band_tag(uint32_t n) { return uint64_t{n} | 1 << 15 | uint64_t{1} << 46 | uint64_t{3u | 1 << 3 | 1 << 6} << 47 | uint64_t{3} << 60; }
constexpr uint32_t BATCH_REGISTERS = 0x512;
// With haze: XYZF2 (register 4) instead of XYZ2, PRIM fog bit 5 (tag bit 52) set.
constexpr uint32_t HAZE_REGISTERS = 0x412;
constexpr uint64_t HAZE_PRIM_FOG = uint64_t{1} << 52;
constexpr uint64_t haze_tag(uint32_t n, bool blend) { return batch_tag(n, blend) | HAZE_PRIM_FOG; }
constexpr uint32_t haze_tag_high(bool blend) { return static_cast<uint32_t>((batch_tag(0, blend) | HAZE_PRIM_FOG) >> 32); }

// One VIF packet that draws up to BATCH_VERTICES vertices, for what is made anew in each picture.
inline void vertices_with_tag(Writer &w, const RoomVertex *v, uint32_t n, uint64_t tag, uint32_t program = 0) {
    w.word(vif(V4_32, 1, FROM_TOP));
    w.pair(tag);
    w.pair(BATCH_REGISTERS);
    w.word(vif(V3_32, n, FROM_TOP | 1));
    for (uint32_t k = 0; k < n; ++k) for (float f : v[k].position) w.real(f);
    w.word(vif(V2_32, n, FROM_TOP | (1 + BATCH_VERTICES)));
    for (uint32_t k = 0; k < n; ++k) for (float f : v[k].uv) w.real(f);
    w.word(vif(V4_8, n, FROM_TOP | UNSIGNED | (1 + 2 * BATCH_VERTICES)));
    for (uint32_t k = 0; k < n; ++k) {
        uint32_t color;
        memcpy(&color, v[k].color, 4);
        w.word(color);
    }
    w.word(VIF_MSCAL | program);
    w.align();
}
inline void vertices(Writer &w, const RoomVertex *v, uint32_t n, bool blend, uint32_t program = 0) { vertices_with_tag(w, v, n, batch_tag(n, blend), program); }
inline void band_vertices(Writer &w, const RoomVertex *v, uint32_t n) { vertices_with_tag(w, v, n, band_tag(n)); }

// Writes all that orders something into the packet of a batch from a file (packet.h); its corners stay as they are.
inline void packet_ready(void *file, const RoomBatch &b, bool blend) {
    const uint32_t n = b.count;
    auto *const p = const_cast<uint32_t *>(packet_of(file, b));
    p[0] = VIF_STROW;
    for (int i = 0; i < 3; ++i) p[1 + i] = static_cast<uint32_t>(packet_begin(b, i));
    p[4] = 0;
    p[5] = VIF_ADD;
    p[6] = vif(V3_16, n, FROM_TOP | 2);
    p[packet_uv(n) - 2] = VIF_PLAIN;
    p[packet_uv(n) - 1] = vif(V2_16, n, FROM_TOP | (2 + BATCH_VERTICES));
    p[packet_colors(n) - 1] = vif(V4_8, n, FROM_TOP | UNSIGNED | (2 + 2 * BATCH_VERTICES));
    Writer w(p + packet_tag(n) - 1);
    w.word(vif(V4_32, 2, FROM_TOP));
    w.pair(batch_tag(n, blend));
    w.pair(BATCH_REGISTERS);
    w.pair(0);
    w.real(b.whole);
    w.real(b.step);
    w.word(VIF_MSCAL | PACKED_PROGRAM);
    w.align();
}

// Words that the writers above and below take, each with its DMA tag.
constexpr uint32_t batch_words(uint32_t n) { return (4 + 9 + 6 * n + 3) & ~3u; }
constexpr uint32_t registers_words(uint32_t n) { return 4 + 8 + 4 * n; }
constexpr uint32_t REF_WORDS = 4, CALL_WORDS = 4, RET_WORDS = 4, END_WORDS = 4, CONSTANTS_WORDS = 4 + 4 + 8 * 4;

constexpr uint64_t screen_at(int x, int y) { return uint64_t(2048 - SCREEN_WIDTH / 2 + x) << 4 | uint64_t(2048 - SCREEN_HEIGHT / 2 + y) << 20; }

inline void use_texture(Writer &w, uint64_t tex0) {
    w.open();
    w.registers(1);
    w.reg(TEX0_1, tex0);
    w.close();
}
