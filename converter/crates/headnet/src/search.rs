//! One net for everybody. Every place of the fine skin has the same `(u, v)` in all people, so a net of few triangles is drawn on that layout,
//! and it is known for each place which triangle covers it and where in it, whoever wears it. What it is off by is then a sum over people.

use crate::heads::Heads;
use crate::net::{edges, Net};
use actor::maths::{cross, dot, length, sub, V3};
use std::collections::{BTreeMap, BTreeSet, HashMap};

fn add(a: V3, b: V3, by: f32) -> V3 { [a[0] + b[0] * by, a[1] + b[1] * by, a[2] + b[2] * by] }
fn unit(a: V3) -> V3 { let l = length(a).max(1e-9); a.map(|x| x / l) }

/// Somebody with the mouth so far open and the lids so far shut, and how much it counts.
#[derive(Clone, Copy)]
pub struct Shape { pub who: usize, pub mouth: f32, pub lids: f32, pub weight: f32 }

#[derive(Clone)]
pub struct Rules {
    /// Points of the rolled-in borders of eye and mouth: a triangle with one of them is left out.
    pub without: Vec<usize>,
    /// What a unit sideways counts beside one of depth, and a normal that is off by 1.
    pub aside: f32,
    pub light: f32,
    /// What a sliver costs.
    pub thin: f32,
    /// Points that are never given up.
    pub locked: Vec<usize>,
    /// How far a point may stand off the skin, in units.
    pub lift: f32,
    /// How much each part of a face counts: a box in the layout of one half, low and high corner. The first that fits; what is in none counts `rest`.
    pub parts: Vec<([f32; 2], [f32; 2], f32)>,
    pub rest: f32,
    /// Where the lids are, and how many times more it costs when they are shut and lie deeper than the fine ones: the eye would come through.
    pub lids: ([f32; 2], [f32; 2], f32),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Kind { Middle, Eye, Mouth, Neck, Cut }

/// What does not change while looking.
pub struct Ground<'a> {
    pub net: &'a Net,
    pub uvs: &'a [[f32; 2]],
    pub k: usize,
    /// Of each place and shape.
    at: Vec<V3>,
    out: Vec<V3>,
    /// Of each sample: where in the layout, how much it counts, and by shape its place and normal.
    pub uv: Vec<[f32; 2]>,
    pub counts: Vec<f32>,
    pub on: Vec<V3>,
    pub facing: Vec<V3>,
    pub domain: Vec<[usize; 3]>,
    lid: Vec<bool>,
    shut: Vec<bool>,
    pub chains: BTreeMap<usize, BTreeSet<(usize, Kind)>>,
    beside: Vec<BTreeSet<usize>>,
    pub rules: Rules,
    turn: f32,
}

fn mix(b: [f32; 3], of: [V3; 3]) -> V3 { std::array::from_fn(|k| b[0] * of[0][k] + b[1] * of[1][k] + b[2] * of[2][k]) }

pub fn area2(p: [[f32; 2]; 3]) -> f32 { (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0]) }

pub fn shares(p: [[f32; 2]; 3], at: [f32; 2]) -> [f32; 3] {
    let all = area2(p);
    let b = area2([at, p[1], p[2]]) / all;
    let c = area2([p[0], at, p[2]]) / all;
    [b, c, 1.0 - b - c]
}

