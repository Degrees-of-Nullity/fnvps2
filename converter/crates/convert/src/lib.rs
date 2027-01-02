//! Turns one interior cell of the player's own game install into a room file. It runs on the
//! player's PC and only reads the install.

mod follow;
mod light;
pub mod model;
pub mod relief;
pub mod texture;
pub mod things;

use gamedata::{turn, Cell, Game, Grade, Placed, Places, Transform, Triangle, Way};
pub use light::hit;
use light::{Lamp, Light};
use model::Model;
use rayon::prelude::*;
use room::mesh::error_for;
use room::rest;
use room::{Alpha, Collision, Door, Image, Mesh, Point, Room};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::error::Error;

/// The largest error tried, in units.
const MOST_ERROR: f32 = 200.0;
/// What lies on a wall is so far before it: enough for the console to tell them apart from 600 units away (docs/cost-model.md).
pub(crate) const BEFORE: f32 = 1.0;

/// What a room may take of the GS's 4096 KiB. The two pictures and the depth take 1344, the menus' letters 133, the engine's
/// own models 71; 400 stay for people and things that come with the room.
pub const ROOM_TEXTURES: usize = (4096 - 1344 - 133 - 71 - 400) * 1024;

#[derive(Debug, Clone)]
pub struct Options {
    /// Triangles sent to be drawn, from 95 places in 100 whichever way one looks.
    pub budget: usize,
    /// Triangles of the whole room, for the console's memory.
    pub whole: usize,
    /// Longest side of a texture.
    pub texture_side: u32,
    /// GS memory for all textures of the room.
    pub texture_bytes: usize,
    /// Collision triangles.
    pub collision: usize,
    /// What is placed but no part of the room, because it has a model of its own (format/cast.md): neither seen nor solid.
    pub without: BTreeSet<u32>,
    /// What can be taken out of the picture: the room says which triangles are whose (format/room.md). It is there however small it is,
    /// and not solid, so that nothing unseen stays behind.
    pub loose: BTreeSet<u32>,
    /// Places in the room are those of the game, for a story that counts in them. Otherwise the origin is amid the room.
    pub as_placed: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options { budget: 20_000, whole: 80_000, texture_side: 128, texture_bytes: ROOM_TEXTURES, collision: 8000, without: BTreeSet::new(), loose: BTreeSet::new(), as_placed: false }
    }
}

/// The interiors of an opened game, to be converted.
pub struct Rooms<'a> {
    places: Places<'a>,
}

/// The file of a model, and how much light it has from elsewhere (`Model::lit`), as bits.
type Look = (String, Option<[u32; 3]>);

/// A model where a reference puts it.
struct Object {
    look: Look,
    at: Transform,
    /// Its number when it is one of `Options::loose`, otherwise 0.
    loose: u32,
}

