//! Draws a room file on the PC roughly as the console would: per-vertex light, 16-bit colour, and texels as the GS takes them or
//! better. For checking the data, not the console's speed.

use crate::{Alpha, Room, Vertex};

pub const WIDTH: usize = 512;
pub const HEIGHT: usize = 448;
const NEAR: f32 = 4.0;

pub struct Camera {
    pub eye: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
}

/// How texels become dots.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lens {
    /// The nearest texel. Fast, for checking shapes.
    Nearest,
    /// The four nearest ones, mixed, as the GS does it.
    Console,
    /// The same with so many samples each way in a dot, and all colours: what everything would look like at its best.
    Best(usize),
}

/// The four texels around a place, mixed.
fn mixed(t: &crate::Indexed, u: f32, v: f32) -> [f32; 4] {
    let (w, h) = (t.width as i32, t.height as i32);
    let (x, y) = ((u - u.floor()) * w as f32 - 0.5, (v - v.floor()) * h as f32 - 0.5);
    let (i, j) = (x.floor(), y.floor());
    let (a, b) = (x - i, y - j);
    let at = |di: i32, dj: i32| t.palette[t.indices[((j as i32 + dj).rem_euclid(h) * w + (i as i32 + di).rem_euclid(w)) as usize] as usize];
    let four = [(at(0, 0), (1.0 - a) * (1.0 - b)), (at(1, 0), a * (1.0 - b)), (at(0, 1), (1.0 - a) * b), (at(1, 1), a * b)];
    std::array::from_fn(|k| four.iter().map(|(c, part)| f32::from(c[k]) * part).sum())
}

#[derive(Clone, Copy)]
struct Corner {
    /// Right, up, forward.
    p: [f32; 3],
    /// u, v, r, g, b
    a: [f32; 5],
}

/// Where the player looks from at the start: `PLAYER_EYE` of `runtime/core/player.h` above the feet.
pub fn eye(room: &Room) -> [f32; 3] {
    [room.spawn[0], room.spawn[1], room.spawn[2] + 114.0]
}

/// RGB8, row by row, and how many triangles reached the screen.
pub fn draw(room: &Room, cam: &Camera) -> (Vec<u8>, usize) {
    let (color, _, drawn) = draw_deep(room, cam);
    (color, drawn)
}
/// The same with 1 / distance for each dot; 0 where nothing is.
pub fn draw_deep(room: &Room, cam: &Camera) -> (Vec<u8>, Vec<f32>, usize) {
    paint(room, cam, Lens::Nearest, 1)
}
/// The picture through another lens.
pub fn draw_through(room: &Room, cam: &Camera, lens: Lens) -> Vec<u8> {
    let Lens::Best(n) = lens else { return paint(room, cam, lens, 1).0 };
    let large = paint(room, cam, lens, n).0;
    let mean = |x: usize, y: usize, k: usize| (0..n * n).map(|i| u32::from(large[((y * n + i / n) * WIDTH * n + x * n + i % n) * 3 + k])).sum::<u32>() / (n * n) as u32;
    (0..WIDTH * HEIGHT * 3).map(|i| mean(i / 3 % WIDTH, i / 3 / WIDTH, i % 3) as u8).collect()
}

/// `n` times as many dots each way.
fn paint(room: &Room, cam: &Camera, lens: Lens, n: usize) -> (Vec<u8>, Vec<f32>, usize) {
    let (sy, cy) = cam.yaw.sin_cos();
    let (sp, cp) = cam.pitch.sin_cos();
    let view = |v: &Vertex| {
        let d: [f32; 3] = std::array::from_fn(|i| v.position[i] - cam.eye[i]);
        let ahead = d[0] * cy + d[1] * sy;
        let c = v.color.map(|c| f32::from(c) / 128.0);
        Corner { p: [d[0] * sy - d[1] * cy, d[2] * cp - ahead * sp, ahead * cp + d[2] * sp], a: [v.uv[0], v.uv[1], c[0], c[1], c[2]] }
    };
    let mut color = vec![0u8; WIDTH * HEIGHT * 3 * n * n];
    let mut depth = vec![0f32; WIDTH * HEIGHT * n * n]; // 1 / distance
    let mut drawn = 0;
    for b in &room.batches {
        let tex = &room.textures[b.texture as usize];
        let v = &room.vertices[b.first as usize..][..b.count as usize];
        for t in v.as_chunks::<3>().0 {
            let poly = clip([view(&t[0]), view(&t[1]), view(&t[2])]);
            let mut hit = false;
            for i in 2..poly.len() {
                hit |= fill([poly[0], poly[i - 1], poly[i]], tex, lens, n, &mut color, &mut depth);
            }
            drawn += usize::from(hit);
        }
    }
    (color, depth, drawn)
}

