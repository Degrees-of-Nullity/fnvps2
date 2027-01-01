// Terminal hacking minigame (laws 20.7-20.9): deterministic word pool per terminal FormID,
// 4 attempts, positional likeness, bracket dud/allowance pairs, permanent lockout on 4th miss.
#include "menu_inner.h"

#include <bit>
#include <math.h>
#include <string.h>

namespace menu {
using Hack = Menus::Hack;

namespace {

constexpr float SHOWN = 1.2f;
constexpr uint8_t MAX_WORDS = 20, ATTEMPTS = 4, MAX_BRACKETS = 3;

struct Pool {
    const char *data;
    uint8_t count, len;
};

// Original everyday English words (zero game text). Concatenated without pointer tables to stay compact.
constexpr char W4[] =
    "BARKBELLBOOKCARTCLAYCOALDOORFARMGATEHILLIRONKILNLAMPMILLPINEPONDRAINROADSALTWOOD";
constexpr char W6[] =
    "BARRELBASKETBRANCHBRIDGEBUCKETCANDLECELLARCOPPERFABRICGARDENGRAVELHAMMERHANDLELADDERMARKETMEADOWPEBBLEPLANETSILVERTIMBER";
constexpr char W9[] =
    "BLACKBIRDBOOKSHELFBREAKFASTCARPENTERCLAYWORKSCOURTYARDDRIFTWOODFIREPLACEFOOTPRINTGREENLEAF"
    "HANDCRAFTLIMESTONEMILLSTONENOTEBOOKSPINEAPPLERAINWATERRIVERBANKSANDSTONESTONEWALLWORKBENCH";
constexpr char W11[] =
    "BLACKSMITHSBREADBASKETCANDLESTICKCHERRYWOODSCOPPERPLATECOUNTRYSIDEEARTHENWAREFARMINGLANDFLOORBOARDSGATEKEEPERS"
    "GARDENBENCHGREENHOUSESHANDWRITTENLEATHERWORKMARKETPLACEMEADOWLANDSPAPERWEIGHTRIVERSTONESWEATHERVANEWOODCARVERS";
constexpr char W13[] =
    "BASKETWEAVINGBUILDINGBLOCKCABINETMAKERSCARPENTERWORKCLAYSCULPTURECOUNTRYMARKET"
    "FIREWOODSTACKFLOWERGARDENSGARDENPATHWAYHARDWAREBENCHMOUNTAINRIDGESTONEWORKSHOP";

constexpr Pool POOLS[5] = {
    {W4, 20, 4},
    {W6, 20, 6},
    {W9, 20, 9},
    {W11, 20, 11},
    {W13, 12, 13},
};

constexpr const char *BRACKETS[4] = {"($%)", "[#!]", "{+*}", "<->"};

uint32_t next_rng(uint32_t &r) {
    r ^= r << 13;
    r ^= r >> 17;
    r ^= r << 5;
    return r;
}

const Pool &pool_for(int level) {
    const int c = story::lock_class(level);
    return POOLS[c >= 0 && c < story::LOCK_CLASSES ? c : 1];
}

int word_count(float science, int level, uint8_t pool_size) {
    constexpr float MOST = 20, FEWEST = 5, FULL_SKILL = 100, FALL = MOST - FEWEST;
    const float needs = story::lock_needs(level), range = FULL_SKILL - needs, beyond = fminf(fmaxf(science - needs, 0), range);
    // Multiplied before it is divided: whole skills then meet whole words exactly.
    const int words = int(MOST - (range > 0 ? FALL * beyond / range : FALL / 2));
    return words < pool_size ? words : pool_size;
}

uint8_t likeness(const char *a, const char *b, uint8_t len) {
    uint8_t n = 0;
    for (uint8_t i = 0; i < len; ++i) n += uint8_t(a[i] == b[i]);
    return n;
}

// A pair of brackets is tried: either one wrong word goes away, or the attempts are full again.
void bracket_tried(Hack &h, int pair) {
    constexpr uint32_t RESTORES_ONE_IN = 5;
    if (pair < 0 || pair >= h.brackets || (h.used >> pair & 1)) return;
    h.used |= uint8_t(1u << pair);
    uint32_t wrong = ((1u << h.count) - 1) & ~uint32_t(h.removed) & ~(1u << h.secret);
    if (!wrong || next_rng(h.rng) % RESTORES_ONE_IN == 0) {
        h.attempts = ATTEMPTS;
        h.status = Hack::RESTORED;
        return;
    }
    // The lowest bit goes for each word that is passed over; the lowest one left is the word drawn.
    for (uint32_t skip = next_rng(h.rng) % uint32_t(std::popcount(wrong)); skip; --skip) wrong &= wrong - 1;
    h.removed |= 1u << std::countr_zero(wrong);
    h.status = Hack::DUD_GONE;
}

} // namespace

const char *hack_word(const Hack &h, int i, uint8_t &len) {
    const Pool &pl = pool_for(h.level);
    len = pl.len;
    if (i < 0 || i >= h.count) return "";
    return pl.data + uint32_t(h.words[i]) * pl.len;
}

void hack_begin(Menus &m, Story &s) {
    Hack &h = m.hack;
    memset(&h, 0, sizeof h);
    if (!s.is(m.of, Kind::PLACED)) {
        m.own = Page::NONE;
        return;
    }
    const story::Placed &p = rows_of<story::Placed>(s, story::PLACED)[s.index(m.of)];
    const Pool &pl = pool_for(p.lock);
    h.level = p.lock;
    h.attempts = ATTEMPTS;
    h.phase = Hack::GUESSING;
    h.status = Hack::READY;
    h.left = SHOWN;
    uint32_t rng = s.forms[m.of].id;
    if (!rng) rng = m.of;
    rng ^= 0x9e3779b9u;
    next_rng(rng);
    h.count = uint8_t(word_count(s.value(player_of(s), story::SCIENCE), p.lock, pl.count));
    if (!h.count) {
        m.own = Page::NONE;
        return;
    }
    uint8_t pick[MAX_WORDS];
    for (uint8_t i = 0; i < pl.count; ++i) pick[i] = i;
    for (int i = pl.count - 1; i > 0; --i) {
        const int j = int(next_rng(rng) % uint32_t(i + 1));
        const uint8_t tmp = pick[i];
        pick[i] = pick[j];
        pick[j] = tmp;
    }
    for (uint8_t i = 0; i < h.count; ++i) h.words[i] = pick[i];
    h.secret = uint8_t(next_rng(rng) % h.count);
    h.brackets = uint8_t(2 + (next_rng(rng) % 2));
    if (h.brackets > MAX_BRACKETS) h.brackets = MAX_BRACKETS;
    h.rng = rng;
}

void hack_step(Menus &m, Story &s, uint32_t p, float seconds) {
    Hack &h = m.hack;
    if (!h.count) {
        m.own = Page::NONE;
        return;
    }
    if (h.phase != Hack::GUESSING) {
        h.left -= seconds;
        if ((p & BUTTON_CIRCLE) || h.left <= 0.0f) {
            m.own = Page::NONE;
            if (h.phase == Hack::OPENED) s.activate(m.of, player_of(s));
        }
        return;
    }
    if (p & BUTTON_CIRCLE) {
        m.own = Page::NONE;
        return;
    }
    const int total = h.count + h.brackets;
    if (p & BUTTON_RIGHT) {
        if (m.at[0] < 10 && m.at[0] + 10 < h.count) m.at[0] = uint16_t(m.at[0] + 10);
        else if (m.at[0] >= h.count && m.at[0] + 1 < total) ++m.at[0];
    } else if (p & BUTTON_LEFT) {
        if (m.at[0] >= 10 && m.at[0] < h.count) m.at[0] = uint16_t(m.at[0] - 10);
        else if (m.at[0] > h.count) --m.at[0];
    } else {
        move(m.at[0], total, p);
    }
    if (!(p & BUTTON_CROSS)) return;
    if (m.at[0] >= h.count) return bracket_tried(h, m.at[0] - h.count);
    const uint8_t pick = uint8_t(m.at[0]);
    if (h.removed & (1u << pick)) return;
    if (pick == h.secret) {
        h.phase = Hack::OPENED;
        h.left = SHOWN;
        s.placed_now(m.of).flags |= story::OPEN;
        const int cls = story::lock_class(h.level);
        if (cls < story::LOCK_CLASSES) s.award(rows_of<float>(s, story::SETTINGS)[story::PICKED + cls]);
        return;
    }
    uint8_t len = 0;
    const char *guess = hack_word(h, pick, len);
    const char *target = hack_word(h, h.secret, len);
    h.last_like = likeness(guess, target, len);
    if (h.hist_count == 4) {
        memmove(h.hist_word, h.hist_word + 1, 3);
        memmove(h.hist_like, h.hist_like + 1, 3);
        h.hist_count = 3;
    }
    h.hist_word[h.hist_count] = pick;
    h.hist_like[h.hist_count] = h.last_like;
    ++h.hist_count;
    h.status = Hack::DENIED;
    if (h.attempts > 0) --h.attempts;
    if (h.attempts == 0) {
        h.phase = Hack::LOCKED_OUT;
        h.left = SHOWN;
        s.placed_now(m.of).flags |= story::HACK_LOCKED;
    }
}

void draw_hack(Pen &p) {
    const Menus &m = p.m;
    const Hack &h = m.hack;
    static const char *const hard[] = {"Very easy", "Easy", "Average", "Hard", "Very hard", ""};
    p.page(p.s.name_of(m.of), hard[story::lock_class(h.level)]);
    if (!h.count) return;
    // Status row: attempts pips + Science skill.
    p.write(LEFT + INSIDE, 76, "Attempts", 90, QUIET);
    for (uint8_t i = 0; i < ATTEMPTS; ++i) p.plain(LEFT + INSIDE + 92 + i * 18, 82, 12, 12, i < h.attempts ? CLAY : LINE);
    p.right(RIGHT - INSIDE - 42, 76, value_name(p.s, story::SCIENCE), 110, QUIET);
    p.number(RIGHT - INSIDE, 76, p.s.value(player_of(p.s), story::SCIENCE), CREAM);
    // Two columns of words (10 rows max).
    constexpr int X0 = LEFT + INSIDE, COL_W = 180, COL_GAP = 14, Y0 = 112;
    uint8_t len = 0;
    hack_word(h, 0, len);
    char dots[16];
    memset(dots, '.', len);
    dots[len] = 0;
    for (uint8_t i = 0; i < h.count; ++i) {
        const int col = i / 10, row = i % 10;
        const int x = X0 + col * (COL_W + COL_GAP), y = Y0 + row * ROW;
        const bool sel = m.at[0] == i && h.phase == Hack::GUESSING;
        if (sel) p.selected(x, y, COL_W, ROW);
        const bool gone = (h.removed & (1u << i)) != 0;
        if (gone) p.write(p.small, x + 8, y, dots, COL_W - 16, FAINT, len);
        else p.write(p.small, x + 8, y, hack_word(h, i, len), COL_W - 16, CREAM, len);
    }
    // Helper bracket pairs below words.
    constexpr int BY = 344, BW = 86;
    for (uint8_t b = 0; b < h.brackets; ++b) {
        const int x = X0 + b * 96;
        const bool sel = m.at[0] == h.count + b && h.phase == Hack::GUESSING;
        if (sel) p.selected(x, BY, BW, ROW);
        const bool used = (h.used & (1u << b)) != 0;
        p.write(x + 12, BY, used ? "...." : BRACKETS[b], BW - 20, used ? FAINT : TEAL);
    }
    // Right column: history + status.
    constexpr int RX = 446, RW = 140;
    p.plain(438, Y0, 2, 250, LINE);
    p.write(RX, Y0, "History", RW, QUIET);
    for (uint8_t i = 0; i < h.hist_count; ++i) {
        const int y = Y0 + 26 + i * 40;
        p.write(p.small, RX, y, hack_word(h, h.hist_word[i], len), RW, QUIET, len);
        char line[24];
        Words w(line, sizeof line);
        w.number(float(h.hist_like[i])), w.add(" of "), w.number(float(len)), w.add(" right");
        p.write(RX, y + 18, line, RW, CREAM);
    }
    const char *msg = h.phase == Hack::OPENED ? "It opens." : h.phase == Hack::LOCKED_OUT ? "Locked out." : h.status == Hack::DENIED ? "Wrong word" : h.status == Hack::DUD_GONE ? "One wrong word less." : h.status == Hack::RESTORED ? "All tries are back." : "Pick a word";
    const uint32_t mc = h.phase == Hack::OPENED || h.status == Hack::DUD_GONE || h.status == Hack::RESTORED ? TEAL : h.phase == Hack::LOCKED_OUT || h.status == Hack::DENIED ? HURT : QUIET;
    p.write(RX, 316, msg, RW, mc);
    const Pen::Hint hints[] = {{BUTTON_CROSS, "try", h.phase != Hack::GUESSING}, {BUTTON_CIRCLE, "leave", false}};
    p.hints(LEFT + INSIDE, BOTTOM - 28, hints, 2);
}

} // namespace menu

bool menus_activate(Menus &m, story::Story &s, story::Form f, story::Form by) {
    const story::Form me = menu::player_of(s);
    if (by == me && s.is(f, story::Kind::PLACED)) {
        if (!s.visible(f) || s.refuses(f)) return false;
        const story::Placed &p = menu::rows_of<story::Placed>(s, story::PLACED)[s.index(f)];
        const uint16_t flags = s.placed_now(f).flags;
        const bool is_term = p.type == story::PLACED_ACTIVATOR && p.other;
        const bool has_key = p.key && s.count_of(me, p.key) > 0;
        if (is_term && p.lock > 0 && story::lock_class(p.lock) < story::LOCK_CLASSES && !has_key && !(flags & story::OPEN)) {
            if (flags & story::HACK_LOCKED) {
                menus_tell(m, s, TOLD_LOCKED_OUT);
                return true;
            }
            if (s.shut(f) == story::Shut::OPEN) {
                if (m.own == Page::NONE) menus_open(m, Page::HACK, f);
                return true;
            }
        }
    }
    s.activate(f, by);
    return false;
}
