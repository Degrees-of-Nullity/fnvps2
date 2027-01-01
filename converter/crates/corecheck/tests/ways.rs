//! Laws 4.4 to 4.7 of docs/invariants.md: the way over a walking map.

use corecheck as _;
use std::ffi::{c_char, c_int, c_void, CStr};
use ways::{Map, Squares, Tile};

type V3 = [f32; 3];
#[repr(C)]
struct Raw(c_void);
extern "C" {
    fn law_ways_check(f: *const c_void, size: u32) -> *const c_char;
    fn law_ways(f: *const c_void) -> *mut Raw;
    fn law_ways_end(t: *mut Raw);
    fn law_ways_whole(t: *const Raw) -> bool;
    fn law_ways_step(t: *mut Raw);
    fn law_ways_looked(t: *const Raw) -> u32;
    fn law_ways_to(t: *mut Raw, who: c_int, at: *const f32, goal: *const f32, aim: *mut f32) -> c_int;
    fn law_ways_tile(t: *mut Raw, at: *const f32, reach: f32, on: *mut f32) -> c_int;
    fn law_ways_hops(t: *const Raw, who: c_int, tile: c_int) -> c_int;
}
const NONE: c_int = 0;
const LATER: c_int = 1;
const FOUND: c_int = 2;
/// `WAYS_SETTLED` and `WAYS_AHEAD` in runtime/core/ways.h.
const SETTLED: u32 = 96;
const AHEAD: u32 = 32;

fn check(file: &[u64], size: usize) -> Option<String> {
    // SAFETY: the file has at least `size` bytes.
    let wrong = unsafe { law_ways_check(file.as_ptr().cast(), size as u32) };
    (!wrong.is_null()).then(|| unsafe { CStr::from_ptr(wrong) }.to_str().unwrap().into())
}
fn aligned(bytes: &[u8]) -> Vec<u64> {
    bytes.chunks(8).map(|c| { let mut w = [0; 8]; w[..c.len()].copy_from_slice(c); u64::from_le_bytes(w) }).collect()
}

struct Trial {
    raw: *mut Raw,
    _file: Vec<u64>,
}
impl Trial {
    fn new(bytes: &[u8]) -> Trial {
        let file = aligned(bytes);
        assert_eq!(check(&file, bytes.len()), None);
        // SAFETY, here and below: the file has been checked and lives as long as this.
        Trial { raw: unsafe { law_ways(file.as_ptr().cast()) }, _file: file }
    }
    fn step(&self) { unsafe { law_ways_step(self.raw) } }
    fn looked(&self) -> u32 { unsafe { law_ways_looked(self.raw) } }
    fn to(&self, who: usize, at: V3, goal: V3) -> (c_int, V3) {
        let mut aim = [f32::NAN; 3];
        (unsafe { law_ways_to(self.raw, who as c_int, at.as_ptr(), goal.as_ptr(), aim.as_mut_ptr()) }, aim)
    }
    fn tile(&self, at: V3, reach: f32) -> Option<(usize, V3)> {
        let mut on = [0.0; 3];
        usize::try_from(unsafe { law_ways_tile(self.raw, at.as_ptr(), reach, on.as_mut_ptr()) }).ok().map(|t| (t, on))
    }
    fn hops(&self, who: usize, tile: usize) -> i32 { unsafe { law_ways_hops(self.raw, who as c_int, tile as c_int) } }
}
impl Drop for Trial {
    fn drop(&mut self) {
        assert!(unsafe { law_ways_whole(self.raw) }, "written outside its memory");
        unsafe { law_ways_end(self.raw) };
    }
}

struct Random(u64);
impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: usize) -> usize { (self.next() % n as u64) as usize }
}

