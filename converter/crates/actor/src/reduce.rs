//! From everything that is drawn of an actor to what the console can move: fewer bones, two of them
//! a point, fewer triangles.

use crate::maths::{cross, length, sub, V3};
use crate::shape::{at, Holds};
use gamedata::Transform;
use meshopt::{SimplifyOptions, SimplifyVertex, VertexDataAdapter};
use std::collections::HashMap;

/// What gives up triangles by itself, so that a coat does not take them from the eyes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Face,
    Eye,
    /// Inside of it: teeth, tongue and what is behind them.
    Mouth,
    Hair,
    /// Something that touches nothing else, such as what is worn on an arm.
    Thing,
    /// Meat cap closing a severed stump or piece end; simplified separately per `(part, cap kind)`.
    Cap,
    Rest,
}

#[derive(Debug, Clone)]
pub struct Vertex {
    /// Where it is while nothing moves, for telling which vertices are one.
    pub position: V3,
    /// The same where what is looked at is drawn larger.
    pub drawn: V3,
    pub normal: V3,
    pub uv: [f32; 2],
    pub color: V3,
    pub texture: usize,
    pub holds: Holds,
    pub group: Group,
    /// Never given up.
    pub keep: bool,
    /// How far it goes in the head's own space when the mouth is wide open, and when the eyes are shut.
    pub shift: [V3; 2],
    /// Of a face: the one in its place on the other half, itself in the middle; and how far to the right it is.
    pub other: Option<(u32, f32)>,
}

#[derive(Debug, Clone, Default)]
pub struct Body {
    pub vertices: Vec<Vertex>,
    pub triangles: Vec<[u32; 3]>,
    /// Packed `ActorBatch::zero` severing tags parallel to `triangles` (empty = all `0`, law 21.33).
    pub tri_tags: Vec<u32>,
}

/// How many units of movement a normal or a texture coordinate that is wrong by 1 counts as, and
/// a unit of movement in one of the poses.
const NORMAL_WEIGHT: f32 = 0.5;
const UV_WEIGHT: f32 = 40.0;
const POSE_WEIGHT: f32 = 0.4;
/// The same for a unit that the mouth opens or a lid falls: few points do all of that, and everybody looks at them.
const SHIFT_WEIGHT: f32 = 1.0;
/// Moving a vertex to another bone may cost this much, in units, in any pose without asking.
const FREE: f32 = 0.35;
/// Less than this on a second bone is not worth its time.
const LEAST_WEIGHT: f32 = 0.12;
/// How much, as a part of the whole size.
const FATTER: f32 = 0.01;
/// The rims of a neck and of a head are so near, in units.
const TOUCHING: f32 = 0.3;

impl Body {
    fn areas(&self) -> Vec<f32> {
        let mut out = vec![0.0; self.vertices.len()];
        for t in &self.triangles {
            let p = t.map(|i| self.vertices[i as usize].position);
            let a = length(cross(sub(p[1], p[0]), sub(p[2], p[0]))) / 6.0;
            t.iter().for_each(|&i| out[i as usize] += a);
        }
        out
    }

    /// Vertices at the same place, of one shape or of two that meet, hang on the same bones: no
    /// gap opens between them.
    pub fn join(&mut self) {
        let mut known: HashMap<[i32; 3], usize> = HashMap::new();
        for i in 0..self.vertices.len() {
            let first = *known.entry(self.vertices[i].position.map(|v| (v * 40.0).round() as i32)).or_insert(i);
            if first != i {
                self.vertices[i].holds = self.vertices[first].holds.clone();
                self.vertices[i].position = self.vertices[first].position;
            }
        }
    }

    /// The parts of the rest that touch no other one become things. `part`: of each vertex, which file it is from.
    pub fn things(&mut self, part: &[usize]) {
        let mut there: HashMap<[u32; 3], usize> = HashMap::new();
        let mut touching = std::collections::BTreeSet::new();
        for (v, &p) in self.vertices.iter().zip(part).filter(|(v, _)| v.group == Group::Rest) {
            let first = *there.entry(v.position.map(|x| (x + 0.0).to_bits())).or_insert(p);
            if first != p { touching.extend([first, p]) }
        }
        self.vertices.iter_mut().zip(part).filter(|(v, p)| v.group == Group::Rest && !touching.contains(p)).for_each(|(v, _)| v.group = Group::Thing);
    }

    /// The body keeps the points where what is left of the face touches it: between two rims that lost different ones there is a gap.
    pub fn keep_neck(&mut self) {
        let face: Vec<V3> = self.triangles.iter().flatten().map(|&i| &self.vertices[i as usize]).filter(|v| v.group == Group::Face).map(|v| v.position).collect();
        self.vertices.iter_mut().filter(|v| v.group == Group::Rest && face.iter().any(|p| length(sub(*p, v.position)) < TOUCHING)).for_each(|v| v.keep = true);
    }

    /// Of the surface that is not a head's: the part that is things.
    pub fn share_of_things(&self) -> f32 {
        let areas = self.areas();
        let sum = |group: Group| self.vertices.iter().zip(&areas).filter(|(v, _)| v.group == group).map(|(_, a)| a).sum::<f32>();
        sum(Group::Thing) / (sum(Group::Thing) + sum(Group::Rest)).max(1e-6)
    }

