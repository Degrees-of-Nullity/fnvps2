//! Finds out what belongs to a part of the game: from its places and quests on, everything that is named by what belongs to it.

use super::code::groups;
use super::{Scope, Tales};
use fnv_combat::CombatForms;
use fnv_game::cond::{Condition, Operand, RunOn};
use fnv_game::data::{GameData, InfoDef, PerkEffect};
use fnv_game::package::{LocationKind, PackageDef, PackageType, TargetKind};
use fnv_game::Game;
use fnv_script::unit::{RefSlot, ScriptUnit};
use fnv_script::vm::{ArgValue, Value};
use fnv_sim::forms::BaseData;
use fnv_sim::{FormId, FormStore, RefTable};
use fnv_world::WorldIndex;
use rand_chacha::rand_core::SeedableRng;
use rand_chacha::ChaCha8Rng;
use std::collections::{BTreeMap, BTreeSet};

/// One square of the land.
const SQUARE: f32 = 4096.0;

/// What somebody is, as far as it can never change: enough to know that a line is not for them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(super) struct Speaker {
    pub(super) placed: FormId,
    pub(super) base: FormId,
    pub(super) race: Option<FormId>,
    pub(super) voice: Option<FormId>,
    pub(super) female: bool,
}

pub(super) struct Gathered {
    /// Everything named, by number.
    pub(super) forms: BTreeSet<FormId>,
    /// Quests taken whole; of the others only their numbers.
    pub(super) quests: BTreeSet<FormId>,
    pub(super) lines: BTreeSet<FormId>,
    /// What stands in the places asked for and has a part in the story.
    pub(super) here: BTreeSet<FormId>,
    pub(super) speakers: Vec<Speaker>,
    /// Chests with the goods of who stands there, wherever those are.
    pub(super) goods: BTreeSet<FormId>,
    /// Recipes of the places where one can make something.
    pub(super) recipes: BTreeSet<FormId>,
    /// The places asked for, with the rooms behind their doors.
    pub(super) cells: BTreeSet<FormId>,
    /// Where each of the placed things stands: a room, or a square of land.
    pub(super) place_of: BTreeMap<FormId, FormId>,
    /// The points of the ways that somebody walks along, and who.
    pub(super) points: BTreeMap<FormId, BTreeSet<FormId>>,
}

pub(super) struct Gatherer<'a, 'g> {
    pub(super) data: &'a GameData,
    pub(super) refs: &'a RefTable,
    pub(super) index: &'a WorldIndex,
    pub(super) scope: &'a Scope,
    pub(super) game: &'g Game<'a>,
    fight: &'a CombatForms,
    out: Gathered,
    queue: Vec<FormId>,
}

fn is_item(sig: &[u8; 4]) -> bool {
    matches!(sig, b"WEAP" | b"ARMO" | b"ALCH" | b"AMMO" | b"MISC" | b"KEYM" | b"BOOK" | b"NOTE" | b"IMOD" | b"CCRD" | b"CHIP" | b"CMNY" | b"LVLI")
}

/// The room or square of land that a place belongs to. Outdoors what is needed from anywhere is kept in one cell for the whole world.
pub(super) fn place_of(index: &WorldIndex, cell: FormId, at: [f32; 3]) -> FormId {
    let Some(c) = index.cells.get(&cell.0) else { return cell };
    let Some(world) = c.world.and_then(|w| index.worldspaces.get(&w)) else { return cell };
    if world.persistent_cell != Some(cell.0) {
        return cell;
    }
    let square = ((at[0] / SQUARE).floor() as i32, (at[1] / SQUARE).floor() as i32);
    world.grid.get(&square).map_or(cell, |&c| FormId(c))
}

impl<'a, 'g> Gatherer<'a, 'g> {
    pub(super) fn new(source: &'a Tales, scope: &'a Scope, game: &'g Game<'a>) -> Self {
        let out = Gathered {
            forms: BTreeSet::new(),
            quests: BTreeSet::new(),
            lines: BTreeSet::new(),
            here: BTreeSet::new(),
            speakers: Vec::new(),
            goods: BTreeSet::new(),
            recipes: BTreeSet::new(),
            cells: BTreeSet::new(),
            place_of: BTreeMap::new(),
            points: BTreeMap::new(),
        };
        Gatherer { data: &source.data, refs: &source.refs, index: &source.places.index, scope, game, fight: &source.fight, out, queue: Vec::new() }
    }

