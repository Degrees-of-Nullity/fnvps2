//! The player who presses anything: a deterministic, sense-guided random pad player for Kilnlight.
//!
//! It reads where people, doors, enemies and things are, walks to them on the left stick, looks at
//! them on the right stick, and then does something at random there with the pad (short taps, long
//! holds, two buttons at once). Every tenth of a minute it saves, loads into a fresh game and runs
//! both under the same 300 pictures of buttons, comparing what the laws say a save holds. Every
//! half minute it asks, on a copy reached by replaying the pad history, whether a fixed short list
//! of button series gets the player walking again.
//!
//! Starting points are prepared before the clock starts by letting Kilnlight's own errand player
//! bring a fresh game to a story moment, then saving there. From the first timed picture to the
//! last, every input is a pad frame (`Input`). Nothing in the story is changed except a fixture:
//! a hackable terminal in the hall and an exterior world on the two places, so that the terminal
//! and map features of the engine can actually be reached through the pad in this small game.

#[path = "../../../kilnlight/src/aim.rs"]
mod aim;
#[path = "../../../kilnlight/src/clay.rs"]
mod clay;
#[path = "../../../kilnlight/src/rats.rs"]
mod rats;
#[allow(dead_code)]
#[path = "../../../kilnlight/src/tale.rs"]
mod tale;
#[path = "../../../kilnlight/src/yard.rs"]
mod yard;

use playcheck::aimed;
use playcheck::menus::Page;
use playcheck::playing::{
    errands, Files, Input, Playing, State, CIRCLE, CROSS, DOWN, L1, L2, L3, LEFT, R1, R2, RIGHT, SELECT, SQUARE, START, TRIANGLE, UP,
};
use playcheck::watch::{differs, Watcher};
use playcheck::wild::{person, whole};
use std::collections::{BTreeMap, VecDeque};
use story::small::id;
use story::{Form, Kind, Placed, NO_INSTANCE};

const DT: f32 = 1.0 / 30.0;
const STORY: u32 = 0x1234_5678;
const REST: i32 = Page::Rest as i32;
const AIM: i32 = Page::Aim as i32;
const BOOK: i32 = Page::Book as i32;
const HACK: i32 = Page::Hack as i32;
const TALK: i32 = Page::Talk as i32;
const TRADE: i32 = Page::Trade as i32;
const CONTAINER: i32 = Page::Container as i32;
const BOX: i32 = Page::Box as i32;
const PAUSE: i32 = Page::Pause as i32;
const LOCK: i32 = Page::Lock as i32;
const TITLE: i32 = Page::Title as i32;
const TERMINAL_ID: u32 = 0x0007_7770;

// -------------------------------------------------------------------------------------------------
// Deterministic chance.

struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Rng {
        Rng((seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03) | 1)
    }
    fn u32(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as u32
    }
    fn chance(&mut self) -> f32 {
        (self.u32() >> 8) as f32 / (1u32 << 24) as f32
    }
    fn below(&mut self, n: usize) -> usize {
        if n == 0 { 0 } else { self.u32() as usize % n }
    }
    fn one<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.below(of.len())]
    }
}

// -------------------------------------------------------------------------------------------------
// The small fixture added to Kilnlight so that every feature the second order names can be reached
// by the pad in this game: a hackable terminal in the hall and an exterior world on the two places.

struct Info {
    form: Form,
    id: u32,
    kind: u8,
    place: Form,
    orig_at: [f32; 3],
    middle: [f32; 3],
    size: f32,
    other: Form,
}
impl Info {
    fn center(&self, p: &Playing) -> [f32; 3] {
        let at = p.place(self.form);
        [
            at[0] + self.middle[0] - self.orig_at[0],
            at[1] + self.middle[1] - self.orig_at[1],
            at[2] + self.middle[2] - self.orig_at[2],
        ]
    }
}

struct World {
    files: Files,
    infos: Vec<Info>,
    people: Vec<Form>,
    doors: Vec<Form>,
    me: Form,
    terminal: Form,
    rat_forms: Vec<Form>,
    potter: Form,
    door_forms: Vec<Form>,
    shelf: Form,
    coal_heap: Form,
    coal: Form,
    gate: Form,
    gun: Form,
    items: Vec<Form>,
    #[allow(dead_code)]
    container_forms: Vec<Form>,
    #[allow(dead_code)]
    kiln: Form,
    #[allow(dead_code)]
    hall: Form,
    #[allow(dead_code)]
    yard: Form,
}

fn make_world() -> Result<World, String> {
    let mut t = tale::make();
    // The usual player knows too little Science to open even the easiest lock/terminal (25 needed).
    // A fixture-only base makes the terminal and the locked till reachable in this small game.
    t.story.settings.skill_base = 20.0;
    let w = t.story.define(0x000D_A726, Kind::World, 0);
    for (i, p) in t.story.places.iter_mut().enumerate() {
        p.world = w;
        p.x = if i == 0 { -18 } else { 8 };
        p.y = 0;
        p.room = i as u16;
    }
    let hall = t.story.known_form(id::HALL).ok_or("no hall")?;
    let yard = t.story.known_form(id::YARD).ok_or("no yard")?;
    let ledger = t.story.known_form(id::LEDGER).ok_or("no ledger")?;
    let li = usize::from(t.story.forms[ledger as usize].index);
    let mut term: Placed = t.story.placed[li];
    let term_form = t.story.define(TERMINAL_ID, Kind::Placed, t.story.placed.len());
    term.form = term_form;
    term.place = hall;
    term.at = [175.0, 115.0, 0.0];
    term.middle = [175.0, 115.0, 44.0];
    term.size = 22.0;
    term.lock = 1; // very easy, needs Science 25
    term.key = 0;
    term.flags = 0;
    term.instance = NO_INSTANCE;
    term.other = t.story.known_form(id::PAGE).ok_or("no page message")?;
    t.story.placed.push(term);

    let mut infos = Vec::new();
    let mut people = Vec::new();
    let mut doors = Vec::new();
    let mut rat_forms = Vec::new();
    let mut door_forms = Vec::new();
    let mut container_forms = Vec::new();
    for p in &t.story.placed {
        let fid = t.story.forms[p.form as usize].id;
        infos.push(Info { form: p.form, id: fid, kind: p.kind, place: p.place, orig_at: p.at, middle: p.middle, size: p.size, other: p.other });
        if p.kind == 1 {
            people.push(p.form);
        }
        if p.kind == 4 {
            doors.push(p.form);
            if p.other != 0 {
                door_forms.push(p.form);
            }
        }
        if p.kind == 6 {
            container_forms.push(p.form);
        }
        if [rats::more::RATS[0], rats::more::RATS[1], rats::more::RATS[2], rats::more::SLY, rats::more::OLD, rats::more::NEST[0], rats::more::NEST[1]].contains(&fid) {
            rat_forms.push(p.form);
        }
    }
    let me = t.story.known_form(id::ME).ok_or("no player")?;
    let potter = t.story.known_form(id::POTTER).ok_or("no potter")?;
    let shelf = t.story.known_form(id::SHELF).ok_or("no shelf")?;
    let kiln = t.story.known_form(id::KILN).ok_or("no kiln")?;
    let coal_heap = t.story.known_form(id::COAL_HEAP).ok_or("no coal heap")?;
    let coal = t.story.known_form(id::COAL).ok_or("no coal")?;
    let gate = t.story.known_form(tale::more::GATE).ok_or("no gate")?;
    let gun = t.story.known_form(rats::more::PEG_GUN).unwrap_or(0);
    let items: Vec<Form> = t.story.items.iter().map(|i| i.form).collect();
    let story_bytes = aim::table().behind(t.story.bytes());
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.iter().cloned().map(Some).collect();
    let files = Files::new(&story_bytes, &rooms, &casts, &t.looks)?;
    Ok(World { files, infos, people, doors, me, terminal: term_form, rat_forms, potter, door_forms, shelf, coal_heap, coal, gate, gun, items, container_forms, kiln, hall, yard })
}

// -------------------------------------------------------------------------------------------------
// Starting moments before the clock starts.

const START_EARLY: usize = 0;
const START_TALK: usize = 1;
const START_MID: usize = 2;
const START_COAL: usize = 3;

fn calm_save(p: &mut Playing) -> Result<Vec<u8>, String> {
    let mut age = 0usize;
    for _ in 0..2400 {
        let cur = p.state().page;
        let inp = if cur != 0 && age % 16 == 15 {
            if cur == TALK || cur == BOX { tap(CROSS) } else { tap(CIRCLE) }
        } else {
            Input::default()
        };
        age = if cur != 0 { age + 1 } else { 0 };
        let s = p.step(Some(&inp), DT)?;
        if s.page == 0 && !p.menu_pending() {
            if let Some(save) = p.save(STORY) {
                return Ok(save);
            }
        }
    }
    Err(format!("no calm save: page {}, {:?}", p.state().page, p.state()))
}

fn prepare_prefix(world: &World, prefix: usize) -> Result<Vec<u8>, String> {
    if prefix == 0 {
        let mut p = Playing::new(&world.files, &[], None);
        return calm_save(&mut p);
    }
    let list = errands(&tale::ERRANDS[..prefix]);
    let mut p = Playing::new(&world.files, &list, None);
    let mut done = false;
    for _ in 0..20_000 {
        let s = p.step(None, DT)?;
        if s.failed != 0 {
            return Err(format!("starting errand {} failed", s.errand));
        }
        if s.errand as usize >= prefix {
            done = true;
            break;
        }
    }
    if !done {
        return Err("starting errands did not finish".into());
    }
    let save = calm_save(&mut p)?;
    Ok(save)
}

fn prepare(world: &World, which: usize) -> Result<Vec<u8>, String> {
    let prefix = match which {
        START_EARLY => 0,
        START_TALK => 4,
        START_MID => 6,
        _ => 3,
    };
    prepare_prefix(world, prefix)
}

// -------------------------------------------------------------------------------------------------
// Counters, filled only where the thing really happens in the game.

