//! Everything that one can touch, tried once: from one moment of a game the player is put before each thing, uses it with the button, and
//! what follows is noted. Of people every answer that they ever offer is chosen, and each talk is led to its end.

use crate::menus::Page;
use crate::playing::{Files, Input, Playing, Raw, CROSS};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::ffi::{c_char, c_int, CStr};
use story::Form;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Thing {
    pub id: u32,
    pub form: i32,
    pub kind: i32,
    count: i32,
    flags: i32,
    now: i32,
    script: i32,
    thing: i32,
    pub room: i32,
    leads: i32,
    visible: i32,
    items: i32,
    /// It has a size, and if it can be taken a model: without them the engine does not look at it.
    shape: i32,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Talk {
    who: i32,
    speaking: i32,
    answers: i32,
    at: i32,
    choosing: i32,
    topic: [i32; 14],
    line: [i32; 14],
    ends: [i32; 14],
}
#[repr(C)]
struct Told {
    what: *const c_char,
    name: *const c_char,
    a: i32,
    b: i32,
    c: f32,
}
extern "C" {
    fn tries_thing(p: *const Raw, i: c_int, out: *mut Thing) -> c_int;
    fn tries_go(p: *mut Raw, f: Form) -> c_int;
    fn tries_spot(p: *mut Raw, f: Form, n: c_int) -> c_int;
    fn tries_listen(p: *mut Raw);
    fn tries_told(p: *const Raw, i: c_int, out: *mut Told) -> c_int;
    fn tries_talk(p: *const Raw, t: *mut Talk);
    fn tries_held(p: *const Raw) -> c_int;
    fn tries_pieces(p: *const Raw, who: Form) -> c_int;
}

const PERSON: i32 = 1;
const DOOR: i32 = 4;
const ITEM: i32 = 5;
const CONTAINER: i32 = 6;
const ACTIVATOR: i32 = 7;
const SEAT: i32 = 8;
const DEAD: i32 = 4;
const LOCKED: i32 = 8;
const BROKEN: i32 = 32;
const DOWN: u16 = 32;
const CIRCLE: u16 = 2;
const TRIANGLE: u16 = 8;
const START: u16 = 16384;
const IDLE: usize = 160;
const PICTURE: f32 = 1.0 / 30.0;
/// Pages, as `Page` in menu.h counts them.
const CHEST: i32 = Page::Container as i32;
const TALK: i32 = Page::Talk as i32;
const BOX: i32 = Page::Box as i32;
/// Choices after which a talk should come to its end, and after which it counts as one that has none.
const ENOUGH: usize = 60;
const ENDLESS: usize = 200;

/// What became of one thing.
#[derive(Clone, Debug, Default)]
pub struct Tried {
    pub thing: Thing,
    pub kind: &'static str,
    /// It does what the files ask for, as far as that can be seen from outside.
    pub does: bool,
    /// What was seen, in a word or two.
    pub what: &'static str,
    /// Functions that its scripts called and the engine does not have, or does nothing for.
    pub lacks: BTreeSet<String>,
    /// The same without a press.
    pub idle: BTreeSet<String>,
    pub told: BTreeMap<String, usize>,
    pub faults: i32,
    /// Lists that were full.
    pub lost: i32,
    /// Afterwards the player could not go on.
    pub hangs: bool,
    /// Of people: how many answers they offered, and how many talks it took to choose each.
    pub answers: usize,
    pub talks: usize,
}

impl Playing<'_> {
    /// The topics that can be chosen now, by their numbers in the game's files: for writing errands.
    #[must_use]
    pub fn offered(&self) -> Vec<u32> {
        let mut t = Talk::default();
        // SAFETY: as in `Hands::press`.
        unsafe { tries_talk(self.raw, &mut t) };
        let choosing = t.who != 0 && t.speaking == 0 && t.choosing != 0;
        t.topic[..if choosing { t.answers as usize } else { 0 }].iter().map(|f| self.id(*f)).collect()
    }
}

