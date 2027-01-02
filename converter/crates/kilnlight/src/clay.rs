//! The people and animals of Kilnlight, designed for this project: figures of thrown and glazed clay, with bones and movements.

use actor::file::{Actor, Animation, Bone, Corner, Hold, Point};
use room::{Alpha, Image};
use roomtool::pottery::{cloud, grain, shade};
use std::f32::consts::{PI, TAU};

type V3 = [f32; 3];
type Quat = [f32; 4]; // x y z w

pub struct Look {
    pub id: u32,
    pub clay: V3,
    pub cloth: V3,
    pub glaze: V3,
    pub hair: V3,
    pub scale: f32,
    /// A long dress like a bell; else trousers.
    pub bell: bool,
}

pub const ANSA: Look = Look { id: 0x4b01, clay: [214.0, 142.0, 98.0], cloth: [226.0, 206.0, 168.0], glaze: [126.0, 56.0, 98.0], hair: [172.0, 164.0, 154.0], scale: 1.0, bell: true };
/// The player, seen from behind.
pub const HELPER: Look = Look { id: 0x4b02, clay: [196.0, 124.0, 84.0], cloth: [58.0, 124.0, 122.0], glaze: [206.0, 178.0, 122.0], hair: [70.0, 46.0, 36.0], scale: 1.03, bell: false };

/// Quarters of the picture: where the head, the bare clay, the cloth and the glazed apron are.
const HEAD: [f32; 2] = [0.0, 0.0];
const SKIN: [f32; 2] = [0.5, 0.0];
const CLOTH: [f32; 2] = [0.0, 0.5];
const GLAZE: [f32; 2] = [0.5, 0.5];

/// One ring of a shape: its middle, how far it reaches ahead and to the side, and the bones it hangs on.
struct Ring {
    at: V3,
    deep: f32,
    wide: f32,
    bone: usize,
    /// Another bone, and how much of the ring it holds.
    other: Option<(usize, f32)>,
    /// Of a dress: the thigh on the left, the one on the right is two bones on; and how much each takes its side along.
    sway: Option<(usize, f32)>,
}
fn ring(at: V3, deep: f32, wide: f32, bone: usize) -> Ring {
    Ring { at, deep, wide, bone, other: None, sway: None }
}
fn joint(at: V3, deep: f32, wide: f32, bone: usize, other: usize) -> Ring {
    Ring { other: Some((other, 0.5)), ..ring(at, deep, wide, bone) }
}

