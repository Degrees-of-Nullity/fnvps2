//! The test room: a pottery workshop, designed for this project and made entirely by code.
//! `detail` scales how finely everything round is divided, to find the console's limits.

use room::{Alpha, Collision, Image, Lights, Mesh, Point, Room};
use std::f32::consts::{PI, TAU};

const HALF_X: f32 = 420.0;
const HALF_Y: f32 = 300.0;
const WALL: f32 = 210.0;
const VAULT: f32 = 130.0;

const TILES: usize = 0;
const PLASTER: usize = 1;
pub const CLAY: usize = 2;
pub const GLAZE: usize = 3;
const WOOD: usize = 4;
const BRICK: usize = 5;
const LATTICE: usize = 6;

struct Light {
    at: [f32; 3],
    color: [f32; 3],
    reach: f32,
}

const LIGHTS: [Light; 3] = [
    // The kiln's mouth, then two windows.
    Light { at: [250.0, 0.0, 70.0], color: [1.5, 0.62, 0.2], reach: 420.0 },
    Light { at: [-200.0, -260.0, 190.0], color: [0.55, 0.72, 0.95], reach: 520.0 },
    Light { at: [40.0, -260.0, 190.0], color: [0.55, 0.72, 0.95], reach: 520.0 },
];
const AMBIENT: [f32; 3] = [0.3, 0.28, 0.33];

/// Something that stands about and can be taken: its number, and how it is made.
pub type Loose<'a> = (u32, &'a dyn Fn(&mut Shop));

/// The meshes of a room, and of the loose things after them, lit, with their owners as `Room::build_loose` takes them.
pub fn with_loose(s: Shop, loose: &[Loose], light: impl Fn([f32; 3], [f32; 3]) -> [f32; 3]) -> (Vec<Mesh>, Vec<u32>) {
    let (textures, detail) = (s.meshes.len(), s.detail);
    let mut all: Vec<(u32, Mesh)> = s.meshes.into_iter().map(|m| (0, m)).collect();
    for (id, make) in loose {
        let mut one = Shop { meshes: (0..textures).map(|texture| Mesh { texture, ..Default::default() }).collect(), detail };
        make(&mut one);
        all.extend(one.meshes.into_iter().filter(|m| !m.triangles.is_empty()).map(|m| (*id, m)));
    }
    for p in all.iter_mut().flat_map(|m| &mut m.1.points) {
        p.color = light(p.position, p.normal);
    }
    all.into_iter().map(|(id, m)| (m.weld(), id)).unzip()
}

#[must_use]
pub fn build(detail: u32) -> Room {
    furnished(detail, &[])
}

#[must_use]
pub fn furnished(detail: u32, loose: &[Loose]) -> Room {
    let (meshes, owners) = with_loose(shop(detail.clamp(1, 64), false), loose, lit);
    let textures = textures().into_iter().enumerate().map(|(i, t)| t.index(if i == LATTICE { Alpha::Cutout } else { Alpha::Opaque })).collect();
    // What stops people and shots is coarser than what is drawn, whatever the detail.
    let solid = shop(4, true);
    let solid: Vec<_> = solid.meshes.iter().flat_map(|m| m.triangles.iter().map(|t| t.map(|i| m.points[i as usize].position))).collect();
    let mut room = Room::build_loose([-360.0, -40.0, 0.0], 0.12, textures, &meshes, &owners, Collision::build(&solid).expect("the workshop is small"));
    room.light = Some(Lights::over(&solid, lit));
    room
}

fn shop(detail: u32, solid: bool) -> Shop {
    let mut s = Shop { meshes: (0..7).map(|texture| Mesh { texture, ..Default::default() }).collect(), detail };
    s.shell();
    s.kiln();
    s.shelves(solid);
    s.wheel([-130.0, 60.0, 0.0]);
    s.wheel([-250.0, -90.0, 0.0]);
    for x in [-280.0, 0.0] {
        for y in [-190.0, 190.0] {
            s.turned(CLAY, [x, y, 0.0], &[(26.0, 0.0), (26.0, 12.0), (17.0, 22.0), (15.0, 170.0), (24.0, 190.0), (28.0, WALL)], 12);
        }
    }
    // A row of big jars along the far wall.
    for i in 0..5 {
        let at = [-330.0 + i as f32 * 95.0, 262.0, 0.0];
        s.turned(if i % 2 == 0 { GLAZE } else { CLAY }, at, &jar(24.0 + (i % 3) as f32 * 4.0, 78.0 - (i % 2) as f32 * 16.0), 16);
    }
    s
}

