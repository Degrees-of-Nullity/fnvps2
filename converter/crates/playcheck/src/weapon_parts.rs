//! Rust bindings for `runtime/play/weapon_parts.h` (laws 62.1 to 62.6).

pub const MOD_NONE: u8 = 0;
pub const MOD_DAMAGE: u8 = 1;
pub const MOD_CLIP: u8 = 2;
pub const MOD_SPREAD: u8 = 3;
pub const MOD_WEIGHT: u8 = 4;
pub const MOD_CONDITION: u8 = 5;
pub const MOD_RATE: u8 = 6;
pub const MOD_ZOOM: u8 = 7;
pub const MOD_SPLIT_BEAM: u8 = 8;
pub const MOD_SILENCE: u8 = 9;
pub const MOD_SUPPRESSOR: u8 = 10;
pub const MOD_PROJECTILE_SPEED: u8 = 11;
pub const MOD_REGEN_SHOTS: u8 = 12;
pub const MOD_REGEN_SECONDS: u8 = 13;
pub const MOD_EQUIP_TIME: u8 = 14;
pub const MOD_VATS_BONUS: u8 = 15;

pub const SCOPE_HAS: u8 = 1;
pub const SCOPE_NIGHT_VISION: u8 = 2;
pub const SCOPE_FROM_MOD: u8 = 4;

pub const SOUND_NONE: u16 = 0;
pub const SOUND_LOUD: u16 = 1;
pub const SOUND_NORMAL: u16 = 2;
pub const SOUND_SILENT: u16 = 3;

