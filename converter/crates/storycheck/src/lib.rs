//! The engine's rules of play (`runtime/story`), driven from Rust.

use std::ffi::{c_char, c_int, c_void, CStr};
use story::Form;

#[repr(C)]
struct Raw {
    _private: [u8; 0],
}
type Trace = extern "C" fn(*mut c_void, *const c_char, c_int, c_int, f32);

/// What the story wants done, as numbers (`story::Wanted`).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Order {
    pub what_to_do: i32,
    pub who: i32,
    pub what: i32,
    pub line: i32,
    pub number: f32,
    pub seconds: f32,
    pub clip: u32,
}

macro_rules! raw {
    ($(fn $name:ident($($arg:ident : $t:ty),*) $(-> $r:ty)?;)*) => { extern "C" { $(fn $name(p: *mut Raw $(, $arg: $t)*) $(-> $r)?;)* } };
}
extern "C" {
    fn play_check(file: *const c_void, size: u32) -> *const c_char;
    fn play_off_with_head(places: u32) -> c_int;
    fn play_new(file: *const c_void, trace: Trace, to: *mut c_void) -> *mut Raw;
}
raw! {
    fn play_free();
    fn play_begin();
    fn play_tick(seconds: f32);
    fn play_voice(seconds: f32);
    fn play_enter(place: Form);
    fn play_look_every(seconds: f32);
    fn play_rest_hour(sleeps: c_int);
    fn play_hour_seconds() -> f32;
    fn play_is_at(who: Form, x: f32, y: f32, z: f32);
    fn play_activate(what: Form, by: Form);
    fn play_touch(what: Form, who: Form, how: c_int);
    fn play_talk_to(who: Form, topic: Form) -> c_int;
    fn play_choose(answer: c_int);
    fn play_skip();
    fn play_end_talk();
    fn play_close_menu();
    fn play_press(button: c_int);
    fn play_hurt(who: Form, amount: f32, by: Form, with: Form) -> f32;
    fn play_kill(who: Form, by: Form);
    fn play_package(who: Form, package: Form, event: c_int);
    fn play_use(item: Form);
    fn play_use_on(item: Form, limb: c_int);
    fn play_mends(item: Form, one: c_int) -> f32;
    fn play_give(who: Form, item: Form, n: c_int) -> c_int;
    fn play_count(who: Form, item: Form) -> c_int;
    fn play_value(who: Form, value: c_int) -> f32;
    fn play_award(x: f32);
    fn play_points() -> c_int;
    fn play_heals(item: Form) -> f32;
    fn play_still_heals() -> f32;
    fn play_has_room(item: Form) -> c_int;
    fn play_habit_chance(item: Form) -> f32;
    fn play_has_habit(habit: Form) -> c_int;
    fn play_set_habit(habit: Form, on: c_int);
    fn play_gives(item: Form, to: *mut Given, most: c_int) -> c_int;
    fn play_working(to: *mut Working) -> c_int;
    fn play_set_perk(perk: Form, on: c_int);
    fn play_use_of(perk: Form) -> c_int;
    fn play_broken(who: Form) -> c_int;
    fn play_hurt_limb(who: Form, limb: c_int, points: f32) -> c_int;
    fn play_changed() -> c_int;
    fn play_condition_of(who: Form, item: Form) -> f32;
    fn play_wear_out(who: Form, item: Form, points: f32) -> c_int;
    fn play_armour_struck(who: Form, through: f32, threshold: f32, covers: c_int) -> c_int;
    fn play_protection(who: Form, to: *mut f32);
    fn play_mend(item: Form) -> c_int;
    fn play_worn_rows() -> c_int;
    fn play_stands(on: c_int);
    fn play_lay(item: Form, n: c_int) -> c_int;
    fn play_take_laid(i: c_int) -> c_int;
    fn play_laid(i: c_int, n: *mut c_int, at: *mut f32) -> c_int;
    fn play_shot_costs(weapon: Form, rounds: Form) -> f32;
    fn play_carried(who: Form) -> f32;
    fn play_aims(on: c_int);
    fn play_difficulty(level: c_int);
    fn play_grown(who: Form, out: *mut Form, most: c_int) -> c_int;
    fn play_odds(point: c_int, weapon: Form, whom: Form, to: *mut f32);
    fn play_choices() -> c_int;
    fn play_level() -> c_int;
    fn play_offers(perk: c_int) -> Form;
    fn play_set_value(who: Form, value: c_int, to: f32);
    fn play_visible(f: Form) -> c_int;
    fn play_flags(f: Form) -> c_int;
    fn play_place_of(f: Form) -> c_int;
    fn play_stage(q: Form) -> c_int;
    fn play_stage_done(q: Form, n: c_int) -> c_int;
    fn play_set_stage(q: Form, n: c_int) -> c_int;
    fn play_start_quest(q: Form);
    fn play_stop_quest(q: Form);
    fn play_quest_flags(q: Form) -> c_int;
    fn play_mark_stage(q: Form, n: c_int, current: c_int);
    fn play_goal(q: Form, n: c_int) -> c_int;
    fn play_set_goal(q: Form, n: c_int, flag: c_int, on: c_int);
    fn play_variable(i: u32) -> f32;
    fn play_set_variable(i: u32, x: f32);
    fn play_global(i: u32) -> f32;
    fn play_set_global(i: u32, x: f32);
    fn play_make(recipe: c_int) -> c_int;
    fn play_makeable(recipe: c_int) -> c_int;
    fn play_offered(recipe: c_int) -> c_int;
    fn play_menu() -> c_int;
    fn play_halted() -> c_int;
    fn play_talker() -> c_int;
    fn play_speaking() -> c_int;
    fn play_line() -> c_int;
    fn play_answers() -> c_int;
    fn play_answer_topic(i: c_int) -> c_int;
    fn play_answer_line(i: c_int) -> c_int;
    fn play_answer_text(i: c_int) -> *const c_char;
    fn play_tag(i: c_int) -> c_int;
    fn play_set_tag(i: c_int, skill: c_int);
    fn play_set_sex(female: c_int);
    fn play_condition(code: u32, own: Form, other: Form) -> c_int;
    fn play_run(code: u32, own: Form);
    fn play_say_at_once(who: Form, line: Form);
    fn play_show(f: Form, on: c_int);
    fn play_faults() -> u32;
    fn play_held() -> c_int;
    fn play_state_bytes() -> u32;
    fn play_save(to: *mut c_void);
    fn play_load(from: *const c_void) -> *const c_char;
    fn play_next(to: *mut Order) -> c_int;
    fn play_worn(who: Form, item: Form) -> c_int;
    fn play_for_sale(who: Form, item: Form) -> c_int;
    fn play_price(item: Form, buys: c_int) -> f32;
    fn play_money_of(who: Form) -> c_int;
    fn play_goods_of(who: Form) -> c_int;
    fn play_discount(percent: c_int);
    fn play_shut(f: Form) -> c_int;
    fn play_picked(f: Form);
    fn play_pin_broke();
    fn play_menu_message() -> c_int;
    fn play_balance(item: *const Form, count: *const u16, n: c_int, mine: c_int) -> c_int;
    fn play_trade(item: *const Form, count: *const u16, n: c_int, mine: c_int) -> c_int;
    fn play_call(function: c_int, on: Form, arguments: *const f32, n: c_int, me: Form, other: Form, instance: c_int, stopped: *mut c_int) -> f32;
    fn play_now(which: c_int) -> f32;
    fn play_person(who: Form, seat: Form, knows: c_int);
    fn play_goes(sneaks: c_int, armed: c_int);
    fn play_delay(q: Form) -> f32;
    fn play_likes(who: Form, other: Form, what: c_int) -> c_int;
    fn play_ordered(who: Form) -> c_int;
    fn play_unsound() -> c_int;
}

