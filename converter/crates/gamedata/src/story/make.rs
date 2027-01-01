//! Fills a story file with what [`super::gather`] found.

use super::{aids, arms, odds};
use super::code::Compiler;
use super::gather::{factions, names_speaker, pick, place_of, Gathered, Gatherer, Speaker, OFF};
use super::{Arm, Look, Made, Own, Report, Scope, Tales};
use crate::{sight, to_quat, Recording, Transform};
use fnv_game::cond::{Cmp, Condition, Operand, RunOn};
use fnv_game::data::{terminal_flag, ActorDef, GameData, PerkEffect, TerminalDef};
use fnv_game::package::{LocationKind, PackageDef, PackageType, TargetKind};
use fnv_game::voice::VoiceLengths;
use fnv_game::{Game, GameConfig};
use fnv_script::ir::Arg;
use fnv_script::unit::{RefSlot, ScriptKind};
use fnv_script::vm::ArgValue;
use fnv_sim::forms::{BaseData, ItemKind};
use fnv_sim::{FormId, SimConfig, World};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::error::Error;
use story::*;

const PLAYER: FormId = FormId::PLAYER_REF;
const CAPS: FormId = FormId(0xf);
/// A plain sack of the town's store, in the size of a hand bag: what the player puts down looks like it.
const SACK: (FormId, f32) = (FormId(0x15f31c), 0.5);
/// The weapon of who has none.
pub(super) const FISTS: FormId = FormId(0x1f4);
/// What locks are picked with.
pub(super) const PIN: FormId = FormId(0xa);
/// Topics of what is said when somebody is hit, dies, or starts to fight.
const CRIES: [&str; 3] = ["Hit", "Death", "StartCombat"];
/// Actor values of the attributes and of the skills.
const SPECIAL: std::ops::Range<u16> = 5..12;
const SKILLS: std::ops::Range<u16> = 32..46;
/// The skill that the game no longer uses.
const NOBODYS: u16 = 33;

/// `PLACED_SILENT` of runtime/story/file.h.
const SILENT: u16 = 128;
/// The event of a script when somebody uses what it is on.
const ACTIVATED: u16 = 2;

struct Maker<'a> {
    source: &'a Tales<'a>,
    data: &'a GameData,
    scope: &'a Scope,
    g: Gathered,
    game: Game<'a>,
    s: Story,
    c: Compiler<'a>,
    /// Scripts by the unit that has their code, and whether anything runs in them.
    scripts: BTreeMap<usize, u16>,
    runs: BTreeSet<usize>,
    names: HashMap<(u32, String), u32>,
    looks: Vec<Look>,
    look_of: HashMap<String, u16>,
    /// Who is placed, and with which look.
    body_of: BTreeMap<FormId, u16>,
    clips: Vec<Recording>,
    /// Those placed who may once have a line to begin a talk with.
    talkers: BTreeSet<FormId>,
    /// Least and greatest corner of each model, if there is anything to see.
    bounds: HashMap<String, Option<[[f32; 3]; 2]>>,
    /// By skeleton.
    beats: HashMap<String, (f32, f32)>,
}

pub(super) fn make(source: &Tales, scope: &Scope) -> Result<Made, Box<dyn Error>> {
    let world = World::new(&source.people.forms, &source.refs, SimConfig::default());
    let mut game = Game::new(&source.data, world, GameConfig::default());
    let holders = Gatherer::new(source, scope, &game).holders();
    let held = holders.into_iter().flat_map(|f| has(&mut game, f)).map(|h| h.0).collect();
    let g = Gatherer::new(source, scope, &game).run(held);
    let c = Compiler { data: &source.data, forms: &source.people.forms, variables: HashMap::new(), globals: HashMap::new(), whole: Default::default(), unknown: BTreeMap::new(), at: String::new(), ignored: BTreeMap::new(), unread: 0, deeds: Default::default() };
    let mut m =
        Maker { source, data: &source.data, scope, g, game, s: Story::new(), c, scripts: BTreeMap::new(), runs: BTreeSet::new(), names: HashMap::new(), looks: Vec::new(), look_of: HashMap::new(), body_of: BTreeMap::new(), clips: Vec::new(), talkers: BTreeSet::new(), bounds: HashMap::new(), beats: HashMap::new() };
    m.globals();
    m.small_things();
    m.scripts();
    m.quests();
    m.packages();
    m.talk();
    m.items();
    m.placed();
    m.messages();
    m.terminals();
    m.perks();
    m.fades();
    m.recipes();
    m.known()?;
    m.code_of_scripts();
    m.s.count_asked();
    let ((own, loose), arms) = (m.own_models(), m.arms());
    let sack = source.places.thing(SACK.0.0).and_then(|t| Some((t.model?, SACK.1)));
    let comes = m.comes();
    let bodies = m.number_bodies(&comes);
    let comes = comes.into_iter().filter_map(|(p, look)| Some((p.0, bodies.iter().position(|l| *l == m.looks[look as usize])? as u16))).collect();
    m.s.fits()?;
    let (mut rooms, land): (Vec<u32>, Vec<u32>) = m.g.cells.iter().map(|c| c.0).partition(|c| source.places.index.cells.get(c).is_some_and(|c| c.is_interior()));
    rooms.sort_by_key(|r| (*r != scope.start_room, *r));
    let quests = m.g.quests.iter().map(|q| source.data.name(*q)).collect();
    let does = |q: &FormId| source.data.quests.get(q).is_some_and(|d| d.stages.values().flatten().any(|e| e.unit.is_some()));
    let mute = m.c.deeds.led.iter().map(|&q| FormId(q)).filter(|q| !m.g.quests.contains(q) && does(q)).map(|q| source.data.name(q)).collect();
    let report = Report { unknown: m.c.unknown, ignored: m.c.ignored, unread: m.c.unread, quests, mute, moved_unnamed: m.c.deeds.unnamed };
    Ok(Made { story: m.s, report, variables: m.names, rooms, land, bodies, comes, clips: m.clips, own, loose, arms, sack })
}

/// What somebody or something has, lists by level resolved.
fn has(game: &mut Game, f: FormId) -> Vec<(FormId, u16)> {
    let Ok(state) = game.world.get(f) else { return Vec::new() };
    state.inventory.iter().flat_map(|i| i.iter()).filter(|e| e.1 > 0).map(|(f, n)| (f, n.min(0xffff) as u16)).collect()
}

/// A kind of goods as one of `story::SoldAs`, of the flags of `fnv_game::services`.
fn sold_as(services: u32) -> u16 {
    use fnv_game::services::*;
    [WEAPONS, ARMOR, ALCOHOL, BOOKS, FOOD, CHEMS, STIMPAKS, MISC].iter().enumerate().filter(|(_, s)| services & **s != 0).map(|(i, _)| 1 << i).sum()
}

/// The places on the body that what is worn covers, for `Item::slots`: the twenty of the source, each its own, and nothing above them.
pub(super) fn places(slots: u32) -> u32 {
    slots & story::EVERY_PLACE
}
fn cut<T: TryFrom<i64> + Copy>(x: f64, most: i64) -> T {
    T::try_from((x.round() as i64).clamp(0, most)).ok().expect("within its type")
}

impl<'a> Maker<'a> {
    fn of(&self, sig: &[u8; 4]) -> Vec<FormId> {
        self.g.forms.iter().copied().filter(|f| self.data.sig(*f).as_ref() == Some(sig) && !self.source.refs.refs.contains_key(f)).collect()
    }
    fn form(&mut self, f: FormId) -> Form {
        self.s.form(f.0)
    }
    fn known_or_none(&self, f: Option<FormId>) -> Form {
        f.and_then(|f| self.s.known_form(f.0)).unwrap_or(0)
    }
    fn text(&mut self, t: Option<&str>) -> Text {
        self.s.text(t.unwrap_or(""))
    }
    fn full_name(&mut self, f: FormId) -> Text {
        let data = self.data;
        self.text(data.full_names.get(&f).map(String::as_str))
    }
    fn conditions(&mut self, all: &[Condition]) -> Code {
        self.c.at = "a condition".into();
        self.c.conditions(&mut self.s, all)
    }
    /// The code of a result script, which has nothing around it.
    fn result(&mut self, unit: Option<usize>) -> Code {
        let Some(u) = unit else { return 0 };
        let u = self.data.unit(u);
        self.c.statements(&mut self.s, &u.program.top, &u.unit, true)
    }

    fn globals(&mut self) {
        let mut all: BTreeSet<FormId> = self.of(b"GLOB").into_iter().collect();
        all.extend(["GameHour", "GameDaysPassed", "TimeScale"].iter().filter_map(|n| self.data.by_edid(n)));
        for g in all {
            let i = self.s.globals.len();
            self.s.globals.push(self.source.people.forms.globals.get(&g).copied().unwrap_or(0.0));
            self.s.define(g.0, Kind::Global, i);
            self.c.globals.insert(g.0, i as i32);
            if self.source.whole.contains(&g) {
                self.c.whole.insert(i as i32);
            }
        }
    }

    /// What is nothing but its number, or a list, or a place.
    fn small_things(&mut self) {
        for (sig, kind) in [(b"FACT", Kind::Faction), (b"SOUN", Kind::Sound), (b"IDLE", Kind::Idle), (b"WRLD", Kind::World)] {
            for f in self.of(sig) {
                self.s.define(f.0, kind, if kind == Kind::Sound { NO_BODY as usize } else { 0 });
            }
        }
        for f in self.of(b"REPU") {
            self.s.define(f.0, Kind::Reputation, cut::<u16>(f64::from(self.data.reputations.get(&f).copied().unwrap_or(0.0)), 3000).into());
        }
        for f in self.of(b"REGN") {
            let Some(r) = self.data.regions.get(&f) else { continue };
            let world = r.world.map_or(0, |w| self.s.define(w.0, Kind::World, 0));
            self.s.region(f.0, world, &r.areas);
        }
        for f in self.of(b"NOTE") {
            let note = self.data.notes.get(&f);
            // The name, and below it what is written. Of a picture or a recording there is only the name.
            let words = [note.and_then(|n| n.name.as_deref()), note.and_then(|n| n.text.as_deref())].into_iter().flatten().collect::<Vec<_>>().join("\n");
            let text = self.s.text(&words);
            self.s.define(f.0, Kind::Note, text as usize);
        }
        let races: BTreeSet<FormId> = self.of(b"RACE").into_iter().chain(self.source.races.iter().copied()).collect();
        for f in races {
            let name = self.full_name(f);
            let r = self.s.define(f.0, Kind::Race, name as usize);
            self.s.forms[r as usize].flags = u8::from(self.source.races.contains(&f));
        }
        for f in self.of(b"VTYP") {
            let v = self.s.define(f.0, Kind::Voice, 0);
            if self.data.voices_without_default.contains(&f) {
                self.s.forms[v as usize].flags = 1;
            }
        }
        for f in self.of(b"FLST") {
            let all: Vec<Form> = self.data.form_lists.get(&f).into_iter().flatten().map(|&i| self.s.form(i.0)).collect();
            let (first, count) = self.s.links(all);
            self.s.lists.push(ListEntry { first, count: count as u16 });
            self.s.define(f.0, Kind::List, self.s.lists.len() - 1);
        }
        // A list by level: what comes out of it the first time, for good.
        for f in self.of(b"LVLI") {
            let all: Vec<Form> = pick(&self.source.people.forms, f).into_iter().flat_map(|(i, n)| std::iter::repeat_n(self.s.form(i.0), n as usize)).collect();
            let (first, count) = self.s.links(all);
            self.s.lists.push(ListEntry { first, count: count as u16 });
            self.s.define(f.0, Kind::List, self.s.lists.len() - 1);
        }
        let mut places: BTreeSet<FormId> = self.of(b"CELL").into_iter().collect();
        places.extend(self.g.place_of.iter().filter(|(f, _)| self.g.forms.contains(f)).map(|(_, &p)| p));
        for f in places {
            let cell = self.source.places.index.cells.get(&f.0);
            let name = self.text(cell.and_then(|c| c.name.as_deref()));
            let world = cell.and_then(|c| c.world).map_or(0, |w| self.s.define(w, Kind::World, 0));
            let (x, y) = cell.and_then(|c| c.grid).unwrap_or((0, 0));
            let form = self.s.define(f.0, Kind::Place, self.s.places.len());
            self.s.places.push(Place { form, name, world, x: x.clamp(-128, 127) as i8, y: y.clamp(-128, 127) as i8, room: NO_ROOM, zero: 0 });
        }
    }