#[derive(Clone)]
struct Pairs {
    events: VecDeque<(usize, u8)>,
    count: [[u64; 8]; 8],
}
impl Default for Pairs {
    fn default() -> Pairs { Pairs { events: VecDeque::new(), count: [[0; 8]; 8] } }
}
impl Pairs {
    const WINDOW: usize = 150; // 5 s at 30 pictures a second
    fn add(&mut self, frame: usize, area: u8) {
        let a = usize::from(area).min(7);
        while self.events.front().is_some_and(|&(f, _)| frame > f + Self::WINDOW) {
            self.events.pop_front();
        }
        for &(_, first) in &self.events {
            self.count[usize::from(first).min(7)][a] += 1;
        }
        self.events.push_back((frame, area));
    }
}

#[derive(Default, Clone)]
struct Counts {
    frames: u64,
    saves: u64,
    loads: u64,
    locks: u64,
    vats: u64,
    kills: u64,
    rests: u64,
    hacks: u64,
    maps: u64,
    talks: u64,
    trades: u64,
    boxes: u64,
    doors: u64,
    fights: u64,
    deaths: u64,
    ways: u64,
    faults: u64,
}

struct Tracker {
    c: Counts,
    prev_page: i32,
    prev_lock: i32,
    prev_fight: bool,
    prev_deaths: u32,
    npc_dead: BTreeMap<Form, bool>,
    door_open: BTreeMap<Form, bool>,
    prev_map: bool,
    in_rest: bool,
    rest_clock: f64,
    rest_advanced: bool,
    rest_marked: bool,
    events_on: bool,
    events: Vec<(usize, u8)>,
    pairs: Pairs,
    prev_day_night: bool,
    prev_hour: f32,
    prev_days: f32,
    last_buttons: VecDeque<u16>,
    faults: Vec<String>,
}

impl Tracker {
    fn new(world: &World, p: &Playing) -> Tracker {
        let mut npc_dead = BTreeMap::new();
        for &f in &world.people {
            if f == world.me { continue }
            npc_dead.insert(f, person(p, f).flags & 4 != 0);
        }
        let door_open = world.doors.iter().map(|&f| (f, p.opened(f))).collect();
        let s = p.state();
        let r = p.rest();
        let fighting = p.fight().foes > 0 || world.people.iter().any(|&f| f != world.me && p.enemy(f).0 == i32::from(world.me));
        let events_on = std::env::var_os("MONKEY_EVENTS").is_some();
        let day_night = p.day_night_now();
        Tracker {
            c: Counts::default(),
            prev_page: s.page,
            prev_lock: p.lock_state().0,
            prev_fight: fighting,
            prev_deaths: p.deaths(),
            npc_dead,
            door_open,
            prev_map: p.book_is_map(),
            in_rest: s.page == REST,
            rest_clock: f64::from(r.days) * 24.0 + f64::from(r.hour),
            rest_advanced: false,
            rest_marked: false,
            events_on,
            events: Vec::new(),
            pairs: Pairs::default(),
            prev_day_night: day_night,
            prev_hour: r.hour,
            prev_days: r.days,
            last_buttons: VecDeque::with_capacity(120),
            faults: Vec::new(),
        }
    }
    fn button(&mut self, inp: &Input) {
        if self.last_buttons.len() == 120 {
            self.last_buttons.pop_front();
        }
        self.last_buttons.push_back(inp.pressed);
    }
    fn emit(&mut self, frame: usize, area: u8) {
        self.pairs.add(frame, area);
        if self.events_on {
            self.events.push((frame, area));
        }
    }
    fn observe(&mut self, world: &World, p: &Playing, frame: usize) {
        let s = p.state();
        self.c.frames += 1;
        let page = s.page;
        if page != self.prev_page {
            match page {
                TALK => { self.c.talks += 1; self.emit(frame, 7); }
                TRADE => { self.c.trades += 1; self.emit(frame, 7); }
                CONTAINER => { self.c.boxes += 1; self.emit(frame, 7); }
                HACK => { self.c.hacks += 1; self.emit(frame, 4); }
                AIM => { self.c.vats += 1; self.emit(frame, 2); }
                _ => {}
            }
        }
        if page == REST {
            let r = p.rest();
            let clock = f64::from(r.days) * 24.0 + f64::from(r.hour);
            if !self.in_rest {
                self.in_rest = true;
                self.rest_clock = clock;
                self.rest_advanced = false;
            } else if (clock - self.rest_clock).abs() > 0.001 {
                self.rest_advanced = true;
            }
            if self.rest_advanced && !self.rest_marked {
                self.rest_marked = true;
                self.emit(frame, 3);
            }
        } else if self.in_rest {
            if self.rest_advanced {
                self.c.rests += 1;
            }
            self.in_rest = false;
            self.rest_marked = false;
        }
        self.prev_page = page;

        let lock = p.lock_state().0;
        if lock != 0 && self.prev_lock == 0 {
            self.c.locks += 1;
            self.emit(frame, 1);
        }
        self.prev_lock = lock;

        let map = p.book_is_map();
        if map && !self.prev_map {
            self.c.maps += 1;
            self.emit(frame, 5);
        }
        self.prev_map = map;

        let fighting = p.fight().foes > 0 || world.people.iter().any(|&f| f != world.me && p.enemy(f).0 == i32::from(world.me) && p.enemy(f).1 > 0.0);
        if fighting && !self.prev_fight {
            self.c.fights += 1;
            self.emit(frame, 7);
        }
        self.prev_fight = fighting;

        for &f in &world.people {
            if f == world.me { continue }
            let n = person(p, f);
            if n.most <= 0.0 { continue }
            let dead = n.flags & 4 != 0;
            let was = self.npc_dead.insert(f, dead).unwrap_or(false);
            if dead && !was {
                self.c.kills += 1;
                self.emit(frame, 2);
            }
        }
        for &f in &world.doors {
            let open = p.opened(f);
            let was = self.door_open.insert(f, open).unwrap_or(false);
            if open && !was {
                self.c.doors += 1;
                self.emit(frame, 7);
            }
        }
        let day_night = p.day_night_now();
        if day_night != self.prev_day_night {
            self.prev_day_night = day_night;
            self.emit(frame, 6);
        }
        let r = p.rest();
        let (prev_t, now_t) = (f64::from(self.prev_days) * 24.0 + f64::from(self.prev_hour), f64::from(r.days) * 24.0 + f64::from(r.hour));
        if (prev_t < 18.0 && now_t >= 18.0) || (prev_t < 6.0 && now_t >= 6.0) || ((prev_t - 18.0) / 24.0).floor() < ((now_t - 18.0) / 24.0).floor() || ((prev_t - 6.0) / 24.0).floor() < ((now_t - 6.0) / 24.0).floor() {
            self.emit(frame, 6);
        }
        self.prev_hour = r.hour;
        self.prev_days = r.days;
        let deaths = p.deaths();
        if deaths > self.prev_deaths {
            self.c.deaths += u64::from(deaths - self.prev_deaths);
            self.prev_deaths = deaths;
        }
    }
}

// -------------------------------------------------------------------------------------------------
// What the player does.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum GoalKind {
    Talk,
    Door,
    Container,
    Activator,
    Item,
    Furniture,
    Enemy,
    Rest,
    Map,
    Pause,
}

#[derive(Clone, Copy, Debug)]
struct Goal {
    kind: GoalKind,
    target: Form,
    expire: usize,
    #[allow(dead_code)]
    tried: usize,
    action_at: usize,
}

struct Brain {
    rng: Rng,
    page: i32,
    page_age: usize,
    rest_begun: bool,
    book_step: usize,
    book_next: usize,
    goal: Option<Goal>,
    hold: u16,
    hold_until: usize,
    last_cross: usize,
    next_shoot: usize,
    next_reload: usize,
    draw_wait: usize,
    l1_until: usize,
    l1_next: usize,
    l1_used: usize,
    weapon_wait: usize,
    vats_try: usize,
    rest_try: usize,
    map_try: usize,
    pause_try: usize,
    walk_jitter: usize,
    last_pos: [f32; 3],
    stuck: usize,
    aim_miss: usize,
    travel_wait: usize,
    ignore: BTreeMap<Form, usize>,
    #[allow(dead_code)]
    debug: bool,
    steer_kind: String,
}

