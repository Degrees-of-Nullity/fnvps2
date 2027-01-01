//! The game's merged things far away. Their meshes do not say that their picture has holes: drawn as they say, a tree among them is a dark board.

use super::*;
use room::Image;
use std::cmp::Reverse;

/// A piece is cut out when more than this share of what it shows is clear in the picture as the game has it; less than that is an edge.
pub const CUT: f32 = 0.04;
/// From this share on a piece of two triangles is a board with a plant on it. The whole picture is made so small for the console that a tree
/// would have two or three dots in it, so these get a sheet of their own.
const BOARD: f32 = 0.4;
/// Boards on each side of a sheet, and dots of each, with an edge of one.
const ACROSS: usize = 4;
const DOTS: usize = 32;
/// A piece of which less than this share is left in the small picture, of what is there in the whole one, gets a finer picture of its own.
const LEFT: f32 = 0.5;
/// So does one of which more than this share is clear and that stands as high as `SEEN` pixels from where the first tiles are: the beams of a tower.
/// The small picture would leave dots of them that do not hang together.
const BEAMS: f32 = 0.5;
/// Texels with less alpha than this are clear.
const THERE: u8 = 128;

type Texels = [i32; 4];

/// Which share of the texels that a mesh shows is there in a picture, and whether it shows more than lines of it: a triangle with all its corners in
/// a row, or nearly so, says nothing about holes.
fn there(m: &Mesh, p: &Image) -> (f32, bool) {
    const N: usize = 48;
    const LINE: f32 = 0.5;
    let (w, h) = (p.width as f32, p.height as f32);
    // What lines show, and what all others do.
    let mut sums = [[0.0f32; 2]; 2];
    for t in &m.triangles {
        let [a, b, c] = t.map(|i| m.points[i as usize].uv);
        let (u, v) = ([b[0] - a[0], b[1] - a[1]], [c[0] - a[0], c[1] - a[1]]);
        let long = [u, v, [u[0] - v[0], u[1] - v[1]]].map(|e| (e[0] * w).hypot(e[1] * h)).into_iter().fold(1e-3, f32::max);
        let size = (u[0] * v[1] - u[1] * v[0]).abs() * w * h / 2.0;
        let wide = size * 2.0 / long >= LINE;
        let size = if wide { size } else { long };
        for (i, j) in (0..N).flat_map(|i| (0..N - i).map(move |j| (i, j))) {
            let (s, t) = ((i as f32 + 1.0 / 3.0) / N as f32, (j as f32 + 1.0 / 3.0) / N as f32);
            let [x, y] = [(0, w), (1, h)].map(|(k, n)| ((a[k] + u[k] * s + v[k] * t).rem_euclid(1.0) * n).min(n - 1.0) as usize);
            let sum = &mut sums[usize::from(wide)];
            sum[0] += size;
            sum[1] += if p.rgba[y * p.width as usize + x][3] < THERE { 0.0 } else { size };
        }
    }
    let wide = sums[1][0] > 0.0;
    let [all, there] = sums[usize::from(wide)];
    (there / f32::max(all, 1e-9), wide)
}

/// Which share of the texels that a mesh shows is clear in its picture. A mesh that shows only lines of it has no holes: such a side has one colour
/// along each of its rows, and which texels the line meets is chance.
pub fn clear(m: &Mesh, p: &Image) -> f32 {
    let (there, wide) = there(m, p);
    if wide { 1.0 - there } else { 0.0 }
}

/// Whether of what is there in the picture `m` too little is left when it is drawn as `now` says.
fn faint(m: &Mesh, whole: &Image, now: &Mesh, drawn: &Image) -> bool {
    let (was, wide) = there(m, whole);
    there(now, drawn).0 < LEFT * if wide { was } else { 1.0 }
}