#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct Block([u8; 16]);

fn aligned(bytes: &[u8]) -> Vec<Block> {
    let mut v = vec![Block([0; 16]); bytes.len().div_ceil(16)];
    unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr(), v.as_mut_ptr().cast(), bytes.len()) };
    v
}
fn said(p: *const c_char) -> Option<String> {
    (!p.is_null()).then(|| unsafe { CStr::from_ptr(p) }.to_str().unwrap().to_string())
}

/// Whether all that is worn on these places comes off with a head: the engine's own rule (`runtime/story/file.h`), on the twenty bits.
pub fn off_with_head(places: u32) -> bool {
    unsafe { play_off_with_head(places) != 0 }
}

/// What the engine finds wrong with a story file.
pub fn check(bytes: &[u8]) -> Result<(), String> {
    let file = aligned(bytes);
    said(unsafe { play_check(file.as_ptr().cast(), bytes.len() as u32) }).map_or(Ok(()), Err)
}

/// One step that the engine told of: what, and with which numbers.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub frame: u32,
    pub what: String,
    pub a: i32,
    pub b: i32,
    pub c: f32,
}
#[derive(Default)]
struct Told {
    frame: u32,
    steps: Vec<Step>,
}
extern "C" fn trace(to: *mut c_void, what: *const c_char, a: c_int, b: c_int, c: f32) {
    let told = unsafe { &mut *to.cast::<Told>() };
    let what = said(what).unwrap();
    told.steps.push(Step { frame: told.frame, what, a, b, c });
}

