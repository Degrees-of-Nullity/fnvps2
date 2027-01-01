//! What is kept must not lose what it stands on. A level keeps the parts of a model by their size, each for itself, so the thin legs of a tank were
//! gone and the tank was in the sky.

use super::*;

/// Parts whose boxes are no farther from each other than this touch.
const TOUCH: f32 = 4.0;

/// How far a point of a model is over the ground, if that is known.
pub(super) type Over<'a> = &'a (dyn Fn(&[f32; 3]) -> Option<f32> + Sync);

/// A part, or all leaves of a crown together.
struct Piece {
    of: Vec<usize>,
    low: [f32; 3],
    high: [f32; 3],
    /// How low one comes from it, always down to what it touches.
    deep: f32,
    leaves: bool,
    kept: bool,
}

pub(super) struct Stands {
    pieces: Vec<Piece>,
    /// Of each which ones it touches.
    touch: Vec<Vec<usize>>,
}

/// The coarsest form of a post: one of its sides, for both sides of everything are drawn. `east`: rather one that looks east or west, so that not all
/// posts of a roof are seen from the edge at the same time. Nothing when it has no side of two triangles that is as long as it is.
fn post(m: &Mesh, east: bool) -> Option<Mesh> {
    if m.triangles.len() <= 2 { return None }
    let at = |i: u32| m.points[i as usize].position;
    let same = |a: u32, b: u32| length(at(a), at(b)) < 0.01;
    let long = extent(m)?.2;
    let mut best: Option<(f32, [usize; 2])> = None;
    for (i, a) in m.triangles.iter().enumerate() {
        for (j, b) in m.triangles.iter().enumerate().skip(i + 1) {
            if a.iter().filter(|&&p| b.iter().any(|&q| same(p, q))).count() != 2 { continue }
            let (low, high) = bounds(a.iter().chain(b).map(|&p| at(p)).collect::<Vec<_>>().iter())?;
            if (0..3).map(|k| high[k] - low[k]).fold(0.0, f32::max) < 0.9 * long { continue }
            let normal = |t: &[u32; 3]| {
                let [p, q, r] = t.map(at);
                let (u, v): ([f32; 3], [f32; 3]) = (std::array::from_fn(|k| q[k] - p[k]), std::array::from_fn(|k| r[k] - p[k]));
                [0, 1, 2].map(|k| u[(k + 1) % 3] * v[(k + 2) % 3] - u[(k + 2) % 3] * v[(k + 1) % 3])
            };
            let (n, o) = (normal(a), normal(b));
            // Twice its surface, and twice that for the side that is asked for.
            let size = |n: [f32; 3]| length(n, [0.0; 3]) + n[usize::from(!east)].abs();
            let worth = size(n) + size(o);
            if best.is_none_or(|b| worth > b.0 * 1.001) { best = Some((worth, [i, j])) }
        }
    }
    let mut out = Mesh { texture: m.texture, points: vec![], triangles: vec![] };
    for t in best?.1.map(|k| m.triangles[k]) {
        let first = out.points.len() as u32;
        out.points.extend(t.map(|i| m.points[i as usize]));
        out.triangles.push([first, first + 1, first + 2]);
    }
    Some(out)
}

impl Stands {
    pub(super) fn new(s: &Source) -> Stands {
        let mut crowns: BTreeMap<[u32; 4], usize> = BTreeMap::new();
        let mut pieces: Vec<Piece> = vec![];
        for (n, p) in s.parts.iter().enumerate() {
            let Some((low, high)) = bounds(p.mesh.points.iter().map(|q| &q.position)) else { continue };
            if let Some(c) = p.crown {
                let at = *crowns.entry([c.0[0], c.0[1], c.0[2], c.1].map(f32::to_bits)).or_insert(pieces.len());
                if let Some(o) = pieces.get_mut(at) {
                    o.of.push(n);
                    (o.low, o.high) = (std::array::from_fn(|i| o.low[i].min(low[i])), std::array::from_fn(|i| o.high[i].max(high[i])));
                    continue;
                }
            }
            pieces.push(Piece { of: vec![n], low, high, deep: low[2], leaves: p.crown.is_some() || front::copy_of(p).is_some(), kept: false });
        }
        let mut order: Vec<usize> = (0..pieces.len()).collect();
        order.sort_by(|&a, &b| pieces[a].low[0].total_cmp(&pieces[b].low[0]));
        let mut touch = vec![vec![]; pieces.len()];
        for (i, &a) in order.iter().enumerate() {
            for &b in order[i + 1..].iter().take_while(|&&b| pieces[b].low[0] <= pieces[a].high[0] + TOUCH) {
                if (1..3).all(|k| pieces[a].low[k] <= pieces[b].high[k] + TOUCH && pieces[b].low[k] <= pieces[a].high[k] + TOUCH) {
                    touch[a].push(b);
                    touch[b].push(a);
                }
            }
        }
        touch.iter_mut().for_each(|t| t.sort_unstable());
        let mut s = Stands { pieces, touch };
        for a in s.upwards() {
            s.pieces[a].deep = s.under(a).map(|b| s.pieces[b].deep).fold(s.pieces[a].low[2], f32::min);
        }
        s
    }

    /// The lowest first.
    fn upwards(&self) -> Vec<usize> {
        let mut order: Vec<usize> = (0..self.pieces.len()).collect();
        order.sort_by(|&a, &b| self.pieces[a].low[2].total_cmp(&self.pieces[b].low[2]).then(a.cmp(&b)));
        order
    }

