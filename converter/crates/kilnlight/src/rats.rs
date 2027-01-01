//! A small fight: when the kiln burns, three rats of clay leave the warm wall and hold the yard. One has a peg gun and an iron.

use crate::tale::{done, shop, BOARDS, IRON, LUMPS};
use room::Mesh;
use story::small::{call, id, n, person, script};
use story::{throw, Block, Script, Throw, Event, Goal, Item, Kind, Op, Person, Placed, Quest, Stage, Story, Thing, Weapon, Wear, NO_BODY, NO_INSTANCE};

pub mod more {
    pub const RATS: [u32; 3] = [140, 141, 142];
    pub const RAT_KIND: u32 = 143;
    pub const PEG_GUN: u32 = 144;
    pub const PEGS: u32 = 145;
    pub const POKER: u32 = 146;
    pub const HANDS: u32 = 147;
    pub const JAR: u32 = 148;
    pub const JAR_KIND: u32 = 149;
    pub const SHARDS: u32 = 150;
    pub const HUNT: u32 = 151;
    pub const BREAD: u32 = 152;
    /// The fourth, and what it is about.
    pub const SLY: u32 = 153;
    pub const QUIET: u32 = 154;
    /// The fifth has seen many blows.
    pub const OLD: u32 = 155;
    pub const OLD_KIND: u32 = 156;
    /// What is thrown at the last two.
    pub const BOMB: u32 = 157;
    pub const NEST: [u32; 2] = [158, 159];
    pub const NEST_KIND: u32 = 160;
}

/// The parts of the models for these, the same in every room.
pub const PEG_GUN_PART: u16 = 3;
pub const POKER_PART: u16 = 4;
pub const JAR_PART: u16 = 5;
pub const SHARDS_PART: u16 = 6;
pub const BOMB_PART: u16 = 7;
/// A small bag, for what the player puts down.
pub const SACK_PART: u16 = 8;
/// The body of the rats.
pub const RAT: u16 = 3;

const BLOW: u8 = 2;
const PISTOL: u8 = 4;
const HANDS: u8 = 1;
/// The skills with guns and with hand weapons, as values of a person.
const GUNS: u16 = 41;
const MELEE: u16 = 38;

const OFF: u16 = 1;
const CREATURE: u8 = 4;

