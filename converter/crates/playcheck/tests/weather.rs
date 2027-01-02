//! Tests for regional weather rules (laws 64.1 to 64.6). No place names appear here.

use playcheck::weather::{
    self as ww, WeatherClimate, WeatherDef, WeatherEntry, WeatherGlobal, WeatherPoint,
    WeatherRegion, World, CELL_SIZE, TIME_DAY, TIME_HIGH_NOON, TIME_MIDNIGHT, TIME_NIGHT,
    TIME_SUNRISE, TIME_SUNSET, WEATHER_CLOUDY, WEATHER_PLEASANT, WEATHER_RAINY, WEATHER_SNOW,
};

fn approx(a: f32, b: f32, eps: f32) -> bool {
    (a - b).abs() <= eps
}

fn pt(x: f32, y: f32) -> WeatherPoint {
    WeatherPoint { x, y }
}

fn solid_def(form: u16, trans_delta: u8, flags: u8, rgb: [u8; 3]) -> WeatherDef {
    WeatherDef {
        form,
        trans_delta,
        sun_glare: 54,
        flags,
        has_six_times: 1,
        fog_day_near: 100.0,
        fog_day_far: 1000.0,
        fog_night_near: 50.0,
        fog_night_far: 500.0,
        fog_day_power: 0.6,
        fog_night_power: 0.4,
        sky_upper: [rgb; 6],
        sky_lower: [rgb; 6],
        horizon: [rgb; 6],
        fog: [rgb; 6],
        ambient: [rgb; 6],
        sunlight: [rgb; 6],
        pad: [0; 2],
    }
}

fn sample_world() -> World {
    // Three synthetic weathers: 10 (clear/pleasant, td=255), 20 (cloudy, td=120), 30 (rainy, td=0), 40 (night clear, td=15).
    let w10 = solid_def(10, 255, WEATHER_PLEASANT, [200, 180, 140]);
    let w20 = solid_def(20, 120, WEATHER_CLOUDY, [100, 110, 120]);
    let w30 = solid_def(30, 0, WEATHER_RAINY, [40, 50, 70]);
    let w40 = solid_def(40, 15, WEATHER_PLEASANT, [20, 24, 48]);
    let w50 = solid_def(50, 255, WEATHER_SNOW, [220, 230, 245]);

    // Climate 100 (world 1): w40 gated by global 500, w10 ungated.
    // Region 200 (world 1, priority 100, override=1): covers x in [2000..6000], y in [0..4000], lists w20.
    // Region 201 (world 1, priority 100, override=1): overlaps x in [4500..6000], y in [0..4000] (higher Form -> loses tie to 200).
    // Region 202 (world 1, priority 200, override=0): non-overriding -> ignored!
    // Region 203 (world 1, priority 150, override=1): covers x in [5000..6000], y in [2000..4000], lists w30.
    let points = vec![
        // Region 200 (0..4)
        pt(2000.0, 0.0), pt(6000.0, 0.0), pt(6000.0, 4000.0), pt(2000.0, 4000.0),
        // Region 201 (4..8)
        pt(4500.0, 0.0), pt(6000.0, 0.0), pt(6000.0, 4000.0), pt(4500.0, 4000.0),
        // Region 202 (8..12)
        pt(0.0, 0.0), pt(1000.0, 0.0), pt(1000.0, 1000.0), pt(0.0, 1000.0),
        // Region 203 (12..16)
        pt(5000.0, 2000.0), pt(6000.0, 2000.0), pt(6000.0, 4000.0), pt(5000.0, 4000.0),
    ];
    let entries = vec![
        // Climate 100 (0..2)
        WeatherEntry { weather: 40, global: 500, chance: 100 },
        WeatherEntry { weather: 10, global: 0, chance: 100 },
        // Region 200 (2..3)
        WeatherEntry { weather: 20, global: 0, chance: 100 },
        // Region 201 (3..4)
        WeatherEntry { weather: 50, global: 0, chance: 100 },
        // Region 202 (4..5)
        WeatherEntry { weather: 30, global: 0, chance: 100 },
        // Region 203 (5..6)
        WeatherEntry { weather: 30, global: 0, chance: 100 },
    ];
    let regions = vec![
        WeatherRegion { form: 200, worldspace: 1, priority: 100, flags: 1, entry_count: 1, point_offset: 0, point_count: 4, entry_offset: 2, pad: 0 },
        WeatherRegion { form: 201, worldspace: 1, priority: 100, flags: 1, entry_count: 1, point_offset: 4, point_count: 4, entry_offset: 3, pad: 0 },
        WeatherRegion { form: 202, worldspace: 1, priority: 200, flags: 0, entry_count: 1, point_offset: 8, point_count: 4, entry_offset: 4, pad: 0 },
        WeatherRegion { form: 203, worldspace: 1, priority: 150, flags: 1, entry_count: 1, point_offset: 12, point_count: 4, entry_offset: 5, pad: 0 },
    ];
    let climates = vec![WeatherClimate {
        form: 100,
        sunrise_begin: 36, // 6:00
        sunrise_end: 48,   // 8:00
        sunset_begin: 108, // 18:00
        sunset_end: 120,   // 20:00
        volatility: 0,
        entry_count: 2,
        entry_offset: 0,
        pad: 0,
    }];
    World {
        weathers: vec![w10, w20, w30, w40, w50],
        climates,
        regions,
        entries,
        points,
        globals: vec![WeatherGlobal { form: 500, pad: 0, value: 0.0 }],
        worldspace_climate: 100,
        default_weather: 10,
    }
}