    /// Gives up the bones that matter least, until `most` are left and no other is nearly free.
    /// What hung on one hangs on the next bone above it, as it is in the first of the `poses`.
    /// Gives the bones that are left.
    pub fn fold(&mut self, parents: &[Option<usize>], poses: &[Vec<Transform>], keep: &[usize], most: usize) -> Vec<usize> {
        let areas = self.areas();
        let total: f32 = areas.iter().sum();
        let moved = |from: usize, to: usize| poses[0][to].inverse().after(&poses[0][from]);
        loop {
            let mut on: HashMap<usize, Vec<(f32, f32, V3)>> = HashMap::new();
            for (v, a) in self.vertices.iter().zip(&areas) {
                v.holds.iter().for_each(|h| on.entry(h.0).or_default().push((*a, h.1, h.2)));
            }
            let mut bones: Vec<usize> = on.keys().copied().chain(keep.iter().copied()).collect();
            bones.sort_unstable();
            bones.dedup();
            // For each: the most it moves anything wrong, and the mean over the whole body.
            let cost = |b: usize| -> Option<(f32, f32, usize, usize)> {
                let mut above = parents[b];
                while let Some(p) = above.filter(|p| !on.contains_key(p)) {
                    above = parents[p];
                }
                let to = above?;
                let into = moved(b, to);
                let (mut worst, mut sum) = (0.0f32, 0.0f32);
                for (area, weight, p) in &on[&b] {
                    let q = into.place(*p);
                    let far = poses.iter().map(|w| length(sub(w[b].place(*p), w[to].place(q)))).fold(0.0, f32::max) * weight;
                    worst = worst.max(far);
                    sum += area * far * far;
                }
                // A claw is little surface, but it is seen when it stretches.
                Some(((sum / total.max(1e-6)).sqrt() + worst * 0.05, worst, b, to))
            };
            let costs: Vec<_> = bones.iter().filter(|b| !keep.contains(b) && on.contains_key(b)).filter_map(|&b| cost(b)).collect();
            let least = if bones.len() > most { costs.iter().min_by(|a, b| a.0.total_cmp(&b.0)) } else { costs.iter().filter(|c| c.1 < FREE).min_by(|a, b| a.1.total_cmp(&b.1)) };
            let Some(&(_, _, from, to)) = least else { return bones };
            let into = moved(from, to);
            for h in self.vertices.iter_mut().flat_map(|v| &mut v.holds).filter(|h| h.0 == from) {
                (h.0, h.2) = (to, into.place(h.2));
            }
        }
    }

