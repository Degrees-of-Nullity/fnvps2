//! What lies on a surface, as a pane in its frame or a sign on its wall, stays before it however much that is reduced.

use crate::Mesh;
use rayon::prelude::*;
use std::collections::BTreeSet;

type V = [f32; 3];

/// So far behind it something may still lie on a surface.
const REACH: f32 = 24.0;
/// It lies on what is behind this much of it at least.
pub const SHARE: f32 = 0.3;
/// Nearer than this to each other they are at the same height, and the smaller one lies on the larger one.
const LEVEL: f32 = 0.01;

fn less(a: V, b: V) -> V {
    std::array::from_fn(|i| a[i] - b[i])
}
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn corners(m: &Mesh) -> impl Iterator<Item = [V; 3]> + '_ {
    m.triangles.iter().map(|t| t.map(|i| m.points[i as usize].position))
}

/// How one mesh lies on others.
#[derive(Debug, Clone, Default)]
pub struct Rest {
    /// The way it faces.
    pub up: V,
    /// How much room there is before it, up to what does not lie on it.
    pub clear: f32,
    /// Places of it that can be seen.
    places: Vec<V>,
    /// All that may come to cover them, and how far before each of them it always was; nothing: before none of them.
    pub by: Vec<(usize, Vec<f32>)>,
}

/// The way that all of a mesh faces, if there is one. (Also moving frames, which have sides, made the town less like the game, not more.)
pub fn facing(m: &Mesh) -> Option<V> {
    let normals: Vec<V> = corners(m).map(|[a, b, c]| cross(less(b, a), less(c, a))).collect();
    let sum = normals.iter().fold([0.0; 3], |s, n| std::array::from_fn(|i| s[i] + n[i]));
    let long = |v: V| dot(v, v).sqrt();
    let up = sum.map(|v| v / long(sum).max(1e-9));
    (long(sum) > 1e-6 && normals.iter().all(|n| dot(*n, up) >= 0.95 * long(*n))).then_some(up)
}

fn area(m: &Mesh) -> f32 {
    corners(m).map(|[a, b, c]| cross(less(b, a), less(c, a))).map(|n| dot(n, n).sqrt() / 2.0).sum()
}

fn bounds(m: &Mesh) -> [V; 2] {
    corners(m).flatten().fold([[f32::MAX; 3], [f32::MIN; 3]], |[l, h], p| [std::array::from_fn(|i| l[i].min(p[i])), std::array::from_fn(|i| h[i].max(p[i]))])
}
fn near(a: &[V; 2], b: &[V; 2]) -> bool {
    (0..3).all(|k| a[0][k] <= b[1][k] + REACH && b[0][k] <= a[1][k] + REACH)
}

/// Some sixty places all over it, none of them on an edge.
fn places(m: &Mesh) -> Vec<V> {
    let step = (area(m) / 30.0).sqrt().max(1e-3);
    corners(m).flat_map(|t| {
        let long = (0..3).map(|i| less(t[(i + 1) % 3], t[i])).map(|e| dot(e, e).sqrt()).fold(0.0, f32::max);
        let n = (long / step).ceil().clamp(1.0, 8.0) as usize;
        let at = move |u: f32, v: f32| -> V { std::array::from_fn(|i| t[0][i] + (t[1][i] - t[0][i]) * u + (t[2][i] - t[0][i]) * v) };
        (0..n).flat_map(move |i| (0..n - i).map(move |j| at((i as f32 + 1.0 / 3.0) / n as f32, (j as f32 + 1.0 / 3.0) / n as f32)))
    }).collect()
}

/// Whether something lies on a surface that is so far before it.
fn lies(before: f32, on_larger: bool) -> bool {
    before > -REACH && (before < -LEVEL || on_larger && before < LEVEL)
}

/// How far before a place the surfaces are that face the same way; less than nothing: behind it.
fn before(m: &Mesh, place: V, up: V) -> impl Iterator<Item = f32> + '_ {
    corners(m).filter_map(move |t| {
        let n = cross(less(t[1], t[0]), less(t[2], t[0]));
        let along = dot(n, up);
        if along < 0.2 * dot(n, n).sqrt() || along <= 0.0 {
            return None;
        }
        let far = dot(n, less(t[0], place)) / along;
        let q = std::array::from_fn(|i| place[i] + up[i] * far);
        (0..3).all(|i| dot(cross(less(t[(i + 1) % 3], t[i]), less(q, t[i])), n) >= 0.0).then_some(far)
    })
}

