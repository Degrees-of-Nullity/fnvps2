//! People and creatures: what they are put together from, and how they move.

use crate::{Game, Model, Picture, Shape};
use fnv_actor::facegen::{add_offset, Egm, Egt};
use fnv_actor::tri::Tri;
use fnv_actor::locomotion::{idle_fallbacks, Body, LocomotionSet, Move};
use fnv_actor::first_person;
use fnv_actor::{ActorForms, Appearance, Change, Resolver};
use fnv_esm::LoadOrder;
use fnv_nif::scene::{geometry_order, scene_objects, Decoded, SceneObject};
use fnv_nif::NifFile;
use fnv_sim::forms::FormStore;
use fnv_sim::FormId;
use fnv_world::alt_textures::{targets, AltTexture};
use std::collections::HashMap;
use std::error::Error;

/// Who there is. Takes some seconds to make.
pub struct People<'a> {
    pub game: &'a Game,
    pub(crate) actors: ActorForms,
    pub(crate) forms: FormStore,
}

/// A person or a creature.
pub struct Person {
    pub id: u32,
    pub skeleton: String,
    pub parts: Vec<Part>,
    pub scale: f32,
    /// Of hair, for a person that has one.
    pub hair_color: Option<[u8; 3]>,
    /// `None` for a creature.
    looks: Option<Box<Appearance>>,
    /// Only what the player sees of his own arms: [`People::hands`].
    pub hands: bool,
}

#[derive(Debug, Clone)]
pub struct Part {
    pub role: Role,
    pub model: String,
    /// Replaces the texture of the model.
    texture: Option<String>,
    /// Per-visible-shape diffuse texture overrides from MODS/MO3S (`(Model::shapes index, path)`).
    alt_textures: Vec<(usize, String)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Head,
    /// Lips from inside, teeth and tongue.
    Mouth,
    Eye,
    Hair,
    /// Brows, beards and the like.
    HeadPart,
    /// Clothes, hats and armour.
    Worn,
    Other,
}

/// Animations by path, those that there are.
#[derive(Debug, Clone, Default)]
pub struct Moves {
    pub idle: Option<String>,
    pub walk: Option<String>,
    pub run: Option<String>,
    /// Standing with a weapon raised.
    pub aim: Option<String>,
    /// The same for each kind of weapon, by `GetWeaponAnimType` from 1 on. Of people only; empty when one is missing.
    pub holds: Vec<String>,
    /// On a chair, and in a bed. Only people do that.
    pub sit: Option<String>,
    pub lie: Option<String>,
    /// A blow with the bare hands, or its own claws and teeth; and being hit.
    pub strike: Option<String>,
    pub hit: Option<String>,
    /// Crouched: still, and going.
    pub crouch: [Option<String>; 2],
}

/// How the game names the ways to hold a weapon, by `GetWeaponAnimType` from 1 on.
const HOLDS: [&str; 10] = ["h2h", "1hm", "2hm", "1hp", "2hr", "2ha", "2hh", "2hl", "1gt", "1md"];
/// Those with sights to look through, in the order of their poses behind the others.
const SIGHTS: [&str; 3] = ["1hp", "2hr", "2ha"];

impl Game {
    /// The movements that show how a weapon is held before the own eyes: one for each of the ways, then those through the sights.
    pub fn holds(&self) -> Vec<String> {
        let path = |name: String| format!("meshes\\characters\\_1stperson\\{name}.kf");
        HOLDS.iter().map(|h| path(format!("{h}aim"))).chain(SIGHTS.iter().map(|h| path(format!("{h}aimis")))).collect()
    }

