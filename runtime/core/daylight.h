// Outdoor day and night (way 1, laws 34.1-34.4): pure hour-based tint for land, sky, and actors,
// optional horizon gradient band, sky-batch detection without changing LAND00.DAT, and the single
// dark fade when HOUR jumps across rest/wait. Touches no hardware so PC tests share the exact math.
#pragma once
#include "room.h"

constexpr float DAY_REF_HOUR = 15.5f;
constexpr float DAY_JUMP_HOURS = 0.25f;
constexpr float DAY_FADE_HALF = 0.225f;       // 0.45 s total: 0 -> dark peak -> 0
constexpr float DAY_SKY_MIN_SPAN = 22500.0f;  // outdoors/src/sky.rs FAR / 4.0 (against.rs:56)
constexpr float DAY_BAND_FAR = 88000.0f;      // just inside sky dome FAR (90,000)
constexpr uint32_t DAY_MAX_SKY_TEX = 4;
constexpr uint32_t DAY_HORIZON_SIDES = 12;
constexpr uint32_t DAY_BAND_MAX_BATCHES = 2;  // 2 * 72 corners cap for clipped horizon band

struct DayLight {
    bool active;      // false when disabled, indoors, or exact 15:30 reference hour
    float land[3];    // [0.0, 1.0]: LAND00.DAT piece (7,11) has max vertex RGB [255, 247, 182]
    float sky[3];     // [0.0, 1.99]: sky dome vertices are (128, 128, 128)
    float actor[3];   // [0.0, MOST_TINT]: scales LandHeader::light even spot in play_show
    uint8_t bg[3];    // clear colour for begin()
    uint8_t band[4];  // horizon gradient RGBA (alpha 0..128; 0 skips band)
    float night;      // 0 daytime (07..18), ramps 18..20 & 05..07, 1 night (20..05)
};

struct DaySky {
    uint32_t textures[DAY_MAX_SKY_TEX];
    uint32_t count;
    bool has(uint32_t tex) const {
        for (uint32_t i = 0; i < count; ++i)
            if (textures[i] == tex) return true;
        return false;
    }
};

enum DayFadePhase : uint8_t { DAY_FADE_IDLE = 0, DAY_FADE_DARK = 1, DAY_FADE_BRIGHT = 2 };

struct DayFade {
    bool has_hour;
    uint8_t phase;
    uint8_t pad[2];
    float last_hour;
    float shown_hour;
    float target_hour;
    float timer;
};

float day_wrap_hour(float hour);
float day_hour_delta(float a, float b);
float day_night_factor(float hour);
DayLight day_eval(float hour, bool enabled, bool outdoors, const uint8_t default_bg[3]);
// The sky as it is drawn just above the land, at an hour that has no tint and no glow: measured in pictures of PCSX2.
constexpr uint8_t DAY_LOW_SKY[3] = {190, 179, 149};
constexpr float DAY_GLOW_LOW = 0.75f; // how much of the glow is left there: it goes from 6 degrees below to 18 above
// That sky at `hour`: in the tint of the sky, with the glow over it; continuous through 15:30.
void day_haze_color(float hour, uint8_t out[3]);
DaySky day_find_sky(const RoomHeader *room);

void day_fade_reset(DayFade &f);
void day_fade_step(DayFade &f, float hour, bool active, float dt);
float day_fade_alpha(const DayFade &f); // 0..1 (1 = full black at swap peak)
