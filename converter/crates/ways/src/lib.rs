//! Writes ways files (format/ways.md): the floor of a room, or of the land, as triangles that know their neighbours.

use std::collections::{BTreeMap, HashMap};

/// Corners anticlockwise seen from above; the triangle behind the edges 0-1, 1-2, 2-0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tile {
    pub corners: [u32; 3],
    pub beside: [Option<u32>; 3],
}
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Map {
    pub points: Vec<[f32; 3]>,
    pub tiles: Vec<Tile>,
}

const NONE: u16 = 0xffff;
const HEADER: usize = 64;
/// Bits of a triangle: 0 to 2, its corner lies on the rim; 3 to 5, what is behind the edge has corners of its own there.
const RIM: u16 = 1;
const SEAM: u16 = 8;

impl Map {
    /// Makes one floor of maps drawn side by side: corners nearer to each other than `near` become one. Then takes away links that go one way
    /// only, which the engine refuses, and returns how many there were: the game's own maps have none.
    pub fn mend(&mut self, near: f32) -> usize {
        self.weld(near);
        let old = self.tiles.clone();
        let mut lost = 0;
        for (i, b) in self.tiles.iter_mut().enumerate().flat_map(|(i, t)| t.beside.iter_mut().map(move |b| (i, b))) {
            if b.is_some_and(|n| n as usize == i || !old[n as usize].beside.contains(&Some(i as u32))) {
                *b = None;
                lost += 1;
            }
        }
        lost
    }

    fn weld(&mut self, near: f32) {
        let key = |p: [f32; 3], o: [i32; 3]| [0, 1, 2].map(|k| (p[k] / near).floor() as i32 + o[k]);
        let mut seen: HashMap<[i32; 3], Vec<u32>> = HashMap::new();
        let mut points: Vec<[f32; 3]> = vec![];
        let new: Vec<u32> = self.points.iter().map(|&p| {
            let around = (0..27).flat_map(|i| seen.get(&key(p, [i % 3 - 1, i / 3 % 3 - 1, i / 9 - 1])).into_iter().flatten());
            let same = around.copied().filter(|&q| dist(points[q as usize], p) < near).min();
            same.unwrap_or_else(|| {
                points.push(p);
                seen.entry(key(p, [0; 3])).or_default().push(points.len() as u32 - 1);
                points.len() as u32 - 1
            })
        }).collect();
        self.points = points;
        self.tiles.iter_mut().for_each(|t| t.corners = t.corners.map(|c| new[c as usize]));
    }

    /// Numbers of the parts that hang together, one for each triangle, and how many there are.
    #[must_use]
    pub fn areas(&self) -> (Vec<u16>, usize) {
        let (mut area, mut count) = (vec![NONE; self.tiles.len()], 0);
        for i in 0..self.tiles.len() {
            if area[i] != NONE { continue }
            let mut left = vec![i];
            area[i] = count;
            while let Some(t) = left.pop() {
                for n in self.tiles[t].beside.into_iter().flatten().map(|n| n as usize) {
                    if area[n] == NONE { area[n] = count; left.push(n) }
                }
            }
            count += 1;
        }
        (area, count.into())
    }