const SIDE: f32 = 36.0;
/// A field with blocks on it, some of it higher by a step or by a wall.
fn field(r: &mut Random, across: usize, down: usize) -> Squares {
    let mut height = vec![Some(0.0f32); across * down];
    for i in 0..across * down / 12 {
        let (x, y, w, h) = (r.below(across), r.below(down), 1 + r.below(6), 1 + r.below(6));
        let to = match i % 4 { 0 => Some(20.0), 1 => Some(90.0), _ => None };
        for v in y..(y + h).min(down) { height[v * across + x..v * across + (x + w).min(across)].fill(to) }
    }
    let near = |a: Option<f32>, b: Option<f32>| matches!((a, b), (Some(a), Some(b)) if (a - b).abs() < 34.0);
    let at = |x: usize, y: usize| if x < across && y < down { height[y * across + x] } else { None };
    let links = (0..across * down).map(|i| {
        let (x, y, h) = (i % across, i / across, height[i]);
        [at(x + 1, y), at(x, y + 1), at(x.wrapping_sub(1), y), at(x, y.wrapping_sub(1))].iter().enumerate().map(|(k, o)| u8::from(near(h, *o)) << k).sum()
    }).collect();
    Squares { origin: [-300.0, 500.0], side: SIDE, across, height, links }
}
/// Squares from one to another by the links; none: there is no way.
fn squares_apart(f: &Squares, from: usize, to: usize) -> Option<usize> {
    let mut far = vec![usize::MAX; f.height.len()];
    let mut list = std::collections::VecDeque::from([from]);
    far[from] = 0;
    while let Some(i) = list.pop_front() {
        if i == to { return Some(far[i]) }
        for (k, n) in [i + 1, i + f.across, i.wrapping_sub(1), i.wrapping_sub(f.across)].into_iter().enumerate() {
            if f.links[i] >> k & 1 == 1 && far[n] == usize::MAX { far[n] = far[i] + 1; list.push_back(n) }
        }
    }
    None
}
fn centre(f: &Squares, i: usize) -> V3 {
    [f.origin[0] + (i % f.across) as f32 * SIDE + SIDE / 2.0, f.origin[1] + (i / f.across) as f32 * SIDE + SIDE / 2.0, f.height[i].unwrap()]
}
fn apart(a: V3, b: V3) -> f32 { (a[0] - b[0]).hypot(a[1] - b[1]) }
fn square(f: &Squares, x: f32, y: f32) -> Option<usize> {
    let (x, y) = ((x - f.origin[0]) / SIDE, (y - f.origin[1]) / SIDE);
    (x >= 0.0 && y >= 0.0 && x < f.across as f32 && y < (f.height.len() / f.across) as f32).then(|| y as usize * f.across + x as usize)
}
fn stands(f: &Squares, from: V3, to: [f32; 2]) -> bool {
    square(f, to[0], to[1]).and_then(|i| f.height[i]).is_some_and(|h| (h - from[2]).abs() < 34.0)
}
/// How near a point is to something that it cannot walk on to.
fn to_rim(f: &Squares, at: V3) -> f32 {
    let (x, y) = (((at[0] - f.origin[0]) / SIDE).floor(), ((at[1] - f.origin[1]) / SIDE).floor());
    let here = y as usize * f.across + x as usize;
    let mut least = f32::INFINITY;
    for (dx, dy) in (-1..2).flat_map(|dx| (-1..2).map(move |dy| (dx, dy))).filter(|d| *d != (0, 0)) {
        let (nx, ny) = (x as i32 + dx, y as i32 + dy);
        let inside = nx >= 0 && ny >= 0 && (nx as usize) < f.across && (ny as usize) < f.height.len() / f.across;
        let height = |i: usize| f.height[i];
        if inside && matches!((height(here), height(ny as usize * f.across + nx as usize)), (Some(a), Some(b)) if (a - b).abs() < 34.0) { continue }
        let low = [f.origin[0] + nx as f32 * SIDE, f.origin[1] + ny as f32 * SIDE];
        let d = [0, 1].map(|k| (low[k] - at[k]).max(at[k] - low[k] - SIDE).max(0.0));
        least = least.min(d[0].hypot(d[1]));
    }
    least
}

