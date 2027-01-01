//! The sky as two pictures around everything: the game's dome and its clouds in the colours of the weather, grade included.

use convert::{hit, texture};
use gamedata::{Day, Game, Shape};
use rayon::prelude::*;
use room::{Image, Mesh, Point};
use std::f32::consts::TAU;

/// Half the way around, and from `LOW` to straight up; in degrees. The first and the last column of a half are those of the other, so
/// that no line is seen between them. The engine takes no wider picture, and two have 512 colours.
const SIZE: (u32, u32) = (256, 128);
pub const HALVES: usize = 2;
const LOW: f32 = -6.0;
const HIGH: f32 = 90.0;
/// How far away it is drawn, in units.
pub(crate) const FAR: f32 = 90_000.0;
/// Half a degree, in radians.
const ASIDE: f32 = 0.0094;

/// Weights of the horizon's, the lower and the upper colour by elevation in degrees, rising. The dome is as round as a bowl.
fn weights(dome: &Shape) -> Vec<(f32, [f32; 3])> {
    let mut all: Vec<(f32, [f32; 3])> = dome.positions.iter().zip(&dome.colors).map(|(p, c)| (p[2].atan2(p[0].hypot(p[1])).to_degrees(), [c[0], c[1], c[2]])).collect();
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    // A ring of corners at one height is one entry.
    let mut rings: Vec<(f32, [f32; 3], f32)> = vec![];
    for (e, w) in all {
        match rings.last_mut().filter(|r| e - r.0 / r.2 < 1.0) {
            Some(r) => (r.0, r.1, r.2) = (r.0 + e, std::array::from_fn(|i| r.1[i] + w[i]), r.2 + 1.0),
            None => rings.push((e, w, 1.0)),
        }
    }
    rings.into_iter().map(|(e, w, n)| (e / n, w.map(|v| v / n))).collect()
}

fn between(rings: &[(f32, [f32; 3])], e: f32) -> [f32; 3] {
    let i = rings.partition_point(|r| r.0 < e);
    let (Some(a), Some(b)) = (rings.get(i.saturating_sub(1)), rings.get(i.min(rings.len().saturating_sub(1)))) else { return [0.0; 3] };
    let k = if b.0 > a.0 { ((e - a.0) / (b.0 - a.0)).clamp(0.0, 1.0) } else { 0.0 };
    std::array::from_fn(|c| a.1[c] + (b.1[c] - a.1[c]) * k)
}

/// A picture that repeats, between its texels; 0 to 1.
fn sample(i: &Image, uv: [f32; 2]) -> [f32; 4] {
    let at = [uv[0] * i.width as f32 - 0.5, uv[1] * i.height as f32 - 0.5];
    let (low, part) = (at.map(|v| v.floor()), at.map(|v| v - v.floor()));
    let texel = |x: f32, y: f32| i.rgba[((low[1] + y).rem_euclid(i.height as f32) as u32 * i.width + (low[0] + x).rem_euclid(i.width as f32) as u32) as usize];
    let four = [(texel(0.0, 0.0), (1.0 - part[0]) * (1.0 - part[1])), (texel(1.0, 0.0), part[0] * (1.0 - part[1])), (texel(0.0, 1.0), (1.0 - part[0]) * part[1]), (texel(1.0, 1.0), part[0] * part[1])];
    std::array::from_fn(|c| four.iter().map(|(t, k)| f32::from(t[c]) / 255.0 * k).sum())
}

/// The colour of a layer of clouds seen from the middle, and how much it covers.
fn cloud(layer: &Shape, picture: &Image, dir: [f32; 3]) -> Option<([f32; 3], f32)> {
    let mut near = f32::MAX;
    let mut out = None;
    for t in &layer.triangles {
        let t = t.map(|i| i as usize);
        let Some((far, w)) = hit([0.0; 3], dir, t.map(|i| layer.positions[i])).filter(|h| h.0 < near) else { continue };
        near = far;
        let uv: [f32; 2] = std::array::from_fn(|k| (0..3).map(|i| w[i] * layer.uvs[t[i]][k]).sum());
        let c = sample(picture, uv);
        let fade: f32 = (0..3).map(|i| w[i] * layer.colors.get(t[i]).map_or(1.0, |c| c[3])).sum();
        out = Some(([c[0], c[1], c[2]], c[3] * fade));
    }
    out
}