/// How much of a mesh that faces one way lies on something of the others.
pub fn share(m: &Mesh, others: &[&Mesh]) -> f32 {
    let Some(up) = facing(m) else { return 0.0 };
    let (own, places) = (bounds(m), places(m));
    let others: Vec<(&Mesh, bool)> = others.iter().filter(|o| near(&own, &bounds(o))).map(|o| (*o, area(o) > area(m))).collect();
    let on = places.iter().filter(|p| {
        let found: Vec<(f32, bool)> = others.iter().flat_map(|(o, larger)| before(o, **p, up).map(move |h| (h, *larger))).collect();
        found.iter().any(|(h, larger)| lies(*h, *larger)) && found.iter().all(|(h, _)| *h < LEVEL || *h >= REACH)
    });
    on.count() as f32 / places.len() as f32
}

/// Which of these meshes lie on others of them, and how. Those without triangles are left out.
pub fn rests(all: &[&Mesh]) -> Vec<Option<Rest>> {
    let boxes: Vec<[V; 2]> = all.iter().map(|m| bounds(m)).collect();
    let areas: Vec<f32> = all.iter().map(|m| area(m)).collect();
    // How it lies, what on, and how much room there is before it up to each of the others.
    let one = |i: usize| -> Option<(Rest, Vec<usize>, Vec<(usize, f32)>)> {
        let up = facing(all[i])?;
        let near: Vec<usize> = (0..all.len()).filter(|&j| j != i && near(&boxes[i], &boxes[j])).collect();
        let places = places(all[i]);
        let (mut seen, mut open, mut under, mut room, mut some) = (vec![], vec![vec![]; near.len()], vec![0; near.len()], vec![f32::MAX; near.len()], 0);
        for p in &places {
            let found: Vec<(bool, f32)> = near.iter().map(|&j| {
                let heights = || before(all[j], *p, up);
                (heights().any(|h| lies(h, areas[j] > areas[i])), heights().filter(|h| *h >= LEVEL).fold(f32::MAX, f32::min))
            }).collect();
            room.iter_mut().zip(&found).for_each(|(r, f)| *r = r.min(f.1));
            if found.iter().any(|f| f.1 < REACH) {
                continue; // this place cannot be seen
            }
            seen.push(*p);
            some += usize::from(found.iter().any(|f| f.0));
            for ((o, u), f) in open.iter_mut().zip(&mut under).zip(&found) {
                o.push(f.1);
                *u += usize::from(f.0);
            }
        }
        if (some as f32) < SHARE * places.len() as f32 {
            return None;
        }
        // A narrow bar may lie between the places.
        for (r, &j) in room.iter_mut().zip(&near) {
            let middles = corners(all[j]).filter(|t| dot(cross(less(t[1], t[0]), less(t[2], t[0])), up) > 0.0).map(|t| std::array::from_fn(|k| (t[0][k] + t[1][k] + t[2][k]) / 3.0));
            *r = middles.flat_map(|p| before(all[i], p, up)).filter(|h| *h < -LEVEL).fold(*r, |r, h| r.min(-h));
        }
        let on = near.iter().zip(under).filter(|(_, n)| *n as f32 >= SHARE * places.len() as f32).map(|(&j, _)| j).collect();
        let open = open.into_iter().map(|o| if o.iter().all(|h| *h == f32::MAX) { vec![] } else { o });
        Some((Rest { up, clear: f32::MAX, places: seen, by: near.iter().copied().zip(open).collect() }, on, near.into_iter().zip(room).collect()))
    };
    let mut found: Vec<_> = (0..all.len()).into_par_iter().map(one).collect();
    // What lies on a thing comes forward with it: it neither covers it nor is in its way.
    let on: Vec<Vec<usize>> = found.iter().map(|f| f.as_ref().map_or(vec![], |f| f.1.clone())).collect();
    for (i, (rest, own, room)) in found.iter_mut().enumerate().filter_map(|(i, f)| Some((i, f.as_mut()?))) {
        let goes_with = |j: usize| on[j].contains(&i) && !own.contains(&j);
        rest.by.retain(|b| !goes_with(b.0));
        rest.clear = room.iter().filter(|r| !on[r.0].contains(&i)).fold(f32::MAX, |c, r| c.min(r.1));
    }
    found.into_iter().map(|f| f.map(|f| f.0)).collect()
}