    pub fn people(&self) -> Result<People<'_>, Box<dyn Error>> {
        let order = LoadOrder::new(&self.plugins)?;
        let (actors, forms) = rayon::join(|| ActorForms::build(&order, &self.records), || FormStore::build(&order, &self.records));
        Ok(People { game: self, actors, forms })
    }

    pub fn moves(&self, who: &Person) -> Moves {
        let folder = who.skeleton.rsplit_once('\\').map_or("", |s| s.0);
        let body = if who.looks.as_ref().is_some_and(|l| l.female) { Body::Female } else { Body::Male };
        let mut set = LocomotionSet::find(folder, body, "mt", |p| self.exists(p)).clips;
        let mut low = LocomotionSet::find(folder, body, "sneakmt", |p| self.exists(p)).clips;
        Moves {
            crouch: [low.remove(&Move::Idle), low.remove(&Move::Forward)],
            idle: set.remove(&Move::Idle).or_else(|| idle_fallbacks(folder, body).into_iter().find(|p| self.exists(p))),
            walk: set.remove(&Move::Forward),
            run: set.remove(&Move::FastForward),
            holds: if who.is_creature() { vec![] } else { HOLDS.iter().map(|h| format!("{folder}\\{h}aim.kf")).map(|p| self.exists(&p).then_some(p)).collect::<Option<_>>().unwrap_or_default() },
            aim: ["2hraim", "1hpaim", "h2haim"].iter().map(|n| format!("{folder}\\{n}.kf")).find(|p| self.exists(p)),
            sit: Some(format!("{folder}\\idleanims\\{}", crate::seat::SIT)).filter(|p| !who.is_creature() && self.exists(p)),
            lie: Some(format!("{folder}\\idleanims\\{}", crate::seat::LIE)).filter(|p| !who.is_creature() && self.exists(p)),
            strike: self.strike(&who.skeleton, "h2h").map(|s| s.0),
            hit: ["h2hrecoil", "recoil", "idleanims\\hitreaction_torso"].iter().map(|n| format!("{folder}\\{n}.kf")).find(|p| self.exists(p)),
        }
    }

    /// The positions of a shape as this one's face has them, when that differs from the file.
    pub fn face(&self, who: &Person, part: &Part, shape: &Shape) -> Option<Vec<[f32; 3]>> {
        let face = who.looks.as_ref()?.shape_facegen(true)?;
        let read = |path: String| Egm::parse(&self.bytes(&path).ok()?).ok();
        let (n, stem) = (shape.positions.len(), part.stem());
        // A file with several shapes has one for each, or one for them all.
        let own = read(format!("{stem}{}.egm", label(shape))).filter(|e| e.vertices == n);
        let change = own.or_else(|| read(format!("{stem}.egm")).filter(|e| e.vertices >= n))?;
        let mut out = shape.positions.clone();
        change.apply(&mut out, &face.fggs, &face.fgga);
        Some(out)
    }

    /// Per visible shape (matching `Model::shapes` order), maps each sorted triangle vertex triple
    /// to its packed `ActorBatch::zero` severing tag (`bits 0..=2` part `0..=6`, `bit 3` torso cap,
    /// `bit 4` piece cap, `bits 5..=31 == 0`). Empty map for non-skinned or non-dismembered shapes.
    /// Kept in `person.rs` so `gamedata::SHAPES` and `fnvps2::cache::ground()` stay unchanged.
    pub fn shape_part_tags(&self, path: &str) -> Vec<HashMap<[u32; 3], u32>> {
        let Ok(bytes) = self.bytes(path) else { return Vec::new() };
        let Ok(file) = NifFile::parse(&bytes, Some(&self.meshes)) else { return Vec::new() };
        let dec = Decoded::new(&file, &bytes, &self.meshes);
        let objects = scene_objects(&file, &dec);
        let by_block: HashMap<usize, &SceneObject> = objects.iter().map(|o| (o.block, o)).collect();
        objects
            .iter()
            .filter(|o| !o.is_node && is_visible_shape(&dec, o, &by_block))
            .map(|o| partition_tags(&dec, o.block))
            .collect()
    }

    /// How far each position of a shape goes when the mouth is wide open, and when the eyes are shut. `None`: that shape has no such moves.
    pub fn moves_of_face(&self, who: &Person, part: &Part, shape: &Shape) -> Option<[Vec<[f32; 3]>; 2]> {
        let face = who.looks.as_ref()?.shape_facegen(true)?;
        let n = shape.positions.len();
        let read = |ending: &str| self.bytes(&format!("{}.{ending}", part.stem())).ok();
        let tri = Tri::parse(&read("tri")?).ok().filter(|t| t.vertices == n)?;
        // Eyelids end where this face has them.
        let mut own = tri.positions.clone();
        if let Some(change) = read("egm").and_then(|b| Egm::parse(&b).ok()).filter(|e| e.vertices >= own.len()) {
            change.apply(&mut own, &face.fggs, &face.fgga);
        }
        let sum = |names: &[&str]| {
            let mut out = vec![[0.0f32; 3]; n];
            for (i, d) in names.iter().filter_map(|name| tri.displacements(name, Some(&own))).flatten() {
                (0..3).for_each(|k| out[i as usize][k] += d[k]);
            }
            out
        };
        Some([sum(&["BigAah"]), sum(&["BlinkLeft", "BlinkRight"])])
    }

    /// Gives a picture of skin this one's own colours, as `complexion`, a file named by [`Person::picture`], says. For the head of whom the
    /// game brings them ready, those: they are weaker than the sum where somebody's numbers are large.
    pub fn tint(&self, who: &Person, complexion: &str, picture: &mut Picture) {
        let head = who.parts.iter().any(|p| p.role == Role::Head && complexion.strip_suffix(".egt") == Some(p.stem()));
        // Only the game's own people have a number that begins with 0.
        let ready = (head && who.id >> 24 == 0).then(|| self.picture(&format!("textures\\characters\\facemods\\falloutnv.esm\\{:08x}_0.dds", who.id), 4096).ok()).flatten();
        if let Some(ready) = ready {
            add_offset(picture.rgba.as_flattened_mut(), picture.width as usize, picture.height as usize, &offsets(&ready), ready.height as usize, ready.width as usize);
            return;
        }
        let Some(tones) = who.looks.as_ref().and_then(|l| l.skin_fgts(true)) else { return };
        let Some(change) = self.bytes(complexion).ok().and_then(|b| Egt::parse(&b).ok()) else { return };
        add_offset(picture.rgba.as_flattened_mut(), picture.width as usize, picture.height as usize, &change.offset(&tones, &[]), change.rows, change.columns);
    }
}

/// What a ready picture of somebody's colours adds: nothing in its middle, twice what is over it. From the bottom row on, as `add_offset` takes it.
fn offsets(ready: &Picture) -> Vec<[f32; 3]> {
    ready.rgba.chunks(ready.width as usize).rev().flatten().map(|p| std::array::from_fn(|k| 2.0 * f32::from(p[k]) - 255.0)).collect()
}