/// None when the game has no such sky.
pub fn picture(game: &Game, day: &Day, half: usize) -> Option<Image> {
    let rings = weights(game.model("meshes\\sky\\atmosphere.nif").ok()?.shapes.first()?);
    let clouds = game.model("meshes\\sky\\clouds.nif").map_or(vec![], |m| m.shapes);
    let layers: Vec<(&Shape, Image, [f32; 3])> = clouds
        .iter()
        .zip(&day.clouds)
        .filter_map(|(s, c)| Some((s, texture::read(game, &c.0, 256, true).ok()?, c.1)))
        .filter(|l| l.1.rgba.iter().any(|p| p[3] > 8))
        .collect();
    let (w, h) = SIZE;
    let drawn_on = dome([0.0; 3], 0, half);
    let row = |y: u32| -> Vec<[u8; 4]> {
        (0..w)
            .map(|x| {
                let to = towards(&drawn_on, x, y);
                let share = between(&rings, to[2].atan2(to[0].hypot(to[1])).to_degrees());
                let mut color: [f32; 3] = std::array::from_fn(|c| share[0] * day.horizon[c] + share[1] * day.lower[c] + share[2] * day.upper[c]);
                // A little aside: a ray along an edge of the game's model would pass between its triangles.
                let (s, c) = ASIDE.sin_cos();
                let to = [to[0] * c - to[1] * s, to[0] * s + to[1] * c, to[2]];
                for (shape, picture, tint) in &layers {
                    if let Some((own, much)) = cloud(shape, picture, to) {
                        color = std::array::from_fn(|i| color[i] + (own[i] * tint[i] - color[i]) * much);
                    }
                }
                let [r, g, b] = day.grade.of(color).map(|v| (v.min(1.0) * 255.0).round() as u8);
                [r, g, b, 255]
            })
            .collect()
    };
    Some(Image { width: w, height: h, rgba: (0..h).into_par_iter().flat_map_iter(row).collect() })
}

/// Where one looks at the middle of a texel of a half, when the half is drawn on `dome` (around nothing): the picture is made for the very
/// triangles it is drawn on, so nothing is bent on them or cut between them, however few they are.
fn towards(dome: &Mesh, x: u32, y: u32) -> [f32; 3] {
    let size = [SIZE.0 as f32, SIZE.1 as f32];
    let at = [x as f32 + 0.5, y as f32 + 0.5];
    let mut best = (f32::MIN, [0.0; 3]);
    for t in &dome.triangles {
        let p = t.map(|i| &dome.points[i as usize]);
        let q = p.map(|p| [p.uv[0] * size[0], p.uv[1] * size[1]]);
        let twice = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        let all = twice(q[0], q[1], q[2]);
        let share: [f32; 3] = std::array::from_fn(|i| twice(at, q[(i + 1) % 3], q[(i + 2) % 3]) / all);
        // How far inside it is, in texels; less than nothing outside. Half of the topmost row of triangles is on none of them: there the
        // nearest one goes on, for the console mixes each texel with its neighbours.
        let inside = (0..3).map(|i| share[i] * all.abs() / (q[(i + 1) % 3][0] - q[(i + 2) % 3][0]).hypot(q[(i + 1) % 3][1] - q[(i + 2) % 3][1])).fold(f32::MAX, f32::min);
        if inside > best.0 {
            best = (inside, std::array::from_fn(|c| (0..3).map(|i| share[i] * p[i].position[c]).sum()));
        }
    }
    let long = best.1.iter().map(|v| v * v).sum::<f32>().sqrt().max(1.0);
    best.1.map(|v| v / long)
}

/// Sine and cosine of the direction at a part of a half.
fn around(half: usize, part: f32) -> (f32, f32) {
    ((half as f32 + part) / HALVES as f32 * TAU).sin_cos()
}

