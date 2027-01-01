//! The laws of the land in pieces: docs/invariants.md. All of it is made up here.

mod scene;
use room::{Collision, Room};
use scene::*;

#[repr(C)]
#[derive(Clone, Copy)]
struct Land {
    file: *const Block,
    now: i32,
    other: i32,
    beside: u8,
    last: V3,
    way: [f32; 2],
    wish: i32,
    wished: f32,
    pause: f32,
}
const NOTHING: u8 = 0;
const READ: u8 = 1;
const LEAVE: u8 = 2;
const EXCHANGE: u8 = 3;

unsafe extern "C" {
    fn law_land_size() -> u32;
    fn law_land_light(file: *const Block, at: *const f32, lit: *mut Lit);
    fn law_land_check(file: *const Block, size: u32) -> *const std::ffi::c_char;
    fn law_land_start(l: *mut Land, file: *const Block, piece: i32, feet: *const f32);
    fn law_land_step(l: *mut Land, feet: *const f32, yaw: f32, dt: f32) -> u8;
    fn law_land_told(l: *mut Land, news: u8);
    fn law_land_keep(l: *const Land, feet: *mut f32, before: *const f32) -> bool;
    fn law_land_square(file: *const Block, at: *const f32) -> i32;
    fn law_land_memory(file: *const Block) -> u32;
    fn law_coming(file: *const Block, disc: *const u8, memory: *mut u8, part: u32, most: u32) -> i32;
    fn law_land_beyond(file: *const Block, piece: i32, at: *const f32) -> f32;
}

const SIDE: f32 = 2048.0;
const REACH: f32 = 1536.0;
const BYTES: u32 = 5_000_000;
const LIGHT: [u8; 3] = [200, 128, 48];

struct World {
    file: File,
    low: V3,
    size: [u32; 2],
}
/// A rectangle of squares, some of which have no piece.
fn world(size: [u32; 2], low: [f32; 2], there: impl Fn(u32, u32) -> bool) -> World {
    let mut w = b"LAND".to_vec();
    let mut u = |v: u32| w.extend(v.to_le_bytes());
    for v in [3, 96 + size[0] * size[1] * 32, size[0], size[1], low[0].to_bits(), low[1].to_bits(), SIDE.to_bits(), REACH.to_bits(), 0, 0, 0, 0, BYTES, 1800, 130_000, 220, 900, 0, u32::from_le_bytes([LIGHT[0], LIGHT[1], LIGHT[2], 51]), u32::from_le_bytes([0, 0, 127, 0]), 0, 0, 0] {
        u(v);
    }
    for y in 0..size[1] {
        for x in 0..size[0] {
            for v in [1, if there(x, y) { BYTES } else { 0 }, 0, 0, 0, 0, 0, 0] {
                u(v);
            }
        }
    }
    let file = File::new(&w);
    message(unsafe { law_land_check(file.at(), file.1) }).unwrap();
    World { file, low: [low[0], low[1], 0.0], size }
}

/// What the console does with the disc and the two halves of the memory, in seconds.
struct Machine {
    land: Land,
    /// The piece that lies whole in each half; which half is drawn.
    halves: [Option<i32>; 2],
    drawn: usize,
    left: Option<f32>,
    build: Option<f32>,
    fails: bool,
    given_up: u32,
    exchanges: u32,
}
impl Machine {
    fn new(w: &World, feet: V3) -> Machine {
        assert_eq!(unsafe { law_land_size() } as usize, std::mem::size_of::<Land>());
        let mut land = unsafe { std::mem::zeroed() };
        let piece = unsafe { law_land_square(w.file.at(), feet.as_ptr()) };
        assert!(piece >= 0);
        unsafe { law_land_start(&mut land, w.file.at(), piece, feet.as_ptr()) };
        Machine { land, halves: [Some(piece), None], drawn: 0, left: None, build: None, fails: false, given_up: 0, exchanges: 0 }
    }
    /// One picture. `read`: how long a read that begins now takes, and whether it fails.
    fn turn(&mut self, feet: V3, yaw: f32, dt: f32, mut read: impl FnMut() -> (f32, bool)) {
        if let Some(left) = &mut self.left {
            *left -= dt;
            if *left <= 0.0 {
                self.left = None;
                if !self.fails {
                    self.build = Some(0.6);
                }
                unsafe { law_land_told(&mut self.land, if self.fails { 1 } else { 0 }) };
            }
        } else if let Some(build) = &mut self.build {
            *build -= dt;
            if *build <= 0.0 {
                self.build = None;
                self.halves[1 - self.drawn] = Some(self.land.other);
                unsafe { law_land_told(&mut self.land, 2) };
            }
        }
        match unsafe { law_land_step(&mut self.land, feet.as_ptr(), yaw, dt) } {
            NOTHING => {}
            READ => {
                assert!(self.left.is_none(), "two reads at once");
                self.halves[1 - self.drawn] = None;
                self.build = None;
                let (time, fails) = read();
                (self.left, self.fails) = (Some(time), fails);
            }
            LEAVE => {
                assert!(self.left.is_some());
                self.given_up += 1;
                (self.left, self.fails) = (Some(self.left.unwrap().min(0.07)), true);
            }
            EXCHANGE => {
                self.drawn = 1 - self.drawn;
                self.exchanges += 1;
            }
            _ => unreachable!(),
        }
        assert_eq!(self.halves[self.drawn], Some(self.land.now), "a piece is drawn that is not there");
    }
}

