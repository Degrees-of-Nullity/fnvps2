//! The colours of a place: daylight, the sky, and what the game does to a picture when it is finished.

use crate::Places;
use fnv_world::imagespace::{adapter, cinematic_at, image_space, weather_adapters, Cinematic, HDR_LUM_RAMP_NO_TEX};
use fnv_world::lighting::{cell_image_space, emittance, Emittance};
use fnv_world::sky::{self, ColorType};

/// What the game makes of a finished picture: a colour `c` as shown, 0 to 1, becomes `by` times `c` less `less`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grade {
    pub by: [[f32; 3]; 3],
    pub less: f32,
}

impl Default for Grade {
    fn default() -> Grade {
        Grade::NONE
    }
}

impl Grade {
    pub const NONE: Grade = Grade { by: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], less: 0.0 };

    pub fn of(&self, c: [f32; 3]) -> [f32; 3] {
        self.light(c).map(|v| (v - self.less).max(0.0))
    }

    /// The console cannot change a finished picture that much, so what the picture is made of is changed before. It is texture times light:
    /// this is the part of `by` for textures, and [`Grade::light`] that for light. Together they are right where one of the two is
    /// grey, and light nearly is.
    pub fn texture(&self) -> [[f32; 3]; 3] {
        self.by.map(|r| r.map(|v| v / r.iter().sum::<f32>().max(1e-3)))
    }

    pub fn light(&self, c: [f32; 3]) -> [f32; 3] {
        self.by.map(|r| (0..3).map(|i| r[i] * c[i]).sum::<f32>().max(0.0))
    }
}

/// How bright the three colours look to that part of the game.
const LUMINANCE: [f32; 3] = [0.2125, 0.7154, 0.0721];

/// NVForever's world.md, section 6, "Image space": first the saturation, then the tint, brightness, and the contrast around an average.
fn grade(c: &Cinematic) -> Grade {
    let (kept, scale) = (1.0 - c.tint_amount, c.brightness * c.contrast);
    let by = std::array::from_fn(|i| {
        let grey = kept * (1.0 - c.saturation) + c.tint_amount * c.tint[i];
        std::array::from_fn(|k| scale * (grey * LUMINANCE[k] + if i == k { kept * c.saturation } else { 0.0 }))
    });
    Grade { by, less: (c.contrast - 1.0) * c.contrast_avg_lum }
}

/// A world by day at one hour. The colours are those before the grade.
#[derive(Debug, Clone)]
pub struct Day {
    pub ambient: [f32; 3],
    pub sun: [f32; 3],
    /// Unit vector towards the sun.
    pub towards: [f32; 3],
    /// The sky: overhead, halfway, and where it meets the ground.
    pub upper: [f32; 3],
    pub lower: [f32; 3],
    pub horizon: [f32; 3],
    /// Pictures of the layers of clouds, in the order of the game's model, and what they are multiplied by.
    pub clouds: Vec<(String, [f32; 3])>,
    pub grade: Grade,
}

/// For worlds without weather: a plain light from above.
impl Default for Day {
    fn default() -> Day {
        let [upper, lower, horizon] = [[0.4, 0.5, 0.7], [0.5, 0.6, 0.7], [0.7; 3]];
        Day { ambient: [0.4; 3], sun: [0.6; 3], towards: [-0.48, -0.36, 0.8], upper, lower, horizon, clouds: vec![], grade: Grade::NONE }
    }
}

impl Day {
    /// On a surface that faces `n`, before the grade.
    pub fn light(&self, n: [f32; 3]) -> [f32; 3] {
        let long = n.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
        let s = ((0..3).map(|i| n[i] * self.towards[i]).sum::<f32>() / long).max(0.0);
        std::array::from_fn(|i| self.ambient[i] + self.sun[i] * s)
    }
}

/// How much of the weather's colours reaches a surface, and how far south of the line from east to west the sun goes, in radians:
/// what NVForever fitted to frames of the game (its `sky.rs`: `AMBIENT_SHARE`, `SUN_SHARE`, `SUN_SOUTH`).
const AMBIENT: f32 = 0.9;
const SUN: f32 = 0.75;
const SOUTH: f32 = 0.157;

/// The hour of all light, which is part of the corners' colours and so stays: the story sets its clock to 8 when one gets up, and
/// after a quarter of an hour of talk with half an hour to a minute it is this.
pub const HOUR: f32 = 15.5;

/// By whose sun the hours go where a place has none of its own.
const WORLD: &str = "WastelandNV";

