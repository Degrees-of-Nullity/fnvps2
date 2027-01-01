#include "shake.h"

#include <math.h>

namespace play {

namespace {
float clamp01(float v) { return v < 0.0f ? 0.0f : v > 1.0f ? 1.0f : v; }
} // namespace

void shake_clear(Shake &s) {
    s.left = 0.0f;
    s.small = 0;
    s.large = 0;
}

void shake_event(Shake &s, uint8_t small, uint8_t large, float seconds) {
    if (!s.enabled || !(seconds > 0.0f) || (!small && !large)) return;
    const float clamped = fminf(seconds, SHAKE_MOST);
    if (s.left <= 0.0f) s.small = s.large = 0;
    if (small) s.small = 1;
    if (large > s.large) s.large = large;
    if (clamped > s.left) s.left = clamped;
}

void shake_fire(Shake &s) {
    shake_event(s, 1, 70, 0.08f);
}

void shake_hit(Shake &s, float lost_fraction) {
    const float f = clamp01(lost_fraction * 4.0f) * 0.75f + 0.25f;
    shake_event(s, f > 0.4f ? 1 : 0, uint8_t(64.0f + 191.0f * f), 0.12f + 0.28f * f);
}

void shake_blast(Shake &s, float nearness) {
    const float f = clamp01(nearness);
    if (f <= 0.0f) return;
    shake_event(s, f > 0.5f ? 1 : 0, uint8_t(255.0f * f), 0.12f + 0.38f * f);
}

void shake_step(Shake &s, float dt, bool silence) {
    if (!s.enabled || silence) return shake_clear(s);
    if (s.left <= 0.0f) return shake_clear(s);
    s.left = fmaxf(s.left - fmaxf(dt, 0.0f), 0.0f);
    if (s.left <= 0.0f) shake_clear(s);
}

} // namespace play
