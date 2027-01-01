// What is eaten, drunk and injected: what it gives at once, what comes second by second while it lasts, and what is only lent. The rules are
// NVForever's (docs/invariants.md, 21.12 to 21.19).
#include "story.h"
#include <math.h>
#include <string.h>

namespace story {

static bool limb(int v) { return v >= LIMB_FIRST && v <= LIMB_LAST; }

// The skill for it, as it is now.
double Story::potency(Form item) const {
    const Item &it = t<Item>(ITEMS)[index(item)];
    const float *set = t<float>(SETTINGS);
    const Form me = t<Form>(KNOWN)[PLAYER];
    double of = 1;
    if (it.aid & AID_MEDICINE) of *= set[MEDICINE_BASE] + double(set[MEDICINE_TIMES]) * value(me, MEDICINE) / 100;
    if (it.aid & AID_FOOD) of *= set[FOOD_BASE] + double(set[FOOD_TIMES]) * value(me, SURVIVAL) / 100;
    return of;
}

static float amount_of(const Dose &d, double potency) {
    const double n = d.how & DOSE_FIXED ? double(d.amount) : floor(d.amount * potency + 1e-9);
    return float(d.how & DOSE_TAKES ? -n : n);
}

static Working *working_on(State &s, uint32_t dose) {
    for (int i = 0; i < s.workings; ++i)
        if (s.working[i].dose == dose) return &s.working[i];
    return nullptr;
}

bool Story::holds_dose(uint32_t dose) const {
    const Form me = t<Form>(KNOWN)[PLAYER];
    return const_cast<Story *>(this)->holds(t<Dose>(DOSES)[dose].condition, me, me); // a condition only asks
}

int Story::gives(Form item, Gives *out, int most) const {
    if (!is(item, Kind::ITEM)) return 0;
    const Item &it = t<Item>(ITEMS)[index(item)];
    if (!it.doses) return 0;
    const double skilled = potency(item);
    int n = 0;
    for (uint32_t i = it.first_dose; i < uint32_t(it.first_dose) + it.doses; ++i) {
        const Dose &d = t<Dose>(DOSES)[i];
        const float amount = amount_of(d, skilled);
        if (amount == 0 || d.how & DOSE_COUNTS || !holds_dose(i)) continue;
        const uint8_t how = d.how & (DOSE_LENT | DOSE_LIMBS);
        int k = 0;
        while (k < n && !(out[k].value == d.value && out[k].seconds == d.seconds && (out[k].how & DOSE_LENT) == (how & DOSE_LENT))) ++k;
        if (k == most) break;
        if (k == n) out[n++] = {d.value, how, d.seconds, 0};
        out[k].amount += how & DOSE_LENT || !d.seconds ? amount : amount * float(d.seconds);
    }
    return n;
}

float Story::heals(Form item) const {
    Gives all[GIVES_MOST];
    float sum = 0;
    for (int i = gives(item, all, GIVES_MOST) - 1; i >= 0; --i)
        if (all[i].value == HEALTH && !(all[i].how & DOSE_LENT)) sum += all[i].amount;
    return sum;
}

float Story::mends(Form item, bool one) const {
    Gives all[GIVES_MOST];
    float sum = 0;
    for (int i = gives(item, all, GIVES_MOST) - 1; i >= 0; --i)
        if (all[i].how & DOSE_LIMBS && !all[i].seconds && all[i].amount > 0) sum += one || limb(all[i].value) ? all[i].amount : all[i].amount / 6;
    return sum;
}

float Story::still_heals() const {
    float sum = 0;
    for (int i = 0; i < state->workings; ++i) {
        const Working &w = state->working[i];
        const Dose &d = t<Dose>(DOSES)[w.dose];
        if (d.value == HEALTH && !(d.how & (DOSE_LENT | DOSE_COUNTS)) && w.amount > 0) sum += w.amount * (float(w.left) / TICKS);
    }
    return sum;
}

float Story::lent(int v) const {
    float sum = 0;
    for (int i = 0; i < state->workings; ++i)
        if (const Dose &d = t<Dose>(DOSES)[state->working[i].dose]; d.value == v && d.how & DOSE_LENT) sum += state->working[i].amount;
    return sum;
}

bool Story::has_room(Form item) const {
    const Item &it = t<Item>(ITEMS)[index(item)];
    int more = state->workings;
    for (uint32_t i = it.first_dose; i < uint32_t(it.first_dose) + it.doses; ++i)
        more += t<Dose>(DOSES)[i].seconds && !working_on(*state, i) && holds_dose(i);
    if (it.habit && it.chance && !has_habit(t<Habit>(HABITS)[it.habit - 1].form)) more += t<Habit>(HABITS)[it.habit - 1].doses; // in case it comes to that
    return more <= WORKING;
}

// No more is taken from an attribute or a skill than there is.
float Story::held_amount(const Dose &d, float amount) const {
    if (amount >= 0 || !((d.value >= STRENGTH && d.value <= LUCK) || (d.value >= BARTER && d.value <= SKILL_LAST))) return amount;
    const float has = uncut(d.value);
    return fmaxf(amount, has > 0 ? -has : 0.0f);
}

bool Story::has_habit(Form habit) const {
    for (int i = 0; i < state->workings; ++i)
        if (state->working[i].item == habit) return true;
    return false;
}

float Story::habit_chance(Form item) const {
    const Item &it = t<Item>(ITEMS)[index(item)];
    if (!it.habit || !it.chance) return 0; // it may still hold back what is missing
    for (uint32_t i = it.first_dose; i < uint32_t(it.first_dose) + it.doses; ++i) {
        if (!(t<Dose>(DOSES)[i].how & DOSE_COUNTS)) continue;
        const Working *w = working_on(*state, i);
        const float over = (w ? w->amount : 0) - t<float>(SETTINGS)[HABIT_FROM];
        return over > 0 ? fminf(over / 100, 1) : 0;
    }
    return float(it.chance) / 100;
}

void Story::set_habit(Form habit, bool on) {
    State &s = *state;
    if (!is(habit, Kind::HABIT) || has_habit(habit) == on) return;
    if (!on) {
        int n = 0;
        for (int i = 0; i < s.workings; ++i)
            if (s.working[i].item != habit) s.working[n++] = s.working[i];
        s.workings = uint16_t(n);
        return;
    }
    const Habit &h = t<Habit>(HABITS)[index(habit)];
    if (s.workings + h.doses > WORKING) return void(++faults);
    for (int i = 0; i < h.doses; ++i) s.working[s.workings++] = {habit, uint16_t(h.first_dose + i), 0, HELD_BACK};
    habits_go_on(habit);
    want(Do::HABIT, t<Form>(KNOWN)[PLAYER], habit);
}

// What is missing is missing only while nothing works of any aid that brings on this habit. Looked at when time goes on, as there; of a new one at once.
void Story::habits_go_on(Form only) {
    State &s = *state;
    for (int i = 0; i < s.workings; ++i) {
        Working &w = s.working[i];
        if (!is(w.item, Kind::HABIT) || (only && w.item != only)) continue;
        bool held = !holds_dose(w.dose);
        for (int k = 0; k < s.workings && !held; ++k) {
            const Item *it = item(s.working[k].item);
            held = it && it->habit == index(w.item) + 1 && !(t<Dose>(DOSES)[s.working[k].dose].how & DOSE_COUNTS);
        }
        if (held == (w.left == HELD_BACK)) continue;
        w.amount = 0;
        const Dose &d = t<Dose>(DOSES)[w.dose];
        if (!held) w.amount = held_amount(d, amount_of(d, 1));
        w.left = held ? HELD_BACK : WANTING;
    }
}

// `amount` of a dose that is not lent: all of it, or what came in this moment. `one`: the limb that it is used on, which gets all that is for limbs.
void Story::give_dose(const Dose &d, float amount, int one) {
    const Form me = t<Form>(KNOWN)[PLAYER];
    if (d.value == HEALTH && amount < 0) {
        const float has = value(me, HEALTH);
        if (placed_now(me).flags & GHOST || has <= 0) return;
        if (has + amount > 0) persons->damage -= amount;
        else kill(me, me);
        return;
    }
    if (one && d.how & DOSE_LIMBS && amount > 0) {
        change_damage(me, one, -amount);
        if (!limb(d.value)) change_damage(me, d.value, -amount);
        return;
    }
    change_damage(me, d.value, -amount);
    if (d.how & DOSE_LIMBS && amount > 0)
        for (int v = LIMB_FIRST; v <= LIMB_LAST; ++v)
            if (v != d.value) change_damage(me, v, limb(d.value) ? -amount : -amount / 6);
}

void Story::take(Form item, int limb) {
    State &s = *state;
    const Item &it = t<Item>(ITEMS)[index(item)];
    const double skilled = potency(item); // as it was before any of it worked
    for (uint32_t i = it.first_dose; i < uint32_t(it.first_dose) + it.doses; ++i) {
        const Dose &d = t<Dose>(DOSES)[i];
        if (!holds_dose(i)) continue;
        if (placed_now(t<Form>(KNOWN)[PLAYER]).flags & DEAD) break; // of the part before
        float amount = amount_of(d, skilled);
        if (!d.seconds) {
            give_dose(d, amount, limb);
            continue;
        }
        const uint32_t time = d.seconds * uint32_t(TICKS);
        if (Working *w = working_on(s, i)) { // the same again: longer, not stronger
            w->left = w->left + time < time ? 0xffffffff : w->left + time;
            if (d.how & DOSE_COUNTS) w->amount += amount;
            continue;
        }
        if (s.workings == WORKING) { // `has_room` was not asked, or a condition holds only since the part before
            ++faults;
            continue;
        }
        if (d.how & DOSE_LENT) amount = held_amount(d, amount);
        s.working[s.workings++] = {item, uint16_t(i), amount, time};
    }
    if (it.habit && !(placed_now(t<Form>(KNOWN)[PLAYER]).flags & DEAD)) {
        const Form habit = t<Habit>(HABITS)[it.habit - 1].form;
        if (!has_habit(habit) && float(random(10000)) < habit_chance(item) * 10000) set_habit(habit, true);
    }
    tell("taken", item);
}

void Story::aids_go_on(uint32_t ticks) {
    State &s = *state;
    const Form me = t<Form>(KNOWN)[PLAYER];
    if (!s.workings) return;
    habits_go_on();
    // What somebody's death begins now is for the next time.
    for (int i = 0, n = s.workings; i < n && !(placed_now(me).flags & DEAD);) { // nothing helps the dead
        const Working w = s.working[i];
        const Dose &d = t<Dose>(DOSES)[w.dose];
        if (is(w.item, Kind::HABIT)) {
            ++i;
            continue;
        }
        const bool over = ticks >= w.left, lends = d.how & DOSE_LENT;
        const float before = lends && over && d.value == HEALTH ? value(me, HEALTH) : 0;
        if (over) --n, memmove(s.working + i, s.working + i + 1, sizeof(Working) * size_t(--s.workings - i));
        else s.working[i++].left -= ticks;
        if (d.how & DOSE_COUNTS) continue;
        if (!lends) give_dose(d, w.amount * (float(over ? w.left : ticks) / TICKS));
        else if (before > 0 && value(me, HEALTH) <= 0) persons->damage += value(me, HEALTH) - fminf(before, 1); // nobody dies of what goes back
    }
}

void Story::harm_ends() {
    State &s = *state;
    int n = 0;
    for (int i = 0; i < s.workings; ++i) {
        const Working w = s.working[i];
        const bool harms = !is(w.item, Kind::HABIT) && t<Dose>(DOSES)[w.dose].value == HEALTH && (t<Dose>(DOSES)[w.dose].how & (DOSE_TAKES | DOSE_LENT)) == DOSE_TAKES;
        if (!harms) s.working[n++] = w;
    }
    s.workings = uint16_t(n);
}

} // namespace story
