//! The yard behind the workshop, early in the morning: walls, a well, a coal shed with a gate, firewood, jars in the sun.

use room::{Alpha, Collision, Image, Lights, Mesh, Room};
use roomtool::pottery::{cloud, grain, shade, with_loose, Loose, Shop};
use std::f32::consts::TAU;

const EARTH: usize = 0;
const BRICK: usize = 1;
const PLASTER: usize = 2;
const WOOD: usize = 3;
pub const CLAY: usize = 4;
const GLAZE: usize = 5;
pub const LEAF: usize = 6;
const COAL: usize = 7;

pub const HALF_X: f32 = 480.0;
pub const HALF_Y: f32 = 380.0;
/// The shed: its corner nearest to the workshop, and where its gate hangs.
pub const SHED: [f32; 2] = [-250.0, 150.0];
pub const GATE: [f32; 3] = [-322.0, 150.0, 0.0];
pub const GATE_WIDE: f32 = 64.0;

/// Low sun from the south-east.
const SUN: [f32; 3] = [0.62, -0.6, 0.5];

#[must_use]
pub fn build(detail: u32, loose: &[Loose]) -> Room {
    let (meshes, owners) = with_loose(make(detail, false), loose, lit);
    let textures = textures().into_iter().enumerate().map(|(i, t)| t.index(if i == LEAF { Alpha::Cutout } else { Alpha::Opaque })).collect();
    let solid = make(3, true);
    let solid: Vec<_> = solid.meshes.iter().flat_map(|m| m.triangles.iter().map(|t| t.map(|i| m.points[i as usize].position))).collect();
    let mut room = Room::build_loose([380.0, 0.0, 0.0], 3.14, textures, &meshes, &owners, Collision::build(&solid).expect("the yard is small"));
    room.background = [146, 168, 188];
    room.light = Some(Lights::over(&solid, lit));
    room
}

fn lit(p: [f32; 3], n: [f32; 3]) -> [f32; 3] {
    let facing: f32 = (0..3).map(|i| n[i] * SUN[i]).sum();
    // The walls keep the sun from the ground beside them.
    let shadow = if p[1] < -HALF_Y + 190.0 - p[2] { 0.25 } else { 1.0 };
    let sky = 0.5 + 0.5 * n[2].max(-0.6);
    std::array::from_fn(|i| [0.46, 0.5, 0.58][i] * sky + [1.0, 0.8, 0.56][i] * facing.max(0.0) * shadow)
}

