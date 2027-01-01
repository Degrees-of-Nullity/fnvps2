//! What lies on a wall, as a picture in its frame, is marked in a room file: the engine draws it some steps of the depth nearer than it is.
//!
//! The console's depth has 16 bits, and one of its steps is d x d / 393,000 units long at a distance d: 2 units at 890, where a picture that
//! stands 2 units before its wall is lost in it. Only the last word of a batch changes (format/room.md), so what one walks against, what can be
//! taken and what is seen from where stay as they are.
use std::collections::HashMap;

type V = [f32; 3];
/// It is at most so long and high: a picture, not a part of the house.
const LARGEST: f32 = 160.0;
/// It is at most so thick, and its face at most so far before the wall.
const THICK: f32 = 8.0;
const REACH: f32 = 12.0;
/// The part of its face that has a wall behind it.
const SHARE: f32 = 0.6;
/// Nothing that stays where it is may stand so close before more than this part of it.
const CLEAR: f32 = 10.0;
const COVERED: f32 = 0.03;
/// Four places of a triangle that are looked at.
const WHERE: [V; 4] = [[0.34, 0.33, 0.33], [0.8, 0.1, 0.1], [0.1, 0.8, 0.1], [0.1, 0.1, 0.8]];
/// A wall is so many times as large.
const LARGER: f32 = 2.0;

fn u32_at(d: &[u8], a: usize) -> Option<usize> { Some(u32::from_le_bytes(*d.get(a..a + 4)?.first_chunk()?) as usize) }
fn f32_at(d: &[u8], a: usize) -> Option<f32> { Some(f32::from_le_bytes(*d.get(a..a + 4)?.first_chunk()?)) }
fn less(a: V, b: V) -> V { std::array::from_fn(|i| a[i] - b[i]) }
fn dot(a: V, b: V) -> f32 { a[0] * b[0] + a[1] * b[1] + a[2] * b[2] }
fn cross(a: V, b: V) -> V { [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]] }

struct Triangle { at: [V; 3], batch: usize, piece: usize, up: V, area: f32 }
struct Piece { low: V, high: V, area: f32, triangles: Vec<usize> }

const BATCH: usize = 48;

fn triangles(d: &[u8]) -> Option<(Vec<Triangle>, usize, usize)> {
    let (batches, table, solid) = (u32_at(d, 12)?, u32_at(d, 24)?, u32_at(d, 52)?);
    let mut out = vec![];
    for b in 0..solid.min(batches) {
        let a = table + BATCH * b;
        let (packet, n, step) = (u32_at(d, a + 4)?, u32_at(d, a + 8)?, f32_at(d, a + 28)?);
        let mut begin = [0; 3];
        for (k, v) in begin.iter_mut().enumerate() { *v = ((f32_at(d, a + 16 + 4 * k)? / step) as i64 + (f32_at(d, a + 32 + 4 * k)? / step) as i64) >> 1 }
        let places = d.get(packet + 28..packet + 28 + 6 * n)?;
        let place = |k: usize| -> V { std::array::from_fn(|i| (begin[i] + i64::from(i16::from_le_bytes([places[6 * k + 2 * i], places[6 * k + 2 * i + 1]]))) as f32 * step) };
        for k in 0..n / 3 {
            let at = [place(3 * k), place(3 * k + 1), place(3 * k + 2)];
            let n = cross(less(at[1], at[0]), less(at[2], at[0]));
            let long = dot(n, n).sqrt();
            out.push(Triangle { at, batch: b, piece: 0, up: n.map(|v| v / long.max(1e-9)), area: long / 2.0 });
        }
    }
    Some((out, table, solid.min(batches)))
}

/// Triangles that share a corner and a texture are one piece.
fn pieces(all: &mut [Triangle], texture: impl Fn(usize) -> usize) -> Vec<Piece> {
    fn root(up: &mut [usize], mut i: usize) -> usize {
        while up[i] != i { up[i] = up[up[i]]; i = up[i] }
        i
    }
    let mut up: Vec<usize> = (0..all.len()).collect();
    let mut first: HashMap<(usize, [i32; 3]), usize> = HashMap::new();
    for (i, t) in all.iter().enumerate() {
        for p in t.at {
            let other = *first.entry((texture(t.batch), p.map(|v| (v * 16.0).round() as i32))).or_insert(i);
            let (a, b) = (root(&mut up, i), root(&mut up, other));
            up[a] = b;
        }
    }
    let (mut number, mut out): (HashMap<usize, usize>, Vec<Piece>) = (HashMap::new(), vec![]);
    for i in 0..all.len() {
        let r = root(&mut up, i);
        let p = *number.entry(r).or_insert_with(|| { out.push(Piece { low: [f32::MAX; 3], high: [f32::MIN; 3], area: 0.0, triangles: vec![] }); out.len() - 1 });
        all[i].piece = p;
        out[p].area += all[i].area;
        out[p].triangles.push(i);
        for q in all[i].at { for k in 0..3 { out[p].low[k] = out[p].low[k].min(q[k]); out[p].high[k] = out[p].high[k].max(q[k]) } }
    }
    out
}

