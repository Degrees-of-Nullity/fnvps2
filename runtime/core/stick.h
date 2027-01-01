// The right stick, for looking (docs/invariants.md, 37.1). Only the pad calls it (`runtime/ee/pad.cpp`): the errands write where they
// look themselves, so they keep their digests. Without a console.
#pragma once

#include <math.h>

namespace core {

namespace stick_tune {
constexpr float DEAD = 0.25f;           // up to here a push is nothing, as ever
constexpr float WHOLE = 0.9f;           // from here a push is whole: its rise begins
constexpr float STAYS = 0.8f;           // and it stays whole until it is back under this
constexpr float BEGINS = 1.0f / 12.0f;  // where the rise begins, as a share of the speed
constexpr float RISE = 0.4f;            // seconds to the whole speed

// The rise at x, and what it summed from a to b: all from 0 to 1.
inline float rise(float x) {
    const bool over = x > 0.5f;
    const float y = over ? 1.0f - x : x, p = y * y * y * (6.0f * y * y - 15.0f * y + 10.0f);
    return over ? 1.0f - p : p;
}
namespace detail {
// What the rise summed from 0 to x, for x at most half way; and from x to 1, for x at least half way.
inline float low(float x) { return x * x * x * x * (x * x - 3.0f * x + 2.5f); }
inline float rest(float x) { const float y = 1.0f - x; return y - low(y); }
} // namespace detail
inline float summed(float a, float b) {
    using namespace detail;
    return a >= 0.5f ? rest(a) - rest(b) : b <= 0.5f ? low(b) - low(a) : 0.5f - low(a) - rest(b);
}
} // namespace stick_tune

// What one axis of the right stick has done since its rise began.
struct Stick {
    float rise = 0; // how far the rise has come, 0 to 1
    float side = 0; // the way it was pushed then: -1, 0 or 1
    bool whole = false; // it came over WHOLE and is still over STAYS
};

// The share of the speed of turning that one axis of the right stick gives during a picture of `dt` seconds while it is pushed `push`
// (-1 to 1, as the pad reads it; the other way gives the other sign).
//
//  - up to DEAD: nothing, and just behind it the turn begins at nothing;
//  - up to WHOLE: the square of the push's share of the way from DEAD to 1, at once: 0.5 gives a ninth, 0.9 gives three quarters;
//  - over WHOLE: that times a rise from BEGINS to 1 in RISE seconds.
//
// Let go, turned back, or back under STAYS: the rise begins again. The share is the mean over the picture (summed exactly), so 30 and 60
// pictures a second turn the same.
inline float stick_look(Stick &s, float push, float dt) {
    const float a = fabsf(push);
    if (a <= stick_tune::DEAD) return s = {}, 0.0f;
    const float part = fminf((a - stick_tune::DEAD) / (1.0f - stick_tune::DEAD), 1.0f), share = part * part;
    const float side = push < 0.0f ? -1.0f : 1.0f;
    if (s.side != side) s = {0.0f, side, false}; // turned back
    if (!s.whole && a > stick_tune::WHOLE) s.whole = true, s.rise = 0.0f; // let go before, or pushed harder: it begins
    if (s.whole && a < stick_tune::STAYS) s.whole = false, s.rise = 0.0f; // a small push now, at once
    if (!s.whole) return push < 0.0f ? -share : share;
    // The rise is x^3 (6 x^2 - 15 x + 10); its sum from 0 to x is x^4 (x^2 - 3 x + 2.5), and from 0 to 1 it is one half. Both are worked
    // out in the half of the way where they are small (each is the other's mirror), or their ends would drown in rounding.
    const float from = s.rise, to = fminf(from + fmaxf(dt, 0.0f) / stick_tune::RISE, 1.0f), span = to - from;
    s.rise = to;
    // The mean is the rise's sum over the picture, divided by the picture's length. Over a sliver the sum is too small to tell from its
    // rounding, and the rise half way along says as much.
    const float mean = span > 1e-3f ? fminf(fmaxf(stick_tune::summed(from, to) / span, 0.0f), 1.0f) : stick_tune::rise(from + 0.5f * span);
    const float speed = share * (stick_tune::BEGINS + (1.0f - stick_tune::BEGINS) * mean);
    return push < 0.0f ? -speed : speed; // no copysignf: nothing else of the console's code uses it
}

} // namespace core