    /// What one stands on: what it touches and what begins lower. Nothing stands on leaves.
    fn under(&self, a: usize) -> impl Iterator<Item = usize> + '_ {
        self.touch[a].iter().copied().filter(move |&b| !self.pieces[b].leaves && self.pieces[b].low[2] < self.pieces[a].low[2] - 1.0)
    }

    fn grounded(&self, s: &Source, a: usize, error: f32, over: Option<Over>) -> bool {
        let Some(over) = over else { return false };
        let p = &self.pieces[a];
        p.of.iter().flat_map(|&n| &s.parts[n].mesh.points).filter(|q| q.position[2] <= p.low[2] + error).any(|q| over(&q.position).is_none_or(|h| h <= error))
    }

    /// Adds to a level what is needed to hold up what it has, or leaves that out when it would cost more triangles than it has itself and both together
    /// show too little for them, unless it `stays`. How wrong it is, how high over the ground something may be, and from how far away one sees it. `key`: of the
    /// parts that come back, in their coarsest form that is as long as they are.
    pub(super) fn up(&mut self, s: &Source, (wrong, error, far): (f32, f32, f32), (over, stays): (Option<Over>, &dyn Fn(usize) -> bool), key: (i32, i32), levels: &mut [Option<(i32, i32)>], out: &mut [Option<Arc<Mesh>>]) {
        for p in &mut self.pieces { p.kept = p.of.iter().any(|&n| out[n].is_some()) }
        // From below: what is under one has what it needs when its turn comes. It is held by the ground, by something kept that is held, or because in the
        // whole model too nothing goes deeper than the error.
        let mut holds = vec![false; self.pieces.len()];
        for a in self.upwards() {
            let own = |b: usize| self.pieces[b].low[2] - self.pieces[b].deep <= error || self.grounded(s, b, error, over);
            holds[a] = own(a) || self.under(a).any(|b| self.pieces[b].kept && holds[b]);
            if !self.pieces[a].kept || holds[a] { continue }
            let (mut next, mut more) = (vec![a], BTreeSet::new());
            while let Some(b) = next.pop() {
                if b != a && holds[b] { continue }
                // Those that lead down.
                for c in self.under(b).filter(|&c| self.pieces[c].deep < self.pieces[a].low[2] - error) { if more.insert(c) { next.push(c) } }
            }
            more.retain(|&b| !self.pieces[b].kept);
            let own: usize = self.pieces[a].of.iter().filter_map(|&n| out[n].as_ref()).map(|m| m.triangles.len()).sum();
            // What is thinner than the error can be one side of itself.
            let forms: Vec<_> = more.iter().flat_map(|&b| self.pieces[b].of.iter().map(move |&n| (b, n))).enumerate().map(|(i, (b, n))| {
                let (level, whole) = s.parts[n].level_kept(key);
                let p = &self.pieces[b];
                let mut wide: [f32; 3] = std::array::from_fn(|k| p.high[k] - p.low[k]);
                wide.sort_by(f32::total_cmp);
                let one = if wide[1] <= wrong { post(&whole, i % 2 == 1) } else { None };
                (n, (level, one.map_or(whole, Arc::new)))
            }).collect();
            let cost: usize = forms.iter().map(|f| f.1.1.triangles.len()).sum();
            // Both stay when it is not much, or when there is enough to see for it from where the level begins.
            let dots = self.pieces[a].of.iter().chain(forms.iter().map(|f| &f.0)).map(|&n| s.parts[n].area).sum::<f32>() / 4.0 * (FOCAL / far).powi(2);
            if cost > own && dots < SHOWS * (own + cost) as f32 && !self.pieces[a].of.iter().any(|&n| stays(n)) {
                self.pieces[a].kept = false;
                for &n in &self.pieces[a].of { (levels[n], out[n]) = (None, None) }
                continue;
            }
            // From below again, for one of them may stand on another.
            holds[a] = true;
            more.iter().for_each(|&b| (self.pieces[b].kept, holds[b]) = (true, true));
            for (n, (level, own)) in forms { (levels[n], out[n]) = (Some(level), Some(own)) }
        }
    }

    /// The lowest point of each kept part that touches nothing kept that begins lower, and whether the whole model goes deeper from there by more than
    /// the error. Of these parts only. What is kept but cannot be seen (`Part::gone`) holds nothing.
    pub(super) fn loose(&self, s: &Source, error: f32, out: &[Option<Arc<Mesh>>], parts: &[usize]) -> Vec<([f32; 3], bool)> {
        let there = |n: &usize| out[*n].is_some() && !s.parts[*n].gone;
        let kept = |b: usize| self.pieces[b].of.iter().any(there);
        let of: HashSet<usize> = parts.iter().copied().collect();
        (0..self.pieces.len()).filter(|&a| of.contains(&self.pieces[a].of[0]) && kept(a) && !self.under(a).any(kept)).filter_map(|a| {
            let low = self.pieces[a].of.iter().filter(|n| there(n)).flat_map(|&n| &s.parts[n].mesh.points).map(|p| p.position).min_by(|a, b| a[2].total_cmp(&b[2]))?;
            Some((low, self.pieces[a].low[2] - self.pieces[a].deep > error))
        }).collect()
    }
}
