// Trading: the seller's goods on the left, the player's things on the right. One puts together what changes sides, both ways at once, and
// agrees to all of it. The story opens the page.
#include "menu_inner.h"

#include <string.h>

namespace menu {

static int first_of(const Menus &m, int side) { return side ? m.list_mine : 0; }
static int count_on(const Menus &m, int side) { return side ? m.list_count - m.list_mine : m.list_mine; }
static Form owner_of(const Story &s, int side) { return side ? player_of(s) : s.goods_of(s.state->trader); }

static void fill(Menus &m, const Story &s) {
    m.list_count = m.list_mine = 0;
    m.list_cut = false;
    memset(m.amount, 0, sizeof m.amount);
    m.balance = 0;
    list_items(m, s, owner_of(s, 0), s.state->trader);
    if (m.list_count > MENU_LIST / 2) m.list_count = MENU_LIST / 2, m.list_cut = true; // what the player has can always be seen
    m.list_mine = m.list_count;
    list_items(m, s, player_of(s), player_of(s));
    for (int side = 0; side < 2; ++side)
        if (m.at[side] >= count_on(m, side)) m.at[side] = uint16_t(count_on(m, side) ? count_on(m, side) - 1 : 0);
}

void trade_begin(Menus &m, Story &s) {
    fill(m, s);
    m.side = !m.list_mine;
}

// The first of what is to be sold that the player wears or holds, and has no other one of.
static Form worn_off(const Menus &m, const Story &s) {
    for (int i = m.list_mine; i < m.list_count; ++i)
        if (m.amount[i] && is_worn(s, m.list[i]) && m.amount[i] == s.count_of(player_of(s), m.list[i])) return m.list[i];
    return 0;
}

void trade_step(Menus &m, Story &s, uint32_t p) {
    if (p & BUTTON_CIRCLE && m.ask != ASK_KEEP) {
        s.close_menu();
        return;
    }
    const bool keeps = m.ask == ASK_KEEP;
    if (keeps) { // sell what one wears?
        if (p & BUTTON_CIRCLE) asks(m, ASK_NOTHING);
        if (!(p & BUTTON_CROSS)) return;
    }
    if (p & BUTTON_START && worn_off(m, s)) return asks(m, ASK_KEEP);
    if (p & BUTTON_START || keeps) {
        const story::Deal deal = s.trade(m.list, m.amount, m.list_count, m.list_mine);
        m.ask = uint8_t(deal);
        m.refused = REFUSED;
        if (deal == story::Deal::DONE) fill(m, s);
        return;
    }
    if (p & BUTTON_LEFT) m.side = 0;
    else if (p & BUTTON_RIGHT) m.side = 1;
    move(m.at[m.side], count_on(m, m.side), p);
    if (!(p & (BUTTON_CROSS | BUTTON_SQUARE | BUTTON_TRIANGLE)) || !count_on(m, m.side)) return;
    const int i = first_of(m, m.side) + m.at[m.side], has = s.count_of(owner_of(s, m.side), m.list[i]);
    uint16_t &n = m.amount[i];
    if (p & BUTTON_CROSS) n = uint16_t(n < has ? n + 1 : has);
    else if (p & BUTTON_TRIANGLE) n = uint16_t(n ? n - 1 : 0);
    else n = uint16_t(n < has ? has : 0);
    m.balance = s.balance(m.list, m.amount, m.list_count, m.list_mine);
    m.refused = 0;
}

void draw_trade(Pen &p) {
    constexpr int WIDE = 270, FIRST = 74, UNDER = THING_TOP + 2 * TEXT_ROW + 2;
    const Menus &m = p.m;
    const Story &s = p.s;
    const Form me = player_of(s), trader = s.state->trader, money = rows_of<Form>(s, story::KNOWN)[story::MONEY];
    const int purse[2] = {s.money_of(trader), s.count_of(me, money)};
    const char *name = s.name_of(trader);
    p.page(*name ? name : "Trade", "");
    for (int side = 0; side < 2; ++side) {
        const int x = side ? RIGHT - 10 - WIDE : LEFT + 10, first = first_of(m, side), count = count_on(m, side);
        const bool here = m.side == side;
        char t[64];
        Words w(t, sizeof t);
        money_text(w, s, purse[side]);
        p.write(x + 8, FIRST - 4, side ? "Yours" : "For sale", 110, here ? CREAM : FAINT);
        p.right(x + WIDE - 8, FIRST - 4, t, 140, m.refused > 0 && side && m.ask == uint8_t(story::Deal::POOR) ? HURT : QUIET);
        p.plain(x, FIRST + 20, WIDE, 2, here ? CLAY : LINE);
        if (!count) p.write(x + 8, FIRST + 26, "Nothing", WIDE - 16, FAINT);
        p.list(x, FIRST + 26, WIDE, count, here ? m.at[side] : -1, THINGS_SHOWN, [&](int i, int y, bool at, int width) {
            const Form f = m.list[first + i];
            const int has = s.count_of(owner_of(s, side), f), n = m.amount[first + i];
            const float price = s.price(f, !side);
            char t[32];
            Words w(t, sizeof t);
            if (n) w.number(float(n)), w.add(" of ");
            if (n || has > 1) w.number(float(has));
            if (side && is_worn(s, f)) p.plain(x + 6, y + 8, 7, 7, TEAL); // as in the bag
            if (n) { // arrow toward the other side: distinct shape from the worn square
                const int ax = x + 16;
                p.plain(ax + (side ? 4 : 0), y + 7, 2, 8, CLAY);
                p.plain(ax + 2, y + 8, 2, 6, CLAY);
                p.plain(ax + (side ? 0 : 4), y + 9, 2, 4, CLAY);
            }
            const int end = x + width - 8, room = width - 34 - 48 - (n ? 78 : has > 1 ? 40 : 0);
            char worth[16];
            Words v(worth, sizeof worth);
            v.number(price, price > 0 && price < 1 ? 1 : 0);
            p.right(end, y, worth, 44, at ? CREAM : QUIET);
            p.right(end - 48, y, t, 76, n ? TEAL : QUIET);
            p.write(x + 26, y, s.name_of(f), room, at || n ? CREAM : QUIET);
        });
    }
    char t[96];
    Words w(t, sizeof t);
    const int pays = m.balance > purse[0] ? purse[0] : m.balance;
    uint32_t color = CREAM;
    if (m.ask == ASK_KEEP) {
        const Form f = worn_off(m, s);
        w.add(f && s.item(f)->type == story::ITEM_WEAPON ? "Sell what you hold: " : "Sell what you wear: "), w.add(s.name_of(f)), w.add('?');
    } else if (m.refused > 0 && m.ask != uint8_t(story::Deal::DONE)) {
        color = HURT;
        w.add(m.ask == uint8_t(story::Deal::POOR) ? "You can't afford that." : m.ask == uint8_t(story::Deal::FULL) ? "There is no room for that." : "Choose something first.");
    } else if (m.balance) {
        w.add(m.balance < 0 ? "You pay " : "You get "), money_text(w, s, pays < 0 ? -pays : pays);
        if (pays < m.balance) w.add(", all they have");
    } else {
        w.add(m.refused > 0 ? "It's a deal." : m.list_cut ? "The list is cut short." : "");
    }
    p.right(RIGHT - INSIDE, UNDER, t, m.ask == ASK_KEEP ? 420 : 270, color);
    const int at = first_of(m, m.side) + m.at[m.side];
    const bool some = count_on(m, m.side) > 0;
    if (some) draw_thing(p, m.list[at], true, m.side);
    bool any = false;
    for (int i = 0; i < m.list_count; ++i) any |= m.amount[i] != 0;
    if (m.ask == ASK_KEEP) {
        const Pen::Hint yes[] = {{BUTTON_CROSS, "sell", !menus_hears(m)}, {BUTTON_CIRCLE, "go back", false}};
        return p.hints(LEFT + INSIDE, BOTTOM - 27, yes, 2);
    }
    const Pen::Hint h[] = {{BUTTON_CROSS, "add one", !some}, {BUTTON_TRIANGLE, "take back", !some || !m.amount[at]}, {BUTTON_SQUARE, "all, none", !some}, {BUTTON_START, "accept", !any}, {BUTTON_CIRCLE, "leave", false}};
    p.hints(LEFT + INSIDE, BOTTOM - 27, h, 5);
}

} // namespace menu
