//! The demo's moving things, designed for this project and made by code: walking figures of
//! thrown pottery, and the glaze gun that they and the player use.

use crate::pottery::{cloud, grain, shade, Shop};
use room::{Alpha, Image, Mesh};
use std::f32::consts::TAU;

const BISQUE: usize = 0;
const GLAZED: usize = 1;
const EMBER: usize = 2;
const COPPER: usize = 3;
const TEXTURES: usize = 6;

/// The whole models file. The order of the parts is `Part` in runtime/core/model.h.
#[must_use]
pub fn build() -> Vec<u8> {
    let parts = [hips(), torso(), head(), upper_arm(), forearm(), thigh(), shin(), gun()];
    let textures: Vec<_> = textures().into_iter().enumerate().map(|(i, t)| t.index(if i < 4 { Alpha::Opaque } else { Alpha::Blend })).collect();
    room::model::write(&textures, &parts)
}

fn shop() -> Shop {
    Shop { meshes: (0..TEXTURES).map(|texture| Mesh { texture, ..Default::default() }).collect(), detail: 8 }
}

fn done(mut s: Shop) -> Vec<Mesh> {
    for p in s.meshes.iter_mut().flat_map(|m| &mut m.points) {
        // Light from above, and a little on what faces ahead.
        p.color = [0.74 + 0.27 * p.normal[2] + 0.1 * p.normal[0]; 3];
    }
    s.meshes.retain(|m| !m.triangles.is_empty());
    s.meshes.iter().map(Mesh::weld).collect()
}

/// Turns what stands along z so that it points along x.
fn lay(mut s: Shop, into: &mut Shop, at: [f32; 3]) {
    for (m, to) in s.meshes.iter_mut().zip(&mut into.meshes) {
        let first = to.points.len() as u32;
        for p in &mut m.points {
            let turn = |v: [f32; 3]| [v[2], v[1], -v[0]];
            p.position = turn(p.position);
            p.normal = turn(p.normal);
            for i in 0..3 {
                p.position[i] += at[i];
            }
        }
        to.points.append(&mut m.points);
        to.triangles.extend(m.triangles.iter().map(|t| t.map(|i| i + first)));
    }
}

fn hips() -> Vec<Mesh> {
    let mut s = shop();
    s.turned(BISQUE, [0.0; 3], &[(0.0, -9.0), (11.0, -7.0), (16.0, 0.0), (11.0, 5.0), (0.0, 6.0)], 10);
    done(s)
}

/// A pear-shaped jar, glazed from the shoulders down, with a collar.
fn torso() -> Vec<Mesh> {
    let mut s = shop();
    s.turned(GLAZED, [0.0; 3], &[(0.0, 0.0), (10.0, 0.0), (15.0, 8.0), (19.5, 20.0), (20.0, 29.0), (15.0, 36.0), (9.0, 39.0)], 11);
    s.turned(COPPER, [0.0, 0.0, 37.0], &[(8.0, 0.0), (11.0, 1.0), (11.0, 3.5), (6.0, 5.0)], 8);
    for y in [-19.0, 19.0] {
        s.turned(BISQUE, [0.0, y, 28.0], &[(0.0, 0.0), (6.5, 3.0), (6.5, 8.0), (0.0, 11.0)], 6);
    }
    done(s)
}

/// A lidded pot. The fire shows through a slot in front.
fn head() -> Vec<Mesh> {
    let mut s = shop();
    s.turned(BISQUE, [0.0; 3], &[(5.0, 0.0), (10.0, 3.0), (13.5, 9.0), (13.0, 16.0), (10.5, 20.0)], 10);
    s.turned(GLAZED, [0.0, 0.0, 19.0], &[(13.5, 0.0), (12.5, 2.5), (2.2, 6.0), (3.4, 9.0), (0.0, 11.0)], 8);
    s.surface(EMBER, 6, 1, |a, b| {
        let (y, x) = ((a - 0.5) * 1.9).sin_cos();
        ([x * 14.4, y * 14.4, 9.0 + b * 5.5], [x, y, 0.0], [a, b])
    });
    for y in [-1.0f32, 1.0] {
        // Handles, like those of an amphora.
        s.surface(BISQUE, 5, 2, |a, b| {
            let (up, out) = (a * TAU / 2.0).sin_cos();
            ([(b - 0.5) * 4.0, y * (12.0 + up * 6.5), 10.5 + out * 6.0], [0.0, y * up, out], [a, b])
        });
    }
    done(s)
}

/// Beads of clay on a cord, one large and one small, hanging from the joint.
fn limb(texture: usize, wide: f32, long: f32) -> Shop {
    let mut s = shop();
    s.turned(texture, [0.0, 0.0, -long], &[(0.0, 0.0), (wide * 0.7, 1.5), (wide * 0.85, long * 0.35), (wide, long * 0.7), (wide * 0.7, long * 0.95), (0.0, long + 2.0)], 8);
    s
}

fn upper_arm() -> Vec<Mesh> {
    done(limb(BISQUE, 5.6, 21.0))
}

fn forearm() -> Vec<Mesh> {
    let mut s = limb(GLAZED, 5.2, 20.0);
    s.turned(COPPER, [0.0, 0.0, -20.0], &[(5.5, 0.0), (6.0, 1.5), (5.0, 3.5)], 8);
    done(s)
}