/// Marks the parts with holes of which the picture that is drawn shows too little. Leaves are left out: they stand for each other.
pub(super) fn mark(game: &Game, sources: &mut [Option<Source>], pictures: &Pictures) {
    let mut wholes: HashMap<usize, Option<(Image, Arc<trial::Shown>)>> = HashMap::new();
    for t in sources.iter().flatten().filter(|s| !s.plant).flat_map(|s| &s.parts).map(|p| p.mesh.texture) {
        wholes.entry(t).or_insert_with(|| {
            let p = pictures.at(t);
            let whole = (p.alpha == Alpha::Cutout).then(|| texture::read(game, p.name.rsplit_once(' ')?.0, 1 << 14, true).ok()).flatten()?;
            Some((whole, p))
        });
    }
    sources.par_iter_mut().flatten().filter(|s| !s.plant).flat_map_iter(|s| &mut s.parts).filter(|p| p.crown.is_none())
        .for_each(|p| p.gone = wholes[&p.mesh.texture].as_ref().is_some_and(|(whole, now)| faint(&p.mesh, whole, &p.mesh, &now.image)));
}

/// The part of its picture that a mesh shows, in texels, beginning in the first of its repetitions, and where that begins.
fn texels(m: &Mesh, p: &Image) -> (Texels, [f32; 2]) {
    let (low, high) = m.points.iter().fold(([f32::MAX; 2], [f32::MIN; 2]), |(l, h), q| ([0, 1].map(|i| l[i].min(q.uv[i])), [0, 1].map(|i| h[i].max(q.uv[i]))));
    let from = low.map(|v| (v + 1e-4).floor());
    let of = |v: [f32; 2]| [((v[0] - from[0]) * p.width as f32).round() as i32, ((v[1] - from[1]) * p.height as f32).round() as i32];
    let (l, h) = (of(low), of(high));
    ([l[0], l[1], h[0], h[1]], from)
}

/// A part of a picture in so many dots, with as much of it there as there was.
fn reduced(p: &Image, b: &Texels, (wide, tall): (usize, usize)) -> Vec<[u8; 4]> {
    const FINE: usize = 4;
    let dots: Vec<([f32; 3], f32)> = (0..wide * tall).map(|k| {
        let (mut color, mut there) = ([0.0; 3], 0.0);
        for f in 0..FINE * FINE {
            let at = |k: usize, f: usize, of: usize, low: i32, high: i32, n: u32| (low as f32 + (k as f32 + (f as f32 + 0.5) / FINE as f32) / of as f32 * (high - low) as f32).rem_euclid(n as f32) as usize;
            let (x, y) = (at(k % wide, f % FINE, wide, b[0], b[2], p.width), at(k / wide, f / FINE, tall, b[1], b[3], p.height));
            let t = p.rgba[y.min(p.height as usize - 1) * p.width as usize + x.min(p.width as usize - 1)];
            if t[3] >= THERE {
                there += 1.0;
                (0..3).for_each(|c| color[c] += f32::from(t[c]));
            }
        }
        (color.map(|c| c / f32::max(there, 1.0)), there / (FINE * FINE) as f32)
    }).collect();
    let mut order: Vec<usize> = (0..dots.len()).collect();
    order.sort_by(|&a, &b| dots[b].1.total_cmp(&dots[a].1));
    order.truncate((dots.iter().map(|d| d.1).sum::<f32>().round() as usize).max(1));
    let there: HashSet<usize> = order.into_iter().collect();
    // What is clear has the mean colour, or the edges would be dark.
    let all = dots.iter().fold([0.0; 4], |s, d| [s[0] + d.0[0] * d.1, s[1] + d.0[1] * d.1, s[2] + d.0[2] * d.1, s[3] + d.1]);
    let mean = [0, 1, 2].map(|c| all[c] / all[3].max(1e-3));
    dots.iter().enumerate().map(|(k, (c, _))| if there.contains(&k) { let c = c.map(|v| v.round() as u8); [c[0], c[1], c[2], 255] } else { let c = mean.map(|v| v.round() as u8); [c[0], c[1], c[2], 0] }).collect()
}

