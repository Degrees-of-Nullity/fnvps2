#include "quads.h"
#include "writer.h"

namespace {

// A run: DMA tag, VIF codes, GIF tag and TEX0, GIF tag of the quads. Then six registers of 64 bits for each quad.
constexpr uint32_t RUN_WORDS = 4 + 4 + 8 + 4, QUAD_WORDS = 12;
constexpr uint32_t SPRITE = 6, TEXTURED = 1 << 4, BLENDED = 1 << 6, BY_TEXEL = 1 << 8;
constexpr int REACH = 1700; // dots and lines beyond the picture's upper left corner; what goes farther is left out
constexpr uint32_t SEND_WORDS = 4 + 4 + 5 * 4 + 4 + REF_WORDS, SENT_WORDS = registers_words(1);
constexpr uint32_t BITS_4 = 0x14;
static_assert(PICTURE_BYTES % 16 == 0);
static_assert(MAX_QUADS <= 0x7fff && RUN_WORDS + MAX_QUADS * QUAD_WORDS <= 4 * 0xffff, "GIF: quads in a tag; VIF and DMA: quadwords");
static_assert(REACH < 2048 - SCREEN_WIDTH / 2 && REACH < 2048 - SCREEN_HEIGHT / 2 && REACH + SCREEN_WIDTH / 2 < 2048, "GS: a coordinate");

// The texels go the way of everything else that is drawn, so they come after the last picture and before this one's quads.
void send_picture(Writer &w, const void *texels, uint64_t sheet) {
    constexpr uint32_t QWORDS = PICTURE_BYTES / 16;
    const uint64_t place = (sheet & 0x3fff) + PICTURE_PAGE;
    w.open();
    w.word(VIF_NOP), w.word(VIF_NOP), w.word(VIF_FLUSH), w.word(vif(0x50, 0, 6 + QWORDS)); // the rest of it lies behind the next tag
    w.pair(4 | uint64_t{1} << 60);
    w.pair(0xe);
    w.reg(BITBLTBUF, place << 32 | uint64_t{2} << 48 | uint64_t{BITS_4} << 56);
    w.reg(TRXPOS, 0);
    w.reg(TRXREG, PICTURE_WIDTH | uint64_t{PICTURE_HEIGHT} << 32);
    w.reg(TRXDIR, 0);
    w.pair(QWORDS | 1 << 15 | uint64_t{2} << 58);
    w.pair(0);
    w.close();
    w.ref({texels, QWORDS});
    w.open();
    w.registers(1);
    w.reg(TEXFLUSH, 0);
    w.close();
}

} // namespace

void quad_span(const Quad &a, bool full_width, int &left, int &right) {
    left = full_width ? int(a.x) : dots_of(a.x);
    right = full_width ? int(a.x + a.width) : dots_of(a.x + a.width);
    // A letter has a dot for each texel of a picture 512 wide; 640 wide, it is 5/4 as wide, as its place is.
    if (a.width == 0 && a.height == 0) right = left + (full_width ? pixels_of(a.across) : int(a.across));
    else if (right == left && a.width > 0) ++right; // a thin line stays one
}

bool quad_add(Quads &q, const Quad &quad) {
    if (q.count >= MAX_QUADS) return false;
    q.list[q.count++] = quad;
    return true;
}

uint32_t quads_words() { return SEND_WORDS + SENT_WORDS + MAX_QUAD_RUNS * RUN_WORDS + MAX_QUADS * QUAD_WORDS; }

void quads_write(Writer &w, const Quads &q, const uint64_t *tex0, uint32_t textures, FrameStats &stats, bool full_width) {
    const int screen_w = full_width ? UI_WIDTH : SCREEN_WIDTH;
    uint32_t *run = nullptr; // the start of the present one
    uint32_t runs = 0, inside = 0, texture = PLAIN;
    auto close = [&] {
        if (!run) return;
        run[7] = vif(0x50, 0, 3 + inside * 3);
        run[16] = inside | 1 << 15;
        w.close();
    };
    if (q.picture && textures) send_picture(w, q.picture, tex0[0]);
    for (uint32_t i = 0; i < q.count; ++i) {
        const Quad &a = q.list[i];
        const bool plain = a.texture == PLAIN, sharp = a.width == 0 && a.height == 0;
        int left, right, top = a.y, bottom = a.y + a.height;
        quad_span(a, full_width, left, right);
        if (sharp) bottom = top + a.down;
        if (right <= left || bottom <= top || right <= 0 || bottom <= 0 || left >= screen_w || top >= SCREEN_HEIGHT) continue;
        if (left < -REACH || top < -REACH || right > REACH || bottom > REACH || (!plain && (a.texture >= textures || a.u + a.across > 512 || a.v + a.down > 512))) {
            ++stats.quads_lost;
            continue;
        }
        if (!run || (!plain && texture != PLAIN && a.texture != texture)) {
            if (runs == MAX_QUAD_RUNS) {
                stats.quads_lost += q.count - i;
                break;
            }
            close();
            ++runs;
            inside = 0;
            texture = PLAIN;
            run = w.at();
            w.open();
            for (int k = 0; k < 4; ++k) w.word(VIF_NOP); // the last becomes DIRECT
            w.pair(1 | uint64_t{1} << 60);
            w.pair(0xe);
            w.reg(TEX0_1, 0); // filled in by the first that has a texture
            w.pair(uint64_t{1} << 58 | uint64_t{6} << 60); // a list of PRIM RGBAQ UV XYZ2 UV XYZ2 for each
            w.pair(0x535310);
        }
        if (!plain && texture == PLAIN) {
            texture = a.texture;
            memcpy(run + 12, tex0 + texture, 8);
        }
        // The GS takes a texel's middle for its place plus a half, and asks at a dot's upper left corner: so the
        // piece begins half a dot further in, measured in texels.
        const int width = right - left, height = bottom - top;
        const uint32_t du = a.across == width ? 8 : uint32_t(a.across) * 8 / uint32_t(width), dv = a.down == height ? 8 : uint32_t(a.down) * 8 / uint32_t(height);
        w.pair(SPRITE | BLENDED | (plain ? 0 : TEXTURED | BY_TEXEL));
        w.pair(a.color);
        w.pair((a.u * 16u + du) | (a.v * 16u + dv) << 16);
        w.pair(screen_at(left, top));
        w.pair(((a.u + a.across) * 16u + du) | ((a.v + a.down) * 16u + dv) << 16);
        w.pair(screen_at(right, bottom));
        ++inside;
        ++stats.quads;
    }
    close();
}