/// Slow, plain winding-number + exact-edge oracle using f64 arithmetic.
fn oracle_point_in_polygon(px: f64, py: f64, pts: &[WeatherPoint]) -> bool {
    let n = pts.len();
    if n < 3 {
        return false;
    }
    let on_segment = |ax: f64, ay: f64, bx: f64, by: f64| -> bool {
        let cross = (px - ax) * (by - ay) - (py - ay) * (bx - ax);
        let seg_len_sq = (bx - ax) * (bx - ax) + (by - ay) * (by - ay);
        let eps = 1e-6 * (seg_len_sq.sqrt().max(1.0));
        cross.abs() <= eps
            && px >= ax.min(bx) - 1e-6
            && px <= ax.max(bx) + 1e-6
            && py >= ay.min(by) - 1e-6
            && py <= ay.max(by) + 1e-6
    };
    let mut winding = 0i32;
    for i in 0..n {
        let a = pts[i];
        let b = pts[(i + 1) % n];
        let (ax, ay, bx, by) = (a.x as f64, a.y as f64, b.x as f64, b.y as f64);
        if on_segment(ax, ay, bx, by) {
            return true;
        }
        let cross = (bx - ax) * (py - ay) - (px - ax) * (by - ay);
        if ay <= py {
            if by > py && cross > 0.0 {
                winding += 1;
            }
        } else if by <= py && cross < 0.0 {
            winding -= 1;
        }
    }
    winding != 0
}

/// 64.1: compare fast point-in-polygon against slow winding-number oracle over vertices, edges, concave, and star shapes.
#[test]
fn weather_point_in_polygon_matches_oracle() {
    let shapes: Vec<(&str, Vec<WeatherPoint>)> = vec![
        ("square", vec![pt(0.0, 0.0), pt(10.0, 0.0), pt(10.0, 10.0), pt(0.0, 10.0)]),
        ("concave_L", vec![pt(0.0, 0.0), pt(10.0, 0.0), pt(10.0, 4.0), pt(4.0, 4.0), pt(4.0, 10.0), pt(0.0, 10.0)]),
        ("concave_U", vec![pt(0.0, 0.0), pt(12.0, 0.0), pt(12.0, 10.0), pt(8.0, 10.0), pt(8.0, 4.0), pt(4.0, 4.0), pt(4.0, 10.0), pt(0.0, 10.0)]),
        ("triangle_neg", vec![pt(-5.0, -3.0), pt(6.0, -2.0), pt(1.0, 7.0)]),
        ("diamond", vec![pt(0.0, 5.0), pt(5.0, 0.0), pt(10.0, 5.0), pt(5.0, 10.0)]),
        ("degenerate_line", vec![pt(0.0, 0.0), pt(5.0, 5.0)]),
        ("empty", vec![]),
        ("star", (0..10).map(|i| {
            let ang = (i as f32) * core::f32::consts::PI / 5.0;
            let r = if i % 2 == 0 { 10.0 } else { 4.0 };
            pt(r * ang.cos(), r * ang.sin())
        }).collect()),
    ];

    let mut checked = 0usize;
    for (name, poly) in &shapes {
        // Every vertex and edge midpoint counts as inside (for >= 3 vertices).
        if poly.len() >= 3 {
            for i in 0..poly.len() {
                let a = poly[i];
                let b = poly[(i + 1) % poly.len()];
                assert!(ww::point_in_polygon(a.x, a.y, poly), "{name} vertex {a:?} must be inside");
                let mx = 0.5 * (a.x + b.x);
                let my = 0.5 * (a.y + b.y);
                assert!(ww::point_in_polygon(mx, my, poly), "{name} midpoint ({mx},{my}) must be inside");
                checked += 2;
            }
        }
        // Dense grid covering interior, exterior, edges, and vertices.
        for ix in -12..=14 {
            for iy in -12..=14 {
                let x = ix as f32;
                let y = iy as f32;
                let got = ww::point_in_polygon(x, y, poly);
                let exp = oracle_point_in_polygon(x as f64, y as f64, poly);
                assert_eq!(got, exp, "{name} at ({x}, {y}): got {got}, oracle {exp}");
                checked += 1;
            }
        }
    }
    assert!(checked > 5_000, "checked={checked}");
}

