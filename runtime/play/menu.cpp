// Which page is shown, who gets the buttons, talk, boxes, pause, title, and the notes at the edge.
#include "menu_inner.h"
#include "play.h"

#include <math.h>
#include <string.h>

using namespace menu;

namespace menu {

int whole(float v, int low, int high) { return !(v > float(low)) ? low : v >= float(high) ? high : int(v); }

void put(Menus &m, uint16_t what, bool chosen) {
    if (m.list_count == MENU_LIST) {
        m.list_cut = true;
        return;
    }
    m.chosen[m.list_count] = chosen;
    m.list[m.list_count++] = what;
}

void move(uint16_t &at, int count, uint32_t p) {
    if (count <= 0) {
        at = 0;
        return;
    }
    if (at >= count) at = uint16_t(count - 1);
    if (p & BUTTON_DOWN) at = uint16_t(at + 1 < count ? at + 1 : 0);
    else if (p & BUTTON_UP) at = uint16_t(at ? at - 1 : count - 1);
}

float note_seconds(const Menus &m, const Story &s) {
    const MenuNote &n = m.note[0];
    if (n.kind == NOTE_BACK) return 7; // whatever waits: nothing else says it
    const int together = notes_together(m);
    float usual = n.kind <= NOTE_TASK_FAILED ? 5 : 2.5f + 0.75f * float(together < 13 ? together - 1 : 12);
    if (note_rank(n, s) == 0) return usual; // what to do next is read in peace
    if (n.kind == NOTE_MESSAGE && s.is(n.what, Kind::MESSAGE)) usual = float(whole(rows_of<story::Message>(s, story::MESSAGES)[s.index(n.what)].seconds, 3, 15));
    return m.notes - together > 3 ? usual * 0.5f : m.notes > together ? usual * 0.7f : usual; // others wait
}

int note_rank(const MenuNote &n, const Story &s) {
    switch (n.kind) {
    case NOTE_BACK: case NOTE_TOLD: case NOTE_LOCKED: case NOTE_HEAVY: return 0; // why one is somewhere else, or slow; the answer to a press
    case NOTE_TASK: case NOTE_GOAL: return n.what == play::followed(s) && int(n.number) == play::next_goal(s, n.what) ? 0 : 3;
    case NOTE_GOAL_DONE: case NOTE_TASK_DONE: case NOTE_TASK_FAILED: return 1;
    case NOTE_MESSAGE: return 2;
    case NOTE_LEVEL: return 3;
    case NOTE_PAPER: return 4;
    case NOTE_GOT: return 5;
    case NOTE_LOST: return 6;
    case NOTE_LEARNED: return 7;
    default: return 8;
    }
}

int notes_together(const Menus &m) {
    int n = 1;
    if (m.note[0].kind == NOTE_GOT || m.note[0].kind == NOTE_LOST)
        while (n < m.notes && m.note[n].kind == m.note[0].kind) ++n;
    return n;
}

} // namespace menu

