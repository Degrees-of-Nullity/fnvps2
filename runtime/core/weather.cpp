#include "weather.h"
#include <math.h>
#include <stdint.h>

namespace weather {
namespace {

float clampf(float v, float lo, float hi) {
    if (!isfinite(v)) return lo;
    return v < lo ? lo : v > hi ? hi : v;
}

float lerpf(float a, float b, float t) { return a + (b - a) * t; }

float wrap_hour(float h) {
    if (!isfinite(h)) return 12.0f;
    float r = fmodf(h, 24.0f);
    if (r < 0.0f) r += 24.0f;
    return r >= 24.0f ? 0.0f : r;
}

uint64_t splitmix64_next(uint32_t &lo, uint32_t &hi) {
    uint64_t s = (uint64_t(hi) << 32) | uint64_t(lo);
    s += 0x9e3779b97f4a7c15ULL;
    lo = uint32_t(s & 0xffffffffULL);
    hi = uint32_t(s >> 32);
    uint64_t z = s;
    z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9ULL;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebULL;
    return z ^ (z >> 31);
}

float global_val(const WeatherWorld &w, uint16_t form) {
    if (!form || !w.globals) return 0.0f;
    for (uint16_t i = 0; i < w.global_count; ++i) {
        if (w.globals[i].form == form) return w.globals[i].value;
    }
    return 0.0f;
}

const WeatherDef *find_weather(const WeatherWorld &w, uint16_t form) {
    if (!form || !w.weathers) return nullptr;
    for (uint16_t i = 0; i < w.weather_count; ++i) {
        if (w.weathers[i].form == form) return &w.weathers[i];
    }
    return nullptr;
}

const WeatherClimate *find_climate(const WeatherWorld &w, uint16_t form) {
    if (!form || !w.climates) return nullptr;
    for (uint16_t i = 0; i < w.climate_count; ++i) {
        if (w.climates[i].form == form) return &w.climates[i];
    }
    return nullptr;
}

const WeatherRegion *find_region(const WeatherWorld &w, uint16_t form) {
    if (!form || !w.regions) return nullptr;
    for (uint16_t i = 0; i < w.region_count; ++i) {
        if (w.regions[i].form == form) return &w.regions[i];
    }
    return nullptr;
}

struct ActiveList {
    uint16_t owner;
    const WeatherEntry *entries;
    uint16_t count;
};

ActiveList active_list_for(const WeatherState &st, const WeatherWorld &w) {
    if (st.sampled_region != 0) {
        const WeatherRegion *r = find_region(w, st.sampled_region);
        if (r && w.entries && uint32_t(r->entry_offset) + uint32_t(r->entry_count) <= uint32_t(w.entry_count)) {
            return ActiveList{r->form, w.entries + r->entry_offset, r->entry_count};
        }
    }
    const WeatherClimate *c = find_climate(w, w.worldspace_climate);
    if (c && w.entries && uint32_t(c->entry_offset) + uint32_t(c->entry_count) <= uint32_t(w.entry_count)) {
        return ActiveList{c->form, w.entries + c->entry_offset, c->entry_count};
    }
    return ActiveList{0, nullptr, 0};
}

bool list_contains(const ActiveList &list, uint16_t form) {
    if (!form || !list.entries) return false;
    for (uint16_t i = 0; i < list.count; ++i) {
        if (list.entries[i].weather == form) return true;
    }
    return false;
}

uint32_t eligible_signature(const WeatherWorld &w, const ActiveList &list, bool &out_has_gated) {
    out_has_gated = false;
    for (uint16_t i = 0; i < list.count; ++i) {
        const WeatherEntry &e = list.entries[i];
        if (e.global != 0 && global_val(w, e.global) != 0.0f) {
            out_has_gated = true;
            break;
        }
    }
    uint32_t h = 2166136261u;
    h = (h ^ uint32_t(list.owner)) * 16777619u;
    for (uint16_t i = 0; i < list.count; ++i) {
        const WeatherEntry &e = list.entries[i];
        const bool is_gated_open = (e.global != 0 && global_val(w, e.global) != 0.0f);
        const bool eligible = out_has_gated ? is_gated_open : (e.global == 0);
        if (eligible) {
            h = (h ^ uint32_t(i + 1)) * 16777619u;
            h = (h ^ uint32_t(e.weather)) * 16777619u;
        }
    }
    return h;
}

uint16_t roll_list(WeatherState &st, const WeatherWorld &w, const ActiveList &list, uint32_t &out_sig) {
    bool has_gated = false;
    out_sig = eligible_signature(w, list, has_gated);
    uint16_t eligible_count = 0;
    uint64_t total_chance = 0;
    for (uint16_t i = 0; i < list.count; ++i) {
        const WeatherEntry &e = list.entries[i];
        const bool is_gated_open = (e.global != 0 && global_val(w, e.global) != 0.0f);
        const bool eligible = has_gated ? is_gated_open : (e.global == 0);
        if (!eligible || e.weather == 0) continue;
        ++eligible_count;
        if (e.chance > 0) total_chance += uint64_t(e.chance);
    }
    if (eligible_count == 0) return w.default_weather;

    const uint64_t rnd = splitmix64_next(st.rng_lo, st.rng_hi);
    if (total_chance > 0) {
        const uint64_t target = rnd % total_chance;
        uint64_t acc = 0;
        for (uint16_t i = 0; i < list.count; ++i) {
            const WeatherEntry &e = list.entries[i];
            const bool is_gated_open = (e.global != 0 && global_val(w, e.global) != 0.0f);
            const bool eligible = has_gated ? is_gated_open : (e.global == 0);
            if (!eligible || e.weather == 0 || e.chance <= 0) continue;
            acc += uint64_t(e.chance);
            if (target < acc) return e.weather;
        }
    }
    const uint16_t pick_idx = uint16_t(rnd % uint64_t(eligible_count));
    uint16_t seen = 0;
    for (uint16_t i = 0; i < list.count; ++i) {
        const WeatherEntry &e = list.entries[i];
        const bool is_gated_open = (e.global != 0 && global_val(w, e.global) != 0.0f);
        const bool eligible = has_gated ? is_gated_open : (e.global == 0);
        if (!eligible || e.weather == 0) continue;
        if (seen == pick_idx) return e.weather;
        ++seen;
    }
    return w.default_weather;
}

void snap_to(WeatherState &st, uint16_t target) {
    st.current = target;
    st.prev = 0;
    st.fade = 1.0f;
    st.snap = WeatherBlendSnap{};
}

void start_fade(WeatherState &st, const WeatherWorld &w, uint16_t target) {
    if (!target) return;
    const bool fading = (st.prev != 0 || st.snap.valid != 0);
    if (!fading && target == st.current) return;
    if (fading && target == st.current) return;

    if (!st.snap.valid && st.prev != 0 && target == st.prev) {
        // Reversing back to outgoing weather: flip fade = 1 - fade.
        const uint16_t old_cur = st.current;
        st.current = target;
        const float nf = clampf(1.0f - st.fade, 0.0f, 1.0f);
        if (nf >= 1.0f) {
            st.prev = 0;
            st.fade = 1.0f;
        } else {
            st.prev = old_cur;
            st.fade = nf;
        }
        return;
    }

    if (fading && st.fade > 0.0f && st.fade < 1.0f) {
        // Third sky mid-fade: snapshot exact currently shown blended values.
        const WeatherSample cur_shown = weather_eval(st, w, st.sampled_worldspace, st.last_hour, false);
        WeatherBlendSnap snap{};
        for (int i = 0; i < 3; ++i) {
            snap.sky_upper[i] = cur_shown.sky_upper[i];
            snap.sky_lower[i] = cur_shown.sky_lower[i];
            snap.horizon[i] = cur_shown.horizon[i];
            snap.fog[i] = cur_shown.fog[i];
            snap.ambient[i] = cur_shown.ambient[i];
            snap.sunlight[i] = cur_shown.sunlight[i];
        }
        snap.fog_near = cur_shown.fog_near;
        snap.fog_far = cur_shown.fog_far;
        snap.fog_power = cur_shown.fog_power;
        snap.sun_glare = cur_shown.sun_glare;
        snap.has_fog = cur_shown.has_fog;
        snap.valid = cur_shown.valid;
        st.snap = snap;
        st.prev = st.current;
        st.current = target;
        st.fade = 0.0f;
        return;
    }

    if (fading && st.fade == 0.0f) {
        // Nothing of the interrupted target was shown yet: keep outgoing state and retarget.
        st.current = target;
        if (!st.snap.valid && st.current == st.prev) {
            st.prev = 0;
            st.fade = 1.0f;
        }
        return;
    }

    st.prev = st.current ? st.current : target;
    st.current = target;
    st.snap = WeatherBlendSnap{};
    st.fade = (st.prev == st.current) ? 1.0f : 0.0f;
    if (st.fade >= 1.0f) st.prev = 0;
}

void advance_fade(WeatherState &st, const WeatherWorld &w, float dt_hours) {
    if ((st.prev == 0 && !st.snap.valid) || !(dt_hours > 0.0f) || !isfinite(dt_hours)) return;
    const WeatherDef *cur = find_weather(w, st.current);
    const uint8_t td = cur ? cur->trans_delta : uint8_t(255);
    const float dur = weather_transition_hours(td, st.override_seconds);
    if (!(dur > 0.0f)) {
        snap_to(st, st.current);
        return;
    }
    st.fade += dt_hours / dur;
    if (st.fade >= 1.0f || !isfinite(st.fade)) {
        st.fade = 1.0f;
        st.prev = 0;
        st.snap = WeatherBlendSnap{};
    }
}

struct EvalOne {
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
};

void blend_rgb(float out[3], const uint8_t a[3], const uint8_t b[3], float t) {
    for (int i = 0; i < 3; ++i) out[i] = lerpf(float(a[i]), float(b[i]), t);
}

EvalOne eval_single(const WeatherDef &def, float hour, float sr_b, float sr_e, float ss_b, float ss_e) {
    const float h = wrap_hour(hour);
    const float mid_sr = 0.5f * (sr_b + sr_e);
    const float mid_ss = 0.5f * (ss_b + ss_e);
    const uint8_t noon_slot = def.has_six_times ? TIME_HIGH_NOON : TIME_DAY;

    const float kh[9] = {0.0f, sr_b, mid_sr, sr_e, 12.0f, ss_b, mid_ss, ss_e, 24.0f};
    const uint8_t ks[9] = {
        TIME_NIGHT, TIME_NIGHT, TIME_SUNRISE, TIME_DAY, noon_slot,
        TIME_DAY, TIME_SUNSET, TIME_NIGHT, TIME_NIGHT,
    };

    int seg = 0;
    for (int i = 0; i < 8; ++i) {
        if (h >= kh[i] && h <= kh[i + 1]) {
            seg = i;
            break;
        }
    }
    const float span = kh[seg + 1] - kh[seg];
    const float t = (span > 1e-6f) ? clampf((h - kh[seg]) / span, 0.0f, 1.0f) : 0.0f;
    const uint8_t sa = ks[seg];
    const uint8_t sb = ks[seg + 1];

    EvalOne out{};
    blend_rgb(out.sky_upper, def.sky_upper[sa], def.sky_upper[sb], t);
    blend_rgb(out.sky_lower, def.sky_lower[sa], def.sky_lower[sb], t);
    blend_rgb(out.horizon, def.horizon[sa], def.horizon[sb], t);
    blend_rgb(out.fog, def.fog[sa], def.fog[sb], t);
    blend_rgb(out.ambient, def.ambient[sa], def.ambient[sb], t);
    blend_rgb(out.sunlight, def.sunlight[sa], def.sunlight[sb], t);
    out.sun_glare = float(def.sun_glare) / 54.0f;

    // Unset fog range fallback (far <= near -> use opposite range; if both unset -> no fog).
    const bool day_ok = isfinite(def.fog_day_near) && isfinite(def.fog_day_far) && (def.fog_day_far > def.fog_day_near);
    const bool night_ok = isfinite(def.fog_night_near) && isfinite(def.fog_night_far) && (def.fog_night_far > def.fog_night_near);
    if (!day_ok && !night_ok) {
        out.has_fog = 0;
        return out;
    }
    const float dn = day_ok ? def.fog_day_near : def.fog_night_near;
    const float df = day_ok ? def.fog_day_far : def.fog_night_far;
    const float nn = night_ok ? def.fog_night_near : def.fog_day_near;
    const float nf = night_ok ? def.fog_night_far : def.fog_day_far;
    const float dp = day_ok ? def.fog_day_power : def.fog_night_power;
    const float np = night_ok ? def.fog_night_power : def.fog_day_power;

    float day_weight = 0.0f;
    if (h >= sr_e && h <= ss_b) day_weight = 1.0f;
    else if (h > sr_b && h < sr_e) day_weight = clampf((h - sr_b) / (sr_e - sr_b), 0.0f, 1.0f);
    else if (h > ss_b && h < ss_e) day_weight = clampf((ss_e - h) / (ss_e - ss_b), 0.0f, 1.0f);

    out.fog_near = lerpf(nn, dn, day_weight);
    out.fog_far = lerpf(nf, df, day_weight);
    out.fog_power = lerpf(np, dp, day_weight);
    out.has_fog = 1;
    return out;
}

} // namespace

// 64.1: exact collinear segment check (inside) + even-odd ray cast.
bool weather_point_in_polygon(float px, float py, const WeatherPoint *pts, uint16_t count) {
    if (!pts || count < 3 || !isfinite(px) || !isfinite(py)) return false;
    const double dx = double(px);
    const double dy = double(py);
    bool inside = false;
    for (uint16_t i = 0, j = uint16_t(count - 1); i < count; j = i++) {
        const double ax = double(pts[j].x);
        const double ay = double(pts[j].y);
        const double bx = double(pts[i].x);
        const double by = double(pts[i].y);

        const double ex = bx - ax;
        const double ey = by - ay;
        const double cross = (dx - ax) * ey - (dy - ay) * ex;
        const double len = sqrt(ex * ex + ey * ey);
        const double eps = 1e-6 * (len > 1.0 ? len : 1.0);
        const double minx = ax < bx ? ax : bx;
        const double maxx = ax > bx ? ax : bx;
        const double miny = ay < by ? ay : by;
        const double maxy = ay > by ? ay : by;
        if (fabs(cross) <= eps && dx >= minx - 1e-6 && dx <= maxx + 1e-6 && dy >= miny - 1e-6 && dy <= maxy + 1e-6) {
            return true;
        }

        if ((ay > dy) != (by > dy)) {
            const double ix = ex * (dy - ay) / ey + ax;
            if (dx < ix) inside = !inside;
        }
    }
    return inside;
}

void weather_cell_of(float x, float y, int16_t *out_cx, int16_t *out_cy) {
    auto cell = [](float v) -> int16_t {
        if (!isfinite(v)) return 0;
        const float c = floorf(v / CELL_SIZE);
        if (c < -32768.0f) return int16_t(-32768);
        if (c > 32767.0f) return int16_t(32767);
        return int16_t(c);
    };
    if (out_cx) *out_cx = cell(x);
    if (out_cy) *out_cy = cell(y);
}

uint16_t weather_region_at(const WeatherWorld &w, uint16_t worldspace, float x, float y) {
    if (!w.regions || !w.points) return 0;
    uint16_t best_form = 0;
    uint16_t best_prio = 0;
    for (uint16_t i = 0; i < w.region_count; ++i) {
        const WeatherRegion &r = w.regions[i];
        if (r.worldspace != worldspace || (r.flags & 1u) == 0 || r.point_count < 3) continue;
        if (uint32_t(r.point_offset) + uint32_t(r.point_count) > uint32_t(w.point_count)) continue;
        if (!weather_point_in_polygon(x, y, w.points + r.point_offset, r.point_count)) continue;
        if (best_form == 0 || r.priority > best_prio || (r.priority == best_prio && r.form < best_form)) {
            best_form = r.form;
            best_prio = r.priority;
        }
    }
    return best_form;
}

float weather_transition_hours(uint8_t trans_delta, float override_seconds) {
    if (isfinite(override_seconds) && override_seconds > 0.0f) {
        return override_seconds * DEFAULT_TIMESCALE / 3600.0f;
    }
    return BASE_TRANS_HOURS + DELTA_TRANS_HOURS * (float(trans_delta) / 255.0f);
}

void weather_init(WeatherState &st, const WeatherWorld &w, uint16_t worldspace, float x, float y, float hour, uint64_t seed, bool indoors) {
    st = WeatherState{};
    st.rng_lo = uint32_t(seed & 0xffffffffULL);
    st.rng_hi = uint32_t(seed >> 32);
    st.last_hour = wrap_hour(hour);
    st.last_hour_int = int32_t(floorf(st.last_hour));
    st.has_hour = 1;
    st.sampled_worldspace = worldspace;
    weather_cell_of(x, y, &st.sampled_cell_x, &st.sampled_cell_y);
    st.has_sample = 1;
    if (!indoors) {
        st.sampled_region = weather_region_at(w, worldspace, x, y);
        const ActiveList list = active_list_for(st, w);
        const uint16_t pick = roll_list(st, w, list, st.last_eligible_sig);
        st.last_list_pick = pick ? pick : w.default_weather;
        snap_to(st, st.last_list_pick ? st.last_list_pick : w.default_weather);
    } else {
        st.sampled_region = 0;
        const ActiveList list = active_list_for(st, w);
        bool hg = false;
        st.last_eligible_sig = eligible_signature(w, list, hg);
        st.last_list_pick = w.default_weather;
        snap_to(st, w.default_weather);
    }
}

void weather_step(WeatherState &st, const WeatherWorld &w, uint16_t worldspace, float x, float y, float dt_game_hours, float hour, bool indoors) {
    st.last_hour = wrap_hour(hour);
    advance_fade(st, w, dt_game_hours);
    if (indoors) return;

    int16_t cx = 0;
    int16_t cy = 0;
    weather_cell_of(x, y, &cx, &cy);
    bool list_changed = false;
    if (!st.has_sample || st.sampled_worldspace != worldspace || cx != st.sampled_cell_x || cy != st.sampled_cell_y) {
        const uint16_t old_region = st.sampled_region;
        st.sampled_worldspace = worldspace;
        st.sampled_cell_x = cx;
        st.sampled_cell_y = cy;
        st.sampled_region = weather_region_at(w, worldspace, x, y);
        st.has_sample = 1;
        if (st.sampled_region != old_region) list_changed = true;
    }

    const ActiveList list = active_list_for(st, w);
    bool has_gated = false;
    const uint32_t sig = eligible_signature(w, list, has_gated);
    const bool eligible_changed = (sig != st.last_eligible_sig);

    const int32_t h_int = int32_t(floorf(st.last_hour));
    bool whole_hour_roll = false;
    if (!st.has_hour || h_int != st.last_hour_int) {
        st.last_hour_int = h_int;
        st.has_hour = 1;
        const WeatherClimate *c = find_climate(w, w.worldspace_climate);
        if (c && c->volatility > 0) {
            const uint64_t r = splitmix64_next(st.rng_lo, st.rng_hi) % 255ULL;
            if (r < uint64_t(c->volatility)) whole_hour_roll = true;
        }
    }

    if (list_changed || eligible_changed || whole_hour_roll) {
        const uint16_t pick = roll_list(st, w, list, st.last_eligible_sig);
        st.last_list_pick = pick ? pick : w.default_weather;
        if (!st.held && st.last_list_pick != 0) {
            st.script_active = 0;
            start_fade(st, w, st.last_list_pick);
        }
    }
}

void weather_travel(WeatherState &st, const WeatherWorld &w, uint16_t worldspace, float x, float y, float hour, bool indoors, bool same_world_climate_only) {
    st.last_hour = wrap_hour(hour);
    st.last_hour_int = int32_t(floorf(st.last_hour));
    st.has_hour = 1;
    if (!same_world_climate_only) {
        st.sampled_worldspace = worldspace;
        weather_cell_of(x, y, &st.sampled_cell_x, &st.sampled_cell_y);
        st.has_sample = 1;
        if (!indoors) st.sampled_region = weather_region_at(w, worldspace, x, y);
    }
    const ActiveList list = active_list_for(st, w);
    const uint16_t pick = roll_list(st, w, list, st.last_eligible_sig);
    st.last_list_pick = pick ? pick : w.default_weather;
    if (!st.held && !indoors) {
        st.script_active = 0;
        snap_to(st, st.last_list_pick);
    }
}

void weather_set(WeatherState &st, const WeatherWorld &w, uint16_t weather_form, bool override_flag) {
    if (!weather_form) return;
    st.held = override_flag ? 1 : 0;
    st.script_active = 1;
    start_fade(st, w, weather_form);
}

void weather_force(WeatherState &st, const WeatherWorld &, uint16_t weather_form, bool override_flag) {
    if (!weather_form) return;
    st.held = override_flag ? 1 : 0;
    st.script_active = 1;
    snap_to(st, weather_form);
}

void weather_release_override(WeatherState &st, const WeatherWorld &w) {
    if (!st.held) return;
    st.held = 0;
    st.script_active = 0;
    const uint16_t pick = st.last_list_pick ? st.last_list_pick : w.default_weather;
    if (pick) start_fade(st, w, pick);
}

void weather_set_transition_override(WeatherState &st, float seconds) {
    st.override_seconds = (isfinite(seconds) && seconds > 0.0f) ? seconds : 0.0f;
}

WeatherSave weather_save(const WeatherState &st) {
    WeatherSave sv{};
    sv.current = st.current;
    sv.prev = st.prev;
    sv.last_list_pick = st.last_list_pick;
    sv.sampled_region = st.sampled_region;
    sv.sampled_cell_x = st.sampled_cell_x;
    sv.sampled_cell_y = st.sampled_cell_y;
    sv.fade = st.fade;
    sv.override_seconds = st.override_seconds;
    sv.last_hour = st.last_hour;
    sv.rng_lo = st.rng_lo;
    sv.rng_hi = st.rng_hi;
    sv.held = st.held;
    sv.script_active = st.script_active;
    sv.has_sample = st.has_sample;
    sv.last_hour_int = st.last_hour_int;
    sv.snap = st.snap;
    return sv;
}

void weather_load(WeatherState &st, const WeatherWorld &w, const WeatherSave &sv, uint16_t worldspace, float x, float y, float hour, bool indoors) {
    st = WeatherState{};
    st.rng_lo = sv.rng_lo;
    st.rng_hi = sv.rng_hi;
    st.override_seconds = (isfinite(sv.override_seconds) && sv.override_seconds > 0.0f) ? sv.override_seconds : 0.0f;
    st.sampled_worldspace = worldspace;
    weather_cell_of(x, y, &st.sampled_cell_x, &st.sampled_cell_y);
    st.has_sample = 1;
    st.last_hour = wrap_hour(hour);
    st.last_hour_int = int32_t(floorf(st.last_hour));
    st.has_hour = 1;
    st.sampled_region = indoors ? sv.sampled_region : weather_region_at(w, worldspace, x, y);

    const ActiveList list = active_list_for(st, w);
    const uint16_t pick = roll_list(st, w, list, st.last_eligible_sig);
    st.last_list_pick = pick ? pick : w.default_weather;

    const float clamped_fade = isfinite(sv.fade) ? clampf(sv.fade, 0.0f, 1.0f) : 1.0f;
    const bool valid_fade = ((sv.prev != 0 || sv.snap.valid != 0) && clamped_fade < 1.0f);

    if (sv.held != 0 && sv.current != 0) {
        st.held = 1;
        st.script_active = 1;
        st.current = sv.current;
        st.prev = valid_fade ? sv.prev : 0;
        st.fade = valid_fade ? clamped_fade : 1.0f;
        st.snap = (valid_fade && sv.snap.valid) ? sv.snap : WeatherBlendSnap{};
        return;
    }
    if (sv.current != 0 && list_contains(list, sv.current)) {
        st.held = 0;
        st.script_active = sv.script_active ? 1 : 0;
        st.current = sv.current;
        st.prev = valid_fade ? sv.prev : 0;
        st.fade = valid_fade ? clamped_fade : 1.0f;
        st.snap = (valid_fade && sv.snap.valid) ? sv.snap : WeatherBlendSnap{};
        return;
    }
    snap_to(st, st.last_list_pick ? st.last_list_pick : w.default_weather);
}

WeatherSample weather_eval(const WeatherState &st, const WeatherWorld &w, uint16_t, float hour, bool indoors) {
    WeatherSample out{};
    const WeatherDef *cur = find_weather(w, st.current);
    if (!cur) return out;

    const WeatherClimate *c = find_climate(w, w.worldspace_climate);
    const float sr_b = c ? float(c->sunrise_begin) / 6.0f : 6.0f;
    const float sr_e = c ? float(c->sunrise_end) / 6.0f : 8.0f;
    const float ss_b = c ? float(c->sunset_begin) / 6.0f : 18.0f;
    const float ss_e = c ? float(c->sunset_end) / 6.0f : 20.0f;

    const EvalOne ec = eval_single(*cur, hour, sr_b, sr_e, ss_b, ss_e);
    const bool fading = (st.prev != 0 || st.snap.valid != 0);
    const float pct = !fading ? 1.0f : clampf(st.fade, 0.0f, 1.0f);

    bool has_ep = false;
    EvalOne ep{};
    if (fading && pct < 1.0f) {
        if (st.snap.valid) {
            for (int i = 0; i < 3; ++i) {
                ep.sky_upper[i] = st.snap.sky_upper[i];
                ep.sky_lower[i] = st.snap.sky_lower[i];
                ep.horizon[i] = st.snap.horizon[i];
                ep.fog[i] = st.snap.fog[i];
                ep.ambient[i] = st.snap.ambient[i];
                ep.sunlight[i] = st.snap.sunlight[i];
            }
            ep.fog_near = st.snap.fog_near;
            ep.fog_far = st.snap.fog_far;
            ep.fog_power = st.snap.fog_power;
            ep.sun_glare = st.snap.sun_glare;
            ep.has_fog = st.snap.has_fog;
            has_ep = true;
        } else if (const WeatherDef *prv = find_weather(w, st.prev)) {
            ep = eval_single(*prv, hour, sr_b, sr_e, ss_b, ss_e);
            has_ep = true;
        }
    }

    if (has_ep) {
        for (int i = 0; i < 3; ++i) {
            out.sky_upper[i] = lerpf(ep.sky_upper[i], ec.sky_upper[i], pct);
            out.sky_lower[i] = lerpf(ep.sky_lower[i], ec.sky_lower[i], pct);
            out.horizon[i] = lerpf(ep.horizon[i], ec.horizon[i], pct);
            out.fog[i] = lerpf(ep.fog[i], ec.fog[i], pct);
            out.ambient[i] = lerpf(ep.ambient[i], ec.ambient[i], pct);
            out.sunlight[i] = lerpf(ep.sunlight[i], ec.sunlight[i], pct);
        }
        out.sun_glare = lerpf(ep.sun_glare, ec.sun_glare, pct);
        if (ep.has_fog && ec.has_fog) {
            out.fog_near = lerpf(ep.fog_near, ec.fog_near, pct);
            out.fog_far = lerpf(ep.fog_far, ec.fog_far, pct);
            out.fog_power = lerpf(ep.fog_power, ec.fog_power, pct);
            out.has_fog = 1;
        } else if (ec.has_fog) {
            out.fog_near = ec.fog_near;
            out.fog_far = ec.fog_far;
            out.fog_power = ec.fog_power * pct;
            out.has_fog = 1;
        } else if (ep.has_fog) {
            out.fog_near = ep.fog_near;
            out.fog_far = ep.fog_far;
            out.fog_power = ep.fog_power * (1.0f - pct);
            out.has_fog = 1;
        }
    } else {
        for (int i = 0; i < 3; ++i) {
            out.sky_upper[i] = ec.sky_upper[i];
            out.sky_lower[i] = ec.sky_lower[i];
            out.horizon[i] = ec.horizon[i];
            out.fog[i] = ec.fog[i];
            out.ambient[i] = ec.ambient[i];
            out.sunlight[i] = ec.sunlight[i];
        }
        out.fog_near = ec.fog_near;
        out.fog_far = ec.fog_far;
        out.fog_power = ec.fog_power;
        out.sun_glare = ec.sun_glare;
        out.has_fog = ec.has_fog;
    }

    const bool settled = (!fading && pct >= 1.0f);
    out.percent = pct;
    out.pleasant = (cur->flags & WEATHER_PLEASANT) ? pct : 0.0f;
    out.cloudy = (cur->flags & WEATHER_CLOUDY) ? pct : 0.0f;
    out.raining = (!indoors && settled && (cur->flags & WEATHER_RAINY)) ? 1 : 0;
    out.snowing = (!indoors && settled && (cur->flags & WEATHER_SNOW)) ? 1 : 0;
    out.valid = 1;
    return out;
}

float weather_wind_speed(bool indoors, float raw_wind) {
    if (indoors || !isfinite(raw_wind) || raw_wind < 0.0f) return 0.0f;
    return raw_wind;
}

} // namespace weather
