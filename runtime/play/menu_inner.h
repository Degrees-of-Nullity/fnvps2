// What the files of the menus share. Nobody else includes this.
#pragma once
#include "menu.h"

namespace menu {
struct Pen;
using story::Form;
using story::Kind;
using story::Story;

constexpr int DIRECTIONS = BUTTON_UP | BUTTON_DOWN | BUTTON_LEFT | BUTTON_RIGHT;

inline Form player_of(const Story &s) { return story::table<Form>(s.file, story::KNOWN)[story::PLAYER]; }
template <class T> const T *rows_of(const Story &s, story::Table t) { return story::table<T>(s.file, t); }
inline uint32_t count_of(const Story &s, story::Table t) { return story::count(s.file, t); }
int whole(float v, int low, int high); // also for what is no number

// --- texts put together ---
struct Words {
    char *to;
    uint32_t size, n = 0;
    bool cut = false;
    Words(char *where, uint32_t bytes) : to(where), size(bytes) { to[0] = 0; }
    void add(char c);
    void add(const char *text);
    void number(float v, int decimals = 0);
};
// A text of the story: numbers for %.0f and the like, our buttons for the names of controls in it.
const char *sneak_word(int sneak);
const char *walks_word(int walks); // 37.3: 1 walking, 2 running again
// What a page of the story that lists the buttons (eight names or more) says of ours after its own words: R3, and the cross under L1.
void buttons_more(Words &w, const char *text, const char *aim_name = nullptr);
const char *told_word(int told); // Told
const char *limb_name(int value);
const char *limb_does(int value, bool armed = true); // broken; of somebody without a weapon the arms do something else; null: nothing
bool can_be_done(const char *text); // says something, and names no control that is not there
void expand(Words &w, const char *text, const float *values = nullptr, int values_count = 0);
const char *value_name(const Story &s, int value, bool brief = false);
const char *value_text(const Story &s, int value);
const char *use_here(int value);                        // what an attribute or a skill changes in our rules, in our words
const char *use_here(const Story &s, story::Form perk);
const char *our_text(const Story &s, Form message);     // in place of the story's; null: that one stays
void money_text(Words &w, const Story &s, int n);       // "18 caps"
void weight_text(Words &w, float weight);
Form ammo_of(const Story &s, Form weapon);              // the kind to name; 0: it takes none
bool is_worn(const Story &s, Form item);                // the player wears it or has it in hand

// --- what a page does ---
void put(Menus &m, uint16_t what, bool chosen = false); // into the list
void move(uint16_t &at, int count, uint32_t p);          // up and down; from one end to the other
void make_begin(Menus &m, Story &s);                     // making a character
void make_step(Menus &m, Story &s, uint32_t p);
void book_begin(Menus &m, const Story &s);               // book, container, learning
void book_step(Menus &m, Story &s, uint32_t p);
void book_changed(Menus &m, const Story &s);             // belongings came or went
void list_items(Menus &m, const Story &s, Form who, Form seller = 0); // into the list, by kind and name, each once; only what `seller` would sell
void recipes_begin(Menus &m, Story &s);                  // what can be made here
void recipes_step(Menus &m, Story &s, uint32_t p);
void trade_begin(Menus &m, Story &s);                    // with whom the story says
void trade_step(Menus &m, Story &s, uint32_t p);
void lock_begin(Menus &m, Story &s);                     // picking `m.of`
void lock_step(Menus &m, Story &s, uint32_t p, const Input &in, float seconds);
void hack_begin(Menus &m, Story &s);                     // hacking terminal `m.of`
void hack_step(Menus &m, Story &s, uint32_t p, float seconds);
const char *hack_word(const Menus::Hack &h, int i, uint8_t &len);
void rest_begin(Menus &m);                               // sleeping and waiting
void rest_page(Menus &m, uint32_t p);
constexpr float REFUSED = 3.0f;
enum Why : uint8_t { NO_LETTER, NAME_FULL, SPACE_FIRST, MOST, LEAST, STAYS, NO_POINTS, POINTS_LEFT, TOO_FEW, TOO_MANY, NO_PERK, AS_IT_WAS, PLACES_TAKEN };
void why(const Menus &m, Words &w);                      // while `refused`: the next step, in making a character
void asks(Menus &m, Ask what);                           // the page itself asks, or is there again: it hears as one that has just come
constexpr int NAME_LETTERS = 20;
constexpr int KEYS_ACROSS = 10, KEYS_DOWN = 5;           // of letters; below them one row of KEY_WORDS
constexpr int KEY_WORDS = 4;
char key_letter(const Menus &m, int across, int down);
int name_length(const Menus &m);
bool name_good(const Menus &m);
int points_left(const Menus &m);                         // attributes; LEARN: of the levels
int chosen_count(const Menus &m);
enum Tab : uint8_t { TAB_ME, TAB_BAG, TAB_TASKS, TAB_NOTES, TAB_LIMBS, TAB_MAP };
bool has_map(const Story &s); // true when the story includes a playable exterior region on this disc
inline int tabs(const Story &s) { return 4 + (s.aims ? 1 : 0) + (has_map(s) ? 1 : 0); } // without extra tables nothing shifts
inline int tab_kind(const Story &s, int i) { return i < 4 ? i : (s.aims && i == 4) ? TAB_LIMBS : TAB_MAP; }
inline bool is_map_tab(const Menus &m, const Story &s) { return m.page == Page::BOOK && tab_kind(s, m.tab) == TAB_MAP; }

// --- talk: which response, which answers ---
inline uint32_t response_id(const story::Talk &k) { return k.line | uint32_t(k.response) << 16 | uint32_t(k.said) << 24; }
inline uint32_t answers_id(const story::Talk &k) { return k.line | uint32_t(0x80 | k.answers) << 16 | uint32_t(k.said) << 24; }

// --- pause and title ---
constexpr int PAUSE_ROWS = 5, OPTION_ROWS = 12, TITLE_ROWS = 4; // title: New game, Continue, Load, Options (49.1)
constexpr float CARD_SHOWN = 6.0f;
inline bool card_works(const Menus &m) { return play::card_works(m.card); }
inline bool card_page(const Menus &m) { return (m.own == Page::PAUSE || m.own == Page::TITLE) && (m.ask == ASK_SAVE || m.ask == ASK_LOAD || m.ask == ASK_FORMAT); }
void card_begin(Menus &m);              // the pause opens: something may be asked already
void card_open(Menus &m, Ask what);     // ASK_SAVE, ASK_LOAD: and looks at the cards
bool card_step(Menus &m, uint32_t p);   // false: back to the page below
void draw_cards(Pen &p);                // the page
void draw_card(Pen &p);                 // a word of it in every other one
void draw_rows(Pen &p, int x, int y, int width, const char *const *names, int count, int at, uint32_t off, int step = 30);
const char *place_name(const Story &s, Form place); // also outdoors, where no square has one

// --- notes ---
enum NoteKind : uint8_t { NOTE_TASK, NOTE_GOAL, NOTE_GOAL_DONE, NOTE_TASK_DONE, NOTE_TASK_FAILED, NOTE_GOT, NOTE_LOST, NOTE_MESSAGE, NOTE_LEARNED, NOTE_LEVEL, NOTE_PAPER, NOTE_LOCKED, NOTE_BACK, NOTE_MORE, NOTE_TOLD, NOTE_HEAVY }; // number of NOTE_TOLD: a Told
float note_seconds(const Menus &m, const Story &s);
int note_rank(const MenuNote &n, const Story &s); // 0: what to do next; the higher, the later it is said
int notes_together(const Menus &m); // how many of the first ones are shown as one: all that was picked up

// --- drawing ---
constexpr uint32_t rgba(uint32_t r, uint32_t g, uint32_t b, uint32_t a) { return r | g << 8 | b << 16 | a << 24; }
// Colours by what they are for: the style says what they look like (Pen::color). An alpha above 0x80 marks them.
constexpr uint32_t by_style(StyleColor c) { return 0xff000000 | c; }
constexpr uint32_t CREAM = by_style(STYLE_TEXT), QUIET = by_style(STYLE_SECOND), FAINT = by_style(STYLE_LOW), HURT = by_style(STYLE_WRONG), TEAL = by_style(STYLE_GOOD),
                   CLAY = by_style(STYLE_ACCENT), LINE = by_style(STYLE_RULE), DARK = by_style(STYLE_PAGE), WARM = by_style(STYLE_PLATE), DARKER = by_style(STYLE_DEEP);
// Words lie in the middle 85% of the picture, everything else but what covers all of it in the middle 90%.
constexpr int LEFT = 38, RIGHT = 602, TOP = 28, BOTTOM = 418;
constexpr int WORDS_LEFT = 48, WORDS_RIGHT = 592, WORDS_TOP = 34, WORDS_BOTTOM = 414;
constexpr int ROW = 22, TEXT_ROW = 23, INSIDE = 16; // from one line of a list, of a text to the next; from a panel's edge to its letters

void draw_lock(Pen &p);
void draw_hack(Pen &p);
void draw_thing(Pen &p, Form f, bool trading = false, bool mine = false); // trading: its price is in the list already
constexpr int THINGS_SHOWN = 9, THING_TOP = 74 + 26 + THINGS_SHOWN * ROW + 6; // of a chest and a trade: rows of a list, and what is below
constexpr uint16_t ONLY_R1 = BUTTON_R1 | BUTTON_R3, ONLY_R2 = BUTTON_R2 | BUTTON_R3; // the sign of that one alone; for a page's turning L1 stands beside it
struct Pen {
    const Menus &m;
    const Story &s;
    const StyleHeader &style;
    Quads &q;
    const Letters small = style_small(&style), large = style_large(&style);
    struct Box { int x, y, width, height; } bar_at = {}; // the last bar of what is selected: letters on it have another colour
    uint32_t about = 0; // the number of what the page describes: its picture stands above the next heading and what follows it
    int tallest = 110;  // at most so high
    int lower = 0;      // by so much that heading made room