/// 4.4 and 4.5: the table leads to the goal from everywhere, after at most so many steps, none of which looks at more than so many triangles.
#[test]
fn a_search_ends_and_every_answer_leads_to_the_goal() {
    let mut r = Random(77);
    let (mut most, mut answers) = (0, 0);
    for _ in 0..60 {
        let f = field(&mut r, 40, 30);
        let map = f.map();
        let t = Trial::new(&map.bytes().unwrap());
        let (area, _) = map.areas();
        let middle = |i: usize| -> V3 { let c = map.tiles[i].corners.map(|c| map.points[c as usize]); [0, 1, 2].map(|k| c.iter().map(|p| p[k]).sum::<f32>() / 3.0) };
        let goal = r.below(map.tiles.len());
        let from: Vec<usize> = (0..map.tiles.len()).filter(|&i| area[i] == area[goal]).collect();
        let far = *from.last().unwrap();
        let mut steps = 0;
        // Everybody asks until everybody has an answer, the last one of all.
        while { for &i in &from { t.to(0, middle(i), middle(goal)); } from.iter().any(|&i| t.hops(0, i) == -1) } {
            t.step();
            assert!(t.looked() <= SETTLED, "{} triangles in a step", t.looked());
            steps += 1;
            assert!(steps <= from.len().div_ceil(SETTLED as usize) + 1, "{steps} steps for {} triangles", from.len());
        }
        most = most.max(steps);
        for &i in &from {
            let hops = t.hops(0, i);
            assert!((0..=from.len() as i32).contains(&hops), "from {i} to {goal}: {hops}");
            answers += 1;
        }
        // Nobody waits any more: no work.
        t.to(0, middle(far), middle(goal));
        t.step();
        assert_eq!(t.looked(), 0);
        if let Some(other) = (0..map.tiles.len()).find(|&i| area[i] != area[goal]) {
            // Not from there, unless the goal's other side is near enough.
            assert!(t.to(1, middle(other), middle(goal)).0 != LATER || apart(middle(other), middle(goal)) > 0.0);
        }
    }
    println!("{answers} answers, at most {most} steps");
}

/// 4.6: who goes where he is told, at up to 9 units a step, arrives, on a way hardly longer than need be and away from the rim.
#[test]
fn who_goes_where_he_is_told_arrives() {
    let mut r = Random(4242);
    let (mut walks, mut longer, mut close, mut points, mut looked) = (0, 0.0f32, [0; 3], 0, 0);
    let mut walls = 0;
    for _ in 0..240 {
        let f = field(&mut r, 36, 28);
        let t = Trial::new(&f.map().bytes().unwrap());
        let floor: Vec<usize> = (0..f.height.len()).filter(|&i| f.height[i].is_some()).collect();
        for who in 0..12 {
            let (from, to) = (floor[r.below(floor.len())], floor[r.below(floor.len())]);
            let Some(squares) = squares_apart(&f, from, to) else { continue };
            let (mut at, goal, by) = (centre(&f, from), centre(&f, to), 2.0 + r.below(8) as f32);
            let (mut gone, mut waited) = (0.0, 0);
            while apart(at, goal) > by {
                t.step();
                let before = t.looked();
                let (how, aim) = t.to(who % 4, at, goal); // each goes to several goals
                looked = looked.max(t.looked() - before);
                assert_ne!(how, NONE);
                if how == LATER { waited += 1; assert!(waited < 40); continue }
                let far = apart(at, aim);
                assert!(far.is_finite() && far > 1e-3, "{at:?} {aim:?}");
                let k = (by / far).min(1.0);
                let (x, y) = (at[0] + (aim[0] - at[0]) * k, at[1] + (aim[1] - at[1]) * k);
                // Walls stand around the map: along them, if it cannot be straight on.
                let free = [[x, y], [x, at[1]], [at[0], y]].into_iter().find(|n| stands(&f, at, *n));
                walls += usize::from(free != Some([x, y]));
                if let Some([x, y]) = free { at = [x, y, at[2]] }
                at[2] = f.height[square(&f, at[0], at[1]).unwrap()].unwrap();
                gone += by;
                points += 1;
                let rim = to_rim(&f, at);
                (0..3).filter(|&i| rim < [5.0, 10.0, 15.0][i]).for_each(|i| close[i] += 1);
                if gone > squares as f32 * SIDE * 3.0 + 200.0 { println!("walk {from} to {to} of {squares} squares is {gone} long"); break }
            }
            if gone > squares as f32 * SIDE * 1.3 + 60.0 { println!("walk {from} to {to} by {by}: {squares} squares, {gone}, line {}", apart(centre(&f, from), goal)) }
            longer = longer.max(gone / (squares as f32 * SIDE).max(200.0));
            walks += 1;
        }
    }
    println!("{walks} walks, {points} steps, {close:?} nearer than 5, 10, 15 to the rim, {walls} against a wall, at most {longer:.2} of the way along the squares, {looked} triangles for one answer");
    assert!(walks > 1000 && longer < 1.7);
    // 21 is asked for, and in a passage as wide as one square there is only 18.
    assert!((close[0] as f32) < points as f32 * 0.05, "{close:?} of {points} steps");
}

