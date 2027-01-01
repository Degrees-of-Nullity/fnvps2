// What the GS takes: fill, changes of page, triangles, transfers. Everything through PATH3.
#include "bench.h"

#include <gs_psm.h>

namespace {

using namespace gs;
constexpr u32 TEXTURE = TEXTURES, PALETTE = TEXTURES + 16; // 256 x 256 at 8 bits is 8 pages
u64 tex0, other_palette;
constexpr u64 OVER = 0 | 1 << 2 | 0 << 4 | 1 << 6, SPRITE = 6;

// One picture of w x h sprites, in columns from left to right, each from top to bottom.
void fill(const char *id, int w, int h, Draw d = {}, int pictures = 1) {
    measure(id, RUNS, [&] {
        List l;
        environment(l, d);
        const bool t = d.tex0 != 0;
        l.open();
        l.reg(PRIM, SPRITE | (t ? TEXTURED | BY_UV : 0) | (d.blend ? BLENDED : 0));
        l.close();
        const u32 count = static_cast<u32>(pictures * (SCREEN_WIDTH / w) * (SCREEN_HEIGHT / h));
        l.tag(count, REGLIST, t ? 4 : 2, t ? 0x5353 : 0x55);
        for (int k = 0; k < pictures; ++k) for (int x = 0; x < SCREEN_WIDTH; x += w) for (int y = 0; y < SCREEN_HEIGHT; y += h) {
            // A texel for a pixel, so a texture page (128 x 64) is as long in use as in a room.
            const int u = x & 255, v = y & 255;
            if (t) l.put(static_cast<u64>(u * 16 + 8) | static_cast<u64>(v * 16 + 8) << 16);
            l.put(at(x, y));
            if (t) l.put(static_cast<u64>((u + w) * 16 + 8) | static_cast<u64>((v + h) * 16 + 8) << 16);
            l.put(at(x + w, y + h));
        }
        return l.time();
    });
}

constexpr int HOPS = 2048;
enum class Hop { SAME, RIGHT, DOWN, FAR };
// Sprites of 8 x 8, each in a page chosen by `hop`: the same work, only the pages differ.
void hops(const char *id, Hop hop, Draw d = {}, bool texture_hops = false) {
    measure(id, RUNS, [&] {
        List l;
        environment(l, d);
        const bool t = d.tex0 != 0;
        l.open();
        l.reg(PRIM, SPRITE | (t ? TEXTURED | BY_UV : 0));
        l.close();
        l.tag(HOPS, REGLIST, t ? 4 : 2, t ? 0x5353 : 0x55);
        for (int i = 0; i < HOPS; ++i) {
            const int cell = i / 2 % 16, odd = i & 1; // within a quarter of a page, away from its other half
            int x = cell % 4 * 8, y = cell / 4 * 8;
            if (hop == Hop::RIGHT) x += odd * 64;
            if (hop == Hop::DOWN) y += odd * 64;
            if (hop == Hop::FAR) { const int page = i * 13 % 56; x += page % 8 * 64; y += page / 8 * 64; }
            const int u = cell % 4 * 8 + (texture_hops ? odd * 128 : 0), v = cell / 4 * 8;
            if (t) l.put(static_cast<u64>(u * 16 + 8) | static_cast<u64>(v * 16 + 8) << 16);
            l.put(at(x, y));
            if (t) l.put(static_cast<u64>((u + 8) * 16 + 8) | static_cast<u64>((v + 8) * 16 + 8) << 16);
            l.put(at(x + 8, y + 8));
        }
        return l.time();
    });
}

float quiet(int v) { return static_cast<float>(v) / 256.0f; }
u64 pair(float a, float b) {
    union { float f[2]; u64 v; } u{{a, b}};
    return u.v;
}

// Triangles as the engine sends them: ST, RGBAQ, XYZ2 packed, three corners each, with depth.
void triangles(const char *id, int side, int count) {
    Draw d;
    d.depth = true;
    d.tex0 = tex0;
    measure(id, RUNS, [&] {
        List l;
        environment(l, d);
        l.tag(static_cast<u32>(count) * 3, PACKED, 3, 0x512, 3 | GOURAUD | TEXTURED);
        for (int i = 0; i < count; ++i) {
            const int across = SCREEN_WIDTH / side, x = i / 2 % across * side, y = i / 2 / across % (SCREEN_HEIGHT / side) * side, far = i & 1;
            const int cx[3] = {x + far * side, x + side, x}, cy[3] = {y + far * side, y, y + side};
            for (int k = 0; k < 3; ++k) {
                l.put(pair(quiet(cx[k]), quiet(cy[k])));
                l.put(0x3f800000);
                l.put(0x0000006000000080ull);
                l.put(0x0000008000000060ull);
                l.put(static_cast<u64>(cx[k] * 16) | static_cast<u64>(cy[k] * 16) << 32);
                l.put(1000);
            }
        }
        return l.time();
    });
}

constexpr int STRIP = 8192;
// Strips of nothing but positions, two in a quadword, so that the GIF is no limit. `legs` in 1/16 pixel.
void strip(const char *id, u64 kind, int legs, bool sprites = false) {
    Draw d;
    d.tex0 = kind & TEXTURED ? tex0 : 0;
    measure(id, RUNS, [&] {
        List l;
        environment(l, d);
        for (int i = 0; i < STRIP; ++i) {
            const int k = i % 128;
            if (k == 0) { // a new row; writing PRIM ends the old strip
                l.open();
                l.reg(PRIM, (sprites ? SPRITE : 4) | kind);
                l.close();
                l.tag(64, REGLIST, 2, 0x55);
            }
            const int x = 4 + k / 2 * legs, y = 4 + (k & 1) * legs + i / 128 % 56 * 128;
            l.put(static_cast<u64>(x) | static_cast<u64>(y) << 16 | 1ull << 32);
        }
        return l.time();
    });
}

} // namespace