fn wrap(a: f32) -> f32 {
    (a + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI
}

fn tap(b: u16) -> Input {
    Input { pressed: b, held: b, ..Default::default() }
}

fn aim_at(s: &State, at: [f32; 3]) -> (Input, f32, f32) {
    let dx = at[0] - s.feet[0];
    let dy = at[1] - s.feet[1];
    let dist = dx.hypot(dy);
    let want = dy.atan2(dx);
    let turn = wrap(want - s.yaw);
    let want_pitch = (at[2] - s.head[2]).atan2(dist.max(1.0));
    let look = [(-turn * 3.0).clamp(-1.0, 1.0), ((want_pitch - s.pitch) * 3.0).clamp(-1.0, 1.0)];
    (Input { look, ..Default::default() }, turn, dist)
}

fn parse_talk_cursor(s: &str) -> Option<(usize, usize)> {
    let rest = s.split(" waits at ").nth(1)?;
    let mut it = rest.split(" of ");
    let at: usize = it.next()?.parse().ok()?;
    let n: usize = it.next()?.split_whitespace().next()?.parse().ok()?;
    Some((at, n))
}

impl Brain {
    fn new(seed: u64) -> Brain {
        Brain {
            rng: Rng::new(seed),
            page: 0,
            page_age: 0,
            rest_begun: false,
            book_step: 0,
            book_next: 0,
            goal: None,
            hold: 0,
            hold_until: 0,
            last_cross: 0,
            next_shoot: 0,
            next_reload: 0,
            draw_wait: 0,
            l1_until: 0,
            l1_next: 0,
            l1_used: 0,
            weapon_wait: 0,
            vats_try: 0,
            rest_try: 0,
            map_try: 0,
            pause_try: 0,
            walk_jitter: 0,
            last_pos: [0.0; 3],
            stuck: 0,
            aim_miss: 0,
            travel_wait: 0,
            ignore: BTreeMap::new(),
            debug: std::env::var_os("MONKEY_TRACE").is_some(),
            steer_kind: std::env::var("MONKEY_STEER").unwrap_or_default(),
        }
    }

    fn page_input(&mut self, p: &Playing, _frame: usize, page: i32, trades_done: u64) -> Input {
        if page != self.page {
            self.page = page;
            self.page_age = 0;
            self.rest_begun = false;
            self.book_step = 0;
            self.book_next = 12;
        }
        self.page_age += 1;
        match page {
            REST => {
                if self.page_age < 13 {
                    Input::default()
                } else if !self.rest_begun {
                    if self.page_age == 13 && self.rng.chance() < 0.25 && p.rest().asked < 6 {
                        tap(R1)
                    } else if self.page_age >= 16 {
                        self.rest_begun = true;
                        tap(CROSS)
                    } else {
                        Input::default()
                    }
                } else if self.page_age > 90 {
                    tap(CIRCLE)
                } else {
                    Input::default()
                }
            }
            BOOK => {
                if self.page_age < 13 {
                    return Input::default();
                }
                if p.book_is_map() {
                    if self.page_age == 22 {
                        return tap(SQUARE);
                    }
                    if self.page_age >= 40 {
                        return tap(CIRCLE);
                    }
                    return Input::default();
                }
                if self.page_age >= self.book_next && self.page_age < 80 {
                    self.book_next = self.page_age + 4;
                    self.book_step += 1;
                    if self.book_step <= 6 {
                        return tap(R1);
                    }
                }
                if self.page_age >= 90 {
                    return tap(CIRCLE);
                }
                Input::default()
            }
            TALK => {
                if self.page_age < 12 {
                    return Input::default();
                }
                if self.page_age % 8 != 0 {
                    return Input::default();
                }
                let offered = p.offered();
                if !offered.is_empty() {
                    let s = playcheck::tries::talk(p);
                    let (at, n) = parse_talk_cursor(&s).unwrap_or((0, offered.len()));
                    let want = if trades_done == 0 && offered.contains(&id::PRICE) {
                        offered.iter().position(|&x| x == id::PRICE)
                    } else if offered.contains(&id::WORK) {
                        offered.iter().position(|&x| x == id::WORK)
                    } else if offered.len() > 1 && self.rng.chance() < 0.25 {
                        Some(self.rng.below(offered.len()))
                    } else {
                        Some(0)
                    };
                    if let Some(w) = want {
                        let w = w.min(n.saturating_sub(1));
                        if at != w {
                            return tap(if at < w { DOWN } else { UP });
                        }
                        return tap(CROSS);
                    }
                }
                if self.page_age > 360 {
                    tap(CIRCLE)
                } else {
                    tap(CROSS)
                }
            }
            TRADE => {
                if self.page_age < 13 {
                    return Input::default();
                }
                if self.page_age % 7 == 0 {
                    if self.page_age > 70 {
                        return tap(CIRCLE);
                    }
                    return match (self.page_age / 7) % 5 {
                        0 => tap(CROSS),
                        1 => tap(DOWN),
                        2 => tap(START),
                        3 => tap(CROSS),
                        _ => tap(CIRCLE),
                    };
                }
                Input::default()
            }
            CONTAINER => {
                if self.page_age < 13 {
                    return Input::default();
                }
                if self.page_age % 7 == 0 {
                    if self.page_age > 45 {
                        return tap(CIRCLE);
                    }
                    return match (self.page_age / 7) % 4 {
                        0 => tap(CROSS),
                        1 => tap(DOWN),
                        2 => tap(SQUARE),
                        _ => tap(CROSS),
                    };
                }
                Input::default()
            }
            LOCK => {
                if self.page_age < 13 {
                    return Input::default();
                }
                if self.page_age > 120 {
                    return tap(CIRCLE);
                }
                let held = if self.page_age > 20 && self.page_age % 17 < 5 { CROSS } else { 0 };
                let stick = [(self.page_age as f32 * 0.11).sin().clamp(-1.0, 1.0), 0.0];
                Input { look: stick, held, pressed: if held != 0 && self.page_age % 17 == 20 { CROSS } else { 0 }, ..Default::default() }
            }
            HACK => {
                if self.page_age < 13 {
                    return Input::default();
                }
                if self.page_age > 90 && self.page_age % 9 == 0 {
                    return tap(CIRCLE);
                }
                if self.page_age % 8 == 0 {
                    { let b = self.rng.one(&[CROSS, CROSS, CROSS, DOWN, DOWN, UP, LEFT, RIGHT, CIRCLE]); return tap(b); }
                }
                Input::default()
            }
            AIM => {
                let n = aimed::now(p);
                if n.state == aimed::PLAYS {
                    return Input::default();
                }
                if self.page_age > 150 {
                    return tap(CIRCLE);
                }
                if n.state == aimed::CHOOSES {
                    if self.page_age < 13 {
                        return Input::default();
                    }
                    if self.page_age % 5 == 0 {
                        let r = self.rng.chance();
                        if n.queued > 0 && r < 0.25 {
                            return tap(CROSS);
                        } else if r < 0.45 {
                            return tap(R1);
                        } else if r < 0.65 {
                            return tap(self.rng.one(&[LEFT, RIGHT, UP, DOWN, SQUARE]));
                        } else if n.queued > 0 {
                            return tap(CROSS);
                        } else if r < 0.85 {
                            return tap(R1);
                        } else {
                            return tap(CIRCLE);
                        }
                    }
                }
                Input::default()
            }
            BOX => {
                if self.page_age < 13 {
                    return Input::default();
                }
                if self.page_age % 8 == 0 {
                    if self.page_age > 80 {
                        return tap(CROSS);
                    }
                    return match (self.page_age / 8) % 4 {
                        0 => tap(CROSS),
                        1 => tap(DOWN),
                        2 => tap(CROSS),
                        _ => tap(UP),
                    };
                }
                Input::default()
            }
            PAUSE => {
                if self.page_age < 13 {
                    return Input::default();
                }
                if self.page_age > 50 {
                    return tap(START);
                }
                if self.page_age % 9 == 0 {
                    return match (self.page_age / 9) % 5 {
                        0 => tap(DOWN),
                        1 => tap(CROSS),
                        2 => tap(RIGHT),
                        3 => tap(CIRCLE),
                        _ => tap(START),
                    };
                }
                Input::default()
            }
            TITLE => {
                if self.page_age > 20 && self.page_age % 12 == 0 {
                    return tap(CROSS);
                }
                Input::default()
            }
            _ => {
                if self.page_age < 13 {
                    Input::default()
                } else if self.page_age > 60 || self.page_age % 11 == 0 {
                    if self.page_age > 40 || self.page_age % 22 == 0 { tap(CIRCLE) } else { tap(CROSS) }
                } else {
                    Input::default()
                }
            }
        }
    }

    fn pick_goal(&mut self, world: &World, tracker: &Tracker, p: &Playing, frame: usize) -> Goal {
        let s = p.state();
        let here = s.place as Form;
        let c = &tracker.c;
        let alive = |f: Form| p.visible(f) && p.square(f) == here;
        let enemy_here = world.rat_forms.iter().copied().find(|&f| {
            if !p.visible(f) { return false }
            let n = person(p, f);
            n.most > 0.0 && n.flags & 4 == 0 && p.walker(f).is_some()
        });
        let enemy_anywhere = enemy_here.is_some() || world.rat_forms.iter().any(|&f| {
            let n = person(p, f);
            p.visible(f) && n.most > 0.0 && n.flags & 4 == 0
        });
        let door_to_other = world.door_forms.iter().copied().find(|&f| alive(f));
        if matches!(self.steer_kind.as_str(), "hack_map" | "hack_day" | "day_hack" | "hack_lock" | "hack_vats") && c.hacks == 0 && p.visible(world.terminal) {
            return Goal { kind: GoalKind::Activator, target: world.terminal, expire: frame + 180, tried: 0, action_at: 0 };
        }
        if matches!(self.steer_kind.as_str(), "hack_lock" | "hack_vats") && c.hacks > 0 {
            if let Some(rat) = enemy_here {
                return Goal { kind: GoalKind::Enemy, target: rat, expire: frame + 260, tried: 0, action_at: 0 };
            }
            if enemy_anywhere {
                if let Some(d) = door_to_other {
                    return Goal { kind: GoalKind::Door, target: d, expire: frame + 180, tried: 0, action_at: 0 };
                }
            }
        }
        if self.steer_kind == "fight_day" && c.boxes == 0 && p.visible(world.shelf) {
            return Goal { kind: GoalKind::Container, target: world.shelf, expire: frame + 180, tried: 0, action_at: 0 };
        }
        if self.steer_kind == "hack_day" && c.hacks == 0 && p.visible(world.terminal) {
            return Goal { kind: GoalKind::Activator, target: world.terminal, expire: frame + 180, tried: 0, action_at: 0 };
        }
        if (self.steer_kind == "lock_hack" || self.steer_kind == "vats_hack") && c.hacks == 0 {
            let done = if self.steer_kind == "lock_hack" { c.locks > 0 } else { c.vats > 0 };
            if done {
                if p.visible(world.terminal) {
                    return Goal { kind: GoalKind::Activator, target: world.terminal, expire: frame + 180, tried: 0, action_at: 0 };
                }
            } else if let Some(rat) = enemy_here {
                return Goal { kind: GoalKind::Enemy, target: rat, expire: frame + 260, tried: 0, action_at: 0 };
            } else if enemy_anywhere {
                if let Some(d) = door_to_other {
                    return Goal { kind: GoalKind::Door, target: d, expire: frame + 180, tried: 0, action_at: 0 };
                }
            }
        }
        if c.talks == 0 && p.visible(world.potter) {
            return Goal { kind: GoalKind::Talk, target: world.potter, expire: frame + 180, tried: 0, action_at: 0 };
        }
        if c.trades == 0 && p.visible(world.potter) && c.talks > 0 {
            return Goal { kind: GoalKind::Talk, target: world.potter, expire: frame + 180, tried: 0, action_at: 0 };
        }
        if c.maps == 0 {
            if c.talks + c.trades + c.rests + c.hacks + c.boxes + c.vats + c.locks + c.kills + c.doors + c.fights > 2 {
                return Goal { kind: GoalKind::Map, target: 0, expire: frame + 100, tried: 0, action_at: 0 };
            }
        }
        if c.hacks == 0 && p.visible(world.terminal) {
            return Goal { kind: GoalKind::Activator, target: world.terminal, expire: frame + 180, tried: 0, action_at: 0 };
        }
        if c.boxes == 0 && p.visible(world.shelf) {
            return Goal { kind: GoalKind::Container, target: world.shelf, expire: frame + 170, tried: 0, action_at: 0 };
        }
        // Before the kiln burns there are no rats and no gun: fetch the three pieces of coal and light it.
        if !enemy_anywhere {
            let coal = p.count(world.me, world.coal);
            if coal < 3 {
                if !p.opened(world.gate) && p.visible(world.gate) {
                    return Goal { kind: GoalKind::Door, target: world.gate, expire: frame + 240, tried: 0, action_at: 0 };
                }
                if p.visible(world.coal_heap) {
                    return Goal { kind: GoalKind::Item, target: world.coal_heap, expire: frame + 240, tried: 0, action_at: 0 };
                }
            }
            if coal >= 3 && p.visible(world.kiln) {
                return Goal { kind: GoalKind::Activator, target: world.kiln, expire: frame + 240, tried: 0, action_at: 0 };
            }
        }
        if c.vats == 0 || c.locks == 0 || c.kills == 0 || c.fights == 0 {
            if let Some(rat) = enemy_here {
                return Goal { kind: GoalKind::Enemy, target: rat, expire: frame + 260, tried: 0, action_at: 0 };
            }
            if enemy_anywhere {
                if let Some(d) = door_to_other {
                    return Goal { kind: GoalKind::Door, target: d, expire: frame + 180, tried: 0, action_at: 0 };
                }
            }
        }
        if c.rests == 0 {
            return Goal { kind: GoalKind::Rest, target: 0, expire: frame + 140, tried: 0, action_at: 0 };
        }
        if c.doors == 0 {
            if let Some(d) = world.door_forms.iter().copied().find(|&f| alive(f)) {
                return Goal { kind: GoalKind::Door, target: d, expire: frame + 150, tried: 0, action_at: 0 };
            }
        }
        // Otherwise choose with sense among what is here, biased by distance and chance.
        let mut choices: Vec<(GoalKind, Form, f32)> = Vec::new();
        for info in &world.infos {
            if info.form == world.me || info.form == 0 { continue }
            if self.ignore.get(&info.form).is_some_and(|&until| until > frame) { continue }
            if !p.there(info.form) || !p.visible(info.form) { continue }
            let is_here = p.square(info.form) == here;
            let at = info.center(p);
            let dist = (at[0] - s.feet[0]).hypot(at[1] - s.feet[1]);
            if info.kind == 1 {
                if info.form == world.me { continue }
                if c.talks >= 2 && info.form == world.potter { continue }
                let n = person(p, info.form);
                if n.most > 0.0 && n.flags & 4 == 0 && p.walker(info.form).is_some() && is_here {
                    choices.push((GoalKind::Talk, info.form, dist));
                }
            } else if info.kind == 4 && is_here && self.rng.chance() < 0.2 {
                choices.push((GoalKind::Door, info.form, dist));
            } else if info.kind == 5 && is_here {
                choices.push((GoalKind::Item, info.form, dist));
            } else if info.kind == 6 && is_here {
                choices.push((GoalKind::Container, info.form, dist));
            } else if info.kind == 7 && is_here {
                choices.push((GoalKind::Activator, info.form, dist));
            } else if info.kind == 8 && is_here {
                choices.push((GoalKind::Furniture, info.form, dist));
            }
            let _ = info.id;
            let _ = info.place;
            let _ = info.other;
        }
        for &f in &world.rat_forms {
            if p.visible(f) {
                if let Some((feet, _, _)) = p.walker(f) {
                    let n = person(p, f);
                    if n.most > 0.0 && n.flags & 4 == 0 {
                        choices.push((GoalKind::Enemy, f, (feet[0] - s.feet[0]).hypot(feet[1] - s.feet[1])));
                    }
                }
            }
        }
        let r = self.rng.chance();
        if c.rests < 3 && r < 0.06 && self.rest_try + 120 < frame {
            self.rest_try = frame;
            return Goal { kind: GoalKind::Rest, target: 0, expire: frame + 150, tried: 0, action_at: 0 };
        }
        if c.maps < 4 && r < 0.09 && self.map_try + 150 < frame {
            self.map_try = frame;
            return Goal { kind: GoalKind::Map, target: 0, expire: frame + 110, tried: 0, action_at: 0 };
        }
        if r > 0.94 && self.pause_try + 180 < frame {
            self.pause_try = frame;
            return Goal { kind: GoalKind::Pause, target: 0, expire: frame + 80, tried: 0, action_at: 0 };
        }
        if choices.is_empty() {
            if let Some(&f) = world.door_forms.iter().find(|&&f| p.there(f) && p.visible(f) && p.square(f) == here) {
                return Goal { kind: GoalKind::Door, target: f, expire: frame + 140, tried: 0, action_at: 0 };
            }
            if let Some(&f) = world.doors.iter().find(|&&f| p.there(f) && p.visible(f) && p.square(f) == here) {
                return Goal { kind: GoalKind::Door, target: f, expire: frame + 140, tried: 0, action_at: 0 };
            }
            return Goal { kind: GoalKind::Rest, target: 0, expire: frame + 40, tried: 0, action_at: 0 };
        }
        let n = choices.len();
        let mut pick = 0;
        if self.rng.chance() < 0.72 {
            let mut best = f32::MAX;
            for (i, &(_, _, d)) in choices.iter().enumerate() {
                let score = d + self.rng.chance() * 130.0;
                if score < best {
                    best = score;
                    pick = i;
                }
            }
        } else {
            pick = self.rng.below(n);
        }
        let (kind, target, _) = choices[pick];
        Goal { kind, target, expire: frame + 100 + self.rng.below(80), tried: 0, action_at: 0 }
    }

    fn world_input(&mut self, world: &World, tracker: &Tracker, p: &mut Playing, frame: usize) -> Input {
        let s = p.state();
        if p.fight().health <= 0.0 {
            return Input::default();
        }
        if matches!(self.steer_kind.as_str(), "lock_hack" | "vats_hack") {
            let done = if self.steer_kind == "lock_hack" { tracker.c.locks > 0 } else { tracker.c.vats > 0 };
            if let Some(g) = self.goal {
                if done && (g.kind == GoalKind::Enemy || g.kind == GoalKind::Door) {
                    self.goal = None;
                }
                if !done && !matches!(g.kind, GoalKind::Enemy | GoalKind::Door) {
                    self.goal = None;
                }
            }
        }
        if self.travel_wait > 0 {
            self.travel_wait -= 1;
            return Input::default();
        }
        if self.goal.is_none() || frame >= self.goal.unwrap().expire {
            self.goal = Some(self.pick_goal(world, tracker, p, frame));
        }
        let mut goal = self.goal.unwrap();
        match goal.kind {
            GoalKind::Map => {
                if frame >= goal.expire {
                    self.goal = None;
                } else if self.last_cross + 30 < frame && s.page == 0 {
                    self.last_cross = frame;
                    return tap(SELECT);
                }
                return self.wander(p);
            }
            GoalKind::Rest => {
                if frame >= goal.expire {
                    self.goal = None;
                } else if self.last_cross + 30 < frame && s.page == 0 {
                    self.last_cross = frame;
                    return tap(DOWN);
                }
                return self.wander(p);
            }
            GoalKind::Pause => {
                if frame >= goal.expire {
                    self.goal = None;
                } else if self.last_cross + 30 < frame && s.page == 0 {
                    self.last_cross = frame;
                    return tap(START);
                }
                return self.wander(p);
            }
            _ => {}
        }

        let target = goal.target;
        if target == 0 {
            self.goal = None;
            return self.wander(p);
        }
        if !p.visible(target) && goal.kind != GoalKind::Enemy {
            self.goal = None;
            return self.wander(p);
        }
        let here = s.place as Form;
        let mut act_kind = goal.kind;
        let mut act_target = target;
        let mut via_door = false;
        if p.square(target) != here {
            if let Some(d) = world.door_forms.iter().copied().find(|&f| p.there(f) && p.visible(f) && p.square(f) == here) {
                act_kind = GoalKind::Door;
                act_target = d;
                via_door = true;
            } else {
                self.goal = None;
                return self.wander(p);
            }
        }
        let mut at: [f32; 3];
        let mut stop = 72.0f32;
        match act_kind {
            GoalKind::Enemy => {
                let Some((feet, _, _)) = p.walker(act_target) else {
                    self.goal = None;
                    return self.wander(p);
                };
                let n = person(p, act_target);
                if n.most <= 0.0 || n.flags & 4 != 0 {
                    self.goal = None;
                    return self.wander(p);
                }
                at = [feet[0], feet[1], feet[2] + 42.0];
                stop = 230.0;
            }
            GoalKind::Talk => {
                let Some((feet, _, sits)) = p.walker(act_target) else {
                    self.goal = None;
                    return self.wander(p);
                };
                at = [feet[0], feet[1], feet[2] + if sits > 0 { 80.0 } else { 105.0 }];
                stop = 95.0;
            }
            _ => {
                if let Some(info) = world.infos.iter().find(|i| i.form == act_target) {
                    at = info.center(p);
                    stop = (52.0 + info.size * 0.55).clamp(58.0, 118.0);
                    if act_kind == GoalKind::Door {
                        stop = 80.0;
                    }
                } else {
                    at = p.place(act_target);
                }
            }
        }
        // The yard's shed is reached only through the gate: steer round its walls in waypoints.
        let mut routing = false;
        if s.room == 1 {
            let gx = -290.0f32;
            let inside = |[x, y]: [f32; 2]| y > 162.0 && x < -230.0;
            let target_in = (act_kind == GoalKind::Item && act_target == world.coal_heap) || (at[1] > 162.0 && at[0] < -230.0);
            let (fx, fy) = (s.feet[0], s.feet[1]);
            if act_kind == GoalKind::Door && act_target == world.gate {
                if (fx - gx).abs() > 18.0 {
                    at = [gx, 86.0, 0.0];
                    stop = 18.0;
                    routing = true;
                }
            } else if target_in && !inside([fx, fy]) {
                if (fx - gx).abs() > 18.0 {
                    at = [gx, 90.0, 0.0];
                    stop = 18.0;
                    routing = true;
                } else if fy < 195.0 {
                    at = [gx, 215.0, 0.0];
                    stop = 18.0;
                    routing = true;
                }
            } else if !target_in && inside([fx, fy]) {
                if (fx - gx).abs() > 18.0 || fy > 205.0 {
                    at = [gx, 182.0, 0.0];
                    stop = 15.0;
                    routing = true;
                } else if fy > 105.0 {
                    at = [gx, 90.0, 0.0];
                    stop = 15.0;
                    routing = true;
                }
            }
        }
        let (mut inp, turn, dist) = aim_at(&s, at);

        if act_kind == GoalKind::Enemy {
            let still = matches!(self.steer_kind.as_str(), "lock_hack" | "vats_hack" | "hack_lock" | "hack_vats");
            if dist > 420.0 {
                inp.walk = [(-turn.sin() * 0.9).clamp(-1.0, 1.0), (turn.cos() * 0.9).clamp(-1.0, 1.0)];
            } else if !still && dist < 95.0 && self.stuck < 10 {
                let tx = at[0] - s.feet[0];
                let ty = at[1] - s.feet[1];
                let len = tx.hypot(ty).max(1.0);
                let want = (ty / len).atan2(tx / len) + std::f32::consts::PI;
                let t2 = wrap(want - s.yaw);
                inp.walk = [(-t2.sin()).clamp(-1.0, 1.0), t2.cos().clamp(-1.0, 1.0)];
            }
        } else if dist > stop {
            let speed = if dist < stop + 28.0 { 0.55 } else { 1.0 };
            inp.walk = [(-turn.sin() * speed).clamp(-1.0, 1.0), (turn.cos() * speed).clamp(-1.0, 1.0)];
        }
        let moved = (s.feet[0] - self.last_pos[0]).hypot(s.feet[1] - self.last_pos[1]);
        if moved < 0.25 && inp.walk != [0.0, 0.0] {
            self.stuck += 1;
        } else if moved > 1.0 {
            self.stuck = 0;
        }
        self.last_pos = s.feet;
        if self.stuck > 35 {
            if self.rng.chance() < 0.2 {
                inp.pressed |= TRIANGLE;
                inp.held |= TRIANGLE;
            }
            if self.stuck > 80 {
                self.stuck = 0;
                self.goal = None;
            }
        }

        if act_kind == GoalKind::Enemy {
            if matches!(self.steer_kind.as_str(), "lock_hack" | "vats_hack" | "hack_lock" | "hack_vats") {
                if world.gun != 0 && p.fight().weapon != i32::from(world.gun) {
                    if frame >= self.weapon_wait {
                        self.weapon_wait = frame + 6;
                        return tap(RIGHT);
                    }
                    return Input::default();
                }
                if p.fight().out == 0 {
                    if self.draw_wait <= frame {
                        self.draw_wait = frame + 25;
                        return tap(R1);
                    }
                    return inp;
                }
                let locked = p.lock_state().0 == i32::from(act_target);
                if matches!(self.steer_kind.as_str(), "vats_hack" | "hack_vats") && locked {
                    return Input { look: inp.look, held: L1 | L2, pressed: L2, ..Default::default() };
                }
                if frame >= self.l1_next {
                    self.l1_until = frame + 12;
                    self.l1_next = frame + 20;
                }
                if frame < self.l1_until {
                    inp.held |= L1;
                }
                return inp;
            }
            if world.gun != 0 && p.fight().weapon != i32::from(world.gun) {
                if frame >= self.weapon_wait {
                    self.weapon_wait = frame + 6;
                    return tap(RIGHT);
                }
                return Input::default();
            }
            let locked = p.lock_state().0 == i32::from(act_target);
            let out = p.fight().out != 0;
            if !out {
                if self.draw_wait <= frame {
                    self.draw_wait = frame + 25;
                    return tap(R1);
                }
            } else if self.l1_until > frame {
                inp.held |= L1;
            } else if self.l1_used < 20 && frame > self.l1_until && frame > self.draw_wait && dist < 1500.0 && turn.abs() < 0.5 {
                self.l1_used += 1;
                self.l1_until = frame + 28;
                inp.held |= L1;
            } else if self.vats_try < 3 && (locked || turn.abs() < 0.25) && dist < 1600.0 && frame > self.last_cross + 40 && p.fight().loaded > 0 {
                self.vats_try += 1;
                self.last_cross = frame;
                self.l1_until = 0;
                return tap(L2);
            } else {
                if p.fight().loaded < 1 {
                    if self.next_reload <= frame {
                        self.next_reload = frame + 55;
                        return tap(SQUARE);
                    }
                } else if self.next_shoot <= frame && turn.abs() < 0.22 {
                    self.next_shoot = frame + 15;
                    self.l1_until = 0;
                    let mut fire = tap(R1);
                    if self.rng.chance() < 0.12 { fire = Input { pressed: R1 | L1, held: R1 | L1, ..Default::default() }; }
                    return fire;
                }
                if self.rng.chance() < 0.02 {
                    inp.pressed |= self.rng.one(&[TRIANGLE, SQUARE, L3, CIRCLE]);
                    inp.held |= inp.pressed;
                }
            }
        } else if routing {
            // On the way round a wall; no use yet.
        } else {
            let aimed = s.aim == i32::from(act_target);
            let near = dist <= stop + 22.0;
            if !aimed && dist <= stop + 25.0 && !routing {
                self.aim_miss += 1;
                if self.aim_miss > 45 {
                    self.aim_miss = 0;
                    self.ignore.insert(act_target, frame + 360);
                    self.goal = None;
                    return self.wander(p);
                }
            } else if aimed {
                self.aim_miss = 0;
            }
            if aimed && near && frame > goal.action_at && frame > self.last_cross + 8 {
                let obj_ready = match act_kind {
                    GoalKind::Talk => p.walker(act_target).is_some(),
                    GoalKind::Door => p.there(act_target) || p.visible(act_target),
                    _ => p.visible(act_target),
                };
                if obj_ready {
                    goal.action_at = frame + 30;
                    self.last_cross = frame;
                    if via_door {
                        self.goal = Some(goal);
                    } else {
                        self.goal = None;
                    }
                    if act_kind == GoalKind::Door {
                        self.travel_wait = 2;
                    }
                    let r = self.rng.chance();
                    let mut b = CROSS;
                    if r < 0.08 {
                        b |= TRIANGLE;
                    } else if r < 0.12 {
                        b |= SQUARE;
                    }
                    if self.rng.chance() < 0.18 {
                        self.hold = b;
                        self.hold_until = frame + 4 + self.rng.below(12);
                    }
                    return tap(b);
                }
            } else if aimed && near && frame <= self.last_cross + 8 {
                return Input::default();
            } else if dist <= stop + 16.0 && self.rng.chance() < 0.02 && frame > self.last_cross + 15 {
                self.last_cross = frame;
                return tap(CROSS);
            }
        }

        if self.rng.chance() < 0.004 && frame > self.last_cross + 60 && p.state().page == 0 {
            self.last_cross = frame;
            let b = self.rng.one(&[TRIANGLE, L3, R2, SQUARE, UP, CROSS, SELECT, START, DOWN]);
            inp.pressed |= b;
            inp.held |= b;
        }
        if self.hold != 0 {
            if frame < self.hold_until {
                inp.held |= self.hold;
            } else {
                self.hold = 0;
            }
        }
        inp
    }

    fn wander(&mut self, p: &Playing) -> Input {
        if self.rng.chance() < 0.05 {
            self.walk_jitter = 1 + self.rng.below(40);
        }
        if self.walk_jitter > 0 {
            self.walk_jitter -= 1;
            let _ = p;
            let walk = [self.rng.chance() * 1.4 - 0.7, self.rng.chance() * 1.2 - 0.2];
            let look = [self.rng.chance() * 1.0 - 0.5, self.rng.chance() * 0.4 - 0.2];
            let b = if self.rng.chance() < 0.03 { self.rng.one(&[TRIANGLE, L3, R2, SQUARE, LEFT, RIGHT, CROSS]) } else { 0 };
            return Input { walk, look, pressed: b, held: b, ..Default::default() };
        }
        Input::default()
    }
}

// -------------------------------------------------------------------------------------------------
// Way out: a fixed short list of button series, tried on a copy.

const ESCAPES: &[&[(u16, usize)]] = &[
    &[],
    &[(CIRCLE, 12)],
    &[(CIRCLE, 12), (CIRCLE, 12)],
    &[(CROSS, 12)],
    &[(CROSS, 12), (CROSS, 12), (CROSS, 12)],
    &[(DOWN, 12), (CROSS, 12)],
    &[(CROSS, 12), (DOWN, 12), (CROSS, 12)],
    &[(START, 12), (CIRCLE, 12)],
    &[(L2, 12), (CIRCLE, 12)],
    &[(SELECT, 12), (CIRCLE, 12)],
    &[(CIRCLE, 12), (DOWN, 12), (CROSS, 12)],
    &[(0, 180), (CIRCLE, 12), (CROSS, 12)],
];

fn clone_playing<'a>(world: &'a World, base: &[u8], history: &[Input]) -> Result<Playing<'a>, String> {
    let mut c = Playing::new(&world.files, &[], None);
    c.take(base, STORY);
    for inp in history {
        c.step(Some(inp), DT)?;
    }
    Ok(c)
}