fn lit(p: [f32; 3], n: [f32; 3]) -> [f32; 3] {
    let mut c = AMBIENT;
    for l in &LIGHTS {
        let d: [f32; 3] = std::array::from_fn(|i| l.at[i] - p[i]);
        let len = d.iter().map(|v| v * v).sum::<f32>().sqrt().max(1.0);
        let facing = (0..3).map(|i| d[i] * n[i]).sum::<f32>() / len;
        let near = (1.0 - len / l.reach).max(0.0);
        for i in 0..3 {
            c[i] += l.color[i] * (facing * 0.8 + 0.2).max(0.0) * near;
        }
    }
    c
}

/// Outline of a jar: radius and height from the foot to the inside of the neck.
pub fn jar(r: f32, h: f32) -> Vec<(f32, f32)> {
    (0..=10)
        .map(|i| {
            let t = i as f32 / 10.0;
            (r * (0.5 + 0.5 * (t * PI * 0.93).sin().powf(0.8)) * (1.0 - 0.25 * t), h * t)
        })
        .chain([(r * 0.46, h * 1.04), (r * 0.3, h)])
        .collect()
}

pub struct Shop {
    pub meshes: Vec<Mesh>,
    pub detail: u32,
}

impl Shop {
    /// A grid of quads over (u, v) in 0..1; `f` gives position, normal and texture coordinates.
    pub fn surface(&mut self, texture: usize, nu: u32, nv: u32, f: impl Fn(f32, f32) -> ([f32; 3], [f32; 3], [f32; 2])) {
        let m = &mut self.meshes[texture];
        let base = m.points.len() as u32;
        for j in 0..=nv {
            for i in 0..=nu {
                let (position, normal, uv) = f(i as f32 / nu as f32, j as f32 / nv as f32);
                m.points.push(Point { position, normal, uv, color: [1.0; 3] });
            }
        }
        for j in 0..nv {
            for i in 0..nu {
                let a = base + j * (nu + 1) + i;
                let b = a + nu + 1;
                m.triangles.extend([[a, a + 1, b + 1], [a, b + 1, b]]);
            }
        }
    }

