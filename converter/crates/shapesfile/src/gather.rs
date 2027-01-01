//! Makes a file out of what the converter knows of the land (`outdoors::pieces::shared::give`) and of what each place draws.

use crate::file::{File, Model, Place, Use, CARD};
use crate::layout::Order;
use crate::payload::{self, Batch, Thing};
use crate::{ground, Name};
use convert::texture;
use gamedata::{to_quat, Day};
use outdoors::game::{Grid, World, CELL};
use outdoors::pieces::shared::give::{Given, Listed, Soil};
use outdoors::pieces::shared::{Unit, PLACE};
use outdoors::trial;
use rayon::prelude::*;
use room::{Alpha, Image, Point, Vertex};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Mutex;

/// Solids reach so far beyond a place, as `Shared::units` names them; and what the store has.
const REACH: f32 = 1536.0;
pub const STORE: u32 = 11 << 20;

/// What is worth telling of a file beside its sizes. Most of it is what the format has no room for.
#[derive(Debug, Clone, Default)]
pub struct Notes {
    /// Batches of shapes; those that are not grey; that shine, which the format does not say; whose picture needs more light than others (this is
    /// in the brightness of their corners); and corners that were too bright for a byte.
    pub batches: usize,
    pub coloured: usize,
    pub shining: usize,
    pub darker: usize,
    /// Batches that lie on a surface.
    pub lying: usize,
    pub too_bright: usize,
    /// Corners of the ground that are, which the ground of today cuts off in the same way.
    pub ground_too_bright: usize,
    /// Things that places draw; of them those that stand in a cell that the reader does not look at, and those that stand in another one than the place.
    pub uses: usize,
    pub not_around: usize,
    pub elsewhere: usize,
    /// Merged tiles among them, their triangles, and those that the parts leave out.
    pub tiles: usize,
    pub tile_triangles: [u64; 2],
    /// Things in the cells of the file: those that stand there, and those of other cells that are drawn from there.
    pub own: usize,
    pub guests: usize,
    /// Pictures that the ground shows and nobody asked for, and those asked for that nothing shows, over all places.
    pub forgotten: usize,
    pub idle: usize,
    /// Pictures that only parts show which no place draws; and those of the coarsest levels that a place does not name, over all places.
    pub unseen: usize,
    pub late: usize,
    /// Heights that are not whole steps of 8 units.
    pub uneven: usize,
    /// Cells whose ground has more pictures than the format has room for; and points where the quarters of a cell do not agree on the colour.
    pub many: usize,
    pub seams: usize,
    /// How often a place asks for distant ground with a step of 1, which the format has not: it gets 2; and by how many pixels that is wrong for
    /// half of them, one in twenty, and at most.
    pub fine: usize,
    pub fine_wrong: [f32; 3],
    /// In the cells of the file: doors that lead somewhere, and triangles of walls that nobody sees. The format has no place for either.
    pub doors: usize,
    pub walls: usize,
}

pub struct Maker<'a> {
    pub given: &'a Given<'a>,
    pub world: &'a World,
    pub day: &'a Day,
    /// By the numbers of the models in `given`; these take the longest, and other files need them again.
    solids: Mutex<HashMap<u32, Option<Vec<u8>>>>,
    cards: Mutex<HashMap<u32, Vec<u8>>>,
}

/// A payload and the pictures of each of its parts; ground has one part.
type Made = (Name, Vec<u8>, Vec<BTreeSet<u32>>, Notes);