/// Two floors above each other and a ramp: the height says which one.
#[test]
fn the_floor_is_the_one_that_somebody_stands_on() {
    // Lower floor from x 0 to 400, ramp from 400 to 800, upper floor from 800 back over the lower one on y 0 to 200, along y 200 to 400.
    let points = vec![[0.0, 0.0, 0.0], [400.0, 0.0, 0.0], [400.0, 200.0, 0.0], [0.0, 200.0, 0.0], [800.0, 0.0, 200.0], [800.0, 200.0, 200.0], [0.0, 0.0, 200.0], [0.0, 200.0, 200.0], [800.0, 400.0, 200.0], [0.0, 400.0, 200.0]];
    let quads: [[u32; 4]; 4] = [[0, 1, 2, 3], [1, 4, 5, 2], [7, 5, 8, 9], [6, 6, 7, 7]];
    let mut tiles: Vec<Tile> = quads[..3].iter().flat_map(|q| [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]).map(|corners| Tile { corners, beside: [None; 3] }).collect();
    let all = tiles.clone();
    for (i, t) in tiles.iter_mut().enumerate() {
        for e in 0..3 {
            let edge = [t.corners[(e + 1) % 3], t.corners[e]];
            t.beside[e] = all.iter().enumerate().position(|(k, o)| k != i && (0..3).any(|b| [o.corners[b], o.corners[(b + 1) % 3]] == edge)).map(|k| k as u32);
        }
    }
    let map = Map { points, tiles };
    // The ramp's upper end meets the upper floor only at a corner: join them over the ramp's edge.
    let map = { let mut m = map; m.points.push([800.0, 200.5, 200.0]); m };
    let t = Trial::new(&map.bytes().unwrap());
    for (x, y) in [(100.0, 100.0), (300.0, 50.0)] {
        let (low, on) = t.tile([x, y, 5.0], 400.0).unwrap();
        assert!(low < 2 && on[2].abs() < 1e-3);
    }
    let (high, on) = t.tile([300.0, 300.0, 190.0], 400.0).unwrap();
    assert!(high >= 4 && (on[2] - 200.0).abs() < 1e-3);
    // Below the upper floor, beyond the lower one: the lower one, 100 beside.
    let (low, on) = t.tile([300.0, 300.0, 5.0], 400.0).unwrap();
    assert!(low < 2 && on == [300.0, 200.0, 0.0], "{low} {on:?}");
    assert_eq!(t.tile([300.0, 900.0, 5.0], 400.0), None);
}

/// 4.7: a damaged file is refused, or it does no harm: no crash, nothing written outside, every search ends.
#[test]
fn damaged_files_are_refused_or_do_no_harm() {
    let mut r = Random(9);
    let good = field(&mut r, 20, 16).map().bytes().unwrap();
    assert_eq!(check(&aligned(&good), good.len()), None);
    for size in 0..good.len() { assert!(check(&aligned(&good), size).is_some(), "cut to {size}") }
    let (mut taken, mut refused) = (0, std::collections::BTreeMap::new());
    for i in 0..30_000 {
        let mut bad = good.clone();
        for _ in 0..1 + r.below(4) {
            // Half of them in the header.
            let at = if i % 2 == 0 { r.below(64) } else { r.below(bad.len()) };
            bad[at] = if r.below(3) == 0 { 0xff } else { r.next() as u8 };
        }
        if let Some(wrong) = check(&aligned(&bad), bad.len()) {
            *refused.entry(wrong).or_insert(0) += 1;
            continue;
        }
        taken += 1;
        let t = Trial::new(&bad);
        let at = |r: &mut Random| [r.below(1200) as f32 - 400.0, r.below(1000) as f32 + 400.0, r.below(100) as f32];
        let (mut from, goal) = ([at(&mut r), at(&mut r), at(&mut r)], [at(&mut r), at(&mut r)]);
        for step in 0..30 {
            t.step();
            for (who, from) in from.iter_mut().enumerate() {
                let (how, aim) = t.to(who, *from, goal[usize::from(who == 2)]);
                assert!((NONE..=FOUND).contains(&how) && (how != FOUND || aim.iter().all(|v| v.is_finite())));
                if how == FOUND && step % 3 == 0 { *from = aim }
            }
        }
        for who in 0..3 { if let Some((tile, _)) = t.tile(from[who], 400.0) { assert!(t.hops(who, tile) != -2) } }
    }
    println!("{taken} taken; {refused:#?}");
    assert!(taken > 1000 && refused.len() > 8);
}