/// Boards side by side, each as large as its place whatever its shape.
fn sheet(p: &Image, boards: &[Texels]) -> Image {
    let inner = DOTS - 2;
    let cells: Vec<Vec<[u8; 4]>> = boards.iter().map(|b| reduced(p, b, (inner, inner))).collect();
    Image::from_fn((ACROSS * DOTS) as u32, (ACROSS * DOTS) as u32, |x, y| {
        let (x, y) = (x as usize, y as usize);
        let Some(cell) = cells.get(y / DOTS * ACROSS + x / DOTS) else { return [0; 4] };
        let inside = |v: usize| (v % DOTS).clamp(1, inner) - 1;
        cell[inside(y) * inner + inside(x)]
    })
}

/// A part of the picture that has a place on the sheet of the frames: where, in dots, and how many it has there.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Frame {
    of: Texels,
    at: [usize; 2],
    dots: [usize; 2],
}

/// Gives these parts of the picture places on one sheet, as fine as there is room for.
fn frames(lost: &BTreeSet<Texels>) -> Vec<Frame> {
    // Those that overlap are one.
    let mut of: Vec<Texels> = vec![];
    for &t in lost {
        let mut t = t;
        while let Some(k) = of.iter().position(|o| (0..2).all(|i| o[i] < t[i + 2] && t[i] < o[i + 2])) {
            let o = of.swap_remove(k);
            t = [t[0].min(o[0]), t[1].min(o[1]), t[2].max(o[2]), t[3].max(o[3])];
        }
        of.push(t);
    }
    of.sort_by_key(|t| (Reverse(t[3] - t[1]), *t));
    let side = ACROSS * DOTS;
    let mut fine = 1.0f32;
    loop {
        // Row by row, the tallest first, each with an edge of one dot.
        let (mut at, mut row, mut out) = ([0, 0], 0, vec![]);
        for t in &of {
            let dots = [t[2] - t[0], t[3] - t[1]].map(|v| ((v as f32 * fine).round() as usize).clamp(1, side - 2));
            if at[0] + dots[0] + 2 > side { at = [0, at[1] + row]; row = 0 }
            out.push(Frame { of: *t, at: [at[0] + 1, at[1] + 1], dots });
            at[0] += dots[0] + 2;
            row = row.max(dots[1] + 2);
        }
        if at[1] + row <= side { return out }
        fine *= 0.95;
    }
}

fn framed(p: &Image, frames: &[Frame]) -> Image {
    let side = ACROSS * DOTS;
    let mut image = Image::from_fn(side as u32, side as u32, |_, _| [0; 4]);
    for f in frames {
        let part = reduced(p, &f.of, (f.dots[0], f.dots[1]));
        for (y, x) in (0..f.dots[1] + 2).flat_map(|y| (0..f.dots[0] + 2).map(move |x| (y, x))) {
            let [i, j] = [(x, 0), (y, 1)].map(|(v, k)| v.clamp(1, f.dots[k]) - 1);
            image.rgba[(f.at[1] + y - 1) * side + f.at[0] + x - 1] = part[j * f.dots[0] + i];
        }
    }
    image
}

/// How the pieces of merged things that show a picture are to be drawn: which are cut out, and which are boards, by their place on a sheet.
struct Plan {
    boards: Vec<Texels>,
    /// Parts of which too little would be left when the whole picture is made small.
    frames: Vec<Frame>,
    /// Of each part of each file: the share that is clear. Less than nothing: another picture's.
    shares: Vec<Vec<f32>>,
}

/// The pictures that take the place of the whole one: small, with its holes; the sheet of the boards; that of the frames.
struct Drawn {
    cut: usize,
    sheet: usize,
    frames: usize,
}

fn high(m: &Mesh) -> f32 {
    bounds(m.points.iter().map(|p| &p.position)).map_or(0.0, |(low, high)| high[2] - low[2])
}