    fn script_of(&self, f: FormId) -> Option<usize> {
        let script = match self.data.quests.get(&f) {
            Some(q) => q.script,
            None => {
                // A point on somebody's way has what is done there instead.
                if let Some(u) = self.data.patrol_scripts.get(&f).filter(|_| self.g.points.contains_key(&f)) {
                    return Some(*u);
                }
                self.data.script_of_base(self.source.refs.refs.get(&f).map_or(f, |p| p.base))
            }
        }?;
        self.data.enabled_script(script)?;
        self.data.scripts.get(&script).copied()
    }

    /// Who has a script gets its variables: quests by their number, then what is placed, then what is carried.
    fn scripts(&mut self) {
        let quests = self.of(b"QUST");
        let placed: Vec<FormId> = self.g.forms.iter().copied().filter(|f| self.source.refs.refs.contains_key(f)).collect();
        let items = self.g.forms.iter().copied().filter(|f| self.data.sig(*f).is_some_and(|s| ItemKind::from_sig(&s).is_some())).collect::<Vec<_>>();
        for f in quests.into_iter().chain(placed).chain(items) {
            let Some(unit) = self.script_of(f) else { continue };
            let u = &self.data.unit(unit).unit;
            let script = *self.scripts.entry(unit).or_insert_with(|| {
                let kind = match u.kind {
                    ScriptKind::Quest => 1,
                    ScriptKind::Effect => 2,
                    _ => 0,
                };
                self.s.scripts.push(Script { variables: u.variables.iter().map(|v| v.index as u16).max().unwrap_or(0), kind, ..Default::default() });
                (self.s.scripts.len() - 1) as u16
            });
            // A quest, or something in another place, that is only mentioned keeps numbers and does nothing.
            if self.g.quests.contains(&f) || self.g.here.contains(&f) || self.g.points.contains_key(&f) || !(self.data.quests.contains_key(&f) || self.source.refs.refs.contains_key(&f)) {
                self.runs.insert(unit);
            }
            let owner = self.s.form(f.0);
            let i = self.s.instance(script, owner);
            let first = self.s.instances[i as usize].first_variable;
            self.c.variables.insert(f.0, (first, self.s.scripts[script as usize].variables));
            for v in &u.variables {
                self.names.insert((f.0, v.name.to_ascii_lowercase()), first + v.index - 1);
            }
        }
    }
    fn instance_of(&self, f: FormId) -> u16 {
        let Some(owner) = self.s.known_form(f.0) else { return NO_INSTANCE };
        self.s.instances.iter().position(|i| i.owner == owner).map_or(NO_INSTANCE, |i| i as u16)
    }

    fn code_of_scripts(&mut self) {
        for (&unit, &script) in &self.scripts.clone() {
            self.s.scripts[script as usize].first_block = self.s.blocks.len() as u16;
            if !self.runs.contains(&unit) {
                continue;
            }
            let u = self.data.unit(unit);
            self.c.deeds.own = self.s.instances.iter().filter(|i| i.script == script).map(|i| self.s.forms[i.owner as usize].id).collect();
            if !u.program.top.is_empty() {
                // Runs for whoever comes to the point that has it.
                let points = self.s.instances.iter().filter(|i| i.script == script).filter_map(|i| self.g.points.get(&FormId(self.s.forms[i.owner as usize].id)));
                self.c.deeds.own = points.flatten().map(|who| who.0).collect();
                let code = self.c.statements(&mut self.s, &u.program.top, &u.unit, false);
                self.s.blocks.push(Block { event: Event::OnPackageDone as u16, filter: 0, code });
                self.s.scripts[script as usize].blocks += 1;
            }
            for b in &u.program.blocks {
                let Some(event) = event(b.event) else {
                    self.c.unknown.entry(format!("event 0x{:02X}", b.event)).or_default().push(u.unit.owner.label());
                    continue;
                };
                let filter = match b.params.as_ref().and_then(|p| p.first()) {
                    Some(Arg::Ref(r)) => match u.unit.slot(*r) {
                        Some(RefSlot::Form(f)) => self.s.form(f),
                        _ => 0,
                    },
                    Some(Arg::Int(n) | Arg::Int32(n)) => *n as u16,
                    Some(Arg::Enum(n)) => *n,
                    _ => 0,
                };
                let code = self.c.statements(&mut self.s, &b.body, &u.unit, false);
                if code != 0 {
                    self.s.blocks.push(Block { event: event as u16, filter, code });
                    self.s.scripts[script as usize].blocks += 1;
                }
            }
        }
        self.c.deeds.own.clear();
    }

    fn quests(&mut self) {
        for f in self.of(b"QUST") {
            let d = &self.data.quests[&f];
            let whole = self.g.quests.contains(&f);
            let quest = self.s.quests.len();
            let form = self.s.define(f.0, Kind::Quest, quest);
            let name = self.text(d.name.as_deref());
            let first_stage = self.s.stages.len() as u16;
            for (&number, entries) in &d.stages {
                for (i, e) in entries.iter().enumerate() {
                    let (condition, result) = if whole { (self.conditions(&e.conditions), self.result(e.unit)) } else { (0, 0) };
                    let log = if whole { self.text(e.log.as_deref()) } else { 0 };
                    let flags = u16::from(e.flags & 3) | if i > 0 { 4 } else { 0 };
                    self.s.stages.push(Stage { number: number as u16, flags, condition, result, log, quest: quest as u16 });
                }
            }
            let first_goal = self.s.goals.len() as u16;
            for (&number, o) in &d.objectives {
                let text = self.text(o.text.as_deref());
                let first_target = self.s.targets.len() as u16;
                for t in o.targets.iter().filter(|_| whole) {
                    let Some(placed) = t.target.filter(|t| self.source.refs.refs.contains_key(t)) else { continue };
                    let condition = self.conditions(&t.conditions);
                    let placed = self.form(placed);
                    self.s.targets.push(Target { placed, zero: 0, condition });
                }
                self.s.goals.push(Goal { number: number as u16, text, first_target, targets: self.s.targets.len() as u16 - first_target });
            }
            let condition = if whole { self.conditions(&d.conditions) } else { 0 };
            // Without a delay of its own, or with 0: every 5 seconds.
            let delay = d.delay.filter(|x| *x > 0.0).unwrap_or(5.0);
            self.s.quests.push(Quest {
                form,
                name,
                instance: self.instance_of(f),
                priority: d.priority,
                flags: u8::from(whole && d.start_enabled()) | if d.flags & 8 != 0 { 2 } else { 0 },
                first_stage,
                stages: self.s.stages.len() as u16 - first_stage,
                first_goal,
                goals: d.objectives.len() as u16,
                delay,
                condition,
            });
        }
    }

    fn packages(&mut self) {
        for f in self.of(b"PACK") {
            let d = &self.data.package_defs[&f];
            let p = self.package(f, d);
            self.s.define(f.0, Kind::Package, self.s.packages.len());
            self.s.packages.push(p);
            for (points, again) in sight::of(self.source.game, self.data, d) {
                self.s.sights.push(Sight { package: p.form, points: points.len() as u16, rate: sight::RATE, again: again.into(), first: self.s.sight_points.len() as u32 });
                self.s.sight_points.extend(points.iter().map(|t| SightPoint {
                    at: t.translation.map(|v| (v * 16.0).round() as i16),
                    zero: 0,
                    turn: to_quat(&t.rotation).map(|v| (v * 32767.0).round() as i16),
                }));
            }
        }
    }
    fn package(&mut self, f: FormId, d: &PackageDef) -> Package {
        let units = self.data.packages.get(&f).copied().unwrap_or_default();
        let radius = match d.ty {
            // How near they keep; 0: as near as NVForever has them then.
            PackageType::Follow | PackageType::Accompany => d.target.map(|t| t.count_distance).filter(|&n| n > 0).map_or(256.0, |n| n as f32),
            _ => d.location.map_or(0.0, |l| l.radius as f32),
        };
        let (place, at) = match d.location.map(|l| l.kind) {
            Some(LocationKind::NearReference(Some(f))) => (0, self.form(f)),
            Some(LocationKind::InCell(Some(f))) => (1, self.form(f)),
            Some(LocationKind::NearCurrent) => (2, 0),
            Some(LocationKind::NearEditor) => (3, 0),
            Some(LocationKind::ObjectId(Some(f))) => (4, self.form(f)),
            Some(LocationKind::NearLinked) => (0, 0), // near what the one who has it is linked to
            _ => (255, 0),
        };
        let target = match d.target.map(|t| t.kind) {
            Some(TargetKind::Reference(Some(f)) | TargetKind::ObjectId(Some(f))) => self.form(f),
            _ => 0,
        };
        let topic = d.dialogue.as_ref().and_then(|d| d.topic).or(d.events[0].topic).map_or(0, |t| self.form(t));
        self.c.deeds.own = self.g.speakers.iter().map(|s| s.placed).filter(|p| self.game.package_list(*p).contains(&f)).map(|p| p.0).collect();
        let begin = self.result(units[0]);
        let end = self.result(units[1]);
        let change = self.result(units[2]);
        self.c.deeds.own.clear();
        Package {
            form: self.form(f),
            topic,
            kind: (0..=16).find(|&c| PackageType::from_code(c) == d.ty).unwrap_or(255),
            r#where: place,
            at,
            radius,
            target,
            hour: u8::try_from(d.schedule.hour).unwrap_or(255),
            hours: d.schedule.duration.min(255) as u8,
            flags: d.flags,
            condition: self.conditions(&d.conditions),
            begin,
            end,
            change,
        }
    }

