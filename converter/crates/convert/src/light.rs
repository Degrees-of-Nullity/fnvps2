//! Light on a surface: the cell's own and that of the lamps placed in it, then how bright the
//! picture is shown.
//!
//! The sum follows NVForever's docs/spec-notes/world.md section 8, "Light on surfaces in display
//! values", which was fitted to frames of the game: colours as stored, times the texture as shown.

use rayon::prelude::*;
use room::{Alpha, Lights, Mesh};

pub struct Lamp {
    pub position: [f32; 3],
    pub radius: f32,
    pub color: [f32; 3],
}

#[derive(Default)]
pub struct Light {
    pub ambient: [f32; 3],
    pub directional: [f32; 3],
    /// Unit vector towards the directional light.
    pub towards: [f32; 3],
    pub lamps: Vec<Lamp>,
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

/// Towards the directional light. The record's angles, in degrees, are the way the light shines:
/// pitch 270, which most lighting templates have, is straight down. That much is seen in the data
/// (world.md section 8, "Interior cells"); where the azimuth starts and which way it turns is a guess.
pub fn towards(azimuth: i32, pitch: i32) -> [f32; 3] {
    let ((sa, ca), (sp, cp)) = ((azimuth as f32).to_radians().sin_cos(), (pitch as f32).to_radians().sin_cos());
    [-sa * cp, -ca * cp, -sp]
}

impl Light {
    pub fn at(&self, p: [f32; 3], n: [f32; 3]) -> [f32; 3] {
        let sun = dot(n, self.towards).max(0.0);
        let mut c: [f32; 3] = std::array::from_fn(|i| self.ambient[i] + self.directional[i] * sun);
        for l in &self.lamps {
            let d: [f32; 3] = std::array::from_fn(|i| l.position[i] - p[i]);
            let far = dot(d, d).sqrt();
            if far >= l.radius {
                continue;
            }
            let part = (dot(n, d) / far.max(1e-3)).max(0.0) * (1.0 - (far / l.radius).powi(2));
            for i in 0..3 {
                c[i] += l.color[i] * part;
            }
        }
        c
    }
}

/// How bright the picture should be on average, of 1. The game brightens dark rooms too (its eye
/// adaptation), but less: this is for a television in a lit room.
const WANTED: f32 = 0.23;
const MOST_GAIN: f32 = 8.0;
/// Light above this is compressed, so that lamps do not burn out what they light.
const SHOULDER: f32 = 0.7;
/// Never brighter than this; a room file can hold twice the texture.
const MOST: f32 = 1.5;

/// How bright the pictures of people and things are on average; of a room's own each is known.
const PEOPLE: f32 = 0.3;

/// The light on people, shown as that of the room is after [`expose`], which gave `gain`. `lit`: at a place, on a surface that faces along a
/// unit vector, before that.
pub fn on_people(solid: &[[[f32; 3]; 3]], gain: f32, less: f32, lit: impl Fn([f32; 3], [f32; 3]) -> [f32; 3]) -> Lights {
    Lights::over(solid, |p, n| shown(lit(p, n), gain, less, PEOPLE))
}

/// Light on a texture that is so bright on average, `shade`. The light is all that can be changed here: right for a texture's average.
fn shown(c: [f32; 3], gain: f32, less: f32, shade: f32) -> [f32; 3] {
    let less = less / shade.max(0.02);
    shoulder(c.map(|c| (c * gain - less).max(0.0)))
}

/// Brighten a dark room evenly, judged by what is seen from `eyes`, and take `less` from what is seen then: that makes the
/// contrast. Gives the average before and the factor.
pub fn expose(meshes: &mut [Mesh], shade: &[f32], alpha: &[Alpha], eyes: &[[f32; 3]], less: f32) -> (f32, f32) {
    let opaque: Vec<&Mesh> = meshes.iter().filter(|m| alpha[m.texture] <= Alpha::Cutout).collect();
    let seen = average(&opaque, shade, eyes);
    let gain = if seen > 0.0 { ((WANTED + less) / seen).clamp(1.0, MOST_GAIN) } else { 1.0 };
    // What adds light is no surface: a brighter room does not make it stronger.
    meshes.par_iter_mut().filter(|m| alpha[m.texture] != Alpha::Add).for_each(|m| {
        m.points.iter_mut().for_each(|p| p.color = shown(p.color, gain, less, shade[m.texture]));
    });
    (seen, gain)
}

fn shoulder(c: [f32; 3]) -> [f32; 3] {
    let most = c[0].max(c[1]).max(c[2]);
    if most <= SHOULDER {
        return c;
    }
    let room = MOST - SHOULDER;
    let to = SHOULDER + room * (1.0 - (-(most - SHOULDER) / room).exp());
    c.map(|v| v * to / most)
}

/// Average brightness along rays in all directions.
fn average(meshes: &[&Mesh], shade: &[f32], eyes: &[[f32; 3]]) -> f32 {
    const RAYS: usize = 192;
    let rays: Vec<([f32; 3], [f32; 3])> = eyes
        .iter()
        .flat_map(|&e| {
            (0..RAYS).map(move |i| {
                // Mostly level, as one looks.
                let z = (1.0 - (i as f32 + 0.5) / RAYS as f32 * 2.0) * 0.7;
                let (s, c) = (i as f32 * 2.399_963).sin_cos();
                let r = (1.0 - z * z).sqrt();
                (e, [r * c, r * s, z])
            })
        })
        .collect();
    let hits: Vec<f32> = rays
        .par_iter()
        .filter_map(|&(e, d)| {
            let mut best = (f32::MAX, 0.0);
            for m in meshes {
                for t in &m.triangles {
                    let p = t.map(|i| &m.points[i as usize]);
                    if let Some((far, w)) = hit(e, d, p.map(|p| p.position)).filter(|h| h.0 < best.0) {
                        let light = (0..3).map(|k| w[k] * p[k].color.iter().sum::<f32>() / 3.0).sum::<f32>();
                        best = (far, (light * shade[m.texture]).min(1.0));
                    }
                }
            }
            (best.0 < f32::MAX).then_some(best.1)
        })
        .collect();
    if hits.is_empty() { 0.0 } else { hits.iter().sum::<f32>() / hits.len() as f32 }
}

/// Distance along the ray and the weights of the corners.
pub fn hit(e: [f32; 3], d: [f32; 3], t: [[f32; 3]; 3]) -> Option<(f32, [f32; 3])> {
    let sub = |a: [f32; 3], b: [f32; 3]| -> [f32; 3] { std::array::from_fn(|i| a[i] - b[i]) };
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let (u, v) = (sub(t[1], t[0]), sub(t[2], t[0]));
    let h = cross(d, v);
    let det = dot(u, h);
    if det.abs() < 1e-6 {
        return None;
    }
    let s = sub(e, t[0]);
    let b = dot(s, h) / det;
    let q = cross(s, u);
    let c = dot(d, q) / det;
    let far = dot(v, q) / det;
    (b >= 0.0 && c >= 0.0 && b + c <= 1.0 && far > 1e-3).then_some((far, [1.0 - b - c, b, c]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use room::Point;

    #[test]
    fn a_lamp_lights_what_faces_it_within_its_radius() {
        let l = Light { ambient: [0.1; 3], lamps: vec![Lamp { position: [0.0, 0.0, 50.0], radius: 100.0, color: [1.0, 0.0, 0.0] }], ..Default::default() };
        let up = l.at([0.0; 3], [0.0, 0.0, 1.0]);
        assert!((up[0] - 0.85).abs() < 1e-4 && up[1] == 0.1);
        assert_eq!(l.at([0.0; 3], [0.0, 0.0, -1.0]), [0.1; 3]);
        assert_eq!(l.at([0.0, 0.0, -60.0], [0.0, 0.0, 1.0]), [0.1; 3]);
    }

    /// On people as on the room: a place's middle has what `Light::at` has there, through the same gain and shoulder.
    #[test]
    fn people_get_the_light_of_the_room() {
        let floor = [[-300.0, -300.0, 0.0], [300.0, -300.0, 0.0], [0.0, 300.0, 0.0]];
        let one = Light { ambient: [0.1, 0.08, 0.05], lamps: vec![Lamp { position: [90.0, 30.0, 140.0], radius: 400.0, color: [0.4, 0.3, 0.2] }], ..Default::default() };
        let mut more = Light { ambient: one.ambient, directional: [0.05; 3], towards: towards(40, 300), lamps: vec![Lamp { ..one.lamps[0] }] };
        let ways: Vec<[f32; 3]> = (0..60).map(|i| { let z = i as f32 / 30.0 - 1.0; let r = (1.0 - z * z).max(0.0).sqrt(); [r * (i as f32).cos(), r * (i as f32).sin(), z] }).collect();
        let off = |l: &Light, gain: f32, less: f32| {
            let all = on_people(&[floor], gain, less, |p, n| l.at(p, n));
            let (mut most, mut sum) = (0.0f32, 0.0f32);
            for (i, s) in all.spots.iter().enumerate() {
                let each: Vec<f32> = ways.iter().map(|&n| (0..3).map(|k| (s.on(n)[k] - shown(l.at(all.at(i), n), gain, less, PEOPLE)[k]).abs()).fold(0.0, f32::max)).collect();
                most = most.max(each.iter().copied().fold(0.0, f32::max));
                sum += each.iter().sum::<f32>() / each.len() as f32;
            }
            (most, sum / all.spots.len() as f32)
        };
        let only = off(&one, 1.0, 0.0);
        more.lamps.push(Lamp { position: [-200.0, -100.0, 60.0], radius: 300.0, color: [0.1, 0.2, 0.5] });
        let two = off(&more, 2.0, 0.01);
        println!("off by at most and on average: {only:?} {two:?}");
        // One lamp is kept as it is; of more, what their colours and directions differ in is lost.
        assert!(only.0 < 0.02, "{only:?}");
        assert!(two.0 < 0.5 && two.1 < 0.1, "{two:?}");
    }

    #[test]
    fn pitch_270_shines_down_on_the_floor() {
        let l = Light { directional: [1.0; 3], towards: towards(0, 270), ..Default::default() };
        assert!((l.at([0.0; 3], [0.0, 0.0, 1.0])[0] - 1.0).abs() < 1e-5);
        assert!(l.at([0.0; 3], [0.0, 0.0, -1.0])[0] < 1e-5);
    }

    #[test]
    fn a_dark_room_is_raised_evenly_and_a_bright_one_is_not() {
        let wall = |c: f32| {
            let p = |y: f32, z: f32| Point { position: [50.0, y, z], normal: [0.0; 3], uv: [0.0; 2], color: [c, c / 2.0, 0.0] };
            vec![Mesh { texture: 0, points: vec![p(-1e4, -1e4), p(1e4, -1e4), p(0.0, 1e4)], triangles: vec![[0, 1, 2]] }]
        };
        let mut m = wall(0.2);
        let (seen, gain) = expose(&mut m, &[1.0], &[Alpha::Opaque], &[[0.0; 3]], 0.0);
        assert!((seen - 0.1).abs() < 1e-3 && (gain * seen - WANTED).abs() < 1e-4, "{seen} {gain}");
        assert!((m[0].points[0].color[0] - 0.2 * gain).abs() < 1e-4 && (m[0].points[0].color[1] - 0.1 * gain).abs() < 1e-4);
        assert_eq!(expose(&mut wall(0.8), &[1.0], &[Alpha::Opaque], &[[0.0; 3]], 0.0).1, 1.0);
        // With contrast it is as bright on average, but for what cannot be darker than black.
        let mut m = wall(0.2);
        let (_, gain) = expose(&mut m, &[0.8], &[Alpha::Opaque], &[[0.0; 3]], 0.02);
        let c = m[0].points[0].color;
        assert!((0.8 * (c[0] + c[1] + c[2]) / 3.0 - WANTED).abs() < 0.01, "{c:?} {gain}");
        assert!((c[0] - (0.2 * gain - 0.025)).abs() < 1e-4 && c[2] == 0.0, "{c:?} {gain}");
    }

    #[test]
    fn the_shoulder_keeps_hue_and_order() {
        let (a, b) = (shoulder([1.0, 0.5, 0.0]), shoulder([5.0, 2.5, 0.0]));
        assert!(a[0] < b[0] && b[0] < 2.0 && (b[0] / b[1] - 2.0).abs() < 1e-4);
        assert_eq!(shoulder([0.5; 3]), [0.5; 3]);
    }
}
