//! Somebody who does not do what the story wants: from moments all along a list of errands they walk about, touch, talk, press and, unless they are gentle, fight as
//! chance has it; then the player of code goes on with the list from there. Whatever they did, no law of `watch.h` is broken and every page can be left (docs/invariants.md,
//! 9.41). That a list does not end after it is no fault by itself: another answer may well be another story. Each such end is looked at.

use crate::playing::{Files, Input, Playing, State, CIRCLE, CROSS, L1, L2, L3, LEFT, R1, R2, RIGHT, SELECT, SQUARE, TRIANGLE, UP, DOWN};
use crate::watch::{in_threads, Watcher, START};
use story::Form;

const STAGE: u32 = 3;
const GOAL: u32 = 5;
const DT: f32 = 1.0 / 30.0;
/// So many pictures in pages, and they only want to get out; so many more, and they never will.
const TIRED: usize = 45 * 30;
/// `play::Page::AIM`.
const AIM: i32 = 18;
const STUCK: usize = 400 * 30;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum End {
    /// The list came to its end.
    Done,
    /// This errand could not be done.
    Failed(usize),
    /// Still at this errand when the time was up.
    Late(usize),
    /// In this page for minutes, pressing.
    Stuck(i32),
    Broken(String),
}
#[derive(Clone, Debug)]
pub struct Stray {
    /// The errand that was next.
    pub from: usize,
    pub seed: u64,
    pub laws: Vec<String>,
    pub deaths: u32,
    /// Errands that could not be done after it, and were left out.
    pub skipped: Vec<usize>,
    /// Pictures in each page.
    pub pages: Vec<u32>,
    pub end: End,
}
#[derive(Clone, Copy, Debug)]
pub struct Way {
    pub seconds: f32,
    /// Never strikes, shoots or throws.
    pub gentle: bool,
    /// Often presses L2, and shoots with aimed fire where that opens it.
    pub aims: bool,
    /// Tells of each second.
    pub told: bool,
}