impl<'a> Ground<'a> {
    pub fn new(h: &'a Heads, net: &'a Net, shapes: &[Shape], rules: Rules) -> Ground<'a> {
        let (n, k) = (h.uvs.len(), shapes.len());
        let place = |i: usize, s: &Shape| { let p = &h.people[s.who]; add(add(p.places[i], p.moves[0][i], s.mouth), p.moves[1][i], s.lids) };
        let at: Vec<V3> = (0..n).flat_map(|i| shapes.iter().map(move |s| place(i, s))).collect();
        // At one place one normal, on both sides of a cut and of the middle.
        let mut same: HashMap<usize, Vec<usize>> = HashMap::new();
        (0..n).for_each(|i| same.entry(net.place[i]).or_default().push(i));
        let out: Vec<V3> = (0..n).flat_map(|i| { let same = &same[&net.place[i]]; shapes.iter().map(move |s| unit(same.iter().fold([0.0; 3], |a, &j| add(a, h.people[s.who].normals[j], 1.0)))) }).collect();
        let domain: Vec<[usize; 3]> = net.half.iter().filter(|t| !t.iter().any(|&i| rules.without.contains(&net.place[i]))).copied().collect();
        let (mut uv, mut counts, mut on, mut facing) = (vec![], vec![], vec![], vec![]);
        for t in &domain {
            let p = t.map(|i| h.uvs[i]);
            let size: f32 = shapes.iter().map(|s| { let q = t.map(|i| place(i, s)); length(cross(sub(q[1], q[0]), sub(q[2], q[0]))) / 2.0 }).sum::<f32>() / k as f32;
            for b in [[1.0 / 3.0; 3], [2.0 / 3.0, 1.0 / 6.0, 1.0 / 6.0], [1.0 / 6.0, 2.0 / 3.0, 1.0 / 6.0], [1.0 / 6.0, 1.0 / 6.0, 2.0 / 3.0]] {
                let w: [f32; 2] = std::array::from_fn(|c| b[0] * p[0][c] + b[1] * p[1][c] + b[2] * p[2][c]);
                let part = rules.parts.iter().find(|r| (0..2).all(|c| w[c] >= r.0[c] && w[c] < r.1[c])).map_or(rules.rest, |r| r.2);
                uv.push(w);
                counts.push(size / 4.0 * part);
                for s in shapes {
                    on.push(mix(b, t.map(|i| place(i, s))));
                    facing.push(unit(mix(b, t.map(|i| h.people[s.who].normals[i]))));
                }
            }
        }
        let mut chains: BTreeMap<usize, BTreeSet<(usize, Kind)>> = BTreeMap::new();
        let mut wedges: BTreeMap<[usize; 2], BTreeSet<[usize; 2]>> = BTreeMap::new();
        for t in &domain { for c in 0..3 { let e = [t[c], t[(c + 1) % 3]]; let q = e.map(|i| net.place[i]); let (q, e) = if q[0] < q[1] { (q, e) } else { ([q[1], q[0]], [e[1], e[0]]) }; wedges.entry(q).or_default().insert(e); } }
        for (e, n) in edges(&domain, |i| net.place[i]) {
            let kind = if n == 1 {
                if e.iter().all(|&i| net.middle[i]) { Kind::Middle } else if e.iter().any(|&i| net.neck[i]) { Kind::Neck } else if e.iter().all(|&i| net.from_eye[i] <= 4) { Kind::Eye } else { Kind::Mouth }
            } else if wedges[&e].len() > 1 { Kind::Cut } else { continue };
            chains.entry(e[0]).or_default().insert((e[1], kind));
            chains.entry(e[1]).or_default().insert((e[0], kind));
        }
        let mut beside = vec![BTreeSet::new(); n];
        for t in &domain { for c in 0..3 { let (a, b) = (net.place[t[c]], net.place[t[(c + 1) % 3]]); beside[a].insert(b); beside[b].insert(a); } }
        let turn = domain.iter().map(|t| area2(t.map(|i| h.uvs[i]))).sum::<f32>().signum();
        let lid = uv.iter().map(|w: &[f32; 2]| (0..2).all(|c| w[c] >= rules.lids.0[c] && w[c] < rules.lids.1[c])).collect();
        let shut = shapes.iter().map(|s| s.lids > 0.5).collect();
        Ground { lid, shut, net, uvs: &h.uvs, k, at, out, uv, counts, on, facing, domain, chains, beside, rules, turn }
    }
}

