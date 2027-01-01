// What lies flat over the picture: panels, letters and pictures of the menus, in one list. Later ones cover earlier ones.
#pragma once
#include <stdint.h>

constexpr int UI_WIDTH = 640, UI_HEIGHT = 448; // pixels; the picture has fewer dots across
constexpr uint32_t MAX_QUADS = 1500;
constexpr uint32_t MAX_QUAD_RUNS = 128; // most changes of texture among them
constexpr uint16_t PLAIN = 0xffff;

struct Quad {
    int16_t x, y, width, height; // width and height 0: a dot for every texel, so that letters stay sharp
    uint16_t u, v, across, down; // the piece of the texture, in texels
    uint32_t color;   // red lowest; alpha 0x80 covers. Texels are multiplied by it, and 0x80 leaves them as they are
    uint16_t texture; // PLAIN: only the colour. Plain ones between others change no texture
};
struct Quads {
    uint32_t count;
    Quad list[MAX_QUADS];
    const void *picture; // PICTURE_BYTES of texels, on 16 bytes, sent before the quads of this picture; null: none
};
// The one place for such a picture, in 4 bits a texel: the last page of the sheet of letters (style.h).
constexpr uint32_t PICTURE_WIDTH = 80, PICTURE_HEIGHT = 96, PICTURE_BYTES = PICTURE_WIDTH * PICTURE_HEIGHT / 2;
constexpr uint32_t PICTURE_PAGE = 15 * 32, FLAT_PALETTE = PICTURE_PAGE + 20, PICTURE_PALETTE = PICTURE_PAGE + 28; // blocks from the sheet's; a picture leaves the last two free

// False when the list is full.
bool quad_add(Quads &q, const Quad &quad);
inline bool quad_plain(Quads &q, int x, int y, int width, int height, uint32_t color) {
    return quad_add(q, {int16_t(x), int16_t(y), int16_t(width), int16_t(height), 0, 0, 0, 0, color, PLAIN});
}

// Dots of the picture, from its left edge, for pixels and back, to the nearest. dots_of(pixels_of(d)) is d.
constexpr int BIAS = 1 << 16;
constexpr int dots_of(int pixels) { return (pixels * 4 + 2 + 5 * BIAS) / 5 - BIAS; }
constexpr int pixels_of(int dots) { return (dots * 5 + 2 + 4 * BIAS) / 4 - BIAS; }

// Left and right edge of a quad on the picture: in dots of 512 across, or with `full_width` of 640 across (the film).
void quad_span(const Quad &a, bool full_width, int &left, int &right);

class Writer;
struct FrameStats;
// Most words that any list takes in a chain.
uint32_t quads_words();
// `tex0`: one for each of the menus' textures (style.h); the first one's place is that of the sheet.
void quads_write(Writer &w, const Quads &q, const uint64_t *tex0, uint32_t textures, FrameStats &stats, bool full_width = false);