/// A talk as numbers: with whom, which line is said or, when the player is to choose, topic and line of each answer, `!` where it ends the talk.
#[must_use]
pub fn talk(p: &Playing) -> String {
    let mut t = Talk::default();
    // SAFETY: `raw` is from playing_new and lives as long as `p`; the shape is the shim's.
    unsafe { tries_talk(p.raw, &mut t) };
    let answers = (0..t.answers as usize).map(|i| format!("{:x}/{:x}{}", p.id(t.topic[i]), p.id(t.line[i]), if t.ends[i] != 0 { "!" } else { "" }));
    match (t.who, t.speaking) {
        (0, _) => String::new(),
        (who, 0) => format!("{:x} waits at {} of {}", p.id(who), t.at, answers.collect::<Vec<_>>().join(" ")),
        (who, line) => format!("{:x} says {:x}", p.id(who), p.id(line)),
    }
}

/// Presses the buttons: leads talks along a plan, then to answers that nobody has chosen yet, and leaves every page.
#[derive(Default)]
struct Hands {
    plan: VecDeque<i32>,
    path: Vec<i32>,
    chosen: HashMap<i32, u32>,
    /// Lines that were offered, and the way to each.
    offered: BTreeMap<i32, Vec<i32>>,
    aims: Option<i32>,
    beat: u32,
    boxes: u32,
    page: i32,
    on_page: u32,
}
impl Hands {
    fn press(&mut self, p: &Playing) -> Input {
        let page = p.state().page;
        self.beat += 1;
        self.on_page = if page == self.page { self.on_page + 1 } else { 0 };
        if page == BOX && self.on_page == 0 {
            self.boxes += 1;
        }
        self.page = page;
        let mut t = Talk::default();
        // SAFETY, here and below: `raw` is from playing_new and lives as long as `p`; what is written to has the shape that the shim knows.
        unsafe { tries_talk(p.raw, &mut t) };
        let choosing = page == TALK && t.speaking == 0 && t.answers > 0 && t.choosing != 0;
        if !choosing {
            if let Some(line) = self.aims.take() {
                *self.chosen.entry(line).or_default() += 1;
                self.path.push(line);
            }
        }
        // These pages ask whether one wants to keep what one chose, and hear the answer only after a moment.
        if (Page::Looks as i32..=Page::Traits as i32).contains(&page) {
            let pressed = match self.on_page % 24 {
                8 => START,
                20 => CROSS,
                _ => 0,
            };
            return Input { pressed, held: pressed, ..Default::default() };
        }
        if self.beat % 2 == 0 {
            return Input::default(); // a button must be let go before it counts again
        }
        let pressed = match page {
            0 => 0,
            TALK if !choosing => CROSS,
            TALK => {
                let all = &t.line[..t.answers as usize];
                for l in all {
                    self.offered.entry(*l).or_insert_with(|| self.path.clone());
                }
                let which = self.which(all, &t.ends);
                self.aims = Some(all[which]);
                if t.at == which as i32 { CROSS } else { DOWN }
            }
            CHEST if self.on_page < 4 => TRIANGLE,
            CHEST => CIRCLE,
            BOX if self.on_page / 2 < self.boxes % 5 => DOWN,
            BOX => CROSS,
            _ => [CIRCLE, START, CROSS, DOWN, START, CROSS, crate::playing::RIGHT][self.beat as usize / 2 % 7],
        };
        Input { pressed, held: pressed, ..Default::default() }
    }
    fn which(&mut self, all: &[i32], ends: &[i32]) -> usize {
        if let Some(i) = self.aims.and_then(|a| all.iter().position(|l| *l == a)) {
            return i;
        }
        if let Some(i) = self.plan.pop_front().and_then(|l| all.iter().position(|x| *x == l)) {
            return i;
        }
        self.plan.clear(); // chance led elsewhere
        if self.path.len() > ENOUGH {
            if let Some(i) = (0..all.len()).find(|&i| ends[i] != 0) {
                return i;
            }
        }
        (0..all.len()).min_by_key(|&i| self.chosen.get(&all[i]).copied().unwrap_or(0)).unwrap_or(0)
    }
}

/// How something went, as it was seen.
struct Seen {
    /// Told in the picture of the press or right after it.
    at_once: Vec<(String, i32, i32)>,
    later: Vec<(String, i32, i32)>,
    lacks: BTreeSet<String>,
    pages: BTreeSet<i32>,
    loads: i32,
    room: i32,
    seat: i32,
    hangs: bool,
}