impl Rooms<'_> {
    /// Finds out where everything is, which takes about a second.
    pub fn new(game: &Game) -> Result<Rooms<'_>, Box<dyn Error>> {
        Ok(Rooms { places: game.places()? })
    }

    /// One interior cell, by editor id or hexadecimal form id, and what is worth knowing about
    /// the result.
    pub fn room(&self, cell: &str, options: &Options) -> Result<(Room, Vec<String>), Box<dyn Error>> {
        let mut whole = options.whole;
        for last in [false, false, true] {
            let (mut room, mut notes) = self.room_of(cell, whole, options)?;
            let visible = room::visible::rough(&room);
            let loads = room::visible::loads(&room, &visible);
            let at = |p: usize| loads.get(loads.len().saturating_sub(1) * p / 100).copied().unwrap_or(0);
            if at(95) <= options.budget + options.budget / 20 || last {
                notes.push(format!("sent from {} places: median {}, 95% {}, most {} triangles", loads.len(), at(50), at(95), at(100)));
                room.visible = Some(room::visible::find(&room));
                return Ok((room, notes));
            }
            whole = room.triangles().min(whole) * options.budget / at(95);
        }
        unreachable!("the last round returns")
    }

    /// `whole`: how many triangles it may have.
    fn room_of(&self, cell: &str, whole: usize, options: &Options) -> Result<(Room, Vec<String>), Box<dyn Error>> {
        let cell = self.interior(cell)?;
        let mut notes = vec![];
        let lighting = self.places.light(cell.id);
        let unit = |c: [u8; 3]| c.map(|v| f32::from(v) / 255.0);
        let mut light = Light {
            ambient: unit(lighting.ambient),
            directional: unit(lighting.directional).map(|c| c * lighting.directional_fade.clamp(0.0, 1.0)),
            towards: light::towards(lighting.azimuth, lighting.pitch),
            lamps: vec![],
        };
        let grade = self.places.grade(cell.id);
        let placed = self.places.placed(cell.id);
        let centre = if options.as_placed { [0.0; 3] } else { centre(&placed) };
        let near = |p: [f32; 3]| -> [f32; 3] { std::array::from_fn(|i| p[i] - centre[i]) };
        let (mut objects, mut doors, mut unseen) = (vec![], vec![], vec![]);
        for mut p in placed.into_iter().filter(|p| !p.off && &p.kind == b"REFR") {
            p.at.translation = near(p.at.translation);
            if p.leads {
                doors.push((p.id, p.at.translation, objects.len()));
            }
            light.lamps.extend(self.lamp(&p));
            if let Some(wall) = self.places.unseen_wall(&p) {
                unseen.push(wall.into_iter().map(|t| t.map(|c| p.at.place(c))).collect::<Vec<_>>());
            }
            let Some(thing) = p.base.filter(|_| p.drawn && !options.without.contains(&p.id)).and_then(|b| self.places.thing(b)) else { continue };
            if let Some(path) = thing.model.filter(|m| !m.ends_with(".spt")) {
                objects.push(Object { look: (path, p.lit.map(|l| l.map(f32::to_bits))), at: p.at, loose: if options.loose.contains(&p.id) { p.id } else { 0 } });
            }
        }

        let models = self.models(&objects, &mut notes);
        let level = amid(&objects, &models, &light);
        let models: HashMap<Look, Model> = models.into_iter().map(|(look, m)| (look, m.amid(level))).collect();
        let (mut meshes, owners, textures, shade) = self.meshes(&objects, &models, &light, &grade, whole, options, &mut notes);
        let solid = collision(&objects, &models, options.collision, &mut notes);
        let (spawn, yaw) = match doors.iter().find_map(|d| self.arrival(d.0)) {
            Some((at, yaw)) => (near(at), yaw),
            None => {
                notes.push("no door leads here: the start is on the floor near the centre".into());
                (floor_near_centre(&solid), 0.0)
            }
        };
        let kinds: Vec<Alpha> = textures.iter().map(|t| t.alpha).collect();
        let (seen, gain) = light::expose(&mut meshes, &shade, &kinds, &eyes(spawn, &solid), grade.less);
        notes.push(format!("the picture is {seen:.3} bright on average{}", if gain > 1.0 { format!(", light raised {gain:.2} times") } else { String::new() }));
        let on_people = light::on_people(&solid, gain, grade.less, |p, n| grade.light(light.at(p, n)));
        // Only now: nobody starts on top of an invisible wall, and it must not be reduced away.
        let (walls, solid) = (unseen.len(), [solid, unseen.concat()].concat());
        let mut room = Room::build_loose(spawn, yaw, textures, &meshes, &owners, Collision::build(&solid)?);
        room.background = lighting.fog;
        room.id = cell.id;
        room.light = Some(on_people);
        for &(r, position, object) in &doors {
            let Some((target, arrival, yaw)) = self.places.way(r).and_then(|w| self.leads(&w)) else { continue };
            let there = if options.as_placed { [0.0; 3] } else { self.centre(target) };
            let arrival = std::array::from_fn(|i| arrival[i] - there[i]);
            // The middle of its model, when it has one: many doors turn about their edge.
            let own = objects.get(object).filter(|o| o.at.translation == position);
            let at = own.and_then(|o| Some(middle(o, models.get(&o.look)?))).flatten().unwrap_or(position);
            room.doors.push(Door { at, target, arrival, yaw });
        }
        notes.push(format!("{} objects, {} lamps, {} collision triangles, {walls} invisible walls", objects.len(), light.lamps.len(), room.collision.triangles.len()));
        Ok((room, notes))
    }

    /// Where a room's own origin lies in the game's coordinates: amid what stands in it. Some
    /// cells lie so far out that the console's numbers get coarse there.
    fn centre(&self, cell: u32) -> [f32; 3] {
        centre(&self.places.placed(cell))
    }

    fn lamp(&self, p: &Placed) -> Option<Lamp> {
        let l = self.places.lamp(p)?;
        Some(Lamp { position: p.at.translation, radius: l.radius, color: l.color })
    }

    /// The interior behind a door, and where one's feet arrive there. Doors to the outside give `None`.
    fn leads(&self, way: &Way) -> Option<(u32, [f32; 3], f32)> {
        let cell = self.places.cell_of(way.door).filter(|c| c.interior)?;
        Some((cell.id, way.feet, yaw(way)))
    }

    /// Groups of interiors joined by doors, the largest first, each with its cells' ids and names.
    pub fn groups(&self) -> Vec<Vec<(u32, String)>> {
        let cells: BTreeMap<u32, Cell> = self.places.cells().into_iter().filter(|c| c.interior).map(|c| (c.id, c)).collect();
        let doors: Vec<(u32, u32)> = cells
            .par_iter()
            .flat_map_iter(|(id, _)| self.places.ways(*id).into_iter().filter_map(|w| self.leads(&w)).map(|l| (*id, l.0)))
            .collect();
        let mut beside: BTreeMap<u32, BTreeSet<u32>> = BTreeMap::new();
        for (a, b) in doors {
            beside.entry(a).or_default().insert(b);
            beside.entry(b).or_default().insert(a);
        }
        let (mut seen, mut groups) = (BTreeSet::new(), vec![]);
        for &first in beside.keys() {
            if !seen.insert(first) {
                continue;
            }
            let mut group = vec![first];
            let mut next = 0;
            while next < group.len() {
                group.extend(beside[&group[next]].iter().filter(|c| seen.insert(**c)));
                next += 1;
            }
            let name = |c: &Cell| c.name.clone().or_else(|| c.editor_name.clone()).unwrap_or_default();
            groups.push(group.iter().map(|id| (*id, name(&cells[id]))).collect());
        }
        groups.sort_by_key(|g: &Vec<(u32, String)>| std::cmp::Reverse(g.len()));
        groups
    }

    /// The interiors that can be reached from `cell` through doors, itself first, at most `most`.
    pub fn connected(&self, cell: &str, most: usize) -> Result<Vec<u32>, Box<dyn Error>> {
        let mut found = vec![self.interior(cell)?.id];
        let mut next = 0;
        while next < found.len() && found.len() < most {
            for p in self.places.placed(found[next]).iter().filter(|p| p.leads && !p.off) {
                let to = self.places.way(p.id).and_then(|w| self.leads(&w)).filter(|l| found.len() < most && !found.contains(&l.0));
                found.extend(to.map(|l| l.0));
            }
            next += 1;
        }
        Ok(found)
    }

    fn interior(&self, cell: &str) -> Result<Cell, Box<dyn Error>> {
        let cell = self.places.cell_named(cell).ok_or_else(|| format!("no cell {cell}"))?;
        if cell.interior { Ok(cell) } else { Err("this cell is outdoors; only interiors can be converted".into()) }
    }

    /// Where one arrives through `door`: what the door on the other side says.
    fn arrival(&self, door: u32) -> Option<([f32; 3], f32)> {
        let back = self.places.way(self.places.way(door)?.door).filter(|b| b.door == door)?;
        Some((back.feet, yaw(&back)))
    }

    fn models(&self, objects: &[Object], notes: &mut Vec<String>) -> HashMap<Look, Model> {
        let looks: BTreeSet<&Look> = objects.iter().map(|o| &o.look).collect();
        let read: Vec<(&Look, Option<Model>)> = looks
            .into_par_iter()
            .map(|l| (l, self.places.game.model(&l.0).ok().map(|m| model::read(&m).lit(l.1.map(|l| l.map(f32::from_bits))))))
            .collect();
        let failed = read.iter().filter(|m| m.1.is_none()).count();
        let models: HashMap<Look, Model> = read.into_iter().filter_map(|(p, m)| Some((p.clone(), m?))).collect();
        let sum = |f: fn(&Model) -> usize| models.values().map(f).sum::<usize>();
        for (n, what) in [
            (failed, "models could not be read"),
            (sum(|m| m.skinned), "skinned shapes left out"),
            (sum(|m| m.untextured), "shapes without a texture left out"),
            (sum(|m| m.darkening), "shapes that multiply what is behind them left out"),
            (sum(|m| m.hidden), "shapes left out that only an animation makes visible"),
            (sum(|m| m.fading), "blended shapes fade towards their edges in the game, not here"),
        ] {
            if n > 0 {
                notes.push(format!("{n} {what}"));
            }
        }
        models
    }

    /// Lit and reduced meshes, of which loose thing each is, their textures, and how bright each of those is.
    #[allow(clippy::too_many_arguments)]
    fn meshes(&self, objects: &[Object], models: &HashMap<Look, Model>, light: &Light, grade: &Grade, whole: usize, options: &Options, notes: &mut Vec<String>) -> (Vec<Mesh>, Vec<u32>, Vec<room::Indexed>, Vec<f32>) {
        let parts = || objects.iter().filter_map(|o| Some((o, models.get(&o.look)?))).flat_map(|(o, m)| m.parts.iter().map(move |p| (o, p)));
        let files: BTreeSet<&str> = parts().map(|(_, p)| p.texture.as_str()).collect();
        let clear: BTreeSet<&str> = parts().filter(|(_, p)| p.alpha != Alpha::Opaque).map(|(_, p)| p.texture.as_str()).collect();
        let images: BTreeMap<&str, Image> = files
            .par_iter()
            .filter_map(|&f| Some((f, texture::read(self.places.game, f, options.texture_side, clear.contains(f)).ok()?)))
            .collect();
        if images.len() < files.len() {
            notes.push(format!("{} textures missing or unreadable, what uses them is left out", files.len() - images.len()));
        }
        let soft: BTreeSet<&str> = images.iter().filter(|(_, i)| texture::soft(i)).map(|(f, _)| *f).collect();
        let kind = |p: &model::Part| if p.alpha == Alpha::Cutout && p.blends && soft.contains(p.texture.as_str()) { Alpha::Blend } else { p.alpha };
        // The same picture used in two ways is two textures.
        let uses: BTreeSet<(&str, Alpha, bool)> = parts().filter(|(_, p)| images.contains_key(p.texture.as_str())).map(|(_, p)| (p.texture.as_str(), kind(p), p.whole)).collect();
        let uses: Vec<(&str, Alpha, bool)> = uses.into_iter().collect();

        // Each part where it stands, with its picture and of which object it is.
        let (of, mut lit): (Vec<(usize, usize, &model::Part)>, Vec<follow::Lit>) = objects
            .par_iter()
            .enumerate()
            .filter_map(|(n, o)| Some((n, o, models.get(&o.look)?)))
            .flat_map_iter(|(n, o, m)| m.parts.iter().filter_map(move |p| Some((n, o, p))))
            .filter_map(|(n, o, p)| {
                let texture = uses.binary_search(&(p.texture.as_str(), kind(p), p.whole)).ok()?;
                let corners = (0..p.positions.len()).map(|i| follow::Corner { position: o.at.place(p.positions[i]), normal: turn(&o.at.rotation, p.normals[i]), uv: p.uvs[i], color: p.colors[i] }).collect();
                Some(((n, texture, p), follow::Lit { corners, triangles: p.triangles.clone() }))
            })
            .unzip();
        let shines = |n: usize, c: &follow::Corner| -> [f32; 3] {
            let lit = grade.light(of[n].2.own.light(light.at(c.position, c.normal)));
            std::array::from_fn(|k| lit[k] * c.color[k])
        };
        let cut = follow::follow(&mut lit, shines);
        if cut > 0 {
            notes.push(format!("{cut} triangles more, where the light is not what the corners make of it"));
        }
        let mut by_texture: BTreeMap<(usize, usize), Mesh> = BTreeMap::new();
        for (n, l) in lit.iter().enumerate() {
            let mesh = by_texture.entry((of[n].0, of[n].1)).or_insert_with(|| Mesh { texture: of[n].1, ..Default::default() });
            let first = mesh.points.len() as u32;
            // The light holds all that the normal did; without it more corners are shared.
            mesh.points.extend(l.corners.iter().map(|c| Point { position: c.position, normal: [0.0; 3], uv: c.uv, color: shines(n, c) }));
            mesh.triangles.extend(l.triangles.iter().map(|t| t.map(|i| i + first)));
        }
        let (owners, pieces): (Vec<u32>, Vec<Mesh>) = by_texture.into_iter().collect::<Vec<_>>().into_par_iter()
            .flat_map_iter(|((n, _), m)| pieces_of(&m).into_iter().map(move |m| (objects[n].loose, m))).unzip();

        let before: usize = pieces.iter().map(|m| m.triangles.len()).sum();
        let read: usize = parts().map(|(_, p)| p.triangles.len()).sum();
        let joints: usize = parts().flat_map(|(_, p)| &p.triangles).filter(|t| t[0] == t[1] || t[1] == t[2] || t[2] == t[0]).count();
        notes.push(format!("{read} triangles read, {joints} of them only join strips, {} more have no area", (read + cut).saturating_sub(joints + before)));
        let fixed = seams(&pieces);
        let error = error_for(whole, MOST_ERROR, |e| pieces.par_iter().zip(&fixed).map(|(m, f)| m.simplify_piece(e, f).triangles.len()).sum());
        if error.is_none() {
            notes.push("the triangle budget cannot be reached".into());
        }
        let error = error.unwrap_or(MOST_ERROR);
        let mut meshes: Vec<Mesh> = pieces.par_iter().zip(&fixed).map(|(m, f)| m.simplify_piece(error, f)).collect();
        keep_loose(&pieces, &owners, &mut meshes, error);
        let moved = rest::keep_before(&pieces, &mut meshes, BEFORE, |i| fixed[i].contains(&true));
        if moved > 0 {
            notes.push(format!("{moved} things that lie on something came forward to stay before it"));
        }
        let (owners, mut meshes): (Vec<u32>, Vec<Mesh>) = owners.into_iter().zip(meshes).filter(|m| !m.1.triangles.is_empty()).unzip();
        let after: usize = meshes.iter().map(|m| m.triangles.len()).sum();
        notes.push(format!("triangles {before} -> {after}, error {error:.2} units"));

        let used: Vec<usize> = meshes.iter().map(|m| m.texture).collect::<BTreeSet<_>>().into_iter().collect();
        for m in &mut meshes {
            m.texture = used.binary_search(&m.texture).unwrap_or(0);
        }
        let mut pictures: Vec<Image> = used
            .iter()
            .map(|&u| {
                let mut i = images[uses[u].0].clone();
                if uses[u].2 {
                    i.rgba.iter_mut().for_each(|p| p[3] = 255);
                }
                i.mix(&grade.texture());
                i
            })
            .collect();
        let shade = pictures.iter().map(texture::brightness).collect();
        let full: usize = pictures.iter().map(texture::cost).sum();
        if !texture::squeeze(&mut pictures, options.texture_bytes) {
            notes.push("the textures do not fit".into());
        }
        let now: usize = pictures.iter().map(texture::cost).sum();
        notes.push(format!("{} textures, {} KiB on the GS{}", pictures.len(), now / 1024, if now < full { format!(", made smaller from {}", full / 1024) } else { String::new() }));
        let indexed = pictures.par_iter().zip(&used).map(|(p, &u)| p.index(uses[u].1)).collect();
        (meshes, owners, indexed, shade)
    }
}

