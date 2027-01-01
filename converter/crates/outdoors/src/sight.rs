//! What can be seen from where on a square of the land: as the table of a room (format/room.md), but for places in one layer, whatever
//! height one is at, and with one row of places beyond each border, for whoever is there before the next piece is.

use crate::pieces::{most_sent, Pieces, Shown};
use crate::trial::Spot;
use rayon::prelude::*;
use room::cut::{by_places, Places};
use room::visible::{self, STEP};
use room::{Collision, Room};
use std::collections::HashMap;

/// So many places a side lie on the square itself.
const ACROSS: u32 = 8;
/// Height of the eyes above the feet, and of the camera that looks down from behind (runtime/play/behind.cpp).
const EYES: [f32; 2] = [114.0, 185.0];
/// So high something solid stops somebody.
const STOPS: [f32; 2] = [45.0, 100.0];
/// From one point to the next one gets so far up, and so far down.
const UP: f32 = 80.0;
const DOWN: f32 = 500.0;
/// A known floor is the one that lies so near.
const KNOWN: [f32; 2] = [96.0, 60.0];
/// Where something solid is as near as this, a step changes what one sees: there the points lie closer together.
const NARROW: f32 = 130.0;
/// What is as near as this to a place, and is seen from the one beside it, counts as seen from there too: close by, a gap between the points
/// shows many dots.
const CLOSE: f32 = 150.0;
/// The table is for any height.
const HIGH: f32 = 1e6;

pub struct Sight {
    low: [f32; 2],
    /// Side of a place.
    place: f32,
}

impl Sight {
    pub fn of(spot: &Spot) -> Sight {
        let place = (spot.high[0] - spot.low[0]) / ACROSS as f32;
        Sight { low: spot.low.map(|v| v - place), place }
    }

    const SIDE: u32 = ACROSS + 2;

    fn end(&self, i: usize) -> f32 {
        self.low[i] + self.place * Sight::SIDE as f32
    }

    fn middles(&self) -> Vec<[f32; 2]> {
        (0..Sight::SIDE * Sight::SIDE).map(|i| [i % Sight::SIDE, i / Sight::SIDE]).map(|c| std::array::from_fn(|k| self.low[k] + (c[k] as f32 + 0.5) * self.place)).collect()
    }

    /// The places that a point belongs to: on a border those on both sides.
    fn at(&self, p: &[f32; 3]) -> Places {
        let range = |i: usize| {
            let at = |v: f32| ((v - self.low[i]) / self.place).floor().clamp(0.0, Sight::SIDE as f32 - 1.0) as u32;
            at(p[i] - 0.5)..=at(p[i] + 0.5)
        };
        range(1).flat_map(|y| range(0).map(move |x| 1 << (y * Sight::SIDE + x))).fold(0, |a: Places, b: Places| a | b)
    }