/// Somebody who walks about, with sudden turns, stops and ways along a border. Returns pictures, exchanges, reads given
/// up, steps taken back, and how far outside of the drawn square one ever was.
fn wander(seed: u32, speed: f32, slowest: f32, failing: f32) -> (u32, u32, u32, u32, f32) {
    let mut r = Random(seed * 7919 + 5);
    let holes = r.next();
    let w = world([6, 6], [-71_680.0, -4096.0], |x, y| (2..4).contains(&x) && (2..4).contains(&y) || (holes >> (x * 5 + y) & 7) != 0);
    let mut feet: V3 = [w.low[0] + SIDE * 2.5, w.low[1] + SIDE * 2.5, 0.0];
    let mut m = Machine::new(&w, feet);
    let (mut back, mut far, mut pictures, mut yaw, mut left, mut pace) = (0, 0.0f32, 0, 0.0f32, 0.0, 1.0);
    while pictures < 18_000 {
        let dt = if r.below(50) == 0 { 0.066 } else { 0.033 };
        left -= dt;
        if left <= 0.0 {
            left = r.unit() * [0.4, 3.0, 12.0][r.below(3) as usize];
            yaw = if r.below(3) == 0 { r.below(4) as f32 * std::f32::consts::FRAC_PI_2 } else { r.around(3.14) };
            pace = [0.0, 1.0, 1.0, 0.6][r.below(4) as usize];
        }
        let before = feet;
        feet[0] += yaw.cos() * speed * pace * dt;
        feet[1] += yaw.sin() * speed * pace * dt;
        // Where no piece is, nobody can be: a wall stands there.
        let inside = (0..2).all(|k| feet[k] > w.low[k] && feet[k] < w.low[k] + SIDE * w.size[k] as f32);
        if !inside || unsafe { law_land_square(w.file.at(), feet.as_ptr()) } < 0 {
            feet = before;
        }
        if unsafe { law_land_keep(&m.land, feet.as_mut_ptr(), before.as_ptr()) } {
            back += 1;
        }
        let beyond = unsafe { law_land_beyond(w.file.at(), m.land.now, feet.as_ptr()) };
        assert!(beyond < REACH - 40.0, "seed {seed}: {beyond} beyond the solids of the drawn piece");
        far = far.max(beyond);
        // The long way of the head, then as slow as the disc is there. While somebody speaks the head goes to and fro: measured in
        // PCSX2, a piece then took 3.5 s instead of 2.6.
        let time = 0.16 + BYTES as f32 / (slowest + r.unit() * (5.2e6 - slowest)) * (1.0 + 0.45 * r.unit());
        let fails = r.unit() < failing;
        m.turn(feet, yaw, dt, || (if fails { time * r_part(seed + pictures) } else { time }, fails));
        pictures += 1;
    }
    (pictures, m.exchanges, m.given_up, back, far)
}
fn r_part(n: u32) -> f32 {
    Random(n + 1).unit()
}