namespace {

bool is_own(Page p) { return (p >= Page::TITLE && p <= Page::PERKS) || p == Page::LOCK || p == Page::ENDING || p == Page::AIM || p == Page::HACK || p == Page::REST; }

// Worked out from what is, not from what was told: so it is right after a game was loaded, too.
Page wanted(const Menus &m, const Story &s) {
    if (m.own == Page::TITLE || m.own == Page::PAUSE || !s.state) return m.own;
    switch (s.state->menu) {
    case story::NAME_MENU: return Page::NAME;
    case story::RACE_MENU: return Page::LOOKS;
    case story::SPECIAL_MENU: return Page::ATTRIBUTES;
    case story::SKILL_MENU: return s.state->attribute_points ? Page::ATTRIBUTES : Page::SKILLS;
    case story::TRAIT_MENU: return Page::TRAITS;
    case story::RECIPE_MENU: return Page::RECIPES;
    case story::BARTER_MENU: return Page::TRADE;
    default: break;
    }
    if (s.state->boxes) return Page::BOX;
    if (s.state->talk.who) return Page::TALK;
    return m.own;
}

// What it asks for has been done while it waited.
static bool outdated(const MenuNote &n, const Story &s) { return (n.kind == NOTE_TASK || n.kind == NOTE_GOAL) && s.goal(n.what, int(n.number)) & story::GOAL_DONE; }

static void notes_leave(Menus &m, const Story &s) {
    if (m.note[0].kind == NOTE_MESSAGE) m.hint = m.note[0].what, m.hint_rests = 60;
    int gone = notes_together(m);
    do memmove(m.note, m.note + gone, sizeof(MenuNote) * size_t(m.notes -= uint8_t(gone))), gone = 1;
    while (m.notes && outdated(m.note[0], s));
    m.note_age = 0;
    ++m.note_visit;
}

void note(Menus &m, const Story &s, NoteKind kind, Form what, float number) {
    if (kind == NOTE_MESSAGE && what == m.hint && m.hint_rests > 0) return; // some scripts say it again as soon as it has gone
    if (kind == NOTE_TASK || kind == NOTE_GOAL) { // of several goals of a task in one moment the next one is told; the book has them all
        const int next = play::next_goal(s, what);
        for (int i = 0; i < m.notes; ++i) {
            const MenuNote n = m.note[i];
            if ((n.kind != NOTE_TASK && n.kind != NOTE_GOAL) || n.what != what || (i == 0 && m.note_age > 0)) continue;
            if (int(number) != next) return;
            if (n.kind == NOTE_TASK) kind = NOTE_TASK;
            memmove(m.note + i, m.note + i + 1, sizeof(MenuNote) * size_t(--m.notes - i));
            --i;
        }
    }
    for (int i = 0; i < m.notes; ++i) {
        MenuNote &n = m.note[i];
        if (n.kind != kind || n.what != what) continue;
        if (kind == NOTE_GOT || kind == NOTE_LOST || kind == NOTE_LEARNED) {
            n.number += number;
            if (i < notes_together(m)) ++m.note_visit; // its text changes
            return;
        }
        if (n.number == number) return;
    }
    const MenuNote it = {uint8_t(kind), what, number};
    const int rank = note_rank(it, s);
    if (kind == NOTE_GOAL_DONE || kind == NOTE_TASK_DONE || kind == NOTE_TASK_FAILED) {
        for (int i = 0; i < m.notes; ++i) {
            const MenuNote n = m.note[i];
            const bool drop_goal = n.what == what && (kind == NOTE_GOAL_DONE ? (n.kind == NOTE_TASK || n.kind == NOTE_GOAL) && n.number == number : n.kind == NOTE_GOAL_DONE || n.kind == NOTE_TASK || n.kind == NOTE_GOAL);
            if (!drop_goal) continue;
            if (i == 0) notes_leave(m, s);
            else memmove(m.note + i, m.note + i + 1, sizeof(MenuNote) * size_t(--m.notes - i));
            --i;
        }
    }
    if (m.notes == MENU_NOTES) { // the last place says how many found none
        MenuNote &last = m.note[MENU_NOTES - 1];
        const int before = last.kind == NOTE_MORE ? 1 : 0;
        int least = 0;
        for (int i = 1; i < int(MENU_NOTES) - 1; ++i)
            if (note_rank(m.note[i], s) >= note_rank(m.note[least], s)) least = i;
        if (before && rank < note_rank(m.note[least], s)) { // this one is worth more
            last.number += 1;
            memmove(m.note + least, m.note + least + 1, sizeof(MenuNote) * size_t(--m.notes - least));
        } else {
            last = {NOTE_MORE, 0, before ? last.number + 1 : 2};
            return;
        }
    }
    int at = m.notes;
    while (at > 0 && rank < note_rank(m.note[at - 1], s)) --at;
    const int head_rank = m.notes ? note_rank(m.note[0], s) : 0;
    if (at == 0 && m.notes && rank <= 1 && head_rank > rank && m.note_age > 1.5f) notes_leave(m, s); // has been read
    if (at == 0 && m.notes && rank > 1) at = notes_together(m); // only what matters now breaks in; what is shown then comes again
    memmove(m.note + at + 1, m.note + at, sizeof(MenuNote) * size_t(m.notes - at));
    m.note[at] = it;
    ++m.notes;
    if (at < notes_together(m)) {
        ++m.note_visit;
        if (at == 0) m.note_age = 0;
        for (int i = 2; at == 0 && i < m.notes; ++i) // what was shown until now takes its place among the others
            for (int k = i; k > 1 && note_rank(m.note[k], s) < note_rank(m.note[k - 1], s); --k) {
                const MenuNote other = m.note[k];
                m.note[k] = m.note[k - 1], m.note[k - 1] = other;
            }
    }
}

int goals_shown(const Story &s, Form quest) {
    const story::Quest &q = rows_of<story::Quest>(s, story::QUESTS)[s.index(quest)];
    int n = 0;
    for (int i = 0; i < q.goals; ++i) n += s.goals[q.first_goal + i] & story::GOAL_SHOWN;
    return n;
}


void notes_go_on(Menus &m, const Story &s, float seconds) {
    m.hint_rests = fmaxf(m.hint_rests - seconds, 0);
    if (!m.notes || m.quiet) return;
    m.note_age += seconds;
    if (m.note_age < note_seconds(m, s)) return;
    notes_leave(m, s);
}

uint32_t presses(Menus &m, const Input &in, float seconds) {
    uint32_t to = uint32_t(in.held | in.pressed) & DIRECTIONS;
    const float x = in.move_x < 0 ? -in.move_x : in.move_x, y = in.move_y < 0 ? -in.move_y : in.move_y;
    if (x > 0.6f && x >= y) to |= in.move_x > 0 ? BUTTON_RIGHT : BUTTON_LEFT;
    else if (y > 0.6f) to |= in.move_y > 0 ? BUTTON_UP : BUTTON_DOWN;
    const uint32_t fresh = to & ~uint32_t(m.before);
    m.before = uint16_t(to);
    uint32_t p = (in.pressed & ~uint32_t(DIRECTIONS)) | fresh;
    if (!to) {
        m.repeat = -1;
    } else if (fresh) {
        m.repeat = 0.35f;
    } else if (m.repeat >= 0) {
        m.repeat -= seconds;
        if (m.repeat <= 0) p |= to, m.repeat = 0.09f;
    }
    return p;
}

// The long text of the page: scrolled by R2 and L2.
void scroll(Menus &m, uint32_t p) {
    const Menus::Long &t = m.text;
    if (t.key[0] >> 16 != m.visit) return;
    const int most = t.lines > t.shown ? t.lines - t.shown : 0, step = t.shown > 2 ? t.shown - 1 : 1;
    int to = m.scroll;
    if (p & BUTTON_R2) to += step;
    if (p & BUTTON_L2) to -= step;
    m.scroll = uint16_t(to > most ? most : to < 0 ? 0 : to);
}
bool text_goes_on(const Menus &m) { return m.text.key[0] >> 16 == m.visit && m.scroll + m.text.shown < m.text.lines; }

// The first one that was not given yet; if all were, one that ends the talk. So whoever only presses CROSS comes out of every talk.
uint16_t first_answer(const Story &s) {
    const story::Talk &k = s.state->talk;
    for (int i = 0; i < k.answers; ++i)
        if (!k.answer[i].dark && !s.answered(i)) return uint16_t(i);
    for (int i = 0; i < k.answers; ++i)
        if (k.answer[i].ends) return uint16_t(i);
    return 0;
}

// What is said, or which answers there are now. True: the answers have just come.
bool follow_talk(Menus &m, const Story &s) {
    const story::Talk &k = s.state->talk;
    if (k.speaking == 1) {
        m.choosing = false;
        const uint32_t said = response_id(k);
        if (said != m.said || k.left > m.whole) m.said = said, m.whole = k.left, m.part = 0, m.refused = 0; // another sentence: what was refused is not shown
    } else if (k.speaking == 0 && k.answers && (!m.choosing || m.said != answers_id(k))) {
        m.choosing = true;
        m.said = answers_id(k);
        m.at[0] = first_answer(s);
        m.since = m.refused = 0, m.up = false; // what was refused was refused to other answers
        m.repeat = -1;
        ++m.revision;
        return true;
    }
    return false;
}

void begin_page(Menus &m, Story &s, Page page) {
    m.page = page;
    ++m.visit;
    if (!m.visit) m.visit = 1;
    m.repeat = -1;
    m.since = m.refused = 0, m.up = false;
    m.at[0] = m.at[1] = 0;
    m.side = m.ask = m.part = 0;
    m.scroll = 0;
    m.again = m.pressed = m.choosing = m.list_cut = false;
    m.said = 0;
    m.list_count = m.list_mine = 0;
    switch (page) {
    case Page::TITLE:
        m.at[0] = (m.can_go_on || m.title_has_save) ? 1 : 0;
        m.title_touched = false;
        m.card_from = 2;
        break;
    case Page::PAUSE: card_begin(m); break;
    case Page::TALK: m.talked = s.state->talk.who, follow_talk(m, s); break;
    case Page::BOX: {
        const Form f = s.state->box[0].message;
        m.said = f;
        if (!s.is(f, Kind::MESSAGE)) break;
        const story::Message &b = rows_of<story::Message>(s, story::MESSAGES)[s.index(f)];
        const Form me = player_of(s);
        for (int i = 0; i < b.buttons; ++i) {
            if (!s.holds(rows_of<story::Button>(s, story::BUTTONS)[b.first_button + i].condition, me, me)) continue;
            if (m.list_count == MENU_CHOICES) m.list_cut = true;
            else put(m, uint16_t(i));
        }
        break;
    }
    case Page::NAME: case Page::LOOKS: case Page::ATTRIBUTES: case Page::SKILLS: case Page::TRAITS: case Page::PERKS: make_begin(m, s); break;
    case Page::BOOK: case Page::LEARN: book_begin(m, s); break;
    case Page::RECIPES: recipes_begin(m, s); break;
    case Page::TRADE: trade_begin(m, s); break;
    case Page::LOCK: lock_begin(m, s); break;
    case Page::HACK: hack_begin(m, s); break;
    case Page::REST: rest_begin(m); break;
    case Page::CONTAINER:
        s.events_of(m.of, story::ON_OPEN, player_of(s), player_of(s));
        book_begin(m, s);
        break;
    default: break;
    }
}

void talk_step(Menus &m, Story &s, uint32_t p) {
    const story::Talk &k = s.state->talk;
    if (follow_talk(m, s)) return; // a press meant the line before
    if (k.speaking == 1) {
        const int parts = m.text.key[0] >> 16 == m.visit && m.text.key[1] == m.said ? (m.text.lines + SAID_LINES - 1) / SAID_LINES : 1;
        const int by_time = m.whole > 0 ? whole(float(parts) * (1 - k.left / m.whole), 0, parts - 1) : 0;
        if (by_time > m.part) m.part = uint8_t(by_time);
        if (!(p & (BUTTON_CROSS | BUTTON_CIRCLE))) return; // while somebody speaks, CIRCLE is CROSS (39.4)
        if (m.part + 1 < parts) ++m.part;
        else s.skip();
    } else if (k.speaking == 0 && k.answers) {
        move(m.at[0], k.answers, p);
        if (p & BUTTON_CROSS) {
            m.choosing = false;
            s.choose(m.at[0]);
        } else if (p & BUTTON_CIRCLE) { // leaves by the answer that only ends the talk, as CROSS would choose it; never by one that acts (39.4)
            const int out = s.way_out();
            if (out < 0) m.refused = REFUSED;
            else m.choosing = false, s.choose(out);
        }
    }
}

void box_step(Menus &m, Story &s, uint32_t p) {
    if (s.state->menu != story::BOX_MENU) return; // it is up with the next tick
    if (s.state->box[0].message != m.said) { // somebody else closed the one that was up
        m.again = true;
        return;
    }
    if (m.pressed) { // its scripts had a frame to ask which one
        s.close_menu();
        m.again = true;
        return;
    }
    if (m.list_count <= 1 && p & (BUTTON_DOWN | BUTTON_UP)) p |= p & BUTTON_DOWN ? BUTTON_R2 : BUTTON_L2;
    if (m.list_count <= 1 && p & BUTTON_CROSS && text_goes_on(m)) return scroll(m, BUTTON_R2);
    scroll(m, p);
    move(m.at[0], m.list_count, p);
    if (!(p & BUTTON_CROSS)) return;
    // Without buttons there is one that only closes it. With buttons of which none is possible: none was pressed.
    const story::Message *b = s.is(s.state->box[0].message, Kind::MESSAGE) ? &rows_of<story::Message>(s, story::MESSAGES)[s.index(s.state->box[0].message)] : nullptr;
    s.press(m.list_count ? m.list[m.at[0]] : b && b->buttons ? -1 : 0);
    m.pressed = true;
}

void leave(Menus &m, Choice c) {
    m.choice = c;
    m.own = Page::NONE;
    m.notes = 0;
}

// The page of the options, the same over the pause and over the title (49.1): whoever reaches it finds one page.
// True: it is to close, back to the page below.
static bool options_step(Menus &m, Story &s, uint32_t p) {
    move(m.at[0], OPTION_ROWS, p);
    const int by = (p & BUTTON_RIGHT) != 0 ? 1 : (p & BUTTON_LEFT) != 0 ? -1 : 0;
    const bool turned = by || p & BUTTON_CROSS;
    Options &o = m.options;
    if (p & BUTTON_CIRCLE || (p & BUTTON_CROSS && m.at[0] == OPTION_ROWS - 1)) return true;
    switch (m.at[0]) {
    case 0: o.turning = uint8_t(whole(float(o.turning + by), 1, 10)); break;
    case 1: o.swapped ^= turned; break;
    case 2: o.subtitles ^= turned; break;
    case 3: if (turned) s.state->player.behind ^= 1; break; // the same as the button for it while walking
    case 4: o.effects = uint8_t(whole(float(o.effects + by), 0, 10)); break;
    case 5: o.music = uint8_t(whole(float(o.music + by), 0, 10)); break;
    case 6: o.shake ^= turned; break;
    case 7: o.hints ^= turned; break;
    case 8: o.lock ^= turned; break;
    case 9: o.level = uint8_t(whole(float(o.level + by), 0, story::LEVELS - 1)); break;
    case 10: o.day_night ^= turned; break;
    }
    return false;
}

void title_step(Menus &m, Story &s, uint32_t p) {
    if (card_page(m)) {
        if (!card_step(m, p)) m.ask = ASK_NOTHING, m.at[0] = m.card_from ? m.card_from : 2;
        return;
    }
    if (m.ask == ASK_OPTIONS) { // the fourth row opened the page of the pause over the title (49.1). START leaves it as it leaves the pause.
        if (p & BUTTON_START || options_step(m, s, p)) m.ask = ASK_NOTHING, m.at[0] = TITLE_ROWS - 1, m.refused = 0;
        return;
    }
    if (card_works(m)) return;
    if (p & (BUTTON_UP | BUTTON_DOWN | BUTTON_CROSS | BUTTON_START)) m.title_touched = true;
    move(m.at[0], TITLE_ROWS, p);
    if (!(p & (BUTTON_CROSS | BUTTON_START))) return;
    if (m.at[0] == 0) leave(m, Choice::NEW_GAME);
    else if (m.at[0] == 1) {
        if (m.can_go_on) leave(m, Choice::GO_ON);
        else if (m.title_has_save) {
            asks(m, ASK_LOAD);
            m.card_from = 1;
            m.card = play::CardNews::LOADING;
            m.choice = Choice::LOAD;
            m.pick = m.title_save_pick;
        } else if (m.title_listing) {
            asks(m, ASK_LOAD);
            m.card_from = 1;
            m.card = play::CardNews::LOOKING;
            m.choice = Choice::GO_ON;
        } else m.refused = REFUSED;
    } else if (m.at[0] == 2) m.card_from = 2, card_open(m, ASK_LOAD);
    else if (m.at[0] == TITLE_ROWS - 1) m.ask = ASK_OPTIONS, m.at[0] = 0, m.refused = 0;
    else m.refused = REFUSED;
}

void pause_step(Menus &m, Story &s, uint32_t p) {
    if (card_page(m) ? card_works(m) : m.card == play::CardNews::LOADING) return;
    const auto go = [&](int ask, int at) { m.ask = uint8_t(ask), m.at[0] = uint16_t(at), m.refused = 0; };
    if (p & BUTTON_START) {
        if (card_page(m)) m.card = play::CardNews::NOTHING; // what it showed is no longer true later
        m.own = Page::NONE;
        return;
    }
    if (card_page(m)) {
        const int from = m.ask == ASK_LOAD ? 3 : 2;
        if (!card_step(m, p)) go(ASK_NOTHING, from);
        return;
    }
    if (m.ask == ASK_LEAVE) {
        move(m.at[0], 2, p);
        if (p & BUTTON_CIRCLE || (p & BUTTON_CROSS && m.at[0] == 0)) return go(ASK_NOTHING, 4);
        if (!(p & BUTTON_CROSS)) return;
        m.can_go_on = true;
        leave(m, Choice::LEAVE);
        m.own = Page::TITLE;
        return;
    }
    if (m.ask == ASK_OPTIONS) {
        if (options_step(m, s, p)) go(ASK_NOTHING, 1);
        return;
    }
    move(m.at[0], PAUSE_ROWS, p);
    if (p & BUTTON_CIRCLE) m.own = Page::NONE;
    if (p & BUTTON_CIRCLE || !(p & BUTTON_CROSS)) return;
    switch (m.at[0]) {
    case 0: m.own = Page::NONE; break;
    case 1: go(ASK_OPTIONS, 0); break;
    case 2: if (m.can_save && !card_works(m)) card_open(m, ASK_SAVE); else m.refused = REFUSED; break;
    case 3: if (!card_works(m)) card_open(m, ASK_LOAD); else m.refused = REFUSED; break;
    default: if (!card_works(m)) go(ASK_LEAVE, 0); else m.refused = REFUSED; break;
    }
}

} // namespace

