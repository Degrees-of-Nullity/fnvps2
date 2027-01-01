//! How much of the original's outdoors a disc has, counted and drawn:
//! covered <game> <folder with the disc's files> <name of the version> <out.svg>
//! Two counts of the same dots of 64 units: against the whole of the world's own map, and against the ground that its authors
//! drew for people to walk on (NAVM). The picture has squares and numbers only, and none of the game's own pictures.

use outdoors::game::CELL;
use shapesfile::check::{Bytes, Read};
use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::Path;

const WORLD: &str = "WastelandNV";
/// Units a dot of the count, and dots a cell.
const DOT: f32 = 64.0;
const DOTS: usize = 64;

/// The cells of the world's own map, the last ones too.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Frame {
    low: [i32; 2],
    high: [i32; 2],
}

/// Squares of one size by their numbers, counted from the world's origin.
struct Squares {
    side: f32,
    of: BTreeSet<(i32, i32)>,
}

struct Count {
    frame: Frame,
    across: usize,
    /// Row by row from south to north: 1 where one can walk in the original, 2 where one can stand on the disc.
    dots: Vec<u8>,
}

impl Frame {
    /// `MNAM`: two sizes of the picture, then the cells in the north-west and in the south-east.
    fn of(mnam: &[u8]) -> Option<Frame> {
        let n = |at: usize| Some(i32::from(i16::from_le_bytes(mnam.get(at..at + 2)?.try_into().ok()?)));
        let f = Frame { low: [n(8)?, n(14)?], high: [n(12)?, n(10)?] };
        (f.low[0] <= f.high[0] && f.low[1] <= f.high[1]).then_some(f)
    }
    fn has(&self, p: [f32; 2]) -> bool {
        (0..2).all(|a| (self.low[a]..=self.high[a]).contains(&((p[a] / CELL).floor() as i32)))
    }
    fn cells(&self) -> [usize; 2] {
        [0, 1].map(|a| (self.high[a] - self.low[a] + 1) as usize)
    }
}

impl Squares {
    fn has(&self, p: [f32; 2]) -> bool {
        self.of.contains(&((p[0] / self.side).floor() as i32, (p[1] / self.side).floor() as i32))
    }
}

impl Count {
    fn new(frame: Frame) -> Count {
        let [x, y] = frame.cells().map(|c| c * DOTS);
        Count { frame, across: x, dots: vec![0; x * y] }
    }
    /// The middle of a dot in the world.
    fn middle(&self, at: usize) -> [f32; 2] {
        let d = [at % self.across, at / self.across];
        [0, 1].map(|a| self.frame.low[a] as f32 * CELL + (d[a] as f32 + 0.5) * DOT)
    }
    /// Marks the dots whose middles are in the triangle, seen from above.
    fn walk(&mut self, t: [[f32; 2]; 3]) {
        let down = self.dots.len() / self.across;
        let p = t.map(|p| [0, 1].map(|a| (p[a] - self.frame.low[a] as f32 * CELL) / DOT - 0.5));
        let ends = |a: usize, most: usize| {
            let (low, high) = p.iter().fold((f32::MAX, f32::MIN), |(l, h), p| (l.min(p[a]), h.max(p[a])));
            (low.ceil().max(0.0) as usize, (high.floor() + 1.0).clamp(0.0, most as f32) as usize)
        };
        let ((x0, x1), (y0, y1)) = (ends(0, self.across), ends(1, down));
        let side = |a: [f32; 2], b: [f32; 2], q: [f32; 2]| (b[0] - a[0]) * (q[1] - a[1]) - (b[1] - a[1]) * (q[0] - a[0]);
        for y in y0..y1 {
            for x in x0..x1 {
                let q = [x as f32, y as f32];
                let s = [side(p[0], p[1], q), side(p[1], p[2], q), side(p[2], p[0], q)];
                if s.iter().all(|&s| s >= 0.0) || s.iter().all(|&s| s <= 0.0) {
                    self.dots[y * self.across + x] |= 1;
                }
            }
        }
    }
    fn stand(&mut self, on: &Squares) {
        for at in 0..self.dots.len() {
            if on.has(self.middle(at)) {
                self.dots[at] |= 2;
            }
        }
    }
    fn dots(&self, f: impl Fn(u8) -> bool) -> usize {
        self.dots.iter().filter(|&&d| f(d)).count()
    }
    /// Of the whole map, and of what can be walked on.
    fn shares(&self) -> [f64; 2] {
        let part = |a: usize, b: usize| 100.0 * a as f64 / b.max(1) as f64;
        [part(self.dots(|d| d & 2 != 0), self.dots.len()), part(self.dots(|d| d == 3), self.dots(|d| d & 1 != 0))]
    }
    /// How much of a cell can be walked on, 0 to 1.
    fn cell(&self, x: usize, y: usize) -> f32 {
        let row = |r: usize| &self.dots[(y * DOTS + r) * self.across + x * DOTS..][..DOTS];
        (0..DOTS).flat_map(row).filter(|&&d| d & 1 != 0).count() as f32 / (DOTS * DOTS) as f32
    }
}