impl<'a> Maker<'a> {
    pub fn new(given: &'a Given<'a>, world: &'a World, day: &'a Day) -> Maker<'a> {
        Maker { given, world, day, solids: Mutex::default(), cards: Mutex::default() }
    }

    /// The file for these places. `side` and `most` as in `File`.
    pub fn file(&self, lists: &[Listed], start: ([f32; 3], f32), (side, order, most): (i32, Option<Order>, u64)) -> Result<(File, Notes), String> {
        let given = self.given;
        let mut notes = Notes::default();
        let mut wants: Vec<Vec<Unit>> = lists.par_iter().map(|l| given.units(l)).collect();
        // Distant ground has a corner at every second point at most.
        let mut fine = vec![];
        for (l, want) in lists.iter().zip(&mut wants) {
            for u in want {
                if let Unit::Ground(x, y, patch, step @ 1, true) = u {
                    *step = 2;
                    fine.push(given.ground_error(l.square, ((*x).into(), (*y).into()), *patch, 2));
                }
            }
        }
        fine.sort_by(f32::total_cmp);
        notes.fine = fine.len();
        notes.fine_wrong = [50, 95, 100].map(|p| fine.get(fine.len().saturating_sub(1) * p / 100).copied().unwrap_or(0.0));
        let home = |q: (i32, i32)| [q.0, q.1].map(|v| (v as f32 * PLACE / CELL).floor() as i32);
        let home = |q| { let [x, y] = home(q); (x, y) };

        // The cells of the file; in each what stands there and what its places draw of others.
        let cells: BTreeSet<Grid> = wants.iter().flatten().filter_map(|u| if let Unit::Cell(x, y) = u { Some((i32::from(*x), i32::from(*y))) } else { None }).chain(lists.iter().map(|l| home(l.square))).collect();
        let mut guests: BTreeMap<Grid, BTreeSet<u32>> = BTreeMap::new();
        for l in lists {
            let g = home(l.square);
            for u in &l.uses {
                let t = given.thing(u.id).ok_or(format!("no thing {:08x}", u.id))?;
                let at = outdoors::game::grid_of(t.at.translation[0], t.at.translation[1]);
                let tile = given.about(t.model as usize).tile;
                notes.uses += 1;
                if tile || at != g {
                    guests.entry(g).or_default().insert(u.id);
                    notes.elsewhere += 1;
                    // The reader looks in the cells of the nine places around.
                    let around = (-1..=1).flat_map(|y| (-1..=1).map(move |x| (l.square.0 + x, l.square.1 + y))).any(|q| home(q) == at);
                    notes.not_around += usize::from(tile || !around);
                }
            }
        }
        let crowds: Vec<(Grid, Vec<_>)> = cells.iter().map(|g| {
            let mut all = given.cell(*g);
            notes.own += all.len();
            let more = guests.get(g).into_iter().flatten().filter_map(|id| given.thing(*id));
            all.extend(more);
            notes.guests += all.len();
            all.sort_by_key(|t| t.id);
            (*g, all)
        }).collect();
        notes.guests -= notes.own;

        // The models that anything here is of, by new numbers without gaps.
        let used: BTreeSet<u32> = crowds.iter().flat_map(|c| &c.1).map(|t| t.model).chain(wants.iter().flatten().filter_map(|u| match u { Unit::Shape(m, ..) | Unit::Card(m) | Unit::Solid(m) => Some(u32::from(*m)), _ => None })).collect();
        let models: Vec<u32> = used.into_iter().collect();
        let new: HashMap<u32, u32> = models.iter().enumerate().map(|(i, &m)| (m, i as u32)).collect();
        models.par_iter().filter(|&&m| given.about(m as usize).solid).try_for_each(|&m| self.solid(m).map(|_| ()))?;
        let mut names: BTreeSet<Unit> = models.iter().filter(|m| self.solids.lock().unwrap().get(m).is_some_and(Option::is_some)).map(|&m| Unit::Solid(m as u16)).collect();
        let mut patches: BTreeSet<Name> = BTreeSet::new();
        for u in wants.iter().flatten() {
            match *u {
                Unit::Cell(..) | Unit::List(..) | Unit::Solid(_) => {}
                Unit::Shape(m, s, _) => names.extend([*u, Unit::Shape(m, s, given.about(m.into()).shapes[usize::from(s)] - 1)]),
                Unit::Texture(t, _) => names.extend([*u, Unit::Texture(t, 0)]),
                Unit::Ground(x, y, patch, step, far) => {
                    let name = Name::Ground(x.into(), y.into(), patch, step, far);
                    // The whole cell can always be drawn, so it has its number too.
                    patches.extend([name, Name::Ground(x.into(), y.into(), ground::WHOLE, 32, true)]);
                    names.extend(name.source().map(|_| Unit::Ground(x, y, if far { ground::FAR } else { ground::NEAR }, 1, far)));
                }
                Unit::Card(_) => { names.insert(*u); }
            }
        }
        let made: Vec<Made> = names.par_iter().map(|&u| self.unit(u, &new)).collect::<Result<_, String>>()?;
        let mut known: HashMap<Name, Vec<BTreeSet<u32>>> = HashMap::new();
        let mut units = vec![];
        for (name, bytes, shows, n) in made {
            notes.batches += n.batches;
            notes.coloured += n.coloured;
            notes.shining += n.shining;
            notes.darker += n.darker;
            notes.lying += n.lying;
            notes.too_bright += n.too_bright;
            notes.ground_too_bright += n.ground_too_bright;
            notes.many += n.many;
            notes.seams += n.seams;
            known.insert(name, shows);
            units.push((name, bytes));
        }

        // The index says something of every cell from the first to the last that has a patch, and of a patch we have to know what it shows.
        let grids = || patches.iter().filter_map(|n| if let Name::Ground(x, y, ..) = n { Some((*x, *y)) } else { None });
        let span = |of: fn((i16, i16)) -> i16| Some(grids().map(of).min()?..=grids().map(of).max()?);
        let coarse: BTreeMap<(i16, i16), [u8; ground::COARSE]> = match (span(|g| g.0), span(|g| g.1)) {
            (Some(across), Some(down)) => down.flat_map(|y| across.clone().map(move |x| (x, y))).collect::<Vec<_>>().into_par_iter().filter_map(|at| {
                let g = (at.0.into(), at.1.into());
                let colors: Vec<_> = given.ground_far(g, 16)?.iter().map(color).collect();
                Some(ground::coarse(given.heights(g)?, colors.as_slice().try_into().expect("nine points")).map(|c| (at, c)))
            }).collect::<Result<_, String>>()?,
            _ => BTreeMap::new(),
        };
        let from: HashMap<Name, &Vec<u8>> = units.iter().filter(|u: &&(Name, Vec<u8>)| matches!(u.0, Name::Ground(..))).map(|u| (u.0, &u.1)).collect();
        known.extend(patches.iter().map(|&n| Ok((n, vec![n.source().map(|s| ground::patch(n, from[&s])).transpose()?.map(|p| ground::shows(&p)).unwrap_or_default()]))).collect::<Result<Vec<_>, String>>()?);

        // The places. Their pictures are exactly those that their parts and their ground show.
        let mut sides: BTreeSet<(u32, u8)> = units.iter().filter_map(|u| if let Name::Texture(t, side) = u.0 { Some((t, side)) } else { None }).collect();
        let had = sides.clone();
        // A shape has all of its parts, also those that nobody sees: their pictures have to be there, if only as small as can be.
        sides.extend(known.values().flatten().flatten().map(|&t| (t, 0)));
        notes.unseen = sides.difference(&had).count();
        let mut places = vec![];
        for (l, want) in lists.iter().zip(&wants) {
            let mut shows: BTreeMap<u32, u8> = BTreeMap::new();
            let mut uses = vec![];
            for u in &l.uses {
                let m = given.thing(u.id).expect("looked for before").model;
                uses.push(Use { thing: u.id, shape: u.shape, level: u.level, mask: u.mask });
                if u.level == CARD { continue }
                let parts = &known[&Name::Shape(new[&m], u.shape, u.level)];
                parts.iter().enumerate().filter(|p| u.mask >> p.0 & 1 == 1).for_each(|p| shows.extend(p.1.iter().map(|&t| (t, 0))));
                if given.about(m as usize).tile {
                    let level = given.level(m as usize, u.shape.into(), u.level.into());
                    let of = |k: usize| level.batches[level.parts[k].0.clone()].iter().map(|b| b.2.len() as u64 / 3).sum::<u64>();
                    notes.tiles += 1;
                    notes.tile_triangles[0] += (0..level.parts.len()).map(of).sum::<u64>();
                    notes.tile_triangles[1] += (0..level.parts.len()).filter(|k| u.mask >> k & 1 == 0).map(of).sum::<u64>();
                }
            }
            for u in want {
                if let Unit::Ground(x, y, patch, step, far) = *u {
                    let side = given.ground_side(l.square, (x.into(), y.into()), patch);
                    for &t in &known[&Name::Ground(x.into(), y.into(), patch, step, far)][0] {
                        let s = shows.entry(t).or_default();
                        *s = (*s).max(side);
                    }
                }
            }
            let mut needs = vec![];
            for u in want {
                match *u {
                    Unit::Texture(t, side) => if shows.remove(&u32::from(t)).is_some() { needs.push(Name::Texture(t.into(), side)) } else { notes.idle += 1 },
                    Unit::Ground(x, y, p, s, far) => needs.push(Name::Ground(x.into(), y.into(), p, s, far)),
                    Unit::Solid(m) => needs.extend(new.get(&m.into()).map(|&m| Name::Solid(m)).filter(|n| known.contains_key(n))),
                    Unit::Cell(x, y) => needs.push(Name::Cell(x.into(), y.into())),
                    _ => {}
                }
            }
            notes.forgotten += shows.len();
            // What stands for a shape that is late can show pictures that the place does not name.
            let mut late: BTreeSet<u32> = BTreeSet::new();
            for u in l.uses.iter().filter(|u| u.level != CARD) {
                let m = given.thing(u.id).expect("looked for before").model;
                let last = given.about(m as usize).shapes[usize::from(u.shape)] - 1;
                late.extend(known[&Name::Shape(new[&m], u.shape, last)].iter().flatten());
            }
            notes.late += late.iter().filter(|&&t| !shows.contains_key(&t) && !needs.iter().any(|n| matches!(n, Name::Texture(k, _) if *k == t))).count();
            for (t, side) in shows {
                sides.extend([(t, side), (t, 0)]);
                needs.push(Name::Texture(t, side));
            }
            places.push(Place { square: l.square, uses, needs });
        }
        let more: Vec<Made> = sides.difference(&had).collect::<Vec<_>>().into_par_iter().map(|&(t, side)| self.unit(Unit::Texture(t as u16, side), &new)).collect::<Result<_, String>>()?;
        units.extend(more.into_iter().map(|m| (m.0, m.1)));

        for (g, all) in &crowds {
            let things: Vec<Thing> = all.iter().map(|t| Thing { id: t.id, model: new[&t.model], at: t.at.translation, scale: t.at.scale, turn: to_quat(&t.at.rotation) }).collect();
            let heights = given.heights(*g);
            notes.uneven += heights.into_iter().flatten().filter(|h| (*h / payload::HEIGHT).fract() != 0.0).count();
            let at = (g.0 as i16, g.1 as i16);
            units.push((Name::Cell(at.0, at.1), payload::cell(at, &things, heights)?));
            if let Some(c) = self.world.cells.get(g) {
                notes.doors += c.doors.len();
                notes.walls += c.walls.len();
            }
        }
        let solids = self.solids.lock().unwrap();
        let models = models.iter().map(|&m| {
            let a = given.about(m as usize);
            Model { low: a.low, high: a.high, shapes: a.shapes.len() as u16, plant: a.plant, wall: a.wall, road: a.road, far: a.far, solid: solids.get(&m).is_some_and(Option::is_some) }
        }).collect();
        let light = trial::on_people(self.day);
        let light: [u8; 8] = room::file::spot(&light).try_into().map_err(|_| "the light on people is not eight bytes")?;
        Ok((File { place: PLACE, cell: CELL, reach: REACH, store: STORE, start: start.0, yaw: start.1, light, sun: sun(self.day)?, models, units, patches: patches.into_iter().collect(), coarse, places, side, most, order }, notes))
    }

    fn solid(&self, m: u32) -> Result<Option<Vec<u8>>, String> {
        if let Some(s) = self.solids.lock().unwrap().get(&m) {
            return Ok(s.clone());
        }
        let s = self.given.solid(m as usize).map(|c| payload::solid(&c)).transpose()?;
        self.solids.lock().unwrap().insert(m, s.clone());
        Ok(s)
    }

    fn unit(&self, u: Unit, new: &HashMap<u32, u32>) -> Result<Made, String> {
        let given = self.given;
        let mut notes = Notes::default();
        let (name, bytes, shows) = match u {
            Unit::Shape(m, s, level) => {
                let l = given.level(m.into(), s.into(), level.into());
                let mut batches = vec![];
                for ((texture, own, points), &lies) in l.batches.iter().zip(&l.lies) {
                    let hue = hue(points);
                    notes.batches += 1;
                    notes.coloured += usize::from(hue != payload::GREY);
                    notes.shining += usize::from(own.shine != [0.0; 3] && !own.unlit);
                    notes.darker += usize::from(own.gain != 1.0 && !own.unlit);
                    let gain = if own.unlit { 1.0 } else { own.gain };
                    notes.lying += usize::from(lies > 0);
                    batches.push(Batch { texture: *texture, unlit: own.unlit, lies, hue, corners: points.iter().map(|p| { let v = corner(p, gain); notes.too_bright += usize::from(v.1); v.0 }).collect() });
                }
                let parts: Vec<usize> = l.parts.iter().map(|p| p.0.len()).collect();
                let shows = l.parts.iter().map(|p| l.batches[p.0.clone()].iter().map(|b| b.0).collect()).collect();
                (Name::Shape(new[&m.into()], s, level), payload::shape(l.error, &parts, &batches)?, shows)
            }
            Unit::Card(m) => {
                let kept = self.cards.lock().unwrap().get(&m.into()).cloned();
                let bytes = match kept {
                    Some(b) => b,
                    None => {
                        let a = given.about(m.into());
                        let image = given.card(m.into()).ok_or(format!("no picture for the card of the model {m}"))?;
                        // As `trial::crossed` and `trial::card` light them: the first is a tree, the second has the light of the day in it but not its grade.
                        let light = if a.shapes.is_empty() { trial::light(self.day, [0.0, 0.0, 1.0]).map(|c| c * 0.8) } else { self.day.grade.light([1.0; 3]) };
                        let image = finished(image, light);
                        let wide = (a.high[0] - a.low[0]).max(a.high[1] - a.low[1]).max(1.0);
                        let b = payload::card(&image.index_to(Alpha::Cutout, 16), wide / 2.0, (a.high[2] - a.low[2]).max(1.0))?;
                        self.cards.lock().unwrap().insert(m.into(), b.clone());
                        b
                    }
                };
                (Name::Card(new[&m.into()]), bytes, vec![])
            }
            Unit::Texture(t, side) => {
                let (p, few) = given.picture(t.into());
                let i = texture::even(&texture::smaller(p.image.clone(), 16 << side));
                (Name::Texture(t.into(), side), payload::texture(&i.index_to(p.alpha, if few { 16 } else { 256 }), few)?, vec![])
            }
            // What patches are made from; those themselves are made later, by the writer and by the console.
            Unit::Ground(x, y, _, _, far) => {
                let (g, at) = ((x.into(), y.into()), (x.into(), y.into()));
                let (name, heights) = (Name::Ground(at.0, at.1, if far { ground::FAR } else { ground::NEAR }, 1, far), given.heights(g).ok_or(format!("no ground in {g:?}"))?);
                let mut byte = |c: &[f32; 3]| { notes.ground_too_bright += usize::from(c.iter().any(|v| *v * 255.0 >= 255.5)); color(c) };
                if far {
                    let colors: Vec<_> = given.ground_far(g, 2).ok_or(format!("no ground in {g:?}"))?.iter().map(byte).collect();
                    (name, ground::far(at, heights, &colors)?, vec![BTreeSet::new()])
                } else {
                    let soil = given.ground_near(g).ok_or(format!("no ground in {g:?}"))??;
                    let colors: Vec<_> = soil.colors.iter().map(&mut byte).collect();
                    notes.seams += soil.seams.0;
                    let (kept, instead) = few(&soil);
                    notes.many += usize::from(kept.len() < soil.pictures.len());
                    let squares = soil.squares.map(|s| s.iter().map(|&t| instead[usize::from(t)]).collect::<Vec<u8>>());
                    let textures: Vec<_> = kept.iter().map(|(n, mean)| (*n, mean.map(ground::factor))).collect();
                    (name, ground::near(&ground::Near { cell: at, textures: &textures, heights, colors: &colors, squares: squares.each_ref().map(|s| &s[..]) })?, vec![textures.iter().map(|t| t.0).collect()])
                }
            }
            Unit::Solid(m) => (Name::Solid(new[&m.into()]), self.solid(m.into())?.ok_or("a solid that is none")?, vec![]),
            Unit::Cell(..) | Unit::List(..) => return Err("cells and lists are made elsewhere".into()),
        };
        Ok((name, bytes, shows, notes))
    }
}