impl People<'_> {
    /// People and creatures whose editor name contains `text`: number, editor name, and what they are.
    pub fn list(&self, text: &str) -> Vec<(u32, String, &'static str)> {
        let text = text.to_ascii_lowercase();
        let people = self.actors.npcs.iter().filter_map(|(id, n)| Some((id.0, n.edid.clone()?, "person")));
        let creatures = self.actors.creatures.iter().filter_map(|(id, n)| Some((id.0, n.edid.clone()?, "creature")));
        people.chain(creatures).filter(|o| o.1.to_ascii_lowercase().contains(&text)).collect()
    }

    /// By editor name or hexadecimal number.
    pub fn who(&self, name: &str) -> Result<Person, String> {
        let by_id = || u32::from_str_radix(name.trim_start_matches("0x"), 16).ok().map(FormId);
        let id = self.actors.by_edid(name).or_else(by_id).ok_or_else(|| format!("no actor {name}"))?;
        self.placed(id.0, id.0)
    }

    /// One who is placed: of a kind that comes in several looks, the look of this one.
    pub fn placed(&self, base: u32, placed: u32) -> Result<Person, String> {
        let (id, placed) = (FormId(base), FormId(placed));
        let resolver = Resolver { actors: &self.actors, forms: &self.forms };
        match resolver.resolve(id, placed) {
            Ok(a) => Ok(self.human(id, a)),
            Err(person) => {
                let c = resolver.resolve_creature(id, placed).map_err(|creature| if self.actors.creatures.contains_key(&id) { creature.to_string() } else { person.to_string() })?;
                Ok(Person { id: id.0, skeleton: c.skeleton, parts: plain_parts(c.parts), scale: c.base_scale as f32, hair_color: None, looks: None, hands: false })
            }
        }
    }

    /// One who is placed, wearing `wearing` in place of whatever its record carries.
    pub fn placed_wearing(&self, base: u32, placed: u32, wearing: &[u32]) -> Result<Person, String> {
        let (id, placed) = (FormId(base), FormId(placed));
        let worn: Vec<FormId> = wearing.iter().copied().map(FormId).collect();
        let resolver = Resolver { actors: &self.actors, forms: &self.forms };
        let a = resolver.resolve_wearing(id, placed, Some(&worn)).map_err(|e| e.to_string())?;
        Ok(self.human(id, a))
    }

    /// One who is placed, after they lost what covers the chest, what is on the head, what is before the face, or several of these: what is gone each time,
    /// and how they look then, without clothes in the underwear that everybody has. Nobody for creatures, and never a child.
    pub fn stripped(&self, base: u32, placed: u32) -> Result<Vec<([u32; 3], Person)>, String> {
        use fnv_sim::forms::ItemRef;
        /// Of the twenty places that something can cover, the first of these three that it does.
        const PLACES: [u32; 3] = [1 << 2, 1 << 0 | 1 << 1 | 1 << 9 | 1 << 10, 1 << 11 | 1 << 12 | 1 << 13 | 1 << 14 | 1 << 16];
        let dressed = self.placed(base, placed)?;
        let Some(looks) = dressed.looks.as_ref() else { return Ok(vec![]) };
        if self.actors.races.get(&looks.race).is_none_or(|r| r.child) {
            return Ok(vec![]);
        }
        let worn: Vec<u32> = looks.worn.iter().map(|f| f.0).collect();
        let place = |id: u32| match self.forms.item(FormId(id)) {
            Some(ItemRef::Static(it)) => PLACES.iter().position(|p| it.slots.unwrap_or(0) & p != 0),
            _ => None,
        };
        let on: [u32; 3] = std::array::from_fn(|k| worn.iter().copied().find(|&i| place(i) == Some(k)).unwrap_or(0));
        let mut all: Vec<([u32; 3], Person)> = vec![];
        for which in 1..8 {
            let gone: [u32; 3] = std::array::from_fn(|k| if which >> k & 1 != 0 { on[k] } else { 0 });
            if gone == [0; 3] || all.iter().any(|a| a.0 == gone) {
                continue;
            }
            let left: Vec<u32> = worn.iter().copied().filter(|i| !gone.contains(i)).collect();
            all.push((gone, self.placed_wearing(base, placed, &left)?));
        }
        Ok(all)
    }
}

impl People<'_> {
    /// The player of a race and sex: the face and hair that the race has for everybody, and the clothes that a new game begins with.
    pub fn player(&self, race: u32, female: bool) -> Result<Person, String> {
        let resolver = Resolver { actors: &self.actors, forms: &self.forms };
        let change = Change { race: Some(FormId(race)), female: Some(female), young: false };
        let a = resolver.resolve_changed(FormId::PLAYER_BASE, FormId::PLAYER_REF, None, None, change).map_err(|e| e.to_string())?;
        Ok(self.human(FormId::PLAYER_BASE, a))
    }

    /// Resolves a playable non-body-armour hat, glasses, or mask worn by the player of `(race, female)`.
    /// Returns `(group, hides_hair, also_face, person_with_only_headgear_parts)` using only re-exported types
    /// so `gamedata/src/lib.rs` and `gamedata::SHAPES` stay unchanged (Rule 6).
    pub fn player_headgear(&self, race: u32, female: bool, item_id: u32) -> Result<Option<(u8, bool, bool, Person)>, String> {
        use fnv_sim::forms::{ItemKind, ItemRef};
        const UPPER_BODY: u32 = 1 << 2;
        const HAT_BITS: u32 = (1 << 0) | (1 << 1) | (1 << 9) | (1 << 10);
        const FACE_BITS: u32 = (1 << 11) | (1 << 12) | (1 << 13) | (1 << 14) | (1 << 16);
        let Some(ItemRef::Static(it)) = self.forms.item(FormId(item_id)) else { return Ok(None) };
        if it.kind != ItemKind::Armor || it.non_playable {
            return Ok(None);
        }
        let bflags = it.slots.unwrap_or(0);
        if (bflags & UPPER_BODY) != 0 || (bflags & (HAT_BITS | FACE_BITS)) == 0 {
            return Ok(None);
        }
        let group = u8::from((bflags & HAT_BITS) == 0);
        let hides_hair = (bflags & (1 << 1)) != 0;
        let also_face = group == 0 && (bflags & FACE_BITS) != 0;
        let bare = self.player(race, female)?;
        let bare_models: std::collections::HashSet<String> = bare.parts.iter().filter(|p| p.role == Role::Worn).map(|p| p.model.to_ascii_lowercase()).collect();
        let resolver = Resolver { actors: &self.actors, forms: &self.forms };
        let worn_ids = [FormId(item_id)];
        let change = Change { race: Some(FormId(race)), female: Some(female), young: false };
        let a = resolver.resolve_changed(FormId::PLAYER_BASE, FormId::PLAYER_REF, Some(&worn_ids), None, change).map_err(|e| e.to_string())?;
        let mut person = self.human(FormId::PLAYER_BASE, a);
        person.parts.retain(|p| p.role == Role::Worn && !bare_models.contains(&p.model.to_ascii_lowercase()));
        if person.parts.is_empty() {
            return Ok(None);
        }
        Ok(Some((group, hides_hair, also_face, person)))
    }

    /// The arms of `who` as the game shows them to the eyes they belong to: on a skeleton of their own, with the hands made for it.
    pub fn hands(&self, who: &Person) -> Person {
        let near = |p: &Part| {
            let own = first_person::first_person_variant(&p.model).filter(|m| self.game.exists(m));
            Part { model: own.unwrap_or_else(|| p.model.clone()), ..p.clone() }
        };
        let parts = who.parts.iter().filter(|p| matches!(p.role, Role::Worn | Role::Other)).map(near).collect();
        Person { id: who.id, skeleton: first_person::SKELETON.into(), parts, scale: 1.0, hair_color: None, looks: who.looks.clone(), hands: true }
    }

    fn human(&self, id: FormId, mut a: Appearance) -> Person {
        let female = a.female;
        let parts = self.parts(std::mem::take(&mut a.parts), female);
        Person { id: id.0, skeleton: a.skeleton.clone(), parts, scale: (a.height * a.race_height) as f32, hair_color: a.hair_color, looks: Some(Box::new(a)), hands: false }
    }

    fn parts(&self, p: Vec<fnv_actor::Part>, female: bool) -> Vec<Part> {
        p.into_iter()
            .map(|p| {
                let swaps = self.actors.part_alt_textures(&p, female);
                let alt_textures = if swaps.is_empty() {
                    Vec::new()
                } else {
                    self.game.bytes(&p.model).map(|bytes| alt_textures_for_nif(&bytes, &self.game.meshes, swaps, |t| self.game.exists(t))).unwrap_or_default()
                };
                Part { role: role(&p.role), model: p.model, texture: p.texture, alt_textures }
            })
            .collect()
    }
}

