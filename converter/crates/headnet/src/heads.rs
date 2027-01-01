//! The fine heads of the player's own copy: one net, many people. +x is ahead, +z up, and `y = 0` is the middle.

use actor::maths::{cross, dot, sub, V3};
use actor::shape;
use gamedata::story::Scope;
use gamedata::{Game, People, Person, Role};
use std::collections::{BTreeSet, HashMap};

pub struct Someone {
    pub name: String,
    /// Whether they are in the opening: those count twice.
    pub opening: bool,
    pub places: Vec<V3>,
    pub normals: Vec<V3>,
    /// How far each point goes with the mouth wide open, and with the lids shut.
    pub moves: [Vec<V3>; 2],
}

impl Someone {
    /// Where the points are with the mouth so far open and the lids so far shut, 0 to 1.
    pub fn at(&self, mouth: f32, lids: f32) -> Vec<V3> {
        let [open, shut] = &self.moves;
        self.places.iter().zip(open).zip(shut).map(|((p, o), s)| std::array::from_fn(|k| p[k] + o[k] * mouth + s[k] * lids)).collect()
    }
}

pub struct Heads {
    pub triangles: Vec<[usize; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub people: Vec<Someone>,
}

/// A person's files look along +y.
fn ahead(v: V3) -> V3 { [v[1], -v[0], v[2]] }

/// By editor name, by number, or by two numbers with a colon: the record, and the one who is placed.
pub fn person(people: &People, id: &str) -> Result<Person, String> {
    let Some((base, placed)) = id.split_once(':') else { return people.who(id) };
    let number = |s: &str| u32::from_str_radix(s, 16).map_err(|_| format!("{s} is not a number"));
    people.placed(number(base)?, number(placed)?)
}

/// The skin of one person's head as the game shapes it.
pub fn head(game: &Game, who: &Person, name: &str, opening: bool) -> Result<Heads, String> {
    let part = who.parts.iter().find(|p| p.role == Role::Head).ok_or("there is no head of its own")?;
    let file = shape::read(game.model(&part.model)?)?;
    let skeleton = game.skeleton(&who.skeleton)?;
    let s = file.shapes.iter().find(|s| who.shows(part, &file.model, &file.model.shapes[s.number])).ok_or("nothing of the head is drawn")?;
    let read = &file.model.shapes[s.number];
    let moved = game.face(who, part, read);
    let hang = |p: Option<&[V3]>| file.hang(s, p, &skeleton, true);
    let hung = hang(moved.as_deref());
    let from = moved.as_deref().unwrap_or(&s.positions);
    let moves = game.moves_of_face(who, part, read).map(|m| m.map(|m| {
        let to: Vec<V3> = from.iter().zip(&m).map(|(p, d)| std::array::from_fn(|k| p[k] + d[k])).collect();
        hang(Some(&to)).positions.iter().zip(&hung.positions).map(|(a, b)| ahead(sub(*a, *b))).collect::<Vec<V3>>()
    }));
    let still = vec![[0.0f32; 3]; hung.positions.len()];
    let one = Someone {
        name: name.into(),
        opening,
        places: hung.positions.iter().map(|p| ahead(*p)).collect(),
        normals: hung.normals.iter().map(|p| ahead(*p)).collect(),
        moves: moves.unwrap_or_else(|| [still.clone(), still]),
    };
    let mut triangles: Vec<[usize; 3]> = s.triangles.iter().map(|t| t.map(|i| i as usize)).collect();
    // All of them are turned when most look in, never single ones: a sliver that somebody's shaping tips over would be turned the wrong way.
    let out: f32 = triangles.iter().map(|t| {
        let p = t.map(|i| one.places[i]);
        let n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
        t.iter().map(|&i| dot(n, one.normals[i])).sum::<f32>()
    }).sum();
    if out < 0.0 { triangles.iter_mut().for_each(|t| t.swap(1, 2)) }
    Ok(Heads { triangles, uvs: s.uvs.clone(), people: vec![one] })
}

/// Everybody of the opening, and so many others, by chance but the same every time.
pub fn gather(game: &Game, more: usize) -> Result<Heads, String> {
    let people = game.people().map_err(|e| e.to_string())?;
    let names: HashMap<u32, String> = people.list("").into_iter().filter(|p| p.2 == "person").map(|p| (p.0, p.1)).collect();
    let made = game.tales().and_then(|t| Ok(t.make(&Scope::opening())?)).map_err(|e| e.to_string())?;
    let first: BTreeSet<(u32, u32, &String)> = made.bodies.iter().filter_map(|b| Some((b.base, b.placed, names.get(&b.base)?))).collect();
    let mut rest: Vec<(u32, u32, &String)> = names.iter().map(|(id, name)| (*id, *id, name)).filter(|p| first.iter().all(|f| f.0 != p.0)).collect();
    rest.sort();
    rest.sort_by_key(|p| (p.0.wrapping_mul(0x9e37_79b9).rotate_left(13)).wrapping_mul(0x85eb_ca6b));
    let opening = first.len();
    let mut all: Option<Heads> = None;
    for (k, (base, placed, name)) in first.into_iter().chain(rest).enumerate() {
        if all.as_ref().is_some_and(|h| h.people.len() >= opening + more) { break }
        let id = if base == placed { format!("{base:08X}") } else { format!("{base:08X}:{placed:08X}") };
        // Creatures, robots and whoever is only a voice have no head of this kind.
        let Ok(mut one) = person(&people, &id).and_then(|p| head(game, &p, &format!("{id} {name}"), k < opening)) else { continue };
        let Some(h) = &mut all else { all = Some(one); continue };
        if one.triangles != h.triangles || one.uvs != h.uvs { return Err(format!("the head of {id} has another net")) }
        h.people.append(&mut one.people);
    }
    all.ok_or_else(|| "nobody has a head".into())
}