fn can_walk(p: &mut Playing) -> bool {
    if p.fight().health <= 0.0 {
        for _ in 0..110 {
            let _ = p.step(Some(&Input::default()), DT);
            if p.fight().health > 0.0 {
                break;
            }
        }
    }
    if p.state().page != 0 || p.fight().health <= 0.0 {
        return false;
    }
    let dirs = [[0.0f32, 1.0], [0.0, -1.0], [1.0, 0.0], [-1.0, 0.0]];
    for dir in dirs {
        let before = p.state().feet;
        let mut ok = true;
        for _ in 0..24 {
            if p.state().page != 0 {
                ok = false;
                break;
            }
            if p.step(Some(&Input { walk: dir, ..Default::default() }), DT).is_err() {
                ok = false;
                break;
            }
        }
        if ok {
            let now = p.state().feet;
            if (now[0] - before[0]).hypot(now[1] - before[1]) > 4.0 {
                return true;
            }
        }
    }
    false
}

fn way_out(world: &World, base: &[u8], history: &[Input], main: &Playing) -> Result<Option<String>, String> {
    let mut pages = Vec::new();
    for series in ESCAPES {
        let mut c = clone_playing(world, base, history)?;
        if c.digest() != main.digest() {
            return Err("way-out copy differs from the played game".into());
        }
        for &(b, wait) in series.iter() {
            for _ in 0..wait {
                let _ = c.step(Some(&Input::default()), DT)?;
            }
            if b != 0 {
                let _ = c.step(Some(&tap(b)), DT)?;
                let _ = c.step(Some(&Input::default()), DT)?;
            }
        }
        if can_walk(&mut c) {
            return Ok(None);
        }
        pages.push(format!("{}:{}", series.len(), c.state().page));
    }
    Ok(Some(format!("escapes tried [{}]", pages.join(" "))))
}

