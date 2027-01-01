// Buying and selling (docs/belongings.md, 2): whose goods, which of them, for how much, and the trade itself. The rules are NVForever's.
#include <math.h>
#include <string.h>

#include "story.h"

namespace story {

namespace {

// The console's processor cuts off what a PC rounds, and a price may lie on a half. Both reckon with `double` alike; so each step is
// done with it and then made a `float`, which is what a PC does with `float` alone.
float times(float a, float b) { return float(double(a) * double(b)); }
float plus(float a, float b) { return float(double(a) + double(b)); }
float over(float a, float b) { return float(double(a) / double(b)); }

double whole(double v) { return floor(fabs(v) + 0.5) * (v < 0 ? -1 : 1); }

} // namespace

Form Story::goods_of(Form who) const {
    if (!is(who, Kind::PLACED)) return 0;
    const Placed &p = t<Placed>(PLACED)[index(who)];
    return p.type == PLACED_PERSON && p.other ? p.other : who;
}

bool Story::needed(Form item) const { return is(item, Kind::ITEM) && t<Item>(ITEMS)[index(item)].sold_as & NEEDED; }

// As in the original, ammunition weighs something only for who plays the harder way. That what a task needs weighs nothing is ours.
float Story::weight_of(Form item) const {
    if (!is(item, Kind::ITEM)) return 0;
    const Item &i = t<Item>(ITEMS)[index(item)];
    return i.sold_as & NEEDED || (i.type == ITEM_AMMO && !state->player.hardcore) ? 0 : i.weight;
}

float Story::carried(Form who) const {
    const bool light = who == t<Form>(KNOWN)[PLAYER] && odds(POINT_LIGHT_ITEM, 0).plus > 0;
    float sum = 0;
    for (int i = 0; i < state->held; ++i) {
        if (state->item[i].who != who) continue;
        const float each = weight_of(state->item[i].item);
        sum += (light && each <= 2.0f ? each * 0.5f : each) * float(state->item[i].count);
    }
    return sum;
}

// As NVForever's `World::encumbrance`: what is over by less than one is not over.
bool Story::burdened(Form who) const { return floorf(carried(who)) > value(who, CARRY_WEIGHT); }

bool Story::for_sale(Form who, Form item) const {
    if (!is(item, Kind::ITEM) || item == t<Form>(KNOWN)[MONEY]) return false;
    const uint16_t kind = t<Item>(ITEMS)[index(item)].sold_as;
    if (!kind || kind & NEEDED) return false;
    if (who == t<Form>(KNOWN)[PLAYER]) return true;
    const Form base = is(who, Kind::PLACED) ? base_of(who) : Form(0);
    if (!is(base, Kind::PERSON) || !(t<Person>(PERSONS)[index(base)].deals_in & kind)) return false;
    if (goods_of(who) != who) return true;
    // Without a chest: not what is worn, nor what is fought with.
    for (int i = 0; i < state->held; ++i)
        if (state->item[i].who == who && state->item[i].item == item && state->item[i].worn) return false;
    if (!(placed_now(who).flags & HAS_OWN) && t<Item>(ITEMS)[index(item)].type == ITEM_WORN) return false;
    return wields(who) != item;
}

float Story::price(Form item, bool player_buys) const {
    if (!is(item, Kind::ITEM)) return 0;
    const float *set = t<float>(SETTINGS) + (player_buys ? BUY_BASE : SELL_BASE);
    const float skill = value(t<Form>(KNOWN)[PLAYER], BARTER);
    float rate = plus(set[0], over(times(skill, set[1]), 100));
    rate = player_buys ? (rate > 1 ? rate : 1) : rate < 1 ? rate : 1;
    const float discount = over(float(state->discount), 100);
    const float p = times(float(t<Item>(ITEMS)[index(item)].value), times(rate, plus(1, player_buys ? -discount : discount)));
    if (!(p > 0)) return 0;
    return p < 1 ? over(float(whole(double(times(p, 10)))), 10) : float(floor(double(plus(p, 0.5f))));
}

int Story::money_of(Form who) const {
    const Form money = t<Form>(KNOWN)[MONEY], goods = goods_of(who);
    return count_of(who, money) + (goods != who ? count_of(goods, money) : 0);
}

int Story::balance(const uint16_t *item, const uint16_t *count, int n, int mine) const {
    double sum[2] = {0, 0};
    for (int i = 0; i < n; ++i)
        if (count[i]) sum[i >= mine] += double(price(item[i], i < mine)) * count[i];
    const double b = whole(sum[1] - sum[0]);
    return b > 1e9 ? 1000000000 : b < -1e9 ? -1000000000 : int(b);
}

// As many of `n` as there are, and how many those were. A file may name a thing twice, and `give` takes from one place at a time. The page shows
// all of it, so the single things are not announced: a hundred kinds would push other orders out.
int Story::move(Form from, Form to, Form item, int n) {
    const uint32_t before = wanted_end;
    const float left = condition(from, item);
    int sum = 0;
    for (int k; sum < n && (k = -give(from, item, sum - n)) > 0;) sum += k;
    give(to, item, sum);
    if (sum && !count_of(from, item)) worn_goes(to, item, left); // the used one leaves last
    wanted_end = before;
    return sum;
}

Deal Story::trade(const uint16_t *item, const uint16_t *count, int n, int mine) {
    const Form me = t<Form>(KNOWN)[PLAYER], money = t<Form>(KNOWN)[MONEY], who = state->trader, goods = goods_of(who);
    if (state->menu != BARTER_MENU || !goods || !money) return Deal::NOTHING;
    int pays = balance(item, count, n, mine); // to the player; below 0: by the player
    if (-pays > count_of(me, money)) return Deal::POOR;
    if (pays > money_of(who)) pays = money_of(who);
    // First everything is looked at, so that all of it is done or nothing.
    if (!own(me) || !own(goods) || !own(who)) return Deal::FULL;
    int fresh = 0;
    bool some = false;
    const auto has_room = [&](Form to, Form what, int comes) {
        const int has = count_of(to, what);
        fresh += !has;
        return has + comes <= 0xffff;
    };
    for (int i = 0; i < n; ++i) {
        if (!count[i]) continue;
        some = true;
        for (int k = i + 1; k < n; ++k)
            if (count[k] && item[k] == item[i] && (k < mine) == (i < mine)) return Deal::NOTHING;
        const Form from = i < mine ? goods : me, to = i < mine ? me : goods;
        if (!for_sale(i < mine ? who : me, item[i]) || count_of(from, item[i]) < count[i]) return Deal::NOTHING;
        if (!has_room(to, item[i], count[i])) return Deal::FULL;
    }
    if (!some) return Deal::NOTHING;
    if (pays && !has_room(pays > 0 ? me : goods, money, pays > 0 ? pays : -pays)) return Deal::FULL;
    if (state->held + fresh > HELD_MAX) return Deal::FULL;
    for (int i = 0; i < n; ++i) {
        if (!count[i]) continue;
        const Held *h = i < mine ? nullptr : held_by(me, item[i]);
        if (h && h->worn && h->count == count[i]) use(item[i]); // taken off first
        move(i < mine ? goods : me, i < mine ? me : goods, item[i], count[i]);
        if (i < mine) came(me, item[i]);
    }
    if (pays < 0) move(me, goods, money, -pays);
    if (pays > 0) move(who, me, money, pays - move(goods, me, money, pays)); // from the chest first, then out of the own pocket
    // One word for all of it: what the player gets, money before things, or else the first that they give away.
    Form what = pays > 0 ? money : Form(0);
    int more = pays > 0 ? pays : 0;
    for (int i = 0; i < n && !more; ++i)
        if (count[i]) what = item[i], more = i < mine ? count[i] : -count[i];
    want(Do::BELONGINGS, me, what, float(more));
    tell("traded", who, pays);
    hear();
    return Deal::DONE;
}

// A chest that refills holds again what it held in the beginning, whatever was put in.
void Story::refill() {
    const Placed *all = t<Placed>(PLACED);
    State &s = *state;
    for (uint32_t i = 0; i < count(file, PLACED); ++i) {
        const Form chest = all[i].type == PLACED_PERSON ? all[i].other : Form(0);
        if (!chest || !(placed_now(chest).flags & HAS_OWN)) continue;
        const Form kind = base_of(chest);
        if (!is(kind, Kind::THING) || !(t<Thing>(THINGS)[index(kind)].flags & THING_REFILLS)) continue;
        for (int k = 0; k < s.held;)
            if (s.item[k].who == chest) set_worn(chest, s.item[k].item, 1), s.item[k] = s.item[--s.held];
            else ++k;
        placed_now(chest).flags &= uint16_t(~HAS_OWN);
        want(Do::CHANGED, chest);
    }
}

} // namespace story
