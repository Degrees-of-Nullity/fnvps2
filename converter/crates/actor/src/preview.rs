//! Draws an actor file on the PC: the engine's own code finds the pose and moves the points, and
//! `roomtool` draws the triangles roughly as the console would.

use crate::Actor;
use corecheck as _; // brings the engine's code along
use room::{Batch, Collision, Room, Vertex};
use roomtool::preview::{draw, Camera, HEIGHT, WIDTH};
use std::ffi::{c_char, CStr};

#[repr(C, align(16))]
#[derive(Clone, Copy, Default)]
struct Quad([f32; 4]);

extern "C" {
    fn core_actor_check(a: *const Quad, size: u32) -> *const c_char;
    fn core_actor_bones(a: *const Quad, first: i32, seconds: f32, other: i32, other_seconds: f32, weight: f32, feet: *const f32, yaw: f32, out: *mut [Quad; 4]);
    fn core_actor_points(a: *const Quad, bones: *const [Quad; 4], out: *mut Quad);
    fn core_actor_face(a: *const Quad, bones: *const [Quad; 4], open: f32, shut: f32, points: *mut Quad);
    fn core_actor_light(a: *const Quad, bones: *const [Quad; 4], light: *const Lit, points: *mut Quad);
    fn core_actor_moving(a: *const Quad, batch: u32, points: *const Quad, out: *mut Quad) -> u32;
}

/// `Lit` of runtime/core/skin.h.
#[repr(C)]
struct Lit {
    tint: [f32; 3],
    flat: f32,
    towards: [f32; 3],
}
/// A bright room with its window ahead, to the left; the most that `format/actor.md` allows is 1.75.
const LIGHT: Lit = Lit { tint: [1.6; 3], flat: 0.45, towards: [0.35, 0.25, 0.34] };

/// An actor file in memory as the console has it.
pub struct Loaded {
    memory: Vec<Quad>,
    /// What the file was made from: its pictures and corners, in the order of the file.
    actor: Actor,
    batches: Vec<Batch>,
}

pub struct Moment {
    pub animation: usize,
    pub seconds: f32,
    /// Another animation, its time, and how far to go towards it.
    pub towards: Option<(usize, f32, f32)>,
    /// How far the mouth is open and the eyes are shut, 0 to 1.
    pub face: [f32; 2],
}

