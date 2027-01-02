//! The whole game (`runtime/play/play.h`) but for the console, played on the PC: by a list of errands (`bot.h`) or by given input.

use crate::Aligned;
use std::ffi::{c_char, c_int, c_void, CStr};
use std::ptr::null;
use story::Form;

#[repr(C)]
pub(crate) struct Raw {
    _private: [u8; 0],
}
/// As in `shim_play.cpp`. `refused`: why there may be no rest now (`Told`, 0: there may), waiting and sleeping.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rest {
    pub hour: f32,
    pub days: f32,
    pub sleeps: i32,
    pub goes: i32,
    pub asked: i32,
    pub left: i32,
    pub refused: [i32; 2],
}
extern "C" {
    fn playing_check(story: *const c_void, size: u32) -> *const c_char;
    fn playing_check_room(room: *const c_void, size: u32) -> *const c_char;
    fn playing_before(p: *const Raw, out: *mut [f32; 3], most: c_int, arms: *mut c_int, scale: *mut f32) -> c_int;
    fn playing_check_look(look: *const c_void, size: u32) -> *const c_char;
    fn playing_new(story: *const c_void, rooms: *const *const c_void, casts: *const *const c_void, files: c_int, looks: *const *const c_void, look_sizes: *const u32, looks_count: c_int, errands: *const c_void, count: c_int, size: u32) -> *mut Raw;
    fn playing_land(p: *mut Raw, file: *const c_void, room: c_int, slow: c_int);
    fn playing_free(p: *mut Raw);
    fn playing_pictures(p: *mut Raw, bytes: *const u32);
    fn playing_gone(p: *mut Raw, ids: *const u32, count: u32, gone: *mut u8);
    fn playing_corner(p: *const Raw, i: u32, corner: *mut Corner) -> c_int;
    fn playing_keep(p: *mut Raw);
    fn playing_said_dead(p: *const Raw) -> c_int;
    fn playing_card_new(p: *mut Raw);
    fn playing_card_clear(p: *mut Raw, card: c_int);
    fn playing_card_raw(p: *const Raw) -> bool;
    fn playing_title_saves_step(p: *mut Raw, choice: c_int, pick: c_int, ask: c_int, pic_busy: bool) -> bool;
    fn playing_title_list_start(p: *mut Raw);
    fn playing_title_prefetch_finish(p: *mut Raw, was_list: bool);
    fn playing_keeper_works(p: *const Raw) -> bool;
    fn playing_menu_card(p: *const Raw) -> i32;
    fn playing_menu_listed(p: *const Raw) -> i32;
    fn playing_menu_card_set(p: *mut Raw, news: i32);
    fn playing_title_last_serial(p: *const Raw) -> u32;
    fn playing_title(p: *mut Raw);
    fn playing_again(p: *mut Raw);
    fn playing_card_file(p: *const Raw, card: c_int, file: c_int, at: *mut *const u8) -> c_int;
    fn playing_card_put(p: *mut Raw, card: c_int, file: c_int, from: *const u8, bytes: u32);
    fn playing_story_size(p: *const Raw) -> u32;
    fn playing_story_at(p: *const Raw) -> *const u8;
    fn playing_save(p: *const Raw, story: u32, to: *mut c_void) -> u32;
    fn playing_save_most(state: u32) -> u32;
    fn playing_save_good(from: *const c_void, bytes: u32, story: u32, state: u32) -> bool;
    fn playing_save_number(save: *mut c_void, serial: u32);
    fn playing_take(p: *mut Raw, from: *const c_void);
    fn playing_hurt(p: *mut Raw, amount: f32);
    fn playing_award(p: *mut Raw, experience: f32);
    fn playing_hurt_limb(p: *mut Raw, limb: c_int, points: f32);
    fn playing_own(p: *const Raw, placed: Form, which: c_int) -> f32;
    fn playing_dead(p: *const Raw) -> c_int;
    fn playing_square(p: *const Raw, placed: Form) -> Form;
    fn playing_place(p: *const Raw, placed: Form, at: *mut f32);
    fn playing_options(p: *mut Raw, three: *mut u8, set: c_int);
    fn playing_behind(p: *mut Raw);
    fn playing_step(p: *mut Raw, input: *const Input, font: *const c_void, seconds: f32) -> *const c_char;
    fn playing_state(p: *const Raw, s: *mut State);
    fn playing_stage(p: *const Raw, quest: Form) -> c_int;
    fn playing_plans(p: *mut Raw, who: Form);
    fn playing_order(p: *mut Raw, who: Form, package: Form);
    fn playing_thing(p: *const Raw, i: c_int, far: *mut f32) -> c_int;
    fn playing_thing_frame(p: *const Raw, i: c_int, out: *mut f32);
    fn playing_verb(p: *const Raw) -> *const c_char;
    fn playing_count(p: *const Raw, who: Form, item: Form) -> c_int;
    fn playing_worn(p: *const Raw, who: Form, item: Form) -> c_int;
    fn playing_player(story: *const c_void) -> Form;
    fn playing_rooms(story: *const c_void) -> c_int;
    fn playing_opened(p: *const Raw, placed: Form) -> c_int;
    fn playing_visible(p: *const Raw, placed: Form) -> c_int;
    fn playing_digest(p: *const Raw) -> u32;
    fn playing_whole(p: *const Raw, part: c_int, each: *mut u32, count: *mut u32) -> *const u8;
    fn playing_of(p: *const Raw, part: c_int, i: u32) -> u32;
    fn playing_id(p: *const Raw, f: Form) -> u32;
    fn playing_quest(p: *const Raw, i: c_int, what: *mut u32) -> c_int;
    fn playing_variables(p: *const Raw, owner: Form, to: *mut f32, most: c_int) -> c_int;
    fn playing_goal(p: *const Raw, i: u32, what: *mut u32) -> c_int;
    fn playing_inside(p: *const Raw, trigger: Form) -> c_int;
    fn playing_walker(p: *const Raw, who: Form, feet: *mut f32, yaw: *mut f32) -> c_int;
    fn playing_shoot(p: *mut Raw, item: Form, pellets: c_int);
    fn playing_there(p: *const Raw, placed: Form) -> bool;
    fn playing_happens(p: *const Raw, i: c_int, what: *mut u32) -> c_int;
    fn playing_heard(p: *const Raw, i: c_int, what: *mut u32);
    fn playing_fight(p: *const Raw, f: *mut Fight);
    fn playing_head(p: *mut Raw, from: *const f32, dir: *const f32, by: Form) -> c_int;
    fn playing_foe(p: *const Raw, who: Form, loaded: *mut c_int) -> c_int;
    fn playing_strike(p: *mut Raw, from: *const f32, dir: *const f32, reach: f32, by: Form, spare: f32, distance: *mut f32, form: *mut c_int) -> c_int;
    fn playing_line(p: *mut Raw, reach: f32, from: *mut f32, dir: *mut f32);
    fn playing_throw(p: *mut Raw, item: Form, by: Form, from: *const f32, dir: *const f32, speed: f32) -> c_int;
    fn playing_burst(p: *mut Raw, item: Form, by: Form, at: *const f32);
    fn playing_fly(p: *mut Raw, room: *const c_void, seconds: f32);
    fn playing_flying(p: *const Raw, i: c_int, out: *mut f32) -> c_int;
    fn playing_quick(p: *mut Raw) -> *mut crate::menus::Quick;
    fn playing_choose(p: *mut Raw, first: Form);
    fn playing_give(p: *mut Raw, item: Form, n: c_int);
    fn playing_carried(p: *const Raw, out: *mut f32);
    fn playing_notes(p: *const Raw) -> c_int;
    fn playing_note_told(p: *const Raw) -> c_int;
    fn playing_rest(p: *const Raw, out: *mut Rest);
    fn playing_clock(p: *mut Raw, hour: f32, days: f32);
    fn playing_controls(p: *mut Raw, held: c_int);
    fn playing_look_at(p: *mut Raw, placed: Form);
    fn playing_enemies(p: *mut Raw, who: Form);
    fn playing_peace(p: *mut Raw, who: Form);
    fn playing_wait(p: *mut Raw, who: Form, waits: c_int);
    fn playing_hud_rounds(p: *const Raw) -> c_int;
    fn playing_mate(p: *mut Raw, who: Form);
    fn playing_moves(p: *mut Raw, who: Form, feet: *const f32);
    fn playing_hold(p: *mut Raw, who: Form, feet: *const f32);
    fn playing_arrive(p: *mut Raw, place: Form, at: *const f32) -> c_int;
    fn playing_drop(p: *mut Raw, who: Form, feet: *const f32);
    fn playing_hold_yaw(p: *mut Raw, who: Form, feet: *const f32, yaw: f32);
    fn playing_go(p: *mut Raw, place: Form) -> c_int;
    fn playing_forget(p: *mut Raw);
    fn playing_blasts(p: *const Raw) -> u32;
    fn playing_put(p: *mut Raw, feet: *const f32);
    fn playing_deaths(p: *const Raw) -> u32;
    fn playing_beats(p: *const Raw, who: Form, how: *mut f32);
    fn playing_learned(p: *const Raw, what: i32) -> f32;
    fn playing_is(p: *const Raw, value: i32) -> f32;
    fn playing_mark(p: *const Raw, i: i32) -> c_int;
    fn playing_has(p: *const Raw, i: u32) -> u32;
    fn playing_name(p: *const Raw) -> *const c_char;
    fn playing_enemy(p: *const Raw, who: Form, health: *mut f32) -> c_int;
    fn playing_wound(p: *mut Raw, who: Form, amount: f32);
    fn playing_show(p: *mut Raw, who: Form, on: c_int);
    fn playing_kill(p: *mut Raw, who: Form);
    fn playing_value(p: *mut Raw, value: i32, to: f32);
    fn playing_hits(p: *mut Raw, who: Form, by: Form, item: Form);
    fn playing_spend(p: *mut Raw, points: f32);
    fn playing_perk(p: *mut Raw, perk: Form);
    fn playing_points(p: *const Raw, who: Form, out: *mut [f32; 4]) -> c_int;
    fn playing_skins(p: *const Raw, from: *const f32, dir: *const f32, by: Form) -> f32;
    fn playing_check_acts(acts: *const c_void, size: u32) -> *const c_char;
    fn playing_acts(p: *mut Raw, acts: *const c_void);
    fn playing_shown(p: *const Raw, who: Form, out: *mut [f32; 8]) -> c_int;
    fn playing_mouth(p: *mut Raw, loud: f32);
    fn playing_voice(p: *mut Raw, left: f32);
    fn playing_mirror(p: *const Raw, out: *mut f32) -> bool;
    fn playing_life(p: *const Raw, who: Form, out: *mut f32) -> bool;
    fn playing_blink(clock: u32, number: u32) -> f32;
    fn playing_standing(at: *const f32, turn: *const f32, axis: *mut f32);
    fn playing_scene_camera(p: *const Raw, out: *mut f32);
    fn playing_panel_top(p: *const Raw) -> c_int;
    fn playing_talker(p: *const Raw) -> c_int;
    fn playing_face(p: *const Raw, who: Form, out: *mut f32) -> c_int;
    fn playing_walkers(p: *const Raw, ids: *mut i32, geom: *mut f32, most: c_int) -> c_int;
    fn playing_held_check(p: *const Raw, who: Form, out: *mut f32) -> c_int;
    fn playing_sprites(p: *const Raw, out: *mut f32, most: c_int) -> c_int;
    fn playing_ray_room(p: *const Raw, from: *const f32, dir: *const f32, reach: f32, dist: *mut f32, normal: *mut f32) -> c_int;
    fn playing_thing_boxes(p: *const Raw, ids: *mut i32, boxes: *mut f32, most: c_int) -> c_int;
    fn playing_rest_probe(p: *mut Raw, who: Form, null_room: c_int, waits: c_int) -> f32;
    fn playing_hit_info(p: *const Raw, who: *mut i32, health: *mut f32, left: *mut f32, dead: *mut i32);
    fn playing_hud_bar(p: *const Raw, name_out: *mut u8, name_cap: u32, health: *mut f32, dead: *mut i32, tag: *mut u8, limb: *mut u8, fade: *mut f32, locked: *mut i32, cross_rays: *mut u32, battle_rays: *mut u32);
    fn playing_set_hit_tag(p: *mut Raw, tag: u8, limb: u8, left: f32);
    fn playing_limb_strike_as(p: *mut Raw, by: Form, victim: Form, limb: u8, harm: f32) -> i32;
    fn playing_aim_view(p: *mut Raw, yaw: f32, pitch: f32, armed: i32);
    fn playing_strike_as(p: *mut Raw, by: Form, victim: Form, weapon: Form);
    fn playing_shake(p: *const Raw, small: *mut u8, large: *mut u8, left: *mut f32);
    fn playing_load_shake(p: *const Raw, small: *mut u8, large: *mut u8);
    fn playing_shake_option(p: *mut Raw, set: c_int, val: c_int) -> c_int;
    fn playing_shake_fire(p: *mut Raw);
    fn playing_shake_hit(p: *mut Raw, fraction: f32);
    fn playing_shake_blast(p: *mut Raw, nearness: f32);
    fn playing_shake_event(p: *mut Raw, small: u8, large: u8, seconds: f32);
    fn playing_ended(p: *const Raw) -> c_int;
    fn playing_set_quest_flags(p: *mut Raw, quest: Form, flags: u8);
    fn playing_hints_option(p: *mut Raw, set: c_int, val: c_int) -> c_int;
    fn playing_hints_state(p: *const Raw, learned: *mut u8, shown: *mut u8, idle0: *mut f32);
    fn hints_table_new() -> *mut c_void;
    fn hints_table_free(ptr: *mut c_void);
    fn hints_table_set_flags(ptr: *mut c_void, enabled: c_int, lock_enabled: c_int, learned: u8);
    fn hints_table_step(ptr: *mut c_void, dt: f32, fighting: c_int, blocked: c_int, cond: u8, used: u8, done: u8) -> u8;
    fn hints_table_get(ptr: *const c_void, learned: *mut u8, counts: *mut u8, reminded: *mut u8, idle: *mut f32);
    fn hints_table_set_idle(ptr: *mut c_void, row: c_int, seconds: f32);
    fn playing_lock_option(p: *mut Raw, set: c_int, val: c_int) -> c_int;
    fn playing_day_night(p: *mut Raw, set: c_int, val: c_int) -> c_int;
    fn playing_haze(p: *mut Raw, set: c_int, val: c_int) -> c_int;
    fn playing_scene_haze(p: *const Raw, active: *mut c_int, color: *mut u8);
    fn playing_scene_haze_page(p: *mut Raw, font: *const c_void, page: c_int, active: *mut c_int, color: *mut u8);
    fn playing_fire_reach(p: *const Raw) -> f32;
    fn playing_haze_fraction(w: f32) -> f32;
    fn playing_day_night_now(p: *const Raw) -> c_int;
    fn playing_set_hour(p: *mut Raw, hour: f32);
    fn playing_day_scene(p: *const Raw, active: *mut c_int, land: *mut f32, sky: *mut f32, bg: *mut u8, band: *mut u8, fade_alpha: *mut f32, fade_phase: *mut u8);
    fn playing_set_land_flag(p: *mut Raw, on: c_int);
    fn playing_level(p: *mut Raw, set: c_int) -> c_int;
    fn playing_aids(p: *const Raw) -> c_int;
    fn playing_asks_level(p: *const Raw) -> c_int;
    fn playing_lock_state(p: *const Raw, who: *mut i32, slot: *mut i32, after_drop: *mut u8, vats_who: *mut i32, prefer: *mut i32);
    fn lock_table_new() -> *mut c_void;
    fn lock_table_free(ptr: *mut c_void);
    fn lock_table_update(ptr: *mut c_void, dt: f32, flags: u32, stick_x: f32, slots: *const LockSlotRaw, count: i32) -> i32;
    fn lock_table_get(ptr: *const c_void, who: *mut i32, slot: *mut i32, flags: *mut u8, after_drop: *mut u8, seen_stage: *mut u8, vats_who: *mut i32);
    fn playing_step_lock_only(p: *mut Raw, dt: f32, locks: *mut u32, flicks: *mut u32, stripped: *mut u32) -> *const c_char;
    fn playing_map_hud(p: *const Raw, has_pos: *mut c_int, px: *mut f32, py: *mut f32, has_goal: *mut c_int, gx: *mut f32, gy: *mut f32);
    fn playing_book_is_map(p: *const Raw) -> c_int;
    fn playing_ragdolls(p: *mut Raw, on: c_int);
    fn playing_ragdoll_strength(set: c_int, on: c_int) -> c_int;
    fn playing_ragdoll_state(p: *const Raw, who: Form, info: *mut c_int, pts: *mut f32) -> c_int;
    fn playing_ragdoll_legs(p: *const Raw, who: Form, out: *mut f32) -> c_int;
    fn playing_ragdoll_slot_probe(p: *const Raw, who: Form, bits: *mut c_int, metrics: *mut f32, pts: *mut f32, radii: *mut f32) -> c_int;
    fn playing_ragdoll_radii(out: *mut f32);
    fn playing_middle_clear(p: *const Raw, mid: *const f32, radius: f32) -> c_int;
    fn playing_corpse_offsets(p: *const Raw, who: Form, out: *mut f32) -> c_int;
    fn playing_ragdoll_drop_trial(p: *const Raw, middle: *const f32, in_pts: *const f32, in_vel: *const f32, bits: *mut c_int, metrics: *mut f32, out_pts: *mut f32);
    fn playing_drawn_points(p: *const Raw, who: Form, out: *mut [f32; 4]) -> c_int;
    fn playing_kill_push(p: *mut Raw, who: Form, at: *const f32, vel: *const f32);
    fn playing_sneak(p: *const Raw) -> c_int;
    fn playing_minds_sneak(p: *const Raw) -> c_int;
    fn playing_sneak_sync_hud(p: *mut Raw, low: c_int, hints: c_int);
    fn playing_sneak_probe(p: *mut Raw, who: Form, enemy: Form, knows: c_int, doing: c_int, wary: f32, wary_me: c_int, waits: c_int, sees: c_int, flags_or: c_int, flags_clear: c_int, hp: f32);
    fn playing_term_probe(p: *mut Raw, term: Form, verb_out: *mut c_char, verb_len: u32, useless_out: *mut c_int) -> c_int;
    fn playing_set_flags(p: *mut Raw, f: Form, flags: u16);
    fn playing_activate_term(p: *mut Raw, term: Form) -> c_int;
    fn playing_save_can(p: *const Raw) -> c_int;
    fn playing_menu_pending(p: *const Raw) -> c_int;
    fn playing_open_page(p: *mut Raw, page: c_int, of: Form);
    fn playing_push_death(p: *mut Raw, who: Form, at: *const f32, vel: *const f32);
    fn playing_step_no_show(p: *mut Raw, dt: f32);
    fn playing_gait(p: *mut Raw, set: c_int, val: c_int) -> i32;
    fn playing_pose(p: *const Raw, who: Form, out: *mut [f32; 8]) -> c_int;
    fn playing_find_bone(p: *const Raw, who: Form, role: c_int, name: c_int) -> c_int;
    fn playing_bone(p: *const Raw, who: Form, at: c_int, out: *mut f32) -> c_int;
    fn playing_box(p: *const Raw, who: Form, low: *mut f32, high: *mut f32) -> c_int;
    fn playing_seen_yaw(p: *const Raw, who: Form) -> f32;
    fn playing_gait_probe(p: *const Raw, who: Form, out: *mut f32, flags: *mut c_int);
    fn playing_air_pose(p: *const Raw, who: Form, out: *mut [f32; 8]) -> c_int;
    fn playing_role_bone(p: *const Raw, who: Form, role: u32, at: c_int, out: *mut f32) -> c_int;
    fn playing_aim_bone(p: *const Raw, who: Form, at: c_int, out: *mut f32) -> c_int;
    fn playing_gait_sizes(out: *mut u32);
    fn playing_body_probe(p: *const Raw, who: Form, out: *mut f32, flags: *mut i32) -> c_int;
    fn playing_person_probe(p: *const Raw, who: Form, out: *mut f32, info: *mut i32) -> c_int;
    fn playing_foe_probe(p: *const Raw, who: Form, out: *mut f32, info: *mut i32) -> c_int;
    fn playing_chance_state(p: *const Raw, out: *mut u32);
    fn playing_happening_at(p: *const Raw, i: c_int, what: *mut u32, at: *mut f32, normal: *mut f32);
    fn playing_fight_between(p: *mut Raw, who: Form, with: Form);
    fn playing_decision_probe(p: *const Raw, who: Form, out: *mut f32, digest: *mut u64) -> c_int;
    fn playing_role(p: *const Raw, who: Form) -> i32;
    fn playing_samples(reset: c_int) -> u32;
    fn playing_gait_bones(reset: c_int) -> u32;
    fn playing_bone_low(p: *const Raw, who: Form, bone: c_int, out: *mut f32) -> c_int;
    fn playing_room_load(p: *mut Raw, room: c_int, at: *const f32, yaw: f32);
    fn playing_kill_no_ground(p: *mut Raw, who: Form, dt: f32);
    fn playing_step_no_ground(p: *mut Raw, who: Form, seen_last: c_int, dt: f32);
    fn playing_corpse_slots(p: *const Raw, who: Form, out: *mut c_int);
    fn playing_shadows(p: *mut Raw, on: c_int);
    fn playing_shadows_read(p: *const Raw, max_out: c_int, at: *mut f32, radius: *mut f32, normal: *mut f32, alpha: *mut c_int) -> c_int;
    fn playing_shadows_probe_first(p: *mut Raw, lift_z: f32, sits: c_int, gone_mask: u32, bare: c_int, out_z: *mut f32, out_radius: *mut f32, out_alpha: *mut c_int) -> c_int;
    fn playing_pad(p: *mut Raw, on: c_int);
    fn playing_stick_shares(out: *mut f32, push: *const f32, dt: f32, count: c_int);
    fn playing_cursor(p: *const Raw, page: *mut i32, tab: *mut i32, at: *mut i32, aim_part: *mut f32);
    fn playing_walks(p: *const Raw, line: *mut i32) -> i32;
    fn playing_turn_to(p: *mut Raw, yaw: f32, pitch: f32);
    fn playing_not_pad(p: *mut Raw, on: c_int);
    fn playing_helped(p: *mut Raw, from_pad: c_int, reach: f32, to: *mut f32) -> c_int;
    fn playing_pace(p: *const Raw) -> f32;
}

