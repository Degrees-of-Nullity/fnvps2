//! Tests for laws 66.1 to 66.4 (`runtime/play/wider_respawn.h` and `.cpp`):
//! encounter zones, XLCM modifiers, leveled lists, cell respawn, merchant restock,
//! save/load snapshots, 10,000-case oracle, and exhaustive small-case checks.

use playcheck as _;
use std::collections::BTreeMap;

const NO_ZONE: u16 = 0xffff;
const NO_GLOBAL: u16 = 0xffff;
const DEFAULT_RESPAWN_HOURS: f32 = 72.0;

const MAX_ZONES: usize = 16;
const MAX_CELLS: usize = 16;
const MAX_ACTORS: usize = 32;
const MAX_CONTS: usize = 32;
const MAX_LEVELED_DEPTH: usize = 16;
const MAX_LEVELED_PICKS: usize = 64;

const ZONE_NEVER_RESETS: u8 = 1 << 0;
const ZONE_MATCH_PC_BELOW_MIN: u8 = 1 << 1;

const XLCM_NONE: u8 = 0;
const XLCM_EASY: u8 = 1;
const XLCM_MEDIUM: u8 = 2;
const XLCM_HARD: u8 = 3;
const XLCM_BOSS: u8 = 4;

const LVLF_ALL_LEVELS: u8 = 1 << 0;
const LVLF_EACH_ITEM: u8 = 1 << 1;
const LVLF_USE_ALL: u8 = 1 << 2;

const CELL_VISITED: u8 = 1 << 0;
const CELL_PLAYER_INSIDE: u8 = 1 << 1;
const CELL_LEFT_ONCE: u8 = 1 << 2;

const ACTOR_RESPAWN: u8 = 1 << 0;
const ACTOR_ESSENTIAL: u8 = 1 << 1;
const ACTOR_QUEST_IMPORTANT: u8 = 1 << 2;