    /// A flat panel from `o` along `u` and `v`, facing u x v. `tile` is the size of one texture.
    pub fn panel(&mut self, texture: usize, o: [f32; 3], u: [f32; 3], v: [f32; 3], tile: f32) {
        let len = |a: [f32; 3]| a.iter().map(|x| x * x).sum::<f32>().sqrt();
        let (lu, lv) = (len(u), len(v));
        let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]].map(|c| c / (lu * lv));
        // Lighting is per vertex, so even a flat wall has to be divided.
        let cells = |l: f32| ((l / 480.0 * self.detail as f32).ceil() as u32).max(1);
        self.surface(texture, cells(lu), cells(lv), |a, b| (std::array::from_fn(|i| o[i] + u[i] * a + v[i] * b), n, [a * lu / tile, b * lv / tile]));
    }

    pub fn block(&mut self, texture: usize, lo: [f32; 3], hi: [f32; 3], tile: f32) {
        let [x, y, z] = std::array::from_fn(|i| hi[i] - lo[i]);
        self.panel(texture, lo, [x, 0.0, 0.0], [0.0, 0.0, z], tile);
        self.panel(texture, [hi[0], hi[1], lo[2]], [-x, 0.0, 0.0], [0.0, 0.0, z], tile);
        self.panel(texture, [lo[0], hi[1], lo[2]], [0.0, -y, 0.0], [0.0, 0.0, z], tile);
        self.panel(texture, [hi[0], lo[1], lo[2]], [0.0, y, 0.0], [0.0, 0.0, z], tile);
        self.panel(texture, [lo[0], lo[1], hi[2]], [x, 0.0, 0.0], [0.0, y, 0.0], tile);
        self.panel(texture, [lo[0], hi[1], lo[2]], [x, 0.0, 0.0], [0.0, -y, 0.0], tile);
    }

    /// A shape turned on a lathe, from (radius, height) pairs.
    pub fn turned(&mut self, texture: usize, at: [f32; 3], outline: &[(f32, f32)], sides: u32) {
        let last = outline.len() - 1;
        let sides = (sides * self.detail / 8).max(5);
        let rows = (last as u32 * self.detail / 8).clamp(3, 64);
        let point = |t: f32| {
            let x = t * last as f32;
            let i = (x as usize).min(last - 1);
            let k = x - i as f32;
            let ((r0, z0), (r1, z1)) = (outline[i], outline[i + 1]);
            (r0 + (r1 - r0) * k, z0 + (z1 - z0) * k)
        };
        self.surface(texture, sides, rows, |a, t| {
            let (s, c) = (a * TAU).sin_cos();
            let (r, z) = point(t);
            let ((r0, z0), (r1, z1)) = (point((t - 0.02).max(0.0)), point((t + 0.02).min(1.0)));
            let (dr, dz) = (r1 - r0, z1 - z0);
            let l = dr.hypot(dz).max(1e-6);
            ([at[0] + c * r, at[1] + s * r, at[2] + z], [c * dz / l, s * dz / l, -dr / l], [a * 3.0, t * 2.0])
        });
    }

    fn shell(&mut self) {
        let (x, y) = (HALF_X, HALF_Y);
        self.panel(TILES, [-x, -y, 0.0], [2.0 * x, 0.0, 0.0], [0.0, 2.0 * y, 0.0], 120.0);
        self.panel(PLASTER, [-x, y, 0.0], [2.0 * x, 0.0, 0.0], [0.0, 0.0, WALL], 160.0);
        self.panel(PLASTER, [x, -y, 0.0], [-2.0 * x, 0.0, 0.0], [0.0, 0.0, WALL], 160.0);
        self.panel(BRICK, [-x, -y, 0.0], [0.0, 2.0 * y, 0.0], [0.0, 0.0, WALL + VAULT], 110.0);
        self.panel(BRICK, [x, y, 0.0], [0.0, -2.0 * y, 0.0], [0.0, 0.0, WALL + VAULT], 110.0);
        let (nu, nv) = (self.detail.max(2), (self.detail * 2).max(6));
        self.surface(PLASTER, nu, nv, |a, b| {
            let (s, c) = (b * PI).sin_cos();
            ([x * (2.0 * a - 1.0), -y * c, WALL + VAULT * s], [0.0, c, -s], [a * 5.0, b * 5.0])
        });
        // Lattice screens in front of the two windows.
        for wx in [-260.0, -20.0] {
            self.panel(LATTICE, [wx + 120.0, -y + 6.0, 80.0], [-120.0, 0.0, 0.0], [0.0, 0.0, 110.0], 40.0);
            self.block(WOOD, [wx - 8.0, -y, 70.0], [wx + 128.0, -y + 14.0, 80.0], 60.0);
            self.block(WOOD, [wx - 8.0, -y, 190.0], [wx + 128.0, -y + 14.0, 200.0], 60.0);
        }
    }

    fn kiln(&mut self) {
        let at = [326.0, 0.0, 0.0];
        self.turned(BRICK, at, &[(92.0, 0.0), (92.0, 60.0), (84.0, 100.0), (66.0, 135.0), (40.0, 158.0), (24.0, 166.0), (22.0, 300.0)], 24);
        self.block(BRICK, [226.0, -46.0, 0.0], [252.0, -26.0, 84.0], 50.0);
        self.block(BRICK, [226.0, 26.0, 0.0], [252.0, 46.0, 84.0], 50.0);
        self.block(BRICK, [226.0, -46.0, 84.0], [252.0, 46.0, 102.0], 50.0);
    }

    /// The small jars are one block a shelf when it is only about what is solid.
    fn shelves(&mut self, solid: bool) {
        for (row, z) in [40.0, 90.0, 140.0].into_iter().enumerate() {
            self.block(WOOD, [60.0, 262.0, z], [400.0, 298.0, z + 6.0], 70.0);
            if solid {
                self.block(CLAY, [70.0, 270.0, z + 6.0], [390.0, 290.0, z + 30.0], 70.0);
                continue;
            }
            for i in 0..9 {
                let at = [82.0 + i as f32 * 37.0, 280.0, z + 6.0];
                let k = (i * 5 + row * 3) % 4;
                self.turned(if k % 2 == 0 { GLAZE } else { CLAY }, at, &jar(9.0 + k as f32 * 1.6, 34.0 - k as f32 * 4.0), 12);
            }
        }
        for x in [60.0, 226.0, 394.0] {
            self.block(WOOD, [x, 264.0, 0.0], [x + 6.0, 298.0, 150.0], 70.0);
        }
    }

    fn wheel(&mut self, at: [f32; 3]) {
        let [x, y, _] = at;
        self.turned(WOOD, at, &[(34.0, 0.0), (34.0, 8.0), (7.0, 10.0), (7.0, 58.0), (30.0, 60.0), (30.0, 65.0), (0.0, 65.0)], 16);
        self.turned(CLAY, [x, y, 65.0], &jar(15.0, 26.0), 16);
        self.block(WOOD, [x - 70.0, y - 18.0, 34.0], [x - 42.0, y + 18.0, 40.0], 50.0);
        self.block(WOOD, [x - 64.0, y - 14.0, 0.0], [x - 48.0, y + 14.0, 34.0], 50.0);
    }
}

/// Repeatable noise in 0..1.
pub fn grain(x: u32, y: u32, seed: u32) -> f32 {
    let mut h = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    h = (h ^ (h >> 12)).wrapping_mul(0x297A_2D39);
    ((h ^ (h >> 15)) & 0xffff) as f32 / 65535.0
}