/// A colour of the ground as the file has it.
fn color(c: &[f32; 3]) -> [u8; 3] {
    c.map(|v| (v * 255.0).round().clamp(0.0, 255.0) as u8)
}

/// The pictures of the ground that the format has room for, and which of these each of all is shown by. When they are too many, those that cover
/// least give way to the one that is most like them.
fn few(soil: &Soil) -> (Vec<(u32, [f32; 3])>, Vec<u8>) {
    let mut covers = vec![0; soil.pictures.len()];
    soil.squares.iter().zip([1, 4, 16, 64]).for_each(|(s, large)| s.iter().for_each(|&t| covers[usize::from(t)] += large));
    let mut kept: Vec<usize> = (0..covers.len()).collect();
    kept.sort_by_key(|&t| std::cmp::Reverse(covers[t]));
    kept.truncate(ground::TEXTURES);
    kept.sort_unstable();
    let away = |a: usize, b: usize| (0..3).map(|c| (soil.pictures[a].1[c] - soil.pictures[b].1[c]).powi(2)).sum::<f32>();
    let instead = (0..covers.len()).map(|t| kept.iter().position(|&k| k == t).or_else(|| (0..kept.len()).min_by(|&a, &b| away(kept[a], t).total_cmp(&away(kept[b], t)))).unwrap_or(0) as u8).collect();
    (kept.iter().map(|&t| soil.pictures[t]).collect(), instead)
}