struct Sculptor {
    actor: Actor,
    /// Where each bone starts while the figure stands straight; nothing is turned then.
    origins: Vec<V3>,
}
impl Sculptor {
    fn new(id: u32, bones: &[(Option<usize>, u32, V3)]) -> Sculptor {
        let origins: Vec<V3> = bones.iter().map(|b| b.2).collect();
        let bones = bones.iter().map(|&(parent, role, at)| Bone { parent, role, name: 0, faces: [[1.0, 0.0, 0.0], [0.0, 0.0, 1.0]], at: parent.map_or(at, |p| sub(at, origins[p])) }).collect();
        Sculptor { actor: Actor { id, bones, ..Default::default() }, origins }
    }
    fn point(&mut self, at: V3, normal: V3, r: &Ring) -> usize {
        let hold = |bone: usize, weight: f32| Hold { bone, weight, at: sub(at, self.origins[bone]) };
        let side = (at[1] - r.at[1]) / r.wide.max(1e-3);
        let sways = r.sway.map(|(thigh, how)| (if side > 0.0 { thigh } else { thigh + 2 }, how * (side.abs() * 2.5).min(1.0))).filter(|s| s.1 > 0.01);
        let point = match sways.or(r.other) {
            Some((other, w)) => Point { first: hold(r.bone, 1.0 - w), second: Some(hold(other, w)), normal, shift: [[0.0; 3]; 2], unlit: false },
            None => Point { first: hold(r.bone, 1.0), second: None, normal, shift: [[0.0; 3]; 2], unlit: false },
        };
        self.actor.points.push(point);
        self.actor.points.len() - 1
    }
    /// A skin over rings, one after the other from below to above. `region`: a quarter of the picture.
    fn skin(&mut self, region: [f32; 2], sides: usize, rings: &[Ring]) {
        let mut rows = vec![];
        for (k, r) in rings.iter().enumerate() {
            // How the outline leans here.
            let (a, b) = (&rings[k.saturating_sub(1)], &rings[(k + 1).min(rings.len() - 1)]);
            let (rise, grow) = (b.at[2] - a.at[2], (b.deep + b.wide - a.deep - a.wide) * 0.5);
            let l = rise.hypot(grow).max(1e-3);
            let row: Vec<usize> = (0..sides)
                .map(|i| {
                    let (s, c) = (i as f32 / sides as f32 * TAU + PI).sin_cos();
                    let round = (c * r.wide).hypot(s * r.deep).max(1e-3);
                    let normal = [c * r.wide / round * rise / l, s * r.deep / round * rise / l, -grow / l];
                    self.point([r.at[0] + c * r.deep, r.at[1] + s * r.wide, r.at[2]], normal, r)
                })
                .collect();
            rows.push(row);
        }
        let last = (rings.len() - 1) as f32;
        let corner = |k: usize, i: usize| {
            Corner { point: rows[k][i % sides], uv: [region[0] + 0.01 + 0.48 * i as f32 / sides as f32, region[1] + 0.01 + 0.48 * (1.0 - k as f32 / last)], color: [128; 3] }
        };
        for k in 0..rings.len() - 1 {
            for i in 0..sides {
                let [a, b, c, d] = [corner(k, i), corner(k, i + 1), corner(k + 1, i + 1), corner(k + 1, i)];
                self.actor.triangles.extend([(0, [a, b, c]), (0, [a, c, d])]);
            }
        }
    }
    /// `poses`: for a time from 0 to 1 the turn of each bone, and how the first one is moved.
    fn moves(&mut self, role: u32, seconds: f32, count: usize, ahead: f32, pose: impl Fn(f32) -> (Vec<Quat>, V3)) {
        let poses = (0..count)
            .map(|k| {
                let (turns, moved) = pose(k as f32 / count as f32);
                let place = |(i, b): (usize, &Bone)| (turns[i], if i == 0 { add(b.at, moved) } else { b.at });
                self.actor.bones.iter().enumerate().map(place).collect()
            })
            .collect();
        self.actor.animations.push(Animation { role, loops: true, rate: count as f32 / seconds, travel: [ahead, 0.0], poses });
    }
    /// The same for what does not go round.
    fn once(&mut self, role: u32, seconds: f32, count: usize, pose: impl Fn(f32) -> (Vec<Quat>, V3)) {
        self.moves(role, seconds, count, 0.0, pose);
        self.actor.animations.last_mut().expect("just made").loops = false;
    }
    fn finish(mut self, picture: &Image, scale: f32) -> Actor {
        let a = &mut self.actor;
        a.textures = vec![picture.index(Alpha::Opaque)];
        a.bones.iter_mut().for_each(|b| b.at = b.at.map(|v| v * scale));
        for p in &mut a.points {
            p.first.at = p.first.at.map(|v| v * scale);
            if let Some(s) = &mut p.second {
                s.at = s.at.map(|v| v * scale);
            }
        }
        for m in &mut a.animations {
            m.travel = m.travel.map(|v| v * scale);
            m.poses.iter_mut().flatten().for_each(|j| j.1 = j.1.map(|v| v * scale));
        }
        // Where every point comes, in every pose.
        for (m, animation) in a.animations.iter().enumerate() {
            for (k, pose) in animation.poses.iter().enumerate() {
                let mut world: Vec<(Quat, V3)> = vec![];
                for (b, j) in a.bones.iter().zip(pose) {
                    world.push(b.parent.map_or(*j, |p| (mul(world[p].0, j.0), add(world[p].1, turn(world[p].0, j.1)))));
                }
                let place = |h: &Hold| add(world[h.bone].1, turn(world[h.bone].0, h.at)).map(|v| v * h.weight);
                for p in &a.points {
                    let at = p.second.iter().fold(place(&p.first), |sum, h| add(sum, place(h)));
                    a.reach = a.reach.max(at.iter().map(|v| v * v).sum::<f32>().sqrt() * 1.05);
                    if m == 0 && k == 0 {
                        a.height = a.height.max(at[2]);
                    }
                }
            }
        }
        self.actor
    }
}