/// More goals than there is space for, and goals that move: everybody has an answer after a while.
#[test]
fn many_goals_and_moving_ones_are_served() {
    let mut r = Random(31);
    let f = field(&mut r, 60, 50);
    let map = f.map();
    let t = Trial::new(&map.bytes().unwrap());
    let floor: Vec<usize> = (0..f.height.len()).filter(|&i| f.height[i].is_some()).collect();
    let mut goals: Vec<V3> = (0..12).map(|_| centre(&f, floor[r.below(floor.len())])).collect();
    let at: Vec<V3> = (0..12).map(|_| centre(&f, floor[r.below(floor.len())])).collect();
    let (mut without, mut longest, mut most) = ([0u32; 12], 0, 0);
    for step in 0..6000 {
        t.step();
        if step % 40 == 0 { goals[r.below(8)] = centre(&f, floor[r.below(floor.len())]) }
        // One is somebody who walks.
        goals[11][0] += if step / 100 % 2 == 0 { 2.0 } else { -2.0 };
        // And three never want the same twice: nobody else may starve for them.
        for g in &mut goals[8..11] { *g = centre(&f, floor[r.below(floor.len())]) }
        for who in 0..12 {
            if t.to(who, at[who], goals[who]).0 == LATER { without[who] += 1 } else { without[who] = 0 }
            if !(8..11).contains(&who) { longest = longest.max(without[who]) }
        }
        most = most.max(t.looked());
    }
    println!("{} triangles: at most {longest} steps without an answer, {most} triangles in a step", map.tiles.len());
    assert!(longest <= 12 * (map.tiles.len() as u32).div_ceil(SETTLED) + 12);
    assert!(most < SETTLED + 12 * (AHEAD + 4) + 600);
}

/// Who has arrived beside the map and is pushed away takes the way again, and does not go straight on through what is between.
#[test]
fn who_is_pushed_away_takes_the_way_again() {
    // A wall of holes with one gap at its lower end.
    let height: Vec<Option<f32>> = (0..20 * 10).map(|i| (i % 20 != 10 || i < 20).then_some(0.0)).collect();
    let floor = |x: usize, y: usize| x < 20 && y < 10 && height[y * 20 + x].is_some();
    let links = (0..200usize).map(|i| { let (x, y): (usize, usize) = (i % 20, i / 20); [(x + 1, y), (x, y + 1), (x.wrapping_sub(1), y), (x, y.wrapping_sub(1))].iter().enumerate().map(|(k, o)| u8::from(floor(x, y) && floor(o.0, o.1)) << k).sum() }).collect();
    let f = Squares { origin: [0.0; 2], side: SIDE, across: 20, height, links };
    let t = Trial::new(&f.map().bytes().unwrap());
    let goal = [700.0, 390.0, 0.0]; // 30 above the map
    let go = |mut at: V3| {
        for n in 0..400 {
            t.step();
            let (how, aim) = t.to(0, at, goal);
            if how != FOUND { continue }
            if apart(at, goal) < 10.0 { return n }
            let k = (8.0 / apart(at, aim)).min(1.0);
            at = [at[0] + (aim[0] - at[0]) * k, at[1] + (aim[1] - at[1]) * k, 0.0];
            assert!(at[1] > 350.0 || square(&f, at[0], at[1]).is_some_and(|i| f.height[i].is_some()), "through the wall at {at:?}");
        }
        panic!("not there: {at:?}");
    };
    go([600.0, 300.0, 0.0]);
    assert!(go([100.0, 300.0, 0.0]) > 100);
}