#[derive(Clone)]
pub struct Mesh {
    pub triangles: Vec<Option<[usize; 3]>>,
    /// Of each place, the triangles that have it.
    around: Vec<Vec<usize>>,
    /// Of each triangle, what it covers.
    covers: Vec<Vec<usize>>,
    cost: Vec<f32>,
    pub chains: BTreeMap<usize, BTreeSet<(usize, Kind)>>,
    pub lift: Vec<f32>,
    pub weight: Vec<f32>,
    /// The normal of each place and shape: what makes the light most like the fine head's, not what the skin has there.
    light: Vec<V3>,
}

/// A change that was worked out: what it costs more, triangles that go, those that come and what each covers.
pub struct Change { pub more: f32, gone: Vec<usize>, new: Vec<[usize; 3]>, covers: Vec<Vec<usize>>, costs: Vec<Vec<f32>> }

impl Mesh {
    pub fn new(g: &Ground, weight: Vec<f32>) -> Mesh {
        let mut around = vec![vec![]; g.uvs.len()];
        for (i, t) in g.domain.iter().enumerate() { for &c in t { around[g.net.place[c]].push(i) } }
        let mut m = Mesh { triangles: g.domain.iter().copied().map(Some).collect(), around, covers: (0..g.domain.len()).map(|i| (i * 4..i * 4 + 4).collect()).collect(), cost: vec![0.0; g.uv.len()], chains: g.chains.clone(), lift: vec![0.0; g.uvs.len()], weight, light: g.out.clone() };
        m.again(g);
        m
    }

    pub fn count(&self) -> usize { self.triangles.iter().flatten().count() }

    pub fn used(&self, p: usize) -> bool { !self.around[p].is_empty() }

    fn at(&self, g: &Ground, i: usize, k: usize) -> V3 { let p = g.net.place[i]; if self.lift[p] == 0.0 { g.at[i * g.k + k] } else { add(g.at[i * g.k + k], g.out[p * g.k + k], self.lift[p]) } }

    /// What a sample is off by when that triangle covers it.
    /// `old`: a point whose light the last corners take over that are new here.
    fn off(&self, g: &Ground, t: [usize; 3], s: usize) -> f32 {
        let b = shares(t.map(|i| g.uvs[i]), g.uv[s]);
        let mut sum = 0.0;
        for k in 0..g.k {
            let i = s * g.k + k;
            let d = sub(g.on[i], mix(b, t.map(|c| self.at(g, c, k))));
            let deep = dot(d, g.facing[i]);
            let n = unit(mix(b, t.map(|c| self.light[g.net.place[c] * g.k + k])));
            let l = sub(n, g.facing[i]);
            sum += self.weight[k] * (deep * deep * (1.0 - g.rules.aside) * if deep > 0.0 && g.shut[k] && g.lid[s] { g.rules.lids.2 } else { 1.0 } + dot(d, d) * g.rules.aside + g.rules.light * dot(l, l));
        }
        sum * g.counts[s]
    }

    /// What a triangle costs for its form alone; `None`: it must not be.
    fn form(&self, g: &Ground, t: [usize; 3]) -> Option<f32> {
        if t.iter().map(|&i| g.net.place[i]).collect::<BTreeSet<_>>().len() < 3 || area2(t.map(|i| g.uvs[i])) * g.turn < 2e-9 { return None }
        let (mut thin, mut bad) = (0.0f32, 0.0);
        for k in 0..g.k {
            let p = t.map(|i| self.at(g, i, k));
            let n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
            let out = t.iter().fold([0.0; 3], |a, &i| add(a, g.out[g.net.place[i] * g.k + k], 1.0));
            if dot(n, out) < 0.05 * length(n) * length(out) { bad += self.weight[k] }
            if k < 4 {
                let long = (0..3).map(|c| { let e = sub(p[(c + 1) % 3], p[c]); dot(e, e) }).fold(0.0, f32::max);
                thin += (long / length(n).max(1e-6) - 4.0).clamp(0.0, 60.0) / 4.0;
            }
        }
        let bad = bad / self.weight.iter().sum::<f32>();
        if bad > 0.25 { return None }
        Some(thin * g.rules.thin + bad * 0.5)
    }