/// Loose things of which nothing is left get their largest piece back, as coarse as it can be without being gone.
fn keep_loose(pieces: &[Mesh], owners: &[u32], reduced: &mut [Mesh], error: f32) {
    let there: BTreeSet<u32> = owners.iter().zip(&*reduced).filter(|(_, m)| !m.triangles.is_empty()).map(|(o, _)| *o).collect();
    let mut largest: BTreeMap<u32, (f32, usize)> = BTreeMap::new();
    for (i, (&o, m)) in owners.iter().zip(pieces).enumerate().filter(|(_, (o, _))| **o != 0 && !there.contains(o)) {
        let covers: f32 = m.triangles.iter().map(|t| area(&t.map(|i| m.points[i as usize].position))).sum();
        let best = largest.entry(o).or_insert((covers, i));
        if covers > best.0 {
            *best = (covers, i);
        }
    }
    for (_, i) in largest.into_values() {
        let coarser = (1..8).map(|n| pieces[i].simplify_piece(error / (1 << n) as f32, &[])).find(|m| !m.triangles.is_empty());
        reduced[i] = coarser.unwrap_or_else(|| pieces[i].clone());
    }
}

/// The middle of what is placed, on a grid of 64 units: where the room file of an interior has its origin.
pub fn centre(placed: &[Placed]) -> [f32; 3] {
    std::array::from_fn(|i| {
        let mut v: Vec<f32> = placed.iter().map(|p| p.at.translation[i]).collect();
        v.sort_unstable_by(f32::total_cmp);
        v.get(v.len() / 2).map_or(0.0, |m| (m / 64.0).round() * 64.0)
    })
}