impl Loaded {
    pub fn new(actor: &Actor, file: &[u8]) -> Result<Loaded, String> {
        let mut memory = vec![Quad::default(); file.len() / 16 + 1];
        unsafe { std::ptr::copy_nonoverlapping(file.as_ptr(), memory.as_mut_ptr().cast(), file.len()) };
        let problem = unsafe { core_actor_check(memory.as_ptr(), file.len() as u32) };
        if !problem.is_null() {
            return Err(unsafe { CStr::from_ptr(problem) }.to_string_lossy().into());
        }
        let mut actor = actor.clone();
        if actor.triangle_tags.len() == actor.triangles.len() {
            let mut order: Vec<usize> = (0..actor.triangles.len()).collect();
            order.sort_by_key(|&i| (actor.triangles[i].0, actor.triangle_tags[i]));
            actor.triangles = order.iter().map(|&i| actor.triangles[i]).collect();
            actor.triangle_tags = order.iter().map(|&i| actor.triangle_tags[i]).collect();
        } else {
            actor.triangles.sort_by_key(|t| t.0);
        }
        let word = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().unwrap());
        let table = word(44) as usize;
        let batches = (0..word(12) as usize).map(|i| Batch { texture: word(table + i * 16), first: word(table + i * 16 + 4), count: word(table + i * 16 + 8), min: [0.0; 3], max: [0.0; 3] }).collect();
        Ok(Loaded { memory, actor, batches })
    }

    /// The corners as VU1 gets them, out of the packets that the engine writes.
    pub fn corners(&self, m: &Moment) -> Vec<[f32; 3]> {
        self.lit(m).into_iter().map(|p| [p[0], p[1], p[2]]).collect()
    }

    /// The same with the light on each.
    fn lit(&self, m: &Moment) -> Vec<[f32; 4]> {
        let mut bones = vec![[Quad::default(); 4]; self.actor.bones.len()];
        let mut points = vec![Quad::default(); self.actor.points.len()];
        let mut packet = vec![Quad::default(); 80];
        let (other, other_seconds, weight) = m.towards.map_or((-1, 0.0, 0.0), |t| (t.0 as i32, t.1, t.2));
        let mut out = vec![];
        unsafe {
            core_actor_bones(self.memory.as_ptr(), m.animation as i32, m.seconds, other, other_seconds, weight, [0.0f32; 3].as_ptr(), 0.0, bones.as_mut_ptr());
            core_actor_points(self.memory.as_ptr(), bones.as_ptr(), points.as_mut_ptr());
            core_actor_face(self.memory.as_ptr(), bones.as_ptr(), m.face[0], m.face[1], points.as_mut_ptr());
            core_actor_light(self.memory.as_ptr(), bones.as_ptr(), &LIGHT, points.as_mut_ptr());
            for (i, b) in self.batches.iter().enumerate() {
                core_actor_moving(self.memory.as_ptr(), i as u32, points.as_ptr(), packet.as_mut_ptr());
                out.extend(packet[1..=b.count as usize].iter().map(|q| q.0));
            }
        }
        out
    }

    /// The face at rest, seen from `yaw` as somebody sees it who talks to them, `away` units off. The place
    /// of the camera hangs on the bone alone, so pictures of the same person can be compared dot by dot.
    pub fn face(&self, yaw: f32, away: f32, face: [f32; 2]) -> Option<Vec<u8>> {
        let head = self.actor.bones.iter().position(|b| b.role == 1)?;
        let mut bones = vec![[Quad::default(); 4]; self.actor.bones.len()];
        unsafe { core_actor_bones(self.memory.as_ptr(), 0, 0.0, -1, 0.0, 0.0, [0.0f32; 3].as_ptr(), 0.0, bones.as_mut_ptr()) };
        let [x, y, z, _] = bones[head][3].0;
        let eye = [x + away * yaw.cos(), y + away * yaw.sin(), z + 5.0];
        Some(self.seen(&Moment { animation: 0, seconds: 0.0, towards: None, face }, &Camera { eye, yaw: yaw + std::f32::consts::PI, pitch: 0.0 }))
    }

    /// Seen from `yaw` (0: from the front), RGB8, `WIDTH` by `HEIGHT`.
    pub fn draw(&self, m: &Moment, yaw: f32, near: f32) -> Vec<u8> {
        let size = self.actor.height.max(self.actor.reach * 0.75);
        let (away, height) = (size * 1.25 / near, if near > 1.0 { self.actor.height * 0.93 } else { size * 0.75 });
        let eye = [away * yaw.cos(), away * yaw.sin(), height];
        let pitch = if near > 1.0 { 0.0 } else { -(size * 0.27 / away).atan() };
        self.seen(m, &Camera { eye, yaw: yaw + std::f32::consts::PI, pitch })
    }

    /// The same without a floor, as the GS mixes texels.
    pub fn alone(&self, m: &Moment, camera: &Camera) -> Vec<u8> {
        let corners = self.lit(m);
        let from = self.actor.triangles.iter().flat_map(|t| &t.1);
        let mut room = Room::build([0.0; 3], 0.0, self.actor.textures.clone(), &[], Collision::build(&[]).expect("nothing is solid"));
        // What closes a part that has come off is not drawn while everything is there.
        room.batches = self.batches.clone();
        room.vertices = corners.iter().zip(from).map(|(p, c)| Vertex { position: [p[0], p[1], p[2]], uv: c.uv, color: std::array::from_fn(|k| if k < 3 { (f32::from(c.color[k]) * LIGHT.tint[k] * p[3]).min(255.0) as u8 } else { 128 }) }).collect();
        let tags = &self.actor.triangle_tags;
        for (_, t) in room.vertices.chunks_mut(3).enumerate().filter(|(i, _)| tags.get(*i).is_some_and(|t| t & 24 != 0)) { let p = t[0].position; t.iter_mut().for_each(|v| v.position = p) }
        roomtool::preview::draw_through(&room, camera, roomtool::preview::Lens::Console)
    }

    /// From any place, RGB8, `WIDTH` by `HEIGHT`.
    pub fn seen(&self, m: &Moment, camera: &Camera) -> Vec<u8> {
        let corners = self.lit(m);
        let from = self.actor.triangles.iter().flat_map(|t| &t.1);
        let mut vertices: Vec<Vertex> = corners.iter().zip(from).map(|(p, c)| Vertex { position: [p[0], p[1], p[2]], uv: c.uv, color: std::array::from_fn(|k| if k < 3 { (f32::from(c.color[k]) * LIGHT.tint[k] * p[3]) as u8 } else { 128 }) }).collect();
        let mut room = Room::build([0.0; 3], 0.0, self.actor.textures.clone(), &[], Collision::build(&[]).expect("nothing is solid"));
        room.batches = self.batches.clone();
        // A floor to stand on, in the first texture's darkest corner.
        let size = self.actor.height.max(self.actor.reach * 0.75);
        let first = vertices.len() as u32;
        let s = size * 0.6;
        for (x, y) in [(-s, -s), (s, -s), (s, s), (-s, -s), (s, s), (-s, s)] {
            vertices.push(Vertex { position: [x, y, 0.0], uv: [0.02, 0.02], color: [60, 60, 60, 128] });
        }
        room.batches.push(Batch { texture: 0, first, count: 6, min: [0.0; 3], max: [0.0; 3] });
        room.vertices = vertices;
        draw(&room, camera).0
    }
}

