//! Which whole things are there on one side of an exchange and not on the other: trees, bushes, posts, houses, rocks. A count of dots does
//! not tell a tree that comes out of nothing from a wall whose edge moves.

use crate::pieces::{self, crossings, look, save, Cut, Land, Pieces, There};
use crate::trial::Spot;
use rayon::prelude::*;
use room::preview::{self, Camera, HEIGHT, WIDTH};
use room::{Alpha, Batch, Collision, Indexed, Mesh, Room, Vertex};
use std::collections::{BTreeMap, HashMap};
use std::error::Error;
use std::fmt::Write as _;
use std::path::Path;

/// One look all around, in so many pictures.
const LOOKS: usize = 5;
/// Things nearer than this count however small they look, others from `DOTS` dots on.
pub const NEAR: f32 = 3000.0;
pub const DOTS: u32 = 24;
/// Smaller than this nobody sees anything.
const SPECK: u32 = 6;
/// Law 10.14: what is nearer than this and is a whole thing on one side only has so many dots at a border at most, in the mean.
const LAW: (f32, usize) = (2000.0, 1000);
/// From here on it is the land that is seen, not things.
const FAR: f32 = 4096.0;

/// What is seen of one thing from one place: dots of its leaves and of the rest, and how far away.
#[derive(Clone, Copy, Default, Debug)]
pub struct Seen {
    pub leaves: u32,
    pub rest: u32,
    pub far: f32,
    /// Dots from the left and from the top, in the look with the most of them, and which look.
    pub at: ([usize; 4], usize),
    most: u32,
    pub card: bool,
    /// Dots in which the other piece has something else at the same distance.
    pub instead: u32,
}

impl Seen {
    pub fn dots(&self) -> u32 {
        self.leaves + self.rest
    }
}

/// A piece in which every mesh has a colour of its own.
pub struct Marked {
    room: Room,
    /// The thing of each mesh, whether it is leaves, and whether it is a card.
    whose: Vec<(u32, bool, bool)>,
}

impl Marked {
    pub(crate) fn new(land: &Land, spot: &Spot, rough: pieces::Rough, paths: &HashMap<u32, &str>) -> Marked {
        let (meshes, whose) = land.meshes(spot, rough);
        let mut known: HashMap<usize, u32> = HashMap::new();
        let mut room = Room::build([0.0; 3], 0.0, vec![], &[], Collision::build(&[]).expect("no solids are always right"));
        let mut kept = vec![];
        for (Mesh { texture, points, triangles }, (id, there)) in meshes.iter().zip(whose) {
            let picture = land.pictures.at(*texture);
            if picture.alpha > Alpha::Cutout {
                continue; // glass covers nothing
            }
            let n = *known.entry(*texture).or_insert_with(|| {
                let mut own: Indexed = picture.image.index(picture.alpha);
                own.palette.iter_mut().for_each(|c| *c = [255, 255, 255, c[3]]);
                room.textures.push(own);
                room.textures.len() as u32 - 1
            });
            let mark = kept.len() + 1;
            assert!(mark < 1 << 15, "more meshes than colours");
            // The preview keeps five bits of each colour.
            let color = [mark >> 10 & 31, mark >> 5 & 31, mark & 31].map(|v| ((v * 8 + 4) as f32 * 128.0 / 255.0).round() as u8);
            let first = room.vertices.len() as u32;
            room.vertices.extend(triangles.iter().flatten().map(|&i| &points[i as usize]).map(|p| Vertex { position: p.position, uv: p.uv, color: [color[0], color[1], color[2], 128] }));
            room.batches.push(Batch { texture: n, first, count: room.vertices.len() as u32 - first, min: [0.0; 3], max: [0.0; 3] });
            kept.push((id, picture.alpha == Alpha::Cutout && paths.get(&id).is_some_and(|p| crate::cost::is_plant(p)), there == There::Card));
        }
        // What the triangles go to: by kind, nearer than 700, 2,048, 4,096, 10,000 units and beyond.
        let mut sums: BTreeMap<String, [usize; 5]> = BTreeMap::new();
        let first = kept.iter().position(|w| w.0 != 0).unwrap_or(0);
        for (n, (b, w)) in room.batches.iter().zip(&kept).enumerate() {
            let v = &room.vertices[b.first as usize..][..b.count as usize];
            let what = if w.0 == 0 { if n < first { "ground".into() } else { "far land".into() } } else if w.2 { "card".into() } else { format!("{:?}{}", paths.get(&w.0).map_or(Kind::Other, |p| kind(p)), if w.1 { " leaves" } else { "" }) };
            let sum = sums.entry(what).or_default();
            for t in v.chunks(3) {
                let far = spot.gap([t[0].position[0], t[0].position[1]], [t[0].position[0], t[0].position[1]]);
                sum[[700.0, 2048.0, 4096.0, 10_000.0].iter().position(|r| far < *r).unwrap_or(4)] += 1;
            }
        }
        println!("  square at {:.0},{:.0} has {sums:?}", spot.low[0], spot.low[1]);
        Marked { room, whose: kept }
    }

