#include "daylight.h"
#include "chain.h"

#include <math.h>

namespace {

constexpr float DAY_SKY_MAX = 1.99f; // sky vertices are 128; 128 * 1.99 < 255

struct Key {
    float hour;
    float land[3];
    float sky[3];
    float actor[3];
    uint8_t bg[3];
    uint8_t band[4]; // horizon glow RGBA (0..255 RGB, 0..128 GS alpha)
};

// Derived from Places::day("WastelandNV", [-71190, 2163], h) (reports/day-and-night.md) normalized
// to 15.5, with a playable night floor so enemies stay readable in combat. 15.5 is exact identity.
constexpr Key KEYS[] = {
    { 0.0f, {0.26f, 0.31f, 0.42f}, {0.12f, 0.15f, 0.28f}, {0.44f, 0.48f, 0.58f}, { 22,  26,  46}, { 36,  48,  84, 34}},
    { 5.5f, {0.34f, 0.34f, 0.44f}, {0.22f, 0.21f, 0.34f}, {0.50f, 0.49f, 0.58f}, { 44,  42,  68}, { 96,  72, 108, 36}},
    { 6.5f, {0.78f, 0.66f, 0.56f}, {0.72f, 0.58f, 0.52f}, {0.84f, 0.74f, 0.66f}, {188, 148, 132}, {228, 152, 108, 44}},
    { 8.0f, {0.94f, 0.92f, 0.88f}, {0.94f, 0.94f, 0.92f}, {0.96f, 0.95f, 0.92f}, {224, 224, 198}, {238, 220, 180, 14}},
    {12.0f, {1.00f, 1.00f, 1.00f}, {1.00f, 1.00f, 1.00f}, {1.00f, 1.00f, 1.00f}, {245, 248, 210}, {194, 212, 228, 10}},
    {15.5f, {1.00f, 1.00f, 1.00f}, {1.00f, 1.00f, 1.00f}, {1.00f, 1.00f, 1.00f}, {255, 248, 178}, {  0,   0,   0,  0}},
    {18.0f, {0.96f, 0.91f, 0.84f}, {0.92f, 0.86f, 0.80f}, {0.98f, 0.93f, 0.87f}, {246, 224, 168}, {232, 176, 118, 20}},
    {19.5f, {0.76f, 0.56f, 0.46f}, {0.68f, 0.46f, 0.46f}, {0.82f, 0.66f, 0.58f}, {196, 128, 104}, {232, 124,  76, 48}},
    {22.0f, {0.26f, 0.31f, 0.42f}, {0.12f, 0.15f, 0.28f}, {0.44f, 0.48f, 0.58f}, { 22,  26,  46}, { 36,  48,  84, 34}},
};
constexpr uint32_t KEY_COUNT = sizeof(KEYS) / sizeof(KEYS[0]);

float clamp_f(float v, float lo, float hi) { return v < lo ? lo : v > hi ? hi : v; }
float mix_f(float a, float b, float t) { return a + (b - a) * t; }
uint8_t mix_u8(uint8_t a, uint8_t b, float t, uint8_t hi) {
    const float v = mix_f(float(a), float(b), t) + 0.5f;
    return uint8_t(clamp_f(v, 0.0f, float(hi)));
}

DayLight neutral(const uint8_t default_bg[3]) {
    DayLight out{};
    out.active = false;
    for (int i = 0; i < 3; ++i) {
        out.land[i] = out.sky[i] = out.actor[i] = 1.0f;
        out.bg[i] = default_bg ? default_bg[i] : uint8_t(0);
    }
    return out;
}

} // namespace

float day_wrap_hour(float hour) {
    if (!(hour - hour == 0.0f)) return DAY_REF_HOUR;
    float h = fmodf(hour, 24.0f);
    if (h < 0.0f) h += 24.0f;
    return h >= 24.0f ? 0.0f : h;
}

float day_hour_delta(float a, float b) {
    const float d = fabsf(day_wrap_hour(a) - day_wrap_hour(b));
    return d > 12.0f ? 24.0f - d : d;
}

float day_night_factor(float hour) {
    const float h = day_wrap_hour(hour);
    if (h >= 7.0f && h <= 18.0f) return 0.0f;
    if (h > 18.0f && h < 20.0f) return (h - 18.0f) * 0.5f;
    if (h > 5.0f && h < 7.0f) return (7.0f - h) * 0.5f;
    return 1.0f;
}