/// A body as the game has it, or ours before it is a file, in a pose: with its pictures at their best and the same light.
pub fn full(body: &crate::reduce::Body, pictures: &[room::Image], pose: &[gamedata::Transform], bind: &[gamedata::Transform], camera: &Camera) -> Vec<u8> {
    let mut order: Vec<usize> = (0..body.triangles.len()).filter(|&i| body.tri_tags.get(i).is_none_or(|t| t & 24 == 0)).collect();
    let texture = |i: usize| body.vertices[body.triangles[i][0] as usize].texture;
    order.sort_by_key(|&i| texture(i));
    let corner = |i: u32| {
        let v = &body.vertices[i as usize];
        let mut n = [0.0f32; 3];
        for h in &v.holds {
            let turned = gamedata::turn(&pose[h.0].after(&bind[h.0].inverse()).rotation, v.normal);
            (0..3).for_each(|k| n[k] += turned[k] * h.1);
        }
        let l = n.iter().map(|v| v * v).sum::<f32>().sqrt().max(1e-6);
        let light = LIGHT.flat + (0..3).map(|k| n[k] / l * LIGHT.towards[k]).sum::<f32>().max(0.0);
        Vertex { position: crate::shape::at(&v.holds, pose), uv: v.uv, color: std::array::from_fn(|k| if k < 3 { (v.color[k] * 128.0 * LIGHT.tint[k] * light).min(255.0) as u8 } else { 128 }) }
    };
    let mut room = Room::build([0.0; 3], 0.0, pictures.iter().map(|p| p.index(if p.rgba.iter().any(|c| c[3] < 128) { room::Alpha::Cutout } else { room::Alpha::Opaque })).collect(), &[], Collision::build(&[]).expect("nothing is solid"));
    let mut first = 0;
    for same in order.chunk_by(|&a, &b| texture(a) == texture(b)) {
        room.batches.push(Batch { texture: texture(same[0]) as u32, first, count: same.len() as u32 * 3, min: [0.0; 3], max: [0.0; 3] });
        first += same.len() as u32 * 3;
    }
    room.vertices = order.iter().flat_map(|&i| body.triangles[i]).map(corner).collect();
    roomtool::preview::draw_through(&room, camera, roomtool::preview::Lens::Best(2))
}

/// Pictures side by side, each shrunk to half, `across` in a row: RGB8, width, height.
pub fn sheet(pictures: &[Vec<u8>], across: usize) -> (Vec<u8>, usize, usize) {
    let (w, h) = (WIDTH / 2, HEIGHT / 2);
    let (width, height) = (w * across, h * pictures.len().div_ceil(across));
    let mut out = vec![0u8; width * height * 3];
    for (i, p) in pictures.iter().enumerate() {
        let (left, top) = (i % across * w, i / across * h);
        for (y, x, k) in (0..h).flat_map(|y| (0..w).flat_map(move |x| (0..3).map(move |k| (y, x, k)))) {
            let sum: u32 = [(0, 0), (1, 0), (0, 1), (1, 1)].iter().map(|(dx, dy)| u32::from(p[((y * 2 + dy) * WIDTH + x * 2 + dx) * 3 + k])).sum();
            out[((top + y) * width + left + x) * 3 + k] = (sum / 4) as u8;
        }
    }
    (out, width, height)
}