    uint32_t color(uint32_t c) const { return c >> 24 <= 0x80 ? c : style_color(&style, c & 0xff); }
    // A plate as high as a line in the colour of what is chosen is a bar of what is selected, too.
    void plain(int x, int y, int width, int height, uint32_t c) {
        if (c == CLAY && height >= 20) return selected(x, y, width, height);
        const Box &b = bar_at; // on that bar everything is dark, as the letters are
        if (c >> 24 > 0x80 && x >= b.x && x + width <= b.x + b.width && y >= b.y && y + height <= b.y + b.height) c = by_style(c == LINE || c == FAINT || c == QUIET ? STYLE_ON_SECOND : STYLE_ON);
        quad_plain(q, x, y, width, height, color(c));
    }
    void part(StylePart which, int x, int y, uint32_t c, int width = 0, int height = 0); // a piece of the sheet; stretched if a size is given
    static uint32_t number_of(const Story &s, Form f) { return f ? s.forms[f].id : 0; }
    // The picture of a form's number or of STYLE_VALUE and a value's, as large as it fits and in the middle. False: there is none, or
    // another one is shown already.
    bool picture(uint32_t of, int x, int y, int width, int height, uint32_t c = CREAM);
    bool has_picture(uint32_t of) const;
    void about_form(Form f) { about = number_of(s, f); }
    // One line of at most `width` pixels, cut with an ellipsis where it is longer or where the list of quads is nearly full. Returns its end.
    int write(const Letters &l, int x, int y, const char *text, int width, uint32_t color, uint32_t length = WHOLE_TEXT, bool goes_on = false);
    int write(int x, int y, const char *text, int width, uint32_t color) { return write(small, x, y, text, width, color); }
    // The name of what is described, large if it has room so, below the picture of `about`.
    void heading(int x, int y, const char *text, int width, uint32_t length = WHOLE_TEXT);
    void right(int x, int y, const char *text, int width, uint32_t color); // ends at x
    void middle(const Letters &l, int x, int y, const char *text, int width, uint32_t color); // x: its middle
    void number(int x, int y, float v, uint32_t color);                    // ends at x
    void panel(int x, int y, int width, int height, uint32_t color = DARK);
    void shade(int x, int y, int width, int height, bool from_left);       // behind what is read while walking
    void page(const char *title, const char *right_text);                  // a panel over the whole picture
    void selected(int x, int y, int width, int height);
    void bar(int x, int y, int width, int height, float part, uint32_t color);
    void more_bar(int x, int y, int height, int first, int shown, int all); // where one is in something longer than its place
    void arrow(int x, int y, bool down, uint32_t color);
    void sign(int x, int y, int way, uint32_t color);
    struct Hint { uint16_t button; const char *text; bool off; };
    void hints(int x, int y, const Hint *h, int n);                        // off: not possible now
    int button(int x, int y, uint32_t which);
    int key(int x, int y, const char *word);                               // a sign with a word on it; returns its end
    // The long text of the page, renewed if `key` differs: `make` writes it.
    template <class Make> const Menus::Long &text(uint32_t a, uint32_t b, int width, Make make) {
        Menus::Long &t = m.text;
        const uint32_t first = a | uint32_t(m.visit) << 16;
        if (t.key[0] == first && t.key[1] == b) return t;
        t.key[0] = first, t.key[1] = b;
        Words w(t.text, MENU_TEXT);
        make(w);
        broken(w.cut, width);
        return t;
    }
    void broken(bool cut, int width);
    void lines(const Menus::Long &t, int x, int y, int width, int from, int rows, uint32_t color);
    void long_text(const Menus::Long &t, int x, int y, int width, int rows, uint32_t color); // scrolls
    // A list of `count` rows, of which `visible` have room; `row` gets number, y and whether it is selected.
    // Returns the y of the selected one.
    template <class Row> int list(int x, int y, int width, int count, int at, int visible, Row row) {
        int top = at - visible / 2;
        if (top > count - visible) top = count - visible;
        if (top < 0) top = 0;
        const int inner = count > visible ? width - 12 : width;
        for (int i = top; i < count && i < top + visible; ++i, y += ROW) {
            if (i == at) selected(x, y, inner, ROW);
            row(i, y, i == at, inner);
        }
        if (count > visible) more_bar(x + width - 5, y - visible * ROW, visible * ROW, top, visible, count);
        return y - ((count < visible ? count : visible) - (at - top)) * ROW;
    }
};
void draw_make(Pen &p);
void draw_aim(Pen &p, const Hud &hud);
void draw_book(Pen &p, const Hud &hud);
void draw_map(Pen &p, const Hud &hud);
void draw_container(Pen &p);
void draw_learn(Pen &p);
void draw_recipes(Pen &p);
void draw_trade(Pen &p);
void draw_rest(Pen &p);
} // namespace menu