impl Rest {
    /// How far `now`, which is what is left of the k-th in `by`, is before the places at most. `None`: behind and before none of them.
    pub fn over(&self, k: usize, now: &Mesh) -> Option<f32> {
        let open = &self.by[k].1;
        let far = |i: usize| open.get(i).map_or(f32::MAX, |o| o / 2.0);
        self.places.iter().enumerate().flat_map(|(i, p)| before(now, *p, self.up).filter(move |h| *h < far(i))).reduce(f32::max)
    }
}

/// How far each has to come forward so that it is `gap` before all that may cover it. `over(i, k)`: how far the k-th in its `by` is
/// before it now; `None`: that is not there.
pub fn forward(rests: &[Option<Rest>], gap: impl Fn(usize) -> f32, over: impl Fn(usize, usize) -> Option<f32>) -> Vec<f32> {
    fn one(i: usize, rests: &[Option<Rest>], gap: &impl Fn(usize) -> f32, over: &impl Fn(usize, usize) -> Option<f32>, known: &mut [Option<f32>], round: &mut BTreeSet<usize>) -> f32 {
        let (Some(rest), true) = (&rests[i], known[i].is_none()) else { return known[i].unwrap_or(0.0) };
        if !round.insert(i) {
            return 0.0; // they lie on each other
        }
        let gap_here = gap(i).min(rest.clear / 2.0);
        let most = (0..rest.by.len()).filter_map(|k| Some(over(i, k)? + one(rest.by[k].0, rests, gap, over, known, round) + gap_here)).fold(0.0, f32::max);
        round.remove(&i);
        known[i] = Some(most);
        most
    }
    let mut known = vec![None; rests.len()];
    (0..rests.len()).map(|i| one(i, rests, &gap, &over, &mut known, &mut BTreeSet::new())).collect()
}

