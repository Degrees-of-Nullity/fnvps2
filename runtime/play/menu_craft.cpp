// What can be made here: the recipes on the left, on the right what one of them takes and gives. The story opens the page.
#include "menu_inner.h"

namespace menu {

static const story::Recipe &recipe_of(const Story &s, uint16_t i) { return rows_of<story::Recipe>(s, story::RECIPES)[i]; }

// Conditions may have changed by what was made: so the list is made anew, and the mark stays on its recipe.
static void fill(Menus &m, Story &s) {
    const uint16_t was = m.at[0] < m.list_count ? m.list[m.at[0]] : uint16_t(0xffff);
    m.list_count = 0;
    m.list_cut = false;
    for (uint32_t i = 0; i < count_of(s, story::RECIPES); ++i) {
        if (!s.offered(int(i))) continue;
        if (i == was) m.at[0] = m.list_count;
        put(m, uint16_t(i), s.makeable(int(i)));
    }
    if (m.at[0] >= m.list_count) m.at[0] = uint16_t(m.list_count ? m.list_count - 1 : 0);
}

void recipes_begin(Menus &m, Story &s) { fill(m, s); }

void recipes_step(Menus &m, Story &s, uint32_t p) {
    if (p & BUTTON_CIRCLE) {
        s.close_menu();
        return;
    }
    move(m.at[0], m.list_count, p);
    if (!(p & BUTTON_CROSS) || !m.list_count) return;
    if (!s.make(m.list[m.at[0]])) m.refused = REFUSED;
    fill(m, s);
}

void draw_recipes(Pen &p) {
    constexpr int X = LEFT + 10, WIDTH = 262, SIDE = X + WIDTH + 18, END = RIGHT - INSIDE, FIRST = 74;
    const Menus &m = p.m;
    const Form me = player_of(p.s);
    p.page("Crafting", "");
    p.list(X, FIRST, WIDTH, m.list_count, m.at[0], 14, [&](int i, int y, bool here, int width) {
        p.write(X + 14, y, story::text(p.s.file, recipe_of(p.s, m.list[i]).name), width - 22, !m.chosen[i] ? FAINT : here ? CREAM : QUIET);
    });
    if (m.list_count) {
        const story::Recipe &r = recipe_of(p.s, m.list[m.at[0]]);
        const uint16_t *pair = rows_of<uint16_t>(p.s, story::LINKS) + r.first;
        // The picture of what comes out, where the list of what goes in leaves it room.
        const auto shown = [](int n) { return n < 7 ? n : 7; };
        const int rows = 2 + shown(r.takes) + shown(r.gives) + (r.skill ? 1 : 0), left = BOTTOM - 66 - FIRST - 32 - rows * ROW;
        p.tallest = left < p.tallest ? left : p.tallest;
        if (p.tallest >= 40 && r.gives) p.about_form(pair[2 * r.takes]);
        p.heading(SIDE, FIRST + 2, story::text(p.s.file, r.name), END - SIDE);
        int y = FIRST + p.lower + 32;
        const auto line = [&](const char *name, float has, float asked, bool both) {
            char t[32];
            Words w(t, sizeof t);
            if (both) w.number(has), w.add(" of ");
            w.number(asked);
            p.write(SIDE + 10, y, name, END - SIDE - 100, QUIET);
            p.right(END, y, t, 86, both && has < asked ? HURT : CREAM);
            y += ROW;
        };
        const auto things = [&](const char *head, int from, int n, bool takes) {
            constexpr int MOST = 6;
            p.write(SIDE, y, head, END - SIDE, TEAL);
            y += ROW;
            for (int k = from; k < from + n && k < from + MOST; ++k) line(p.s.name_of(pair[2 * k]), float(p.s.count_of(me, pair[2 * k])), pair[2 * k + 1], takes);
            if (n > MOST) p.write(SIDE + 10, y, "and more", END - SIDE, FAINT), y += ROW;
        };
        things("Needs", 0, r.takes, true);
        if (r.skill) line(value_name(p.s, r.skill), p.s.value(me, r.skill), r.level, true);
        things("Makes", r.takes, r.gives, false);
        if (m.refused > 0) p.write(SIDE, BOTTOM - 58, "You need more for that.", END - SIDE, HURT);
    } else {
        p.write(LEFT + INSIDE, FIRST, "You don't know how to make anything here yet.", 500, QUIET);
    }
    const Pen::Hint h[] = {{BUTTON_CROSS, "make one", !m.list_count || !m.chosen[m.at[0]]}, {BUTTON_CIRCLE, "close", false}};
    p.hints(LEFT + INSIDE, BOTTOM - 27, h, 2);
}

} // namespace menu