/// The reading of the pad itself (`runtime/ee/pad.cpp`), as it tells the rest of the program. On the PC the console's library of the pad
/// is a fake: it says the sticks are where it was told, that what it was told is held, and the clock is where it was told.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PadReading {
    pub connected: bool,
    /// The right stick, as the game gets it: -1 to 1, right and up are positive.
    pub look: [f32; 2],
    /// The left stick, as the game gets it: -1 to 1, right and up are positive.
    pub walk: [f32; 2],
    /// Buttons as `BUTTON_*`: what is held, and what went down in this reading.
    pub held: u16,
    pub pressed: u16,
    /// 37.1: the right stick as it is pushed, as the game read it before the look began slowly (`Input::push_x`, `Input::push_y`): -1 to 1,
    /// right and up are positive.
    pub push: [f32; 2],
}

/// `runtime/ee/pad.cpp` on the PC, over a fake of the console's library of the pad.
pub mod the_pad {
    use super::{c_int, PadReading};
    extern "C" {
        fn playing_pad_fake_open(on: c_int);
        fn playing_pad_fake(lost: c_int, buttons: u32, lh: c_int, lv: c_int, rh: c_int, rv: c_int, cycles: u32);
        fn playing_pad_fake_read() -> PadReading;
    }
    /// The clock of the console: as many millions of cycles in a second (`EE_MHZ` of `runtime/ee/system.h`).
    const MHZ: f32 = 294.0;
    /// What the pad will say from now. By default a pad is there, with both sticks at rest and nothing held.
    #[derive(Clone, Copy, Debug, PartialEq)]
    pub struct Told {
        /// 0: the pad is there; 1: it is gone; 2: it is a pad without sticks.
        pub lost: u8,
        /// What is held, as the library of the pad numbers its buttons: here those are the numbers of `BUTTON_*`.
        pub held: u16,
        /// The left stick and the right, each as two bytes: 128 is the middle, 255 is right or down.
        pub left: [u8; 2],
        pub right: [u8; 2],
    }
    impl Default for Told {
        fn default() -> Self {
            Self { lost: 0, held: 0, left: [128; 2], right: [128; 2] }
        }
    }
    impl Told {
        /// The clock of the console after `seconds` from zero.
        #[must_use]
        pub fn cycles(seconds: f32) -> u32 {
            (seconds * MHZ * 1.0e6) as u32
        }
    }
    /// As `pad_open`: whether a pad is there at all.
    pub fn open(there: bool) {
        unsafe { playing_pad_fake_open(c_int::from(there)) };
    }
    /// One reading of the pad (`pad_read`) when the clock of the console stands at `cycles`.
    pub fn read(told: &Told, cycles: u32) -> PadReading {
        unsafe {
            playing_pad_fake(c_int::from(told.lost), u32::from(told.held), c_int::from(told.left[0]), c_int::from(told.left[1]), c_int::from(told.right[0]), c_int::from(told.right[1]), cycles);
            playing_pad_fake_read()
        }
    }
    /// The pad and what it remembers are one for all tests, and tests run at the same time: who reads the pad holds this until done.
    pub fn alone() -> std::sync::MutexGuard<'static, ()> {
        static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
        ONE.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// As in `runtime/play/input.h`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Input {
    pub walk: [f32; 2],
    pub look: [f32; 2],
    pub held: u16,
    pub pressed: u16,
}
pub const CROSS: u16 = 1;
pub const SELECT: u16 = 32768;
pub const TRIANGLE: u16 = 8;
pub const CIRCLE: u16 = 2;
pub const SQUARE: u16 = 4;
pub const UP: u16 = 16;
pub const LEFT: u16 = 64;
pub const RIGHT: u16 = 128;
pub const DOWN: u16 = 32;
pub const L1: u16 = 256;
pub const L2: u16 = 1024;
pub const START: u16 = 16384;
pub const L3: u16 = 4096;
pub const R1: u16 = 512;
pub const R2: u16 = 2048;
pub const R3: u16 = 8192;

/// 37.1: one axis of the right stick from rest, the `i`-th picture of `dt` seconds with `push[i]` (-1 to 1, as the pad reads it): the
/// share of the speed of turning that it gave in each picture. It calls `stick_look` (`runtime/core/stick.h`) itself.
#[must_use]
pub fn stick_shares(push: &[f32], dt: f32) -> Vec<f32> {
    let mut out = vec![0.0; push.len()];
    unsafe { playing_stick_shares(out.as_mut_ptr(), push.as_ptr(), dt, push.len() as c_int) };
    out
}
/// What `stick_shares` gave over all its pictures, added without loss.
#[must_use]
pub fn stick_way(push: &[f32], dt: f32) -> f64 {
    stick_shares(push, dt).iter().map(|s| f64::from(*s)).sum()
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct State {
    pub feet: [f32; 3],
    pub yaw: f32,
    pub pitch: f32,
    pub room: i32,
    pub place: i32,
    pub aim: i32,
    pub page: i32,
    pub loads: i32,
    pub people: i32,
    pub missing: i32,
    pub helped: i32,
    pub lost: i32,
    pub faults: i32,
    pub errand: i32,
    pub failed: i32,
    pub seat: i32,
    pub things: i32,
    pub actors: i32,
    pub quads: i32,
    pub heard: i32,
    pub solids: i32,
    pub triggers: i32,
    pub hour: i32,
    /// Of the door that is open widest: 0 to 1.
    pub open: f32,
    pub eye: [f32; 3],
    /// Yaw, pitch and roll of what is seen.
    pub look: [f32; 3],
    /// The eyes are moved by the story.
    pub led: i32,
    /// The picture is seen from behind the player, from so far behind the head.
    pub behind: i32,
    pub far: f32,
    pub head: [f32; 3],
    /// What the player's own body does (`AnimationRole`), -1 without one, and where it is turned.
    pub role: i32,
    pub body_yaw: f32,
    /// Outdoors in pieces: exchanged; pictures in which the right one was not there in time; steps taken back; people who wait for ground.
    pub exchanges: i32,
    pub late: i32,
    pub kept: i32,
    pub waiting: i32,
    /// `Ways::number`.
    pub map: i32,
    /// The player of code waits for a way, or loads a weapon: a save has neither, so who saves and goes on from there all the time comes to the end of neither.
    pub waits: i32,
}

/// What making a character comes to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    pub attributes: Vec<i32>,
    pub skills: Vec<i32>,
    pub marks: Vec<i32>,
    pub perks: Vec<u32>,
}