/// The way one looks on arriving, from x to y.
pub fn yaw(way: &Way) -> f32 {
    std::f32::consts::FRAC_PI_2 - way.turn[2]
}

/// What hangs together of a mesh.
fn pieces_of(m: &Mesh) -> Vec<Mesh> {
    m.weld().one_sided().pieces()
}

/// For each piece the points where it meets another one, when one of them is a part of the building, as a floor with a
/// stone set in it: there a gap would show.
fn seams(pieces: &[Mesh]) -> Vec<Vec<bool>> {
    const BUILDING: f32 = 100.0;
    let large = |m: &Mesh| {
        let long = |i: usize| {
            let v = m.points.iter().map(|p| p.position[i]);
            v.clone().fold(f32::MIN, f32::max) - v.fold(f32::MAX, f32::min) > BUILDING
        };
        (0..3).filter(|&i| long(i)).count() >= 2
    };
    let place = |p: &Point| p.position.map(|v| (v * 8.0).round() as i32);
    // Whose it is, none when it is more than one's, and whether one of them is large.
    let mut owner: HashMap<[i32; 3], (Option<usize>, bool)> = HashMap::new();
    for (i, m) in pieces.iter().enumerate() {
        let large = large(m);
        for p in &m.points {
            owner.entry(place(p)).and_modify(|o| *o = (o.0.filter(|&o| o == i), o.1 || large)).or_insert((Some(i), large));
        }
    }
    pieces.iter().map(|m| m.points.iter().map(|p| matches!(owner[&place(p)], (None, true))).collect()).collect()
}