/// The four bytes beside a corner are its normal and how bright it is, as `Shared::room` reckons it; and whether it is brighter than can be said.
fn corner(p: &Point, gain: f32) -> (Vertex, bool) {
    let [x, y, z] = p.normal.map(|n| (n * 127.0).round() as i8 as u8);
    let bright = (p.color.iter().sum::<f32>() / 3.0 * gain * 64.0).round();
    (Vertex { position: p.position, uv: p.uv, color: [x, y, z, bright.clamp(0.0, 127.0) as u8] }, bright > 127.0)
}

/// A picture with the light that falls on it: it is drawn as it is.
fn finished(mut i: Image, light: [f32; 3]) -> Image {
    for dot in &mut i.rgba {
        (0..3).for_each(|k| dot[k] = (f32::from(dot[k]) * light[k]).round() as u8);
    }
    i
}

/// The hue of a batch as `Shared::room` has it: the sum of its colours by their mean. Of red and green, in 64ths. What is black has any: grey.
fn hue(points: &[Point]) -> [u8; 2] {
    let sum: [f32; 3] = std::array::from_fn(|i| points.iter().map(|p| p.color[i]).sum());
    let mean = sum.iter().sum::<f32>() / 3.0;
    if mean < 1e-6 {
        return payload::GREY;
    }
    let red = (sum[0] / mean * 64.0).round().min(192.0);
    [red as u8, (sum[1] / mean * 64.0).round().min(192.0 - red) as u8]
}

