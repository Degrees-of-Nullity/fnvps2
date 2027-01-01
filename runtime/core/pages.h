// What a disc says before its opening film (docs/invariants.md, 48): up to four pages, each a large sentence and a small one under it, in the
// middle of a black picture. The words are the disc's, in its style file (format/style.md); here are the steps, by the clock, and the drawing
// as quads for the menus' writer. Both know no console.
#pragma once
#include "style.h"
#include "text.h"

constexpr uint32_t PAGE_FADE = 300000;   // microseconds: how a page comes and goes, inside its time
constexpr uint32_t PAGE_STANDS = 1000000; // CROSS or START goes on to the next page once the one that is on has stood so long
constexpr uint32_t PAGE_LARGE_LINES = 2, PAGE_SMALL_LINES = 4; // drawn of the two sentences; what needs more is cut (the tool looks that the disc's fit)
constexpr int PAGE_LEFT = 48, PAGE_RIGHT = 592; // from the one edge of safe words to the other, as the menus' (play/menu_inner.h)

// Its times are counted in microseconds, so that a page ends when the clock says and not a picture late.
struct Pages {
    StylePage page[STYLE_PAGES]; // the disc's
    uint32_t count, at;          // how many there are, and how many have gone
    uint32_t stood, gone;        // how long the page that is on has stood, and when it goes
    bool up;                     // whether the button was let go since that page came: one held from before counts for nothing
};

void pages_start(Pages &p, const StyleHeader *style);
inline bool pages_on(const Pages &p) { return p.at < p.count; }
// One step of `seconds`, with CROSS or START `down`. Whether a page is on after it.
bool pages_step(Pages &p, bool down, float seconds);
// How much of the page's light there is, 0 to 1: it comes and goes in PAGE_FADE.
float pages_light(const Pages &p);
// Black over the whole picture, and the words of the page that is on. Nothing when none is.
void pages_draw(const Pages &p, const StyleHeader &style, Quads &q);