/// What a half of the picture is drawn on, around an eye at `at`.
pub fn dome(at: [f32; 3], texture: usize, half: usize) -> Mesh {
    const AROUND: u32 = 6;
    const RINGS: [f32; 5] = [LOW, 8.0, 28.0, 56.0, HIGH];
    let mut m = Mesh { texture, ..Default::default() };
    for e in RINGS {
        for i in 0..=AROUND {
            let part = i as f32 / AROUND as f32;
            let ((s, c), (up, flat)) = (around(half, part), e.to_radians().sin_cos());
            let position = [at[0] + c * flat * FAR, at[1] + s * flat * FAR, at[2] + up * FAR];
            // From the middle of the first texel to that of the last one.
            let uv = [(0.5 + part * (SIZE.0 - 1) as f32) / SIZE.0 as f32, ((HIGH - e) / (HIGH - LOW)).clamp(0.004, 0.996)];
            m.points.push(Point { position, normal: [0.0; 3], uv, color: [1.0; 3] });
        }
    }
    let wide = AROUND + 1;
    for r in 0..RINGS.len() as u32 - 1 {
        for i in 0..AROUND {
            let (a, b) = (r * wide + i, (r + 1) * wide + i);
            m.triangles.push([a, a + 1, b]);
            if r + 2 < RINGS.len() as u32 {
                m.triangles.push([a + 1, b + 1, b]);
            }
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_dome_is_closed_and_each_half_has_its_picture_once() {
        let at = [5.0, 6.0, 7.0];
        let halves: Vec<Mesh> = (0..HALVES).map(|h| dome(at, 3 + h, h)).collect();
        assert_eq!(halves.iter().map(|m| m.triangles.len()).sum::<usize>(), 12 * 2 * 3 + 12);
        let mut edges = std::collections::HashMap::new();
        for m in &halves {
            for t in &m.triangles {
                let p = t.map(|i| &m.points[i as usize]);
                assert!(p.iter().all(|a| p.iter().all(|b| (a.uv[0] - b.uv[0]).abs() < 0.17)), "a triangle runs backwards over the picture");
                let place = p.map(|p| p.position.map(|v| (v / 16.0).round() as i32));
                (0..3).for_each(|i| *edges.entry((place[i].min(place[(i + 1) % 3]), place[i].max(place[(i + 1) % 3]))).or_insert(0) += 1);
            }
        }
        let low = ((at[2] + LOW.to_radians().sin() * FAR) / 16.0).round() as i32;
        assert!(edges.iter().all(|((a, b), &n)| n == if a[2] == low && b[2] == low { 1 } else { 2 }), "a gap between two triangles");
        let far = |p: &Point| (0..3).map(|i| (p.position[i] - at[i]).powi(2)).sum::<f32>().sqrt();
        assert!(halves.iter().flat_map(|m| &m.points).all(|p| (far(p) - FAR).abs() < 1.0));
        assert!(halves.iter().all(|m| m.points[0].uv[0] == 0.5 / 256.0 && m.points[6].uv[0] == 255.5 / 256.0));
    }

    /// What is drawn in a direction is what the picture was made for in that direction: no cut where two triangles meet, and nothing bent.
    #[test]
    fn the_sky_is_whole_right_up_to_the_top() {
        let halves: Vec<Mesh> = (0..HALVES).map(|h| dome([0.0; 3], h, h)).collect();
        let (mut worst, mut at) = (0.0f32, [0.0f32; 2]);
        for k in 0..20_000u32 {
            // Spread evenly over the dome, by the golden angle.
            let (turn, up) = ((k as f32 * 0.618_034).fract() * TAU, 0.001 + 0.998 * (k as f32 + 0.5) / 20_000.0);
            let flat = (1.0 - up * up).sqrt();
            let to = [turn.cos() * flat, turn.sin() * flat, up];
            let Some((half, uv)) = halves.iter().enumerate().find_map(|(h, m)| {
                m.triangles.iter().find_map(|t| {
                    let p = t.map(|i| &m.points[i as usize]);
                    hit([0.0; 3], to, p.map(|p| p.position)).map(|(_, w)| (h, [0, 1].map(|c| (0..3).map(|i| w[i] * p[i].uv[c]).sum::<f32>())))
                })
            }) else { continue }; // along an edge
            let spot = [uv[0] * SIZE.0 as f32 - 0.5, uv[1] * SIZE.1 as f32 - 0.5];
            let (low, part) = (spot.map(f32::floor), spot.map(|v| v - v.floor()));
            let mut drawn = [0.0f32; 3];
            for (x, y, share) in [(0.0, 0.0, (1.0 - part[0]) * (1.0 - part[1])), (1.0, 0.0, part[0] * (1.0 - part[1])), (0.0, 1.0, (1.0 - part[0]) * part[1]), (1.0, 1.0, part[0] * part[1])] {
                let t = towards(&halves[half], (low[0] + x).clamp(0.0, SIZE.0 as f32 - 1.0) as u32, (low[1] + y).clamp(0.0, SIZE.1 as f32 - 1.0) as u32);
                (0..3).for_each(|i| drawn[i] += t[i] * share);
            }
            let long = drawn.iter().map(|v| v * v).sum::<f32>().sqrt();
            let off = ((0..3).map(|i| drawn[i] * to[i]).sum::<f32>() / long).clamp(-1.0, 1.0).acos().to_degrees();
            if off > worst { (worst, at) = (off, [turn.to_degrees(), up.asin().to_degrees()]) }
        }
        assert!(worst < 1.0, "{worst:.1} degrees beside, looking {:.0} degrees round and {:.0} up", at[0], at[1]);
    }

    #[test]
    fn colours_run_from_ring_to_ring() {
        let rings = [(0.0, [1.0, 0.0, 0.0]), (10.0, [0.0, 1.0, 0.0]), (90.0, [0.0, 0.0, 1.0])];
        assert_eq!(between(&rings, -5.0), [1.0, 0.0, 0.0]);
        assert_eq!(between(&rings, 5.0), [0.5, 0.5, 0.0]);
        assert_eq!(between(&rings, 50.0), [0.0, 0.5, 0.5]);
        assert_eq!(between(&rings, 95.0), [0.0, 0.0, 1.0]);
    }
}