    fn talk(&mut self) {
        let mut topics = self.of(b"DIAL");
        topics.extend(self.g.lines.iter().filter_map(|l| self.data.infos[l].topic));
        topics.extend([self.data.greeting, self.data.goodbye].into_iter().flatten());
        topics.extend(CRIES.iter().filter_map(|n| self.data.by_edid(n)));
        topics.sort();
        topics.dedup();
        for (i, t) in topics.iter().enumerate() {
            self.s.define(t.0, Kind::Topic, i);
        }
        let mut places = HashMap::new();
        for (i, f) in self.g.lines.clone().into_iter().enumerate() {
            places.insert(f, i as u16);
            self.s.define(f.0, Kind::Line, i);
        }
        for f in self.g.lines.clone() {
            self.line(f);
        }
        for t in topics {
            let d = self.data.topic_defs.get(&t);
            let first_line = self.s.order.len() as u16;
            self.s.order.extend(self.data.lines_tried(t).iter().filter_map(|l| places.get(l)));
            let linked: Vec<Form> = self.data.linked_from.get(&t).into_iter().flatten().filter_map(|l| self.s.known_form(l.0)).collect();
            let (first_linked, linked) = self.s.links(linked);
            let name = topic_name(&mut self.s, d);
            let topic = Topic {
                form: self.form(t),
                name,
                priority: d.map_or(50.0, |d| d.priority),
                first_line,
                lines: self.s.order.len() as u16 - first_line,
                kind: d.map_or(0, |d| d.topic_type) | if d.is_some_and(|d| d.top_level()) { 128 } else { 0 },
                linked: linked.min(255) as u8,
                first_linked,
            };
            self.s.topics.push(topic);
        }
    }

    fn line(&mut self, f: FormId) {
        const OWN: u16 = 1 | 2 | 4 | 8 | 16 | 32 | 256 | 512 | 4096 | 8192;
        const NAMED: u16 = 1024;
        const CONTINUES: u16 = 2048;
        const ACTS: u16 = 16384;
        let d = &self.data.infos[&f];
        let quest = d.quest.expect("chosen by its quest");
        let named = names_speaker(self.data, &d.conditions) || names_speaker(self.data, &self.data.quests[&quest].conditions);
        let gatherer = Gatherer::new(self.source, self.scope, &self.game);
        let able: Vec<Speaker> = self.g.speakers.iter().filter(|s| gatherer.could_say(d, s)).copied().collect();
        if d.topic == self.data.greeting {
            let says = |s: &&Speaker| named || d.speaker.is_some() || s.voice.is_none_or(|v| !self.data.voices_without_default.contains(&v));
            self.talkers.extend(able.iter().filter(says).map(|s| s.placed));
        }
        self.c.deeds.own = able.iter().map(|s| s.placed.0).collect();
        let (begin, end) = (self.result(d.begin), self.result(d.end));
        self.c.deeds.own.clear();
        let flags = d.flags & OWN
            | if named { NAMED } else { 0 }
            | if self.data.chain_continuations.contains(&f) { CONTINUES } else { 0 }
            | if begin | end != 0 { ACTS } else { 0 };
        // Who can say it, one for each voice.
        let mut speakers: Vec<Speaker> = Vec::new();
        for s in &able {
            if !speakers.iter().any(|o| o.voice == s.voice) {
                speakers.push(*s);
            }
        }
        let first_response = self.s.responses.len() as u16;
        for (i, r) in d.responses.iter().enumerate() {
            let first_voice = self.s.voiced.len() as u16;
            for s in &speakers {
                let base = self.game.voice_base(s.base, s.placed);
                let voices: &dyn VoiceLengths = &*self.source.voices;
                let Some(sound) = voices.response_seconds(f, i, Some(base)) else { continue };
                let seconds = fnv_game::voice::seconds_with_sound(sound, d.response_chars.get(i).copied().unwrap_or(0));
                let voice = s.voice.map_or(0, |v| self.s.form(v.0));
                let clip = self.source.voices.index.voice_of(base.0).map_or(NO_CLIP, |voice| {
                    self.clips.push(Recording { info: f.0, response: i as u32, voice });
                    self.clips.len() as u32 - 1
                });
                self.s.voiced.push(Voiced { voice, zero: 0, clip, seconds: seconds as f32 });
            }
            let text = response_text(&mut self.s, r);
            let voices = self.s.voiced.len() as u16 - first_voice;
            self.s.responses.push(Response { text, emotion: r.emotion, strength: r.emotion_value.clamp(0, 100) as u8, first_voice, voices });
        }
        let links: Vec<Form> = d.choices.iter().chain(&d.add_topics).chain(&d.follow_ups).chain(&d.link_from).map(|l| self.s.form(l.0)).collect();
        let (first_link, _) = self.s.links(links);
        let skill = d.challenge_form.and_then(|c| self.value_code(c)).filter(|v| SKILLS.contains(v) || SPECIAL.contains(v));
        let line = Line {
            form: self.form(f),
            topic: d.topic.map_or(0, |t| self.s.form(t.0)),
            quest: self.form(quest),
            speaker: d.speaker.filter(|s| self.g.speakers.iter().any(|o| o.base == *s)).map_or(0, |s| self.s.form(s.0)),
            flags,
            prompt: line_prompt(&mut self.s, d),
            first_response,
            first_link,
            responses: d.responses.len() as u8,
            choices: d.choices.len() as u8,
            learned: d.add_topics.len() as u8,
            follows: d.follow_ups.len() as u8,
            answers: d.link_from.len() as u8,
            kind: d.info_type,
            challenge: skill.map_or(0, |v| v as u8 + 1),
            needed: skill.and_then(|v| self.needed(&d.conditions, v)).unwrap_or(0),
            condition: self.conditions(&d.conditions),
            begin,
            end,
        };
        self.s.lines.push(line);
    }
    fn value_code(&self, f: FormId) -> Option<u16> {
        // The game's own numbers for what describes an attribute or a skill.
        match f.0 {
            0x3e8..=0x3ee => Some((f.0 - 0x3e8) as u16 + SPECIAL.start),
            0x4b0..=0x4bd => Some((f.0 - 0x4b0) as u16 + SKILLS.start),
            _ => None,
        }
    }
    /// How much of a value the conditions ask of the player.
    fn needed(&self, all: &[Condition], value: u16) -> Option<u8> {
        all.iter().find_map(|c| {
            let of = matches!(c.params.first(), Some(ArgValue::Enum(v)) if *v == value);
            match c.rhs {
                Operand::Value(x) if of && matches!(c.cmp, Cmp::Ge | Cmp::Gt) && c.run_on != RunOn::Subject => Some(x as u8),
                _ => None,
            }
        })
    }

    fn items(&mut self) {
        let all: Vec<FormId> = self.g.forms.iter().copied().filter(|f| self.source.people.forms.item(*f).is_some() && self.data.sig(*f) != Some(*b"NOTE")).collect();
        for f in all.into_iter().chain([CAPS]).collect::<BTreeSet<_>>() {
            self.item(f);
        }
    }
    /// The habit that this spell is, with what is missing to who has it: its row, plus 1; 0 when nothing would be.
    fn habit(&mut self, spell: FormId) -> u8 {
        if let Some(i) = self.s.known_form(spell.0).and_then(|f| self.s.habits.iter().position(|h| h.form == f)) {
            return i as u8 + 1;
        }
        let first_dose = self.s.doses.len();
        for (dose, asked) in aids::missing(&self.data.magic_effects, self.data.effect_items.get(&spell).map_or(&[], |e| e)) {
            let condition = self.conditions(asked);
            self.s.doses.push(Dose { condition, ..dose });
        }
        let doses = (self.s.doses.len() - first_dose) as u8;
        if doses == 0 {
            return 0;
        }
        let name = self.full_name(spell);
        let form = self.s.define(spell.0, Kind::Habit, self.s.habits.len());
        self.s.habits.push(Habit { form, first_dose: first_dose as u16, name, doses, ..Default::default() });
        self.s.habits.len() as u8
    }
    fn item(&mut self, f: FormId) {
        let (kind, value, weight, slots, armour, damage, traits) = {
            let Some(it) = self.source.people.forms.item(f) else { return };
            (it.kind, it.worth().unwrap_or(0), it.weight.unwrap_or(0.0), it.slots.unwrap_or(0), it.armor_dt.unwrap_or(0.0), it.weapon_damage, it.weapon_traits)
        };
        let kind = match kind {
            ItemKind::Weapon => 1,
            ItemKind::Armor => 2,
            ItemKind::Aid => 3,
            ItemKind::Ammo => 4,
            ItemKind::Key => 5,
            ItemKind::Book => 6,
            _ => 0,
        };
        let needs = self.data.ingestibles.get(&f).and_then(|d| Some((d.withdrawal?, d.addiction_chance)));
        let (habit, chance) = needs.map_or((0, 0), |(spell, chance)| (self.habit(spell), (chance * 100.0).round().clamp(0.0, 100.0) as u8));
        let effects = self.data.effect_items.get(&f);
        let first_dose = self.s.doses.len();
        for (dose, asked) in aids::doses(&self.data.magic_effects, effects.map_or(&[], |e| e), |e| aids::mended(self.data, e)).into_iter().filter(|d| habit != 0 || d.0.how & DOSE_COUNTS == 0) {
            let condition = self.conditions(asked);
            self.s.doses.push(Dose { condition, ..dose });
        }
        let doses = (self.s.doses.len() - first_dose) as u8;
        let aid = self.data.ingestibles.get(&f).map_or(0, |d| d.flags >> 1 & 3);
        let lasts = effects.into_iter().flatten().map(|e| e.duration).max().unwrap_or(0);
        let ammo = traits.as_ref().and_then(|t| t.ammo).map_or(0, |a| self.form(a));
        let name = self.full_name(f);
        let form = self.s.define(f.0, Kind::Item, self.s.items.len());
        if kind == 1 {
            let w = self.source.weapon(f);
            self.s.weapons.push(Weapon { item: form, ..w });
            if let Some(t) = self.source.thrown(f) {
                self.s.throws.push(Throw { item: form, ..t });
            }
        }
        if let Some(a) = self.source.rounds(f).filter(|_| kind == 4) {
            self.s.ammo.push(Ammo { item: form, ..a });
        }
        if let Some(w) = self.source.wears(f) {
            self.s.wears.push(Wear { item: form, ..w });
        }
        let worn_on_body = arms::on_body(self.source.people.forms.item(f).as_deref());
        let resistance = self.source.fight.armor_stats(f).map_or(0.0, |a| a.dr_raw as f32 / 100.0);
        self.s.items.push(Item {
            form,
            name,
            value: value.max(0) as u32,
            weight,
            kind,
            zero: 0,
            instance: self.instance_of(f),
            damage: cut(f64::from(damage.unwrap_or(0.0)), 65535),
            rounds: if kind == 1 { self.source.places.rounds(f.0) } else { 0 },
            seconds: match kind {
                1 => self.source.seconds(f).unwrap_or(1.0),
                2 => resistance,
                _ => lasts as f32,
            },
            ammo,
            skill: traits.as_ref().and_then(|t| t.skill).unwrap_or(0),
            armour: cut(f64::from(armour) * 10.0, 65535),
            first_dose: first_dose as u16,
            doses,
            aid,
            sold_as: if self.game.world.is_quest_item(f) { story::NEEDED } else { self.game.item_service(f).map_or(0, sold_as) },
            body: worn_on_body,
            habit,
            chance,
            slots: places(slots),
        });
    }

    fn pairs(&mut self, of: &[(FormId, u16)]) -> (u16, u16) {
        let links: Vec<u16> = of.iter().flat_map(|(f, n)| [self.s.form(f.0), *n]).collect();
        (self.s.links(links).0, of.len() as u16)
    }

