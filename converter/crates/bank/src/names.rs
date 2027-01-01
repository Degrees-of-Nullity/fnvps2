//! Which form makes which sound, and when.

use crate::surfaces::{surface, SURFACES};
use crate::Place;
use gamedata::story::Made;
use gamedata::{material, Act, People, Places, Sounds, Tales};
use std::collections::{BTreeMap, BTreeSet};
use story::Kind as Form;

/// What happens. The numbers are those of `Cue` in runtime/core/bank.h; some have one for each surface or button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Cue {
    /// A script asks for the sound that is the form itself.
    Asked,
    Opens,
    Closes,
    Used,
    Taken,
    Dropped,
    Fires,
    FiresThere,
    Empty,
    Reloads,
    Drawn,
    PutAway,
    Idles,
    Notices,
    Attacks,
    Hurt,
    Dies,
    /// No sound: `sound` is the surface of what the form is.
    MadeOf,
    /// Something that was thrown.
    Bursts,
    Foot(u8),
    Menu(u8),
    Hits(u8),
    Step(u8, u8),
    Vats(u8),
}

impl Cue {
    #[must_use]
    pub fn number(self) -> u8 {
        match self {
            Cue::Asked => 0,
            Cue::Opens => 1,
            Cue::Closes => 2,
            Cue::Used => 3,
            Cue::Taken => 4,
            Cue::Dropped => 5,
            Cue::Fires => 6,
            Cue::FiresThere => 7,
            Cue::Empty => 8,
            Cue::Reloads => 9,
            Cue::Drawn => 10,
            Cue::PutAway => 11,
            Cue::Idles => 12,
            Cue::Notices => 13,
            Cue::Attacks => 14,
            Cue::Hurt => 15,
            Cue::Dies => 16,
            Cue::MadeOf => 17,
            Cue::Bursts => 18,
            Cue::Foot(n) => 20 + n,
            Cue::Menu(n) => 24 + n,
            Cue::Hits(s) => 32 + s,
            Cue::Step(side, s) => 48 + 16 * side + s,
            Cue::Vats(n) => 80 + n,
        }
    }

    /// How much is missed without it.
    pub(crate) fn weight(self) -> f32 {
        match self {
            Cue::Menu(_) | Cue::Vats(_) | Cue::Fires | Cue::Bursts => 8.0,
            // Steps are quiet, but nothing is heard more often.
            Cue::Reloads | Cue::Empty | Cue::Attacks | Cue::Hurt | Cue::Dies | Cue::Step(..) => 4.0,
            Cue::Asked | Cue::FiresThere | Cue::Opens | Cue::Closes | Cue::Used | Cue::Notices | Cue::Taken | Cue::Hits(_) => 3.0,
            Cue::Idles | Cue::Dropped | Cue::Drawn | Cue::PutAway | Cue::Foot(_) | Cue::MadeOf => 1.0,
        }
    }

    /// Seconds after which its recordings are faded out.
    pub(crate) fn longest(self) -> f32 {
        match self {
            Cue::Asked => 12.0,
            Cue::Opens | Cue::Closes | Cue::Bursts => 2.5,
            Cue::Used => 1.8,
            Cue::Idles | Cue::Attacks | Cue::Hurt | Cue::Dies | Cue::Notices => 1.6,
            Cue::Fires | Cue::FiresThere => 1.4,
            Cue::Drawn | Cue::PutAway => 0.9,
            Cue::Hits(_) => 0.6,
            Cue::Step(..) | Cue::Foot(_) => 0.4,
            _ => 1.5,
        }
    }