/// Places to look from: the start, and wide floors (not table tops) far from each other that have a roof.
fn eyes(spawn: [f32; 3], solid: &[[[f32; 3]; 3]]) -> Vec<[f32; 3]> {
    const EYE: f32 = 114.0;
    let up = |p: [f32; 3]| solid.iter().filter_map(|t| light::hit(p, [0.0, 0.0, 1.0], *t)).map(|h| h.0).fold(f32::MAX, f32::min);
    let wide: Vec<_> = solid.iter().filter(|t| area(t) > 2000.0).copied().collect();
    let floors = floors(&wide);
    let step = floors.len().div_ceil(2000).max(1);
    let open: Vec<[f32; 3]> = floors.into_iter().step_by(step).filter(|p| (EYE + 10.0..4000.0).contains(&up([p[0], p[1], p[2] + 1.0]))).collect();
    let mut out = vec![spawn];
    let far = |p: &[f32; 3], out: &[[f32; 3]]| out.iter().map(|q| (0..3).map(|i| (p[i] - q[i]).powi(2)).sum::<f32>()).fold(f32::MAX, f32::min);
    while out.len() < 8 {
        let Some(p) = open.iter().filter(|p| far(p, &out) > 1e4).max_by(|a, b| far(a, &out).total_cmp(&far(b, &out))) else { break };
        out.push(*p);
    }
    out.into_iter().map(|p| [p[0], p[1], p[2] + EYE]).collect()
}