/// A story being played.
pub struct Play {
    raw: *mut Raw,
    told: Box<Told>,
    _file: Vec<Block>,
}
impl Drop for Play {
    fn drop(&mut self) {
        unsafe { play_free(self.raw) }
    }
}

impl Play {
    /// Checks the file and begins a new game.
    pub fn new(bytes: &[u8]) -> Result<Play, String> {
        check(bytes)?;
        let file = aligned(bytes);
        let mut told = Box::<Told>::default();
        let raw = unsafe { play_new(file.as_ptr().cast(), trace, (&mut *told as *mut Told).cast()) };
        let p = Play { raw, told, _file: file };
        unsafe { play_begin(p.raw) };
        Ok(p)
    }
    pub fn steps(&self) -> &[Step] {
        &self.told.steps
    }
    pub fn frame(&self) -> u32 {
        self.told.frame
    }
    pub fn tick(&mut self, seconds: f32) {
        self.told.frame += 1;
        unsafe { play_tick(self.raw, seconds) }
    }
    pub fn orders(&mut self) -> Vec<Order> {
        let mut all = Vec::new();
        let mut o = Order::default();
        while unsafe { play_next(self.raw, &mut o) } != 0 {
            all.push(o);
        }
        all
    }
    /// Whether the player stands on firm ground, as the outside tells.
    pub fn stands(&mut self, on: bool) {
        unsafe { play_stands(self.raw, on.into()) }
    }
    pub fn take_laid(&mut self, i: usize) -> bool {
        unsafe { play_take_laid(self.raw, i as c_int) != 0 }
    }
    /// What lies about, the oldest first: item, how many, place, condition (0xffff: as new), and where.
    pub fn laid(&self) -> Vec<([i32; 4], [f32; 3])> {
        let mut all = vec![];
        let (mut n, mut at) = ([0; 4], [0.0; 3]);
        while unsafe { play_laid(self.raw, all.len() as c_int, n.as_mut_ptr(), at.as_mut_ptr()) } != 0 {
            all.push((n, at));
        }
        all
    }
    pub fn save(&self) -> Vec<u8> {
        let n = unsafe { play_state_bytes(self.raw) } as usize;
        let mut b = vec![0u8; n];
        unsafe { play_save(self.raw, b.as_mut_ptr().cast()) };
        b
    }
    pub fn load(&mut self, saved: &[u8]) -> Result<(), String> {
        assert_eq!(saved.len(), unsafe { play_state_bytes(self.raw) } as usize);
        said(unsafe { play_load(self.raw, saved.as_ptr().cast()) }).map_or(Ok(()), Err)
    }
    /// Takes back all that was told since `frame`, for a test that tries what would happen and then goes on from a saved game.
    pub fn forget_since(&mut self, frame: u32, steps: usize) {
        self.told.frame = frame;
        self.told.steps.truncate(steps);
    }
    /// The guns that are a part of somebody's body, no more than so many.
    pub fn grown(&self, who: Form, most: usize) -> Vec<Form> {
        let mut out = vec![Form::MAX; most + 1];
        let n = unsafe { play_grown(self.raw, who, out.as_mut_ptr(), most as c_int) } as usize;
        assert!(out[n..].iter().all(|&f| f == Form::MAX), "more was written than was said");
        out.truncate(n);
        out
    }
    pub fn answers(&self) -> Vec<(Form, Form, String)> {
        let n = unsafe { play_answers(self.raw) };
        (0..n)
            .map(|i| unsafe {
                let text = CStr::from_ptr(play_answer_text(self.raw, i)).to_bytes().iter().map(|&b| b as char).collect();
                (play_answer_topic(self.raw, i) as Form, play_answer_line(self.raw, i) as Form, text)
            })
            .collect()
    }
}