// -------------------------------------------------------------------------------------------------
// Law and range checks after each picture.

fn check_state(world: &World, p: &Playing, s: &State, watcher: &mut Watcher, now: f32) -> Vec<String> {
    let mut out: Vec<String> = watcher.step(p, DT, now).into_iter().map(|w| format!("law {w}")).collect();
    let vals = [
        s.feet[0], s.feet[1], s.feet[2], s.yaw, s.pitch, s.eye[0], s.eye[1], s.eye[2], s.look[0], s.look[1], s.look[2], s.far, s.head[0], s.head[1], s.head[2], s.body_yaw, s.open,
    ];
    if vals.iter().any(|v| !v.is_finite()) {
        out.push("not a number in state".into());
    }
    if !(0.0..=1.0).contains(&s.open) {
        out.push(format!("door open {} out of range", s.open));
    }
    if !(0..=21).contains(&s.page) {
        out.push(format!("page {} out of range", s.page));
    }
    if !(0..world.files.rooms() as i32).contains(&s.room) {
        out.push(format!("room {} out of range", s.room));
    }
    let bound = if s.room == 0 { [420.0f32, 300.0f32] } else { [480.0, 380.0] };
    let past = if s.feet[2] > 100.0 { 45.0 } else { 0.0 };
    if s.feet[0].abs() > bound[0] + past || s.feet[1].abs() > bound[1] + past || !(-10.0..350.0).contains(&s.feet[2]) {
        out.push(format!("feet out of the room: {:?}", s.feet));
    }
    if (s.lost, s.faults, s.missing) != (0, 0, 0) {
        out.push(format!("lost {}, faults {}, missing {}", s.lost, s.faults, s.missing));
    }
    let f = p.fight();
    if [f.health, f.most, f.guard].iter().any(|v| !v.is_finite()) {
        out.push("not a number in fight".into());
    }
    if !(f.health >= -0.01 && f.health <= f.most + 0.05) {
        out.push(format!("health {} of {}", f.health, f.most));
    }
    if !(-0.01..=1.01).contains(&f.guard) {
        out.push(format!("guard {} out of range", f.guard));
    }
    if f.loaded < 0 {
        out.push(format!("loaded {} rounds", f.loaded));
    }
    let r = p.rest();
    if [r.hour, r.days].iter().any(|v| !v.is_finite()) || !(0.0..24.0).contains(&r.hour) || r.days < 0.0 {
        out.push(format!("rest clock {} {}", r.hour, r.days));
    }
    if r.asked > 24 || r.left > 24 {
        out.push(format!("rest hours {} {}", r.asked, r.left));
    }
    let n = aimed::now(p);
    let a = [n.points, n.all, n.sum, n.closer, n.yaw, n.pitch, n.holds, n.speed];
    if a.iter().any(|v| !v.is_finite()) || !(n.points >= 0.0 && n.points <= 2000.0) || !(0..=10).contains(&n.state) {
        out.push(format!("aimed numbers out of range: {n:?}"));
    }
    let ap = p.value(12);
    if !ap.is_finite() || !(0.0..=1000.0).contains(&ap) {
        out.push(format!("action points {ap}"));
    }
    for v in 0..40 {
        if !p.value(v).is_finite() {
            out.push(format!("actor value {v} is not a number"));
        }
    }
    let w = whole(p);
    if w.iter().any(|v| !v.is_finite()) {
        out.push("not a number in whole-state probe".into());
    }
    out
}