/// 64.1: priority/Form tie-break, override flag, cell-grid caching, same-world climate rebuild, indoors.
#[test]
fn weather_region_lookup_and_cell_caching() {
    let w = sample_world();
    assert_eq!(ww::cell_of(0.0, 0.0), (0, 0));
    assert_eq!(ww::cell_of(4095.5, 4096.0), (0, 1));
    assert_eq!(ww::cell_of(-1.0, -4096.5), (-1, -2));

    // Non-overriding region 202 ignored; overlapping 200 vs 201 tie-breaks to lower Form 200; 203 higher priority wins.
    assert_eq!(ww::region_at(&w, 1, 500.0, 500.0), 0);
    assert_eq!(ww::region_at(&w, 1, 3000.0, 1000.0), 200);
    assert_eq!(ww::region_at(&w, 1, 4700.0, 1000.0), 200);
    assert_eq!(ww::region_at(&w, 1, 5500.0, 3000.0), 203);
    assert_eq!(ww::region_at(&w, 2, 5500.0, 3000.0), 0); // wrong worldspace

    // Cold start outside region 200 in cell (0,0) -> climate w10.
    let mut st = ww::init(&w, 1, 100.0, 100.0, 12.0, 77, false);
    assert_eq!(st.current, 10);
    assert_eq!(st.sampled_region, 0);

    // Walking into region 200's outline INSIDE cell (0,0) keeps sampled_region == 0 and weather == 10!
    ww::step(&mut st, &w, 1, 3000.0, 100.0, 0.01, 12.01, false);
    assert_eq!(st.sampled_region, 0);
    assert_eq!(st.current, 10);

    // Crossing the 4,096 cell border into (1,0) inside region 200 triggers lookup and starts a FADE to w20.
    ww::step(&mut st, &w, 1, CELL_SIZE + 10.0, 100.0, 0.01, 12.02, false);
    assert_eq!(st.sampled_region, 200);
    assert_eq!(st.prev, 10);
    assert_eq!(st.current, 20);
    assert!(approx(st.fade, 0.0, 1e-5));

    // Same-world climate rebuild retains sampled cell/region even though player moved into cell (0,0) outline edge.
    ww::travel(&mut st, &w, 1, 100.0, 100.0, 12.05, false, true);
    assert_eq!(st.sampled_region, 200, "same-world climate rebuild keeps sampled region");

    // Indoors keeps sampled region/list unchanged even at a coordinate outside.
    let r_before = st.sampled_region;
    ww::step(&mut st, &w, 1, 100.0, 100.0, 0.01, 12.06, true);
    assert_eq!(st.sampled_region, r_before);
}