    /// The file. An error when it is too large for it.
    pub fn bytes(&self) -> Result<Vec<u8>, String> {
        if self.points.len() >= NONE.into() || self.tiles.len() >= NONE.into() { return Err(format!("a floor of {} triangles is too large", self.tiles.len())) }
        let (area, areas) = self.areas();
        let mut rim = vec![false; self.points.len()];
        for t in &self.tiles {
            (0..3).filter(|&e| t.beside[e].is_none()).for_each(|e| { rim[t.corners[e] as usize] = true; rim[t.corners[(e + 1) % 3] as usize] = true });
        }
        let g = self.grid();
        let mut out = vec![0u8; HEADER];
        let align = |out: &mut Vec<u8>| { out.resize(out.len().next_multiple_of(16), 0); out.len() as u32 };
        let point_offset = align(&mut out);
        out.extend(self.points.iter().flatten().flat_map(|v| v.to_le_bytes()));
        let tile_offset = align(&mut out);
        for (t, area) in self.tiles.iter().zip(&area) {
            let mut bits = 0;
            for e in 0..3 {
                bits |= u16::from(rim[t.corners[e] as usize]) * RIM << e;
                let seam = t.beside[e].is_some_and(|n| [e, (e + 1) % 3].iter().any(|k| !self.tiles[n as usize].corners.contains(&t.corners[*k])));
                bits |= u16::from(seam) * SEAM << e;
            }
            let words = t.corners.map(|c| c as u16).into_iter().chain(t.beside.map(|b| b.map_or(NONE, |b| b as u16))).chain([*area, bits]);
            out.extend(words.flat_map(u16::to_le_bytes));
        }
        let start_offset = align(&mut out);
        let mut start = 0u32;
        for c in &g.cells { out.extend(start.to_le_bytes()); start += c.len() as u32 }
        out.extend(start.to_le_bytes());
        let index_offset = align(&mut out);
        out.extend(g.cells.iter().flatten().flat_map(|i| i.to_le_bytes()));
        let bytes = align(&mut out);
        let head = [u32::from_le_bytes(*b"WAYS"), 1, bytes, self.points.len() as u32, self.tiles.len() as u32, areas as u32, point_offset, tile_offset,
            g.origin[0].to_bits(), g.origin[1].to_bits(), g.cell.to_bits(), g.across as u32, g.down as u32, start_offset, index_offset, 0];
        for (i, w) in head.iter().enumerate() { out[4 * i..4 * i + 4].copy_from_slice(&w.to_le_bytes()) }
        Ok(out)
    }

    /// Squares, about as many as triangles, each with those that reach into it.
    fn grid(&self) -> Grid {
        let used = || self.tiles.iter().flat_map(|t| t.corners).map(|c| self.points[c as usize]);
        let low = [0, 1].map(|k| used().map(|p| p[k]).fold(f32::INFINITY, f32::min));
        let high = [0, 1].map(|k| used().map(|p| p[k]).fold(f32::NEG_INFINITY, f32::max));
        if self.tiles.is_empty() { return Grid { origin: [0.0; 2], cell: 1.0, across: 1, down: 1, cells: vec![vec![]] } }
        let origin = low.map(|v| v - 1.0);
        let size = [0, 1].map(|k| high[k] - low[k] + 2.0);
        let cell = (size[0] * size[1] / self.tiles.len() as f32).sqrt().max(size[0].max(size[1]) / 250.0).max(16.0);
        let [across, down] = size.map(|s| (s / cell).ceil().max(1.0) as usize);
        let mut cells = vec![vec![]; across * down];
        for (i, t) in self.tiles.iter().enumerate() {
            let c = t.corners.map(|c| self.points[c as usize]);
            let range = |k: usize, most: usize| {
                let at = |v: f32| (((v - origin[k]) / cell) as usize).min(most - 1);
                at(c.iter().map(|p| p[k]).fold(f32::INFINITY, f32::min))..=at(c.iter().map(|p| p[k]).fold(f32::NEG_INFINITY, f32::max))
            };
            for y in range(1, down) {
                for x in range(0, across) {
                    if meets(&c, [origin[0] + x as f32 * cell, origin[1] + y as f32 * cell], cell) { cells[y * across + x].push(i as u16) }
                }
            }
        }
        Grid { origin, cell, across, down, cells }
    }
}

struct Grid {
    origin: [f32; 2],
    cell: f32,
    across: usize,
    down: usize,
    cells: Vec<Vec<u16>>,
}

/// Whether a triangle seen from above meets a square, or comes nearer than a hair.
fn meets(c: &[[f32; 3]; 3], low: [f32; 2], side: f32) -> bool {
    (0..3).all(|e| {
        let (a, b) = (c[e], c[(e + 1) % 3]);
        let n = [a[1] - b[1], b[0] - a[0]];
        // The square's corner farthest inwards.
        let q = [0, 1].map(|k| if n[k] > 0.0 { low[k] + side } else { low[k] });
        n[0] * (q[0] - a[0]) + n[1] * (q[1] - a[1]) >= -0.1 * (n[0].abs() + n[1].abs())
    })
}

