//! A whole game, from its beginning to one of both ends of the opening: somebody plays a list and strays from it again and again, with the pad only and at one level of
//! difficulty. What `wild` gives, breaks and kills by itself is left out: whatever happens here, a player can do. For finding where they are stuck and are not told.

use crate::aimed;
use crate::playing::{Files, Input, Playing, CROSS, DOWN, R1, TRIANGLE};
use crate::watch::{in_threads, Watcher};
use crate::wild::{items, person, Dice, Hand, TITLE};
use std::collections::BTreeMap;
use story::Form;

const DT: f32 = 1.0 / 30.0;
const REST: i32 = 20; // Page::REST
/// The two sides of the fight for the town.
const MAIN: [u32; 2] = [0x0010_4EAE, 0x0015_EC5B];
/// The two lessons, and who begins the quarrel.
const LESSONS: [u32; 2] = [0x0010_A214, 0x0015_D912];
/// The goals that send them to her.
const TO_TOWN: [[u32; 2]; 2] = [[0x0010_A214, 70], [0x0015_D912, 40]];
const MET: u32 = 0x0010_4C6D;
/// What the teacher gives.
const RIFLE: u32 = 0x0007_EA24;
/// What the task by the campfire needs: others than the marked ones do as well (`tools/plants.errands`).
const PLANTS: [u32; 2] = [0x0013_B2B9, 0x0013_B2BA];
const MOST: usize = 300_000; // pictures: two hours and three quarters
const ERRANDS: [&str; 23] = ["go", "use", "answer", "stage", "wait", "goal", "put", "hit", "kill", "save", "load", "take", "buy", "sell", "pick", "sneak", "bear", "throw", "learn", "hurry", "skill", "aim", "wear"];

#[derive(Clone, Copy, Debug)]
pub struct Way {
    pub level: u8,
    /// How often they stray, and for how many seconds each time.
    pub times: usize,
    pub seconds: f32,
    /// Strikes nobody but enemies: such a game must come to its end.
    pub mild: bool,
    pub told: bool,
    /// They wait once in so many seconds wherever they may, from 1 to 19 hours; 0: never.
    pub rests: f32,
}
#[derive(Clone, Debug, Default)]
pub struct Report {
    pub seed: u64,
    pub end: String,
    pub done: bool,
    pub deaths: u32,
    pub minutes: f32,
    /// Errands that could not be done.
    pub failed: Vec<usize>,
    /// Who died and when, how the tasks went on, what could not be done, and what may never be.
    pub did: Vec<String>,
}