struct Hand {
    seed: u64,
    gentle: bool,
    aims: bool,
    input: Input,
    /// Pictures that this goes on for.
    left: usize,
    goal: Option<Form>,
    paged: usize,
    /// Blows borne so far, ticks left to walk away after a blow, and who struck (`gentle` only, Q4).
    borne: i32,
    flee_ticks: usize,
    attackers: Vec<Form>,
    flee_check: usize,
    flee_at: [f32; 2],
    flee_stuck: usize,
    flee_turn: f32,
    flee_turn_ticks: usize,
}
impl Hand {
    fn chance(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 40) as f32 / (1u64 << 24) as f32
    }
    fn one<T: Copy>(&mut self, of: &[T]) -> T {
        of[(self.chance() * of.len() as f32) as usize % of.len()]
    }
    fn in_page(&mut self, page: i32) -> Input {
        self.paged += 1;
        if page == AIM && self.paged < TIRED {
            let pressed = if self.paged % 6 != 0 { 0 } else { self.one(&[R1, R1, R1, R1, R1, CROSS, CROSS, LEFT, RIGHT, DOWN, UP, CIRCLE, L2, START, SQUARE]) };
            return Input { pressed, held: pressed, ..Default::default() };
        }
        let pressed = match self.paged {
            n if n % 8 != 0 => 0,
            n if n < TIRED => self.one(&[CROSS, CROSS, CROSS, CROSS, DOWN, DOWN, DOWN, UP, UP, LEFT, RIGHT, CIRCLE, CIRCLE, SQUARE, TRIANGLE, START, L1, R1, 0, 0]),
            // In turns of ten seconds: back and out; every point given (that page is left only then) and kept; other answers.
            n => match n / 300 % 3 {
                0 => self.one(&[CIRCLE, CIRCLE, CIRCLE, CROSS, DOWN, START]),
                1 => self.one(&[RIGHT, RIGHT, RIGHT, DOWN, START, CROSS, CROSS]),
                _ => self.one(&[CROSS, CROSS, DOWN, UP]),
            },
        };
        Input { pressed, held: pressed, ..Default::default() }
    }
    /// When `gentle` is struck, walk away from active attackers using ordinary stick/jump input (never fighting or weakening `save_can`).
    fn flee(&mut self, p: &Playing, s: &State, me: Form) -> Option<Input> {
        if !self.gentle { return None }
        let borne = p.fight().borne;
        if borne < self.borne {
            self.borne = borne;
            self.flee_ticks = 0;
            self.attackers.clear();
            self.flee_stuck = 0;
            self.flee_turn = 0.0;
            self.flee_turn_ticks = 0;
            self.flee_check = 0;
        } else if borne > self.borne {
            self.borne = borne;
            self.flee_ticks = 45 * 30;
            for f in 1..=u16::MAX {
                if p.id(f.into()) == 0 { continue }
                let (en, hp) = p.enemy(f);
                if en == i32::from(me) && hp > 0.0 && p.there(f) && !self.attackers.contains(&f) {
                    self.attackers.push(f);
                }
            }
        }
        if self.flee_ticks == 0 { return None }
        self.flee_ticks -= 1;
        self.attackers.retain(|&f| {
            let (en, hp) = p.enemy(f);
            en == i32::from(me) && hp > 0.0 && p.there(f)
        });
        let (mut rx, mut ry) = (0.0f32, 0.0f32);
        for &f in &self.attackers {
            let at = p.place(f);
            let (dx, dy) = (s.feet[0] - at[0], s.feet[1] - at[1]);
            let d = dx.hypot(dy);
            if d > 2500.0 { continue }
            let w = 1.0 / d.max(40.0).powi(2);
            rx += dx * w;
            ry += dy * w;
        }
        if rx == 0.0 && ry == 0.0 {
            self.flee_ticks = 0;
            self.flee_turn = 0.0;
            self.flee_turn_ticks = 0;
            return None;
        }
        if self.flee_check == 0 { self.flee_at = [s.feet[0], s.feet[1]] }
        self.flee_check += 1;
        if self.flee_check % 20 == 0 {
            let moved = (s.feet[0] - self.flee_at[0]).hypot(s.feet[1] - self.flee_at[1]);
            self.flee_at = [s.feet[0], s.feet[1]];
            if moved < 15.0 {
                self.flee_stuck += 1;
                self.flee_turn = if self.flee_stuck % 2 == 1 { 1.1 } else { -1.1 };
                self.flee_turn_ticks = 40;
            } else {
                self.flee_stuck = 0;
            }
        }
        if self.flee_turn_ticks > 0 {
            self.flee_turn_ticks -= 1;
            if self.flee_turn_ticks == 0 { self.flee_turn = 0.0 }
        }
        let want = ry.atan2(rx) + self.flee_turn;
        let turn = (want - s.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        let pressed = if self.flee_stuck > 0 && self.flee_ticks % 40 == 0 { TRIANGLE } else { 0 };
        Some(Input {
            walk: if turn.abs() < 1.2 { [0.0, 1.0] } else { [0.0; 2] },
            look: [(-turn * 2.0).clamp(-1.0, 1.0), (-s.pitch * 2.0).clamp(-1.0, 1.0)],
            pressed,
            held: pressed,
        })
    }
    fn walks(&mut self, p: &Playing, s: &State, goals: &[Form], me: Form) -> Input {
        self.paged = 0;
        if let Some(away) = self.flee(p, s, me) { return away }
        if self.left == 0 {
            self.left = 20 + (self.chance() * 130.0) as usize;
            self.input = Input::default();
            let what = self.chance();
            self.goal = (what < 0.55 && !goals.is_empty()).then(|| self.one(goals)).filter(|&g| {
                let at = p.place(g);
                p.there(g) && (at[0] - s.feet[0]).hypot(at[1] - s.feet[1]) < 5000.0
            });
            if self.goal.is_none() && what < 0.9 {
                self.input.walk = [self.chance() * 1.6 - 0.8, self.chance() * 1.6 - 0.4];
                self.input.look = [self.chance() * 1.4 - 0.7, self.chance() * 0.4 - 0.2];
            }
            self.input.held = match self.chance() {
                c if c < 0.1 && !self.gentle => R1,
                c if c < 0.16 => L1,
                _ => 0,
            };
        }
        self.left -= 1;
        let mut out = self.input;
        if let Some(goal) = self.goal {
            let at = p.place(goal);
            let (x, y) = (at[0] - s.feet[0], at[1] - s.feet[1]);
            let turn = (y.atan2(x) - s.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
            out.look = [(-turn * 2.0).clamp(-1.0, 1.0), (((at[2] + 40.0 - s.eye[2]).atan2(x.hypot(y)) - s.pitch) * 2.0).clamp(-1.0, 1.0)];
            out.walk = if turn.abs() < 0.8 && x.hypot(y) > 70.0 { [0.0, 1.0] } else { [0.0; 2] };
        }
        out.pressed = match self.chance() {
            c if s.aim != 0 && c < 0.06 => CROSS,
            c if c > 0.02 => 0,
            c if c < 0.0012 => self.one(&[SELECT, START]),
            _ if self.gentle => self.one(&[TRIANGLE, TRIANGLE, TRIANGLE, L3, R2, SQUARE, LEFT, RIGHT, UP, CROSS]),
            _ => self.one(&[TRIANGLE, TRIANGLE, L3, R2, SQUARE, LEFT, RIGHT, RIGHT, UP, CROSS, R1, R1, R1, R1]),
        };
        if self.aims && self.chance() < 0.03 { out.pressed = L2 }
        out.held |= out.pressed;
        out
    }
}

/// Saves all along a list, one at each errand that begins at a moment when one can save, with that errand.
///
/// # Errors
/// The list does not come to its end when nobody strays.
pub fn moments(files: &Files, list: &[u8]) -> Result<Vec<(usize, Vec<u8>)>, String> {
    let (mut p, mut out, mut last) = (Playing::new(files, list, None), vec![], usize::MAX);
    for _ in 0..120_000 {
        let s = p.step(None, DT)?;
        let at = s.errand as usize;
        if at == list.len() / 12 { return Ok(out) }
        if s.failed != 0 { return Err(format!("the list fails at errand {at} when nobody strays")) }
        if at != last && s.page == 0 && s.waits == 0 {
            if let Some(save) = p.save(0) {
                out.push((at, save));
                last = at;
            }
        }
    }
    Err("the list does not end when nobody strays".into())
}

/// What they may walk to.
#[must_use]
pub fn goals(files: &Files, moment: &[u8]) -> Vec<Form> {
    crate::tries::things(files, moment).into_iter().map(|t| t.form as Form).collect()
}

/// One of them. `goals`: what they may walk to.
#[must_use]
pub fn stray(files: &Files, list: &[u8], moment: &(usize, Vec<u8>), goals: &[Form], seed: u64, way: Way) -> Stray {
    let mut p = Playing::new(files, &list[moment.0 * 12..], None);
    p.take(&moment.1, 0);
    let mut out = Stray { from: moment.0, seed, laws: vec![], deaths: 0, skipped: vec![], pages: vec![0; 32], end: End::Done };
    let (mut watcher, mut now) = (Watcher::default(), 0.0);
    let me = files.player();
    let mut hand = Hand { seed: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1, gentle: way.gentle, aims: way.aims, input: Input::default(), left: 0, goal: None, paged: 0, borne: p.fight().borne, flee_ticks: 0, attackers: vec![], flee_check: 0, flee_at: [0.0; 2], flee_stuck: 0, flee_turn: 0.0, flee_turn_ticks: 0 };
    let (mut talked, mut staged) = (String::new(), Vec::<[u32; 3]>::new());
    let mut step = |p: &mut Playing, input: Option<&Input>, out: &mut Stray| -> Option<State> {
        now += DT;
        let was = p.state();
        match p.step(input, DT) {
            Ok(s) => {
                if way.told {
                    let (talk, stages) = (crate::tries::talk(p), p.quests());
                    if talk != talked { println!("  {now:7.1} talk: {talk}") }
                    talked = talk;
                    for q in stages.iter().filter(|q| !staged.contains(q)) { println!("  {now:7.1} quest {:x} is at {}, {}", q[0], q[1], q[2]) }
                    staged = stages;
                }
                // D1 is about a player who does what is wanted: before one leaves the doctor's there is no book, no fighting and no sneaking, for as long as one likes.
                let idle = |l: &String| ["control 1 ", "control 2 ", "control 6 "].iter().any(|c| l.starts_with("D1 ") && l.contains(c));
                out.laws.extend(watcher.step(p, DT, now).into_iter().filter(|l| !idle(l)));
                if (s.lost, s.faults) != (0, 0) && out.laws.len() < 20 { out.laws.push(format!("lost {}, faults {}", s.lost, s.faults)) }
                if !s.feet.iter().chain([&s.yaw, &s.pitch]).all(|v| v.is_finite()) { out.laws.push("not a number".into()) }
                out.pages[s.page.clamp(0, 31) as usize] += 1;
                out.deaths = out.deaths.max(p.deaths());
                Some(s)
            }
            Err(e) => {
                out.end = End::Broken(format!("{e}: from {:.0?} in room {}, before {:08x}", was.feet, was.room, p.id(was.aim)));
                None
            }
        }
    };
    for _ in 0..5 {
        if step(&mut p, Some(&Input::default()), &mut out).is_none() { return out }
    }
    p.keep(); // whoever dies comes back to here
    let mut i = 0;
    // For so long, and then until no page is open.
    while (i as f32) * DT < way.seconds || p.state().page != 0 {
        let s = p.state();
        let input = if s.page != 0 { hand.in_page(s.page) } else { hand.walks(&p, &s, goals, me) };
        if way.told && (i % 30 == 0 || input.pressed != 0) {
            println!("{:6.1} page {} aim {} at {:.0?} goal {:x?} presses {:#x} stage of the hand {}", i as f32 * DT, s.page, s.aim, s.feet, hand.goal.map(|g| p.id(g as i32)), input.pressed, hand.left);
        }
        if hand.paged > STUCK { out.end = End::Stuck(s.page); return out }
        if step(&mut p, Some(&input), &mut out).is_none() { return out }
        i += 1;
    }
    // The list in the hands of the player of code: another game that goes on from a save.
    let mut at = moment.0;
    let mut k = 0;
    let mut again = (usize::MAX, 0); // this errand, so often
    'part: while k < (4000.0 / DT) as usize {
        let from = k;
        while p.save(0).is_none() || p.state().page != 0 {
            let s = p.state();
            // Quiet for ten seconds, and then up from the chair (or away at once if `gentle` is struck).
            let struck = hand.gentle && (hand.flee_ticks > 0 || p.fight().borne > hand.borne);
            let input = if s.page != 0 { hand.in_page(s.page) } else if k - from < 300 && !struck { Input::default() } else { hand.walks(&p, &s, goals, me) };
            if step(&mut p, Some(&input), &mut out).is_none() { return out }
            k += 1;
            if k - from == 9000 { out.end = End::Broken(format!("no moment to save for five minutes: {:?}, {:?}, aimed fire {}, who: {:?}", p.state(), p.fight(), crate::aimed::now(&p).state, goals.iter().filter(|&&g| p.enemy(g).0 != 0).map(|&g| (p.id(i32::from(g)), p.enemy(g), p.walker(g))).collect::<Vec<_>>())); return out }
        }
        let save = p.save(0).expect("asked for just now");
        if way.told { println!("saved: {:?}", p.state()) }
        p = Playing::new(files, &list[at * 12..], None);
        p.take(&save, 0);
        p.keep();
        while k < (4000.0 / DT) as usize {
            let Some(s) = step(&mut p, None, &mut out) else { return out };
            k += 1;
            let now = at + s.errand as usize;
            if way.told && k % 150 == 0 {
                let near = |g: &&Form| { let at = p.place(**g); (at[0] - s.feet[0]).hypot(at[1] - s.feet[1]) < 200.0 && (at[2] - s.feet[2]).abs() < 150.0 };
                let doors: Vec<_> = crate::tries::things(files, &moment.1).into_iter().filter(|t| t.kind == 4 || t.kind == 1).map(|t| t.form as Form).collect();
                let near: Vec<_> = doors.iter().filter(near).map(|&g| format!("{:x}{} {:.0?}", p.id(g as i32), if p.opened(g) { "+" } else { "" }, p.place(g))).collect();
                println!("{:6.1} the list, errand {now}, page {}, at {:.0?} yaw {:.1}, behind {}, seat {}, waits {}, aim {:x}, near {near:?}", (i + k) as f32 * DT, s.page, s.feet, s.yaw, s.behind, s.seat, s.waits, p.id(s.aim));
            }
            if now == list.len() / 12 { return out }
            if s.failed != 0 {
                if way.told { println!("not done: errand {now}, quests [number, stage, on] {:x?}", p.quests().iter().filter(|q| q[1] != 0 || q[2] != 0).collect::<Vec<_>>()) }
                // The player of code does not jump, and people may stand in the way: a little about by chance, and once more.
                if again.0 != now { again = (now, 0) }
                again.1 += 1;
                at = now;
                if again.1 < 4 {
                    for n in 0..600 {
                        let s = p.state();
                        let mut input = if s.page != 0 { hand.in_page(s.page) } else { hand.walks(&p, &s, goals, me) };
                        input.pressed |= if s.page == 0 && n % 40 == 0 { TRIANGLE } else { 0 };
                        if step(&mut p, Some(&input), &mut out).is_none() { return out }
                        k += 1;
                    }
                    continue 'part;
                }
                // What one has done already cannot be done again: the rest tells whether it was that. A stage that is waited for is never left out.
                let what = u32::from_le_bytes(list[now * 12..][..4].try_into().unwrap());
                if [STAGE, GOAL].contains(&what) || out.skipped.len() == 8 { out.end = End::Failed(now); return out }
                out.skipped.push(now);
                at = now + 1;
                if at == list.len() / 12 { return out }
                continue 'part;
            }
        }
    }
    out.end = End::Late(at + p.state().errand as usize);
    out
}

/// `runs` of them from moments spread over the list, in three threads.
///
/// # Errors
/// As `moments`.
pub fn strays(files: &Files, list: &[u8], runs: usize, first: u64, way: Way) -> Result<Vec<Stray>, String> {
    let moments: Vec<_> = moments(files, list)?.into_iter().map(|m| (goals(files, &m.1), m)).collect();
    // A step that has no common part with the count comes to each moment before any comes again.
    Ok(in_threads(runs, |i| {
        let seed = first + i as u64;
        let (goals, moment) = &moments[(seed as usize * 7919) % moments.len()];
        stray(files, list, moment, goals, seed, way)
    }))
}
