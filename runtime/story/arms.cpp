// What people fight with and what protects them.
#include "story.h"

namespace story {

template <class T> static const T *halving(const T *all, uint32_t n, Form item) {
    uint32_t from = 0;
    while (n) {
        const uint32_t half = n / 2;
        if (all[from + half].item < item) from += half + 1, n -= half + 1;
        else n = half;
    }
    return all + from;
}

const Weapon *Story::weapon(Form item) const {
    static constexpr Weapon NONE = {0, WEAPON_HANDS, 0, 1, 0, 0, 0, 0, 100, 0, 0, 0, 0, 0, NO_BODY, 0, 0, 0};
    const Weapon *all = t<Weapon>(WEAPONS), *w = halving(all, count(file, WEAPONS), item);
    return item && w < all + count(file, WEAPONS) && w->item == item ? w : &NONE;
}

const Ammo *Story::rounds(Form item) const {
    const Ammo *all = t<Ammo>(AMMO), *a = halving(all, count(file, AMMO), item);
    return item && a < all + count(file, AMMO) && a->item == item ? a : nullptr;
}

const Throw *Story::thrown(Form item) const {
    const Throw *all = t<Throw>(THROWS), *a = halving(all, count(file, THROWS), item);
    return item && a < all + count(file, THROWS) && a->item == item ? a : nullptr;
}

const Item *Story::item(Form f) const { return is(f, Kind::ITEM) ? &t<Item>(ITEMS)[index(f)] : nullptr; }

// Goes through what somebody has: item, worn, whether it fell from a broken arm.
template <class F> static void each(const Story &s, Form who, F f) {
    if (!s.is(who, Kind::PLACED)) return;
    if (s.placed_now(who).flags & HAS_OWN) {
        for (int i = 0; i < s.state->held; ++i)
            if (s.state->item[i].who == who) f(s.state->item[i].item, s.state->item[i].worn != 0, s.state->item[i].loaded == FALLEN);
        return;
    }
    const Form base = s.base_of(who);
    if (!s.is(base, Kind::PERSON)) return;
    const Person &p = table<Person>(s.file, PERSONS)[s.index(base)];
    const uint16_t *links = table<uint16_t>(s.file, LINKS) + p.first_item;
    for (int i = 0; i < p.items; ++i) f(links[2 * i], true, false);
}

Form Story::wields(Form who) const {
    const bool me = person(who) == persons;
    Form best = 0;
    float most = -1;
    each(*this, who, [&](Form f, bool worn, bool fell) {
        const Item *it = item(f);
        if (!it || it->type != ITEM_WEAPON) return;
        const Weapon &w = *weapon(f);
        if (me ? !worn : (fell || w.flags & WEAPON_PLAYERS || (!it->damage && !w.pellets))) return;
        // Others take what hits hardest, and throw only when there is nothing else.
        const float value = float(it->damage) + (w.kind >= WEAPON_THROWN || w.kind == WEAPON_OTHER ? 0.0f : 1e5f);
        if (value > most) most = value, best = f;
    });
    return best ? best : t<Form>(KNOWN)[FISTS];
}

// Whether somebody has a thing of this kind on: what it wears, as `protection` and the page of belongings count it.
bool Story::has_on(Form who, Form item) const {
    bool on = false;
    each(*this, who, [&](Form f, bool worn, bool) { on |= f == item && worn; });
    return on;
}

bool Story::disarm(Form who) {
    const Form f = wields(who);
    if (person(who) == persons || !item(f) || weapon(f)->kind == WEAPON_HANDS || weapon(f)->flags & WEAPON_GROWN) return false; // it is a part of it
    own(who);
    Held *h = held_by(who, f);
    if (h) h->loaded = FALLEN;
    return h != nullptr;
}

int Story::grown(Form who, Form *out, int most) const {
    int n = 0;
    each(*this, who, [&](Form f, bool, bool) {
        const Item *it = item(f);
        if (!it || it->type != ITEM_WEAPON || n == most) return;
        const Weapon &w = *weapon(f);
        if (w.flags & WEAPON_GROWN && !(w.flags & WEAPON_PLAYERS) && w.kind >= WEAPON_PISTOL && w.kind <= WEAPON_LAUNCHER) out[n++] = f;
    });
    return n;
}

Form Story::rounds_of(Form who, Form weapon) const {
    const Item *it = item(weapon);
    if (!it || !it->ammo) return 0;
    if (is(it->ammo, Kind::ITEM)) return count_of(who, it->ammo) > 0 ? it->ammo : Form(0);
    if (!is(it->ammo, Kind::LIST)) return 0;
    const ListEntry &l = t<ListEntry>(LISTS)[index(it->ammo)];
    for (int i = 0; i < l.count; ++i) {
        const Form f = t<Form>(LINKS)[l.first + i];
        if (is(f, Kind::ITEM) && count_of(who, f) > 0) return f;
    }
    return 0;
}

void Story::protection(Form who, float &threshold, float &resistance) const {
    threshold = value(who, THRESHOLD), resistance = value(who, RESISTANCE);
    // One thing at each of the twenty places, the best first, the first of equals; only the player says themself what is worn.
    // Each thing chosen takes at least one place that was free, so it ends after twenty at the most.
    uint32_t used = 0;
    for (;;) {
        const Item *best = nullptr;
        each(*this, who, [&](Form f, bool worn, bool) {
            const Item *it = item(f);
            if (it && it->type == ITEM_WORN && worn && it->slots && !(it->slots & used) && (!best || it->armour > best->armour)) best = it;
        });
        if (!best) return;
        used |= best->slots;
        const float good = armour_good(condition(who, best->form));
        threshold += float(best->armour) / 10 * good, resistance += best->seconds * good;
    }
}

const Item *Story::on_body(Form who) const {
    const Item *best = nullptr;
    each(*this, who, [&](Form f, bool worn, bool) {
        const Item *it = item(f);
        if (it && it->type == ITEM_WORN && worn && it->body && (!best || it->armour > best->armour)) best = it;
    });
    return best;
}

} // namespace story