    /// Where one can get to on foot, on a grid: from the floors that are `known` (the game's walking maps) on, as far as nothing solid is
    /// between two points. So nobody looks out of a house that has no door, or out of a rock.
    #[must_use]
    pub fn feet(&self, solid: &Collision, known: &[[f32; 3]]) -> Vec<[f32; 3]> {
        let inside = |p: &[f32; 3]| (0..2).all(|i| p[i] >= self.low[i] - 1.0 && p[i] <= self.end(i) + 1.0);
        let points: Vec<[f32; 3]> = visible::floors(solid, [self.low[0], self.low[1], 0.0], 0.0).into_iter().filter(inside).collect();
        let key = |p: &[f32; 3]| [0, 1].map(|i| ((p[i] - self.low[i]) / STEP).round() as i32);
        let mut at: HashMap<[i32; 2], Vec<usize>> = HashMap::new();
        for (i, p) in points.iter().enumerate() {
            at.entry(key(p)).or_default().push(i);
        }
        let around = |c: [i32; 2], n: i32| (-n..=n).flat_map(move |y| (-n..=n).map(move |x| [c[0] + x, c[1] + y]));
        let mut found = vec![false; points.len()];
        let mut next: Vec<usize> = known.iter().flat_map(|f| {
            let near = |i: &usize| (points[*i][0] - f[0]).hypot(points[*i][1] - f[1]) < KNOWN[0] && (points[*i][2] - f[2]).abs() < KNOWN[1];
            around(key(f), 2).filter_map(|c| at.get(&c)).flatten().copied().filter(near).collect::<Vec<_>>()
        }).collect();
        while let Some(i) = next.pop() {
            if std::mem::replace(&mut found[i], true) {
                continue;
            }
            let a = points[i];
            for &k in [[1, 0], [-1, 0], [0, 1], [0, -1]].iter().filter_map(|d| { let c = key(&a); at.get(&[c[0] + d[0], c[1] + d[1]]) }).flatten() {
                let b = points[k];
                let raised = |p: [f32; 3], by: f32| [p[0], p[1], p[2] + by];
                if !found[k] && (-DOWN..=UP).contains(&(b[2] - a[2])) && !STOPS.iter().any(|&h| solid.between(raised(a, h), raised(b, h))) {
                    next.push(k);
                }
            }
        }
        // A place that nobody gets to, if somebody does, is as if one could stand anywhere in it.
        let reached = points.iter().zip(&found).filter(|p| *p.1).fold(0, |s, p| s | self.at(p.0));
        let mut out: Vec<[f32; 3]> = points.iter().zip(&found).filter(|(p, f)| **f || self.at(p) & !reached != 0).map(|p| *p.0).collect();
        // The middles between four points of the grid, near walls.
        let raised = |p: &[f32; 3], x: f32, y: f32, by: f32| [p[0] + x, p[1] + y, p[2] + by];
        let half = visible::floors(solid, [self.low[0], self.low[1], 0.0], STEP / 2.0).into_iter().filter(inside).filter(|p| {
            let c = [0, 1].map(|i| ((p[i] - self.low[i]) / STEP).floor() as i32);
            let beside = [[0, 0], [1, 0], [0, 1], [1, 1]].iter().filter_map(|d| at.get(&[c[0] + d[0], c[1] + d[1]])).flatten();
            let free = |k: &usize| found[*k] && (points[*k][2] - p[2]).abs() < UP && !STOPS.iter().any(|&h| solid.between(raised(&points[*k], 0.0, 0.0, h), raised(p, 0.0, 0.0, h)));
            let narrow = || (0..8).map(|k| (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos()).any(|(s, c)| solid.between(raised(p, 0.0, 0.0, EYES[0]), raised(p, c * NARROW, s * NARROW, EYES[0])));
            beside.copied().any(|k| free(&k)) && narrow()
        });
        out.extend(half);
        out
    }

    /// The places that lie as near as `CLOSE` to a box.
    fn close(&self, low: [f32; 2], high: [f32; 2]) -> Places {
        let range = |i: usize| {
            let at = |v: f32| ((v - self.low[i]) / self.place).floor().clamp(-1.0, Sight::SIDE as f32) as i32;
            at(low[i] - CLOSE).max(0)..=at(high[i] + CLOSE).min(Sight::SIDE as i32 - 1)
        };
        range(1).flat_map(|y| range(0).map(move |x| 1 << (y * Sight::SIDE as i32 + x))).fold(0, |a: Places, b: Places| a | b)
    }

    /// All places that lie beside one of these.
    fn beside(s: Places) -> Places {
        const N: u32 = Sight::SIDE;
        let first = (0..N).fold(0, |c: Places, y| c | 1 << (y * N)); // the western column
        let last = first << (N - 1);
        let row = s | (s & !last) << 1 | (s & !first) >> 1;
        (row | row << N | row >> N) & ((1 << (N * N)) - 1)
    }

    /// Cuts the batches by who sees them, leaves out what nobody sees, and makes the table.
    pub fn cut(&self, room: &mut Room, feet: &[[f32; 3]]) {
        let solid = &room.collision;
        let over = |p: &[f32; 3], h: f32| [p[0], p[1], p[2] + h];
        let eyes: Vec<([f32; 3], Places)> = feet.iter().flat_map(|p| {
            EYES.map(|h| (over(p, h), self.at(p))).into_iter().filter(|e| e.0[2] == p[2] + EYES[0] || !solid.between(over(p, EYES[0]), e.0))
        }).collect();
        let mut seen = visible::triangles(room, &eyes);
        for (s, t) in seen.iter_mut().zip(room.vertices.chunks(3)).filter(|s| *s.0 != 0) {
            let end = |i: usize, f: fn(f32, f32) -> f32| t.iter().map(|v| v.position[i]).reduce(f).expect("three corners");
            *s |= self.close([end(0, f32::min), end(1, f32::min)], [end(0, f32::max), end(1, f32::max)]) & Sight::beside(*s);
        }
        let batches = by_places(room, &seen, &self.middles());
        room.visible = Some(visible::table(&batches, [self.low[0], self.low[1], -HIGH], [self.place, self.place, 2.0 * HIGH], [Sight::SIDE; 2]));
    }
}

/// What the table of one piece saves, and what it gets wrong.
struct Judged {
    /// Triangles sent in the heaviest look, without the table and with it.
    most: [u32; 2],
    /// The same on the average of the places: of the heaviest look from each.
    mean: [f32; 2],
    /// At places chosen by chance: how much of all that is seen around is something else with the table, and how much of the worst look at most.
    wrong: f32,
    worst: f32,
}

/// Dots of the six pictures of `visible::weigh`, and of one look within them.
const AROUND: f32 = 6.0 * 160.0 * 160.0;
const IN_LOOK: f32 = 11_300.0;
/// Where the camera is that looks from behind: so far back, to the right and up (runtime/play/behind.cpp).
const BEHIND: [f32; 3] = [104.0, 28.0, 6.0];

fn judge((room, origin): &Shown, sight: &Sight, known: &[[f32; 3]], tries: usize) -> Judged {
    let mut bare = room.clone();
    bare.visible = None;
    let solid = &room.collision;
    let mut feet = sight.feet(solid, known);
    feet.retain(|p| (0..2).all(|i| p[i] > sight.low[i] + 1.0 && p[i] < sight.end(i) - 1.0));
    let own = |p: &[f32; 3]| -> [f32; 3] { std::array::from_fn(|i| p[i] - origin[i] + if i == 2 { EYES[0] } else { 0.0 }) };
    let loads: Vec<[u32; 2]> = feet.par_iter().step_by(5).map(|p| [&bare, room].map(|r| most_sent(r, own(p), *origin, 16).0)).collect();
    let mut dice = 88_172_645_463_325_252u64;
    let mut chance = || {
        dice ^= dice << 13;
        dice ^= dice >> 7;
        dice ^= dice << 17;
        (dice >> 40) as f32 / (1u64 << 24) as f32
    };
    let mut eyes = vec![];
    while eyes.len() < tries && !feet.is_empty() {
        let p = feet[(chance() * feet.len() as f32) as usize % feet.len()];
        let head = [p[0] + (chance() - 0.5) * STEP, p[1] + (chance() - 0.5) * STEP, p[2] + EYES[0]];
        let (yaw, pitch) = (chance() * std::f32::consts::TAU, chance() - 0.75);
        let ((sy, cy), (sp, cp)) = (yaw.sin_cos(), pitch.sin_cos());
        let [back, right, up] = BEHIND;
        let behind = [head[0] - cy * cp * back + sy * right, head[1] - sy * cp * back - cy * right, head[2] - sp * back + up];
        let eye = if eyes.len() % 2 == 0 { head } else { behind };
        if !solid.between([p[0], p[1], p[2] + EYES[0]], head) && !solid.between(head, eye) {
            eyes.push(eye);
        }
    }
    let wrong: Vec<f32> = eyes.par_iter().map(|e| {
        let Some(set) = room.visible.as_ref().and_then(|v| v.at(*e)) else { return 0.0 };
        let seen = visible::weigh(room, std::array::from_fn(|i| e[i] - origin[i]));
        seen.iter().enumerate().filter(|(i, _)| set[i / 8] >> (i % 8) & 1 == 0).map(|s| *s.1 as f32).sum()
    }).collect();
    let many = loads.len().max(1) as f32;
    Judged {
        most: [0, 1].map(|k| loads.iter().map(|l| l[k]).max().unwrap_or(0)),
        mean: [0, 1].map(|k| loads.iter().map(|l| l[k] as f32).sum::<f32>() / many),
        wrong: wrong.iter().sum::<f32>() / wrong.len().max(1) as f32 / AROUND,
        worst: wrong.iter().copied().fold(0.0, f32::max) / IN_LOOK,
    }
}

/// Says of the pieces of a file what their tables save and what they get wrong: of every `each`-th. `known`: places of the walking maps.
pub fn report(land: &Pieces, known: &[[f32; 3]], each: usize, tries: usize) {
    let mut all = vec![];
    println!("square      triangles batches | heaviest look, without and with | mean, without and with | wrong dots: of all, of the worst look");
    for (q, piece) in land.all.iter().step_by(each) {
        let low = [land.low[0] + q.0 as f32 * land.side, land.low[1] + q.1 as f32 * land.side];
        let sight = Sight { low: low.map(|v| v - land.side / ACROSS as f32), place: land.side / ACROSS as f32 };
        let here: Vec<[f32; 3]> = known.iter().filter(|p| (0..2).all(|i| p[i] > sight.low[i] && p[i] < sight.end(i))).copied().collect();
        let j = judge(piece, &sight, &here, tries);
        println!("{q:3?} {:6} {:5} | {:6} {:6} | {:6.0} {:6.0} | {:.4}% {:.3}%", piece.0.triangles(), piece.0.batches.len(), j.most[0], j.most[1], j.mean[0], j.mean[1], 100.0 * j.wrong, 100.0 * j.worst);
        all.push(j);
    }
    let n = all.len().max(1) as f32;
    let sum = |f: &dyn Fn(&Judged) -> f32| all.iter().map(f).sum::<f32>();
    println!("{} pieces: the heaviest look sends {:.3} of what it would, the mean {:.3}; heaviest of all {}; wrong dots {:.4}% of all, worst look {:.3}%", all.len(), sum(&|j| j.most[1] as f32) / sum(&|j| j.most[0] as f32),
        sum(&|j| j.mean[1]) / sum(&|j| j.mean[0]), all.iter().map(|j| j.most[1]).max().unwrap_or(0), 100.0 * sum(&|j| j.wrong) / n, 100.0 * all.iter().map(|j| j.worst).fold(0.0, f32::max));
}

#[cfg(test)]
mod tests {
    use super::*;
    use room::{Alpha, Indexed, Mesh, Point};