/// A corner of the room's picture as it is sent to be drawn.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Corner {
    pub position: [f32; 3],
    pub uv: [f32; 2],
    pub color: [u8; 4],
}

/// The player's side of the fight, and how many others fight.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Fight {
    pub weapon: i32,
    pub loaded: i32,
    pub spare: i32,
    pub out: i32,
    pub shots: i32,
    pub hits: i32,
    pub rays: i32,
    pub foes: i32,
    pub met: i32,
    pub sparks: i32,
    pub held: i32,
    pub health: f32,
    pub most: f32,
    /// Hits from hiding.
    pub hidden: i32,
    /// `Hud::known`, and whether the player crouches.
    pub known: i32,
    pub low: i32,
    /// How far the guard is up, whether a blow is on its way or swings back, and how many hits the player has taken.
    pub guard: f32,
    pub strikes: i32,
    pub borne: i32,
    /// 37.4: of the player's shots, those whose middle the little help without the lock moved.
    pub helped: i32,
}

/// Files that were found right.
pub struct Files {
    story: Aligned,
    rooms: Vec<Aligned>,
    casts: Vec<Option<Aligned>>,
    land: Option<Aligned>,
    acts: Option<Aligned>,
    /// Pictures that it takes to read a piece of the land.
    pub slow: i32,
    looks: Vec<Aligned>,
    look_sizes: Vec<u32>,
    /// Of each room.
    bytes: Vec<u32>,
}
/// Returns the bare (`id = 0`) `ACTR` slice from a `WARD` v1 container (`format/actor.md`), or `bytes` unchanged for plain `ACTR` v3.
fn bare_look(bytes: &[u8]) -> Result<&[u8], String> {
    const SECTOR: usize = 2048;
    const HEADER: usize = 16;
    const ENTRY: usize = 12;
    const MAX_ENTRIES: usize = (SECTOR - HEADER) / ENTRY;
    if bytes.len() < HEADER || &bytes[..4] != b"WARD" {
        return if bytes.len() >= 96 && &bytes[..4] == b"ACTR" { Ok(bytes) } else { Err("ward: not WARD or ACTR".into()) };
    }
    let version = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
    let count = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
    let reserved = u32::from_le_bytes(bytes[12..16].try_into().unwrap());
    if version != 1 || reserved != 0 || count == 0 || count > MAX_ENTRIES || bytes.len() < SECTOR {
        return Err("ward: bad container header".into());
    }
    let total_sectors = bytes.len().div_ceil(SECTOR) as u64;
    let mut seen = std::collections::BTreeSet::new();
    let mut ranges: Vec<(u64, u64)> = Vec::with_capacity(count);
    let mut picked = None;
    for i in 0..count {
        let off = HEADER + i * ENTRY;
        let id = u32::from_le_bytes(bytes[off..off + 4].try_into().unwrap());
        let sector = u32::from_le_bytes(bytes[off + 4..off + 8].try_into().unwrap());
        let len = u32::from_le_bytes(bytes[off + 8..off + 12].try_into().unwrap());
        if !seen.insert(id) {
            return Err("ward: duplicate id".into());
        }
        let start = u64::from(sector);
        let sectors = u64::from(len).div_ceil(SECTOR as u64);
        let end_sector = start.checked_add(sectors).ok_or("ward: offset overflow")?;
        if len < 96 || start == 0 || end_sector > total_sectors {
            return Err("ward: entry out of range".into());
        }
        let byte_start = usize::try_from(start.checked_mul(SECTOR as u64).ok_or("ward: offset overflow")?).map_err(|_| "ward: offset overflow")?;
        let byte_end = byte_start.checked_add(len as usize).ok_or("ward: size overflow")?;
        if byte_end > bytes.len() || &bytes[byte_start..byte_start + 4] != b"ACTR" {
            return Err("ward: entry is not a valid ACTR slice".into());
        }
        ranges.push((start, end_sector));
        if id == 0 {
            picked = Some(&bytes[byte_start..byte_end]);
        }
    }
    ranges.sort_unstable();
    if ranges.windows(2).any(|w| w[0].1 > w[1].0) {
        return Err("ward: overlapping entries".into());
    }
    picked.ok_or_else(|| "ward: missing bare entry".into())
}

impl Files {
    /// `rooms` and `casts` in the order of their numbers.
    /// `looks`: the player's bodies, `MEnn.DAT` (plain `ACTR` v3 or `WARD` v1 container).
    pub fn new(story: &[u8], rooms: &[Vec<u8>], casts: &[Option<Vec<u8>>], looks: &[Vec<u8>]) -> Result<Files, String> {
        let said = |wrong: *const c_char| if wrong.is_null() { Ok(()) } else { Err(unsafe { CStr::from_ptr(wrong) }.to_string_lossy().into_owned()) };
        let looks: Vec<Aligned> = looks.iter().map(|l| bare_look(l).map(Aligned::new)).collect::<Result<_, _>>()?;
        let look_sizes = looks.iter().map(|l| l.size as u32).collect();
        let f = Files { look_sizes, story: Aligned::new(story), rooms: rooms.iter().map(|r| Aligned::new(r)).collect(), casts: casts.iter().map(|c| c.as_ref().map(|c| Aligned::new(c))).collect(), looks, land: None, acts: None, slow: 0, bytes: rooms.iter().map(|r| r.len() as u32).collect() };
        // SAFETY: the engine is told the files' true sizes.
        said(unsafe { playing_check(f.story.at(), f.story.size as u32) })?;
        for r in &f.rooms {
            said(unsafe { playing_check_room(r.at(), r.size as u32) })?;
        }
        for l in &f.looks {
            said(unsafe { playing_check_look(l.at(), l.size as u32) })?;
        }
        for c in f.casts.iter().flatten() {
            crate::check_cast(c)?;
        }
        if f.rooms.len() == f.casts.len() { Ok(f) } else { Err("a cast for every room".into()) }
    }
    /// What people do with their hands while they talk: `format/acts.md`.
    pub fn with_acts(mut self, acts: &[u8]) -> Result<Files, String> {
        let acts = Aligned::new(acts);
        let wrong = unsafe { playing_check_acts(acts.at(), acts.size as u32) };
        if !wrong.is_null() {
            return Err(unsafe { CStr::from_ptr(wrong) }.to_string_lossy().into_owned());
        }
        self.acts = Some(acts);
        Ok(self)
    }
    /// The form of the player.
    #[must_use]
    pub fn player(&self) -> Form {
        unsafe { playing_player(self.story.at()) }
    }

    /// With the land.
    #[must_use]
    pub fn rooms(&self) -> usize {
        self.casts.len()
    }

    /// Outdoors, the place after the rooms, is this file of land (format/land.md), with its cast. Here the pieces are unpacked once, for all time.
    pub fn with_land(mut self, land: &[u8], cast: Option<&[u8]>) -> Result<Files, String> {
        crate::check_land(&Aligned::new(land))?;
        let (land, cast) = (Aligned::new(&pack::plain_land(land)?), cast.map(Aligned::new));
        cast.iter().try_for_each(crate::check_cast)?;
        self.casts.push(cast);
        // SAFETY: a checked file.
        let known = unsafe { playing_rooms(self.story.at()) } as usize;
        if known != self.casts.len() {
            return Err(format!("the story knows {known} rooms with the land, and here are {}: is one left of an earlier disc?", self.casts.len()));
        }
        self.land = Some(land);
        Ok(self)
    }
}

/// Sizes in bytes of Walker, People, Game, Behind (law 36.6).
#[must_use]
pub fn gait_sizes() -> [u32; 4] {
    let mut out = [0; 4];
    unsafe { playing_gait_sizes(out.as_mut_ptr()) };
    out
}
/// How far the eyes of the person with this number are shut, so many milliseconds after the start.
#[must_use]
pub fn blink(clock: u32, number: u32) -> f32 {
    unsafe { playing_blink(clock, number) }
}

/// A list of errands as bytes: what, whose number, a number.
#[must_use]
pub fn errands(list: &[(u32, u32, i32)]) -> Vec<u8> {
    list.iter().flat_map(|e| [e.0.to_le_bytes(), e.1.to_le_bytes(), e.2.to_le_bytes()].concat()).collect()
}

/// The same from text, a line for each: `go`, `use`, `answer`, `put`, `hit`, `kill` or `pick` and a number of the files in hexadecimal, `stage` and `goal` with one and
/// the number of the stage or goal, `wait` with tenths of a second, `buy` and `sell` with one and how many, `sneak` with 1 or 0, `bear` with one and how many blows, below 0 behind the guard, `throw` and a number, `learn` and a perk, `hurry` with 1 or 0,
/// `skill` with 0 to 12 for a row of the page of skills, `save` and `load`, `wear` with a thing and, after it, the word `off`: taken off. From `#` on it is a remark. After `hit` and `kill`
/// the word `hand`: with a blow.
pub fn read_errands(text: &str) -> Result<Vec<u8>, String> {
    let line = |l: &str| -> Result<Option<(u32, u32, i32)>, String> {
        let words: Vec<&str> = l.split('#').next().unwrap_or("").split_whitespace().collect();
        let id = |w: &str| u32::from_str_radix(w, 16).map_err(|e| format!("{l}: {e}"));
        let number = |w: &str| w.parse::<i32>().map_err(|e| format!("{l}: {e}"));
        Ok(Some(match words[..] {
            [] => return Ok(None),
            ["go", i] => (0, id(i)?, 0),
            ["use", i] => (1, id(i)?, 0),
            ["answer", i] => (2, id(i)?, 0),
            ["stage", i, n] => (3, id(i)?, number(n)?),
            ["wait", n] => (4, 0, number(n)?),
            ["goal", i, n] => (5, id(i)?, number(n)?),
            ["put", i] => (6, id(i)?, 0),
            ["hit", i] => (7, id(i)?, 0),
            ["hit", i, "hand"] => (7, id(i)?, 1),
            ["kill", i] => (8, id(i)?, 0),
            ["kill", i, "hand"] => (8, id(i)?, 1),
            ["take", i] => (11, id(i)?, 0),
            ["buy", i, n] => (12, id(i)?, number(n)?),
            ["sell", i, n] => (13, id(i)?, number(n)?),
            ["pick", i] => (14, id(i)?, 0),
            ["sneak", n] => (15, 0, number(n)?),
            ["bear", i, n] => (16, id(i)?, number(n)?),
            ["throw", i] => (17, id(i)?, 0),
            ["learn", i] => (18, id(i)?, 0),
            ["hurry", n] => (19, 0, number(n)?),
            ["skill", n] => (20, 0, number(n)?),
            ["aim", n] => (21, 0, number(n)?),
            ["wear", i] => (22, id(i)?, 0),
            ["wear", i, "off"] => (22, id(i)?, 1),
            ["save"] => (9, 0, 0),
            ["save", "new"] => (9, 0, 1), // a card that is not formatted is
            ["load"] => (10, 0, 0),
            _ => return Err(format!("not an errand: {l}")),
        }))
    };
    Ok(errands(&text.lines().filter_map(|l| line(l).transpose()).collect::<Result<Vec<_>, _>>()?))
}