pub fn add(s: &mut Story) {
    let [me, back, kiln_quest, hunt] = [id::ME, id::YARD, id::QUEST, more::HUNT].map(|i| s.form(i));
    let item = |s: &mut Story, id: u32, name: &str, i: Item| {
        let form = s.define(id, Kind::Item, s.items.len());
        let name = s.text(name);
        s.items.push(Item { form, name, instance: NO_INSTANCE, ..i });
        form
    };
    s.settings.sack = SACK_PART;
    let pegs = item(s, more::PEGS, "Clay pegs", Item { kind: 4, value: 1, ..Default::default() });
    let gun = item(s, more::PEG_GUN, "The peg gun", Item { kind: 1, value: 20, weight: 2.0, damage: 14, rounds: 6, seconds: 0.45, ammo: pegs, skill: GUNS, ..Default::default() });
    let poker = item(s, more::POKER, "The poker", Item { kind: 1, value: 4, weight: 3.0, damage: 12, seconds: 0.8, skill: MELEE, ..Default::default() });
    let hands = item(s, more::HANDS, "Bare hands", Item { kind: 1, damage: 2, seconds: 0.7, ..Default::default() });
    let first_dose = s.dose(30);
    let bread = item(s, more::BREAD, "Salt bread", Item { kind: 3, value: 2, weight: 0.5, seconds: 0.0, first_dose, doses: 1, ..Default::default() });
    let weapon = Weapon { pellets: 1, uses: 1, reach: 100, chance: 1.0, critical: 5, part: NO_BODY, ..Default::default() };
    s.weapons.push(Weapon { item: gun, kind: PISTOL, range: 3000, spread: 0.4, reload: 1.3, part: PEG_GUN_PART, ..weapon });
    s.weapons.push(Weapon { item: poker, kind: BLOW, part: POKER_PART, ..weapon });
    s.weapons.push(Weapon { item: hands, kind: HANDS, ..weapon });
    s.known.fists = hands;
    s.wears.push(Wear { item: gun, health: 200, costs: [1.0, 0.2], ..Default::default() });
    s.wears.push(Wear { item: poker, health: 100, costs: [1.0, 0.2], ..Default::default() });

    let rat = person(s, more::RAT_KIND, "A clay rat");
    let rat_kind = rat.form;
    s.persons.push(Person {
        flags: CREATURE, health: 24, damage: 7, reach: 22, aggression: 2, confidence: 4, assistance: 1, experience: 10, alarm: 700, pause: 110,
        strikes: 35, body: RAT, ..rat
    });
    let jar_kind = s.define(more::JAR_KIND, Kind::Thing, s.things.len());
    let name = s.text("A cracked jar");
    s.things.push(Thing { form: jar_kind, name, kind: 7, ..Default::default() });

    let jar = s.form(more::JAR);
    let rats = more::RATS.map(|i| s.form(i));
    // The one with the peg gun hits the jar, and it breaks.
    let shards = s.form(more::SHARDS);
    let breaks = s.place(&call(call(call(n(), Some(jar), "Disable", &[]), Some(shards), "Enable", &[]), None, "SetObjectiveCompleted", &[i32::from(hunt), 10, 1]));
    let jar_script = script(s, 0, 0, &[(Event::OnHitWith, gun, breaks)]);
    let jar_instance = s.instance(jar_script, jar);
    // The last of the three ends it.
    let mut all = n();
    for (i, &r) in rats.iter().enumerate() {
        all = all.int(i32::from(r)).call("GetDead", 0, true);
        if i > 0 {
            all = all.op(Op::And);
        }
    }
    let go = all.jump(Op::JumpIfNot);
    all.append(&call(n(), None, "SetStage", &[i32::from(hunt), 20]));
    all.land(go);
    let dies = s.place(&all);
    let rat_script = script(s, 0, 0, &[(Event::OnDeath, 0, dies)]);

    let mut stand = |id: u32, p: Placed| {
        let form = s.define(id, Kind::Placed, s.placed.len());
        s.placed.push(Placed { form, place: back, count: 1, ..p });
    };
    let still = Placed { instance: NO_INSTANCE, model: NO_BODY, flags: OFF, ..Default::default() };
    stand(more::JAR, Placed { base: jar_kind, kind: 7, instance: jar_instance, flags: 0, at: JAR_AT, model: JAR_PART, middle: [JAR_AT[0], JAR_AT[1], JAR_AT[2] + 14.0], size: 18.0, ..still });
    stand(more::SHARDS, Placed { kind: 0, at: JAR_AT, model: SHARDS_PART, ..still });
    for (i, [x, y]) in [[-400.0, -250.0], [-300.0, -310.0], [-430.0, -60.0]].into_iter().enumerate() {
        let form = s.define(more::RATS[i], Kind::Placed, s.placed.len());
        let instance = s.instance(rat_script, form);
        s.placed.push(Placed { form, place: back, count: 1, base: rat_kind, kind: 1, at: [x, y, 0.0], turn: [0.0, 0.0, 1.5], instance, ..still });
    }

    // It begins when the kiln burns.
    let mut waits = n().int(i32::from(kiln_quest)).call("GetStage", 1, false).int(30).op(Op::Ge).int(i32::from(hunt)).call("GetStage", 1, false).int(10).op(Op::Lt).op(Op::And);
    let go = waits.jump(Op::JumpIfNot);
    waits.append(&call(n(), None, "SetStage", &[i32::from(hunt), 10]));
    waits.land(go);
    let waits = s.place(&waits);
    let hunt_script = script(s, 1, 0, &[(Event::GameMode, 0, waits)]);
    let instance = s.instance(hunt_script, hunt);
    let gives = [(gun, 1), (pegs, 30), (poker, 1), (bread, 3)].iter().fold(n(), |p, &(what, many)| call(p, Some(me), "AddItem", &[i32::from(what), many]));
    let armed = call(gives, Some(me), "EquipItem", &[i32::from(gun)]);
    let begins = rats.iter().fold(armed, |p, &r| call(p, Some(r), "Enable", &[]));
    let shown = [10, 20].iter().fold(begins, |p, &g| call(p, None, "SetObjectiveDisplayed", &[i32::from(hunt), g, 1]));
    let begins = s.place(&shown);
    let ends = s.place(&call(call(n(), None, "SetObjectiveCompleted", &[i32::from(hunt), 20, 1]), None, "RewardXP", &[50]));
    let quest = s.quests.len();
    s.define(more::HUNT, Kind::Quest, quest);
    let first_stage = s.stages.len() as u16;
    for (number, flags, result) in [(10, 0, begins), (20, 1, ends)] {
        s.stages.push(Stage { number, flags, result, quest: quest as u16, ..Default::default() });
    }
    let first_goal = s.goals.len() as u16;
    for (number, text) in [(10, "Try the peg gun on the cracked jar"), (20, "Drive three clay rats out of the yard")] {
        let text = s.text(text);
        s.goals.push(Goal { number, text, ..Default::default() });
    }
    let name = s.text("Rats in the yard");
    s.quests.push(Quest { form: hunt, name, instance, priority: 40, flags: 1, first_stage, stages: 2, first_goal, goals: 2, delay: 0.5, ..Default::default() });
}