fn add(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] + b[i])
}
fn sub(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] - b[i])
}
fn mul([ax, ay, az, aw]: Quat, [bx, by, bz, bw]: Quat) -> Quat {
    [aw * bx + ax * bw + ay * bz - az * by, aw * by - ax * bz + ay * bw + az * bx, aw * bz + ax * by - ay * bx + az * bw, aw * bw - ax * bx - ay * by - az * bz]
}
fn turn(q: Quat, v: V3) -> V3 {
    let r = mul(mul(q, [v[0], v[1], v[2], 0.0]), [-q[0], -q[1], -q[2], q[3]]);
    [r[0], r[1], r[2]]
}
/// What hangs swings ahead.
fn swing(a: f32) -> Quat {
    [0.0, -(a * 0.5).sin(), 0.0, (a * 0.5).cos()]
}
fn aside(a: f32) -> Quat {
    [(a * 0.5).sin(), 0.0, 0.0, (a * 0.5).cos()]
}
fn around(a: f32) -> Quat {
    [0.0, 0.0, (a * 0.5).sin(), (a * 0.5).cos()]
}

fn picture(l: &Look) -> Image {
    let near = |x: f32, y: f32, at: (f32, f32), size: (f32, f32)| ((x - at.0) / size.0).hypot((y - at.1) / size.1);
    Image::from_fn(128, 128, |x, y| {
        let rings = 0.88 + 0.07 * (y as f32 * TAU / 6.0).sin() + 0.12 * cloud(x, y, 16, 128, 41) + 0.05 * grain(x, y, 42);
        match (x < 64, y < 64) {
            (true, true) => {
                // The face is in the middle of the head's quarter; the hair begins above and goes around behind.
                let (u, v) = ((x as f32 - 31.5).abs(), y as f32);
                let line = 17.0 + (u - 9.0).max(0.0).powf(1.35) * 0.9;
                if v < line {
                    return shade(l.hair, 0.7 + 0.35 * cloud(x * 3 % 64, y, 8, 64, 43) + 0.12 * (x as f32 * 1.9).sin().abs());
                }
                if near(u, v, (6.0, 33.0), (2.4, 2.9)) < 1.0 {
                    return shade([34.0, 24.0, 26.0], if near(u, v, (5.2, 31.8), (0.9, 1.0)) < 1.0 { 5.5 } else { 1.0 });
                }
                if near(u, v, (6.4, 27.6), (3.6, 1.0)) < 1.0 {
                    return shade(l.hair, 0.62);
                }
                if near(u, v, (0.0, 45.5), (4.6, 1.2)) < 1.0 {
                    return shade([124.0, 54.0, 44.0], 1.0);
                }
                let blush = (1.0 - near(u, v, (10.0, 40.0), (5.0, 4.0))).max(0.0);
                let c = std::array::from_fn(|i| l.clay[i] + [26.0, -26.0, -20.0][i] * blush);
                shade(c, 0.93 + 0.08 * grain(x, y, 44))
            }
            (false, true) => shade(l.clay, rings),
            (true, false) => {
                let hem = y > 120 || (y % 64 < 4);
                shade(if hem { l.glaze } else { l.cloth }, (if (x / 4 + y / 4) % 2 == 0 { 0.92 } else { 0.86 }) + 0.12 * cloud(x, y, 16, 128, 45))
            }
            (false, false) => {
                let a = (x - 64) as f32 / 64.0 * TAU;
                let edge = 64.0 + 44.0 + 7.0 * (a * 2.0).sin() + 4.0 * (a * 5.0).cos();
                let y = y as f32;
                if y > edge { shade(l.cloth, 0.9) } else { shade(l.glaze, if y > edge - 2.0 { 1.45 } else { 0.82 + 0.45 * cloud(x, y as u32, 8, 64, 46) }) }
            }
        }
    })
}