/// 64.2: gated beats ungated, weighted draw + all-zero uniform, determinism, and whole-hour volatility roll.
#[test]
fn weather_eligibility_and_volatility_rolls() {
    let mut w = sample_world();
    let mut st = ww::init(&w, 1, 100.0, 100.0, 20.5, 42, false);
    assert_eq!(st.current, 10);

    // Turn on global 500 -> gated entry w40 wins over ungated w10!
    w.globals[0].value = 1.0;
    ww::step(&mut st, &w, 1, 100.0, 100.0, 0.01, 21.0, false);
    assert_eq!(st.current, 40);
    assert_eq!(st.prev, 10);

    // Turn off global 500 -> reverts to ungated w10.
    w.globals[0].value = 0.0;
    ww::step(&mut st, &w, 1, 100.0, 100.0, 0.01, 21.5, false);
    assert_eq!(st.current, 10);

    // Deterministic weighted draw with all-zero chances (uniform) and volatility 255 across whole hours.
    w.climates[0].volatility = 255;
    w.entries[0] = WeatherEntry { weather: 10, global: 0, chance: 0 };
    w.entries[1] = WeatherEntry { weather: 20, global: 0, chance: 0 };
    let mut s1 = ww::init(&w, 1, 100.0, 100.0, 0.5, 12345, false);
    let mut s2 = ww::init(&w, 1, 100.0, 100.0, 0.5, 12345, false);
    let mut seen_10 = false;
    let mut seen_20 = false;
    for h in 1..=20 {
        ww::step(&mut s1, &w, 1, 100.0, 100.0, 1.0, h as f32 + 0.1, false);
        ww::step(&mut s2, &w, 1, 100.0, 100.0, 1.0, h as f32 + 0.1, false);
        assert_eq!(s1.current, s2.current, "same seed must roll identically");
        if s1.current == 10 { seen_10 = true; }
        if s1.current == 20 { seen_20 = true; }
    }
    assert!(seen_10 && seen_20, "uniform roll with volatility 255 must visit both entries");
}

/// 64.3: fade durations, override seconds, Force/Set unheld/held, two orders during one fade, ReleaseWeatherOverride.
#[test]
fn weather_fade_timing_and_story_orders() {
    assert!(approx(ww::transition_hours(255, 0.0), 0.25, 1e-5));
    assert!(approx(ww::transition_hours(120, 0.0), 0.01 + 0.24 * 120.0 / 255.0, 1e-5));
    assert!(approx(ww::transition_hours(15, 0.0), 0.01 + 0.24 * 15.0 / 255.0, 1e-5));
    assert!(approx(ww::transition_hours(0, 0.0), 0.01, 1e-5));
    assert!(approx(ww::transition_hours(255, 60.0), 60.0 * 30.0 / 3600.0, 1e-5));

    let w = sample_world();
    let mut st = ww::init(&w, 1, 100.0, 100.0, 12.0, 1, false);
    assert_eq!(st.current, 10);

    // Unheld SetWeather to w20 (td=120 -> ~0.12294 h).
    ww::set(&mut st, &w, 20, false);
    assert_eq!(st.prev, 10);
    assert_eq!(st.current, 20);
    assert!(approx(st.fade, 0.0, 1e-5));
    assert_eq!(st.held, 0);

    // ReleaseWeatherOverride on unheld script weather is a no-op!
    ww::release_override(&mut st, &w);
    assert_eq!(st.current, 20);
    assert_eq!(st.prev, 10);

    // Second SetWeather during active fade (at fade=0, nothing shown yet of w20) keeps prev=10 and replaces target with w30.
    ww::set(&mut st, &w, 30, true);
    assert_eq!(st.prev, 10);
    assert_eq!(st.current, 30);
    assert!(approx(st.fade, 0.0, 1e-5));
    assert_eq!(st.held, 1);

    // Advance half of w30's 0.01 h fade -> 0.5.
    ww::step(&mut st, &w, 1, 100.0, 100.0, 0.005, 12.005, false);
    assert!(approx(st.fade, 0.5, 1e-4));

    // Held override blocks walking into region 200 AND worldspace door!
    ww::step(&mut st, &w, 1, CELL_SIZE + 10.0, 100.0, 0.005, 12.01, false);
    assert_eq!(st.current, 30);
    assert_eq!(st.prev, 0, "fade finished at 1.0");
    assert!(approx(st.fade, 1.0, 1e-5));
    ww::travel(&mut st, &w, 2, 0.0, 0.0, 12.02, false, false);
    assert_eq!(st.current, 30);
    assert_eq!(st.held, 1);

    // ReleaseWeatherOverride fades to last_list_pick (w10).
    ww::release_override(&mut st, &w);
    assert_eq!(st.held, 0);
    assert_eq!(st.prev, 30);
    assert_eq!(st.current, 10);
    assert!(approx(st.fade, 0.0, 1e-5));

    // ForceWeather snaps immediately.
    ww::force(&mut st, &w, 50, false);
    assert_eq!(st.current, 50);
    assert_eq!(st.prev, 0);
    assert!(approx(st.fade, 1.0, 1e-5));

    // Transition time override accelerates fade.
    ww::set_transition_override(&mut st, 12.0); // 12 s * 30 / 3600 = 0.1 h
    ww::set(&mut st, &w, 10, false);
    ww::step(&mut st, &w, 1, 0.0, 0.0, 0.05, 12.1, false);
    assert!(approx(st.fade, 0.5, 1e-4));
    ww::set_transition_override(&mut st, 0.0); // clear
}