/// `small`: the whole picture as the console has it.
fn plan(fars: &[Source], texture: usize, whole: &Image, small: &Image) -> Plan {
    let shares: Vec<Vec<f32>> = fars.par_iter().map(|s| s.parts.iter().map(|p| if p.mesh.texture == texture { clear(&p.mesh, whole) } else { -1.0 }).collect()).collect();
    let mut count: BTreeMap<Texels, usize> = BTreeMap::new();
    for (p, share) in fars.iter().flat_map(|s| &s.parts).zip(shares.iter().flatten()) {
        if *share >= BOARD && p.mesh.triangles.len() <= 2 {
            *count.entry(texels(&p.mesh, whole).0).or_default() += 1;
        }
    }
    let mut boards: Vec<_> = count.into_iter().collect();
    boards.sort_by_key(|b| (Reverse(b.1), b.0));
    boards.truncate(ACROSS * ACROSS);
    let boards: Vec<Texels> = boards.into_iter().map(|b| b.0).collect();
    let inside = |t: &Texels| t[0] >= 0 && t[1] >= 0 && t[2] <= whole.width as i32 && t[3] <= whole.height as i32;
    let lost = fars.par_iter().zip(&shares).flat_map_iter(|(s, shares)| s.parts.iter().zip(shares)).filter(|p| *p.1 > CUT && (*p.1 > BEAMS && high(&p.0.mesh) * FOCAL / FAR_RINGS[0] >= SEEN || there(&p.0.mesh, small).0 < (1.0 - p.1) * LEFT))
        .map(|p| texels(&p.0.mesh, whole).0).filter(|t| !boards.contains(t) && inside(t)).collect();
    Plan { boards, frames: frames(&lost), shares }
}

fn follow(fars: &mut [Source], plan: &Plan, whole: &Image, now: &Drawn) {
    fars.par_iter_mut().zip(&plan.shares).for_each(|(s, shares)| {
        let mut known: Vec<(usize, [f32; 3], [f32; 3])> = vec![];
        for (p, share) in s.parts.iter_mut().zip(shares).filter(|p| *p.1 > CUT) {
            let (of, from) = texels(&p.mesh, whole);
            let Some(k) = plan.boards.iter().position(|b| *b == of).filter(|_| *share >= BOARD && p.mesh.triangles.len() <= 2) else {
                p.mesh.texture = now.cut;
                let Some(f) = plan.frames.iter().find(|f| (0..2).all(|i| f.of[i] <= of[i] && of[i + 2] <= f.of[i + 2])) else { continue };
                p.mesh.texture = now.frames;
                for q in &mut p.mesh.points {
                    q.uv = [0, 1].map(|i| {
                        let v = ((q.uv[i] - from[i]) * [whole.width, whole.height][i] as f32 - f.of[i] as f32) / (f.of[i + 2] - f.of[i]) as f32;
                        (f.at[i] as f32 + v.clamp(0.0, 1.0) * f.dots[i] as f32) / (ACROSS * DOTS) as f32
                    });
                }
                continue;
            };
            // Both sides of everything are drawn, so the other side of the same board is one too many.
            let way = room::rest::facing(&p.mesh).unwrap_or_default();
            if known.iter().any(|(n, at, w)| *n == k && length(*at, p.middle) < 16.0 && (0..3).map(|i| w[i] * way[i]).sum::<f32>().abs() > 0.9) {
                p.mesh = Mesh::default();
                continue;
            }
            known.push((k, p.middle, way));
            p.mesh.texture = now.sheet;
            for q in &mut p.mesh.points {
                let inside = |v: f32, from: f32, n: u32, low: i32, high: i32| ((v - from) * n as f32 - low as f32) / (high - low).max(1) as f32;
                let (x, y) = (inside(q.uv[0], from[0], whole.width, of[0], of[2]), inside(q.uv[1], from[1], whole.height, of[1], of[3]));
                q.uv = [(k % ACROSS, x), (k / ACROSS, y)].map(|(k, v)| (k as f32 + (1.0 + v.clamp(0.0, 1.0) * (DOTS - 2) as f32) / DOTS as f32) / ACROSS as f32);
            }
        }
    });
}