fn plain_parts(p: Vec<fnv_actor::Part>) -> Vec<Part> {
    p.into_iter().map(|p| Part { role: role(&p.role), model: p.model, texture: p.texture, alt_textures: Vec::new() }).collect()
}

/// Maps alternate-texture entries onto visible `Model::shapes` indices using 3D geometry order (`texture-swaps.md` §2).
/// Entries with an empty/null or missing `TX00` texture leave the shape's own diffuse texture untouched.
fn resolve_alt_textures(swaps: &[AltTexture], shapes: &[(Option<&str>, usize)], exists: impl Fn(&str) -> bool) -> Vec<(usize, String)> {
    let mut out: Vec<Option<String>> = vec![None; shapes.len()];
    for entry in swaps {
        let Some(raw) = entry.textures[0].as_deref().map(str::trim).filter(|t| !t.is_empty()) else { continue };
        let tex = fnv_vfs::texture_path(raw);
        if !exists(&tex) {
            continue;
        }
        for i in targets(entry, shapes) {
            out[i] = Some(tex.clone());
        }
    }
    out.into_iter().enumerate().filter_map(|(i, t)| Some((i, t?))).collect()
}

/// Pairs `fnv_nif::scene::geometry_order` with the same visible-shape filter as `model.rs` (kept here so `SHAPES` is unchanged).
fn alt_textures_for_nif(data: &[u8], schema: &fnv_nif::Schema, swaps: &[AltTexture], exists: impl Fn(&str) -> bool) -> Vec<(usize, String)> {
    let Ok(file) = NifFile::parse(data, Some(schema)) else { return Vec::new() };
    let dec = Decoded::new(&file, data, schema);
    let objects = scene_objects(&file, &dec);
    let order = geometry_order(&objects);
    let by_block: HashMap<usize, &SceneObject> = objects.iter().map(|o| (o.block, o)).collect();
    let visible: Vec<(Option<&str>, usize)> = objects
        .iter()
        .filter(|o| !o.is_node && is_visible_shape(&dec, o, &by_block))
        .map(|o| (o.name.as_deref(), order.get(&o.block).copied().unwrap_or(usize::MAX)))
        .collect();
    resolve_alt_textures(swaps, &visible, exists)
}

fn is_visible_shape(dec: &Decoded, o: &SceneObject, by_block: &HashMap<usize, &SceneObject>) -> bool {
    let mut chain = vec![o];
    while let Some(p) = chain[chain.len() - 1].parent.and_then(|p| by_block.get(&p)).filter(|p| chain.iter().all(|c| c.block != p.block)) {
        chain.push(p);
    }
    if chain.iter().any(|b| is_hidden(dec, b.block)) {
        return false;
    }
    let Some(block) = i32::try_from(o.block).ok().and_then(|i| dec.get(i)) else { return false };
    block.block_ref("data").and_then(|r| dec.get(r)).is_some()
}

/// Maps a `BSDismemberBodyPartType` number to its packed `ActorBatch::zero` tag (law 21.33).
/// `BP_TORSO` (0) and `BP_TORSOSECTION_*` (1000..=13000) stay in `part = 0` so stumps never open holes.
fn part_tag_bits(body_part: i64, hidden_cap: bool) -> u32 {
    let limb = |bp: i64| -> u32 {
        match bp {
            1 | 2 | 13 => 2,      // HEAD, HEAD2, BRAIN
            3 | 4 => 3,           // LEFTARM, LEFTARM2
            5 | 6 => 4,           // RIGHTARM, RIGHTARM2
            7 | 8 | 9 => 5,       // LEFTLEG, LEFTLEG2, LEFTLEG3
            10 | 11 | 12 => 6,    // RIGHTLEG, RIGHTLEG2, RIGHTLEG3
            _ => 0,               // BP_TORSO (0), BP_TORSOSECTION_* (1000..=13000), unknown
        }
    };
    if hidden_cap {
        match body_part {
            101..=113 => {
                let p = limb(body_part - 100);
                if p > 0 { p | (1 << 4) } else { 0 }
            }
            201..=213 => {
                let p = limb(body_part - 200);
                if p > 0 { p | (1 << 3) } else { 0 }
            }
            _ => 0,
        }
    } else {
        limb(body_part)
    }
}