    fn placed(&mut self) {
        let mut left: Vec<FormId> = self.g.forms.iter().copied().filter(|f| self.source.refs.refs.contains_key(f)).collect();
        left.retain(|f| *f != PLAYER);
        // Who follows another when it is switched stands behind it; the player before everybody.
        let mut order = vec![PLAYER];
        let mut done: BTreeSet<FormId> = order.iter().copied().collect();
        while !left.is_empty() {
            let before = left.len();
            left.retain(|f| {
                let parent = self.source.refs.refs.get(f).and_then(|p| p.enable_parent.as_ref()).map(|e| e.reference);
                let ready = parent.is_none_or(|p| done.contains(&p) || !self.g.forms.contains(&p) || p == *f);
                if ready {
                    order.push(*f);
                    done.insert(*f);
                }
                !ready
            });
            if left.len() == before {
                order.append(&mut left); // a circle: then without parents
            }
        }
        // First everybody's number, then what they are.
        for (i, f) in order.iter().enumerate() {
            self.s.define(f.0, Kind::Placed, i);
        }
        let mut same: HashMap<(FormId, Vec<u8>), Form> = HashMap::new();
        for (i, f) in order.into_iter().enumerate() {
            let p = self.one_placed(f, i, &mut same);
            self.s.placed.push(p);
        }
        // Whose bed it is: only now does every person have a number. The place's owner says nothing more for any bed here.
        for i in 0..self.s.placed.len() {
            let p = self.s.placed[i];
            let owner = self.source.refs.refs.get(&FormId(self.s.forms[p.form as usize].id)).and_then(|r| r.owner);
            let owner = self.known_or_none(owner.filter(|_| p.kind == 8 && p.count == 2));
            if [Kind::Person as u8, Kind::Faction as u8].contains(&self.s.forms[owner as usize].kind) { self.s.placed[i].key = owner }
        }
    }

    fn one_placed(&mut self, f: FormId, index: usize, same: &mut HashMap<(FormId, Vec<u8>), Form>) -> Placed {
        let source = self.source;
        let p = source.refs.refs.get(&f);
        let base = p.map_or(FormId::PLAYER_BASE, |p| p.base);
        let sig = self.data.sig(base).unwrap_or(*b"    ");
        let actor = f == PLAYER || p.is_some_and(|p| matches!(&p.sig, b"ACHR" | b"ACRE"));
        let here = f == PLAYER || self.g.here.contains(&f);
        let script = self.script_of(f).map(|u| self.data.unit(u));
        let touched = |e: u16| script.is_some_and(|u| u.has_block(e));
        let kind = if actor {
            1
        } else if p.is_some_and(|p| p.teleport.is_some()) || &sig == b"DOOR" {
            4
        } else if ItemKind::from_sig(&sig).is_some() {
            5
        } else if &sig == b"CONT" {
            6
        } else if &sig == b"FURN" {
            8
        } else if touched(0x18) || touched(0x1a) || touched(0x1b) {
            3
        } else if matches!(&sig, b"ACTI" | b"TACT" | b"TERM") {
            7
        } else if &sig == b"STAT" && base.0 < 0x800 {
            2
        } else {
            0
        };
        let base_form = match kind {
            1 => self.person(f, base, here, same),
            6 => self.thing(f, base, kind, here || self.g.goods.contains(&f), same),
            5 => self.form(base),
            _ if self.data.full_names.contains_key(&base) || matches!(kind, 3 | 7 | 8) => self.thing(f, base, kind, false, same),
            _ => self.form(base),
        };
        let Some(p) = p else {
            let place = self.s.known_form(self.scope.start_room).unwrap_or(0);
            let form = self.form(f);
            return Placed { form, base: base_form, place, instance: self.instance_of(f), kind, count: 1, model: NO_BODY, ..Default::default() };
        };
        let index_of = |s: &Story, f: FormId| s.known_form(f.0).filter(|&o| s.forms[o as usize].kind == Kind::Placed as u8).map(|o| (o, s.forms[o as usize].index as usize));
        let parent = p.enable_parent.as_ref().and_then(|e| Some((index_of(&self.s, e.reference).filter(|o| o.1 < index)?.0, e.opposite)));
        let mut flags = 0;
        for (on, bit) in [
            (p.flags & OFF != 0, 1),
            (parent.is_some_and(|p| p.1), 2),
            (actor && self.game.starts_dead(f), 4),
            (self.game.world.lock_of(f).is_some_and(|l| l.locked), 8),
            (p.primitive.is_some_and(|b| b.sphere), 16),
            (actor && here && !self.talkers.contains(&f) && !touched(ACTIVATED), SILENT),
        ] {
            flags |= if on { bit } else { 0 };
        }
        let mut out = Placed {
            form: self.form(f),
            base: base_form,
            place: self.known_or_none(self.g.place_of.get(&f).copied()),
            instance: self.instance_of(f),
            flags,
            kind,
            count: p.count.unwrap_or(1).clamp(1, 255) as u8,
            parent: parent.map_or(0, |p| p.0),
            link: p.linked.and_then(|l| index_of(&self.s, l)).map_or(0, |o| o.0),
            at: p.pos,
            turn: p.rot,
            half: p.primitive.map_or([0.0; 3], |b| b.bounds),
            model: NO_BODY,
            ..Default::default()
        };
        if let Some(l) = self.game.world.lock_of(f) {
            (out.lock, out.key) = (l.level, self.known_or_none(l.key));
        }
        if let Some((_, at, [low, high])) = self.seen(f).filter(|_| here && (matches!(kind, 0 | 4..=8) || kind == 3 && p.primitive.is_none())) {
            if kind == 3 {
                // Without a shape of its own it notices who steps into what is seen.
                out.half = std::array::from_fn(|i| at.scale * low[i].abs().max(high[i].abs()));
            }
            out.shape = story::shape(std::array::from_fn(|i| high[i] - low[i]));
            out.middle = at.place(std::array::from_fn(|i| (low[i] + high[i]) / 2.0));
            out.size = at.scale * (0..3).map(|i| (high[i] - low[i]).powi(2)).sum::<f32>().sqrt() / 2.0;
        }
        if kind == 8 && here {
            let seat = self.source.seats.seat(base, f, p.pos, p.rot[2], p.scale.unwrap_or(1.0));
            out.count = seat.map_or(0, |s| 1 + u8::from(s.lies));
            if let Some(s) = seat {
                (out.half, out.yaw) = (s.at, s.yaw);
            }
        }
        if let Some(t) = &p.teleport {
            // One lock for both sides, unless each has its own. No door of the opening is linked to anything else.
            let own = |f| self.game.world.own_lock(f).is_some();
            if let Some((beyond, _)) = index_of(&self.s, t.door).filter(|_| out.link == 0 && !(own(f) && own(t.door))) {
                (out.link, out.flags) = (beyond, out.flags | 256);
            }
            out.half = t.pos;
            out.yaw = t.rot[2];
            let beyond = self.source.refs.refs.get(&t.door).and_then(|d| Some(place_of(&self.source.places.index, d.cell?, d.pos)));
            out.other = self.known_or_none(beyond);
        }
        if let Some(chest) = p.merchant_container.filter(|_| actor && here) {
            out.other = index_of(&self.s, chest).map_or(0, |o| o.0);
        }
        out
    }

    /// Somebody as they are at the start. People of one kind who are not alike become several.
    fn person(&mut self, f: FormId, base: FormId, here: bool, same: &mut HashMap<(FormId, Vec<u8>), Form>) -> Form {
        let from = |g: &Game<'a>, what: fn(&ActorDef) -> bool| g.template_source(base, f, what).map_or_else(ActorDef::default, |t| t.1.clone());
        let traits = from(&self.game, |d| d.template_traits);
        let minds = from(&self.game, |d| d.template_ai);
        let base_data = from(&self.game, |d| d.template_base);
        let stats = from(&self.game, |d| d.template_stats);
        let has = if here { has(&mut self.game, f) } else { Vec::new() };
        let links: Vec<Form> = self.game.package_list(f).into_iter().filter_map(|k| self.s.known_form(k.0)).collect();
        let sides: Vec<Form> = factions(&self.game, base, f).iter().filter_map(|k| self.s.known_form(k.0 .0)).collect();
        let shown = self.game.display_base(base, f);
        let look = self.look(base, f);
        let mut value = |v: u16| cut::<u8>(self.game.base_actor_value(f, v).unwrap_or(0.0), 100);
        let special = std::array::from_fn(|i| value(SPECIAL.start + i as u16));
        let skills = std::array::from_fn(|i| value(SKILLS.start + i as u16));
        let level = cut(self.game.actor_level(f), 255);
        let health = cut(self.game.max_health(f), 65535);
        let race = self.game.actor_race(f).and_then(|r| self.s.known_form(r.0)).unwrap_or(0);
        // No animal guards itself.
        let manner = if &traits.sig == b"CREA" { Manner::default() } else { arms::manner(self.game.combat_style(f).as_deref()) };
        let alike: Vec<u8> = format!("{has:?}{links:?}{sides:?}{shown:?}{special:?}{skills:?}{level}{health}{race} {look}{manner:?}").into_bytes();
        if let Some(&form) = same.get(&(base, alike.clone())) {
            return form;
        }
        let first = self.s.known_form(base.0).is_none_or(|b| self.s.forms[b as usize].kind != Kind::Person as u8);
        let i = self.s.persons.len();
        let form = if first { self.s.define(base.0, Kind::Person, i) } else { self.s.another(base.0, Kind::Person, i) };
        same.insert((base, alike), form);
        // The player's: what the page for the name offers.
        let name = if f == PLAYER { self.s.text(&fnv_game::chargen::name_offered(&self.game)) } else { self.full_name(shown) };
        let (first_package, packages) = self.s.links(links);
        let (first_faction, sides) = self.s.links(sides);
        let (first_item, items) = self.pairs(&has);
        let creature = &traits.sig == b"CREA";
        let (strikes, pause) = self.source.people.placed(base.0, f.0).ok().filter(|_| f != PLAYER).map_or((0.0, 0.0), |p| self.beats(&p.skeleton));
        self.s.manners.push(manner);
        self.s.persons.push(Person {
            form,
            name,
            race,
            voice: self.known_or_none(traits.voice),
            flags: u8::from(self.game.actor_female(f)) | u8::from(base_data.essential) << 1 | u8::from(creature) << 2 | (self.game.creature_type(f).unwrap_or(0) as u8 & 7) << 5 | arms::steps(creature, traits.sound_level.as_deref()),
            level,
            special,
            skills,
            aggression: minds.aggression.unwrap_or(0).clamp(0, 3) as u8,
            confidence: minds.confidence.unwrap_or(0).clamp(0, 4) as u8,
            assistance: minds.assistance.unwrap_or(0).clamp(0, 2) as u8,
            health,
            damage: cut(stats.attack_damage.unwrap_or(0) as f64, 65535),
            reach: stats.attack_reach.map_or(0, u16::from),
            first_package,
            packages: packages as u16,
            first_faction,
            factions: sides as u16,
            first_item,
            items,
            body: look,
            experience: self.source.worth(creature, level),
            alarm: if minds.aggro_radius_behavior { minds.aggro_radius.min(65535) as u16 } else { 0 },
            pause: cut(f64::from(pause) * 100.0, 65535),
            strikes: cut(f64::from(strikes) * 100.0, 65535),
            deals_in: if here { sold_as(self.game.services(f)) } else { 0 },
        });
        form
    }

    /// When a blow of who has this skeleton hits, and when the next can begin.
    fn beats(&mut self, skeleton: &str) -> (f32, f32) {
        let game = self.source.game;
        *self.beats.entry(skeleton.to_owned()).or_insert_with(|| game.strike(skeleton, "h2h").map_or((0.0, 0.0), |(_, hits, next)| (hits, next)))
    }