fn clip(t: [Corner; 3]) -> Vec<Corner> {
    let mut out = Vec::with_capacity(4);
    for i in 0..3 {
        let (a, b) = (t[i], t[(i + 1) % 3]);
        if a.p[2] >= NEAR {
            out.push(a);
        }
        if (a.p[2] >= NEAR) != (b.p[2] >= NEAR) {
            let k = (NEAR - a.p[2]) / (b.p[2] - a.p[2]);
            out.push(Corner { p: std::array::from_fn(|i| a.p[i] + (b.p[i] - a.p[i]) * k), a: std::array::from_fn(|i| a.a[i] + (b.a[i] - a.a[i]) * k) });
        }
    }
    out
}

fn fill(t: [Corner; 3], tex: &crate::Indexed, lens: Lens, n: usize, color: &mut [u8], depth: &mut [f32]) -> bool {
    let (width, height) = (WIDTH * n, HEIGHT * n);
    // 75 degrees across on a 4:3 screen.
    let fx = width as f32 / 2.0 / 37.5f32.to_radians().tan();
    let fy = fx * (height as f32 / 3.0) / (width as f32 / 4.0);
    let s = t.map(|c| [width as f32 / 2.0 + c.p[0] / c.p[2] * fx, height as f32 / 2.0 - c.p[1] / c.p[2] * fy]);
    let edge = |a: [f32; 2], b: [f32; 2], x: f32, y: f32| (b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0]);
    let area = edge(s[0], s[1], s[2][0], s[2][1]);
    if area.abs() < 1e-6 {
        return false;
    }
    let range = |i: usize, most: usize| {
        let v = s.map(|p| p[i]);
        let lo = v.iter().copied().fold(f32::MAX, f32::min).clamp(0.0, most as f32);
        let hi = v.iter().copied().fold(f32::MIN, f32::max).clamp(0.0, most as f32);
        lo as usize..(hi.ceil() as usize).min(most)
    };
    let mut hit = false;
    for y in range(1, height) {
        for x in range(0, width) {
            let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
            let w = [edge(s[1], s[2], px, py) / area, edge(s[2], s[0], px, py) / area, edge(s[0], s[1], px, py) / area];
            if w.iter().any(|w| *w < 0.0) {
                continue;
            }
            let q: [f32; 3] = std::array::from_fn(|i| w[i] / t[i].p[2]);
            let inv = q[0] + q[1] + q[2];
            let at = y * width + x;
            if inv <= depth[at] {
                continue;
            }
            let a: [f32; 5] = std::array::from_fn(|k| (0..3).map(|i| q[i] * t[i].a[k]).sum::<f32>() / inv);
            let texel = |v: f32, n: u32| ((v - v.floor()) * n as f32).min(n as f32 - 1.0) as usize;
            let c = match lens {
                Lens::Nearest => tex.palette[tex.indices[texel(a[1], tex.height) * tex.width as usize + texel(a[0], tex.width)] as usize].map(f32::from),
                _ => mixed(tex, a[0], a[1]),
            };
            if tex.alpha == Alpha::Cutout && c[3] < 128.0 {
                continue;
            }
            let part = c[3] / 255.0;
            if tex.alpha <= Alpha::Cutout {
                depth[at] = inv;
            }
            for k in 0..3 {
                let (light, behind) = ((c[k] * a[2 + k]).min(255.0), f32::from(color[at * 3 + k]));
                let v = match tex.alpha {
                    Alpha::Blend => behind + (light - behind) * part,
                    Alpha::Add => (behind + light * part).min(255.0),
                    _ => light,
                } as u8;
                // 5 bits, and as light as before on the average: the console does so in rooms (law 1.19). Outdoors it is darker by up to 4.
                color[at * 3 + k] = if n > 1 { v } else { v.saturating_add(4) & 0xf8 };
            }
            hit = true;
        }
    }
    hit
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blending_and_adding_use_the_alpha_and_leave_the_depth() {
        use crate::{Collision, Image, Mesh, Point};
        let sheet = |texture: usize, x: f32| Mesh {
            texture,
            points: [[-900.0, -900.0], [900.0, -900.0], [0.0, 900.0]].map(|p| Point { position: [x, p[0], p[1]], normal: [0.0; 3], uv: [0.5; 2], color: [1.0; 3] }).to_vec(),
            triangles: vec![[0, 1, 2]],
        };
        let see = |alpha| {
            let wall = Image::from_fn(8, 8, |_, _| [80, 0, 0, 255]).index(Alpha::Opaque);
            let pane = Image::from_fn(8, 8, |_, _| [160, 160, 0, 128]).index(alpha);
            // The nearer pane comes first in the file and must not hide the other.
            let r = Room::build([0.0; 3], 0.0, vec![wall, pane], &[sheet(1, 50.0), sheet(1, 60.0), sheet(0, 100.0)], Collision::build(&[]).unwrap());
            let img = draw(&r, &Camera { eye: [0.0; 3], yaw: 0.0, pitch: 0.0 }).0;
            let at = (HEIGHT / 2 * WIDTH + WIDTH / 2) * 3;
            [img[at], img[at + 1]]
        };
        assert!(see(Alpha::Add).iter().zip([240, 160]).all(|(a, b)| a.abs_diff(b) < 20), "{:?}", see(Alpha::Add));
        assert!(see(Alpha::Blend).iter().zip([140, 120]).all(|(a, b)| a.abs_diff(b) < 20), "{:?}", see(Alpha::Blend));
    }

    #[test]
    fn a_fine_pattern_is_even_at_its_best_and_sparkles_on_the_console() {
        use crate::{Collision, Image, Mesh, Point};
        let board = Image::from_fn(8, 8, |x, y| if (x + y) % 2 == 0 { [200, 200, 200, 255] } else { [40, 40, 40, 255] }).index(Alpha::Opaque);
        let wall = |far: f32, whole: f32| {
            let corner = |a: f32, b: f32| Point { position: [far, a * far * 4.0, b * far * 4.0], normal: [0.0; 3], uv: [a * whole, b * whole], color: [1.0; 3] };
            let wall = Mesh { texture: 0, points: vec![corner(-1.0, -1.0), corner(1.0, -1.0), corner(0.0, 1.5)], triangles: vec![[0, 1, 2]] };
            Room::build([0.0; 3], 0.0, vec![board.clone()], &[wall], Collision::build(&[]).unwrap())
        };
        let (fine, large) = (wall(100.0, 517.3), wall(100.0, 0.02));
        let unrest = |r: &Room, lens| {
            let p = draw_through(r, &Camera { eye: [0.0; 3], yaw: 0.0, pitch: 0.0 }, lens);
            let of: Vec<f32> = (0..64 * 64).map(|i| f32::from(p[((HEIGHT / 2 - 32 + i / 64) * WIDTH + WIDTH / 2 - 32 + i % 64) * 3])).collect();
            let mean = of.iter().sum::<f32>() / of.len() as f32;
            (mean, (of.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / of.len() as f32).sqrt())
        };
        let (best, console) = (unrest(&fine, Lens::Best(4)), unrest(&fine, Lens::Console));
        assert!((best.0 - 120.0).abs() < 10.0 && best.1 * 3.0 < console.1, "{best:?} {console:?}");
        // Close to it, one texel goes over into the next, and more samples change nothing.
        let (best, console, nearest) = (unrest(&large, Lens::Best(4)), unrest(&large, Lens::Console), unrest(&large, Lens::Nearest));
        assert!((best.0 - console.0).abs() < 8.0 && (best.1 - console.1).abs() < 6.0, "{best:?} {console:?}");
        assert!(nearest.1 < 1.0 || nearest.1 > console.1, "{nearest:?} {console:?}");
    }
}