#[test]
fn people_outdoors_have_the_light_that_the_index_says() {
    let w = world([2, 2], [0.0; 2], |_, _| true);
    for at in [[0.0; 3], [-9000.0, 70.0, 5.0], [2100.0, 4000.0, -800.0]] {
        let mut l = Lit::default();
        unsafe { law_land_light(w.file.at(), at.as_ptr(), &mut l) };
        // BACK and BRIGHTER of glow.h: 0.3 of the strong light from all sides, all of it 1.35 times, here less as red has no room.
        assert!((0..3).all(|i| (l.tint[i] - f32::from(LIGHT[i]) / 128.0 * 1.12).abs() < 1e-3 && (l.towards[i] - [0.0, 0.0, 0.56][i]).abs() < 1e-3) && (l.flat - 0.44).abs() < 1e-3, "{at:?}: {l:?}");
    }
}

#[test]
fn nobody_stands_where_the_land_has_no_ground() {
    let (mut sum, mut taken_back) = ((0, 0, 0, 0.0f32), 0);
    for seed in 0..60 {
        for speed in [230.0, 344.0] {
            let (pictures, exchanges, given_up, back, far) = wander(seed, speed, 2.1e6, 0.0);
            // At the pace of this engine never; at the original's, on the worst way over the slowest disc, for a moment.
            assert!(back == 0 || speed > 300.0, "seed {seed}, speed {speed}: a step was taken back though the disc did not fail");
            taken_back += back;
            sum = (sum.0 + pictures, sum.1 + exchanges, sum.2 + given_up, sum.3.max(far));
        }
    }
    println!("{} pictures, {} exchanges, {} reads given up, {taken_back} steps back, at most {:.0} beyond the square", sum.0, sum.1, sum.2, sum.3);
    assert!(sum.1 > 1000 && sum.2 > 50 && taken_back * 2000 < sum.0);
}

#[test]
fn a_failing_disc_makes_no_hole() {
    let mut sum = (0, 0, 0, 0.0f32);
    for seed in 100..150 {
        let (_, exchanges, given_up, back, far) = wander(seed, 344.0, 1.0e6, 0.4);
        sum = (sum.0 + exchanges, sum.1 + given_up, sum.2 + back, sum.3.max(far));
    }
    println!("{} exchanges, {} reads given up, {} steps back, at most {:.0} beyond the square", sum.0, sum.1, sum.2, sum.3);
    assert!(sum.0 > 300 && sum.2 > 0);
}

/// Hills, blocks and steps over nine squares, cut into pieces as the converter does: a player walks through all of them.
#[test]
fn walking_goes_on_over_an_exchange() {
    let (mut exchanges, mut steps) = (0, 0);
    for seed in 0..12 {
        let mut r = Random(seed * 104_729 + 9);
        let w = world([3, 3], [-73_728.0, 2048.0], |_, _| true);
        let ground = |x: f32, y: f32| (x * 0.0031).sin() * 60.0 + (y * 0.0043).cos() * 40.0 - 9000.0;
        let step = 128.0;
        let mut solid: Vec<Tri> = vec![];
        for j in -8..56 {
            for i in -8..56 {
                let p = |a: i32, b: i32| -> V3 { let (x, y) = (w.low[0] + a as f32 * step, w.low[1] + b as f32 * step); [x, y, ground(x, y)] };
                solid.push([p(i, j), p(i + 1, j), p(i + 1, j + 1)]);
                solid.push([p(i, j), p(i + 1, j + 1), p(i, j + 1)]);
            }
        }
        for _ in 0..120 {
            let (x, y) = (w.low[0] + r.unit() * SIDE * 3.0, w.low[1] + r.unit() * SIDE * 3.0);
            let (h, z) = ([20.0, 60.0, 200.0][r.below(3) as usize], ground(x, y));
            let size = 40.0 + r.unit() * 200.0;
            let c = |k: u32| -> V3 { [x + if k & 1 != 0 { size } else { -size }, y + if k & 2 != 0 { size } else { -size }, z + if k & 4 != 0 { h } else { -80.0 }] };
            for q in [[4, 5, 7, 6], [0, 1, 5, 4], [1, 3, 7, 5], [3, 2, 6, 7], [2, 0, 4, 6]] {
                let v = q.map(c);
                solid.push([v[0], v[1], v[2]]);
                solid.push([v[0], v[2], v[3]]);
            }
        }
        let pieces: Vec<File> = (0..9)
            .map(|i| {
                let low = [w.low[0] + (i % 3) as f32 * SIDE, w.low[1] + (i / 3) as f32 * SIDE];
                let near: Vec<Tri> = solid.iter().filter(|t| (0..2).all(|k| t.iter().map(|p| p[k]).fold(f32::MAX, f32::min) < low[k] + SIDE + REACH && t.iter().map(|p| p[k]).fold(f32::MIN, f32::max) > low[k] - REACH)).copied().collect();
                File::room(&Room::build([low[0], low[1], -9200.0], 0.0, vec![plain()], &[], Collision::build(&near).unwrap()).write())
            })
            .collect();
        let start: V3 = [w.low[0] + SIDE * 1.5, w.low[1] + SIDE * 1.5, 0.0];
        let mut p: Player = unsafe { std::mem::zeroed() };
        p.feet = [start[0], start[1], ground(start[0], start[1]) + 210.0];
        let mut m = Machine::new(&w, p.feet);
        let mut left = 0;
        for n in 0..6000 {
            if left == 0 {
                left = 30 + r.below(500);
                p.yaw = r.around(3.14);
            }
            left -= 1;
            let before = p.feet;
            unsafe { law_move(&mut p, pieces[m.land.now as usize].at(), &Wish { ahead: 1.0, right: 0.0, turn_right: 0.0, up: 0.0 }, 0.033, n % 2 == 0) };
            for k in 0..2 {
                if p.feet[k] < w.low[k] + 60.0 || p.feet[k] > w.low[k] + SIDE * 3.0 - 60.0 {
                    p.feet = before;
                }
            }
            assert!(!unsafe { law_land_keep(&m.land, p.feet.as_mut_ptr(), before.as_ptr()) });
            assert!(p.feet[2] > ground(p.feet[0], p.feet[1]) - 8.0, "seed {seed}, step {n}: fell through the ground at {:?}", p.feet);
            m.turn(p.feet, p.yaw, 0.033, || (2.5, false));
            steps += 1;
        }
        exchanges += m.exchanges;
    }
    println!("{steps} steps, {exchanges} exchanges");
    assert!(exchanges > 40);
}