    type Quad = [[f32; 3]; 4];

    fn halves(q: &Quad) -> [[[f32; 3]; 3]; 2] {
        [[q[0], q[1], q[2]], [q[0], q[2], q[3]]]
    }

    fn board(a: [f32; 2], b: [f32; 2], high: f32) -> Quad {
        [[a[0], a[1], 0.0], [b[0], b[1], 0.0], [b[0], b[1], high], [a[0], a[1], high]]
    }

    /// A wall over the ground, 300 high, from one point to another.
    fn wall(a: [f32; 2], b: [f32; 2]) -> Quad {
        board(a, b, 300.0)
    }

    /// A room of these, each with a picture of its own.
    fn made(quads: &[Quad]) -> Room {
        let textures = vec![Indexed { width: 8, height: 8, palette: vec![], indices: vec![], alpha: Alpha::Opaque }; quads.len()];
        let meshes: Vec<Mesh> = quads.iter().enumerate().map(|(texture, q)| {
            let points = q.iter().map(|p| Point { position: *p, normal: [0.0; 3], uv: [0.0; 2], color: [1.0; 3] }).collect();
            Mesh { texture, points, triangles: vec![[0, 1, 2], [0, 2, 3]] }
        }).collect();
        Room::build([0.0; 3], 0.0, textures, &meshes, solid(quads))
    }

