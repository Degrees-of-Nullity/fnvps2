#include "lock.h"
#include <math.h>

namespace story {

int lock_class(int level) { return level > 100 ? LOCK_CLASSES : level <= 0 ? 0 : (level - 1) / 25 + 1; }
float lock_needs(int level) { return float(lock_class(level)) * 25; }

namespace {

constexpr float SPAN_WIDTH[LOCK_CLASSES] = {30, 20, 12, 8, 5}; // degrees, by class
constexpr float TURN_RATE = 120, BACK_RATE = 240;              // degrees a second
constexpr float DEAD_AT = 45;                                  // so far beside the span the lock would not turn at all
constexpr float LEAST_TURN = 3;                                // but it always gives a little
constexpr float SPARE_POINTS = 100;                            // skill beyond the need that still helps
constexpr float SPARE_WIDENS = 1, SPARE_LASTS = 2;             // what all of those points add, as a share
constexpr float NEW_PIN_LASTS = 1;                             // seconds against the stop

float within(float value, float low, float high) { return fminf(fmaxf(value, low), high); }

// The skill beyond the need, as a share of what still helps.
float spare(int level, float skill) { return within(skill - lock_needs(level), 0, SPARE_POINTS) / SPARE_POINTS; }

// How far the lock turns with this pin; exactly LOCK_OPENS inside the span.
float reach(const LockWork &w) {
    const float beside = fmaxf(w.span_from - w.pin, w.pin - w.span_to);
    return beside <= 0 ? LOCK_OPENS : fmaxf(LOCK_OPENS * (1 - beside / DEAD_AT), LEAST_TURN);
}

LockWork::News snap(LockWork &w) {
    w.health = w.waited = 0;
    w.stopped = false;
    w.phase = --w.pins > 0 ? LockWork::WAITS : LockWork::NO_PINS;
    return LockWork::BREAKS;
}

LockWork::News force(LockWork &w, float seconds) {
    const float limit = reach(w);
    w.turn = fminf(w.turn + TURN_RATE * seconds, limit);
    if (w.turn < limit) return LockWork::NOTHING;
    if (limit >= LOCK_OPENS) {
        w.phase = LockWork::OPENED;
        return LockWork::OPENS;
    }
    const bool arrives = !w.stopped;
    w.stopped = true;
    w.health -= seconds / (NEW_PIN_LASTS * (1 + SPARE_LASTS * spare(w.level, w.skill)));
    if (w.health <= 0) return snap(w);
    return arrives ? LockWork::STOPS : LockWork::NOTHING;
}

} // namespace

LockWork lock_work(int level, float skill, int pins, float where) {
    const int kind = lock_class(level);
    const bool pickable = kind < LOCK_CLASSES; // the class above asks for its key
    const float width = pickable ? SPAN_WIDTH[kind] * (1 + SPARE_WIDENS * spare(level, skill)) : 0;
    const float room = PIN_TURNS - width, share = within(where, 0, 1);
    LockWork w{};
    w.phase = pickable && pins > 0 ? LockWork::PICKS : LockWork::NO_PINS;
    w.level = level, w.pins = pins, w.skill = skill;
    w.pin = PIN_TURNS / 2;
    w.health = 1;
    // Each end is measured from its own side, so that rounding never cuts off 0 or 180.
    w.span_from = room * share;
    w.span_to = PIN_TURNS - room * (1 - share);
    return w;
}

void LockWork::move(float by) {
    if (phase != PICKS || pressed || turn > 0) return;
    pin = within(pin + by, 0, PIN_TURNS);
}

LockWork::News LockWork::step(float seconds, bool held) {
    if (phase == OPENED) return NOTHING;
    pressed = held && phase == PICKS;
    if (pressed) return force(*this, seconds);
    stopped = false;
    turn = fmaxf(turn - BACK_RATE * seconds, 0);
    if (phase != WAITS) return NOTHING;
    waited += seconds;
    if (waited < NEW_PIN_AFTER) return NOTHING;
    phase = PICKS;
    health = 1;
    return NEW_PIN;
}

} // namespace story