fn dist(a: [f32; 3], b: [f32; 3]) -> f32 {
    (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt()
}

/// Squares of floor in rows, as the engine's `core/nav.h` finds them by walking: from which one can go where.
#[derive(Debug, Clone, Default)]
pub struct Squares {
    pub origin: [f32; 2],
    pub side: f32,
    pub across: usize,
    /// Of the middle of each; `None`: nobody can stand there.
    pub height: Vec<Option<f32>>,
    /// Bits 0 to 3: to +x, +y, -x, -y.
    pub links: Vec<u8>,
}

impl Squares {
    /// Squares of one height that hang together become rectangles, and those triangles around their middles.
    #[must_use]
    pub fn map(&self) -> Map {
        let across = self.across;
        let linked = |x: usize, y: usize, way: usize| self.links[y * across + x] >> way & 1 == 1;
        // Which rectangle a square belongs to, and the rectangles: x and y of the first square, then of the one behind the last.
        let mut of = vec![usize::MAX; self.height.len()];
        let mut all: Vec<[usize; 4]> = vec![];
        for i in 0..of.len() {
            let Some(height) = self.height[i].filter(|_| of[i] == usize::MAX) else { continue };
            let (x, y) = (i % across, i / across);
            let same = |x: usize, y: usize| of[y * across + x] == usize::MAX && self.height[y * across + x].is_some_and(|h| (h - height).abs() < 0.5);
            let mut right = x + 1;
            while right < across && linked(right - 1, y, 0) && same(right, y) { right += 1 }
            let mut up = y + 1;
            while up * across < of.len() && (x..right).all(|k| linked(k, up - 1, 1) && same(k, up) && (k + 1 == right || linked(k, up, 0))) { up += 1 }
            for v in y..up { of[v * across + x..v * across + right].fill(all.len()) }
            all.push([x, y, right, up]);
        }
        let mut map = Map::default();
        let mut corners: HashMap<(usize, usize), u32> = HashMap::new();
        // The triangle at each piece of an edge, by its two ends as its rectangle goes around.
        let mut edges: BTreeMap<[u32; 2], u32> = BTreeMap::new();
        let mut open = vec![];
        for r in &all {
            let [x0, y0, x1, y1] = *r;
            // Anticlockwise: the squares along each side, the way out of them, and the corners before and behind.
            let mut around: Vec<([usize; 2], [usize; 2], usize)> = vec![];
            let mut side = |squares: Vec<(usize, usize)>, way: usize, ends: fn(usize, usize) -> [[usize; 2]; 2]| {
                let mut last = None;
                for (x, y) in squares {
                    let behind = linked(x, y, way).then(|| match way { 0 => y * across + x + 1, 1 => (y + 1) * across + x, 2 => y * across + x - 1, _ => (y - 1) * across + x }).map_or(usize::MAX, |i| of[i]);
                    let [a, b] = ends(x, y);
                    if last == Some(behind) { around.last_mut().expect("one before").1 = b } else { around.push((a, b, behind)) }
                    last = Some(behind);
                }
            };
            side((x0..x1).map(|x| (x, y0)).collect(), 3, |x, y| [[x, y], [x + 1, y]]);
            side((y0..y1).map(|y| (x1 - 1, y)).collect(), 0, |x, y| [[x + 1, y], [x + 1, y + 1]]);
            side((x0..x1).rev().map(|x| (x, y1 - 1)).collect(), 1, |x, y| [[x + 1, y + 1], [x, y + 1]]);
            side((y0..y1).rev().map(|y| (x0, y)).collect(), 2, |x, y| [[x, y + 1], [x, y]]);
            let height = self.height[y0 * across + x0].expect("a square of a rectangle");
            let at = |v: f32, k: usize| self.origin[k] + v * self.side;
            map.points.push([at((x0 + x1) as f32 * 0.5, 0), at((y0 + y1) as f32 * 0.5, 1), height]);
            let (middle, first, count) = (map.points.len() as u32 - 1, map.tiles.len() as u32, around.len() as u32);
            for (i, (a, b, behind)) in around.into_iter().enumerate() {
                let [a, b] = [a, b].map(|c| *corners.entry((c[0], c[1])).or_insert_with(|| {
                    // As high as the squares around it on the average.
                    let near = [(0, 0), (1, 0), (0, 1), (1, 1)].into_iter().filter_map(|(x, y)| Some((c[0].checked_sub(x)?, c[1].checked_sub(y)?)));
                    let high: Vec<f32> = near.filter(|n| n.0 < across).filter_map(|(x, y)| *self.height.get(y * across + x)?).collect();
                    map.points.push([at(c[0] as f32, 0), at(c[1] as f32, 1), high.iter().sum::<f32>() / high.len() as f32]);
                    map.points.len() as u32 - 1
                }));
                let i = i as u32;
                map.tiles.push(Tile { corners: [a, b, middle], beside: [None, Some(first + (i + 1) % count), Some(first + (i + count - 1) % count)] });
                if behind != usize::MAX { edges.insert([a, b], first + i); open.push(([a, b], first + i)) }
            }
        }
        for ([a, b], i) in open { map.tiles[i as usize].beside[0] = edges.get(&[b, a]).copied() }
        map
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Rows of a drawing, the lowest first; `#`: no floor. Neighbours are linked.
    fn drawn(rows: &[&str]) -> Squares {
        let across = rows[0].len();
        let floor = |x: usize, y: usize| rows.get(y).is_some_and(|r| r.as_bytes().get(x).is_some_and(|c| *c != b'#'));
        let all = || (0..rows.len()).flat_map(|y| (0..across).map(move |x| (x, y)));
        let links = all().map(|(x, y)| [floor(x + 1, y), floor(x, y + 1), x > 0 && floor(x - 1, y), y > 0 && floor(x, y - 1)].iter().enumerate().map(|(i, l)| u8::from(*l && floor(x, y)) << i).sum()).collect();
        Squares { origin: [-10.0, 0.0], side: 10.0, across, height: all().map(|(x, y)| floor(x, y).then_some(0.0)).collect(), links }
    }
    fn size(m: &Map) -> f32 {
        m.tiles.iter().map(|t| { let [a, b, c] = t.corners.map(|c| m.points[c as usize]); ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) * 0.5 }).sum()
    }

    #[test]
    fn squares_become_few_triangles_that_cover_them() {
        let m = drawn(&["......", "......", "..##..", "......"]).map();
        assert_eq!((size(&m), m.areas().1), (2200.0, 1));
        assert!(m.tiles.len() < 30 && m.clone().mend(0.0001) == 0, "{}", m.tiles.len());
        assert_eq!(drawn(&["...", "...", "..."]).map().tiles.len(), 4);
        assert_eq!(drawn(&["..#..", "..#.."]).map().areas().1, 2);
        // Side by side, but nobody can go from one to the other.
        let mut wall = drawn(&["....", "...."]);
        for y in 0..2 { wall.links[y * 4 + 1] &= !1; wall.links[y * 4 + 2] &= !4 }
        assert_eq!((size(&wall.map()), wall.map().areas().1), (800.0, 2));
    }

    #[test]
    fn maps_side_by_side_hang_together() {
        let tile = |c: u32, beside: [Option<u32>; 3]| Tile { corners: [c, c + 1, c + 2], beside };
        let points = vec![[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0], [10.5, 0.0, 0.0], [10.0, 10.0, 0.0], [0.0, 10.4, 0.0]];
        let mut m = Map { points, tiles: vec![tile(0, [None, Some(1), None]), tile(3, [Some(0), None, Some(0)])] };
        assert_eq!(m.mend(1.0), 0);
        assert_eq!((m.points.len(), m.tiles[1].corners), (4, [1, 3, 2]));
        m.tiles[0].beside[0] = Some(1);
        m.tiles[1].beside = [None; 3];
        assert_eq!((m.mend(1.0), m.tiles[0].beside), (2, [None; 3]));
    }

    #[test]
    fn every_triangle_is_found_from_its_square() {
        let m = drawn(&["......", "..#...", "......"]).map();
        let g = m.grid();
        for t in &m.tiles {
            let c = t.corners.map(|c| m.points[c as usize]);
            let middle = [0, 1].map(|k| c.iter().map(|p| p[k]).sum::<f32>() / 3.0);
            let [x, y] = [0, 1].map(|k| ((middle[k] - g.origin[k]) / g.cell) as usize);
            assert!(g.cells[y * g.across + x].iter().any(|&i| m.tiles[i as usize] == *t));
        }
        assert!(Map::default().bytes().is_ok());
    }
}