void menus_start(Menus &m) {
    memset(static_cast<void *>(&m), 0, sizeof m);
    m.options = {5, false, true, LOUDNESS, LOUDNESS, true, true, true, story::USUAL_LEVEL, true};
    m.repeat = -1;
}

void menus_open(Menus &m, Page page, Form of) {
    if (page != Page::NONE && !is_own(page)) return;
    m.own = page;
    m.of = of;
    m.again = true;
}

bool menus_hold(const Menus &m) {
    // What was opened in this frame counts already, and so does the page that is still up.
    if (m.own == Page::TITLE || m.own == Page::PAUSE || m.own == Page::AIM) return true;
    return is_own(m.page) && m.own != Page::NONE;
}

void menus_died(Menus &m, const Story &s, Form place, bool by_hand) {
    note(m, s, NOTE_BACK, place, by_hand);
}

void menus_tell(Menus &m, const Story &s, Told what) { note(m, s, NOTE_TOLD, 0, what); }

void menus_refuse_mine(Menus &m, const Story &s, uint16_t where) {
    if (m.notes && m.note[0].kind == NOTE_TOLD) m.note[0] = {NOTE_TOLD, Form(where), float(TOLD_MINE)}, m.note_age = 0, ++m.note_visit;
    else note(m, s, NOTE_TOLD, Form(where), float(TOLD_MINE));
}