    fn sum(&self, g: &Ground, t: usize) -> f32 {
        self.covers[t].iter().map(|&s| self.cost[s]).sum::<f32>() + self.triangles[t].and_then(|t| self.form(g, t)).unwrap_or(1.0)
    }

    pub fn total(&self, g: &Ground) -> f32 { (0..self.triangles.len()).filter(|&t| self.triangles[t].is_some()).map(|t| self.sum(g, t)).sum() }

    /// Reckons all costs anew, after weights or lifts changed.
    pub fn again(&mut self, g: &Ground) {
        for t in 0..self.triangles.len() {
            let Some(c) = self.triangles[t] else { continue };
            for i in 0..self.covers[t].len() { let s = self.covers[t][i]; self.cost[s] = self.off(g, c, s) }
        }
    }

    /// The light of all points anew: such that between them it is nearest to the fine head's.
    pub fn enlighten(&mut self, g: &Ground) {
        let used = self.places();
        let mut at = vec![usize::MAX; g.uvs.len()];
        used.iter().enumerate().for_each(|(i, p)| at[*p] = i);
        let mut near: Vec<BTreeMap<usize, f32>> = vec![BTreeMap::new(); used.len()];
        let mut sums = vec![[0.0f32; 3]; used.len() * g.k];
        for (t, c) in self.triangles.iter().enumerate().filter_map(|(i, t)| Some((i, (*t)?))) {
            let q = c.map(|i| at[g.net.place[i]]);
            for &s in &self.covers[t] {
                let b = shares(c.map(|i| g.uvs[i]), g.uv[s]).map(|x| x.clamp(0.0, 1.0));
                for i in 0..3 {
                    for j in 0..3 { *near[q[i]].entry(q[j]).or_default() += g.counts[s] * b[i] * b[j] }
                    for k in 0..g.k { let to = &mut sums[q[i] * g.k + k]; *to = add(*to, g.facing[s * g.k + k], g.counts[s] * b[i]) }
                }
            }
        }
        for _ in 0..12 {
            for (i, p) in used.iter().enumerate() {
                let own = near[i].get(&i).copied().unwrap_or(0.0);
                if own <= 1e-7 { continue }
                for k in 0..g.k {
                    let mut to = sums[i * g.k + k];
                    for (j, w) in near[i].iter().filter(|x| *x.0 != i) { to = add(to, self.light[used[*j] * g.k + k], -w) }
                    // A little of what the skin has there, or two points with nearly nothing between them run away.
                    self.light[p * g.k + k] = add(to.map(|x| x / (own * 1.05)), g.out[p * g.k + k], 0.05 / 1.05);
                }
            }
        }
        self.again(g);
    }

    fn change(&self, g: &Ground, gone: Vec<usize>, new: Vec<[usize; 3]>, most: f32) -> Option<Change> {
        let mut more = 0.0;
        for t in &new { more += self.form(g, *t)? }
        for &t in &gone { more -= self.sum(g, t) }
        let (mut covers, mut costs) = (vec![vec![]; new.len()], vec![vec![]; new.len()]);
        let uv: Vec<[[f32; 2]; 3]> = new.iter().map(|t| t.map(|i| g.uvs[i])).collect();
        for &s in gone.iter().flat_map(|&t| &self.covers[t]) {
            let (i, _) = uv.iter().enumerate().map(|(i, p)| (i, shares(*p, g.uv[s]).into_iter().fold(f32::MAX, f32::min))).max_by(|a, b| a.1.total_cmp(&b.1))?;
            let c = self.off(g, new[i], s);
            more += c;
            covers[i].push(s);
            costs[i].push(c);
            if more > most { return None }
        }
        Some(Change { more, gone, new, covers, costs })
    }

    pub fn apply(&mut self, g: &Ground, c: Change) {
        for t in c.gone { if let Some(old) = self.triangles[t].take() { for i in old { self.around[g.net.place[i]].retain(|x| *x != t) } self.covers[t].clear() } }
        for ((t, covers), costs) in c.new.into_iter().zip(c.covers).zip(c.costs) {
            for (&s, &v) in covers.iter().zip(&costs) { self.cost[s] = v }
            let n = self.triangles.len();
            for i in t { self.around[g.net.place[i]].push(n) }
            self.triangles.push(Some(t));
            self.covers.push(covers);
        }
    }