/// Hips, chest, head, two arms, two legs and the hand that holds things.
#[must_use]
pub fn person(l: &Look) -> Actor {
    const ARM: usize = 3;
    const LEG: usize = 7;
    let mut bones = vec![(None, 0, [0.0, 0.0, 60.0]), (Some(0), 0, [0.0, 0.0, 70.0]), (Some(1), 1, [1.0, 0.0, 97.0])];
    for y in [1.0, -1.0] {
        bones.push((Some(1), 0, [0.0, 14.5 * y, 91.0]));
        bones.push((Some(bones.len() - 1), 0, [0.0, 17.0 * y, 71.0]));
    }
    for y in [1.0, -1.0] {
        bones.push((Some(0), 0, [0.0, 6.8 * y, 58.0]));
        bones.push((Some(bones.len() - 1), 0, [0.0, 7.2 * y, 31.0]));
    }
    bones.push((Some(6), 2, [1.0, -17.6, 52.0]));
    let mut s = Sculptor::new(l.id, &bones);
    // Chest, head and arms, as `gesture::BONES` counts them.
    [(1, 3), (2, 6), (3, 8), (4, 9), (5, 12), (6, 13)].iter().for_each(|&(i, n)| s.actor.bones[i].name = n);
    let z = |x: f32, z: f32| [x, 0.0, z];
    // The body under the cloth, an apron over it, the neck.
    s.skin(CLOTH, 12, &[ring(z(0.0, 56.0), 6.0, 7.0, 0), ring(z(0.0, 59.0), 10.0, 13.0, 0), joint(z(0.0, 69.0), 8.6, 10.6, 0, 1), ring(z(0.0, 80.0), 9.6, 12.4, 1), ring(z(0.0, 89.0), 9.2, 13.6, 1), ring(z(0.0, 94.0), 6.2, 9.0, 1), ring(z(0.0, 96.0), 3.6, 4.0, 1)]);
    s.skin(SKIN, 8, &[ring(z(0.0, 93.0), 4.0, 4.2, 1), joint(z(0.6, 97.0), 3.6, 3.8, 1, 2), ring(z(1.0, 101.0), 4.0, 4.0, 2)]);
    if l.bell {
        let hem = |up: f32, deep: f32, wide: f32, how: f32| Ring { sway: Some((LEG, how)), ..ring(z(0.0, up), deep, wide, 0) };
        s.skin(GLAZE, 16, &[hem(24.0, 18.6, 19.6, 0.55), hem(34.0, 16.6, 17.8, 0.5), hem(47.0, 13.6, 15.6, 0.35), ring(z(0.0, 60.0), 10.8, 13.8, 0), joint(z(0.0, 70.0), 9.3, 11.3, 0, 1)]);
    } else {
        s.skin(GLAZE, 12, &[ring(z(0.0, 60.0), 10.8, 13.8, 0), ring(z(0.0, 63.0), 10.6, 13.0, 0), joint(z(0.0, 67.0), 9.2, 11.4, 0, 1)]);
    }
    // The head: a pot with a chin; the hair is its lid, with a knob for a bun.
    s.skin(HEAD, 14, &[ring(z(2.0, 99.0), 3.0, 3.4, 2), ring(z(2.2, 101.5), 6.6, 6.4, 2), ring(z(1.4, 106.0), 8.6, 8.0, 2), ring(z(0.6, 111.5), 9.4, 8.8, 2), ring(z(0.0, 116.5), 8.8, 8.4, 2), ring(z(-0.6, 120.0), 6.0, 6.0, 2), ring(z(-0.8, 121.6), 0.1, 0.1, 2)]);
    s.skin(SKIN, 6, &[ring([10.4, 0.0, 105.6], 0.2, 0.3, 2), ring([10.8, 0.0, 106.6], 1.9, 1.5, 2), ring([9.6, 0.0, 111.0], 0.4, 0.5, 2)]);
    let bun = if l.bell { ([-6.5, 0.0, 119.0], 5.2) } else { ([-7.5, 0.0, 109.0], 3.4) };
    let b = |up: f32, wide: f32| ring([bun.0[0], 0.0, bun.0[2] + up * bun.1], wide * bun.1, wide * bun.1, 2);
    // Its colour is at the top of the head's quarter, where there is only hair.
    let first = s.actor.triangles.len();
    s.skin(HEAD, 8, &[b(-1.0, 0.1), b(-0.6, 0.8), b(0.0, 1.0), b(0.6, 0.8), b(1.0, 0.1)]);
    s.actor.triangles[first..].iter_mut().flat_map(|t| &mut t.1).for_each(|c| c.uv[1] = 0.01 + c.uv[1] * 0.2);
    for (k, y) in [(0, 1.0f32), (1, -1.0)] {
        let (upper, fore) = (ARM + 2 * k, ARM + 2 * k + 1);
        let at = |x: f32, side: f32, z: f32| [x, side * y, z];
        s.skin(CLOTH, 8, &[joint(at(0.0, 16.8, 71.0), 4.0, 4.0, upper, fore), ring(at(0.0, 16.0, 80.0), 4.6, 4.4, upper), ring(at(0.0, 14.8, 90.0), 5.2, 4.8, upper), ring(at(0.0, 12.6, 95.0), 2.4, 3.0, upper), ring(at(0.0, 12.0, 95.8), 0.1, 0.1, upper)]);
        s.skin(SKIN, 8, &[ring(at(1.6, 17.6, 46.0), 1.6, 1.0, fore), ring(at(1.4, 17.6, 49.0), 3.8, 2.2, fore), ring(at(0.8, 17.4, 54.0), 3.2, 2.4, fore), ring(at(0.2, 17.2, 62.0), 3.3, 3.2, fore), joint(at(0.0, 16.9, 71.0), 3.7, 3.7, fore, upper)]);
        let (thigh, shin) = (LEG + 2 * k, LEG + 2 * k + 1);
        s.skin(if l.bell { SKIN } else { CLOTH }, 8, &[ring(at(0.0, 7.2, 8.0), 3.4, 3.4, shin), ring(at(-0.6, 7.2, 20.0), 4.8, 4.4, shin), joint(at(0.0, 7.0, 31.0), 4.6, 4.6, shin, thigh), ring(at(0.0, 6.8, 44.0), 6.4, 6.0, thigh), ring(at(0.0, 6.6, 58.0), 7.4, 6.8, thigh)]);
        s.skin(GLAZE, 8, &[ring(at(3.0, 7.2, 0.0), 8.6, 4.2, shin), ring(at(3.0, 7.2, 3.0), 8.2, 4.2, shin), ring(at(1.0, 7.2, 7.0), 5.2, 4.0, shin), ring(at(0.0, 7.2, 12.0), 4.2, 4.0, shin)]);
    }

    let still = [0.0, 0.0, 0.0, 1.0];
    let n = bones.len();
    // Hanging arms stand a little away from the body.
    let arm = |k: usize, a: f32| mul(aside(if k == 0 { 0.1 } else { -0.1 }), swing(a));
    s.moves(0, 3.2, 24, 0.0, move |t| {
        let (breath, slow) = ((t * TAU).sin(), (t * TAU).cos());
        let mut q = vec![still; n];
        q[1] = mul(swing(-0.02 + 0.015 * breath), around(0.03 * slow));
        q[2] = mul(swing(0.02 * breath), around(0.08 * slow));
        (q[3], q[5]) = (arm(0, 0.05 + 0.03 * breath), arm(1, 0.03 - 0.03 * breath));
        (q[4], q[6]) = (swing(0.22), swing(0.26));
        (q, [0.0, 0.5 * slow, 0.25 * breath])
    });
    let step = |t: f32, wide: f32, bend: f32, lean: f32, up: f32, arms: f32| {
        let mut q = vec![still; n];
        q[0] = around(0.07 * (t * TAU).sin());
        q[1] = mul(swing(-lean), around(-0.13 * (t * TAU).sin()));
        q[2] = around(0.05 * (t * TAU).sin());
        for k in 0..2 {
            let a = (t + 0.5 * k as f32) * TAU;
            q[LEG + 2 * k] = swing(wide * a.sin() + 0.04);
            // The knee is bent while the leg comes ahead.
            q[LEG + 2 * k + 1] = swing(-bend * (a.cos() * 0.85 + 0.25 * a.sin()).max(0.0) - 0.05);
            q[ARM + 2 * k] = arm(k, -wide * arms * a.sin());
            q[ARM + 2 * k + 1] = swing(0.25 + arms * 0.5 + 0.12 * -a.sin());
        }
        (q, [0.0, 0.0, up * (t * TAU).sin().powi(2) * -1.0 + up * 0.4])
    };
    let (wide, seconds) = if l.bell { (0.34f32, 1.0) } else { (0.4, 1.06) };
    s.moves(1, seconds, 16, 4.0 * 57.0 * wide.sin(), move |t| step(t, wide, 0.85, 0.03, 2.4, 0.75));
    s.moves(2, 0.62, 10, 4.0 * 57.0 * 0.62f32.sin(), move |t| step(t, 0.62, 1.5, 0.16, 5.0, 1.0));
    s.moves(3, 3.2, 12, 0.0, move |t| {
        let breath = (t * TAU).sin();
        let mut q = vec![still; n];
        q[0] = around(0.3);
        q[1] = around(-0.12);
        q[2] = around(-0.16);
        q[3] = mul(around(-0.55), swing(1.25 + 0.01 * breath));
        q[4] = swing(0.35);
        q[5] = mul(around(-0.05), swing(1.5 + 0.01 * breath));
        q[6] = swing(0.06);
        (q[LEG], q[LEG + 2]) = (swing(0.16), swing(-0.2));
        (q, [0.0, 0.0, -0.6])
    });
    // With something to hit with: the right hand beside the ear, the left before the chest.
    s.moves(10 + 1, 3.0, 6, 0.0, move |t| {
        let breath = (t * TAU).sin();
        let mut q = vec![still; n];
        q[0] = around(-0.3);
        q[2] = around(0.25);
        q[3] = mul(around(-0.3), swing(1.0 + 0.04 * breath));
        q[4] = swing(1.9);
        q[5] = mul(around(0.3), swing(0.9 + 0.03 * breath));
        q[6] = swing(1.1);
        (q[LEG], q[LEG + 2]) = (swing(0.2), swing(-0.2));
        (q, [0.0, 0.0, -0.8])
    });
    // Crouched, still and going: the knees bent, the back low, the head up.
    let low = move |t: f32, wide: f32| {
        let mut q = vec![still; n];
        q[1] = mul(swing(-0.62), around(-0.1 * wide * (t * TAU).sin()));
        q[2] = swing(0.5);
        for k in 0..2 {
            let a = (t + 0.5 * k as f32) * TAU;
            let ahead = 1.12 + if wide > 0.0 { wide * a.sin() } else { 0.12 * (k as f32 - 0.5) };
            let lift = if wide > 0.0 { 0.45 * a.cos().max(0.0) } else { 0.0 };
            q[LEG + 2 * k] = swing(ahead);
            q[LEG + 2 * k + 1] = swing(-1.55 - lift);
            q[ARM + 2 * k] = arm(k, 0.75 - 0.4 * wide * a.sin());
            q[ARM + 2 * k + 1] = swing(0.7);
        }
        (q, [-10.0, 0.0, -18.5 + 0.3 * (t * TAU).sin()])
    };
    s.moves(8, 3.0, 12, 0.0, move |t| low(t, 0.0));
    s.moves(9, 1.1, 14, 4.0 * 57.0 * 0.3f32.sin(), move |t| low(t, 0.34));
    // A blow from above with the right arm, the left before the chest: up at 0.2 s, where who guards themselves stays, and down at 0.45 s.
    s.once(6, 0.9, 18, move |t| {
        let seconds = t * 0.9;
        let (up, down) = ((seconds / 0.2).min(1.0), ((seconds - 0.25) / 0.2).clamp(0.0, 1.0));
        let back = 1.0 - ((seconds - 0.55) / 0.3).clamp(0.0, 1.0);
        let mut q = vec![still; n];
        q[1] = mul(swing(-0.25 * down * back), around((0.2 * up - 0.5 * down) * back));
        q[3] = mul(around(-0.6 * up * back), swing(1.3 * up * back));
        q[4] = swing(0.3 + 1.0 * up * back);
        q[5] = mul(around(0.4 * up * back), swing((2.0 * up - 1.1 * down) * back));
        q[6] = swing(0.3 + (1.0 * up - 0.7 * down) * back);
        (q, [0.0, 0.0, -0.6 * up * back])
    });
    // On a stool: the thighs lie, the shins hang, the hands are in the lap.
    s.moves(4, 4.0, 12, 0.0, move |t| {
        let (breath, slow) = ((t * TAU).sin(), (t * TAU).cos());
        let mut q = vec![still; n];
        q[1] = mul(swing(-0.08 + 0.015 * breath), around(0.02 * slow));
        q[2] = mul(swing(0.1), around(0.1 * slow));
        for k in 0..2 {
            q[LEG + 2 * k] = mul(aside(if k == 0 { 0.08 } else { -0.08 }), swing(1.45));
            q[LEG + 2 * k + 1] = swing(-1.4);
            q[ARM + 2 * k] = arm(k, 0.5);
            q[ARM + 2 * k + 1] = mul(around(if k == 0 { -0.35 } else { 0.35 }), swing(0.95));
        }
        (q, [0.0, 0.0, -23.0 + 0.2 * breath])
    });
    s.finish(&picture(l), l.scale)
}