void draw_tests() {
    tex0 = make_texture(TEXTURE, 8, PALETTE);
    make_texture(TEXTURE + 8, 7, PALETTE + 1);
    other_palette = (tex0 & ~(0x3fffull << 37)) | u64{(PALETTE + 1) * 32} << 37;

    { // Depth 0 everywhere: all that follows is nearer or equal, so it passes the test.
        List l;
        environment(l, {});
        l.open();
        l.reg(ZBUF, DEPTH | u64{GS_PSM_16} << 24);
        l.reg(PRIM, SPRITE);
        l.reg(XYZ2, 0);
        l.reg(XYZ2, u64{SCREEN_WIDTH * 16} | u64{SCREEN_HEIGHT * 16} << 16);
        l.close();
        l.send();
    }

    // An empty list: what starting and noticing the end costs.
    measure("N01", RUNS, [] { List l; environment(l, {}); return l.time(); });

    // F: a picture of 512 x 448 without a texture. By width without depth, with depth, then by height.
    fill("F01", 8, 448); fill("F02", 16, 448); fill("F03", 32, 448); fill("F04", 64, 448); fill("F05", 128, 448); fill("F06", 512, 448);
    Draw deep;
    deep.depth = true;
    fill("F11", 16, 448, deep); fill("F12", 32, 448, deep); fill("F13", 64, 448, deep); fill("F14", 128, 448, deep); fill("F15", 512, 448, deep);
    fill("F21", 32, 2); fill("F22", 32, 8); fill("F23", 32, 64);

    // P: a change of page, by itself. Frame; frame with depth; texture; palette.
    hops("P01", Hop::SAME); hops("P02", Hop::RIGHT); hops("P03", Hop::DOWN); hops("P04", Hop::FAR);
    hops("P05", Hop::SAME, deep); hops("P06", Hop::RIGHT, deep);
    Draw near;
    near.tex0 = tex0;
    near.bilinear = false;
    hops("P08", Hop::SAME, near); hops("P09", Hop::SAME, near, true);
    for (int load = 0; load < 2; ++load) measure(load ? "P11" : "P10", RUNS, [&] {
        List l;
        environment(l, near);
        l.open();
        for (int i = 0; i < 512; ++i) l.reg(TEX0, (i & 1 ? other_palette : tex0) & ~(u64{!load} << 61));
        l.close();
        return l.time();
    });

    // B: what each thing done to a pixel adds, 32 wide; then blended squares as smoke is.
    Draw b = near;
    fill("B01", 32, 448, b);
    b.bilinear = true;
    fill("B02", 32, 448, b);
    b.blend = OVER;
    fill("B03", 32, 448, b);
    b.blend = 0;
    b.depth = true;
    fill("B04", 32, 448, b);
    b.blend = OVER;
    b.write_depth = false;
    fill("B05", 32, 448, b); fill("B06", 128, 64, b); fill("B07", 512, 448, b);

    // T: triangles as the engine's, legs of 2 to 64 pixels; then the setup alone.
    triangles("T01", 2, 2048); triangles("T02", 4, 2048); triangles("T03", 8, 2048); triangles("T04", 16, 1024); triangles("T05", 32, 512); triangles("T06", 64, 224);
    strip("T11", 0, 4); strip("T12", GOURAUD | TEXTURED, 4); strip("T13", GOURAUD | TEXTURED, 64); strip("T14", GOURAUD | TEXTURED | FOG, 4); strip("T15", 0, 4, true);

    // U: transfers. 16,384 quadwords that do nothing; 256 KiB of texture; 64 palettes.
    measure("U01", RUNS, [] {
        List l;
        l.tag(16384, PACKED, 1, 0xf);
        for (int i = 0; i < 32768; ++i) l.put(0);
        return l.time();
    });
    auto upload = [](const char *id, int count, int psm, int w, int h, u32 bytes) {
        measure(id, RUNS, [&] {
            List l;
            for (int k = 0; k < count; ++k) {
                l.open();
                l.reg(BITBLTBUF, u64{(TEXTURE + 24) * 32} << 32 | u64(w < 64 ? 1 : w / 64) << 48 | u64(psm) << 56);
                l.reg(TRXPOS, 0);
                l.reg(TRXREG, u64(w) | u64(h) << 32);
                l.reg(TRXDIR, 0);
                l.close();
                l.tag(bytes / 16, IMAGE, 0, 0);
                for (u32 i = 0; i < bytes / 8; ++i) l.put(i);
            }
            return l.time();
        });
    };
    upload("U03", 4, GS_PSM_8, 256, 256, 65536);
    upload("U04", 64, GS_PSM_32, 16, 16, 1024);

    // K: sixteen flat pictures, with the television reading the picture and without.
    fill("K01", 32, 448, {}, 16);
    output(false);
    fill("K02", 32, 448, {}, 16);
    output(true);
}