    /// At most two bones a vertex, each once.
    pub fn two_bones(&mut self) {
        for v in &mut self.vertices {
            let mut sums: Vec<(usize, f32, V3)> = vec![];
            for h in &v.holds {
                match sums.iter_mut().find(|s| s.0 == h.0) {
                    Some(s) => {
                        let sum = s.1 + h.1;
                        s.2 = std::array::from_fn(|k| (s.2[k] * s.1 + h.2[k] * h.1) / sum);
                        s.1 = sum;
                    }
                    None => sums.push(*h),
                }
            }
            sums.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(&b.0)));
            sums.truncate(2);
            if sums.len() == 2 && sums[1].1 / (sums[0].1 + sums[1].1) < LEAST_WEIGHT {
                sums.pop();
            }
            let sum: f32 = sums.iter().map(|s| s.1).sum();
            sums.iter_mut().for_each(|s| s.1 /= sum);
            v.holds = sums;
        }
    }

    /// Shares equal vertices and drops triangles without area.
    pub fn weld(&mut self) {
        let mut known: HashMap<(usize, bool, [u32; 11]), u32> = HashMap::new();
        let mut kept: Vec<Vertex> = vec![];
        let map: Vec<u32> = self.vertices.iter().map(|v| {
            let key: Vec<u32> = v.position.iter().chain(&v.uv).chain(v.shift.as_flattened()).map(|v| (v + 0.0).to_bits()).collect();
            *known.entry((v.texture, v.group == Group::Cap, std::array::from_fn(|i| key[i]))).or_insert_with(|| {
                kept.push(v.clone());
                kept.len() as u32 - 1
            })
        }).collect();
        let place = |i: u32| kept[i as usize].position;
        let has_tags = self.tri_tags.len() == self.triangles.len();
        let mut tris = Vec::with_capacity(self.triangles.len());
        let mut tags = Vec::with_capacity(if has_tags { self.tri_tags.len() } else { 0 });
        for (idx, t) in self.triangles.iter().enumerate() {
            let m = t.map(|i| map[i as usize]);
            if place(m[0]) != place(m[1]) && place(m[1]) != place(m[2]) && place(m[2]) != place(m[0]) {
                tris.push(m);
                if has_tags {
                    tags.push(self.tri_tags[idx]);
                }
            }
        }
        self.triangles = tris;
        if has_tags {
            self.tri_tags = tags;
        }
        self.renumber(kept, &map);
    }

    /// Places of what hangs together, by its places, and is `of` one kind all over.
    pub fn alone(&self, of: impl Fn(&Vertex) -> bool) -> std::collections::HashSet<[u32; 3]> {
        let mut known: HashMap<[u32; 3], usize> = HashMap::new();
        let place: Vec<usize> = self.vertices.iter().map(|v| { let n = known.len(); *known.entry(v.position.map(|x| (x + 0.0).to_bits())).or_insert(n) }).collect();
        let mut up: Vec<usize> = (0..known.len()).collect();
        fn top(up: &mut [usize], mut i: usize) -> usize {
            while up[i] != i { up[i] = up[up[i]]; i = up[i] }
            i
        }
        for t in &self.triangles {
            for j in 1..3 { let (a, b) = (top(&mut up, place[t[0] as usize]), top(&mut up, place[t[j] as usize])); up[a] = b }
        }
        let mut all = vec![true; up.len()];
        for t in self.triangles.iter().flatten() { let a = top(&mut up, place[*t as usize]); all[a] &= of(&self.vertices[*t as usize]) }
        known.into_iter().filter(|(_, i)| all[top(&mut up, *i)]).map(|(p, _)| p).collect()
    }

    /// Reduces each distinct meat-cap partition (`torso_cap` bit 3 / `piece_cap` bit 4) to about `per_cap` triangles
    /// so caps stay small without being pruned away or charging against the body budget. Those that `may` not be reduced stay as they are.
    pub fn lessen_caps(&mut self, per_cap: usize, may: impl Fn(u32) -> bool) {
        if self.tri_tags.len() != self.triangles.len() {
            return;
        }
        let mut keep_tris = Vec::with_capacity(self.triangles.len());
        let mut keep_tags = Vec::with_capacity(self.tri_tags.len());
        let mut caps: std::collections::BTreeMap<u32, Vec<[u32; 3]>> = std::collections::BTreeMap::new();
        for (&t, &tag) in self.triangles.iter().zip(&self.tri_tags) {
            if tag & (8 | 16) != 0 {
                caps.entry(tag).or_default().push(t);
            } else {
                keep_tris.push(t);
                keep_tags.push(tag);
            }
        }
        if caps.is_empty() {
            return;
        }
        let places: Vec<V3> = self.vertices.iter().map(|v| v.position).collect();
        let adapter = VertexDataAdapter::new(meshopt::typed_to_bytes(&places), 12, 0).expect("three floats a point");
        for (tag, tris) in caps {
            let reduced = if tris.len() > per_cap && per_cap > 0 && may(tag) {
                let mut err = 0.0;
                let out = meshopt::simplify(tris.as_flattened(), &adapter, per_cap * 3, 1e6, SimplifyOptions::ErrorAbsolute | SimplifyOptions::Permissive, Some(&mut err));
                let r = out.as_chunks::<3>().0.to_vec();
                if r.is_empty() { tris } else { r }
            } else {
                tris
            };
            keep_tags.resize(keep_tags.len() + reduced.len(), tag);
            keep_tris.extend(reduced);
        }
        self.triangles = keep_tris;
        self.tri_tags = keep_tags;
        self.compact();
    }

    /// Vertices whose position is shared by at least two distinct non-cap severing tags (locked to prevent seam cracks).
    fn part_boundaries(&self) -> Vec<bool> {
        let mut seen: HashMap<[u32; 3], u32> = HashMap::new();
        for (t, &tag) in self.triangles.iter().zip(&self.tri_tags) {
            if tag & (8 | 16) != 0 {
                continue;
            }
            for &i in t {
                let key = self.vertices[i as usize].position.map(|v| (v + 0.0).to_bits());
                seen.entry(key).and_modify(|prev| {
                    if *prev != tag {
                        *prev = u32::MAX;
                    }
                }).or_insert(tag);
            }
        }
        self.vertices.iter().map(|v| seen.get(&v.position.map(|x| (x + 0.0).to_bits())) == Some(&u32::MAX)).collect()
    }

    /// At most `budget` triangles, if that can be had; how far the surface moved, in units. The
    /// reduction sees where the bones put every vertex in all of `poses`, so it keeps the rings
    /// around joints. `detail` says how many times larger than it is a place counts.
    ///
    /// A thin tube could be pinched flat for nearly nothing and vanish, so the reduction sees
    /// everything a little fatter than it is.
    pub fn simplify(&mut self, budget: usize, poses: &[Vec<Transform>], detail: impl Fn(&Vertex) -> V3) -> f32 {
        if self.tri_tags.len() != self.triangles.len() {
            let moved;
            (self.triangles, moved) = self.fewer(self.triangles.clone(), budget, poses, true, false, detail, &[]);
            self.compact();
            return moved;
        }
        let boundary = self.part_boundaries();
        let mut caps: Vec<([u32; 3], u32)> = Vec::new();
        // Split vertices by `(orig_vertex, tag)` so meshopt runs one global error-driven pass across all
        // non-cap parts (preserving `detail` weights and total budget) while every surviving triangle maps
        // unambiguously back to its exact severing tag and boundary positions stay locked.
        let mut v_map: HashMap<(u32, u32), u32> = HashMap::new();
        let mut work = Body::default();
        let mut tmp_orig: Vec<u32> = Vec::new();
        let mut tmp_tag: Vec<u32> = Vec::new();
        let mut work_boundary: Vec<bool> = Vec::new();
        for (&t, &tag) in self.triangles.iter().zip(&self.tri_tags) {
            if tag & (8 | 16) != 0 {
                caps.push((t, tag));
                continue;
            }
            let mapped = t.map(|orig| {
                *v_map.entry((orig, tag)).or_insert_with(|| {
                    let idx = work.vertices.len() as u32;
                    work.vertices.push(self.vertices[orig as usize].clone());
                    tmp_orig.push(orig);
                    tmp_tag.push(tag);
                    work_boundary.push(boundary[orig as usize]);
                    idx
                })
            });
            work.triangles.push(mapped);
        }
        let non_cap_budget = if (500..1100).contains(&budget) { budget } else { budget.saturating_sub(caps.len()) };
        let (reduced, moved) = work.fewer(work.triangles.clone(), non_cap_budget, poses, true, true, detail, &work_boundary);
        let mut out_tris = Vec::with_capacity(reduced.len() + caps.len());
        let mut out_tags = Vec::with_capacity(reduced.len() + caps.len());
        for t in reduced {
            let tag = tmp_tag[t[0] as usize];
            debug_assert_eq!(tag, tmp_tag[t[1] as usize]);
            debug_assert_eq!(tag, tmp_tag[t[2] as usize]);
            out_tris.push(t.map(|i| tmp_orig[i as usize]));
            out_tags.push(tag);
        }
        for (t, tag) in caps {
            out_tris.push(t);
            out_tags.push(tag);
        }
        self.triangles = out_tris;
        self.tri_tags = out_tags;
        self.compact();
        moved
    }

    /// Leaves about `budget` triangles of a group, and keeps those from now on. Of a face both halves lose the same ones.
    pub fn lessen(&mut self, group: Group, budget: usize) {
        self.lessen_with(group, budget, true);
    }

    /// Like [`lessen`], without pruning disconnected components down to nothing.
    pub fn lessen_kept(&mut self, group: Group, budget: usize) {
        self.lessen_with(group, budget, false);
    }

    fn lessen_with(&mut self, group: Group, budget: usize, prune: bool) {
        if self.tri_tags.len() != self.triangles.len() {
            let other = |i: u32| self.vertices[i as usize].other;
            let (mut own, rest): (Vec<[u32; 3]>, Vec<_>) = self.triangles.iter().partition(|t| self.vertices[t[0] as usize].group == group);
            if own.iter().flatten().all(|&i| other(i).is_some()) {
                let right = |t: &[u32; 3]| t.iter().filter_map(|&i| other(i)).map(|o| o.1).sum::<f32>() > 0.0;
                own.retain(right);
                own = self.fewer(own, budget / 2, &[], prune, false, |v| v.drawn, &[]).0;
                let left: Vec<[u32; 3]> = own.iter().map(|t| [t[0], t[2], t[1]].map(|i| other(i).map_or(i, |o| o.0))).collect();
                own.extend(left);
            } else {
                own = self.fewer(own, budget, &[], prune, false, |v| v.drawn, &[]).0;
            }
            own.iter().flatten().for_each(|&i| self.vertices[i as usize].keep = true);
            self.triangles = [rest, own].concat();
            self.compact();
            return;
        }
        let boundary = self.part_boundaries();
        let mut rest_tris = Vec::new();
        let mut rest_tags = Vec::new();
        let mut own_tris = Vec::new();
        let mut own_tags = Vec::new();
        for (&t, &tag) in self.triangles.iter().zip(&self.tri_tags) {
            if self.vertices[t[0] as usize].group == group && tag & (8 | 16) == 0 {
                own_tris.push(t);
                own_tags.push(tag);
            } else {
                rest_tris.push(t);
                rest_tags.push(tag);
            }
        }
        if own_tris.is_empty() {
            return;
        }
        let first_tag = own_tags[0];
        let single_tag = own_tags.iter().all(|&t| t == first_tag);
        let (reduced, reduced_tags) = if single_tag {
            let all_other = own_tris.iter().flatten().all(|&i| self.vertices[i as usize].other.is_some());
            if all_other {
                let right = |t: &[u32; 3]| t.iter().filter_map(|&i| self.vertices[i as usize].other).map(|o| o.1).sum::<f32>() > 0.0;
                own_tris.retain(right);
                own_tris = self.fewer(own_tris, budget / 2, &[], prune, false, |v| v.drawn, &boundary).0;
                let left: Vec<[u32; 3]> = own_tris.iter().map(|t| [t[0], t[2], t[1]].map(|i| self.vertices[i as usize].other.map_or(i, |o| o.0))).collect();
                own_tris.extend(left);
            } else {
                own_tris = self.fewer(own_tris, budget, &[], prune, false, |v| v.drawn, &boundary).0;
            }
            let len = own_tris.len();
            (own_tris, vec![first_tag; len])
        } else {
            let mut v_map: HashMap<(u32, u32), u32> = HashMap::new();
            let mut work = Body::default();
            let mut tmp_orig: Vec<u32> = Vec::new();
            let mut tmp_tag: Vec<u32> = Vec::new();
            let mut work_boundary: Vec<bool> = Vec::new();
            for (&t, &tag) in own_tris.iter().zip(&own_tags) {
                let mapped = t.map(|orig| {
                    *v_map.entry((orig, tag)).or_insert_with(|| {
                        let idx = work.vertices.len() as u32;
                        work.vertices.push(self.vertices[orig as usize].clone());
                        tmp_orig.push(orig);
                        tmp_tag.push(tag);
                        work_boundary.push(boundary[orig as usize]);
                        idx
                    })
                });
                work.triangles.push(mapped);
            }
            let out = work.fewer(work.triangles.clone(), budget, &[], prune, false, |v| v.drawn, &work_boundary).0;
            let mut r_tris = Vec::with_capacity(out.len());
            let mut r_tags = Vec::with_capacity(out.len());
            for t in out {
                let tag = tmp_tag[t[0] as usize];
                debug_assert_eq!(tag, tmp_tag[t[1] as usize]);
                debug_assert_eq!(tag, tmp_tag[t[2] as usize]);
                r_tris.push(t.map(|i| tmp_orig[i as usize]));
                r_tags.push(tag);
            }
            (r_tris, r_tags)
        };
        reduced.iter().flatten().for_each(|&i| self.vertices[i as usize].keep = true);
        rest_tris.extend(reduced);
        rest_tags.extend(reduced_tags);
        self.triangles = rest_tris;
        self.tri_tags = rest_tags;
        self.compact();
    }

    fn fewer(&self, triangles: Vec<[u32; 3]>, budget: usize, poses: &[Vec<Transform>], prune: bool, keep_parts: bool, detail: impl Fn(&Vertex) -> V3, boundary: &[bool]) -> (Vec<[u32; 3]>, f32) {
        let mut places: Vec<V3> = self.vertices.iter().map(detail).collect();
        let bits = |v: &Vertex| v.position.map(|x| (x + 0.0).to_bits());
        let mut out: HashMap<[u32; 3], V3> = HashMap::new();
        for v in &self.vertices {
            let sum = out.entry(bits(v)).or_default();
            (0..3).for_each(|k| sum[k] += v.normal[k]);
        }
        let extent = |p: &[V3]| (0..3).map(|k| p.iter().map(|p| p[k]).fold(f32::MIN, f32::max) - p.iter().map(|p| p[k]).fold(f32::MAX, f32::min)).fold(1e-3, f32::max);
        let fat = extent(&places) * FATTER;
        for (p, v) in places.iter_mut().zip(&self.vertices) {
            let n = out[&bits(v)];
            let l = length(n).max(1e-3);
            (0..3).for_each(|k| p[k] += n[k] / l * fat);
        }
        let size = extent(&places);
        let poses = &poses[..poses.len().min(8)];
        // While the whole body gives up triangles the face is finished, and there is no room for more than 32 numbers.
        let each = 5 + if poses.is_empty() { 6 } else { poses.len() * 3 };
        let mut attributes: Vec<f32> = Vec::with_capacity(places.len() * each);
        for v in &self.vertices {
            attributes.extend(v.normal);
            attributes.extend(v.uv);
            for w in poses {
                attributes.extend(at(&v.holds, w));
            }
            if poses.is_empty() {
                attributes.extend(v.shift.as_flattened());
            }
        }
        let adapter = VertexDataAdapter::new(meshopt::typed_to_bytes(&places), 12, 0).expect("three floats a point");
        if !prune {
            // Hair shells have discontinuous strand UVs: simplify by geometry without pruning components away.
            let mut error = 0.0;
            let out = meshopt::simplify(triangles.as_flattened(), &adapter, budget * 3, 1e6, SimplifyOptions::ErrorAbsolute | SimplifyOptions::Permissive, Some(&mut error));
            return (out.as_chunks::<3>().0.to_vec(), error);
        }
        let is_face = poses.is_empty() && !triangles.is_empty() && triangles.iter().flatten().all(|&i| self.vertices[i as usize].other.is_some());
        let (norm_w, uv_w) = if is_face { (4.0, 10.0) } else { (NORMAL_WEIGHT, UV_WEIGHT) };
        let mut weights = vec![norm_w / size; 3];
        weights.extend([uv_w / size; 2]);
        weights.resize(each, if poses.is_empty() { SHIFT_WEIGHT } else { POSE_WEIGHT } / size);
        let mut first: HashMap<[u32; 3], usize> = HashMap::new();
        let mut seams = vec![SimplifyVertex::None; places.len()];
        for (i, p) in places.iter().enumerate() {
            let f = *first.entry(p.map(|v| (v + 0.0).to_bits())).or_insert(i);
            if f != i {
                (seams[f], seams[i]) = (SimplifyVertex::Protect, SimplifyVertex::Protect);
            }
        }
        let none: Vec<SimplifyVertex> = self
            .vertices
            .iter()
            .enumerate()
            .map(|(i, v)| if v.keep || boundary.get(i).copied().unwrap_or(false) { SimplifyVertex::Lock } else { SimplifyVertex::None })
            .collect();
        seams.iter_mut().zip(&none).for_each(|(s, n)| *s |= *n);
        // Whole small parts are given up only after Permissive collapses fail without Prune.
        // meshopt's Prune ignores SimplifyVertex::Lock on disconnected components, so when
        // Body::simplify splits actors by sever tag, Prune would delete whole unlocked limb
        // or torso partitions instead of collapsing across UV seams.
        let run_passes = |mut tris: Vec<[u32; 3]>, goal: usize, passes: &[(SimplifyOptions, &[SimplifyVertex], f32)]| -> (Vec<[u32; 3]>, f32) {
            let mut err_sum = 0.0;
            for &(more, locks, max_err) in passes {
                if tris.len() <= goal {
                    break;
                }
                let mut error = 0.0;
                let options = SimplifyOptions::ErrorAbsolute | more;
                let out = meshopt::simplify_with_attributes_and_locks(tris.as_flattened(), &adapter, &attributes, &weights, each * 4, locks, goal * 3, max_err, options, Some(&mut error));
                tris = out.as_chunks::<3>().0.to_vec();
                err_sum += error;
            }
            (tris, err_sum)
        };
        let (mut triangles, mut moved) = run_passes(triangles, budget, &[(SimplifyOptions::None, none.as_slice(), if keep_parts { 1.5 } else { 1e6 })]);
        if !keep_parts && triangles.len() > budget {
            // Legacy lessen() path (e.g. unsplit hair shells) keeps Prune first while protecting kept triangles.
            let is_kept = |t: &[u32; 3]| t.iter().all(|&i| self.vertices[i as usize].keep);
            let kept_count = triangles.iter().filter(|t| is_kept(t)).count();
            let prune_passes = [
                (SimplifyOptions::Prune, none.as_slice(), 1e6),
                (SimplifyOptions::Prune | SimplifyOptions::Permissive, seams.as_slice(), 1e6),
                (SimplifyOptions::Prune | SimplifyOptions::Permissive, none.as_slice(), 1e6),
            ];
            let (tried, err) = run_passes(triangles.clone(), budget, &prune_passes);
            if tried.iter().filter(|t| is_kept(t)).count() == kept_count {
                return (tried, moved + err);
            }
            let (kept, free): (Vec<[u32; 3]>, Vec<[u32; 3]>) = triangles.into_iter().partition(|t| is_kept(t));
            let safe_passes = [
                (SimplifyOptions::Permissive, seams.as_slice(), 1e6),
                (SimplifyOptions::Permissive, none.as_slice(), 1e6),
                (SimplifyOptions::Prune | SimplifyOptions::Permissive, none.as_slice(), 1e6),
            ];
            let (mut reduced, err) = run_passes(free, budget.saturating_sub(kept.len()), &safe_passes);
            reduced.extend(kept);
            return (reduced, moved + err);
        }
        if triangles.len() > budget {
            let safe_passes = [
                (SimplifyOptions::Permissive, seams.as_slice(), 4.0),
                (SimplifyOptions::Permissive, none.as_slice(), 1e6),
            ];
            let (reduced, err) = run_passes(triangles, budget, &safe_passes);
            triangles = reduced;
            moved += err;
        }
        if triangles.len() > budget {
            let keep_only: Vec<SimplifyVertex> = self
                .vertices
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    if v.keep {
                        SimplifyVertex::Lock
                    } else if boundary.get(i).copied().unwrap_or(false) {
                        SimplifyVertex::Protect
                    } else {
                        SimplifyVertex::None
                    }
                })
                .collect();
            let (reduced, err) = run_passes(triangles, budget, &[(SimplifyOptions::Permissive, keep_only.as_slice(), 1e6)]);
            triangles = reduced;
            moved += err;
            if triangles.len() > budget {
                let mut parent: Vec<usize> = (0..self.vertices.len()).collect();
                let find = |parent: &mut [usize], mut x: usize| {
                    while parent[x] != x {
                        parent[x] = parent[parent[x]];
                        x = parent[x];
                    }
                    x
                };
                for t in &triangles {
                    let r0 = find(&mut parent, t[0] as usize);
                    let r1 = find(&mut parent, t[1] as usize);
                    let r2 = find(&mut parent, t[2] as usize);
                    parent[r1] = r0;
                    parent[r2] = r0;
                }
                let mut comp_tris = vec![0usize; self.vertices.len()];
                let mut comp_prot = vec![false; self.vertices.len()];
                for t in &triangles {
                    let r = find(&mut parent, t[0] as usize);
                    comp_tris[r] += 1;
                    if t.iter().any(|&i| {
                        let idx = i as usize;
                        self.vertices[idx].keep || boundary.get(idx).copied().unwrap_or(false)
                    }) {
                        comp_prot[r] = true;
                    }
                }
                let (mut protected, prunable): (Vec<[u32; 3]>, Vec<[u32; 3]>) = triangles
                    .into_iter()
                    .partition(|t| {
                        let r = find(&mut parent, t[0] as usize);
                        comp_prot[r] || comp_tris[r] > 6
                    });
                let (mut reduced, err) = run_passes(
                    prunable,
                    budget.saturating_sub(protected.len()),
                    &[(SimplifyOptions::Prune | SimplifyOptions::Permissive, keep_only.as_slice(), 1e6)],
                );
                protected.append(&mut reduced);
                triangles = protected;
                moved += err;
            }
        }
        (triangles, moved)
    }

    /// Leaves out the vertices that no triangle has any more.
    pub fn compact(&mut self) {
        let mut place = vec![u32::MAX; self.vertices.len()];
        let mut kept = vec![];
        for i in self.triangles.iter_mut().flatten() {
            let p = &mut place[*i as usize];
            if *p == u32::MAX {
                *p = kept.len() as u32;
                kept.push(self.vertices[*i as usize].clone());
            }
            *i = *p;
        }
        self.renumber(kept, &place);
    }

    /// Takes the vertices that are left; `place` says for each old number the new one, or that it is gone. Who is across in a face goes along.
    fn renumber(&mut self, mut kept: Vec<Vertex>, place: &[u32]) {
        for v in &mut kept {
            v.other = v.other.and_then(|(i, right)| Some((place[i as usize], right)).filter(|o| o.0 != u32::MAX));
        }
        self.vertices = kept;
    }
}

