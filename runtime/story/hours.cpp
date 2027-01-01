// Who moves the time, and what an hour of sleeping or waiting is (docs/invariants.md, chapter 28; the model is proofs/tla/Rest.tla).
#include <math.h>

#include "story.h"

namespace story {

namespace {
constexpr float MOST = 600; // hours at once: what a script makes of the clock's speed is no reason to count longer

// `low` keeps what is too little for the number as it is, until it is enough: a day has 170,000 pictures, and the hundredth day no place for one of them.
// It is in the save, so that a game goes on from there as the one that was not saved.
void add(float &to, int16_t &low, float unit, float more) {
    const float all = more + float(low) * unit, was = to;
    to = was + all;
    const float left = (all - (to - was)) / unit;
    low = left > -32767 && left < 32767 ? int16_t(left + (left < 0 ? -0.5f : 0.5f)) : int16_t(0); // 0: the number was none, or beyond all days
}
constexpr float HOUR_UNIT = 1.0f / (1 << 30) / 16, DAY_UNIT = 1.0f / (1 << 29); // 32767 of them are half of the least step at 23 hours, and at 2,047 days
} // namespace

// The one place that moves the calendar. A script may set the hour besides; the days that have gone by do not care.
void Story::time_goes(float hours) {
    const Form *known = t<Form>(KNOWN);
    if (!(hours > 0) || !is(known[HOUR], Kind::GLOBAL)) return;
    hours = fminf(hours, MOST);
    float &hour = globals[index(known[HOUR])];
    add(hour, state->hour_low, HOUR_UNIT, hours);
    if (!(hour < 24)) hour = fmodf(hour, 24);
    if (!(hour >= 0)) hour = 0; // a script may have made anything of it
    if (!is(known[DAYS], Kind::GLOBAL)) return;
    float &days = globals[index(known[DAYS])];
    const int was = to_whole(days);
    add(days, state->days_low, DAY_UNIT, hours / 24);
    const int now = to_whole(days);
    for (int d = now; d > was && d > now - 7; --d)
        if (d % 7 == 0 || d % 7 == 3) return refill(); // at one of the midnights between; twice would be no more
}

// So many seconds of play go by while the clock moves on by an hour.
float Story::hour_seconds() const {
    const Form scale = t<Form>(KNOWN)[TIME_SCALE];
    const float times = is(scale, Kind::GLOBAL) ? globals[index(scale)] : 0;
    return times >= 1 ? 3600 / times : 0;
}

// One hour, whole: nobody stops or saves in the middle of it. What counts seconds of play for itself stands still (scripts, speech, fades).
// A script of somebody's new plan may open something, or set the clock; the caller asks before the next hour.
void Story::rest_hour(bool sleeps) {
    const Form me = t<Form>(KNOWN)[PLAYER];
    runs = 0;
    time_goes(1);
    laid_wait(state->place);
    aids_go_on(uint32_t(hour_seconds() * TICKS));
    if (sleeps && !state->player.hardcore && !(placed_now(me).flags & DEAD)) {
        persons->damage = 0;
        for (int v = LIMB_FIRST; v <= LIMB_LAST; ++v) state->player.damage[v] = 0;
    }
    // Out of sight too, or who goes home at night from where the player sleeps would not be back in the morning.
    for (int i = 1; i < persons_count; ++i) {
        const PersonNow &p = persons[i];
        if (visible(p.placed) && !(placed_now(p.placed).flags & (DEAD | GONE))) choose_package(p.placed, !near(placed_now(p.placed).place));
    }
    tell("rest_hour", sleeps);
}

} // namespace story