/// Noise that repeats after `size` texels, smooth over `step`.
pub fn cloud(x: u32, y: u32, step: u32, size: u32, seed: u32) -> f32 {
    let (cx, cy, n) = (x / step, y / step, size / step);
    let (fx, fy) = ((x % step) as f32 / step as f32, (y % step) as f32 / step as f32);
    let g = |i, j| grain((cx + i) % n, (cy + j) % n, seed);
    let top = g(0, 0) * (1.0 - fx) + g(1, 0) * fx;
    let bottom = g(0, 1) * (1.0 - fx) + g(1, 1) * fx;
    top * (1.0 - fy) + bottom * fy
}

pub fn shade(c: [f32; 3], k: f32) -> [u8; 4] {
    let v = c.map(|c| (c * k).clamp(0.0, 255.0) as u8);
    [v[0], v[1], v[2], 255]
}

fn textures() -> [Image; 7] {
    let rough = |x, y, seed| 0.8 + 0.25 * cloud(x, y, 16, 128, seed) + 0.12 * grain(x, y, seed);
    [
        // Floor: teal and cream tiles set corner to corner.
        Image::from_fn(128, 128, |x, y| {
            let (a, b) = ((x + y) % 64, (x + 128 - y) % 64);
            let joint = a < 2 || b < 2;
            let teal = ((x + y) / 64 + (x + 128 - y) / 64) % 2 == 0;
            let c = if joint { [92.0, 84.0, 76.0] } else if teal { [58.0, 128.0, 124.0] } else { [214.0, 196.0, 160.0] };
            shade(c, rough(x, y, 1))
        }),
        Image::from_fn(128, 128, |x, y| shade([216.0, 190.0, 158.0], rough(x, y, 2))),
        Image::from_fn(64, 64, |x, y| shade([188.0, 100.0, 62.0], 0.85 + 0.2 * (y as f32 * 0.8).sin().abs() + 0.08 * grain(x, y, 3))),
        // Glaze that ran down over bare clay.
        Image::from_fn(64, 64, |x, y| {
            let edge = 22.0 + 7.0 * (x as f32 / 64.0 * TAU * 3.0).sin() + 3.0 * (x as f32 / 64.0 * TAU * 7.0).cos();
            if (y as f32) < edge { shade([190.0, 128.0, 84.0], 0.95 + 0.1 * grain(x, y, 4)) } else { shade([44.0, 84.0, 158.0], 0.85 + 0.4 * cloud(x, y, 8, 64, 5)) }
        }),
        Image::from_fn(64, 64, |x, y| shade([134.0, 92.0, 56.0], 0.7 + 0.4 * cloud(x, y * 8 % 64, 8, 64, 6) + 0.1 * grain(x, y, 6))),
        Image::from_fn(128, 128, |x, y| {
            let row = y / 16;
            let bx = (x + if row % 2 == 0 { 0 } else { 16 }) % 128;
            if y % 16 < 2 || bx % 32 < 2 { shade([150.0, 136.0, 120.0], rough(x, y, 7)) } else { shade([158.0, 82.0, 58.0], 0.72 + 0.45 * grain(bx / 32, row, 8) + 0.1 * grain(x, y, 9)) }
        }),
        Image::from_fn(64, 64, |x, y| {
            let bar = (x + y) % 16 < 5 || (x + 64 - y) % 16 < 5;
            if bar { shade([120.0, 78.0, 44.0], 0.9 + 0.2 * grain(x, y, 10)) } else { [0; 4] }
        }),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_closed_room_fills_the_screen_from_every_side() {
        use crate::preview::{draw, eye, Camera, HEIGHT, WIDTH};
        let r = build(4);
        for i in 0..6 {
            let (img, _) = draw(&r, &Camera { eye: eye(&r), yaw: i as f32, pitch: 0.0 });
            let black = img.as_chunks::<3>().0.iter().filter(|p| **p == [0; 3]).count();
            assert!(black * 1000 < WIDTH * HEIGHT, "view {i}: {black} empty pixels");
        }
    }

    #[test]
    fn detail_scales_the_triangles() {
        let n = [2, 8, 16].map(|d| build(d).triangles());
        assert!(n[0] < n[1] && n[1] < n[2], "{n:?}");
    }

    #[test]
    fn everything_is_finite_and_inside_the_building() {
        let r = build(8);
        for v in &r.vertices {
            let [x, y, z] = v.position;
            assert!(x.abs() <= HALF_X + 0.1 && y.abs() <= HALF_Y + 0.1 && (-0.1..=WALL + VAULT + 0.1).contains(&z), "{:?}", v.position);
            assert!(v.uv.iter().all(|c| c.is_finite()));
        }
    }
}