macro_rules! forward {
    ($($(#[$doc:meta])* $name:ident = $raw:ident($($arg:ident : $t:ty),*) $(-> $r:ty)?;)*) => {
        impl Play { $($(#[$doc])* pub fn $name(&mut self $(, $arg: $t)*) $(-> $r)? { unsafe { $raw(self.raw $(, $arg)*) } })* }
    };
}
macro_rules! ask {
    ($($(#[$doc:meta])* $name:ident = $raw:ident($($arg:ident : $t:ty),*) -> bool;)*) => {
        impl Play { $($(#[$doc])* pub fn $name(&self $(, $arg: $t)*) -> bool { unsafe { $raw(self.raw $(, $arg)*) != 0 } })* }
    };
}
macro_rules! read {
    ($($(#[$doc:meta])* $name:ident = $raw:ident($($arg:ident : $t:ty),*) -> $r:ty;)*) => {
        impl Play { $($(#[$doc])* pub fn $name(&self $(, $arg: $t)*) -> $r { unsafe { $raw(self.raw $(, $arg)*) as $r } })* }
    };
}
forward! {
    enter = play_enter(place: Form);
    /// Before a tick, as the game does: how many seconds of the recording asked for last are still to be heard; 0: none.
    voice = play_voice(seconds: f32);
    /// One hour of sleeping (1) or waiting (0).
    rest_hour = play_rest_hour(sleeps: i32);
    /// How often everybody near asks for the plan of the hour; 0, as it begins here: never.
    look_every = play_look_every(seconds: f32);
    /// Points of its health; 0: nothing to say, 1: from now on it does less, 2: broken.
    wear_out = play_wear_out(who: Form, item: Form, points: f32) -> i32;
    /// A hit on the head (1), the trunk (2) or both; answers as `wear_out`.
    armour_struck = play_armour_struck(who: Form, through: f32, threshold: f32, covers: i32) -> i32;
    mend = play_mend(item: Form) -> i32;
    is_at = play_is_at(who: Form, x: f32, y: f32, z: f32);
    activate = play_activate(what: Form, by: Form);
    /// 0: comes in, 1: is inside, 2: leaves.
    touch = play_touch(what: Form, who: Form, how: i32);
    choose = play_choose(answer: i32);
    skip = play_skip();
    /// At once, as if somebody had walked away: no line is said.
    end_talk = play_end_talk();
    close_menu = play_close_menu();
    press = play_press(button: i32);
    hurt_with = play_hurt(who: Form, amount: f32, by: Form, weapon: Form) -> f32;
    kill = play_kill(who: Form, by: Form);
    package = play_package(who: Form, package: Form, event: i32);
    use_item = play_use(item: Form);
    use_on = play_use_on(item: Form, limb: i32);
    mends = play_mends(item: Form, one: i32) -> f32;
    give = play_give(who: Form, item: Form, n: i32) -> i32;
    set_habit = play_set_habit(habit: Form, on: i32);
    set_value = play_set_value(who: Form, value: i32, to: f32);
    start_quest = play_start_quest(q: Form);
    stop_quest = play_stop_quest(q: Form);
    mark_stage = play_mark_stage(q: Form, n: i32, current: i32);
    set_goal = play_set_goal(q: Form, n: i32, flag: i32, on: i32);
    set_variable = play_set_variable(i: u32, x: f32);
    set_global = play_set_global(i: u32, x: f32);
    set_tag = play_set_tag(i: i32, skill: i32);
    /// In percent, of the seller whose menu is open.
    discount = play_discount(percent: i32);
    picked = play_picked(f: Form);
    pin_broke = play_pin_broke();
    award = play_award(experience: f32);
    set_perk = play_set_perk(perk: Form, on: i32);
    /// True (1): it broke now.
    hurt_limb = play_hurt_limb(who: Form, limb: i32, points: f32) -> i32;
    /// How many values of others than the player changed.
    changed = play_changed() -> i32;
    /// There is aimed fire on the disc.
    aims = play_aims(on: i32);
    /// One of the five levels, 0 to 4.
    difficulty = play_difficulty(level: i32);
    set_sex = play_set_sex(female: i32);
    run = play_run(code: u32, own: Form);
    /// Runs both scripts of a line, without anything being heard.
    say_at_once = play_say_at_once(who: Form, line: Form);
    show = play_show(f: Form, on: i32);
    /// What the outside keeps in the state: on what somebody sits, and whether they know of the player (`story::Knows`).
    set_person = play_person(who: Form, seat: Form, knows: i32);
    goes = play_goes(sneaks: i32, armed: i32);
}
ask! {
    visible = play_visible(f: Form) -> bool;
    /// For what this aid does over time.
    has_room = play_has_room(item: Form) -> bool;
    has_habit = play_has_habit(habit: Form) -> bool;
    stage_done = play_stage_done(q: Form, n: i32) -> bool;
    halted = play_halted() -> bool;
    /// Whether they stand so to each other through their factions: 1 enemies, 2 allies, 3 friends.
    likes = play_likes(who: Form, other: Form, what: i32) -> bool;
    condition = play_condition(code: u32, own: Form, other: Form) -> bool;
}
read! {
    /// Seconds of play that an hour stands for.
    hour_seconds = play_hour_seconds() -> f32;
    condition_of = play_condition_of(who: Form, item: Form) -> f32;
    worn_rows = play_worn_rows() -> i32;
    /// Puts down so many where the player is; how many went.
    lay = play_lay(item: Form, n: i32) -> i32;
    shot_costs = play_shot_costs(weapon: Form, rounds: Form) -> f32;
    carried = play_carried(who: Form) -> f32;
    count = play_count(who: Form, item: Form) -> i32;
    value = play_value(who: Form, value: i32) -> f32;
    /// To spend, of new levels.
    points = play_points() -> i32;
    /// Perks of new levels that are still to be chosen.
    choices = play_choices() -> i32;
    level = play_level() -> i32;
    /// Which rank of an entry of `perks` can be chosen now; 0: none.
    offers = play_offers(perk: i32) -> Form;
    heals = play_heals(item: Form) -> f32;
    /// Health that is still to come from what works.
    still_heals = play_still_heals() -> f32;
    /// That one more of it had brought its habit, as things stand now.
    habit_chance = play_habit_chance(item: Form) -> f32;
    /// 0: nothing that a perk does has a meaning here, 1: a part, 2: all.
    use_of = play_use_of(perk: Form) -> i32;
    flags = play_flags(f: Form) -> i32;
    place_of = play_place_of(f: Form) -> Form;
    stage = play_stage(q: Form) -> i32;
    quest_flags = play_quest_flags(q: Form) -> i32;
    goal = play_goal(q: Form, n: i32) -> i32;
    variable = play_variable(i: u32) -> f32;
    global = play_global(i: u32) -> f32;
    make = play_make(recipe: i32) -> i32;
    makeable = play_makeable(recipe: i32) -> i32;
    price = play_price(item: Form, player_buys: i32) -> f32;
    money_of = play_money_of(who: Form) -> i32;
    goods_of = play_goods_of(who: Form) -> Form;
    worn_by = play_worn(who: Form, item: Form) -> i32;
    for_sale = play_for_sale(who: Form, item: Form) -> i32;
    offered = play_offered(recipe: i32) -> i32;
    menu = play_menu() -> i32;
    talker = play_talker() -> Form;
    /// 0: the player chooses, 1: a line is said, 2: a menu is in the way.
    speaking = play_speaking() -> i32;
    line = play_line() -> Form;
    tag = play_tag(i: i32) -> i32;
    /// `story::Shut`: 0 open, 1 the key, 2 the skill, 3 a pin is missing, 4 it can be picked.
    shut = play_shut(f: Form) -> i32;
    /// Of the box that is up.
    message = play_menu_message() -> i32;
    faults = play_faults() -> u32;
    /// Entries of what is held by anybody whose belongings changed (`HELD_MAX`).
    held = play_held() -> i32;
    delay = play_delay(q: Form) -> f32;
    ordered = play_ordered(who: Form) -> Form;
    /// How many floats of the state are no numbers, or too large to count on with.
    unsound = play_unsound() -> i32;
    /// The broken limbs, the head in the lowest bit.
    broken = play_broken(who: Form) -> i32;
}
/// Numbers of the state that no function of a script tells.
#[derive(Clone, Copy, Debug)]
pub enum Now { ActiveQuest, AttributePoints, MenuPoints, Making, Trader, Discount, TimeSpeed, Level, Controls, BoxValue }
/// What `Working::left` is for a habit.
pub const WANTING: u32 = u32::MAX;
pub const HELD_BACK: u32 = u32::MAX - 1;
/// A part of an aid that works in the player: `left` in 1/8192 seconds. Or one of a habit.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Working {
    pub item: Form,
    pub dose: u16,
    pub amount: f32,
    pub left: u32,
}
/// What taking an aid now would do to one value: `how` is 0 or `story::DOSE_LENT`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Given {
    pub value: u8,
    pub how: u8,
    pub seconds: u16,
    pub amount: f32,
}
extern "C" {
    fn wear_sums(weapon: *const story::Wear, rounds: *const story::Wear, set: *const f32, through: f32, threshold: f32, left: f32, to: *mut f32);
}
/// The points that a shot costs a weapon and a hit costs armour, and the part that armour still protects (`runtime/story/wear.cpp`).
#[must_use]
pub fn wear(weapon: &story::Wear, rounds: Option<&story::Wear>, set: &[f32], through: f32, threshold: f32, left: f32) -> [f32; 3] {
    let mut to = [0.0; 3];
    // SAFETY: all of them live as long as the call, and `set` has every setting.
    unsafe { wear_sums(weapon, rounds.map_or(std::ptr::null(), std::ptr::from_ref), set.as_ptr(), through, threshold, left, to.as_mut_ptr()) };
    to
}
impl Play {
    /// Threshold and resistance of what somebody wears.
    pub fn protection(&self, who: Form) -> [f32; 2] {
        let mut to = [0.0; 2];
        unsafe { play_protection(self.raw, who, to.as_mut_ptr()) };
        to
    }
}

/// Whom a call of a function runs for, with whom, and whose variables are its own.
#[derive(Clone, Copy, Debug)]
pub struct For {
    pub me: Form,
    pub other: Form,
    pub instance: u16,
}
impl Play {
    /// Calls one function as a script does, on somebody or on whom the script runs for. What it answers, and whether it ends the script.
    pub fn call(&mut self, name: &str, on: Option<Form>, arguments: &[f32], who: For) -> (f32, bool) {
        let f = story::function(name).unwrap_or_else(|| panic!("no function {name}"));
        assert!((usize::from(f.least)..=usize::from(f.most)).contains(&arguments.len()), "{name} with {arguments:?}");
        let mut stopped = 0;
        let got = unsafe {
            play_call(self.raw, f.number.into(), on.unwrap_or(who.me), arguments.as_ptr(), arguments.len() as c_int, who.me, who.other, who.instance.into(), &mut stopped)
        };
        (got, stopped != 0)
    }
    pub fn working(&self) -> Vec<Working> {
        let mut all = [Working::default(); 256];
        let n = unsafe { play_working(self.raw, all.as_mut_ptr()) };
        all[..n as usize].to_vec()
    }
    pub fn gives(&self, item: Form) -> Vec<Given> {
        let mut all = [Given::default(); 8];
        let n = unsafe { play_gives(self.raw, item, all.as_mut_ptr(), all.len() as c_int) };
        all[..n as usize].to_vec()
    }
    pub fn now(&self, what: Now) -> f32 {
        unsafe { play_now(self.raw, what as c_int) }
    }
}
impl Play {
    /// What the player's perks do to a number: times, plus.
    pub fn odds(&self, point: i32, weapon: Form) -> (f32, f32) {
        self.odds_against(point, weapon, 0)
    }
    pub fn odds_against(&self, point: i32, weapon: Form, whom: Form) -> (f32, f32) {
        let mut to = [0.0; 2];
        unsafe { play_odds(self.raw, point, weapon, whom, to.as_mut_ptr()) };
        to.into()
    }
    pub fn worn(&self, who: Form, item: Form) -> bool {
        self.worn_by(who, item) != 0
    }
    /// With the seller whose menu is open: what is bought and what is sold, and how much of each. 0: done, 1: it is none, 2: too little money,
    /// 3: no room; and what the player should get for it.
    pub fn trade(&mut self, buys: &[(Form, u16)], sells: &[(Form, u16)]) -> (i32, i32) {
        let (items, counts): (Vec<Form>, Vec<u16>) = buys.iter().chain(sells).copied().unzip();
        let (n, mine) = (items.len() as c_int, buys.len() as c_int);
        unsafe {
            let balance = play_balance(self.raw, items.as_ptr(), counts.as_ptr(), n, mine);
            (play_trade(self.raw, items.as_ptr(), counts.as_ptr(), n, mine), balance)
        }
    }
    pub fn hurt(&mut self, who: Form, amount: f32, by: Form) -> f32 {
        self.hurt_with(who, amount, by, 0)
    }
    pub fn talk_to(&mut self, who: Form, topic: Form) -> bool {
        unsafe { play_talk_to(self.raw, who, topic) != 0 }
    }
    pub fn set_stage(&mut self, q: Form, n: i32) -> bool {
        unsafe { play_set_stage(self.raw, q, n) != 0 }
    }
}

extern "C" {
    fn lock_begin(k: *mut u64, level: c_int, skill: f32, pins: c_int, r#where: f32);
    fn lock_move_step(k: *mut u64, by: f32, seconds: f32, held: c_int, out: *mut f32, pins: *mut c_int) -> c_int;
    fn lock_bytes() -> c_int;
    fn lock_asks(level: c_int) -> f32;
}
/// Picking one lock, without a story (`runtime/story/lock.h`).
pub struct Lock([u64; 16]);
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LockNow {
    /// Middle and half width of where it opens, the pin, how far the lock is turned, the pin's health.
    pub at: [f32; 5],
    pub pins: i32,
    /// 0 nothing, 1 it stops, 2 the pin breaks, 3 a new pin, 4 it opens.
    pub news: i32,
    /// 0 picks, 1 waits for the next pin, 2 no pins, 3 open.
    pub phase: i32,
}
impl Lock {
    #[must_use]
    pub fn new(level: u8, skill: f32, pins: i32, r#where: f32) -> Lock {
        let mut k = Lock([0; 16]);
        // SAFETY: there is room for it, and it is plain numbers.
        unsafe {
            assert!(lock_bytes() as usize <= size_of_val(&k.0));
            lock_begin(k.0.as_mut_ptr(), level.into(), skill, pins, r#where);
        }
        k
    }
    pub fn step(&mut self, by: f32, seconds: f32, held: bool) -> LockNow {
        let mut now = LockNow::default();
        // SAFETY: made by `new`.
        let news = unsafe { lock_move_step(self.0.as_mut_ptr(), by, seconds, held.into(), now.at.as_mut_ptr(), &mut now.pins) };
        (now.news, now.phase) = (news & 255, news >> 8);
        now
    }
    /// The skill that a lock asks for; nothing: only its key opens it.
    #[must_use]
    pub fn needs(level: u8) -> Option<f32> {
        // SAFETY: a number for a number.
        Some(unsafe { lock_asks(level.into()) }).filter(|&n| n >= 0.0)
    }
}