    fn beside(&self, g: &Ground, p: usize) -> BTreeSet<usize> { self.around[p].iter().flat_map(|&t| self.triangles[t].into_iter().flatten()).map(|i| g.net.place[i]).filter(|q| *q != p).collect() }

    /// `u` goes into `v`.
    pub fn collapse(&self, g: &Ground, u: usize, v: usize, most: f32) -> Option<Change> {
        if g.rules.locked.contains(&u) { return None }
        if let Some(f) = self.chains.get(&u).filter(|f| !f.is_empty()) {
            let kinds: BTreeSet<Kind> = f.iter().map(|x| x.1).collect();
            if f.len() != 2 || kinds.len() != 1 || !f.iter().any(|x| x.0 == v) { return None }
            // A ring stays a ring.
            let other = f.iter().find(|x| x.0 != v)?.0;
            if self.chains.get(&v).is_some_and(|x| x.iter().any(|x| x.0 == other)) { return None }
        }
        let place = |i: usize| g.net.place[i];
        let (dying, stays): (Vec<usize>, Vec<usize>) = self.around[u].iter().partition(|&&t| self.triangles[t].is_some_and(|t| t.iter().any(|&i| place(i) == v)));
        if self.beside(g, u).intersection(&self.beside(g, v)).count() != dying.len() || dying.is_empty() { return None }
        let mut to: BTreeMap<usize, usize> = BTreeMap::new();
        for &t in &dying {
            let t = self.triangles[t]?;
            let (a, b) = (*t.iter().find(|&&i| place(i) == u)?, *t.iter().find(|&&i| place(i) == v)?);
            if to.insert(a, b).is_some_and(|o| o != b) { return None }
        }
        let mut new = vec![];
        for &t in &stays { let mut t = self.triangles[t]?; for i in &mut t { if place(*i) == u { *i = *to.get(i)? } } new.push(t) }
        self.change(g, self.around[u].clone(), new, most)
    }

    pub fn collapsed(&mut self, u: usize, v: usize) {
        let Some(f) = self.chains.remove(&u) else { return };
        for (o, kind) in f.iter().copied() {
            if let Some(x) = self.chains.get_mut(&o) { x.remove(&(u, kind)); }
            if o != v { self.chains.entry(o).or_default().insert((v, kind)); self.chains.entry(v).or_default().insert((o, kind)); }
        }
    }

    /// The edge between two triangles is turned.
    pub fn flip(&self, g: &Ground, a: usize, b: usize, most: f32) -> Option<Change> {
        if self.chains.get(&a).is_some_and(|f| f.iter().any(|x| x.0 == b)) { return None }
        let place = |i: usize| g.net.place[i];
        let two: Vec<usize> = self.around[a].iter().copied().filter(|&t| self.triangles[t].is_some_and(|t| t.iter().any(|&i| place(i) == b))).collect();
        let [s, t] = two[..] else { return None };
        let (s, t) = (self.triangles[s]?, self.triangles[t]?);
        let far = |t: [usize; 3]| t.iter().position(|&i| place(i) != a && place(i) != b);
        let (i, j) = (far(s)?, far(t)?);
        let (c, d) = (s[i], t[j]);
        // s goes round c, x, y; t goes round d, y, x.
        let (x, y) = (s[(i + 1) % 3], s[(i + 2) % 3]);
        if place(c) == place(d) || self.around[place(c)].iter().any(|&t| self.triangles[t].is_some_and(|t| t.iter().any(|&i| place(i) == place(d)))) { return None }
        self.change(g, two, vec![[c, x, d], [d, y, c]], most)
    }