void menus_refuse(Menus &m, const Story &s, int told) {
    // Pressed again, it is said again and not once more.
    if (m.notes && m.note[0].kind == NOTE_TOLD) m.note[0].number = float(told), m.note_age = 0, ++m.note_visit;
    else note(m, s, NOTE_TOLD, 0, float(told));
}

void menus_heavy(Menus &m, const Story &s) { note(m, s, NOTE_HEAVY, 0, 0); }

bool menus_says_died(const Menus &m) { return m.notes && m.note[0].kind == NOTE_BACK; }

Choice menus_choice(Menus &m) {
    const Choice c = m.choice;
    m.choice = Choice::NOTHING;
    return c;
}

void menus_told(Menus &m, const Story &s, const story::Wanted &w) {
    using story::Do;
    const Form me = player_of(s);
    switch (w.what_to_do) {
    case Do::BOX: {
        if (!s.is(w.what, Kind::MESSAGE)) break;
        const story::Message &b = rows_of<story::Message>(s, story::MESSAGES)[s.index(w.what)];
        if (!b.box && !b.buttons && can_be_done(story::text(s.file, b.text))) note(m, s, NOTE_MESSAGE, w.what, w.number);
        break;
    }
    case Do::GOAL: {
        ++m.revision;
        const int now = int(w.seconds);
        if (!s.is(w.what, Kind::QUEST) || !(now & story::GOAL_SHOWN)) break;
        note(m, s, now & story::GOAL_DONE ? NOTE_GOAL_DONE : goals_shown(s, w.what) == 1 ? NOTE_TASK : NOTE_GOAL, w.what, w.number);
        break;
    }
    case Do::QUEST: {
        ++m.revision;
        const int flags = int(w.number);
        if (!s.is(w.what, Kind::QUEST) || !(flags & story::COMPLETED) || !goals_shown(s, w.what)) break;
        note(m, s, flags & story::FAILED ? NOTE_TASK_FAILED : NOTE_TASK_DONE, w.what, 0);
        break;
    }
    case Do::BELONGINGS:
        if (m.page == Page::BOOK || m.page == Page::CONTAINER) book_changed(m, s);
        else if (w.who == me && m.page != Page::TRADE && w.what && w.number != 0 && w.seconds == 0 && !(w.number < 0 && s.item(w.what) && s.item(w.what)->type == story::ITEM_AMMO)) note(m, s, w.number > 0 ? NOTE_GOT : NOTE_LOST, w.what, w.number);
        break;
    case Do::FULL:
        if (w.what == story::FULL_THINGS && (w.who == me || m.page == Page::CONTAINER)) menus_tell(m, s, TOLD_FULL);
        if (w.what == story::FULL_GROUND) menus_tell(m, s, TOLD_MUCH);
        break;
    case Do::GAINED: note(m, s, NOTE_LEARNED, 0, w.number); break;
    case Do::LEVEL: note(m, s, NOTE_LEVEL, 0, w.number); break;
    case Do::NOTE: note(m, s, NOTE_PAPER, w.what, 0); break;
    case Do::HABIT: note(m, s, NOTE_GOT, w.what, 1); break;
    case Do::USED: {
        if (w.who != me || !s.is(w.what, Kind::PLACED)) break;
        const story::Placed &p = rows_of<story::Placed>(s, story::PLACED)[s.index(w.what)];
        const uint16_t flags = s.placed_now(w.what).flags;
        const bool opens = p.type == story::PLACED_CONTAINER || (p.type == story::PLACED_PERSON && flags & story::DEAD);
        const story::Shut shut = opens || p.type == story::PLACED_DOOR || p.type == story::PLACED_ACTIVATOR ? s.shut(w.what) : story::Shut::OPEN;
        if (shut == story::Shut::PICK) {
            if (m.own == Page::NONE) menus_open(m, Page::LOCK, w.what);
        } else if (shut != story::Shut::OPEN) note(m, s, NOTE_LOCKED, w.what, float(shut));
        else if (opens && m.own == Page::NONE) menus_open(m, Page::CONTAINER, w.what);
        break;
    }
    default: break;
    }
}