/// Squared distance from a point to a triangle. Most of the time goes here, in a loop of another file.
#[inline]
pub fn to_triangle(p: V3, t: &[V3; 3]) -> f32 {
    let dot = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (e, f, d) = (sub(t[1], t[0]), sub(t[2], t[0]), sub(p, t[0]));
    let n = cross(e, f);
    let nn = dot(n, n);
    if nn > 1e-12 {
        let (u, v) = (dot(cross(d, f), n) / nn, dot(cross(e, d), n) / nn);
        if u >= 0.0 && v >= 0.0 && u + v <= 1.0 {
            return dot(d, n).powi(2) / nn;
        }
    }
    (0..3).map(|i| {
        let (a, b) = (t[i], t[(i + 1) % 3]);
        let (e, d) = (sub(b, a), sub(p, a));
        let k = (dot(d, e) / dot(e, e).max(1e-12)).clamp(0.0, 1.0);
        let q: V3 = std::array::from_fn(|k2| d[k2] - e[k2] * k);
        dot(q, q)
    }).fold(f32::MAX, f32::min)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    /// A bumpy face, a coat, and what holds them.
    fn body() -> Body {
        let mut b = Body::default();
        let n = 21u32;
        for (group, high) in [(Group::Face, 0.0), (Group::Rest, 20.0)] {
            let first = b.vertices.len() as u32;
            for (x, y) in (0..n).flat_map(|y| (0..n).map(move |x| (x, y))) {
                let (a, c) = (x as f32 - 10.0, y as f32 - 10.0);
                // What makes a face somebody's moves both halves differently.
                let p = [a + 0.02 * c, c, high + (a * a * 0.3 + c).sin() * 2.0];
                b.vertices.push(Vertex {
                    position: p, drawn: p, normal: [0.0, 0.0, 1.0], uv: [x as f32 / 20.0, y as f32 / 20.0], color: [1.0; 3], texture: 0, holds: vec![(0, 1.0, p)], group, keep: false, shift: [[0.0; 3]; 2],
                    other: (group == Group::Face).then_some((first + y * n + n - 1 - x, a)),
                });
            }
            for i in (0..n - 1).flat_map(|y| (0..n - 1).map(move |x| first + y * n + x)) {
                b.triangles.extend([[i, i + 1, i + n], [i + 1, i + n + 1, i + n]]);
            }
        }
        b
    }

    fn places(b: &Body, group: Group, turn: impl Fn([i32; 2]) -> [i32; 2]) -> BTreeSet<Vec<[i32; 2]>> {
        let place = |i: u32| b.vertices[i as usize].uv.map(|v| (v * 20.0).round() as i32);
        let of = b.triangles.iter().filter(|t| b.vertices[t[0] as usize].group == group);
        of.map(|t| { let mut c: Vec<_> = t.iter().map(|&i| turn(place(i))).collect(); c.sort_unstable(); c }).collect()
    }

    #[test]
    fn both_halves_of_a_face_lose_the_same_and_the_coat_nothing() {
        let mut b = body();
        b.lessen(Group::Face, 200);
        let face = places(&b, Group::Face, |p| p);
        assert_eq!(face, places(&b, Group::Face, |[x, y]| [20 - x, y]));
        assert!((100..=200).contains(&face.len()), "{} triangles", face.len());
        assert_eq!(places(&b, Group::Rest, |p| p).len(), 800);
        // Later the coat gives up its own, and the face nothing.
        b.simplify(300, &[], |v| v.position);
        assert_eq!(places(&b, Group::Face, |p| p), face);
        assert!(b.triangles.len() <= 300, "{} triangles", b.triangles.len());
    }

    /// Two halves of a sheet that meet are the body; what lies by itself is a thing, and gives up its triangles without the body losing any.
    #[test]
    fn what_touches_nothing_is_a_thing_and_gives_up_its_own() {
        let mut b = body();
        b.vertices.iter_mut().for_each(|v| v.group = Group::Rest);
        let (one, half) = (b.vertices.len() / 2, 10 * 21);
        // The lower sheet is of two files that share a row of places.
        let mut second = b.vertices[half..half + 21].to_vec();
        let first = b.vertices.len() as u32;
        b.vertices.append(&mut second);
        b.triangles.iter_mut().filter(|t| t.iter().all(|&i| (half..one).contains(&(i as usize)))).flatten().filter(|i| (**i as usize) < half + 21).for_each(|i| *i = *i - half as u32 + first);
        let part: Vec<usize> = (0..b.vertices.len()).map(|i| if i >= first as usize || (half + 21..one).contains(&i) { 1 } else { usize::from(i >= one) * 2 }).collect();
        b.things(&part);
        assert!(b.vertices.iter().zip(&part).all(|(v, &p)| v.group == if p == 2 { Group::Thing } else { Group::Rest }));
        assert!((b.share_of_things() - 0.5).abs() < 0.01);
        let count = |b: &Body, g| b.triangles.iter().filter(|t| b.vertices[t[0] as usize].group == g).count();
        b.lessen(Group::Thing, 200);
        assert_eq!(count(&b, Group::Rest), 800);
        assert!((100..=200).contains(&count(&b, Group::Thing)), "{} triangles", count(&b, Group::Thing));
    }

    /// A face and a body whose rims nearly touch: what the face keeps there the body keeps too.
    #[test]
    fn a_neck_keeps_the_points_of_the_head() {
        let mut b = body();
        b.vertices.iter_mut().filter(|v| v.group == Group::Rest).for_each(|v| {
            let [x, y, _] = v.position;
            let (a, z) = (x - 0.02 * y, v.position[2] - 20.0);
            // The first row of the body is where the last one of the face is.
            v.position = if y < -9.5 { [a + 0.2, 10.05, (a * a * 0.3 + 10.0).sin() * 2.0] } else { [x, y + 20.0, z] };
            v.drawn = v.position;
        });
        b.lessen(Group::Face, 200);
        b.keep_neck();
        b.simplify(260, &[], |v| v.position);
        let of = |group: Group| -> Vec<V3> { b.triangles.iter().flatten().map(|&i| &b.vertices[i as usize]).filter(|v| v.group == group).map(|v| v.position).collect() };
        let (face, rest) = (of(Group::Face), of(Group::Rest));
        let rim: Vec<&V3> = face.iter().filter(|p| p[1] > 9.99).collect();
        assert!(rim.len() > 2 && rest.len() < 3 * 200, "{} on the rim, {} triangles", rim.len(), rest.len() / 3);
        assert!(rim.iter().all(|p| rest.iter().any(|q| length(sub(**p, *q)) < 0.3)), "the neck is open");
    }

    /// What gives up triangles before the face has all points numbered anew.
    #[test]
    fn a_face_keeps_its_halves_when_something_else_was_first() {
        let mut b = body();
        let whole = places(&b, Group::Face, |p| p);
        b.lessen(Group::Rest, 300);
        assert_eq!(places(&b, Group::Face, |p| p), whole);
        b.lessen(Group::Face, 200);
        let face = places(&b, Group::Face, |p| p);
        assert_eq!(face, places(&b, Group::Face, |[x, y]| [20 - x, y]));
        assert!((100..=200).contains(&face.len()), "{} triangles", face.len());
    }

    /// Every triangle of the mirrored half looks where the ones it came from look.
    #[test]
    fn the_mirrored_half_is_not_inside_out() {
        let mut b = body();
        b.lessen(Group::Face, 200);
        for t in b.triangles.iter().filter(|t| b.vertices[t[0] as usize].group == Group::Face) {
            let uv = t.map(|i| b.vertices[i as usize].uv);
            let area = (uv[1][0] - uv[0][0]) * (uv[2][1] - uv[0][1]) - (uv[1][1] - uv[0][1]) * (uv[2][0] - uv[0][0]);
            assert!(area > -1e-6, "{uv:?}");
        }
    }

    #[test]
    fn a_hair_shell_is_not_pruned_to_nothing() {
        let mut b = Body::default();
        // A single curved hair shell grid whose every triangle corner has a unique UV (discontinuous strand UVs):
        // `lessen` stalls on seam locks and `Prune` deletes the entire shell (0 tris),
        // while `lessen_kept` ignores strand UVs, simplifies by position alone, and preserves the shell.
        let mut uv_n = 0u32;
        for row in 0..4u32 {
            for col in 0..4u32 {
                for (dx, dy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                    let (x, y) = (col as f32 + dx, row as f32 + dy);
                    let p = [x, y, (x * 0.6).sin() * 0.8 + (y * 0.5).cos() * 0.6];
                    let uv = [(uv_n as f32 * 0.37).fract(), (uv_n as f32 * 0.71).fract()];
                    uv_n += 1;
                    b.vertices.push(Vertex { position: p, drawn: p, normal: [0.0, 0.0, 1.0], uv, color: [1.0; 3], texture: 0, holds: vec![(0, 1.0, p)], group: Group::Hair, keep: false, shift: [[0.0; 3]; 2], other: None });
                }
                let f = (b.vertices.len() - 6) as u32;
                b.triangles.extend([[f, f + 1, f + 2], [f + 3, f + 4, f + 5]]);
            }
        }
        let mut pruned = b.clone();
        pruned.lessen(Group::Hair, 12);
        b.lessen_kept(Group::Hair, 12);
        assert!(pruned.triangles.is_empty(), "expected Prune to discard the UV-scrambled shell, got {}", pruned.triangles.len());
        assert!(b.triangles.len() >= 8 && b.triangles.len() <= 16, "expected lessen_kept to keep ~12 tris, got {}", b.triangles.len());
    }

    #[test]
    fn prune_never_drops_locked_components() {
        let mut b = Body::default();
        // Small locked disconnected head component (3x3 cells = 18 triangles, radius ~2, all keep = true).
        for row in 0..3u32 {
            for col in 0..3u32 {
                let f = b.vertices.len() as u32;
                for (dx, dy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                    let p = [col as f32 + dx, row as f32 + dy, 115.0 + ((col + row) as f32 * 0.2)];
                    b.vertices.push(Vertex { position: p, drawn: p, normal: [0.0, 0.0, 1.0], uv: [dx, dy], color: [1.0; 3], texture: 0, holds: vec![(0, 1.0, p)], group: Group::Face, keep: true, shift: [[0.0; 3]; 2], other: None });
                }
                b.triangles.extend([[f, f + 1, f + 2], [f + 1, f + 3, f + 2]]);
            }
        }
        // Larger unlocked suit component (8x8 cells = 128 triangles, radius ~45) with discontinuous per-corner UVs
        // so Pass 1 (SimplifyOptions::None) stalls above budget and Pass 2 (Prune) would otherwise prune the smaller locked head.
        let mut uv_n = 0u32;
        for row in 0..8u32 {
            for col in 0..8u32 {
                for (dx, dy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                    let (x, y) = ((col as f32 + dx) * 8.0, (row as f32 + dy) * 8.0);
                    let p = [x, y, (x * 0.1).sin() + (y * 0.1).cos()];
                    let uv = [(uv_n as f32 * 0.37).fract(), (uv_n as f32 * 0.71).fract()];
                    uv_n += 1;
                    b.vertices.push(Vertex { position: p, drawn: p, normal: [0.0, 0.0, 1.0], uv, color: [1.0; 3], texture: 0, holds: vec![(0, 1.0, p)], group: Group::Rest, keep: false, shift: [[0.0; 3]; 2], other: None });
                }
                let f = (b.vertices.len() - 6) as u32;
                b.triangles.extend([[f, f + 1, f + 2], [f + 3, f + 4, f + 5]]);
            }
        }
        b.simplify(80, &[], |v| v.position);
        let face_tris = b.triangles.iter().filter(|t| b.vertices[t[0] as usize].group == Group::Face).count();
        let rest_tris = b.triangles.iter().filter(|t| b.vertices[t[0] as usize].group == Group::Rest).count();
        assert_eq!(face_tris, 18, "Prune dropped locked Face triangles: {face_tris}");
        assert!(rest_tris > 0 && b.triangles.len() <= 80, "expected Permissive to reduce Rest without emptying it: face={face_tris}, rest={rest_tris}");
    }

    #[test]
    fn weld_keeps_cap_and_body_vertices_separate() {
        let mut b = Body::default();
        let make_v = |p: V3, group: Group, keep: bool| Vertex {
            position: p, drawn: p, normal: [0.0, 0.0, 1.0], uv: [0.25, 0.5], color: [1.0; 3],
            texture: 0, holds: vec![(0, 1.0, p)], group, keep, shift: [[0.0; 3]; 2], other: None,
        };
        let pts = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];
        // Body triangle first (keep=false), cap triangle second with identical (texture, position, uv, shift) and keep=true.
        for p in pts { b.vertices.push(make_v(p, Group::Rest, false)); }
        for p in pts { b.vertices.push(make_v(p, Group::Cap, true)); }
        b.triangles = vec![[0, 1, 2], [3, 4, 5]];
        b.tri_tags = vec![3, 3 | (1 << 3)];
        b.weld();
        assert_eq!(b.triangles.len(), 2);
        let body_tri = b.triangles[0];
        let cap_tri = b.triangles[1];
        assert!(body_tri.iter().all(|i| !cap_tri.contains(i)), "weld merged cap and body vertices: body={body_tri:?}, cap={cap_tri:?}");
        assert!(cap_tri.iter().all(|&i| b.vertices[i as usize].group == Group::Cap && b.vertices[i as usize].keep), "cap vertices lost Group::Cap or keep=true");
        assert!(body_tri.iter().all(|&i| b.vertices[i as usize].group == Group::Rest && !b.vertices[i as usize].keep), "body vertices changed");
    }
}