    fn name(&mut self, f: FormId) {
        if f.0 != 0 && self.out.forms.insert(f) {
            self.queue.push(f);
        }
    }
    fn names(&mut self, all: impl IntoIterator<Item = FormId>) {
        all.into_iter().for_each(|f| self.name(f));
    }
    fn unit(&mut self, u: &ScriptUnit) {
        for r in &u.refs {
            if let RefSlot::Form(f) = r {
                self.name(FormId(*f));
            }
        }
    }
    fn unit_by_id(&mut self, u: Option<usize>) {
        if let Some(u) = u {
            let data = self.data;
            self.unit(&data.unit(u).unit);
        }
    }
    fn conditions(&mut self, all: &[Condition]) {
        for c in all {
            for p in &c.params {
                if let ArgValue::Value(Value::Ref(f)) = p {
                    self.name(FormId(*f));
                }
            }
            if let RunOn::Reference(Some(f)) = c.run_on {
                self.name(FormId(f));
            }
            if let Operand::Global(Some(g)) = c.rhs {
                self.name(FormId(g));
            }
        }
    }

    /// Everybody and everything there that can have something.
    pub(super) fn holders(mut self) -> Vec<FormId> {
        self.here();
        self.out.here.union(&self.out.goods).copied().collect()
    }

    /// `held`: what those have.
    pub(super) fn run(mut self, held: BTreeSet<FormId>) -> Gathered {
        self.here();
        self.names(held);
        self.quests();
        self.lines();
        while let Some(f) = self.queue.pop() {
            self.look_at(f);
        }
        self.out
    }

    /// What stands in the places asked for.
    fn here(&mut self) {
        let mut cells: BTreeSet<FormId> = self.scope.rooms.iter().map(|&r| FormId(r)).collect();
        for (world, x, y) in &self.scope.land {
            let Some(w) = self.index.world_by_name(world) else { continue };
            cells.extend(w.grid.iter().filter(|((gx, gy), _)| (x[0]..=x[1]).contains(gx) && (y[0]..=y[1]).contains(gy)).map(|(_, &c)| FormId(c)));
        }
        let refs = self.refs;
        // Then the rooms behind the doors there, and those behind their doors.
        loop {
            let place = |f: &FormId| refs.refs.get(f).and_then(|p| Some(place_of(self.index, p.cell?, p.pos)));
            let behind: Vec<FormId> = refs
                .refs
                .iter()
                .filter(|(f, p)| p.teleport.is_some() && place(f).is_some_and(|c| cells.contains(&c)))
                .filter_map(|(_, p)| place(&p.teleport.as_ref()?.door))
                .filter(|c| !cells.contains(c) && self.index.cells.get(&c.0).is_some_and(|c| c.world.is_none()))
                .collect();
            if behind.is_empty() {
                break;
            }
            cells.extend(behind);
        }
        for p in refs.refs.values() {
            let Some(cell) = p.cell else { continue };
            let place = place_of(self.index, cell, p.pos);
            self.out.place_of.insert(p.id, place);
            if !cells.contains(&place) {
                continue;
            }
            let sig = self.data.sig(p.base).unwrap_or(*b"    ");
            let matters = matches!(&p.sig, b"ACHR" | b"ACRE")
                || is_item(&sig)
                || matches!(&sig, b"CONT" | b"TERM" | b"FURN" | b"TACT" | b"DOOR")
                || self.data.script_of_base(p.base).is_some()
                || p.teleport.is_some()
                || p.enable_parent.is_some()
                || p.map_marker.is_some()
                || p.flags & OFF != 0;
            if matters {
                self.out.here.insert(p.id);
            }
            if matches!(&p.sig, b"ACHR" | b"ACRE") {
                self.out.goods.extend(p.merchant_container);
                let traits = self.game.template_source(p.base, p.id, |d| d.template_traits).map(|t| t.1);
                self.out.speakers.push(Speaker {
                    placed: p.id,
                    base: p.base,
                    race: self.game.actor_race(p.id),
                    voice: traits.and_then(|t| t.voice),
                    female: self.game.actor_female(p.id),
                });
            }
        }
        self.names(cells.iter().copied());
        self.out.cells = cells;
        let here: Vec<FormId> = self.out.here.iter().copied().collect();
        self.names(here);
        let goods = self.out.goods.clone();
        self.names(goods);
        self.name(FormId::PLAYER_REF);
        self.names([super::make::FISTS, super::make::PIN]);
    }

