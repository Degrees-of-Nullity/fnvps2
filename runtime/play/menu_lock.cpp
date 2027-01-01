// LockWork a lock. The rules are in story/lock.h; here are the buttons and the picture, which is made of plain quads.
#include "menu_inner.h"

#include <math.h>

namespace menu {
using story::LockWork;

constexpr float SHOWN = 1.2f; // seconds for which one sees how it ended

static int pins_of(const Story &s) { return s.count_of(player_of(s), story::table<Form>(s.file, story::KNOWN)[story::PIN]); }

void lock_begin(Menus &m, Story &s) {
    const int level = rows_of<story::Placed>(s, story::PLACED)[s.index(m.of)].lock;
    m.lock = story::lock_work(level, s.value(player_of(s), story::LOCKPICK), pins_of(s), float(s.random(1000)) / 999);
    m.lock_left = SHOWN;
    m.still = 3; // the press that opened the page does not turn the lock
}

void lock_step(Menus &m, Story &s, uint32_t p, const Input &in, float seconds) {
    LockWork &k = m.lock;
    if (k.phase == LockWork::OPENED || k.phase == LockWork::NO_PINS) m.lock_left -= seconds;
    if (p & BUTTON_CIRCLE || m.lock_left <= 0) {
        m.own = Page::NONE;
        if (k.phase == LockWork::OPENED) s.activate(m.of, player_of(s)); // now as if it had never been locked
        return;
    }
    float by = in.move_x * fabsf(in.move_x) * 100; // slow and exact near the middle of the stick
    if (in.held & BUTTON_RIGHT) by = 30;
    if (in.held & BUTTON_LEFT) by = -30;
    if (!(in.held & BUTTON_CROSS)) m.still &= 2;
    if (fabsf(by) < 1) m.still &= 1;
    if (!(m.still & 2)) k.move(by * seconds);
    switch (k.step(seconds, in.held & BUTTON_CROSS && !(m.still & 1))) {
    case LockWork::BREAKS:
        s.pin_broke();
        m.still |= 1; // who still holds the button does not break the next one with it
        break;
    case LockWork::OPENS: s.picked(m.of); break;
    default: break;
    }
}

static void disc(Pen &p, int x, int y, int radius, uint32_t color) {
    constexpr int HIGH = 4;
    for (int i = -radius; i < radius; i += HIGH) {
        const float from = float(i) + HIGH / 2;
        const int half = int(sqrtf(float(radius * radius) - from * from));
        p.plain(x - half, y + i, 2 * half, HIGH, color);
    }
}

// From `from` to `to` pixels away from x, y; degrees as in lock.h.
static void rod(Pen &p, int x, int y, float degrees, int from, int to, int thick, uint32_t color) {
    const float a = degrees * (3.14159265f / 180), dx = -cosf(a), dy = -sinf(a);
    for (int r = from; r <= to; r += 3) p.plain(x + int(lroundf(dx * float(r))) - thick / 2, y + int(lroundf(dy * float(r))) - thick / 2, thick, thick, color);
}

void draw_lock(Pen &p) {
    const Menus &m = p.m;
    const LockWork &k = m.lock;
    constexpr int X = UI_WIDTH / 2, Y = 236;
    static const char *const hard[] = {"Very easy", "Easy", "Average", "Hard", "Very hard", ""};
    static const char *const says[] = {"", "The pin broke.", "That was the last pin.", "The lock is open."};
    p.page(p.s.name_of(m.of), hard[story::lock_class(k.level)]);
    disc(p, X, Y, 104, LINE), disc(p, X, Y, 96, DARKER);
    disc(p, X, Y, 60, k.phase == LockWork::OPENED ? TEAL : CLAY), disc(p, X, Y, 54, WARM);
    // The keyhole turns with the lock: upright, and flat when it is open.
    disc(p, X, Y, 12, DARKER);
    rod(p, X, Y, 90 + k.turn, -34, 34, 8, DARKER);
    if (k.phase == LockWork::PICKS) {
        const float shakes = k.stopped ? (int(k.health * 60) & 1 ? 1.2f : -1.2f) : 0;
        rod(p, X, Y, k.pin + shakes, 14, 130, 4, k.stopped ? HURT : CREAM);
    } else if (k.phase != LockWork::OPENED) {
        rod(p, X, Y, k.pin, 14, 34, 4, FAINT); // the piece that stayed in it
    }
    const char *now = k.phase == LockWork::PICKS ? k.stopped ? "It won't turn. Let go!" : "" : says[k.phase];
    p.middle(p.small, X, Y + 108, now, 300, k.phase == LockWork::OPENED ? TEAL : HURT);
    p.write(LEFT + INSIDE, 90, "Pins", 90, QUIET), p.number(LEFT + INSIDE + 110, 90, float(k.pins), CREAM);
    p.write(LEFT + INSIDE, 90 + ROW, value_name(p.s, story::LOCKPICK), 90, QUIET), p.number(LEFT + INSIDE + 110, 90 + ROW, k.skill, CREAM);
    const Pen::Hint hints[] = {{BUTTON_CROSS, "hold to turn the lock", k.phase != LockWork::PICKS}, {BUTTON_CIRCLE, "leave", false}};
    p.write(LEFT + INSIDE, BOTTOM - 57, "Turn the pin with the left stick.", 300, QUIET);
    p.hints(LEFT + INSIDE, BOTTOM - 28, hints, 2);
}

} // namespace menu