fn told(p: &Playing) -> (Vec<(String, i32, i32)>, BTreeSet<String>) {
    let (mut all, mut lacks) = (vec![], BTreeSet::new());
    for i in 0.. {
        let mut t = Told { what: std::ptr::null(), name: std::ptr::null(), a: 0, b: 0, c: 0.0 };
        if unsafe { tries_told(p.raw, i, &mut t) } == 0 {
            break;
        }
        let word = |s: *const c_char| unsafe { CStr::from_ptr(s) }.to_string_lossy().into_owned();
        let what = word(t.what);
        if what == "lacks" {
            let name = word(t.name);
            lacks.insert(if name.is_empty() { story::function_name(t.a as u16).unwrap_or("?").to_string() } else { name });
        } else {
            all.push((what, t.a, t.b));
        }
    }
    (all, lacks)
}

/// Goes on until nothing holds the player for `calm` seconds: no page, no scene, no script that has taken the walking. False: that never came.
fn go_on(p: &mut Playing, hands: &mut Hands, calm: f32, most: f32, seen: &mut dyn FnMut(&Playing)) -> Result<bool, String> {
    let mut quiet = 0.0;
    for _ in 0..(most / PICTURE) as usize {
        let input = hands.press(p);
        p.step(Some(&input), PICTURE)?;
        seen(p);
        quiet = if unsafe { tries_held(p.raw) } & 3 == 0 { quiet + PICTURE } else { 0.0 };
        if quiet >= calm {
            return Ok(true);
        }
        if hands.path.len() > ENDLESS {
            return Ok(false);
        }
    }
    Ok(false)
}

/// The game goes on from the moment, with the player before the thing. None: one cannot stand where it can be looked at.
fn before<'a>(files: &'a Files, moment: &[u8], t: &Thing) -> Result<Option<Playing<'a>>, String> {
    let mut p = Playing::new(files, &[], None);
    p.take(moment, 0);
    let form = t.form as Form;
    let idle = Input::default();
    for _ in 0..3 {
        p.step(Some(&idle), PICTURE)?;
    }
    if unsafe { tries_go(p.raw, form) } == 0 {
        return Ok(None);
    }
    // What begins when one comes in is led to its end first.
    let mut hands = Hands::default();
    go_on(&mut p, &mut hands, 0.5, 120.0, &mut |_| ())?;
    for n in 0.. {
        match unsafe { tries_spot(p.raw, form, n) } {
            -1 => return Ok(None),
            0 => continue,
            _ => {}
        }
        let s = p.step(Some(&idle), PICTURE)?;
        if s.aim == t.form {
            return Ok(Some(p));
        }
        go_on(&mut p, &mut hands, 0.0, 60.0, &mut |_| ())?;
        if p.state().room != t.room && unsafe { tries_go(p.raw, form) } == 0 {
            return Ok(None);
        }
    }
    Ok(None)
}

type Always = (BTreeSet<(String, i32)>, BTreeSet<String>);

/// What is told there without a press.
fn without(p: &mut Playing) -> Result<Always, String> {
    unsafe { tries_listen(p.raw) };
    for _ in 0..IDLE {
        p.step(Some(&Input::default()), PICTURE)?;
    }
    let (all, lacks) = told(p);
    Ok((all.into_iter().map(|w| (w.0, w.1)).collect(), lacks))
}

fn press(p: &mut Playing, hands: &mut Hands, (always, idle_lacks): &Always) -> Result<Seen, String> {
    let loads = p.state().loads;
    unsafe { tries_listen(p.raw) };
    let (mut pages, mut seat) = (BTreeSet::new(), 0);
    p.step(Some(&Input { pressed: CROSS, held: CROSS, ..Default::default() }), PICTURE)?;
    pages.insert(p.state().page);
    seat = seat.max(p.state().seat);
    for _ in 0..2 {
        p.step(Some(&Input::default()), PICTURE)?;
        pages.insert(p.state().page);
        seat = seat.max(p.state().seat);
    }
    let first = told(p).0.len();
    let could = go_on(p, hands, 4.0, 240.0, &mut |p| { pages.insert(p.state().page); })?;
    let (all, lacks) = told(p);
    let lacks = &lacks - idle_lacks;
    let own = |of: &[(String, i32, i32)]| of.iter().filter(|w| !always.contains(&(w.0.clone(), w.1))).cloned().collect::<Vec<_>>();
    let s = p.state();
    Ok(Seen { at_once: own(&all[..first]), later: own(&all[first..]), lacks, pages, loads: s.loads - loads, room: s.room, seat, hangs: !could })
}

