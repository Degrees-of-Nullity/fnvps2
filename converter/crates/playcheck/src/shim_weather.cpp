#include "weather.h"

extern "C" {

int w_point_in_polygon(float px, float py, const weather::WeatherPoint *pts, uint16_t count) {
    return weather::weather_point_in_polygon(px, py, pts, count) ? 1 : 0;
}
void w_cell_of(float x, float y, int16_t *out_cx, int16_t *out_cy) {
    weather::weather_cell_of(x, y, out_cx, out_cy);
}
uint16_t w_region_at(const weather::WeatherWorld *w, uint16_t worldspace, float x, float y) {
    return weather::weather_region_at(*w, worldspace, x, y);
}
float w_transition_hours(uint8_t trans_delta, float override_seconds) {
    return weather::weather_transition_hours(trans_delta, override_seconds);
}
void w_init(weather::WeatherState *st, const weather::WeatherWorld *w, uint16_t worldspace, float x, float y, float hour, uint64_t seed, int indoors) {
    weather::weather_init(*st, *w, worldspace, x, y, hour, seed, indoors != 0);
}
void w_step(weather::WeatherState *st, const weather::WeatherWorld *w, uint16_t worldspace, float x, float y, float dt_hours, float hour, int indoors) {
    weather::weather_step(*st, *w, worldspace, x, y, dt_hours, hour, indoors != 0);
}
void w_travel(weather::WeatherState *st, const weather::WeatherWorld *w, uint16_t worldspace, float x, float y, float hour, int indoors, int same_world_climate_only) {
    weather::weather_travel(*st, *w, worldspace, x, y, hour, indoors != 0, same_world_climate_only != 0);
}
void w_set(weather::WeatherState *st, const weather::WeatherWorld *w, uint16_t form, int ov) {
    weather::weather_set(*st, *w, form, ov != 0);
}
void w_force(weather::WeatherState *st, const weather::WeatherWorld *w, uint16_t form, int ov) {
    weather::weather_force(*st, *w, form, ov != 0);
}
void w_release_override(weather::WeatherState *st, const weather::WeatherWorld *w) {
    weather::weather_release_override(*st, *w);
}
void w_set_transition_override(weather::WeatherState *st, float seconds) {
    weather::weather_set_transition_override(*st, seconds);
}
void w_save(const weather::WeatherState *st, weather::WeatherSave *out) {
    *out = weather::weather_save(*st);
}
void w_load(weather::WeatherState *st, const weather::WeatherWorld *w, const weather::WeatherSave *sv, uint16_t worldspace, float x, float y, float hour, int indoors) {
    weather::weather_load(*st, *w, *sv, worldspace, x, y, hour, indoors != 0);
}
void w_eval(const weather::WeatherState *st, const weather::WeatherWorld *w, uint16_t worldspace, float hour, int indoors, weather::WeatherSample *out) {
    *out = weather::weather_eval(*st, *w, worldspace, hour, indoors != 0);
}
float w_wind_speed(int indoors, float raw_wind) {
    return weather::weather_wind_speed(indoors != 0, raw_wind);
}

} // extern "C"
