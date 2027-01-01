//! The menus (`runtime/play/menu.h`) with a story behind them.

use crate::Aligned;
use std::ffi::{c_char, c_int, c_void, CStr, CString};
use story::Form;

#[repr(C)]
struct Raw {
    _private: [u8; 0],
}
extern "C" {
    fn menu_check(file: *const c_void, size: u32) -> *const c_char;
    fn menu_new(file: *const c_void) -> *mut Raw;
    fn menu_copy(p: *const Raw) -> *mut Raw;
    fn menu_free(p: *mut Raw);
    fn menu_frame(p: *mut Raw, held: c_int, pressed: c_int, sticks: *const f32, seconds: f32) -> c_int;
    fn menu_open(p: *mut Raw, page: c_int, of: Form);
    fn menu_rests(p: *mut Raw, sleeps: c_int);
    fn menu_choice(p: *mut Raw) -> c_int;
    fn menu_offers(p: *mut Raw, go_on: c_int, saves: c_int);
    fn menu_title_saves(p: *mut Raw, has_good: c_int, best_pick: c_int);
    fn menu_title_listing(p: *mut Raw, on: c_int);
    fn menu_card(p: *mut Raw, news: c_int);
    fn menu_cards(p: *mut Raw, news: c_int, card: c_int, slot: c_int, need: c_int, found: *const [i32; 7], founds: c_int, name: *const c_char);
    fn menu_died(p: *mut Raw, place: c_int, by_hand: bool);
    fn menu_titled(p: *mut Raw);
    fn menu_set_title_logo(p: *mut Raw, on: c_int);
    fn menu_set_title_bg(p: *mut Raw, on: c_int, u: u16, v: u16, alpha: u8);
    fn menu_draw(p: *const Raw, font: *const c_void, hud: *const Hud, q: *mut Quads);
    fn menu_intact(p: *const Raw) -> c_int;
    fn menu_same(a: *const Raw, b: *const Raw) -> c_int;
    fn menu_number(p: *const Raw, which: c_int) -> c_int;
    fn menu_name(p: *const Raw) -> *const c_char;
    fn menu_why(p: *const Raw) -> *const c_char;
    fn menu_rename(p: *mut Raw, name: *const c_char);
    fn menu_tag(p: *const Raw, i: c_int) -> c_int;
    fn menu_value(p: *const Raw, who: Form, v: c_int) -> f32;
    fn menu_perk(p: *const Raw, f: Form) -> c_int;
    fn menu_use_here(p: *const Raw, value: c_int, perk: Form) -> *const std::ffi::c_char;
    fn menu_says(p: *const Raw, what: c_int, f: Form, n: c_int) -> *const c_char;
    fn menu_count(p: *const Raw, who: Form, item: Form) -> c_int;
    fn menu_give(p: *mut Raw, who: Form, item: Form, n: c_int) -> c_int;
    fn menu_enter(p: *mut Raw, place: Form);
    fn menu_activate(p: *mut Raw, what: Form, by: Form);
    fn menu_activate_play(p: *mut Raw, what: Form, by: Form) -> c_int;
    fn menu_hack_word(p: *const Raw, i: c_int) -> *const c_char;
    fn menu_flags(p: *const Raw, f: Form) -> c_int;
    fn menu_exp(p: *const Raw) -> f32;
    fn menu_set_value(p: *mut Raw, v: c_int, to: f32);
    fn menu_talk(p: *mut Raw, who: Form, topic: Form) -> c_int;
    fn menu_touch(p: *mut Raw, what: Form, who: Form, how: c_int);
    fn menu_award(p: *mut Raw, x: f32);
    fn menu_limb(p: *mut Raw, who: Form, limb: c_int, points: f32);
    fn menu_wear_out(p: *mut Raw, who: Form, item: Form, points: f32);
    fn menu_stands(p: *mut Raw, on: bool);
    fn menu_laid(p: *const Raw) -> c_int;
    fn menu_condition(p: *const Raw, who: Form, item: Form) -> f32;
    fn menu_hurt(p: *mut Raw, who: Form, x: f32, by: Form) -> f32;
    fn menu_run(p: *mut Raw, code: u32) -> bool;
    fn menu_kind(p: *const Raw, f: Form) -> c_int;
    fn menu_known(p: *const Raw, which: c_int) -> Form;
    fn menu_ask(p: *mut Raw, menu: c_int, points: c_int);
    fn menu_message(p: *mut Raw, message: Form);
    fn menu_goals(p: *mut Raw, quest: Form);
    fn menu_hold(p: *mut Raw, controls: c_int);
    fn menu_say(p: *mut Raw, who: Form, line: u16, response: u8);
    fn menu_set_goal(p: *mut Raw, quest: Form, n: c_int, flag: c_int, on: c_int);
    fn menu_set_stage(p: *mut Raw, quest: Form, n: c_int) -> c_int;
    fn menu_set_quiet(p: *mut Raw, on: c_int);
    fn menu_set_hints(p: *mut Raw, on: c_int);
    fn menu_set_page(p: *mut Raw, page: c_int);
    fn menu_mend(p: *mut Raw, item: Form) -> c_int;
    fn menu_selected(p: *const Raw) -> Form;
    fn menu_quick(p: *mut Raw) -> *mut Quick;
    fn menu_quick_goes(p: *const Raw, hand: Form, way: c_int) -> c_int;
    fn menu_quick_book(p: *mut Raw, weapon: Form);
    fn menu_quick_choose(p: *mut Raw, thing: Form) -> c_int;
    fn menu_quick_right(p: *mut Raw);
    fn menu_cure_differs(p: *mut Raw, seed: u32, times: c_int, picked: *mut c_int) -> c_int;
    fn menu_use(p: *mut Raw, item: Form) -> c_int;
}