    /// Another point of the net in the place of `u`.
    pub fn swap(&self, g: &Ground, u: usize, w: usize, most: f32) -> Option<Change> {
        if self.used(w) || g.rules.locked.contains(&u) { return None }
        let of = |p: usize| g.chains.get(&p).map(|f| f.iter().map(|x| x.1).collect::<Vec<_>>()).unwrap_or_default();
        let (a, b) = (of(u), of(w));
        if a != b || a.contains(&Kind::Cut) || a.windows(2).any(|k| k[0] != k[1]) { return None }
        let new = self.around[u].iter().map(|&t| self.triangles[t].map(|t| t.map(|i| if g.net.place[i] == u { w } else { i }))).collect::<Option<Vec<_>>>()?;
        self.change(g, self.around[u].clone(), new, most)
    }

    pub fn swapped(&mut self, u: usize, w: usize) {
        self.lift[u] = 0.0;
        let Some(f) = self.chains.remove(&u) else { return };
        for (o, kind) in &f { if let Some(x) = self.chains.get_mut(o) { x.remove(&(u, *kind)); x.insert((w, *kind)); } }
        self.chains.insert(w, f);
    }

    /// A point more, in the middle of a triangle.
    pub fn split(&self, g: &Ground, t: usize, w: usize) -> Option<Change> {
        let c = self.triangles[t]?;
        self.change(g, vec![t], vec![[c[0], c[1], w], [c[1], c[2], w], [c[2], c[0], w]], f32::MAX)
    }

    /// A point more on a rim or on the middle, between `a` and `b`.
    pub fn part(&self, g: &Ground, a: usize, b: usize, w: usize) -> Option<Change> {
        let place = |i: usize| g.net.place[i];
        let one: Vec<usize> = self.around[a].iter().copied().filter(|&t| self.triangles[t].is_some_and(|t| t.iter().any(|&i| place(i) == b))).collect();
        let [t] = one[..] else { return None };
        let c = self.triangles[t]?;
        let put = |p: usize| c.map(|i| if place(i) == p { w } else { i });
        self.change(g, one, vec![put(a), put(b)], f32::MAX)
    }

    pub fn parted(&mut self, a: usize, b: usize, w: usize) {
        let Some(&(_, kind)) = self.chains.get(&a).and_then(|f| f.iter().find(|x| x.0 == b)) else { return };
        for (x, y) in [(a, b), (b, a)] { if let Some(f) = self.chains.get_mut(&x) { f.remove(&(y, kind)); f.insert((w, kind)); } }
        self.chains.insert(w, [(a, kind), (b, kind)].into());
    }

    pub fn places(&self) -> Vec<usize> { (0..self.around.len()).filter(|&p| !self.around[p].is_empty()).collect() }

    /// Gives up points until so many triangles are left.
    pub fn lessen(&mut self, g: &Ground, goal: usize) {
        let mut queue: BTreeSet<(u32, usize, usize)> = BTreeSet::new();
        let mut known: HashMap<(usize, usize), u32> = HashMap::new();
        // Costs can be below nothing: a sliver gone. Ordered as numbers, whatever their sign.
        let key = |c: f32| { let b = c.to_bits(); if b >> 31 == 1 { !b } else { b | 0x8000_0000 } };
        let worth = |m: &Mesh, u: usize, v: usize| m.collapse(g, u, v, f32::MAX).map(|c| { let gone = c.gone.len() - c.new.len(); key(c.more / gone.max(1) as f32) });
        let mut fresh: Vec<usize> = self.places();
        let mut left = self.count();
        loop {
            for &u in &fresh {
                for v in self.beside(g, u) {
                    if let Some(old) = known.remove(&(u, v)) { queue.remove(&(old, u, v)); }
                    if let Some(w) = worth(self, u, v) { known.insert((u, v), w); queue.insert((w, u, v)); }
                }
            }
            if left <= goal { return }
            let Some((_, u, v)) = queue.pop_first() else { return };
            known.remove(&(u, v));
            let Some(c) = self.collapse(g, u, v, f32::MAX) else { continue };
            left -= c.gone.len() - c.new.len();
            let near = self.beside(g, u);
            self.apply(g, c);
            self.collapsed(u, v);
            self.lift[u] = 0.0;
            let dead: Vec<(usize, usize)> = known.keys().filter(|k| k.0 == u || k.1 == u).copied().collect();
            for d in dead { if let Some(old) = known.remove(&d) { queue.remove(&(old, d.0, d.1)); } }
            // Whoever shares a triangle with what changed.
            let mut wide: BTreeSet<usize> = near.clone();
            for p in &near { wide.extend(self.beside(g, *p)) }
            fresh = wide.into_iter().filter(|&p| self.used(p)).collect();
        }
    }