DayLight day_eval(float hour, bool enabled, bool outdoors, const uint8_t default_bg[3]) {
    const float h = day_wrap_hour(hour);
    if (!enabled || !outdoors || fabsf(h - DAY_REF_HOUR) < 1e-4f) return neutral(default_bg);
    uint32_t ia = KEY_COUNT - 1, ib = 0;
    float span = 24.0f - KEYS[ia].hour + KEYS[ib].hour;
    float off = h >= KEYS[ia].hour ? h - KEYS[ia].hour : h + (24.0f - KEYS[ia].hour);
    for (uint32_t i = 0; i + 1 < KEY_COUNT; ++i) {
        if (h >= KEYS[i].hour && h <= KEYS[i + 1].hour) {
            ia = i;
            ib = i + 1;
            span = KEYS[ib].hour - KEYS[ia].hour;
            off = h - KEYS[ia].hour;
            break;
        }
    }
    const float t = span > 0.0f ? clamp_f(off / span, 0.0f, 1.0f) : 0.0f;
    const Key &a = KEYS[ia];
    const Key &b = KEYS[ib];
    DayLight out{};
    out.active = true;
    for (int c = 0; c < 3; ++c) {
        out.land[c] = clamp_f(mix_f(a.land[c], b.land[c], t), 0.0f, 1.0f);
        out.sky[c] = clamp_f(mix_f(a.sky[c], b.sky[c], t), 0.0f, DAY_SKY_MAX);
        out.actor[c] = clamp_f(mix_f(a.actor[c], b.actor[c], t), 0.0f, MOST_TINT);
        out.bg[c] = mix_u8(a.bg[c], b.bg[c], t, 255);
        out.band[c] = mix_u8(a.band[c], b.band[c], t, 255);
    }
    out.band[3] = mix_u8(a.band[3], b.band[3], t, 128);
    out.night = day_night_factor(h);
    return out;
}

void day_haze_color(float hour, uint8_t out[3]) {
    const DayLight d = day_eval(hour, true, true, nullptr);
    const float glow = float(d.band[3]) / 128.0f * DAY_GLOW_LOW;
    for (int c = 0; c < 3; ++c) {
        const float low = float(DAY_LOW_SKY[c]) * d.sky[c];
        out[c] = uint8_t(clamp_f(mix_f(low, float(d.band[c]), glow) + 0.5f, 0.0f, 255.0f));
    }
}

DaySky day_find_sky(const RoomHeader *room) {
    DaySky out{};
    if (!room) return out;
    const auto *tex = room_table<RoomTexture>(room, room->texture_offset);
    const auto *batches = room_table<RoomBatch>(room, room->batch_offset);
    for (uint32_t i = 0; i < room->opaque_batches; ++i) {
        const RoomBatch &b = batches[i];
        const RoomTexture &t = tex[b.texture];
        if (t.width != 256 || t.height != 128 || t.kind != OPAQUE) continue;
        const float dx = b.max[0] - b.min[0], dy = b.max[1] - b.min[1], dz = b.max[2] - b.min[2];
        if (dx < DAY_SKY_MIN_SPAN && dy < DAY_SKY_MIN_SPAN && dz < DAY_SKY_MIN_SPAN) continue;
        if (!out.has(b.texture) && out.count < DAY_MAX_SKY_TEX) out.textures[out.count++] = b.texture;
    }
    return out;
}

void day_fade_reset(DayFade &f) {
    f = {};
    f.shown_hour = f.last_hour = f.target_hour = DAY_REF_HOUR;
}

void day_fade_step(DayFade &f, float hour, bool active, float dt) {
    if (!active) return day_fade_reset(f);
    const float h = day_wrap_hour(hour);
    const float step = dt > 0.0f && dt - dt == 0.0f ? dt : 0.0f;
    if (!f.has_hour) {
        f.has_hour = true;
        f.last_hour = f.shown_hour = f.target_hour = h;
        f.phase = DAY_FADE_IDLE;
        f.timer = 0.0f;
        return;
    }
    if (day_hour_delta(h, f.last_hour) > DAY_JUMP_HOURS) {
        if (f.phase == DAY_FADE_IDLE) {
            f.phase = DAY_FADE_DARK;
            f.timer = 0.0f;
            f.target_hour = h;
        } else if (f.phase == DAY_FADE_DARK) {
            f.target_hour = h;
        } else {
            f.shown_hour = f.target_hour = h;
        }
    }
    f.last_hour = h;
    if (f.phase == DAY_FADE_IDLE) {
        f.shown_hour = h;
    } else if (f.phase == DAY_FADE_DARK) {
        f.timer += step;
        if (f.timer >= DAY_FADE_HALF) {
            f.timer = DAY_FADE_HALF;
            f.shown_hour = f.target_hour;
            f.phase = DAY_FADE_BRIGHT;
        }
    } else {
        f.timer += step;
        if (f.timer >= 2.0f * DAY_FADE_HALF) {
            f.timer = 0.0f;
            f.shown_hour = h;
            f.phase = DAY_FADE_IDLE;
        }
    }
}

float day_fade_alpha(const DayFade &f) {
    if (f.phase == DAY_FADE_IDLE) return 0.0f;
    if (f.phase == DAY_FADE_DARK) return clamp_f(f.timer / DAY_FADE_HALF, 0.0f, 1.0f);
    return clamp_f(2.0f - f.timer / DAY_FADE_HALF, 0.0f, 1.0f);
}