/// Where one can stand by the index of the new land: `format/shapes.md`, place lists.
fn places(file: &Bytes) -> Result<Squares, String> {
    let r = Read::new(file)?;
    let mut of = BTreeSet::new();
    for b in 0..r.word(88) as usize {
        let at = r.word(92) as usize + 16 * b;
        let (x, y) = (i32::from(r.word(at) as i16), i32::from((r.word(at) >> 16) as i16));
        let there = r.word(at + 8);
        of.extend((0..16).filter(|i| there >> i & 1 != 0).map(|i| (4 * x + i % 4, 4 * y + i / 4)));
    }
    Ok(Squares { side: f32::from_bits(r.word(12)), of })
}

/// The squares of the land in pieces that have a piece: `format/land.md`.
fn pieces(land: &[u8]) -> Option<Squares> {
    let word = |at: usize| Some(u32::from_le_bytes(land.get(at..at + 4)?.try_into().ok()?));
    let float = |at: usize| Some(f32::from_bits(word(at)?));
    let (across, down, side) = (word(12)? as i32, word(16)? as i32, float(28)?);
    let low = [(float(20)? / side).round() as i32, (float(24)? / side).round() as i32];
    let mut of = BTreeSet::new();
    for i in 0..across * down {
        if word(96 + 32 * i as usize + 4)? != 0 {
            of.insert((low[0] + i % across, low[1] + i / across));
        }
    }
    (land.get(..4)? == b"LAND").then_some(Squares { side, of })
}

/// Squares of a row that lie side by side are one box of the path.
fn path(on: &Squares, to: impl Fn([f32; 2]) -> [f32; 2]) -> String {
    let mut out = String::new();
    let mut left: BTreeSet<(i32, i32)> = on.of.iter().map(|&(x, y)| (y, x)).collect();
    while let Some((y, x)) = left.pop_first() {
        let mut end = x + 1;
        while left.remove(&(y, end)) {
            end += 1;
        }
        let ([x0, y0], [x1, y1]) = (to([x as f32 * on.side, (y + 1) as f32 * on.side]), to([end as f32 * on.side, y as f32 * on.side]));
        let _ = write!(out, "M{x0:.2} {y0:.2}H{x1:.2}V{y1:.2}H{x0:.2}Z");
    }
    out
}