/// 64.4: script measurements (percent, pleasant, cloudy, raining, snowing), indoors 0, cold start 1.0.
#[test]
fn weather_script_queries_and_cold_start() {
    let w = sample_world();
    let mut st = ww::init(&w, 1, 100.0, 100.0, 12.0, 1, true);
    let cold = ww::eval(&st, &w, 1, 12.0, true);
    assert_eq!(cold.valid, 1);
    assert!(approx(cold.percent, 1.0, 1e-5));
    assert!(approx(cold.pleasant, 1.0, 1e-5));
    assert!(approx(cold.cloudy, 0.0, 1e-5));
    assert_eq!(cold.raining, 0);
    assert_eq!(cold.snowing, 0);
    assert!(approx(ww::wind_speed(true, 127.0), 0.0, 1e-5));
    assert!(approx(ww::wind_speed(false, 127.0), 127.0, 1e-5));

    // Fade to rainy w30 (td=0 -> 0.01 h): halfway through fade outdoors -> raining still 0.
    ww::set(&mut st, &w, 30, true);
    ww::step(&mut st, &w, 1, 100.0, 100.0, 0.005, 12.005, false);
    let mid = ww::eval(&st, &w, 1, 12.005, false);
    assert!(approx(mid.percent, 0.5, 1e-4));
    assert_eq!(mid.raining, 0, "raining requires settled fade");

    // Settle outdoors -> raining == 1; indoors -> raining == 0.
    ww::step(&mut st, &w, 1, 100.0, 100.0, 0.01, 12.015, false);
    assert_eq!(ww::eval(&st, &w, 1, 12.015, false).raining, 1);
    assert_eq!(ww::eval(&st, &w, 1, 12.015, true).raining, 0);

    // Cloudy fade reports fractional IsCloudy.
    ww::set(&mut st, &w, 20, true);
    ww::step(&mut st, &w, 1, 100.0, 100.0, ww::transition_hours(120, 0.0) * 0.25, 12.05, false);
    let cl = ww::eval(&st, &w, 1, 12.05, false);
    assert!(approx(cl.cloudy, 0.25, 1e-3));
    assert!(approx(cl.pleasant, 0.0, 1e-5));

    // Snow settled outdoors -> snowing == 1.
    ww::force(&mut st, &w, 50, true);
    assert_eq!(ww::eval(&st, &w, 1, 12.05, false).snowing, 1);
}

