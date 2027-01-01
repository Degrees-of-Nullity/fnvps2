//! What is heard, with the engine's own code, up to the orders for the SPU2 and what those sound
//! like. SOUND_WAV=<file.wav> also writes the fight of `a_fight_can_be_listened_to`.

use corecheck as _; // links the C++
use std::ffi::{c_char, CStr};

// The sounds bring their own copy, so that this needs nothing of roomtool's library.
#[allow(dead_code)]
#[path = "../../roomtool/src/sounds.rs"]
mod sounds;

const SHOT: u8 = 0;
const RELOAD: u8 = 1;
const HIT: u8 = 2;
const SHATTER: u8 = 3;
const ENEMY_SHOT: u8 = 4;
const PELLET: u8 = 5;
const HURT: u8 = 6;
const WAVE: u8 = 7;
const BEATEN: u8 = 8;
const STEP: u8 = 9;
const FIRE: usize = 13;
const SHOTS: usize = 16;
const VOICES: usize = 21;
const SPU_FIRST: usize = 0x6000;
const DT: f32 = 1.0 / 30.0;

#[repr(C, align(64))]
#[derive(Clone, Copy)]
struct Block([u8; 64]);
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Noise {
    sound: u8,
    mine: bool,
    at: [f32; 3],
    level: f32,
    pitch: f32,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Listener {
    at: [f32; 3],
    yaw: f32,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Voice {
    left: u16,
    right: u16,
    pitch: u16,
    zero: u16,
    address: u32,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Order {
    start: u32,
    stop: u32,
    voice: [Voice; VOICES],
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Facts {
    me: [f32; 3],
    yaw: f32,
    health: f32,
    down: f32,
    reloading: f32,
    shots: i32,
    hits: i32,
    broken: i32,
    wave: i32,
    flying: i32,
    burst: [i32; 4],
    doing: [i32; 4],
}
enum Raw {}
extern "C" {
    fn snd_check(f: *const Block, size: u32) -> *const c_char;
    fn snd_loudness(l: *const Listener, at: *const f32, sides: *mut f32);
    fn snd_stage(room: *const Block, count: i32, random: u32, safe: bool) -> *mut Raw;
    fn snd_end(s: *mut Raw);
    fn snd_step(s: *mut Raw, bot: bool, wish: *const [f32; 4], dt: f32);
    fn snd_hear(s: *mut Raw, out: *mut Noise) -> i32;
    fn snd_noises() -> i32;
    fn snd_facts(s: *const Raw, f: *mut Facts);
    fn snd_player(s: *mut Raw, feet: *const f32, grounded: bool);
    fn snd_pellet(s: *mut Raw, slot: i32, at: *const f32, speed: *const f32, life: f32, since_hurt: f32);
    fn snd_mix(s: *mut Raw, f: *const Block, n: *const Noise, count: i32, l: *const Listener, fire: bool, dt: f32, out: *mut Order);
    fn snd_sent(s: *mut Raw);
    fn snd_silence(s: *mut Raw);
    fn snd_dropped(s: *const Raw) -> u32;
}

/// A file in aligned memory.
struct File(Vec<Block>, usize);
impl File {
    fn new(d: &[u8]) -> File {
        let mut v = vec![Block([0; 64]); d.len() / 64 + 2];
        unsafe { std::ptr::copy_nonoverlapping(d.as_ptr(), v.as_mut_ptr().cast(), d.len()) };
        File(v, d.len())
    }
    fn check(&self) -> Option<String> {
        let m = unsafe { snd_check(self.0.as_ptr(), self.1 as u32) };
        (!m.is_null()).then(|| unsafe { CStr::from_ptr(m) }.to_str().unwrap().into())
    }
}
struct Stage(*mut Raw);
impl Stage {
    fn new(room: Option<&File>, count: i32, seed: u32, safe: bool) -> Stage {
        Stage(unsafe { snd_stage(room.map_or(std::ptr::null(), |r| r.0.as_ptr()), count, seed, safe) })
    }
    fn step(&self, bot: bool, wish: [f32; 4], dt: f32) {
        unsafe { snd_step(self.0, bot, &wish, dt) };
    }
    fn hear(&self) -> Vec<Noise> {
        let mut out = vec![Noise::default(); unsafe { snd_noises() } as usize];
        let n = unsafe { snd_hear(self.0, out.as_mut_ptr()) };
        out.truncate(n as usize);
        out
    }
    fn facts(&self) -> Facts {
        let mut f = Facts::default();
        unsafe { snd_facts(self.0, &mut f) };
        f
    }
    fn walk_to(&self, at: [f32; 3], grounded: bool) {
        unsafe { snd_player(self.0, at.as_ptr(), grounded) };
    }
    fn pellet(&self, slot: i32, at: [f32; 3], speed: [f32; 3], life: f32, since_hurt: f32) {
        unsafe { snd_pellet(self.0, slot, at.as_ptr(), speed.as_ptr(), life, since_hurt) };
    }
    fn mix(&self, f: &File, n: &[Noise], l: Listener, fire: bool, dt: f32) -> Order {
        let mut o = Order::default();
        unsafe { snd_mix(self.0, f.0.as_ptr(), n.as_ptr(), n.len() as i32, &l, fire, dt, &mut o) };
        o
    }
    fn sent(&self) {
        unsafe { snd_sent(self.0) };
    }
}
impl Drop for Stage {
    fn drop(&mut self) {
        unsafe { snd_end(self.0) };
    }
}

fn count(n: &[Noise], sound: u8) -> i32 {
    n.iter().filter(|n| n.sound == sound || (sound == STEP && n.sound > STEP)).count() as i32
}
fn word(d: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(d[at..at + 4].try_into().unwrap())
}
fn workshop() -> File {
    File::new(&roomtool::pottery::build(6).write())
}

/// A block as the SPU decodes it (the format is public knowledge from the PlayStation 1). Written
/// apart from the encoder.
fn decode_block(b: &[u8], before: &mut [i32; 2]) -> [i16; 28] {
    let (shift, filter) = (b[0] & 15, b[0] >> 4);
    let (k0, k1) = match filter {
        0 => (0, 0),
        1 => (60, 0),
        2 => (115, -52),
        3 => (98, -55),
        4 => (122, -60),
        _ => panic!("filter {filter}"),
    };
    std::array::from_fn(|i| {
        let byte = b[2 + i / 2];
        let n = if i % 2 == 0 { byte & 15 } else { byte >> 4 };
        let mut s = i32::from((u16::from(n) << 12) as i16) >> shift;
        s += (before[0] * k0 + before[1] * k1 + 32).div_euclid(64);
        s = s.clamp(-32768, 32767);
        *before = [s, before[0]];
        s as i16
    })
}
fn decode(d: &[u8], before: &mut [i32; 2]) -> Vec<i16> {
    d.chunks(16).flat_map(|b| decode_block(b, before)).collect()
}
/// Signal over error, in decibels.
fn quality(want: &[i16], got: &[i16]) -> f64 {
    let (mut s, mut e) = (0.0, 1e-9);
    for (a, b) in want.iter().zip(got) {
        s += f64::from(*a).powi(2);
        e += (f64::from(*a) - f64::from(*b)).powi(2);
    }
    10.0 * (s / e).log10()
}

#[test]
fn decoder_does_known_blocks() {
    let mut b = [0; 16];
    b[2] = 0x71; // 1, then 7
    b[3] = 0x8f; // -1, then -8
    assert_eq!(decode_block(&b, &mut [0; 2])[..5], [4096, 28672, -4096, -32768, 0]);
    b[0] = 12;
    assert_eq!(decode_block(&b, &mut [0; 2])[..5], [1, 7, -1, -8, 0]);
    // Filter 1 keeps 60/64 of the sample before.
    assert_eq!(decode_block(&[0x1c, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], &mut [6400, 0])[..3], [6000, 5625, 5273]);
    // Filter 2 looks two back: (115 * 640 - 52 * 1280) / 64.
    assert_eq!(decode_block(&[0x2c, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0], &mut [640, 1280])[0], 110);
}

#[test]
fn packing_keeps_the_sound() {
    let tone = |hz: f32, level: f32| (0..2800).map(|i| ((i as f32 * hz / 22050.0 * std::f32::consts::TAU).sin() * level) as i16).collect::<Vec<_>>();
    for (what, samples, least) in [
        ("quiet low tone", tone(200.0, 900.0), 35.0),
        ("loud low tone", tone(200.0, 32000.0), 40.0),
        ("loud high tone", tone(5000.0, 32000.0), 22.0),
        ("full square wave", (0..2800).map(|i| if i / 50 % 2 == 0 { 32767 } else { -32768 }).collect(), 18.0),
    ] {
        let q = quality(&samples, &decode(&sounds::encode(&samples, false), &mut [0; 2]));
        println!("{what}: {q:.1} dB");
        assert!(q > least, "{what}: {q}");
    }
    assert!(decode(&sounds::encode(&[0; 100], false), &mut [0; 2]).iter().all(|v| *v == 0));
    assert_eq!(sounds::encode(&[5; 29], false).len(), 32);
}

#[test]
fn every_sound_is_whole() {
    let file = sounds::build();
    assert_eq!(File::new(&file).check(), None);
    println!("SOUNDS.DAT: {} bytes", file.len());
    assert!(file.len() < 256 * 1024);
    let data = &file[word(&file, 12) as usize..];
    for (i, (name, s)) in sounds::NAMES.iter().zip(sounds::all()).enumerate() {
        let (offset, bytes) = (word(&file, 32 + i * 16) as usize, word(&file, 36 + i * 16) as usize);
        let want: Vec<i16> = s.samples.iter().map(|v| (v * 32767.0).round() as i16).collect();
        let mut before = [0; 2];
        let got = decode(&data[offset..offset + bytes], &mut before);
        let q = quality(&want, &got);
        let peak = want.iter().map(|v| i32::from(*v).abs()).max().unwrap();
        let loud = (want.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / want.len() as f64).sqrt();
        println!("{name:>10}: {:.2} s, {bytes} bytes, packed {q:.1} dB, peak {peak}, mean loudness {loud:.0}", want.len() as f32 / s.rate as f32);
        assert!(q > 14.0, "{name}: {q}");
        assert!((26000..=32767).contains(&peak), "{name}: peak {peak}");
        assert!(want.iter().map(|v| f64::from(*v)).sum::<f64>().abs() / (want.len() as f64) < 330.0, "{name} is off centre");
        if i == FIRE {
            // The second time round it is the same to the last bit, and the seam is no jump.
            assert!(decode(&data[offset..offset + bytes], &mut before) == got);
            let jump = |a: i16, b: i16| (i32::from(a) - i32::from(b)).abs();
            let mut jumps: Vec<i32> = got.windows(2).map(|w| jump(w[0], w[1])).collect();
            jumps.sort_unstable();
            let seam = jump(got[0], *got.last().unwrap());
            println!("seam {seam}, 99 of 100 steps are below {}", jumps[jumps.len() * 99 / 100]);
            assert!(seam <= jumps[jumps.len() * 99 / 100]);
        } else {
            assert!(got[0].abs() < 800 && got[got.len() - 28..].iter().all(|v| v.abs() < 800), "{name} begins or ends with a click");
        }
    }
    let reload = sounds::all()[1].samples.len() as f32 / 22050.0;
    assert!((1.2..=1.3).contains(&reload), "the reload lasts as long as RELOAD_TIME");
}

#[test]
fn damaged_files_are_refused() {
    let good = sounds::build();
    let broken = |at: usize, v: u32| {
        let mut d = good.clone();
        d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        File::new(&d).check()
    };
    for (what, at, v) in [
        ("magic", 0, 0), ("version", 4, 2), ("count", 8, 13), ("count", 8, u32::MAX), ("data offset", 12, 32), ("data offset", 12, 0xffff_ffc0), ("data size", 16, 0xffff_ffc0),
        ("data size", 16, word(&good, 16) + 64), ("offset", 32, 8), ("offset", 32, 0xffff_fff0), ("bytes", 36, 0), ("bytes", 36, 0xffff_fff0), ("rate", 40, 0), ("rate", 40, 96000), ("loop", 44, 1),
        ("fire's loop", 32 + FIRE * 16 + 12, 0),
        // One block less ends before its end mark.
        ("bytes", 36, word(&good, 36) - 16),
    ] {
        assert!(broken(at, v).is_some(), "{what} {v}");
    }
    let data = word(&good, 12) as usize;
    for (at, v) in [(data, 0x0d), (data, 0x50), (data + 1, 1), (data + 17, 3)] {
        let mut d = good.clone();
        d[at] = v;
        assert!(File::new(&d).check().is_some(), "block byte {at}");
    }
    for size in [0, 31, 32, 255, data, good.len() - 1] {
        assert!(File::new(&good[..size]).check().is_some(), "cut to {size}");
    }
}

fn heard(l: Listener, at: [f32; 3]) -> [f32; 2] {
    let mut s = [0.0; 2];
    unsafe { snd_loudness(&l, at.as_ptr(), s.as_mut_ptr()) };
    s
}

#[test]
fn places_sound_near_far_left_and_right() {
    // Looking along +y from (100, 50): right is +x.
    let l = Listener { at: [100.0, 50.0, 110.0], yaw: std::f32::consts::FRAC_PI_2 };
    let power = |s: [f32; 2]| (s[0] * s[0] + s[1] * s[1]).sqrt();
    let right = heard(l, [500.0, 50.0, 110.0]);
    let left = heard(l, [-300.0, 50.0, 110.0]);
    assert!(right[1] > 4.0 * right[0] && right[0] > 0.0, "{right:?}");
    assert!((right[0] - left[1]).abs() < 1e-5 && (right[1] - left[0]).abs() < 1e-5);
    let ahead = heard(l, [100.0, 450.0, 110.0]);
    let behind = heard(l, [100.0, -350.0, 110.0]);
    assert!((ahead[0] - ahead[1]).abs() < 1e-4 && behind[0] < ahead[0] && behind[0] > 0.7 * ahead[0]);
    assert!((power(right) - power(ahead)).abs() < 1e-4, "turning does not change how loud it is in front");
    // Never louder farther away, all of it close by, half at double, nothing in the end.
    let mut last = 1.0;
    for i in 0..400 {
        let p = power(heard(l, [100.0, 50.0 + i as f32 * 8.0, 110.0]));
        assert!(p <= last + 1e-6 && p >= 0.0);
        last = p;
    }
    assert_eq!(last, 0.0);
    assert!((power(heard(l, l.at)) - 1.0).abs() < 1e-5);
    let (one, two) = (power(heard(l, [100.0, 250.0, 110.0])), power(heard(l, [100.0, 450.0, 110.0])));
    assert!((0.42..0.5).contains(&(two / one)), "{one} {two}");
    // No jump between the sides while something goes past.
    let mut before = heard(l, [60.0, 60.0, 110.0]);
    for i in 0..80 {
        let s = heard(l, [60.0 + i as f32, 60.0, 110.0]);
        assert!((s[0] - before[0]).abs() < 0.02 && (s[1] - before[1]).abs() < 0.02);
        before = s;
    }
    let lost = heard(l, [f32::NAN, 0.0, 0.0]);
    assert_eq!(lost, [0.0; 2]);
}

#[test]
fn a_fight_is_heard_exactly() {
    let room = workshop();
    let mut total = [0; 10];
    for seed in 1..=6 {
        let safe = seed % 2 == 0;
        let s = Stage::new(Some(&room), 4, seed, safe);
        let mut was = Facts::default();
        let mut last_step = 255;
        let (mut time, mut frame) = (0.0, seed);
        while time < 60.0 {
            frame += 1;
            let dt = if frame % 13 == 0 { 0.1 } else if frame % 7 == 0 { 0.05 } else { DT };
            time += dt;
            s.step(seed != 3, [0.0; 4], dt);
            let n = s.hear();
            let f = s.facts();
            if was.down > 0.0 && f.down == 0.0 {
                was = Facts::default();
            }
            let hurt = f.health < was.health && was.wave > 0;
            assert_eq!(count(&n, SHOT), f.shots - was.shots);
            assert_eq!(count(&n, SHATTER), f.broken - was.broken);
            assert_eq!(count(&n, HIT) + count(&n, SHATTER), f.hits - was.hits, "every hit is a knock or a break");
            assert_eq!(count(&n, WAVE), f.wave - was.wave);
            assert_eq!(count(&n, RELOAD), i32::from(f.reloading > 0.0 && was.reloading <= 0.0));
            assert_eq!(count(&n, BEATEN), i32::from(f.down > 0.0 && was.down == 0.0));
            if hurt {
                assert_eq!(count(&n, HURT) + count(&n, BEATEN), 1);
            }
            // A burst counts down when a figure fires, unless its gun is in a wall.
            let fired: i32 = (0..4).map(|i| i32::from(f.burst[i] == was.burst[i] - 1)).sum();
            assert!(count(&n, ENEMY_SHOT) <= fired, "{n:?}");
            // Pellets: what was in the air and what was fired is still there or was heard to end.
            let ended = was.flying + count(&n, ENEMY_SHOT) - f.flying;
            let struck = count(&n, HURT) + count(&n, BEATEN);
            assert!(count(&n, PELLET) <= ended && (count(&n, PELLET) == ended || struck > 0), "{} of {ended}", count(&n, PELLET));
            for v in &n {
                assert!(v.at.iter().all(|a| a.abs() < 700.0) && (0.6..1.3).contains(&v.pitch) && v.sound < FIRE as u8, "{v:?}");
                if v.sound >= STEP {
                    assert_ne!(v.sound, last_step, "the same step twice");
                    last_step = v.sound;
                }
            }
            for (i, t) in total.iter_mut().enumerate() {
                *t += count(&n, i as u8);
            }
            total[9] += count(&n, STEP) - count(&n, 9);
            was = f;
            // A frame in which nothing went on is silent.
            assert!(s.hear().is_empty());
        }
    }
    println!("{:?}", sounds::NAMES.iter().zip(total).collect::<Vec<_>>());
    assert!(total.iter().all(|t| *t > 0), "something never happened: {total:?}");
}

#[test]
fn pellets_that_come_and_go_between_frames() {
    let s = Stage::new(None, 1, 1, false);
    s.hear();
    let names = |n: Vec<Noise>| n.iter().map(|n| n.sound).collect::<Vec<_>>();
    s.pellet(0, [100.0, 0.0, 90.0], [560.0, 0.0, 0.0], 2.9, 5.0);
    let n = s.hear();
    assert_eq!((n.len(), n[0].sound, n[0].at), (1, ENEMY_SHOT, [100.0, 0.0, 90.0]));
    s.pellet(0, [118.0, 0.0, 90.0], [560.0, 0.0, 0.0], 2.8, 5.0);
    assert_eq!(names(s.hear()), []);
    // Into a wall: it moved. Into the player: it did not.
    s.pellet(0, [125.0, 0.0, 90.0], [560.0, 0.0, 0.0], 0.0, 5.0);
    assert_eq!(names(s.hear()), [PELLET]);
    s.pellet(1, [50.0, 0.0, 90.0], [-560.0, 1.0, 0.0], 2.9, 5.0);
    assert_eq!(names(s.hear()), [ENEMY_SHOT]);
    s.pellet(1, [50.0, 0.0, 90.0], [-560.0, 1.0, 0.0], 0.0, 0.0);
    assert_eq!(names(s.hear()), [HURT]);
    // Fired and ended within one frame.
    s.pellet(0, [60.0, 0.0, 90.0], [560.0, 3.0, 0.0], 0.0, 5.0);
    assert_eq!(names(s.hear()), [ENEMY_SHOT, PELLET]);
    s.pellet(0, [60.0, 0.0, 90.0], [560.0, 4.0, 0.0], 0.0, 0.0);
    assert_eq!(names(s.hear()), [ENEMY_SHOT, HURT]);
    // Flown out of its time.
    s.pellet(0, [60.0, 0.0, 90.0], [560.0, 5.0, 0.0], 0.01, 5.0);
    assert_eq!(names(s.hear()), [ENEMY_SHOT]);
    s.pellet(0, [70.0, 0.0, 90.0], [560.0, 5.0, 0.0], -0.02, 5.0);
    assert_eq!(names(s.hear()), []);
}

#[test]
fn steps_follow_the_way_walked() {
    let s = Stage::new(None, 0, 1, false);
    s.walk_to([0.0; 3], true);
    assert!(s.hear().is_empty());
    let mut steps = 0;
    let mut x = 0.0;
    for _ in 0..300 {
        x += 230.0 * DT;
        s.walk_to([x, 0.0, 0.0], true);
        steps += count(&s.hear(), STEP);
    }
    assert!((30..=32).contains(&steps), "{steps} steps in 10 s");
    // In the air, standing, and set down elsewhere: none.
    for i in 0..60 {
        s.walk_to([x + i as f32 * 7.0, 0.0, 0.0], false);
        assert!(s.hear().is_empty());
    }
    for i in 0..60 {
        s.walk_to([x - 5000.0 - 400.0 * i as f32, 0.0, 0.0], true);
        assert!(s.hear().is_empty());
    }
}

const HERE: Listener = Listener { at: [0.0; 3], yaw: 0.0 };
fn mine(sound: u8) -> Noise {
    Noise { sound, mine: true, at: [0.0; 3], level: 1.0, pitch: 1.0 }
}
fn at(sound: u8, x: f32) -> Noise {
    Noise { sound, mine: false, at: [x, 0.0, 0.0], level: 1.0, pitch: 1.0 }
}

#[test]
fn voices_go_to_what_matters() {
    let f = File::new(&sounds::build());
    let s = Stage::new(None, 0, 1, false);
    let playing = |o: &Order| (0..SHOTS).filter(|i| o.voice[*i].pitch > 0).count();
    // Four of a kind at most.
    let o = s.mix(&f, &[at(PELLET, 200.0); 9], HERE, false, DT);
    assert_eq!((playing(&o), o.start.count_ones()), (4, 4));
    s.sent();
    // Fill all the others with quiet things, then the loud ones still get through.
    let far: Vec<Noise> = [HIT, ENEMY_SHOT, STEP, SHATTER].iter().flat_map(|k| [at(*k, 900.0); 4]).collect();
    let o = s.mix(&f, &far, HERE, false, 0.001);
    assert_eq!(playing(&o), SHOTS);
    s.sent();
    let o = s.mix(&f, &[mine(WAVE), mine(SHOT), mine(HURT)], HERE, false, 0.001);
    assert_eq!((playing(&o), o.start.count_ones()), (SHOTS, 3));
    s.sent();
    // What nobody would hear takes no voice, even a free one.
    let quiet = Stage::new(None, 0, 1, false);
    assert_eq!(quiet.mix(&f, &[at(SHATTER, 3000.0)], HERE, false, DT).start, 0);
    // A distant step does not take a voice from a near break.
    let full = Stage::new(None, 0, 1, false);
    let near: Vec<Noise> = [HIT, ENEMY_SHOT, SHATTER, HURT].iter().flat_map(|k| [at(*k, 150.0); 4]).collect();
    full.mix(&f, &near, HERE, false, DT);
    full.sent();
    assert_eq!(full.mix(&f, &[at(STEP, 900.0)], HERE, false, 0.001).start, 0);
    assert_eq!(unsafe { snd_dropped(full.0) }, 1);
}

#[test]
fn orders_are_not_lost_and_voices_end() {
    let f = File::new(&sounds::build());
    let s = Stage::new(None, 0, 1, false);
    let o = s.mix(&f, &[mine(PELLET)], HERE, false, DT);
    let bit = o.start;
    assert_eq!(bit.count_ones(), 1);
    // The driver was busy: the start stays, however long it takes.
    for _ in 0..30 {
        assert_eq!(s.mix(&f, &[], HERE, false, DT).start, bit);
    }
    s.sent();
    let v = bit.trailing_zeros() as usize;
    let mut frames = 0;
    while s.mix(&f, &[], HERE, false, DT).voice[v].left > 0 {
        frames += 1;
    }
    let seconds = frames as f32 * DT;
    assert!((0.2..0.32).contains(&seconds), "{seconds}");
    // The background comes slowly, stays, and stops when it has faded.
    let o = s.mix(&f, &[], HERE, true, DT);
    assert_eq!(o.start, 3 << SHOTS);
    s.sent();
    let mut last = o.voice[SHOTS].left;
    for _ in 0..60 {
        let o = s.mix(&f, &[], HERE, true, DT);
        assert!(o.start == 0 && o.voice[SHOTS].left >= last && o.voice[SHOTS].left - last < 200);
        last = o.voice[SHOTS].left;
    }
    assert!(last > 1500);
    let stopped = (0..60).filter(|_| {
        let stop = s.mix(&f, &[], HERE, false, DT).stop;
        s.sent();
        stop == 3 << SHOTS
    });
    assert_eq!(stopped.count(), 1);
    // Silence stops all; what begins after it is not stopped by it.
    s.mix(&f, &[mine(WAVE)], HERE, true, DT);
    unsafe { snd_silence(s.0) };
    let o = s.mix(&f, &[], HERE, false, 0.0);
    assert!(o.start == 0 && o.stop == (1 << VOICES) - 1 && o.voice.iter().all(|v| v.left == 0 && v.right == 0));
    let o = s.mix(&f, &[mine(WAVE)], HERE, true, DT);
    assert!(o.start.count_ones() == 3 && o.start & o.stop == 0 && o.start | o.stop == (1 << VOICES) - 1);
}

/// A model of the SPU2's voices: decoding, pitch, volume, end and loop marks.
#[derive(Clone, Default)]
struct Spu {
    on: bool,
    release: f32,
    next: usize, // block
    again: usize,
    before: [i32; 2],
    samples: Vec<i16>,
    at: f32,
    set: Voice,
}
impl Spu {
    fn run(&mut self, memory: &[u8]) -> [f32; 2] {
        if !self.on {
            return [0.0; 2];
        }
        while self.samples.is_empty() || self.at >= 28.0 {
            if !self.samples.is_empty() {
                self.at -= 28.0;
            }
            if self.next == usize::MAX {
                self.on = false;
                return [0.0; 2];
            }
            let b = &memory[self.next..self.next + 16];
            if b[1] & 4 != 0 {
                self.again = self.next;
            }
            self.samples = decode_block(b, &mut self.before).to_vec();
            self.next = match b[1] & 3 {
                1 => usize::MAX,
                3 => self.again,
                _ => self.next + 16,
            };
        }
        let v = f32::from(self.samples[self.at as usize]) / 32768.0 * self.release;
        self.at += f32::from(self.set.pitch) / 4096.0;
        [v * f32::from(self.set.left) / 16384.0, v * f32::from(self.set.right) / 16384.0]
    }
}

#[test]
fn a_fight_can_be_listened_to() {
    let (file, room) = (File::new(&sounds::build()), workshop());
    let raw = sounds::build();
    let mut memory = vec![0; SPU_FIRST];
    memory.extend(&raw[word(&raw, 12) as usize..]);
    let s = Stage::new(Some(&room), 4, 7, false);
    let mut voices = vec![Spu::default(); VOICES];
    let mut out: Vec<[f32; 2]> = vec![];
    let (mut busiest, mut began, mut spent, mut longest) = (0, 0, 0.0, 0.0_f64);
    let seconds = 40;
    for frame in 0..seconds * 30 {
        s.step(true, [0.0; 4], DT);
        let f = s.facts();
        let l = Listener { at: [f.me[0], f.me[1], f.me[2] + 114.0], yaw: f.yaw };
        let start = std::time::Instant::now();
        let o = s.mix(&file, &s.hear(), l, true, DT);
        let took = start.elapsed().as_secs_f64() * 1e6;
        spent += took;
        longest = longest.max(took);
        // Now and then the driver is not ready.
        if frame % 11 != 0 {
            s.sent();
            for (i, v) in voices.iter_mut().enumerate() {
                v.set = o.voice[i];
                if o.start >> i & 1 != 0 {
                    assert!((o.voice[i].address as usize) < memory.len() && o.voice[i].address % 16 == 0);
                    *v = Spu { on: true, release: 1.0, next: o.voice[i].address as usize, set: o.voice[i], ..Default::default() };
                    began += 1;
                }
            }
        }
        busiest = busiest.max(voices[..SHOTS].iter().filter(|v| v.on).count());
        for _ in 0..1600 {
            let sum = voices.iter_mut().map(|v| v.run(&memory)).fold([0.0; 2], |a, b| [a[0] + b[0], a[1] + b[1]]);
            out.push(sum);
        }
    }
    let n = out.len() as f32;
    let clipped = out.iter().filter(|v| v[0].abs() > 1.0 || v[1].abs() > 1.0).count() as f32 / n;
    let loud = [0, 1].map(|k| (out.iter().map(|v| v[k] * v[k]).sum::<f32>() / n).sqrt());
    println!("{began} sounds began, {busiest} voices at most, {} dropped, mean loudness {loud:?}, {:.4} % too loud", unsafe { snd_dropped(s.0) }, clipped * 100.0);
    println!("on this PC {:.2} us a frame, {longest:.1} at most", spent / f64::from(seconds * 30));
    assert!(clipped < 0.001 && loud[0] > 0.02 && loud[1] > 0.02);
    assert!(voices[SHOTS].on && voices[SHOTS + 1].on, "the fire goes on");
    if let Ok(path) = std::env::var("SOUND_WAV") {
        let data: Vec<u8> = out.iter().flatten().flat_map(|v| ((v.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()).collect();
        let mut wav = b"RIFF".to_vec();
        wav.extend((36 + data.len() as u32).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend([16_u32, 1 | 2 << 16, 48000, 192_000, 4 | 16 << 16].iter().flat_map(|v| v.to_le_bytes()));
        wav.extend(b"data");
        wav.extend((data.len() as u32).to_le_bytes());
        wav.extend(data);
        std::fs::write(path, wav).unwrap();
    }
}