fn thigh() -> Vec<Mesh> {
    done(limb(BISQUE, 7.6, 27.0))
}

fn shin() -> Vec<Mesh> {
    let mut s = limb(GLAZED, 6.4, 28.0);
    // The foot is half a bowl, longer in front.
    s.surface(BISQUE, 8, 2, |a, b| {
        let (y, x) = (a * TAU).sin_cos();
        let r = 1.0 - b * b;
        ([3.0 + x * r * 10.5, y * r * 6.5, -30.0 + b * 7.0], [x * 0.7, y * 0.7, 0.7], [a * 2.0, b])
    });
    done(s)
}

/// A jar of glaze over a copper tube with a flared mouth. The hand is at the origin, x is ahead.
fn gun() -> Vec<Mesh> {
    let mut s = shop();
    let mut tube = shop();
    tube.turned(COPPER, [0.0; 3], &[(0.0, -7.0), (2.6, -6.5), (2.6, 4.0), (1.7, 5.0), (1.7, 15.0), (3.3, 20.0), (0.0, 14.0)], 8);
    lay(tube, &mut s, [0.0, 0.0, 3.0]);
    s.turned(GLAZED, [1.0, 0.0, 5.0], &[(2.0, 0.0), (3.6, 1.8), (4.1, 3.8), (3.2, 6.2), (2.0, 7.4)], 10);
    s.turned(COPPER, [1.0, 0.0, 12.0], &[(2.4, 0.0), (2.6, 1.2), (0.0, 2.0)], 8);
    s.block(BISQUE, [-5.0, -1.4, -5.5], [-1.5, 1.4, 2.0], 9.0);
    s.block(COPPER, [-1.5, -0.6, -2.5], [2.6, 0.6, -1.7], 9.0);
    done(s)
}

fn textures() -> [Image; TEXTURES] {
    let fall = |x: u32, y: u32| {
        let (dx, dy) = (x as f32 - 15.5, y as f32 - 15.5);
        (1.0 - dx.hypot(dy) / 15.5).clamp(0.0, 1.0)
    };
    [
        // Fired clay with the rings of the wheel and dark specks.
        Image::from_fn(64, 64, |x, y| {
            let speck = if grain(x, y, 31) > 0.965 { 0.62 } else { 1.0 };
            shade([226.0, 178.0, 134.0], (0.84 + 0.13 * (y as f32 * TAU / 8.0).sin() + 0.12 * cloud(x, y, 16, 64, 32)) * speck)
        }),
        // Plum glaze that ran over it in drops.
        Image::from_fn(64, 64, |x, y| {
            let a = x as f32 / 64.0 * TAU;
            let edge = 13.0 + 6.0 * (a * 2.0).sin() + 4.0 * (a * 5.0).cos();
            let y = y as f32;
            if y < edge {
                shade([226.0, 178.0, 134.0], 0.88 + 0.1 * grain(x, y as u32, 33))
            } else {
                shade([132.0, 58.0, 104.0], if y < edge + 2.0 { 1.5 } else { 0.8 + 0.5 * cloud(x, y as u32, 8, 64, 34) })
            }
        }),
        Image::from_fn(32, 16, |x, y| {
            let (dx, dy) = ((x as f32 - 15.5) / 15.5, (y as f32 - 7.5) / 7.5);
            let heat = (1.0 - (dx * dx * 0.7 + dy * dy)).max(0.0);
            [(90.0 + 330.0 * heat).min(255.0) as u8, (14.0 + 240.0 * heat * heat).min(255.0) as u8, (8.0 + 110.0 * heat * heat * heat) as u8, 255]
        }),
        Image::from_fn(64, 64, |x, y| {
            let green = cloud(x, y, 16, 64, 35);
            let c = if green > 0.68 { [96.0, 158.0, 132.0] } else { [206.0, 124.0, 78.0] };
            shade(c, 0.75 + 0.35 * cloud(x, y, 4, 64, 36) + 0.12 * (y as f32 * TAU / 16.0).sin())
        }),
        // Smoke: soft and uneven.
        Image::from_fn(32, 32, |x, y| {
            let a = fall(x, y).powf(0.8) * (0.45 + 0.75 * cloud(x, y, 8, 32, 37)) * 230.0;
            [255, 255, 255, a.clamp(0.0, 255.0) as u8]
        }),
        Image::from_fn(32, 32, |x, y| [255, 255, 255, (fall(x, y).powi(2) * 255.0) as u8]),
    ]
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_figure_is_light_enough() {
        let d = super::build();
        let u = |at: usize| u32::from_le_bytes(d[at..at + 4].try_into().unwrap()) as usize;
        let (parts, batches) = (u(28), u(32));
        let triangles: Vec<usize> = (0..u(12)).map(|p| (0..u(parts + p * 16 + 4)).map(|b| u(batches + (u(parts + p * 16) + b) * 48 + 8) / 3).sum()).collect();
        let [hips, torso, head, arm, fore, thigh, shin, gun] = triangles[..] else { panic!() };
        let figure = hips + torso + head + gun + 2 * (arm + fore + thigh + shin);
        println!("{triangles:?}, a figure {figure}");
        assert!(figure < 1400, "{figure}");
    }
}