/// 64.5: unset fog fallback, both-unset disables fog, high-noon key used / midnight ignored, continuous walking blend.
#[test]
fn weather_haze_fog_and_light_continuity() {
    let mut w = sample_world();
    // Make weather 10 have distinct time-of-day colors including bright high noon and decoy black midnight.
    w.weathers[0].sky_upper[TIME_SUNRISE] = [100, 100, 100];
    w.weathers[0].sky_upper[TIME_DAY] = [120, 140, 160];
    w.weathers[0].sky_upper[TIME_HIGH_NOON] = [200, 220, 240];
    w.weathers[0].sky_upper[TIME_SUNSET] = [180, 100, 80];
    w.weathers[0].sky_upper[TIME_NIGHT] = [30, 40, 60];
    w.weathers[0].sky_upper[TIME_MIDNIGHT] = [0, 0, 0]; // must be ignored!

    // Day fog unset (0..0) -> falls back to night fog (50..500).
    w.weathers[0].fog_day_near = 0.0;
    w.weathers[0].fog_day_far = 0.0;
    w.weathers[0].fog_night_near = 50.0;
    w.weathers[0].fog_night_far = 500.0;

    let mut st = ww::init(&w, 1, 100.0, 100.0, 12.0, 1, false);
    let noon = ww::eval(&st, &w, 1, 12.0, false);
    assert!(approx(noon.sky_upper[0], 200.0, 1e-2));
    assert_eq!(noon.has_fog, 1);
    assert!(approx(noon.fog_near, 50.0, 1e-2));
    assert!(approx(noon.fog_far, 500.0, 1e-2));

    let mid = ww::eval(&st, &w, 1, 0.0, false);
    assert!(approx(mid.sky_upper[0], 30.0, 1e-2), "midnight column must be ignored");

    // Both fog ranges unset -> has_fog == 0.
    w.weathers[0].fog_night_near = 0.0;
    w.weathers[0].fog_night_far = 0.0;
    assert_eq!(ww::eval(&st, &w, 1, 12.0, false).has_fog, 0);

    // Continuity across walking cell border: frame at fade=0 matches outgoing weather 10 exactly, then advances smoothly.
    w.weathers[0].fog_day_near = 100.0;
    w.weathers[0].fog_day_far = 1000.0;
    let before = ww::eval(&st, &w, 1, 12.0, false);
    ww::step(&mut st, &w, 1, CELL_SIZE + 5.0, 100.0, 0.0, 12.0, false);
    let at_border = ww::eval(&st, &w, 1, 12.0, false);
    assert!(approx(before.sky_upper[0], at_border.sky_upper[0], 1e-2));
    assert!(approx(before.fog_far, at_border.fog_far, 1e-2));
    ww::step(&mut st, &w, 1, CELL_SIZE + 10.0, 100.0, ww::transition_hours(120, 0.0) * 0.5, 12.0, false);
    let half = ww::eval(&st, &w, 1, 12.0, false);
    assert!(approx(half.sky_upper[0], 150.0, 1.0), "halfway between 200 and 100");
}