    /// The number of how somebody looks; people who look alike have one.
    fn look(&mut self, base: FormId, placed: FormId) -> u16 {
        // What the player looks like is not known yet.
        let Some(person) = Some(placed).filter(|p| *p != PLAYER).and_then(|p| self.source.people.placed(base.0, p.0).ok()) else { return NO_BODY };
        let next = self.looks.len() as u16;
        let look = *self.look_of.entry(person.look()).or_insert(next);
        if look == next {
            self.looks.push(Look { base: base.0, placed: placed.0 });
        }
        self.body_of.insert(placed, look);
        look
    }

    /// Who can be in which place of the scope, by look: who stands there, whom a script moves there, and whom a package sends there.
    fn comes(&self) -> BTreeSet<(FormId, u16)> {
        let place = |f: FormId| self.g.place_of.get(&f).copied();
        let mut out = BTreeSet::new();
        let mut add = |who: FormId, to: Option<FormId>| {
            if let (Some(&look), Some(p)) = (self.body_of.get(&who), to.filter(|p| self.g.cells.contains(p))) {
                out.insert((p, look));
            }
        };
        let deeds = &self.c.deeds;
        let mut sent: Vec<(FormId, FormId)> = deeds.sent.iter().map(|&(who, p)| (FormId(who), FormId(p))).collect();
        for &who in self.body_of.keys() {
            add(who, place(who));
            sent.extend(self.game.package_list(who).into_iter().map(|p| (who, p)));
        }
        deeds.moved.iter().for_each(|&(who, to)| add(FormId(who), place(FormId(to))));
        for (who, p) in sent {
            let Some(d) = self.data.package_defs.get(&p) else { continue };
            for l in d.location.iter().chain(&d.location2) {
                match l.kind {
                    LocationKind::NearReference(Some(f)) => add(who, place(f)),
                    LocationKind::InCell(Some(c)) => add(who, Some(c)),
                    LocationKind::NearLinked => add(who, self.source.refs.refs.get(&who).and_then(|r| place(r.linked?))),
                    _ => {}
                }
            }
            for t in d.target.iter().chain(&d.target2) {
                if let TargetKind::Reference(Some(f)) = t.kind {
                    add(who, place(f));
                }
            }
        }
        out
    }

    /// Numbers without gaps for the looks of those who can come; nobody sees the others.
    fn number_bodies(&mut self, comes: &BTreeSet<(FormId, u16)>) -> Vec<Look> {
        let used: Vec<u16> = comes.iter().map(|c| c.1).collect::<BTreeSet<_>>().into_iter().collect();
        for p in &mut self.s.persons {
            p.body = used.binary_search(&p.body).map_or(NO_BODY, |i| i as u16);
        }
        used.iter().map(|&l| self.looks[l as usize]).collect()
    }

    /// The model of something placed, where it stands, and the corners of the model; `None` when there is nothing to see.
    fn seen(&mut self, f: FormId) -> Option<(String, Transform, [[f32; 3]; 2])> {
        let places = &self.source.places;
        let at = places.drawn(f.0)?;
        let model = places.thing(self.source.refs.refs.get(&f)?.base.0)?.model.filter(|m| !m.ends_with(".spt"))?;
        if !self.bounds.contains_key(&model) {
            let read = self.source.game.model(&model).ok();
            let points = read.iter().flat_map(|m| &m.shapes).flat_map(|s| s.positions.iter().map(|p| s.path.iter().fold(*p, |p, (_, t)| t.place(p))));
            let corners = points.fold(None, |c: Option<[[f32; 3]; 2]>, p| {
                let [low, high] = c.unwrap_or([p, p]);
                Some([std::array::from_fn(|i| low[i].min(p[i])), std::array::from_fn(|i| high[i].max(p[i]))])
            });
            self.bounds.insert(model.clone(), corners);
        }
        let corners = self.bounds[&model]?;
        Some((model, at, corners))
    }

    /// Each weapon that can be seen in somebody's hand.
    fn arms(&self) -> Vec<Arm> {
        let id = |w: &Weapon| self.s.forms[w.item as usize].id;
        let one = |(weapon, w): (usize, &Weapon)| {
            let model = self.source.places.thing(id(w))?.model?;
            Some(Arm { weapon, worn: self.source.people.on_hands(id(w)), unseen: self.source.game.unseen(&model), model })
        };
        self.s.weapons.iter().enumerate().filter_map(one).collect()
    }

    /// What is no part of its room, by the rules of format/cast.md, and what is, but can be taken.
    fn own_models(&mut self) -> (Vec<Own>, Vec<Own>) {
        let (mut own, mut loose) = (Vec::new(), Vec::new());
        for index in 0..self.s.placed.len() {
            let p = self.s.placed[index];
            let f = FormId(self.s.forms[p.form as usize].id);
            let Some(place) = self.g.place_of.get(&f).copied().filter(|c| self.g.cells.contains(c)) else { continue };
            let Some(r) = self.source.refs.refs.get(&f).filter(|_| p.kind != 1) else { continue };
            let taken = r.base == CAPS || self.data.sig(r.base).is_some_and(|s| matches!(&s, b"WEAP" | b"AMMO" | b"ARMO" | b"ALCH" | b"KEYM" | b"NOTE" | b"BOOK" | b"CMNY"));
            let opened = p.kind == 4 && r.teleport.is_none();
            let pictures = self.c.deeds.pictures.get(&f.0).cloned().unwrap_or_default();
            let switched = !pictures.is_empty() || r.flags & OFF != 0 || r.enable_parent.is_some() || self.c.deeds.changed.contains(&f.0);
            let out = if taken || opened || switched {
                &mut own
            } else if p.kind == 5 {
                &mut loose
            } else {
                continue;
            };
            if let Some((model, at, _)) = self.seen(f) {
                out.push(Own { index, id: f.0, place: place.0, model, scale: at.scale, pictures });
            }
        }
        (own, loose)
    }

    fn thing(&mut self, f: FormId, base: FormId, kind: u8, holds: bool, same: &mut HashMap<(FormId, Vec<u8>), Form>) -> Form {
        let has = if holds { has(&mut self.game, f) } else { Vec::new() };
        let alike = format!("{has:?}").into_bytes();
        if let Some(&form) = same.get(&(base, alike.clone())) {
            return form;
        }
        let first = self.s.known_form(base.0).is_none_or(|b| self.s.forms[b as usize].kind != Kind::Thing as u8);
        let i = self.s.things.len();
        let form = if first { self.s.define(base.0, Kind::Thing, i) } else { self.s.another(base.0, Kind::Thing, i) };
        same.insert((base, alike), form);
        let name = self.full_name(base);
        let (first_item, items) = self.pairs(&has);
        let flags = match self.data.sig(base).as_ref() {
            Some(b"TERM") => 1,
            Some(b"TACT") => 2,
            _ => 0,
        };
        let refills = u8::from(self.game.world.container_respawns(base)) << 2;
        self.s.things.push(Thing { form, name, first_item, items, kind, flags: flags | refills, zero: 0 });
        form
    }