/// Any numbers in the index: refused, or safe to use.
#[test]
fn an_index_with_any_numbers() {
    let good = world([3, 2], [0.0, 0.0], |_, _| true).file;
    let bytes: Vec<u8> = good.0.iter().flat_map(|b| b.0).collect();
    let (mut refused, mut taken) = (0, 0);
    for seed in 0..20_000 {
        let mut r = Random(seed + 1);
        let mut d = bytes[..good.1 as usize].to_vec();
        for _ in 0..1 + r.below(3) {
            let at = r.below(good.1 / 4) as usize * 4;
            let v = [0, 1, 2, 3, 0xffff_ffff, 0x7f80_0000, 0xffc0_0000, 0x7f7f_ffff, r.next()][r.below(9) as usize];
            d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        d.resize(d.len() + 4096, 0); // what lies behind it looks harmless
        let f = File::new(&d);
        if message(unsafe { law_land_check(f.at(), good.1) }).is_err() {
            refused += 1;
            continue;
        }
        taken += 1;
        let u = |at: usize| u32::from_le_bytes(d[at..at + 4].try_into().unwrap());
        let squares = u64::from(u(12)) * u64::from(u(16));
        assert!(96 + squares * 32 <= u64::from(good.1), "seed {seed}: the table goes on after the index");
        let memory = unsafe { law_land_memory(f.at()) }; // it is read in whole sectors
        let (most, batches, textures) = (32 << 20, u64::from(u(56)), u64::from(u(64))); // the PC would have more memory than this and notice nothing
        assert!(memory <= most && batches * 48 <= u64::from(most) && textures * 16 <= u64::from(most), "seed {seed}: it asks for more than a console has");
        assert!((0..squares as usize).all(|i| u64::from(u(100 + i * 32)).div_ceil(2048) * 2048 <= u64::from(memory)), "seed {seed}: a piece is larger than its memory");
        let mut land = unsafe { std::mem::zeroed() };
        let mut feet = [r.around(9000.0), r.around(9000.0), 0.0];
        unsafe { law_land_start(&mut land, f.at(), 0, feet.as_ptr()) };
        for k in 0..60 {
            feet[0] += 90.0;
            if unsafe { law_land_step(&mut land, feet.as_ptr(), 0.0, 0.1) } == READ {
                unsafe { law_land_told(&mut land, 0) };
            }
            unsafe { law_land_told(&mut land, 1 + k % 2) };
            assert!(land.now >= 0 && land.now < 256 * 256);
        }
    }
    println!("{taken} taken, {refused} refused");
    assert!(taken > 1000 && refused > 1000);
}

/// One that says so would be waited for without end.
#[test]
fn a_packed_piece_smaller_than_its_head_is_refused() {
    let good = world([3, 2], [0.0, 0.0], |_, _| true).file;
    let mut d: Vec<u8> = good.0.iter().flat_map(|b| b.0).collect();
    let size = u32::from_le_bytes(d[100..104].try_into().unwrap());
    for (packed, right) in [(8, false), (15, false), (17, true)] {
        for (at, v) in [(72, size.next_multiple_of(2048) + 4096), (116, packed), (120, size.next_multiple_of(64))] {
            d[at..at + 4].copy_from_slice(&u32::to_le_bytes(v));
        }
        assert_eq!(message(unsafe { law_land_check(File::new(&d).at(), good.1) }).is_ok(), right, "{packed} bytes");
    }
}

/// A packed piece comes in parts of any size and is the same as before. What is damaged on the way, or is another one than the index says,
/// is refused; nothing outside of the memory for a piece is touched.
#[test]
fn a_packed_piece_comes_whole_or_not_at_all() {
    let mut r = Random(77);
    let (mut whole, mut index_refused, mut refused) = (0, 0, 0);
    for i in 0..3000 {
        let n = 100 + r.below(60_000) as usize;
        let raw: Vec<u8> = (0..n).map(|k| if k % 7 == 0 || r.below(9) == 0 { r.next() as u8 } else { (k / 50) as u8 }).collect();
        let mut land = vec![0; 2048];
        land[..4].copy_from_slice(b"LAND");
        for (at, v) in [(4, 3), (8, 2048), (12, 1), (16, 1), (28, SIDE.to_bits()), (32, REACH.to_bits()), (52, n as u32), (96, 1), (100, n as u32)] {
            land[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        land.extend(&raw);
        let mut land = pack::pack_land(&land, pack::whole).unwrap();
        assert!(pack::plain_land(&land).unwrap()[2048..][..n] == raw);
        let bytes = u32::from_le_bytes(land[116..120].try_into().unwrap());
        // 0: as it is; 1: a bit of the piece; 2: a number of its header; 3: what the index says of it.
        let damage = i % 4;
        match damage {
            1 => land[2048 + r.below(bytes) as usize] ^= 1 << r.below(8),
            2 => land[2048 + r.below(16) as usize] ^= 1 << r.below(8),
            3 => land[[100, 116, 120][r.below(3) as usize] + r.below(2) as usize] ^= 1 << r.below(8),
            _ => {}
        }
        let f = File::new(&land);
        if message(unsafe { law_land_check(f.at(), 2048) }).is_err() {
            assert_eq!(damage, 3);
            index_refused += 1;
            continue;
        }
        let size = unsafe { law_land_memory(f.at()) } as usize;
        let mut memory = vec![0xa5; size + 4096];
        let (part, most) = ([64, 2048, 40_000][r.below(3) as usize], [100, 16_384, 1 << 24][r.below(3) as usize]);
        let disc = [&land[2048..], &[0; 1 << 17]].concat();
        let how = unsafe { law_coming(f.at(), disc.as_ptr(), memory[128..].as_mut_ptr(), part, most) };
        assert!(memory[..128].iter().chain(&memory[128 + size..]).all(|b| *b == 0xa5), "{i}: outside of its memory");
        match damage {
            0 => assert!(how == 1 && memory[128..][..n] == raw, "{i}: {how}"),
            1 => assert!(how != 0), // letters may be wrong: that is for room_check to find
            _ => assert_eq!(how, -1, "{i}: another piece than the index says"),
        }
        if how == 1 { whole += 1 } else { refused += 1 }
    }
    println!("{whole} whole, {index_refused} refused by the index, {refused} later");
    assert!(whole > 750 && index_refused > 100 && refused > 900);
}

/// A piece far from the world's origin is drawn as if it lay there, to the last bit.
#[test]
fn far_pieces_are_drawn_as_near_ones() {
    let far: V3 = [-71_680.0, 4096.0, 8192.0];
    let whole = |v: f32| (v * 16.0).round() / 16.0; // so that nothing is lost on the way there
    let mut cut = 0;
    for seed in 0..60 {
        let mut r = Random(seed * 7919 + 2);
        let mut c = camera(&mut r, [0.0; 3], 100.0);
        c.eye = c.eye.map(whole);
        let t = soup(&mut r, c.eye, 700, 2000.0);
        let room = File::room(&Room::build([0.0; 3], 0.0, vec![plain(); 3], &painted(&t, 3, 0), Collision::build(&[]).unwrap()).write());
        let shape: Vec<Tri> = (0..20).map(|_| std::array::from_fn(|_| r.point(20.0))).collect();
        let models = File::models(&room::model::write(&vec![plain(); 6], &vec![painted(&shape, 2, 0); PARTS]));
        let person = skin::Skin { bones: vec![(None, [0.0; 3])], points: shape.iter().flatten().map(|&p| vec![(0, 1.0, p)]).collect(), triangles: (0..20).map(|t| (t % 2, [t * 3, t * 3 + 1, t * 3 + 2].map(|v| v as usize), [1, 2, 3])).collect(), textures: 2, normals: vec![] };
        let person = File::actor(&person.write());
        let pose = [Joint { turn: [0.0, 0.0, 0.0, 1.0], at: [0.0, 0.0, 0.0, 1.0] }];
        let places: Vec<V3> = (0..9).map(|_| { let p = r.point(150.0); std::array::from_fn(|k| whole(c.eye[k] + p[k])) }).collect();
        let frame = turned(&mut r, [0.0; 3], 1.0);
        let scene_at = |origin: V3| {
            let there = |p: V3| -> V3 { std::array::from_fn(|k| p[k] + origin[k]) };
            let mut s = Scene::new(Camera { eye: there(c.eye), ..c });
            for (i, p) in places[..6].iter().enumerate() {
                s.place(i as i32, Frame { at: there(*p), ..frame });
            }
            s.has_held = true;
            s.held = Placed { frame: Frame { at: [30.0, 0.0, 0.0], ..frame }, ..s.placed[0] };
            s.stand(0, &pose, there(places[6]), 1.0);
            for (i, p) in places[7..].iter().enumerate() {
                s.sprites[i] = Sprite { at: there(*p), size: 9.0, turn: 0.4, texture: 4, color: [128; 4], add: i == 1 };
            }
            s.sprite_count = 2;
            s
        };
        for console in [false, true] {
            let draw = |origin| paint_at(&Files { room: &room, models: &models, things: None, cast: vec![&person] }, &scene_at(origin), console, true, origin);
            let near = draw([0.0; 3]);
            cut += near.used.cut_batches;
            assert!(near.drawn == draw(far).drawn, "seed {seed}: far away it looks different");
        }
    }
    assert!(cut > 100, "only {cut} batches were cut");
}

/// 15.1: what is taken out of a picture is gone from it, whole triangles and those that the cutter makes, and nothing else has changed: not a corner, not a colour, not the order.
#[test]
fn what_is_taken_out_of_a_picture_is_gone_and_nothing_else() {
    let (mut gone, mut cut, mut both) = (0, 0, 0);
    let models = empty_models();
    for seed in 0..60 {
        let mut r = Random(seed * 6271 + 5);
        let c = camera(&mut r, [0.0; 3], 100.0);
        let t = soup(&mut r, c.eye, 700, 2000.0);
        // Every triangle is a mesh of its own, of one of nine things or of none.
        let owner = |i: usize| [0, 0, 0, 0, 40, 11, 12, 70, 5, 6, 90, 3, 200][(i * 7 + seed as usize) % 13];
        let meshes: Vec<_> = t.iter().enumerate().map(|(i, t)| {
            let mut m = painted(&[*t], 1, i).remove(0);
            m.texture = i % 3;
            m
        }).collect();
        let owners: Vec<u32> = (0..t.len()).map(owner).collect();
        let built = Room::build_loose([0.0; 3], 0.0, vec![plain(); 3], &meshes, &owners, Collision::build(&[]).unwrap());
        assert_eq!(built.loose.len(), 9);
        let room = File::room(&built.write());
        let hidden: Vec<u32> = built.loose.iter().map(|l| l.id).filter(|_| r.below(2) == 0).collect();
        let name_of = |d: &Drawn| { let [a, b, c, _] = d.color[0]; usize::from(a) + usize::from(b) * 145 + usize::from(c) * 145 * 145 };
        let draw = |hidden: &[u32]| paint_without(&Files { room: &room, models: &models, things: None, cast: vec![] }, &Scene::new(c), false, true, [0.0; 3], hidden).drawn;
        let (before, after) = (draw(&[]), draw(&hidden));
        assert_eq!(before.len(), after.len());
        both += usize::from(!hidden.is_empty() && after.iter().any(|d| d.color[0][3] == 0) && after.iter().any(|d| d.color[0][3] != 0));
        for (b, a) in before.iter().zip(&after) {
            let taken = hidden.contains(&owner(name_of(b)));
            let mut wanted = *b;
            if taken {
                wanted.color.iter_mut().for_each(|c| c[3] = 0);
                gone += 1;
                cut += b.cut;
            }
            assert!(wanted == *a, "seed {seed}, taken {taken}: {b:?} became {a:?}");
        }
    }
    println!("{gone} triangles gone, {cut} of them from the cutter");
    assert!(gone > 2500 && cut > 50 && both > 40, "{gone} {cut} {both}");
}

/// 10.18: right at a land piece exchange, the emitted GS/DMA chain draws nothing over the whole picture.
#[test]
fn law_10_18_exchange_emits_no_fullscreen_overlay() {
    let w = world([2, 1], [0.0, 0.0], |_, _| true);
    let models = empty_models();
    let pieces: Vec<File> = (0..2)
        .map(|i| File::room(&Room::build([i as f32 * SIDE, 0.0, 0.0], 0.0, vec![plain()], &[], Collision::build(&[]).unwrap()).write()))
        .collect();
    let mut feet: V3 = [SIDE * 0.5, SIDE * 0.5, 0.0];
    let mut m = Machine::new(&w, feet);
    let mut checked = 0u32;
    for _ in 0..2000 {
        let before = m.exchanges;
        feet[0] = (feet[0] + 6.0).min(SIDE * 1.9);
        m.turn(feet, 0.0, 0.033, || (0.2, false));
        if m.exchanges > before {
            let origin = [m.land.now as f32 * SIDE, 0.0, 0.0];
            let scene = Scene::new(Camera { eye: [feet[0], feet[1], 100.0], yaw: 0.0, pitch: 0.0, roll: 0.0, closer: 0.0 });
            let pic = paint_at(&Files { room: &pieces[m.land.now as usize], models: &models, things: None, cast: vec![] }, &scene, false, true, origin);
            assert!(
                pic.flats.iter().all(|f| !(f.at[0] <= 0 && f.at[1] <= 0 && f.at[2] >= 512 && f.at[3] >= 448)),
                "land exchange emitted a full-screen overlay quad: {:?}",
                pic.flats
            );
            checked += 1;
            break;
        }
    }
    assert_eq!(checked, 1, "expected a land piece exchange");
}

/// A packed piece is read at `packed_place(h)` in whole 2,048-byte sectors, so `land_memory` must cover the tail of its last sector.
#[test]
fn a_packed_piece_leaves_room_for_its_last_sector() {
    let make = |bytes: u32, most_bytes: u32, most_memory: u32, packed: u32, room: u32| {
        let mut d = vec![0u8; 2048];
        d[..4].copy_from_slice(b"LAND");
        for (at, v) in [
            (4, 3),
            (8, 2048),
            (12, 1),
            (16, 1),
            (28, SIDE.to_bits()),
            (32, REACH.to_bits()),
            (52, most_bytes),
            (56, 1800),
            (60, 130_000),
            (64, 220),
            (68, 900),
            (72, most_memory),
            (96, 1),
            (100, bytes),
            (116, packed),
            (120, room),
        ] {
            d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        File::new(&d)
    };
    let f = make(5_900_000, 5_991_280, 6_006_784, 3_573_952, 6_005_312);
    assert!(message(unsafe { law_land_check(f.at(), 2048) }).is_ok());
    assert!(unsafe { law_land_memory(f.at()) } >= 2_431_360 + 1_746 * 2048);

    let limit = 32u32 << 20;
    let over = make(31_000_000, 31_000_000, limit, 3_573_952, limit - 384);
    assert!(message(unsafe { law_land_check(over.at(), 2048) }).is_err());
}
