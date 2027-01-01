// The pages for the memory cards, over the pause and the title: what a save would replace, which one is loaded, whether a card is formatted; and
// what is wrong with a card, always with what to do about it.
#include "menu_inner.h"

namespace menu {

using play::CardNews;
using play::Found;

namespace {

int saves_listed(const Menus &m) { return m.card != CardNews::LISTED ? 0 : m.cards.count < play::CARDS * play::SAVES ? m.cards.count : play::CARDS * play::SAVES; }
int rows(const Menus &m) { return m.ask == ASK_LOAD && m.card == CardNews::LISTED ? saves_listed(m) + 1 : 2; }

struct Trouble {
    const char *what, *todo;
};
Trouble trouble(const Menus &m) {
    const bool loads = m.ask == ASK_LOAD && card_page(m);
    switch (m.card) {
    case CardNews::NO_CARD: return {"There is no memory card.", "Put one in and try again."};
    case CardNews::OTHER_CARD: return {"This is no PlayStation 2 memory card.", "Use one made for PlayStation 2."};
    case CardNews::NOT_FORMATTED:
        if (loads) return {"The memory card is not formatted.", "There is no save on it."};
        return {"The memory card cannot be read.", "Take it out and in again, or use another."};
    case CardNews::EMPTY: return {"The memory card is not formatted.", "Choose Save again to format it."};
    case CardNews::FULL: return {"The memory card is full.", ""}; // how much it takes is said below
    case CardNews::NO_SAVE: return {"There is no save of this game.", "Start a new game, or use another card."};
    case CardNews::GONE: return {"The memory card was taken out.", "Put it back in and try again."};
    case CardNews::NO_FORMAT: return {"The card cannot be formatted.", "Use another one."};
    case CardNews::DAMAGED: return {"The save on the card is damaged.", "It cannot be loaded."};
    case CardNews::OTHER_VERSION: return {"The save is from another version.", "Load it with the disc that made it."};
    default: return {loads ? "The save could not be read." : "The game could not be saved.", "Try again, or use another card."};
    }
}
void todo(const Menus &m, Words &w) {
    w.add(trouble(m).todo);
    if (m.card != CardNews::FULL) return;
    w.add("Make ");
    if (m.cards.need) w.number(float(m.cards.need)), w.add(" KB of");
    w.add(" room, or use another.");
}

const char *working(const Menus &m) {
    switch (m.card) {
    case CardNews::SAVING: return "Saving. Leave the card in.";
    case CardNews::FORMATTING: return "Formatting. Leave the card in.";
    case CardNews::LOADING: return "Loading.";
    default: return "Looking at the memory card.";
    }
}

void slot(Words &w, uint8_t card) { w.add("slot "), w.number(float(card + 1)); }

constexpr int WIDTH = 500, X = (UI_WIDTH - WIDTH) / 2, WIDE = WIDTH - 2 * INSIDE, ENTRY = 50;

// Two lines: who, and how far they are.
void draw_save(Pen &p, int y, const Found &f, const char *tag, uint32_t color, uint32_t rest = QUIET) {
    if (f.what != Found::GOOD) {
        p.write(X + INSIDE, y + 1, f.what == Found::OTHER ? "A save of another version" : "A damaged save", 250, rest);
        return p.right(X + WIDTH - INSIDE, y + 1, tag, 200, color);
    }
    char t[160];
    Words who(t, sizeof f.title.name + 1);
    for (uint32_t i = 0; i < sizeof f.title.name && f.title.name[i]; ++i) who.add(f.title.name[i]);
    p.write(X + INSIDE, y + 1, *t ? t : "No name yet", 270, CREAM);
    p.right(X + WIDTH - INSIDE, y + 1, tag, 180, color);
    Words w(t, sizeof t);
    w.add("Level "), w.number(float(f.title.level)), w.add(", ");
    const uint32_t minutes = f.title.seconds / 60;
    if (minutes >= 60) w.number(float(minutes / 60)), w.add(" h ");
    w.number(float(minutes % 60)), w.add(" min, "), w.add(place_name(p.s, f.title.place));
    p.write(X + INSIDE, y + 24, t, WIDE, rest);
}

} // namespace

const char *place_name(const Story &s, Form place) {
    const char *name = s.is(place, Kind::PLACE) ? s.name_of(place) : "";
    return *name ? name : "outdoors";
}

void card_begin(Menus &m) {
    if (m.card == CardNews::EMPTY) m.ask = ASK_FORMAT;
    if (m.card == CardNews::READY) m.ask = ASK_SAVE;
}

void card_open(Menus &m, Ask what) {
    asks(m, what);
    m.at[0] = 0;
    m.card = CardNews::LOOKING;
    m.cards = {};
    m.choice = what == ASK_SAVE ? Choice::SEE_CARD : Choice::SEE_SAVES;
}

bool card_step(Menus &m, uint32_t p) {
    if (card_works(m)) return true;
    const auto leaves = [&] { return m.card = CardNews::NOTHING, false; };
    if (p & BUTTON_CIRCLE) return leaves();
    move(m.at[0], rows(m), p);
    if (!(p & BUTTON_CROSS)) return true;
    const int at = m.at[0];
    if (m.ask == ASK_FORMAT) { // "no" stands first
        if (at == 0) return leaves();
        m.choice = Choice::FORMAT;
    } else if (at == rows(m) - 1) return leaves();
    else if (m.card == CardNews::READY) m.choice = Choice::SAVE;
    else if (m.card == CardNews::LISTED) m.choice = Choice::LOAD, m.pick = uint8_t(at);
    else card_open(m, Ask(m.ask)); // once more
    return true;
}

} // namespace menu

