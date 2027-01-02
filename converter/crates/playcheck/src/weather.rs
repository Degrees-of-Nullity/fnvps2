//! Rust bindings for `runtime/core/weather.h` (laws 64.1 to 64.6).

pub const CELL_SIZE: f32 = 4096.0;
pub const WEATHER_PLEASANT: u8 = 1;
pub const WEATHER_CLOUDY: u8 = 2;
pub const WEATHER_RAINY: u8 = 4;
pub const WEATHER_SNOW: u8 = 8;

pub const TIME_SUNRISE: usize = 0;
pub const TIME_DAY: usize = 1;
pub const TIME_SUNSET: usize = 2;
pub const TIME_NIGHT: usize = 3;
pub const TIME_HIGH_NOON: usize = 4;
pub const TIME_MIDNIGHT: usize = 5;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WeatherPoint {
    pub x: f32,
    pub y: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WeatherGlobal {
    pub form: u16,
    pub pad: u16,
    pub value: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WeatherEntry {
    pub weather: u16,
    pub global: u16,
    pub chance: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WeatherRegion {
    pub form: u16,
    pub worldspace: u16,
    pub priority: u16,
    pub flags: u8,
    pub entry_count: u8,
    pub point_offset: u16,
    pub point_count: u16,
    pub entry_offset: u16,
    pub pad: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WeatherClimate {
    pub form: u16,
    pub sunrise_begin: u8,
    pub sunrise_end: u8,
    pub sunset_begin: u8,
    pub sunset_end: u8,
    pub volatility: u8,
    pub entry_count: u8,
    pub entry_offset: u16,
    pub pad: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeatherDef {
    pub form: u16,
    pub trans_delta: u8,
    pub sun_glare: u8,
    pub flags: u8,
    pub has_six_times: u8,
    pub pad: [u8; 2],
    pub fog_day_near: f32,
    pub fog_day_far: f32,
    pub fog_night_near: f32,
    pub fog_night_far: f32,
    pub fog_day_power: f32,
    pub fog_night_power: f32,
    pub sky_upper: [[u8; 3]; 6],
    pub sky_lower: [[u8; 3]; 6],
    pub horizon: [[u8; 3]; 6],
    pub fog: [[u8; 3]; 6],
    pub ambient: [[u8; 3]; 6],
    pub sunlight: [[u8; 3]; 6],
}

impl Default for WeatherDef {
    fn default() -> Self {
        Self {
            form: 0,
            trans_delta: 255,
            sun_glare: 54,
            flags: WEATHER_PLEASANT,
            has_six_times: 1,
            pad: [0; 2],
            fog_day_near: -10.0,
            fog_day_far: 200_000.0,
            fog_night_near: -10.0,
            fog_night_far: 200_000.0,
            fog_day_power: 0.6,
            fog_night_power: 0.5,
            sky_upper: [[0; 3]; 6],
            sky_lower: [[0; 3]; 6],
            horizon: [[0; 3]; 6],
            fog: [[0; 3]; 6],
            ambient: [[0; 3]; 6],
            sunlight: [[0; 3]; 6],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WeatherBlendSnap {
    pub sky_upper: [f32; 3],
    pub sky_lower: [f32; 3],
    pub horizon: [f32; 3],
    pub fog: [f32; 3],
    pub ambient: [f32; 3],
    pub sunlight: [f32; 3],
    pub fog_near: f32,
    pub fog_far: f32,
    pub fog_power: f32,
    pub sun_glare: f32,
    pub has_fog: u8,
    pub valid: u8,
    pub pad: [u8; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WeatherSave {
    pub current: u16,
    pub prev: u16,
    pub last_list_pick: u16,
    pub sampled_region: u16,
    pub sampled_cell_x: i16,
    pub sampled_cell_y: i16,
    pub fade: f32,
    pub override_seconds: f32,
    pub last_hour: f32,
    pub rng_lo: u32,
    pub rng_hi: u32,
    pub held: u8,
    pub script_active: u8,
    pub has_sample: u8,
    pub pad: u8,
    pub last_hour_int: i32,
    pub snap: WeatherBlendSnap,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WeatherState {
    pub current: u16,
    pub prev: u16,
    pub last_list_pick: u16,
    pub sampled_region: u16,
    pub sampled_worldspace: u16,
    pub pad0: u16,
    pub sampled_cell_x: i16,
    pub sampled_cell_y: i16,
    pub fade: f32,
    pub override_seconds: f32,
    pub last_hour: f32,
    pub rng_lo: u32,
    pub rng_hi: u32,
    pub last_eligible_sig: u32,
    pub held: u8,
    pub script_active: u8,
    pub has_sample: u8,
    pub has_hour: u8,
    pub last_hour_int: i32,
    pub snap: WeatherBlendSnap,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WeatherSample {
    pub sky_upper: [f32; 3],
    pub sky_lower: [f32; 3],
    pub horizon: [f32; 3],
    pub fog: [f32; 3],
    pub ambient: [f32; 3],
    pub sunlight: [f32; 3],
    pub fog_near: f32,
    pub fog_far: f32,
    pub fog_power: f32,
    pub sun_glare: f32,
    pub percent: f32,
    pub pleasant: f32,
    pub cloudy: f32,
    pub has_fog: u8,
    pub raining: u8,
    pub snowing: u8,
    pub valid: u8,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct WeatherWorldRaw {
    pub weathers: *const WeatherDef,
    pub climates: *const WeatherClimate,
    pub regions: *const WeatherRegion,
    pub entries: *const WeatherEntry,
    pub points: *const WeatherPoint,
    pub globals: *const WeatherGlobal,
    pub weather_count: u16,
    pub climate_count: u16,
    pub region_count: u16,
    pub entry_count: u16,
    pub point_count: u16,
    pub global_count: u16,
    pub worldspace_climate: u16,
    pub default_weather: u16,
}

const _: () = {
    assert!(core::mem::size_of::<WeatherPoint>() == 8);
    assert!(core::mem::size_of::<WeatherGlobal>() == 8);
    assert!(core::mem::size_of::<WeatherEntry>() == 8);
    assert!(core::mem::size_of::<WeatherRegion>() == 16);
    assert!(core::mem::size_of::<WeatherClimate>() == 12);
    assert!(core::mem::size_of::<WeatherDef>() == 140);
    assert!(core::mem::size_of::<WeatherBlendSnap>() == 92);
    assert!(core::mem::size_of::<WeatherSave>() == 132);
    assert!(core::mem::size_of::<WeatherState>() == 140);
    assert!(core::mem::size_of::<WeatherSample>() == 104);
};

extern "C" {
    fn w_point_in_polygon(px: f32, py: f32, pts: *const WeatherPoint, count: u16) -> i32;
    fn w_cell_of(x: f32, y: f32, out_cx: *mut i16, out_cy: *mut i16);
    fn w_region_at(w: *const WeatherWorldRaw, worldspace: u16, x: f32, y: f32) -> u16;
    fn w_transition_hours(trans_delta: u8, override_seconds: f32) -> f32;
    fn w_init(st: *mut WeatherState, w: *const WeatherWorldRaw, worldspace: u16, x: f32, y: f32, hour: f32, seed: u64, indoors: i32);
    fn w_step(st: *mut WeatherState, w: *const WeatherWorldRaw, worldspace: u16, x: f32, y: f32, dt_hours: f32, hour: f32, indoors: i32);
    fn w_travel(st: *mut WeatherState, w: *const WeatherWorldRaw, worldspace: u16, x: f32, y: f32, hour: f32, indoors: i32, same_world_climate_only: i32);
    fn w_set(st: *mut WeatherState, w: *const WeatherWorldRaw, form: u16, ov: i32);
    fn w_force(st: *mut WeatherState, w: *const WeatherWorldRaw, form: u16, ov: i32);
    fn w_release_override(st: *mut WeatherState, w: *const WeatherWorldRaw);
    fn w_set_transition_override(st: *mut WeatherState, seconds: f32);
    fn w_save(st: *const WeatherState, out: *mut WeatherSave);
    fn w_load(st: *mut WeatherState, w: *const WeatherWorldRaw, sv: *const WeatherSave, worldspace: u16, x: f32, y: f32, hour: f32, indoors: i32);
    fn w_eval(st: *const WeatherState, w: *const WeatherWorldRaw, worldspace: u16, hour: f32, indoors: i32, out: *mut WeatherSample);
    fn w_wind_speed(indoors: i32, raw_wind: f32) -> f32;
}

pub struct World {
    pub weathers: Vec<WeatherDef>,
    pub climates: Vec<WeatherClimate>,
    pub regions: Vec<WeatherRegion>,
    pub entries: Vec<WeatherEntry>,
    pub points: Vec<WeatherPoint>,
    pub globals: Vec<WeatherGlobal>,
    pub worldspace_climate: u16,
    pub default_weather: u16,
}

impl World {
    pub fn as_raw(&self) -> WeatherWorldRaw {
        WeatherWorldRaw {
            weathers: self.weathers.as_ptr(),
            climates: self.climates.as_ptr(),
            regions: self.regions.as_ptr(),
            entries: self.entries.as_ptr(),
            points: self.points.as_ptr(),
            globals: self.globals.as_ptr(),
            weather_count: self.weathers.len() as u16,
            climate_count: self.climates.len() as u16,
            region_count: self.regions.len() as u16,
            entry_count: self.entries.len() as u16,
            point_count: self.points.len() as u16,
            global_count: self.globals.len() as u16,
            worldspace_climate: self.worldspace_climate,
            default_weather: self.default_weather,
        }
    }
}

pub fn point_in_polygon(px: f32, py: f32, pts: &[WeatherPoint]) -> bool {
    unsafe { w_point_in_polygon(px, py, pts.as_ptr(), pts.len() as u16) != 0 }
}

pub fn cell_of(x: f32, y: f32) -> (i16, i16) {
    let (mut cx, mut cy) = (0i16, 0i16);
    unsafe { w_cell_of(x, y, &mut cx, &mut cy) };
    (cx, cy)
}

pub fn region_at(w: &World, worldspace: u16, x: f32, y: f32) -> u16 {
    let raw = w.as_raw();
    unsafe { w_region_at(&raw, worldspace, x, y) }
}

pub fn transition_hours(trans_delta: u8, override_seconds: f32) -> f32 {
    unsafe { w_transition_hours(trans_delta, override_seconds) }
}

pub fn init(w: &World, worldspace: u16, x: f32, y: f32, hour: f32, seed: u64, indoors: bool) -> WeatherState {
    let raw = w.as_raw();
    let mut st = WeatherState::default();
    unsafe { w_init(&mut st, &raw, worldspace, x, y, hour, seed, i32::from(indoors)) };
    st
}

pub fn step(st: &mut WeatherState, w: &World, worldspace: u16, x: f32, y: f32, dt_hours: f32, hour: f32, indoors: bool) {
    let raw = w.as_raw();
    unsafe { w_step(st, &raw, worldspace, x, y, dt_hours, hour, i32::from(indoors)) };
}

pub fn travel(st: &mut WeatherState, w: &World, worldspace: u16, x: f32, y: f32, hour: f32, indoors: bool, same_world_climate_only: bool) {
    let raw = w.as_raw();
    unsafe { w_travel(st, &raw, worldspace, x, y, hour, i32::from(indoors), i32::from(same_world_climate_only)) };
}

pub fn set(st: &mut WeatherState, w: &World, form: u16, ov: bool) {
    let raw = w.as_raw();
    unsafe { w_set(st, &raw, form, i32::from(ov)) };
}

pub fn force(st: &mut WeatherState, w: &World, form: u16, ov: bool) {
    let raw = w.as_raw();
    unsafe { w_force(st, &raw, form, i32::from(ov)) };
}

pub fn release_override(st: &mut WeatherState, w: &World) {
    let raw = w.as_raw();
    unsafe { w_release_override(st, &raw) };
}

pub fn set_transition_override(st: &mut WeatherState, seconds: f32) {
    unsafe { w_set_transition_override(st, seconds) };
}

pub fn save(st: &WeatherState) -> WeatherSave {
    let mut out = WeatherSave::default();
    unsafe { w_save(st, &mut out) };
    out
}

pub fn load(w: &World, sv: &WeatherSave, worldspace: u16, x: f32, y: f32, hour: f32, indoors: bool) -> WeatherState {
    let raw = w.as_raw();
    let mut st = WeatherState::default();
    unsafe { w_load(&mut st, &raw, sv, worldspace, x, y, hour, i32::from(indoors)) };
    st
}

pub fn eval(st: &WeatherState, w: &World, worldspace: u16, hour: f32, indoors: bool) -> WeatherSample {
    let raw = w.as_raw();
    let mut out = WeatherSample::default();
    unsafe { w_eval(st, &raw, worldspace, hour, i32::from(indoors), &mut out) };
    out
}

pub fn wind_speed(indoors: bool, raw_wind: f32) -> f32 {
    unsafe { w_wind_speed(i32::from(indoors), raw_wind) }
}
