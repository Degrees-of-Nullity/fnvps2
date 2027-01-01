// The book that the player carries, containers, and spending the points of a new level.
#include "menu_inner.h"

#include <math.h>
#include <string.h>

namespace menu {

bool has_map(const Story &s) {
    const auto *places = rows_of<story::Place>(s, story::PLACES);
    for (uint32_t i = 0; i < count_of(s, story::PLACES); ++i)
        if (places[i].world && places[i].room != story::NO_ROOM) return true;
    return false;
}

static const story::Item &item_of(const Story &s, Form f) { return rows_of<story::Item>(s, story::ITEMS)[s.index(f)]; }

// Calls `take(form, count, worn)` for all that somebody has, also if nothing of it changed yet.
template <class Take> static void belongings(const Story &s, Form who, Take take) {
    if (!s.is(who, Kind::PLACED)) return;
    if (s.placed_now(who).flags & story::HAS_OWN) {
        for (int i = 0; i < s.state->held; ++i) {
            const story::Held &h = s.state->item[i];
            if (h.who == who && s.is(h.item, Kind::ITEM)) take(h.item, h.count, h.worn != 0);
        }
        return;
    }
    s.each_had(who, [&](Form item, int n) {
        if (s.is(item, Kind::ITEM) && n) take(item, n, false);
    });
}

bool is_worn(const Story &s, Form item) {
    bool on = false;
    belongings(s, player_of(s), [&](Form f, int, bool w) { on |= w && f == item; });
    return on;
}

void list_items(Menus &m, const Story &s, Form who, Form seller) {
    const int first = m.list_count;
    static const uint8_t place[] = {5, 0, 1, 2, 3, 4, 6}; // by ItemType: weapons, clothes, what helps, ammunition, keys, the rest, books
    const auto before = [&](Form a, Form b) {
        const story::Item &x = item_of(s, a), &y = item_of(s, b);
        const int p = x.type < sizeof place ? place[x.type] : 7, q = y.type < sizeof place ? place[y.type] : 7;
        if (p != q) return p < q;
        const int names = strcmp(story::text(s.file, x.name), story::text(s.file, y.name));
        return names ? names < 0 : a < b;
    };
    belongings(s, who, [&](Form f, int, bool) {
        if (seller && !s.for_sale(seller, f)) return;
        int low = first, high = m.list_count;
        while (low < high) {
            const int half = (low + high) / 2;
            if (before(m.list[half], f)) low = half + 1;
            else high = half;
        }
        if (low < m.list_count && m.list[low] == f) return; // twice in the list of the file
        if (m.list_count == MENU_LIST) {
            m.list_cut = true;
            return;
        }
        memmove(m.list + low + 1, m.list + low, sizeof m.list[0] * size_t(m.list_count - low));
        m.list[low] = f;
        ++m.list_count;
    });
}

static int goals_seen(const Story &s, const story::Quest &q) {
    int n = 0;
    for (int i = 0; i < q.goals; ++i) n += s.goals[q.first_goal + i] & story::GOAL_SHOWN;
    return n;
}

// Tasks: those to be done first, then those that are over.
static void list_tasks(Menus &m, const Story &s) {
    const auto *q = rows_of<story::Quest>(s, story::QUESTS);
    for (int over = 0; over < 2; ++over)
        for (uint32_t i = 0; i < count_of(s, story::QUESTS); ++i)
            if (((s.quests[i].flags & story::COMPLETED) != 0) == (over != 0) && goals_seen(s, q[i])) put(m, q[i].form, over);
}

static void fill(Menus &m, const Story &s) {
    m.list_count = m.list_mine = 0;
    m.list_cut = false;
    const Form me = player_of(s);
    m.weight = s.carried(me);
    if (m.page == Page::CONTAINER) {
        list_items(m, s, m.of);
        // Half of the room at most, so that what the player has can always be seen.
        if (m.list_count > MENU_LIST / 2) m.list_count = MENU_LIST / 2, m.list_cut = true;
        m.list_mine = m.list_count;
        list_items(m, s, me);
    } else if (m.page == Page::LEARN) {
        for (int i = story::BARTER; i <= story::SKILL_LAST; ++i)
            if (i != story::NOBODYS && *value_name(s, i) && *value_name(s, i) != '(') put(m, uint16_t(i));
        if (!m.list_count)
            for (int i = story::BARTER; i <= story::SKILL_LAST; ++i)
                if (i != story::NOBODYS) put(m, uint16_t(i));
    } else if (m.tab == TAB_BAG) {
        list_items(m, s, me);
    } else if (m.tab == TAB_TASKS) {
        list_tasks(m, s);
    } else if (tab_kind(s, m.tab) == TAB_LIMBS) {
        for (int v = story::LIMB_FIRST; v < story::LIMB_LAST; ++v) put(m, uint16_t(v)); // the last one is no person's
    } else if (m.tab == TAB_NOTES) {
        for (uint32_t i = 1; i < count_of(s, story::FORMS); ++i)
            if (s.notes[i] && s.is(Form(i), Kind::NOTE)) put(m, uint16_t(i));
    }
}
static int side_first(const Menus &m, int side) { return side ? m.list_mine : 0; }
static int side_count(const Menus &m, int side) { return m.page != Page::CONTAINER ? m.list_count : side ? m.list_count - m.list_mine : m.list_mine; }
static Form selected(const Menus &m) {
    const int side = m.page == Page::CONTAINER && m.side;
    return m.at[side] < side_count(m, side) ? m.list[side_first(m, side) + m.at[side]] : Form(0);
}

void book_changed(Menus &m, const Story &s) {
    fill(m, s);
    for (int side = 0; side < 2; ++side) {
        const int n = side_count(m, side);
        if (m.at[side] >= n) m.at[side] = uint16_t(n ? n - 1 : 0);
    }
    ++m.revision;
}

// What is to be said of the key for this thing: until something of its kind is chosen, or the bag was open and it was seen.
static uint8_t quick_why(const Menus &m, const Story &s, Form f) {
    const uint8_t type = item_of(s, f).type;
    bool any = type == story::ITEM_AID && m.quick.aid;
    for (const Form w : m.quick.weapon) any |= type == story::ITEM_WEAPON && w;
    const uint8_t what = any ? 0 : type == story::ITEM_WEAPON ? play::QUICK_TOLD_WEAPON : type == story::ITEM_AID ? play::QUICK_TOLD_AID : 0;
    return m.quick.told & what ? 0 : what;
}

void book_begin(Menus &m, const Story &s) {
    m.quick.told |= m.quick.told / play::QUICK_SEES & (play::QUICK_TOLD_WEAPON | play::QUICK_TOLD_AID);
    memset(m.draft, 0, sizeof m.draft);
    m.total = m.page == Page::LEARN ? s.state->player.points : 0;
    if (m.tab >= tabs(s)) m.tab = 0;
    fill(m, s);
    if (m.page == Page::CONTAINER && !m.list_mine) m.side = 1;
}

// Whether there is a perk to choose, and one that can be.
static bool may_choose(const Story &s) {
    for (uint32_t i = 0; s.state->player.choices && i < count_of(s, story::PERKS); ++i)
        if (s.offers(int(i))) return true;
    return false;
}

static void learn_step(Menus &m, Story &s, uint32_t p) {
    if (p & (BUTTON_CIRCLE | BUTTON_START)) { // START keeps what was given, CIRCLE does not
        if (p & BUTTON_START) {
            story::Player &me = s.state->player;
            for (int i = 0; i < m.list_count; ++i) me.base[m.list[i]] += m.draft[m.list[i] - story::BARTER];
            me.points = uint8_t(points_left(m));
        }
        m.own = p & BUTTON_START && may_choose(s) ? Page::PERKS : Page::BOOK;
        return;
    }
    move(m.at[0], m.list_count, p);
    const int skill = m.list[m.at[0]];
    uint8_t &d = m.draft[skill - story::BARTER];
    if (p & BUTTON_LEFT && d) --d;
    if (!(p & BUTTON_RIGHT)) return;
    if (points_left(m) > 0 && s.value(player_of(s), skill) + d < 100) ++d;
    else m.refused = REFUSED;
}

// What the other side has no place for comes back.
static void pass(Story &s, Form from, Form to, Form item, int n) {
    const float left = s.condition(from, item);
    const int taken = -s.give(from, item, -n), given = taken > 0 ? s.give(to, item, taken) : 0;
    if (given < taken) s.give(from, item, taken - given), s.worn_goes(from, item, left);
    if (!s.count_of(from, item)) s.worn_goes(to, item, left); // the used one goes last
    if (given > 0 && to == player_of(s)) s.came(to, item); // a chest's own things hear nothing, as in the reference engine
}

static void container_step(Menus &m, Story &s, uint32_t p) {
    const Form me = player_of(s);
    if (p & (BUTTON_CIRCLE | BUTTON_SELECT)) {
        m.own = Page::NONE;
        return;
    }
    if (p & BUTTON_LEFT) m.side = 0;
    else if (p & BUTTON_RIGHT) m.side = 1;
    move(m.at[m.side], side_count(m, m.side), p);
    if (p & BUTTON_TRIANGLE) { // everything
        const int n = m.list_mine;
        for (int i = 0; i < n; ++i) pass(s, m.of, me, m.list[i], s.count_of(m.of, m.list[i]));
        s.hear();
        book_changed(m, s);
        return;
    }
    const Form item = selected(m);
    if (!item || !(p & (BUTTON_CROSS | BUTTON_SQUARE))) return;
    if (m.side && s.needed(item)) {
        m.refused = REFUSED;
        return;
    }
    const Form from = m.side ? me : m.of, to = m.side ? m.of : me;
    if (m.side && is_worn(s, item)) s.use(item); // taken off first
    const int has = s.count_of(from, item), n = p & BUTTON_CROSS ? 1 : has;
    if (has > 0) pass(s, from, to, item, n);
    s.hear();
    book_changed(m, s);
}

void book_step(Menus &m, Story &s, uint32_t p) {
    if (m.page == Page::LEARN) return learn_step(m, s, p);
    if (m.page == Page::CONTAINER) return container_step(m, s, p);
    const Form me = player_of(s);
    if (m.ask) { // one or all of them is put down
        const Form item = selected(m);
        if (item && p & (BUTTON_SQUARE | BUTTON_TRIANGLE)) {
            const int has = s.count_of(me, item);
            if (is_worn(s, item) && (has == 1 || p & BUTTON_TRIANGLE)) s.use(item);
            if (s.lay(item, p & BUTTON_SQUARE ? 1 : has)) s.events(item_of(s, item).instance, story::ON_DROP, me, me);
            m.ask = 0;
            book_changed(m, s);
        } else if (p) {
            m.ask = 0;
        }
        return;
    }
    if (p & (BUTTON_CIRCLE | BUTTON_SELECT | BUTTON_START)) {
        m.own = Page::NONE;
        return;
    }
    if (p & ~BUTTON_TRIANGLE) m.refused = 0; // law 24.19. TRIANGLE after a refused SQUARE means "all of them", and the answer stays the same
    const int by = p & (BUTTON_R1 | BUTTON_RIGHT) ? 1 : p & (BUTTON_L1 | BUTTON_LEFT) ? tabs(s) - 1 : 0;
    if (by) {
        m.tab = uint8_t((m.tab + by) % tabs(s));
        m.at[0] = 0;
        m.side = 0;
        fill(m, s);
        return;
    }
    const int kind = tab_kind(s, m.tab);
    if (kind == TAB_MAP) {
        if (p & BUTTON_SQUARE) m.side ^= 1;
        return;
    }
    move(m.at[0], m.list_count, p);
    const Form f = selected(m);
    if (kind == TAB_ME && p & BUTTON_TRIANGLE && (s.state->player.points || may_choose(s))) m.own = s.state->player.points ? Page::LEARN : Page::PERKS;
    if (!f) return;
    if (kind == TAB_LIMBS && p & (BUTTON_CROSS | BUTTON_SQUARE)) {
        const int limb = p & BUTTON_CROSS ? f : 0;
        if (const Form cure = !limb || s.value(me, limb) < 100 ? menus_splint(s, limb) : Form(0)) s.use(cure, limb);
        else m.refused = REFUSED, m.why = STAYS;
        return;
    }
    if (m.tab == TAB_BAG && p & BUTTON_TRIANGLE && s.mend(f)) book_changed(m, s);
    if (m.tab == TAB_BAG && p & BUTTON_SQUARE) s.needed(f) || !s.stands ? void((m.refused = REFUSED, m.why = STAYS)) : void(m.ask = 1);
    if (m.tab == TAB_BAG) m.quick.told |= uint8_t(quick_why(m, s, f) * play::QUICK_SEES);
    if (m.tab == TAB_BAG && p & BUTTON_R2 && !play::quick_choose(m.quick, s, f)) m.refused = REFUSED, m.why = PLACES_TAKEN;
    if (!(p & BUTTON_CROSS)) return;
    if (m.tab == TAB_BAG) {
        s.use(f);
        if (is_worn(s, f)) play::quick_book(m.quick, f);
        book_changed(m, s);
    } else if (m.tab == TAB_TASKS && !m.chosen[m.at[0]]) {
        s.state->active_quest = f;
    }
}

// --- drawing ---

static const char KEPT[] = "It stays with you.";

static constexpr int X = LEFT + INSIDE, LIST_X = LEFT + 10, LIST_WIDTH = 262, SIDE_X = LIST_X + LIST_WIDTH + 18, SIDE_WIDTH = RIGHT - INSIDE - SIDE_X, FIRST = 74, UNDER = FIRST + 13 * ROW + 2;

static const char *thing_name(const Story &s, Form f) {
    const char *name = s.name_of(f);
    return *name ? name : "(no name)";
}

static void item_row(Pen &p, Form f, int count, bool on, int x, int y, int width, bool here, const char *key = "") {
    if (on) p.plain(x + 8, y + 8, 7, 7, TEAL);
    int room = width - 28;
    if (count > 1) p.number(x + width - 8, y, float(count), QUIET);
    if (count > 1 || *key) room -= 44; // a place never stands where the counts do
    if (*key) p.right(x + 20 + room, y, key, 26, TEAL), room -= 30; // what brings it while one plays
    p.write(x + 20, y, thing_name(p.s, f), room, here ? CREAM : QUIET);
}

// The button that brings a thing while one plays (24.16, 24.17): the number of a weapon's place, or up.
static const char *quick_word(const Menus &m, Form f) {
    static const char *const places[] = {"", "1", "2", "3", "4", "5"};
    static_assert(play::QUICK == 5);
    return f && m.quick.aid == f ? "Up" : places[play::quick_at(m.quick, f) + 1];
}

// What all of it weighs. True: too much to run.
static bool carry_text(Words &w, const Pen &p) {
    const Form me = player_of(p.s);
    const bool heavy = p.s.burdened(me);
    w.add(p.m.list_cut ? "The list is cut short.  " : ""), w.add("You carry "), w.number(p.m.weight);
    if (heavy) w.add(" of "), w.number(p.s.value(me, story::CARRY_WEIGHT)), w.add(", too much");
    else w.add(" in all");
    return heavy;
}

struct Facts { // names and values below each other
    Pen &p;
    int x, y, right;
    void add(const char *name, const char *value, uint32_t color = CREAM) {
        p.write(x, y, name, (right - x) / 2 + 20, QUIET);
        p.right(right, y, value, (right - x) / 2 + 20, color);
        y += ROW;
    }
    void add(const char *name, float value, int decimals = 0, const char *behind = "", float most = -1) {
        char t[48];
        Words w(t, sizeof t);
        w.number(value, decimals);
        if (most >= 0) w.add(" of "), w.number(most);
        w.add(behind);
        add(name, t);
    }
};

// "4 min" or "45 s": minutes where it comes out even.
static void add_time(Words &w, uint32_t seconds) {
    const bool minutes = seconds && seconds % 60 == 0;
    w.number(float(minutes ? seconds / 60 : seconds)), w.add(minutes ? " min" : " s");
}

// What taking an aid now would do to each value that has a name, and for how long.
template <class Each> static void for_given(const Story &s, Form f, bool brief, Each each) {
    Story::Gives all[Story::GIVES_MOST];
    for (int i = 0, n = s.gives(f, all, Story::GIVES_MOST); i < n; ++i) {
        const Story::Gives &g = all[i];
        const bool heals = g.value == story::HEALTH && !(g.how & story::DOSE_LENT) && g.amount > 0;
        const char *name = g.how & story::DOSE_LIMBS && g.value == story::LIMB_FIRST ? "Limbs" : heals ? "Heals" : g.value == story::HEALTH ? "Health" : value_name(s, g.value, brief);
        if (!*name || *name == '(') continue;
        char t[32];
        Words w(t, sizeof t);
        if (g.amount > 0 && !heals) w.add('+');
        w.number(g.amount);
        if (g.seconds) w.add(", "), add_time(w, g.seconds);
        each(name, t);
    }
}

// 0 only when it is broken, 100 only when it is new.
static float condition_shown(float left) { return left <= 0 ? 0.0f : left >= 1 ? 100.0f : fminf(fmaxf(floorf(left * 100 + 0.5f), 1), 99); }

// With its picture nobody need be told what kind of thing it is.
static void item_facts(Pen &p, Form f, int y) {
    const story::Item &it = item_of(p.s, f);
    static const char *const kinds[] = {"Thing", "Weapon", "Clothing", "Food or medicine", "Ammunition", "Key", "Book"};
    Facts facts{p, SIDE_X, y, SIDE_X + SIDE_WIDTH};
    if (!p.lower) facts.add("Kind", it.type < 7 ? kinds[it.type] : kinds[0]);
    if (it.damage) facts.add("Damage", it.damage);
    if (it.rounds && it.ammo) facts.add("Rounds", it.rounds);
    if (it.ammo) facts.add("Takes", p.s.name_of(ammo_of(p.s, f)));
    if (it.armour) facts.add("Protects", float(it.armour) / 10, 1);
    for_given(p.s, f, false, [&](const char *name, const char *much) { facts.add(name, much); });
    if (const story::Wear *w = p.s.wears(f); w && w->health) facts.add("Condition", condition_shown(p.s.condition(player_of(p.s), f)), 0, " %");
    char t[16];
    Words w(t, sizeof t);
    weight_text(w, p.s.weight_of(f));
    facts.add("Weight", t);
    facts.add("Worth", float(it.value));
}

// What works in the player and for how long still, longest first, once each: as many rows as there are, from the `from`th on.
static void working_rows(Pen &p, int x, int y, int right, int rows, int from) {
    const story::State &now = *p.s.state;
    const auto left = [&](int i) -> uint32_t { // of a thing at its first part, or 0
        uint32_t most = 0;
        const auto counts = [&](int k) { return rows_of<story::Dose>(p.s, story::DOSES)[now.working[k].dose].how & story::DOSE_COUNTS; };
        if (counts(i)) return 0;
        for (int k = 0; k < now.workings; ++k)
            if (now.working[k].item == now.working[i].item && !counts(k)) {
                if (k < i) return 0;
                if (now.working[k].left > most) most = now.working[k].left;
            }
        return most;
    };
    for (int i = 0; i < now.workings; ++i) {
        const uint32_t mine = left(i);
        int before = -from;
        for (int k = 0; k < now.workings; ++k) before += left(k) > mine || (left(k) == mine && k < i);
        if (!mine || before < 0 || before >= rows) continue;
        if (p.s.is(now.working[i].item, Kind::HABIT)) { // what one needs now, or would without what works
            p.write(x, y + before * ROW, p.s.name_of(now.working[i].item), right - x, mine == story::WANTING ? HURT : FAINT);
            continue;
        }
        char t[32];
        Words w(t, sizeof t);
        const uint32_t seconds = (mine - 1) / uint32_t(story::TICKS) + 1;
        add_time(w, seconds > 60 ? (seconds + 59) / 60 * 60 : seconds);
        p.write(x, y + before * ROW, p.s.name_of(now.working[i].item), right - x - 54, QUIET);
        p.right(right, y + before * ROW, t, 60, TEAL);
    }
}

static void draw_me(Pen &p) {
    const Story &s = p.s;
    const Form me = player_of(s);
    const story::Player &now = s.state->player;
    const float *set = rows_of<float>(s, story::SETTINGS);
    constexpr int WIDE = 184, SECOND = X + WIDE + 20, ENDS = SECOND + 128, THIRD = SECOND + 140; // ENDS: of the numbers in the second column
    p.heading(X, FIRST + 2, now.name[0] ? now.name : "No name yet", WIDE);
    p.write(X, FIRST + 28, s.name_of(now.race), WIDE, QUIET);
    Facts facts{p, X, FIRST + 60, X + WIDE};
    const float health = s.value(me, story::HEALTH), most = s.health_most(me);
    facts.add("Health", health > 0 ? health : 0, 0, "", most);
    p.bar(X, facts.y + 2, WIDE, 6, most > 0 ? health / most : 0, CLAY);
    facts.y += 16;
    facts.add("Level", now.level);
    float from = 0, to = 0;
    for (int i = 0; i < now.level; ++i) from = to, to += set[story::LEVEL_FIRST] + float(i) * set[story::LEVEL_STEP];
    facts.add("Experience", now.experience, 0, "", to > from ? to : -1);
    p.bar(X, facts.y + 2, WIDE, 6, to > from ? (now.experience - from) / (to - from) : 0, TEAL);
    facts.y += 16;
    facts.add("Carrying", p.m.weight, 0, "", s.value(me, story::CARRY_WEIGHT));
    if (now.points) facts.add("New points", float(now.points));
    const auto lent = [&](int x, int y, int value) { // up or down for a while
        const float by = s.lent(value);
        if (by != 0) p.arrow(x, y + 8, by < 0, by < 0 ? HURT : TEAL);
    };
    for (int i = 0; i < story::SPECIALS; ++i) {
        p.write(SECOND, FIRST + i * ROW, value_name(s, story::STRENGTH + i), 96, QUIET);
        p.number(ENDS, FIRST + i * ROW, s.value(me, story::STRENGTH + i), CREAM);
        lent(ENDS - 24, FIRST + i * ROW, story::STRENGTH + i);
    }
    int y = FIRST;
    for (int i = story::BARTER; i <= story::SKILL_LAST; ++i) {
        if (i == story::NOBODYS) continue;
        bool best = false;
        for (uint8_t t : now.tags) best |= t == i;
        p.write(THIRD, y, value_name(s, i), RIGHT - INSIDE - THIRD - 32, best ? CREAM : QUIET);
        p.number(RIGHT - INSIDE, y, s.value(me, i), best ? TEAL : CREAM);
        lent(RIGHT - INSIDE - 32, y, i);
        y += ROW;
    }
    const int rows = (UNDER - facts.y) / ROW;
    working_rows(p, X, facts.y + ROW / 2, X + WIDE, rows, 0);
    working_rows(p, SECOND, FIRST + 8 * ROW, ENDS, 5, rows);
    const auto *pk = rows_of<story::Perk>(s, story::PERKS);
    int tx = X;
    bool headed = false;
    for (uint32_t i = 0; i < count_of(s, story::PERKS); ++i) {
        if (!(pk[i].flags & story::PERK_TRAIT) || !s.perks[i]) continue;
        if (!headed) {
            p.write(tx, UNDER, "Traits", 60, QUIET);
            tx += text_width(p.small, "Traits") + 10;
            headed = true;
        } else {
            tx = p.write(tx, UNDER, ", ", RIGHT - INSIDE - tx, QUIET);
        }
        const char *name = story::text(s.file, pk[i].name);
        if (tx >= RIGHT - INSIDE - 16) break;
        tx = p.write(tx, UNDER, name, RIGHT - INSIDE - tx, CREAM);
    }
}

static void draw_bag(Pen &p) {
    const Menus &m = p.m;
    const Form me = player_of(p.s);
    p.list(LIST_X, FIRST, LIST_WIDTH, m.list_count, m.at[0], 13, [&](int i, int y, bool here, int width) {
        item_row(p, m.list[i], p.s.count_of(me, m.list[i]), is_worn(p.s, m.list[i]), LIST_X, y, width, here, quick_word(m, m.list[i]));
    });
    const Form f = selected(m);
    if (!f) return void(p.write(X, FIRST, "You carry nothing.", 240, QUIET));
    p.about_form(f);
    p.heading(SIDE_X, FIRST + 2, thing_name(p.s, f), SIDE_WIDTH);
    const int y = FIRST + p.lower + 34;
    if (m.ask) {
        p.plain(SIDE_X - 6, y - 4, SIDE_WIDTH + 12, 4 * ROW + 8, WARM);
        p.write(SIDE_X, y, "Put it down here?", SIDE_WIDTH, CREAM);
        p.write(SIDE_X, y + 2 * ROW, "Ten minutes after you leave,", SIDE_WIDTH, QUIET), p.write(SIDE_X, y + 3 * ROW, "it is gone. A chest keeps it.", SIDE_WIDTH, QUIET);
        const Pen::Hint h[] = {{BUTTON_SQUARE, "one", false}, {BUTTON_TRIANGLE, "all", false}, {BUTTON_CIRCLE, "keep it", false}};
        p.hints(SIDE_X, y + ROW, h, 3);
    } else if (m.refused > 0 && m.why == PLACES_TAKEN) p.write(SIDE_X, y, "All five places are taken.", SIDE_WIDTH, HURT), p.write(SIDE_X, y + ROW, "R2 on 1 to 5 frees one.", SIDE_WIDTH, HURT);
    else if (m.refused > 0 && !p.s.needed(f) && !p.s.stands) p.write(SIDE_X, y, "Not in the air.", SIDE_WIDTH, HURT);
    else if (m.refused > 0 && p.s.needed(f)) p.write(SIDE_X, y, "You may still need this.", SIDE_WIDTH, HURT), p.write(SIDE_X, y + ROW, KEPT, SIDE_WIDTH, HURT);
    else item_facts(p, f, y);
    // Below both columns: what all of it weighs, and the money.
    char t[96];
    Words w(t, sizeof t);
    const bool heavy = carry_text(w, p);
    // The first time that the bag is open, what R2 is for stands there instead.
    const uint8_t why = quick_why(m, p.s, f);
    p.write(X, UNDER, why == play::QUICK_TOLD_WEAPON ? "R2: left and right bring this weapon" : why ? "R2: up on the d-pad takes this" : t, 330, why ? TEAL : heavy ? HURT : QUIET);
    const Form money = rows_of<Form>(p.s, story::KNOWN)[story::MONEY];
    Words v(t, sizeof t);
    if (money) money_text(v, p.s, p.s.count_of(me, money));
    p.right(RIGHT - INSIDE, UNDER, t, 200, QUIET);
}

static void draw_tasks(Pen &p) {
    const Menus &m = p.m;
    p.list(LIST_X, FIRST, LIST_WIDTH, m.list_count, m.at[0], 14, [&](int i, int y, bool here, int width) {
        if (m.list[i] == p.s.state->active_quest) p.plain(LIST_X + 8, y + 8, 7, 7, CLAY);
        p.write(LIST_X + 20, y, p.s.name_of(m.list[i]), width - 28, m.chosen[i] ? FAINT : here ? CREAM : QUIET);
    });
    const Form f = selected(m);
    if (!f) return void(p.write(X, FIRST, "No tasks yet.", 240, QUIET));
    const story::Quest &q = rows_of<story::Quest>(p.s, story::QUESTS)[p.s.index(f)];
    p.heading(SIDE_X, FIRST, p.s.name_of(f), SIDE_WIDTH);
    const uint8_t state = p.s.quests[p.s.index(f)].flags;
    p.write(SIDE_X, FIRST + 26, state & story::FAILED ? "Failed" : state & story::COMPLETED ? "Done" : "To do", SIDE_WIDTH, state & story::FAILED ? HURT : TEAL);
    // Each goal begins with a sign that is no letter: 1 open, 2 done. The newest first.
    const auto &t = p.text(1, f | uint32_t(m.revision) << 16, SIDE_WIDTH - 10, [&](Words &w) {
        const auto *g = rows_of<story::Goal>(p.s, story::GOALS) + q.first_goal;
        for (int done = 0; done < 2; ++done)
            for (int i = q.goals - 1; i >= 0; --i) {
                const uint8_t now = p.s.goals[q.first_goal + i];
                if (!(now & story::GOAL_SHOWN) || ((now & story::GOAL_DONE) != 0) != (done != 0)) continue;
                if (w.n) w.add('\n');
                w.add(done ? '\2' : '\1'), w.add(' ');
                expand(w, story::text(p.s.file, g[i].text));
            }
    });
    p.long_text(t, SIDE_X, FIRST + 54, SIDE_WIDTH, 11, CREAM);
}

static void draw_notes(Pen &p) {
    const Menus &m = p.m;
    const auto first_line = [&](Form f) {
        const char *t = p.s.name_of(f);
        uint32_t n = 0;
        while (t[n] && t[n] != '\n' && t[n] != '\r') ++n;
        return n;
    };
    p.list(LIST_X, FIRST, LIST_WIDTH, m.list_count, m.at[0], 14, [&](int i, int y, bool here, int width) {
        const uint32_t n = first_line(m.list[i]);
        if (n) p.write(p.small, LIST_X + 12, y, p.s.name_of(m.list[i]), width - 20, here ? CREAM : QUIET, n);
        else p.write(LIST_X + 12, y, "Untitled note", width - 20, here ? CREAM : QUIET);
    });
    const Form f = selected(m);
    if (!f) return void(p.write(X, FIRST, "No notes yet.", 240, QUIET));
    const uint32_t n = first_line(f);
    p.heading(SIDE_X, FIRST, n ? p.s.name_of(f) : "A note", SIDE_WIDTH, n ? n : WHOLE_TEXT);
    const auto &t = p.text(2, f, SIDE_WIDTH - 10, [&](Words &w) {
        const char *text = p.s.name_of(f) + n;
        while (*text == '\n' || *text == '\r') ++text;
        expand(w, text);
    });
    p.long_text(t, SIDE_X, FIRST + 34, SIDE_WIDTH, 11, CREAM);
}

static void draw_limbs(Pen &p) {
    const Menus &m = p.m;
    const Story &s = p.s;
    const Form me = player_of(s);
    p.list(LIST_X, FIRST, LIST_WIDTH, m.list_count, m.at[0], 14, [&](int i, int y, bool here, int width) {
        const float has = s.value(me, m.list[i]);
        p.write(LIST_X + 12, y, limb_name(m.list[i]), 90, has <= 0 ? HURT : here ? CREAM : QUIET);
        p.bar(LIST_X + 104, y + 8, 84, 6, has / 100, has <= 0 ? HURT : CLAY);
        if (has <= 0) p.right(LIST_X + width - 8, y, "broken", 60, HURT);
        else p.number(LIST_X + width - 8, y, has < 1 ? 1 : has, here ? CREAM : QUIET);
    });
    const int limb = selected(m);
    if (!limb) return;
    static const char *const does[] = {"You notice less and aim worse.", "Every hit throws you off.", "You aim worse.", "You aim worse, and your blows are weaker.", "You are slower.", "You are slower."};
    p.heading(SIDE_X, FIRST, limb_name(limb), SIDE_WIDTH);
    int y = FIRST + 34;
    const bool broken = s.value(me, limb) <= 0;
    p.write(SIDE_X, y, broken ? "Broken now:" : "When it is broken:", SIDE_WIDTH, broken ? HURT : QUIET);
    const Menus::Long &text = p.text(30, uint32_t(limb), SIDE_WIDTH - 10, [&](Words &w) { w.add(does[limb - story::LIMB_FIRST]); });
    p.lines(text, SIDE_X, y += TEXT_ROW, SIDE_WIDTH, 0, 2, CREAM);
    y += 3 * TEXT_ROW;
    const auto row = [&](const char *what, Form cure) {
        p.write(SIDE_X, y, what, SIDE_WIDTH, QUIET);
        y += ROW;
        if (!cure) return void((p.write(SIDE_X + 12, y, "nothing", SIDE_WIDTH - 12, FAINT), y += ROW + 6));
        p.number(SIDE_X + SIDE_WIDTH, y, float(s.count_of(me, cure)), QUIET);
        p.write(SIDE_X + 12, y, thing_name(s, cure), SIDE_WIDTH - 60, CREAM);
        y += ROW + 6;
    };
    row("For this one you have:", s.value(me, limb) < 100 ? menus_splint(s, limb) : Form(0));
    row("For all of them:", menus_splint(s, 0));
    p.write(X, UNDER, m.refused > 0 ? "You have nothing that would help." : "A doctor heals all of them.", 400, m.refused > 0 ? HURT : QUIET);
}

void draw_book(Pen &p, const Hud &hud) {
    const Menus &m = p.m;
    p.page("Journal", "");
    static const char *const names[] = {"You", "Bag", "Tasks", "Notes", "Limbs", "Map"};
    const int ntabs = tabs(p.s), tw = ntabs > 5 ? 64 : 74, bar = ntabs > 5 ? 60 : 70;
    int x = RIGHT - INSIDE - ntabs * tw;
    for (int i = 0; i < ntabs; ++i, x += tw) {
        const int tk = tab_kind(p.s, i);
        if (i == m.tab) p.plain(x, TOP + 34, bar, 3, CLAY);
        p.middle(p.small, x + bar / 2, TOP + 10, names[tk], bar, i == m.tab ? CREAM : FAINT);
    }
    const int tk = tab_kind(p.s, m.tab);
    switch (tk) {
    case TAB_ME: draw_me(p); break;
    case TAB_BAG: draw_bag(p); break;
    case TAB_TASKS: draw_tasks(p); break;
    case TAB_LIMBS: draw_limbs(p); break;
    case TAB_MAP: draw_map(p, hud); break;
    default: draw_notes(p); break;
    }
    Pen::Hint h[6];
    int n = 0;
    const Form f = selected(m);
    if (tk == TAB_ME && (p.s.state->player.points || may_choose(p.s))) h[n++] = {BUTTON_TRIANGLE, "level up", false};
    if (tk == TAB_BAG && f && !m.ask) {
        const uint8_t type = item_of(p.s, f).type;
        if (type == story::ITEM_AID) h[n++] = {BUTTON_CROSS, "use", !p.s.has_room(f)};
        if (type == story::ITEM_WEAPON) h[n++] = {BUTTON_CROSS, is_worn(p.s, f) ? "put away" : "equip", false};
        if (type == story::ITEM_WORN) h[n++] = {BUTTON_CROSS, is_worn(p.s, f) ? "take off" : "put on", false};
        h[n++] = {BUTTON_SQUARE, "put down", p.s.needed(f)};
        if (p.s.mendable(f)) h[n++] = {BUTTON_TRIANGLE, "mend", false}; // with another one of its kind: then it is as new
        if (type == story::ITEM_AID || type == story::ITEM_WEAPON) h[n++] = {ONLY_R2, *quick_word(m, f) ? "clear key" : "quick key", false};
    }
    if (tk == TAB_TASKS && f && !m.chosen[m.at[0]]) h[n++] = {BUTTON_CROSS, "follow", f == p.s.state->active_quest};
    if (tk == TAB_LIMBS && f) {
        const Form me = player_of(p.s);
        h[n++] = {BUTTON_CROSS, "heal it", p.s.value(me, f) >= 100 || !menus_splint(p.s, f)};
        h[n++] = {BUTTON_SQUARE, "heal all", !menus_splint(p.s, 0)};
    } else if (tk == TAB_MAP) {
        h[n++] = {BUTTON_SQUARE, m.side & 1 ? "area" : "region", false};
    } else if ((tk == TAB_TASKS || tk == TAB_NOTES) && f && m.text.lines > m.text.shown) h[n++] = {BUTTON_R2, "more", false};
    if (n <= 2) h[n] = {BUTTON_R1, "other pages", false}, ++n; // with three there is no room, and the names of the pages stand above
    h[n++] = {BUTTON_CIRCLE, "close", false};
    p.hints(X, BOTTOM - 27, h, n);
}

// Below the two lists of a chest and of a trade: the picture of the thing and what it is.
void draw_thing(Pen &p, Form f, bool trading, bool mine) {
    constexpr int WIDE = 104, HIGH = 76;
    const int x = p.picture(Pen::number_of(p.s, f), X, THING_TOP, WIDE, HIGH) ? X + WIDE + 12 : X;
    const story::Item &it = item_of(p.s, f);
    p.write(x, THING_TOP, thing_name(p.s, f), RIGHT - INSIDE - x, CREAM);
    char t[96];
    Words w(t, sizeof t);
    if (mine && is_worn(p.s, f)) w.add(it.type == story::ITEM_WEAPON ? "In your hand   " : "You wear this   ");
    w.add("Weight "), weight_text(w, p.s.weight_of(f));
    if (!trading) w.add("   Worth "), w.number(float(it.value));
    if (it.damage) w.add("   Damage "), w.number(it.damage);
    if (it.armour) w.add("   Protects "), w.number(float(it.armour) / 10, 1);
    for_given(p.s, f, true, [&](const char *name, const char *much) { w.add("   "), w.add(name), w.add(' '), w.add(much); });
    p.write(x, THING_TOP + TEXT_ROW, t, RIGHT - INSIDE - x, QUIET);
}

void draw_container(Pen &p) {
    const Menus &m = p.m;
    const Form me = player_of(p.s);
    p.page(*p.s.name_of(m.of) ? p.s.name_of(m.of) : "Container", "");
    constexpr int WIDE = 264;
    for (int side = 0; side < 2; ++side) {
        const int x = side ? RIGHT - 10 - WIDE : LIST_X, count = side_count(m, side), first = side_first(m, side);
        const bool here = m.side == side;
        p.write(x + 8, FIRST - 4, side ? "Yours" : "Inside", WIDE, here ? CREAM : FAINT);
        p.plain(x, FIRST + 20, WIDE, 2, here ? CLAY : LINE);
        if (!count) p.write(x + 8, FIRST + 26, "Nothing", WIDE, FAINT);
        p.list(x, FIRST + 26, WIDE, count, here ? m.at[side] : -1, THINGS_SHOWN, [&](int i, int y, bool at, int width) {
            const Form f = m.list[first + i];
            item_row(p, f, p.s.count_of(side ? me : m.of, f), side && is_worn(p.s, f), x, y, width, at);
        });
    }
    const Form f = selected(m);
    if (f) draw_thing(p, f, false, m.side);
    char t[64];
    Words w(t, sizeof t);
    const bool heavy = carry_text(w, p);
    const bool stays = m.side && f && p.s.needed(f), refused = stays && m.refused > 0;
    p.right(RIGHT - INSIDE, THING_TOP + 2 * TEXT_ROW + 2, refused ? KEPT : t, 300, refused || heavy ? HURT : QUIET);
    const Pen::Hint h[] = {{BUTTON_CROSS, m.side ? "put one" : "take one", !f || stays}, {BUTTON_SQUARE, "all of these", !f || stays}, {BUTTON_TRIANGLE, "take all", !m.list_mine}, {BUTTON_CIRCLE, "close", false}};
    p.hints(X, BOTTOM - 27, h, 4);
}

void draw_learn(Pen &p) {
    const Menus &m = p.m;
    const int left = points_left(m);
    p.page("Spend your points", "");
    char t[48];
    Words w(t, sizeof t);
    if (m.refused > 0 && left) w.add("100 is the maximum"); // the only other reason
    else w.number(float(left)), w.add(left == 1 ? " point left" : " points left");
    p.right(RIGHT - INSIDE, TOP + 14, t, 200, m.refused > 0 ? HURT : left ? CLAY : TEAL);
    p.list(LIST_X, FIRST, LIST_WIDTH, m.list_count, m.at[0], 14, [&](int i, int y, bool here, int width) {
        const int skill = m.list[i], more = m.draft[skill - story::BARTER];
        p.write(LIST_X + 12, y, value_name(p.s, skill), width - 60, here || more ? CREAM : QUIET);
        p.number(LIST_X + width - 8, y, float(whole(p.s.value(player_of(p.s), skill) + float(more), 0, 100)), more ? TEAL : QUIET);
    });
    const int skill = m.list_count ? m.list[m.at[0]] : 0;
    p.about = STYLE_VALUE | uint32_t(skill);
    p.heading(SIDE_X, FIRST, value_name(p.s, skill), SIDE_WIDTH);
    p.long_text(p.text(3, uint32_t(skill), SIDE_WIDTH - 10, [&](Words &t) { t.add(use_here(skill)), t.add("\n\n"), expand(t, value_text(p.s, skill)); }), SIDE_X, FIRST + 34, SIDE_WIDTH, 11, QUIET);
    const Pen::Hint h[] = {{BUTTON_LEFT, "lower, raise", false}, {BUTTON_START, "keep", false}, {BUTTON_CIRCLE, "later", false}, {BUTTON_R2, "more", false}};
    p.hints(X, BOTTOM - 27, h, m.text.lines > m.text.shown ? 4 : 3);
}

} // namespace menu