/// In the order of `Page`.
#[repr(i32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Page {
    None, Title, Pause, Book, Container, Learn, Perks, Talk, Box, Name, Looks, Attributes, Skills, Traits, Recipes, Trade, Lock, Ending, Aim, Hack, Rest,
}
pub const PAGES: [Page; 21] = [
    Page::None, Page::Title, Page::Pause, Page::Book, Page::Container, Page::Learn, Page::Perks, Page::Talk, Page::Box, Page::Name, Page::Looks, Page::Attributes,
    Page::Skills, Page::Traits, Page::Recipes, Page::Trade, Page::Lock, Page::Ending, Page::Aim, Page::Hack, Page::Rest,
];

/// What `menu_number` tells, in its order.
#[repr(i32)]
#[derive(Clone, Copy, Debug)]
pub enum Of {
    Page, Own, At, Closed, Chosen, Moved, Breaks, Menu, Talker, Speaking, Answers, Notes, Listed, Female, Race, Points, Level, Faults, Boxes, Part, Turning,
    Tab, Lines, AtMine, Scroll, Choosing, Pressed, Theirs,
    /// Of a lock: `story::LockWork::Phase`, then hundredths of a degree, thousandths of a pin.
    LockPhase, LockPins, LockPin, LockMiddle, LockHalf, LockTurn, LockHealth, Choices,
    /// 1: a refusal is shown; the page asks something; how many pages have come.
    Refused, Asks, Visit,
    /// 1: CROSS and START count now (9.10).
    Hears,
    /// Which save was chosen on the page of loading.
    Pick,
    /// The note that is shown: `NoteKind`, what it is about, its number.
    NoteKind, NoteWhat, NoteNumber,
    /// Of `Page::Hack` (`Menus::hack`).
    HackPhase, HackAttempts, HackCount, HackSecret, HackLastLike, HackRemoved, HackBrackets, HackUsed, HackStatus, HackHistCount,
    /// Title Continue/save-listing state (`#184.2`, `#184.3`).
    TitleHasSave, TitleListing, TitleSavePick, CardFrom, CardNews,
    /// 49.1: the view the page of the options shows: 1 from behind, 0 first person.
    Behind,
}