/// 64.3, 64.5: exhaustive check of every sequence of up to 4 events at 5 fade moments — no jump without ForceWeather or door.
#[test]
fn weather_no_jump_exhaustive_sequences() {
    let mut w = sample_world();
    // Give each weather distinct fog distances so jumps in color OR fog distance show up immediately.
    w.weathers[0].fog_day_near = 100.0;
    w.weathers[0].fog_day_far = 1000.0;
    w.weathers[1].fog_day_near = 200.0;
    w.weathers[1].fog_day_far = 600.0;
    w.weathers[2].fog_day_near = 50.0;
    w.weathers[2].fog_day_far = 300.0;

    let sample_diff_ok = |a: &ww::WeatherSample, b: &ww::WeatherSample, max_step_rgb: f32, max_step_dist: f32| -> bool {
        for i in 0..3 {
            if (a.sky_upper[i] - b.sky_upper[i]).abs() > max_step_rgb
                || (a.ambient[i] - b.ambient[i]).abs() > max_step_rgb
                || (a.fog[i] - b.fog[i]).abs() > max_step_rgb
                || (a.sunlight[i] - b.sunlight[i]).abs() > max_step_rgb
            {
                return false;
            }
        }
        (a.fog_near - b.fog_near).abs() <= max_step_dist && (a.fog_far - b.fog_far).abs() <= max_step_dist
    };

    // Reversal exact check: A (200) -> B (100) at 40% shows 160; ordering A again flips fade to 0.6 -> STILL 160!
    let mut rev = ww::init(&w, 1, 100.0, 100.0, 12.0, 1, false);
    ww::set(&mut rev, &w, 20, false);
    ww::step(&mut rev, &w, 1, 100.0, 100.0, ww::transition_hours(120, 0.0) * 0.4, 12.0, false);
    let mid_ab = ww::eval(&rev, &w, 1, 12.0, false);
    ww::set(&mut rev, &w, 10, false);
    let mid_ba = ww::eval(&rev, &w, 1, 12.0, false);
    assert!(approx(mid_ab.sky_upper[0], mid_ba.sky_upper[0], 1e-2), "reversal jumped: {} -> {}", mid_ab.sky_upper[0], mid_ba.sky_upper[0]);
    assert!(approx(rev.fade, 0.6, 1e-3), "reversal must flip fade to 1 - 0.4 = 0.6, got {}", rev.fade);

    // Third-sky exact check: A (200) -> B (100) at 40% shows 160; ordering C (40) snapshots 160 and starts at fade=0 -> STILL 160!
    let mut third = ww::init(&w, 1, 100.0, 100.0, 12.0, 1, false);
    ww::set(&mut third, &w, 20, false);
    ww::step(&mut third, &w, 1, 100.0, 100.0, ww::transition_hours(120, 0.0) * 0.4, 12.0, false);
    let before_c = ww::eval(&third, &w, 1, 12.0, false);
    ww::set(&mut third, &w, 30, true);
    let at_c = ww::eval(&third, &w, 1, 12.0, false);
    assert!(approx(before_c.sky_upper[0], at_c.sky_upper[0], 1e-2), "third sky jumped: {} -> {}", before_c.sky_upper[0], at_c.sky_upper[0]);
    assert!(approx(before_c.fog_far, at_c.fog_far, 1e-2), "third sky fog_far jumped: {} -> {}", before_c.fog_far, at_c.fog_far);
    assert_eq!(third.snap.valid, 1);

    // Exhaustive sequences of up to 4 events across 5 fade moments {0.0, 0.25, 0.5, 0.75, 1.0}.
    // Events: 0=WalkOver, 1=WalkBack, 2=SetThird(30, true), 3=Release, 4=Save, 5=Load.
    let moments = [0.0f32, 0.25, 0.5, 0.75, 1.0];
    let mut checked = 0usize;
    let fastest_dt = 0.002f32;
    let max_rgb_jump = 255.0 * (fastest_dt / 0.01) + 0.5;
    let max_dist_jump = 1000.0 * (fastest_dt / 0.01) + 1.0;

    let mut stack: Vec<(ww::WeatherState, f32, f32, Option<(ww::WeatherSave, f32, f32)>, usize)> = Vec::new();
    for &m in &moments {
        let mut s = ww::init(&w, 1, 100.0, 100.0, 12.0, 7, false);
        ww::step(&mut s, &w, 1, CELL_SIZE + 10.0, 100.0, 0.0, 12.0, false);
        if m > 0.0 {
            ww::step(&mut s, &w, 1, CELL_SIZE + 10.0, 100.0, ww::transition_hours(120, 0.0) * m, 12.0, false);
        }
        stack.push((s, CELL_SIZE + 10.0, 100.0, None, 0));
    }

    while let Some((st, x, y, saved, depth)) = stack.pop() {
        let before = ww::eval(&st, &w, 1, 12.0, false);
        for ev in 0..6 {
            let mut next = st;
            let mut nx = x;
            let ny = y;
            let mut nsaved = saved;
            let mut skip_jump_check = false;
            match ev {
                0 => {
                    nx = CELL_SIZE + 10.0;
                    ww::step(&mut next, &w, 1, nx, ny, 0.0, 12.0, false);
                }
                1 => {
                    nx = 100.0;
                    ww::step(&mut next, &w, 1, nx, ny, 0.0, 12.0, false);
                }
                2 => ww::set(&mut next, &w, 30, true),
                3 => ww::release_override(&mut next, &w),
                4 => nsaved = Some((ww::save(&next), nx, ny)),
                _ => {
                    if let Some((sv, sx, sy)) = saved {
                        next = ww::load(&w, &sv, 1, sx, sy, 12.0, false);
                        nx = sx;
                        skip_jump_check = true; // loading a different earlier moment jumps to that saved picture
                    } else {
                        continue;
                    }
                }
            }
            let after = ww::eval(&next, &w, 1, 12.0, false);
            checked += 1;
            if !skip_jump_check {
                assert!(
                    sample_diff_ok(&before, &after, 0.05, 0.1),
                    "jump on event {ev} at depth {depth}: before={before:?}, after={after:?}, st={st:?}, next={next:?}"
                );
            }
            // One small advance step must also move smoothly.
            let mut stepped = next;
            ww::step(&mut stepped, &w, 1, nx, ny, fastest_dt, 12.0, false);
            let after_step = ww::eval(&stepped, &w, 1, 12.0, false);
            assert!(
                sample_diff_ok(&after, &after_step, max_rgb_jump, max_dist_jump),
                "step jump after event {ev} at depth {depth}: after={after:?}, after_step={after_step:?}"
            );
            if depth + 1 < 4 {
                stack.push((stepped, nx, ny, nsaved, depth + 1));
            }
        }
    }
    assert!(checked > 2_000, "checked={checked}");
}