/// Reads `BSDismemberSkinInstance` partitions for one visible shape block, mirroring `model.rs:272-302`.
fn partition_tags(dec: &Decoded, block: usize) -> HashMap<[u32; 3], u32> {
    use fnv_nif::value::Value;
    let mut out = HashMap::new();
    let Some(shape) = i32::try_from(block).ok().and_then(|i| dec.get(i)) else { return out };
    let Some(skin) = shape.block_ref("skin_instance").filter(|&r| r >= 0).and_then(|r| dec.get(r)) else { return out };
    let Some(data) = skin.block_ref("skin_partition").and_then(|r| dec.get(r)) else { return out };
    fn structs<'a>(s: &'a fnv_nif::value::Struct, name: &str) -> impl Iterator<Item = &'a fnv_nif::value::Struct> {
        s.list(name).unwrap_or_default().iter().filter_map(|v| match v {
            Value::Struct(s) => Some(s),
            _ => None,
        })
    }
    let sorted = |mut t: [u32; 3]| {
        t.sort_unstable();
        t
    };
    for (p, tables) in structs(skin, "partitions").zip(structs(data, "partitions")) {
        let shown = p.int("part_flag").unwrap_or(1) & 1 != 0;
        let bp = p.int("body_part").unwrap_or(0);
        let is_cap_bp = (101..=113).contains(&bp) || (201..=213).contains(&bp);
        let tag = part_tag_bits(bp, is_cap_bp && !shown);
        if tag == 0 {
            continue;
        }
        let map = tables.ints("vertex_map").map(<[i64]>::to_vec).unwrap_or_default();
        let vertex = |i: i64| if map.is_empty() { i as u32 } else { map.get(i as usize).map_or(u32::MAX, |v| *v as u32) };
        for t in tables.ints("triangles").unwrap_or_default().as_chunks::<3>().0 {
            let tri = t.map(vertex);
            if tri[0] != tri[1] && tri[1] != tri[2] && tri[2] != tri[0] {
                out.insert(sorted(tri), tag);
            }
        }
        for strip in tables.list("strips").unwrap_or_default() {
            if let Value::IntList(strip) = strip {
                for w in strip.windows(3) {
                    let tri = [vertex(w[0]), vertex(w[1]), vertex(w[2])];
                    if tri[0] != tri[1] && tri[1] != tri[2] && tri[2] != tri[0] {
                        out.insert(sorted(tri), tag);
                    }
                }
            }
        }
    }
    out
}

fn is_hidden(dec: &Decoded, block: usize) -> bool {
    let Ok(s) = &dec.blocks[block] else { return false };
    let editor = s.text("name").is_some_and(|n| n.to_ascii_lowercase().starts_with("editormarker"));
    editor || s.int("flags").unwrap_or(0) & 1 != 0
}

fn role(name: &str) -> Role {
    match name {
        "head:head" => Role::Head,
        "head:mouth" | "head:teeth_lower" | "head:teeth_upper" | "head:tongue" => Role::Mouth,
        "head:left_eye" | "head:right_eye" => Role::Eye,
        "hair" => Role::Hair,
        "head_part" => Role::HeadPart,
        "armor" => Role::Worn,
        _ => Role::Other,
    }
}

fn label(shape: &Shape) -> String {
    shape.name.trim().to_ascii_lowercase()
}

impl Part {
    /// The model's path without its ending, which other files about it begin with.
    fn stem(&self) -> &str {
        self.model.strip_suffix(".nif").unwrap_or(&self.model)
    }
}

impl Person {
    /// All that decides how this one looks, for telling people apart.
    pub fn look(&self) -> String {
        let face = self.looks.as_ref().map(|l| format!("{:?}", (l.female, l.hat, &l.facegen, &l.race_facegen, &l.body_egt)));
        format!("{:?}", (&self.skeleton, &self.parts, self.scale, self.hair_color, face))
    }

    /// Which triangles of the shapes of one model are arms, by the bone that each corner hangs on most (`top`).
    /// NVForever's rule (`first_person.rs`) without the numbers of partitions: a model draws its shapes `Arms...`; an arm that these leave bare gets
    /// its triangles from the other shapes.
    pub fn arms(names: &[&str], triangles: &[Vec<[u32; 3]>], top: impl Fn(usize, u32) -> String) -> Vec<Vec<[u32; 3]>> {
        let side = |bone: &str| -> Option<usize> {
            let b = bone.trim().to_ascii_lowercase();
            first_person::is_arm_bone(&b).then(|| usize::from(b.replace(' ', "").starts_with("bip01r")))
        };
        let named: Vec<bool> = names.iter().map(|n| first_person::is_first_person_shape(n)).collect();
        // The arm that a triangle belongs to: two of its corners say so.
        let of = |shape: usize, t: &[u32; 3]| -> Option<usize> {
            let s = t.map(|v| side(&top(shape, v)));
            (0..2).find(|a| s.iter().filter(|x| **x == Some(*a)).count() >= 2)
        };
        let mut sleeved = [false; 2];
        for (i, all) in triangles.iter().enumerate().filter(|(i, _)| first_person::is_arms_shape(names[*i])) {
            let upper = |t: &&[u32; 3]| t.iter().all(|&v| first_person::sleeve_weighted([&*top(i, v)]));
            all.iter().filter(upper).filter_map(|t| of(i, t)).for_each(|a| sleeved[a] = true);
        }
        let keep = |i: usize, t: &[u32; 3]| of(i, t).is_some_and(|a| named[i] || !sleeved[a]);
        triangles.iter().enumerate().map(|(i, all)| all.iter().filter(|t| keep(i, t)).copied().collect()).collect()
    }