pub struct Playing<'a> {
    pub(crate) raw: *mut Raw,
    _files: &'a Files,
    _tables: [Vec<*const c_void>; 3],
    _errands: Aligned,
    font: Option<&'a Aligned>,
}
impl Drop for Playing<'_> {
    fn drop(&mut self) {
        // SAFETY: made by playing_new.
        unsafe { playing_free(self.raw) }
    }
}
// All calls below: `raw` is from playing_new and the files live as long as `self`.
impl<'a> Playing<'a> {
    /// `font`: also works out what would be drawn.
    #[must_use]
    pub fn new(files: &'a Files, list: &[u8], font: Option<&'a Aligned>) -> Playing<'a> {
        let tables = [files.rooms.iter().map(Aligned::at).collect::<Vec<_>>(), files.casts.iter().map(|c| c.as_ref().map_or(null(), Aligned::at)).collect(), files.looks.iter().map(Aligned::at).collect()];
        let list_there = Aligned::new(list);
        // SAFETY: checked files, and tables as long as is said.
        let raw = unsafe { playing_new(files.story.at(), tables[0].as_ptr(), tables[1].as_ptr(), files.rooms.len() as c_int, tables[2].as_ptr(), files.look_sizes.as_ptr(), files.looks.len() as c_int, list_there.at(), (list.len() / 12) as c_int, files.story.size as u32) };
        if let Some(acts) = &files.acts {
            unsafe { playing_acts(raw, acts.at()) };
        }
        if let Some(land) = &files.land {
            // SAFETY: a checked file.
            unsafe { playing_land(raw, land.at(), files.rooms.len() as c_int, files.slow) };
        }
        Playing { raw, _files: files, _tables: tables, _errands: list_there, font }
    }
    /// From the next room on this game has rooms of its own, out of whose pictures things are taken (`play_loose`).
    pub fn with_pictures(&mut self) {
        unsafe { playing_pictures(self.raw, self._files.bytes.as_ptr()) };
    }
    /// Of the things of a table of the new land, by its own numbers for them: which are not drawn. `was`: what the table said of each before.
    pub fn gone_from_the_new_land(&mut self, ids: &[u32], was: bool) -> Vec<bool> {
        let mut gone = vec![u8::from(was); ids.len()];
        // SAFETY: as many as is said.
        unsafe { playing_gone(self.raw, ids.as_ptr(), ids.len() as u32, gone.as_mut_ptr()) };
        gone.into_iter().map(|g| g != 0).collect()
    }
    /// All corners of the room or piece that is drawn, in its order: what VU1 and the cutter get. Only `with_pictures`.
    #[must_use]
    pub fn corners(&self) -> Vec<Corner> {
        let mut corner = Corner::default();
        // SAFETY: see above.
        (0..).map_while(|i| (unsafe { playing_corner(self.raw, i, &mut corner) } != 0).then_some(corner)).collect()
    }
    /// The player of code plays seen from behind.
    pub fn from_behind(&mut self) {
        unsafe { playing_behind(self.raw) };
    }
    /// What the last picture has before the eyes: the triangles of the arms and those of the weapon, on the screen from its middle (right and up, in
    /// dots) and how far ahead.
    #[must_use]
    pub fn before(&self) -> [Vec<[[f32; 3]; 3]>; 2] {
        let mut out = vec![[0.0f32; 3]; 60_000];
        let (mut arms, mut scale) = (0, [0.0f32; 2]);
        let n = unsafe { playing_before(self.raw, out.as_mut_ptr(), out.len() as c_int, &mut arms, scale.as_mut_ptr()) };
        let seen = |c: &[[f32; 3]]| c.as_chunks::<3>().0.iter().map(|t| t.map(|p| [-p[1] / p[0] * scale[0], p[2] / p[0] * scale[1], p[0]])).collect();
        [seen(&out[..arms as usize]), seen(&out[arms as usize..n as usize])]
    }
    /// The turn (x y z w) and the place of each bone of somebody as the last picture shows them.
    #[must_use]
    pub fn shown(&self, who: Form) -> Vec<[f32; 8]> {
        let mut out = vec![[0.0; 8]; 40];
        let bones = unsafe { playing_shown(self.raw, who, out.as_mut_ptr()) };
        out.truncate(bones as usize);
        out
    }
    /// Laws 36.1-36.6: read or override the one switch in `runtime/core/gait.h` (tests only).
    pub fn gait(&mut self, set: Option<bool>) -> bool {
        unsafe { playing_gait(self.raw, i32::from(set.is_some()), i32::from(set.unwrap_or(false))) != 0 }
    }
    /// Raw pose of somebody, or of the player's own behind body. Each bone is turn x y z w and place x y z w.
    #[must_use]
    pub fn pose(&self, who: Form) -> Vec<[f32; 8]> {
        let mut out = vec![[0.0; 8]; 40];
        let bones = unsafe { playing_pose(self.raw, who, out.as_mut_ptr()) };
        out.truncate(bones as usize);
        out
    }
    /// The first bone with `role` and `name` (0 leaves that unasked); -1: none.
    #[must_use]
    pub fn find_bone(&self, who: Form, role: i32, name: i32) -> i32 {
        unsafe { playing_find_bone(self.raw, who, role, name) }
    }
    /// World matrix of one bone, columns x, y, z, origin as 16 floats.
    #[must_use]
    pub fn bone(&self, who: Form, at: i32) -> Option<[f32; 16]> {
        let mut out = [0.0; 16];
        unsafe { playing_bone(self.raw, who, at, out.as_mut_ptr()) != 0 }.then_some(out)
    }
    /// Box in which the body is kept for the picture, in its own space.
    #[must_use]
    pub fn body_box(&self, who: Form) -> Option<([f32; 3], [f32; 3])> {
        let (mut low, mut high) = ([0.0; 3], [0.0; 3]);
        unsafe { playing_box(self.raw, who, low.as_mut_ptr(), high.as_mut_ptr()) != 0 }.then_some((low, high))
    }
    #[must_use]
    pub fn seen_yaw(&self, who: Form) -> f32 {
        unsafe { playing_seen_yaw(self.raw, who) }
    }
    /// The animation role of somebody, or the player's behind body; -1: not there.
    #[must_use]
    pub fn role(&self, who: Form) -> i32 {
        unsafe { playing_role(self.raw, who) }
    }
    /// Animation samples taken since the last reset, or reset and return the old count (law 36.6).
    pub fn samples(&mut self, reset: bool) -> u32 {
        unsafe { playing_samples(i32::from(reset)) }
    }
    /// Poses with bones worked out in the air search since the last reset, or reset and return the old count (law 36.7).
    pub fn gait_bones(&mut self, reset: bool) -> u32 {
        unsafe { playing_gait_bones(i32::from(reset)) }
    }
    /// The lowest world point among the skin of one bone (a foot's sole), if it has any.
    #[must_use]
    pub fn bone_low(&self, who: Form, bone: i32) -> Option<[f32; 3]> {
        let mut out = [0.0f32; 3];
        unsafe { playing_bone_low(self.raw, who, bone, out.as_mut_ptr()) != 0 }.then_some(out)
    }
    /// Laws 36.1-36.6 probe: mix, hip, way, view, gait_time, air, air_time, time, mix of animations; flags.
    #[must_use]
    pub fn gait_probe(&self, who: Form) -> ([f32; 9], i32) {
        let (mut out, mut flags) = ([0.0; 9], 0);
        unsafe { playing_gait_probe(self.raw, who, out.as_mut_ptr(), &mut flags) };
        (out, flags)
    }
    /// Read-only decision probes for law 36.1: body fields of the player or a walker.
    #[must_use]
    pub fn body_probe(&self, who: Form) -> Option<([f32; 11], [i32; 5])> {
        let mut out = [0.0f32; 11];
        let mut flags = [0i32; 5];
        (unsafe { playing_body_probe(self.raw, who, out.as_mut_ptr(), flags.as_mut_ptr()) } != 0).then_some((out, flags))
    }
    /// Read-only decision probe: story health, limbs, enemy, flags and package of one placed thing.
    #[must_use]
    pub fn person_probe(&self, who: Form) -> Option<([f32; 7], [i32; 11])> {
        let mut out = [0.0f32; 7];
        let mut info = [0i32; 11];
        (unsafe { playing_person_probe(self.raw, who, out.as_mut_ptr(), info.as_mut_ptr()) } != 0).then_some((out, info))
    }
    /// Read-only decision probe: every field of Foe of a walker.
    #[must_use]
    pub fn foe_probe(&self, who: Form) -> Option<([f32; 74], [i32; 18])> {
        let mut out = [0.0f32; 74];
        let mut info = [0i32; 18];
        (unsafe { playing_foe_probe(self.raw, who, out.as_mut_ptr(), info.as_mut_ptr()) } != 0).then_some((out, info))
    }
    /// Read-only decision probe: story dice, battle, noisy and sever chance states.
    #[must_use]
    pub fn chance_state(&self) -> [u32; 4] {
        let mut out = [0u32; 4];
        unsafe { playing_chance_state(self.raw, out.as_mut_ptr()) };
        out
    }
    /// Read-only decision probe: cue, what, on, mine and where/normal of happening i.
    #[must_use]
    pub fn happening_at(&self, i: i32) -> ([u32; 4], [f32; 3], [f32; 3]) {
        let (mut what, mut at, mut normal) = ([0u32; 4], [0.0f32; 3], [0.0f32; 3]);
        unsafe { playing_happening_at(self.raw, i, what.as_mut_ptr(), at.as_mut_ptr(), normal.as_mut_ptr()) };
        (what, at, normal)
    }
    /// Test-only setup: one walker fights another.
    pub fn fight_between(&mut self, who: Form, with: Form) {
        unsafe { playing_fight_between(self.raw, who, with) }
    }
    /// Read-only decision probe: seen feet and turn, face, box and a digest of the bones that a shot meets.
    #[must_use]
    pub fn decision_probe(&self, who: Form) -> Option<([f32; 14], [u64; 3])> {
        let mut out = [0.0f32; 14];
        let mut digest = [0u64; 3];
        (unsafe { playing_decision_probe(self.raw, who, out.as_mut_ptr(), digest.as_mut_ptr()) } != 0).then_some((out, digest))
    }
    /// RUN pose at the cached moment with the feet farthest apart.
    #[must_use]
    pub fn air_pose(&self, who: Form) -> Vec<[f32; 8]> {
        let mut out = vec![[0.0; 8]; 40];
        let n = unsafe { playing_air_pose(self.raw, who, out.as_mut_ptr()) };
        out.truncate(n as usize);
        out
    }
    /// The same bone from the movement with this role, if the body has one, at the walker's time, seen feet and yaw.
    #[must_use]
    pub fn role_bone(&self, who: Form, role: u32, at: i32) -> Option<[f32; 16]> {
        let mut out = [0.0; 16];
        unsafe { playing_role_bone(self.raw, who, role, at, out.as_mut_ptr()) != 0 }.then_some(out)
    }
    /// The same bone from AIM at the walker's time, at the walker's seen feet and yaw.
    #[must_use]
    pub fn aim_bone(&self, who: Form, at: i32) -> Option<[f32; 16]> {
        let mut out = [0.0; 16];
        unsafe { playing_aim_bone(self.raw, who, at, out.as_mut_ptr()) != 0 }.then_some(out)
    }
    /// The player's own body as the last picture shows it: feet x y and head x y on the screen from its middle, 1 when it
    /// faces who looks, and which body it is. None: it is not in the picture.
    #[must_use]
    pub fn mirror(&self) -> Option<[f32; 6]> {
        let mut out = [0.0; 6];
        unsafe { playing_mirror(self.raw, out.as_mut_ptr()) }.then_some(out)
    }
    /// How loud the line is that is spoken now.
    pub fn mouth(&mut self, loud: f32) {
        unsafe { playing_mouth(self.raw, loud) };
    }
    /// What the console tells before a step: how many seconds of the recording that the story asked for are still to be heard;
    /// 0: none. As `runtime/ee/game.cpp` has it.
    pub fn voice(&mut self, left: f32) {
        unsafe { playing_voice(self.raw, left) };
    }
    /// What the last picture shows of somebody: how far mouth and eyes are open and shut, and how far the head is
    /// turned, to the left and up; which act somebody does, and how much of the body it has.
    #[must_use]
    pub fn life(&self, who: Form) -> Option<[f32; 6]> {
        let mut out = [0.0; 6];
        unsafe { playing_life(self.raw, who, out.as_mut_ptr()) }.then_some(out)
    }
    /// One picture. Without input, the list of errands goes on.
    pub fn step(&mut self, input: Option<&Input>, seconds: f32) -> Result<State, String> {
        // SAFETY: see above.
        let wrong = unsafe { playing_step(self.raw, input.map_or(null(), std::ptr::from_ref), self.font.map_or(null(), Aligned::at), seconds) };
        if wrong.is_null() { Ok(self.state()) } else { Err(unsafe { CStr::from_ptr(wrong) }.to_string_lossy().into_owned()) }
    }
    #[must_use]
    pub fn state(&self) -> State {
        let mut s = State::default();
        unsafe { playing_state(self.raw, &mut s) };
        s
    }
    /// Sends somebody, as a script does with AddScriptPackage.
    pub fn order(&mut self, who: Form, package: Form) {
        unsafe { playing_order(self.raw, who, package) }
    }
    /// Has somebody choose a plan now, as a script can: by themselves only those near the player do.
    pub fn plans(&mut self, who: Form) {
        unsafe { playing_plans(self.raw, who) }
    }
    #[must_use]
    pub fn stage(&self, quest: Form) -> i32 {
        unsafe { playing_stage(self.raw, quest) }
    }
    #[must_use]
    /// What is offered for what the player looks at.
    pub fn verb(&self) -> Option<&str> {
        let v = unsafe { playing_verb(self.raw) };
        (!v.is_null()).then(|| unsafe { std::ffi::CStr::from_ptr(v) }.to_str().unwrap())
    }
    pub fn count(&self, who: Form, item: Form) -> i32 {
        unsafe { playing_count(self.raw, who, item) }
    }
    /// Whether somebody wears a thing of this kind now.
    pub fn worn(&self, who: Form, item: Form) -> bool {
        unsafe { playing_worn(self.raw, who, item) != 0 }
    }
    #[must_use]
    pub fn visible(&self, placed: Form) -> bool {
        unsafe { playing_visible(self.raw, placed) != 0 }
    }
    /// Whether a door stands open.
    #[must_use]
    pub fn opened(&self, placed: Form) -> bool {
        unsafe { playing_opened(self.raw, placed) != 0 }
    }
    #[must_use]
    pub fn fight(&self) -> Fight {
        let mut f = Fight::default();
        unsafe { playing_fight(self.raw, &mut f) };
        f
    }
    /// What a shot along a line meets: 0 nothing, 1 the room, 2 a thing, 3 somebody; how far away, and its form.
    pub fn strike(&mut self, from: [f32; 3], dir: [f32; 3], reach: f32, by: Form, spare: f32) -> (i32, f32, i32) {
        let (mut distance, mut form) = (0.0, 0);
        let what = unsafe { playing_strike(self.raw, from.as_ptr(), dir.as_ptr(), reach, by, spare, &mut distance, &mut form) };
        (what, distance, form)
    }
    /// Whether such a shot meets a head.
    pub fn head(&mut self, from: [f32; 3], dir: [f32; 3], by: Form) -> bool {
        unsafe { playing_head(self.raw, from.as_ptr(), dir.as_ptr(), by) != 0 }
    }
    /// What somebody does in a fight (0 nothing, 1 strikes, 2 shoots, 3 searches, 4 flees, 5 is wary), and the rounds in their weapon.
    pub fn foe(&self, who: Form) -> (i32, i32) {
        let mut loaded = 0;
        let doing = unsafe { playing_foe(self.raw, who, &mut loaded) };
        (doing, loaded)
    }
    /// One shot of so many pellets into the ground.
    pub fn shoot(&mut self, weapon: Form, pellets: i32) {
        unsafe { playing_shoot(self.raw, weapon, pellets) };
    }
    /// How far along a line the skin of anybody but `by` is, found by a slow and simple way.
    #[must_use]
    pub fn skins(&self, from: [f32; 3], dir: [f32; 3], by: Form) -> Option<f32> {
        let far = unsafe { playing_skins(self.raw, from.as_ptr(), dir.as_ptr(), by) };
        (far >= 0.0).then_some(far)
    }
    /// Something is thrown; false: too much flies already.
    pub fn throw(&mut self, item: Form, by: Form, from: [f32; 3], dir: [f32; 3], speed: f32) -> bool {
        unsafe { playing_throw(self.raw, item, by, from.as_ptr(), dir.as_ptr(), speed) != 0 }
    }
    /// It bursts here.
    pub fn burst(&mut self, item: Form, by: Form, at: [f32; 3]) {
        unsafe { playing_burst(self.raw, item, by, at.as_ptr()) }
    }
    /// Only what flies goes on, in this room or in another one.
    pub fn fly(&mut self, room: Option<&Aligned>, seconds: f32) {
        unsafe { playing_fly(self.raw, room.map_or(null(), Aligned::at), seconds) }
    }
    /// Everything that is thrown and still there: its item, then where it is, how fast, 0 flies 1 rolls 2 lies, the seconds of its fuse, below 0 without, and its place among the twelve.
    #[must_use]
    pub fn flying(&self) -> Vec<(i32, [f32; 9])> {
        let mut out = [0.0; 9];
        (0..).map(|i| (unsafe { playing_flying(self.raw, i, out.as_mut_ptr()) }, out)).take_while(|f| f.0 >= 0).filter(|f| f.0 > 0).collect()
    }
    /// What left, right and up bring.
    pub fn quick(&mut self) -> &mut crate::menus::Quick {
        unsafe { &mut *playing_quick(self.raw) }
    }
    /// The player chooses in the bag what left, right and up bring (24.16, 24.17): this weapon, 0 for none, then the others that work, and what heals best.
    pub fn choose(&mut self, first: Form) {
        unsafe { playing_choose(self.raw, first) }
    }
    /// The player gets so many of these.
    pub fn give(&mut self, item: Form, n: i32) {
        unsafe { playing_give(self.raw, item, n) }
    }
    /// What the player carries weighs, what they can carry, and which kind of note is shown.
    #[must_use]
    pub fn carried(&self) -> [f32; 3] {
        let mut out = [0.0; 3];
        unsafe { playing_carried(self.raw, out.as_mut_ptr()) };
        out
    }
    /// Somebody fights the player from now on.
    /// How many notes are shown or wait.
    #[must_use]
    pub fn notes(&self) -> i32 {
        unsafe { playing_notes(self.raw) }
    }
    #[must_use]
    pub fn note_told(&self) -> i32 {
        unsafe { playing_note_told(self.raw) }
    }
    /// The clock, and the page of sleeping and waiting.
    #[must_use]
    pub fn rest(&self) -> Rest {
        let mut r = Rest::default();
        unsafe { playing_rest(self.raw, &mut r) };
        r
    }
    pub fn set_clock(&mut self, hour: f32, days: f32) {
        unsafe { playing_clock(self.raw, hour, days) }
    }
    /// What a script holds back: `story::Player::held_controls`.
    pub fn controls(&mut self, held: i32) {
        unsafe { playing_controls(self.raw, held) }
    }
    /// The player uses it, wherever it is.
    pub fn use_thing(&mut self, placed: Form) {
        unsafe { playing_look_at(self.raw, placed) }
    }
    pub fn enemies(&mut self, who: Form) {
        unsafe { playing_enemies(self.raw, who) }
    }
    /// They stop fighting, as a script says it.
    pub fn peace(&mut self, who: Form) {
        unsafe { playing_peace(self.raw, who) }
    }
    /// Marks whether a loaded walker has ground under them (`w.waits`).
    pub fn wait(&mut self, who: Form, waits: bool) {
        unsafe { playing_wait(self.raw, who, i32::from(waits)) }
    }
    /// Rounds shown on the HUD (`g.hud.rounds`, `-1` when hidden).
    #[must_use]
    pub fn hud_rounds(&self) -> i32 {
        unsafe { playing_hud_rounds(self.raw) }
    }
    /// Somebody is one of the player's from now on.
    pub fn mate(&mut self, who: Form) {
        unsafe { playing_mate(self.raw, who) }
    }
    /// Somebody else stands here.
    pub fn hold(&mut self, who: Form, feet: [f32; 3]) {
        unsafe { playing_hold(self.raw, who, feet.as_ptr()) }
    }
    /// The same, whether they have a body or not.
    pub fn moves(&mut self, who: Form, feet: [f32; 3]) {
        unsafe { playing_moves(self.raw, who, feet.as_ptr()) }
    }
    /// Somebody else stands here facing `yaw`.
    /// Puts the player there, as a script or a saved game does.
    pub fn arrive(&mut self, place: Form, at: [f32; 3]) -> bool {
        unsafe { playing_arrive(self.raw, place, at.as_ptr()) != 0 }
    }
    /// Somebody falls from there.
    pub fn drop_from(&mut self, who: Form, feet: [f32; 3]) {
        unsafe { playing_drop(self.raw, who, feet.as_ptr()) }
    }
    pub fn hold_yaw(&mut self, who: Form, feet: [f32; 3], yaw: f32) {
        unsafe { playing_hold_yaw(self.raw, who, feet.as_ptr(), yaw) }
    }
    /// The player goes to another place, with the next step.
    pub fn go(&mut self, place: Form) -> bool {
        unsafe { playing_go(self.raw, place) != 0 }
    }
    /// Nothing flies or lies there any more.
    pub fn forget(&mut self) {
        unsafe { playing_forget(self.raw) }
    }
    /// How often something has burst.
    #[must_use]
    pub fn blasts(&self) -> u32 {
        unsafe { playing_blasts(self.raw) }
    }
    /// The player stands somewhere else from now on, in the same room.
    pub fn put(&mut self, feet: [f32; 3]) {
        unsafe { playing_put(self.raw, feet.as_ptr()) }
    }
    /// 37.4: from now the view is turned this way: `yaw` and `pitch` in radians, as `State` tells them.
    pub fn turn_to(&mut self, yaw: f32, pitch: f32) {
        unsafe { playing_turn_to(self.raw, yaw, pitch) };
    }
    /// 37.4: how fast the player went in the last picture, in units a second (`moves` and `runs` of `play.h` are told by it).
    #[must_use]
    pub fn pace(&self) -> f32 {
        unsafe { playing_pace(self.raw) }
    }
    /// 37.4: from now the input a test gives is taken as what a bot writes, as the errands' is: not a pad's.
    pub fn not_pad(&mut self, on: bool) {
        unsafe { playing_not_pad(self.raw, c_int::from(on)) };
    }
    /// 37.4: where the middle of the player's shot of so far a reach goes (`weapon_helped` of `runtime/play/weapon.cpp`), as for a pad: the
    /// place, or none: it stays where the crosshair is.
    pub fn helped(&mut self, reach: f32) -> Option<[f32; 3]> {
        self.helped_as(true, reach)
    }
    /// The same, for an input that is not a pad's.
    pub fn helped_as(&mut self, from_pad: bool, reach: f32) -> Option<[f32; 3]> {
        let mut to = [0.0; 3];
        (unsafe { playing_helped(self.raw, c_int::from(from_pad), reach, to.as_mut_ptr()) } != 0).then_some(to)
    }
    /// Somebody is hurt, and by nobody.
    pub fn wound(&mut self, who: Form, amount: f32) {
        unsafe { playing_wound(self.raw, who, amount) }
    }
    /// A script switches somebody on or off.
    pub fn show(&mut self, who: Form, on: bool) {
        unsafe { playing_show(self.raw, who, c_int::from(on)) }
    }
    /// Somebody dies by the player's hand.
    pub fn kill(&mut self, who: Form) {
        unsafe { playing_kill(self.raw, who) }
    }
    /// The points of the body of somebody who is here, as it is posed now.
    #[must_use]
    pub fn points(&self, who: Form) -> Vec<[f32; 4]> {
        #[repr(align(16))]
        struct Room([[f32; 4]; 1000]);
        let mut all = Box::new(Room([[0.0; 4]; 1000]));
        let n = unsafe { playing_points(self.raw, who, all.0.as_mut_ptr()) };
        all.0[..n as usize].to_vec()
    }
    /// How often the player died and came back.
    #[must_use]
    pub fn deaths(&self) -> u32 {
        unsafe { playing_deaths(self.raw) }
    }
    /// The player's level, and what they have learned.
    #[must_use]
    pub fn learned(&self) -> (i32, f32) {
        unsafe { (playing_learned(self.raw, 0) as i32, playing_learned(self.raw, 1)) }
    }
    /// Who the player has become: attributes, skills (without the one that nobody uses), the marked ones, perks and traits by their numbers.
    #[must_use]
    pub fn made(&self) -> Made {
        let value = |v| unsafe { playing_is(self.raw, v) as i32 };
        let mut marks: Vec<i32> = (0..4).map(|i| unsafe { playing_mark(self.raw, i) }).filter(|&m| m > 0).collect();
        marks.sort_unstable();
        let mut perks: Vec<u32> = (0..).map(|i| unsafe { playing_has(self.raw, i) }).take_while(|&p| p != u32::MAX).filter(|&p| p > 0).collect();
        perks.sort_unstable();
        Made { attributes: (5..12).map(value).collect(), skills: (32..46).filter(|&v| v != 33).map(value).collect(), marks, perks }
    }
    /// How long the player's name is.
    #[must_use]
    pub fn name_length(&self) -> usize {
        unsafe { CStr::from_ptr(playing_name(self.raw)) }.count_bytes()
    }
    /// Whom somebody fights (0: nobody), and their health.
    #[must_use]
    pub fn enemy(&self, who: Form) -> (i32, f32) {
        let mut health = 0.0;
        let whom = unsafe { playing_enemy(self.raw, who, &mut health) };
        (whom, health)
    }
    /// Last person hit by the player (24.2): `(form, health_0_to_1, seconds_left, dead)`.
    #[must_use]
    pub fn hit_info(&self) -> (i32, f32, f32, bool) {
        let (mut who, mut health, mut left, mut dead) = (0, 0.0, 0.0, 0);
        unsafe { playing_hit_info(self.raw, &mut who, &mut health, &mut left, &mut dead) };
        (who, health, left, dead != 0)
    }
    /// Live HUD target bar (24.2 / 24.3): `(name, health, dead, tag, limb, fade, locked, cross_rays, battle_rays)`.
    #[must_use]
    pub fn hud_bar(&self) -> (String, f32, bool, u8, u8, f32, bool, u32, u32) {
        let mut buf = [0u8; 64];
        let (mut health, mut dead, mut tag, mut limb, mut fade, mut locked, mut cross_rays, mut battle_rays) = (0.0, 0, 0u8, 0u8, 0.0, 0, 0u32, 0u32);
        unsafe { playing_hud_bar(self.raw, buf.as_mut_ptr(), buf.len() as u32, &mut health, &mut dead, &mut tag, &mut limb, &mut fade, &mut locked, &mut cross_rays, &mut battle_rays) };
        let len = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        (String::from_utf8_lossy(&buf[..len]).into_owned(), health, dead != 0, tag, limb, fade, locked != 0, cross_rays, battle_rays)
    }
    /// Forces a hit tag/limb/duration on the current `battle.target` (for tests).
    pub fn set_hit_tag(&mut self, tag: u8, limb: u8, left: f32) {
        unsafe { playing_set_hit_tag(self.raw, tag, limb, left) };
    }
    /// Applies `hit_target` followed by `limb_hurt` directly (same order as `strike.cpp:587-590`).
    pub fn limb_strike_as(&mut self, by: Form, victim: Form, limb: u8, harm: f32) -> bool {
        unsafe { playing_limb_strike_as(self.raw, by, victim, limb, harm) != 0 }
    }
    /// Points the player's view and sets weapon drawn/raised state (for tests).
    pub fn aim_view(&mut self, yaw: f32, pitch: f32, armed: bool) {
        unsafe { playing_aim_view(self.raw, yaw, pitch, i32::from(armed)) };
    }
    /// Applies a direct `strike_hits` call between two people (for unit-testing hit ownership).
    pub fn strike_as(&mut self, by: Form, victim: Form, weapon: Form) {
        unsafe { playing_strike_as(self.raw, by, victim, weapon) };
    }
    /// Current controller vibration state `(small, large, seconds_left)` (24.4, 24.5).
    #[must_use]
    pub fn shake(&self) -> (u8, u8, f32) {
        let (mut s, mut l, mut left) = (0u8, 0u8, 0.0f32);
        unsafe { playing_shake(self.raw, &mut s, &mut l, &mut left) };
        (s, l, left)
    }
    /// Peak `(small, large)` seen immediately before any `playing_load` (24.5).
    #[must_use]
    pub fn load_shake_max(&self) -> (u8, u8) {
        let (mut s, mut l) = (0u8, 0u8);
        unsafe { playing_load_shake(self.raw, &mut s, &mut l) };
        (s, l)
    }
    pub fn shake_option(&mut self, set: Option<bool>) -> bool {
        unsafe { playing_shake_option(self.raw, i32::from(set.is_some()), i32::from(set.unwrap_or(false))) != 0 }
    }
    pub fn shake_fire(&mut self) {
        unsafe { playing_shake_fire(self.raw) };
    }
    pub fn shake_hit(&mut self, fraction: f32) {
        unsafe { playing_shake_hit(self.raw, fraction) };
    }
    pub fn shake_blast(&mut self, nearness: f32) {
        unsafe { playing_shake_blast(self.raw, nearness) };
    }
    pub fn shake_event(&mut self, small: u8, large: u8, seconds: f32) {
        unsafe { playing_shake_event(self.raw, small, large, seconds) };
    }
    /// True once the closing page (24.11) has been shown in this game.
    #[must_use]
    pub fn ended(&self) -> bool {
        unsafe { playing_ended(self.raw) != 0 }
    }
    pub fn set_quest_flags(&mut self, quest: Form, flags: u8) {
        unsafe { playing_set_quest_flags(self.raw, quest, flags) };
    }
    /// 24.9: read or set the "Hints" option (default on).
    pub fn hints_option(&mut self, set: Option<bool>) -> bool {
        unsafe { playing_hints_option(self.raw, i32::from(set.is_some()), i32::from(set.unwrap_or(false))) != 0 }
    }
    /// 24.9: `(learned_mask, shown_1_to_4, idle0_seconds)`.
    #[must_use]
    pub fn hints_state(&self) -> (u8, u8, f32) {
        let (mut l, mut sh, mut id0) = (0u8, 0u8, 0.0f32);
        unsafe { playing_hints_state(self.raw, &mut l, &mut sh, &mut id0) };
        (l, sh, id0)
    }
    /// 24.7: read or set the level of difficulty, 0 to 4.
    pub fn level(&mut self, set: Option<u8>) -> i32 {
        unsafe { playing_level(self.raw, set.map_or(-1, i32::from)) }
    }
    /// The level as the story knows it: what a script is told.
    #[must_use]
    pub fn asks_level(&self) -> i32 {
        unsafe { playing_asks_level(self.raw) }
    }
    /// How much the player has to eat, drink or heal with.
    #[must_use]
    pub fn aids(&self) -> i32 {
        unsafe { playing_aids(self.raw) }
    }
    /// 24.6: read or set the "Aim: lock / free" option (default on = lock).
    pub fn lock_option(&mut self, set: Option<bool>) -> bool {
        unsafe { playing_lock_option(self.raw, i32::from(set.is_some()), i32::from(set.unwrap_or(false))) != 0 }
    }
    /// 34.1: read or set outdoor day and night option.
    pub fn day_night(&mut self, set: Option<bool>) -> bool {
        unsafe { playing_day_night(self.raw, i32::from(set.is_some()), i32::from(set.unwrap_or(false))) != 0 }
    }
    /// 35.1: read or override the one haze switch in `runtime/core/haze.h` (tests only).
    pub fn haze(&mut self, set: Option<bool>) -> bool {
        unsafe { playing_haze(self.raw, i32::from(set.is_some()), i32::from(set.unwrap_or(false))) != 0 }
    }
    /// 35.1/35.5: inspect `Scene::haze_active` and colour after the last step.
    #[must_use]
    pub fn scene_haze(&self) -> (bool, [u8; 3]) {
        let (mut active, mut color) = (0, [0u8; 3]);
        unsafe { playing_scene_haze(self.raw, &mut active, color.as_mut_ptr()) };
        (active != 0, color)
    }
    /// 35.1: what the last picture would do with haze with `page` shown, without changing the page state.
    #[must_use]
    pub fn scene_haze_page(&mut self, page: crate::menus::Page) -> (bool, [u8; 3]) {
        let (mut active, mut color) = (0, [0u8; 3]);
        let font = self.font.map_or(null(), Aligned::at);
        unsafe { playing_scene_haze_page(self.raw, font, page as c_int, &mut active, color.as_mut_ptr()) };
        (active != 0, color)
    }
    /// 35.6: the farthest that anybody of the loaded story fires from: as far as a weapon reaches and somebody sees outdoors.
    #[must_use]
    pub fn fire_reach(&self) -> f32 {
        unsafe { playing_fire_reach(self.raw) }
    }
    /// 35.6: the haze fraction (0..1) at view distance `w`.
    #[must_use]
    pub fn haze_fraction(w: f32) -> f32 {
        unsafe { playing_haze_fraction(w) }
    }
    #[must_use]
    pub fn day_night_now(&self) -> bool {
        unsafe { playing_day_night_now(self.raw) != 0 }
    }
    /// 34.2-34.3: set the story's `GameHour` global directly (for testing rest jumps and hours).
    pub fn set_hour(&mut self, hour: f32) {
        unsafe { playing_set_hour(self.raw, hour) }
    }
    /// 34.1-34.3: inspect `Scene::day_*` and `Game::day_fade` after the last step.
    #[must_use]
    pub fn day_scene(&self) -> (bool, [f32; 3], [f32; 3], [u8; 3], [u8; 4], f32, u8) {
        let (mut active, mut land, mut sky, mut bg, mut band, mut alpha, mut phase) = (0, [0.0; 3], [0.0; 3], [0; 3], [0; 4], 0.0, 0);
        unsafe { playing_day_scene(self.raw, &mut active, land.as_mut_ptr(), sky.as_mut_ptr(), bg.as_mut_ptr(), band.as_mut_ptr(), &mut alpha, &mut phase) };
        (active != 0, land, sky, bg, band, alpha, phase)
    }
    /// Sets or clears a dummy `g.land` pointer so Kilnlight tests can exercise outdoor day/night branches.
    pub fn set_land_flag(&mut self, on: bool) {
        unsafe { playing_set_land_flag(self.raw, i32::from(on)) }
    }
    /// 24.10: `Hud::sneak` (`0` = off, `1..=4` = Hidden, Detected, Caution, Danger).
    #[must_use]
    pub fn sneak(&self) -> i32 {
        unsafe { playing_sneak(self.raw) }
    }
    /// 24.10: raw `1 + minds_sneak(g)` (`1..=4`).
    #[must_use]
    pub fn minds_sneak(&self) -> i32 {
        unsafe { playing_minds_sneak(self.raw) }
    }
    /// 24.10: set `me.low` and `options.hints` and recompute `Hud::sneak`.
    pub fn sneak_sync_hud(&mut self, low: bool, hints: bool) {
        unsafe { playing_sneak_sync_hud(self.raw, i32::from(low), i32::from(hints)) };
    }
    /// 24.10: set walker mind/foe/flags directly for matrix tests.
    #[allow(clippy::too_many_arguments)]
    pub fn sneak_probe(&mut self, who: Form, enemy: Form, knows: i32, doing: i32, wary: f32, wary_me: bool, waits: bool, sees: bool, flags_or: i32, flags_clear: i32, hp: Option<f32>) {
        unsafe { playing_sneak_probe(self.raw, who, enemy, knows, doing, wary, i32::from(wary_me), i32::from(waits), i32::from(sees), flags_or, flags_clear, hp.unwrap_or(-1.0)) };
    }
    /// 24.6: `(who, slot, after_drop, vats_who, aiming_prefer)`.
    #[must_use]
    pub fn lock_state(&self) -> (i32, i32, u8, i32, i32) {
        let (mut who, mut slot, mut ad, mut vw, mut pref) = (0, -1, 0, 0, 0);
        unsafe { playing_lock_state(self.raw, &mut who, &mut slot, &mut ad, &mut vw, &mut pref) };
        (who, slot, ad, vw, pref)
    }
    /// 24.6 (#8): advances one step using the errand bot with manual look stripped during gunfights (L1, R1, flick only).
    pub fn step_lock_only(&mut self, dt: f32, locks: &mut u32, flicks: &mut u32, stripped: &mut u32) -> Result<State, String> {
        let err = unsafe { playing_step_lock_only(self.raw, dt, locks, flicks, stripped) };
        if !err.is_null() {
            return Err(unsafe { CStr::from_ptr(err) }.to_string_lossy().into_owned());
        }
        Ok(self.state())
    }
    /// 30.3: reads the last mapped exterior player/goal coordinates computed for `Page::BOOK`.
    #[must_use]
    pub fn map_hud(&self) -> (bool, f32, f32, bool, f32, f32) {
        let (mut hp, mut px, mut py, mut hg, mut gx, mut gy) = (0, 0.0, 0.0, 0, 0.0, 0.0);
        unsafe { playing_map_hud(self.raw, &mut hp, &mut px, &mut py, &mut hg, &mut gx, &mut gy) };
        (hp != 0, px, py, hg != 0, gx, gy)
    }
    /// 30.1: the book is open on its exterior map tab.
    #[must_use]
    pub fn book_is_map(&self) -> bool {
        unsafe { playing_book_is_map(self.raw) != 0 }
    }
    /// How somebody else fights: seconds that it still guards itself, until its blow lands, and until it may strike again.
    #[must_use]
    pub fn beats(&self, who: Form) -> [f32; 3] {
        let mut how = [0.0; 3];
        unsafe { playing_beats(self.raw, who, how.as_mut_ptr()) };
        how
    }
    /// How many are dead: the digest does not say it.
    #[must_use]
    pub fn dead(&self) -> i32 {
        unsafe { playing_dead(self.raw) }
    }
    /// A number for what the story has come to (`play_digest`).
    #[must_use]
    pub fn digest(&self) -> u32 {
        unsafe { playing_digest(self.raw) }
    }
    /// The digest and all that it counts, for `tools/playthrough.py`: for quests, goals and things their number, the bytes of one,
    /// whose they are, and the bytes themselves.
    #[must_use]
    pub fn whole_state(&self) -> Vec<u8> {
        let mut out = self.digest().to_le_bytes().to_vec();
        for part in 0..3 {
            let (mut each, mut count) = (0, 0);
            let at = unsafe { playing_whole(self.raw, part, &mut each, &mut count) };
            out.extend([count, each].iter().flat_map(|v| v.to_le_bytes()));
            out.extend((0..count).flat_map(|i| unsafe { playing_of(self.raw, part, i) }.to_le_bytes()));
            out.extend(unsafe { std::slice::from_raw_parts(at, (each * count) as usize) });
        }
        out
    }
    /// The number that the files give a form.
    #[must_use]
    pub fn id(&self, form: i32) -> u32 {
        unsafe { playing_id(self.raw, form as Form) }
    }
    /// Number, stage and flags of every quest.
    #[must_use]
    pub fn quests(&self) -> Vec<[u32; 3]> {
        let mut what = [0; 3];
        (0..).map_while(|i| (unsafe { playing_quest(self.raw, i, what.as_mut_ptr()) } != 0).then_some(what)).collect()
    }
    /// Every goal: its quest, its number, and its state (1 shown, 2 done).
    #[must_use]
    pub fn goals(&self) -> Vec<[u32; 3]> {
        let mut what = [0; 3];
        (0..).map_while(|i| (unsafe { playing_goal(self.raw, i, what.as_mut_ptr()) } != 0).then_some(what)).collect()
    }
    /// The variables of a quest's or a placed thing's script.
    #[must_use]
    pub fn variables(&self, owner: Form) -> Vec<f32> {
        let mut to = vec![0.0; 64];
        let n = unsafe { playing_variables(self.raw, owner, to.as_mut_ptr(), 64) };
        to.truncate(n as usize);
        to
    }
    /// Whether the game takes the player to be in this trigger, if that is in the room.
    #[must_use]
    pub fn inside(&self, trigger: Form) -> Option<bool> {
        match unsafe { playing_inside(self.raw, trigger) } {
            -1 => None,
            i => Some(i != 0),
        }
    }
    /// Where somebody is who is in the room, how they are turned, and whether they stand (0), sit (1) or lie in a bed (2).
    #[must_use]
    /// The file of a save (format/save.md); none: not now.
    pub fn save(&self, story: u32) -> Option<Vec<u8>> {
        let to = Aligned::new(&vec![0; unsafe { playing_save_most(playing_story_size(self.raw)) } as usize]);
        // SAFETY: there is room for the largest one.
        let bytes = unsafe { playing_save(self.raw, story, to.at().cast_mut()) } as usize;
        (bytes > 0).then(|| to.bytes()[..bytes].to_vec())
    }
    /// Another game goes on from a good save in place of this one; the player of code goes on with its errands.
    pub fn take(&mut self, save: &[u8], story: u32) {
        assert!(self.good(save, story));
        let from = Aligned::new(save);
        unsafe { playing_take(self.raw, from.at()) };
    }
    pub fn good(&self, save: &[u8], story: u32) -> bool {
        good(save, story, self.story_state().len() as u32)
    }
    /// All that the story has come to, as it lies in memory.
    pub fn story_state(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(playing_story_at(self.raw), playing_story_size(self.raw) as usize) }
    }
    /// The title over the game, as the console begins.
    pub fn title(&mut self) {
        unsafe { playing_title(self.raw) }
    }
    pub fn title_saves_step(&mut self, choice: i32, pick: i32, ask: i32, pic_busy: bool) -> bool {
        unsafe { playing_title_saves_step(self.raw, choice, pick, ask, pic_busy) }
    }
    pub fn title_list_start(&mut self) {
        unsafe { playing_title_list_start(self.raw) }
    }
    pub fn title_prefetch_finish(&mut self, was_list: bool) {
        unsafe { playing_title_prefetch_finish(self.raw, was_list) }
    }
    pub fn keeper_works(&self) -> bool {
        unsafe { playing_keeper_works(self.raw) }
    }
    pub fn menu_card(&self) -> i32 {
        unsafe { playing_menu_card(self.raw) }
    }
    pub fn menu_listed(&self) -> i32 {
        unsafe { playing_menu_listed(self.raw) }
    }
    pub fn set_menu_card(&mut self, news: i32) {
        unsafe { playing_menu_card_set(self.raw, news) }
    }
    pub fn title_last_serial(&self) -> u32 {
        unsafe { playing_title_last_serial(self.raw) }
    }
    /// 49.1: a new game over this one, as the console begins it after Leave to the title: with the options that the title showed.
    pub fn again(&mut self) {
        unsafe { playing_again(self.raw) }
    }
    /// The files of the memory card in the first slot: two saves, the icon and its name.
    pub fn card(&self) -> [Option<Vec<u8>>; 4] {
        std::array::from_fn(|file| {
            let mut at = null();
            let bytes = unsafe { playing_card_file(self.raw, 0, file as c_int, &mut at) };
            (bytes >= 0).then(|| unsafe { std::slice::from_raw_parts(if bytes == 0 { std::ptr::dangling() } else { at }, bytes as usize) }.to_vec())
        })
    }
    /// Another card for the first slot, or the same after the console was off.
    pub fn insert(&mut self, card: &[Option<Vec<u8>>; 4]) {
        for (file, data) in card.iter().enumerate().filter_map(|(i, f)| Some((i, f.as_ref()?))) {
            unsafe { playing_card_put(self.raw, 0, file as c_int, data.as_ptr(), data.len() as u32) }
        }
    }
    /// What is said after death: 0 nothing, 1 that one is back at the last calm moment, 2 at what one saved.
    pub fn said_dead(&self) -> i32 {
        unsafe { playing_said_dead(self.raw) }
    }
    /// The first slot gets a card as it comes from the shop.
    pub fn new_card(&mut self) {
        unsafe { playing_card_new(self.raw) }
    }
    /// Removes any card from `card` (0 or 1).
    pub fn clear_card(&mut self, card: i32) {
        unsafe { playing_card_clear(self.raw, card) }
    }
    pub fn card_is_raw(&self) -> bool {
        unsafe { playing_card_raw(self.raw) }
    }
    /// The next calm moment is one to come back to after death.
    pub fn keep(&mut self) {
        unsafe { playing_keep(self.raw) }
    }
    /// An actor value of the player.
    /// A value of the player as it is now.
    #[must_use]
    pub fn value(&self, value: i32) -> f32 {
        unsafe { playing_is(self.raw, value) }
    }
    /// So many action points of the player are spent.
    pub fn spend(&mut self, points: f32) {
        unsafe { playing_spend(self.raw, points) }
    }
    pub fn set_value(&mut self, value: i32, to: f32) {
        unsafe { playing_value(self.raw, value, to) }
    }
    /// Terminal HUD probe via `play::verb` / `play::useless`; returns `PlacedNow::flags`.
    #[must_use]
    pub fn term_probe(&mut self, term: Form) -> (u16, String, bool) {
        let mut buf = [0u8; 64];
        let mut useless = 0i32;
        let flags = unsafe { playing_term_probe(self.raw, term, buf.as_mut_ptr().cast(), buf.len() as u32, &mut useless) };
        let s = unsafe { CStr::from_ptr(buf.as_ptr().cast()) }.to_string_lossy().into_owned();
        (flags as u16, s, useless != 0)
    }
    pub fn set_flags(&mut self, f: Form, flags: u16) {
        unsafe { playing_set_flags(self.raw, f, flags) }
    }
    pub fn activate_term(&mut self, term: Form) -> bool {
        unsafe { playing_activate_term(self.raw, term) != 0 }
    }
    #[must_use]
    pub fn save_can(&self) -> bool {
        unsafe { playing_save_can(self.raw) != 0 }
    }
    /// A page asked for by the story at the end of a picture is not up yet.
    #[must_use]
    pub fn menu_pending(&self) -> bool {
        unsafe { playing_menu_pending(self.raw) != 0 }
    }
    pub fn open_page(&mut self, page: crate::menus::Page, of: Form) {
        unsafe { playing_open_page(self.raw, page as c_int, of) }
    }
    /// Somebody's body is hit with this weapon.
    pub fn hits(&mut self, who: Form, by: Form, weapon: Form) {
        unsafe { playing_hits(self.raw, who, by, weapon) }
    }
    pub fn give_perk(&mut self, perk: Form) {
        unsafe { playing_perk(self.raw, perk) }
    }
    pub fn hurt(&mut self, amount: f32) {
        unsafe { playing_hurt(self.raw, amount) }
    }
    /// Experience, as for a task or for who was killed.
    pub fn award(&mut self, experience: f32) {
        unsafe { playing_award(self.raw, experience) }
    }
    /// One limb of the player (25 to 31) loses so many points of its condition.
    pub fn hurt_limb(&mut self, limb: i32, points: f32) {
        unsafe { playing_hurt_limb(self.raw, limb, points) }
    }
    /// Whether something placed is there, so that what it lets be heard by itself is heard.
    #[must_use]
    pub fn there(&self, placed: Form) -> bool {
        unsafe { playing_there(self.raw, placed) }
    }
    /// A variable of the script of something placed that has one.
    pub fn own(&self, placed: Form, which: i32) -> f32 {
        unsafe { playing_own(self.raw, placed, which) }
    }
    /// How fast one turns, whether up and down are exchanged, subtitles, and how loud sounds and music are.
    pub fn options(&mut self, set: Option<[u8; 5]>) -> [u8; 5] {
        let mut five = set.unwrap_or_default();
        unsafe { playing_options(self.raw, five.as_mut_ptr(), c_int::from(set.is_some())) };
        five
    }
    /// 37.1: from now the pushes of the right stick in an input (-1 to 1) are read as the pad reads them (`runtime/core/stick.h`), and
    /// both axes begin at rest. Off: the game sees them as they are, as the errands give them.
    pub fn pad(&mut self, on: bool) {
        unsafe { playing_pad(self.raw, i32::from(on)) };
    }
    /// Which page is shown, and where its cursor stands: the page, the tab of the book, the row. And where the lock aims on the body
    /// of its enemy: 0 at the belly, 1 at the head.
    #[must_use]
    pub fn cursor(&self) -> (i32, i32, i32, f32) {
        let (mut page, mut tab, mut at, mut part) = (0, 0, 0, 0.0);
        unsafe { playing_cursor(self.raw, &mut page, &mut tab, &mut at, &mut part) };
        (page, tab, at, part)
    }
    /// 37.3: whether the player walks (R3), and what the short line says: 0 nothing, 1 walking, 2 running again, for a moment.
    #[must_use]
    pub fn walks(&self) -> (i32, i32) {
        let mut line = 0;
        let walking = unsafe { playing_walks(self.raw, &mut line) };
        (walking, line)
    }
    /// The part of each thing in the picture, and how far it is from the eye.
    pub fn things(&self) -> Vec<(i32, f32)> {
        let one = |i| {
            let mut far = 0.0;
            (unsafe { playing_thing(self.raw, i, &mut far) }, far)
        };
        (0..self.state().things).map(one).collect()
    }
    /// The part that each thing in the picture is drawn with, its three axes and where it is.
    pub fn frames(&self) -> Vec<(i32, [[f32; 3]; 4])> {
        let one = |i| {
            let (mut far, mut frame) = (0.0, [[0.0f32; 3]; 4]);
            unsafe { playing_thing_frame(self.raw, i, frame.as_mut_ptr().cast()) };
            (unsafe { playing_thing(self.raw, i, &mut far) }, frame)
        };
        (0..self.state().things).map(one).collect()
    }
    /// Where something placed is now.
    pub fn place(&self, placed: Form) -> [f32; 3] {
        let mut at = [0.0; 3];
        unsafe { playing_place(self.raw, placed, at.as_mut_ptr()) };
        at
    }
    /// The room or the square of the land that the story takes somebody to be in.
    #[must_use]
    pub fn square(&self, placed: Form) -> Form {
        unsafe { playing_square(self.raw, placed) }
    }
    /// The line of the player's shot: where it begins and where it goes.
    pub fn line(&mut self, reach: f32) -> ([f32; 3], [f32; 3]) {
        let (mut from, mut dir) = ([0.0; 3], [0.0; 3]);
        unsafe { playing_line(self.raw, reach, from.as_mut_ptr(), dir.as_mut_ptr()) };
        (from, dir)
    }
    pub fn walker(&self, who: Form) -> Option<([f32; 3], f32, i32)> {
        let (mut feet, mut yaw) = ([0.0; 3], 0.0);
        let how = unsafe { playing_walker(self.raw, who, feet.as_mut_ptr(), &mut yaw) };
        (how != 0).then_some((feet, yaw, how - 1))
    }
    pub(crate) fn raw(&self) -> *const c_void {
        self.raw.cast()
    }
    /// What was to be heard in the last step besides speech: what happened (`Cue` in runtime/core/bank.h), who or what did it, whether it
    /// was the player.
    #[must_use]
    pub fn happens(&self) -> Vec<(u8, u32, bool)> {
        (0..unsafe { playing_happens(self.raw, -1, std::ptr::null_mut()) })
            .map(|i| {
                let mut what = [0; 3];
                unsafe { playing_happens(self.raw, i, what.as_mut_ptr()) };
                (what[0] as u8, what[1], what[2] != 0)
            })
            .collect()
    }
    /// What was to be said in the last step: kind, who, which.
    #[must_use]
    pub fn heard(&self) -> Vec<[u32; 3]> {
        (0..self.state().heard)
            .map(|i| {
                let mut what = [0; 3];
                unsafe { playing_heard(self.raw, i, what.as_mut_ptr()) };
                what
            })
            .collect()
    }
    /// Drawn scene camera: eye[3], yaw, pitch, roll, closer.
    #[must_use]
    pub fn scene_camera(&self) -> [f32; 7] {
        let mut out = [0.0; 7];
        unsafe { playing_scene_camera(self.raw, out.as_mut_ptr()) };
        out
    }
    /// Topmost Y pixel of drawn UI quads (448 when none).
    #[must_use]
    pub fn panel_top(&self) -> i32 {
        unsafe { playing_panel_top(self.raw) }
    }
    #[must_use]
    pub fn talker(&self) -> i32 {
        unsafe { playing_talker(self.raw) }
    }
    #[must_use]
    pub fn face(&self, who: Form) -> Option<[f32; 3]> {
        let mut out = [0.0; 3];
        (unsafe { playing_face(self.raw, who, out.as_mut_ptr()) } != 0).then_some(out)
    }
    /// Each active walker: (form, feet, yaw, height, sits, down).
    #[must_use]
    pub fn walkers(&self) -> Vec<(Form, [f32; 3], f32, f32, i32, f32)> {
        let mut ids = [0i32; 16];
        let mut geom = [0.0f32; 16 * 7];
        let n = unsafe { playing_walkers(self.raw, ids.as_mut_ptr(), geom.as_mut_ptr(), 16) } as usize;
        (0..n).map(|i| (ids[i] as Form, [geom[i * 7], geom[i * 7 + 1], geom[i * 7 + 2]], geom[i * 7 + 3], geom[i * 7 + 4], geom[i * 7 + 5] as i32, geom[i * 7 + 6])).collect()
    }
    #[must_use]
    pub fn held_check(&self, who: Form) -> Option<[f32; 10]> {
        let mut out = [0.0; 10];
        (unsafe { playing_held_check(self.raw, who, out.as_mut_ptr()) } != 0).then_some(out)
    }
    /// Drawn sprites: [at.x, at.y, at.z, size, texture, alpha].
    #[must_use]
    pub fn sprites(&self) -> Vec<[f32; 6]> {
        let mut out = vec![0.0f32; 256 * 6];
        let n = unsafe { playing_sprites(self.raw, out.as_mut_ptr(), 256) } as usize;
        (0..n).map(|i| std::array::from_fn(|k| out[i * 6 + k])).collect()
    }
    #[must_use]
    pub fn ray_room(&self, from: [f32; 3], dir: [f32; 3], reach: f32) -> Option<(f32, [f32; 3])> {
        let (mut dist, mut normal) = (0.0f32, [0.0f32; 3]);
        (unsafe { playing_ray_room(self.raw, from.as_ptr(), dir.as_ptr(), reach, &mut dist, normal.as_mut_ptr()) } != 0).then_some((dist, normal))
    }
    /// All visible placed things with a model in the current room: (form, flags, kind, at, axis, low, high).
    #[must_use]
    pub fn thing_boxes(&self) -> Vec<(Form, u32, u32, [f32; 3], [[f32; 3]; 3], [f32; 3], [f32; 3])> {
        let mut ids = vec![0i32; 1280];
        let mut boxes = vec![0.0f32; 1280 * 20];
        let n = unsafe { playing_thing_boxes(self.raw, ids.as_mut_ptr(), boxes.as_mut_ptr(), 1280) } as usize;
        (0..n)
            .map(|i| {
                let b = &boxes[i * 20..i * 20 + 20];
                (
                    ids[i] as Form,
                    b[0] as u32,
                    b[1] as u32,
                    [b[2], b[3], b[4]],
                    [[b[5], b[6], b[7]], [b[8], b[9], b[10]], [b[11], b[12], b[13]]],
                    [b[14], b[15], b[16]],
                    [b[17], b[18], b[19]],
                )
            })
            .collect()
    }
    /// Calls `people_rest` with optional null `g.room` or `w.waits`, restoring both afterwards; returns `w.ground[2]`.
    pub fn rest_probe(&mut self, who: Form, null_room: bool, waits: bool) -> f32 {
        unsafe { playing_rest_probe(self.raw, who, i32::from(null_room), i32::from(waits)) }
    }
    /// Toggles the single visual ragdoll switch (`law 19.31`).
    pub fn set_ragdolls(&mut self, on: bool) {
        unsafe { playing_ragdolls(self.raw, i32::from(on)) }
    }
    /// Visual switch for B3 standing-pose strength decay (law 19.34).
    #[must_use]
    pub fn ragdoll_strength(set: Option<bool>) -> bool {
        unsafe { playing_ragdoll_strength(c_int::from(set.is_some()), c_int::from(set.unwrap_or(false))) != 0 }
    }
    /// Returns `(state, slot, seen_last, active_slots, pts)` for `who` (0=none, 1=falling, 2=rest, 3=blend_d1, 4=d1).
    #[must_use]
    pub fn ragdoll_state(&self, who: Form) -> (i32, i32, i32, i32, [[f32; 3]; 16]) {
        let mut info = [0i32; 4];
        let mut pts = [[0.0f32; 3]; 16];
        unsafe { playing_ragdoll_state(self.raw, who, info.as_mut_ptr(), pts.as_mut_ptr().cast()) };
        (info[0], info[1], info[2], info[3], pts)
    }
    /// Left thigh, left shin, right thigh, right shin of who falls, as the last picture shows them: the sides of each bone in the world.
    #[must_use]
    pub fn ragdoll_legs(&self, who: Form) -> Option<[[[f32; 3]; 3]; 4]> {
        let mut out = [[[0.0f32; 3]; 3]; 4];
        // SAFETY: as above; four times nine numbers are written.
        (unsafe { playing_ragdoll_legs(self.raw, who, out.as_mut_ptr().cast()) } != 0).then_some(out)
    }
    /// Probes an active `RagdollSlot` for `who`: returns `(bits, metrics, pts, radii)`.
    /// bits: `[resting, active, touching, hits, head_up, chest_up, hip_bad, knee_bad, elbow_bad, stick_bad, drop_bad, begin_in_solid, steps]`.
    /// metrics: `[age, max_stick_err, hip_deg, knee_deg, deepest_in_solid]`.
    #[must_use]
    pub fn ragdoll_slot_probe(&self, who: Form) -> Option<([i32; 13], [f32; 5], [[f32; 3]; 16], [f32; 16])> {
        let mut bits = [0i32; 13];
        let mut metrics = [0.0f32; 5];
        let mut pts = [[0.0f32; 3]; 16];
        let mut radii = [0.0f32; 16];
        let ok = unsafe { playing_ragdoll_slot_probe(self.raw, who, bits.as_mut_ptr(), metrics.as_mut_ptr(), pts.as_mut_ptr().cast(), radii.as_mut_ptr()) };
        (ok != 0).then_some((bits, metrics, pts, radii))
    }
    /// Exact `PEOPLE_RAGDOLL_RADII` used by `people.cpp`.
    #[must_use]
    pub fn ragdoll_radii() -> [f32; 16] {
        let mut out = [0.0f32; 16];
        unsafe { playing_ragdoll_radii(out.as_mut_ptr()) };
        out
    }
    /// True if a sphere of `radius` at `mid` is clear of the room and all closed visible solids.
    #[must_use]
    pub fn middle_clear(&self, mid: [f32; 3], radius: f32) -> bool {
        unsafe { playing_middle_clear(self.raw, mid.as_ptr(), radius) != 0 }
    }
    /// Cached bone-local centroids `[head, l_hand, r_hand, l_foot, r_foot]` (each `[f32; 3]`).
    #[must_use]
    pub fn corpse_offsets(&self, who: Form) -> Option<[[f32; 3]; 5]> {
        let mut out = [0.0f32; 15];
        let ok = unsafe { playing_corpse_offsets(self.raw, who, out.as_mut_ptr()) };
        (ok != 0).then(|| std::array::from_fn(|i| [out[i * 3], out[i * 3 + 1], out[i * 3 + 2]]))
    }
    /// Runs one read-only ragdoll trial in the loaded room + solids using `PEOPLE_RAGDOLL_RADII`.
    #[must_use]
    pub fn ragdoll_drop_trial(&self, middle: [f32; 3], pts: [[f32; 3]; 16], vel: [[f32; 3]; 16]) -> ([i32; 16], [f32; 6], [[f32; 3]; 16]) {
        let mut bits = [0i32; 16];
        let mut metrics = [0.0f32; 6];
        let mut out_pts = [[0.0f32; 3]; 16];
        unsafe { playing_ragdoll_drop_trial(self.raw, middle.as_ptr(), pts.as_ptr().cast(), vel.as_ptr().cast(), bits.as_mut_ptr(), metrics.as_mut_ptr(), out_pts.as_mut_ptr().cast()) };
        (bits, metrics, out_pts)
    }
    /// Drawn skin points of `who` from the last `Scene::actors` frame (empty if culled or not drawn).
    #[must_use]
    pub fn drawn_points(&self, who: Form) -> Vec<[f32; 4]> {
        #[repr(align(16))]
        struct Room([[f32; 4]; 1000]);
        let mut all = Box::new(Room([[0.0; 4]; 1000]));
        let n = unsafe { playing_drawn_points(self.raw, who, all.0.as_mut_ptr()) };
        all.0[..n.max(0) as usize].to_vec()
    }
    /// Kills `who` and queues a visual-only ragdoll push impulse.
    pub fn kill_push(&mut self, who: Form, at: [f32; 3], vel: [f32; 3]) {
        unsafe { playing_kill_push(self.raw, who, at.as_ptr(), vel.as_ptr()) }
    }
    /// Queues a visual-only ragdoll push impulse without killing `who`.
    pub fn push_death(&mut self, who: Form, at: [f32; 3], vel: [f32; 3]) {
        unsafe { playing_push_death(self.raw, who, at.as_ptr(), vel.as_ptr()) }
    }
    /// Steps without drawing (`people_show` is not called, so walkers stay unseen).
    pub fn step_no_show(&mut self, dt: f32) {
        unsafe { playing_step_no_show(self.raw, dt) }
    }
    /// Loads room `room` directly at `(at, yaw)` for disc-room clearance measurements (`law 19.28`).
    pub fn load_room(&mut self, room: i32, at: [f32; 3], yaw: f32) {
        unsafe { playing_room_load(self.raw, room, at.as_ptr(), yaw) }
    }
    /// Kills `who` and steps `people_step` with `g.room == nullptr` (unloaded ground fallback).
    pub fn kill_no_ground(&mut self, who: Form, dt: f32) {
        unsafe { playing_kill_no_ground(self.raw, who, dt) }
    }
    /// Steps `people_step` with `g.room == null` after setting `seen_last` on `who`'s corpse.
    pub fn step_no_ground(&mut self, who: Form, seen_last: bool, dt: f32) {
        unsafe { playing_step_no_ground(self.raw, who, i32::from(seen_last), dt) }
    }
    /// Returns `(state, data_slot, rest_slot, rest_used_count, data_used_count)`.
    #[must_use]
    pub fn corpse_slots(&self, who: Form) -> (i32, i32, i32, i32, i32) {
        let mut out = [0i32; 5];
        unsafe { playing_corpse_slots(self.raw, who, out.as_mut_ptr()) };
        (out[0], out[1], out[2], out[3], out[4])
    }
    /// Toggles the single visual soft-shadow switch (`laws 31.1-31.3`).
    pub fn set_shadows(&mut self, on: bool) {
        unsafe { playing_shadows(self.raw, i32::from(on)) }
    }
    /// Reads emitted shadows from the last `play_show` (`(total_count, Vec<(at, radius, normal, alpha)>)`).
    #[must_use]
    pub fn shadows(&self) -> (i32, Vec<([f32; 3], f32, [f32; 3], i32)>) {
        const CAP: usize = 12;
        let (mut at, mut rad, mut nrm, mut a) = ([[0.0f32; 3]; CAP], [0.0f32; CAP], [[0.0f32; 3]; CAP], [0i32; CAP]);
        let count = unsafe { playing_shadows_read(self.raw, CAP as i32, at.as_mut_ptr().cast(), rad.as_mut_ptr(), nrm.as_mut_ptr().cast(), a.as_mut_ptr()) };
        let keep = (count.max(0) as usize).min(CAP);
        (count, (0..keep).map(|i| (at[i], rad[i], nrm[i], a[i])).collect())
    }
    /// Probes `people_shadows_show` for actor 0 with temporary overrides, restoring all fields afterwards.
    pub fn probe_shadow_first(&mut self, lift_z: f32, sits: i32, gone_mask: u32, bare: bool) -> (i32, f32, f32, i32) {
        let (mut z, mut r, mut a) = (0.0f32, 0.0f32, 0i32);
        let n = unsafe { playing_shadows_probe_first(self.raw, lift_z, sits, gone_mask, i32::from(bare), &mut z, &mut r, &mut a) };
        (n, z, r, a)
    }
}