/// How far behind `place` a triangle that faces the same way is.
fn behind(t: &Triangle, place: V, up: V, same: f32) -> Option<f32> {
    let along = dot(t.up, up);
    if along < same { return None }
    let far = dot(t.up, less(place, t.at[0])) / along;
    let q: V = std::array::from_fn(|i| place[i] - up[i] * far);
    (0..3).all(|i| dot(cross(less(t.at[(i + 1) % 3], t.at[i]), less(q, t.at[i])), t.up) >= 0.0).then_some(far)
}

/// For each piece: on how many surfaces it lies, one on the other, down to the wall; 0: on none.
fn layers(all: &[Triangle], pieces: &[Piece]) -> Vec<u8> {
    // What each lies on directly.
    let (on, ways): (Vec<Vec<usize>>, Vec<V>) = pieces.iter().enumerate().map(|(i, p)| {
        if (0..3).any(|k| p.high[k] - p.low[k] > LARGEST) { return (vec![], [0.0; 3]) }
        // The ways it could face: those of its largest triangles that do not look up or down, and where it is thin, for a frame of slanted bars.
        let mut large: Vec<usize> = p.triangles.clone();
        large.sort_by(|a, b| all[*b].area.total_cmp(&all[*a].area));
        let mut ways: Vec<V> = vec![];
        for t in large.iter().take(24) { let up = all[*t].up; if up[2].abs() < 0.3 && all[*t].area > 0.0 && ways.iter().all(|w| dot(*w, up) < 0.95) { ways.push(up) } }
        for k in 0..2 {
            if p.high[k] - p.low[k] <= THICK { for s in [1.0, -1.0] { let mut w = [0.0; 3]; w[k] = s; if ways.iter().all(|v| dot(*v, w) < 0.95) { ways.push(w) } } }
        }
        let near: Vec<usize> = (0..pieces.len()).filter(|&j| j != i && pieces[j].area > LARGER * p.area && (0..3).all(|k| p.low[k] <= pieces[j].high[k] + REACH && pieces[j].low[k] <= p.high[k] + REACH)).collect();
        for up in ways {
            let heights = || p.triangles.iter().flat_map(|t| all[*t].at).map(|q| dot(q, up));
            let (low, high) = (heights().fold(f32::MAX, f32::min), heights().fold(f32::MIN, f32::max));
            if high - low > THICK { continue }
            let (mut whole, mut lies, mut under) = (0.0, 0.0, vec![]);
            for t in p.triangles.iter().map(|t| &all[*t]).filter(|t| dot(t.up, up) > 0.5) {
                for w in WHERE {
                    let q: V = std::array::from_fn(|k| (0..3).map(|c| t.at[c][k] * w[c]).sum());
                    whole += t.area;
                    // The nearest at or behind it; one a little before it has come there when the room was reduced.
                    let hit = near.iter().flat_map(|&j| pieces[j].triangles.iter().map(move |u| (j, u))).filter_map(|(j, u)| Some((behind(&all[*u], q, up, 0.9)?, j)))
                        .filter(|h| h.0 > -1.0 && h.0 < REACH).min_by(|a, b| a.0.total_cmp(&b.0));
                    if let Some((_, j)) = hit { lies += t.area; if !under.contains(&j) { under.push(j) } }
                }
            }
            if whole > 0.0 && lies >= SHARE * whole { return (under, up) }
        }
        (vec![], [0.0; 3])
    }).unzip();
    fn deep(i: usize, on: &[Vec<usize>], out: &[bool], left: u8) -> u8 {
        if left == 0 || out[i] { return 0 }
        on[i].iter().map(|j| 1 + deep(*j, on, out, left - 1)).max().unwrap_or(0)
    }
    // What stands close before one of them would be hidden by it: then that one stays as it is, unless what stands there comes forward too.
    let before: Vec<Vec<(usize, f32)>> = pieces.iter().enumerate().map(|(i, p)| if on[i].is_empty() { vec![] } else { covers(all, pieces, i, p, ways[i]) }).collect();
    let batches = all.iter().map(|t| t.batch + 1).max().unwrap_or(0);
    let mut out = vec![false; pieces.len()];
    loop {
        // A batch comes forward as a whole, by what is least for all in it, and so does each piece.
        let own: Vec<u8> = (0..pieces.len()).map(|i| deep(i, &on, &out, 3)).collect();
        let mut of = vec![3; batches];
        all.iter().for_each(|t| of[t.batch] = of[t.batch].min(own[t.piece]));
        let now: Vec<u8> = pieces.iter().map(|p| p.triangles.iter().map(|t| of[all[*t].batch]).min().unwrap_or(0)).collect();
        // Of a piece in several batches some may come forward and some not: what stands before it counts for the one that comes most.
        let most: Vec<u8> = pieces.iter().map(|p| p.triangles.iter().map(|t| of[all[*t].batch]).max().unwrap_or(0)).collect();
        let gone: Vec<usize> = (0..pieces.len()).filter(|&i| most[i] > 0 && before[i].iter().filter(|b| now[b.0] < most[i]).map(|b| b.1).sum::<f32>() > COVERED).collect();
        if gone.is_empty() { return own }
        gone.iter().for_each(|i| out[*i] = true);
    }
}

