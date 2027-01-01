//! The new land on the real file (`runtime/core/roam.h`, `terrain.h`): SHAPES=<file> cargo test -p corecheck --test shapeland -- --ignored --nocapture
use corecheck as _;
use std::{collections::HashMap, ffi::{c_char, CStr}};

#[repr(C)]
struct Land([u8; 0]);
extern "C" {
    fn land_store() -> u32;
    fn land_new(file: *const u8, size: u32, store: u32) -> *mut Land;
    fn land_free(t: *mut Land);
    fn land_at(t: *mut Land, feet: *const f32, yaw: f32);
    fn land_off(t: *const Land, feet: *const f32) -> u32;
    fn land_read(t: *mut Land, out: *mut u32) -> bool;
    fn land_came(t: *mut Land) -> *const c_char;
    fn land_show(t: *mut Land, why: *mut *const c_char) -> u32;
    fn land_counts(t: *const Land, out: *mut u32);
    fn land_rules(t: *mut Land, span: u32, gap: u32, turns: *const u8);
    fn land_behind(t: *const Land) -> u32;
    fn land_make(t: *mut Land, most: u32) -> u32;
    fn land_loose(t: *const Land, all: *mut u32) -> u32;
    fn land_missing(t: *const Land, out: *mut u32);
    fn land_waits(t: *const Land) -> bool;
    fn land_keys(t: *const Land, out: *mut u32, most: u32) -> u32;
    fn land_ground(t: *const Land, out: *mut f32, most: u32) -> u32;
    fn land_set(t: *const Land, which: u32, out: *mut u32, most: u32) -> u32;
    fn land_fading(t: *const Land) -> bool;
    fn land_fade_at(clock: u32, out: *mut u8) -> bool;
    fn land_room(t: *mut Land, blocks: u32);
    fn land_blocks(t: *const Land) -> u32;
    fn land_cells(t: *const Land, out: *mut u32, most: u32) -> u32;
    fn land_slice(t: *mut Land, slice: u32);
    fn land_draw(t: *mut Land, eye: *const f32, yaw: f32, pitch: f32, haze: bool, out: *mut u32) -> *const c_char;
    fn land_purse(words: u32);
    fn land_purse_full() -> u32;
    fn land_aside(batches: u32, changes: u32) -> u32;
    fn land_seen(t: *const Land, marks: *mut u8) -> u32;
    fn land_take(t: *mut Land, every: u32) -> u32;
    fn land_rests_every(n: u32);
    fn land_draws(t: *const Land, of: *mut u8);
    fn land_batch(t: *const Land, batch: u32, of: *mut u32, out: *mut f32);
}

/// A picture of the land alone: whole batches, mixed ones, cut ones, words, words set aside, left out, triangles, batches.
fn draw(t: *mut Land, feet: [f32; 3], yaw: f32, pitch: f32, haze: bool) -> [u32; 8] {
    let eye = [feet[0], feet[1], feet[2] + 112.0];
    let mut out = [0; 8];
    let why = unsafe { land_draw(t, eye.as_ptr(), yaw, pitch, haze, out.as_mut_ptr()) };
    assert!(why.is_null(), "{} ({feet:?}, yaw {yaw}, pitch {pitch}, haze {haze}: {out:?})", words(why));
    out
}

const OX: i32 = -17; // the cells that the land is counted from
const OY: i32 = 1;

fn words(p: *const c_char) -> String { if p.is_null() { String::new() } else { unsafe { CStr::from_ptr(p) }.to_string_lossy().into() } }

fn spots() -> Vec<[f32; 3]> {
    std::fs::read_to_string(std::env::var("SPOTS").expect("SPOTS names the places")).expect("the places").lines()
        .map(|l| { let n: Vec<f32> = l.split_whitespace().map(|w| w.parse().unwrap()).collect(); [n[0], n[1], n[2]] }).collect()
}

/// On 64 bytes, as the console has it.
fn file() -> (Vec<u128>, usize) {
    let data = std::fs::read(std::env::var("SHAPES").expect("SHAPES names the file")).expect("the file");
    let mut v = vec![0u128; data.len() / 16 + 1];
    unsafe { std::ptr::copy_nonoverlapping(data.as_ptr(), v.as_mut_ptr().cast(), data.len()) };
    (v, data.len())
}

/// Seconds that a read takes with the drive of docs/map.md, M4: at its slowest place, and the longer seek beyond 29 MiB.
fn takes(r: &[u32; 4]) -> f64 {
    let far = (i64::from(r[0]) - i64::from(r[3])).abs() * 2048;
    let seek = if far == 0 { 0.0 } else if far <= 29 << 20 { 0.040 } else { 0.160 };
    seek + f64::from(r[1]) * 2048.0 / 2.1e6
}

struct Loaded { reads: u32, sectors: u32, units: u32, seconds: f64 }
/// RULES: `span,gap,turns`, and more of them with `/` between: tried one after the other.
fn rules() -> Vec<(u32, u32, String)> {
    std::env::var("RULES").map_or(vec![], |v| v.split('/').map(|r| { let w: Vec<&str> = r.split(',').collect(); (w[0].parse().unwrap(), w[1].parse().unwrap(), w[2].into()) }).collect())
}

/// Reads until the place is shown; `more`: and then all around it.
fn load(t: *mut Land, feet: [f32; 3], more: bool) -> Result<Loaded, String> {
    let mut l = Loaded { reads: 0, sectors: 0, units: 0, seconds: 0.0 };
    let mut shown = more; // it is, from before
    let mut made = 0; // all of it is in memory: then its table takes some pictures more
    for _ in 0..20_000 {
        unsafe { land_at(t, feet.as_ptr(), 0.0) };
        let mut why = std::ptr::null();
        match unsafe { land_show(t, &mut why) } {
            0 => {}
            1 => shown = true,
            _ => return Err(words(why)),
        }
        if shown && !more { return Ok(l) }
        let mut r = [0u32; 4];
        if !unsafe { land_read(t, r.as_mut_ptr()) } {
            unsafe { land_at(t, feet.as_ptr(), 0.0) };
            if !unsafe { land_read(t, r.as_mut_ptr()) } {
                if !shown && made < 200 { made += 1; continue }
                let mut c = [0u32; 10];
                unsafe { land_counts(t, c.as_mut_ptr()) };
                return if shown || unsafe { land_show(t, &mut why) } == 1 { Ok(l) } else { Err(format!("nothing more to read, {} {c:?}", words(why))) };
            }
        }
        l.reads += 1; l.sectors += r[1]; l.units += r[2]; l.seconds += takes(&r);
        let bad = unsafe { land_came(t) };
        unsafe { land_make(t, 10_000) };
        if !bad.is_null() { return Err(words(bad)) }
    }
    Err("it never ends".into())
}