fn area(t: &[[f32; 3]; 3]) -> f32 {
    let e = |k: usize| -> [f32; 3] { std::array::from_fn(|i| t[k][i] - t[0][i]) };
    let (u, v) = (e(1), e(2));
    (u[1] * v[2] - u[2] * v[1]).hypot(u[2] * v[0] - u[0] * v[2]).hypot(u[0] * v[1] - u[1] * v[0]) / 2.0
}

/// Middles of the triangles one can stand on.
fn floors(solid: &[[[f32; 3]; 3]]) -> Vec<[f32; 3]> {
    let middle = |t: &[[f32; 3]; 3]| -> [f32; 3] { std::array::from_fn(|i| (t[0][i] + t[1][i] + t[2][i]) / 3.0) };
    solid.iter().filter(|t| room::collision::normal(t).is_some_and(|n| n[2] > 0.8)).map(middle).collect()
}

/// About how much light falls on what shines in parts (`Model::amid`).
fn amid(objects: &[Object], models: &HashMap<Look, Model>, light: &Light) -> f32 {
    let parts = objects.iter().filter_map(|o| Some((o, models.get(&o.look)?))).flat_map(|(o, m)| m.parts.iter().filter(|p| p.glow.is_some()).map(move |p| (o, p)));
    let corners = parts.flat_map(|(o, p)| p.positions.iter().zip(&p.normals).map(|(q, n)| light.at(o.at.place(*q), turn(&o.at.rotation, *n))));
    let mut all: Vec<f32> = corners.map(|l| l[0].max(l[1]).max(l[2])).collect();
    all.sort_unstable_by(f32::total_cmp);
    all.get(all.len() / 2).map_or(1.0, |v| v.clamp(0.1, 1.0))
}