/// The three axes of something that stands with these angles.
#[must_use]
pub fn standing(turn: [f32; 3]) -> [[f32; 3]; 3] {
    let mut axis = [[0.0; 3]; 3];
    // SAFETY: three numbers in, nine out.
    unsafe { playing_standing([0.0f32; 3].as_ptr(), turn.as_ptr(), axis.as_mut_ptr().cast()) };
    axis
}

/// Whether these bytes are a whole save of a story whose file has this checksum and whose state has so many bytes.
pub fn good(save: &[u8], story: u32, state: u32) -> bool {
    let from = Aligned::new(save);
    unsafe { playing_save_good(from.at(), save.len() as u32, story, state) }
}
/// The same save as the n-th.
pub fn numbered(save: &[u8], serial: u32) -> Vec<u8> {
    let from = Aligned::new(save);
    unsafe { playing_save_number(from.at().cast_mut(), serial) };
    from.bytes().to_vec()
}

/// What became of a game that was saved in one picture, and gone on with from there.
#[derive(Clone, Copy, Debug)]
pub struct End {
    pub at: usize,
    pub errand: i32,
    pub digest: u32,
}
/// The list played once without a save, and once for each picture (or each `step`-th) in which one can save, with one save there; four at a time.
/// `look` sees every picture of each of them: the game, which picture, and in which one it is saved.
pub fn one_save_each(files: &Files, list: &[u8], seconds: f32, step: usize, look: impl Fn(&Playing, usize, usize) + Sync) -> (End, Vec<End>) {
    const MOST: usize = 60_000; // who is stuck fails long before
    let play = |at: usize| {
        let mut p = Playing::new(files, list, None);
        let mut picture = 0;
        loop {
            let s = p.step(None, seconds).unwrap();
            look(&p, picture, at);
            if s.failed != 0 || s.errand as usize == list.len() / 12 || picture == MOST {
                return Some((End { at, errand: s.errand, digest: p.digest() }, picture));
            }
            if picture == at {
                let save = p.save(0)?;
                p.take(&save, 0);
            }
            picture += 1;
        }
    };
    let (without, pictures) = play(usize::MAX).unwrap();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let some = || std::iter::from_fn(|| Some(step * next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)).filter(|&at| at < pictures)).filter_map(|at| Some(play(at)?.0)).collect::<Vec<_>>();
    let mut ends: Vec<_> = std::thread::scope(|t| (0..4).map(|_| t.spawn(some)).collect::<Vec<_>>().into_iter().flat_map(|h| h.join().unwrap()).collect());
    ends.sort_by_key(|e| e.at);
    (without, ends)
}

