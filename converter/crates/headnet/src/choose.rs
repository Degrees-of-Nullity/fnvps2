//! The three heads that the converter has, and what was asked of each. The numbers were tried by hand on 31 December 2026, looking at the worst
//! faces; `tests/net.rs` makes the smallest again and compares it with the file.

use crate::heads::Heads;
use crate::net::Net;
use crate::search::{area2, Ground, Mesh, Rules, Shape};
use rayon::prelude::*;

/// So many people beside those of the opening.
pub const OTHERS: usize = 270;

pub struct Asked {
    pub name: &'static str,
    /// Triangles of one half of the head.
    pub half: usize,
    pub rounds: usize,
    /// Whether the mouth opens and the lids shut. Of a head that never moves the lips are one skin, with a strip over the slit between them.
    pub moves: bool,
    /// Points that are never given up: the rings of eyes and mouth, and the corners of the neck.
    pub kept: &'static [usize],
    /// How much a part of the face counts beside the others.
    pub eyes: f32,
    pub mouth: f32,
    pub nose: f32,
    pub ears: f32,
    pub top: f32,
    /// What a shut lid costs that lies deeper than the fine one: the eye would come through.
    pub lids: f32,
    /// What a unit sideways counts beside one of depth, and a normal that is off by 1.
    pub aside: f32,
    pub light: f32,
}

const FACE: &[usize] = &[506, 852, 855, 858, 467, 477, 479, 482, 473, 716, 921, 889, 358, 903, 918, 686, 366, 890, 142, 118, 111, 983, 985, 990, 991];

pub const ALL: [Asked; 3] = [
    Asked { name: "talk", half: 318, rounds: 40, moves: true, kept: FACE, eyes: 5.0, mouth: 4.0, nose: 9.0, ears: 1.0, top: 0.6, lids: 40.0, aside: 0.4, light: 0.4 },
    Asked { name: "middle", half: 202, rounds: 40, moves: true, kept: FACE, eyes: 5.0, mouth: 4.0, nose: 9.0, ears: 0.7, top: 0.3, lids: 40.0, aside: 0.4, light: 0.4 },
    Asked { name: "far", half: 95, rounds: 30, moves: false, kept: &[506, 855, 467, 477, 482, 358, 366, 890], eyes: 7.0, mouth: 12.0, nose: 9.0, ears: 0.5, top: 0.3, lids: 10.0, aside: 1.0, light: 0.3 },
];

/// Behind the lips: the lower one's rim is its top, the upper one's its lower edge.
const BEHIND: [usize; 7] = [676, 913, 922, 978, 911, 359, 357];
/// The rims of the two lips, from the middle to the corner.
const OVER: [usize; 5] = [686, 917, 918, 903, 366];
const UNDER: [usize; 5] = [716, 926, 921, 889, 890];
const CORNER: [usize; 3] = [366, 358, 890];

/// How far a point may stand off the skin, in units.
const LIFT: f32 = 0.25;

/// Lays a strip over the slit between the lips.
pub fn shut_mouth(h: &Heads, net: &mut Net) {
    let turn = |t: &[usize; 3]| area2(t.map(|i| h.uvs[i]));
    let way = net.half.iter().map(turn).sum::<f32>().signum();
    let strip = (0..4).flat_map(|k| [[OVER[k], OVER[k + 1], UNDER[k]], [OVER[k + 1], UNDER[k + 1], UNDER[k]]]).chain([CORNER]);
    net.half.extend(strip.map(|t| if turn(&t) * way < 0.0 { [t[0], t[2], t[1]] } else { t }));
}

/// Whose heads are looked at, and how: some also with the mouth open or the lids shut.
pub fn shapes(h: &Heads, moves: bool) -> Vec<Shape> {
    let mut out = vec![];
    for (n, who) in (0..h.people.len()).filter(|&i| h.people[i].opening || i % 5 == 0).enumerate() {
        let weight = if h.people[who].opening { 2.0 } else { 1.0 };
        out.push(Shape { who, mouth: 0.0, lids: 0.0, weight });
        if moves && n % 6 == 0 {
            out.push(Shape { who, mouth: 1.0, lids: 0.0, weight: weight * 1.5 });
            out.push(Shape { who, mouth: 0.0, lids: 1.0, weight: weight * 0.7 });
        }
    }
    let sum: f32 = out.iter().map(|s| s.weight).sum();
    out.iter_mut().for_each(|s| s.weight /= sum);
    out
}