    fn quests(&mut self) {
        let named: Vec<FormId> = self.scope.quests.iter().filter_map(|n| self.data.by_edid(n)).filter(|q| self.data.is_quest(*q)).collect();
        self.out.quests.extend(&named);
        // Those in which somebody who stands here is meant by name.
        let bases: BTreeSet<FormId> = self.out.speakers.iter().map(|s| s.base).collect();
        for d in self.data.infos.values() {
            let Some(q) = d.quest else { continue };
            let meant = d.speaker.is_some_and(|s| bases.contains(&s))
                || d.conditions.iter().any(|c| c.run_on == RunOn::Subject && self.function(c) == "GetIsID" && form(c).is_some_and(|f| bases.contains(&f)) && wants(c) == Some(true));
            if meant || self.scope.voices && self.out.speakers.iter().any(|s| self.could_say(d, s)) {
                self.out.quests.insert(q);
            }
        }
        // A trait can be more than numbers: then a quest that runs from the beginning asks for it and does the rest.
        let trait_of = |f: u32| self.data.perks.get(&FormId(f)).is_some_and(|p| p.is_trait && p.playable && !p.hidden);
        for (q, d) in self.data.quests.iter().filter(|(_, d)| d.start_enabled()) {
            let Some(u) = d.script.and_then(|s| self.data.enabled_script(s)) else { continue };
            if u.unit.refs.iter().any(|r| matches!(r, RefSlot::Form(f) if trait_of(*f))) {
                self.out.quests.insert(*q);
            }
        }
        // Of a perk that is a stage of a quest, that quest.
        for e in self.data.perks.values().filter(|p| super::odds::offered(p)).flat_map(|p| &p.entries) {
            if let PerkEffect::QuestStage { quest, .. } = e.effect {
                self.out.quests.insert(quest);
            }
        }
        let quests: Vec<FormId> = self.out.quests.iter().copied().collect();
        self.names(quests);
    }

    fn lines(&mut self) {
        for (f, d) in &self.data.infos {
            if d.quest.is_some_and(|q| self.out.quests.contains(&q)) && self.out.speakers.iter().any(|s| self.could_say(d, s)) {
                self.out.lines.insert(*f);
            }
        }
        let lines: Vec<FormId> = self.out.lines.iter().copied().collect();
        self.names(lines);
    }

    fn function(&self, c: &Condition) -> &str {
        self.data.table.get(c.opcode()).map_or("", |f| f.name.as_str())
    }

    /// Whether a condition can hold for somebody; `None`: that depends on how the game goes.
    fn holds(&self, c: &Condition, s: &Speaker) -> Option<bool> {
        if c.run_on != RunOn::Subject {
            return None;
        }
        let f = form(c);
        let among = |list: FormId, what: Option<FormId>| self.data.form_lists.get(&list).is_some_and(|l| what.is_some_and(|w| l.contains(&w)));
        let is = match self.function(c) {
            "GetIsID" => f == Some(s.base),
            "GetIsReference" => f == Some(s.placed),
            "GetIsVoiceType" => f.is_some() && (f == s.voice || among(f?, s.voice)),
            "GetIsRace" => f == s.race,
            "IsInList" => among(f?, Some(s.base)),
            "GetIsSex" => match c.params.first() {
                Some(ArgValue::Enum(x)) => (*x == 1) == s.female,
                _ => return None,
            },
            _ => return None,
        };
        let Operand::Value(x) = c.rhs else { return None };
        Some(c.cmp.test(f64::from(u8::from(is)), x))
    }
    fn could(&self, all: &[Condition], s: &Speaker) -> bool {
        groups(all).iter().all(|g| g.iter().any(|c| self.holds(c, s) != Some(false)))
    }
    pub(super) fn could_say(&self, d: &InfoDef, s: &Speaker) -> bool {
        d.speaker.is_none_or(|b| b == s.base) && self.could(&d.conditions, s) && d.quest.and_then(|q| self.data.quests.get(&q)).is_some_and(|q| self.could(&q.conditions, s))
    }