/// Buttons (`runtime/play/input.h`).
pub mod button {
    pub const CROSS: u16 = 1;
    pub const CIRCLE: u16 = 2;
    pub const SQUARE: u16 = 4;
    pub const TRIANGLE: u16 = 8;
    pub const UP: u16 = 16;
    pub const DOWN: u16 = 32;
    pub const LEFT: u16 = 64;
    pub const RIGHT: u16 = 128;
    pub const L1: u16 = 256;
    pub const R1: u16 = 512;
    pub const L2: u16 = 1024;
    pub const R2: u16 = 2048;
    pub const START: u16 = 16384;
    pub const SELECT: u16 = 32768;
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Quad {
    pub x: i16,
    pub y: i16,
    pub width: i16,
    pub height: i16,
    pub u: u16,
    pub v: u16,
    pub across: u16,
    pub down: u16,
    pub color: u32,
    pub texture: u16,
}
pub const MOST_QUADS: usize = 1500;
pub const PLAIN: u16 = 0xffff;
#[repr(C)]
pub struct Quads {
    pub count: u32,
    pub list: [Quad; MOST_QUADS],
    /// Texels of the one picture of a thing, inside the style.
    pub picture: *const u8,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Mark {
    pub yaw: f32,
    pub kind: u8,
}
/// `AimSheet::Part`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct AimPart {
    pub name: *const c_char,
    pub chance: u8,
    pub queued: u8,
    /// Percent: its condition, 0 is broken.
    pub whole: u8,
}
/// What the page of aimed fire shows (`AimSheet`).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Aim {
    pub points: f32,
    pub all: f32,
    pub reserved: f32,
    pub name: *const c_char,
    pub health: f32,
    pub part: [AimPart; 8],
    pub parts: u8,
    pub at: u8,
    pub left: c_int,
    pub can_go: bool,
    /// Shots, blows, throws.
    pub kind: u8,
    /// Of the special blow: times the damage, and action points; 0: there is none.
    pub special: [f32; 2],
    pub fells: bool,
    pub does: *const c_char,
    /// Of what is thrown and bursts: seconds until it goes off (0: when it lands), reach in metres; reach 0: nothing bursts.
    pub burst: [f32; 2],
    /// The player stands within that reach of the chosen enemy.
    pub near: bool,
}
impl Default for Aim {
    fn default() -> Aim {
        let none = AimPart { name: std::ptr::null(), chance: 0, queued: 0, whole: 100 };
        Aim { points: 0.0, all: 0.0, reserved: 0.0, name: std::ptr::null(), health: 0.0, part: [none; 8], parts: 0, at: 0, left: 0, can_go: false, kind: 0, special: [0.0; 2], fells: false, does: std::ptr::null(), burst: [0.0; 2], near: false }
    }
}
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Hud {
    pub name: *const c_char,
    pub verb: *const c_char,
    /// CROSS does nothing with it.
    pub useless: bool,
    pub yaw: f32,
    pub marks: [Mark; 12],
    pub mark_count: c_int,
    pub rounds: c_int,
    pub spare: c_int,
    /// 0 to 4: how much whoever minds the player's sneaking knows.
    pub known: c_int,
    pub sight: bool,
    pub away: bool,
    pub hurt: f32,
    pub hurt_dir: [f32; 2],
    pub hurt_has_dir: bool,
    pub hit_name: *const c_char,
    pub hit_health: f32,
    pub hit_dead: bool,
    pub hit_anatomy: bool,
    pub hit_hp: f32,
    pub hit_dt: f32,
    pub hit_tag: u8,
    pub hit_limb: u8,
    pub hit_tag_fade: u8,
    pub fight_hint: u8,
    /// Somebody fights the player.
    pub fights: bool,
    pub locked: bool,
    pub sneak: u8,
    /// 37.3: 0: nothing, 1: walking (R3), 2: running again, for a moment.
    pub walks: u8,
    pub map: *const c_void,
    pub map_px: f32,
    pub map_py: f32,
    pub map_gx: f32,
    pub map_gy: f32,
    pub map_has_pos: u8,
    pub map_has_goal: u8,
    pub aim: Aim,
}
impl Default for Hud {
    fn default() -> Hud {
        Hud {
            name: std::ptr::null(),
            verb: std::ptr::null(),
            useless: false,
            yaw: 0.0,
            marks: Default::default(),
            mark_count: 0,
            rounds: -1,
            spare: -1,
            known: 0,
            sight: true,
            away: false,
            hurt: 0.0,
            hurt_dir: [0.0; 2],
            hurt_has_dir: false,
            hit_name: std::ptr::null(),
            hit_health: 0.0,
            hit_dead: false,
            hit_anatomy: false,
            hit_hp: 0.0,
            hit_dt: 0.0,
            hit_tag: 0,
            hit_limb: 0,
            hit_tag_fade: 0,
            fight_hint: 0,
            fights: false,
            locked: false,
            sneak: 0,
            walks: 0,
            map: std::ptr::null(),
            map_px: 0.0,
            map_py: 0.0,
            map_gx: 0.0,
            map_gy: 0.0,
            map_has_pos: 0,
            map_has_goal: 0,
            aim: Aim::default(),
        }
    }
}

