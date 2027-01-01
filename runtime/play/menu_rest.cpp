// The page of sleeping and waiting: how many hours, and how they go by.
#include "menu_inner.h"

namespace menu {

constexpr int DAY = 24;

void rest_begin(Menus &m) {
    m.hours.asked = m.hours.sleeps ? 8 : 1;
    m.hours.goes = false;
}

void rest_page(Menus &m, uint32_t p) {
    Menus::Hours &h = m.hours;
    if (p & BUTTON_CIRCLE) { // what has gone by has gone by
        m.own = Page::NONE;
        return;
    }
    if (h.goes) return;
    const int by = (p & BUTTON_RIGHT ? 1 : 0) - (p & BUTTON_LEFT ? 1 : 0) + (p & (BUTTON_R1 | BUTTON_UP) ? 6 : 0) - (p & (BUTTON_L1 | BUTTON_DOWN) ? 6 : 0);
    const int to = h.asked + by;
    h.asked = uint8_t(to < 1 ? 1 : to > DAY ? DAY : to);
    if (p & BUTTON_CROSS) h.left = h.asked, h.goes = true, h.next = 0.5f;
}

static void time_text(Words &w, float hour) {
    const int minutes = whole(hour * 60, 0, 1000000) % (DAY * 60);
    w.number(float(minutes / 60));
    w.add(minutes % 60 < 10 ? ":0" : ":");
    w.number(float(minutes % 60));
}

void draw_rest(Pen &p) {
    const Menus &m = p.m;
    const Menus::Hours &h = m.hours;
    constexpr int WIDTH = 380, HIGH = 190, X = (UI_WIDTH - WIDTH) / 2, Y = 118, INNER = WIDTH - 2 * INSIDE;
    if (h.sleeps && h.goes) quad_plain(p.q, 0, 0, UI_WIDTH, UI_HEIGHT, 0x80000000);
    p.panel(X, Y, WIDTH, HIGH);
    p.write(p.large, X + INSIDE, Y + 7, h.sleeps ? (h.goes ? "You sleep" : "Sleep") : h.goes ? "You wait" : "Wait", INNER, CREAM);
    const int hours = h.goes ? h.left : h.asked;
    const Form clock = rows_of<Form>(p.s, story::KNOWN)[story::HOUR];
    const float now = p.s.is(clock, Kind::GLOBAL) ? p.s.globals[p.s.index(clock)] : 0;
    char text[48];
    Words w(text, sizeof text);
    w.number(float(hours)), w.add(hours == 1 ? " hour, until " : " hours, until "), time_text(w, now + float(hours));
    p.middle(p.large, X + WIDTH / 2, Y + 56, text, INNER, CREAM);
    constexpr int STEP = INNER / DAY, ALL = STEP * DAY, LINE_X = X + (WIDTH - ALL) / 2;
    p.bar(LINE_X, Y + 96, ALL, 8, float(hours) / DAY, TEAL);
    for (int i = 6; i < DAY; i += 6) p.plain(LINE_X + i * STEP, Y + 106, 2, 6, QUIET);
    Words t(text, sizeof text);
    t.add("Now "), time_text(t, now);
    p.middle(p.small, X + WIDTH / 2, Y + 118, text, INNER, QUIET);
    const Pen::Hint begins[] = {{BUTTON_LEFT, "1", false}, {BUTTON_R1, "6", false}, {BUTTON_CROSS, h.sleeps ? "sleep" : "wait", false}, {BUTTON_CIRCLE, "back", false}};
    const Pen::Hint goes[] = {{BUTTON_CIRCLE, "stop", false}};
    if (h.goes) p.hints(X + INSIDE, Y + HIGH - 30, goes, 1);
    else p.hints(X + INSIDE, Y + HIGH - 30, begins, 4);
}

} // namespace menu
