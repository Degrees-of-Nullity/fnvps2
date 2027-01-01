//! Somebody who does everything at once: as `strays`, but with every weapon, aimed fire, broken and severed limbs of anybody, worn out things, too much to carry, other levels
//! of difficulty, saves in the middle of it all, and books of every thing there is. For finding faults between things that work alone.

use crate::menus::Page;
use crate::aimed::{self, Limbs};
use crate::playing::{Files, Input, Playing, Raw, State, CIRCLE, CROSS, DOWN, L1, L2, L3, LEFT, R1, R2, RIGHT, SELECT, SQUARE, TRIANGLE, UP};
use crate::watch::{differs, in_threads, Watcher, START};
use crate::Aligned;
use std::collections::BTreeMap;
use std::ffi::{c_char, c_int, CStr};
use story::Form;

const DT: f32 = 1.0 / 30.0;
const LENGTHS: [f32; 6] = [1.0 / 60.0, 1.0 / 50.0, 1.0 / 30.0, 1.0 / 25.0, 1.0 / 15.0, 0.1];
pub(crate) const TITLE: i32 = Page::Title as i32;
const PAUSE: i32 = Page::Pause as i32;
const BOOK: i32 = Page::Book as i32;
const TALK: i32 = Page::Talk as i32;
const AIM: i32 = Page::Aim as i32;

#[repr(C)]
struct RawWild {
    _private: [u8; 0],
}
extern "C" {
    fn wild_new() -> *mut RawWild;
    fn wild_free(w: *mut RawWild);
    fn wild_fights(p: *const Raw) -> c_int;
    fn wild_items(p: *const Raw, i: c_int, out: *mut c_int) -> c_int;
    fn wild_person(p: *const Raw, who: Form, out: *mut f32);
    fn wild_disarm(p: *mut Raw, who: Form);
    fn wild_use(p: *mut Raw, item: Form);
    fn wild_well(p: *mut Raw);
    fn wild_step(w: *mut RawWild, p: *const Raw, dt: f32, out: *mut c_char, size: c_int) -> c_int;
    fn wild_most(w: *const RawWild, out: *mut c_int);
    fn wild_whole(p: *const Raw, out: *mut f32);
}
struct Books(*mut RawWild);
impl Drop for Books {
    fn drop(&mut self) {
        // SAFETY: from wild_new.
        unsafe { wild_free(self.0) }
    }
}
impl Books {
    fn step(&mut self, p: &Playing, dt: f32) -> Vec<String> {
        let mut out = vec![0u8; 8192];
        let n = unsafe { wild_step(self.0, p.raw, dt, out.as_mut_ptr().cast(), out.len() as c_int) };
        let mut rest = &out[..];
        (0..n)
            .map(|_| {
                let one = CStr::from_bytes_until_nul(rest).unwrap();
                rest = &rest[one.to_bytes().len() + 1..];
                one.to_string_lossy().into_owned()
            })
            .collect()
    }
    fn most(&self) -> [c_int; 12] {
        let mut out = [0; 12];
        unsafe { wild_most(self.0, out.as_mut_ptr()) };
        out
    }
}
/// What the names of `Report::most` are.
pub const LISTS: [&str; 12] = ["held", "values", "ranks", "relations", "pendings", "learned", "workings", "worn", "laid", "speeches", "picks", "boxes"];

#[derive(Clone, Copy, Debug)]
pub(crate) struct Item {
    pub(crate) form: Form,
    pub(crate) kind: i32,
    weapon: i32,
    pub(crate) rounds: Form,
    needed: bool,
    pub(crate) shot: bool,
}
pub(crate) fn items(p: &Playing) -> Vec<Item> {
    let mut o = [0; 7];
    (0..).map_while(|i| (unsafe { wild_items(p.raw, i, o.as_mut_ptr()) } != 0).then_some(Item { form: o[0] as Form, kind: o[1], weapon: o[2], rounds: o[3] as Form, needed: o[6] & 1 != 0, shot: o[6] & 2 != 0 })).collect()
}
#[derive(Clone, Copy, Debug)]
pub struct Person {
    pub flags: i32,
    pub enemy: i32,
    pub health: f32,
    pub most: f32,
    pub broken: i32,
    pub gone: i32,
}
#[must_use]
pub fn person(p: &Playing, who: Form) -> Person {
    let mut o = [0.0; 6];
    unsafe { wild_person(p.raw, who, o.as_mut_ptr()) };
    Person { flags: o[0] as i32, enemy: o[1] as i32, health: o[2], most: o[3], broken: o[4] as i32, gone: o[5] as i32 }
}
/// The player is as after the doctor's.
pub fn well(p: &mut Playing) {
    unsafe { wild_well(p.raw) }
}
/// The player eats it, or takes it into the hand.
pub fn uses(p: &mut Playing, item: Form) {
    unsafe { wild_use(p.raw, item) }
}
pub fn disarm(p: &mut Playing, who: Form) {
    unsafe { wild_disarm(p.raw, who) }
}
/// All that a save must bring back and that the story's state does not hold itself.
#[must_use]
pub fn whole(p: &Playing) -> Vec<f32> {
    let mut o = [0.0f32; 80];
    unsafe { wild_whole(p.raw, o.as_mut_ptr()) };
    o.to_vec()
}

