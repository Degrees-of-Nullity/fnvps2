// Pure rules for regional weather, transitions, story overrides, time-of-day
// blending, haze/fog continuity, and save state (docs/weather.md,
// docs/invariants.md chapter 64). No console, no heap, no game place names.
#pragma once
#include <stdint.h>

namespace weather {

constexpr float CELL_SIZE = 4096.0f;
constexpr float DEFAULT_TIMESCALE = 30.0f;
constexpr float BASE_TRANS_HOURS = 0.01f;
constexpr float DELTA_TRANS_HOURS = 0.24f;
constexpr uint16_t DEFAULT_WEATHER_FORM = 0x4609; // fallback sentinel id when defined by world

enum WeatherClass : uint8_t {
    WEATHER_PLEASANT = 1,
    WEATHER_CLOUDY = 2,
    WEATHER_RAINY = 4,
    WEATHER_SNOW = 8,
};

enum WeatherTimeSlot : uint8_t {
    TIME_SUNRISE = 0,
    TIME_DAY = 1,
    TIME_SUNSET = 2,
    TIME_NIGHT = 3,
    TIME_HIGH_NOON = 4,
    TIME_MIDNIGHT = 5,
};

struct WeatherPoint {
    float x;
    float y;
};
static_assert(sizeof(WeatherPoint) == 8 && alignof(WeatherPoint) <= 4);

struct WeatherGlobal {
    uint16_t form;
    uint16_t pad;
    float value;
};
static_assert(sizeof(WeatherGlobal) == 8 && alignof(WeatherGlobal) <= 4);

struct WeatherEntry {
    uint16_t weather;
    uint16_t global;
    int32_t chance;
};
static_assert(sizeof(WeatherEntry) == 8 && alignof(WeatherEntry) <= 4);

struct WeatherRegion {
    uint16_t form;
    uint16_t worldspace;
    uint16_t priority;
    uint8_t flags; // bit 0 = weather override
    uint8_t entry_count;
    uint16_t point_offset;
    uint16_t point_count;
    uint16_t entry_offset;
    uint16_t pad;
};
static_assert(sizeof(WeatherRegion) == 16 && alignof(WeatherRegion) <= 4);

struct WeatherClimate {
    uint16_t form;
    uint8_t sunrise_begin; // 10-minute units (value / 6.0 hours)
    uint8_t sunrise_end;
    uint8_t sunset_begin;
    uint8_t sunset_end;
    uint8_t volatility;
    uint8_t entry_count;
    uint16_t entry_offset;
    uint16_t pad;
};
static_assert(sizeof(WeatherClimate) == 12 && alignof(WeatherClimate) <= 4);

struct WeatherDef {
    uint16_t form;
    uint8_t trans_delta;
    uint8_t sun_glare;
    uint8_t flags; // WeatherClass bitmask
    uint8_t has_six_times;
    uint8_t pad[2];
    float fog_day_near;
    float fog_day_far;
    float fog_night_near;
    float fog_night_far;
    float fog_day_power;
    float fog_night_power;
    uint8_t sky_upper[6][3];
    uint8_t sky_lower[6][3];
    uint8_t horizon[6][3];
    uint8_t fog[6][3];
    uint8_t ambient[6][3];
    uint8_t sunlight[6][3];
};
static_assert(sizeof(WeatherDef) == 140 && alignof(WeatherDef) <= 4);

struct WeatherBlendSnap {
    float sky_upper[3];
    float sky_lower[3];
    float horizon[3];
    float fog[3];
    float ambient[3];
    float sunlight[3];
    float fog_near;
    float fog_far;
    float fog_power;
    float sun_glare;
    uint8_t has_fog;
    uint8_t valid;
    uint8_t pad[2];
};
static_assert(sizeof(WeatherBlendSnap) == 92 && alignof(WeatherBlendSnap) <= 4);

struct WeatherSave {
    uint16_t current;
    uint16_t prev;
    uint16_t last_list_pick;
    uint16_t sampled_region;
    int16_t sampled_cell_x;
    int16_t sampled_cell_y;
    float fade;
    float override_seconds;
    float last_hour;
    uint32_t rng_lo;
    uint32_t rng_hi;
    uint8_t held;
    uint8_t script_active;
    uint8_t has_sample;
    uint8_t pad;
    int32_t last_hour_int;
    WeatherBlendSnap snap;
};
static_assert(sizeof(WeatherSave) == 132 && alignof(WeatherSave) <= 4);

struct WeatherState {
    uint16_t current;
    uint16_t prev;
    uint16_t last_list_pick;
    uint16_t sampled_region;
    uint16_t sampled_worldspace;
    uint16_t pad0;
    int16_t sampled_cell_x;
    int16_t sampled_cell_y;
    float fade;
    float override_seconds;
    float last_hour;
    uint32_t rng_lo;
    uint32_t rng_hi;
    uint32_t last_eligible_sig;
    uint8_t held;
    uint8_t script_active;
    uint8_t has_sample;
    uint8_t has_hour;
    int32_t last_hour_int;
    WeatherBlendSnap snap;
};
static_assert(sizeof(WeatherState) == 140 && alignof(WeatherState) <= 4);

struct WeatherSample {
    float sky_upper[3];
    float sky_lower[3];
    float horizon[3];
    float fog[3];
    float ambient[3];
    float sunlight[3];
    float fog_near;
    float fog_far;
    float fog_power;
    float sun_glare;
    float percent;
    float pleasant;
    float cloudy;
    uint8_t has_fog;
    uint8_t raining;
    uint8_t snowing;
    uint8_t valid;
};
static_assert(sizeof(WeatherSample) == 104 && alignof(WeatherSample) <= 4);

struct WeatherWorld {
    const WeatherDef *weathers;
    const WeatherClimate *climates;
    const WeatherRegion *regions;
    const WeatherEntry *entries;
    const WeatherPoint *points;
    const WeatherGlobal *globals;
    uint16_t weather_count;
    uint16_t climate_count;
    uint16_t region_count;
    uint16_t entry_count;
    uint16_t point_count;
    uint16_t global_count;
    uint16_t worldspace_climate; // active worldspace climate Form
    uint16_t default_weather;    // cold-start fallback Form (0 if none)
};

// 64.1: exact polygon containment (edges and vertices count as inside) and cell grid.
bool weather_point_in_polygon(float px, float py, const WeatherPoint *pts, uint16_t count);
void weather_cell_of(float x, float y, int16_t *out_cx, int16_t *out_cy);
uint16_t weather_region_at(const WeatherWorld &w, uint16_t worldspace, float x, float y);

// 64.3: fade duration in game hours.
float weather_transition_hours(uint8_t trans_delta, float override_seconds);

// 64.1-64.6: lifecycle, travel, story orders, save/load, and evaluation.
void weather_init(WeatherState &st, const WeatherWorld &w, uint16_t worldspace, float x, float y, float hour, uint64_t seed, bool indoors);
void weather_step(WeatherState &st, const WeatherWorld &w, uint16_t worldspace, float x, float y, float dt_game_hours, float hour, bool indoors);
void weather_travel(WeatherState &st, const WeatherWorld &w, uint16_t worldspace, float x, float y, float hour, bool indoors, bool same_world_climate_only);
void weather_set(WeatherState &st, const WeatherWorld &w, uint16_t weather_form, bool override_flag);
void weather_force(WeatherState &st, const WeatherWorld &w, uint16_t weather_form, bool override_flag);
void weather_release_override(WeatherState &st, const WeatherWorld &w);
void weather_set_transition_override(WeatherState &st, float seconds);
WeatherSave weather_save(const WeatherState &st);
void weather_load(WeatherState &st, const WeatherWorld &w, const WeatherSave &sv, uint16_t worldspace, float x, float y, float hour, bool indoors);
WeatherSample weather_eval(const WeatherState &st, const WeatherWorld &w, uint16_t worldspace, float hour, bool indoors);
float weather_wind_speed(bool indoors, float raw_wind);

} // namespace weather