pub const MOD_SOUND_PLAIN: u8 = 0;
pub const MOD_SOUND_MOD_NO_DIST: u8 = 1;
pub const MOD_SOUND_MOD_WITH_DIST: u8 = 2;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WeaponModSlot {
    pub item: u16,
    pub effect: u8,
    pub pad: u8,
    pub value_a: f32,
    pub value_b: f32,
    pub item_value: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WeaponModDef {
    pub weapon: u16,
    pub scope_flags: u8,
    pub pad: u8,
    pub slot: [WeaponModSlot; 3],
    pub has_mod_sound: u8,
    pub has_mod_dist_sound: u8,
    pub has_mod_reload: u8,
    pub pad2: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WeaponBaseStats {
    pub damage: f32,
    pub min_spread: f32,
    pub weight: f32,
    pub max_condition: f32,
    pub fire_rate: f32,
    pub sight_fov: f32,
    pub projectile_speed: f32,
    pub regen_seconds: f32,
    pub clip_size: u16,
    pub base_sound: u16,
    pub pellets: u8,
    pub hitscan: u8,
    pub pad: [u8; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WeaponModResult {
    pub damage: f32,
    pub min_spread: f32,
    pub weight: f32,
    pub max_condition: f32,
    pub fire_rate: f32,
    pub sight_fov: f32,
    pub projectile_speed: f32,
    pub regen_seconds: f32,
    pub clip_size: u16,
    pub sound: u16,
    pub pellets: u8,
    pub sound_mode: u8,
    pub reload_anim_mod: u8,
    pub scoped: u8,
    pub regen_every_4th: u8,
    pub valid_mask: u8,
    pub pad: [u8; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct WeaponModPreview {
    pub before: WeaponModResult,
    pub after: WeaponModResult,
    pub value_before: u32,
    pub value_after: u32,
    pub slot_index: u8,
    pub effect: u8,
    pub new_mask: u8,
    pub ok: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WeaponMendChoice {
    pub donor_row: i32,
    pub loses_mods: u8,
    pub loses_hand: u8,
    pub pad: [u8; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WeaponBagRow {
    pub item: u16,
    pub count: u16,
    pub mods: u8,
    pub worn: u8,
    pub cond_q: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct WeaponQuick {
    pub weapon: [u16; 5],
    pub mods: [u8; 5],
    pub last: u8,
}

const _: () = {
    assert!(core::mem::size_of::<WeaponModSlot>() == 16);
    assert!(core::mem::size_of::<WeaponModDef>() == 56);
    assert!(core::mem::size_of::<WeaponBaseStats>() == 40);
    assert!(core::mem::size_of::<WeaponModResult>() == 44);
    assert!(core::mem::size_of::<WeaponModPreview>() == 100);
    assert!(core::mem::size_of::<WeaponMendChoice>() == 8);
    assert!(core::mem::size_of::<WeaponBagRow>() == 8);
    assert!(core::mem::size_of::<WeaponQuick>() == 16);
};

extern "C" {
    fn wp_mask_valid(mods: i32) -> i32;
    fn wp_slot_for(def: *const WeaponModDef, part: u16) -> i32;
    fn wp_fits(def: *const WeaponModDef, mods: i32, part: u16) -> i32;
    fn wp_apply(base: *const WeaponBaseStats, def: *const WeaponModDef, mods: i32, out: *mut WeaponModResult);
    fn wp_weight(base_weight: f32, def: *const WeaponModDef, mods: i32) -> f32;
    fn wp_value(base_value_at_cond: u32, def: *const WeaponModDef, mods: i32) -> u32;
    fn wp_night_vision(def: *const WeaponModDef, mods: i32, is_interior: i32, is_night: i32) -> i32;
    fn wp_scope_sway_radius(player_spread: f32, is_attacking: i32) -> f32;
    fn wp_preview(base: *const WeaponBaseStats, base_value_at_cond: u32, def: *const WeaponModDef, mods: i32, part: u16, out: *mut WeaponModPreview);
    fn wp_bag_same_row(a: *const WeaponBagRow, b: *const WeaponBagRow, is_weapon: i32) -> i32;
    fn wp_bag_find(rows: *const WeaponBagRow, count: u16, capacity: u16, item: u16, mods: u8, cond_q: u16, is_weapon: i32) -> i32;
    fn wp_bag_attach(rows: *mut WeaponBagRow, count: *mut u16, capacity: u16, def: *const WeaponModDef, weapon_row: i32, part_row: i32, out_weapon_row: *mut i32) -> i32;
    fn wp_bag_pick_mend_donor(rows: *const WeaponBagRow, count: u16, capacity: u16, target_row: i32, out: *mut WeaponMendChoice);
    fn wp_bag_mend(rows: *mut WeaponBagRow, count: *mut u16, capacity: u16, target_row: i32, donor_row: i32, repaired_cond_q: u16, confirm_lose_mods: i32, confirm_lose_hand: i32, out_target_row: *mut i32) -> i32;
    fn wp_quick_pick(q: *const WeaponQuick, weapon: u16, mods: i32) -> i32;
    fn wp_quick_on_mod_change(q: *mut WeaponQuick, weapon: u16, old_mods: i32, new_mods: i32) -> i32;
}

pub fn mask_valid(mods: i32) -> bool {
    unsafe { wp_mask_valid(mods) != 0 }
}

pub fn slot_for(def: &WeaponModDef, part: u16) -> Option<usize> {
    let s = unsafe { wp_slot_for(def, part) };
    (0..3).contains(&s).then_some(s as usize)
}

pub fn fits(def: &WeaponModDef, mods: i32, part: u16) -> bool {
    unsafe { wp_fits(def, mods, part) != 0 }
}

pub fn apply(base: &WeaponBaseStats, def: &WeaponModDef, mods: i32) -> WeaponModResult {
    let mut out = WeaponModResult::default();
    unsafe { wp_apply(base, def, mods, &mut out) };
    out
}

pub fn weight(base_weight: f32, def: &WeaponModDef, mods: i32) -> f32 {
    unsafe { wp_weight(base_weight, def, mods) }
}

pub fn value(base_value_at_cond: u32, def: &WeaponModDef, mods: i32) -> u32 {
    unsafe { wp_value(base_value_at_cond, def, mods) }
}

pub fn night_vision(def: &WeaponModDef, mods: i32, is_interior: bool, is_night: bool) -> bool {
    unsafe { wp_night_vision(def, mods, i32::from(is_interior), i32::from(is_night)) != 0 }
}

pub fn scope_sway_radius(player_spread: f32, is_attacking: bool) -> f32 {
    unsafe { wp_scope_sway_radius(player_spread, i32::from(is_attacking)) }
}

pub fn preview(base: &WeaponBaseStats, base_value_at_cond: u32, def: &WeaponModDef, mods: i32, part: u16) -> WeaponModPreview {
    let mut out = WeaponModPreview::default();
    unsafe { wp_preview(base, base_value_at_cond, def, mods, part, &mut out) };
    out
}

pub fn bag_same_row(a: &WeaponBagRow, b: &WeaponBagRow, is_weapon: bool) -> bool {
    unsafe { wp_bag_same_row(a, b, i32::from(is_weapon)) != 0 }
}

pub fn bag_find(rows: &[WeaponBagRow], item: u16, mods: u8, cond_q: u16, is_weapon: bool) -> Option<usize> {
    let idx = unsafe { wp_bag_find(rows.as_ptr(), rows.len() as u16, rows.len() as u16, item, mods, cond_q, i32::from(is_weapon)) };
    (idx >= 0).then_some(idx as usize)
}

pub struct Bag {
    pub rows: Vec<WeaponBagRow>,
    pub capacity: usize,
}

impl Bag {
    pub fn new(capacity: usize) -> Self {
        Self { rows: Vec::with_capacity(capacity), capacity }
    }

    pub fn attach(&mut self, def: &WeaponModDef, weapon_row: usize, part_row: usize) -> Option<usize> {
        let mut count = self.rows.len() as u16;
        self.rows.resize(self.capacity, WeaponBagRow::default());
        let mut out_row = -1i32;
        let ok = unsafe {
            wp_bag_attach(
                self.rows.as_mut_ptr(),
                &mut count,
                self.capacity as u16,
                def,
                weapon_row as i32,
                part_row as i32,
                &mut out_row,
            )
        };
        self.rows.truncate(count as usize);
        (ok != 0 && out_row >= 0).then_some(out_row as usize)
    }

    pub fn pick_mend_donor(&self, target_row: usize) -> WeaponMendChoice {
        let mut out = WeaponMendChoice::default();
        unsafe { wp_bag_pick_mend_donor(self.rows.as_ptr(), self.rows.len() as u16, self.capacity as u16, target_row as i32, &mut out) };
        out
    }

    pub fn mend(&mut self, target_row: usize, donor_row: usize, repaired_cond_q: u16, confirm_lose_mods: bool, confirm_lose_hand: bool) -> Option<usize> {
        let mut count = self.rows.len() as u16;
        self.rows.resize(self.capacity, WeaponBagRow::default());
        let mut out_row = -1i32;
        let ok = unsafe {
            wp_bag_mend(
                self.rows.as_mut_ptr(),
                &mut count,
                self.capacity as u16,
                target_row as i32,
                donor_row as i32,
                repaired_cond_q,
                i32::from(confirm_lose_mods),
                i32::from(confirm_lose_hand),
                &mut out_row,
            )
        };
        self.rows.truncate(count as usize);
        (ok != 0 && out_row >= 0).then_some(out_row as usize)
    }
}

pub fn quick_pick(q: &WeaponQuick, weapon: u16, mods: i32) -> Option<usize> {
    let idx = unsafe { wp_quick_pick(q, weapon, mods) };
    (0..5).contains(&idx).then_some(idx as usize)
}

pub fn quick_on_mod_change(q: &mut WeaponQuick, weapon: u16, old_mods: i32, new_mods: i32) -> bool {
    unsafe { wp_quick_on_mod_change(q, weapon, old_mods, new_mods) != 0 }
}
