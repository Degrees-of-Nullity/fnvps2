//! What the land in pieces shows from a place and a list of `Shared` does not, and why; and how bright the ground is from far away in both.
//! For finding rules that are wrong, nothing that is written needs it.

use super::give::{Given, Listed};
use super::*;

/// A part of the land in pieces that is seen from a place, larger than so many pixels, and is not in the list.
#[derive(Debug, Clone)]
pub struct Lost {
    pub square: (i32, i32),
    /// The placed thing; 0: of the merged ones.
    pub id: u32,
    pub model: String,
    pub picture: String,
    pub alpha: Alpha,
    /// How long it looks, and how far it is.
    pub pixels: f32,
    /// Dots of the pictures all around the eyes that show it.
    pub dots: u32,
    pub far: f32,
    pub middle: [f32; 3],
    pub why: String,
}

/// The old piece of a square: how coarse it is, and what is in it.
pub struct Known {
    rough: Rough,
    meshes: (Vec<Mesh>, Vec<(u32, There)>),
}

type Bound = ([f32; 3], [f32; 3]);

fn meet(a: &Bound, b: &Bound, more: f32) -> bool {
    (0..3).all(|i| a.0[i] - more <= b.1[i] && b.0[i] <= a.1[i] + more)
}

/// The pictures of merged things have other holes and sheets of their own here (`far`): they are the same as long as the file is.
fn same(a: &str, b: &str) -> bool {
    let file = |s: &str| s.rsplit_once(' ').map_or(s, |s| s.0).trim_end_matches(" boards").to_string();
    a == b || a.contains("\\lod\\") && file(a) == file(b)
}

fn middle(b: &Bound) -> [f32; 3] {
    std::array::from_fn(|i| (b.0[i] + b.1[i]) / 2.0)
}