/// What stands before the face of a piece, closer than CLEAR, and which part of the face each of them covers.
fn covers(all: &[Triangle], pieces: &[Piece], i: usize, p: &Piece, up: V) -> Vec<(usize, f32)> {
    let near = (0..pieces.len()).filter(|&j| j != i && (0..3).all(|k| p.low[k] <= pieces[j].high[k] + CLEAR && pieces[j].low[k] <= p.high[k] + CLEAR));
    let places: Vec<(V, f32)> = p.triangles.iter().map(|t| &all[*t]).filter(|t| dot(t.up, up) > 0.5).flat_map(|t| WHERE.map(|w| (std::array::from_fn(|k| (0..3).map(|c| t.at[c][k] * w[c]).sum()), t.area))).collect();
    let whole: f32 = places.iter().map(|q| q.1).sum();
    near.filter_map(|j| {
        let hidden = |q: &V| pieces[j].triangles.iter().any(|u| {
            let t = &all[*u];
            let along = dot(t.up, up);
            if along.abs() < 0.05 { return false }
            let far = dot(t.up, less(t.at[0], *q)) / along;
            let r: V = std::array::from_fn(|k| q[k] + up[k] * far);
            far > 0.05 && far < CLEAR && (0..3).all(|c| dot(cross(less(t.at[(c + 1) % 3], t.at[c]), less(r, t.at[c])), t.up) >= 0.0)
        });
        // And from there: a narrow bar lies between the places.
        let stands = |t: &Triangle| WHERE.iter().filter(|w| {
            let q: V = std::array::from_fn(|k| (0..3).map(|c| t.at[c][k] * w[c]).sum());
            p.triangles.iter().filter(|u| dot(all[**u].up, up) > 0.5).any(|u| behind(&all[*u], q, up, 0.5).is_some_and(|far| far > 0.05 && far < CLEAR))
        }).count() as f32 * t.area;
        let part = places.iter().filter(|q| hidden(&q.0)).map(|q| q.1).sum::<f32>().max(pieces[j].triangles.iter().map(|t| stands(&all[*t])).sum()) / whole;
        (part > 0.0).then_some((j, part))
    }).collect()
}

/// Marks the batches of a room file all of whose triangles lie on a wall. How many, and how many triangles that lie on one are in batches
/// with others and stay as they are. `None`: that is no room file.
pub fn mark(d: &mut [u8]) -> Option<(usize, usize)> {
    // The word and the number apart: as one value they stand in the program as the head of a room does, and package.py refuses that.
    if d.get(..4)? != b"ROOM" || u32_at(d, 4)? != 3 { return None }
    let (mut all, table, solid) = triangles(d)?;
    let textures: Vec<usize> = (0..solid).map(|b| u32_at(d, table + BATCH * b)).collect::<Option<_>>()?;
    let pieces = pieces(&mut all, |b| textures[b]);
    let layers = layers(&all, &pieces);
    let mut of: Vec<Option<u8>> = vec![None; solid];
    for t in &all { let l = layers[t.piece]; of[t.batch] = Some(of[t.batch].map_or(l, |o| o.min(l))) }
    let left = all.iter().filter(|t| layers[t.piece] > of[t.batch].unwrap_or(0)).count();
    let mut marked = 0;
    for (b, l) in of.iter().enumerate().filter_map(|(b, l)| Some((b, (*l)?))).filter(|l| l.1 > 0) {
        d.get_mut(table + BATCH * b + 44..table + BATCH * b + 48)?.copy_from_slice(&(u32::from(l) << 1).to_le_bytes());
        marked += 1;
    }
    Some((marked, left))
}