    /// The thing, and how far away it is, in each dot of one look.
    fn look(&self, eye: [f32; 3], look: usize) -> Vec<Option<(u32, bool, bool, f32)>> {
        let (colors, depth, _) = preview::draw_deep(&self.room, &Camera { eye, yaw: yaw(look), pitch: 0.0 });
        colors.chunks(3).zip(depth).map(|(c, d)| {
            let mark = usize::from(c[0] >> 3) << 10 | usize::from(c[1] >> 3) << 5 | usize::from(c[2] >> 3);
            mark.checked_sub(1).and_then(|m| self.whose.get(m)).map(|w| (w.0, w.1, w.2, 1.0 / d.max(1e-9)))
        }).collect()
    }
}

/// What is seen of each thing from one place with two pieces, all around.
pub fn seen(pieces: [&Marked; 2], eye: [f32; 3]) -> BTreeMap<u32, [Seen; 2]> {
    let mut out: BTreeMap<u32, [Seen; 2]> = BTreeMap::new();
    for look in 0..LOOKS {
        let dots = pieces.map(|p| p.look(eye, look));
        for side in 0..2 {
            let mut here: BTreeMap<u32, (u32, [usize; 4])> = BTreeMap::new();
            for (i, dot) in dots[side].iter().enumerate() {
                let Some((id, leaves, card, far)) = dot.filter(|d| d.0 != 0) else { continue };
                let (s, h) = (&mut out.entry(id).or_default()[side], here.entry(id).or_insert((0, [WIDTH, HEIGHT, 0, 0])));
                *if leaves { &mut s.leaves } else { &mut s.rest } += 1;
                s.card |= card;
                s.far += far;
                // Something else at the same place: the land from far away, or a thing that this one leans on.
                s.instead += u32::from(dots[1 - side][i].is_some_and(|o| o.0 != id && (o.3 / far - 1.0).abs() < 0.15));
                let (x, y) = (i % WIDTH, i / WIDTH);
                *h = (h.0 + 1, [h.1[0].min(x), h.1[1].min(y), h.1[2].max(x), h.1[3].max(y)]);
            }
            for (id, (n, at)) in here {
                let s = &mut out.get_mut(&id).expect("just put there")[side];
                if n > s.most {
                    (s.most, s.at) = (n, (at, look));
                }
            }
        }
    }
    out.values_mut().flatten().filter(|s| s.dots() > 0).for_each(|s| s.far /= s.dots() as f32);
    out
}

/// Dots in which the land far away has another shape on the other side, and all dots.
fn moved(pieces: [&Marked; 2], eye: [f32; 3]) -> usize {
    (0..LOOKS).map(|look| {
        let [a, b] = pieces.map(|p| p.look(eye, look));
        let far = |d: &Option<(u32, bool, bool, f32)>| d.map_or(f32::MAX, |d| d.3);
        a.iter().zip(&b).filter(|(a, b)| { let (a, b) = (far(a), far(b)); a.min(b) > FAR && a.max(b) > a.min(b) * 1.15 }).count()
    }).sum()
}