using namespace menu;

void menus_card(Menus &m, play::CardNews news, const play::CardView &cards) {
    using play::CardNews;
    m.card = news;
    m.card_left = CARD_SHOWN;
    m.cards = cards;
    const bool page = card_page(m), question = news == CardNews::READY || news == CardNews::EMPTY;
    if (page && news == CardNews::NOTHING) m.ask = ASK_NOTHING, m.at[0] = 2;
    else if (question && (m.own == Page::PAUSE || (m.own == Page::NONE && m.page == Page::NONE))) {
        if (m.own == Page::PAUSE) {
            asks(m, news == CardNews::READY ? ASK_SAVE : ASK_FORMAT);
            m.at[0] = 0;
        } else m.own = Page::PAUSE; // card_begin asks
    } else if (news == CardNews::READY || (news == CardNews::LISTED && !page)) m.card = CardNews::NOTHING; // nobody is there to see it
    else if (page && news == CardNews::SAVING) m.ask = ASK_NOTHING, m.at[0] = 2; // one may go on meanwhile
    else if (page && !card_works(m)) {
        asks(m, m.ask == ASK_FORMAT ? ASK_SAVE : Ask(m.ask));
        m.at[0] = 0;
    }
}

namespace menu {

void draw_cards(Pen &p) {
    const Menus &m = p.m;
    const bool works = card_works(m), wrong = play::card_wrong(m.card) && m.ask != ASK_FORMAT;
    const int listed = saves_listed(m), there = m.ask == ASK_SAVE && m.card == CardNews::READY ? (m.cards.count < play::SAVES ? m.cards.count : play::SAVES) : 0;
    char t[160];
    // What stands above the rows, broken into lines.
    const Menus::Long &text = p.text(20, uint32_t(m.card) | uint32_t(m.ask) << 8 | uint32_t(m.cards.card) << 16 | uint32_t(there) << 24, WIDE, [&](Words &w) {
        if (works) return w.add(working(m));
        if (wrong) return w.add(trouble(m).what), w.add(' '), todo(m, w);
        if (m.ask == ASK_FORMAT) {
            w.add("The memory card in "), slot(w, m.cards.card), w.add(" is not formatted, and no files were found on it. Nothing can be saved until it is formatted.\n");
            return w.add("Formatting erases everything on the card, for good.");
        }
        if (m.ask == ASK_LOAD) return w.add(m.own == Page::TITLE ? "Which one?" : "What was not saved is lost.");
        w.add("Memory card in "), slot(w, m.cards.card), w.add(". ");
        w.add(there == play::SAVES ? "It keeps two saves. A new one replaces the older." : there ? "The new save goes beside the one that is there." : "There is no save of this game on it yet.");
    });
    const int lines = text.lines < 8 ? text.lines : 8, choices = works ? 0 : m.card == CardNews::LISTED && m.ask == ASK_LOAD ? 1 : 2;
    const int high = 44 + lines * TEXT_ROW + 10 + (listed + there) * ENTRY + (listed + there ? 6 : 0) + choices * 30 + 36, top = (UI_HEIGHT - high) / 2;
    p.panel(X, top, WIDTH, high);
    p.write(p.large, X + INSIDE, top + 7, m.ask == ASK_FORMAT ? "Format this card?" : m.ask == ASK_LOAD ? "Load" : "Save", WIDE, CREAM);
    int y = top + 44;
    p.lines(text, X + INSIDE, y, WIDE, 0, lines, wrong ? HURT : CREAM);
    y += lines * TEXT_ROW + 10;
    for (int i = 0; i < there; ++i, y += ENTRY) {
        const Found &f = m.cards.found[i];
        const bool goes = f.slot == m.cards.slot;
        draw_save(p, y, f, goes ? "is replaced" : "stays", goes ? HURT : QUIET);
    }
    for (int i = 0; i < listed; ++i, y += ENTRY) {
        const Found &f = m.cards.found[i];
        if (i == m.at[0]) p.selected(X + 6, y - 1, WIDTH - 12, ENTRY - 2);
        Words w(t, sizeof t);
        if (!i) w.add("newest, ");
        slot(w, f.card);
        char tag[32];
        for (uint32_t k = 0; k < sizeof tag; ++k) tag[k] = t[k];
        const uint32_t color = i == m.at[0] ? CREAM : QUIET; // over the bar
        draw_save(p, y, f, tag, color, color);
    }
    if (listed + there) y += 6;
    if (choices) {
        static const char *const SAVES[] = {"Save", "Back"}, *const FORMATS[] = {"No, leave it as it is", "Yes, erase and format it"}, *const AGAIN[] = {"Try again", "Back"};
        const char *const *names = m.ask == ASK_FORMAT ? FORMATS : m.card == CardNews::READY && m.ask == ASK_SAVE ? SAVES : AGAIN;
        draw_rows(p, X + 6, y, WIDTH - 12, choices == 1 ? AGAIN + 1 : names, choices, m.at[0] - listed, 0);
        const Pen::Hint h[] = {{BUTTON_CROSS, "choose", !menus_hears(m)}, {BUTTON_CIRCLE, "back", false}};
        p.hints(X + INSIDE, top + high - 30, h, 2);
    }
}

void draw_card(Pen &p) {
    const Menus &m = p.m;
    // Over the page of the options at the title there is no room for the word: the page fills the title, and on the title the word stands at 330 (49.1).
    if (m.card == CardNews::NOTHING || m.card == CardNews::LOADED || m.card == CardNews::LISTED || m.card == CardNews::READY || card_page(m)) return;
    if (m.page == Page::TITLE && m.ask == ASK_OPTIONS) return;
    const bool wrong = play::card_wrong(m.card), tells = wrong && m.page == Page::NONE; // elsewhere is no room
    const char *what = wrong ? trouble(m).what : card_works(m) ? working(m) : "Saved.";
    // Beside the notes it is narrow, and broken into lines here: the one text that is broken for a page belongs to the note.
    constexpr int EDGE = 12, LINES = 5;
    const int most = m.page == Page::NONE ? RIGHT - 372 - 2 * EDGE : 306;
    char t[160];
    Words w(t, sizeof t);
    w.add(what);
    const int first = w.n; // so many letters say what is wrong
    if (tells) w.add(' '), todo(m, w);
    const char *line[LINES];
    int lines = 0, wide = 0;
    for (char *at = t; *at && lines < LINES; ++lines) {
        char *end = at, *last = nullptr;
        for (;; ++end) {
            if (*end && *end != ' ' && end - t != first) continue;
            const char here = *end;
            *end = 0;
            const bool fits = text_width(p.small, at) <= most;
            *end = here;
            if (fits) last = end;
            if (!fits || !here || end - t == first) break;
        }
        if (last) end = last;
        line[lines] = at;
        at = *end ? end + 1 : end;
        *end = 0;
        const int n = text_width(p.small, line[lines]);
        if (n > wide) wide = n;
    }
    if (wide > most) wide = most;
    const int Y = m.page == Page::TITLE ? 330 : TOP + 38;
    p.plain(RIGHT - wide - 2 * EDGE, Y, wide + 2 * EDGE, 3 + lines * TEXT_ROW, DARK);
    for (int i = 0; i < lines; ++i) p.right(WORDS_RIGHT, Y + 1 + i * TEXT_ROW, line[i], wide + 2, wrong && line[i] - t < first ? HURT : CREAM);
}

} // namespace menu