#[derive(Clone, Copy, Debug)]
pub struct Way {
    pub seconds: f32,
    /// Strikes nobody but enemies, and nobody else is hurt either: such a list must come to its end.
    pub mild: bool,
    pub told: bool,
    /// Nothing by chance, but one thing befalls somebody whom the list needs, in the middle of a talk if there is one: `FATES`.
    pub fate: usize,
    /// Only this one, by the number in the game; 0: anybody whom the list needs.
    pub who: u32,
    /// Pictures of any length, as of a console that falls behind.
    pub uneven: bool,
}
pub const FATES: [&str; 8] = ["none", "arm", "arms", "legs", "head", "dies", "bursts", "struck"];
#[derive(Clone, Debug, Default)]
pub struct Report {
    pub seed: u64,
    pub from: usize,
    /// What may never be, each kind once.
    pub wrong: Vec<String>,
    /// When something became more or less, by what was going on: how often, and one example.
    pub books: BTreeMap<String, (usize, String)>,
    pub most: [c_int; 12],
    pub deaths: u32,
    pub saves: u32,
    pub loads: u32,
    /// The errands that could not be done; empty: the list came to its end.
    pub failed: Vec<usize>,
    pub end: String,
    /// What was done to people, with the time.
    pub did: Vec<String>,
}