fn try_one(files: &Files, moment: &[u8], t: &Thing) -> Result<Tried, String> {
    let kind = match t.kind {
        PERSON if t.now & DEAD != 0 => "the dead",
        PERSON => "people",
        DOOR if t.leads >= 0 => "doors to elsewhere",
        DOOR => "doors within",
        ITEM => "things to take",
        CONTAINER => "containers",
        SEAT if t.count == 2 => "beds",
        SEAT if t.count == 1 => "seats",
        SEAT => "places to stand at",
        _ => ["machines and plants", "terminals", "people behind a speaker", "water"][t.thing.clamp(0, 3) as usize],
    };
    let mut out = Tried { thing: *t, kind, ..Default::default() };
    if t.kind != PERSON && t.shape == 0 {
        out.what = if t.kind == ITEM { "is part of the room" } else { "has no shape" };
        return Ok(out);
    }
    if t.now & BROKEN != 0 && matches!(t.kind, DOOR | ACTIVATOR) {
        (out.does, out.what) = (true, "is done for, and nobody can use it");
        return Ok(out);
    }
    let Some(mut p) = before(files, moment, t)? else {
        out.what = "cannot be looked at";
        return Ok(out);
    };
    let (faults, lost) = (p.state().faults, p.state().lost);
    let has = |p: &Playing| unsafe { tries_pieces(p.raw, story_player(files)) };
    let pieces = has(&p);
    let mut hands = Hands::default();
    let always = before(files, moment, t)?.map_or(Ok(Always::default()), |mut p| without(&mut p))?;
    out.idle = always.1.clone();
    let seen = press(&mut p, &mut hands, &always)?;
    let note = |out: &mut Tried, seen: &Seen, p: &Playing| {
        out.lacks.extend(seen.lacks.iter().cloned());
        for (w, _, _) in seen.at_once.iter().chain(&seen.later) {
            *out.told.entry(w.clone()).or_default() += 1;
        }
        out.faults += p.state().faults - faults;
        out.lost += p.state().lost - lost;
        out.hangs |= seen.hangs;
    };
    note(&mut out, &seen, &p);
    let at_once = |what: &str| seen.at_once.iter().any(|w| w.0 == what);
    let locked = t.now & LOCKED != 0;
    (out.does, out.what) = match t.kind {
        PERSON if t.now & DEAD != 0 => (seen.pages.contains(&CHEST), "opens"),
        PERSON => {
            out.talks = 1;
            let spoke = at_once("line_started");
            // Until every answer that was ever offered has been chosen once.
            while let Some((line, path)) = hands.offered.iter().find(|(l, _)| !hands.chosen.contains_key(l)).map(|(l, p)| (*l, p.clone())) {
                let Some(mut p) = before(files, moment, t)? else { break };
                hands.path.clear();
                hands.plan = path.into_iter().chain([line]).collect();
                hands.aims = None;
                let seen = press(&mut p, &mut hands, &always)?;
                note(&mut out, &seen, &p);
                out.talks += 1;
                hands.chosen.entry(line).or_default(); // chance did not offer it again
            }
            out.answers = hands.offered.len();
            if spoke { (true, if out.answers > 0 { "talks" } else { "says something" }) } else { (at_once("no_line"), "has nothing to say") }
        }
        DOOR if locked => (false, "locked"),
        DOOR if t.leads == i32::from(story::NO_ROOM) => (false, "leads to a place that is not on the disc"),
        DOOR if t.leads >= 0 => (seen.loads > 0 && seen.room == t.leads || t.leads == t.room, "leads there"),
        DOOR => (p.opened(t.form as Form) != (t.now & 16 != 0), "opens"),
        ITEM => (!p.visible(t.form as Form) && has(&p) > pieces, "is taken"),
        CONTAINER if locked => (false, "locked"),
        CONTAINER if !seen.pages.contains(&CHEST) && t.script & 3 != 0 => (!seen.at_once.is_empty(), "its script decides"),
        CONTAINER => (seen.pages.contains(&CHEST), "opens"),
        SEAT if t.count == 0 => (seen.seat == t.form, "does nothing"),
        SEAT if t.script & 4 != 0 => (seen.seat != t.form, "somebody has it"),
        SEAT => (seen.seat == t.form, if t.count == 2 { "one lies on it" } else { "one sits on it" }),
        ACTIVATOR | _ => {
            let does = !seen.at_once.is_empty();
            match (does, t.script & 3) {
                (true, _) => (true, "does something"),
                (_, 0) => (false, "has no script"),
                (_, 1) => (true, "does not listen to a hand"),
                _ => (false, "its script does nothing"),
            }
        }
    };
    Ok(out)
}