fn make(detail: u32, solid: bool) -> Shop {
    let mut s = Shop { meshes: (0..8).map(|texture| Mesh { texture, ..Default::default() }).collect(), detail };
    let (x, y) = (HALF_X, HALF_Y);
    s.panel(EARTH, [-x, -y, 0.0], [2.0 * x, 0.0, 0.0], [0.0, 2.0 * y, 0.0], 150.0);
    // The court's walls have a ledge of tiles; the workshop's side is higher and has its two chimneys.
    for (o, u) in [([-x, y, 0.0], [2.0 * x, 0.0, 0.0]), ([x, -y, 0.0], [-2.0 * x, 0.0, 0.0]), ([-x, -y, 0.0], [0.0, 2.0 * y, 0.0])] {
        s.panel(BRICK, o, u, [0.0, 0.0, 170.0], 110.0);
    }
    s.panel(PLASTER, [x, y, 0.0], [0.0, -2.0 * y, 0.0], [0.0, 0.0, 260.0], 160.0);
    if !solid {
        s.block(CLAY, [-x - 14.0, y - 10.0, 170.0], [x, y + 16.0, 180.0], 40.0);
        s.block(CLAY, [-x - 14.0, -y - 16.0, 170.0], [x, -y + 10.0, 180.0], 40.0);
        s.block(CLAY, [-x - 16.0, -y, 170.0], [-x + 10.0, y, 180.0], 40.0);
        s.block(WOOD, [x - 16.0, -y, 246.0], [x, y, 262.0], 60.0);
        for cy in [-150.0, 170.0] {
            s.turned(BRICK, [x + 60.0, cy, 240.0], &[(42.0, 0.0), (36.0, 60.0), (26.0, 150.0), (30.0, 160.0), (24.0, 166.0)], 12);
        }
    }
    // The frame of the workshop's door.
    for d in [-46.0, 38.0] {
        s.block(WOOD, [x - 12.0, d, 0.0], [x, d + 8.0, 158.0], 50.0);
    }
    s.block(WOOD, [x - 12.0, -46.0, 150.0], [x, 46.0, 160.0], 50.0);
    // The well.
    let well = [40.0, -90.0, 0.0];
    s.turned(BRICK, well, &[(56.0, 0.0), (56.0, 58.0), (60.0, 62.0), (60.0, 68.0), (44.0, 68.0), (44.0, 10.0), (0.0, 8.0)], 16);
    for d in [-52.0, 46.0] {
        s.block(WOOD, [well[0] - 4.0, well[1] + d, 60.0], [well[0] + 4.0, well[1] + d + 6.0, 150.0], 50.0);
    }
    if !solid {
        s.block(WOOD, [well[0] - 5.0, well[1] - 60.0, 144.0], [well[0] + 5.0, well[1] + 60.0, 153.0], 50.0);
        s.turned(WOOD, [well[0], well[1] + 10.0, 92.0], &[(0.0, 0.0), (9.0, 0.0), (11.0, 16.0), (9.0, 16.0), (8.0, 3.0)], 8);
        s.block(CLAY, [well[0] - 0.6, well[1] + 9.4, 108.0], [well[0] + 0.6, well[1] + 10.6, 146.0], 20.0);
    }
    // The shed in the corner: a side, a front with an opening for the gate, a roof that leans, and the heap of coal in it.
    let ([sx, sy], [gx, _, _]) = (SHED, GATE);
    s.block(WOOD, [sx - 8.0, sy, 0.0], [sx, y, 150.0], 60.0);
    s.block(WOOD, [gx + GATE_WIDE, sy, 0.0], [sx, sy + 8.0, 150.0], 60.0);
    s.block(WOOD, [-x, sy, 0.0], [gx, sy + 8.0, 150.0], 60.0);
    s.block(WOOD, [gx, sy, 128.0], [gx + GATE_WIDE, sy + 8.0, 150.0], 60.0);
    let roof = [[-x, sy - 26.0, 146.0], [sx + 22.0, sy - 26.0, 146.0]];
    s.panel(CLAY, roof[0], [roof[1][0] - roof[0][0], 0.0, 0.0], [0.0, y - sy + 26.0, 34.0], 60.0);
    s.panel(WOOD, [roof[1][0], sy - 26.0, 143.0], [roof[0][0] - roof[1][0], 0.0, 0.0], [0.0, y - sy + 26.0, 34.0], 60.0);
    s.turned(COAL, [-440.0, 340.0, 0.0], &[(76.0, 0.0), (62.0, 20.0), (40.0, 42.0), (16.0, 56.0), (0.0, 60.0)], if solid { 8 } else { 14 });
    // Firewood against the wall, jars that dry in the sun, a bench.
    if solid {
        s.block(WOOD, [-180.0, 330.0, 0.0], [40.0, 378.0, 82.0], 60.0);
        s.block(CLAY, [120.0, 318.0, 0.0], [430.0, 372.0, 76.0], 60.0);
    } else {
        for row in 0..4 {
            for i in 0..11 - row {
                let at = [-172.0 + (i as f32 + row as f32 * 0.5) * 20.0, 332.0 + grain(i, row, 61) * 6.0, 10.0 + row as f32 * 17.5];
                s.surface(WOOD, 7, 1, |a, b| {
                    let (n, c) = (a * TAU).sin_cos();
                    ([at[0] + c * 9.6, at[1] + b * 44.0, at[2] + n * 9.6], [c, 0.0, n], [a * 2.0, b * 2.0])
                });
                s.surface(CLAY, 7, 1, |a, b| {
                    let (n, c) = (-a * TAU).sin_cos();
                    ([at[0] + c * 9.6 * b, at[1], at[2] + n * 9.6 * b], [0.0, -1.0, 0.0], [c * b * 0.5, n * b * 0.5])
                });
            }
        }
        for i in 0..5 {
            let (r, h) = (22.0 + grain(i, 1, 62) * 8.0, 48.0 + grain(i, 2, 62) * 30.0);
            let outline: Vec<(f32, f32)> = (0..=8).map(|k| k as f32 / 8.0).map(|t| (r * (0.55 + 0.45 * (t * 2.9).sin()), h * t)).chain([(r * 0.5, h * 1.05), (r * 0.3, h)]).collect();
            s.turned(if i % 2 == 0 { CLAY } else { GLAZE }, [152.0 + i as f32 * 62.0, 344.0, 0.0], &outline, 13);
        }
        // An espalier on the south wall.
        for i in 0..7 {
            let at = -330.0 + i as f32 * 100.0;
            s.panel(LEAF, [at + 92.0, -y + 5.0, 26.0], [-92.0, 0.0, 0.0], [0.0, 0.0, 124.0], 92.0);
        }
    }
    s.block(WOOD, [150.0, 210.0, 34.0], [290.0, 242.0, 41.0], 60.0);
    for bx in [160.0, 268.0] {
        s.block(WOOD, [bx, 214.0, 0.0], [bx + 12.0, 238.0, 34.0], 60.0);
    }
    s
}