fn picture(c: &Count, stand: &Squares, land: &Squares, name: &str) -> String {
    const SIZE: f32 = 720.0;
    let mut o = String::new();
    let [across, down] = c.frame.cells();
    let step = SIZE / across.max(down) as f32;
    let (left, top) = (40.0, 60.0);
    let world = |p: [f32; 2]| [left + (p[0] / CELL - c.frame.low[0] as f32) * step, top + (c.frame.high[1] as f32 + 1.0 - p[1] / CELL) * step];
    let [whole, walk] = c.shares();
    let _ = write!(o, "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 1280 830\" font-family=\"Arial, Helvetica, sans-serif\" fill=\"#e8e8e8\">\n<title>FNVPS2 {name}: how much of the outdoors is there</title>\n<rect width=\"1280\" height=\"830\" fill=\"#0b0b0b\"/>\n");
    let _ = writeln!(o, "<text x=\"40\" y=\"40\" font-size=\"26\" font-weight=\"bold\">FNVPS2 {name}: how much of the outdoors is there</text>");
    let _ = writeln!(o, "<rect x=\"{left}\" y=\"{top}\" width=\"{:.1}\" height=\"{:.1}\" fill=\"#1a1a1a\"/>", step * across as f32, step * down as f32);
    for y in 0..down {
        for x in 0..across {
            let part = c.cell(x, y);
            if part > 0.0 {
                let tone = (52.0 + 118.0 * part).round() as u8;
                let _ = write!(o, "<rect x=\"{:.2}\" y=\"{:.2}\" width=\"{step:.2}\" height=\"{step:.2}\" fill=\"#{tone:02x}{tone:02x}{tone:02x}\"/>", left + x as f32 * step, top + (down - 1 - y) as f32 * step);
            }
        }
        o.push('\n');
    }
    let _ = writeln!(o, "<path d=\"{}\" fill=\"#ffae2b\"/>", path(stand, world));
    // The same from near, with a cell on each side.
    let ends = |a: usize| {
        let of = |s: &(i32, i32)| if a == 0 { s.0 } else { s.1 };
        let (low, high) = land.of.iter().map(of).fold((i32::MAX, i32::MIN), |(l, h), v| (l.min(v), h.max(v)));
        [(low as f32 * land.side / CELL).floor() - 1.0, ((high + 1) as f32 * land.side / CELL).ceil() + 1.0]
    };
    let (ex, ey) = (ends(0), ends(1));
    let (nleft, ntop, nsize) = (800.0, 60.0, 440.0);
    let near = nsize / (ex[1] - ex[0]).max(ey[1] - ey[0]);
    let (nleft, wide, high) = (nleft + (nsize - near * (ex[1] - ex[0])) / 2.0, near * (ex[1] - ex[0]), near * (ey[1] - ey[0]));
    let close = |p: [f32; 2]| [nleft + (p[0] / CELL - ex[0]) * near, ntop + (ey[1] - p[1] / CELL) * near];
    let _ = writeln!(o, "<rect x=\"{nleft:.1}\" y=\"{ntop}\" width=\"{wide:.1}\" height=\"{high:.1}\" fill=\"#1a1a1a\"/>");
    for y in ey[0] as i32..ey[1] as i32 {
        for x in ex[0] as i32..ex[1] as i32 {
            let at = [x - c.frame.low[0], y - c.frame.low[1]];
            if at.iter().zip([across, down]).any(|(&v, m)| v < 0 || v as usize >= m) {
                continue;
            }
            let part = c.cell(at[0] as usize, at[1] as usize);
            let (tone, [px, py]) = (if part > 0.0 { (52.0 + 118.0 * part).round() as u8 } else { 0x1a }, close([x as f32 * CELL, (y + 1) as f32 * CELL]));
            let _ = write!(o, "<rect x=\"{px:.2}\" y=\"{py:.2}\" width=\"{near:.2}\" height=\"{near:.2}\" fill=\"#{tone:02x}{tone:02x}{tone:02x}\" stroke=\"#0b0b0b\" stroke-width=\".7\"/>");
        }
    }
    let _ = writeln!(o, "\n<path d=\"{}\" fill=\"#ffae2b\"/>", path(stand, close));
    let _ = writeln!(o, "<rect x=\"{nleft:.1}\" y=\"{ntop}\" width=\"{wide:.1}\" height=\"{high:.1}\" fill=\"none\" stroke=\"#e03a2f\" stroke-width=\"2\"/>");
    let (a, b) = (world([ex[0] * CELL, ey[1] * CELL]), world([ex[1] * CELL, ey[0] * CELL]));
    let _ = writeln!(o, "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" fill=\"none\" stroke=\"#e03a2f\" stroke-width=\"2\"/>", a[0], a[1], b[0] - a[0], b[1] - a[1]);
    let mut line = |x: f32, y: f32, size: u32, more: &str, text: &str| {
        let _ = writeln!(o, "<text x=\"{x}\" y=\"{y}\" font-size=\"{size}\"{more}>{text}</text>");
    };
    let amber = " fill=\"#ffae2b\" font-weight=\"bold\"";
    line(800.0, 566.0, 46, amber, &format!("{walk:.1} %"));
    line(945.0, 548.0, 17, "", "of the ground that is drawn for");
    line(945.0, 570.0, 17, "", "people to walk on in the original");
    line(800.0, 634.0, 46, amber, &format!("{whole:.1} %"));
    line(945.0, 616.0, 17, "", "of the whole map, also of where");
    line(945.0, 638.0, 17, "", "there is nothing to walk on");
    line(822.0, 690.0, 15, "", &format!("ground to stand on in {name}: {} squares of {:.0} units", stand.of.len(), stand.side));
    line(822.0, 716.0, 15, "", "not there yet; the lighter, the more of it can be walked on");
    line(822.0, 742.0, 15, "", "nothing to walk on");
    line(40.0, 810.0, 13, " fill=\"#9a9a9a\"", &format!("Outdoors only. Counted by covered.rs from the disc's own files and the player's own copy of the game, {} x {} squares of {CELL:.0} units, in dots of {DOT:.0}.", across, down));
    for (y, tone) in [(677.0, "#ffae2b"), (703.0, "#8a8a8a"), (729.0, "#1a1a1a")] {
        let _ = writeln!(o, "<rect x=\"800\" y=\"{y}\" width=\"14\" height=\"14\" fill=\"{tone}\" stroke=\"#555\" stroke-width=\".7\"/>");
    }
    o.push_str("</svg>\n");
    o
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [game, disc, name, out] = &a[..] else { return Err("covered <game> <folder with the disc's files> <name of the version> <out.svg>".into()) };
    let mut stand = places(&Bytes::read(&Path::new(disc).join("TERRAIN.DAT"))?)?;
    let land = pieces(&std::fs::read(Path::new(disc).join("LAND00.DAT"))?).ok_or("LAND00.DAT is damaged")?;
    let game = gamedata::Game::open_base(Path::new(game))?;
    let places = game.places()?;
    let world = places.world(WORLD).ok_or("the game has no such world")?;
    let mut frame = None;
    game.records()?.visit(|r, _| {
        let (mut of, mut mnam) = (false, None);
        if r.kind == *b"WRLD" {
            let _ = r.fields(|kind, b| match kind {
                b"EDID" => of = b.strip_suffix(b"\0") == Some(WORLD.as_bytes()),
                b"MNAM" => mnam = Frame::of(b),
                _ => {}
            });
        }
        if of {
            frame = mnam;
        }
    });
    let mut count = Count::new(frame.ok_or("the world has no map of its own")?);
    let floor = places.floors(&[world.squares.values().copied().collect()]).remove(0);
    let (mut area, mut off) = (0.0, 0.0);
    let mut walked = BTreeSet::new();
    for t in &floor.triangles {
        let p = t.corners.map(|c| floor.points[c as usize]).map(|p| [p[0], p[1]]);
        let middle = [0, 1].map(|a| p.iter().map(|p| p[a]).sum::<f32>() / 3.0);
        walked.extend([middle, p[0], p[1], p[2]].map(|q| [0, 1].map(|a| ((middle[a] + q[a]) / 2.0 / stand.side).floor() as i32)).map(|s| (s[0], s[1])));
        let size = f64::from((p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0])).abs() / 2.0;
        area += size;
        if !count.frame.has(middle) {
            off += size;
        }
        count.walk(p);
    }
    // Hills that only the player climbs do not count.
    stand.of.retain(|s| walked.contains(s));
    count.stand(&stand);
    let dot = f64::from(DOT * DOT);
    let [whole, walk] = count.shares();
    println!("the world's map: {:?}, {} dots of {DOT} units", count.frame, count.dots.len());
    println!("can be walked on: {} triangles, {:.0} dots by their areas, {:.0} of them off the map; {} dots counted once each on the map", floor.triangles.len(), area / dot, off / dot, count.dots(|d| d & 1 != 0));
    println!("the disc: {} squares of {} units to stand in, {} dots; {} pieces of {} units", stand.of.len(), stand.side, count.dots(|d| d & 2 != 0), land.of.len(), land.side);
    println!("of the whole map: {whole:.3} % (by whole pieces {:.3} %)", 100.0 * land.of.len() as f64 * f64::from(land.side / DOT).powi(2) / count.dots.len() as f64);
    println!("of what can be walked on: {walk:.3} % ({} of {} dots; {} dots of the disc have no such ground)", count.dots(|d| d == 3), count.dots(|d| d & 1 != 0), count.dots(|d| d == 2));
    std::fs::write(out, picture(&count, &stand, &land, name))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame() -> Frame {
        Frame { low: [-1, 0], high: [0, 1] }
    }

    #[test]
    fn the_map_s_corners_are_those_of_its_record() {
        let b: Vec<u8> = [2048i32, 2048].iter().flat_map(|v| v.to_le_bytes()).chain([-35i16, 35, 25, -25].iter().flat_map(|v| v.to_le_bytes())).collect();
        assert_eq!(Frame::of(&b), Some(Frame { low: [-35, -25], high: [25, 35] }));
        assert_eq!(Frame::of(&b).map(|f| f.cells()), Some([61, 61]));
        assert_eq!(Frame::of(&b[..14]), None);
    }

    #[test]
    fn a_dot_counts_once_and_only_where_both_are() {
        let mut c = Count::new(frame());
        // The lower half of the western cell, as two triangles that share an edge, and one of them again higher up.
        let (w, s, e, n) = (-CELL, 0.0, 0.0, CELL / 2.0);
        for t in [[[w, s], [e, s], [e, n]], [[w, s], [e, n], [w, n]], [[w, s], [e, s], [e, n]]] {
            c.walk(t);
        }
        assert_eq!(c.dots(|d| d & 1 != 0), DOTS * DOTS / 2);
        // A quarter of a cell to stand in: half of it on that ground, half in the cell beside.
        c.stand(&Squares { side: CELL / 4.0, of: BTreeSet::from([(-1, 0), (0, 0)]) });
        assert_eq!(c.dots(|d| d & 2 != 0), DOTS * DOTS / 8);
        assert_eq!(c.shares(), [100.0 / 32.0, 12.5]);
        assert_eq!((c.cell(0, 0), c.cell(1, 0)), (0.5, 0.0));
    }

    #[test]
    fn what_lies_off_the_map_is_left_out() {
        let mut c = Count::new(frame());
        c.walk([[5.0 * CELL, 0.0], [6.0 * CELL, 0.0], [6.0 * CELL, CELL]]);
        c.walk([[-9.0 * CELL, -9.0 * CELL], [-8.0 * CELL, -9.0 * CELL], [-8.0 * CELL, -8.0 * CELL]]);
        c.stand(&Squares { side: 512.0, of: BTreeSet::from([(-9, 0), (8, 3), (0, -1)]) });
        assert_eq!(c.dots(|d| d != 0), 0);
        assert_eq!([[-CELL, 0.0], [CELL - 1.0, 2.0 * CELL - 1.0], [CELL, 0.0], [0.0, -1.0]].map(|p| c.frame.has(p)), [true, true, false, false]);
    }

    #[test]
    fn a_piece_of_the_land_is_there_when_it_has_bytes() {
        let mut b = vec![0u8; 96 + 32 * 6];
        b[..4].copy_from_slice(b"LAND");
        for (at, v) in [(12, 3u32), (16, 2), (20, (-4096.0f32).to_bits()), (24, 2048.0f32.to_bits()), (28, 2048.0f32.to_bits()), (96 + 4, 1), (96 + 32 * 5 + 4, 7)] {
            b[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        assert_eq!(pieces(&b).map(|s| s.of), Some(BTreeSet::from([(-2, 1), (0, 2)])));
    }

    #[test]
    fn squares_side_by_side_are_one_box() {
        let s = Squares { side: 1.0, of: BTreeSet::from([(0, 0), (1, 0), (3, 0), (0, 1)]) };
        assert_eq!(path(&s, |p| p), "M0.00 1.00H2.00V0.00H0.00ZM3.00 1.00H4.00V0.00H3.00ZM0.00 2.00H1.00V1.00H0.00Z");
    }
}
