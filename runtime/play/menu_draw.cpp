// How the menus look: panels of clay and dark, letters. What it looks like is in the style file; docs/interface.md says why it stands where it does.
#include "menu_inner.h"

#include <math.h>
#include <string.h>

using namespace menu;

namespace menu {

constexpr char ELLIPSIS = '\x85';
constexpr uint32_t SPARE = 48; // quads kept back, so that a text for which there is no room can still say so

// --- letters ---

int Pen::write(const Letters &letters, int x, int y, const char *text, int width, uint32_t c, uint32_t length, bool goes_on) {
    Letters l = letters;
    const Box &b = bar_at;
    if (x >= b.x && x < b.x + b.width && y + 11 >= b.y && y + 11 < b.y + b.height) { // on the bar: dark, and no edge
        c = by_style(c == QUIET || c == FAINT || c == LINE ? STYLE_ON_SECOND : STYLE_ON);
        l.texture = SHEET_FLAT;
    } else if (c == by_style(STYLE_KEY_TEXT)) l.texture = SHEET_FLAT;
    c = color(c);
    uint32_t n = 0;
    while (n < length && text[n]) ++n;
    const uint32_t room = q.count + SPARE < MAX_QUADS ? MAX_QUADS - SPARE - q.count : 0;
    if (!goes_on && n <= room && text_width(l, text, n) <= width) return text_write(q, l, x, y, text, n, c);
    const int dots = width - text_width(l, &ELLIPSIS, 1);
    uint32_t fits = 0;
    for (int at = 0; fits < n && fits < room; ++fits) {
        at += text_width(l, text + fits, 1);
        if (at > dots) break;
    }
    // Cut between words when there is one, unless a single word (with optional leading spaces) fills the line.
    if (fits < n && fits < room && text[fits] != ' ') {
        uint32_t word = fits;
        while (word && text[word - 1] != ' ' && text[word - 1] != '-') --word;
        uint32_t lead = 0;
        while (lead < word && text[lead] == ' ') ++lead;
        if (word > lead) fits = word;
    }
    while (fits && (text[fits - 1] == ' ' || text[fits - 1] == ':')) --fits;
    return text_write(q, l, text_write(q, l, x, y, text, fits, c), y, &ELLIPSIS, 1, c);
}
void Pen::heading(int x, int y, const char *text, int width, uint32_t length) {
    lower = about && picture(about, x, y, width, tallest) ? tallest + 8 : 0;
    y += lower;
    const bool fits = text_width(large, text, length) <= width;
    write(fits ? large : small, x, fits ? y - 6 : y, text, width, CREAM, length);
}
void Pen::right(int x, int y, const char *text, int width, uint32_t color) {
    const int wide = text_width(small, text);
    write(small, x - (wide < width ? wide : width), y, text, width, color);
}
void Pen::middle(const Letters &l, int x, int y, const char *text, int width, uint32_t color) {
    const int wide = text_width(l, text);
    write(l, x - (wide < width ? wide : width) / 2, y, text, width, color);
}
void Pen::number(int x, int y, float v, uint32_t color) {
    char t[16];
    Words w(t, sizeof t);
    w.number(v);
    right(x, y, t, 100, color);
}

void Pen::broken(bool cut, int width) {
    Menus::Long &t = m.text;
    ++m.breaks;
    const uint32_t n = text_break(small, t.text, width, t.line, MENU_LINES);
    t.lines = uint16_t(n < MENU_LINES ? n : MENU_LINES);
    t.cut = cut || n > MENU_LINES;
    t.shown = t.lines;
}
void Pen::lines(const Menus::Long &t, int x, int y, int width, int from, int rows, uint32_t color) {
    for (int i = from; i < t.lines && i < from + rows; ++i, y += TEXT_ROW) {
        const Line &l = t.line[i];
        uint32_t c = color;
        // A goal begins with a sign: 1 is open, 2 is done (menu_book.cpp).
        for (uint32_t k = l.start + 1; k-- > 0;) {
            if (t.text[k] != '\1' && t.text[k] != '\2') continue;
            if (k == l.start) plain(x, y + 9, 5, 5, t.text[k] == '\1' ? CLAY : FAINT);
            if (t.text[k] == '\2') c = FAINT;
            break;
        }
        write(small, x, y, t.text + l.start, width, c, l.length, t.cut && i == t.lines - 1);
    }
}
void Pen::long_text(const Menus::Long &t, int x, int y, int width, int rows, uint32_t color) {
    y += lower;
    rows -= (lower + TEXT_ROW - 1) / TEXT_ROW;
    m.text.shown = uint16_t(rows);
    int from = m.scroll;
    if (from > t.lines - rows) from = t.lines - rows;
    if (from < 0) from = 0;
    lines(t, x, y, width - 10, from, rows, color);
    if (t.lines > rows) more_bar(x + width - 4, y + 3, rows * TEXT_ROW - 6, from, rows, t.lines);
}

// --- shapes ---

void Pen::part(StylePart which, int x, int y, uint32_t c, int width, int height) {
    const StylePiece &p = style_piece(&style, which);
    quad_add(q, {int16_t(x), int16_t(y), int16_t(width), int16_t(height), p.x, p.y, p.width, p.height, color(c), SHEET});
}
bool Pen::has_picture(uint32_t of) const {
    const uint8_t *texels;
    return of && style_picture(&style, of, texels);
}
bool Pen::picture(uint32_t of, int x, int y, int width, int height, uint32_t c) {
    const uint8_t *texels = nullptr;
    const StylePicture *p = of ? style_picture(&style, of, texels) : nullptr;
    if (!p || (q.picture && q.picture != texels)) return false;
    int wide = width, high = width * p->height / p->width;
    if (high > height) wide = height * p->width / p->height, high = height;
    if (wide < 2) wide = 2;
    if (high < 2) high = 2;
    q.picture = texels;
    quad_add(q, {int16_t(x + (width - wide) / 2), int16_t(y + (height - high) / 2), int16_t(wide), int16_t(high), 0, 0, uint16_t(PICTURE_WIDTH), uint16_t(PICTURE_HEIGHT), color(c), SHEET_PICTURE});
    return true;
}

void Pen::panel(int x, int y, int width, int height, uint32_t color) {
    plain(x, y, width, height, color);
    plain(x, y, width, 2, CLAY);
    plain(x, y + height - 2, width, 2, CLAY);
}
void Pen::shade(int x, int y, int width, int height, bool from_left) {
    part(from_left ? PART_SHADE_RIGHT : PART_SHADE_LEFT, x, y, by_style(STYLE_SHADE), width, height);
}
void Pen::page(const char *title, const char *right_text) {
    plain(0, 0, UI_WIDTH, UI_HEIGHT, DARK);
    write(large, LEFT + INSIDE, TOP + 6, title, 330, CREAM);
    if (*right_text) right(RIGHT - INSIDE, TOP + 14, right_text, 200, QUIET);
    plain(LEFT + 8, TOP + 41, RIGHT - LEFT - 16, 2, CLAY);
    plain(LEFT + 8, BOTTOM - 32, RIGHT - LEFT - 16, 2, CLAY);
}
void Pen::selected(int x, int y, int width, int height) {
    bar_at = {x, y, width, height};
    const uint32_t full = color(by_style(STYLE_CHOSEN));
    quad_plain(q, x, y, width, height, (full & 0xffffff) | (full >> 24) * 3 / 4 << 24);
    part(PART_FADES_RIGHT, x, y, by_style(STYLE_CHOSEN), width, height);
}
void Pen::bar(int x, int y, int width, int height, float part, uint32_t color) {
    plain(x, y, width, height, LINE);
    const int full = whole(part * float(width) + 0.5f, 0, width);
    if (full) plain(x, y, full > 1 ? full : 2, height, color); // one dot alone flickers
}
void Pen::more_bar(int x, int y, int height, int first, int shown, int all) {
    plain(x, y, 4, height, LINE);
    int part = all > 0 ? height * shown / all : height;
    if (part < 8) part = 8;
    const int hidden = all - shown;
    plain(x, y + (height - part) * (first < hidden ? first : hidden) / (hidden > 0 ? hidden : 1), 4, part, CLAY);
}
void Pen::arrow(int x, int y, bool down, uint32_t color) {
    for (int i = 0; i < 4; ++i) plain(x - 8 + i * 2, y + (down ? i : 3 - i) * 2, 16 - i * 4, 2, color);
}

// The one sign that counts, on a dark edge: its point down on `y` (way 0), or to the left (-1) or right (1) of the picture at `x`, above `y`.
void Pen::sign(int x, int y, int way, uint32_t c) {
    constexpr int ROWS = 6;
    for (int edge = 1; edge >= 0; --edge) {
        for (int i = -edge; i < ROWS + edge; ++i) { // from the point on
            const int half = 2 * whole(float(i), 0, ROWS - 1) + 2 + 2 * edge, side = half / 2 + 1;
            if (way == 0) plain(x - half, y - 2 - 2 * i, 2 * half, 2, edge ? DARK : c);
            else plain(way < 0 ? x + 2 * i : x - 2 - 2 * i, y - 7 - side, 2, 2 * side, edge ? DARK : c);
        }
    }
}

int Pen::button(int x, int y, uint32_t which) {
    static constexpr struct { uint32_t button; StylePart part; StyleColor color; } SIGNS[] = {
        {BUTTON_CROSS, PART_CROSS, STYLE_CROSS}, {BUTTON_CIRCLE, PART_CIRCLE, STYLE_CIRCLE}, {BUTTON_SQUARE, PART_SQUARE, STYLE_SQUARE}, {BUTTON_TRIANGLE, PART_TRIANGLE, STYLE_TRIANGLE}};
    for (const auto &sign : SIGNS) {
        if (sign.button != which) continue;
        part(sign.part, x, y + 1, by_style(sign.color));
        return x + 20;
    }
    if (which == BUTTON_UP) {
        arrow(x + 8, y + 2, false, by_style(STYLE_KEY));
        arrow(x + 8, y + 13, true, by_style(STYLE_KEY));
        return x + 16;
    }
    if (which == BUTTON_R1 || which == BUTTON_R2) x = key(x, y, which == BUTTON_R1 ? "L1" : "L2") + 3;
    return key(x, y, which == BUTTON_START ? "START" : which == BUTTON_SELECT ? "SELECT" : which == BUTTON_R1 || which == ONLY_R1 ? "R1" : which == BUTTON_R2 || which == ONLY_R2 ? "R2" : which == BUTTON_L2 ? "L2" : which == BUTTON_LEFT ? "\x8b \x9b" : "");
}
int Pen::key(int x, int y, const char *word) {
    const int wide = text_width(small, word) + 10;
    plain(x + 2, y + 1, wide - 4, 21, by_style(STYLE_KEY));
    plain(x, y + 3, wide, 17, by_style(STYLE_KEY));
    write(x + 5, y, word, wide, by_style(STYLE_KEY_TEXT));
    return x + wide;
}
void Pen::hints(int x, int y, const Hint *h, int n) {
    for (int i = 0; i < n; ++i) {
        x = button(x, y, h[i].button) + 5;
        x = write(x, y, h[i].text, WORDS_RIGHT - x > 0 ? WORDS_RIGHT - x : 0, h[i].off ? FAINT : CREAM) + 14;
    }
}

// --- answers and the buttons of a box: each broken into lines, the chosen one marked ---

namespace {

template <class Text> int choice_rows(Pen &p, uint32_t key, int count, int width, Text text) {
    Menus::Choices &c = p.m.choices;
    if (c.key != key) {
        c.key = key;
        for (int i = 0; i < count; ++i) {
            ++p.m.breaks;
            c.lines[i] = uint8_t(whole(float(text_break(p.small, text(i), width, c.line[i], CHOICE_LINES)), 0, 200));
        }
    }
    int rows = 0;
    for (int i = 0; i < count; ++i) rows += c.lines[i] == 0 ? 1 : c.lines[i] < CHOICE_LINES ? c.lines[i] : CHOICE_LINES;
    return rows;
}

template <class Text, class Dark> void draw_choices(Pen &p, int count, int at, int x, int y, int width, int visible, Text text, Dark dark, bool answers = false) {
    const Menus::Choices &c = p.m.choices;
    const auto rows = [&](int i) { return c.lines[i] == 0 ? 1 : c.lines[i] < CHOICE_LINES ? int(c.lines[i]) : int(CHOICE_LINES); };
    int above = 0, all = 0;
    for (int i = 0; i < count; ++i) {
        if (i < at) above += rows(i);
        all += rows(i);
    }
    int from = above - (visible - rows(at)) / 2; // the chosen one in the middle, and whole
    if (from > all - visible) from = all - visible;
    if (from < 0) from = 0;
    const int inner = all > visible ? width - 12 : width, pad = answers ? 28 : 14;
    for (int i = 0, row = 0; i < count; row += rows(i), ++i) {
        const char *t = text(i);
        const bool here = i == at;
        for (int k = 0; k < rows(i); ++k) {
            const int place = row + k - from;
            if (place < 0 || place >= visible) continue;
            const int top = y + place * ROW;
            if (here) p.selected(x, top, inner, ROW);
            const uint32_t color = dark(i) ? (here ? QUIET : FAINT) : CREAM;
            if (answers && k == 0) p.plain(x + 14, top + 9, here ? 8 : 4, 4, here ? CREAM : dark(i) ? FAINT : CLAY);
            if (k < c.lines[i]) p.write(p.small, x + pad, top, t + c.line[i][k].start, width - pad - 12, color, c.line[i][k].length, k == CHOICE_LINES - 1 && c.lines[i] > CHOICE_LINES);
            else p.write(x + pad, top, "(silence)", width - pad - 12, FAINT);
        }
    }
    if (all > visible) p.more_bar(x + width - 5, y, visible * ROW, from, visible, all);
}

// Whether the player can hear what the response says.
bool spoken(const Story &s, Form who, const story::Line &l, int response) {
    const story::Response &r = rows_of<story::Response>(s, story::RESPONSES)[l.first_response + response];
    const Form base = s.base_of(who), voice = s.is(base, Kind::PERSON) ? rows_of<story::Person>(s, story::PERSONS)[s.index(base)].voice : Form(0);
    const story::Voiced *v = rows_of<story::Voiced>(s, story::VOICED) + r.first_voice;
    for (int i = 0; i < r.voices; ++i)
        if ((v[i].voice == voice || !v[i].voice) && v[i].clip != story::NO_CLIP) return true;
    return false;
}
const char *said_text(const Pen &p, Form who, uint16_t line, int response) {
    const story::Line &l = rows_of<story::Line>(p.s, story::LINES)[line];
    if (response >= l.responses || (!p.m.options.subtitles && spoken(p.s, who, l, response))) return "";
    return story::text(p.s.file, rows_of<story::Response>(p.s, story::RESPONSES)[l.first_response + response].text);
}

void draw_talk(Pen &p) {
    const Menus &m = p.m;
    const story::Talk &k = p.s.state->talk;
    if (!k.who) return;
    constexpr int INNER = WORDS_RIGHT - WORDS_LEFT, BAR = 14, HEAD = 34, SIGN = 25, NAMED = 380; // a plate over the whole width, below the face; room for a sign, and for a name
    // `keys`: where the row of keys begins, so that the name keeps clear of it. While a refusal is shown, the name gives way to why (39.4).
    const auto plate = [&](int high, int keys) {
        const int top = WORDS_BOTTOM - HEAD - high, room = keys - WORDS_LEFT - 12;
        p.plain(0, top, UI_WIDTH, UI_HEIGHT - top, DARK), p.plain(0, top, UI_WIDTH, 2, CLAY);
        const bool why = m.refused > 0;
        const char *name = *p.s.name_of(k.who) ? p.s.name_of(k.who) : "Somebody";
        p.write(WORDS_LEFT, top + 8, why ? told_word(TOLD_NO_WAY_OUT) : name, why ? room : room < NAMED ? room : NAMED, why ? HURT : QUIET);
        return top + HEAD;
    };
    if (k.speaking == 0 && k.answers) {
        const bool fresh = !m.choosing || m.said != answers_id(k);
        const int shown_at = fresh ? 0 : (m.at[0] < k.answers ? m.at[0] : 0);
        const uint32_t ans_key = (uint32_t(m.visit) << 16 | uint32_t(uint16_t(m.revision + (fresh ? 1u : 0u)))) ^ answers_id(k);
        const auto text = [&](int i) { return p.s.answer_text(i); };
        // Above them stay the last words of what was said, as they were read. Both together leave the upper half of the picture free: a list moves.
        const auto &said = p.text(0, response_id(k), INNER, [&](Words &w) { expand(w, said_text(p, k.who, k.line, k.response)); });
        const int from = *said.text ? (said.lines - 1) / SAID_LINES * SAID_LINES : 0, words = *said.text ? said.lines - from : 0;
        const int all = choice_rows(p, ans_key, k.answers, INNER - 26, text), most = 6 - words, rows = all < most ? all : most;
        // From the right: CROSS with "Say it"; CIRCLE with "Leave" where it leaves the talk (39.4); then where the list is, if it moves.
        const int sign = WORDS_RIGHT - text_width(p.small, "Say it"), leaves = p.s.way_out() >= 0;
        const int circle = sign - SIGN - 14 - text_width(p.small, "Leave") - SIGN, listed = leaves ? circle - 14 : sign - 45;
        char where[24];
        Words w(where, sizeof where);
        if (all > rows) w.number(float(shown_at + 1)), w.add(" of "), w.number(k.answers);
        const int keys = all > rows ? listed - text_width(p.small, where) : leaves ? circle : listed;
        const int under = words ? words * TEXT_ROW + 12 : 0, top = plate(under + rows * ROW, keys), y = top - HEAD + 8;
        if (words) {
            p.plain(WORDS_LEFT - 10, top + 2, 3, words * TEXT_ROW - 4, LINE);
            p.plain(WORDS_LEFT - BAR, top + words * TEXT_ROW + 5, INNER + 2 * BAR, 2, LINE);
        }
        p.lines(said, WORDS_LEFT, top, INNER, from, SAID_LINES, CREAM);
        p.write(sign, y, "Say it", 100, QUIET), p.button(sign - SIGN, y, BUTTON_CROSS);
        if (leaves) p.write(circle + SIGN, y, "Leave", 100, QUIET), p.button(circle, y, BUTTON_CIRCLE);
        if (all > rows) p.right(listed, y, where, 100, QUIET);
        draw_choices(p, k.answers, shown_at, WORDS_LEFT - BAR, top + under, INNER + 2 * BAR, rows, text, [&](int i) { return k.answer[i].dark != 0; }, true);
        return;
    }
    const uint32_t said = response_id(k);
    if (k.speaking != 1 && k.speaking != 2 && k.speaking != 3) return;
    const char *text = said_text(p, k.who, k.line, k.response);
    if (!*text) return;
    const int top = plate(SAID_LINES * TEXT_ROW, WORDS_RIGHT), y = top - HEAD + 8;
    const auto &t = p.text(0, said, INNER, [&](Words &w) { expand(w, text); });
    const int parts = (t.lines + SAID_LINES - 1) / SAID_LINES;
    const int raw_part = said == m.said ? (k.speaking == 1 ? m.part : parts - 1) : 0, part = raw_part >= 0 && raw_part < parts ? raw_part : 0;
    p.lines(t, WORDS_LEFT, top, INNER, part * SAID_LINES, SAID_LINES, CREAM);
    if (k.speaking != 1) return; // a page follows (39.5): keep the last words and their plate without keys
    // CROSS: a page further. CIRCLE beside it, without a word, where it will leave the talk once the line is over (39.4). The arrow keeps its distance.
    const bool leaves = p.s.way_out_ahead();
    p.button(WORDS_RIGHT - 20, y, BUTTON_CROSS);
    if (leaves) p.button(WORDS_RIGHT - 40, y, BUTTON_CIRCLE);
    if (part + 1 < parts) p.arrow(WORDS_RIGHT - 36 - (leaves ? 20 : 0), y + 8, true, CLAY); // it goes on
}

void draw_box(Pen &p) {
    const Menus &m = p.m;
    const story::State &now = *p.s.state;
    if (!now.boxes || now.box[0].message != m.said || !p.s.is(now.box[0].message, Kind::MESSAGE)) return;
    const story::Message &b = rows_of<story::Message>(p.s, story::MESSAGES)[p.s.index(now.box[0].message)];
    constexpr int WIDTH = 540, X = (UI_WIDTH - WIDTH) / 2, INNER = WIDTH - 2 * INSIDE, MOST = BOTTOM - TOP;
    const char *title = story::text(p.s.file, b.title);
    const auto text = [&](int i) { return m.list_count ? story::text(p.s.file, rows_of<story::Button>(p.s, story::BUTTONS)[b.first_button + m.list[i]].text) : "Continue"; };
    const auto &t = p.text(0, 0, INNER - 10, [&](Words &w) { // a page that lists the buttons ends with two lines of ours (37.2, 37.3)
        const char *ours = our_text(p.s, b.form), *theirs = story::text(p.s.file, b.text);
        expand(w, ours ? ours : theirs, now.box[0].values, 2);
        if (!ours) buttons_more(w, theirs, style_aim_name(&p.style));
    });
    const int count = m.list_count ? m.list_count : 1, all = choice_rows(p, uint32_t(m.visit) << 16, count, INNER - 10, text);
    const int head = *title ? 46 : 16;
    int choices = all, rows = t.lines;
    // The text gets what it needs down to 4 lines, then the choices down to 4.
    const auto high = [&] { return head + rows * TEXT_ROW + 12 + choices * ROW + 14; };
    while (high() > MOST && choices > 7) --choices;
    while (high() > MOST && rows > 4) --rows;
    while (high() > MOST && choices > 4) --choices;
    const int top = (UI_HEIGHT - high()) / 2;
    p.panel(X, top, WIDTH, high());
    if (*title) p.write(p.large, X + INSIDE, top + 7, title, INNER - 80, CREAM);
    draw_choices(p, count, m.at[0] < count ? m.at[0] : 0, X + 8, top + head + rows * TEXT_ROW + 12, WIDTH - 16, choices, text, [](int) { return false; });
    p.long_text(t, X + INSIDE, top + head, INNER, rows, CREAM);
    if (t.lines > rows) p.button(X + WIDTH - INSIDE - 60, top + 6, BUTTON_R2);
    if (m.list_cut) p.arrow(X + WIDTH / 2, top + high() - 11, true, CLAY);
}

} // namespace

void draw_rows(Pen &p, int x, int y, int width, const char *const *names, int count, int at, uint32_t off, int step) {
    if (at >= 0 && at < count) p.selected(x, y + at * step, width, step < 30 ? step - 2 : 28);
    for (int i = 0; i < count; ++i, y += step) p.write(x + 16, y + 2, names[i], width - 30, off >> i & 1 ? FAINT : i == at ? CREAM : QUIET);
}

namespace {

// The page of the options, the same over the pause and over the title (49.1).
void draw_options(Pen &p) {
    const Menus &m = p.m;
    constexpr int WIDTH = 380, X = (UI_WIDTH - WIDTH) / 2, Y = 42, HIGH = 376, STEP = 24;
    p.panel(X, Y, WIDTH, HIGH);
    p.write(p.large, X + INSIDE, Y + 7, "Options", WIDTH - 40, CREAM);
    static const char *const names[OPTION_ROWS] = {"Turning speed", "Invert up and down", "Subtitles", "View", "Sound volume", "Music volume", "Pad shake", "Hints", "Aim", "Difficulty", "Day and night", "Back"};
    draw_rows(p, X + 10, Y + 50, WIDTH - 20, names, OPTION_ROWS, m.at[0], 0, STEP);
    const int right = X + WIDTH - INSIDE - 8, y = Y + 52;
    p.bar(right - 116, y + 8, 90, 8, float(m.options.turning) / 10, TEAL);
    p.number(right, y, m.options.turning, CREAM);
    p.right(right, y + STEP, m.options.swapped ? "yes" : "no", 80, CREAM);
    p.right(right, y + 2 * STEP, m.options.subtitles ? "yes" : "no", 80, CREAM);
    for (int music = 0; music < 2; ++music) {
        const uint8_t loud = music ? m.options.music : m.options.effects;
        p.bar(right - 116, y + (4 + music) * STEP + 8, 90, 8, float(loud) / 10, TEAL);
        p.number(right, y + (4 + music) * STEP, loud, CREAM);
    }
    p.right(right, y + 3 * STEP, p.s.state->player.behind ? "from behind" : "first person", 110, CREAM);
    p.right(right, y + 6 * STEP, m.options.shake ? "yes" : "no", 80, CREAM);
    p.right(right, y + 7 * STEP, m.options.hints ? "yes" : "no", 80, CREAM);
    p.right(right, y + 8 * STEP, m.options.lock ? "lock" : "free", 80, CREAM);
    static const char *const levels[story::LEVELS] = {"very easy", "easy", "normal", "hard", "very hard"};
    p.right(right, y + 9 * STEP, levels[m.options.level], 110, CREAM);
    p.right(right, y + 10 * STEP, m.options.day_night ? "yes" : "no", 80, CREAM);
    const Pen::Hint h[] = {{BUTTON_LEFT, "change", m.at[0] == OPTION_ROWS - 1}, {BUTTON_CIRCLE, "back", false}};
    p.hints(X + INSIDE, Y + HIGH - 30, h, 2);
}

// Everything stands at the right: a picture has its middle at the left. The rows end where they ended when there were three: the line under them
// ("There is no game yet.") and the memory card's word (menu_card.cpp) keep their places, and the rows grow upwards (49.1).
void draw_title(Pen &p) {
    const Menus &m = p.m;
    constexpr int WIDTH = 220, X = WORDS_RIGHT - WIDTH, HIGH = 34, Y = 288 - TITLE_ROWS * HIGH;
    if (m.titled) {
        const uint16_t tu = m.title_u ? m.title_u : 512, tv = m.title_v ? m.title_v : 256;
        const uint32_t ta = m.title_alpha ? uint32_t(m.title_alpha > 0x80 ? 0x80 : m.title_alpha) : 0x80u;
        quad_add(p.q, {0, 0, UI_WIDTH, UI_HEIGHT, 0, 0, tu, tv, 0x00808080u | (ta << 24), SHEET_TITLE});
    }
    if (m.ask == ASK_OPTIONS) return draw_options(p); // the page of the pause, over the title (49.1): the title's own rows wait under it
    const uint32_t page = p.color(DARK);
    p.part(PART_FADES_LEFT, UI_WIDTH - 340, 0, (page & 0xffffff) | 0x70000000, 340, UI_HEIGHT);
    if (card_page(m)) return draw_cards(p);
    const char *name = style_name(&p.style, 0), *line = style_name(&p.style, 1);
    const auto at_the_right = [&](const Letters &l, int y, const char *text, uint32_t color) {
        const int wide = text_width(l, text);
        p.write(l, WORDS_RIGHT - (wide < 300 ? wide : 300), y, text, 300, color);
    };
    if (m.title_logo) {
        quad_add(p.q, {WORDS_RIGHT - 262, 52, 262, 66, 0, 0, 256, 64, 0x80808080, SHEET_LOGO});
        at_the_right(p.small, WORDS_BOTTOM - 24, line, QUIET);
    } else {
        at_the_right(p.large, 78, *name ? name : line, CREAM);
        if (*name) at_the_right(p.small, 112, line, CLAY);
    }
    static const char *const names[TITLE_ROWS] = {"New game", "Continue", "Load", "Options"};
    for (int i = 0; i < TITLE_ROWS; ++i) {
        const int y = Y + i * HIGH;
        if (i == m.at[0]) p.selected(X, y, WIDTH + 10, HIGH - 2);
        at_the_right(p.large, y - 1, names[i], i == 1 && !m.can_go_on && !m.title_has_save ? FAINT : CREAM);
    }
    if (m.refused > 0) at_the_right(p.small, Y + TITLE_ROWS * HIGH + 6, "There is no game yet.", HURT);
    const Pen::Hint h[] = {{BUTTON_CROSS, "choose", false}};
    p.hints(WORDS_LEFT, WORDS_BOTTOM - 24, h, 1);
}

void draw_pause(Pen &p) {
    const Menus &m = p.m;
    if (card_page(m)) return draw_cards(p);
    if (m.ask == ASK_OPTIONS) return draw_options(p);
    constexpr int WIDTH = 380, X = (UI_WIDTH - WIDTH) / 2, Y = 100;
    const int HIGH = m.ask == ASK_LEAVE ? 190 : 250;
    p.panel(X, Y, WIDTH, HIGH);
    p.write(p.large, X + INSIDE, Y + 7, m.ask == ASK_LEAVE ? "Leave?" : "Pause", WIDTH - 40, CREAM);
    const int below = Y + HIGH - 30;
    if (m.ask == ASK_LEAVE) {
        p.write(X + INSIDE, Y + 48, "What was not saved is lost.", WIDTH - 40, CREAM);
        const char *const names[] = {"Stay", "Leave to the title"};
        draw_rows(p, X + 10, Y + 84, WIDTH - 20, names, 2, m.at[0], 0);
        const Pen::Hint h[] = {{BUTTON_CROSS, "choose", false}, {BUTTON_CIRCLE, "stay", false}};
        return p.hints(X + INSIDE, below, h, 2);
    }
    static const char *const names[PAUSE_ROWS] = {"Continue", "Options", "Save", "Load", "Leave"};
    draw_rows(p, X + 10, Y + 50, WIDTH - 20, names, PAUSE_ROWS, m.at[0], uint32_t(!m.can_save || card_works(m)) << 2 | (card_works(m) ? 3u << 3 : 0u));
    if (m.refused > 0) p.right(X + WIDTH - INSIDE - 8, Y + 52 + 30 * m.at[0], "not possible now", 160, HURT);
    const Pen::Hint h[] = {{BUTTON_CROSS, "choose", false}, {BUTTON_CIRCLE, "go on", false}};
    p.hints(X + INSIDE, below, h, 2);
}

// --- while walking ---

void draw_fades(Pen &p) {
    const story::State &now = *p.s.state;
    for (int i = 0; i < now.fades && i < story::FADES_AT_ONCE; ++i) {
        const story::FadeNow &f = now.fade[i];
        if (!p.s.is(f.fade, Kind::FADE)) continue;
        const story::Fade &fade = rows_of<story::Fade>(p.s, story::FADES)[p.s.index(f.fade)];
        if (!fade.keys) continue;
        const story::FadeKey *k = rows_of<story::FadeKey>(p.s, story::FADE_KEYS) + fade.first_key;
        // One that lasts has no time of its own: it stays as it begins until it is taken off.
        const float at = fade.lasts ? 0 : fade.seconds > 0 && f.age < fade.seconds ? f.age / fade.seconds : 1;
        int b = 0;
        while (b < fade.keys && k[b].at < at) ++b;
        const story::FadeKey &from = k[b ? b - 1 : 0], &to = k[b < fade.keys ? b : fade.keys - 1];
        const float span = to.at - from.at, part = span > 0 ? (at - from.at) / span : 1;
        const auto mixed = [&](int c) { return uint32_t(whole(float(from.colour[c]) + (float(to.colour[c]) - float(from.colour[c])) * part + 0.5f, 0, 255)); };
        const uint32_t cover = (mixed(3) * 128 + 127) / 255;
        if (cover) p.plain(0, 0, UI_WIDTH, UI_HEIGHT, rgba(mixed(0), mixed(1), mixed(2), cover));
    }
}

// Health and compass at the left, rounds at the right: each on a fading shade, along a piece of the frame.
constexpr int AROUND = 354, TICKS = 26, TICK = 6, STRIP = AROUND + 39;

// A quarter of the way round, fading at its ends, so that no letter is cut there. What is to be done next has the one bright sign, right above the line; while it
// lies outside, that sign points to the side to turn to. It flashes as long as a note about it is up. Everything else is small and there only while it lies inside.
void draw_strip(Pen &p, const Hud &hud) {
    constexpr int SEEN = 128, FADES = 24, STEP = 4, X = WORDS_LEFT + 6, HALF = SEEN * 5 / 8, MIDDLE = X + HALF;
    constexpr float PI = 3.14159265f, TEXELS = 256 / PI;
    const float yaw = hud.yaw > -100 && hud.yaw < 100 ? hud.yaw : 0;
    const StylePiece &strip = style_piece(&p.style, PART_STRIP);
    const int all = strip.width, from = int((PI / 2 - yaw) * TEXELS + 65536 - SEEN / 2) % all, left = (X * 4 + 2) / 5; // clockwise from the north
    const uint32_t color = p.color(CLAY);
    for (int at = (from + STEP - 1) / STEP * STEP; at + STEP <= from + SEEN;) { // whole steps only: a rest of one dot is a line that flickers
        const auto edge = [&](int a) { return a - from < from + SEEN - a - STEP ? a - from : from + SEEN - a - STEP; };
        int wide = STEP;
        while (edge(at) >= FADES && edge(at + wide) >= FADES && (at + wide) % all) wide += STEP;
        const uint32_t alpha = edge(at) >= FADES ? color >> 24 : (color >> 24) * uint32_t(edge(at) + 1) / (FADES + 1);
        quad_add(p.q, {int16_t(pixels_of(left + at - from)), int16_t(STRIP), 0, 0, uint16_t(strip.x + at % all), strip.y, uint16_t(wide), strip.height, (color & 0xffffff) | alpha << 24, SHEET});
        at += wide;
    }
    const uint8_t said = p.m.notes ? p.m.note[0].kind : uint8_t(NOTE_MORE);
    const bool dark = (said == NOTE_TASK || said == NOTE_GOAL || said == NOTE_MESSAGE) && int(p.m.since * 5) % 2;
    for (int i = 0; i < hud.mark_count && i < 12; ++i) {
        const Hud::Mark &k = hud.marks[i];
        if (!(k.yaw > -100 && k.yaw < 100)) continue;
        float d = yaw - k.yaw; // to the right is clockwise
        while (d > PI) d -= 2 * PI;
        while (d < -PI) d += 2 * PI;
        const int off = whole(d * TEXELS * 1.25f, -999, 999), x = MIDDLE + off;
        const bool inside = off > 6 - HALF && off < HALF - 6;
        if (k.kind == MARK_TASK) {
            const auto bright = [&](uint32_t of) { return (of & 255) + (of >> 8 & 255) + (of >> 16 & 255); };
            const uint32_t c = dark ? FAINT : bright(p.color(TEAL)) > bright(p.color(CREAM)) ? TEAL : CREAM;
            if (inside) p.sign(x, STRIP - 5, 0, c);
            else p.sign(off < 0 ? X - 2 : X + SEEN * 5 / 4 + 2, STRIP - 5, off < 0 ? -1 : 1, c);
        } else if (!inside) continue;
        else if (k.kind == MARK_ENEMY) p.plain(x - 2, STRIP - 6, 5, 8, HURT);
        else p.plain(x - 2, STRIP - 9, 4, 4, FAINT);
    }
}

constexpr int NOTE_TOP = WORDS_TOP, NOTE_ROWS = 2, NOTE_BOTTOM = NOTE_TOP + (NOTE_ROWS + 1) * TEXT_ROW; // the rest is in the book
void draw_note(Pen &p) {
    const Menus &m = p.m;
    if (!m.notes) return;
    const MenuNote &n = m.note[0];
    static const char *const heads[] = {"New task", "Next", "Done", "Task done", "Task failed", "You got", "No longer yours", "", "You learned", "A new level", "A note", "Locked", "You died", "And more", "Not yet", "Too heavy"};
    const char *head = heads[n.kind <= NOTE_HEAVY ? n.kind : int(NOTE_MORE)];
    if (n.kind == NOTE_MESSAGE) head = p.s.name_of(n.what);
    if (n.kind == NOTE_TOLD && int(n.number) >= TOLD_BORDER) head = "";
    char task[80];
    if (n.kind == NOTE_TASK) { // so that both rows are for what is to be done
        Words w(task, sizeof task);
        w.add(head), w.add(": "), w.add(p.s.name_of(n.what)), head = task;
    }
    constexpr int WIDTH = 300, X = WORDS_LEFT, Y = NOTE_TOP;
    const int ROWS = (n.kind == NOTE_TOLD && int(n.number) == TOLD_MINE && n.what) ? NOTE_ROWS + 1 : NOTE_ROWS;
    const auto &t = p.text(7, m.note_visit, WIDTH - 24, [&](Words &w) {
        switch (n.kind) {
        case NOTE_TASK: case NOTE_GOAL: case NOTE_GOAL_DONE: {
            const story::Quest &q = rows_of<story::Quest>(p.s, story::QUESTS)[p.s.index(n.what)];
            const auto *g = rows_of<story::Goal>(p.s, story::GOALS) + q.first_goal;
            for (int i = 0; i < q.goals; ++i) {
                if (float(g[i].number) != n.number) continue;
                expand(w, story::text(p.s.file, g[i].text));
                break;
            }
            break;
        }
        case NOTE_GOT: case NOTE_LOST:
            for (int i = 0; i < notes_together(m); ++i) {
                const float many = m.note[i].number < 0 ? -m.note[i].number : m.note[i].number;
                if (i) w.add(", ");
                if (m.note[i].what == rows_of<Form>(p.s, story::KNOWN)[story::MONEY]) {
                    money_text(w, p.s, int(many));
                    continue;
                }
                w.add(p.s.name_of(m.note[i].what));
                if (many != 1) w.add(" \xd7 "), w.number(many);
            }
            break;
        case NOTE_HEAVY: w.add("You carry too much to run."); break;
        case NOTE_TOLD: {
            if (int(n.number) == TOLD_MINE && n.what) {
                static const char *const WHERE[] = {"ahead", "ahead right", "right", "behind right", "behind", "behind left", "left", "ahead left"};
                const uint16_t where = n.what;
                const float d = float(where >> 4) / 10.0f;
                w.add("A mine is put down and waits, not aimed. One lies "), w.number(d, fabsf(d - roundf(d)) > 0.05f ? 1 : 0), w.add(" m "), w.add(WHERE[(where >> 1) & 7]), w.add(". Leave it.");
            } else w.add(told_word(int(n.number)));
            break;
        }
        case NOTE_MESSAGE: expand(w, story::text(p.s.file, rows_of<story::Message>(p.s, story::MESSAGES)[p.s.index(n.what)].text), &n.number, 1); break;
        case NOTE_LEARNED: {
            const bool one = n.number >= 0.5f && n.number < 1.5f;
            w.number(n.number), w.add(one ? " experience point" : " experience points");
            break;
        }
        case NOTE_LEVEL: w.add("You reached level "), w.number(n.number), w.add(". Press SELECT to spend your points."); break;
        case NOTE_PAPER:
            for (const char *c = p.s.name_of(n.what); *c && *c != '\n' && *c != '\r'; ++c) w.add(*c);
            if (!w.n) w.add("It is in your journal.");
            break;
        case NOTE_LOCKED: {
            const story::Placed &of = rows_of<story::Placed>(p.s, story::PLACED)[p.s.index(n.what)];
            w.add(p.s.name_of(n.what)), w.add('\n');
            if (story::Shut(int(n.number)) == story::Shut::KEY) w.add("Only its key opens it.");
            else if (story::Shut(int(n.number)) == story::Shut::PIN) w.add("You have nothing to pick it with.");
            else w.add(value_name(p.s, of.type == story::PLACED_ACTIVATOR ? story::SCIENCE : story::LOCKPICK)), w.add(" of "), w.number(story::lock_needs(of.lock)), w.add(" is needed.");
            break;
        }
        case NOTE_BACK: w.add(n.number > 0 ? "You are back where you saved: " : "You are back at the last quiet moment: "), w.add(place_name(p.s, n.what)), w.add('.'); break;
        case NOTE_MORE: w.number(n.number), w.add(" more things happened. See your journal."); break;
        default: w.add(p.s.name_of(n.what)); break;
        }
    });
    // What the story tells is in no book: it is shown in parts, one after the other.
    const int parts = n.kind == NOTE_MESSAGE || n.kind == NOTE_GOT || n.kind == NOTE_LOST ? (t.lines + ROWS - 1) / ROWS : 1;
    const int from = parts > 1 ? ROWS * whole(m.note_age / note_seconds(m, p.s) * float(parts), 0, parts - 1) : 0, left = t.lines - from;
    const int rows = left < ROWS ? left : ROWS, top = *head ? TEXT_ROW : 0, high = top + rows * TEXT_ROW;
    p.shade(X - 14, Y - 4, WIDTH, high + 6, true);
    p.plain(X, Y + 1, 3, high - 2, n.kind == NOTE_TASK_FAILED ? HURT : n.kind == NOTE_GOAL_DONE || n.kind == NOTE_TASK_DONE ? TEAL : CLAY);
    if (*head) p.write(X + 12, Y, head, WIDTH - 24, n.kind == NOTE_TASK_FAILED ? HURT : QUIET);
    for (int i = 0; i < rows; ++i)
        p.write(p.small, X + 12, Y + top + i * TEXT_ROW, t.text + t.line[from + i].start, WIDTH - 24, CREAM, t.line[from + i].length, i == ROWS - 1 && ((parts == 1 && left > ROWS) || (left <= ROWS && t.cut)));
}

// The name of what is looked at, and what to do with it: right below the cross.
constexpr int LABEL = UI_HEIGHT / 2 + 11, LABEL_HIGH = 2 * TEXT_ROW + 1;
bool speaking_aim(const Pen &p, const Hud &hud) {
    if (!hud.verb || strcmp(hud.verb, "Talk") != 0) return false;
    const story::State &now = *p.s.state;
    const Form me = player_of(p.s);
    const story::PlacedNow &b = p.s.placed_now(me);
    constexpr float NEAR = 300;
    for (int i = 0; i < now.speeches; ++i) {
        const story::Speech &k = now.speech[i];
        if (!p.s.is(k.who, Kind::PLACED) || k.who == me) continue;
        if (!*said_text(p, k.who, k.line, k.response)) continue;
        const story::PlacedNow &a = p.s.placed_now(k.who);
        const float dx = a.at[0] - b.at[0], dy = a.at[1] - b.at[1], dz = a.at[2] - b.at[2];
        if (dx * dx + dy * dy + dz * dz > NEAR * NEAR) continue;
        if (strcmp(p.s.name_of(k.who), hud.name) == 0) return true;
    }
    return false;
}
bool labelled(const Pen &p, const Hud &hud) { return !hud.away && hud.name && *hud.name && !(p.s.state->player.held_controls & 32) && !speaking_aim(p, hud); }
bool hit_shown(const Pen &p, const Hud &hud) { return !hud.away && !labelled(p, hud) && hud.hit_name && *hud.hit_name && !(p.s.state->player.held_controls & 32); }
bool reload_shown(const Pen &p, const Hud &hud) { return !hud.away && hud.rounds == 0 && hud.spare > 0 && !labelled(p, hud) && !hit_shown(p, hud); }
bool fight_hint_shown(const Pen &p, const Hud &hud) {
    if (hud.fight_hint < 1 || hud.fight_hint > 6 || hud.away || p.m.notes || labelled(p, hud) || reload_shown(p, hud)) return false;
    return hud.fight_hint == 3 && hud.locked ? !hud.hit_tag : !hit_shown(p, hud);
}

// What people say in passing: the newest who is near enough to be heard, and one more if that does not reach above `top`.
void draw_passing(Pen &p, int top, bool away, bool points = false) {
    const story::State &now = *p.s.state;
    const Form me = player_of(p.s);
    constexpr int WIDTH = 460, X = (UI_WIDTH - WIDTH) / 2;
    constexpr float NEAR = 1500;
    int shown = 0, bottom = away ? WORDS_BOTTOM : points ? AROUND - 25 : AROUND - 1; // above AP bar or health/rounds. No plate: the letters have an edge
    for (int i = now.speeches - 1; i >= 0 && shown < 2; --i) {
        const story::Speech &k = now.speech[i];
        if (!p.s.is(k.who, Kind::PLACED)) continue;
        const char *text = said_text(p, k.who, k.line, k.response);
        const story::PlacedNow &a = p.s.placed_now(k.who), &b = p.s.placed_now(me);
        const float x = a.at[0] - b.at[0], y = a.at[1] - b.at[1], z = a.at[2] - b.at[2];
        if (!*text || k.who == me || x * x + y * y + z * z > NEAR * NEAR) continue;
        // The name goes before it, in the same lines.
        char t[640];
        Words w(t, sizeof t);
        w.add(p.s.name_of(k.who));
        const uint32_t named = w.n ? w.n + 2 : 0;
        if (named) w.add(": ");
        w.add(text);
        Menus::Passing &c = p.m.passing[shown++];
        const uint32_t key[2] = {k.line | uint32_t(k.response) << 16 | 1u << 31, k.who};
        if (memcmp(c.key, key, sizeof key)) {
            memcpy(c.key, key, sizeof key);
            ++p.m.breaks;
            c.lines = uint8_t(whole(float(text_break(p.small, t, WIDTH, c.line, SAID_LINES)), 0, 200));
        }
        const int rows = c.lines < SAID_LINES ? c.lines : SAID_LINES, high = rows * TEXT_ROW;
        if (top && bottom - high < top) break;
        bottom -= high;
        for (int r = 0; r < rows; ++r) {
            const Line &l = c.line[r];
            const uint32_t name = r == 0 && named < l.length ? named : 0;
            const int from = name ? p.write(p.small, X, bottom, t, WIDTH, QUIET, name) : X;
            p.write(p.small, from, bottom + r * TEXT_ROW, t + l.start + name, X + WIDTH - from, CREAM, l.length - name, r == SAID_LINES - 1 && c.lines > SAID_LINES);
        }
        bottom -= 4;
    }
}

bool has_weapon(const Story &s, Form me) {
    for (int i = 0; i < s.state->held; ++i) {
        const story::Held &h = s.state->item[i];
        if (h.who == me && h.count > 0 && s.item(h.item) && s.item(h.item)->type == story::ITEM_WEAPON) return true;
    }
    return false;
}

void draw_health(Pen &p, const Hud &hud) {
    const Menus &m = p.m;
    const Form me = player_of(p.s);
    const float most = p.s.health_most(me), health = p.s.value(me, story::HEALTH), part = most > 0 ? health / most : 0;
    // Whoever is well and stays so need not see it.
    Menus::Rest &r = m.rest;
    if (r.health != health || health < most || hud.hurt > 0 || m.since < r.at) r.health = health, r.at = m.since;
    const float left = 1 - (m.since - r.at - 4) / 1.5f;
    p.shade(WORDS_LEFT - 14, AROUND - 4, 236, 70, true);
    p.part(PART_LEFT, WORDS_LEFT - 6, AROUND + 4, CLAY);
    const bool low = health * 4 < most;
    if (left > 0) {
        const uint32_t c = p.color(low ? HURT : CLAY);
        const uint32_t faded = (c & 0xffffff) | uint32_t(float(c >> 24) * (left < 1 ? left : 1)) << 24;
        const int n = health > 0 ? whole(part * TICKS + 0.999f, 1, TICKS) : 0;
        for (int i = 0; i < n; ++i) p.part(PART_TICK, WORDS_LEFT + 12 + i * TICK, AROUND + 10, faded);
    }
    draw_strip(p, hud);
    // What up takes: when it would help now, and dark when a press would not take it (24.17).
    const Form cure = m.quick.aid;
    if (!menus_up_shown(p.s, cure, hud.fights)) return;
    const int has = p.s.count_of(me, cure);
    constexpr int X = WORDS_LEFT + 222, Y = STRIP;
    int x = p.key(X, Y, "Up") + 6;
    if (p.picture(p.number_of(p.s, cure), x, Y - 4, 30, 28)) x += 34;
    char t[16];
    Words w(t, sizeof t);
    w.number(float(has));
    p.write(x, Y, t, 40, menus_up(p.s, cure) == Up::TAKES ? CREAM : FAINT);
}

// A tick for so many action points; those that are queued already are dark. Above the health, and only while some are missing or asked for.
void draw_points(Pen &p, const AimSheet &a) {
    if (!(a.all > 0)) return;
    const int full = whole(a.points / a.all * TICKS + 0.5f, 0, TICKS), left = whole((a.points - a.reserved) / a.all * TICKS + 0.5f, 0, full);
    p.shade(WORDS_LEFT - 14, AROUND - 22, 236, 20, true);
    for (int i = 0; i < full; ++i) p.part(PART_TICK, WORDS_LEFT + 12 + i * TICK, AROUND - 18, i < left ? TEAL : FAINT);
}

void draw_rounds(Pen &p, const Hud &hud) {
    const Form me = player_of(p.s);
    const bool none = hud.rounds < 0 && !p.s.wields(me) && has_weapon(p.s, me);
    if (hud.rounds >= 0 || none) p.shade(WORDS_RIGHT - 162, AROUND - 4, 176, 70, false);
    // The condition of what is in the hand, once it is not new any more.
    if (const Form now = p.s.wields(me); now && p.s.condition(me, now) < 1) {
        const float left = p.s.condition(me, now);
        p.bar(WORDS_RIGHT - 72, AROUND + 60, 60, 4, left, left < 0.75f ? HURT : CLAY);
    }
    if (hud.rounds < 0 && !none) return;
    if (none) {
        constexpr const char *TEXT = "Weapon";
        const int x = WORDS_RIGHT - 8 - text_width(p.small, TEXT);
        p.write(x, STRIP, TEXT, 100, CREAM), p.button(x - 40, STRIP, BUTTON_LEFT);
        return;
    }
    p.part(PART_RIGHT, WORDS_RIGHT - 150, AROUND + 4, CLAY);
    char t[16];
    Words w(t, sizeof t);
    w.number(float(hud.rounds));
    p.write(p.large, WORDS_RIGHT - 12 - text_width(p.large, t), AROUND, t, 110, hud.rounds ? CREAM : HURT);
    if (hud.spare >= 0) p.number(WORDS_RIGHT - 12, STRIP, float(hud.spare), QUIET);
    if (p.m.page != Page::NONE || !reload_shown(p, hud)) return; // SQUARE reloads in the world alone
    const int x = UI_WIDTH / 2 - (25 + text_width(p.small, "Reload")) / 2;
    p.write(p.button(x, LABEL, BUTTON_SQUARE) + 5, LABEL, "Reload", 100, HURT);
}

// Who was hit, and how they are.
void draw_hit(Pen &p, const Hud &hud) {
    p.middle(p.small, UI_WIDTH / 2, LABEL, hud.hit_name, 240, CREAM);
    p.bar(UI_WIDTH / 2 - 80, LABEL + TEXT_ROW + 4, 160, 8, hud.hit_dead ? 0.0f : hud.hit_health, HURT);
    if (hud.hit_anatomy) {
        char t[40];
        Words w(t, sizeof t);
        w.add("HP:"), w.number(hud.hit_hp, 0), w.add(" DT:"), w.number(hud.hit_dt, 2);
        p.middle(p.small, UI_WIDTH / 2, LABEL + TEXT_ROW + 16, t, 240, CREAM);
    }
}

uint32_t fade_color(uint32_t rgba, float vis) {
    const uint32_t a = uint32_t(float(rgba >> 24) * vis + 0.5f);
    return (rgba & 0xffffffu) | (a << 24);
}

// #192.1 (24.3): broken limb and Critical / Sneak boxes on their own centered row under the bar.
void draw_hit_tags(Pen &p, const Hud &hud) {
    if (!hud.hit_tag) return;
    const float vis = 1.0f - float(hud.hit_tag_fade) / 255.0f;
    if (vis <= 0.0f) return;
    constexpr int PAD = 6, GAP = 6, BOX_H = 21;
    struct Box { char text[80]; int w; uint32_t bg; };
    Box boxes[2];
    int count = 0;
    if (hud.hit_tag & 4) {
        Box &b = boxes[count++];
        Words w(b.text, sizeof b.text);
        if (hud.hit_limb & 0x80) {
            const uint8_t mask = hud.hit_limb & 0x7fu;
            int added = 0;
            for (int v = story::LIMB_FIRST; v <= story::LIMB_LAST; ++v) {
                if (!(mask & (1u << (v - story::LIMB_FIRST)))) continue;
                const char *name = limb_name(v);
                if (!added) w.add(name);
                else {
                    w.add(", ");
                    char low[16];
                    size_t n = 0;
                    for (; name[n] && n + 1 < sizeof low; ++n)
                        low[n] = (name[n] >= 'A' && name[n] <= 'Z') ? char(name[n] - 'A' + 'a') : name[n];
                    low[n] = 0;
                    w.add(low);
                }
                ++added;
            }
            if (!added) w.add("Limb");
        } else {
            w.add(hud.hit_limb >= story::LIMB_FIRST && hud.hit_limb <= story::LIMB_LAST ? limb_name(hud.hit_limb) : "Limb");
        }
        w.add(" broken");
        b.w = text_width(p.small, b.text) + 2 * PAD;
        b.bg = HURT;
    }
    if (hud.hit_tag & 3) {
        Box &b = boxes[count++];
        const char *word = (hud.hit_tag & 3) == 3 ? "Critical, Sneak" : (hud.hit_tag & 1) ? "Critical" : "Sneak";
        Words w(b.text, sizeof b.text);
        w.add(word);
        b.w = text_width(p.small, b.text) + 2 * PAD;
        b.bg = CLAY;
    }
    int total = 0;
    for (int i = 0; i < count; ++i) total += boxes[i].w + (i ? GAP : 0);
    int x = UI_WIDTH / 2 - total / 2;
    if (x < WORDS_LEFT) x = WORDS_LEFT;
    if (x + total > WORDS_RIGHT) x = WORDS_RIGHT - total;
    const int y = LABEL + TEXT_ROW + 16 + (hud.hit_anatomy ? TEXT_ROW : 0);
    const uint32_t ink = fade_color(p.color(by_style(STYLE_ON)), vis);
    Letters flat = p.small;
    flat.texture = SHEET_FLAT;
    for (int i = 0; i < count; ++i) {
        const uint32_t bg = fade_color(p.color(boxes[i].bg), vis);
        quad_plain(p.q, x, y + 1, boxes[i].w, BOX_H, bg);
        text_write(p.q, flat, x + PAD, y, boxes[i].text, WHOLE_TEXT, ink);
        x += boxes[i].w + GAP;
    }
}

void draw_hud(Pen &p, const Hud &hud) {
    constexpr int MIDDLE = UI_WIDTH / 2, CENTRE = UI_HEIGHT / 2, DEEP = 72;
    if (hud.hurt > 0) { // from the edges inwards; stronger on the side the blow came from (24.1)
        const uint32_t rgb = p.color(by_style(STYLE_BLOOD)) & 0xffffff;
        float left = 1.0f, right = 1.0f, top = 1.0f, bottom = 1.0f;
        if (hud.hurt_has_dir) {
            const float ca = cosf(hud.yaw), sa = sinf(hud.yaw);
            const float ahead = hud.hurt_dir[0] * ca + hud.hurt_dir[1] * sa;
            const float side = hud.hurt_dir[0] * sa - hud.hurt_dir[1] * ca;
            top = 0.2f + 0.8f * fmaxf(ahead, 0.0f);
            bottom = 0.2f + 0.8f * fmaxf(-ahead, 0.0f);
            right = 0.2f + 0.8f * fmaxf(side, 0.0f);
            left = 0.2f + 0.8f * fmaxf(-side, 0.0f);
        }
        const auto edge = [&](float w) { return rgb | uint32_t(whole(hud.hurt * w * 100.0f, 0, 100)) << 24; };
        p.part(PART_FADES_RIGHT, 0, 0, edge(left), DEEP, UI_HEIGHT);
        p.part(PART_FADES_LEFT, UI_WIDTH - DEEP, 0, edge(right), DEEP, UI_HEIGHT);
        p.part(PART_FADES_DOWN, 0, 0, edge(top), UI_WIDTH, DEEP * 3 / 4);
        p.part(PART_FADES_UP, 0, UI_HEIGHT - DEEP * 3 / 4, edge(bottom), UI_WIDTH, DEEP * 3 / 4);
    }
    if (hud.away) return;
    if (p.m.quiet) { // the shots leave: nothing but who is hit, and how they are (23.26)
        if (hud.hit_name && *hud.hit_name) draw_hit(p, hud);
        return;
    }
    draw_health(p, hud);
    draw_rounds(p, hud);
    if (hud.aim.points < hud.aim.all) draw_points(p, hud.aim);
    if (hud.sneak && p.m.options.hints) {
        static const uint32_t COLOURS[] = {QUIET, CLAY, HURT, HURT};
        p.middle(p.small, MIDDLE + 20, AROUND + 6, sneak_word(hud.sneak), 150, COLOURS[(hud.sneak - 1) & 3]);
    }
    if (hud.walks && p.m.options.hints) // R3: one short line says which, as the sign of sneaking; under it when both are there (37.3)
        p.middle(p.small, MIDDLE + 20, AROUND + 6 + (hud.sneak ? int(text_size(p.small).line) : 0), walks_word(hud.walks), 150, hud.walks == 1 ? CLAY : QUIET);
    if (hud.sight) {
        const StylePiece &sight = style_piece(&p.style, PART_SIGHT);
        p.part(PART_SIGHT, MIDDLE - sight.width * 5 / 8, CENTRE - sight.height / 2, hud.locked ? HURT : CLAY);
        if (hud.locked) { // four small closing brackets around the locked target (24.6)
            static const int8_t BR[8][4] = {
                {-14, -14, 6, 2}, {-14, -14, 2, 6}, {8, -14, 6, 2}, {12, -14, 2, 6},
                {-14, 12, 6, 2}, {-14, 8, 2, 6}, {8, 12, 6, 2}, {12, 8, 2, 6},
            };
            for (const auto &b : BR) p.plain(MIDDLE + b[0], CENTRE + b[1], b[2], b[3], HURT);
        }
    }
    if (labelled(p, hud)) {
        const bool verb = hud.verb && *hud.verb;
        p.middle(p.small, MIDDLE, LABEL, hud.name, 312, CREAM);
        const int act = verb ? text_width(p.small, hud.verb) + 25 : 0;
        if (verb && hud.useless) p.middle(p.small, MIDDLE, LABEL + TEXT_ROW + 1, hud.verb, 312, CREAM);
        else if (verb) p.write(p.button(MIDDLE - act / 2, LABEL + TEXT_ROW + 1, BUTTON_CROSS) + 5, LABEL + TEXT_ROW + 1, hud.verb, 290, CREAM);
    } else if (hit_shown(p, hud)) {
        draw_hit(p, hud);
        draw_hit_tags(p, hud);
    }
    if (fight_hint_shown(p, hud)) {
        static const struct { const char *key, *text; } HINTS[6] = {
            {"R1", "draw your weapon"},
            {"L1", "hold: lock onto an enemy; the d-pad aims"}, // 37.2
            {"R stick", "flick: next enemy"},
            {"L2", "time stops: choose where to shoot"},
            {"Down", "wait some hours"},
            {"Down", "sleep"},
        };
        const int y = (hud.fight_hint == 3 && hud.locked && !labelled(p, hud)) ? LABEL + LABEL_HIGH + 2 + (hud.hit_anatomy ? TEXT_ROW : 0) : LABEL;
        const auto &fh = HINTS[hud.fight_hint - 1];
        char hint_buf[64];
        const char *text = fh.text;
        if (hud.fight_hint == 4) {
            if (const char *aim = style_aim_name(&p.style); aim && *aim) {
                Words w(hint_buf, sizeof hint_buf);
                w.add(aim), w.add(": time stops, choose where to shoot");
                text = hint_buf;
            }
        }
        const int total = text_width(p.small, fh.key) + 15 + text_width(p.small, text);
        const int x = p.key(MIDDLE - total / 2, y, fh.key) + 5;
        p.write(x, y, text, WORDS_RIGHT - x > 0 ? WORDS_RIGHT - x : 0, CREAM);
    }
}

} // namespace

// The world stands behind it. A list at the side: a person far away is too small for words on the body.
void draw_aim(Pen &p, const Hud &hud) {
    const AimSheet &a = hud.aim;
    constexpr int WIDTH = 236, NAME = 118, X = WORDS_RIGHT - WIDTH, Y = 60, HEAD = TEXT_ROW + 12, FOOT = AROUND - 48; // above the points
    Hud now = hud;
    now.rounds = a.kind == AimSheet::BLOWS ? -1 : a.left;
    draw_health(p, now);
    draw_rounds(p, now);
    draw_points(p, a);
    draw_note(p);
    if (!a.name) return;
    p.panel(X - 8, Y - 6, WIDTH + 16, HEAD + a.parts * ROW + 10 + (a.does ? TEXT_ROW + 2 : 0));
    p.write(X + 6, Y, a.name, WIDTH - 12, CREAM);
    p.bar(X + 6, Y + TEXT_ROW + 2, WIDTH - 12, 4, a.health, HURT);
    for (int i = 0; i < a.parts; ++i) {
        const AimSheet::Part &k = a.part[i];
        const int y = Y + HEAD + i * ROW;
        if (i == a.at) p.selected(X, y, WIDTH, ROW);
        const uint32_t c = k.chance ? CREAM : FAINT;
        p.write(X + 6, y, k.name, NAME, k.whole ? c : HURT);
        if (k.whole < 100) { // its condition stands before it; what is whole needs none
            constexpr int HIGH = ROW - 4;
            const int left = whole(float(k.whole) / 100 * HIGH + 0.5f, k.whole ? 2 : 0, HIGH);
            p.plain(X, y + 2, 4, HIGH, LINE);
            if (left) p.plain(X, y + 2 + HIGH - left, 4, left, HURT);
        }
        for (int n = 0; n < k.queued && n < 8; ++n) p.part(PART_TICK, X + 10 + NAME + n * TICK, y + 5, TEAL);
        char t[8];
        Words w(t, sizeof t);
        if (k.chance) w.number(float(k.chance)), w.add(" %");
        else w.add("hidden");
        p.right(X + WIDTH - 6, y, t, 60, c);
    }
    if (a.does) p.write(X + 6, Y + HEAD + a.parts * ROW + 4, a.does, WIDTH - 8, QUIET);
    p.shade(WORDS_LEFT - 14, FOOT - 4, 480 + (a.special_times > 0 ? 90 : 0), 26, true);
    if (a.special_times > 0) { // what it does stands over the hints: the panel may be full
        char t[48];
        Words w(t, sizeof t);
        w.number(a.special_times * 100), w.add(" % harm, "), w.number(a.special_cost), w.add(a.special_fells ? " AP, staggers" : " AP");
        p.shade(WORDS_LEFT - 14, FOOT - 30, 300, 26, true);
        p.write(p.button(WORDS_LEFT, FOOT - 26, BUTTON_SQUARE) + 5, FOOT - 26, t, 260, QUIET);
    }
    if (a.burst[1] > 0.0f) { // fuse and reach of what bursts, above the bottom hints and left of the enemy panel (#157.2, 45.1)
        constexpr int INNER = 280;
        char info[64], full[96];
        Words w(info, sizeof info);
        if (a.burst[0] > 0.0f) {
            w.add("goes off after ");
            w.number(a.burst[0], fabsf(a.burst[0] - roundf(a.burst[0])) > 0.05f ? 1 : 0);
            w.add(" s, reaches ");
        } else w.add("reaches ");
        w.number(a.burst[1]);
        w.add(" m");
        Words f(full, sizeof full);
        f.add(info);
        if (a.near) f.add("; you are in it");
        const bool one = text_width(p.small, full) <= INNER;
        const int rows = a.near && !one ? 2 : 1;
        const int top = (a.special_times > 0 ? FOOT - 32 : FOOT - 6) - rows * TEXT_ROW;
        const uint32_t c = a.near ? HURT : QUIET;
        p.shade(WORDS_LEFT - 14, top - 4, INNER + 24, rows * TEXT_ROW + 6, true);
        p.write(WORDS_LEFT, top, one ? full : info, INNER, c);
        if (a.near && !one) p.write(WORDS_LEFT, top + TEXT_ROW, "you are in it", INNER, c);
    }
    static const char *const queued[] = {"queue a shot", "queue a blow", "queue a throw"};
    const bool can = a.part[a.at].chance && a.left > 0;
    Pen::Hint hints[5];
    int n = 0;
    hints[n++] = {ONLY_R1, queued[a.kind], !(can && a.points > a.reserved)};
    if (a.special_times > 0) hints[n++] = {BUTTON_SQUARE, "special", !(can && a.points - a.reserved + 1e-3f >= a.special_cost)};
    hints[n++] = {BUTTON_CROSS, "go", !a.can_go}, hints[n++] = {BUTTON_CIRCLE, a.can_go ? "take back" : "leave", false};
    if (a.can_go) hints[n++] = {BUTTON_L2, "leave", false};
    p.hints(WORDS_LEFT, FOOT, hints, n);
}
} // namespace menu