/// Gives the pieces with holes their holes. `grade`: the last colours of the day.
pub(super) fn cut(game: &Game, fars: &mut [Source], pictures: &Pictures, grade: &[[f32; 3]; 3]) {
    let of: BTreeMap<String, usize> = fars.iter().flat_map(|s| &s.parts).map(|p| p.mesh.texture).collect::<BTreeSet<_>>().into_iter().map(|t| (pictures.at(t), t)).filter(|p| p.0.alpha == Alpha::Opaque)
        .filter_map(|(p, t)| Some((p.name.rsplit_once(' ')?.0.to_string(), t))).collect();
    for (file, texture) in of {
        let Some(whole) = texture::read(game, &file, 1 << 14, true).ok().filter(|w| w.rgba.iter().any(|p| p[3] < THERE)) else { continue };
        let Some(cut) = pictures.get(game, &file, Alpha::Cutout, 128) else { continue };
        let plan = plan(fars, texture, &whole, &pictures.at(cut).image);
        let own = |what: &str, mut image: Image| { image.mix(grade); pictures.add(&format!("{file} {what}"), image, Alpha::Cutout) };
        let sheet = if plan.boards.is_empty() { cut } else { own("boards", sheet(&whole, &plan.boards)) };
        let frames = if plan.frames.is_empty() { cut } else { own("frames", framed(&whole, &plan.frames)) };
        let before: Vec<Vec<Mesh>> = fars.par_iter().zip(&plan.shares).map(|(s, shares)| s.parts.iter().zip(shares).map(|p| if *p.1 > CUT { p.0.mesh.clone() } else { Mesh::default() }).collect()).collect();
        follow(fars, &plan, &whole, &Drawn { cut, sheet, frames });
        let images: HashMap<usize, _> = [cut, sheet, frames].map(|n| (n, pictures.at(n))).into();
        fars.par_iter_mut().zip(&before).for_each(|(s, before)| {
            for (p, b) in s.parts.iter_mut().zip(before).filter(|p| !p.1.triangles.is_empty() && !p.0.mesh.triangles.is_empty()) {
                p.gone = faint(b, &whole, &p.mesh, &images[&p.mesh.texture].image);
            }
        });
    }
}

/// The meshes as the game has them, for the judge: what shows clear texels has holes there. One piece may show another part of a picture than its
/// neighbour, so it is asked of each.
pub(super) fn holes(game: &Game, all: &mut [Vec<Mesh>], pictures: &Pictures) {
    const SIDE: u32 = 512;
    let of: BTreeSet<usize> = all.iter().flatten().map(|m| m.texture).collect();
    for t in of {
        let p = pictures.at(t);
        let Some(file) = p.name.rsplit_once(' ').map(|n| n.0).filter(|_| p.alpha == Alpha::Opaque) else { continue };
        let Some(whole) = texture::read(game, file, 1 << 14, true).ok().filter(|w| w.rgba.iter().any(|p| p[3] < THERE)) else { continue };
        let Ok(small) = texture::read(game, file, SIDE, true) else { continue };
        let cut = pictures.add(&format!("{file} for the judge"), small, Alpha::Cutout);
        all.par_iter_mut().flatten().filter(|m| m.texture == t && clear(m, &whole) > CUT).for_each(|m| m.texture = cut);
    }
}