/// Somebody runs over the land, turns now and then, and stays where there is a place. Seconds; how many pictures the place where one is was not
/// there, the longest of these times, reads, and how often there was no room.
fn walk(v: &[u128], size: usize, spots: &HashMap<(i32, i32), [f32; 3]>, from: [f32; 3], seed: u64, store: u32, seconds: usize, rule: Option<&(u32, u32, String)>) -> (usize, usize, usize, usize, usize, usize, usize) {
    let t = unsafe { land_new(v.as_ptr().cast(), size as u32, store) };
    assert!(!t.is_null());
    if let Some(r) = rule { unsafe { land_rules(t, r.0, r.1, r.2.as_ptr()) } }
    load(t, from, false).unwrap();
    load(t, from, true).unwrap();
    let (mut lag, mut stands) = (0, 0);
    let mut dice = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1;
    let mut roll = move || { dice ^= dice << 13; dice ^= dice >> 7; dice ^= dice << 17; (dice >> 40) as f32 / (1u64 << 24) as f32 };
    let there = |p: [f32; 3]| spots.contains_key(&((p[0] / 512.0).floor() as i32, (p[1] / 512.0).floor() as i32));
    let (mut p, mut yaw) = (from, roll() * std::f32::consts::TAU);
    let (mut late, mut now, mut longest, mut reads, mut full) = (0, 0, 0, 0, 0);
    let mut busy = 0.0f64; // seconds until what is read is there and unpacked
    let mut coming = false;
    let mut drawn: Option<[Vec<[u32; 4]>; 2]> = None;
    let mut before = [0u32; 10];
    unsafe { land_counts(t, before.as_mut_ptr()) };
    // Half as fast again as the player runs; SPEED: units in a second, to see what a ride would need.
    let far: f32 = std::env::var("SPEED").map_or(344.0, |v| v.parse().unwrap()) / 30.0;
    for _ in 0..seconds * 30 {
        if roll() < 0.01 { yaw += (roll() - 0.5) * 3.0 }
        let next = [p[0] + yaw.cos() * far, p[1] + yaw.sin() * far, p[2]];
        if there(next) { p = next } else { yaw += 1.0 + roll() * 2.0 }
        unsafe { land_at(t, p.as_ptr(), yaw) };
        busy -= 1.0 / 30.0;
        if coming && busy <= 0.0 {
            assert!(unsafe { land_came(t) }.is_null());
            coming = false;
        }
        unsafe { land_make(t, 12) }; // what 1.7 ms may be enough for
        let mut r = [0u32; 4];
        if !coming && unsafe { land_read(t, r.as_mut_ptr()) } {
            let mut c = [0u32; 10];
            unsafe { land_counts(t, c.as_mut_ptr()) };
            // It is unpacked while the next one is read, so whichever takes longer counts.
            busy = takes(&r).max(f64::from(c[4].saturating_sub(before[4])) / 75_000.0 / 30.0);
            before = c;
            coming = true;
            reads += 1;
        }
        let mut c = [0u32; 10];
        unsafe { land_counts(t, c.as_mut_ptr()) };
        full += usize::from(c[7] <= 1);
        stands += c[8] as usize;
        let mut why = std::ptr::null();
        let shows = unsafe { land_show(t, &mut why) };
        assert_ne!(shows, 2, "{}", words(why));
        if WATCH.with(|w| w.get()) {
            let fading = unsafe { land_fading(t) };
            let now = [set(t, 0), if fading { set(t, 1) } else { vec![] }]; // of the place itself, and of the one before while that is to be seen
            assert!(shows == 1 || drawn.as_ref().is_none_or(|d| d[0] == now[0] && (!fading || d[1] == now[1])), "what is drawn has changed under it");
            drawn = Some(now);
        }
        lag += usize::from(unsafe { land_behind(t) } > 1);
        if unsafe { land_waits(t) } { late += 1; now += 1; longest = longest.max(now) } else { now = 0 }
        if now > 0 && now % 150 == 0 && std::env::var("TRACE").is_ok() {
            let mut m = [0u32; 8];
            unsafe { land_missing(t, m.as_mut_ptr()) };
            println!("seed {seed} late for {} s at {:?}, {} behind: missing {}, {} KiB, largest {} ({}); a piece unwanted {}, later {} KiB, free {}; list {}; {c:?} coming {coming}", now / 30, [p[0] as i32 / 512, p[1] as i32 / 512], unsafe { land_behind(t) }, m[0], m[1] >> 10, m[2], m[6], m[3] >> 10, m[4] >> 10, m[5] >> 10, m[7]);
        }
    }
    unsafe { land_free(t) };
    (seconds * 30, late, longest, reads, full, lag, stands)
}

#[test]
#[ignore = "needs the converted land"]
fn somebody_who_runs_sees_where_they_are() {
    let (v, size) = file();
    let spots: HashMap<(i32, i32), [f32; 3]> = spots().into_iter().map(|p| (((p[0] / 512.0).floor() as i32, (p[1] / 512.0).floor() as i32), p)).collect();
    let mut all: Vec<_> = spots.values().copied().collect();
    all.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let seconds: usize = std::env::var("SECONDS").map_or(180, |v| v.parse().unwrap());
    let walks: usize = std::env::var("WALKS").map_or(64, |v| v.parse().unwrap());
    let own = unsafe { land_store() } >> 10;
    let stores: Vec<u32> = std::env::var("STORES").map_or(vec![own], |v| v.split(',').map(|n| n.parse().unwrap()).collect());
    let mut tried: Vec<_> = rules().into_iter().map(Some).collect();
    if tried.is_empty() { tried.push(None) }
    for (store, rule) in stores.iter().flat_map(|&s| tried.iter().map(move |r| (s, r.as_ref()))) {
        let next = std::sync::atomic::AtomicUsize::new(0);
        let went: Vec<_> = std::thread::scope(|s| {
            let hands: Vec<_> = (0..8).map(|_| s.spawn(|| {
                let mut mine = vec![];
                loop {
                    let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    if k >= walks { return mine }
                    mine.push(walk(&v, size, &spots, all[k * 7919 % all.len()], k as u64 + 1, store << 10, seconds, rule));
                }
            })).collect();
            hands.into_iter().flat_map(|h| h.join().unwrap()).collect()
        });
        let sum = |f: fn(&(usize, usize, usize, usize, usize, usize, usize)) -> usize| went.iter().map(f).sum::<usize>() as f64;
        println!("{walks} walks of {seconds} s with {store} KiB {rule:?}: late {:.3} %, by more than a place {:.3} %, longest {:.1} s, walks with none {}, reads a second {:.1}, no room {:.3} %, stand-ins {:.1}", 100.0 * sum(|w| w.1) / sum(|w| w.0), 100.0 * sum(|w| w.5) / sum(|w| w.0), went.iter().map(|w| w.2).max().unwrap() as f64 / 30.0, went.iter().filter(|w| w.1 == 0).count(), sum(|w| w.3) / sum(|w| w.0) * 30.0, 100.0 * sum(|w| w.4) / sum(|w| w.0), sum(|w| w.6) / sum(|w| w.0));
        if store == own && rule.is_none() { assert!(sum(|w| w.5) <= sum(|w| w.0) * 2e-4 && went.iter().all(|w| w.2 <= 4 * 30), "whoever runs is too often, or too long, ahead of what is drawn") }
    }
}