impl Places<'_> {
    /// How much light something gives at [`HOUR`] to what has its own from there: a lamp, or a region, in whose likeliest weather the sun
    /// counts (NVForever's world.md, "External emittance").
    pub(crate) fn given(&self, from: u32) -> Option<[f32; 3]> {
        if let Some(known) = self.given.lock().unwrap().get(&from) {
            return *known;
        }
        let (order, records) = (&self.order, &self.game.records);
        let sun = |weather| {
            let climate = sky::climate(order, records, self.index.world_by_name(WORLD)?.climate?)?;
            Some(sky::weather(order, records, weather)?.color_bytes(&climate, ColorType::Sunlight, HOUR).map(|v| v / 255.0))
        };
        let light = match emittance(order, records, from) {
            Some(Emittance::Light { color, fade }) => Some(color.map(|c| f32::from(c) / 255.0 * fade)),
            Some(Emittance::Weather(region)) => sun(region.shown(None)),
            None => None,
        };
        *self.given.lock().unwrap().entry(from).or_insert(light)
    }

    /// Of an interior. Places without one are shown as they are.
    pub fn grade(&self, cell: u32) -> Grade {
        let space = cell_image_space(&self.order, &self.game.records, cell).and_then(|i| image_space(&self.order, &self.game.records, i));
        space.map_or_else(Grade::default, |s| grade(&s))
    }

    /// The likeliest weather at a place of a world. None when the world has none.
    pub fn day(&self, world: &str, at: [f32; 2], hour: f32) -> Option<Day> {
        let (order, records) = (&self.order, &self.game.records);
        let world = self.index.world_by_name(world)?;
        let climate = sky::climate(order, records, world.climate?)?;
        let regions = sky::region_weathers(order, records);
        let weather = sky::start_weather(&regions, Some(&climate), world.form_id, at[0], at[1], |g| sky::global_value(order, records, g))?;
        let weather = sky::weather(order, records, weather)?;
        let adapters = weather_adapters(order, records, &weather).map(|a| a.and_then(|a| adapter(order, records, a)));
        let base = self.fields(world.form_id)?.1.formid(b"INAM", order).and_then(|i| image_space(order, records, i)).unwrap_or_default();
        let color = |c, share: f32| weather.color_bytes(&climate, c, hour).map(|v| v / 255.0 * share);
        let look = cinematic_at(&base, &adapters, &climate, hour);
        // How bright the sky is: section 6, "Sky level".
        let level = look.hdr.v[HDR_LUM_RAMP_NO_TEX];
        let clouds = weather.cloud_textures.iter().enumerate().map(|(i, t)| {
            let color = weather.cloud_color(&climate, i, hour).map(|v| v.max(0.0).powf(1.0 / 2.2) * level);
            (t.as_deref().map(fnv_vfs::texture_path).unwrap_or_default(), color)
        });
        Some(Day {
            ambient: color(ColorType::Ambient, AMBIENT),
            sun: color(ColorType::Sunlight, SUN),
            towards: sky::sun_direction(&climate, hour, SOUTH),
            upper: color(ColorType::SkyUpper, level),
            lower: color(ColorType::SkyLower, level),
            horizon: color(ColorType::Horizon, level),
            clouds: clouds.collect(),
            grade: grade(&look),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: [f32; 3], b: [f32; 3]) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() < 1e-5)
    }

    #[test]
    fn a_grade_does_one_thing_after_the_other() {
        let c = Cinematic { saturation: 0.5, contrast: 1.5, contrast_avg_lum: 0.2, brightness: 1.2, tint: [1.0, 0.5, 0.0], tint_amount: 0.25, ..Default::default() };
        let slow = |v: [f32; 3]| {
            let grey = (0..3).map(|i| v[i] * LUMINANCE[i]).sum::<f32>();
            let pale = v.map(|v| grey + (v - grey) * c.saturation);
            let tinted: [f32; 3] = std::array::from_fn(|i| pale[i] + (grey * c.tint[i] - pale[i]) * c.tint_amount);
            tinted.map(|v| ((v * c.brightness - c.contrast_avg_lum) * c.contrast + c.contrast_avg_lum).max(0.0))
        };
        for v in [[1.0, 1.0, 1.0], [0.8, 0.3, 0.1], [0.1, 0.2, 0.9], [0.05, 0.02, 0.0]] {
            assert!(near(grade(&c).of(v), slow(v)), "{v:?}: {:?} {:?}", grade(&c).of(v), slow(v));
        }
    }

    #[test]
    fn texture_and_light_together_have_the_grade() {
        // Warm and paler, as made up here.
        let grade = Grade { by: [[0.9, 0.3, 0.1], [0.1, 0.9, 0.1], [0.05, 0.15, 0.5]], less: 0.0 };
        for (texture, light) in [([0.8, 0.5, 0.2], [0.7; 3]), ([0.5; 3], [0.9, 0.8, 0.5])] {
            let own: [f32; 3] = std::array::from_fn(|i| (0..3).map(|k| grade.texture()[i][k] * texture[k]).sum());
            let lit = grade.light(light);
            assert!(near(std::array::from_fn(|i| own[i] * lit[i]), grade.of(std::array::from_fn(|i| texture[i] * light[i]))), "{texture:?} {light:?}");
        }
    }

    #[test]
    fn no_grade_changes_nothing() {
        assert!(near(grade(&Cinematic::default()).of([0.3, 0.5, 0.7]), [0.3, 0.5, 0.7]));
        assert_eq!(Grade::default().of([0.3, 0.5, 0.7]), [0.3, 0.5, 0.7]);
    }
}