    fn sees(room: &Room, at: [f32; 2], texture: usize) -> bool {
        let set = room.visible.as_ref().unwrap().at([at[0], at[1], 77.0]).unwrap();
        room.batches.iter().enumerate().any(|(i, b)| b.texture as usize == texture && set[i / 8] >> (i % 8) & 1 == 1)
    }

    /// A field with a house in the middle, 400 wide, that has no door, and a floor in it.
    fn field() -> (Vec<Quad>, Sight) {
        let (l, h) = (-1400.0, 1400.0);
        let ground = [[l, l, 0.0], [h, l, 0.0], [h, h, 0.0], [l, h, 0.0]];
        let c = [[-200.0, -200.0], [200.0, -200.0], [200.0, 200.0], [-200.0, 200.0]];
        let roof = c.map(|c| [c[0], c[1], 300.0]);
        let quads = std::iter::once(ground).chain((0..4).map(|i| wall(c[i], c[(i + 1) % 4]))).chain([roof]).collect();
        (quads, Sight { low: [-1280.0; 2], place: 256.0 })
    }

    fn solid(quads: &[Quad]) -> Collision {
        Collision::build(&quads.iter().flat_map(halves).collect::<Vec<_>>()).unwrap()
    }

    /// Nobody gets into a house without a door or onto its roof; near its walls the points lie closer together.
    #[test]
    fn one_can_stand_where_one_can_walk_to() {
        let (quads, sight) = field();
        let feet = sight.feet(&solid(&quads), &[[1000.0, 1000.0, 5.0]]);
        let inside = |p: &[f32; 3], by: f32| p[0].abs() < 200.0 + by && p[1].abs() < 200.0 + by;
        assert!(!feet.iter().any(|p| inside(p, 0.0)), "somebody is in the house");
        assert_eq!(feet.iter().fold(0, |s, p| s | sight.at(p)).count_ones(), 100, "every place has a point");
        let half = |p: &[f32; 3]| (p[0] / STEP).fract() != 0.0;
        assert!(feet.iter().any(|p| half(p) && inside(p, NARROW)) && !feet.iter().any(|p| half(p) && !inside(p, NARROW + 1.0)));
        // Nobody knows of a floor: then one may be anywhere.
        assert!(sight.feet(&solid(&quads), &[]).iter().any(|p| inside(p, 0.0)));
    }