fn collision(objects: &[Object], models: &HashMap<Look, Model>, most: usize, notes: &mut Vec<String>) -> Vec<Triangle> {
    let meshes: Vec<Mesh> = objects
        .par_iter()
        .filter(|o| o.loose == 0)
        .filter_map(|o| Some((o, models.get(&o.look)?)))
        .flat_map_iter(|(o, m)| {
            let point = |p: &[f32; 3]| Point { position: o.at.place(*p), normal: [0.0; 3], uv: [0.0; 2], color: [0.0; 3] };
            let points: Vec<Point> = m.collision.iter().flatten().map(point).collect();
            let triangles = (0..points.len() as u32 / 3).map(|i| [i * 3, i * 3 + 1, i * 3 + 2]).collect();
            Mesh { texture: 0, points, triangles }.weld().pieces()
        })
        .collect();
    let at = |e: f32| -> Vec<Mesh> { meshes.par_iter().map(|m| m.simplify_piece(e, &[])).collect() };
    let count = |m: &[Mesh]| m.iter().map(|m| m.triangles.len()).sum::<usize>();
    let before = count(&meshes);
    let mut out = meshes.clone();
    if before > most {
        for error in [1.0, 1.5, 2.0, 3.0, 4.0, 8.0, 16.0] {
            out = at(error);
            if count(&out) <= most || error == 16.0 {
                notes.push(format!("collision triangles {before} -> {}, error {error} units", count(&out)));
                break;
            }
        }
    }
    out.iter().flat_map(|m| m.triangles.iter().map(|t| t.map(|i| m.points[i as usize].position))).collect()
}

/// The middle of an object's bounds in the room.
fn middle(o: &Object, m: &Model) -> Option<[f32; 3]> {
    let points: Vec<[f32; 3]> = m.parts.iter().flat_map(|p| &p.positions).map(|&p| o.at.place(p)).collect();
    let bound = |i: usize, f: fn(f32, f32) -> f32| points.iter().map(|p| p[i]).reduce(f);
    Some([0, 1, 2].map(|i| (bound(i, f32::min).unwrap_or(0.0) + bound(i, f32::max).unwrap_or(0.0)) / 2.0)).filter(|_| !points.is_empty())
}