fn open(s: &[Vec<f32>; 2]) -> Option<f32> { s[0].iter().flat_map(|a| s[1].iter().map(move |b| (a - b).abs())).reduce(f32::min) }

/// The widest gap between two triangles of the ground along the borders of its patches, and how many are wider than half a unit.
fn gaps(t: *const Land) -> (f32, usize, usize) {
    let wide: Vec<f32> = borders(t).into_values().collect();
    (wide.iter().copied().fold(0.0, f32::max), wide.iter().filter(|w| **w > 0.5).count(), wide.len())
}

/// How far the ground is open at each point of a line between patches that has ground on both sides.
fn borders(t: *const Land) -> HashMap<(usize, i32, i32), f32> {
    let mut v = vec![0f32; 3 * 400_000];
    let n = unsafe { land_ground(t, v.as_mut_ptr(), 400_000) } as usize;
    // For each line between patches and each point of it: the heights from this side and from that.
    // While it changes there may be two grounds, one over the other: it is open only where none of this side meets one of that.
    let mut at: HashMap<(usize, i32, i32), [Vec<f32>; 2]> = HashMap::new();
    for tri in v[..3 * n].chunks(9) {
        let c: Vec<&[f32]> = tri.chunks(3).collect();
        for (i, j, k) in [(0, 1, 2), (1, 2, 0), (2, 0, 1)] {
            for axis in 0..2 {
                let line = c[i][axis];
                if line != c[j][axis] || line % 1024.0 != 0.0 { continue }
                let side = usize::from(c[k][axis] > line);
                let (a, b) = if c[i][1 - axis] < c[j][1 - axis] { (c[i], c[j]) } else { (c[j], c[i]) };
                let (from, to) = (a[1 - axis] / 128.0, b[1 - axis] / 128.0);
                for p in from as i32..=to as i32 {
                    let z = a[2] + (b[2] - a[2]) * (p as f32 - from) / (to - from);
                    at.entry((axis, (line / 1024.0) as i32, p)).or_default()[side].push(z);
                }
            }
        }
    }
    if std::env::var("SHOW").is_ok() {
        let mut all: Vec<_> = at.iter().filter_map(|(k, s)| Some((open(s)?, *k, s[0][0], s[1][0]))).filter(|t| t.0 > 0.5).collect();
        all.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut keys = vec![0u32; 4096];
        let count = unsafe { land_keys(t, keys.as_mut_ptr(), 4096) } as usize;
        let cell = |x: i32, y: i32| keys[..count].iter().filter(|k| (**k >> 16 & 255) as i32 - 128 == x && (**k >> 24) as i32 - 128 == y).map(|k| (k >> 8 & 31, 1 << (k >> 1 & 7))).collect::<Vec<(u32, u32)>>();
        for a in all.iter().take(5) {
            let (l, o) = (a.1.1.div_euclid(4), a.1.2.div_euclid(32));
            let (p, q) = if a.1.0 == 0 { ((l - 1, o), (l, o)) } else { ((o, l - 1), (o, l)) };
            println!("   low side {:?} {:?}, high side {:?} {:?}", p, cell(p.0 + OX, p.1 + OY), q, cell(q.0 + OX, q.1 + OY));
            println!("   {:.1}: axis {} line {} at {} ({}, part {}): {:.1} {:.1}", a.0, a.1.0, a.1.1, a.1.2, a.1.2.div_euclid(32), a.1.2.rem_euclid(32), a.2, a.3)
        }
    }
    at.iter().filter_map(|(k, s)| Some((*k, open(s)?))).collect()
}

fn middle(mut v: Vec<f64>) -> [f64; 3] {
    v.sort_by(f64::total_cmp);
    [v[v.len() / 2], v[v.len() * 95 / 100], v[v.len() - 1]]
}

/// Law 57.8 too: where two patches of ground meet, neither is above the other.
#[test]
#[ignore = "needs the converted land"]
fn every_place_is_there_and_has_no_gaps() {
    let (v, size) = file();
    let spots = spots();
    let every: usize = std::env::var("EVERY").map_or(20, |v| v.parse().unwrap());
    let (mut reads, mut sectors, mut seconds, mut all, mut wide, mut bad) = (vec![], vec![], vec![], vec![], vec![], 0);
    let mut most = [0u32; 10];
    for s in spots.iter().step_by(every) {
        let t = unsafe { land_new(v.as_ptr().cast(), size as u32, land_store()) };
        assert!(!t.is_null());
        match load(t, *s, false) {
            Ok(l) => { reads.push(f64::from(l.reads)); sectors.push(f64::from(l.sectors)); seconds.push(l.seconds) }
            Err(e) => { bad += 1; println!("{s:?}: {e}") }
        }
        let g = gaps(t);
        wide.push(f64::from(g.0));
        if g.0 > 0.5 && wide.len() < 200 { println!("{s:?}: gap {} at {} of {}", g.0, g.1, g.2) }
        match load(t, *s, true) { Ok(l) => all.push(l.seconds), Err(e) => println!("around {s:?}: {e}") }
        let mut c = [0u32; 10];
        unsafe { land_counts(t, c.as_mut_ptr()) };
        for k in 0..10 { most[k] = most[k].max(c[k]) }
        unsafe { land_free(t) };
    }
    println!("{} places, {bad} not there", reads.len());
    println!("reads {:?}, sectors {:?}, seconds {:.2?}; then all around {:.2?} s; gaps {:.2?}", middle(reads), middle(sectors), middle(seconds), middle(all), middle(wide.clone()));
    println!("most: things {}, batches {}, textures {}, fitted {}, used {} KiB, thrown {}, wishes {}, full {}, stand-ins {}", most[0], most[1], most[2], most[3], most[4] >> 10, most[5], most[6], most[7], most[8]);
    assert_eq!(bad, 0);
    let widest = wide.iter().copied().fold(0.0, f64::max);
    assert!(widest <= 1.0, "the ground is open by {widest}"); // a height is a whole number
}