fn compare_saved(world: &World, p: &Playing, q: &Playing, flying_kept: bool) -> Vec<String> {
    let mut bad = Vec::new();
    let person_ids: Vec<u32> = world.people.iter().filter(|&&f| f != world.me).map(|&f| p.id(i32::from(f))).collect();
    let door_ids: Vec<u32> = world.doors.iter().map(|&f| p.id(i32::from(f))).collect();
    let me = p.id(i32::from(world.me));
    for d in differs(p, q, 12) {
        let field = d.split("byte ").nth(1).and_then(|x| x.split(':').next()).and_then(|x| x.parse::<usize>().ok());
        if d.starts_with("placed ") {
            let is_door = door_ids.iter().any(|id| d.contains(&format!("({id:08x})")));
            let is_person = person_ids.iter().any(|id| d.contains(&format!("({id:08x})")));
            let is_me = d.contains(&format!("({me:08x})"));
            // A door that was closing is saved shut (saving.md); ON_LOAD bookkeeping may be set anew.
            if is_door && field.is_some_and(|b| b <= 1) {
                continue;
            }
            if field == Some(1) {
                let vals: Vec<i32> = d.rsplit(": ").next().unwrap_or("").split(',').filter_map(|x| x.trim().parse().ok()).collect();
                if vals.len() == 2 && (vals[0] ^ vals[1]) & !0x40 == 0 {
                    continue; // only TOLD_LOAD differs
                }
            }
            // saving.md: who was on the way or waiting begins that way again after loading. The
            // person's own path and look may differ, and a speaker's drift can nudge the look of
            // the one who talks to them.
            if (is_person || is_me) && field.is_some_and(|b| (4..=19).contains(&b)) {
                continue;
            }
        }
        if d.starts_with("state ") {
            if field.is_some_and(|b| (16..=19).contains(&b) || (752..=1059).contains(&b) || (7480..=15671).contains(&b)) {
                continue; // story chance draws; damage taken from what is fought; the bag is compared by counts
            }
        }
        if d.starts_with("last_run") || d.starts_with("passed") {
            continue; // script clocks of the frame a page closes are not saved
        }
        if d.starts_with("person ") {
            // People other than the player stand, wait, sit and look again after loading: saving.md
            // allows those small timing differences. Damage and limbs also depend on what is fought,
            // which no save holds. Everything else, the player included, is compared.
            let is_person = person_ids.iter().any(|id| d.contains(&format!("({id:08x})")));
            let is_me = d.contains(&format!("({me:08x})"));
            if field.is_some_and(|b| (18..=23).contains(&b)) {
                continue;
            }
            if is_person && field.is_some_and(|b| (2..=17).contains(&b) || b >= 24) {
                continue;
            }
            if is_me && field.is_some_and(|b| b >= 24) {
                continue;
            }
        }
        bad.push(d);
    }
    let (a, b) = (whole(p), whole(q));
    for (i, (x, y)) in a.iter().zip(&b).enumerate() {
        if matches!(i, 0..=4 | 25 | 34..=40) {
            continue; // where one stands follows people who wait differently after loading; look follows a speaker; health and limbs follow what is fought
        }
        if i == 7 && (*x == 0.0 || *y == 0.0) {
            continue; // a weapon nobody has loaded yet (0) is full, as one loaded to its capacity (wild.rs note)
        }
        let tol = if i <= 2 { 2.0 } else { 0.01 * x.abs().max(1.0) + 0.02 };
        if (x - y).abs() > tol {
            bad.push(format!("whole probe {i}: {x} vs {y}"));
        }
    }
    if p.digest() != q.digest() {
        bad.push(format!("digest {:08x} vs {:08x}", p.digest(), q.digest()));
    }
    if !flying_kept {
        for &item in &world.items {
            let (a, b) = (p.count(world.me, item), q.count(world.me, item));
            if a != b {
                bad.push(format!("bag of {:08x}: {a} vs {b}", p.id(i32::from(item))));
            }
        }
    }
    bad
}

fn compare_loaded(world: &World, p: &Playing, q: &Playing) -> Vec<String> {
    let mut bad = Vec::new();
    let door_ids: Vec<u32> = world.doors.iter().map(|&f| p.id(i32::from(f))).collect();
    let flying = p.flying();
    for d in differs(p, q, 12) {
        if let Some(field) = d.strip_prefix("state ").and_then(|_| d.split("byte ").nth(1)).and_then(|x| x.split(':').next()).and_then(|x| x.parse::<usize>().ok()) {
            if (7480..=15671).contains(&field) {
                continue; // the bag is compared by counts below (flying things are put back, law 11.31)
            }
        }
        if d.starts_with("placed ") && door_ids.iter().any(|id| d.contains(&format!("({id:08x})"))) {
            let field = d.split("byte ").nth(1).and_then(|x| x.split(':').next()).and_then(|x| x.parse::<usize>().ok());
            if field.is_some_and(|b| b <= 1) {
                continue; // a door that was closing is saved shut
            }
        }
        bad.push(d);
    }
    if p.digest() != q.digest() {
        bad.push(format!("loaded digest {:08x} vs {:08x}", p.digest(), q.digest()));
    }
    for &item in &world.items {
        if flying.iter().any(|(f, _)| *f == i32::from(item)) {
            continue;
        }
        let (a, b) = (p.count(world.me, item), q.count(world.me, item));
        if a != b {
            bad.push(format!("bag of {:08x}: {a} saved, {b} loaded", p.id(i32::from(item))));
        }
    }
    bad
}