/// Pure `play::FightHints` table wrapper for randomized rule verification (24.9).
pub struct FightHintsTable(*mut c_void);
impl Default for FightHintsTable {
    fn default() -> Self {
        Self::new()
    }
}
impl FightHintsTable {
    #[must_use]
    pub fn new() -> Self {
        Self(unsafe { hints_table_new() })
    }
    pub fn set_flags(&mut self, enabled: bool, lock_enabled: bool, learned: u8) {
        unsafe { hints_table_set_flags(self.0, i32::from(enabled), i32::from(lock_enabled), learned) };
    }
    pub fn set_idle(&mut self, row: i32, seconds: f32) {
        unsafe { hints_table_set_idle(self.0, row, seconds) };
    }
    pub fn step(&mut self, dt: f32, fighting: bool, blocked: bool, cond: u8, used: u8, done: u8) -> u8 {
        unsafe { hints_table_step(self.0, dt, i32::from(fighting), i32::from(blocked), cond, used, done) }
    }
    #[must_use]
    pub fn state(&self) -> (u8, [u8; 6], u8, [f32; 6]) {
        let (mut l, mut c, mut r, mut id) = (0u8, [0u8; 6], 0u8, [0.0f32; 6]);
        unsafe { hints_table_get(self.0, &mut l, c.as_mut_ptr(), &mut r, id.as_mut_ptr()) };
        (l, c, r, id)
    }
}
impl Drop for FightHintsTable {
    fn drop(&mut self) {
        unsafe { hints_table_free(self.0) };
    }
}

