// Making a character: name, looks, attributes, skills, traits. The story opens each and waits until it is closed; nothing is
// written into the game before the page is finished, and only what is valid can finish it.
#include "menu_inner.h"

#include <string.h>

namespace menu {

static const char KEYS[KEYS_DOWN][KEYS_ACROSS + 1] = {"ABCDEFGHIJ", "KLMNOPQRST", "UVWXYZ-'.,", "\xc4\xd6\xdc\xc5\xc6\xd8\xc9\xc8\xc7\xd1", "0123456789"};
char key_letter(const Menus &m, int across, int down) {
    const unsigned char c = static_cast<unsigned char>(KEYS[down][across]);
    // In Windows-1252 the small letters stand 32 behind the capitals, those with accents too.
    return char(m.small_letters && ((c >= 'A' && c <= 'Z') || c >= 0xc0) ? c + 32 : c);
}
int name_length(const Menus &m) {
    int n = 0;
    while (n < int(sizeof m.name) - 1 && m.name[n]) ++n;
    return n;
}
bool name_good(const Menus &m) {
    for (int i = 0; i < name_length(m); ++i)
        if (static_cast<unsigned char>(m.name[i]) > ' ') return true;
    return false;
}
int points_left(const Menus &m) {
    int left = m.total;
    for (uint8_t d : m.draft) left -= d;
    return left;
}
int chosen_count(const Menus &m) {
    int n = 0;
    for (int i = 0; i < m.list_count; ++i) n += m.chosen[i];
    return n;
}

static void list_skills(Menus &m, const Story &s) {
    const auto *v = rows_of<story::ValueEntry>(s, story::VALUES);
    for (uint32_t i = 0; i < count_of(s, story::VALUES); ++i) {
        if (v[i].value < story::BARTER || v[i].value > story::SKILL_LAST || v[i].value == story::NOBODYS) continue;
        bool twice = false;
        for (int k = 0; k < m.list_count; ++k) twice |= m.list[k] == v[i].value;
        if (!twice) put(m, v[i].value);
    }
    if (!m.list_count) // a story without names for them must not get stuck here
        for (int i = story::BARTER; i <= story::SKILL_LAST; ++i)
            if (i != story::NOBODYS) put(m, uint16_t(i));
}

void make_begin(Menus &m, Story &s) {
    const story::Player &me = s.state->player;
    const float *set = rows_of<float>(s, story::SETTINGS);
    memset(m.draft, 0, sizeof m.draft);
    m.total = 0;
    switch (m.page) {
    case Page::NAME:
        memcpy(m.name, me.name, sizeof m.name);
        m.name[sizeof m.name - 1] = 0;
        if ((m.offered = !m.name[0])) { // the one that the file has for the player
            const Form base = s.base_of(player_of(s));
            const char *usual = s.is(base, Kind::PERSON) ? story::text(s.file, rows_of<story::Person>(s, story::PERSONS)[s.index(base)].name) : "";
            for (int i = 0; i < NAME_LETTERS && usual[i]; ++i) m.name[i] = usual[i], m.name[i + 1] = 0;
        }
        m.small_letters = m.name[0] && !m.offered;
        break;
    case Page::LOOKS:
        m.female = me.female != 0;
        for (uint32_t i = 1; i < count_of(s, story::FORMS); ++i)
            if (s.is(Form(i), Kind::RACE) && s.forms[i].flags & story::RACE_OFFERED) {
                if (i == me.race) m.at[0] = m.list_count;
                put(m, uint16_t(i));
            }
        if (m.at[0] >= m.list_count) m.at[0] = 0;
        break;
    case Page::ATTRIBUTES: {
        const Form base = s.base_of(player_of(s));
        int sum = 0, usual = whole(set[story::SPECIAL_POINTS], -70, 70);
        for (int i = 0; i < story::SPECIALS; ++i) {
            m.draft[i] = uint8_t(whole(me.base[story::STRENGTH + i], 1, 10));
            sum += m.draft[i];
            if (s.is(base, Kind::PERSON)) usual += rows_of<story::Person>(s, story::PERSONS)[s.index(base)].special[i];
        }
        // The script says how many there are in all; if it does not, those everybody has and what the setting adds.
        const int asked = s.state->attribute_points;
        m.total = uint16_t(whole(float(asked >= 7 && asked <= 70 ? asked : usual), 7, 70));
        for (; sum > m.total; --sum) {
            int highest = 0;
            for (int i = 1; i < story::SPECIALS; ++i)
                if (m.draft[i] > m.draft[highest]) highest = i;
            --m.draft[highest];
        }
        break;
    }
    case Page::SKILLS: {
        list_skills(m, s);
        const int asked = s.state->menu_points, most = m.list_count < 4 ? m.list_count : 4;
        m.total = uint16_t(whole(asked >= 1 && asked <= 4 ? float(asked) : set[story::TAGS], 0, most));
        for (int i = 0, n = 0; i < 4; ++i)
            for (int k = 0; k < m.list_count && n < m.total; ++k)
                if (me.tags[i] && m.list[k] == me.tags[i] && !m.chosen[k]) m.chosen[k] = 1, ++n;
        break;
    }
    case Page::TRAITS: {
        const auto *k = rows_of<story::Perk>(s, story::PERKS);
        const Form who = player_of(s);
        for (uint32_t i = 0; i < count_of(s, story::PERKS); ++i)
            if (k[i].flags & story::PERK_TRAIT && (s.perks[i] || s.holds(k[i].condition, who, who))) put(m, k[i].form);
        m.total = uint16_t(whole(set[story::TRAITS], 0, m.list_count));
        for (int i = 0, n = 0; i < m.list_count && n < m.total; ++i)
            if (s.perks[s.index(m.list[i])]) m.chosen[i] = 1, ++n;
        break;
    }
    case Page::PERKS:
        for (uint32_t i = 0; i < count_of(s, story::PERKS); ++i)
            if (const story::Form f = s.offers(int(i))) put(m, f);
        m.total = m.list_count > 0;
        break;
    default: break;
    }
}

static void over(Menus &m, Story &s) {
    m.again = true; // the same one may be opened again at once
    s.close_menu();
}
static void refuse(Menus &m, Why why) { m.refused = REFUSED, m.why = why; }
void why(const Menus &m, Words &w) {
    const int left = points_left(m), chosen = chosen_count(m);
    switch (m.why) {
    case NO_LETTER: return w.add("Enter a name first.");
    case NAME_FULL: return w.add("There is no more room. SQUARE deletes a letter.");
    case SPACE_FIRST: return w.add("A space can only follow a letter.");
    case MOST: return w.add("10 is the maximum. Raise another one.");
    case LEAST: return w.add("1 is the minimum. Lower another one.");
    case STAYS: return w.add("You can add your new point, but not move the old ones.");
    case NO_POINTS: return w.add("No points left. Lower another one first.");
    case POINTS_LEFT: w.add("You still have "), w.number(float(left)); return w.add(left == 1 ? " point to spend." : " points to spend.");
    case TOO_FEW:
        w.add("Choose "), w.number(float(m.total - chosen));
        return w.add(chosen ? " more with CROSS." : " with CROSS.");
    case TOO_MANY:
        if (!m.total) return w.add("There is nothing to choose. Press START to go on.");
        w.add("You have chosen "), w.number(float(chosen));
        return w.add(". To change one, press CROSS on it first.");
    case NO_PERK: return w.add("Choose one with CROSS, or press CIRCLE to decide later.");
    default: return w.add("Your changes are undone.");
    }
}
void asks(Menus &m, Ask what) {
    m.ask = what;
    m.since = m.refused = 0, m.up = false;
    m.repeat = -1;
}

// Whether the page can be kept as it is; if not, it says why.
static bool ready(Menus &m) {
    switch (m.page) {
    case Page::NAME: return name_good(m) || (refuse(m, NO_LETTER), false);
    case Page::ATTRIBUTES: return !points_left(m) || (refuse(m, POINTS_LEFT), false);
    case Page::SKILLS: return chosen_count(m) == m.total || (refuse(m, TOO_FEW), false);
    default: return true;
    }
}

// True: START, by the key for it.
static bool name_step(Menus &m, uint32_t p) {
    int length = name_length(m);
    const auto add = [&](char c) {
        if (m.offered && c != ' ') length = 0, m.name[0] = 0; // who writes, writes their own
        if (length >= NAME_LETTERS) return refuse(m, NAME_FULL);
        if (c == ' ' && (!length || m.name[length - 1] == ' ')) return refuse(m, SPACE_FIRST);
        m.offered = false;
        m.name[length++] = c;
        m.name[length] = 0;
        m.small_letters = c != ' ' && c != '-'; // a capital begins each word
    };
    const auto rub = [&] {
        if (m.offered) length = 0, m.name[0] = 0;
        else if (length) m.name[--length] = 0;
        m.offered = false;
        if (!length) m.small_letters = false;
    };
    // at[0]: across, at[1]: down. The last row has fewer and wider keys.
    const bool words = m.at[1] == KEYS_DOWN;
    move(m.at[1], KEYS_DOWN + 1, p);
    if (words != (m.at[1] == KEYS_DOWN)) m.at[0] = uint16_t(words ? m.at[0] * KEYS_ACROSS / KEY_WORDS : m.at[0] * KEY_WORDS / KEYS_ACROSS);
    const int across = m.at[1] == KEYS_DOWN ? KEY_WORDS : KEYS_ACROSS;
    if (p & BUTTON_RIGHT) m.at[0] = uint16_t((m.at[0] + 1) % across);
    else if (p & BUTTON_LEFT) m.at[0] = uint16_t((m.at[0] + across - 1) % across);
    if (p & BUTTON_SQUARE) rub();
    else if (p & BUTTON_TRIANGLE) m.small_letters = !m.small_letters;
    else if (p & BUTTON_CROSS && m.at[1] < KEYS_DOWN) add(key_letter(m, m.at[0], m.at[1]));
    else if (p & BUTTON_CROSS && m.at[0] == 0) add(' ');
    else if (p & BUTTON_CROSS && m.at[0] == 1) rub();
    else if (p & BUTTON_CROSS && m.at[0] == 2) m.small_letters = !m.small_letters;
    else if (p & BUTTON_CROSS) return true;
    return false;
}

static void choose(Menus &m) {
    if (!m.list_count) return;
    uint8_t &c = m.chosen[m.at[0]];
    if (m.total == 1 && !c) memset(m.chosen, 0, m.list_count); // the other one instead
    if (c) c = 0;
    else if (chosen_count(m) < m.total) c = 1;
    else refuse(m, TOO_MANY);
}

// Only now something is written into the game.
static void keep(Menus &m, Story &s) {
    story::Player &me = s.state->player;
    const Form who = player_of(s);
    switch (m.page) {
    case Page::NAME: {
        int length = name_length(m);
        while (length && m.name[length - 1] == ' ') m.name[--length] = 0;
        memset(me.name, 0, sizeof me.name);
        memcpy(me.name, m.name, size_t(length));
        break;
    }
    case Page::LOOKS: // whoever draws the player sees that they look different; where they stand or sit is not touched
        me.female = m.female;
        if (m.list_count) me.race = m.list[m.at[0]];
        break;
    case Page::ATTRIBUTES:
        for (int i = 0; i < story::SPECIALS; ++i) s.set_value(who, story::STRENGTH + i, m.draft[i]);
        s.state->attribute_points = 0;
        if (s.state->menu == story::SPECIAL_MENU) s.state->menu_points = 0;
        if (s.state->menu != story::SKILL_MENU) break;
        m.again = true; // the skills are asked for under the same number
        return;
    case Page::SKILLS:
        for (int i = m.total; i < 4; ++i) // one that a script gave besides stays, but not twice
            for (int k = 0; k < m.list_count; ++k)
                if (m.chosen[k] && me.tags[i] == m.list[k]) me.tags[i] = 0;
        for (int k = 0, n = 0; k < m.list_count; ++k)
            if (m.chosen[k]) me.tags[n++] = uint8_t(m.list[k]);
        s.state->menu_points = 0;
        break;
    case Page::TRAITS:
        for (int k = 0; k < m.list_count; ++k) s.set_perk(m.list[k], m.chosen[k]);
        break;
    default: break;
    }
    over(m, s);
}

static void perks_step(Menus &m, Story &s, uint32_t p) {
    const bool done = p & BUTTON_START;
    if (p & BUTTON_CROSS) choose(m);
    if (p & BUTTON_CIRCLE || (done && !m.total)) m.own = Page::BOOK; // the choice waits
    else if (done && !chosen_count(m)) refuse(m, NO_PERK);
    if (!done || !chosen_count(m)) return;
    for (int k = 0; k < m.list_count; ++k)
        if (m.chosen[k]) s.set_perk(m.list[k], true), --s.state->player.choices;
    m.own = Page::BOOK;
}

// Whether anything on this character-creation page differs from how it stood when the page opened.
static bool page_changed(const Menus &m, const Story &s) {
    const story::Player &me = s.state->player;
    const Form base = s.base_of(player_of(s));
    switch (m.page) {
    case Page::NAME: {
        char orig[32] = {};
        if (!me.name[0]) {
            const char *usual = s.is(base, Kind::PERSON) ? story::text(s.file, rows_of<story::Person>(s, story::PERSONS)[s.index(base)].name) : "";
            for (int i = 0; i < NAME_LETTERS && usual[i]; ++i) orig[i] = usual[i];
        } else {
            memcpy(orig, me.name, sizeof orig - 1);
        }
        return strcmp(m.name, orig) != 0;
    }
    case Page::LOOKS: {
        if (m.female != (me.female != 0)) return true;
        if (!m.list_count) return false;
        uint16_t orig = m.list[0];
        for (int i = 0; i < m.list_count; ++i)
            if (m.list[i] == me.race) orig = m.list[i];
        return m.list[m.at[0]] != orig;
    }
    case Page::ATTRIBUTES: {
        const float *set = rows_of<float>(s, story::SETTINGS);
        uint8_t orig[story::SPECIALS] = {};
        int sum = 0, usual = whole(set[story::SPECIAL_POINTS], -70, 70);
        for (int i = 0; i < story::SPECIALS; ++i) {
            orig[i] = uint8_t(whole(me.base[story::STRENGTH + i], 1, 10));
            sum += orig[i];
            if (s.is(base, Kind::PERSON)) usual += rows_of<story::Person>(s, story::PERSONS)[s.index(base)].special[i];
        }
        const int asked = s.state->attribute_points;
        const int total = whole(float(asked >= 7 && asked <= 70 ? asked : usual), 7, 70);
        for (; sum > total; --sum) {
            int highest = 0;
            for (int i = 1; i < story::SPECIALS; ++i)
                if (orig[i] > orig[highest]) highest = i;
            --orig[highest];
        }
        for (int i = 0; i < story::SPECIALS; ++i)
            if (m.draft[i] != orig[i]) return true;
        return false;
    }
    case Page::SKILLS: {
        int picked[4] = {}, n = 0;
        for (int i = 0; i < 4; ++i)
            for (int k = 0; k < m.list_count && n < m.total; ++k)
                if (me.tags[i] && m.list[k] == me.tags[i]) {
                    bool seen = false;
                    for (int j = 0; j < n; ++j) seen |= picked[j] == k;
                    if (!seen) picked[n++] = k;
                }
        for (int k = 0; k < m.list_count; ++k) {
            bool want = false;
            for (int j = 0; j < n; ++j) want |= picked[j] == k;
            if (bool(m.chosen[k]) != want) return true;
        }
        return false;
    }
    case Page::TRAITS: {
        int n = 0;
        for (int k = 0; k < m.list_count; ++k) {
            const bool want = n < m.total && s.perks[s.index(m.list[k])];
            if (want) ++n;
            if (bool(m.chosen[k]) != want) return true;
        }
        return false;
    }
    default: return false;
    }
}

void make_step(Menus &m, Story &s, uint32_t p) {
    if (m.ask == ASK_KEEP) { // START, which brought the question, does not answer it
        if (p & BUTTON_CROSS) keep(m, s);
        else if (p & BUTTON_CIRCLE) asks(m, ASK_NOTHING);
        return;
    }
    if (m.ask == ASK_RESET) { // "No" stands first; keep the page cursors untouched
        uint16_t sel = m.pick;
        move(sel, 2, p);
        m.pick = uint8_t(sel);
        if (p & BUTTON_CIRCLE || (p & BUTTON_CROSS && !m.pick)) return asks(m, ASK_NOTHING);
        if (p & BUTTON_CROSS) {
            if (m.page == Page::LOOKS) m.at[0] = 0;
            m.list_count = 0;
            make_begin(m, s);
            asks(m, ASK_NOTHING);
            return refuse(m, AS_IT_WAS);
        }
        return;
    }
    if (p) m.refused = 0;
    if (m.page != Page::NAME) move(m.at[0], m.page == Page::ATTRIBUTES ? story::SPECIALS : m.list_count, p);
    if (m.page == Page::PERKS) return perks_step(m, s, p);
    if (p & BUTTON_CIRCLE) {
        if (!menus_hears(m) || !page_changed(m, s)) return;
        m.pick = 0;
        return asks(m, ASK_RESET);
    }
    bool done = p & BUTTON_START;
    switch (m.page) {
    case Page::NAME: done |= name_step(m, p); break;
    case Page::LOOKS:
        if (p & (BUTTON_LEFT | BUTTON_RIGHT)) m.female = !m.female;
        break;
    case Page::ATTRIBUTES: {
        uint8_t &d = m.draft[m.at[0]];
        const int least = s.state->menu == story::SPECIAL_MENU && s.state->menu_points ? whole(s.state->player.base[story::STRENGTH + m.at[0]], 1, 10) : 1;
        if (p & BUTTON_RIGHT) {
            if (d >= 10) refuse(m, MOST);
            else if (points_left(m) <= 0) refuse(m, NO_POINTS);
            else ++d;
        } else if (p & BUTTON_LEFT) {
            if (d > least) --d;
            else refuse(m, d > 1 ? STAYS : LEAST);
        }
        break;
    }
    default:
        if (p & BUTTON_CROSS) choose(m);
        break;
    }
    if (done && ready(m)) asks(m, ASK_KEEP);
}

// --- drawing ---

static constexpr int LIST_X = LEFT + 10, LIST_WIDTH = 262, SIDE_X = LIST_X + LIST_WIDTH + 18, SIDE_WIDTH = RIGHT - INSIDE - SIDE_X, FIRST = 74;

static bool refuses(const Menus &m) { return m.refused > 0 && m.why != AS_IT_WAS; }
// Why not, and what to do instead: from `y` on, or as far above it as it needs.
static void says(Pen &p, int x, int y, int width) {
    const Menus &m = p.m;
    const Menus::Long &t = p.text(0xffff, uint32_t(m.why) << 24 | uint32_t(chosen_count(m)) << 8 | uint32_t(points_left(m) & 255), width - 14, [&](Words &w) { why(m, w); });
    const int most = BOTTOM - 38 - t.lines * TEXT_ROW;
    if (y > most) y = most;
    p.plain(x, y, 4, t.lines * TEXT_ROW, refuses(m) ? HURT : TEAL);
    p.lines(t, x + 14, y, width - 14, 0, t.lines, CREAM);
}

static void draw_name(Pen &p) {
    const Menus &m = p.m;
    constexpr int X = LEFT + INSIDE, KEY = 44, HIGH = 34, FIELD = 80, GRID = 140;
    p.page("Enter your name", "");
    p.plain(X, FIELD, 10 * KEY + 90, 42, DARKER);
    p.plain(X, FIELD + 40, 10 * KEY + 90, 2, refuses(m) ? HURT : TEAL);
    const int end = p.write(p.large, X + 10, FIELD + 4, m.name, 10 * KEY + 50, m.offered ? QUIET : CREAM);
    if (name_length(m) < NAME_LETTERS) p.plain(end + 4, FIELD + 8, 3, 26, CLAY);
    for (int y = 0; y < KEYS_DOWN; ++y)
        for (int x = 0; x < KEYS_ACROSS; ++x) {
            const bool here = m.at[1] == y && m.at[0] == x;
            const int left = X + 45 + x * KEY, top = GRID + y * HIGH;
            p.plain(left, top, KEY - 4, HIGH - 4, here ? CLAY : WARM);
            const char letter[2] = {key_letter(m, x, y), 0};
            p.middle(p.small, left + (KEY - 4) / 2, top + 3, letter, KEY, CREAM);
        }
    static const char *const words[KEY_WORDS] = {"Space", "Delete", nullptr, "Done"};
    for (int x = 0; x < KEY_WORDS; ++x) {
        const bool here = m.at[1] == KEYS_DOWN && m.at[0] == x;
        const int left = X + 45 + x * 110, top = GRID + KEYS_DOWN * HIGH + 6;
        p.plain(left, top, 106, HIGH - 4, here ? CLAY : WARM);
        p.middle(p.small, left + 53, top + 3, words[x] ? words[x] : m.small_letters ? "Capitals" : "Lower case", 104, CREAM);
    }
    if (m.refused > 0) says(p, X + 45, 356, 440);
    const Pen::Hint h[] = {{BUTTON_CROSS, "write", false}, {BUTTON_SQUARE, "delete", false}, {BUTTON_CIRCLE, "start over", false}, {BUTTON_START, "done", !name_good(m)}};
    p.hints(X, BOTTOM - 27, h, 4);
}

static void check_mark(Pen &p, int x, int y, bool on) {
    p.plain(x, y + 5, 14, 12, on ? TEAL : LINE);
    // On the bar everything is dark: there its own colour shows through an empty one.
    if (!on) p.plain(x + 3, y + 7, 8, 8, y == p.bar_at.y ? p.color(by_style(STYLE_CHOSEN)) : DARKER);
}
// What the cursor stands on; or, in place of the text about it, why it did nothing there.
static void beside(Pen &p, uint32_t key, const char *name, const char *here, const char *text, int rows = 11) {
    p.heading(SIDE_X, FIRST, name, SIDE_WIDTH);
    if (p.m.refused > 0) return says(p, SIDE_X, FIRST + 34 + p.lower, SIDE_WIDTH);
    const Menus::Long &t = p.text(key, 0, SIDE_WIDTH - 10, [&](Words &w) {
        if (*here) w.add(here), w.add("\n\n");
        expand(w, text);
    });
    p.long_text(t, SIDE_X, FIRST + 34, SIDE_WIDTH, rows, QUIET);
}
static bool reads_on(const Menus &m) { return m.text.lines > m.text.shown && !(m.refused > 0); }

// Only the left side: beside it the player stands (`behind_front`).
static void draw_looks(Pen &p) {
    const Menus &m = p.m;
    constexpr int X = LEFT + INSIDE;
    p.panel(LEFT, TOP, LIST_X + LIST_WIDTH + 10 - LEFT, BOTTOM - TOP);
    p.write(p.large, X, TOP + 6, "Choose how you look", LIST_WIDTH, CREAM);
    p.plain(X, TOP + 41, LIST_WIDTH - 16, 2, LINE);
    p.plain(X, BOTTOM - 88, LIST_WIDTH - 16, 2, LINE);
    for (int i = 0; i < 2; ++i) {
        const bool here = (i == 0) == m.female;
        p.plain(LIST_X + 10 + i * 130, FIRST, 122, 30, here ? CLAY : WARM);
        p.middle(p.small, LIST_X + 71 + i * 130, FIRST + 3, i ? "Man" : "Woman", 120, here ? CREAM : QUIET);
    }
    p.list(LIST_X, FIRST + 46, LIST_WIDTH, m.list_count, m.at[0], 8, [&](int i, int y, bool here, int width) {
        p.write(LIST_X + 14, y, p.s.name_of(m.list[i]), width - 20, here ? CREAM : QUIET);
    });
    if (m.refused > 0) p.write(LIST_X + 14, FIRST + 46 + 8 * ROW + 6, "Your changes are undone.", LIST_WIDTH - 14, TEAL); // the only thing that it says
    const Pen::Hint h[] = {{BUTTON_LEFT, "woman, man", false}, {BUTTON_UP, "people", m.list_count < 2}, {BUTTON_CIRCLE, "start over", false}, {BUTTON_START, "done", false}};
    p.write(p.key(X, BOTTOM - 80, "RIGHT STICK") + 5, BOTTOM - 80, "turn, look closer", LIST_WIDTH, CREAM);
    p.hints(X, BOTTOM - 53, h, 2);
    p.hints(X, BOTTOM - 27, h + 2, 2);
}

static void draw_attributes(Pen &p) {
    const Menus &m = p.m;
    const int left = points_left(m);
    p.page("Spend all your points", "");
    p.list(LIST_X, FIRST, LIST_WIDTH, story::SPECIALS, m.at[0], story::SPECIALS, [&](int i, int y, bool here, int) {
        p.write(LIST_X + 12, y, value_name(p.s, story::STRENGTH + i), 110, here ? CREAM : QUIET);
        for (int k = 0; k < 10; ++k) p.plain(LIST_X + 126 + k * 10, y + 6, 7, 11, k < m.draft[i] ? (here ? CLAY : TEAL) : LINE);
        p.number(LIST_X + LIST_WIDTH - 6, y, m.draft[i], CREAM);
    });
    const int y = FIRST + 7 * ROW + 20;
    p.number(LIST_X + 40, y, float(left), left ? CLAY : TEAL);
    p.write(LIST_X + 50, y, left == 1 ? "point left" : "points left", 200, refuses(m) ? HURT : QUIET);
    const int value = story::STRENGTH + m.at[0];
    beside(p, m.at[0], value_name(p.s, value), use_here(value), value_text(p.s, value));
    const Pen::Hint h[] = {{BUTTON_LEFT, "lower, raise", false}, {BUTTON_CIRCLE, "start over", false}, {BUTTON_START, "done", left != 0}, {BUTTON_R2, "more", false}};
    p.hints(LEFT + INSIDE, BOTTOM - 27, h, reads_on(m) ? 4 : 3);
}

static void how_many(Pen &p) {
    char t[64];
    Words w(t, sizeof t);
    w.number(float(chosen_count(p.m)));
    w.add(" of ");
    w.number(p.m.total);
    p.right(RIGHT - INSIDE, TOP + 14, t, 200, refuses(p.m) ? HURT : QUIET);
}
// "Choose 3 skills"
static void order(Pen &p, const char *before, const char *one, const char *more) {
    char t[64];
    Words w(t, sizeof t);
    w.add(before), w.number(p.m.total), w.add(p.m.total == 1 ? one : more);
    p.page(t, "");
    how_many(p);
}

static void draw_skills(Pen &p) {
    const Menus &m = p.m;
    order(p, "Choose ", " skill", " skills");
    const float bonus = rows_of<float>(p.s, story::SETTINGS)[story::TAG_BONUS];
    p.list(LIST_X, FIRST, LIST_WIDTH, m.list_count, m.at[0], 14, [&](int i, int y, bool here, int width) {
        const int skill = m.list[i];
        float v = p.s.value(player_of(p.s), skill);
        for (uint8_t tag : p.s.state->player.tags) v -= tag == skill ? bonus : 0;
        if (m.chosen[i]) v += bonus;
        check_mark(p, LIST_X + 10, y, m.chosen[i]);
        p.write(LIST_X + 32, y, value_name(p.s, skill), width - 80, here || m.chosen[i] ? CREAM : QUIET);
        p.number(LIST_X + width - 8, y, float(whole(v, 0, 100)), m.chosen[i] ? TEAL : QUIET);
    });
    const int value = m.list_count ? m.list[m.at[0]] : 0;
    beside(p, m.at[0], value_name(p.s, value), use_here(value), value_text(p.s, value));
    const Pen::Hint h[] = {{BUTTON_CROSS, "choose", !m.total}, {BUTTON_CIRCLE, "start over", false}, {BUTTON_START, "done", chosen_count(m) != m.total}, {BUTTON_R2, "more", false}};
    p.hints(LEFT + INSIDE, BOTTOM - 27, h, reads_on(m) ? 4 : 3);
}

static void draw_traits(Pen &p) {
    const Menus &m = p.m;
    const bool level = m.page == Page::PERKS;
    if (level) order(p, "Choose ", " perk", " perks");
    else order(p, "Choose up to ", " trait", " traits");
    p.list(LIST_X, FIRST, LIST_WIDTH, m.list_count, m.at[0], 14, [&](int i, int y, bool here, int width) {
        check_mark(p, LIST_X + 10, y, m.chosen[i]);
        p.write(LIST_X + 32, y, p.s.name_of(m.list[i]), width - 40, here || m.chosen[i] ? CREAM : QUIET);
    });
    if (m.list_count) {
        const story::Perk &k = rows_of<story::Perk>(p.s, story::PERKS)[p.s.index(m.list[m.at[0]])];
        beside(p, m.at[0], story::text(p.s.file, k.name), use_here(p.s, k.form), story::text(p.s.file, k.text));
    } else {
        p.write(LEFT + INSIDE, FIRST, "There is nothing to choose.", 400, QUIET);
    }
    const Pen::Hint h[4] = {{BUTTON_CROSS, "choose", !m.total}, {BUTTON_CIRCLE, level ? "later" : "start over", false}, {BUTTON_START, "done", level && !chosen_count(m)}, {BUTTON_R2, "more", false}};
    p.hints(LEFT + INSIDE, BOTTOM - 27, h, m.list_count && reads_on(m) ? 4 : 3);
}

// All that will be kept, before it is.
static void draw_question(Pen &p) {
    const Menus &m = p.m;
    constexpr int X = LEFT + INSIDE, WIDTH = RIGHT - LEFT - 2 * INSIDE;
    int y = FIRST + 10;
    const auto row = [&](const char *what) { p.write(X + 14, y, what, WIDTH - 14, CREAM), y += ROW + 4; };
    p.page("Keep this?", "");
    switch (m.page) {
    case Page::NAME: p.heading(X + 14, y + 6, m.name, WIDTH - 14), y += 2 * ROW; break;
    case Page::LOOKS:
        row(m.female ? "Woman" : "Man");
        if (m.list_count) row(p.s.name_of(m.list[m.at[0]]));
        break;
    case Page::ATTRIBUTES:
        for (int i = 0; i < story::SPECIALS; ++i) p.number(X + 230, y, m.draft[i], CREAM), row(value_name(p.s, story::STRENGTH + i));
        break;
    default:
        for (int i = 0; i < m.list_count; ++i)
            if (m.chosen[i]) row(m.page == Page::SKILLS ? value_name(p.s, m.list[i]) : p.s.name_of(m.list[i]));
        if (!chosen_count(m)) row("None");
        break;
    }
    p.write(X + 14, y + 16, "This will be hard to change later.", WIDTH - 14, QUIET);
    const Pen::Hint h[] = {{BUTTON_CROSS, "keep", !menus_hears(m)}, {BUTTON_CIRCLE, "go back", false}};
    p.hints(X, BOTTOM - 27, h, 2);
}

static void draw_reset(Pen &p) {
    constexpr int X = LEFT + INSIDE, WIDTH = RIGHT - LEFT - 2 * INSIDE;
    p.page("Start over?", "");
    p.write(X + 14, FIRST + 10, "Your changes on this page will be lost.", WIDTH - 14, CREAM);
    static const char *const names[2] = {"No, keep them", "Yes, start over"};
    draw_rows(p, X + 14, FIRST + 50, 320, names, 2, p.m.pick, 0);
    const Pen::Hint h[] = {{BUTTON_CROSS, "choose", !menus_hears(p.m)}, {BUTTON_CIRCLE, "keep them", false}};
    p.hints(X, BOTTOM - 27, h, 2);
}

void draw_make(Pen &p) {
    if (p.m.ask == ASK_KEEP) return draw_question(p);
    if (p.m.ask == ASK_RESET) return draw_reset(p);
    switch (p.m.page) {
    case Page::NAME: draw_name(p); break;
    case Page::LOOKS: draw_looks(p); break;
    case Page::ATTRIBUTES: draw_attributes(p); break;
    case Page::SKILLS: draw_skills(p); break;
    case Page::TRAITS: case Page::PERKS: draw_traits(p); break;
    default: break;
    }
}

} // namespace menu

void menus_looks(const Menus &m, story::Form &race, bool &female) {
    if (m.page != Page::LOOKS) return;
    if (m.list_count) race = m.list[m.at[0]];
    female = m.female;
}