/// When the three are gone and the player goes softly, a fourth comes out: it gnaws at the far wall, its back to the door, and is to be struck by
/// somebody who still crouches.
pub fn add_the_sly_one(s: &mut Story) {
    let [me, back, hunt, sly, quiet] = [id::ME, id::YARD, more::HUNT, more::SLY, more::QUIET].map(|i| s.form(i));
    let mut struck = n().int(i32::from(me)).call("IsSneaking", 0, true);
    let go = struck.jump(Op::JumpIfNot);
    struck.append(&call(n(), None, "SetStage", &[i32::from(quiet), 20]));
    struck.land(go);
    let struck = s.place(&struck);
    let rat_script = script(s, 0, 0, &[(Event::OnHit, 0, struck)]);
    let base = s.form(more::RAT_KIND);
    let form = s.define(more::SLY, Kind::Placed, s.placed.len());
    let instance = s.instance(rat_script, form);
    s.placed.push(Placed { form, place: back, count: 1, base, kind: 1, at: [-400.0, -200.0, 0.0], turn: [0.0, 0.0, 4.71], instance, model: NO_BODY, flags: OFF, ..Default::default() });

    let mut waits = n().int(i32::from(hunt)).call("GetStage", 1, false).int(20).op(Op::Ge).int(i32::from(quiet)).call("GetStage", 1, false).int(10).op(Op::Lt).op(Op::And);
    waits = waits.int(i32::from(me)).call("IsSneaking", 0, true).op(Op::And);
    let go = waits.jump(Op::JumpIfNot);
    waits.append(&call(n(), None, "SetStage", &[i32::from(quiet), 10]));
    waits.land(go);
    let waits = s.place(&waits);
    let quest_script = script(s, 1, 0, &[(Event::GameMode, 0, waits)]);
    let instance = s.instance(quest_script, quiet);
    let begins = s.place(&call(call(n(), Some(sly), "Enable", &[]), None, "SetObjectiveDisplayed", &[i32::from(quiet), 10, 1]));
    let ends = s.place(&call(call(n(), None, "SetObjectiveCompleted", &[i32::from(quiet), 10, 1]), None, "RewardXP", &[20]));
    let quest = s.quests.len();
    s.define(more::QUIET, Kind::Quest, quest);
    let first_stage = s.stages.len() as u16;
    for (number, flags, result) in [(10, 0, begins), (20, 1, ends)] {
        s.stages.push(Stage { number, flags, result, quest: quest as u16, ..Default::default() });
    }
    let first_goal = s.goals.len() as u16;
    let text = s.text("Creep up on the rat at the far wall");
    s.goals.push(Goal { number: 10, text, ..Default::default() });
    let name = s.text("The sly one");
    s.quests.push(Quest { form: quiet, name, instance, priority: 30, flags: 1, first_stage, stages: 2, first_goal, goals: 1, delay: 0.5, ..Default::default() });
}

/// When the fourth was struck, its grandmother comes: she takes much, and teaches why one holds the poker up.
pub fn add_the_old_one(s: &mut Story) {
    let (back, rat, sly) = (s.form(id::YARD), s.form(more::RAT_KIND), s.form(more::SLY));
    let young = s.persons[s.forms[rat as usize].index as usize];
    let kind = s.define(more::OLD_KIND, Kind::Person, s.persons.len());
    let name = s.text("An old clay rat");
    s.persons.push(Person { form: kind, name, health: 90, experience: 20, ..young });
    let old = s.define(more::OLD, Kind::Placed, s.placed.len());
    s.placed.push(Placed { form: old, place: back, count: 1, base: kind, kind: 1, at: [-300.0, -310.0, 0.0], turn: [0.0, 0.0, 1.5], instance: NO_INSTANCE, model: NO_BODY, flags: OFF, ..Default::default() });
    // She comes when the sly one is dead.
    let comes = s.place(&call(n(), Some(old), "Enable", &[]));
    let i = s.instances[s.placed[s.forms[sly as usize].index as usize].instance as usize].script as usize;
    let had = s.scripts[i];
    let strikes = s.blocks[had.first_block as usize];
    let first_block = s.blocks.len() as u16;
    s.blocks.extend([strikes, Block { event: Event::OnDeath as u16, filter: 0, code: comes }]);
    s.scripts[i] = Script { first_block, blocks: 2, ..had };
}