/// Law 57.8 while one place passes over into the next: at every picture the ground of one of the two is there without gaps, among all that is
/// drawn whole. Where only one of them has ground it is not seen from the other.
/// PAIRS: how many neighbours.
#[test]
#[ignore = "needs the converted land"]
fn the_ground_has_no_gaps_while_it_changes() {
    let (v, size) = file();
    let spots = spots();
    let by: HashMap<(i32, i32), [f32; 3]> = spots.iter().map(|s| (((s[0] / 512.0).floor() as i32, (s[1] / 512.0).floor() as i32), *s)).collect();
    let many: usize = std::env::var("PAIRS").map_or(60, |n| n.parse().unwrap());
    let pairs: Vec<_> = spots.iter().enumerate().step_by((spots.len() / many).max(1)).filter_map(|(i, a)| {
        let to = [(1, 0), (0, 1), (-1, 0), (0, -1)][i % 4];
        by.get(&((a[0] / 512.0).floor() as i32 + to.0, (a[1] / 512.0).floor() as i32 + to.1)).map(|b| (*a, *b))
    }).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let went: Vec<(usize, usize, f32)> = std::thread::scope(|s| {
        let hands: Vec<_> = (0..8).map(|_| s.spawn(|| {
            let mut mine = vec![];
            while let Some((a, b)) = pairs.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
                let t = unsafe { land_new(v.as_ptr().cast(), size as u32, 64 << 20) };
                let mut why = std::ptr::null();
                load(t, *a, false).unwrap();
                load(t, *a, true).unwrap();
                for _ in 0..200 { unsafe { land_at(t, a.as_ptr(), 0.0); land_show(t, &mut why) }; }
                load(t, *b, false).unwrap(); // which reads what is still missing, and ends when it is shown
                let mut all = vec![];
                loop {
                    all.push(borders(t));
                    if !unsafe { land_fading(t) } { break }
                    unsafe { land_at(t, b.as_ptr(), 0.0) };
                }
                let (first, last) = (&all[0], &all[all.len() - 1]);
                assert!(!first.is_empty() && !last.is_empty(), "there is no ground");
                let of = |now: &HashMap<_, f32>, place: &HashMap<_, f32>| place.keys().map(|k| now.get(k).copied().unwrap_or(f32::MAX)).fold(0.0, f32::max);
                let wide: Vec<f32> = all.iter().map(|now| of(now, first).min(of(now, last))).collect();
                if std::env::var("SHOW").is_ok() { println!("{a:?} to {b:?}: {wide:?}") }
                mine.push((all.len(), wide.iter().filter(|w| **w > 1.0).count(), wide.iter().copied().fold(0.0, f32::max)));
                unsafe { land_free(t) };
            }
            mine
        })).collect();
        hands.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    let faded = went.iter().filter(|w| w.0 > 1).count();
    let (pictures, open) = went.iter().fold((0, 0), |s, w| (s.0 + w.0, s.1 + w.1));
    let worst = went.iter().map(|w| w.2).fold(0.0, f32::max);
    println!("{} changes, {faded} of them fade: {open} of {pictures} pictures have a gap of more than a unit, the widest {worst}", went.len());
    assert!(faded * 2 > went.len());
    assert_eq!(open, 0, "of {pictures} pictures, by up to {worst}");
}

const TURNS: usize = 7;
const PICTURES: u32 = 40;

/// Law 57.1: whenever something of the place before is not whole, all that comes in its turn is, and at the last turn all that comes; it begins with
/// what was there and ends with what is there now.
#[test]
fn nothing_goes_before_what_comes_is_there() {
    let mut before = [0u8; 1 + 2 * TURNS];
    for clock in 0..200 {
        let mut now = [0u8; 1 + 2 * TURNS];
        let fades = unsafe { land_fade_at(clock, now.as_mut_ptr()) };
        let (come, go) = now[1..].split_at(TURNS);
        assert_eq!(now[0], 128);
        assert!(go.iter().zip(come).all(|(&g, &c)| g == 128 || c == 128), "{clock}: {now:?}");
        assert!(go[TURNS - 1] == 128 || come.iter().all(|&c| c == 128), "{clock}: {now:?}");
        let both = go.iter().zip(come).filter(|(g, c)| **g > 0 && **c > 0).count();
        assert!(both <= 2, "{clock}: {both} turns are drawn twice, {now:?}");
        if clock == 0 { assert!(fades && come.iter().all(|&c| c == 0) && go.iter().all(|&g| g == 128)) }
        else {
            assert!(come.iter().zip(&before[1..]).all(|(a, b)| a >= b && a - b <= 26), "{clock}: it jumps, {before:?} {now:?}");
            assert!(go.iter().zip(&before[1 + TURNS..]).all(|(a, b)| a <= b && b - a <= 26), "{clock}: it jumps, {before:?} {now:?}");
        }
        assert_eq!(fades, clock < PICTURES);
        if !fades { assert!(come.iter().all(|&c| c == 128) && go.iter().all(|&g| g == 0)) }
        before = now;
    }
}

fn set(t: *const Land, which: u32) -> Vec<[u32; 4]> {
    let mut v = vec![[0u32; 4]; 5000];
    let n = unsafe { land_set(t, which, v.as_mut_ptr().cast(), 5000) };
    assert_ne!(n, u32::MAX, "something is drawn from what is not in the store");
    v.truncate(n as usize);
    v.sort_unstable();
    v
}

/// Laws 57.2 and 57.3: what is drawn while it fades is the place before and this one, each exactly as it is alone; with less graphics memory
/// than both need, all changes at once. PAIRS: how many neighbours.
#[test]
#[ignore = "needs SHAPES and SPOTS"]
fn a_fade_has_both_places_and_nothing_else() {
    let (v, size) = file();
    let spots = spots();
    let by: HashMap<(i32, i32), [f32; 3]> = spots.iter().map(|s| (((s[0] / 512.0).floor() as i32, (s[1] / 512.0).floor() as i32), *s)).collect();
    let many: usize = std::env::var("PAIRS").map_or(200, |n| n.parse().unwrap());
    let new = |store| { let t = unsafe { land_new(v.as_ptr().cast(), size as u32, store) }; assert!(!t.is_null()); t };
    let (mut done, mut fades, mut cancelled) = (0, 0, 0);
    let mut parts = vec![];
    for (i, a) in spots.iter().enumerate().step_by((spots.len() / many).max(1)) {
        let g = ((a[0] / 512.0).floor() as i32, (a[1] / 512.0).floor() as i32);
        let to = [(1, 0), (0, 1), (-1, 0), (0, -1)][i % 4];
        let Some(b) = by.get(&(g.0 + to.0, g.1 + to.1)) else { continue };
        // Shown, and all around it is there, so that nothing stands in for anything any more.
        let calm = |t: *mut Land, p: [f32; 3]| {
            let _ = load(t, p, false); // when all of it is there already, it only takes some pictures
            load(t, p, true).unwrap();
            let mut why = std::ptr::null();
            for _ in 0..200 { unsafe { land_at(t, p.as_ptr(), 0.0); land_show(t, &mut why) }; }
            assert!(!unsafe { land_fading(t) });
        };
        let alone = |p: [f32; 3]| { let t = new(64 << 20); calm(t, p); let s = (set(t, 0), set(t, 4)); unsafe { land_free(t) }; s };
        let ((here, glass_here), (next, glass)) = (alone(*a), alone(*b));
        for room in [16384, 1200, 100] { // the last is too small for any place
            let t = new(64 << 20);
            unsafe { land_room(t, room) };
            calm(t, *a);
            assert_eq!(set(t, 0), here);
            // All of it is there already: it is shown after some pictures.
            let mut why = std::ptr::null();
            assert!((0..200).any(|_| unsafe { land_at(t, b.as_ptr(), 0.0); land_make(t, 1000); land_show(t, &mut why) == 1 }), "{g:?} {}", words(why));
            assert_eq!(set(t, 0), next, "the place itself is another when it comes after {g:?}");
            if !unsafe { land_fading(t) } {
                assert_eq!(set(t, 2), next);
                cancelled += usize::from(here != next);
                unsafe { land_free(t) };
                continue;
            }
            assert!(room > 100, "{g:?}: it fades, and its own pictures alone do not fit");
            if room > 10_000 { fades += 1 }
            assert!(unsafe { land_blocks(t) } <= room, "the pictures of both do not fit");
            // What was there, but not what is mixed with what is behind it, which never fades.
            let was: Vec<_> = set(t, 1).into_iter().filter(|x| !glass.contains(x)).collect();
            let missing: Vec<_> = here.iter().filter(|x| !was.contains(x) && !glass.contains(x)).collect();
            assert!(missing.iter().all(|x| glass_here.contains(x)), "{g:?}: of the place before something is neither kept nor fades");
            assert!(was.iter().all(|x| here.contains(x)), "{g:?}: it has what neither place has");
            parts.push((set(t, 3).len() as f64 - was.len() as f64, was.len() as f64 + next.len() as f64, missing.len()));
            // What belongs together: the ground; what stands in a cell that is merged in one of the two; else each thing by itself.
            let mut cells = vec![[0u32; 3]; 5000];
            let n = unsafe { land_cells(t, cells.as_mut_ptr().cast(), 5000) } as usize;
            let merged: std::collections::HashSet<u32> = cells[..n].iter().filter(|c| c[2] == 2).map(|c| c[1]).collect();
            let of: HashMap<u32, (u32, u32)> = cells[..n].iter().map(|c| (c[0], if c[2] == 1 { (1, 0) } else if merged.contains(&c[1]) { (2, c[1]) } else { (0, c[0]) })).collect();
            let mut groups: HashMap<(u32, u32), [Vec<[u32; 4]>; 2]> = HashMap::new();
            for (k, of_one) in [&next, &was].into_iter().enumerate() { for x in of_one { groups.entry(of[&x[0]]).or_default()[k].push(*x) } }
            for clock in 1..=PICTURES {
                unsafe { land_at(t, b.as_ptr(), 0.0) };
                let whole: std::collections::HashSet<_> = set(t, 2).into_iter().collect();
                assert!(set(t, 0).iter().all(|x| next.contains(x)));
                let all = set(t, 3);
                let twice = all.windows(2).filter(|w| w[0] == w[1]).count();
                assert!(twice == 0, "{g:?}, picture {clock}: {twice} of {} batches are drawn twice: both places have them, and they fade", all.len());
                for (what, [new, old]) in &groups {
                    let covered = new.iter().all(|x| whole.contains(x)) || old.iter().all(|x| whole.contains(x));
                    let not = |v: &Vec<[u32; 4]>| v.iter().filter(|x| !whole.contains(*x)).map(|x| format!("{:x}", x[0])).collect::<Vec<_>>();
                    assert!(covered, "{g:?}, picture {clock}: {what:?} is there in neither way: of the new {:?}, of the old {:?}", not(new), not(old));
                }
            }
            assert!(!unsafe { land_fading(t) });
            assert_eq!(set(t, 3), next);
            // And back: what went the first time is not in the way.
            calm(t, *a);
            assert_eq!((set(t, 0), set(t, 3)), (here.clone(), here.clone()));
            unsafe { land_free(t) };
        }
        done += 1;
    }
    let missing: usize = parts.iter().map(|p| p.2).sum();
    println!("{done} neighbours: {fades} fade, {cancelled} times all changed at once; {missing} batches that mix went at once");
    assert!(fades > done / 2);
}

/// Law 57.7: whatever came while a table was being made, and whatever table was given up: who stands still sees all as the place wants it.
#[test]
#[ignore = "needs SHAPES and SPOTS"]
fn who_stands_still_sees_all_as_it_is_wanted() {
    let (v, size) = file();
    let spots = spots();
    let by: HashMap<(i32, i32), [f32; 3]> = spots.iter().map(|s| (((s[0] / 512.0).floor() as i32, (s[1] / 512.0).floor() as i32), *s)).collect();
    let many: usize = std::env::var("PLACES").map_or(3000, |n| n.parse().unwrap());
    let chosen: Vec<(usize, [f32; 3])> = spots.iter().copied().enumerate().step_by((spots.len() / many).max(1)).collect();
    let stands = |t: *mut Land, p: [f32; 3]| {
        let (mut why, mut c) = (std::ptr::null(), [0u32; 10]);
        for _ in 0..200 { unsafe { land_at(t, p.as_ptr(), 0.0); land_make(t, 1000); land_show(t, &mut why) }; }
        assert!(!unsafe { land_waits(t) }, "the place itself is not shown");
        unsafe { land_counts(t, c.as_mut_ptr()) };
        c[8]
    };
    let bad = std::sync::Mutex::new(vec![]);
    std::thread::scope(|s| {
        for part in chosen.chunks(chosen.len().div_ceil(8)) {
            let (v, by, bad) = (&v, &by, &bad);
            s.spawn(move || {
                for (i, a) in part {
                    let g = ((a[0] / 512.0).floor() as i32, (a[1] / 512.0).floor() as i32);
                    let to = [(1, 0), (0, 1), (-1, 0), (0, -1)][i % 4];
                    let Some(b) = by.get(&(g.0 + to.0, g.1 + to.1)) else { continue };
                    for slice in [40, 150] {
                        let t = unsafe { land_new(v.as_ptr().cast(), size as u32, 64 << 20) };
                        assert!(!t.is_null());
                        unsafe { land_slice(t, slice) };
                        load(t, *a, false).unwrap();
                        // On to the next one and back, after some reads each: a table that is being made is given up now and then.
                        let mut dice = (*i as u64 * 2 + u64::from(slice == 40) + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
                        let mut roll = |n: u64| { dice ^= dice << 13; dice ^= dice >> 7; dice ^= dice << 17; (dice >> 20) % n };
                        let longest = [12, 45][roll(2) as usize]; // shorter and longer than a stand-in is borne (ROAM_AGAIN)
                        for k in 0..2 * roll(5) {
                            let p = if k % 2 == 0 { *b } else { *a };
                            for _ in 0..1 + roll(longest) {
                                let (mut why, mut r) = (std::ptr::null(), [0u32; 4]);
                                unsafe { land_at(t, p.as_ptr(), 0.0); land_show(t, &mut why) };
                                if unsafe { land_read(t, r.as_mut_ptr()) } { assert!(unsafe { land_came(t) }.is_null()) }
                                unsafe { land_make(t, 1000) };
                            }
                        }
                        load(t, *a, true).unwrap();
                        let n = stands(t, *a);
                        if n > 0 { bad.lock().unwrap().push((g, slice, n)) }
                        unsafe { land_free(t) };
                    }
                }
            });
        }
    });
    let bad = bad.into_inner().unwrap();
    assert!(bad.is_empty(), "{} of {} still draw a stand-in: {:?}", bad.len(), 2 * chosen.len(), &bad[..bad.len().min(8)]);
}

/// Law 57.4 for a table that is being made: it takes several pictures, and in some of them the console has no time for it. What stands in it for
/// something that was late is wanted by nobody any more once the right one has come, and is thrown out first; but the table draws from it.
#[test]
#[ignore = "needs SHAPES and SPOTS"]
fn what_a_half_made_table_draws_from_stays_in_the_store() {
    let (v, size) = file();
    let spots = spots();
    let by: HashMap<(i32, i32), [f32; 3]> = spots.iter().map(|s| (((s[0] / 512.0).floor() as i32, (s[1] / 512.0).floor() as i32), *s)).collect();
    let (mut tables, mut loose) = (0, 0);
    for (i, a) in spots.iter().enumerate().step_by((spots.len() / 300).max(1)) {
        let to = [(1, 0), (0, 1), (-1, 0), (0, -1)][i % 4];
        let Some(b) = by.get(&((a[0] / 512.0).floor() as i32 + to.0, (a[1] / 512.0).floor() as i32 + to.1)) else { continue };
        let t = unsafe { land_new(v.as_ptr().cast(), size as u32, land_store()) };
        assert!(!t.is_null());
        unsafe { land_slice(t, 40) };
        load(t, *a, false).unwrap();
        for _ in 0..200 {
            let (mut why, mut r, mut all) = (std::ptr::null(), [0u32; 4], 0);
            unsafe { land_at(t, b.as_ptr(), 0.0); land_show(t, &mut why) };
            unsafe { land_loose(t, &mut all) };
            if all > 0 {
                // Three pictures without any time for the table.
                for _ in 0..3 { unsafe { land_at(t, b.as_ptr(), 0.0) } }
                tables += 1;
                loose += unsafe { land_loose(t, &mut all) };
                break;
            }
            if unsafe { land_read(t, r.as_mut_ptr()) } { assert!(unsafe { land_came(t) }.is_null()) }
            unsafe { land_make(t, 1000) };
        }
        unsafe { land_free(t) };
    }
    println!("{tables} tables were being made with something that stands for something else; {loose} of these could be thrown out");
    assert!(tables > 20 && loose == 0, "{loose} in {tables} tables");
}

/// Law 57.4: with the store that the console has, all that is drawn is in it at each picture, also what goes.
#[test]
#[ignore = "needs SHAPES and SPOTS"]
fn what_goes_stays_in_the_store_until_it_has_gone() {
    let (v, size) = file();
    let spots = spots();
    let by: HashMap<(i32, i32), [f32; 3]> = spots.iter().map(|s| (((s[0] / 512.0).floor() as i32, (s[1] / 512.0).floor() as i32), *s)).collect();
    let seconds: usize = std::env::var("SECONDS").map_or(60, |n| n.parse().unwrap());
    std::thread::scope(|s| {
        for seed in 0..8u64 {
            let (v, by, spots) = (&v, &by, &spots);
            s.spawn(move || {
                WATCH.with(|w| w.set(true));
                walk(v, size, by, spots[seed as usize * 311 % spots.len()], seed + 1, unsafe { land_store() }, seconds, None);
            });
        }
    });
}
thread_local! { static WATCH: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }

/// 57.5 and 57.6: the chain of a picture draws each batch that is seen once, in the way of its moment, and leaves the GS as it was; and nothing of the
/// table is out of sight in every look.
#[test]
#[ignore = "needs the real file"]
fn a_picture_draws_what_is_seen_once() {
    let (v, size) = file();
    let spots = spots();
    let by: HashMap<(i32, i32), [f32; 3]> = spots.iter().map(|s| (((s[0] / 512.0).floor() as i32, (s[1] / 512.0).floor() as i32), *s)).collect();
    let many: usize = std::env::var("PAIRS").map_or(60, |n| n.parse().unwrap());
    let looks = |n: usize| (0..n).map(move |i| (i as f32 * std::f32::consts::TAU / n as f32, [0.0f32, -0.5, 0.35][i % 3]));
    unsafe { land_purse(land_purse_full() / 5 * 4) }; // 57.10: a fifth stays free at every place
    let (mut pictures, mut mixed, mut cut, mut longest, mut lost, mut aside) = (0u32, 0u32, 0u32, 0.0f64, 0u32, 0u32);
    let mut weights: Vec<(u32, u32)> = vec![];
    for (i, a) in spots.iter().enumerate().step_by((spots.len() / many).max(1)) {
        let g = ((a[0] / 512.0).floor() as i32, (a[1] / 512.0).floor() as i32);
        let to = [(1, 0), (0, 1), (-1, 0), (0, -1)][i % 4];
        let Some(b) = by.get(&(g.0 + to.0, g.1 + to.1)) else { continue };
        let t = unsafe { land_new(v.as_ptr().cast(), size as u32, 64 << 20) };
        assert!(!t.is_null());
        load(t, *a, false).unwrap();
        load(t, *a, true).unwrap();
        let mut why = std::ptr::null();
        for _ in 0..200 { unsafe { land_at(t, a.as_ptr(), 0.0); land_show(t, &mut why) }; }
        let mut look = |t, p: [f32; 3], n| for (k, (yaw, pitch)) in looks(n).enumerate() {
            let o = draw(t, p, yaw, pitch, k % 4 != 3);
            pictures += 1; mixed += o[1]; cut += o[2]; lost += o[5];
            longest = longest.max(f64::from(o[3]) / f64::from(o[4]));
            aside = aside.max(o[4]);
        };
        // All around and up and down: nothing of the table is out of sight in every one.
        let mut marks = vec![0u8; 1 << 16];
        for yaw in 0..12 { for pitch in [-1.5f32, -1.0, -0.5, 0.0, 0.5, 1.0, 1.5] {
            let _ = draw(t, *a, yaw as f32 * std::f32::consts::TAU / 12.0, pitch, true);
            unsafe { land_seen(t, marks.as_mut_ptr()) };
        } }
        let n = unsafe { land_seen(t, marks.as_mut_ptr()) } as usize;
        let never: Vec<_> = (0..n).filter(|k| marks[*k] == 0).map(|k| {
            let (mut of, mut at) = ([0u32; 4], [0.0f32; 10]);
            unsafe { land_batch(t, k as u32, of.as_mut_ptr(), at.as_mut_ptr()) };
            (of, at)
        }).collect();
        assert!(never.is_empty(), "{g:?}, standing at {a:?}: {} of {n} batches are in no look: {:?}", never.len(), &never[..never.len().min(6)]);
        look(t, *a, 6);
        assert!((0..200).any(|_| unsafe { land_at(t, b.as_ptr(), 0.0); land_make(t, 1000); land_show(t, &mut why) == 1 }), "{g:?} {}", words(why));
        let mut heavy = vec![];
        for clock in 0..=PICTURES {
            look(t, *b, if clock % 5 == 0 { 6 } else { 1 });
            heavy.push((0..12).map(|k| draw(t, *b, k as f32 * std::f32::consts::TAU / 12.0, 0.0, true)[6]).max().unwrap());
            unsafe { land_at(t, b.as_ptr(), 0.0) };
        }
        weights.push((*heavy.iter().max().unwrap(), heavy[0].max(*heavy.last().unwrap())));
        unsafe { land_free(t) };
    }
    println!("{pictures} pictures: {mixed} batches mixed, {cut} of cut triangles, {lost} left out; the longest chain has {:.0} % of the {aside} words that are set aside", longest * 100.0);
    let sorted = |of: fn(&(u32, u32)) -> u32| { let mut v: Vec<_> = weights.iter().map(of).collect(); v.sort_unstable(); [v[v.len() / 2], v[v.len() * 95 / 100], v[v.len() - 1]] };
    println!("triangles in the heaviest look, middle, 95 %, most: while it fades {:?}, of the heavier of both alone {:?}", sorted(|w| w.0), sorted(|w| w.1));
    assert!(sorted(|w| w.0)[0] * 100 <= sorted(|w| w.1)[0] * 125, "a fade costs too much");
    assert!(mixed > 0 && cut > 0 && lost == 0);
    assert!(aside <= 80_000, "{aside} words are set aside");
}

/// 57.12: of what is gone nothing is drawn, and all the rest as if nothing were gone.
#[test]
#[ignore = "needs SHAPES and SPOTS"]
fn what_is_gone_is_not_drawn_and_all_else_is() {
    let (v, size) = file();
    let spots = spots();
    let (mut without, mut with, mut left) = (vec![0u8; 1 << 16], vec![0u8; 1 << 16], 0usize);
    for a in spots.iter().step_by((spots.len() / 40).max(1)) {
        let t = unsafe { land_new(v.as_ptr().cast(), size as u32, 64 << 20) };
        load(t, *a, false).unwrap();
        for k in 0..8 {
            let look = |every| { let gone = unsafe { land_take(t, every) }; draw(t, *a, k as f32 * std::f32::consts::FRAC_PI_4, 0.0, false); gone };
            assert_eq!(look(0), 0);
            unsafe { land_draws(t, without.as_mut_ptr()) };
            assert!(look(3) > 0);
            unsafe { land_draws(t, with.as_mut_ptr()) };
            for (n, (was, is)) in without.iter().zip(&with).enumerate() {
                assert_eq!(is & 1, if is & 2 == 0 { was & 1 } else { 0 }, "{a:?}, look {k}, batch {n}: {was} before and {is} now");
                left += usize::from(was & 1 == 1 && is & 2 != 0);
            }
        }
        unsafe { land_free(t) };
    }
    assert!(left > 1000, "only {left} batches of what is gone would have been drawn");
    println!("{left} batches left out");
}

/// 57.14: what lies on a surface is brought two and a half steps of the depth nearer for each layer, whole or while it fades, and nothing else is. The reader of the
/// chain (`land_draw`) says so of every batch; here it is made sure that there are some, for a file may have none.
#[test]
#[ignore = "needs SHAPES and SPOTS"]
fn what_lies_on_a_surface_is_brought_nearer() {
    let (v, size) = file();
    let spots = spots();
    let by: HashMap<(i32, i32), [f32; 3]> = spots.iter().map(|s| (((s[0] / 512.0).floor() as i32, (s[1] / 512.0).floor() as i32), *s)).collect();
    unsafe { land_rests_every(3) };
    let (mut mixed, mut whole) = (0u32, 0u32);
    for a in spots.iter().step_by((spots.len() / 20).max(1)) {
        let Some(b) = by.get(&((a[0] / 512.0).floor() as i32 + 1, (a[1] / 512.0).floor() as i32)) else { continue };
        let t = unsafe { land_new(v.as_ptr().cast(), size as u32, 64 << 20) };
        load(t, *a, false).unwrap();
        load(t, *a, true).unwrap();
        let mut why = std::ptr::null();
        for _ in 0..200 { unsafe { land_at(t, a.as_ptr(), 0.0); land_show(t, &mut why) }; }
        assert!((0..200).any(|_| unsafe { land_at(t, b.as_ptr(), 0.0); land_make(t, 1000); land_show(t, &mut why) == 1 }), "{}", words(why));
        for clock in 0..=PICTURES {
            let o = draw(t, *b, clock as f32, 0.0, clock % 2 == 0);
            whole += o[0]; mixed += o[1];
            unsafe { land_at(t, b.as_ptr(), 0.0) };
        }
        unsafe { land_free(t) };
    }
    unsafe { land_rests_every(0) };
    assert!(whole > 10_000 && mixed > 100, "{whole} whole, {mixed} mixed");
}

/// 57.11. Somebody who leaves what the file has keeps the last place, and each picture says how many places away that is.
#[test]
#[ignore = "needs SHAPES and SPOTS"]
fn outside_of_the_file_is_counted() {
    let (v, size) = file();
    let spots = spots();
    let place = |p: &[f32; 3]| ((p[0] / 512.0).floor() as i32, (p[1] / 512.0).floor() as i32);
    // From the file itself: some places have a list although nobody gets there, and those are not among the spots.
    let word = |at: usize| unsafe { v.as_ptr().cast::<u8>().add(at).cast::<u32>().read_unaligned() };
    let has: std::collections::HashSet<(i32, i32)> = (0..word(88) as usize).map(|i| word(92) as usize + 16 * i).flat_map(|at| {
        let (b, mask) = (word(at), word(at + 8));
        (0..16).filter(move |k| mask >> k & 1 == 1).map(move |k| (b as i16 as i32 * 4 + k % 4, (b >> 16) as i16 as i32 * 4 + k / 4))
    }).collect();
    assert!(spots.iter().all(|s| has.contains(&place(s))), "a spot where the file has no list");
    let (mut rims, mut entered) = (0, 0);
    let mut open: Vec<_> = spots.iter().map(|s| (place(s), *s)).collect();
    open.sort_unstable_by_key(|(g, _)| *g);
    for (g, s) in &open {
        let ways: Vec<(i32, i32)> = [(1, 0), (0, 1), (-1, 0), (0, -1), (1, -1)].into_iter().filter(|(x, y)| !(1..=3).any(|k| has.contains(&(g.0 + k * x, g.1 + k * y)))).collect();
        if ways.is_empty() { continue }
        for (x, y) in ways {
            let t = unsafe { land_new(v.as_ptr().cast(), size as u32, 7 << 20) };
            assert!(!t.is_null());
            load(t, *s, false).unwrap();
            load(t, *s, true).unwrap(); // all around, so that it is known what the lists beside it hold
            assert_eq!(unsafe { land_off(t, s.as_ptr()) }, 0);
            for k in 1..=3 {
                let p = [s[0] + (k * x * 512) as f32, s[1] + (k * y * 512) as f32, s[2]];
                load(t, p, true).unwrap();
                assert_eq!(unsafe { land_off(t, p.as_ptr()) }, k as u32, "{k} places from {g:?} towards {:?}", (x, y));
            }
            unsafe { land_free(t) };
            // Who comes to stand there first, as from a save, has the nearest place that has a list.
            if rims % 4 == 0 {
                let k = 1 + rims / 4 % 3;
                let p = [s[0] + (k * x * 512) as f32, s[1] + (k * y * 512) as f32, s[2]];
                let t = unsafe { land_new(v.as_ptr().cast(), size as u32, 6 << 20) };
                load(t, p, false).unwrap_or_else(|e| panic!("nobody can come to stand {k} places from {g:?} towards {:?}: {e}", (x, y)));
                assert!((1..=k as u32).contains(&unsafe { land_off(t, p.as_ptr()) }));
                unsafe { land_free(t) };
                entered += 1;
            }
            rims += 1;
        }
    }
    println!("{} places have a list, {} of them can be reached; {rims} ways lead out of the file, {entered} times somebody came to stand outside", has.len(), open.len());
    assert!(rims > 50);
}

/// 57.10. One purse for all that no file bounds. Whatever is in it, nothing is written behind the chain (`land_draw` looks), what is left out is counted,
/// and nothing is taken for what is not drawn: with enough in it the picture is the same as with much more. The old land behind the new one costs nothing.
#[test]
#[ignore = "needs SHAPES and SPOTS"]
fn a_picture_leaves_out_what_its_purse_does_not_pay() {
    let (v, size) = file();
    let spots = spots();
    let a = spots[spots.len() / 3];
    let t = unsafe { land_new(v.as_ptr().cast(), size as u32, 64 << 20) };
    load(t, a, false).unwrap();
    load(t, a, true).unwrap();
    let mut why = std::ptr::null();
    for _ in 0..200 { unsafe { land_at(t, a.as_ptr(), 0.0); land_show(t, &mut why) }; }
    for k in 0..12 {
        let look = |purse: u32| { unsafe { land_purse(purse) }; draw(t, a, k as f32 * std::f32::consts::TAU / 12.0, [0.0, -0.6, 0.3][k % 3], k % 4 != 3) };
        let whole = look(200_000);
        assert_eq!(whole[5], 0);
        let mut before = 0;
        for purse in [0u32, 16, 100, 447, 448, 1_000, 3_000, 6_000, 12_000, 24_000, 48_000] {
            let o = look(purse.max(1));
            assert!(o[7] >= before && o[7] <= whole[7], "{} batches with {purse} words, {before} with fewer", o[7]);
            assert!(o[5] > 0 || (o[6], o[7], o[3]) == (whole[6], whole[7], whole[3]), "{o:?} is not {whole:?}, and nothing is said of it");
            assert!(o[4] - o[3] < whole[4] - whole[3], "the purse is not what is set aside");
            before = o[7];
        }
        assert_eq!(before, whole[7], "48,000 words are enough");
    }
    unsafe { land_purse(0); land_free(t) };
    assert_eq!(unsafe { (land_aside(6420, 191), land_aside(6420, 6420)) }, unsafe { (land_aside(0, 0), land_aside(0, 0)) });
}