pub fn yaw(look: usize) -> f32 {
    look as f32 * std::f32::consts::TAU / LOOKS as f32
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Tree,
    Bush,
    Post,
    House,
    Rock,
    Other,
}

pub fn kind(path: &str) -> Kind {
    let has = |words: &[&str]| words.iter().any(|w| path.contains(w));
    if has(&["\\trees\\", ".spt", "joshua"]) { Kind::Tree }
    else if crate::cost::is_plant(path) { Kind::Bush }
    else if has(&["utilitypole", "fence", "sign", "post", "pole", "light", "antenna", "tower", "windmill"]) { Kind::Post }
    else if has(&["rock", "cliff", "boulder"]) { Kind::Rock }
    else if has(&["architecture", "house", "building", "shack", "trailer"]) { Kind::House }
    else { Kind::Other }
}

/// How a thing differs from one side to the other.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Change {
    /// It is there on one side only, and nothing is in its place on the other.
    Gone,
    /// The same, but there the land as it looks from far away has it.
    Distant,
    /// The stem is there on both, the leaves on one only.
    Bare,
    /// A card on one side.
    Flat,
    /// Less than half of it is left.
    Half,
}

pub fn change(a: &Seen, b: &Seen) -> Option<Change> {
    let large = a.dots().max(b.dots());
    let far = if a.dots() > b.dots() { a.far } else { b.far };
    if large < SPECK || !(far < NEAR || large >= DOTS) {
        return None;
    }
    let less = |a: u32, b: u32, times: u32| a.min(b) * times < a.max(b);
    let there = if a.dots() > b.dots() { a } else { b };
    if less(a.dots(), b.dots(), 10) { Some(if there.instead * 2 > there.dots() { Change::Distant } else { Change::Gone }) }
    else if a.leaves.max(b.leaves) >= SPECK && a.leaves.max(b.leaves) * 3 > large && less(a.leaves, b.leaves, 10) { Some(Change::Bare) }
    else if a.card != b.card { Some(Change::Flat) }
    else if less(a.dots(), b.dots(), 2) { Some(Change::Half) }
    else { None }
}

/// One thing at one border.
struct Found {
    border: usize,
    id: u32,
    change: Change,
    sides: [Seen; 2],
}

impl Found {
    fn dots(&self) -> u32 {
        self.sides[0].dots().max(self.sides[1].dots())
    }
    fn far(&self) -> f32 {
        self.sides[usize::from(self.sides[1].dots() > self.sides[0].dots())].far
    }
}