/// The same for the room files of a disc, packed or not; beside each other, for packing takes long. How many batches were marked.
pub fn on_disc(files: &mut [iso::File]) -> Result<usize, String> {
    std::thread::scope(|s| {
        let all: Vec<_> = files.iter_mut().filter(|f| f.name.starts_with("ROOM")).map(|f| s.spawn(move || -> Result<usize, String> {
            let is_packed = f.data.starts_with(b"PACK");
            let mut d = if is_packed { pack::unpack(&f.data)? } else { std::mem::take(&mut f.data) };
            let (marked, _) = mark(&mut d).ok_or_else(|| format!("{} is no room file", f.name))?;
            f.data = if is_packed { pack::pack(&d).unwrap_or(d) } else { d };
            Ok(marked)
        })).collect();
        all.into_iter().map(|t| t.join().unwrap()).sum()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use room::{Alpha, Collision, Image, Mesh, Point, Room};

    /// What faces +y and is so wide and high, from its lower left corner.
    fn sheet(texture: usize, at: V, wide: f32, high: f32) -> Mesh {
        let corner = |x: f32, z: f32| Point { position: [at[0] + x, at[1], at[2] + z], normal: [0.0, 1.0, 0.0], uv: [x / wide, z / high], color: [1.0; 3] };
        Mesh { texture, points: vec![corner(0.0, 0.0), corner(wide, 0.0), corner(wide, high), corner(0.0, high)], triangles: vec![[0, 2, 1], [0, 3, 2]] }
    }
    /// The marks of a room of such sheets, by their textures.
    fn marks(meshes: &[Mesh]) -> Vec<u32> {
        let textures = meshes.iter().map(|m| m.texture).max().unwrap() + 1;
        let image = Image::from_fn(8, 8, |_, _| [255; 4]).index(Alpha::Opaque);
        let mut d = Room::build([0.0, 200.0, 0.0], 0.0, vec![image; textures], meshes, Collision::build(&[]).unwrap()).write();
        let before = d.clone();
        mark(&mut d).unwrap();
        let (table, solid) = (u32_at(&d, 24).unwrap(), u32_at(&d, 52).unwrap());
        let mut out = vec![0; textures];
        for b in 0..solid {
            let a = table + BATCH * b;
            out[u32_at(&d, a).unwrap()] = u32_at(&d, a + 44).unwrap() as u32;
            d[a + 44..a + 48].fill(0);
        }
        assert!(d == before, "nothing else changes");
        out
    }

    /// 1.14.
    #[test]
    fn what_hangs_on_a_wall_is_marked_and_nothing_else() {
        let wall = || sheet(0, [-300.0, 0.0, 0.0], 600.0, 300.0);
        assert_eq!(marks(&[wall(), sheet(1, [0.0, 2.0, 100.0], 57.0, 40.0)]), [0, 2], "a picture");
        assert_eq!(marks(&[wall(), sheet(1, [0.0, 2.0, 100.0], 57.0, 40.0), sheet(2, [5.0, 3.0, 105.0], 20.0, 20.0)]), [0, 2, 4], "a sign on it");
        assert_eq!(marks(&[wall(), sheet(1, [0.0, 20.0, 100.0], 57.0, 40.0)]), [0, 0], "what stands before a wall");
        assert_eq!(marks(&[wall(), sheet(1, [0.0, 2.0, 50.0], 200.0, 100.0)]), [0, 0], "a part of the house");
        assert_eq!(marks(&[wall(), sheet(1, [280.0, 2.0, 100.0], 57.0, 40.0)]), [0, 0], "half of it has no wall behind it");
        // A curtain close before it is no part of the wall, and would be seen behind the picture from far away.
        assert_eq!(marks(&[wall(), sheet(1, [0.0, 2.0, 100.0], 57.0, 40.0), sheet(2, [-20.0, 6.0, 0.0], 50.0, 299.0)])[1], 0, "a curtain before it");
    }

    #[test]
    fn a_file_that_is_no_room_is_refused() {
        assert!(mark(&mut b"ROOM\x02\0\0\0".to_vec()).is_none() && mark(&mut Vec::new()).is_none());
        assert!(on_disc(&mut [iso::File { name: "ROOM00.DAT".into(), data: vec![0; 64] }]).is_err());
        assert_eq!(on_disc(&mut [iso::File { name: "CAST00.DAT".into(), data: vec![0; 64] }]), Ok(0));
    }
}