/// Pure `play::LockSlot` mirror for the randomized LockOn.tla law test (24.6).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct LockSlotRaw {
    pub who: u16,
    pub alive: bool,
    pub enemy: bool,
    pub in_reach: bool,
    pub seen: bool,
    pub in_cone: bool,
    pub angle: f32,
    pub dist2: f32,
    pub side: f32,
}

/// Pure `play::Lock` wrapper calling the real `play::lock_update` directly (24.6).
pub struct LockTable(*mut c_void);
impl Default for LockTable {
    fn default() -> Self {
        Self::new()
    }
}
impl LockTable {
    #[must_use]
    pub fn new() -> Self {
        Self(unsafe { lock_table_new() })
    }
    /// `flags`: bit0 opt_lock, bit1 gun_ok, bit2 reloading, bit3 alive, bit4 page, bit5 vats, bit6 l1_held, bit7 l2_pressed, bit8 load, bit9 raising.
    pub fn update(&mut self, dt: f32, flags: u32, stick_x: f32, slots: &[LockSlotRaw]) -> bool {
        unsafe { lock_table_update(self.0, dt, flags, stick_x, slots.as_ptr(), slots.len() as i32) != 0 }
    }
    /// `(who, slot, flags[bit0=l1, bit1=flick_armed], after_drop[0=none,1=world,2=hard], seen_stage, vats_who)`.
    #[must_use]
    pub fn state(&self) -> (i32, i32, u8, u8, u8, i32) {
        let (mut who, mut slot, mut fl, mut ad, mut ss, mut vw) = (0, -1, 0, 0, 0, 0);
        unsafe { lock_table_get(self.0, &mut who, &mut slot, &mut fl, &mut ad, &mut ss, &mut vw) };
        (who, slot, fl, ad, ss, vw)
    }
}
impl Drop for LockTable {
    fn drop(&mut self) {
        unsafe { lock_table_free(self.0) };
    }
}