pub(crate) struct Dice(pub(crate) u64);
impl Dice {
    pub(crate) fn chance(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    pub(crate) fn below(&mut self, n: usize) -> usize {
        ((self.chance() * n as f32) as usize).min(n.max(1) - 1)
    }
    fn one<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.below(of.len())]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Plan {
    Stands,
    Walks([f32; 2], [f32; 2]),
    To(Form),
    Fights(Form),
}
pub(crate) struct Hand {
    dice: Dice,
    mild: bool,
    plan: Plan,
    left: usize,
    held: u16,
    paged: usize,
    page: i32,
    /// In the book: presses that are still to come.
    keys: Vec<u16>,
}
fn turn_to(s: &State, at: [f32; 3], high: f32) -> ([f32; 2], f32, f32) {
    let (x, y) = (at[0] - s.feet[0], at[1] - s.feet[1]);
    let turn = (y.atan2(x) - s.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    let up = (at[2] + high - s.head[2]).atan2(x.hypot(y)) - s.pitch;
    ([(-turn * 3.0).clamp(-1.0, 1.0), (up * 3.0).clamp(-1.0, 1.0)], turn, x.hypot(y))
}
impl Hand {
    pub(crate) fn new(seed: u64, mild: bool) -> Hand {
        Hand { dice: Dice(seed), mild, plan: Plan::Stands, left: 0, held: 0, paged: 0, page: 0, keys: vec![] }
    }
    pub(crate) fn in_page(&mut self, page: i32) -> Input {
        if page != self.page {
            (self.page, self.paged) = (page, 0);
            self.keys.clear();
        }
        self.paged += 1;
        let tired = self.paged > 40 * 30;
        let d = &mut self.dice;
        let pressed = if page == AIM {
            match self.paged % 5 {
                0 if tired => CIRCLE,
                0 => d.one(&[R1, R1, R1, R1, R1, SQUARE, SQUARE, CROSS, CROSS, LEFT, RIGHT, DOWN, UP, UP, CIRCLE, L2, START, TRIANGLE]),
                _ => 0,
            }
        } else if self.paged % 6 != 0 {
            0
        } else if tired {
            match self.paged / 300 % 3 {
                0 => d.one(&[CIRCLE, CIRCLE, CIRCLE, CROSS, DOWN, START]),
                1 => d.one(&[RIGHT, RIGHT, RIGHT, DOWN, START, CROSS, CROSS]),
                _ => d.one(&[CROSS, CROSS, DOWN, UP]),
            }
        } else if page == BOOK {
            if self.keys.is_empty() {
                // The bag, somewhere in it; then something is done with it.
                self.keys = vec![R1; if self.paged < 7 { d.below(5) } else { 0 }];
                self.keys.extend(vec![DOWN; d.below(12)]);
                self.keys.extend(d.one(&[&[CROSS][..], &[CROSS], &[CROSS], &[SQUARE, SQUARE], &[SQUARE, TRIANGLE], &[SQUARE, CIRCLE], &[TRIANGLE], &[CIRCLE], &[CIRCLE], &[L1], &[R1], &[START]]));
                self.keys.reverse();
            }
            self.keys.pop().unwrap_or(0)
        } else {
            d.one(&[CROSS, CROSS, CROSS, CROSS, CROSS, DOWN, DOWN, DOWN, UP, UP, LEFT, RIGHT, CIRCLE, CIRCLE, SQUARE, TRIANGLE, START, L1, R1, 0, 0])
        };
        Input { pressed, held: pressed, ..Default::default() }
    }
    pub(crate) fn walks(&mut self, p: &Playing, s: &State, goals: &[Form], me: Form) -> Input {
        self.page = 0;
        if self.left == 0 {
            self.left = 15 + self.dice.below(120);
            let here = p.walkers();
            let enemies: Vec<Form> = here.iter().map(|w| w.0).filter(|&w| p.enemy(w).0 == i32::from(me) && p.enemy(w).1 > 0.0).collect();
            let near: Vec<Form> = goals.iter().copied().filter(|&g| { let at = p.place(g); p.there(g) && (at[0] - s.feet[0]).hypot(at[1] - s.feet[1]) < 4000.0 }).collect();
            let what = self.dice.chance();
            self.plan = if !enemies.is_empty() && what < 0.7 {
                Plan::Fights(self.dice.one(&enemies))
            } else if !self.mild && what < 0.1 && !here.is_empty() {
                Plan::Fights(self.dice.one(&here).0)
            } else if what < 0.6 && !near.is_empty() {
                Plan::To(self.dice.one(&near))
            } else if what < 0.93 {
                Plan::Walks([self.dice.chance() * 1.6 - 0.8, self.dice.chance() * 1.7 - 0.5], [self.dice.chance() * 1.4 - 0.7, self.dice.chance() * 0.6 - 0.3])
            } else {
                Plan::Stands
            };
            let armed = !self.mild || matches!(self.plan, Plan::Fights(_));
            self.held = match self.dice.chance() {
                c if c < 0.12 && armed => R1,
                c if c < 0.24 => L1,
                c if c < 0.28 => SQUARE,
                c if c < 0.33 && armed => R1 | L1,
                _ => 0,
            };
        }
        self.left -= 1;
        let mut out = Input { held: self.held, ..Default::default() };
        let mut trigger = !self.mild;
        match self.plan {
            Plan::Stands => {}
            Plan::Walks(walk, look) => (out.walk, out.look) = (walk, look),
            Plan::To(goal) => {
                let (look, turn, far) = turn_to(s, p.place(goal), 40.0);
                (out.look, out.walk) = (look, if turn.abs() < 0.8 && far > 70.0 { [0.0, 1.0] } else { [0.0; 2] });
            }
            Plan::Fights(who) => {
                let at = p.walker(who).map_or(p.place(who), |w| w.0);
                let (look, turn, far) = turn_to(s, at, 50.0);
                out.look = look;
                out.walk = if turn.abs() < 0.8 && far > 90.0 { [0.0, if self.left % 60 < 40 { 1.0 } else { 0.0 }] } else { [0.0; 2] };
                trigger |= turn.abs() < 0.1 && p.enemy(who).0 == i32::from(me);
                if trigger && turn.abs() < 0.15 && self.dice.chance() < 0.15 { out.pressed |= R1 }
            }
        }
        let d = &mut self.dice;
        out.pressed |= match d.chance() {
            c if s.aim != 0 && c < 0.06 => CROSS,
            c if c < 0.004 => SELECT,
            c if c < 0.005 => START,
            c if c < 0.012 => L2,
            c if c > 0.045 => 0,
            _ => d.one(&[TRIANGLE, TRIANGLE, L3, R2, SQUARE, LEFT, RIGHT, RIGHT, LEFT, UP, CROSS, CROSS, if trigger { R1 } else { 0 }]),
        };
        if self.mild && !trigger { out.pressed &= !R1; out.held &= !R1 }
        out.held |= out.pressed;
        out
    }
}

/// One of them, from this moment of the list.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn wild(files: &Files, list: &[u8], moment: &(usize, Vec<u8>), goals: &[Form], seed: u64, way: Way, font: Option<&Aligned>) -> Report {
    let new = |at: usize| Playing::new(files, &list[at * 12..], font);
    let mut p = new(moment.0);
    p.take(&moment.1, 0);
    let mut out = Report { seed, from: moment.0, ..Default::default() };
    let me = files.player();
    let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
    let all = items(&p);
    let ids: BTreeMap<u32, Form> = (1..=u16::MAX).map_while(|f| Some((p.id(f.into()), f)).filter(|x| x.0 != 0 || f < 2000)).collect();
    // Whom the list asks for: they are who the story needs.
    let needed: Vec<Form> = list.chunks(12).filter_map(|e| ids.get(&u32::from_le_bytes(e[4..8].try_into().unwrap())).copied()).collect();
    let mut hand = Hand::new(dice.0 ^ 0x5555, way.mild);
    let mut books = Books(unsafe { wild_new() });
    let (mut watcher, mut now) = (Watcher::default(), 0.0f32);
    let mut still = (0usize, vec![]);
    let mut about = String::new(); // what is going on
    let mut told = (String::new(), Vec::<[u32; 3]>::new());
    let mut bag = BTreeMap::<u32, i32>::new();
    let mut fired = 0;
    let mut flags = BTreeMap::new();
    let titled = std::cell::Cell::new(false);
    let mut lengths = Dice(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
    macro_rules! step {
        ($input:expr) => {{
            let dt = if way.uneven { lengths.one(&LENGTHS) } else { DT };
            now += dt;
            let input: Option<Input> = $input;
            let was = p.state();
            match p.step(input.as_ref(), dt) {
                Err(e) => {
                    out.end = format!("BROKEN {e}: from {:.0?} in room {}", was.feet, was.room);
                    return out;
                }
                Ok(s) => {
                    let aim = aimed::now(&p).state;
                    for w in watcher.step(&p, dt, now) {
                        // It opens pages and throws people off their feet while others wait: neither is a fault.
                        let idle = way.fate >= 5 && w.starts_with("D2 ") || w.starts_with("D1 ") && ["control 0 ", "control 1 ", "control 2 ", "control 5 ", "control 6 "].iter().any(|c| w.contains(c)) || w.starts_with("D11 ") && w.contains("reloading");
                        if !idle { out.wrong.push(w) }
                    }
                    for t in books.step(&p, dt) {
                        if let Some(w) = t.strip_prefix("! ") {
                            let kind: String = w.chars().filter(|c| !c.is_ascii_digit()).collect();
                            if !out.wrong.iter().any(|o| o.contains(&kind) || o.starts_with(&kind)) { out.wrong.push(format!("{kind}| {w} at {now:.1} s ({about}, page {} was {})", s.page, was.page)) }
                        } else {
                            let sign = &t[..1];
                            let kind = t.split("type ").nth(1).unwrap_or("").split(' ').next().unwrap_or("");
                            let shots = t.rsplit(", ").next().unwrap_or("") != "0 shots";
                            let key = format!("{sign} type {kind}, page {} was {}, pressed {:#x}, aim {aim}, shot {}, {about}", s.page, was.page, input.map_or(0, |i| i.pressed), u8::from(shots));
                            let one = out.books.entry(key).or_insert((0, format!("{t} at {now:.1} s, seed {seed}")));
                            one.0 += 1;
                        }
                    }
                    if way.told && input.is_some_and(|i| i.pressed != 0) { println!("{now:7.1} page {} aim {aim} pressed {:#x} holds {:x} of {} at {:.0?} {:?}", s.page, input.unwrap().pressed, p.id(p.fight().weapon), p.fight().loaded, s.feet, hand.plan) }
                    if way.told && input.is_none() && (now / DT) as i32 % 150 == 0 { 
                        println!("{now:7.1}  goes on, errand {} at {:.0?} in {:x}, page {}", s.errand, s.feet, p.id(s.place), s.page);
                        for w in p.walkers().iter().filter(|w| p.enemy(w.0).0 != 0) { println!("{now:7.1}    {:x} against {:x}: doing {:?}, health {:.0} at {:.0?}, broken {:#x}", p.id(w.0.into()), p.id(p.enemy(w.0).0), p.foe(w.0), w.3, w.1, person(&p, w.0).broken) }
                    }
                    if way.told {
                        let (talk, stages) = (crate::tries::talk(&p), p.quests());
                        if talk != told.0 { println!("{now:7.1}   talk: {talk}") }
                        for q in stages.iter().filter(|q| !told.1.contains(q)) { println!("{now:7.1}   quest {:x} is at {}, {}", q[0], q[1], q[2]) }
                        told = (talk, stages);
                        let f = p.fight();
                        if f.shots != fired { fired = f.shots; let (from, dir) = p.line(3000.0); let (what, far, whom) = p.strike(from, dir, 3000.0, me, 0.0); println!("{now:7.1}   shot {} of {:x}: hits {}, met {:x}, line {from:.0?} {dir:.3?} strikes {what} at {far:.0}: {:x}", f.shots, p.id(f.weapon), f.hits, p.id(f.met), p.id(whom)) }
                        for (&id, &f) in &ids {
                            let n = p.count(me, f);
                            let had = bag.insert(id, n).unwrap_or(0);
                            if had != n { println!("{now:7.1}   bag: {id:x} {had} -> {n}, page {} pressed {:#x}", s.page, input.map_or(0, |i| i.pressed)) }
                        }
                        for &f in &needed {
                            let n = person(&p, f);
                            let new = (n.flags, n.enemy, n.gone, n.health <= 0.0);
                            if flags.insert(f, new).is_some_and(|w| w != new) { println!("{now:7.1}   {:08x} flags {:#x} enemy {:x} health {:.0} gone {:#x}", p.id(f.into()), n.flags, p.id(n.enemy), n.health, n.gone) }
                        }
                    }
                    if s.page == TITLE { titled.set(true) }
                    if !s.feet.iter().chain([&s.yaw, &s.pitch]).all(|v| v.is_finite()) { out.wrong.push("not a number".into()); out.end = "BROKEN".into(); return out }
                    // Nothing at all goes on, whatever is pressed.
                    let print = format!("{:.0?}{:.1?}{}{}{}{aim}", s.feet, s.look, s.page, s.quads, p.fight().loaded);
                    if still.1.contains(&print) { still.0 += 1 } else { still.0 = 0; still.1.push(print); if still.1.len() > 24 { still.1.remove(0); } }
                    if still.0 == if s.page == TALK { 600 } else { 60 } * 30 && input.is_some() { out.wrong.push(format!("NOTHING goes on for 60 s in page {} at {now:.1} s: {:?}, aim {aim}", s.page, p.fight())) }
                    out.deaths = out.deaths.max(p.deaths());
                    s
                }
            }
        }};
    }
    for _ in 0..5 { let _ = step!(Some(Input::default())); }
    // A bag with something of everything.
    if dice.chance() < 0.8 {
        let weapons: Vec<Item> = all.iter().copied().filter(|i| i.kind == 1 && i.weapon >= 1 && i.weapon != 11).collect();
        let mut names = vec![];
        for _ in 0..3 + dice.below(6) {
            if weapons.is_empty() { break }
            let w = dice.one(&weapons);
            p.give(w.form, if w.weapon >= 8 && w.rounds == 0 { 6 } else { 1 + dice.below(2) as i32 });
            if w.rounds != 0 { p.give(w.rounds, dice.one(&[1, 7, 40, 200])) }
            if dice.chance() < 0.3 { aimed::set_condition(&mut p, me, w.form, dice.one(&[0.0, 0.004, 0.02, 0.4])) }
            names.push(format!("{:x}", p.id(w.form.into())));
        }
        for _ in 0..4 {
            let it = dice.one(&all);
            if !it.needed && it.kind != 1 { p.give(it.form, 1 + dice.below(4) as i32) }
        }
        out.did.push(format!("bag {names:?}"));
    }
    p.level(Some(dice.below(5) as u8));
    p.keep();
    let mut kept: Option<Vec<u8>> = None;
    let mut i = 0;
    let mut talked = 0;
    loop {
        if way.fate == 0 { break }
        i += 1;
        let s = p.state();
        let who = if s.page == TALK { p.talker() as Form } else { 0 };
        let meant = |f: Form| if way.who != 0 { p.id(f.into()) == way.who } else { needed.contains(&f) };
        talked = if who != 0 && meant(who) { talked + 1 } else { 0 };
        let near = p.walkers().iter().filter(|w| meant(w.0) && person(&p, w.0).health > 0.0 && (w.1[0] - s.feet[0]).hypot(w.1[1] - s.feet[1]) < 900.0).map(|w| w.0).next();
        let who = if talked > 20 + (seed as usize * 37) % 60 { Some(who) } else if i as f32 * DT > way.seconds { near } else { None };
        if let Some(w) = who {
            let gun = all.iter().find(|i| i.kind == 1 && (4..9).contains(&i.weapon)).map_or(0, |i| i.form);
            let n = person(&p, w);
            out.did.push(format!("{now:.1} fate {} of {:x}, talked {talked}, page {}, errand {}, quests {:?}", FATES[way.fate], p.id(w.into()), s.page, moment.0 + s.errand as usize, p.quests().iter().filter(|q| q[2] & 1 != 0 && q[2] & 6 == 0 && q[1] != 0).map(|q| format!("{:x}:{}", q[0], q[1])).collect::<Vec<_>>()));
            let broken: &[i32] = match way.fate { 1 => &[28], 2 => &[27, 28], 3 => &[29, 30], 4 => &[25], _ => &[] };
            for &l in broken { Limbs(&mut p, w).hurt(l, 1000.0); }
            if way.fate == 2 { disarm(&mut p, w) }
            if way.fate == 5 { p.kill(w) }
            if way.fate == 6 { if let Some(b) = all.iter().find(|i| i.kind == 1 && i.weapon == 10) { let at = p.walkers().iter().find(|x| x.0 == w).map_or(s.feet, |x| x.1); for _ in 0..1 + (n.most / 40.0) as i32 { p.burst(b.form, me, at) } } }
            if way.fate == 7 { Limbs(&mut p, w).strike(me, gun, 0, [0.0, 0.0, 40.0]); }
            about = format!("fate {}", FATES[way.fate]);
            break;
        }
        if s.failed != 0 || i as f32 * DT > way.seconds * 4.0 { out.end = "nobody to do it to".into(); return out }
        let _ = step!(None);
    }
    while way.fate == 0 && ((i as f32) * DT < way.seconds || p.state().page != 0) {
        if i > 60 * 60 * 30 { out.end = format!("STUCK in page {}", p.state().page); return out }
        i += 1;
        let s = p.state();
        let input = if s.page != 0 { hand.in_page(s.page) } else { hand.walks(&p, &s, goals, me) };
        about.clear();
        // --- what may befall anybody ---
        if dice.chance() < 1.0 / 90.0 && s.page != TITLE && s.page != AIM && s.page != PAUSE {
            let fights = unsafe { wild_fights(p.raw) } != 0;
            let here: Vec<Form> = p.walkers().iter().map(|w| w.0).filter(|_| fights).filter(|&w| !way.mild || p.enemy(w).0 == i32::from(me)).collect();
            let wanted: Vec<Form> = here.iter().copied().filter(|w| needed.contains(w)).collect();
            let who = if here.is_empty() { None } else if !wanted.is_empty() && dice.chance() < 0.6 { Some(dice.one(&wanted)) } else { Some(dice.one(&here)) };
            let guns: Vec<Form> = all.iter().filter(|i| i.kind == 1 && (4..9).contains(&i.weapon)).map(|i| i.form).collect();
            let id = |p: &Playing, f: Form| format!("{:08x}", p.id(f.into()));
            let limb = 25 + dice.below(7) as i32;
            let what = dice.below(12);
            match (what, who) {
                (0 | 1, Some(w)) => { Limbs(&mut p, w).hurt(limb, 1000.0); about = format!("breaks limb {limb} of somebody"); out.did.push(format!("{now:.1} {about} {}", id(&p, w))) }
                (2 | 3, Some(w)) if !guns.is_empty() => {
                    let gun = dice.one(&guns);
                    let (bone, times) = (dice.below(20) as i32, 1 + dice.below(12));
                    let bone = if Limbs(&mut p, w).part(bone).0 == 0 { 0 } else { bone };
                    for _ in 0..times { Limbs(&mut p, w).strike(me, gun, bone, [0.0, 0.0, 40.0]); }
                    about = "strikes somebody".into();
                    let n = person(&p, w);
                    out.did.push(format!("{now:.1} strikes {} {times} times at bone {bone}: health {:.0}, broken {:#x}, gone {:#x}, page {}", id(&p, w), n.health, n.broken, n.gone, s.page));
                }
                (4, Some(w)) => { disarm(&mut p, w); about = "disarms somebody".into(); out.did.push(format!("{now:.1} disarms {}", id(&p, w))) }
                (5, _) => { Limbs(&mut p, me).hurt(limb, 1000.0); about = "breaks a limb of the player".into(); }
                (6, _) => p.hurt(dice.one(&[5.0, 30.0, 1000.0])),
                (7, _) => { let w = p.fight().weapon as Form; if w != 0 && p.count(me, w) > 0 { aimed::set_condition(&mut p, me, w, dice.one(&[0.0, 0.001, 0.01])) } }
                (8, _) => { p.level(Some(dice.below(5) as u8)); }
                (9, _) if dice.chance() < 0.3 => { let it = dice.one(&all); if !it.needed && !it.shot { p.give(it.form, 60); about = "is given much".into() } }
                (9 | 10, _) => {
                    if let Some(save) = p.save(0) {
                        out.saves += 1;
                        let before = whole(&p);
                        let mut q = new(moment.0);
                        q.take(&save, 0);
                        let thrown = !p.flying().is_empty() || before[7] == 0.0; // or nobody has loaded the weapon yet, which is the same as full: // what flies or sticks somewhere comes back into the bag
                        for d in differs(&p, &q, 60).into_iter().filter(|_| !thrown) {
                            if d.starts_with("placed") && d.contains("byte 0") { continue } // a door that was closing
                            let kind = d.split(':').next().unwrap().split(" (").next().unwrap().to_string();
                            if out.wrong.iter().filter(|w| w.starts_with("SAVE")).count() < 6 { out.wrong.push(format!("SAVE differs, {kind}: {d} at {now:.1} s")) }
                        }
                        if q.step(Some(&Input::default()), 0.001).is_err() { out.wrong.push("SAVE cannot be loaded".into()) }
                        let after = whole(&q);
                        for (k, (a, b)) in before.iter().zip(&after).enumerate() {
                            if !(thrown && (k == 7 || k == 56)) && (a - b).abs() > 0.02 * a.abs().max(1.0) + 0.05 { out.wrong.push(format!("SAVE number {k}: {a} came back as {b} at {now:.1} s")) }
                        }
                        kept = Some(save);
                        if dice.chance() < 0.5 { p = q; out.loads += 1; books = Books(unsafe { wild_new() }); watcher = Watcher::default(); about = "loaded".into(); }
                    }
                }
                (11, _) if s.page != TALK => if let Some(save) = kept.take() {
                    p = new(moment.0);
                    p.take(&save, 0);
                    out.loads += 1;
                    books = Books(unsafe { wild_new() });
                    watcher = Watcher::default();
                    about = "an older one is loaded".into();
                },
                _ => {}
            }
        }
        let _ = step!(Some(input));
    }
    out.most = books.most();
    if titled.get() { out.end = "went to the title".into(); return out }
    // And the list goes on in the hands of the player of code.
    about = "the list".into();
    p.level(Some(2));
    // It neither mends nor buys, and sees no doctor: with a broken weapon, without rounds or with broken arms it could only die or miss.
    for limb in 25..32 { p.set_value(limb, 100.0) }
    for i in items(&p) {
        if i.kind == 1 && p.count(me, i.form) > 0 {
            aimed::set_condition(&mut p, me, i.form, 1.0);
            if i.rounds != 0 && !i.shot { p.give(i.rounds, 60) }
        }
    }
    let (mut at, mut k) = (moment.0 + if way.fate > 0 { p.state().errand as usize } else { 0 }, 0usize);
    let mut again = (usize::MAX, 0);
    'part: while k < 240_000 {
        let from = k;
        while p.save(0).is_none() || p.state().page != 0 {
            let s = p.state();
            let input = if s.page != 0 { hand.in_page(s.page) } else if k - from < 300 { Input::default() } else { hand.walks(&p, &s, goals, me) };
            let _ = step!(Some(input));
            k += 1;
            if k - from == 18_000 {
                let who: Vec<_> = p.walkers().iter().filter(|w| p.enemy(w.0).0 != 0).map(|w| (format!("{:x}", p.id(w.0.into())), p.enemy(w.0), p.foe(w.0), person(&p, w.0))).collect();
                out.end = format!("NO MOMENT to save for ten minutes: {:?}, {:?}, aimed {}, who: {who:?}", p.state(), p.fight(), aimed::now(&p).state);
                return out;
            }
        }
        let save = p.save(0).expect("asked for just now");
        p = new(at);
        p.take(&save, 0);
        p.keep();
        watcher = Watcher::default();
        while k < 240_000 {
            let s = step!(None);
            k += 1;
            let here = at + s.errand as usize;
            if here == list.len() / 12 { out.end = "Done".into(); return out }
            if s.failed == 0 { continue }
            if again.0 != usize::MAX && here < again.0 { at = here + 1; continue 'part } // of those that it went back for
            if again.0 != here { again = (here, 0) }
            again.1 += 1;
            at = here - (again.1 - 1).min(here); // from farther back each time: somebody waits where an earlier one leads
            if again.1 < if way.fate > 0 { 3 } else { 7 } {
                // The player of code does not jump, and people may stand in the way.
                for n in 0..600 {
                    let s = p.state();
                    let mut input = if s.page != 0 { hand.in_page(s.page) } else { hand.walks(&p, &s, goals, me) };
                    input.pressed |= if s.page != 0 { 0 } else if n % 40 == 0 { TRIANGLE } else if n == 7 { RIGHT } else { 0 }; // another weapon: things to shoot at mind no blade
                    let _ = step!(Some(input));
                    k += 1;
                }
                continue 'part;
            }
            out.failed.push(here);
            let word = |k: usize| u32::from_le_bytes(list[here * 12 + k..][..4].try_into().unwrap());
            let what = ["go", "use", "answer", "stage", "wait", "goal", "put", "hit", "kill", "save", "load", "take", "buy", "sell"].get(word(0) as usize).copied().unwrap_or("?");
            let how = ids.get(&word(4)).filter(|_| [0, 1, 7, 8, 11].contains(&word(0))).map_or(String::new(), |&f| { let n = person(&p, f); format!(" flags {:#x} enemy {:x} health {:.0} of {:.0} broken {:#x} gone {:#x} at {:.0?} in {:x}", n.flags, p.id(n.enemy), n.health, n.most, n.broken, n.gone, p.place(f), p.id(p.square(f).into())) });
            let on: Vec<_> = p.quests().iter().filter(|q| q[2] & 1 != 0 && q[2] & 6 == 0 && q[1] != 0).map(|q| format!("{:x}:{}", q[0], q[1])).collect();
            out.did.push(format!("{now:.1} NOT DONE {here}: {what} {:08x} {}{how}; player at {:.0?} in {:x}, page {}, health {:.0}, weapon {:x} loaded {} spare {} shots {} hits {}; quests {on:?}", word(4), word(8), s.feet, p.id(s.place), s.page, p.fight().health, p.id(p.fight().weapon), p.fight().loaded, p.fight().spare, p.fight().shots, p.fight().hits));
            if out.failed.len() == 6 { out.end = format!("FAILED {:?}", out.failed); return out }
            at = here + 1;
            if at == list.len() / 12 { out.end = "Done, but for some".into(); return out }
            continue 'part;
        }
    }
    out.end = format!("LATE at {}", at + p.state().errand as usize);
    out
}

/// `runs` of them from moments spread over the list.
///
/// # Errors
/// The list does not end when nobody strays.
pub fn all(files: &Files, list: &[u8], runs: usize, first: u64, way: Way, font: Option<&Aligned>) -> Result<Vec<Report>, String> {
    let moments: Vec<_> = crate::strays::moments(files, list)?.into_iter()
        .filter(|m| way.who == 0 || list.chunks(12).skip(m.0).take(7).any(|e| e[4..8] == way.who.to_le_bytes())) // soon there
        .map(|m| (crate::strays::goals(files, &m.1), m)).collect();
    if moments.is_empty() { return Err("nobody goes to this one".into()) }
    Ok(in_threads(runs, |i| {
        let seed = first + i as u64;
        let (goals, moment) = &moments[(seed as usize * 7919) % moments.len()];
        wild(files, list, moment, goals, seed, way, font)
    }))
}

/// From a place on the land: how far the player comes in 20 s in each of 36 directions, with a jump each second.
///
/// # Errors
/// The list does not end when nobody strays.
pub fn out_of(files: &Files, list: &[u8], from: [f32; 3]) -> Result<Vec<(i32, [f32; 3])>, String> {
    let moments = crate::strays::moments(files, list)?;
    let mut p = Playing::new(files, list, None);
    let me = p.state();
    let save = &moments.iter().rfind(|m| { p.take(&m.1, 0); p.step(Some(&Input::default()), DT).is_ok_and(|s| (s.feet[0] - from[0]).abs() < 30_000.0 && s.feet[0].abs() > 30_000.0) }).ok_or("no moment on the land")?.1;
    let _ = me;
    Ok((0..36).map(|d| {
        p.take(save, 0);
        let _ = p.step(Some(&Input::default()), DT);
        let place = p.state().place as Form;
        p.arrive(place, from);
        for _ in 0..20 { let _ = p.step(Some(&Input::default()), DT); }
        let yaw = p.state().yaw;
        let way = d as f32 * 10f32.to_radians() - yaw;
        for i in 0..600 {
            let pressed = if i % 30 == 0 { TRIANGLE } else { 0 };
            let _ = p.step(Some(&Input { walk: [-way.sin(), way.cos()], pressed, held: pressed, ..Default::default() }), DT);
        }
        (d * 10, p.state().feet)
    }).collect())
}