pub fn rules(a: &Asked, h: &Heads, net: &Net) -> Rules {
    Rules {
        // Rows that are rolled in, behind the lids and the lips: nobody sees them.
        without: (0..h.uvs.len()).filter(|&i| net.from_eye[i] < 1 || net.from_mouth[i] < 2 || BEHIND.contains(&i)).collect(),
        aside: a.aside,
        light: a.light,
        thin: 0.0006,
        locked: a.kept.to_vec(),
        lift: LIFT,
        // Boxes in the layout of the picture, of one half. The first that has a place counts for it.
        parts: vec![
            ([0.34, 0.365], [0.45, 0.425], a.eyes),
            ([0.42, 0.54], [0.5, 0.62], a.mouth),
            ([0.42, 0.365], [0.5, 0.54], a.nose),
            ([0.27, 0.62], [0.5, 0.71], 3.0),    // the chin
            ([0.17, 0.425], [0.435, 0.62], 2.0), // the cheek
            ([0.17, 0.2], [0.5, 0.365], 1.5),    // the forehead
            ([0.0, 0.3], [0.17, 0.68], a.ears),
            ([0.0, 0.0], [0.5, 0.3], a.top),
        ],
        rest: 0.25,
        lids: ([0.355, 0.36], [0.44, 0.405], a.lids),
    }
}

/// Gives up points until few enough triangles are left; then, round after round, puts some more where it is worst and gives up others.
/// The same numbers come out whatever the processor does first. `say` hears how it goes.
pub fn look(g: &Ground, weight: Vec<f32>, half: usize, rounds: usize, say: &(dyn Fn(String) + Sync)) -> Mesh {
    let mut best = Mesh::new(g, weight);
    best.lessen(g, half);
    best.settle(g, 12);
    say(format!("{} triangles in a half, off by {:.4}", best.count(), best.total(g)));
    for round in 0..rounds {
        let tries: Vec<(f32, Mesh)> = (0..8u64).into_par_iter().map(|seed| {
            let mut state = (round as u64 * 8 + seed + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
            let mut chance = move || {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                (state >> 40) as f32 / (1u64 << 24) as f32
            };
            let mut m = best.clone();
            m.enrich(g, [2, 4, 8, 14][seed as usize % 4] * half / 200 + 1, &mut chance);
            m.settle(g, 2);
            m.lessen(g, half);
            m.settle(g, 6);
            (m.total(g), m)
        }).collect();
        let Some((cost, m)) = tries.into_iter().min_by(|a, b| a.0.total_cmp(&b.0)) else { break };
        if cost < best.total(g) { best = m }
        say(format!("round {} of {rounds}, off by {:.4}", round + 1, best.total(g)));
    }
    best
}

/// The file of one of the three heads.
pub fn make(a: &Asked, h: &Heads, say: &(dyn Fn(String) + Sync)) -> String {
    let mut net = crate::net::net(h);
    if !a.moves { shut_mouth(h, &mut net) }
    let shapes = shapes(h, a.moves);
    let g = Ground::new(h, &net, &shapes, rules(a, h, &net));
    let m = look(&g, shapes.iter().map(|s| s.weight).collect(), a.half, a.rounds, say);
    let each = m.each(&g);
    let mut order: Vec<usize> = (0..each.len()).collect();
    order.sort_by(|a, b| each[*b].total_cmp(&each[*a]));
    say(format!("from the fine skin in units (a head is about 10 high): {:.3} on average", each.iter().sum::<f32>() / each.len() as f32));
    order.iter().take(3).for_each(|&k| say(format!("  worst {:.3}: {}, mouth {}, lids {}", each[k], h.people[shapes[k].who].name, shapes[k].mouth, shapes[k].lids)));
    crate::write(h, &net, &m)
}