fn textures() -> [Image; 8] {
    let rough = |x, y, seed| 0.8 + 0.25 * cloud(x, y, 16, 128, seed) + 0.12 * grain(x, y, seed);
    [
        // Trodden earth with straw and moss.
        Image::from_fn(128, 128, |x, y| {
            let green = cloud(x, y, 32, 128, 71) * 0.7 + cloud(x, y, 8, 128, 72) * 0.3;
            let straw = grain(x / 5, y, 73) > 0.975;
            let c = if straw { [214.0, 186.0, 120.0] } else if green > 0.62 { [116.0, 126.0, 72.0] } else { [158.0, 128.0, 96.0] };
            shade(c, 0.66 + 0.3 * cloud(x, y, 16, 128, 74) + 0.16 * grain(x, y, 75))
        }),
        Image::from_fn(128, 128, |x, y| {
            let row = y / 16;
            let bx = (x + if row % 2 == 0 { 0 } else { 16 }) % 128;
            if y % 16 < 2 || bx % 32 < 2 { shade([168.0, 154.0, 134.0], rough(x, y, 76)) } else { shade([172.0, 98.0, 70.0], 0.74 + 0.4 * grain(bx / 32, row, 77) + 0.1 * grain(x, y, 78)) }
        }),
        Image::from_fn(128, 128, |x, y| shade([222.0, 204.0, 172.0], rough(x, y, 79) - 0.18 * (1.0 - y as f32 / 128.0).powi(3))),
        Image::from_fn(64, 64, |x, y| shade([142.0, 104.0, 70.0], (if x % 16 < 1 { 0.5 } else { 0.74 }) + 0.36 * cloud(x, y * 8 % 64, 8, 64, 80) + 0.1 * grain(x, y, 81))),
        Image::from_fn(64, 64, |x, y| shade([196.0, 108.0, 70.0], (if y % 16 < 2 { 0.66 } else { 0.86 }) + 0.2 * cloud(x, y, 16, 64, 82) + 0.08 * grain(x, y, 83))),
        Image::from_fn(64, 64, |x, y| {
            let edge = 20.0 + 7.0 * (x as f32 / 64.0 * TAU * 2.0).sin() + 3.0 * (x as f32 / 64.0 * TAU * 5.0).cos();
            if (y as f32) < edge { shade([206.0, 150.0, 102.0], 0.95) } else { shade([52.0, 116.0, 112.0], 0.82 + 0.45 * cloud(x, y, 8, 64, 84)) }
        }),
        // Leaves on a lattice of twigs.
        Image::from_fn(64, 64, |x, y| {
            let leaf = cloud(x, y, 8, 64, 85) * 0.65 + cloud(x, y, 4, 64, 86) * 0.35;
            if leaf > 0.5 { shade([92.0, 136.0, 66.0], 0.55 + 0.9 * grain(x / 3, y / 3, 87) * leaf + 0.2 * leaf) } else if x % 21 < 2 || (y + x / 2) % 21 < 2 { shade([112.0, 78.0, 50.0], 0.9) } else { [0; 4] }
        }),
        Image::from_fn(64, 64, |x, y| {
            let edge = cloud(x, y, 8, 64, 88);
            shade([64.0, 60.0, 66.0], 0.45 + 1.1 * grain(x / 6 + (edge * 3.0) as u32, y / 5, 89) * edge + 0.1 * grain(x, y, 90))
        }),
    ]
}