    /// The best height over the skin for each point, one after another.
    fn raise(&mut self, g: &Ground, p: usize) -> f32 {
        if g.rules.lift == 0.0 || self.chains.get(&p).is_some_and(|f| f.iter().any(|x| x.1 != Kind::Middle && x.1 != Kind::Cut)) { return 0.0 }
        let (mut a, mut b) = (0.0f32, 1e-6f32);
        for &t in &self.around[p] {
            let Some(c) = self.triangles[t] else { continue };
            let Some(i) = c.iter().position(|&i| g.net.place[i] == p) else { continue };
            for &s in &self.covers[t] {
                let share = shares(c.map(|i| g.uvs[i]), g.uv[s]);
                for k in 0..g.k {
                    let at = s * g.k + k;
                    let d = sub(g.on[at], mix(share, c.map(|c| self.at(g, c, k))));
                    let n = g.out[p * g.k + k];
                    let w = self.weight[k] * g.counts[s];
                    // Only the depth is mended; to the side it would only slide.
                    let by = dot(n, g.facing[at]) * share[i];
                    a += w * by * dot(d, g.facing[at]);
                    b += w * by * by;
                }
            }
        }
        // Under hair and hats nothing is raised: it would come through.
        let covered = { let uv = g.uvs[p]; uv[1] < 0.3 || g.rules.parts.iter().all(|r| !(0..2).all(|c| uv[c] >= r.0[c] && uv[c] < r.1[c])) };
        let to = (self.lift[p] + a / b).clamp(-g.rules.lift, if covered { 0.0 } else { g.rules.lift });
        let before: f32 = self.around[p].iter().map(|&t| self.sum(g, t)).sum();
        let old = std::mem::replace(&mut self.lift[p], to);
        let star = self.around[p].clone();
        let costs: Vec<f32> = star.iter().flat_map(|&t| self.covers[t].iter().map(move |&s| (t, s))).map(|(t, s)| self.off(g, self.triangles[t].expect("it is there"), s)).collect();
        let form: Option<f32> = star.iter().map(|&t| self.form(g, self.triangles[t]?)).sum();
        let after = costs.iter().sum::<f32>() + form.unwrap_or(f32::MAX);
        if after < before {
            let mut c = costs.into_iter();
            for t in star { for i in 0..self.covers[t].len() { let s = self.covers[t][i]; self.cost[s] = c.next().expect("one each") } }
            before - after
        } else { self.lift[p] = old; 0.0 }
    }

    /// Turns edges, moves points to others of the net and raises them while that helps.
    pub fn settle(&mut self, g: &Ground, rounds: usize) {
        for _ in 0..rounds {
            self.enlighten(g);
            let mut won = 0.0;
            let mut two: BTreeSet<[usize; 2]> = BTreeSet::new();
            for t in self.triangles.iter().flatten() { for k in 0..3 { let (a, b) = (g.net.place[t[k]], g.net.place[t[(k + 1) % 3]]); two.insert([a.min(b), a.max(b)]); } }
            for [a, b] in two { if let Some(c) = self.flip(g, a, b, -1e-6) { won -= c.more; self.apply(g, c) } }
            for u in self.places() {
                let mut from = u;
                loop {
                    let mut near: BTreeSet<usize> = g.beside[from].clone();
                    if !g.chains.contains_key(&from) { for p in g.beside[from].iter() { near.extend(&g.beside[*p]) } }
                    let best = near.into_iter().filter_map(|w| { let c = self.swap(g, from, w, -1e-6)?; Some((c.more, w)) }).min_by(|a, b| a.0.total_cmp(&b.0));
                    let Some((_, w)) = best else { break };
                    let Some(c) = self.swap(g, from, w, 0.0) else { break };
                    won -= c.more;
                    self.apply(g, c);
                    self.swapped(from, w);
                    from = w;
                }
                won += self.raise(g, from);
            }
            if won < 1e-4 * self.total(g) { return }
        }
    }