/// The law: no opaque piece shows a texel that the game's own picture calls clear, but for this share of its texels at the edges (`CUT`).
/// Gives of each opaque piece of merged things that breaks it the middle and the share.
pub(super) fn dark(game: &Game, fars: &[Source], pictures: &Pictures) -> Vec<([f32; 3], f32)> {
    let mut wholes: HashMap<usize, Option<Image>> = HashMap::new();
    for t in fars.iter().flat_map(|s| &s.parts).map(|p| p.mesh.texture) {
        wholes.entry(t).or_insert_with(|| { let p = pictures.at(t); (p.alpha == Alpha::Opaque).then(|| texture::read(game, p.name.rsplit_once(' ')?.0, 1 << 14, true).ok()).flatten() });
    }
    fars.par_iter().flat_map_iter(|s| &s.parts).filter_map(|p| Some((p.middle, clear(&p.mesh, wholes[&p.mesh.texture].as_ref()?)))).filter(|p| p.1 > CUT).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: Drawn = Drawn { cut: 1, sheet: 2, frames: 3 };

    /// A picture of 64 x 32: on the left a wall, on the right a ball on clear ground that is nearly black.
    fn whole() -> Image {
        Image::from_fn(64, 32, |x, y| {
            let ball = (x as f32 - 47.5).hypot(y as f32 - 15.5) < 12.0;
            if x < 32 { [120, 100, 80, 255] } else if ball { [60, 140, 60, 255] } else { [4, 4, 4, 0] }
        })
    }

    fn quad(corners: [[f32; 3]; 4], low: [f32; 2], high: [f32; 2]) -> model::Part {
        four(corners, vec![[low[0], high[1]], [high[0], high[1]], [high[0], low[1]], [low[0], low[1]]])
    }

    fn four(corners: [[f32; 3]; 4], uvs: Vec<[f32; 2]>) -> model::Part {
        model::Part { texture: "far".into(), alpha: Alpha::Opaque, whole: false, blends: false, own: model::Own::NONE, glow: None, elsewhere: false, positions: corners.to_vec(), normals: vec![[0.0, 0.0, 1.0]; 4], uvs, colors: vec![[1.0; 3]; 4], triangles: vec![[0, 1, 2], [0, 2, 3]] }
    }

    /// A wall, and a tree of two crossed boards of which each is there for both sides, on a repetition of the picture.
    fn town() -> Source {
        let side = |x: f32, y: f32, off: f32, turned: bool| {
            let (a, b) = ([-x + off, -y - off], [x + off, y - off]);
            let q = [[a[0], a[1], 0.0], [b[0], b[1], 0.0], [b[0], b[1], 300.0], [a[0], a[1], 300.0]];
            if turned { [q[1], q[0], q[3], q[2]] } else { q }
        };
        let mut parts = vec![quad([[1000.0, 0.0, 0.0], [2000.0, 0.0, 0.0], [2000.0, 0.0, 800.0], [1000.0, 0.0, 800.0]], [0.0, 0.0], [0.5, 1.0])];
        for (x, y) in [(100.0, 0.0), (0.0, 100.0)] {
            parts.push(quad(side(x, y, 0.0, false), [0.5, -1.0], [1.0, 0.0]));
            parts.push(quad(side(x, y, 1.0, true), [0.5, -1.0], [1.0, 0.0]));
        }
        Source::of(model::Model { parts, ..Default::default() }, "town.nif", |_, _| Some(0))
    }

    /// The law that would have found the dark boards on the hills.
    #[test]
    fn no_opaque_piece_shows_what_is_clear() {
        let whole = whole();
        let breaks = |s: &Source| s.parts.iter().filter(|p| p.mesh.texture == 0 && clear(&p.mesh, &whole) > CUT).count();
        let mut town = [town()];
        assert_eq!(breaks(&town[0]), 4, "as the mesh says it");
        let plan = plan(&town, 0, &whole, &whole);
        assert_eq!(plan.boards, [[32, 0, 64, 32]]);
        follow(&mut town, &plan, &whole, &NOW);
        assert_eq!(breaks(&town[0]), 0);
        let of = |t: usize| town[0].parts.iter().filter(|p| p.mesh.texture == t && !p.mesh.triangles.is_empty()).count();
        assert_eq!([of(0), of(1), of(2)], [1, 0, 2], "the wall hides what is behind it, and each board is there once");
    }

    #[test]
    fn a_board_shows_the_same_from_its_sheet() {
        let whole = whole();
        let mut town = [town()];
        let plan = plan(&town, 0, &whole, &whole);
        let image = sheet(&whole, &plan.boards);
        let before = clear(&town[0].parts[1].mesh, &whole);
        follow(&mut town, &plan, &whole, &NOW);
        let boards: Vec<&Mesh> = town[0].parts.iter().map(|p| &p.mesh).filter(|m| m.texture == 2 && !m.triangles.is_empty()).collect();
        for m in boards {
            assert!((clear(m, &image) - before).abs() < 0.03, "{} instead of {before}", clear(m, &image));
            // The foot of it is at the lower edge of its place, its left where it was.
            let foot = m.points.iter().filter(|p| p.position[2] == 0.0).map(|p| p.uv[1]).fold(f32::MAX, f32::min);
            assert!((foot - 31.0 / 128.0).abs() < 1e-4, "{foot}");
        }
        // Nothing near black is left, not even where it is clear.
        assert!(image.rgba.iter().filter(|p| p[3] > 0 || p[0] > 0).all(|p| p[1] > 100));
    }

    #[test]
    fn a_piece_with_a_few_holes_is_cut_out_of_the_whole_picture() {
        let whole = whole();
        let part = |high: f32| quad([[0.0, 0.0, 0.0], [900.0, 0.0, 0.0], [900.0, 0.0, 300.0], [0.0, 0.0, 300.0]], [0.0, 0.0], [high, 1.0]);
        for (high, texture) in [(0.5, 0), (0.51, 0), (0.6, 1)] {
            let mut s = [Source::of(model::Model { parts: vec![part(high)], ..Default::default() }, "wall.nif", |_, _| Some(0))];
            let p = plan(&s, 0, &whole, &whole);
            assert!(p.boards.is_empty());
            follow(&mut s, &p, &whole, &NOW);
            assert_eq!(s[0].parts[0].mesh.texture, texture, "up to {high}: {:?}", p.shares);
        }
    }

    /// A tank on a round wall. Of the picture each side of the wall shows one slanting line, from the point of all its upper corners to that of all
    /// its lower ones, and it goes over clear ground.
    fn tower() -> Source {
        let round = |k: usize, r: f32, z: f32| { let a = k as f32 * std::f32::consts::TAU / 12.0; [r * a.cos(), r * a.sin(), z] };
        let ring = |r: f32, low: f32, high: f32, uvs: [[f32; 2]; 4]| (0..12).map(|k| four([round(k, r, low), round(k + 1, r, low), round(k + 1, r, high), round(k, r, high)], uvs.to_vec())).collect::<Vec<_>>();
        let mut parts = ring(480.0, 0.0, 1200.0, [[0.52, 0.02], [0.52, 0.02], [0.98, 0.06], [0.98, 0.06]]);
        parts.extend(ring(500.0, 1200.0, 1700.0, [[0.1, 0.9], [0.2, 0.9], [0.2, 0.1], [0.1, 0.1]]));
        Source::of(model::Model { parts, ..Default::default() }, "tower.nif", |_, _| Some(0))
    }

    /// On the hill over the town the upper part of a tower stood in the sky.
    #[test]
    fn a_side_that_shows_a_line_of_the_picture_has_no_holes() {
        let whole = whole();
        let mut s = [tower()];
        let plan = plan(&s, 0, &whole, &whole);
        follow(&mut s, &plan, &whole, &NOW);
        let cut: Vec<f32> = s[0].parts.iter().filter(|p| p.mesh.texture != 0 || p.mesh.triangles.is_empty()).map(|p| p.middle[2]).collect();
        assert!(cut.is_empty(), "{} of {} parts are cut out, at the heights {cut:?}", cut.len(), s[0].parts.len());
    }

    /// 1,024 x 512: a wall, a mast of thin bars, and leaves that are there for six texels of ten everywhere, so that a small picture has them all.
    fn thin() -> Image {
        Image::from_fn(1024, 512, |x, y| {
            let bar = (640..768).contains(&x) && (64..320).contains(&y) && (x % 32 < 4 || y % 32 < 4);
            let leaf = x >= 768 && (x * 7 + y * 3) % 10 < 6;
            if x < 512 { [120, 100, 80, 255] } else if bar { [90, 90, 90, 255] } else if leaf { [60, 140, 60, 255] } else { [4, 4, 4, 0] }
        })
    }

    /// Of a mast that stands 92 times in the land no dot was left, and what was on it stood in the sky.
    #[test]
    fn what_has_holes_is_there_in_the_picture_that_is_drawn() {
        let whole = thin();
        let small = texture::smaller(whole.clone(), 64);
        // Of two halves that hang together, or it would be a board and have its sheet.
        let mast = |x: f32, high: f32| {
            let half = |k: usize| quad([[x + 250.0 * k as f32, 0.0, 0.0], [x + 250.0 + 250.0 * k as f32, 0.0, 0.0], [x + 250.0 + 250.0 * k as f32, 0.0, 1000.0 * high], [x + 250.0 * k as f32, 0.0, 1000.0 * high]],
                [(640.0 + 64.0 * k as f32) / 1024.0, (320.0 - 256.0 * high) / 512.0], [(704.0 + 64.0 * k as f32) / 1024.0, 320.0 / 512.0]);
            let (mut one, two) = (half(0), half(1));
            one.triangles.extend(two.triangles.iter().map(|t| t.map(|i| i + 4)));
            (one.positions.extend(two.positions), one.normals.extend(two.normals), one.uvs.extend(two.uvs), one.colors.extend(two.colors));
            one
        };
        let leaves = quad([[5000.0, 0.0, 0.0], [5500.0, 0.0, 0.0], [5500.0, 0.0, 500.0], [5000.0, 0.0, 500.0]], [0.8, 0.1], [0.95, 0.9]);
        let mut s = [Source::of(model::Model { parts: vec![mast(0.0, 1.0), mast(2000.0, 0.5), leaves], ..Default::default() }, "mast.nif", |_, _| Some(0))];
        let plan = plan(&s, 0, &whole, &small);
        assert_eq!((s[0].parts.len(), plan.boards.len()), (3, 0));
        let before: Vec<Mesh> = s[0].parts.iter().map(|p| p.mesh.clone()).collect();
        follow(&mut s, &plan, &whole, &NOW);
        let sheet = framed(&whole, &plan.frames);
        for (p, b) in s[0].parts.iter().zip(&before) {
            let image = if p.mesh.texture == NOW.frames { &sheet } else { &small };
            let (was, is) = (there(b, &whole).0, there(&p.mesh, image).0);
            assert!(is >= was * 0.5, "of the part at {:?} {is} is left of {was}", p.middle);
        }
        assert_eq!(plan.frames.len(), 1, "both masts show the same: {:?}", plan.frames);
        // It shows the same bars at the same places.
        let (a, b) = (&before[0], &s[0].parts[0].mesh);
        let same = |m: &Mesh, i: &Image, k: usize| { let mix = |c: usize| { let f = [(k % 31) as f32 / 31.0, (k % 37) as f32 / 37.0]; let (l, h) = m.points.iter().fold(([9.0f32; 2], [-9.0f32; 2]), |(l, h), p| ([0, 1].map(|i| l[i].min(p.uv[i])), [0, 1].map(|i| h[i].max(p.uv[i])))); l[c] + (h[c] - l[c]) * (0.01 + 0.98 * f[c]) }; i.rgba[(mix(1) * i.height as f32) as usize * i.width as usize + (mix(0) * i.width as f32) as usize][3] >= THERE };
        let agree = (0..31 * 37).filter(|&k| same(a, &whole, k) == same(b, &sheet, k)).count() as f32 / (31.0 * 37.0);
        assert!(agree > 0.85, "{agree}");
    }

    #[test]
    fn frames_have_places_of_their_own() {
        let many: BTreeSet<Texels> = (0..40).map(|k| [k * 50, k % 7 * 100, k * 50 + 45, k % 7 * 100 + 90]).chain([[10, 10, 30, 95], [20, 80, 60, 200]]).collect();
        let f = frames(&many);
        assert_eq!(f.len(), 39, "two hang together with the first");
        let mut used = HashSet::new();
        for f in &f {
            for (x, y) in (0..f.dots[0] + 2).flat_map(|x| (0..f.dots[1] + 2).map(move |y| (x, y))) {
                let at = (f.at[0] + x - 1, f.at[1] + y - 1);
                assert!(at.0 < 128 && at.1 < 128 && used.insert(at), "{f:?} at {at:?}");
            }
        }
        assert!(many.iter().all(|t| f.iter().any(|f| f.of[0] <= t[0] && f.of[1] <= t[1] && f.of[2] >= t[2] && f.of[3] >= t[3])));
    }
}