    pub fn is_creature(&self) -> bool {
        self.looks.is_none()
    }

    /// Whether a shape of a part is seen, by its name: a sleeve for a device on the arm that is not worn, and the
    /// hair for under a hat or without one, are not.
    pub fn shows(&self, part: &Part, model: &Model, shape: &Shape) -> bool {
        let label = label(shape);
        let hat = self.looks.as_ref().is_some_and(|l| l.hat);
        let other_hair = (label.starts_with("nohat") && hat) || (label.starts_with("hat") && !hat);
        !fnv_actor::mesh::hidden_for_pipboy(&label, false) && !(part.role == Role::Hair && model.shapes.len() > 1 && other_hair)
    }

    /// The picture that a shape of a part is drawn with, and for skin the file that says how it differs from
    /// person to person. `shape` must be borrowed from `&model.shapes` so alternate-texture overrides match by pointer.
    pub fn picture(&self, part: &Part, model: &Model, shape: &Shape) -> Option<(String, Option<String>)> {
        let own = shape.material.texture.as_deref();
        let any_skin = model.shapes.iter().any(|s| s.material.skin);
        let given = part.texture.as_deref().filter(|_| shape.material.skin || !any_skin);
        let looks = self.looks.as_deref();
        let worn = looks.filter(|_| part.role == Role::Worn && shape.material.skin).and_then(|l| l.worn_skin_texture(own));
        let alt = (!shape.material.skin)
            .then(|| model.shapes.iter().position(|s| std::ptr::eq(s, shape)))
            .flatten()
            .and_then(|i| part.alt_textures.iter().find(|(idx, _)| *idx == i))
            .map(|(_, tex)| tex.as_str());
        let path = alt.or(given).or(worn).or(own)?.to_owned();
        let complexion = looks.and_then(|l| {
            let body = l.body_egt.as_deref();
            if part.role == Role::Head {
                Some(format!("{}.egt", part.stem()))
            } else if Some(&path) == l.body_texture.as_ref() {
                body.map(str::to_owned)
            } else if Some(&path) == l.hand_texture.as_ref() {
                body.and_then(|b| fnv_actor::resolve::hand_egt(b, true))
            } else {
                None
            }
        });
        Some((path, complexion))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The names come from NVForever as text: one that is spelt differently there would silently be `Other`.
    #[test]
    fn roles_are_known_by_nvforevers_names() {
        let of = |i: u32| role(&format!("head:{}", fnv_actor::resolve::head_part_name(i)));
        assert_eq!((0..8).map(of).collect::<Vec<_>>(), [Role::Head, Role::Other, Role::Mouth, Role::Mouth, Role::Mouth, Role::Mouth, Role::Eye, Role::Eye]);
    }

    #[test]
    fn a_ready_picture_adds_twice_what_is_over_its_middle_and_stands_upright() {
        let ready = Picture { width: 2, height: 2, rgba: vec![[127, 128, 100, 255], [127, 128, 100, 255], [177, 127, 127, 255], [177, 127, 127, 255]] };
        let mut skin = [100u8; 16];
        add_offset(&mut skin, 2, 2, &offsets(&ready), 2, 2);
        assert_eq!(skin, [99, 101, 45, 100, 99, 101, 45, 100, 199, 99, 99, 100, 199, 99, 99, 100]);
    }

    #[test]
    fn dismember_body_parts_map_stumps_and_caps_cleanly() {
        // Torso and all BP_TORSOSECTION_* stumps stay in part = 0.
        for bp in [0, 1000, 2000, 3000, 5000, 7000, 10000, 13000, 65533, 65535] {
            assert_eq!(part_tag_bits(bp, false), 0, "bp={bp}");
        }
        // Body parts map to 2=head, 3=L arm, 4=R arm, 5=L leg, 6=R leg.
        for (bp, part) in [(1, 2), (2, 2), (13, 2), (3, 3), (4, 3), (5, 4), (6, 4), (7, 5), (8, 5), (9, 5), (10, 6), (11, 6), (12, 6)] {
            assert_eq!(part_tag_bits(bp, false), part, "bp={bp}");
        }
        // Section caps (101..=113) set bit 4; torso caps (201..=213) set bit 3.
        for (bp, part) in [(101, 2), (102, 2), (113, 2), (103, 3), (104, 3), (105, 4), (106, 4), (107, 5), (108, 5), (109, 5), (110, 6), (111, 6), (112, 6)] {
            let bits = part_tag_bits(bp, true);
            assert_eq!(bits, part | (1 << 4), "section cap bp={bp}");
            assert_eq!(bits & !0x1F, 0);
        }
        for (bp, part) in [(201, 2), (202, 2), (213, 2), (203, 3), (204, 3), (205, 4), (206, 4), (207, 5), (208, 5), (209, 5), (210, 6), (211, 6), (212, 6)] {
            let bits = part_tag_bits(bp, true);
            assert_eq!(bits, part | (1 << 3), "torso cap bp={bp}");
            assert_eq!(bits & !0x1F, 0);
        }
        // Non-cap partitions with hidden flag stay in part 0 (dismemberment.md §2.5).
        assert_eq!(part_tag_bits(65535, true), 0);
    }

    /// FNVPS2_GAME=<folder> cargo test --release -p gamedata --lib opening_people_and_animals_have_dismember_tags -- --ignored
    #[test]
    #[ignore = "needs the game"]
    fn opening_people_and_animals_have_dismember_tags() {
        let game = Game::open(std::path::Path::new(&std::env::var("FNVPS2_GAME").expect("FNVPS2_GAME"))).unwrap();
        let check = |path: &str, want_torso_cap: bool, want_piece_cap: bool| {
            let model = game.model(path).unwrap();
            let tags = game.shape_part_tags(path);
            assert_eq!(tags.len(), model.shapes.len(), "{path}: shape count mismatch");
            let mut parts = 0u32;
            let mut torso_caps = 0usize;
            let mut piece_caps = 0usize;
            for m in &tags {
                for &t in m.values() {
                    assert!((t & 7) <= 6 && (t & !0x1F) == 0, "{path}: bad tag {t:#x}");
                    if (t & 7) > 0 {
                        parts |= 1 << (t & 7);
                    }
                    torso_caps += usize::from(t & (1 << 3) != 0);
                    piece_caps += usize::from(t & (1 << 4) != 0);
                }
            }
            assert!(parts != 0, "{path}: expected limb tags");
            if want_torso_cap {
                assert!(torso_caps > 0, "{path}: expected torso caps");
            }
            if want_piece_cap {
                assert!(piece_caps > 0, "{path}: expected piece caps");
            }
        };
        check("meshes\\characters\\_male\\upperbody.nif", true, true);
        check("meshes\\armor\\vaultsuit\\m\\outfit.nif", true, true);
        check("meshes\\creatures\\radscorpion\\radscorpion.nif", true, true);
    }

    #[test]
    fn alt_textures_follow_index_pointer_and_keep_skin() {
        let entry = |shape: &str, index: i32, tex: Option<&str>| AltTexture {
            shape: shape.into(),
            index,
            texture_set: 1,
            textures: [tex.map(str::to_owned), None, None, None, None, None],
        };
        // Hidden block at geometry index 0 is excluded from Model::shapes, so visible index 0 sits at geometry index 1.
        let shapes = [
            (Some("Arms"), 1),
            (Some("UpperBody"), 6),
            (Some("UpperBody"), 12),
            (Some("UpperBody"), 13),
            (Some("Beard"), 14),
        ];
        let swaps = [
            entry("PipboyOn", 6, Some("Armor\\VaultSuit\\Outfit21F.dds")), // stale name: index 6 wins
            entry("UpperBody", 13, Some("Armor\\Test\\SecondUpper.dds")), // duplicate name: only geometry 13
            entry("Arms", 1, None),                                       // NullTextureSet keeps own texture
            entry("UpperBody", 12, Some("Armor\\Test\\Missing.dds")),     // missing TX00 keeps own texture
            entry("beard", -1, Some("Characters\\Hair\\BeardThin.dds")),  // index -1 falls back by name
        ];
        let overrides = resolve_alt_textures(&swaps, &shapes, |tex| !tex.ends_with("missing.dds"));
        assert_eq!(
            overrides,
            vec![
                (1, "textures\\armor\\vaultsuit\\outfit21f.dds".to_string()),
                (3, "textures\\armor\\test\\secondupper.dds".to_string()),
                (4, "textures\\characters\\hair\\beardthin.dds".to_string()),
            ]
        );

        let make_shape = |name: &str, tex: &str, skin: bool| Shape {
            name: name.into(),
            material: crate::Material { texture: Some(tex.into()), skin, ..Default::default() },
            ..Default::default()
        };
        let mut model = Model::default();
        model.shapes = vec![
            make_shape("Arms", "textures\\own\\arms.dds", false),
            make_shape("UpperBody", "textures\\own\\101.dds", false),
            make_shape("UpperBody", "textures\\own\\first.dds", false),
            make_shape("UpperBody", "textures\\own\\second.dds", false),
            make_shape("Beard", "textures\\own\\beard.dds", false),
            make_shape("UpperBody", "textures\\own\\skin.dds", true),
        ];
        let mut alt_textures = overrides;
        alt_textures.push((5, "textures\\wrong\\override_skin.dds".into()));
        let part = Part { role: Role::Worn, model: "test.nif".into(), texture: None, alt_textures };
        let who = Person { id: 0, skeleton: String::new(), parts: vec![part.clone()], scale: 1.0, hair_color: None, looks: None, hands: false };
        let pic = |i: usize| who.picture(&part, &model, &model.shapes[i]).unwrap().0;
        assert_eq!(pic(0), "textures\\own\\arms.dds", "NullTextureSet keeps own texture");
        assert_eq!(pic(1), "textures\\armor\\vaultsuit\\outfit21f.dds", "3D Index wins over stale name");
        assert_eq!(pic(2), "textures\\own\\first.dds", "first duplicate UpperBody stays untouched");
        assert_eq!(pic(3), "textures\\armor\\test\\secondupper.dds", "second duplicate UpperBody resolved by pointer");
        assert_eq!(pic(4), "textures\\characters\\hair\\beardthin.dds", "index -1 falls back by name");
        assert_eq!(pic(5), "textures\\own\\skin.dds", "skin shape keeps its own skin texture");
    }

    /// FNVPS2_GAME=<folder> cargo test --release -p gamedata --lib shared_model_alt_textures -- --ignored
    #[test]
    #[ignore = "needs the game"]
    fn shared_model_alt_textures_apply_for_suit_doctor_cult_and_beards() {
        let game = Game::open(std::path::Path::new(&std::env::var("FNVPS2_GAME").expect("FNVPS2_GAME"))).unwrap();
        let people = game.people().unwrap();
        let check_person_has = |who: &Person, want: &str, min_hits: usize, forbid_shape: Option<(&str, &str)>| {
            let mut hits = 0usize;
            for part in &who.parts {
                let Ok(model) = game.model(&part.model) else { continue };
                for shape in &model.shapes {
                    let Some((path, _)) = who.picture(part, &model, shape) else { continue };
                    if shape.material.skin {
                        assert_ne!(path, want, "skin shape must not receive {want}");
                    } else {
                        if let Some((name, bad)) = forbid_shape {
                            if shape.name.eq_ignore_ascii_case(name) {
                                assert!(!path.contains(bad), "actor {:08X}: shape {} still uses {path}", who.id, shape.name);
                            }
                        }
                        if path == want {
                            hits += 1;
                        }
                    }
                }
            }
            assert!(hits >= min_hits, "actor {:08X}: expected >= {min_hits} non-skin shapes with {want}, got {hits}", who.id);
        };
        // Player Vault 21 suit (00104184: male swaps 1 shape UpperBody, female swaps 2 shapes Arms + UpperBody),
        // doctor's coat (000340FF), and Repconn cult outfit (00081792), male and female.
        for (armor, female, want, min_hits, forbid_shape) in [
            (0x0010_4184, false, "textures\\armor\\vaultsuit\\outfit21m.dds", 1, Some(("UpperBody", "101"))),
            (0x0010_4184, true, "textures\\armor\\vaultsuit\\outfit21f.dds", 2, Some(("UpperBody", "101"))),
            (0x0003_40FF, false, "textures\\armor\\wastelanddoctor02\\outfitm.dds", 1, Some(("UpperBody", "wastelanddoctor01"))),
            (0x0003_40FF, true, "textures\\armor\\wastelanddoctor02\\outfitf.dds", 1, Some(("UpperBody", "wastelanddoctor01"))),
            (0x0008_1792, false, "textures\\armor\\bosscribe\\outfitm03.dds", 1, None),
            (0x0008_1792, true, "textures\\armor\\bosscribe\\outfitf03.dds", 1, None),
        ] {
            let who = crate::story::player_wearing(&people, 0x0000_0019, female, armor).unwrap();
            check_person_has(&who, want, min_hits, forbid_shape);
        }
        // Opening beards: BeardGoateeCircle (000BCBF0 on 00104C67), BeardMustacheThin (0009F921) & BeardGoateeThin (000B22BF) on 00104C76.
        let round_beard = people.who("00104C67").unwrap();
        check_person_has(&round_beard, "textures\\characters\\hair\\beardcircle.dds", 1, None);
        let thin_beard = people.who("00104C76").unwrap();
        check_person_has(&thin_beard, "textures\\characters\\hair\\beardthin.dds", 2, None);
        // Verify every TX00 referenced by the checked opening records exists in the game archives.
        for (fid, subs) in [
            (0x0010_4184u32, &[b"MODL", b"MOD3"][..]),
            (0x0003_40FF, &[b"MODL", b"MOD3"]),
            (0x0008_1792, &[b"MODL", b"MOD3"]),
            (0x000B_CBF0, &[b"MODL"]),
            (0x0009_F921, &[b"MODL"]),
            (0x000B_22BF, &[b"MODL"]),
        ] {
            for sub in subs {
                for entry in people.actors.alt_textures(FormId(fid), sub) {
                    if let Some(raw) = entry.textures[0].as_deref().map(str::trim).filter(|t| !t.is_empty()) {
                        let tex = fnv_vfs::texture_path(raw);
                        assert!(game.exists(&tex), "{fid:08X} {}: missing TX00 {tex}", std::str::from_utf8(*sub).unwrap());
                    }
                }
            }
        }
    }

    /// FNVPS2_GAME=<folder> cargo test --release -p gamedata --lib person -- --ignored
    #[test]
    #[ignore = "needs the game"]
    fn a_face_is_coloured_as_the_game_has_it() {
        let game = Game::open(std::path::Path::new(&std::env::var("FNVPS2_GAME").expect("FNVPS2_GAME"))).unwrap();
        let people = game.people().unwrap();
        for id in ["00104c67", "00104c7f", "00104f02", "00104e84"] {
            let made = game.picture(&format!("textures\\characters\\facemods\\falloutnv.esm\\{id}_0.dds"), 4096).unwrap();
            let who = people.who(id).unwrap();
            let head = who.parts.iter().find(|p| p.role == Role::Head).unwrap();
            let mut ours = Picture { width: made.width, height: made.height, rgba: vec![[127, 127, 127, 255]; made.rgba.len()] };
            game.tint(&who, &format!("{}.egt", head.stem()), &mut ours);
            let far = |k: usize| ours.rgba.iter().zip(&made.rgba).map(|(o, m)| (f32::from(o[k]) - (127.0 + 2.0 * f32::from(m[k]) - 255.0).clamp(0.0, 255.0)).abs()).sum::<f32>() / ours.rgba.len() as f32;
            let far = [far(0), far(1), far(2)];
            assert!(far.iter().all(|f| *f < 1.0), "{id}: {far:?}");
        }
    }

    /// 58.5. `FNVPS2_GAME=<folder> cargo test --release -p gamedata --lib -- --ignored nobody_undresses`: everybody that the game knows.
    #[test]
    #[ignore = "needs the game"]
    fn nobody_undresses_a_child_or_a_creature() {
        let game = Game::open(std::path::Path::new(&std::env::var("FNVPS2_GAME").expect("FNVPS2_GAME"))).unwrap();
        let people = game.people().unwrap();
        let (mut children, mut others, mut left) = (0, 0, 0);
        for (id, name, what) in people.list("") {
            let Ok(dressed) = people.placed(id, id) else { continue };
            let ways = people.stripped(id, id).unwrap();
            let child = dressed.looks.as_ref().is_some_and(|l| people.actors.races.get(&l.race).is_none_or(|r| r.child));
            if what == "creature" || child {
                assert!(ways.is_empty(), "{id:08X} {name}");
                children += usize::from(child);
                continue;
            }
            others += 1;
            left += usize::from(!ways.is_empty());
        }
        println!("{children} children, {others} others, of whom {left} can lose something");
        assert!(children > 20 && left > 1_000);
    }
}