    /// Puts so many points more where it is worst, `chance` says how strictly.
    pub fn enrich(&mut self, g: &Ground, count: usize, chance: &mut impl FnMut() -> f32) {
        for _ in 0..count {
            let mut worst: Vec<(f32, usize)> = (0..self.triangles.len()).filter(|&t| self.triangles[t].is_some()).map(|t| (self.covers[t].iter().map(|&s| self.cost[s]).sum::<f32>() * (0.2 + chance()), t)).collect();
            worst.sort_by(|a, b| b.0.total_cmp(&a.0));
            for (_, t) in worst.into_iter().take(12) {
                let Some(c) = self.triangles[t] else { continue };
                let p = c.map(|i| g.uvs[i]);
                let inside = (0..g.uvs.len()).filter(|&w| !g.beside[w].is_empty() && !self.used(g.net.place[w]) && !g.chains.contains_key(&g.net.place[w]) && shares(p, g.uvs[w]).iter().all(|s| *s > 0.02));
                let one = inside.filter_map(|w| Some((self.split(g, t, w)?.more, w))).min_by(|a, b| a.0.total_cmp(&b.0));
                // Or on its edge, if that is a rim.
                let q = c.map(|i| g.net.place[i]);
                let rim = (0..3).filter_map(|k| {
                    let (a, b) = (q[k], q[(k + 1) % 3]);
                    let kind = self.chains.get(&a)?.iter().find(|x| x.0 == b)?.1;
                    if kind == Kind::Cut { return None }
                    // Along the rim of the fine head from one to the other, over points that are not used.
                    let way = |first: usize| { let (mut last, mut at, mut way) = (a, first, vec![]); while at != b { if self.used(at) || way.len() > 60 { return None } way.push(at); let next = g.chains.get(&at)?.iter().find(|x| x.0 != last)?.0; (last, at) = (at, next) } Some(way) };
                    let way = g.chains.get(&a)?.iter().filter(|x| x.1 == kind).filter_map(|x| way(x.0)).find(|w| !w.is_empty())?;
                    way.into_iter().filter_map(|w| Some((self.part(g, a, b, w)?.more, w, a, b))).min_by(|a, b| a.0.total_cmp(&b.0))
                }).min_by(|a, b| a.0.total_cmp(&b.0));
                match (one, rim) {
                    (Some((x, _)), Some((y, w, a, b))) if y * 2.0 < x => { if let Some(c) = self.part(g, a, b, w) { self.apply(g, c); self.parted(a, b, w); break } }
                    (None, Some((_, w, a, b))) => { if let Some(c) = self.part(g, a, b, w) { self.apply(g, c); self.parted(a, b, w); break } }
                    (Some((_, w)), _) => { if let Some(c) = self.split(g, t, w) { self.apply(g, c); break } }
                    _ => {}
                }
            }
        }
    }

    /// What each shape is off by, on average over the skin, in units.
    pub fn each(&self, g: &Ground) -> Vec<f32> {
        let mut sums = vec![0.0f32; g.k];
        for (t, c) in self.triangles.iter().enumerate().filter_map(|(i, t)| Some((i, (*t)?))) {
            for &s in &self.covers[t] {
                let b = shares(c.map(|i| g.uvs[i]), g.uv[s]);
                for (k, sum) in sums.iter_mut().enumerate() { let i = s * g.k + k; let d = sub(g.on[i], mix(b, c.map(|c| self.at(g, c, k)))); *sum += g.counts[s] * dot(d, g.facing[i]).powi(2) }
            }
        }
        let all: f32 = g.counts.iter().sum();
        sums.into_iter().map(|s| (s / all).sqrt()).collect()
    }
}