/// 64.6: save/load round-trip (held across worlds, unheld listed vs unlisted, clamped fade) and exhaustive small-case DFS.
#[test]
fn weather_save_load_and_exhaustive_small_cases() {
    let w = sample_world();
    let mut st = ww::init(&w, 1, 100.0, 100.0, 12.0, 99, false);

    // Held override survives save/load even in worldspace 2 where w30 is unlisted.
    ww::set(&mut st, &w, 30, true);
    ww::step(&mut st, &w, 1, 100.0, 100.0, 0.004, 12.004, false);
    let sv_held = ww::save(&st);
    let loaded_held = ww::load(&w, &sv_held, 2, 0.0, 0.0, 12.004, false);
    assert_eq!(loaded_held.current, 30);
    assert_eq!(loaded_held.held, 1);
    assert_eq!(loaded_held.prev, 10);
    assert!(approx(loaded_held.fade, sv_held.fade, 1e-5));

    // Unheld script weather w30 (unlisted at (100,100) in world 1) is replaced by list pick w10 on load.
    ww::force(&mut st, &w, 30, false);
    let sv_unheld = ww::save(&st);
    let loaded_unheld = ww::load(&w, &sv_unheld, 1, 100.0, 100.0, 12.01, false);
    assert_eq!(loaded_unheld.current, 10);
    assert_eq!(loaded_unheld.prev, 0);

    // Out-of-range fade in save is clamped cleanly to 0..=1.
    let mut bad_sv = sv_held;
    bad_sv.fade = 5.0;
    let clamped = ww::load(&w, &bad_sv, 1, 100.0, 100.0, 12.0, false);
    assert!(approx(clamped.fade, 1.0, 1e-5));
    assert_eq!(clamped.prev, 0);

    // Exhaustive DFS depth 5 over {Walk, Set, Force, Release, Door, Step, Save, Load}.
    fn dfs(w: &World, st: ww::WeatherState, saved: Option<ww::WeatherSave>, depth: usize, visits: &mut usize) {
        *visits += 1;
        assert!(st.fade.is_finite() && (0.0..=1.0).contains(&st.fade));
        if st.prev == 0 {
            assert!(approx(st.fade, 1.0, 1e-5), "settled state must have fade == 1");
        } else {
            assert!(st.fade < 1.0, "active fade must have fade < 1");
        }
        if depth == 0 {
            return;
        }
        // Walk into region 200
        let mut s = st;
        ww::step(&mut s, w, 1, CELL_SIZE + 10.0, 100.0, 0.0, 12.0, false);
        dfs(w, s, saved, depth - 1, visits);
        // Advance fade
        let mut s = st;
        ww::step(&mut s, w, 1, 100.0, 100.0, 0.05, 12.05, false);
        dfs(w, s, saved, depth - 1, visits);
        // SetOrder(30, false / true)
        for ov in [false, true] {
            let mut s = st;
            ww::set(&mut s, w, 30, ov);
            dfs(w, s, saved, depth - 1, visits);
        }
        // ForceOrder(20, true)
        let mut s = st;
        ww::force(&mut s, w, 20, true);
        dfs(w, s, saved, depth - 1, visits);
        // ReleaseOverride
        let mut s = st;
        ww::release_override(&mut s, w);
        dfs(w, s, saved, depth - 1, visits);
        // Save
        let sv = ww::save(&st);
        dfs(w, st, Some(sv), depth - 1, visits);
        // Load
        if let Some(sv) = saved {
            let s = ww::load(w, &sv, 1, 100.0, 100.0, 12.0, false);
            if sv.held != 0 {
                assert_eq!(s.current, sv.current);
                assert_eq!(s.held, 1);
            }
            dfs(w, s, saved, depth - 1, visits);
        }
    }
    let mut visits = 0usize;
    dfs(&w, ww::init(&w, 1, 100.0, 100.0, 12.0, 1, false), None, 4, &mut visits);
    assert!(visits > 1_000, "visits={visits}");
}