// -------------------------------------------------------------------------------------------------

struct Shadow<'a> {
    q: Playing<'a>,
    left: usize,
    settle: usize,
    combat: bool,
    shots: i32,
    borne: i32,
    health: f32,
    flying: bool,
}
impl Shadow<'_> {
    fn sees_combat(&mut self, p: &Playing) {
        let f = p.fight();
        if f.foes > 0 || f.shots != self.shots || f.borne != self.borne || f.health < self.health - 0.001 {
            self.combat = true;
        }
    }
}

struct Steer {
    kind: String,
    page: i32,
    page_age: usize,
    stage: usize,
    wait: usize,
    toggled: bool,
}

impl Steer {
    fn new() -> Steer {
        Steer { kind: std::env::var("MONKEY_STEER").unwrap_or_default(), page: -1, page_age: 0, stage: 0, wait: 0, toggled: false }
    }

    fn pause_plan(&mut self, age: usize, double: bool) -> (Input, bool) {
        if age == 0 {
            return (tap(DOWN), false); // Continue -> Options (directions are not held back)
        }
        if age == 10 {
            return (tap(CROSS), false); // page has heard 0.3 s: enter Options
        }
        if age >= 11 && age <= 29 && age % 2 == 1 {
            return (tap(DOWN), false); // Options row 0 -> Day and night (row 10)
        }
        if age == 31 {
            return (tap(CROSS), true); // toggle Day and night
        }
        if double && age == 33 {
            return (tap(CROSS), true); // and back
        }
        if age == 36 {
            return (tap(CIRCLE), false); // leave Options
        }
        if age == 37 {
            return (tap(CIRCLE), false); // leave Pause
        }
        (Input::default(), false)
    }

    fn book_map(&mut self, p: &Playing) -> Input {
        if p.book_is_map() {
            return Input::default();
        }
        tap(R1)
    }

    fn input(&mut self, _world: &World, tracker: &Tracker, p: &Playing, _frame: usize) -> Option<Input> {
        if self.kind.is_empty() {
            return None;
        }
        let s = p.state();
        let page = s.page;
        if page != self.page {
            self.page = page;
            self.page_age = 0;
        } else {
            self.page_age += 1;
        }
        let _day_task = self.kind.starts_with("day");
        let _double = self.kind.contains("double");
        let _map_task = self.kind.contains("map");
        match self.kind.as_str() {
            "lock_hack" => {
                if tracker.c.hacks > 0 {
                    return Some(Input::default());
                }
                None
            }
            "vats_hack" => {
                if tracker.c.hacks > 0 {
                    return Some(Input::default());
                }
                if page == AIM && tracker.c.vats > 0 {
                    if self.page_age >= 10 && (self.page_age - 10) % 5 == 0 {
                        return Some(tap(CIRCLE));
                    }
                    return Some(Input::default());
                }
                None
            }
            "hack_day" => {
                if tracker.c.hacks == 0 {
                    return if page == HACK { Some(Input::default()) } else { None };
                }
                match self.stage {
                    0 => {
                        if page == HACK {
                            if self.page_age >= 12 {
                                self.stage = 1;
                                return Some(tap(CIRCLE));
                            }
                            return Some(Input::default());
                        }
                        Some(Input::default())
                    }
                    1 => {
                        if page == 0 && self.page_age >= 10 {
                            self.stage = 2;
                            return Some(tap(START));
                        }
                        Some(Input::default())
                    }
                    _ => {
                        if page == PAUSE {
                            let (inp, hit) = self.pause_plan(self.page_age, false);
                            if hit {
                                self.toggled = true;
                            }
                            if self.toggled && self.page_age >= 108 {
                                self.stage = 3;
                            }
                            return Some(inp);
                        }
                        Some(Input::default())
                    }
                }
            }
            "hack_lock" | "hack_vats" => {
                if page == HACK {
                    if self.page_age >= 1 {
                        return Some(tap(CIRCLE));
                    }
                    return Some(Input::default());
                }
                None
            }
            "hack_map" => {
                if tracker.c.hacks == 0 {
                    return None;
                }
                match self.stage {
                    0 => {
                        if page == HACK {
                            if self.page_age >= 1 {
                                self.stage = 1;
                                return Some(tap(CIRCLE));
                            }
                            return Some(Input::default());
                        }
                        Some(Input::default())
                    }
                    1 => {
                        if page == 0 {
                            self.stage = 2;
                            return Some(tap(SELECT));
                        }
                        Some(Input::default())
                    }
                    _ => {
                        if page == BOOK {
                            if p.book_is_map() {
                                return Some(Input::default());
                            }
                            return Some(self.book_map(p));
                        }
                        Some(Input::default())
                    }
                }
            }
            "day_rest" => match self.stage {
                0 => {
                    if page == 0 && self.page_age >= 10 {
                        self.stage = 1;
                        return Some(tap(START));
                    }
                    Some(Input::default())
                }
                1 => {
                    if page == PAUSE {
                        return Some(self.pause_plan(self.page_age, false).0);
                    }
                    if page == 0 && self.page_age >= 2 {
                        self.stage = 2;
                        return Some(tap(DOWN));
                    }
                    Some(Input::default())
                }
                2 => {
                    if page == REST {
                        if self.page_age == 10 {
                            return Some(tap(R1));
                        }
                        if self.page_age == 12 {
                            return Some(tap(CROSS));
                        }
                        if self.page_age >= 40 {
                            return Some(tap(CIRCLE));
                        }
                        return Some(Input::default());
                    }
                    if page == 0 && self.page_age >= 2 && self.page_age % 12 == 2 {
                        return Some(tap(DOWN));
                    }
                    Some(Input::default())
                }
                _ => Some(Input::default()),
            },
            "day_hack" => match self.stage {
                0 => {
                    if page == 0 && self.page_age >= 10 {
                        self.stage = 1;
                        return Some(tap(START));
                    }
                    Some(Input::default())
                }
                1 => {
                    if page == PAUSE {
                        return Some(self.pause_plan(self.page_age, false).0);
                    }
                    if page == 0 && self.page_age >= 2 {
                        self.stage = 2;
                    }
                    Some(Input::default())
                }
                _ => {
                    if page == HACK {
                        return Some(Input::default());
                    }
                    None
                }
            },
            "fight_day" => {
                if tracker.c.boxes == 0 {
                    return None;
                }
                match self.stage {
                    0 => {
                        if page == CONTAINER {
                            if self.page_age >= 1 {
                                self.stage = 1;
                                return Some(tap(CIRCLE));
                            }
                            return Some(Input::default());
                        }
                        Some(Input::default())
                    }
                    1 => {
                        if page == 0 && self.page_age >= 10 {
                            self.stage = 2;
                            return Some(tap(START));
                        }
                        Some(Input::default())
                    }
                    2 => {
                        if page == PAUSE {
                            return Some(self.pause_plan(self.page_age, false).0);
                        }
                        Some(Input::default())
                    }
                    _ => Some(Input::default()),
                }
            }
            "day_double" => match self.stage {
                0 => {
                    if page == 0 && self.page_age >= 10 {
                        self.stage = 1;
                        return Some(tap(START));
                    }
                    Some(Input::default())
                }
                1 => {
                    if page == PAUSE {
                        let (inp, _) = self.pause_plan(self.page_age, true);
                        return Some(inp);
                    }
                    Some(Input::default())
                }
                _ => Some(Input::default()),
            },
            "map_day" | "map_day_double" => {
                let double = self.kind == "map_day_double";
                match self.stage {
                    0 => {
                        if page == 0 {
                            self.stage = 1;
                            return Some(tap(SELECT));
                        }
                        Some(Input::default())
                    }
                    1 => {
                        if page == BOOK {
                            if p.book_is_map() {
                                self.stage = 2;
                                self.wait = 0;
                                return Some(Input::default());
                            }
                            return Some(self.book_map(p));
                        }
                        Some(Input::default())
                    }
                    2 => {
                        if page == BOOK {
                            self.wait += 1;
                            if self.wait >= 3 {
                                self.stage = 3;
                                return Some(tap(CIRCLE));
                            }
                        }
                        Some(Input::default())
                    }
                    3 => {
                        if page == 0 && self.page_age >= 10 {
                            self.stage = 4;
                            return Some(tap(START));
                        }
                        Some(Input::default())
                    }
                    4 => {
                        if page == PAUSE {
                            let (inp, _) = self.pause_plan(self.page_age, double);
                            return Some(inp);
                        }
                        Some(Input::default())
                    }
                    _ => Some(Input::default()),
                }
            }
            "day_map" => match self.stage {
                0 => {
                    if page == 0 && self.page_age >= 10 {
                        self.stage = 1;
                        return Some(tap(START));
                    }
                    Some(Input::default())
                }
                1 => {
                    if page == PAUSE {
                        let (inp, hit) = self.pause_plan(self.page_age, false);
                        if hit {
                            self.toggled = true;
                        }
                        return Some(inp);
                    }
                    if self.toggled && page == 0 {
                        self.stage = 2;
                        return Some(tap(SELECT));
                    }
                    Some(Input::default())
                }
                2 => {
                    if page == BOOK {
                        if p.book_is_map() {
                            self.stage = 3;
                            return Some(Input::default());
                        }
                        return Some(self.book_map(p));
                    }
                    Some(Input::default())
                }
                _ => Some(Input::default()),
            },
            _ => None,
        }
    }

}

struct Run {
    counts: Counts,
    faults: Vec<String>,
    seed: u64,
    fault_frame: usize,
    fault_buttons: Vec<u16>,
    events: Vec<(usize, u8)>,
    pairs: [[u64; 8]; 8],
}