struct Game<'a> {
    files: &'a Files,
    list: &'a [u8],
    p: Playing<'a>,
    watcher: Watcher,
    hand: Hand,
    me: Form,
    needed: Vec<Form>,
    /// The errand with which `p` began.
    at: usize,
    pictures: usize,
    kept: (usize, Vec<u8>),
    dead: BTreeMap<Form, bool>,
    quests: BTreeMap<u32, [u32; 2]>,
    out: Report,
    told: bool,
    rests: (f32, Dice),
    /// How often, and how many hours.
    rested: (u32, u32),
    /// Why not, and how often.
    refused: BTreeMap<i32, u32>,
}
impl<'a> Game<'a> {
    fn errand(&self, i: usize) -> [u32; 3] {
        std::array::from_fn(|k| u32::from_le_bytes(self.list[i * 12 + 4 * k..][..4].try_into().unwrap()))
    }
    fn from(&mut self, at: usize, save: &[u8]) {
        self.p = Playing::new(self.files, &self.list[at * 12..], None);
        if !save.is_empty() { self.p.take(save, 0) }
        self.p.keep();
        self.at = at;
        self.watcher = Watcher::default();
    }
    fn step(&mut self, input: Option<Input>, doing: &str) -> Result<crate::playing::State, String> {
        if self.rests.0 > 0.0 && self.p.state().page == 0 && self.rests.1.chance() * self.rests.0 < DT {
            let why = self.p.rest().refused[0];
            *self.refused.entry(why).or_default() += 1;
            if why == 0 { self.waits(doing)? }
        }
        self.picture(input, doing)
    }
    fn waits(&mut self, doing: &str) -> Result<(), String> {
        let more = self.rests.1.below(4);
        self.picture(Some(Input { held: DOWN, pressed: DOWN, ..Default::default() }), doing)?; // the page comes with the next one
        for button in [&[0; 9][..], &[R1, 0].repeat(more), &[CROSS, 0]].concat() {
            let s = self.picture(Some(Input { held: button, pressed: button, ..Default::default() }), doing)?;
            if s.page != REST { return Ok(()) } // something of the story came first
        }
        let before = self.p.rest();
        for _ in 0..30 * 14 {
            if self.picture(Some(Input::default()), doing)?.page != REST {
                self.rested = (self.rested.0 + 1, self.rested.1 + ((self.p.rest().days - before.days) * 24.0).round() as u32);
                return Ok(());
            }
        }
        Err(format!("a rest without an end: {:?}", self.p.rest()))
    }
    fn picture(&mut self, input: Option<Input>, doing: &str) -> Result<crate::playing::State, String> {
        self.pictures += 1;
        let now = self.pictures as f32 * DT;
        let s = self.p.step(input.as_ref(), DT)?;
        for w in self.watcher.step(&self.p, DT, now) {
            // Their own pages, and a hand that waits: neither is a fault.
            let idle = w.starts_with("D1 ") && !w.contains("control 3 ") && !w.contains("control 4 ") || w.starts_with("D11 ") && w.contains("reloading");
            if !idle { self.out.did.push(format!("{now:.0} WRONG {w}")) }
        }
        self.out.deaths = self.out.deaths.max(self.p.deaths());
        if self.pictures % 3 != 0 { return Ok(s) }
        for q in self.p.quests() {
            if let Some(was) = self.quests.insert(q[0], [q[1], q[2]]).filter(|w| *w != [q[1], q[2]]) {
                if self.told || MAIN.contains(&q[0]) || was[1] & 6 != q[2] & 6 { self.out.did.push(format!("{now:.0} quest {:08x} stage {} flags {}, by {doing}, errand {} in {:x}", q[0], q[1], q[2], self.at + s.errand as usize, self.p.id(s.place))) }
            }
        }
        for &f in &self.needed {
            let n = person(&self.p, f);
            if n.most <= 0.0 { continue }
            let dead = n.flags & 4 != 0;
            if self.dead.insert(f, dead).is_some_and(|w| !w) && dead {
                let id = |f: Form| self.p.id(f.into());
                let who: Vec<_> = self.p.walkers().iter().filter(|w| self.p.enemy(w.0).0 == i32::from(f)).map(|w| format!("{:x}", id(w.0))).collect();
                self.out.did.push(format!("{now:.0} {:08x} DIES by {doing}, errand {}, seen {}, the player hit {:x}, fought by {who:?}", id(f), self.at + s.errand as usize, self.p.walker(f).is_some(), self.p.id(self.p.fight().met)));
            }
        }
        Ok(s)
    }
    /// Until no page is open and one can save.
    fn calm(&mut self) -> Result<Vec<u8>, String> {
        for i in 0..36_000 {
            let s = self.p.state();
            if s.page == TITLE {
                let (at, save) = self.kept.clone();
                self.from(at, &save);
            } else if let Some(save) = self.p.save(0).filter(|_| s.page == 0) {
                return Ok(save);
            }
            let input = if s.page != 0 { self.hand.in_page(s.page) } else if i < 300 { Input::default() } else { self.hand.walks(&self.p, &s, &self.needed, self.me) };
            self.step(Some(input), "calm")?;
        }
        let s = self.p.state();
        let foes: Vec<_> = self.p.walkers().iter().filter(|w| self.p.enemy(w.0).0 == i32::from(self.me)).map(|w| format!("{:x} at {:.0?}", self.p.id(w.0.into()), self.p.place(w.0))).collect();
        Err(format!("no moment to save for 20 minutes: page {}, errand {}, player at {:.0?} in {:x}, enemies {foes:?}", s.page, self.at, s.feet, self.p.id(s.place)))
    }
    /// What a person does between two fights, and the player of code does not: mends, buys rounds, sees the doctor.
    fn tended(&mut self) {
        for limb in 25..32 { self.p.set_value(limb, 100.0) }
        crate::wild::well(&mut self.p); // else the player of code eats the powder before a script has seen it
        for i in items(&self.p) {
            if i.kind != 1 || self.p.count(self.me, i.form) == 0 { continue }
            aimed::set_condition(&mut self.p, self.me, i.form, 1.0);
            if i.rounds != 0 && !i.shot { self.p.give(i.rounds, 60) }
        }
        // Somebody whose gun was sold, dropped or shot out of the hand sees it, and gets one.
        let guns: Vec<Form> = items(&self.p).iter().filter(|i| i.kind == 1 && i.rounds != 0 && !i.shot && self.p.count(self.me, i.form) > 0).map(|i| i.form).collect();
        let given = self.p.quests().iter().any(|q| q[0] == LESSONS[0] && q[1] >= 20);
        if !given || guns.contains(&(self.p.fight().weapon as Form)) { return }
        let Some(gun) = guns.first().copied().or_else(|| (1..=u16::MAX).find(|&f| self.p.id(f.into()) == RIFLE)) else { return };
        if guns.is_empty() {
            self.p.give(gun, 1);
            for i in items(&self.p) { if i.form == gun { self.p.give(i.rounds, 60) } }
        }
        crate::wild::uses(&mut self.p, gun);
        self.out.did.push(format!("{:.0} takes a gun again{}", self.pictures as f32 * DT, if guns.is_empty() { ", another one" } else { "" }));
    }
    /// They have eaten the plants or thrown them away, and pick others.
    fn gathers(&mut self) {
        for id in PLANTS {
            let Some(f) = (1..=u16::MAX).find(|&f| self.p.id(f.into()) == id).filter(|&f| self.p.count(self.me, f) == 0) else { continue };
            self.p.give(f, 1);
            self.out.did.push(format!("{:.0} picks {id:08x} once more", self.pictures as f32 * DT));
        }
    }
    /// A task that failed: the game writes so on the screen and in the book.
    fn lost(&self, quest: u32) -> bool { self.p.quests().iter().any(|q| q[0] == quest && q[2] & 4 != 0) }
    fn ended(&self) -> bool {
        self.p.quests().iter().any(|q| MAIN.contains(&q[0]) && q[2] & 6 == 2)
    }
    fn not_done(&mut self, here: usize) {
        let ([what, whom, how], s) = (self.errand(here), self.p.state());
        let who = (1..=u16::MAX).find(|&f| self.p.id(f.into()) == whom).filter(|_| [0, 1, 7, 8, 11].contains(&what)).map_or(String::new(), |f| {
            let n = person(&self.p, f);
            format!(" flags {:#x} enemy {:x} health {:.0} at {:.0?} in {:x}", n.flags, self.p.id(n.enemy), n.health, self.p.place(f), self.p.id(self.p.square(f).into()))
        });
        let on: Vec<_> = self.p.quests().iter().filter(|q| q[2] & 1 != 0 && q[2] & 6 == 0 && q[1] != 0).map(|q| format!("{:x}:{}", q[0], q[1])).collect();
        // What the book tells them to do.
        let told: Vec<_> = self.p.goals().iter().filter(|g| g[2] == 1 && self.p.quests().iter().any(|q| q[0] == g[0] && q[2] & 1 != 0 && q[2] & 6 == 0)).map(|g| format!("{:x}:{}", g[0], g[1])).collect();
        self.out.did.push(format!("{:.0} NOT DONE {here}: {} {whom:08x} {how}{who}; player at {:.0?} in {:x}, page {}, holds {:x} loaded {} spare {} health {:.0}; quests {on:?}, goals {told:?}", self.pictures as f32 * DT, ERRANDS[what as usize], s.feet, self.p.id(s.place), s.page, self.p.id(self.p.fight().weapon), self.p.fight().loaded, self.p.fight().spare, self.p.fight().health));
        self.out.failed.push(here);
    }
    fn play(&mut self, seed: u64, way: Way) -> Result<(), String> {
        let count = self.list.len() / 12;
        let main = (0..count).find(|&i| self.errand(i)[1] == MET).unwrap_or(0);
        let goal = MAIN.into_iter().find(|&q| (0..count).any(|i| self.errand(i) == [3, q, 100])).unwrap_or(0);
        let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        let mut strays: Vec<usize> = (0..way.times).map(|_| 5 + dice.below(count - 6)).collect();
        strays.sort_unstable();
        // How often an errand was not done; before where nobody goes back any more; the deaths at the last beginning.
        let (mut fails, mut lost, mut died, mut level) = (BTreeMap::<usize, usize>::new(), 0, 0, way.level);
        self.p.level(Some(level));
        let mut reached = 0;
        while self.pictures < MOST {
            let s = self.step(None, "list")?;
            let here = self.at + s.errand as usize;
            reached = reached.max(here);
            if here >= count || self.ended() || self.lost(goal) { return Ok(()) }
            let slain = self.out.deaths > died + 12; // at one place, again and again
            let failed = s.failed != 0 || slain;
            if !failed && (s.page != 0 || strays.first().is_none_or(|&n| here < n)) {
                if self.pictures % 900 == 0 && s.page == 0 { if let Some(save) = self.p.save(0) { self.kept = (here, save) } }
                continue;
            }
            let mut to = here;
            if failed && self.out.deaths > 12 && level > 0 { // too hard for the player of code: a person turns it down
                level = 0;
                self.out.did.push(format!("{:.0} at errand {here} the level is turned down, {} deaths", self.pictures as f32 * DT, self.out.deaths));
            }
            if failed && !slain && here < reached {
                to = here + 1; // it was done before, and need not be done again
            } else if failed && here < main && (LESSONS.iter().any(|&q| self.lost(q)) || self.p.goals().iter().any(|g| TO_TOWN.contains(&[g[0], g[1]]) && g[2] == 1)) {
                to = main; // the lessons are over, and the book says so
                lost = to;
            } else if failed {
                let times = fails.entry(here).and_modify(|n| *n += 1).or_insert(1).to_owned();
                to = here.saturating_sub((1 << times) / 2).max(lost.min(here)); // from farther back each time: somebody waits where an earlier one leads, or a death has undone it
                if self.p.quests().iter().any(|q| q[0] == LESSONS[1] && q[2] & 7 == 1) { self.gathers() }
                if times >= 5 {
                    self.not_done(here);
                    to = here + 1; // it may have been done by the way, or not be needed
                    lost = to;
                    if to >= count { return Ok(()) }
                }
            } else {
                strays.remove(0);
            }
            let goals = self.p.save(0).filter(|_| !failed).map_or_else(|| self.needed.clone(), |m| crate::strays::goals(self.files, &m));
            let until = self.pictures + if failed { 600 * fails.get(&here).map_or(1, |n| *n.min(&4)) } else { (way.seconds / DT) as usize };
            while self.pictures < until && self.p.state().page != TITLE {
                let s = self.p.state();
                let mut input = if s.page != 0 { self.hand.in_page(s.page) } else { self.hand.walks(&self.p, &s, &goals, self.me) };
                if failed && s.page == 0 && self.pictures % 40 == 0 { input.pressed |= TRIANGLE } // people and things may stand in the way
                self.step(Some(input), if failed { "way" } else { "chance" })?;
            }
            if self.p.state().page == TITLE { to = if failed { to.min(self.kept.0) } else { self.kept.0 } }
            self.calm()?;
            self.tended();
            let save = self.p.save(0).ok_or("nothing to save")?;
            self.from(to, &save);
            self.p.level(Some(level));
            self.kept = (to, save);
            died = self.out.deaths;
        }
        Err("late".into())
    }
}