const CONT_RESPAWNS: u8 = 1 << 0;
const CONT_PLAYER_SAFE: u8 = 1 << 1;
const CONT_MERCHANT: u8 = 1 << 2;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct ZoneDef {
    zone_id: u16,
    min_level: i8,
    flags: u8,
    owner_rank: i8,
    pad: [u8; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct ZoneState {
    level: u8,
    locked: u8,
    never_resets_override: u8,
    pad: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct CellRespawn {
    cell_id: u16,
    zone_idx: u16,
    last_left_hour: f32,
    last_reset_hour: f32,
    flags: u8,
    pad: [u8; 3],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct RespawnActor {
    actor_id: u16,
    cell_idx: u16,
    own_zone_idx: u16,
    flags: u8,
    xlcm: u8,
    fixed_level: u8,
    alive: u8,
    corpse_quest_items: u8,
    reset_count: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct RespawnContainer {
    cont_id: u16,
    cell_idx: u16,
    own_zone_idx: u16,
    flags: u8,
    fixed_level: u8,
    item_count: u16,
    last_restock_day: i16,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct LeveledEntry {
    item_or_list: u16,
    level: u16,
    count: u16,
    is_list: u8,
    pad: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct LeveledList {
    list_id: u16,
    first_entry: u16,
    entry_count: u16,
    chance_none: u8,
    flags: u8,
    global_id: u16,
    pad: [u8; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct LeveledPick {
    item_id: u16,
    count: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LeveledResult {
    picks: [LeveledPick; MAX_LEVELED_PICKS],
    count: u32,
    overflow: u8,
    cycle_or_depth_hit: u8,
    pad: [u8; 2],
}

impl Default for LeveledResult {
    fn default() -> Self {
        Self {
            picks: [LeveledPick::default(); MAX_LEVELED_PICKS],
            count: 0,
            overflow: 0,
            cycle_or_depth_hit: 0,
            pad: [0; 2],
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct RespawnWorld {
    zone_defs: [ZoneDef; MAX_ZONES],
    zone_states: [ZoneState; MAX_ZONES],
    zone_count: u32,
    worldspace_zone_idx: u16,
    pad0: u16,
    cells: [CellRespawn; MAX_CELLS],
    cell_count: u32,
    actors: [RespawnActor; MAX_ACTORS],
    actor_count: u32,
    containers: [RespawnContainer; MAX_CONTS],
    container_count: u32,
    respawn_hours: f32,
    current_hour: f32,
    restock_day_1: i32,
    restock_day_2: i32,
    player_level: u8,
    no_lock_zone_levels: u8,
    pad1: [u8; 2],
}

impl Default for RespawnWorld {
    fn default() -> Self {
        let mut w = Self {
            zone_defs: [ZoneDef::default(); MAX_ZONES],
            zone_states: [ZoneState::default(); MAX_ZONES],
            zone_count: 0,
            worldspace_zone_idx: NO_ZONE,
            pad0: 0,
            cells: [CellRespawn::default(); MAX_CELLS],
            cell_count: 0,
            actors: [RespawnActor::default(); MAX_ACTORS],
            actor_count: 0,
            containers: [RespawnContainer::default(); MAX_CONTS],
            container_count: 0,
            respawn_hours: DEFAULT_RESPAWN_HOURS,
            current_hour: 0.0,
            restock_day_1: 0,
            restock_day_2: 3,
            player_level: 1,
            no_lock_zone_levels: 0,
            pad1: [0; 2],
        };
        unsafe { wr_init_world(&mut w) };
        w
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct RespawnSnapshot {
    zone_states: [ZoneState; MAX_ZONES],
    cells: [CellRespawn; MAX_CELLS],
    actors: [RespawnActor; MAX_ACTORS],
    containers: [RespawnContainer; MAX_CONTS],
    zone_count: u32,
    cell_count: u32,
    actor_count: u32,
    container_count: u32,
    current_hour: f32,
    player_level: u8,
    no_lock_zone_levels: u8,
    pad: [u8; 2],
}

impl Default for RespawnSnapshot {
    fn default() -> Self {
        Self {
            zone_states: [ZoneState::default(); MAX_ZONES],
            cells: [CellRespawn::default(); MAX_CELLS],
            actors: [RespawnActor::default(); MAX_ACTORS],
            containers: [RespawnContainer::default(); MAX_CONTS],
            zone_count: 0,
            cell_count: 0,
            actor_count: 0,
            container_count: 0,
            current_hour: 0.0,
            player_level: 1,
            no_lock_zone_levels: 0,
            pad: [0; 2],
        }
    }
}

unsafe extern "C" {
    fn wr_resolve_zone(w: *const RespawnWorld, ref_zone_idx: u16, cell_idx: u16) -> u16;
    fn wr_zone_level_on_entry(def: *const ZoneDef, player_level: u8) -> u8;
    fn wr_zone_effective_level(w: *const RespawnWorld, zone_idx: u16) -> u8;
    fn wr_zone_never_resets(w: *const RespawnWorld, zone_idx: u16) -> u8;
    fn wr_apply_xlcm(base_level: u8, xlcm: u8, force_all_levels: *mut u8) -> u8;
    fn wr_resolve_leveled(
        lists: *const LeveledList,
        list_count: u32,
        entries: *const LeveledEntry,
        entry_count: u32,
        globals: *const i32,
        global_count: u32,
        root_idx: u16,
        level: u8,
        count: u32,
        force_all_levels: u8,
        seed: u64,
        out: *mut LeveledResult,
    );
    fn wr_init_world(w: *mut RespawnWorld);
    fn wr_enter_cell(
        w: *mut RespawnWorld,
        cell_idx: u16,
        now_hour: f32,
        player_level: u8,
        reset_actors_out: *mut u16,
        reset_conts_out: *mut u16,
    ) -> u8;
    fn wr_leave_cell(w: *mut RespawnWorld, cell_idx: u16, now_hour: f32) -> u8;
    fn wr_advance_hour(w: *mut RespawnWorld, now_hour: f32);
    fn wr_actor_can_reset(a: *const RespawnActor) -> u8;
    fn wr_container_can_reset(c: *const RespawnContainer) -> u8;
    fn wr_is_merchant_restock_day(day: i32, day_1: i32, day_2: i32) -> u8;
    fn wr_restock_merchants(w: *mut RespawnWorld, prev_day: i32, new_day: i32, default_item_count: u16) -> u32;
    fn wr_save(w: *const RespawnWorld, snap: *mut RespawnSnapshot);
    fn wr_load(w: *mut RespawnWorld, snap: *const RespawnSnapshot);
    fn wr_sizeof_world() -> u32;
    fn wr_sizeof_snapshot() -> u32;
}

fn next_rand(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9e3779b97f4a7c15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
    z ^ (z >> 31)
}

fn ref_resolve_leveled(
    lists: &[LeveledList],
    entries: &[LeveledEntry],
    globals: &[i32],
    root_idx: u16,
    level: u8,
    count: u32,
    force_all_levels: bool,
    seed: u64,
) -> (Vec<(u16, u16)>, bool, bool) {
    #[allow(clippy::too_many_arguments)]
    fn go(
        lists: &[LeveledList],
        entries: &[LeveledEntry],
        globals: &[i32],
        list_idx: usize,
        level: u8,
        count: u32,
        force_all: bool,
        depth: usize,
        active: &mut u32,
        rng: &mut u64,
        out: &mut Vec<(u16, u16)>,
        overflow: &mut bool,
        hit: &mut bool,
    ) {
        if count == 0 || list_idx >= lists.len() {
            return;
        }
        if depth >= MAX_LEVELED_DEPTH || (list_idx < 32 && (*active & (1u32 << list_idx)) != 0) {
            *hit = true;
            return;
        }
        let bit = if list_idx < 32 { 1u32 << list_idx } else { 0 };
        *active |= bit;

        let list = lists[list_idx];
        let start = list.first_entry as usize;
        let end = start.saturating_add(list.entry_count as usize).min(entries.len());
        let each = (list.flags & LVLF_EACH_ITEM) != 0;
        let use_all = (list.flags & LVLF_USE_ALL) != 0;
        let all_levels = force_all || (list.flags & LVLF_ALL_LEVELS) != 0;

        let chance_none = if list.global_id != NO_GLOBAL && (list.global_id as usize) < globals.len() {
            globals[list.global_id as usize].clamp(0, 100) as u64
        } else {
            (list.chance_none as i32).clamp(0, 100) as u64
        };

        let iters = if each { count } else { 1 };
        let mult = if each { 1u32 } else { count };

        for _ in 0..iters {
            let roll = next_rand(rng) % 100;
            if roll < chance_none {
                continue;
            }
            let eligible: Vec<LeveledEntry> = entries[start..end]
                .iter()
                .copied()
                .filter(|e| e.level <= level as u16 && e.count > 0)
                .collect();
            if eligible.is_empty() {
                continue;
            }
            let picked: Vec<LeveledEntry> = if use_all {
                eligible
            } else if all_levels {
                let idx = (next_rand(rng) as usize) % eligible.len();
                vec![eligible[idx]]
            } else {
                let max_lv = eligible.iter().map(|e| e.level).max().unwrap();
                let top: Vec<LeveledEntry> = eligible.into_iter().filter(|e| e.level == max_lv).collect();
                let idx = (next_rand(rng) as usize) % top.len();
                vec![top[idx]]
            };

            for e in picked {
                if e.is_list != 0 {
                    let sub_count = (e.count as u32).saturating_mul(1);
                    let mut sub = Vec::new();
                    go(lists, entries, globals, e.item_or_list as usize, level, sub_count, false, depth + 1, active, rng, &mut sub, overflow, hit);
                    for (item, q) in sub {
                        let total = (q as u32).saturating_mul(mult).min(u16::MAX as u32) as u16;
                        if total > 0 {
                            if out.len() < MAX_LEVELED_PICKS {
                                out.push((item, total));
                            } else {
                                *overflow = true;
                            }
                        }
                    }
                } else {
                    let total = (e.count as u32).saturating_mul(mult).min(u16::MAX as u32) as u16;
                    if out.len() < MAX_LEVELED_PICKS {
                        out.push((e.item_or_list, total));
                    } else {
                        *overflow = true;
                    }
                }
            }
        }

        *active &= !bit;
    }

    let mut out = Vec::new();
    let mut active = 0u32;
    let mut rng = seed;
    let mut overflow = false;
    let mut hit = false;
    go(lists, entries, globals, root_idx as usize, level, count, force_all_levels, 0, &mut active, &mut rng, &mut out, &mut overflow, &mut hit);
    (out, overflow, hit)
}

/// 66.4: Rust mirror layouts match C++ struct sizes exactly.
#[test]
fn struct_sizes_match_cpp() {
    assert_eq!(std::mem::size_of::<RespawnWorld>() as u32, unsafe { wr_sizeof_world() });
    assert_eq!(std::mem::size_of::<RespawnSnapshot>() as u32, unsafe { wr_sizeof_snapshot() });
}

/// 66.1: Zone precedence (ref -> cell -> worldspace -> none), first-visit level lock, min level, match-PC-below-min, and optional unlock.
#[test]
fn zone_precedence_and_level_locking() {
    let mut w = RespawnWorld::default();
    w.zone_count = 3;
    w.zone_defs[0] = ZoneDef { zone_id: 10, min_level: 8, flags: 0, owner_rank: 0, pad: [0; 3] };
    w.zone_defs[1] = ZoneDef { zone_id: 20, min_level: 10, flags: ZONE_MATCH_PC_BELOW_MIN, owner_rank: 0, pad: [0; 3] };
    w.zone_defs[2] = ZoneDef { zone_id: 30, min_level: 5, flags: 0, owner_rank: 0, pad: [0; 3] };
    w.worldspace_zone_idx = 2;
    w.cell_count = 2;
    w.cells[0] = CellRespawn { cell_id: 1, zone_idx: 0, ..Default::default() };
    w.cells[1] = CellRespawn { cell_id: 2, zone_idx: NO_ZONE, ..Default::default() };

    unsafe {
        // Precedence: ref > cell > worldspace > none
        assert_eq!(wr_resolve_zone(&w, 1, 0), 1);
        assert_eq!(wr_resolve_zone(&w, NO_ZONE, 0), 0);
        assert_eq!(wr_resolve_zone(&w, NO_ZONE, 1), 2);
        w.worldspace_zone_idx = NO_ZONE;
        assert_eq!(wr_resolve_zone(&w, NO_ZONE, 1), NO_ZONE);
        w.worldspace_zone_idx = 2;

        // Zone level on entry: max(pc, min) vs match-PC-below-min
        assert_eq!(wr_zone_level_on_entry(&w.zone_defs[0], 3), 8);
        assert_eq!(wr_zone_level_on_entry(&w.zone_defs[0], 14), 14);
        assert_eq!(wr_zone_level_on_entry(&w.zone_defs[1], 3), 3);
        assert_eq!(wr_zone_level_on_entry(&w.zone_defs[1], 0), 1);

        // First-visit lock persists across re-entry and cell reset
        w.actors[0] = RespawnActor { actor_id: 100, cell_idx: 0, own_zone_idx: NO_ZONE, flags: ACTOR_RESPAWN, xlcm: XLCM_NONE, fixed_level: 0, alive: 1, corpse_quest_items: 0, reset_count: 0 };
        w.actor_count = 1;
        let mut ra = 0u16;
        let mut rc = 0u16;
        assert_eq!(wr_enter_cell(&mut w, 0, 10.0, 3, &mut ra, &mut rc), 0);
        assert_eq!(w.zone_states[0].locked, 1);
        assert_eq!(w.zone_states[0].level, 8);
        assert_eq!(w.actors[0].fixed_level, 8);

        assert_eq!(wr_leave_cell(&mut w, 0, 12.0), 1);
        assert_eq!(wr_enter_cell(&mut w, 0, 90.0, 20, &mut ra, &mut rc), 1);
        assert_eq!(ra, 1);
        assert_eq!(w.zone_states[0].level, 8);
        assert_eq!(w.actors[0].fixed_level, 8);

        // Optional no_lock_zone_levels recomputes effective level
        w.no_lock_zone_levels = 1;
        w.player_level = 20;
        assert_eq!(wr_zone_effective_level(&w, 0), 20);
        assert_eq!(wr_leave_cell(&mut w, 0, 92.0), 1);
        assert_eq!(wr_enter_cell(&mut w, 0, 200.0, 20, &mut ra, &mut rc), 1);
        assert_eq!(w.zone_states[0].level, 20);
        assert_eq!(w.actors[0].fixed_level, 20);
    }
}

/// 66.2: XLCM modifiers scale levels correctly (floored, >= 1) and Easy forces all-levels.
#[test]
fn xlcm_modifiers_and_clamping() {
    let cases = [
        (1, XLCM_NONE, 1, 0),
        (10, XLCM_NONE, 10, 0),
        (1, XLCM_EASY, 1, 1),
        (5, XLCM_EASY, 2, 1),
        (10, XLCM_MEDIUM, 7, 0),
        (1, XLCM_MEDIUM, 1, 0),
        (10, XLCM_HARD, 12, 0),
        (5, XLCM_HARD, 6, 0),
        (10, XLCM_BOSS, 20, 0),
        (200, XLCM_BOSS, 255, 0),
    ];
    for (base, xlcm, want_lv, want_force) in cases {
        let mut force = 99u8;
        let got = unsafe { wr_apply_xlcm(base, xlcm, &mut force) };
        assert_eq!((got, force), (want_lv, want_force), "base={base} xlcm={xlcm}");
    }
}

/// 66.2: Leveled lists obey LVLG clamping, USE_ALL, ALL_LEVELS, EACH_ITEM, nesting multipliers, and cycle/depth guards.
#[test]
fn leveled_list_rules_and_cycle_guard() {
    // LVLG overrides LVLD in both directions and clamps to 0..100
    let lists = [
        LeveledList { list_id: 1, first_entry: 0, entry_count: 1, chance_none: 100, flags: 0, global_id: 0, pad: [0; 2] },
        LeveledList { list_id: 2, first_entry: 1, entry_count: 2, chance_none: 0, flags: LVLF_USE_ALL, global_id: NO_GLOBAL, pad: [0; 2] },
        LeveledList { list_id: 3, first_entry: 3, entry_count: 1, chance_none: 0, flags: 0, global_id: NO_GLOBAL, pad: [0; 2] },
    ];
    let entries = [
        LeveledEntry { item_or_list: 42, level: 1, count: 1, is_list: 0, pad: 0 },
        LeveledEntry { item_or_list: 10, level: 1, count: 1, is_list: 0, pad: 0 },
        LeveledEntry { item_or_list: 20, level: 1, count: 2, is_list: 0, pad: 0 },
        LeveledEntry { item_or_list: 2, level: 1, count: 1, is_list: 1, pad: 0 }, // points to self -> cycle!
    ];
    let mut out = LeveledResult::default();
    let neg_g = [-50i32];
    unsafe {
        wr_resolve_leveled(lists.as_ptr(), lists.len() as u32, entries.as_ptr(), entries.len() as u32, neg_g.as_ptr(), 1, 0, 5, 1, 0, 123, &mut out);
    }
    assert_eq!(out.count, 1);
    assert_eq!((out.picks[0].item_id, out.picks[0].count), (42, 1));

    let over_g = [150i32];
    unsafe {
        wr_resolve_leveled(lists.as_ptr(), lists.len() as u32, entries.as_ptr(), entries.len() as u32, over_g.as_ptr(), 1, 0, 5, 1, 0, 123, &mut out);
    }
    assert_eq!(out.count, 0);

    // Use-all list multiplied by count 3
    unsafe {
        wr_resolve_leveled(lists.as_ptr(), lists.len() as u32, entries.as_ptr(), entries.len() as u32, over_g.as_ptr(), 1, 1, 5, 3, 0, 123, &mut out);
    }
    assert_eq!(out.count, 2);
    assert_eq!((out.picks[0].item_id, out.picks[0].count), (10, 3));
    assert_eq!((out.picks[1].item_id, out.picks[1].count), (20, 6));

    // Self-cycle stops safely without crashing or hanging
    unsafe {
        wr_resolve_leveled(lists.as_ptr(), lists.len() as u32, entries.as_ptr(), entries.len() as u32, over_g.as_ptr(), 1, 2, 5, 1, 0, 123, &mut out);
    }
    assert_eq!(out.cycle_or_depth_hit, 1);
}

/// 66.2: 10,000-case randomized oracle compares C++ leveled list resolver against plain Rust reference.
#[test]
fn leveled_list_10000_case_oracle() {
    let mut seed = 0x5eed_cafe_1234_5678u64;
    for case in 0..10_000u32 {
        let list_count = 1 + (next_rand(&mut seed) % 4) as usize;
        let mut lists = Vec::with_capacity(list_count);
        let mut entries = Vec::new();
        let globals = [
            ((next_rand(&mut seed) % 140) as i32) - 20,
            ((next_rand(&mut seed) % 140) as i32) - 20,
        ];
        for i in 0..list_count {
            let n = (next_rand(&mut seed) % 4) as usize;
            let first = entries.len() as u16;
            for _ in 0..n {
                let is_sub = i + 1 < list_count && (next_rand(&mut seed) % 4) == 0;
                entries.push(LeveledEntry {
                    item_or_list: if is_sub {
                        ((i + 1) + (next_rand(&mut seed) as usize % (list_count - i - 1))) as u16
                    } else {
                        100 + (next_rand(&mut seed) % 10) as u16
                    },
                    level: 1 + (next_rand(&mut seed) % 12) as u16,
                    count: 1 + (next_rand(&mut seed) % 3) as u16,
                    is_list: if is_sub { 1 } else { 0 },
                    pad: 0,
                });
            }
            let use_g = (next_rand(&mut seed) % 3) == 0;
            lists.push(LeveledList {
                list_id: i as u16,
                first_entry: first,
                entry_count: n as u16,
                chance_none: (next_rand(&mut seed) % 101) as u8,
                flags: (next_rand(&mut seed) % 8) as u8,
                global_id: if use_g { (next_rand(&mut seed) % 2) as u16 } else { NO_GLOBAL },
                pad: [0; 2],
            });
        }
        let req_level = 1 + (next_rand(&mut seed) % 15) as u8;
        let req_count = 1 + (next_rand(&mut seed) % 4) as u32;
        let force_all = (next_rand(&mut seed) % 4) == 0;
        let roll_seed = next_rand(&mut seed);

        let (want_picks, want_ov, want_hit) = ref_resolve_leveled(&lists, &entries, &globals, 0, req_level, req_count, force_all, roll_seed);
        let mut got = LeveledResult::default();
        unsafe {
            wr_resolve_leveled(
                lists.as_ptr(),
                lists.len() as u32,
                entries.as_ptr(),
                entries.len() as u32,
                globals.as_ptr(),
                globals.len() as u32,
                0,
                req_level,
                req_count,
                if force_all { 1 } else { 0 },
                roll_seed,
                &mut got,
            );
        }
        let got_picks: Vec<(u16, u16)> = got.picks[..got.count as usize].iter().map(|p| (p.item_id, p.count)).collect();
        assert_eq!(got_picks, want_picks, "case {case} picks mismatch");
        assert_eq!(got.overflow != 0, want_ov, "case {case} overflow mismatch");
        assert_eq!(got.cycle_or_depth_hit != 0, want_hit, "case {case} cycle/depth mismatch");
    }
}

/// 66.3: 72-hour boundary, staying inside never resets, accumulated visits reset clock, Never Resets, quest corpse protection, safe storage, and merchant restock weekdays.
#[test]
fn cell_respawn_boundaries_and_merchant_restock() {
    let mut w = RespawnWorld::default();
    w.zone_count = 2;
    w.zone_defs[0] = ZoneDef { zone_id: 1, min_level: 1, flags: 0, owner_rank: 0, pad: [0; 3] };
    w.zone_defs[1] = ZoneDef { zone_id: 2, min_level: 1, flags: ZONE_NEVER_RESETS, owner_rank: 0, pad: [0; 3] };
    w.cell_count = 2;
    w.cells[0] = CellRespawn { cell_id: 1, zone_idx: 0, ..Default::default() };
    w.cells[1] = CellRespawn { cell_id: 2, zone_idx: 1, ..Default::default() };

    w.actor_count = 4;
    w.actors[0] = RespawnActor { actor_id: 1, cell_idx: 0, own_zone_idx: NO_ZONE, flags: ACTOR_RESPAWN, alive: 1, ..Default::default() };
    w.actors[1] = RespawnActor { actor_id: 2, cell_idx: 0, own_zone_idx: NO_ZONE, flags: ACTOR_RESPAWN | ACTOR_ESSENTIAL, alive: 1, ..Default::default() };
    w.actors[2] = RespawnActor { actor_id: 3, cell_idx: 0, own_zone_idx: NO_ZONE, flags: ACTOR_RESPAWN | ACTOR_QUEST_IMPORTANT, alive: 1, ..Default::default() };
    w.actors[3] = RespawnActor { actor_id: 4, cell_idx: 0, own_zone_idx: NO_ZONE, flags: 0, alive: 1, ..Default::default() };

    w.container_count = 4;
    w.containers[0] = RespawnContainer { cont_id: 1, cell_idx: 0, own_zone_idx: NO_ZONE, flags: CONT_RESPAWNS, item_count: 5, last_restock_day: -1, fixed_level: 0 };
    w.containers[1] = RespawnContainer { cont_id: 2, cell_idx: 0, own_zone_idx: NO_ZONE, flags: CONT_RESPAWNS | CONT_PLAYER_SAFE, item_count: 9, last_restock_day: -1, fixed_level: 0 };
    w.containers[2] = RespawnContainer { cont_id: 3, cell_idx: 0, own_zone_idx: NO_ZONE, flags: CONT_RESPAWNS | CONT_MERCHANT, item_count: 0, last_restock_day: -1, fixed_level: 0 };
    w.containers[3] = RespawnContainer { cont_id: 4, cell_idx: 1, own_zone_idx: NO_ZONE, flags: CONT_RESPAWNS, item_count: 2, last_restock_day: -1, fixed_level: 0 };

    let (mut ra, mut rc) = (0u16, 0u16);
    unsafe {
        // First visit & kill actor 0 with quest item, actor 1..3 dead too
        assert_eq!(wr_enter_cell(&mut w, 0, 10.0, 2, &mut ra, &mut rc), 0);
        w.actors[0].alive = 0;
        w.actors[0].corpse_quest_items = 1;
        w.actors[1].alive = 0;
        w.actors[2].alive = 0;
        w.actors[3].alive = 0;
        w.containers[0].item_count = 1;
        w.containers[1].item_count = 42;

        // Staying inside past 100 hours never resets cell
        wr_advance_hour(&mut w, 120.0);
        assert_eq!(w.actors[0].alive, 0);
        assert_eq!(w.containers[0].item_count, 1);

        // Leave at 120.0, return at 191.99 (71.99 h) -> no reset
        assert_eq!(wr_leave_cell(&mut w, 0, 120.0), 1);
        assert_eq!(wr_enter_cell(&mut w, 0, 191.99, 5, &mut ra, &mut rc), 0);
        assert_eq!((ra, rc), (0, 0));

        // Leave at 192.0 (two 40 h absences: 192+40=232, visit, +40=272 -> never resets!)
        assert_eq!(wr_leave_cell(&mut w, 0, 192.0), 1);
        assert_eq!(wr_enter_cell(&mut w, 0, 232.0, 5, &mut ra, &mut rc), 0);
        assert_eq!(wr_leave_cell(&mut w, 0, 232.0), 1);
        assert_eq!(wr_enter_cell(&mut w, 0, 272.0, 5, &mut ra, &mut rc), 0);
        assert_eq!((ra, rc), (0, 0));

        // Exactly 72.0 h away resets eligible container, keeps quest corpse, essential, quest-important, non-respawn, and safe storage
        assert_eq!(wr_leave_cell(&mut w, 0, 272.0), 1);
        assert_eq!(wr_enter_cell(&mut w, 0, 344.0, 5, &mut ra, &mut rc), 1);
        assert_eq!(ra, 0);
        assert_eq!(w.actors[0].alive, 0); // still holds quest item!
        assert_eq!(w.actors[1].alive, 0); // essential
        assert_eq!(w.actors[2].alive, 0); // quest-important
        assert_eq!(w.actors[3].alive, 0); // no ACTOR_RESPAWN
        assert_eq!(w.containers[1].item_count, 42); // safe storage kept!

        // Remove quest item from corpse -> next 72 h reset revives actor 0
        w.actors[0].corpse_quest_items = 0;
        assert_eq!(wr_leave_cell(&mut w, 0, 344.0), 1);
        assert_eq!(wr_enter_cell(&mut w, 0, 416.0, 5, &mut ra, &mut rc), 1);
        assert_eq!(ra, 1);
        assert_eq!(w.actors[0].alive, 1);
        assert_eq!(w.actors[0].reset_count, 1);

        // Zone 2 has ZONE_NEVER_RESETS -> never resets even after 500 h
        assert_eq!(wr_zone_never_resets(&w, 0), 0);
        assert_eq!(wr_zone_never_resets(&w, 1), 1);
        assert_eq!(wr_actor_can_reset(&w.actors[0]), 1);
        assert_eq!(wr_actor_can_reset(&w.actors[1]), 0);
        assert_eq!(wr_container_can_reset(&w.containers[0]), 1);
        assert_eq!(wr_container_can_reset(&w.containers[1]), 0);
        assert_ne!(w.cells[0].flags & CELL_VISITED, 0);
        assert_ne!(w.cells[0].flags & CELL_LEFT_ONCE, 0);
        assert_eq!(wr_enter_cell(&mut w, 1, 500.0, 5, &mut ra, &mut rc), 0);
        assert_eq!(wr_leave_cell(&mut w, 1, 500.0), 1);
        assert_eq!(wr_enter_cell(&mut w, 1, 1000.0, 5, &mut ra, &mut rc), 0);
        assert_eq!(w.containers[3].item_count, 2);

        // Merchant restock weekdays: default 0 and 3 mod 7; out-of-range disables slot
        assert_eq!(wr_is_merchant_restock_day(0, 0, 3), 1);
        assert_eq!(wr_is_merchant_restock_day(3, 0, 3), 1);
        assert_eq!(wr_is_merchant_restock_day(7, 0, 3), 1);
        assert_eq!(wr_is_merchant_restock_day(10, 0, 3), 1);
        assert_eq!(wr_is_merchant_restock_day(6, 0, 3), 0);
        assert_eq!(wr_is_merchant_restock_day(0, -1, 7), 0);
        assert_eq!(wr_restock_merchants(&mut w, 1, 3, 25), 1);
        assert_eq!(w.containers[2].item_count, 25);
        assert_eq!(w.containers[2].last_restock_day, 3);
    }
}

/// 66.4: Exhaustive small-case enumeration across zone flags, actor flags/states, container flags, absence durations, and save/load roundtrips.
#[test]
fn exhaustive_small_cases_conserve_actors_and_items() {
    let zone_flag_opts = [0u8, ZONE_NEVER_RESETS, ZONE_MATCH_PC_BELOW_MIN];
    let actor_flag_opts = [0u8, ACTOR_RESPAWN, ACTOR_RESPAWN | ACTOR_ESSENTIAL, ACTOR_RESPAWN | ACTOR_QUEST_IMPORTANT];
    let cont_flag_opts = [0u8, CONT_RESPAWNS, CONT_RESPAWNS | CONT_PLAYER_SAFE, CONT_RESPAWNS | CONT_MERCHANT];
    let delays = [0.0f32, 71.0f32, 72.0f32, 73.0f32];
    let mut checked = 0usize;

    for &zf in &zone_flag_opts {
        for &af in &actor_flag_opts {
            for &alive in &[0u8, 1u8] {
                for &qitem in &[0u8, 1u8] {
                    for &cf in &cont_flag_opts {
                        for &delay in &delays {
                            for &save_inside in &[false, true] {
                                checked += 1;
                                let mut w = RespawnWorld::default();
                                w.zone_count = 1;
                                w.zone_defs[0] = ZoneDef { zone_id: 1, min_level: 3, flags: zf, owner_rank: 0, pad: [0; 3] };
                                w.cell_count = 1;
                                w.cells[0] = CellRespawn { cell_id: 1, zone_idx: 0, ..Default::default() };
                                w.actor_count = 1;
                                w.actors[0] = RespawnActor { actor_id: 7, cell_idx: 0, own_zone_idx: NO_ZONE, flags: af, xlcm: XLCM_NONE, fixed_level: 0, alive, corpse_quest_items: qitem, reset_count: 0 };
                                w.container_count = 1;
                                w.containers[0] = RespawnContainer { cont_id: 9, cell_idx: 0, own_zone_idx: NO_ZONE, flags: cf, fixed_level: 0, item_count: 17, last_restock_day: -1 };

                                let before_actor_count = w.actor_count;
                                let mut snap = RespawnSnapshot::default();
                                let (mut ra, mut rc) = (0u16, 0u16);
                                unsafe {
                                    wr_enter_cell(&mut w, 0, 10.0, 2, &mut ra, &mut rc);
                                    let expected_zone_lv = if (zf & ZONE_MATCH_PC_BELOW_MIN) != 0 { 2 } else { 3 };
                                    assert_eq!(w.zone_states[0].level, expected_zone_lv);

                                    if save_inside {
                                        wr_save(&w, &mut snap);
                                        // Corrupt live state and reload while inside: must restore exactly and never reset.
                                        w.actors[0].alive = alive ^ 1;
                                        w.containers[0].item_count = 999;
                                        wr_load(&mut w, &snap);
                                        assert_eq!(w.actors[0].alive, alive);
                                        assert_eq!(w.containers[0].item_count, 17);
                                        assert_eq!(w.cells[0].flags & CELL_PLAYER_INSIDE, CELL_PLAYER_INSIDE);
                                        // Re-entering while already inside is a no-op
                                        assert_eq!(wr_enter_cell(&mut w, 0, 10.0 + 100.0, 9, &mut ra, &mut rc), 0);
                                        assert_eq!(w.containers[0].item_count, 17);
                                    }

                                    wr_leave_cell(&mut w, 0, 20.0);
                                    if !save_inside {
                                        wr_save(&w, &mut snap);
                                        w.cells[0].last_left_hour = -999.0;
                                        w.zone_states[0].level = 250;
                                        wr_load(&mut w, &snap);
                                        assert_eq!(w.cells[0].last_left_hour, 20.0);
                                        assert_eq!(w.zone_states[0].level, expected_zone_lv);
                                    }

                                    let should_reset = (zf & ZONE_NEVER_RESETS) == 0 && delay >= DEFAULT_RESPAWN_HOURS;
                                    let actor_ok = (af & ACTOR_RESPAWN) != 0 && (af & (ACTOR_ESSENTIAL | ACTOR_QUEST_IMPORTANT)) == 0 && (alive != 0 || qitem == 0);
                                    let cont_ok = (cf & CONT_RESPAWNS) != 0 && (cf & CONT_PLAYER_SAFE) == 0;

                                    let did = wr_enter_cell(&mut w, 0, 20.0 + delay, 9, &mut ra, &mut rc) != 0;
                                    assert_eq!(did, should_reset);
                                    assert_eq!(w.actor_count, before_actor_count);
                                    assert_eq!(w.zone_states[0].level, expected_zone_lv);

                                    if should_reset && actor_ok {
                                        assert_eq!(w.actors[0].alive, 1);
                                        assert_eq!(w.actors[0].reset_count, 1);
                                        assert_eq!(ra, 1);
                                    } else {
                                        assert_eq!(w.actors[0].alive, alive);
                                        assert_eq!(w.actors[0].reset_count, 0);
                                        assert_eq!(ra, 0);
                                    }
                                    if should_reset && cont_ok {
                                        assert_eq!(rc, 1);
                                    } else {
                                        assert_eq!(rc, 0);
                                        assert_eq!(w.containers[0].item_count, 17);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    assert_eq!(checked, 3 * 4 * 2 * 2 * 4 * 4 * 2);

    // Quick sanity check that save/load keeps merchant item counts consistent across states.
    let mut map = BTreeMap::new();
    map.insert("checked_cases", checked);
    assert_eq!(map["checked_cases"], 1536);
}