/// All borders with their middle nearer to one of `ways` than `within`: a table, and the ten worst with a picture before and after.
/// `spent`: what the pieces may spend, a line for each; if there is no such file it is found out, slowly, and written.
pub fn things(land: &Land, cut: &Cut, ways: &[[[f32; 2]; 2]], within: f32, spent: &Path, table: &Path, picture: &Path) -> Result<(), Box<dyn Error>> {
    let near = |p: [f32; 2]| ways.iter().any(|&[a, b]| {
        let (d, q) = ([b[0] - a[0], b[1] - a[1]], [p[0] - a[0], p[1] - a[1]]);
        let part = ((q[0] * d[0] + q[1] * d[1]) / (d[0] * d[0] + d[1] * d[1]).max(1.0)).clamp(0.0, 1.0);
        (q[0] - d[0] * part).hypot(q[1] - d[1] * part) < within
    });
    let (wanted, _) = cut.plan(land)?;
    let wanted: Vec<usize> = wanted.into_iter().filter(|&i| { let s = cut.spot(i); let m = s.middle(); let h = cut.side / 2.0; near(m) || [[h, 0.0], [-h, 0.0], [0.0, h], [0.0, -h]].iter().any(|d| near([m[0] + d[0], m[1] + d[1]])) }).collect();
    let known: HashMap<usize, (u32, usize)> = std::fs::read_to_string(spent).unwrap_or_default().lines().filter_map(|l| { let mut v = l.split(','); Some((v.next()?.parse().ok()?, (v.next()?.parse().ok()?, v.next()?.parse().ok()?))) }).collect();
    let paths: HashMap<u32, &str> = land.world.cells.values().flat_map(|c| &c.items).map(|i| (i.id, land.world.models[i.model].as_str())).collect();
    let made: Vec<(usize, pieces::Piece, Marked)> = wanted.par_iter().with_max_len(1).map(|&i| {
        let spot = cut.spot(i);
        let p = known.get(&i).map_or_else(|| land.piece(&spot), |&s| land.quick(&spot, s)).map_err(|e| format!("square {i}: {e}"))?;
        if !known.contains_key(&i) {
            let mut file = std::fs::OpenOptions::new().append(true).create(true).open(spent).map_err(|e| e.to_string())?;
            std::io::Write::write_all(&mut file, format!("{i},{},{}\n", p.spent.0, p.spent.1).as_bytes()).map_err(|e| e.to_string())?;
        }
        let m = Marked::new(land, &spot, p.rough, &paths);
        eprintln!("square {i} in {:.1} s", p.seconds);
        Ok((i, p, m))
    }).collect::<Result<_, String>>()?;
    let across = cut.across();
    let square = |i: usize| ((i % across) as i32, (i / across) as i32);
    let mut most = (0, 0, 0);
    let mut marked = HashMap::new();
    let mut all = BTreeMap::new();
    for (i, p, m) in made {
        let (x, y) = square(i);
        let bytes = p.room.write().len();
        most = (most.0.max(bytes), most.1.max(p.sent.0), most.2.max(p.textures));
        println!("piece {x},{y}: {} KiB, {} triangles, sends {}, {:?}", bytes / 1024, p.room.triangles(), p.sent.0, p.rough);
        marked.insert((x, y), m);
        all.insert((x, y), (p.room, p.origin));
    }
    println!("{} pieces: at most {} KiB, {} triangles sent, {} KiB of textures", all.len(), most.0 / 1024, most.1, most.2 / 1024);
    let shown = Pieces { low: cut.low(), side: cut.side, all };
    let borders: Vec<_> = crossings(&shown).into_iter().filter(|(_, _, at, way)| way[0] + way[1] > 0.0 && near([at[0], at[1]])).collect();
    let of = |at: &[f32; 3], way: &[f32; 2], side: f32| (((at[0] + way[0] * side - shown.low[0]) / shown.side).floor() as i32, ((at[1] + way[1] * side - shown.low[1]) / shown.side).floor() as i32);
    let mut found: Vec<Found> = borders.par_iter().enumerate().flat_map_iter(|(n, (_, _, at, way))| {
        seen([-9.0, 9.0].map(|side| &marked[&of(at, way, side)]), *at).into_iter().filter_map(move |(id, sides)| {
            Some(Found { border: n, id, change: change(&sides[0], &sides[1])?, sides })
        }).collect::<Vec<_>>()
    }).collect();
    let moves: Vec<usize> = borders.par_iter().map(|(_, _, at, way)| moved([-9.0, 9.0].map(|side| &marked[&of(at, way, side)]), *at)).collect();
    println!("far land: {} dots of {} have another shape at a border, {} at the worst", moves.iter().sum::<usize>() / moves.len().max(1), LOOKS * WIDTH * HEIGHT, moves.iter().max().unwrap_or(&0));
    let weight = |f: &Found| (f.change, std::cmp::Reverse(f.dots()));
    found.sort_by_key(weight);
    println!("{} borders", borders.len());
    let count = |what: &dyn Fn(&Found) -> bool| found.iter().filter(|f| what(f)).count();
    for change in [Change::Gone, Change::Distant, Change::Bare, Change::Flat, Change::Half] {
        let mut line = format!("{change:?}: {} things", count(&|f| f.change == change));
        for k in [Kind::Tree, Kind::Bush, Kind::Post, Kind::House, Kind::Rock, Kind::Other] {
            write!(line, ", {k:?} {}", count(&|f| f.change == change && kind(paths[&f.id]) == k))?;
        }
        for (from, to) in [(0.0, 700.0), (700.0, 1500.0), (1500.0, 3000.0), (3000.0, f32::MAX)] {
            write!(line, "; to {to:.0}: {}", count(&|f| f.change == change && (from..to).contains(&f.far())))?;
        }
        let with = (0..borders.len()).filter(|&n| found.iter().any(|f| f.border == n && f.change == change)).count();
        println!("{line}; at {with} borders; {} of 100 dots or more", count(&|f| f.change == change && f.dots() >= 100));
    }
    let mut lines = String::from("border,x,y,way,thing,model,kind,change,far,leaves,rest,leaves2,rest2\n");
    for f in &found {
        let (_, _, at, way) = &borders[f.border];
        writeln!(lines, "{},{:.0},{:.0},{},{:08x},{},{:?},{:?},{:.0},{},{},{},{}", f.border, at[0], at[1], if way[0] > 0.0 { "east" } else { "north" }, f.id, paths[&f.id], kind(paths[&f.id]), f.change, f.far(), f.sides[0].leaves, f.sides[0].rest, f.sides[1].leaves, f.sides[1].rest)?;
    }
    std::fs::write(table, lines)?;
    let worst: Vec<Vec<u8>> = found.iter().take(10).flat_map(|f| {
        let (from, to, at, _) = &borders[f.border];
        let s = f.sides[usize::from(f.sides[1].most > f.sides[0].most)];
        [from, to].map(|p| framed(look(p, *at, yaw(s.at.1), 0.0), s.at.0))
    }).collect();
    if !worst.is_empty() {
        save(picture, &worst, 2)?;
    }
    let near = found.iter().filter(|f| f.far() < LAW.0 && matches!(f.change, Change::Gone | Change::Bare | Change::Flat)).map(|f| f.dots() as usize).sum::<usize>() / borders.len().max(1);
    println!("law 10.14: {near} dots a border of things nearer than {} that are whole on one side only; {} are allowed", LAW.0, LAW.1);
    if near > LAW.1 { Err(format!("law 10.14 is broken: {near} dots").into()) } else { Ok(()) }
}