/// After `all` were reduced to `now`: what lies on something comes forward until it is `gap` before it, as far as there is room, unless
/// `held` says that it has to stay. How many moved.
pub fn keep_before(all: &[Mesh], now: &mut [Mesh], gap: f32, held: impl Fn(usize) -> bool) -> usize {
    let rests = rests(&all.iter().collect::<Vec<_>>());
    let ways = forward(&rests, |_| gap, |i, k| {
        let r = rests[i].as_ref().filter(|_| !held(i))?;
        r.over(k, &now[r.by[k].0])
    });
    let mut moved = 0;
    for ((m, r), way) in now.iter_mut().zip(&rests).zip(ways) {
        let (Some(r), true) = (r, way > 0.0) else { continue };
        m.points.iter_mut().for_each(|p| (0..3).for_each(|i| p.position[i] += r.up[i] * way));
        moved += 1;
    }
    moved
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Point;

    /// A square of 2 x `r` around (x, 0, z) that lies at y and is seen from where y is smaller.
    fn square(x: f32, y: f32, z: f32, r: f32) -> Mesh {
        let point = |p: [f32; 2]| Point { position: [x + p[0], y, z + p[1]], normal: [0.0, -1.0, 0.0], uv: p, color: [1.0; 3] };
        Mesh { texture: 0, points: [[-r, -r], [-r, r], [r, r], [r, -r]].map(point).to_vec(), triangles: vec![[0, 2, 1], [0, 3, 2]] }
    }
    fn turned(m: &Mesh) -> Mesh {
        Mesh { triangles: m.triangles.iter().map(|t| [t[0], t[2], t[1]]).collect(), ..m.clone() }
    }
    /// How far each comes forward when these are left of them, each 1 before what it lies on.
    fn moved(all: &[Mesh], now: &[Mesh]) -> Vec<f32> {
        let rests = rests(&all.iter().collect::<Vec<_>>());
        forward(&rests, |_| 1.0, |i, k| rests[i].as_ref().and_then(|r| r.over(k, &now[r.by[k].0])))
    }
    fn close(a: &[f32], b: &[f32]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-3)
    }

    #[test]
    fn what_lies_on_a_wall_stays_before_it() {
        let (wall, sign, note) = (square(0.0, 0.0, 0.0, 200.0), square(10.0, -2.0, 0.0, 50.0), square(10.0, -3.0, 0.0, 10.0));
        let all = [wall.clone(), sign.clone(), note.clone()];
        let rests = rests(&all.iter().collect::<Vec<_>>());
        let by = |i: usize| rests[i].as_ref().map(|r| r.by.iter().map(|o| o.0).collect::<Vec<_>>());
        assert_eq!((by(0), by(1), by(2)), (None, Some(vec![0]), Some(vec![0, 1])));
        assert_eq!(rests[1].as_ref().unwrap().up, [0.0, -1.0, 0.0]);
        // Far enough before the wall already: nothing moves. Then the wall comes 5 forward, and what lies on the sign goes with it.
        assert!(close(&moved(&all, &all), &[0.0, 0.0, 0.0]));
        assert!(close(&moved(&all, &[square(0.0, -5.0, 0.0, 200.0), sign.clone(), note.clone()]), &[0.0, 4.0, 4.0]));
        assert!((share(&sign, &[&wall]) - 1.0).abs() < 1e-3 && share(&sign, &[]) == 0.0 && share(&wall, &[&sign]) == 0.0);
        // Nearer to it than it has to be, and at the same height as it.
        assert!(close(&moved(&[wall.clone(), square(0.0, 0.0, 0.0, 50.0)], &[wall.clone(), square(0.0, 0.0, 0.0, 50.0)]), &[0.0, 1.0]));
        assert!(close(&moved(&[wall.clone(), square(0.0, -0.25, 0.0, 50.0)], &[wall.clone(), square(0.0, -0.25, 0.0, 50.0)]), &[0.0, 0.75]));
    }

    #[test]
    fn what_does_not_lie_on_a_wall_is_left_alone() {
        let wall = square(0.0, 0.0, 0.0, 200.0);
        let forward_wall = square(0.0, -5.0, 0.0, 200.0);
        // Behind the wall, farther before it than something lies, beside it, facing it, or with two sides.
        let mut two = square(0.0, -2.0, 0.0, 50.0);
        two.triangles.extend(turned(&two).triangles);
        for other in [square(0.0, 2.0, 0.0, 50.0), square(0.0, -30.0, 0.0, 50.0), square(400.0, -2.0, 0.0, 50.0), turned(&square(0.0, -2.0, 0.0, 50.0)), two] {
            let all = [wall.clone(), other.clone()];
            assert!(rests(&all.iter().collect::<Vec<_>>())[1].is_none() && share(&all[1], &[&wall]) == 0.0);
            assert!(close(&moved(&all, &[forward_wall.clone(), other]), &[0.0, 0.0]));
        }
        // Before the back of a wall that is seen from its other side only.
        assert!(rests(&[&turned(&wall), &square(0.0, -2.0, 0.0, 50.0)])[1].is_none());
        // A box without a back: its sides would come out of the wall.
        let mut open_box = square(0.0, -2.0, 0.0, 50.0);
        let (n, side) = (open_box.points.len() as u32, |x: f32, y: f32, z: f32| Point { position: [x, y, z], normal: [1.0, 0.0, 0.0], uv: [y, z], color: [1.0; 3] });
        open_box.points.extend([side(50.0, 0.0, -50.0), side(50.0, 0.0, 50.0), side(50.0, -2.0, 50.0), side(50.0, -2.0, -50.0)]);
        open_box.triangles.extend([[n, n + 1, n + 2], [n, n + 2, n + 3]]);
        assert!(rests(&[&wall, &open_box])[1].is_none());
        // Only a little of it hangs over the edge of the wall, or nearly all.
        assert!(rests(&[&wall, &square(220.0, -2.0, 0.0, 50.0)])[1].is_some());
        assert!(rests(&[&wall, &square(240.0, -2.0, 0.0, 50.0)])[1].is_none());
    }

    #[test]
    fn a_thing_does_not_come_before_what_covers_it() {
        // A pane 1 behind a narrow bar that belongs to something larger beside it.
        let (wall, pane, mut bar) = (square(0.0, 0.0, 0.0, 200.0), square(0.0, -0.25, 0.0, 50.0), square(0.0, -1.25, 0.0, 5.0));
        bar.points.extend(square(100.0, -1.25, 0.0, 40.0).points);
        bar.triangles.extend([[4, 6, 5], [4, 7, 6]]);
        let all = [wall.clone(), pane.clone(), bar.clone()];
        let rest = rests(&all.iter().collect::<Vec<_>>())[1].clone().unwrap();
        assert!((rest.clear - 1.0).abs() < 1e-3, "{}", rest.clear);
        assert!(close(&moved(&all, &all)[1..2], &[0.25]), "half of the way to the bar: {:?}", moved(&all, &all));
        // The wall has a second skin 10 before the pane at one side: that is no reason to come out of it.
        let mut skin = square(100.0, -10.25, 0.0, 40.0);
        skin.points.extend(wall.points.iter().cloned());
        skin.triangles.extend(wall.triangles.iter().map(|t| t.map(|i| i + 4)));
        let all = [skin.clone(), square(30.0, -0.25, 0.0, 50.0)];
        assert!(close(&moved(&all, &all), &[0.0, 0.75]));
        // Nor is a part of the wall that stands 30 before it, so far that one can see the pane behind it.
        skin.points[..4].iter_mut().for_each(|p| p.position[1] = -30.25);
        let all = [skin.clone(), square(30.0, -0.25, 0.0, 50.0)];
        assert!(close(&moved(&all, &all), &[0.0, 0.75]));
        // A frame that is 3 before the pane at one side sinks to 1 before it. There the pane is not seen, and it need not come out.
        let pane = square(0.0, -2.0, 0.0, 50.0);
        let all = [wall.clone(), pane.clone(), square(80.0, -5.0, 0.0, 50.0)];
        assert!(close(&moved(&all, &[wall.clone(), pane, square(80.0, -3.0, 0.0, 50.0)])[..2], &[0.0, 0.0]));
    }

    #[test]
    fn a_sign_in_a_hollow_is_seen_after_reducing() {
        // The wall has a hollow 6 deep, and the sign lies in it. Flattened, the wall is before the sign.
        let point = |x: f32, y: f32, z: f32| Point { position: [x, y, z], normal: [0.0, -1.0, 0.0], uv: [x / 90.0, z / 90.0], color: [1.0; 3] };
        let mut wall = Mesh::default();
        let ring = |r: f32, y: f32| [point(-r, y, -r), point(-r, y, r), point(r, y, r), point(r, y, -r)];
        let (out, edge, back) = (ring(60.0, 0.0), ring(51.0, 0.0), ring(51.0, 6.0));
        let mut quad = |c: [Point; 4]| {
            let n = wall.points.len() as u32;
            wall.points.extend(c);
            wall.triangles.extend([[n, n + 2, n + 1], [n, n + 3, n + 2]]);
        };
        for (i, k) in (0..4).map(|i| (i, (i + 1) % 4)) {
            quad([out[i], out[k], edge[k], edge[i]]);
            quad([edge[i], edge[k], back[k], back[i]]);
        }
        quad(back);
        let all = [wall.weld(), square(0.0, 5.5, 0.0, 50.0)];
        let reduced: Vec<Mesh> = all.iter().map(|m| m.simplify_piece(12.0, &[])).collect();
        let hidden = |now: &[Mesh]| places(&now[1]).iter().filter(|p| before(&now[0], **p, [0.0, -1.0, 0.0]).any(|h| h > -0.5)).count();
        assert!(hidden(&reduced) > 30, "it would be seen anyway: {}", hidden(&reduced));
        let mut now = reduced.clone();
        assert_eq!((keep_before(&all, &mut now, 1.0, |_| false), hidden(&now)), (1, 0));
        assert_eq!(now[0].points.iter().map(|p| p.position).collect::<Vec<_>>(), reduced[0].points.iter().map(|p| p.position).collect::<Vec<_>>());
        now.clone_from(&reduced);
        assert_eq!(keep_before(&all, &mut now, 1.0, |i| i == 1), 0);
    }

    #[test]
    fn two_that_lie_on_each_other_come_to_an_end() {
        // Each has a half behind the other's.
        let step = |x: f32, y: f32| {
            let (mut a, b) = (square(x, y, 0.0, 50.0), square(x + 100.0, -y, 0.0, 50.0));
            a.points.extend(b.points);
            a.triangles.extend(b.triangles.iter().map(|t| t.map(|i| i + 4)));
            a
        };
        let all = [step(0.0, 2.0), step(0.0, -2.0)];
        let rests = rests(&all.iter().collect::<Vec<_>>());
        assert!(rests.iter().all(|r| r.is_some()));
        assert!(moved(&all, &all).iter().all(|m| m.is_finite()));
    }
}