/// What the engine finds wrong with a story file.
pub fn check_story(file: &Aligned) -> Result<(), String> {
    // SAFETY: the engine is told the file's true size; its answer is a text of its own.
    unsafe {
        let wrong = menu_check(file.at(), file.size as u32);
        if wrong.is_null() { Ok(()) } else { Err(CStr::from_ptr(wrong).to_string_lossy().into_owned()) }
    }
}

/// `Quick` of runtime/play/quick.h: weapons on left and right, a thing to take on up.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Quick {
    pub weapon: [Form; 5],
    pub aid: Form,
    pub last: u8,
    /// What the player was told: 1 of weapons, 2 of aids, both times 4 while the bag is open; 16 when hurt.
    pub told: u8,
}

/// A story being played through the menus.
pub struct Game<'a> {
    raw: *mut Raw,
    _file: std::marker::PhantomData<&'a Aligned>,
}
impl Drop for Game<'_> {
    fn drop(&mut self) {
        // SAFETY: made by the engine, freed once.
        unsafe { menu_free(self.raw) }
    }
}
// SAFETY, for all below: the engine checked the file, which lives as long as the game; forms outside of it are refused by the story.
impl<'a> Game<'a> {
    pub fn new(file: &'a Aligned) -> Result<Game<'a>, String> {
        check_story(file)?;
        Ok(Game { raw: unsafe { menu_new(file.at()) }, _file: std::marker::PhantomData })
    }
    #[must_use]
    pub fn copy(&self) -> Game<'a> {
        Game { raw: unsafe { menu_copy(self.raw) }, _file: std::marker::PhantomData }
    }
    /// One frame. Whether the player is busy with a page, and whether the world stands still.
    pub fn frame(&mut self, held: u16, pressed: u16, stick: [f32; 2], seconds: f32) -> (bool, bool) {
        let r = unsafe { menu_frame(self.raw, held.into(), pressed.into(), stick.as_ptr(), seconds) };
        (r & 1 != 0, r & 2 != 0)
    }
    /// The button goes down in one frame and up in the next.
    /// As a person presses who looks at the page: not before it hears. Who hurries presses with `frame`.
    pub fn press(&mut self, button: u16) {
        self.ready();
        self.frame(button, button, [0.0; 2], 1.0 / 30.0);
        self.frame(0, 0, [0.0; 2], 1.0 / 30.0);
    }
    /// Until the page that is shown hears.
    pub fn ready(&mut self) {
        for _ in 0..30 {
            if self.get(Of::Hears) != 0 { return }
            self.frame(0, 0, [0.0; 2], 1.0 / 30.0);
        }
    }
    pub fn wait(&mut self, seconds: f32) {
        for _ in 0..(seconds * 30.0).ceil() as u32 {
            self.frame(0, 0, [0.0; 2], 1.0 / 30.0);
        }
    }
    #[must_use]
    pub fn get(&self, what: Of) -> i32 {
        unsafe { menu_number(self.raw, what as c_int) }
    }
    #[must_use]
    pub fn page(&self) -> Page {
        PAGES[self.get(Of::Page) as usize]
    }
    pub fn open(&mut self, page: Page, of: Form) {
        unsafe { menu_open(self.raw, page as c_int, of) }
    }
    /// The page of sleeping or waiting.
    pub fn rests(&mut self, sleeps: bool) {
        unsafe { menu_rests(self.raw, sleeps.into()) }
    }
    pub fn choice(&mut self) -> i32 {
        unsafe { menu_choice(self.raw) }
    }
    pub fn offers(&mut self, go_on: bool, saves: bool) {
        unsafe { menu_offers(self.raw, go_on.into(), saves.into()) }
    }
    pub fn title_saves(&mut self, has_good: bool, best_pick: u8) {
        unsafe { menu_title_saves(self.raw, has_good.into(), best_pick.into()) }
    }
    pub fn title_listing(&mut self, on: bool) {
        unsafe { menu_title_listing(self.raw, on.into()) }
    }
    /// How the memory cards are doing: the numbers of `CardNews`.
    pub fn card(&mut self, news: i32) {
        unsafe { menu_card(self.raw, news) }
    }
    /// The same with what is on the card in that slot. Of each save: what (3 is good), card, slot, number, seconds, level, place.
    pub fn cards(&mut self, news: i32, card: i32, slot: i32, need: i32, found: &[[i32; 7]], name: &std::ffi::CStr) {
        assert!(found.len() <= 4);
        unsafe { menu_cards(self.raw, news, card, slot, need, found.as_ptr(), found.len() as c_int, name.as_ptr()) }
    }
    /// The player is back at a moment, in that place.
    pub fn died(&mut self, place: u16, by_hand: bool) {
        unsafe { menu_died(self.raw, c_int::from(place), by_hand) }
    }
    /// The title has its pictures.
    pub fn titled(&mut self) {
        // SAFETY: the engine's own memory.
        unsafe { menu_titled(self.raw) };
    }
    /// Sets `Menus::title_logo` (`SHEET_LOGO` + subtitle) independently of `Menus::titled`.
    pub fn set_title_logo(&mut self, on: bool) {
        unsafe { menu_set_title_logo(self.raw, i32::from(on)) };
    }
    /// Sets `Menus::titled` (`SHEET_TITLE`) and optional `title_u`, `title_v`, `title_alpha`.
    pub fn set_title_bg(&mut self, on: bool, u: u16, v: u16, alpha: u8) {
        unsafe { menu_set_title_bg(self.raw, i32::from(on), u, v, alpha) };
    }
    pub fn draw(&self, font: &Aligned, hud: &Hud) -> Box<Quads> {
        let mut q = Box::new(Quads { count: 0, list: [Quad::default(); MOST_QUADS], picture: std::ptr::null() });
        unsafe { menu_draw(self.raw, font.at(), hud, &mut *q) };
        q
    }
    /// Nothing was written beside the menus.
    #[must_use]
    pub fn intact(&self) -> bool {
        unsafe { menu_intact(self.raw) != 0 }
    }
    /// Everything that the player can tell apart is the same.
    #[must_use]
    pub fn same(&self, other: &Game) -> bool {
        unsafe { menu_same(self.raw, other.raw) != 0 }
    }
    #[must_use]
    pub fn name(&self) -> Vec<u8> {
        unsafe { CStr::from_ptr(menu_name(self.raw)) }.to_bytes().to_vec()
    }
    /// What the page answers to a press that it refuses; empty: nothing was refused.
    #[must_use]
    pub fn why(&self) -> String {
        // SAFETY: the engine's own text, copied before the next one is made.
        unsafe { CStr::from_ptr(menu_why(self.raw)) }.to_string_lossy().into_owned()
    }
    pub fn rename(&mut self, name: &str) {
        let name = CString::new(name).unwrap();
        unsafe { menu_rename(self.raw, name.as_ptr()) }
    }
    #[must_use]
    pub fn tags(&self) -> [i32; 4] {
        std::array::from_fn(|i| unsafe { menu_tag(self.raw, i as c_int) })
    }
    #[must_use]
    pub fn value(&self, who: Form, v: i32) -> f32 {
        unsafe { menu_value(self.raw, who, v) }
    }
    #[must_use]
    /// What the pages say of a perk, or without one of an attribute or a skill, before the text of the story.
    pub fn use_here(&self, value: i32, perk: Form) -> String {
        // SAFETY: it is one of the engine's own texts.
        unsafe { std::ffi::CStr::from_ptr(menu_use_here(self.raw, value, perk)) }.to_string_lossy().into_owned()
    }
    /// Words of the pages: 0: so much money, 1: the weight of a thing, 2: what a weapon takes, 3: our own text in the box that is up.
    #[must_use]
    pub fn says(&self, what: i32, f: Form, n: i32) -> String {
        // SAFETY: the engine's own text, copied before the next one is made.
        unsafe { CStr::from_ptr(menu_says(self.raw, what, f, n)) }.to_string_lossy().into_owned()
    }
    #[must_use]
    pub fn perk(&self, f: Form) -> bool {
        unsafe { menu_perk(self.raw, f) != 0 }
    }
    #[must_use]
    pub fn count(&self, who: Form, item: Form) -> i32 {
        unsafe { menu_count(self.raw, who, item) }
    }
    pub fn give(&mut self, who: Form, item: Form, n: i32) -> i32 {
        unsafe { menu_give(self.raw, who, item, n) }
    }
    pub fn enter(&mut self, place: Form) {
        unsafe { menu_enter(self.raw, place) }
    }
    pub fn activate(&mut self, what: Form, by: Form) {
        unsafe { menu_activate(self.raw, what, by) }
    }
    /// Activates through `menus_activate` (intercepting locked terminals into `Page::Hack` or lockout notice).
    pub fn activate_play(&mut self, what: Form, by: Form) -> bool {
        unsafe { menu_activate_play(self.raw, what, by) != 0 }
    }
    #[must_use]
    pub fn hack_word(&self, i: i32) -> String {
        unsafe { CStr::from_ptr(menu_hack_word(self.raw, i)) }.to_string_lossy().into_owned()
    }
    #[must_use]
    pub fn flags(&self, f: Form) -> u16 {
        unsafe { menu_flags(self.raw, f) as u16 }
    }
    #[must_use]
    pub fn experience(&self) -> f32 {
        unsafe { menu_exp(self.raw) }
    }
    pub fn set_value(&mut self, v: i32, to: f32) {
        unsafe { menu_set_value(self.raw, v, to) }
    }
    pub fn talk_to(&mut self, who: Form, topic: Form) -> bool {
        unsafe { menu_talk(self.raw, who, topic) != 0 }
    }
    pub fn touch(&mut self, what: Form, who: Form, how: i32) {
        unsafe { menu_touch(self.raw, what, who, how) }
    }
    pub fn award(&mut self, x: f32) {
        unsafe { menu_award(self.raw, x) }
    }
    /// On the ground, not in the air.
    pub fn stands(&mut self, on: bool) {
        unsafe { menu_stands(self.raw, on) }
    }
    /// How many piles the player has put down.
    pub fn laid(&self) -> i32 {
        unsafe { menu_laid(self.raw) }
    }
    /// Points of a thing's health; what is left of it, 0 to 1.
    pub fn wear_out(&mut self, who: Form, item: Form, points: f32) {
        unsafe { menu_wear_out(self.raw, who, item, points) }
    }
    pub fn condition(&self, who: Form, item: Form) -> f32 {
        unsafe { menu_condition(self.raw, who, item) }
    }
    /// Takes from a limb's condition, on a disc with the table for aimed fire.
    pub fn limb(&mut self, who: Form, limb: i32, points: f32) {
        unsafe { menu_limb(self.raw, who, limb, points) }
    }
    pub fn hurt(&mut self, who: Form, x: f32, by: Form) -> f32 {
        unsafe { menu_hurt(self.raw, who, x, by) }
    }
    /// Code of the file, as if a script ran it.
    pub fn run(&mut self, code: story::Code) {
        assert!(self.run_if_there(code), "no script of the file has this");
    }
    pub fn run_if_there(&mut self, code: story::Code) -> bool {
        unsafe { menu_run(self.raw, code) }
    }
    /// All forms of one kind (`story::Kind`).
    #[must_use]
    pub fn all(&self, kind: story::Kind) -> Vec<Form> {
        (1..Form::MAX).take_while(|&f| unsafe { menu_kind(self.raw, f) } >= 0).filter(|&f| unsafe { menu_kind(self.raw, f) } == kind as c_int).collect()
    }
    /// By its place in `story::Known`.
    #[must_use]
    pub fn known(&self, which: i32) -> Form {
        unsafe { menu_known(self.raw, which) }
    }
    /// Opens a menu of the story by its number.
    pub fn ask(&mut self, menu: i32, points: i32) {
        unsafe { menu_ask(self.raw, menu, points) }
    }
    pub fn message(&mut self, message: Form) {
        unsafe { menu_message(self.raw, message) }
    }
    pub fn show_goals(&mut self, quest: Form) {
        unsafe { menu_goals(self.raw, quest) }
    }
    /// Flag 1: shown, 2: done.
    /// What a script has taken from the player: `story::Player::held_controls`.
    pub fn hold_controls(&mut self, controls: i32) {
        unsafe { menu_hold(self.raw, controls) }
    }
    pub fn say(&mut self, who: Form, line: u16, response: u8) {
        unsafe { menu_say(self.raw, who, line, response) }
    }
    pub fn set_goal(&mut self, quest: Form, n: i32, flag: i32, on: bool) {
        unsafe { menu_set_goal(self.raw, quest, n, flag, on.into()) }
    }
    pub fn set_stage(&mut self, quest: Form, n: i32) -> bool {
        unsafe { menu_set_stage(self.raw, quest, n) != 0 }
    }
    pub fn set_quiet(&mut self, on: bool) {
        unsafe { menu_set_quiet(self.raw, i32::from(on)) }
    }
    /// 37.3: whether the short lines of the HUD are shown, as the option of hints says.
    pub fn set_hints(&mut self, on: bool) {
        unsafe { menu_set_hints(self.raw, i32::from(on)) }
    }
    pub fn set_page(&mut self, page: Page) {
        unsafe { menu_set_page(self.raw, page as c_int) }
    }
    pub fn mend(&mut self, item: Form) -> bool {
        unsafe { menu_mend(self.raw, item) != 0 }
    }
    /// What the bag's page has chosen.
    #[must_use]
    pub fn selected(&self) -> Form {
        unsafe { menu_selected(self.raw) }
    }
    /// What left, right and up bring.
    pub fn quick(&mut self) -> &mut Quick {
        unsafe { &mut *menu_quick(self.raw) }
    }
    /// The place where a press goes with this in the hand.
    #[must_use]
    pub fn quick_goes(&self, hand: Form, way: i32) -> Option<usize> {
        usize::try_from(unsafe { menu_quick_goes(self.raw, hand, way) }).ok()
    }
    pub fn quick_book(&mut self, weapon: Form) {
        unsafe { menu_quick_book(self.raw, weapon) }
    }
    pub fn quick_choose(&mut self, thing: Form) -> bool {
        unsafe { menu_quick_choose(self.raw, thing) != 0 }
    }
    pub fn quick_has(&mut self, thing: Form) -> bool {
        self.quick().aid == thing || self.quick().weapon.contains(&thing)
    }
    pub fn quick_right(&mut self) {
        unsafe { menu_quick_right(self.raw) }
    }
    /// Bags by chance for which the quick key takes something else than what the story's own reckoning says, and for how many there was something to take.
    pub fn cure_differs(&mut self, seed: u32, times: i32) -> (i32, i32) {
        let mut picked = 0;
        (unsafe { menu_cure_differs(self.raw, seed, times, &raw mut picked) }, picked)
    }
    pub fn use_item(&mut self, item: Form) -> bool {
        unsafe { menu_use(self.raw, item) != 0 }
    }
}
