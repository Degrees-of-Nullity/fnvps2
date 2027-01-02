//! Scenes of our own, drawn by the engine's code and by a small model of the console, for the tests of drawing.
#![allow(dead_code)]

pub mod skin;

use corecheck as _; // brings the engine's code along
use room::{Alpha, Collision, Image, Indexed, Mesh, Point, Room};
use std::ffi::{c_char, CStr};

pub type V3 = [f32; 3];
pub type Tri = [V3; 3];

pub const FIGHTERS: usize = 4;
pub const LIMBS: usize = 12;
pub const PLACED: usize = FIGHTERS * LIMBS;
pub const SPRITES: usize = 96 + 24 + 1;
pub const THINGS: usize = 64;
pub const ACTORS: usize = 12;
pub const QUADS: usize = 1500;
pub const QUAD_RUNS: usize = 128;
pub const PLAIN: u16 = 0xffff;
pub const PARTS: usize = 8;
pub const GUN: i32 = 7;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Camera {
    pub eye: V3,
    pub yaw: f32,
    pub pitch: f32,
    pub roll: f32,
    /// 0 to 0.3.
    pub closer: f32,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Frame {
    pub axis: [V3; 3],
    pub at: V3,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Placed {
    pub part: i32,
    pub frame: Frame,
    pub tint: V3,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Sprite {
    pub at: V3,
    pub size: f32,
    pub turn: f32,
    pub texture: u32,
    pub color: [u8; 4],
    pub add: bool,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Joint {
    pub turn: [f32; 4],
    pub at: [f32; 4],
}
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Actor {
    pub who: u32,
    pub pose: *const Joint,
    pub feet: V3,
    pub yaw: f32,
    pub lit: Lit,
    pub open: f32,
    pub shut: f32,
    pub parts: *const u8,
    pub part: u8,
    pub gone_mask: u8,
    pub pick_rgb: [u8; 3],
}
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct ActorSever {
    pub who: u32,
    pub part: u8,
    pub pad: [u8; 3],
    pub pose: *const Joint,
    pub feet: V3,
    pub yaw: f32,
    pub lit: Lit,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lit {
    pub tint: V3,
    pub flat: f32,
    pub towards: V3,
}
impl Lit {
    /// Nothing that it is multiplied with leaves its range.
    pub fn sound(&self) -> bool {
        self.tint.iter().all(|t| (0.0..=1.75).contains(t)) && (0.0..=1.0).contains(&self.flat) && self.towards.iter().all(|t| t.abs() < 1.01)
    }
}
/// Textures as they are, from all sides.
pub const EVEN: Lit = Lit { tint: [1.0; 3], flat: 1.0, towards: [0.0; 3] };
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Quad {
    pub at: [i16; 2],
    pub size: [i16; 2],
    pub texel: [u16; 2],
    pub piece: [u16; 2],
    pub color: u32,
    pub texture: u16,
}
#[repr(C)]
#[derive(Clone)]
pub struct Quads {
    pub count: u32,
    pub list: [Quad; QUADS],
    pub picture: *const u8,
}
impl Default for Quads {
    fn default() -> Quads {
        Quads { count: 0, list: [Quad::default(); QUADS], picture: std::ptr::null() }
    }
}
/// A quad as the GS gets it: left, top, right, bottom in dots, the same in sixteenths of texels.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Flat {
    pub at: [i32; 4],
    pub texels: [i32; 4],
    pub color: u32,
    pub texture: u32,
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Shadow {
    pub at: V3,
    pub radius: f32,
    pub normal: V3,
    pub alpha: u8,
    pub pad: [u8; 3],
}
#[repr(C)]
#[derive(Clone)]
pub struct Scene {
    pub camera: Camera,
    pub placed_count: u32,
    pub thing_count: u32,
    pub actor_count: u32,
    pub sprite_count: u32,
    pub shadow_count: u32,
    pub bare: bool,
    pub has_held: bool,
    pub held_came: bool,
    pub has_sever: bool,
    pub placed: [Placed; PLACED],
    pub things: [Placed; THINGS],
    pub actors: [Actor; ACTORS],
    pub sever: ActorSever,
    pub held: Placed,
    pub sprites: [Sprite; SPRITES],
    pub shadows: [Shadow; ACTORS],
    pub quads: Quads,
    pub seen: *const u8, // null: all batches
    pub day_active: bool,
    pub day_land: [f32; 3],
    pub day_sky: [f32; 3],
    pub day_bg: [u8; 3],
    pub day_band: [u8; 4],
    pub haze_active: bool,
    pub haze_color: [u8; 3],
    pub has_hands: bool,
    pub hands: Actor,
    pub hands_at: Bone,
    pub head_count: u32,
    pub head: [Placed; 2],
    pub has_other: bool,
    pub other: Placed,
}
/// `Bone` of runtime/core/skin.h.
#[repr(C, align(16))]
#[derive(Clone, Copy, Debug)]
pub struct Bone(pub [[f32; 4]; 4]);
impl Bone {
    pub const HERE: Bone = Bone([[1.0, 0.0, 0.0, 0.0], [0.0, 1.0, 0.0, 0.0], [0.0, 0.0, 1.0, 0.0], [0.0, 0.0, 0.0, 1.0]]);
}
const NOBODY: Actor = Actor { who: 0, pose: std::ptr::null(), feet: [0.0; 3], yaw: 0.0, lit: EVEN, open: 0.0, shut: 0.0, parts: std::ptr::null(), part: 0, gone_mask: 0, pick_rgb: [0; 3] };
impl Scene {
    pub fn new(camera: Camera) -> Scene {
        Scene {
            camera,
            placed_count: 0,
            thing_count: 0,
            actor_count: 0,
            sprite_count: 0,
            shadow_count: 0,
            bare: false,
            has_held: false,
            held_came: false,
            has_sever: false,
            placed: [Placed::default(); PLACED],
            things: [Placed::default(); THINGS],
            actors: [NOBODY; ACTORS],
            sever: ActorSever { who: 0, part: 0, pad: [0; 3], pose: std::ptr::null(), feet: [0.0; 3], yaw: 0.0, lit: EVEN },
            held: Placed::default(),
            sprites: [Sprite::default(); SPRITES],
            shadows: [Shadow::default(); ACTORS],
            quads: Quads::default(),
            seen: std::ptr::null(),
            day_active: false,
            day_land: [0.0; 3],
            day_sky: [0.0; 3],
            day_bg: [0; 3],
            day_band: [0; 4],
            haze_active: false,
            haze_color: [0; 3],
            has_hands: false,
            hands: NOBODY,
            hands_at: Bone::HERE,
            head_count: 0,
            head: [Placed::default(); 2],
            has_other: false,
            other: Placed::default(),
        }
    }
    pub fn place(&mut self, part: i32, frame: Frame) {
        self.placed[self.placed_count as usize] = Placed { part, frame, tint: [1.0; 3] };
        self.placed_count += 1;
    }
    /// `pose` has to stay where it is until the scene is drawn.
    pub fn stand(&mut self, who: u32, pose: &[Joint], feet: V3, yaw: f32) {
        self.actors[self.actor_count as usize] = Actor { who, pose: pose.as_ptr(), feet, yaw, lit: EVEN, open: 0.0, shut: 0.0, parts: std::ptr::null(), part: 0, gone_mask: 0, pick_rgb: [0; 3] };
        self.actor_count += 1;
    }
    pub fn quad(&mut self, q: Quad) {
        self.quads.list[self.quads.count as usize] = q;
        self.quads.count += 1;
    }
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Drawn {
    pub at: Tri,
    pub color: [[u8; 4]; 3],
    pub uv: [[f32; 2]; 3],
    pub cut: i32,
    pub texture: u32,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Use {
    pub words: u32,
    pub bound: u32,
    pub cut_batches: u32,
    pub skipped: u32,
    pub drawn: u32,
    pub called: u32,
    pub batches: u32,
    pub triangles: u32,
    pub clipped: u32,
    pub clip_lost: u32,
    pub actors: u32,
    pub quads: u32,
    pub quads_lost: u32,
    pub times: [u32; 2],
    pub of_chain: [u32; 2], // words written, and of these for cut triangles
    pub haze_programs: [u32; 5],
    pub fogcol_count: u32,
    pub fogcol: [u32; 4],
    pub haze_splits: u32,
    pub haze_constants: u32,
    pub haze_q4w: u32,
    pub haze_q5w: u32,
    pub haze_q6: [u32; 4],
    pub haze_tag: [u32; 8],
    pub solid: u32,
    pub lifted: u32,
    pub white: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Hit {
    pub distance: f32,
    pub normal: V3,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct State {
    pub health: f32,
    pub down: f32,
    pub between: f32,
    pub lowest: f32,
    pub highest: f32,
    pub rounds: i32,
    pub wave: i32,
    pub standing: i32,
    pub aiming: i32,
    pub forming: i32,
    pub broken: i32,
    pub puffs: i32,
    pub pellets: i32,
    pub next_puff: i32,
    pub finite: i32,
}
pub enum Nav {}
pub enum Fight {}

extern "C" {
    pub fn core_room_check(room: *const Block, size: u32) -> *const c_char;
    pub fn core_model_check(m: *const Block, size: u32) -> *const c_char;
    pub fn law_scene_size() -> u32;
    pub fn law_camera_size() -> u32;
    pub fn law_camera_closer_offset() -> u32;
    pub fn law_frame_size() -> u32;
    pub fn law_use_size() -> u32;
    pub fn core_things_check(m: *const Block, size: u32) -> *const c_char;
    pub fn core_actor_check(a: *const Block, size: u32) -> *const c_char;
    pub fn core_hats_combine(hat: *const Block, hat_bytes: u32, face: *const Block, face_bytes: u32, out: *mut Block, cap: u32) -> u32;
    #[allow(clippy::too_many_arguments)]
    pub fn law_draw(files: *const CFiles, scene: *const Scene, console: bool, called: bool, room_for: usize, out: *mut Drawn, most: i32, flat: *mut Flat, flat_count: *mut u32, flat_changes: *mut u32, used: *mut Use, problem: *mut *const c_char) -> i32;
    pub fn law_turns(files: *const CFiles, scenes: *const Scene, wears: *const [u32; ACTORS], count: u32, problem: *mut *const c_char) -> u32;
    pub fn law_turns_mine_last_bytes(files: *const CFiles, mine_last: bool, npc_bytes: *mut u32, last_bytes: *mut u32) -> u32;
    pub fn law_turns_make_edge(files: *const CFiles, actors: u32, mine_last: u32, fail_at: i32) -> bool;
    pub fn law_pace(make_us: *const u32, draw_us: *const u32, count: u32, field_us: u32, ahead: *mut u32, delay: *mut u32) -> u32;
    pub fn law_packets_fit() -> bool;
    pub fn law_ready(file: *const Block, size: u32, models: bool) -> bool;
    pub fn law_point(c: *const Camera, p: *const f32, console: bool, planes: *mut f32, vu: *mut f32);
    pub fn law_place(p: *mut Player, room: *const Block);
    pub fn law_move(p: *mut Player, room: *const Block, wish: *const Wish, dt: f32, console: bool);
    pub fn law_nav(room: *const Block) -> *mut Nav;
    pub fn law_nav_end(n: *mut Nav);
    pub fn law_nav_goal(n: *mut Nav, goal: *const f32);
    pub fn law_nav_way(n: *const Nav, at: *const f32, dir: *mut f32) -> bool;
    pub fn law_nav_cell(n: *const Nav, at: *const f32) -> i32;
    pub fn law_nav_centre(n: *const Nav, cell: i32, out: *mut f32);
    pub fn law_nav_size(n: *const Nav, size: *mut i32, cell: *mut f32);
    pub fn law_nav_cells(n: *const Nav, links: *mut u8, known: *mut u8, distance: *mut u16);
    pub fn law_ray(room: *const Block, from: *const f32, dir: *const f32, reach: f32, console: bool, hit: *mut Hit) -> bool;
    pub fn law_ray_counted(room: *const Block, from: *const f32, dir: *const f32, reach: f32, console: bool, hit: *mut Hit, found: *mut bool) -> u32;
    pub fn law_ball(room: *const Block, from: *const f32, dir: *const f32, reach: f32, radius: f32, console: bool) -> f32;
    #[allow(clippy::too_many_arguments)]
    pub fn law_ball_box(f: *const Frame, low: *const f32, high: *const f32, from: *const f32, dir: *const f32, reach: f32, radius: f32, console: bool) -> f32;
    pub fn law_near(out: *mut f32);
    pub fn law_glow(room: *const Block, at: *const f32, lit: *mut Lit, console: bool);
    pub fn law_actor_pick(a: *const Block, pose: *const Joint, feet: *const f32, yaw: f32, lit: *const Lit, numbers: *const u8, number: u8, points: *mut [f32; 4], console: bool);
    pub fn law_actor_light(a: *const Block, pose: *const Joint, feet: *const f32, yaw: f32, lit: *const Lit, points: *mut [f32; 4], console: bool);
    pub fn law_fight(room: *const Block, count: i32, random: u32) -> *mut Fight;
    pub fn law_fight_end(f: *mut Fight);
    pub fn law_fight_step(f: *mut Fight, wish: *const Wish, fire: bool, reload: bool, bot: bool, dt: f32, console: bool);
    pub fn law_fight_state(f: *const Fight, s: *mut State);
    pub fn law_misses(c: *const Camera, f: *const Frame, reach: f32) -> bool;
    pub fn law_holds(c: *const Camera, f: *const Frame, reach: f32) -> bool;
    pub fn law_held(kick: f32, reloading: f32, down: f32, out: *mut Frame);
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Player {
    pub feet: V3,
    pub yaw: f32,
    pub pitch: f32,
    pub fall: f32,
    pub eye_lag: f32,
    pub grounded: bool,
    pub low: bool,
    pub sinks: f32,
    pub drop: f32,
    pub landed: f32,
    pub spared: bool,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Wish {
    pub ahead: f32,
    pub right: f32,
    pub turn_right: f32,
    pub up: f32,
}

#[repr(C, align(16))]
#[derive(Clone, Copy)]
pub struct Block(pub [u8; 16]);

/// A file in aligned memory.
pub struct File(pub Vec<Block>, pub u32);
impl File {
    pub fn new(d: &[u8]) -> File {
        let mut v = vec![Block([0; 16]); d.len() / 16 + 1];
        unsafe { std::ptr::copy_nonoverlapping(d.as_ptr(), v.as_mut_ptr().cast(), d.len()) };
        File(v, d.len() as u32)
    }
    pub fn room(d: &[u8]) -> File {
        let f = File::new(d);
        message(unsafe { core_room_check(f.at(), f.1) }).unwrap();
        f
    }
    pub fn models(d: &[u8]) -> File {
        let f = File::new(d);
        message(unsafe { core_model_check(f.at(), f.1) }).unwrap();
        f
    }
    pub fn things(d: &[u8]) -> File {
        let f = File::new(d);
        message(unsafe { core_things_check(f.at(), f.1) }).unwrap();
        f
    }
    pub fn actor(d: &[u8]) -> File {
        let f = File::new(d);
        message(unsafe { core_actor_check(f.at(), f.1) }).unwrap();
        f
    }
    pub fn at(&self) -> *const Block {
        self.0.as_ptr()
    }
}
pub fn message(m: *const c_char) -> Result<(), String> {
    if m.is_null() { Ok(()) } else { Err(unsafe { CStr::from_ptr(m) }.to_str().unwrap().into()) }
}

pub struct Random(pub u32);
impl Random {
    pub fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    pub fn unit(&mut self) -> f32 {
        (self.next() >> 8) as f32 / 16_777_216.0
    }
    pub fn around(&mut self, size: f32) -> f32 {
        (self.unit() * 2.0 - 1.0) * size
    }
    pub fn below(&mut self, n: u32) -> u32 {
        self.next() % n
    }
    pub fn point(&mut self, size: f32) -> V3 {
        std::array::from_fn(|_| self.around(size))
    }
}

pub fn dot(a: V3, b: V3) -> f64 {
    (0..3).map(|i| f64::from(a[i]) * f64::from(b[i])).sum()
}
pub fn plain() -> Indexed {
    Image::from_fn(8, 8, |_, _| [255; 4]).index(Alpha::Opaque)
}
/// Every triangle has its own colour, so that what reaches the screen can be told apart.
pub fn painted(triangles: &[Tri], textures: usize, first: usize) -> Vec<Mesh> {
    let mut meshes: Vec<Mesh> = (0..textures).map(|texture| Mesh { texture, ..Default::default() }).collect();
    for (i, t) in triangles.iter().enumerate() {
        let m = &mut meshes[i % textures];
        let start = m.points.len() as u32;
        let color = name(first + i).map(|c| f32::from(c) / 128.0);
        m.points.extend(t.map(|position| Point { position, normal: [0.0; 3], uv: [0.0; 2], color }));
        m.triangles.push([start, start + 1, start + 2]);
    }
    meshes
}
pub fn name(i: usize) -> [u8; 3] {
    [i % 145, i / 145 % 145, i / 145 / 145].map(|v| v as u8)
}
pub fn empty_models() -> File {
    File::models(&room::model::write(&vec![plain(); 6], &vec![vec![]; PARTS]))
}
pub fn room_of(triangles: &[Tri], textures: usize) -> File {
    rounded_room(triangles, textures).0
}
/// With the triangles as they are in the file, where every corner lies on a whole step.
pub fn rounded_room(triangles: &[Tri], textures: usize) -> (File, Vec<Tri>) {
    let room = Room::build([0.0; 3], 0.0, vec![plain(); textures], &painted(triangles, textures, 0), Collision::build(&[]).unwrap()).rounded();
    let mut there = triangles.to_vec();
    for t in room.vertices.chunks(3) {
        let [a, b, c, _] = t[0].color.map(usize::from);
        there[a + b * 145 + c * 145 * 145] = std::array::from_fn(|i| t[i].position);
    }
    (File::room(&room.write()), there)
}

/// Everything that a scene takes its parts from. Members of the cast that share a file name the same one.
pub struct Files<'a> {
    pub room: &'a File,
    pub models: &'a File,
    pub things: Option<&'a File>,
    pub cast: Vec<&'a File>,
}
#[repr(C)]
pub struct CFiles {
    room: *const Block,
    models: *const Block,
    things: *const Block,
    cast: [*const Block; ACTORS],
    cast_count: u32,
    pub origin: V3,
    pub hidden: *const u32,
    pub hidden_count: u32,
}
impl CFiles {
    pub fn new(room: *const Block, models: *const Block) -> CFiles {
        CFiles { room, models, things: std::ptr::null(), cast: [std::ptr::null(); ACTORS], cast_count: 0, origin: [0.0; 3], hidden: std::ptr::null(), hidden_count: 0 }
    }
}
pub struct Picture {
    pub drawn: Vec<Drawn>,
    pub flats: Vec<Flat>,
    /// How often the menus change the texture.
    pub changes: u32,
    pub used: Use,
}

/// Draws once: `called` lets parts wholly on the screen be called from a chain made before, else they are listed.
pub fn paint_one(files: &Files, scene: &Scene, console: bool, called: bool) -> Picture {
    paint_at(files, scene, console, called, [0.0; 3])
}
/// The same with the room's coordinates counted from `origin`.
pub fn paint_at(files: &Files, scene: &Scene, console: bool, called: bool, origin: V3) -> Picture {
    paint_without(files, scene, console, called, origin, &[])
}
/// The same after these loose things were taken out of the room's picture.
pub fn paint_without(files: &Files, scene: &Scene, console: bool, called: bool, origin: V3, hidden: &[u32]) -> Picture {
    let at = |f: Option<&&File>| f.map_or(std::ptr::null(), |f| f.at());
    let c = CFiles { hidden: hidden.as_ptr(), hidden_count: hidden.len() as u32, origin, room: files.room.at(), models: files.models.at(), things: at(files.things.as_ref()), cast: std::array::from_fn(|i| at(files.cast.get(i))), cast_count: files.cast.len() as u32 };
    let (picture, problem) = attempt(&c, scene, console, called);
    problem.unwrap();
    picture
}
/// Pictures made one after the other, each while the last one may still be drawn: how many words they had.
pub fn in_turn(files: &Files, scenes: &[Scene], wears: &[[u32; ACTORS]]) -> Result<u32, String> {
    let mut c = CFiles::new(files.room.at(), files.models.at());
    files.cast.iter().enumerate().for_each(|(i, f)| c.cast[i] = f.at());
    c.cast_count = files.cast.len() as u32;
    let mut problem = std::ptr::null();
    let words = unsafe { law_turns(&c, scenes.as_ptr(), wears.as_ptr(), scenes.len() as u32, &mut problem) };
    message(problem).map(|()| words)
}

pub fn turns_mine_last_bytes(files: &Files, mine_last: bool) -> (u32, u32, u32) {
    let mut c = CFiles::new(files.room.at(), files.models.at());
    files.cast.iter().enumerate().for_each(|(i, f)| c.cast[i] = f.at());
    c.cast_count = files.cast.len() as u32;
    let (mut npc_bytes, mut last_bytes) = (0u32, 0u32);
    let total = unsafe { law_turns_mine_last_bytes(&c, mine_last, &mut npc_bytes, &mut last_bytes) };
    (total, npc_bytes, last_bytes)
}

pub fn turns_make_edge(files: &Files, actors: u32, mine_last: u32, fail_at: i32) -> bool {
    let mut c = CFiles::new(files.room.at(), files.models.at());
    files.cast.iter().enumerate().for_each(|(i, f)| c.cast[i] = f.at());
    c.cast_count = files.cast.len() as u32;
    unsafe { law_turns_make_edge(&c, actors, mine_last, fail_at) }
}
/// The same with files that may hold any numbers.
pub fn attempt(files: &CFiles, scene: &Scene, console: bool, called: bool) -> (Picture, Result<(), String>) {
    assert_eq!(unsafe { law_scene_size() } as usize, std::mem::size_of::<Scene>());
    assert_eq!(unsafe { law_camera_size() } as usize, std::mem::size_of::<Camera>());
    assert_eq!(unsafe { law_camera_closer_offset() } as usize, std::mem::offset_of!(Camera, closer));
    assert_eq!(unsafe { law_frame_size() } as usize, std::mem::size_of::<Frame>());
    let mut drawn = vec![Drawn::default(); 60_000];
    let mut flats = vec![Flat::default(); QUADS];
    assert_eq!(std::mem::size_of::<Use>() as u32, unsafe { law_use_size() }, "a counter is new in the engine, and not here");
    let (mut used, mut problem, mut count, mut changes) = (Use::default(), std::ptr::null(), 0, 0);
    let n = unsafe { law_draw(files, scene, console, called, 4_000_000, drawn.as_mut_ptr(), drawn.len() as i32, flats.as_mut_ptr(), &mut count, &mut changes, &mut used, &mut problem) };
    assert!(used.words <= used.bound, "{} words in a chain that has room for {}", used.words, used.bound);
    drawn.truncate(n.max(0) as usize);
    flats.truncate(count as usize);
    (Picture { drawn, flats, changes, used }, message(problem))
}

/// Draws in both ways. They must give the same triangles in the same order, with the same textures.
pub fn paint(files: &Files, scene: &Scene, console: bool) -> Picture {
    let [listed, called] = [false, true].map(|called| paint_one(files, scene, console, called));
    assert!(listed.drawn == called.drawn && listed.flats == called.flats, "a called part is drawn differently");
    assert_eq!((listed.used.batches, listed.used.triangles), (called.used.batches, called.used.triangles));
    assert_eq!(listed.used.called, 0);
    called
}

pub fn draw(room: &File, models: &File, scene: &Scene, console: bool) -> (Vec<Drawn>, Use) {
    let p = paint(&Files { room, models, things: None, cast: vec![] }, scene, console);
    (p.drawn, p.used)
}

/// The camera in double precision: right, up, ahead of the eye.
pub struct Eye {
    pub at: V3,
    pub axis: [[f64; 3]; 3],
}
pub const NEAR: f64 = 6.0 * 1.02;
pub fn scales() -> [f64; 2] {
    let x = 256.0 / 0.767_326_99;
    [x, x * (448.0 / 3.0) / (512.0 / 4.0)]
}
impl Eye {
    pub fn new(c: &Camera) -> Eye {
        let ((sy, cy), (sp, cp), (sr, cr)) = (f64::from(c.yaw).sin_cos(), f64::from(c.pitch).sin_cos(), f64::from(c.roll).sin_cos());
        let (right, up) = ([sy, -cy, 0.0], [-cy * sp, -sy * sp, cp]);
        let leaning = |a: [f64; 3], ka: f64, b: [f64; 3], kb: f64| std::array::from_fn(|i| a[i] * ka + b[i] * kb);
        // From closer by, everything is farther aside.
        let k = 1.0 + f64::from(c.closer);
        Eye { at: c.eye, axis: [leaning(right, cr * k, up, -sr * k), leaning(up, cr * k, right, sr * k), [cy * cp, sy * cp, sp]] }
    }
    pub fn see(&self, p: [f64; 3]) -> [f64; 3] {
        self.axis.map(|a| (0..3).map(|i| a[i] * (p[i] - f64::from(self.at[i]))).sum())
    }
}
/// Pixels right and down of the middle.
pub fn pixel(v: [f64; 3]) -> [f64; 2] {
    let [sx, sy] = scales();
    [v[0] * sx / v[2], -v[1] * sy / v[2]]
}
pub fn from_triangle(p: [f64; 2], t: &Tri) -> f64 {
    let c = t.map(|v| [f64::from(v[0]), f64::from(v[1])]);
    let (mut best, mut signs) = (f64::MAX, [true; 2]);
    for i in 0..3 {
        let (a, b) = (c[i], c[(i + 1) % 3]);
        let (e, d) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
        let k = ((e[0] * d[0] + e[1] * d[1]) / (e[0] * e[0] + e[1] * e[1]).max(1e-12)).clamp(0.0, 1.0);
        best = best.min((d[0] - e[0] * k).hypot(d[1] - e[1] * k));
        let turn = e[0] * d[1] - e[1] * d[0];
        signs = [signs[0] && turn > 0.0, signs[1] && turn < 0.0];
    }
    if signs[0] || signs[1] { 0.0 } else { best }
}

/// Points of `source` that are on the screen, and how many of them no drawn triangle covers.
pub fn holes(eye: &Eye, source: &[[[f64; 3]; 3]], drawn: &[Drawn], r: &mut Random, size: f64) -> (usize, Option<String>) {
    let mut by_name = std::collections::HashMap::<[u8; 3], Vec<&Drawn>>::new();
    for d in drawn {
        assert!(d.color[0] == d.color[1] && d.color[0] == d.color[2], "{d:?}");
        by_name.entry([d.color[0][0], d.color[0][1], d.color[0][2]]).or_default().push(d);
    }
    let (mut seen, mut first) = (0, None);
    for (i, t) in source.iter().enumerate() {
        for _ in 0..12 {
            // Cubed, so that points near corners and edges come often.
            let k: [f64; 3] = std::array::from_fn(|_| f64::from(r.unit()).powi(3) + 1e-9);
            let sum: f64 = k.iter().sum();
            let p: [f64; 3] = std::array::from_fn(|j| (0..3).map(|c| t[c][j] * k[c]).sum::<f64>() / sum);
            let v = eye.see(p);
            // What rounding may move: units at this distance, in pixels.
            let slack = 1.0 + 400.0 * 3e-6 * size / v[2];
            if v[2] < NEAR + 3e-6 * size {
                continue;
            }
            let at = pixel(v);
            if at[0].abs() > 256.0 - slack || at[1].abs() > 224.0 - slack {
                continue;
            }
            seen += 1;
            let covered = by_name.get(&name(i)).is_some_and(|d| d.iter().any(|d| from_triangle(at, &d.at) <= slack));
            if !covered && first.is_none() {
                first = Some(format!("{t:?} seen at {v:?}, pixel {at:?}, is not drawn there"));
            }
        }
    }
    (seen, first)
}

/// Without a lens, with that of who aims, or with as much as the shots are shown with (`play::LENS`).
pub fn camera(r: &mut Random, middle: V3, size: f32) -> Camera {
    let off = r.point(size);
    Camera { eye: std::array::from_fn(|i| middle[i] + off[i]), yaw: r.around(3.14), pitch: r.around(1.35), roll: if r.below(3) == 0 { r.around(3.14) } else { 0.0 }, closer: [0.0, 0.3, 4.0][r.below(3) as usize] * r.unit() }
}
/// Triangles of very different sizes, many of them around the eye.
pub fn soup(r: &mut Random, eye: V3, n: usize, far: f32) -> Vec<Tri> {
    (0..n)
        .map(|_| {
            let size = [8.0, 40.0, 300.0, far][r.below(4) as usize];
            let away = [10.0, 60.0, 600.0, far][r.below(4) as usize];
            let mid = r.point(away);
            std::array::from_fn(|_| {
                let p = r.point(size);
                std::array::from_fn(|i| eye[i] + mid[i] + p[i])
            })
        })
        .collect()
}
pub fn double(t: &[Tri]) -> Vec<[[f64; 3]; 3]> {
    t.iter().map(|t| t.map(|p| p.map(f64::from))).collect()
}

/// A turned frame, scaled by `size`.
pub fn turned(r: &mut Random, at: V3, size: f32) -> Frame {
    let ((sa, ca), (sb, cb), (sc, cc)) = (r.around(3.14).sin_cos(), r.around(3.14).sin_cos(), r.around(3.14).sin_cos());
    let axis = [[ca * cb, sa * cb, -sb], [ca * sb * sc - sa * cc, sa * sb * sc + ca * cc, cb * sc], [ca * sb * cc + sa * sc, sa * sb * cc - ca * sc, cb * cc]];
    Frame { axis: axis.map(|a| a.map(|v| v * size)), at }
}
pub fn placed(f: &Frame, p: V3) -> [f64; 3] {
    std::array::from_fn(|i| f64::from(f.at[i]) + (0..3).map(|k| f64::from(f.axis[k][i]) * f64::from(p[k])).sum::<f64>())
}