/// `runs` of them.
#[must_use]
pub fn games(files: &Files, list: &[u8], runs: usize, first: u64, way: Way) -> Vec<Report> {
    in_threads(runs, |i| {
        let seed = first + i as u64;
        let p = Playing::new(files, list, None);
        let mut needed: Vec<Form> = (1..=u16::MAX).filter(|&f| { let id = p.id(f.into()); id != 0 && list.chunks(12).any(|e| e[4..8] == id.to_le_bytes()) }).collect();
        needed.sort_unstable();
        let mut g = Game {
            files, list, p, needed, watcher: Watcher::default(), hand: Hand::new(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x5555 | 1, way.mild), me: files.player(), at: 0, pictures: 0, kept: (0, vec![]),
            dead: BTreeMap::new(), quests: BTreeMap::new(), out: Report { seed, ..Default::default() }, told: way.told,
            rests: (way.rests, Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xAAAA | 1)), rested: (0, 0), refused: BTreeMap::new(),
        };
        let end = g.play(seed, way);
        g.out.done = g.ended();
        if way.rests > 0.0 { g.out.did.push(format!("waited {} times, {} hours; refused {:?}", g.rested.0, g.rested.1, g.refused)) }
        g.out.minutes = g.pictures as f32 * DT / 60.0;
        let state: Vec<_> = g.p.quests().iter().filter(|q| MAIN.contains(&q[0])).map(|q| format!("{:x}:{} flags {}", q[0], q[1], q[2])).collect();
        let dead: Vec<_> = g.needed.iter().filter(|&&f| person(&g.p, f).flags & 4 != 0).map(|&f| format!("{:x}", g.p.id(f.into()))).collect();
        g.out.did.push(format!("dead at the end: {}", dead.join(" ")));
        g.out.end = format!("{}{}", state.join(", "), end.err().map_or(String::new(), |e| format!(", {e}")));
        g.out
    })
}
