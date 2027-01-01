#include "pages.h"

// A step's time in microseconds, to the nearest. What is no time is nothing, and an hour is the most.
static uint32_t microseconds(float seconds) {
    return !(seconds > 0.0f) ? 0 : seconds > 3600.0f ? 360000000u : static_cast<uint32_t>(seconds * 1e6f + 0.5f);
}

void pages_start(Pages &p, const StyleHeader *style) {
    p = Pages{};
    p.count = style->pages_offset ? style->pages : 0;
    for (uint32_t i = 0; i < p.count; ++i) p.page[i] = style_page(style, i);
    p.gone = pages_on(p) ? p.page[0].tenths * 100000 : 0;
}

bool pages_step(Pages &p, bool down, float seconds) {
    if (!pages_on(p)) return false;
    // The button as it is held now, and how long the page has stood until now.
    const uint32_t passed = microseconds(seconds);
    if (down) {
        if (p.up && p.stood >= PAGE_STANDS && p.gone > p.stood + PAGE_FADE) p.gone = p.stood + PAGE_FADE; // it goes out from here
    } else {
        p.up = true;
    }
    p.stood += passed;
    if (p.stood < p.gone) return true;
    // A step runs past the end of a page: what is left of it belongs to the next, so that the clock holds. A step longer than the fade is not a
    // picture that came late: the clock stood still, and the next page has its whole time.
    const uint32_t over = passed <= PAGE_FADE ? p.stood - p.gone : 0;
    ++p.at;
    if (!pages_on(p)) return false;
    p.stood = 0;
    p.gone = p.page[p.at].tenths * 100000 - over;
    p.up = !down;
    return true;
}

float pages_light(const Pages &p) {
    if (!pages_on(p)) return 0.0f;
    const uint32_t left = p.gone - p.stood;
    const uint32_t t = p.stood < left ? p.stood : left;
    return t >= PAGE_FADE ? 1.0f : static_cast<float>(t) / PAGE_FADE;
}

void pages_draw(const Pages &p, const StyleHeader &style, Quads &q) {
    if (!pages_on(p)) return;
    // Black over everything that was there.
    quad_plain(q, 0, 0, UI_WIDTH, UI_HEIGHT, 0x80000000);
    const float light = pages_light(p);
    if (light <= 0.0f) return;
    const StylePage &a = p.page[p.at];
    const char *above = style_words(&style, a.large), *below = style_words(&style, a.small);
    const Letters large = style_large(&style), small = style_small(&style);
    const int width = PAGE_RIGHT - PAGE_LEFT;
    Line top[PAGE_LARGE_LINES], under[PAGE_SMALL_LINES];
    // The engine's own breaking, in the width of the safe words; of what needs more lines than these, the rest is not drawn.
    const uint32_t wanted = text_break(large, above, width, top, PAGE_LARGE_LINES);
    const uint32_t asked = *below ? text_break(small, below, width, under, PAGE_SMALL_LINES) : 0;
    const uint32_t lines = wanted < PAGE_LARGE_LINES ? wanted : PAGE_LARGE_LINES, rest = asked < PAGE_SMALL_LINES ? asked : PAGE_SMALL_LINES;
    const int tall = static_cast<int>(text_size(large).line), low = static_cast<int>(text_size(small).line), gap = 12;
    // Both sentences as one block, in the middle of the picture; every line in the middle of the safe words.
    int y = (UI_HEIGHT - (static_cast<int>(lines) * tall + (rest ? gap + static_cast<int>(rest) * low : 0))) / 2;
    const auto says = [&](const Letters &letters, const Line *row, uint32_t count, const char *text, StyleColor which, int step) {
        const uint32_t cover = static_cast<uint32_t>(0x80 * light); // 0x80 covers: with less of it the letters stand in the black
        for (uint32_t i = 0; i < count; ++i, y += step)
            text_write(q, letters, PAGE_LEFT + (width - text_width(letters, text + row[i].start, row[i].length)) / 2, y, text + row[i].start, row[i].length,
                       (style_color(&style, which) & 0xffffff) | cover << 24);
    };
    says(large, top, lines, above, STYLE_TEXT, tall);
    if (rest) {
        y += gap;
        says(small, under, rest, below, STYLE_SECOND, low);
    }
}