/// What is left in the yard: two that sleep in a corner, and three pots of kiln powder with a wick, which one gets when the old one is dead.
pub fn add_the_nest(s: &mut Story) {
    let [me, back, rat, old] = [id::ME, id::YARD, more::RAT_KIND, more::OLD].map(|i| s.form(i));
    let bomb = s.define(more::BOMB, Kind::Item, s.items.len());
    let name = s.text("A pot with a wick");
    s.items.push(Item { form: bomb, name, kind: 1, value: 5, weight: 0.5, damage: 1, seconds: 0.9, instance: NO_INSTANCE, ..Default::default() });
    s.weapons.push(Weapon { item: bomb, kind: 9, pellets: 1, uses: 1, reach: 100, chance: 1.0, part: BOMB_PART, ..Default::default() });
    // The numbers of a small pot: nothing here comes from a game.
    s.throws.push(Throw { item: bomb, way: throw::ROLLS, flags: throw::WOUND, speed: 900, falls: 1.0, fuse: 1.8, jumps: 1.0, damage: 70, radius: 260, force: 80, sound: 1, ..Default::default() });

    let young = s.persons[s.forms[rat as usize].index as usize];
    let kind = s.define(more::NEST_KIND, Kind::Person, s.persons.len());
    let name = s.text("A sleepy clay rat");
    s.persons.push(Person { form: kind, name, aggression: 0, assistance: 0, ..young });
    let nest = more::NEST.map(|i| s.define(i, Kind::Placed, 0));
    for (form, x) in nest.into_iter().zip([-420.0, -360.0]) {
        s.forms[form as usize].index = s.placed.len() as u16;
        s.placed.push(Placed { form, place: back, count: 1, base: kind, kind: 1, at: [x, -330.0, 0.0], turn: [0.0, 0.0, 1.5], instance: NO_INSTANCE, model: NO_BODY, flags: OFF, ..Default::default() });
    }
    let comes = nest.iter().fold(call(n(), Some(me), "AddItem", &[i32::from(bomb), 3]), |p, &r| call(p, Some(r), "Enable", &[]));
    let comes = s.place(&comes);
    let dies = script(s, 0, 0, &[(Event::OnDeath, 0, comes)]);
    let instance = s.instance(dies, old);
    s.placed[s.forms[old as usize].index as usize].instance = instance;
}

/// On the bench in the yard.
const JAR_AT: [f32; 3] = [220.0, 226.0, 41.0];

pub fn parts() -> Vec<Vec<Mesh>> {
    vec![peg_gun(), poker(), jar(false), jar(true), bomb(), sack()]
}

/// Barrels along x with the sights up y, clubs along y: so the game's weapons lie, too.
fn peg_gun() -> Vec<Mesh> {
    let mut s = shop();
    s.block(IRON, [2.0, -0.6, -1.1], [19.0, 1.6, 1.1], 6.0);
    s.block(IRON, [4.0, -2.2, -1.7], [10.0, 1.9, 1.7], 6.0);
    s.block(BOARDS, [-1.5, -7.0, -1.0], [2.5, 0.6, 1.0], 8.0);
    s.block(IRON, [17.5, 1.6, -0.25], [18.5, 2.5, 0.25], 6.0);
    done(s, false)
}
fn poker() -> Vec<Mesh> {
    let mut s = shop();
    s.block(IRON, [-0.7, -3.0, -0.7], [0.7, 34.0, 0.7], 10.0);
    s.block(IRON, [0.7, 32.0, -0.7], [4.0, 34.0, 0.7], 10.0);
    done(s, false)
}
fn bomb() -> Vec<Mesh> {
    let mut s = shop();
    s.turned(LUMPS, [0.0, 0.0, -3.5], &[(2.0, 0.0), (3.8, 2.5), (3.4, 5.0), (1.4, 6.5), (0.0, 6.5)], 8);
    s.block(BOARDS, [-0.4, -0.4, 3.0], [0.4, 0.4, 5.5], 8.0);
    done(s, false)
}
fn sack() -> Vec<Mesh> {
    let mut s = shop();
    s.turned(BOARDS, [0.0; 3], &[(6.5, 0.0), (8.5, 3.0), (7.0, 8.0), (2.0, 11.0), (3.4, 13.5), (0.0, 13.0)], 8);
    done(s, false)
}
fn jar(broken: bool) -> Vec<Mesh> {
    let mut s = shop();
    if broken {
        for [x, y, r] in [[-6.0, 2.0, 5.0], [5.0, -3.0, 6.0], [1.0, 5.0, 3.5]] {
            s.turned(LUMPS, [x, y, 0.0], &[(r, 0.0), (r * 0.7, 1.5), (0.0, 2.5)], 5);
        }
    } else {
        s.turned(BOARDS, [0.0; 3], &[(5.5, 0.0), (10.5, 9.0), (11.0, 16.0), (6.5, 23.0), (7.5, 27.0), (0.0, 26.0)], 12);
    }
    done(s, false)
}