fn play(seed: u64, seconds: f32) -> Result<Run, String> {
    let world = make_world()?;
    let which = match seed % 16 {
        0 => START_EARLY,
        _ => match seed % 3 {
            0 => START_TALK,
            1 => START_MID,
            _ => START_COAL,
        },
    };
    let steer_kind = std::env::var("MONKEY_STEER").unwrap_or_default();
    let base = match steer_kind.as_str() {
        "lock_hack" | "vats_hack" | "hack_lock" | "hack_vats" => prepare_prefix(&world, 17)?,
        "day_rest" => prepare_prefix(&world, 0)?,
        "hack_map" | "hack_day" | "day_double" | "map_day" | "map_day_double" | "day_map" | "day_hack" | "fight_day" => prepare_prefix(&world, 6)?,
        _ => prepare(&world, which)?,
    };
    let mut p = Playing::new(&world.files, &[], None);
    p.take(&base, STORY);
    let mut watcher = Watcher::default();
    let mut tracker = Tracker::new(&world, &p);
    let mut brain = Brain::new(seed ^ which as u64);
    let mut steer = Steer::new();
    let mut history: Vec<Input> = Vec::new();
    let total = (seconds / DT).round() as usize;
    let mut shadow: Option<Shadow<'_>> = None;
    let trace = std::env::var_os("MONKEY_TRACE").is_some();
    let mut next_save = 300usize;
    let mut next_way = 900usize;
    let mut faults = Vec::new();
    let mut fault_frame = 0usize;
    let mut fault_buttons = Vec::new();
    if trace { eprintln!("start which={which} frames={total}"); }
    for frame in 0..total {
        if p.state().page != 0 && brain.goal.is_some() {
            brain.goal = None;
        }
        let settling = shadow.as_ref().is_some_and(|x| x.settle > 0);
        let mut inp = if settling {
            Input::default()
        } else if let Some(x) = steer.input(&world, &tracker, &p, frame) {
            x
        } else {
            let s = p.state();
            if s.page != 0 {
                brain.page_input(&p, frame, s.page, tracker.c.trades)
            } else {
                brain.page = 0;
                brain.world_input(&world, &tracker, &mut p, frame)
            }
        };
        if p.state().page != 0 && brain.hold != 0 && frame < brain.hold_until {
            inp.held |= brain.hold;
        }
        if let Some(sh) = shadow.as_ref() {
            if p.state().aim != sh.q.state().aim {
                // People stand or wait differently after loading (saving.md); do not use the
                // one thing that is under the cross here, or one copy talks and the other not.
                inp.pressed &= !CROSS;
                inp.held &= !CROSS;
            }
        }
        tracker.button(&inp);
        history.push(inp);
        let now = frame as f32 * DT;
        let s = match p.step(Some(&inp), DT) {
            Ok(s) => s,
            Err(e) => {
                faults.push(format!("step error: {e}"));
                fault_frame = frame;
                fault_buttons = tracker.last_buttons.iter().copied().collect();
                break;
            }
        };
        tracker.observe(&world, &p, frame);
        let bad = check_state(&world, &p, &s, &mut watcher, now);
        if !bad.is_empty() {
            faults.extend(bad);
            fault_frame = frame;
            fault_buttons = tracker.last_buttons.iter().copied().collect();
            break;
        }

        if let Some(mut sh) = shadow.take() {
            if sh.q.step(Some(&inp), DT).is_err() {
                faults.push(format!("loaded copy failed to step at frame {frame}"));
                fault_frame = frame;
                fault_buttons = tracker.last_buttons.iter().copied().collect();
                break;
            }
            sh.sees_combat(&p);
            {
                let (f, g) = (p.fight(), sh.q.fight());
                if g.foes > 0 || g.shots != sh.shots || g.borne != sh.borne || g.health < sh.health - 0.001 {
                    sh.combat = true;
                }
                let _ = f;
            }
            if !sh.combat {
                let bad = compare_saved(&world, &p, &sh.q, sh.flying);
                if !bad.is_empty() {
                    if trace {
                        let (ps, qs) = (p.story_state(), sh.q.story_state());
                        let words = |b: &[u8]| (0..8).map(|i| u32::from_le_bytes(b[i*4..i*4+4].try_into().unwrap())).collect::<Vec<_>>();
                        eprintln!("DIFF frame={frame} p={:?} q={:?}\n  pstate={:?}\n  qstate={:?}", words(ps), words(qs), p.state(), sh.q.state());
                    }
                    faults.push(format!("save differs from loaded game: {}", bad.join("; ")));
                    fault_frame = frame;
                    fault_buttons = tracker.last_buttons.iter().copied().collect();
                    break;
                }
            }
            if sh.left > 1 {
                sh.left -= 1;
                sh.settle = sh.settle.saturating_sub(1);
                shadow = Some(sh);
            }
        }
        if shadow.is_none() && frame + 1 >= next_save && s.page == 0 && !p.menu_pending() {
            if let Some(save) = p.save(STORY) {
                if trace { eprintln!("SAVE frame={frame} page={} pos=({:.0},{:.0})", s.page, s.feet[0], s.feet[1]); }
                tracker.c.saves += 1;
                tracker.emit(frame, 0);
                let mut q = Playing::new(&world.files, &[], None);
                q.take(&save, STORY);
                tracker.c.loads += 1;
                tracker.emit(frame, 0);
                let bad = compare_loaded(&world, &p, &q);
                if !bad.is_empty() {
                    faults.push(format!("save does not load as saved: {}", bad.join("; ")));
                    fault_frame = frame;
                    fault_buttons = tracker.last_buttons.iter().copied().collect();
                    break;
                }
                let f = p.fight();
                shadow = Some(Shadow { q, left: 300, settle: 12, combat: false, shots: f.shots, borne: f.borne, health: f.health, flying: !p.flying().is_empty() });
                next_save = frame + 1 + 300;
            }
        }
        if frame + 1 >= next_way {
            next_way += 900;
            match way_out(&world, &base, &history, &p) {
                Ok(Some(why)) => {
                    faults.push(format!("no way out: page {}, room {}, feet {:?}, health {} ({why})", s.page, s.room, s.feet, p.fight().health));
                    fault_frame = frame;
                    fault_buttons = tracker.last_buttons.iter().copied().collect();
                    break;
                }
                Ok(None) => tracker.c.ways += 1,
                Err(e) => {
                    faults.push(format!("way out check failed: {e}"));
                    fault_frame = frame;
                    fault_buttons = tracker.last_buttons.iter().copied().collect();
                    break;
                }
            }
        }
        if trace && (frame % 30 == 0 || frame < 20 || (295..=305).contains(&frame)) {
            let st = p.state();
            let tg = brain.goal.map(|g| { let at = p.walker(g.target).map_or(p.place(g.target), |w| w.0); (g.kind, p.id(g.target as i32), at) });
            eprintln!("f{frame} page={} room={} pos=({:.0},{:.0}) want={:?} aim={:x} verb={:?} target={:?} yaw={:.2} pitch={:.2} c=[s{} l{} k{} v{} f{} t{} r{} h{} m{} tr{} b{} d{} fg{}]",
                st.page, st.room, st.feet[0], st.feet[1], brain.goal.map(|g| (g.kind, p.id(g.target as i32))), p.id(st.aim), p.verb(), tg, st.yaw, st.pitch,
                tracker.c.saves, tracker.c.locks, tracker.c.kills, tracker.c.vats, tracker.c.fights, tracker.c.talks, tracker.c.rests, tracker.c.hacks, tracker.c.maps, tracker.c.trades, tracker.c.boxes, tracker.c.doors, tracker.c.deaths);
        }
        if !faults.is_empty() {
            break;
        }
    }
    if tracker.in_rest && tracker.rest_advanced {
        tracker.c.rests += 1;
    }
    if !faults.is_empty() {
        tracker.faults.extend(faults.iter().cloned());
    }
    Ok(Run { counts: tracker.c, faults: tracker.faults, seed, fault_frame, fault_buttons, events: tracker.events, pairs: tracker.pairs.count })
}

fn args() -> Result<(u64, f32), String> {
    let mut seed = 1u64;
    let mut seconds = 60.0f32;
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--seed" => seed = it.next().ok_or("--seed needs a number")?.parse().map_err(|_| "bad seed")?,
            "--seconds" => seconds = it.next().ok_or("--seconds needs a number")?.parse().map_err(|_| "bad seconds")?,
            _ => return Err(format!("unknown argument {a}")),
        }
    }
    Ok((seed, seconds))
}

fn main() {
    let (seed, seconds) = match args() {
        Ok(v) => v,
        Err(e) => {
            eprintln!("monkey: {e}");
            std::process::exit(2);
        }
    };
    let mut run = match play(seed, seconds) {
        Ok(r) => r,
        Err(e) => {
            println!("MONKEY frames=0 saves=0 loads=0 locks=0 vats=0 kills=0 rests=0 hacks=0 maps=0 talks=0 trades=0 boxes=0 doors=0 fights=0 deaths=0 ways=0 faults=1");
            eprintln!("monkey seed {seed}: {e}");
            std::process::exit(1);
        }
    };
    if !run.faults.is_empty() {
        run.counts.faults += run.faults.len() as u64;
        println!("FAULT seed={} frame={}", run.seed, run.fault_frame);
        for f in &run.faults {
            println!("  {f}");
        }
        let buttons: Vec<String> = run.fault_buttons.iter().map(|b| format!("{b:x}")).collect();
        println!("last 120 buttons: {}", buttons.join(" "));
    }
    if std::env::var_os("MONKEY_EVENTS").is_some() {
        for (f, a) in &run.events {
            println!("EVENT {f} {a}");
        }
    }
    if std::env::var_os("MONKEY_PAIRS").is_some() {
        println!("PAIRS names=save,lock,vats,rest,hack,map,day,fight window=150");
        for (first, row) in run.pairs.iter().enumerate() {
            for (second, &n) in row.iter().enumerate() {
                println!("PAIR {first} {second} {n}");
            }
        }
    }
    let c = &run.counts;
    println!(
        "MONKEY frames={} saves={} loads={} locks={} vats={} kills={} rests={} hacks={} maps={} talks={} trades={} boxes={} doors={} fights={} deaths={} ways={} faults={}",
        c.frames, c.saves, c.loads, c.locks, c.vats, c.kills, c.rests, c.hacks, c.maps, c.talks, c.trades, c.boxes, c.doors, c.fights, c.deaths, c.ways, c.faults
    );
    if run.counts.faults > 0 {
        std::process::exit(1);
    }
}
