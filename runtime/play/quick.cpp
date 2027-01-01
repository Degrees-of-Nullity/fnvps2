#include "quick.h"

namespace play {

using story::Form;

static bool is(const story::Story &s, Form f, uint8_t type) {
    const story::Item *it = f ? s.item(f) : nullptr;
    return it && it->type == type;
}

int quick_at(const Quick &q, Form weapon) {
    for (int i = 0; weapon && i < QUICK; ++i)
        if (q.weapon[i] == weapon) return i;
    return -1;
}

bool quick_usable(const story::Story &s, Form weapon) {
    const Form me = story::table<Form>(s.file, story::KNOWN)[story::PLAYER];
    return is(s, weapon, story::ITEM_WEAPON) && s.count_of(me, weapon) > 0 && s.condition(me, weapon) > 0;
}

int quick_goes(const Quick &q, const story::Story &s, Form hand, int way) {
    const int at = quick_at(q, hand);
    if (at < 0 && quick_usable(s, q.weapon[q.last])) return q.last; // back to where one was
    for (int n = 0, i = at < 0 ? q.last : at; n < QUICK; ++n) {
        i = (i + way + QUICK) % QUICK;
        if (quick_usable(s, q.weapon[i])) return i;
    }
    return -1;
}

void quick_book(Quick &q, Form weapon) {
    if (const int at = quick_at(q, weapon); at >= 0) q.last = uint8_t(at);
}

bool quick_choose(Quick &q, const story::Story &s, Form thing) {
    if (is(s, thing, story::ITEM_AID)) return q.aid = q.aid == thing ? Form(0) : thing, true;
    if (!is(s, thing, story::ITEM_WEAPON)) return true;
    if (const int at = quick_at(q, thing); at >= 0) return q.weapon[at] = 0, true;
    for (Form &w : q.weapon)
        if (!w) return w = thing, true;
    // All are taken: the first that waits for something gone waits no more. The bag does not show what is gone, so nobody could take it away there.
    const Form me = story::table<Form>(s.file, story::KNOWN)[story::PLAYER];
    for (Form &w : q.weapon)
        if (s.count_of(me, w) < 1) return w = thing, true;
    return false;
}

void quick_right(Quick &q, const story::Story &s) {
    for (int i = 0; i < QUICK; ++i)
        if (!is(s, q.weapon[i], story::ITEM_WEAPON) || quick_at(q, q.weapon[i]) < i) q.weapon[i] = 0;
    if (!is(s, q.aid, story::ITEM_AID)) q.aid = 0;
    if (q.last >= QUICK) q.last = 0;
}

} // namespace play
