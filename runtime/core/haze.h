// Outdoor haze: a straight line from 28 m to 228 m. A desert haze of our own: the original's hides about 37 % at 228 m.
// The VU program evaluates F = clamp(255*far/(far-near) - 255*w/(far-near), 0, 255).
#pragma once

#include <stdint.h>

constexpr float HAZE_NEAR = 2048.0f;   // half a 4,096-unit cell, 28 m
constexpr float HAZE_FAR = 16384.0f;   // four cells, 228 m
constexpr float HAZE_SLOPE = -255.0f / (HAZE_FAR - HAZE_NEAR);
constexpr float HAZE_BASE = 255.0f * HAZE_FAR / (HAZE_FAR - HAZE_NEAR);
constexpr float HAZE_SHOOT_MAX = 5000.0f; // nobody sees another from farther outdoors, and only who sees fires
constexpr uint32_t HAZE_TAG_QWORD = 500, HAZE_BLEND_TAG_QWORD = 501;
// The one switch for outdoor haze. A test may override it to check law 35.1.
inline bool HAZE_ON = true;

inline float haze_fraction(float w) {
    if (!(w > HAZE_NEAR)) return 0.0f;
    if (w >= HAZE_FAR) return 1.0f;
    return (w - HAZE_NEAR) / (HAZE_FAR - HAZE_NEAR);
}
inline float haze_fog(float w) { return 255.0f * (1.0f - haze_fraction(w)); }