fn floor_near_centre(solid: &[[[f32; 3]; 3]]) -> [f32; 3] {
    let floors = floors(solid);
    let n = floors.len().max(1) as f32;
    let centre: [f32; 3] = std::array::from_fn(|i| floors.iter().map(|p| p[i]).sum::<f32>() / n);
    let far = |p: &[f32; 3]| (0..3).map(|i| (p[i] - centre[i]).powi(2)).sum::<f32>();
    floors.iter().copied().min_by(|a, b| far(a).total_cmp(&far(b))).unwrap_or(centre)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square(wide: f32, n: u32, hole: Option<[u32; 2]>, at: impl Fn(f32, f32) -> [f32; 3]) -> Mesh {
        let place = |i: u32| i as f32 * wide / n as f32;
        let points = (0..=n).flat_map(|i| (0..=n).map(move |k| (i, k))).map(|(i, k)| Point { position: at(place(i), place(k)), normal: [0.0; 3], uv: [place(i) / 64.0, place(k) / 64.0], color: [1.0; 3] }).collect();
        let triangles = (0..n).flat_map(|i| (0..n).map(move |k| (i, k))).filter(|&(i, k)| hole.is_none_or(|[a, b]| !(a..b).contains(&i) || !(a..b).contains(&k)))
            .flat_map(|(i, k)| { let c = |a: u32, b: u32| (i + a) * (n + 1) + k + b; [[c(0, 0), c(1, 0), c(1, 1)], [c(0, 0), c(1, 1), c(0, 1)]] }).collect();
        Mesh { texture: 0, points, triangles }
    }

    /// Law 1.16: the glass of a mirror was gone, and sheets that hang in a cave.
    #[test]
    fn a_sheet_with_a_front_and_a_back_does_not_vanish() {
        for n in [1, 6] {
            let mut both = square(80.0, n, None, |x, z| [x, 0.0, z]);
            let (front, corners) = (both.triangles.clone(), both.points.len() as u32);
            // The back has its own corners: it looks the other way, and its light is another.
            both.points.iter_mut().for_each(|p| p.normal = [0.0, -1.0, 0.0]);
            both.points.extend(both.points.clone().into_iter().map(|p| Point { normal: [0.0, 1.0, 0.0], color: [0.5; 3], ..p }));
            both.triangles.extend(front.iter().map(|t| [t[0] + corners, t[2] + corners, t[1] + corners]));
            for error in [0.5, 2.0, 8.0] {
                let left: f32 = pieces_of(&both).iter().map(|m| m.simplify_piece(error, &[])).map(|m| m.triangles.iter().map(|t| area(&t.map(|i| m.points[i as usize].position))).sum::<f32>()).sum();
                assert!(left > 0.99 * 80.0 * 80.0, "{left} of 6400 at {error}, of {n} by {n} squares");
            }
        }
    }

    /// Law 1.16: one saw through the floor of a cave beside the stones that are set in it.
    #[test]
    fn a_stone_keeps_the_edge_that_it_has_with_the_floor() {
        let high = |x: f32, y: f32| 6.0 * (x * 0.05).sin() * (y * 0.07).cos();
        let floor = square(480.0, 12, Some([5, 7]), |x, y| [x, y, high(x, y)]);
        let stone = square(80.0, 2, None, |x, y| { let (x, y) = (x + 200.0, y + 200.0); let edge = x == 200.0 || x == 280.0 || y == 200.0 || y == 280.0; [x, y, high(x, y) + if edge { 0.0 } else { 25.0 }] });
        // And a cup that stands on it and shares nothing with it.
        let cup = square(10.0, 2, None, |x, y| [x + 51.0, y + 51.0, 30.0]);
        let fixed = seams(&[floor.pieces().remove(0), stone.clone(), cup]);
        let held = |k: usize| fixed[k].iter().filter(|f| **f).count();
        assert_eq!((held(0), held(1), held(2)), (8, 8, 0), "the stone has eight corners in the floor");
    }

    #[test]
    fn the_start_is_on_a_floor() {
        let floor = |x: f32| [[x, 0.0, 1.0], [x + 3.0, 0.0, 1.0], [x, 3.0, 1.0]];
        let wall = [[1.0, 1.0, 0.0], [1.0, 2.0, 0.0], [1.0, 1.0, 5.0]];
        assert_eq!(floor_near_centre(&[floor(0.0), wall, floor(1.0), floor(2.0)]), [2.0, 1.0, 1.0]);
    }
}