    fn look_at(&mut self, f: FormId) {
        let data = self.data;
        if let Some(p) = self.refs.refs.get(&f) {
            let here = self.out.here.contains(&f) || f == FormId::PLAYER_REF;
            self.name(p.base);
            if let Some(&place) = self.out.place_of.get(&f) {
                self.name(place);
            }
            if let Some(e) = &p.enable_parent {
                self.name(e.reference);
            }
            // What is only mentioned from afar has a place and a state, but does nothing.
            if !here {
                return;
            }
            self.names(p.linked);
            self.names(self.game.world.lock_of(f).and_then(|l| l.key));
            if let Some(t) = &p.teleport {
                self.name(t.door);
            }
            if let Some(u) = data.script_of_base(p.base).and_then(|s| data.enabled_script(s)) {
                self.unit(&u.unit);
            }
            if matches!(&p.sig, b"ACHR" | b"ACRE") {
                self.names(self.game.package_list(f));
                self.ways(f, p.linked);
                self.names(factions(self.game, p.base, f).into_iter().map(|x| x.0));
                let traits = self.game.template_source(p.base, f, |d| d.template_traits).map(|t| t.1);
                self.names(traits.and_then(|t| t.voice));
                self.names(self.game.actor_race(f));
            }
            return;
        }
        if let Some(q) = data.quests.get(&f) {
            if !self.out.quests.contains(&f) {
                // One that only keeps numbers for things here, set by its own stages: how hard a trap is.
                let mut results = q.stages.values().flatten().filter_map(|e| e.unit).peekable();
                let own = |u| data.unit(u).unit.refs.iter().all(|r| !matches!(r, RefSlot::Form(n) if *n != f.0));
                if results.peek().is_none() || !results.all(own) {
                    return;
                }
                self.out.quests.insert(f);
            }
            if let Some(u) = q.script.and_then(|s| data.enabled_script(s)) {
                self.unit(&u.unit);
            }
            self.conditions(&q.conditions);
            for e in q.stages.values().flatten() {
                self.conditions(&e.conditions);
                self.unit_by_id(e.unit);
            }
            for t in q.objectives.values().flat_map(|o| &o.targets) {
                self.names(t.target);
                self.conditions(&t.conditions);
            }
            return;
        }
        if let Some(d) = data.infos.get(&f) {
            if !self.out.lines.contains(&f) {
                return;
            }
            self.names(d.topic);
            self.names(d.choices.iter().chain(&d.add_topics).chain(&d.link_from).copied());
            self.conditions(&d.conditions);
            self.unit_by_id(d.begin);
            self.unit_by_id(d.end);
            return;
        }
        if let Some(p) = data.package_defs.get(&f) {
            self.package(p);
            for u in data.packages.get(&f).into_iter().flatten() {
                self.unit_by_id(*u);
            }
            return;
        }
        if let Some(m) = data.messages.get(&f) {
            m.button_conditions.iter().for_each(|c| self.conditions(c));
            return;
        }
        if let Some(t) = data.terminals.get(&f) {
            for i in &t.items {
                self.conditions(&i.conditions);
                self.unit_by_id(i.unit);
            }
            return;
        }
        if data.sig(f) == Some(*b"RCCT") {
            for r in data.recipes.values().filter(|r| r.listed_under(f)) {
                // One that asks for what is no item, or for none of it, could not be made as it says.
                let whole = |all: &[(FormId, i32)]| all.iter().all(|(i, n)| (1..=1000).contains(n) && data.sig(*i).is_some_and(|s| is_item(&s) && s != *b"LVLI" && s != *b"NOTE"));
                if r.outputs.is_empty() || !whole(&r.ingredients) || !whole(&r.outputs) || !self.out.recipes.insert(r.form) {
                    continue;
                }
                self.names(r.ingredients.iter().chain(&r.outputs).map(|x| x.0));
                self.conditions(&r.conditions);
            }
            return;
        }
        if let Some(l) = data.form_lists.get(&f) {
            // What is in a list matters only when it is part of the story anyway, or an item that is given with it.
            let items: Vec<FormId> = l.iter().copied().filter(|i| data.sig(*i).is_some_and(|s| is_item(&s))).collect();
            if items.len() <= 40 {
                self.names(items);
            }
        }
        // The rounds that fit a weapon, or the list of them.
        self.names(self.fight.weapon(f).and_then(|w| w.ammo));
        self.names(pick(self.game.world.forms, f).into_iter().map(|x| x.0));
        if data.sig(f).is_some_and(|s| is_item(&s)) {
            if let Some(u) = data.script_of_base(f).and_then(|s| data.enabled_script(s)) {
                self.unit(&u.unit);
            }
        }
    }