/// The light of a day as the head of the file has it, after its grade: from all sides, from the sun, and the way to it. Looks in many directions whether
/// that is `trial::light`: a grade that takes from a colour could cut it off somewhere, and then no two numbers would do.
fn sun(day: &Day) -> Result<[[f32; 3]; 3], String> {
    let long = day.towards.iter().map(|v| v * v).sum::<f32>().sqrt();
    let [ambient, sun, towards] = [day.grade.light(day.ambient), day.grade.light(day.sun), day.towards.map(|v| v / long)];
    for k in 0..500u32 {
        let z = 1.0 - (k as f32 + 0.5) / 250.0;
        let ((s, c), r) = ((k as f32 * 2.399_963).sin_cos(), (1.0 - z * z).sqrt());
        let n = [r * c, r * s, z];
        let on = (0..3).map(|i| n[i] * towards[i]).sum::<f32>().max(0.0);
        let right = trial::light(day, n);
        if (0..3).any(|i| (ambient[i] + sun[i] * on - right[i]).abs() > 1e-3) {
            return Err(format!("the light of the day is not one from all sides and one from the sun: {right:?} along {n:?}"));
        }
    }
    Ok([ambient, sun, towards])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn point(color: [f32; 3]) -> Point {
        Point { position: [0.0; 3], normal: [0.6, 0.0, -0.8], uv: [0.0; 2], color }
    }

    #[test]
    fn hue_and_brightness_make_the_colours_of_the_measured_trial() {
        for (seed, gain) in [(1u32, 1.0f32), (2, 1.3), (3, 0.5), (4, 1.0)] {
            let r = |k: u32| (k.wrapping_mul(2_654_435_761).wrapping_add(seed * 0x0100_3d11) >> 20 & 255) as f32 / 255.0;
            let points: Vec<Point> = (0..9).map(|k| point([r(3 * k), r(3 * k + 1) * 0.6, r(3 * k + 2) * 0.3])).collect();
            // As `Shared::room` has it.
            let sum: [f32; 3] = std::array::from_fn(|i| points.iter().map(|p| p.color[i]).sum::<f32>());
            let mean = (sum.iter().sum::<f32>() / 3.0).max(1e-6);
            let [red, green] = hue(&points).map(f32::from);
            for p in &points {
                let grey = p.color.iter().sum::<f32>() / 3.0;
                let (v, too_bright) = corner(p, gain);
                assert!(!too_bright && v.color[..3] == [76, 0, -102i8 as u8]);
                let bright = f32::from(v.color[3]) / 64.0;
                for (i, h) in [red, green, 192.0 - red - green].into_iter().enumerate() {
                    let (console, room) = (bright * h / 64.0, sum[i] / mean * grey * gain);
                    assert!((console - room).abs() < 0.035, "{console} for {room}");
                }
            }
        }
        assert_eq!([hue(&[point([0.5; 3])]), hue(&[point([0.0; 3])]), hue(&[point([1.0, 0.0, 0.0])]), hue(&[point([0.0, 1.0, 0.0])]), hue(&[point([0.0, 0.0, 1.0])])], [[64, 64], [64, 64], [192, 0], [0, 192], [0, 0]]);
        // Two halves that are both rounded up are still no more than there is.
        assert!((0..2000).all(|k| { let [r, g] = hue(&[point([k as f32, 2000.0 - k as f32, 0.0])]).map(u32::from); r + g == 192 }));
        assert_eq!([1.0, 1.98, 5.0].map(|gain| corner(&point([1.0; 3]), gain).0.color[3]), [64, 127, 127]);
        assert!(corner(&point([1.0; 3]), 5.0).1);
    }

    #[test]
    fn a_card_has_its_light_in_it() {
        let i = finished(Image::from_fn(8, 8, |x, _| [100, 200, 10 * x as u8, 255 * (x as u8 % 2)]), [0.5, 1.5, 1.0]);
        assert_eq!([i.rgba[0], i.rgba[3]], [[50, 255, 0, 0], [50, 255, 30, 255]]);
    }

    #[test]
    fn the_light_of_the_head_is_that_of_the_trial() {
        let mut day = Day::default();
        day.grade.by = [[0.9, 0.2, 0.0], [0.1, 0.8, 0.1], [0.05, 0.1, 0.7]];
        let [ambient, sun, towards] = sun(&day).unwrap();
        let right = trial::light(&day, towards);
        assert!((0..3).all(|i| (ambient[i] + sun[i] - right[i]).abs() < 1e-5));
        // A grade that makes less than nothing of the light of the sun cannot be said so.
        day.grade.by[2] = [-1.5, 0.0, 1.5];
        (day.ambient, day.sun) = ([0.1, 0.1, 0.4], [0.9, 0.5, 0.1]);
        assert!(super::sun(&day).is_err());
    }
}