/// With a thin line around that place.
fn framed(mut picture: Vec<u8>, [x0, y0, x1, y1]: [usize; 4]) -> Vec<u8> {
    let (x0, y0, x1, y1) = (x0.saturating_sub(4), y0.saturating_sub(4), (x1 + 4).min(WIDTH - 1), (y1 + 4).min(HEIGHT - 1));
    for (x, y) in (x0..=x1).flat_map(|x| [(x, y0), (x, y1)]).chain((y0..=y1).flat_map(|y| [(x0, y), (x1, y)])) {
        picture[(y * WIDTH + x) * 3..][..3].copy_from_slice(&[255, 0, 0]);
    }
    picture
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Law 10.14 counts what somebody would call "it was not there before", and not a wall whose edge moves.
    #[test]
    fn a_tree_out_of_nothing_is_told_from_an_edge_that_moves() {
        let of = |leaves, rest, far, card, instead| Seen { leaves, rest, far, card, instead, ..Default::default() };
        let tree = of(300, 100, 1200.0, false, 0);
        let none = Seen::default();
        assert_eq!(change(&tree, &none), Some(Change::Gone));
        assert_eq!(change(&none, &tree), Some(Change::Gone));
        assert_eq!(change(&tree, &of(2, 100, 1200.0, false, 0)), Some(Change::Bare));
        assert_eq!(change(&tree, &of(290, 90, 1200.0, true, 0)), Some(Change::Flat));
        assert_eq!(change(&of(0, 400, 1200.0, false, 0), &of(0, 150, 1200.0, false, 0)), Some(Change::Half));
        assert_eq!(change(&of(0, 400, 9000.0, false, 390), &none), Some(Change::Distant));
        assert_eq!(change(&tree, &of(280, 95, 1200.0, false, 0)), None);
        assert_eq!(change(&of(0, 20, 5000.0, false, 0), &none), None, "a speck far away");
        assert_eq!(change(&of(0, 20, 2000.0, false, 0), &none), Some(Change::Gone), "a small thing near by");
    }
}