    /// So many different recordings are enough.
    pub(crate) fn most(self) -> usize {
        match self {
            Cue::Step(..) | Cue::Foot(_) | Cue::Hits(_) => 4,
            Cue::Fires | Cue::FiresThere | Cue::Attacks | Cue::Hurt => 3,
            Cue::Vats(_) => 1,
            _ => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Where {
    Everywhere,
    Room(usize),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Name {
    /// 0: nothing's. From `BODY` on: of whoever has this body in the story.
    pub form: u32,
    pub cue: Cue,
    pub sound: u32,
    /// Percent.
    pub chance: u8,
    /// Thousandths of a second after the cue.
    pub after: u16,
    pub at: Where,
}
pub const BODY: u32 = 0xff00_0000;
/// The player's, which is none of the story's.
const MY_BODY: u32 = 0xff00_ffff;

/// For the table in docs/sound.md: forms of a kind, and what sounds each names.
pub struct Kind {
    pub what: &'static str,
    pub sounds: BTreeMap<u32, BTreeSet<u32>>,
}

pub struct Named {
    pub names: Vec<Name>,
    pub kinds: Vec<Kind>,
}

/// In the order of `Click` in runtime/core/bank.h.
pub const MENU: [&str; 8] = ["UIMenuFocus", "UIMenuOK", "UIMenuCancel", "UIMenuPrevNext", "UIPopUpMessageWindow", "UIPipBoyAccessUp", "UIPipBoyAccessDown", "UIItemTakeAll"];
/// In the order of `VatsClick` in runtime/core/bank.h (23.21).
pub const VATS: [&str; 6] = ["UIVATSEnter", "UIVATSMove", "UIVATSSelectTargetPart", "UIVATSEnterFail", "UIVATSReady", "UIVATSExit"];

/// Everything that the forms of the story name.
#[must_use]
pub fn list(sounds: &Sounds, tales: &Tales, people: &People, there: &Places, made: &Made, places: &[Place]) -> Named {
    let s = &made.story;
    let id = |form: u16| s.forms[form as usize].id;
    let room_of = |cell: u32| places.iter().position(|p| p.cells.contains(&cell));
    let mut out = List { names: BTreeSet::new(), kinds: vec![] };

    // Where the things of a kind stand. A door that leads away is still heard on its other side, so in every place.
    let (mut stands, mut leads): (BTreeMap<u32, BTreeSet<usize>>, BTreeSet<u32>) = Default::default();
    for p in s.placed.iter().filter(|p| matches!(p.kind, 3 | 4 | 6..=8)) {
        stands.entry(id(p.base)).or_default().extend(room_of(id(p.place)));
        if p.kind == 4 && p.other != 0 {
            leads.insert(id(p.base));
        }
    }

    for f in s.forms.iter().filter(|f| f.kind == Form::Sound as u8) {
        out.add("scripts", f.id, Cue::Asked, Some(f.id), &[Where::Everywhere]);
    }
    for (what, cue, item) in [("taken", Cue::Taken, "UIItemGenericUp"), ("dropped", Cue::Dropped, "UIItemGenericDown")] {
        let act = if cue == Cue::Taken { Act::Taken } else { Act::Dropped };
        for f in s.forms.iter().filter(|f| f.kind == Form::Item as u8) {
            let own = sounds.of(f.id).into_iter().find(|a| a.0 == act).map(|a| a.1);
            out.add(what, f.id, cue, own.or_else(|| sounds.named(item)), &[Where::Everywhere]);
        }
    }
    for f in s.items.iter().map(|i| id(i.form)) {
        if let Some(eaten) = sounds.of(f).into_iter().find(|a| a.0 == Act::Used) {
            out.add("eaten, taken in", f, Cue::Used, Some(eaten.1), &[Where::Everywhere]);
        }
    }
    for (base, rooms) in &stands {
        let Some(thing) = there.thing(*base) else { continue };
        let (opens, closes, used) = match &thing.kind {
            b"DOOR" => ("doors opened", "doors closed", ""),
            b"CONT" => ("containers opened", "containers closed", ""),
            b"ACTI" | b"TACT" | b"TERM" | b"FURN" => ("", "", "other things used"),
            _ => continue,
        };
        let at: Vec<Where> = if leads.contains(base) { vec![Where::Everywhere] } else { rooms.iter().map(|r| Where::Room(*r)).collect() };
        let own = sounds.of(*base);
        let of = |act: Act| own.iter().find(|a| a.0 == act).map(|a| a.1);
        // What the door's movement names comes on top; often it is all there is.
        let moves = thing.model.as_deref().filter(|_| &thing.kind == b"DOOR").map_or([vec![], vec![]], |m| sounds.door(m));
        for (what, cue, act, words) in [(opens, Cue::Opens, Act::Opens, &moves[0]), (closes, Cue::Closes, Act::Closes, &moves[1])] {
            if what.is_empty() {
                continue;
            }
            out.add(what, *base, cue, of(act), &at);
            words.iter().filter(|w| Some(w.1) != of(act)).for_each(|w| out.later(what, *base, cue, Some(w.1), w.0, &at));
        }
        if !used.is_empty() {
            out.add(used, *base, Cue::Used, of(Act::Used), &at);
        }
    }

    for (w, weapon) in s.weapons.iter().map(|w| (id(w.item), w)) {
        let own = sounds.of(w);
        let of = |act: Act| own.iter().find(|a| a.0 == act).map(|a| a.1);
        let every = [Where::Everywhere];
        let flies = s.throws.iter().any(|t| t.item == weapon.item);
        let thrown = flies && weapon.kind >= 9;
        if shoots(weapon.kind) && !thrown {
            out.add("weapons fired", w, Cue::Fires, of(Act::Fires), &every);
            out.add("weapons fired by others", w, Cue::FiresThere, of(Act::FiresThere), &every);
            out.add("weapons without rounds", w, Cue::Empty, of(Act::Empty), &every);
            let reload = sounds.reload(tales, w);
            out.add("weapons loaded", w, Cue::Reloads, None, &every);
            for (t, sound) in reload.iter().flat_map(|r| &r.0) {
                let scale = weapon.reload / reload.as_ref().map_or(1.0, |r| r.1.max(0.1));
                out.later("weapons loaded", w, Cue::Reloads, Some(*sound), t * scale, &every);
            }
        } else {
            let swing = sounds.swing(tales, w).first().map(|m| m.1);
            out.add("blows", w, Cue::Attacks, swing.or(of(Act::Fires)), &every);
        }
        if flies {
            out.add("what bursts", w, Cue::Bursts, sounds.bursts(tales, w), &every);
        }
        out.add("weapons drawn", w, Cue::Drawn, of(Act::Drawn), &every);
        out.add("weapons put away", w, Cue::PutAway, of(Act::PutAway), &every);
        let hits = sounds.hits(w);
        (0..SURFACES.len()).for_each(|s| out.add("what weapons hit", w, Cue::Hits(s as u8), hits[usize::from(SURFACES[s].1)], &every));
    }

    out.made_of(MY_BODY, material(Some(6)));
    for (i, look) in made.bodies.iter().enumerate() {
        let body = BODY | i as u32;
        let Ok(who) = people.placed(look.base, look.placed) else { continue };
        out.made_of(body, sounds.body(look.base));
        if !who.is_creature() {
            continue; // people are heard by their lines
        }
        let rooms: BTreeSet<usize> = made.comes.iter().filter(|c| usize::from(c.1) == i).filter_map(|c| room_of(c.0)).collect();
        let at: Vec<Where> = rooms.into_iter().map(Where::Room).collect();
        let voice = sounds.voice(people, look.base, look.placed, &tales.game.moves(&who));
        let kinds = [("creatures: steps", 0), ("creatures: by themselves", 1), ("creatures: notice", 2), ("creatures: attack", 3), ("creatures: hurt", 4), ("creatures: die", 5)];
        for (what, k) in kinds {
            out.add(what, body, Cue::Idles, None, &[]);
            for (act, sound, chance) in &voice {
                let (cue, n) = match act {
                    Act::Foot(f) => (Cue::Foot(*f), 0),
                    Act::Idles => (Cue::Idles, 1),
                    Act::Notices => (Cue::Notices, 2),
                    Act::Attacks => (Cue::Attacks, 3),
                    Act::Hurt => (Cue::Hurt, 4),
                    Act::Dies => (Cue::Dies, 5),
                    _ => continue,
                };
                if n == k {
                    out.chance(what, body, cue, *sound, *chance, &at);
                }
            }
        }
        let bites = sounds.bites(look.base);
        // Only people and creatures are bitten.
        for s in (0..SURFACES.len()).filter(|s| SURFACES[*s].0 == "Dirt") {
            out.add("creatures: what they hit", body, Cue::Hits(s as u8), bites[usize::from(SURFACES[s].1)], &at);
        }
    }

    // What things that are no part of their room are made of.
    let own: BTreeSet<u32> = made.own.iter().map(|o| id(s.placed[o.index].base)).collect();
    for base in own {
        let made = there.thing(base).and_then(|t| t.model).and_then(|m| tales.game.model(&m).ok()).and_then(|m| most_of(&m));
        out.names.extend(made.map(|surface| Name { form: base, cue: Cue::MadeOf, sound: u32::from(surface), chance: 100, after: 0, at: Where::Everywhere }));
    }
    for (i, name) in MENU.iter().enumerate() {
        out.add("menus", i as u32, Cue::Menu(i as u8), sounds.named(name), &[Where::Everywhere]);
    }
    for (i, name) in VATS.iter().enumerate() {
        let fallback = match i {
            2 => Some("UIVATSSelectTarget"),
            3 => Some("UIVATSInsufficientAP"),
            _ => None,
        };
        let sound = sounds.named(name).or_else(|| fallback.and_then(|f| sounds.named(f)));
        out.add("vats", i as u32, Cue::Vats(i as u8), sound, &[Where::Everywhere]);
    }
    for (i, (floor, _)) in SURFACES.iter().enumerate() {
        let steps = sounds.steps(floor);
        (0..2).for_each(|side| out.add("steps", i as u32, Cue::Step(side, i as u8), steps[usize::from(side)], &[Where::Everywhere]));
    }
    Named { names: out.names.into_iter().collect(), kinds: out.kinds }
}

/// The surface with the largest area.
fn most_of(m: &gamedata::Model) -> Option<u8> {
    let mut area = [0.0f32; 16];
    m.made_of().iter().for_each(|(t, code)| area[usize::from(surface(*code))] += crate::surfaces::area(t));
    (0..area.len()).filter(|i| area[*i] > 0.0).max_by(|a, b| area[*a].total_cmp(&area[*b])).map(|i| i as u8)
}

struct List {
    names: BTreeSet<Name>,
    kinds: Vec<Kind>,
}

impl List {
    fn count(&mut self, what: &'static str, form: u32, sound: Option<u32>) {
        let i = self.kinds.iter().position(|k| k.what == what).unwrap_or_else(|| {
            self.kinds.push(Kind { what, sounds: BTreeMap::new() });
            self.kinds.len() - 1
        });
        self.kinds[i].sounds.entry(form).or_default().extend(sound);
    }

    fn put(&mut self, what: &'static str, name: Option<Name>, form: u32, at: &[Where]) {
        self.count(what, form, name.map(|n| n.sound));
        // Menus, VATS cues and steps are nobody's.
        let form = if matches!(name.map(|n| n.cue), Some(Cue::Menu(_) | Cue::Vats(_) | Cue::Step(..))) { 0 } else { form };
        self.names.extend(name.into_iter().flat_map(|n| at.iter().map(move |at| Name { form, at: *at, ..n })));
    }

    fn add(&mut self, what: &'static str, form: u32, cue: Cue, sound: Option<u32>, at: &[Where]) {
        self.later(what, form, cue, sound, 0.0, at);
    }

    fn later(&mut self, what: &'static str, form: u32, cue: Cue, sound: Option<u32>, after: f32, at: &[Where]) {
        let name = sound.map(|sound| Name { form, cue, sound, chance: 100, after: (after * 1000.0).clamp(0.0, 60000.0) as u16, at: Where::Everywhere });
        self.put(what, name, form, at);
    }

    fn chance(&mut self, what: &'static str, form: u32, cue: Cue, sound: u32, chance: u8, at: &[Where]) {
        self.put(what, Some(Name { form, cue, sound, chance, after: 0, at: Where::Everywhere }), form, at);
    }

    fn made_of(&mut self, form: u32, material: u8) {
        let of = SURFACES.iter().position(|s| s.1 == material).unwrap_or(0);
        self.names.insert(Name { form, cue: Cue::MadeOf, sound: of as u32, chance: 100, after: 0, at: Where::Everywhere });
    }
}

/// Whether a weapon of this kind shoots; the others are heard when they are swung.
fn shoots(kind: u8) -> bool {
    (4..=9).contains(&kind)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 14.18: the engine asks for the sound of a blow (`Cue::ATTACKS`) with fists, short weapons and long ones, so these must have it. The numbers are the engine's.
    #[test]
    fn what_is_swung_is_not_taken_for_a_gun() {
        let file = include_str!("../../../../runtime/story/file.h");
        let list = file.split("enum WeaponKind : uint8_t {").nth(1).and_then(|s| s.split("};").next()).unwrap();
        let kinds: Vec<&str> = list.split(',').map(str::trim).filter(|k| !k.is_empty()).collect();
        let number = |name: &str| kinds.iter().position(|k| *k == name).unwrap() as u8;
        for swung in ["WEAPON_HANDS", "WEAPON_BLOW", "WEAPON_LONG_BLOW"] {
            assert!(!shoots(number(swung)), "{swung}");
        }
        for gun in ["WEAPON_PISTOL", "WEAPON_RIFLE", "WEAPON_REPEATER", "WEAPON_HEAVY", "WEAPON_LAUNCHER"] {
            assert!(shoots(number(gun)), "{gun}");
        }
    }
}