#[cfg(test)]
mod tests {
    use super::bare_look;

    fn fake_actr(tag: u8, len: usize) -> Vec<u8> {
        let mut v = vec![tag; len];
        v[..4].copy_from_slice(b"ACTR");
        v
    }

    fn make_ward(entries: &[(u32, &[u8])]) -> Vec<u8> {
        let mut out = vec![0u8; 2048];
        out[..4].copy_from_slice(b"WARD");
        out[4..8].copy_from_slice(&1u32.to_le_bytes());
        out[8..12].copy_from_slice(&(entries.len() as u32).to_le_bytes());
        let mut sec = 1u32;
        for (i, (id, data)) in entries.iter().enumerate() {
            let off = 16 + i * 12;
            out[off..off + 4].copy_from_slice(&id.to_le_bytes());
            out[off + 4..off + 8].copy_from_slice(&sec.to_le_bytes());
            out[off + 8..off + 12].copy_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(data);
            let padded = out.len().next_multiple_of(2048);
            out.resize(padded, 0);
            sec = (padded / 2048) as u32;
        }
        out
    }

    #[test]
    fn bare_look_selects_bare_entry_and_passes_plain_actr() {
        let bare = fake_actr(0, 128);
        let suit = fake_actr(1, 2100);
        let packed = make_ward(&[(0x0010_4184, &suit), (0, &bare)]);
        assert_eq!(bare_look(&packed).unwrap(), bare.as_slice());
        assert_eq!(bare_look(&bare).unwrap(), bare.as_slice());
        assert!(bare_look(b"NOPE").is_err());
    }

    #[test]
    fn bare_look_rejects_corrupt_or_overflowing_ward() {
        let bare = fake_actr(0, 128);
        let suit = fake_actr(1, 128);
        let good = make_ward(&[(0, &bare), (7, &suit)]);

        let mut huge_count = good.clone();
        huge_count[8..12].copy_from_slice(&0x1555_5556u32.to_le_bytes());
        assert!(bare_look(&huge_count).is_err());

        let mut bad_res = good.clone();
        bad_res[12..16].copy_from_slice(&1u32.to_le_bytes());
        assert!(bare_look(&bad_res).is_err());

        let mut bad_magic = good.clone();
        bad_magic[2048] = b'X';
        assert!(bare_look(&bad_magic).is_err());

        let mut short_entry = good.clone();
        short_entry[16 + 8..16 + 12].copy_from_slice(&40u32.to_le_bytes());
        assert!(bare_look(&short_entry).is_err());

        let mut wrap_len = good.clone();
        wrap_len[16 + 8..16 + 12].copy_from_slice(&u32::MAX.to_le_bytes());
        assert!(bare_look(&wrap_len).is_err());

        let mut dup = good.clone();
        dup[16 + 12..16 + 16].copy_from_slice(&0u32.to_le_bytes());
        assert!(bare_look(&dup).is_err());

        let mut overlap = good.clone();
        overlap[16 + 12 + 4..16 + 12 + 8].copy_from_slice(&1u32.to_le_bytes());
        assert!(bare_look(&overlap).is_err());

        let mut no_zero = good.clone();
        no_zero[16..20].copy_from_slice(&99u32.to_le_bytes());
        assert!(bare_look(&no_zero).is_err());
    }
}