    #[test]
    fn places_beside_each_other() {
        let at = |x: u32, y: u32| -> Places { 1 << (y * Sight::SIDE + x) };
        assert_eq!(Sight::beside(at(0, 0)), at(0, 0) | at(1, 0) | at(0, 1) | at(1, 1));
        assert_eq!(Sight::beside(at(9, 9)).count_ones(), 4);
        assert_eq!(Sight::beside(at(9, 4)).count_ones(), 6);
        assert_eq!(Sight::beside(at(4, 4)).count_ones(), 9);
        let (_, sight) = field(); // its places begin at -1280 and are 256 wide
        assert_eq!(sight.close([-1200.0, -1200.0], [-1150.0, -1150.0]), at(0, 0) | at(0, 1) | at(1, 0) | at(1, 1));
        assert_eq!(sight.close([-9000.0, 0.0], [-8000.0, 1.0]), 0);
        assert_eq!(sight.close([-5000.0; 2], [5000.0; 2]).count_ones(), 100);
    }

    /// Two boards, one on each side of the house: from the west the eastern one is not sent, and from beside the house both are.
    #[test]
    fn what_the_house_hides_is_not_sent() {
        let (mut quads, sight) = field();
        quads.extend([wall([-300.0, -40.0], [-300.0, 40.0]), wall([300.0, -40.0], [300.0, 40.0]), wall([-50.0, 0.0], [50.0, 0.0])]);
        let mut room = made(&quads);
        let feet = sight.feet(&room.collision, &[[1000.0, 1000.0, 5.0]]);
        sight.cut(&mut room, &feet);
        let sees = |at, texture| sees(&room, at, texture);
        let (west, east) = (6, 7);
        assert!(sees([-900.0, 0.0], west) && !sees([-900.0, 0.0], east));
        assert!(sees([900.0, 0.0], east) && !sees([900.0, 0.0], west));
        assert!(sees([0.0, 1000.0], west) && sees([0.0, 1000.0], east));
        assert!(!room.batches.iter().any(|b| b.texture == 8), "what is in the house is in nobody's sight");
    }

    /// A yard without a gate, its walls higher than a head and lower than the camera behind: what lies in it is seen by the camera only.
    #[test]
    fn the_camera_behind_looks_over_a_wall() {
        let (mut quads, sight) = field();
        let c = [[600.0, 600.0], [900.0, 600.0], [900.0, 900.0], [600.0, 900.0]];
        quads.extend((0..4).map(|i| board(c[i], c[(i + 1) % 4], 150.0)));
        quads.push(board([700.0, 750.0], [800.0, 750.0], 40.0));
        let mut room = made(&quads);
        let feet = sight.feet(&room.collision, &[[-1000.0, -1000.0, 5.0]]);
        assert!(!feet.iter().any(|p| (0..2).all(|i| p[i] > 600.0 && p[i] < 900.0)), "somebody is in the yard");
        sight.cut(&mut room, &feet);
        assert!(sees(&room, [550.0, 550.0], quads.len() - 1) && !sees(&room, [-1000.0, -1000.0], quads.len() - 1));
    }

    /// A board just south of a long wall: north of it nobody sees it, but the place there is so near that it counts as seen.
    #[test]
    fn what_is_near_and_seen_next_door_is_sent() {
        let (_, sight) = field();
        let ground = [[-1400.0, -1400.0, 0.0], [1400.0, -1400.0, 0.0], [1400.0, 1400.0, 0.0], [-1400.0, 1400.0, 0.0]];
        let mut room = made(&[ground, wall([-1400.0, 768.0], [1400.0, 768.0]), board([20.0, 760.0], [60.0, 760.0], 40.0)]);
        let feet = sight.feet(&room.collision, &[[0.0, 0.0, 5.0], [0.0, 1000.0, 5.0]]);
        sight.cut(&mut room, &feet);
        assert_eq!([600.0, 900.0, 1100.0].map(|y| sees(&room, [30.0, y], 2)), [true, true, false]);
    }

    /// Whoever has just left a square still has its table: one row of places lies beyond each border.
    #[test]
    fn places_go_on_beyond_the_border() {
        let sight = Sight::of(&Spot { low: [0.0, 2048.0], high: [2048.0, 4096.0] });
        assert_eq!((sight.low, sight.place, [sight.end(0), sight.end(1)]), ([-256.0, 1792.0], 256.0, [2304.0, 4352.0]));
    }
}