void menus_title_saves(Menus &m, bool has_good, uint8_t best_pick) {
    m.title_has_save = has_good;
    m.title_save_pick = has_good ? best_pick : 0;
    if (m.page == Page::TITLE && has_good && !m.can_go_on && !m.title_touched && m.ask == ASK_NOTHING) {
        m.at[0] = 1;
    }
}

bool menus_step(Menus &m, Story &s, const Input &pad, float seconds) {
    constexpr int DECIDE = BUTTON_CROSS | BUTTON_START;
    Input in = pad;
    const Page was = m.page;
    m.since += seconds;
    if (!((in.held | in.pressed) & DECIDE)) m.up = true;
    const uint32_t heard = was == Page::TALK ? DECIDE | BUTTON_CIRCLE : DECIDE; // in a talk CIRCLE is heard as CROSS is (39.4)
    if (!menus_hears(m)) in.held &= uint16_t(~heard), in.pressed &= uint16_t(~heard);
    const uint32_t p = presses(m, in, seconds);
    if (m.refused > 0) m.refused -= seconds;
    if (m.card != play::CardNews::NOTHING && !card_works(m) && !card_page(m) && (m.card_left -= seconds) <= 0) m.card = play::CardNews::NOTHING;
    // Exactly one page gets the buttons of a frame: the one that was seen. One that has just come gets none.
    if (wanted(m, s) == was && !m.again) {
        const uint16_t tab = m.tab, at = m.at[0], side = m.side;
        switch (was) {
        case Page::NONE:
            if (s.state->menu) s.close_menu(); // one that nobody here knows
            notes_go_on(m, s, seconds);
            if (p & BUTTON_START) m.own = Page::PAUSE;
            else if (p & BUTTON_SELECT && s.state->player.held_controls & 2) note(m, s, NOTE_TOLD, 0, TOLD_NO_BOOK);
            else if (p & BUTTON_SELECT) m.own = Page::BOOK;
            break;
        case Page::TALK: talk_step(m, s, p); break;
        case Page::BOX: box_step(m, s, p); break;
        case Page::TITLE: title_step(m, s, p); break;
        case Page::PAUSE: pause_step(m, s, p); break;
        case Page::BOOK: case Page::CONTAINER: case Page::LEARN:
            scroll(m, p);
            book_step(m, s, p);
            break;
        case Page::RECIPES: recipes_step(m, s, p); break;
        case Page::TRADE: trade_step(m, s, p); break;
        case Page::LOCK: lock_step(m, s, p, in, seconds); break;
        case Page::HACK: hack_step(m, s, p, seconds); break;
        case Page::AIM: notes_go_on(m, s, seconds); break;
        case Page::REST: rest_page(m, p); break;
        case Page::ENDING:
            if (p & (BUTTON_CROSS | BUTTON_CIRCLE | BUTTON_START)) m.own = Page::NONE;
            break;
        default:
            scroll(m, p);
            make_step(m, s, p);
            break;
        }
        if (tab != m.tab || at != m.at[0] || side != m.side) m.scroll = 0; // another text
    }
    if (was == Page::CONTAINER && m.own != Page::CONTAINER) s.events_of(m.of, story::ON_CLOSE, player_of(s), player_of(s));
    const Page now = wanted(m, s);
    if (now != m.page || m.again) begin_page(m, s, now);
    return was != Page::NONE || now != Page::NONE;
}