fn story_player(files: &Files) -> Form {
    files.player()
}

/// All that is there to be tried at this moment: visible, in a place on the disc.
#[must_use]
pub fn things(files: &Files, moment: &[u8]) -> Vec<Thing> {
    let mut p = Playing::new(files, &[], None);
    p.take(moment, 0);
    let all = (0..).map_while(|i| { let mut t = Thing::default(); (unsafe { tries_thing(p.raw, i, &mut t) } != 0).then_some(t) });
    all.filter(|t| t.visible != 0 && (0..files.rooms() as i32).contains(&t.room) && matches!(t.kind, PERSON | DOOR..=SEAT) && t.form != i32::from(files.player())).collect()
}

/// Tries them all, four at a time. The moment: a save.
pub fn all(files: &Files, moment: &[u8], only: Option<u32>) -> Result<Vec<Tried>, String> {
    let things: Vec<Thing> = things(files, moment).into_iter().filter(|t| only.is_none_or(|o| o == t.id)).collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let some = || std::iter::from_fn(|| things.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))).map(|t| Ok((t.form, try_one(files, moment, t).map_err(|e| format!("{:08X}: {e}", t.id))?))).collect::<Result<Vec<_>, String>>();
    let parts: Vec<_> = std::thread::scope(|s| (0..4).map(|_| s.spawn(some)).collect::<Vec<_>>().into_iter().map(|h| h.join().expect("a player")).collect());
    let mut done = parts.into_iter().collect::<Result<Vec<_>, _>>()?.concat();
    done.sort_by_key(|t| t.0);
    let mut done: Vec<Tried> = done.into_iter().map(|t| t.1).collect();
    // Scripts that run by the clock lack things wherever one stands: what was called without a press anywhere is no thing's own.
    let always: BTreeSet<String> = done.iter().flat_map(|t| t.idle.iter().cloned()).collect();
    done.iter_mut().for_each(|t| t.lacks.retain(|l| !always.contains(l)));
    Ok(done)
}

pub const HEAD: &str = "| Kind | There | Do what they should | Do not | Of all, functions they call in vain | Faults | Hang |\n|---|---|---|---|---|---|---|";

/// The table by kind, a line each.
#[must_use]
pub fn table(all: &[Tried]) -> Vec<String> {
    let kinds: BTreeSet<&str> = all.iter().map(|t| t.kind).collect();
    kinds
        .into_iter()
        .map(|k| {
            let of: Vec<_> = all.iter().filter(|t| t.kind == k).collect();
            let count = |how: &dyn Fn(&Tried) -> bool| of.iter().filter(|t| how(t)).count();
            let named = |of: BTreeMap<String, usize>| of.iter().map(|(w, n)| format!("{w} {n}")).collect::<Vec<_>>().join(", ");
            let (mut not, mut lacks) = (BTreeMap::new(), BTreeMap::new());
            of.iter().filter(|t| !t.does).for_each(|t| *not.entry(t.what.to_string()).or_insert(0) += 1);
            of.iter().flat_map(|t| &t.lacks).for_each(|l| *lacks.entry(l.clone()).or_insert(0) += 1);
            format!("| {k} | {} | {} | {} | {} | {} | {} |", of.len(), count(&|t| t.does), named(not), named(lacks), count(&|t| t.faults > 0), count(&|t| t.hangs))
        })
        .collect()
}