void menus_draw(const Menus &m, const Story &s, const Hud &hud, const StyleHeader &style, Quads &q) {
    Pen p{m, s, style, q};
    if (m.page == Page::TITLE) return draw_title(p), draw_card(p);
    if (!s.state) return;
    if (m.page == Page::NONE) draw_hud(p, hud);
    draw_fades(p);
    switch (m.page) {
    case Page::NONE: { // words are to be read even where the picture is gone
        if (m.quiet) break;
        draw_note(p);
        const bool fh = fight_hint_shown(p, hud);
        const int extra = hit_shown(p, hud) ? (hud.hit_anatomy ? TEXT_ROW : 0) + (hud.hit_tag ? TEXT_ROW : 0) : 0;
        draw_passing(p, fh && hud.fight_hint == 3 && hud.locked ? LABEL + LABEL_HIGH + TEXT_ROW + 3 + extra : labelled(p, hud) || hit_shown(p, hud) || fh ? LABEL + LABEL_HIGH + extra : reload_shown(p, hud) ? LABEL + TEXT_ROW + 1 : m.notes ? NOTE_BOTTOM : 0, hud.away, !hud.away && hud.aim.all > 0 && hud.aim.points < hud.aim.all);
        draw_card(p);
        break;
    }
    case Page::PAUSE: draw_pause(p), draw_card(p); break;
    case Page::BOOK: draw_book(p, hud); break;
    case Page::CONTAINER: draw_container(p); break;
    case Page::LEARN: draw_learn(p); break;
    case Page::RECIPES: draw_recipes(p); break;
    case Page::TRADE: draw_trade(p); break;
    case Page::LOCK: draw_lock(p); break;
    case Page::HACK: draw_hack(p); break;
    case Page::REST: draw_rest(p); break;
    case Page::AIM: draw_aim(p, hud); break;
    case Page::ENDING: {
        constexpr int WIDTH = 460, HIGH = 190, X = (UI_WIDTH - WIDTH) / 2, Y = (UI_HEIGHT - HIGH) / 2, INNER = WIDTH - 2 * INSIDE;
        p.panel(X, Y, WIDTH, HIGH);
        p.write(p.large, X + INSIDE, Y + 10, "The end, for now", INNER, CREAM);
        const Menus::Long &text = p.text(24, 1, INNER, [&](Words &w) {
            w.add("This version ends here. The town stays open, so play on if you like.");
        });
        p.lines(text, X + INSIDE, Y + 58, INNER, 0, text.lines < 4 ? text.lines : 4, CREAM);
        const Pen::Hint h[] = {{BUTTON_CROSS, "continue", false}, {BUTTON_CIRCLE, "continue", false}};
        p.hints(X + INSIDE, Y + HIGH - 32, h, 2);
        break;
    }
    case Page::TALK: draw_talk(p); break;
    case Page::BOX: draw_box(p); break;
    default:
        // The making of a character: the picture of the attribute, skill, trait or mark that is described.
        if (m.page == Page::ATTRIBUTES) p.about = STYLE_VALUE | uint32_t(story::STRENGTH + m.at[0]);
        else if (m.page == Page::SKILLS && m.at[0] < m.list_count) p.about = STYLE_VALUE | m.list[m.at[0]];
        else if ((m.page == Page::TRAITS || m.page == Page::PERKS) && m.at[0] < m.list_count) p.about_form(m.list[m.at[0]]);
        draw_make(p);
        break;
    }
}