impl Given<'_> {
    /// Everything that a list draws: thing, level, picture, and the box of a triangle in the world.
    fn drawn(&self, l: &Listed) -> Vec<(u32, u8, u32, Bound)> {
        let mut out = vec![];
        for u in &l.uses {
            let i = self.place_of[&u.id];
            let t = &self.s.things[i as usize];
            if u.level == CARDS {
                out.push((i, CARDS, u32::MAX, (t.low, t.high)));
                continue;
            }
            let of = &self.s.models[t.model as usize].shapes[u.shape as usize].levels[u.level as usize];
            for g in of.groups.iter().enumerate().filter(|g| u.mask >> g.0 & 1 == 1).map(|g| g.1) {
                for b in &of.batches[g.0 as usize..(g.0 + g.1) as usize] {
                    for c in of.corners[b.first as usize..(b.first + b.count) as usize].chunks(3) {
                        out.push((i, u.level, b.texture, bounds(c.iter().map(|p| t.at.place(p.position)).collect::<Vec<_>>().iter()).expect("three corners")));
                    }
                }
            }
        }
        out
    }

    /// The parts of the piece for the square `of` that are seen from the place of `l` and are not in it.
    pub fn lost(&self, land: &Land, of: &Spot, l: &Listed, least: f32, known: &mut Option<Known>) -> Result<(usize, u64, Vec<Lost>), Box<dyn Error + Send + Sync>> {
        if known.is_none() {
            let rough = land.piece(of)?.rough;
            *known = Some(Known { rough, meshes: land.meshes(of, rough) });
        }
        let Known { rough, meshes: (meshes, whose) } = known.as_ref().expect("just made");
        let (rough, mut meshes) = (*rough, meshes.clone());
        // Of the merged ones: which is known only when they are asked for one after the other. They come last.
        let merged = {
            let mut out = vec![];
            for b in &land.blocks {
                land.place(b.left(&land.rule, &Transform::IDENTITY, of, rough), &Transform::IDENTITY, rough, |far| far >= land.rule.see.objects * CELL && far < land.rule.see.blocks * CELL, &mut out);
            }
            out.len()
        };
        let first = meshes.len() - merged;
        let see = |m: &mut Mesh| std::mem::take(&mut m.triangles).iter().map(|t| t.map(|i| m.points[i as usize].position)).collect::<Vec<_>>();
        let blank = |alpha| Indexed { width: 8, height: 8, palette: vec![], indices: vec![], alpha };
        let mut room = Room { id: 0, doors: vec![], visible: None, light: None, spawn: [0.0; 3], yaw: 0.0, background: [0; 3], collision: Collision::build(&[])?, opaque: 0, textures: vec![blank(Alpha::Opaque), blank(Alpha::Cutout)], batches: vec![], vertices: vec![], loose: vec![] };
        let (mut from, mut boxes) = (vec![], vec![]);
        for (n, m) in meshes.iter_mut().enumerate() {
            let alpha = land.pictures.at(m.texture).alpha;
            let all = see(m);
            boxes.push(bounds(all.iter().flatten()).unwrap_or_default());
            for some in all.chunks(24) {
                let (min, max) = bounds(some.iter().flatten()).expect("corners");
                room.batches.push(room::Batch { texture: u32::from(alpha != Alpha::Opaque), first: room.vertices.len() as u32, count: some.len() as u32 * 3, min, max });
                room.vertices.extend(some.iter().flatten().map(|&position| Vertex { position, uv: [0.0; 2], color: [128; 4] }));
                from.push(n);
            }
        }
        let spot = spot_of(l.square);
        let eyes = self.s.eyes(&spot, 5);
        let mut seen = vec![0u32; meshes.len()];
        for e in &eyes {
            room::visible::weigh(&room, *e).iter().zip(&from).for_each(|(s, &n)| seen[n] += s);
        }
        let drawn = self.drawn(l);
        let may = self.s.may(&spot);
        let name = |t: u32| self.s.pictures.at(t as usize).name.clone();
        let mut names: HashMap<u32, String> = HashMap::new();
        for d in drawn.iter().filter(|d| d.2 != u32::MAX) {
            names.entry(d.2).or_insert_with(|| name(d.2));
        }
        let (mut parts, mut dots, mut out) = (0, 0u64, vec![]);
        for (n, m) in meshes.iter().enumerate().filter(|m| seen[m.0] > 0) {
            let (id, there) = whose[n];
            if id == 0 && n < first || matches!(there, There::Card) {
                continue;
            }
            let b = boxes[n];
            let far = eyes.iter().map(|e| (0..3).map(|i| (b.0[i] - e[i]).max(e[i] - b.1[i]).max(0.0).powi(2)).sum::<f32>().sqrt()).fold(f32::MAX, f32::min);
            let pixels = length(b.0, b.1) * FOCAL / far.max(100.0);
            if pixels < least {
                continue;
            }
            parts += 1;
            dots += u64::from(seen[n]);
            let shown = land.pictures.at(m.texture);
            let more = (far * 0.02).clamp(8.0, 200.0);
            let own = self.place_of.get(&id);
            // The same picture there, or, of a thing, its card.
            // Of a thing with what lies on it (`Land::with`), whichever of them has it.
            if drawn.iter().any(|d| d.1 == CARDS && id != 0 && Some(&d.0) == own || d.2 != u32::MAX && same(&names[&d.2], &shown.name) && meet(&d.3, &b, more)) {
                continue;
            }
            let has = |t: &Thing| self.s.models[t.model as usize].shapes.iter().enumerate().filter_map(|(k, s)| {
                let levels: Vec<usize> = s.levels.iter().enumerate().filter(|l| l.1.batches.iter().any(|b| same(&name(b.texture), &shown.name))).map(|l| l.0).collect();
                (!levels.is_empty()).then(|| (k, levels, s.levels.len()))
            }).collect::<Vec<_>>();
            // What lies on a thing is a thing of its own here.
            let on = |i: &&u32| { let t = &self.s.things[**i as usize]; !has(t).is_empty() };
            let other = if id != 0 && own.filter(on).is_none() { (0..self.s.things.len() as u32).find(|i| { let t = &self.s.things[*i as usize]; t.id != 0 && meet(&(t.low, t.high), &b, 8.0) && on(&i) }) } else { None };
            let own = other.as_ref().or(own);
            let id = own.filter(|_| id != 0).map_or(id, |&i| self.s.things[i as usize].id);
            let why = if let Some(&i) = own.filter(|_| id != 0) {
                let t = &self.s.things[i as usize];
                let (model, near) = (&self.s.models[t.model as usize], spot.gap([t.low[0], t.low[1]], [t.high[0], t.high[1]]));
                let size = length(model.low, model.high) * t.at.scale * FOCAL / near.max(300.0);
                let used: Vec<_> = l.uses.iter().filter(|u| u.id == id).map(|u| (u.shape, u.level)).collect();
                let levels = has(t);
                if !may.iter().any(|m| m.thing == i) {
                    if size < trial::LEAST { "thing: smaller than LEAST".into() } else { {
                        let g = grid_of(t.at.translation[0], t.at.translation[1]);
                        let low = [g.0 as f32 * CELL, g.1 as f32 * CELL];
                        let covered = drawn.iter().any(|d| self.s.things[d.0 as usize].id == 0 && meet(&d.3, &b, more));
                        match (spot.gap(low, low.map(|v| v + CELL)) < THINGS * CELL, covered) {
                            (true, true) => "thing: beyond ALL in a near square, another tile covers it".into(),
                            (true, false) => format!("thing: beyond ALL in a near square, nothing stands for it ({size:.0} px, near {near:.0}, far {} wall {})", model.far, model.wall),
                            (false, true) => "thing: beyond THINGS, its tile covers it".to_string(),
                            (false, false) => format!("thing: beyond THINGS, and not in its tile (near {near:.0}, far {})", model.far),
                        }
                    } }
                } else if levels.is_empty() {
                    "thing: in no level".into()
                } else if used.is_empty() {
                    "thing: none of it seen by the eyes".to_string()
                } else if let Some((k, of, _)) = levels.iter().find(|v| used.iter().any(|u| usize::from(u.0) == v.0 && !v.1.contains(&usize::from(u.1)))) {
                    format!("thing: its level {} has it no more, the last is {}", used.iter().find(|u| usize::from(u.0) == *k).map_or(0, |u| u.1), of.last().unwrap())
                } else {
                    format!("thing: masked ({})", self.before(l, &eyes, i, &shown.name, &b))
                }
            } else if id != 0 {
                "thing: unknown to Shared".into()
            } else {
                let mid = middle(&b);
                let near = |t: &Thing| meet(&(t.low, t.high), &b, 1.0);
                let tiles: Vec<u32> = (0..self.s.things.len() as u32).filter(|&i| { let t = &self.s.things[i as usize]; t.id == 0 && near(t) && !has(t).is_empty() }).collect();
                let used = |i: u32| l.uses.iter().find(|u| self.place_of[&u.id] == i);
                let g = grid_of(mid[0], mid[1]);
                let low = [g.0 as f32 * CELL, g.1 as f32 * CELL];
                let gap = spot.gap(low, low.map(|v| v + CELL));
                if tiles.is_empty() {
                    "merged: in no level of any tile".into()
                } else if tiles.iter().all(|i| !self.tile_of.contains_key(i)) {
                    "merged: its tile lost its square to another".into()
                } else if let Some(u) = tiles.iter().find_map(|&i| used(i)) {
                    let of = has(&self.s.things[self.place_of[&u.id] as usize]);
                    if of.iter().any(|v| v.1.contains(&usize::from(u.level))) { format!("merged: masked ({})", self.before(l, &eyes, self.place_of[&u.id], &shown.name, &b)) } else { format!("merged: its level {} has it no more, the last is {}", u.level, of.iter().flat_map(|v| &v.1).max().unwrap()) }
                } else if gap < THINGS * CELL {
                    "merged: the square is near, its things are drawn".into()
                } else if tiles.iter().any(|&i| may.iter().any(|m| m.thing == i)) {
                    "merged: none of its tile seen by the eyes".into()
                } else {
                    format!("merged: its tile is not asked for (square {gap:.0} away)")
                }
            };
            let model = own.filter(|_| id != 0).and_then(|&i| self.s.path(self.s.things[i as usize].model)).cloned().unwrap_or_default();
            out.push(Lost { square: l.square, id, model, picture: shown.name.clone(), alpha: shown.alpha, pixels, dots: seen[n], far, middle: middle(&b), why });
        }
        Ok((parts, dots, out))
    }

    /// Of each model whose card may be asked for: file, whether a plant, whether a card stands for it, how much of the card it fills, how high it is
    /// against its shorter side, how long, and the triangles of its levels.
    pub fn cards(&self) -> Vec<(String, bool, bool, f32, f32, f32, Vec<usize>)> {
        self.s.models.par_iter().enumerate().filter(|m| !m.1.shapes.is_empty() && !m.1.carried && m.1.of.is_some()).filter_map(|(i, m)| {
            let p = self.card(i)?;
            let size: [f32; 3] = std::array::from_fn(|i| m.high[i] - m.low[i]);
            let fill = p.rgba.iter().filter(|p| p[3] > 0).count() as f32 / p.rgba.len() as f32;
            Some((self.s.path(i as u32)?.clone(), m.plant, m.card, fill, size[2] / size[0].min(size[1]).max(1.0), length(m.low, m.high), m.shapes.iter().flat_map(|s| s.levels.iter().map(|l| l.corners.len() / 3)).collect()))
        }).collect()
    }

    /// What stands before the triangles with this picture in this box, that a level has and a list leaves out: the thing's own surfaces, another thing,
    /// or the ground, and how far before it, seen by the eye for which it is least.
    fn before(&self, l: &Listed, eyes: &[[f32; 3]], i: u32, picture: &str, b: &Bound) -> String {
        let spot = spot_of(l.square);
        let mut walls: Vec<(Option<u32>, [[f32; 3]; 3])> = vec![];
        let mut wanted = vec![];
        let mut level = 0;
        for u in &l.uses {
            let n = self.place_of[&u.id];
            let t = &self.s.things[n as usize];
            if u.level == CARDS {
                continue;
            }
            let of = &self.s.models[t.model as usize].shapes[u.shape as usize].levels[u.level as usize];
            for x in &of.batches {
                for c in of.corners[x.first as usize..(x.first + x.count) as usize].as_chunks::<3>().0 {
                    let c = c.map(|p| t.at.place(p.position));
                    if n == i && same(&self.s.pictures.at(x.texture as usize).name, picture) && meet(&bounds(c.iter()).expect("three"), b, 8.0) {
                        wanted.push(std::array::from_fn::<f32, 3, _>(|k| c.iter().map(|c| c[k]).sum::<f32>() / 3.0));
                        level = u.level;
                    } else if x.whole {
                        walls.push((Some(n), c));
                    }
                }
            }
        }
        for (g, p, step, _) in self.s.patches(&spot, GROUND_PIXELS) {
            if l.ground.contains(&(g, p, step as u8)) {
                walls.extend(self.s.corners_of(g, p, step).into_iter().map(|c| (None, c)));
            }
        }
        let mut best: Option<(f32, Option<u32>)> = None;
        for (e, w) in eyes.iter().flat_map(|e| wanted.iter().map(move |w| (e, w))) {
            let d: [f32; 3] = std::array::from_fn(|k| w[k] - e[k]);
            let long = length(*e, *w);
            let mut hit: Option<(f32, Option<u32>)> = None;
            for (who, c) in &walls {
                let sub = |a: [f32; 3], b: [f32; 3]| -> [f32; 3] { std::array::from_fn(|k| a[k] - b[k]) };
                let cross = |a: [f32; 3], b: [f32; 3]| -> [f32; 3] { std::array::from_fn(|k| a[(k + 1) % 3] * b[(k + 2) % 3] - a[(k + 2) % 3] * b[(k + 1) % 3]) };
                let dot = |a: [f32; 3], b: [f32; 3]| (0..3).map(|k| a[k] * b[k]).sum::<f32>();
                let (u, v) = (sub(c[1], c[0]), sub(c[2], c[0]));
                let p = cross(d, v);
                let det = dot(u, p);
                if det.abs() < 1e-3 { continue }
                let s = sub(*e, c[0]);
                let a = dot(s, p) / det;
                let q = cross(s, u);
                let (f, t) = (dot(d, q) / det, dot(v, q) / det);
                if a >= 0.0 && f >= 0.0 && a + f <= 1.0 && t > 0.0 && t < 1.0 && hit.is_none_or(|h| t * long < h.0) {
                    hit = Some((t * long, *who));
                }
            }
            let gap = hit.map_or((0.0, None), |h| (long - h.0, h.1));
            if hit.is_none() {
                return format!("level {level}: nothing before it, too small for the look");
            }
            if best.is_none_or(|b| gap.0 < b.0) {
                best = Some(gap);
            }
        }
        match best {
            None => "it is not there at all".into(),
            Some((gap, None)) => format!("level {level}: the ground is {gap:.0} before it"),
            Some((gap, Some(n))) if n == i => format!("level {level}: its own model is {gap:.0} before it"),
            Some((gap, Some(n))) => { let t = &self.s.things[n as usize]; format!("level {level}: {} is {gap:.0} before it, at level {:?}", self.s.path(t.model).map_or("a tile", |m| m), l.uses.iter().find(|u| self.place_of[&u.id] == n).map(|u| u.level)) }
        }
    }

    /// Everything about the shapes of a model: for each level its error, triangles, and of every part how many of its triangles are left.
    pub fn explain(&self, picture: &str) -> Vec<String> {
        self.s.world.models.par_iter().enumerate().flat_map_iter(|(i, path)| {
            let Some(s) = Source::new(self.game, path, self.s.world.lit[i], 128, &self.s.pictures) else { return vec![] };
            let name = |t: usize| self.s.pictures.at(t).name.clone();
            let of: Vec<usize> = (0..s.parts.len()).filter(|&n| name(s.parts[n].mesh.texture).contains(picture)).collect();
            if of.is_empty() {
                return vec![];
            }
            let things = self.s.things.iter().filter(|t| t.model as usize == i && t.id != 0).count();
            let mut out = vec![format!("{path}: {things} things, {} parts, {} of them with it, long {:.0}, {} shapes, tree {}, pole {:?}", s.parts.len(), of.len(), length(s.low, s.high), self.s.models[i].shapes.len(), self.s.models[i].tree.is_some(), s.pole)];
            for (k, &e) in LEVELS.iter().enumerate() {
                let all = cooked(&s, k, e);
                out.push(format!("  error {e}: {:?}", of.iter().take(12).map(|&n| (all[n].as_ref().map_or(0, |m| m.triangles.len()), s.parts[n].mesh.triangles.len(), s.parts[n].long as i32)).collect::<Vec<_>>()));
            }
            out.push(format!("  rests {:?}", of.iter().take(12).map(|&n| s.rests[n].as_ref().map(|r| r.by.iter().map(|b| b.0).collect::<Vec<_>>())).collect::<Vec<_>>()));
            for (k, sh) in self.s.models[i].shapes.iter().enumerate() {
                out.push(format!("  shape {k}: {:?}", sh.levels.iter().map(|l| (l.error, l.corners.len() / 3, l.batches.iter().filter(|b| name(b.texture as usize).contains(picture)).map(|b| b.count / 3).sum::<u32>())).collect::<Vec<_>>()));
            }
            out
        }).collect()
    }

    /// The file of the model of a placed thing.
    pub fn name(&self, id: u32) -> Option<&str> {
        self.s.path(self.s.things[*self.place_of.get(&id)? as usize].model).map(String::as_str)
    }

    /// The mean colour of the ground from far away in the same patches, on the screen from 0 to 255: of the pictures of the land in pieces, and of the
    /// triangles that `made` gives for a patch. And the units of ground on which it is measured.
    pub fn far_ground(&self, l: &Listed, near: bool, made: &dyn Fn(Grid, u8, u8, bool) -> Vec<[([f32; 3], [f32; 3]); 3]>) -> ([f64; 3], [f64; 3], f64) {
        let spot = spot_of(l.square);
        let ground: Vec<_> = self.s.patches(&spot, GROUND_PIXELS).into_iter().filter(|g| (g.3 > CELL) != near && l.ground.contains(&(g.0, g.1, g.2 as u8))).collect();
        let of: HashSet<(Grid, u8)> = ground.iter().map(|g| (g.0, g.1)).collect();
        let add = |sum: &mut [f64; 4], p: [[f32; 3]; 3], c: [[f32; 3]; 3]| {
            let area = f64::from(((p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[1][1] - p[0][1]) * (p[2][0] - p[0][0])).abs() / 2.0);
            (0..3).for_each(|i| sum[i] += area * f64::from(c.iter().map(|c| c[i]).sum::<f32>() / 3.0));
            sum[3] += area;
        };
        let (mut old, mut new) = ([0.0; 4], [0.0; 4]);
        let see = trial::Options { day: self.day.clone(), ..Default::default() };
        for m in trial::ground(self.game, self.s.world, &spot, &see, GROUND_PIXELS, &self.s.pictures) {
            let shown = self.s.pictures.at(m.texture);
            let (w, h) = (shown.image.width as usize, shown.image.height as usize);
            let dot = |uv: [f32; 2]| shown.image.rgba[((uv[1].rem_euclid(1.0) * h as f32) as usize).min(h - 1) * w + ((uv[0].rem_euclid(1.0) * w as f32) as usize).min(w - 1)];
            for t in &m.triangles {
                let p = t.map(|i| m.points[i as usize]);
                let c: [f32; 2] = std::array::from_fn(|i| p.iter().map(|p| p.position[i]).sum::<f32>() / 3.0);
                let g = grid_of(c[0], c[1]);
                let k = [c[0] - g.0 as f32 * CELL, c[1] - g.1 as f32 * CELL].map(|v| (v / CELL * 4.0) as u8);
                if !of.contains(&(g, k[1] * 4 + k[0])) && !of.contains(&(g, 16)) {
                    continue;
                }
                const N: usize = 6;
                let mut color = [0.0; 3];
                for (a, b) in (0..N).flat_map(|a| (0..N - a).map(move |b| (a, b))) {
                    let w = [(a as f32 + 0.33) / N as f32, (b as f32 + 0.33) / N as f32];
                    let w = [1.0 - w[0] - w[1], w[0], w[1]];
                    let mix = |f: &dyn Fn(&Point) -> f32| (0..3).map(|i| w[i] * f(&p[i])).sum::<f32>();
                    let d = dot([mix(&|p| p.uv[0]), mix(&|p| p.uv[1])]);
                    (0..3).for_each(|i| color[i] += (f32::from(d[i]) * mix(&|p| p.color[i])).min(255.0) / (N * (N + 1) / 2) as f32);
                }
                add(&mut old, p.map(|p| p.position), [color; 3]);
            }
        }
        for &(g, patch, step, _) in &ground {
            made(g, patch, step as u8, !near).iter().for_each(|t| add(&mut new, t.map(|c| c.0), t.map(|c| c.1)));
        }
        ([0, 1, 2].map(|i| old[i] / old[3].max(1.0)), [0, 1, 2].map(|i| new[i] / new[3].max(1.0)), new[3])
    }
}