    fn messages(&mut self) {
        for f in self.of(b"MESG") {
            let Some(m) = self.data.messages.get(&f) else { continue };
            let first_button = self.s.buttons.len() as u16;
            for (i, b) in m.buttons.iter().enumerate() {
                let condition = m.button_conditions.get(i).map_or(0, |c| self.conditions(c));
                let text = self.s.text(b);
                self.s.buttons.push(Button { text, condition, ..Default::default() });
            }
            let (title, text) = (self.text(m.title.as_deref()), self.text(m.text.as_deref().map(without_marks).as_deref()));
            let form = self.s.define(f.0, Kind::Message, self.s.messages.len());
            let seconds = m.display_seconds.unwrap_or(0).min(600) as u16;
            self.s.messages.push(Message { form, title, text, first_button, buttons: m.buttons.len() as u8, r#box: u8::from(m.message_box), seconds });
        }
    }

    /// A terminal is a message: what it says first, a button for each entry, and one to leave. What an entry answers is another one, which leads back.
    fn terminals(&mut self) {
        let mut done: HashMap<FormId, Form> = HashMap::new();
        for i in 0..self.s.placed.len() {
            let f = FormId(self.s.forms[self.s.placed[i].form as usize].id);
            let Some(base) = self.source.refs.refs.get(&f).map(|p| p.base).filter(|_| self.g.here.contains(&f) && self.s.placed[i].kind == 7) else { continue };
            let Some(t) = self.data.terminals.get(&base) else { continue };
            let page = done.get(&base).copied().unwrap_or_else(|| self.terminal(base, t));
            done.insert(base, page);
            self.s.placed[i].other = page;
            self.s.placed[i].lock = match t.difficulty {
                _ if t.has(terminal_flag::UNLOCKED) => 0,
                hard @ 0..=4 => hard * 25,
                _ => 255,
            };
        }
    }
    fn terminal(&mut self, base: FormId, t: &TerminalDef) -> Form {
        let page = self.s.another(base.0, Kind::Message, self.s.messages.len());
        let (title, text) = (self.full_name(base), self.s.text(&t.welcome));
        self.s.messages.push(Message { form: page, title, text, r#box: 1, ..Default::default() });
        let mut buttons = Vec::new();
        for i in &t.items {
            let (text, condition, does) = (self.s.text(&i.text), self.conditions(&i.conditions), self.result(i.unit));
            let mut then = 0;
            if !i.result.is_empty() {
                then = self.s.another(base.0, Kind::Message, self.s.messages.len());
                let (says, back) = (self.s.text(&i.result), self.s.text("Back"));
                let first_button = self.s.buttons.len() as u16;
                self.s.buttons.push(Button { text: back, then: page, ..Default::default() });
                self.s.messages.push(Message { form: then, title, text: says, r#box: 1, first_button, buttons: 1, ..Default::default() });
            }
            buttons.push(Button { text, then, condition, does });
        }
        let leave = self.s.text("Leave");
        buttons.push(Button { text: leave, ..Default::default() });
        let i = self.s.forms[page as usize].index as usize;
        (self.s.messages[i].first_button, self.s.messages[i].buttons) = (self.s.buttons.len() as u16, buttons.len() as u8);
        self.s.buttons.extend(buttons);
        page
    }

    /// A list with those of its members that the story knows.
    fn known_of_list(&mut self, f: FormId) -> Form {
        if let Some(l) = self.s.known_form(f.0).filter(|l| self.s.forms[*l as usize].kind == Kind::List as u8) {
            return l;
        }
        let known: Vec<Form> = self.data.form_lists.get(&f).into_iter().flatten().filter_map(|i| self.s.known_form(i.0)).collect();
        let (first, count) = self.s.links(known);
        self.s.lists.push(ListEntry { first, count: count as u16 });
        self.s.define(f.0, Kind::List, self.s.lists.len() - 1)
    }

    fn perks(&mut self) {
        let mut all: BTreeSet<FormId> = self.of(b"PERK").into_iter().collect();
        all.extend(self.data.perks.iter().filter(|(_, p)| p.is_trait && p.playable && !p.hidden).map(|(f, _)| *f));
        let mut all: Vec<(u8, String, FormId)> = all.into_iter().map(|f| (0, String::new(), f)).collect();
        // Those that a new level offers are listed as NVForever does: by level, then by name.
        let mut offered: Vec<_> = self.data.perks.iter().filter(|(_, p)| odds::offered(p)).map(|(f, p)| (p.min_level, p.name.to_lowercase(), *f)).collect();
        offered.sort();
        all.retain(|(.., f)| !offered.iter().any(|(.., o)| o == f));
        all.extend(offered);
        let ranks = |f: &FormId| self.data.perks.get(f).filter(|p| odds::offered(p)).map_or(1, |p| p.ranks.max(1));
        let all: Vec<(FormId, u8)> = all.iter().flat_map(|(.., f)| (0..ranks(f)).map(|r| (*f, r))).collect();
        for (f, rank) in all {
            let Some(p) = self.data.perks.get(&f) else { continue };
            let condition = p.conditions.as_deref().map_or(0, |c| self.conditions(c));
            let (name, text) = (self.s.text(&p.name), self.s.text(&p.description));
            // Each rank is an entry of its own, one after the other, and names the next.
            let form = if rank == 0 { self.s.define(f.0, Kind::Perk, self.s.perks.len()) } else { self.s.another(f.0, Kind::Perk, self.s.perks.len()) };
            if rank > 0 {
                self.s.perks.last_mut().expect("the rank before").next = form;
            }
            let flags = u8::from(p.is_trait) | u8::from(p.playable && !p.hidden) << 1 | u8::from(rank == 0 && odds::offered(p)) << 2;
            let first_effect = self.s.effects.len();
            let (mut quest, mut stage) = (0, 0);
            for e in p.entries.iter().filter(|e| e.rank == rank) {
                match &e.effect {
                    PerkEffect::Ability(a) => {
                        let lasting = odds::lasting(&self.data.magic_effects, self.data.effect_items.get(a).map_or(&[], |e| e));
                        self.s.effects.extend(lasting);
                    }
                    PerkEffect::EntryPoint(e) => {
                        let all = e.conditions.as_deref().unwrap_or(&[]);
                        let asked = e.conditions.as_ref().and_then(|_| Some((odds::weapons(all)?, odds::asks_of(0, all)?, odds::asks_of(2, all)?)));
                        let (Some((doing, number)), Some(((skills, list), mine, whom))) = (odds::doing(e), asked) else {
                            self.c.unread += 1;
                            self.s.odds.push(Odd { perk: form, point: odds::UNKNOWN, doing: 2, ..Default::default() });
                            continue;
                        };
                        let list = list.map_or(0, |l| self.known_of_list(l));
                        let mut code = |c: Vec<_>| if c.is_empty() { 0 } else { self.conditions(&c) };
                        let (mine, whom) = (code(mine), code(whom));
                        self.s.odds.push(Odd { perk: form, point: e.point, doing, skills, list, number, mine, whom });
                    }
                    PerkEffect::QuestStage { quest: q, stage: n } if self.known_or_none(Some(*q)) != 0 => (quest, stage) = (self.known_or_none(Some(*q)), u16::from(*n)),
                    _ => {
                        self.c.unread += 1;
                        self.s.odds.push(Odd { perk: form, point: odds::UNKNOWN, doing: 2, ..Default::default() });
                    }
                }
            }
            let effects = (self.s.effects.len() - first_effect) as u16;
            self.s.perks.push(Perk { form, name, text, flags, level: p.min_level, first_effect: first_effect as u16, effects, condition, quest, stage, ..Default::default() });
        }
        for value in SPECIAL.chain(SKILLS).filter(|v| *v != NOBODYS) {
            let Some(i) = self.data.actor_value_info(value) else { continue };
            let (name, short_name, text) = (self.s.text(&i.name), self.s.text(&i.short_name), self.s.text(&i.description));
            self.s.values.push(ValueEntry { value, name, short_name, text });
        }
        // The names of what aids change besides; of a limb nobody asks here.
        let more: BTreeSet<u16> = self.s.doses.iter().map(|d| d.value.into()).filter(|v| !SPECIAL.chain(SKILLS).chain(25..32).any(|w| w == *v)).collect();
        for value in more {
            let info = fnv_game::item_text::avif_form(value).and_then(|id| self.data.actor_value_infos.get(&FormId(id)));
            let Some(i) = info.filter(|i| !i.name.is_empty()) else { continue };
            let (name, short_name) = (self.s.text(&i.name), self.s.text(if i.short_name.is_empty() { &i.name } else { &i.short_name }));
            self.s.values.push(ValueEntry { value, name, short_name, text: 0 });
        }
    }

    /// What can be made at the places whose scripts are part of this, by name.
    fn recipes(&mut self) {
        let mut all: Vec<_> = self.data.recipes.values().filter(|r| self.g.recipes.contains(&r.form)).collect();
        all.sort_by_key(|r| (r.name.to_lowercase(), r.form));
        for r in all {
            let pairs: Vec<(FormId, u16)> = r.ingredients.iter().chain(&r.outputs).map(|(f, n)| (*f, *n as u16)).collect();
            let (skill, level) = r.skill.filter(|s| s.1 > 0).map_or((0, 0), |(v, n)| (v, n.min(100) as u16));
            let recipe = Recipe {
                form: self.form(r.form),
                name: self.s.text(&r.name),
                category: r.category.map_or(0, |c| self.form(c)),
                subcategory: r.subcategory.map_or(0, |c| self.form(c)),
                first: self.pairs(&pairs).0,
                takes: r.ingredients.len() as u8,
                gives: r.outputs.len() as u8,
                skill,
                level,
                condition: self.conditions(&r.conditions),
            };
            self.s.recipes.push(recipe);
        }
    }

    fn fades(&mut self) {
        for f in self.of(b"IMAD") {
            let keys = self.source.fades.get(&f).cloned().unwrap_or_default();
            let d = self.data.image_modifiers.get(&f);
            let first_key = self.s.fade_keys.len() as u16;
            for k in keys.iter().take(255) {
                let colour = std::array::from_fn(|i| cut(f64::from(k[1 + i]) * 255.0, 255));
                self.s.fade_keys.push(FadeKey { at: k[0], colour });
            }
            let form = self.s.define(f.0, Kind::Fade, self.s.fades.len());
            let (lasts, seconds) = d.map_or((0, 0.0), |d| (u8::from(!d.animatable), d.duration));
            self.s.fades.push(Fade { form, first_key, keys: keys.len().min(255) as u8, lasts, zero: 0, seconds });
        }
    }

    fn known(&mut self) -> Result<(), String> {
        for (a, all) in &self.data.faction_reactions {
            let Some(a) = self.s.known_form(a.0) else { continue };
            for (b, how) in all {
                let Some(b) = self.s.known_form(b.0) else { continue };
                if *how != 0 {
                    self.s.relations.push(Relation { a, b, attitude: *how as u16, zero: 0 });
                }
            }
        }
        self.s.relations.sort_by_key(|r| (r.a, r.b));
        let number = |name: &str, otherwise: f32| self.source.people.forms.setting_f32(name).unwrap_or(otherwise);
        let own = match self.source.people.forms.get(FormId::PLAYER_BASE) {
            Some(b) if matches!(b.data, BaseData::Actor(_)) => self.data.actors.get(&FormId::PLAYER_BASE).map_or(0, |a| a.base_health),
            _ => 0,
        };
        let usual = Settings::default();
        self.s.settings = Settings {
            skill_base: number("iAVDSkillStart", usual.skill_base),
            skill_per_point: number("fAVDSkillPrimaryBonusMult", usual.skill_per_point),
            skill_per_luck: number("fAVDSkillLuckBonusMult", usual.skill_per_luck),
            tag_bonus: number("fAVDTagSkillBonus", usual.tag_bonus),
            health_base: number("fAVDHealthEnduranceOffset", 0.0) + own as f32,
            health_per_endurance: number("fAVDHealthEnduranceMult", usual.health_per_endurance),
            health_per_level: number("fAVDHealthLevelMult", usual.health_per_level),
            carry_base: number("fAVDCarryWeightsBase", usual.carry_base),
            carry_per_strength: number("fAVDCarryWeightMult", usual.carry_per_strength),
            action_base: number("fAVDActionPointsBase", usual.action_base),
            action_per_agility: number("fAVDActionPointsMult", usual.action_per_agility),
            level_first: number("iXPBase", usual.level_first),
            level_step: number("iXPBumpBase", usual.level_step),
            fight: arms::settings(&self.source.fight),
            trade: {
                let [a, b, c, d] = usual.trade;
                [number("fBarterBuyBase", a), number("fBarterBuyMult", b), number("fBarterSellBase", c), number("fBarterSellMult", d)]
            },
            picked: ["VeryEasy", "Easy", "Average", "Hard", "VeryHard"].map(|n| number(&format!("iXPRewardPickLock{n}"), 0.0)),
            aid: {
                let [a, b, c, d] = usual.aid;
                [number("fMagicMedicineSkillBase", a), number("fMagicMedicineSkillMult", b), number("fMagicSurvivalSkillBase", c), number("fMagicSurvivalSkillMult", d)]
            },
            friends: {
                let [a, b, c, d, e, f] = usual.friends;
                [
                    number("fFriendHitTimer", a), number("fFriendMinimumLastHitTime", b), number("iFriendHitCombatAllowed", c), number("iFriendHitNonCombatAllowed", d),
                    number("iAllyHitCombatAllowed", e), number("iAllyHitNonCombatAllowed", f),
                ]
            },
            sack: usual.sack,
            armour_wears: number("fDamageToArmorPercentage", usual.armour_wears).clamp(0.0, 1.0),
            habit_from: number("fAddictionUsageMonitorThreshold", usual.habit_from),
            falls: {
                let [a, b, c] = usual.falls;
                [number("fJumpFallHeightMin", a), number("fJumpFallHeightExponent", b), number("fJumpFallHeightMult", c)]
            },
            notice: arms::notice(number),
            blast: arms::blast(&self.source.fight),
            ..usual
        };
        let by_name = |s: &Story, n: &str| self.data.by_edid(n).and_then(|f| s.known_form(f.0)).unwrap_or(0);
        self.s.known = Known {
            player: self.s.known_form(PLAYER.0).ok_or("no player")?,
            player_person: self.s.known_form(FormId::PLAYER_BASE.0).ok_or("nobody to be the player")?,
            greeting: self.known_or_none(self.data.greeting),
            farewell: self.known_or_none(self.data.goodbye),
            hour: by_name(&self.s, "GameHour"),
            days: by_name(&self.s, "GameDaysPassed"),
            time_scale: by_name(&self.s, "TimeScale"),
            money: self.known_or_none(Some(CAPS)),
            hit_line: by_name(&self.s, CRIES[0]),
            death_line: by_name(&self.s, CRIES[1]),
            fight_line: by_name(&self.s, CRIES[2]),
            start_quest: by_name(&self.s, &self.scope.start_quest),
            start_place: self.s.known_form(self.scope.start_room).ok_or("the room to begin in is not part of it")?,
            fists: self.known_or_none(Some(FISTS)),
            pin: self.known_or_none(Some(PIN)),
        };
        Ok(())
    }
}

fn event(code: u16) -> Option<Event> {
    Some(match code {
        0x00 => Event::GameMode,
        0x01 => Event::MenuMode,
        0x02 => Event::OnActivate,
        0x03 => Event::OnAdd,
        0x04 => Event::OnEquip,
        0x05 => Event::OnUnequip,
        0x06 => Event::OnDrop,
        0x07 => Event::SayToDone,
        0x08 => Event::OnHit,
        0x09 => Event::OnHitWith,
        0x0a => Event::OnDeath,
        0x0b => Event::OnMurder,
        0x0c => Event::OnCombatEnd,
        0x0f => Event::OnPackageStart,
        0x10 => Event::OnPackageDone,
        0x11 => Event::ScriptEffectStart,
        0x12 => Event::ScriptEffectFinish,
        0x13 => Event::ScriptEffectUpdate,
        0x14 => Event::OnPackageChange,
        0x15 => Event::OnLoad,
        0x17 => Event::OnSell,
        0x18 => Event::OnTrigger,
        0x19 => Event::OnStartCombat,
        0x1a => Event::OnTriggerEnter,
        0x1b => Event::OnTriggerLeave,
        0x1e => Event::OnReset,
        0x1f => Event::OnOpen,
        0x20 => Event::OnClose,
        0x21 => Event::OnGrab,
        0x22 => Event::OnRelease,
        0x23 => Event::OnDestructionStageChange,
        0x24 => Event::OnFire,
        _ => return None,
    })
}

/// The words of a text that was written as a page: its marks go, and a line that was nothing but a mark is an empty one.
fn without_marks(t: &str) -> String {
    let mark = |s: &str| {
        let s = s.trim().trim_matches('/').trim().to_ascii_lowercase();
        ["p", "div", "br"].into_iter().find(|m| *m == s)
    };
    let (mut out, mut rest, mut any) = (String::with_capacity(t.len()), t, false);
    while let Some(from) = rest.find('<') {
        let to = rest[from..].find('>').map(|n| from + n);
        out.push_str(&rest[..from]);
        let Some((to, m)) = to.and_then(|to| Some((to, mark(&rest[from + 1..to])?))) else {
            out.push('<');
            rest = &rest[from + 1..];
            continue;
        };
        any = true;
        if m == "br" {
            out.push_str("\r\n");
        }
        rest = &rest[to + 1..];
    }
    out.push_str(rest);
    if any { out.trim().to_string() } else { t.to_string() }
}

fn topic_name(s: &mut Story, d: Option<&fnv_game::data::TopicDef>) -> Text {
    s.text(d.and_then(|d| d.name.as_deref()).map(shown_text).as_deref().unwrap_or(""))
}

fn response_text(s: &mut Story, r: &fnv_game::data::Response) -> Text {
    s.text(&shown_text(&r.text))
}

fn line_prompt(s: &mut Story, d: &fnv_game::data::InfoDef) -> Text {
    s.text(d.prompt.as_deref().map(shown_text).as_deref().unwrap_or(""))
}

/// Dialogue text as it is shown: without acting notes in curly brackets, following NVForever's `shown_text`.
/// A stray `}` is dropped; `{` runs to the first `}`, or else the first `)`, or else the end. Square brackets stay.
pub(super) fn shown_text(t: &str) -> String {
    let mut out = String::with_capacity(t.len());
    let mut rest = t;
    while let Some(i) = rest.find(['{', '}']) {
        out.push_str(&rest[..i]);
        if rest[i..].starts_with('}') {
            rest = &rest[i + 1..];
            continue;
        }
        let note = &rest[i + 1..];
        rest = match note.find('}').or_else(|| note.find(')')) {
            Some(j) => &note[j + 1..],
            None => "",
        };
    }
    out.push_str(rest);
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use fnv_game::chargen::SpecialSheet;
    use fnv_game::levelup::PerkSheet;
    use rand_chacha::rand_core::{RngCore, SeedableRng};

    #[test]
    fn acting_notes_in_curly_brackets_are_not_shown() {
        for (raw, shown) in [
            ("{warm}Welcome to the yard.", "Welcome to the yard."),
            ("Bring the clay, {pause} please. {Firm}", "Bring the clay, please."),
            ("[PASSED] {Quiet, hurried}Fine.", "[PASSED] Fine."),
            ("{Gruff}Set it down. {softly)Near the bench!", "Set it down. Near the bench!"),
            ("{pleased}}Are you sure?", "Are you sure?"),
            ("Wait {unfinished", "Wait"),
            ("[A bell rings.]", "[A bell rings.]"),
            ("  Open the door.  ", "Open the door."),
            ("{Coughs}", ""),
        ] {
            assert_eq!(shown_text(raw), shown, "{raw:?}");
        }
    }

    #[test]
    fn a_hat_is_not_the_upper_body() {
        assert_eq!(places(1 << 10), 1 << 10, "the hat keeps its own place");
        assert_eq!(places(1 << 2) & places(1 << 10), 0, "a hat and a coat share no place");
    }

    #[test]
    fn no_two_places_fall_on_one() {
        assert_eq!(places(0), 0);
        for a in 0..20 {
            for b in 0..20 {
                assert_eq!(places(1 << a) & places(1 << b), if a == b { 1 << a } else { 0 }, "places {a} and {b}");
            }
        }
        for place in 0..20 {
            assert_eq!(places(!(1 << place)), story::EVERY_PLACE & !(1 << place), "all but {place}");
        }
        assert_eq!(places(u32::MAX), story::EVERY_PLACE, "nothing above the twenty places");
    }

    #[test]
    fn dialogue_texts_in_story_file_have_no_acting_notes() {
        let mut s = Story::new();
        let topic_def = fnv_game::data::TopicDef {
            form: FormId(1),
            edid: None,
            name: Some("{warm}About the kiln".into()),
            topic_type: 0,
            flags: 0,
            priority: 50.0,
            quests: vec![],
            removed_quests: vec![],
            shared_infos: vec![],
            dumb_response: None,
            order: (0, 0),
        };
        let resp = fnv_game::data::Response {
            number: 1,
            emotion: 0,
            emotion_value: 0,
            sound: None,
            use_emotion_animation: false,
            text: "Set it {pause}by the door. {softly)Wait.".into(),
            notes: String::new(),
            speaker_idle: None,
            listener_idle: None,
        };
        let info = fnv_game::data::InfoDef {
            quest: None,
            speaker: None,
            conditions: vec![],
            begin: None,
            end: None,
            topic: None,
            say_once: false,
            goodbye: false,
            response_chars: vec![],
            record_flags: 0,
            info_type: 0,
            next_speaker: 0,
            flags: 0,
            prompt: Some("{quiet}Ask about clay".into()),
            responses: vec![resp.clone()],
            choices: vec![],
            link_from: vec![],
            follow_ups: vec![],
            add_topics: vec![],
            challenge_form: None,
            challenge_difficulty: None,
            has_previous: false,
            previous: None,
            previous_topic: None,
        };
        let name = topic_name(&mut s, Some(&topic_def));
        let text = response_text(&mut s, &resp);
        let prompt = line_prompt(&mut s, &info);
        s.topics.push(Topic { form: 1, name, ..Default::default() });
        s.responses.push(Response { text, ..Default::default() });
        s.lines.push(Line { form: 2, topic: 1, prompt, responses: 1, ..Default::default() });
        let b = s.bytes();
        let u32_at = |at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize;
        let u16_at = |at: usize| usize::from(u16::from_le_bytes([b[at], b[at + 1]]));
        let (texts, letters) = (u32_at(16), u32_at(16 + 8));
        let read_text = |idx: usize| {
            let off = letters + u32_at(texts + 4 * idx);
            let end = b[off..].iter().position(|&c| c == 0).unwrap();
            std::str::from_utf8(&b[off..off + end]).unwrap().to_string()
        };
        let t_off = u32_at(16 + 8 * 14);
        let l_off = u32_at(16 + 8 * 15);
        let r_off = u32_at(16 + 8 * 16);
        assert_eq!(read_text(u16_at(t_off + 2)), "About the kiln");
        assert_eq!(read_text(u16_at(r_off)), "Set it by the door. Wait.");
        assert_eq!(read_text(u16_at(l_off + 10)), "Ask about clay");
    }

    #[test]
    fn marks_of_a_page_are_no_words() {
        for (page, words) in [
            ("<div>\r\nThe kiln is hot.\r\n<p>\r\nThe clay is not.</p></div>", "The kiln is hot.\r\n\r\nThe clay is not."),
            ("One<br>two<BR/>three", "One\r\ntwo\r\nthree"),
            ("<laughs> Not <Lie> at 3 < 4 > 2 <p", "<laughs> Not <Lie> at 3 < 4 > 2 <p"),
            ("", ""),
        ] {
            assert_eq!(without_marks(page), words);
        }
    }

    /// 21.8 and 21.9, with the player's own game: FNVPS2_GAME=<folder> cargo test --release -p gamedata --lib offered -- --ignored
    #[test]
    #[ignore = "needs the game"]
    fn offered_is_what_nvforever_offers() {
        let folder = std::env::var("FNVPS2_GAME").expect("set FNVPS2_GAME");
        let game = crate::Game::open_base(std::path::Path::new(&folder)).unwrap();
        let tales = game.tales().unwrap();
        let s = tales.make(&Scope::opening()).unwrap().story;
        let id = |f: Form| s.forms[f as usize].id;
        let (me, place) = (s.known_form(FormId::PLAYER_REF.0).unwrap(), s.places[0].form);
        let mut ours = storycheck::Play::new(&s.bytes()).unwrap();
        ours.enter(place);
        let world = World::new(&tales.people.forms, &tales.refs, SimConfig::default());
        let mut theirs = Game::new(&tales.data, world, GameConfig::default());
        let mut chance = rand_chacha::ChaCha8Rng::seed_from_u64(218);
        let mut below = |n: u32| chance.next_u32() % n;
        // Traits too, and those that only a script gives: each by its first rank.
        let ranks: Vec<Form> = s.perks.iter().map(|p| p.form).filter(|f| s.perks.iter().all(|p| p.next != *f)).collect();
        let (mut had, mut most, mut seen) = (BTreeSet::new(), 0, BTreeSet::new());
        let whole = |perk: Form| s.odds.iter().all(|o| o.perk != perk || o.point != odds::UNKNOWN);
        let arms: Vec<Form> = s.items.iter().filter(|i| SKILLS.contains(&i.skill)).map(|i| i.form).collect();
        let foes: Vec<Form> = s.placed.iter().filter(|p| s.forms[p.base as usize].kind == Kind::Person as u8 && p.form != me).map(|p| p.form).collect();
        let points: Vec<u8> = s.odds.iter().map(|o| o.point).filter(|p| *p != odds::UNKNOWN).collect::<BTreeSet<_>>().into_iter().collect();
        let mut changed = BTreeMap::<u8, u32>::new();
        for round in 0..1000 {
            let female = below(2) == 1;
            ours.set_sex(female.into());
            theirs.player.female = Some(female);
            ranks.iter().for_each(|&perk| ours.set_perk(perk, 0));
            theirs.player.perks.clear();
            theirs.sync_perk_abilities();
            theirs.sync_abilities(FormId::PLAYER_REF);
            let special: [i32; 7] = std::array::from_fn(|_| 1 + below(10) as i32);
            SPECIAL.zip(special).for_each(|(v, to)| ours.set_value(me, v.into(), to as f32));
            SpecialSheet::new(special).apply(&mut theirs);
            // In every second round only such as the engine knows all of.
            let some: Vec<Form> = ranks.iter().copied().filter(|&p| round % 2 == 0 || s.perks.iter().filter(|k| id(k.form) == id(p)).all(|k| whole(k.form))).collect();
            for _ in 0..below(16) {
                let perk = some[below(some.len() as u32) as usize];
                if s.perks[s.forms[perk as usize].index as usize].quest != 0 { continue; } // its script opens a page
                ours.set_perk(perk, 1);
                let held = theirs.player.perks.entry(FormId(id(perk))).or_insert(0);
                *held = (*held + 1).min(tales.data.perks[&FormId(id(perk))].ranks.max(1));
            }
            // What they do to the attributes counts for what is asked.
            theirs.sync_perk_abilities();
            theirs.sync_abilities(FormId::PLAYER_REF);
            // After them: here a skill follows its attribute, and what is written there does not.
            for v in SKILLS {
                let to = below(101);
                ours.set_value(me, v.into(), to as f32);
                theirs.extra.entry(FormId::PLAYER_REF).or_default().actor_values.insert(v, to.into());
            }
            let level = 1 + round / 125;
            while ours.level() < level { ours.award(1000.0); }
            // What the perks make of a number, with this weapon and against this one.
            if round % 2 == 1 {
                for _ in 0..40 {
                    let (point, arm, foe) = (points[below(points.len() as u32) as usize], arms[below(arms.len() as u32) as usize], foes[below(foes.len() as u32) as usize]);
                    let value = f64::from(8 + below(100)) / 4.0;
                    let (its, _) = theirs.entry_point_with_other(FormId::PLAYER_REF, point, &[Some(FormId(id(arm))), Some(FormId(id(foe)))], Some(FormId(id(foe))), value);
                    let (times, plus) = ours.odds_against(point.into(), arm, foe);
                    let got = value * f64::from(times) + f64::from(plus);
                    assert!((got - its).abs() < 1e-3 * its.abs().max(1.0), "round {round}, point {point}, {:08x} against {:08x}: ours {got}, theirs {its}, of {value}, {:?}", id(arm), id(foe), theirs.player.perks);
                    *changed.entry(point).or_default() += u32::from(its != value);
                }
            }
            theirs.player.level = Some(level);
            theirs.sync_player_level();
            let mine: Vec<u32> = (0..s.perks.len()).map(|i| ours.offers(i as i32)).filter(|f| *f != 0).map(id).collect();
            let sheet = PerkSheet::of_player(&mut theirs, level);
            let its: Vec<u32> = sheet.perks.iter().zip(&sheet.available).filter(|(_, a)| **a).map(|(f, _)| f.0).collect();
            let name = |v: &[u32], w: &[u32]| v.iter().filter(|f| !w.contains(f)).map(|f| format!("{f:08x}")).collect::<Vec<_>>();
            assert_eq!(mine, its, "round {round}, level {level}, woman {female}: ours alone {:?}, theirs alone {:?}", name(&mine, &its), name(&its, &mine));
            most = most.max(mine.len());
            seen.extend(mine.iter().copied());
            had.extend(theirs.player.perks.keys().copied());
        }
        println!("numbers changed, by point: {changed:?}");
        let early: Vec<_> = s.perks.iter().filter(|p| p.flags & 4 != 0 && p.level == 2).map(|p| (format!("{:08x}", id(p.form)), ours.use_of(p.form))).collect();
        println!("of level 2, and whether they do nothing, a part or all: {early:?}");
        // Those that the engine asks for (`use_of`).
        for p in [0, 2, 9, 10, 34, 37, 38, 43, 56, 59] {
            assert!(changed.get(&p).is_some_and(|n| *n >= 20), "point {p} was hardly asked: {changed:?}");
        }
        println!("{} perks were offered to somebody, {} were had, {most} at once", seen.len(), had.len());
        assert!(seen.len() >= 35 && had.len() >= 30);
    }

    /// 22.4 for the functions that change a value, with the player's own game (as `offered`): every value of the player and of somebody else, a row of calls
    /// by chance on each, and after every one what the three questions answer. Where the two are known to differ, it says why.
    #[test]
    #[ignore = "needs the game"]
    fn values_change_as_nvforevers() {
        use fnv_game::functions::Ctx;
        use fnv_script::vm::{ArgValue, Value};
        let folder = std::env::var("FNVPS2_GAME").expect("set FNVPS2_GAME");
        let game = crate::Game::open_base(std::path::Path::new(&folder)).unwrap();
        let tales = game.tales().unwrap();
        let s = tales.make(&Scope::opening()).unwrap().story;
        let bytes = s.bytes();
        let id = |f: Form| s.forms[f as usize].id;
        let me = s.known_form(FormId::PLAYER_REF.0).unwrap();
        let person = |p: &&story::Placed| s.forms[p.base as usize].kind == Kind::Person as u8 && p.form != me && s.persons[s.forms[p.base as usize].index as usize].flags & 2 == 0;
        let other = s.placed.iter().find(person).unwrap().form;
        let mut chance = rand_chacha::ChaCha8Rng::seed_from_u64(224);
        let mut below = |n: u32| chance.next_u32() % n;
        let ask = |ours: &mut storycheck::Play, theirs: &mut Game, name: &str, who: Form, value: u16, by: Option<f32>| {
            let with: Vec<f32> = [f32::from(value)].into_iter().chain(by).collect();
            let of = storycheck::For { me: who, other: 0, instance: NO_INSTANCE };
            let args: Vec<ArgValue> = [ArgValue::Enum(value)].into_iter().chain(by.map(|b| ArgValue::Value(Value::Num(b.into())))).collect();
            let ctx = Ctx { unit: "a test".into(), opcode: tales.data.table.by_name(name).unwrap(), on: Some(FormId(id(who))), self_ref: None, action_ref: None, quest: None, inst: None, in_condition: false };
            (f64::from(ours.call(name, Some(who), &with, of).0), theirs.call_function(&ctx, &args).num())
        };
        let (mut different, mut asked) = (BTreeMap::<(bool, u16), String>::new(), 0);
        for round in 0..6 {
            for who in [me, other] {
                for value in 0..77u16 {
                    let world = World::new(&tales.people.forms, &tales.refs, SimConfig::default());
                    let mut theirs = Game::new(&tales.data, world, GameConfig::default());
                    let mut ours = storycheck::Play::new(&bytes).unwrap();
                    let questions = ["GetActorValue", "GetBaseActorValue", "GetPermanentActorValue"];
                    let mut row = String::new();
                    'calls: for step in 0..6 {
                        if step > 0 {
                            let what = ["SetActorValue", "ModActorValue", "DamageActorValue", "RestoreActorValue"][below(4) as usize];
                            let by = below(9) as f32 + 1.0;
                            ask(&mut ours, &mut theirs, what, who, value, Some(by));
                            row += &format!(" {what} {by}");
                        }
                        for (k, q) in questions.into_iter().enumerate() {
                            let (a, mut b) = ask(&mut ours, &mut theirs, q, who, value, None);
                            // The rads and the three of hardcore grow by damage there; nobody is ill here.
                            if matches!(value, 54 | 73..=75) { continue }
                            // Of others we do not keep apart what damage took from them; and karma and experience are single numbers.
                            if (k == 2 && who != me) || (k > 0 && matches!(value, 23 | 24)) { continue }
                            if (value == 23 && (row.contains("Damage") || row.contains("Set"))) || (who != me && row.contains("Mod") && row.contains("Damage")) { continue }
                            // Numbers that the engine there works out, and that no rule and no script here asks for.
                            if matches!(value, 2 | 3 | 14 | 17 | 19 | 20 | 22 | 56) || (who != me && matches!(value, 12 | 13 | 15 | 46)) { continue }
                            // The player's own numbers have ends here, for scripts too.
                            if who == me && k == 0 {
                                b = match value { 5..=11 => b.clamp(1.0, 10.0), 32..=45 => b.clamp(0.0, 100.0), 12 | 16 => b.max(0.0), _ => b };
                            }
                            if value == 16 && b <= 0.0 { break 'calls } // dead
                            asked += 1;
                            if (a - b).abs() > 1e-2 {
                                different.entry((who == me, value)).or_insert_with(|| format!("round {round}:{row}: {q} {a}, theirs {b}"));
                            }
                        }
                    }
                }
            }
        }
        for ((player, value), how) in &different {
            println!("{} {value}: {how}", if *player { "player" } else { "other" });
        }
        println!("{asked} answers");
        assert!(asked > 9_000 && different.is_empty());
    }

    /// 21.11, with the player's own game: who goes through the pages at the town's edge (001164A3) and changes nothing is who they were: level, experience,
    /// attributes, skills with the points spent on them, marks, perks and traits; and the attributes are asked for once, with all their points given.
    #[test]
    #[ignore = "needs the game"]
    fn the_revision_keeps_what_there_is() {
        let folder = std::env::var("FNVPS2_GAME").expect("set FNVPS2_GAME");
        let game = crate::Game::open_base(std::path::Path::new(&folder)).unwrap();
        let s = game.tales().unwrap().make(&Scope::opening()).unwrap().story;
        let (me, asks) = (s.known_form(FormId::PLAYER_REF.0).unwrap(), s.known_form(0x0011_64A3).unwrap());
        let i = s.forms[me as usize].index as usize;
        let kind = s.placed[i].base;
        assert_ne!(s.persons.iter().find(|p| p.form == kind).unwrap().name, 0, "no name is offered");
        let mut p = storycheck::Play::new(&s.bytes()).unwrap();
        p.enter(s.places[0].form);
        for (v, to) in SPECIAL.zip([8, 7, 5, 5, 5, 5, 5]) { p.set_value(me, v.into(), to as f32) }
        for (i, v) in [32, 40, 41].into_iter().enumerate() { p.set_tag(i as i32, v) }
        // One trait and one perk of each second kind, so that some of those are there that the script names.
        for k in s.perks.iter().filter(|k| k.flags & 5 != 0 && k.quest == 0).step_by(2) { p.set_perk(k.form, 1) }
        p.award(900.0);
        for v in SKILLS { let now = p.value(me, v.into()); p.set_value(me, v.into(), now + 3.0) }
        let is = |p: &storycheck::Play| (p.level(), (0..77).filter(|v| *v != 16).map(|v| p.value(me, v)).collect::<Vec<_>>(), (0..4).map(|i| p.tag(i)).collect::<Vec<_>>());
        let before = is(&p);
        let has = |p: &mut storycheck::Play| s.perks.iter().map(|k| p.call("HasPerk", Some(me), &[k.form.into()], storycheck::For { me, other: 0, instance: NO_INSTANCE }).0).collect::<Vec<_>>();
        let perks = has(&mut p);
        p.call("MoveTo", Some(asks), &[me.into()], storycheck::For { me: asks, other: me, instance: NO_INSTANCE });
        p.activate(asks, me);
        let (mut pages, mut boxes) = (vec![], 0);
        for _ in 0..400 {
            p.tick(0.05);
            match p.menu() {
                0 => {}
                1001 => { boxes += 1; p.press(boxes); p.close_menu(); } // the second button: anew; then the third: done
                page => {
                    let sum: f32 = SPECIAL.map(|v| p.value(me, v.into())).sum();
                    pages.push((page, p.now(storycheck::Now::AttributePoints), sum));
                    if [1048, 1074].contains(&page) { assert_eq!(is(&p), before, "before page {page}") }
                    p.close_menu();
                }
            }
            if boxes == 2 && p.menu() == 0 { break }
        }
        println!("{pages:?}");
        assert_eq!(boxes, 2, "{pages:?}");
        assert_eq!(pages.iter().map(|p| p.0).collect::<Vec<_>>(), [1036, 1074, 1048, 1084]);
        assert_eq!((is(&p), has(&mut p)), (before, perks));
    }
}
