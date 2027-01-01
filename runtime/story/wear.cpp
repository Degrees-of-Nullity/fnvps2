// How things are worn out (docs/invariants.md, 26). Of each kind that somebody has one is the used one: it is in use first and leaves last.
// Only what the player uses is worn; it keeps its condition in a chest and with a seller.
#include "story.h"

namespace story {

namespace {
// Below these a weapon does less (play/fight.cpp), and what is worn protects less: by so much of what is missing then.
constexpr float WEAPON_GOOD = 0.75f, ARMOUR_GOOD = 0.5f, ARMOUR_LESS = 0.8f;
} // namespace

float armour_good(float left) { return left < ARMOUR_GOOD ? 1 - (ARMOUR_GOOD - left) * ARMOUR_LESS : 1; }
float shot_costs(const Wear &w, const Wear *rounds) {
    const float v = rounds && !rounds->health ? w.costs.plus * rounds->costs.times + rounds->costs.plus : w.costs.plus;
    return v > 0 ? v : 0;
}
float hit_costs(const float *set, float through, float threshold) {
    const float v = set[ARMOUR_WEARS] * (through < threshold ? through : threshold);
    return v > 0 ? v : 0;
}

const Wear *Story::wears(Form f) const {
    const Wear *all = t<Wear>(WEARS);
    uint32_t from = 0, to = count(file, WEARS);
    while (from < to) {
        const uint32_t mid = (from + to) / 2;
        if (all[mid].item < f) from = mid + 1;
        else to = mid;
    }
    // Bare hands never wear, though the game gives them a health: ten blows would break them.
    return f && f != t<Form>(KNOWN)[FISTS] && from < count(file, WEARS) && all[from].item == f ? all + from : nullptr;
}

float Story::condition(Form who, Form f) const {
    for (int i = 0; i < state->worn; ++i)
        if (state->worn_now[i].who == who && state->worn_now[i].item == f) return state->worn_now[i].left;
    return 1;
}

void Story::set_worn(Form who, Form f, float left) {
    State &s = *state;
    int i = 0, best = 0;
    for (; i < s.worn && !(s.worn_now[i].who == who && s.worn_now[i].item == f); ++i)
        if (s.worn_now[i].left > s.worn_now[best].left) best = i;
    if (left >= 1) {
        if (i < s.worn) s.worn_now[i] = s.worn_now[--s.worn];
        return;
    }
    if (i == WORN_MOST) i = best;
    else if (i == s.worn) ++s.worn;
    s.worn_now[i] = {who, f, left > 0 ? left : 0};
}

Story::Worn Story::wear_out(Form who, Form f, float points) {
    const Wear *w = wears(f);
    if (!w || !w->health || !(points > 0) || count_of(who, f) <= 0) return Worn::SAME;
    const float was = condition(who, f), now = was - points / float(w->health), good = w->covers ? ARMOUR_GOOD : WEAPON_GOOD;
    set_worn(who, f, now);
    if (was > 0 && now <= 0) {
        // What is broken leaves the hand; clothes still cover.
        if (Held *h = held_by(who, f); h && h->worn && !w->covers) use(f);
        return Worn::BROKEN;
    }
    return was >= good && now < good ? Worn::LESS : Worn::SAME;
}

float Story::shot_costs(Form f, Form rounds) const {
    const Wear *w = wears(f);
    if (!w) return 0;
    const Change c = odds(POINT_ITEM_DMG, f);
    const float v = story::shot_costs(*w, wears(rounds)) * c.times + c.plus;
    return v > 0 ? v : 0;
}

Story::Worn Story::armour_struck(Form who, float through, float threshold, int covers, Form *what) {
    const float points = hit_costs(t<float>(SETTINGS), through, threshold);
    if (!(points > 0)) return Worn::SAME;
    // All that is worn and covers this part share the points. There can be one for each of the twenty places, so they are gone over twice.
    const auto covering = [&](auto found) {
        for (int i = 0; i < state->held; ++i) {
            const Held &h = state->item[i];
            const Wear *w = h.who == who && h.worn ? wears(h.item) : nullptr;
            if (w && w->covers & covers) found(h.item);
        }
    };
    int n = 0;
    covering([&](Form) { ++n; });
    Worn worst = Worn::SAME;
    covering([&](Form f) {
        if (const Worn now = wear_out(who, f, points / float(n)); now > worst) {
            worst = now;
            if (what) *what = f;
        }
    });
    return worst;
}

void Story::worn_goes(Form to, Form f, float left) {
    if (left < condition(to, f) && count_of(to, f) > 0) set_worn(to, f, left);
}

// Another one of the same kind is as new, so by NVForever's formula (docs/spec-notes/repair.md, 5) all of it is made good, whatever the skill.
bool Story::mendable(Form f) const {
    const Form me = t<Form>(KNOWN)[PLAYER];
    return condition(me, f) < 1 && count_of(me, f) > 1 && !needed(f); // it uses one up
}
bool Story::mend(Form f) {
    if (!mendable(f)) return false;
    const Form me = t<Form>(KNOWN)[PLAYER];
    give(me, f, -1, true);
    set_worn(me, f, 1);
    return true;
}

} // namespace story