/// The grey cat: a long jar on four legs.
#[must_use]
pub fn cat() -> Actor {
    beast(0x4b03, 1.15, [148.0, 146.0, 150.0], [160, 200, 92, 255])
}
/// A rat of badly fired clay, as large as a dog.
#[must_use]
pub fn rat() -> Actor {
    beast(0x4b04, 1.5, [150.0, 74.0, 50.0], [240, 214, 120, 255])
}

fn beast(id: u32, scale: f32, coat: V3, eyes: [u8; 4]) -> Actor {
    let mut bones = vec![(None, 0, [0.0, 0.0, 17.0]), (Some(0), 1, [13.0, 0.0, 22.0]), (Some(0), 0, [-13.0, 0.0, 19.0]), (Some(2), 0, [-21.0, 0.0, 23.0])];
    for (x, y) in [(9.0, 3.6), (9.0, -3.6), (-9.0, 3.6), (-9.0, -3.6)] {
        bones.push((Some(0), 0, [x, y, 14.0]));
    }
    let mut s = Sculptor::new(id, &bones);
    // Rings lie across: `deep` is how high they reach here, so the skin is made upright and laid down afterwards.
    let first = s.actor.points.len();
    let r = |x: f32, up: f32, high: f32, wide: f32, bone: usize| ring([-up, 0.0, x], high, wide, bone);
    s.skin(SKIN, 9, &[r(-15.0, 17.5, 0.3, 0.3, 0), r(-13.5, 17.0, 4.6, 4.2, 0), r(-6.0, 16.6, 6.2, 5.8, 0), r(4.0, 17.2, 5.8, 5.2, 0), r(11.0, 19.0, 5.0, 4.4, 0), r(15.5, 21.0, 1.0, 1.0, 0)]);
    s.skin(HEAD, 9, &[r(11.5, 23.0, 1.0, 1.0, 1), r(13.5, 24.0, 5.0, 5.2, 1), r(17.5, 24.2, 4.8, 5.0, 1), r(20.5, 23.0, 2.9, 3.0, 1), r(22.4, 22.4, 0.3, 0.3, 1)]);
    s.skin(SKIN, 6, &[r(-30.0, 31.0, 0.6, 0.6, 3), r(-25.0, 27.5, 1.6, 1.6, 3), Ring { other: Some((2, 0.5)), ..r(-20.5, 22.5, 1.7, 1.7, 3) }, r(-12.0, 18.5, 1.9, 1.9, 2)]);
    let origins = s.origins.clone();
    let stand = |h: &mut Hold| {
        let at = add(h.at, origins[h.bone]);
        h.at = sub([at[2], at[1], -at[0]], origins[h.bone]);
    };
    for p in &mut s.actor.points[first..] {
        stand(&mut p.first);
        p.second.iter_mut().for_each(stand);
    }
    for (k, &(_, _, [x, y, _])) in bones[4..].iter().enumerate() {
        s.skin(SKIN, 6, &[ring([x + 1.2, y, 0.0], 2.4, 1.7, 4 + k), ring([x + 0.6, y, 2.2], 1.9, 1.6, 4 + k), ring([x, y, 8.0], 1.7, 1.6, 4 + k), ring([x, y, 15.0], 3.0, 2.2, 4 + k)]);
    }
    for y in [3.2, -3.2] {
        s.skin(SKIN, 4, &[ring([15.5, y, 27.5], 1.0, 1.9, 1), ring([15.2, y * 1.15, 32.0], 0.1, 0.1, 1)]);
    }
    let still = [0.0, 0.0, 0.0, 1.0];
    s.moves(0, 2.8, 20, 0.0, move |t| {
        let a = (t * TAU).sin();
        let mut q = vec![still; 8];
        q[1] = around(0.25 * (t * TAU).cos());
        (q[2], q[3]) = (around(0.22 * a), around(0.4 * (t * TAU - 0.9).sin()));
        (q, [0.0, 0.0, 0.2 * a])
    });
    for (role, seconds, wide) in [(1, 0.7, 0.5f32), (2, 0.42, 0.8)] {
        s.moves(role, seconds, 10, 4.0 * 14.0 * wide.sin(), move |t| {
            let mut q = vec![still; 8];
            q[1] = swing(0.05 * (t * 2.0 * TAU).sin());
            q[3] = around(0.3 * (t * TAU).sin());
            for (k, late) in [0.0, 0.5, 0.5, 0.0].into_iter().enumerate() {
                q[4 + k] = swing(wide * ((t + late) * TAU).sin());
            }
            (q, [0.0, 0.0, 0.7 * (t * 2.0 * TAU).cos()])
        });
    }
    // It rears and comes down with its teeth; hit, it shrinks back.
    s.once(6, 0.9, 12, move |t| {
        let up = if t < 0.4 { (t / 0.4 * PI * 0.5).sin() } else { (1.0 - (t - 0.4) / 0.2).max(0.0) };
        let bite = ((t - 0.35) / 0.3 * PI).clamp(0.0, PI).sin();
        let mut q = vec![still; 8];
        q[0] = swing(0.55 * up - 0.15 * bite);
        q[1] = swing(0.35 * up - 0.5 * bite);
        (q[4], q[5]) = (swing(0.9 * up), swing(0.7 * up));
        (q[6], q[7]) = (swing(-0.55 * up), swing(-0.55 * up));
        (q, [7.0 * bite - 3.0 * up, 0.0, 4.0 * up])
    });
    s.once(7, 0.4, 6, move |t| {
        let back = (t * PI).sin();
        let mut q = vec![still; 8];
        (q[0], q[1]) = (swing(0.2 * back), mul(swing(0.4 * back), around(0.5 * back)));
        (q, [-6.0 * back, 0.0, 0.0])
    });
    let picture = Image::from_fn(128, 128, |x, y| {
        let stripe = (y as f32 * 0.42 + 2.0 * (x as f32 * 0.2).sin()).sin() > 0.55;
        let (u, v) = ((x as f32 - 31.5).abs(), y as f32);
        // Its head lies along the picture: the nose at the upper edge, the top of the head at both sides.
        if x < 64 && y < 64 {
            let eye = ((u - 21.5) / 3.4).hypot((v - 23.0) / 5.6);
            if eye < 1.0 {
                return if (u - 21.5).abs() < 1.1 && eye < 0.85 { [22, 20, 24, 255] } else { eyes };
            }
            if v < 6.0 {
                return shade([176.0, 112.0, 112.0], 0.95);
            }
            if v < 15.0 {
                return shade([206.0, 202.0, 200.0], 0.95 + 0.08 * cloud(x, y, 8, 128, 52));
            }
        }
        shade(coat, (if stripe { 0.66 } else { 0.95 }) + 0.14 * cloud(x, y, 8, 128, 51))
    });
    s.finish(&picture, scale)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn they_fit_an_actor_file() {
        for (name, a, tall) in [("Ansa", person(&ANSA), 118.0..130.0), ("helper", person(&HELPER), 118.0..132.0), ("cat", cat(), 30.0..42.0), ("rat", rat(), 40.0..60.0)] {
            println!("{name}: {} triangles, {} points, {:.0} high, reach {:.0}, {} bytes", a.triangles.len(), a.points.len(), a.height, a.reach, a.write().unwrap().len());
            assert!(tall.contains(&a.height) && a.triangles.len() < 1500, "{name}");
        }
    }
}