    /// Every point of the ways that somebody walks along, with what its script names: a point leads to the one it is linked to.
    fn ways(&mut self, who: FormId, linked: Option<FormId>) {
        for k in self.game.package_list(who) {
            let Some(d) = self.data.package_defs.get(&k).filter(|d| d.ty == PackageType::Patrol) else { continue };
            let mut next = match d.location.map(|l| l.kind) {
                Some(LocationKind::NearReference(f)) => f,
                Some(LocationKind::NearLinked) => linked,
                _ => None,
            };
            while let Some(f) = next.filter(|f| f.0 != 0) {
                if !self.out.points.entry(f).or_default().insert(who) {
                    break;
                }
                self.name(f);
                self.unit_by_id(self.data.patrol_scripts.get(&f).copied());
                next = self.refs.refs.get(&f).and_then(|p| p.linked);
            }
        }
    }

    fn package(&mut self, p: &PackageDef) {
        self.conditions(&p.conditions);
        for l in p.location.iter().chain(&p.location2) {
            if let LocationKind::NearReference(f) | LocationKind::InCell(f) | LocationKind::ObjectId(f) = l.kind {
                self.names(f);
            }
        }
        for t in p.target.iter().chain(&p.target2) {
            if let TargetKind::Reference(f) | TargetKind::ObjectId(f) = t.kind {
                self.names(f);
            }
        }
        self.names(p.dialogue.as_ref().and_then(|d| d.topic));
        self.names(p.events.iter().flat_map(|e| [e.idle, e.topic]).flatten());
    }
}

/// What a list by level gives the first time, for good: nothing for anything else.
pub(super) fn pick(forms: &FormStore, list: FormId) -> Vec<(FormId, i32)> {
    let mut out = Vec::new();
    let known = forms.get(list).is_some_and(|b| matches!(b.data, BaseData::LeveledItem(_)));
    // Some give nothing now and then: then the next throw counts.
    for seed in 0..8 {
        let mut chance = ChaCha8Rng::seed_from_u64(u64::from(list.0) << 3 | seed);
        if !known || !out.is_empty() || fnv_sim::leveled::resolve(forms, list, 1, 1, &mut chance, &mut out).is_err() {
            break;
        }
    }
    out.into_iter().map(|e| (e.item, e.count.clamp(1, 100))).collect()
}

/// Whom somebody belongs to, with the rank.
pub(super) fn factions(game: &Game, base: FormId, placed: FormId) -> Vec<(FormId, i8)> {
    game.template_source(base, placed, |d| d.template_factions).map(|t| t.1.factions.clone()).unwrap_or_default()
}

/// Record flag of a placed thing that is not there from the beginning.
pub(super) const OFF: u32 = 0x800;

fn form(c: &Condition) -> Option<FormId> {
    match c.params.first() {
        Some(ArgValue::Value(Value::Ref(f))) => Some(FormId(*f)),
        _ => None,
    }
}
/// Whether a yes or no function is wanted to say yes.
fn wants(c: &Condition) -> Option<bool> {
    match c.rhs {
        Operand::Value(x) => match (c.cmp.test(1.0, x), c.cmp.test(0.0, x)) {
            (true, false) => Some(true),
            (false, true) => Some(false),
            _ => None,
        },
        Operand::Global(_) => None,
    }
}
/// Whether a line or a quest itself says who speaks.
pub(super) fn names_speaker(data: &GameData, all: &[Condition]) -> bool {
    let named = |c: &Condition| {
        let name = data.table.get(c.opcode()).map_or("", |f| f.name.as_str());
        c.run_on == RunOn::Subject && matches!(name, "GetIsID" | "GetIsReference") && wants(c) == Some(true)
    };
    groups(all).iter().any(|g| g.iter().all(named))
}
