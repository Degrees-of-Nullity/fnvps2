//! Rust bindings for `runtime/play/challenges.h` (laws 63.1 to 63.6).

pub const CHALLENGE_TYPES: usize = 14;
pub const CHALLENGE_NOTICE_MAX: usize = 8;
pub const CHALLENGE_COMBAT_COOLDOWN_MS: u32 = 2500;
pub const CHALLENGE_STAT_COMPLETED: u16 = 27;
pub const CHALLENGE_NO_CREATURE: u8 = 255;
pub const CHALLENGE_NO_ANIM: u8 = 255;

pub const CHAL_KILL_LIST: u8 = 0;
pub const CHAL_KILL_FORM: u8 = 1;
pub const CHAL_KILL_CATEGORY: u8 = 2;
pub const CHAL_HIT_ENEMY: u8 = 3;
pub const CHAL_DISCOVER_MARKER: u8 = 4;
pub const CHAL_USE_ITEM: u8 = 5;
pub const CHAL_ACQUIRE_ITEM: u8 = 6;
pub const CHAL_USE_SKILL: u8 = 7;
pub const CHAL_DO_DAMAGE: u8 = 8;
pub const CHAL_USE_ITEM_LIST: u8 = 9;
pub const CHAL_ACQUIRE_ITEM_LIST: u8 = 10;
pub const CHAL_MISC_STAT: u8 = 11;
pub const CHAL_CRAFT_INGREDIENT: u8 = 12;
pub const CHAL_SCRIPTED: u8 = 13;

pub const CHAL_START_DISABLED: u8 = 1;
pub const CHAL_RECURRING: u8 = 2;
pub const CHAL_SHOW_ZERO: u8 = 4;

pub const CHAL_STATE_UNLOCKED: u8 = 1;
pub const CHAL_STATE_COMPLETED: u8 = 2;
pub const CHAL_STATE_NO_RECURRING: u8 = 4;

pub const CHAL_HIT_DAMAGE: u8 = 0;
pub const CHAL_HIT_CRIT: u8 = 1;
pub const CHAL_HIT_KNOCKDOWN: u8 = 2;
pub const CHAL_HIT_CRIPPLE: u8 = 3;

pub const CHAL_NOTICE_NONE: u8 = 0;
pub const CHAL_NOTICE_PROGRESS: u8 = 1;
pub const CHAL_NOTICE_COMPLETED: u8 = 2;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChallengeDef {
    pub form: u16,
    pub form1: u16,
    pub form2: u16,
    pub reward_script: u16,
    pub threshold: u32,
    pub interval: u32,
    pub value1: u16,
    pub value2: u16,
    pub value3: u16,
    pub kind: u8,
    pub flags: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChallengeState {
    pub progress: u32,
    pub frac_milli: u16,
    pub times_completed: u16,
    pub state_flags: u8,
    pub pending_rewards: u8,
    pub pad: [u8; 2],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChallengeNotice {
    pub form: u16,
    pub kind: u8,
    pub pad: u8,
    pub progress: u32,
    pub threshold: u32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChallengeReward {
    pub challenge: u16,
    pub reward_script: u16,
    pub times_completed: u16,
    pub valid: u8,
    pub pad: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct ChallengeKillEvent {
    pub by_player: u8,
    pub victim_is_player: u8,
    pub creature_type: u8,
    pub weapon_anim: u8,
    pub weapon_skill: u16,
    pub victim_ref: u16,
    pub victim_base: u16,
    pub weapon_form: u16,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct ChallengeHitEvent {
    pub by_player: u8,
    pub victim_is_player: u8,
    pub hit_kind: u8,
    pub body_part: u8,
    pub weapon_skill: u16,
    pub weapon_anim: u8,
    pub pad: u8,
    pub victim_ref: u16,
    pub victim_base: u16,
    pub weapon_form: u16,
    pub damage: f32,
}

const _: () = {
    assert!(core::mem::size_of::<ChallengeDef>() == 24);
    assert!(core::mem::size_of::<ChallengeState>() == 12);
    assert!(core::mem::size_of::<ChallengeNotice>() == 12);
    assert!(core::mem::size_of::<ChallengeReward>() == 8);
};

extern "C" {
    fn ch_table_valid(defs: *const ChallengeDef, count: u16, bucket_start: *const u16) -> i32;
    fn ch_is_locked(def: *const ChallengeDef, state: *const ChallengeState) -> i32;
    fn ch_unlock(defs: *const ChallengeDef, count: u16, bucket_start: *const u16, states: *mut ChallengeState, nc: *mut u8, hl: *mut u8, lm: *mut u32, notices: *mut ChallengeNotice, pairs: *const u16, insp: *mut u32, form: u16) -> i32;
    fn ch_remove_recurring(defs: *const ChallengeDef, count: u16, bucket_start: *const u16, states: *mut ChallengeState, nc: *mut u8, hl: *mut u8, lm: *mut u32, notices: *mut ChallengeNotice, pairs: *const u16, insp: *mut u32, form: u16) -> i32;
    fn ch_on_kill(defs: *const ChallengeDef, count: u16, bucket_start: *const u16, states: *mut ChallengeState, nc: *mut u8, hl: *mut u8, lm: *mut u32, notices: *mut ChallengeNotice, pairs: *const u16, insp: *mut u32, ev: *const ChallengeKillEvent);
    fn ch_on_hit(defs: *const ChallengeDef, count: u16, bucket_start: *const u16, states: *mut ChallengeState, nc: *mut u8, hl: *mut u8, lm: *mut u32, notices: *mut ChallengeNotice, pairs: *const u16, insp: *mut u32, ev: *const ChallengeHitEvent);
    fn ch_on_discover(defs: *const ChallengeDef, count: u16, bucket_start: *const u16, states: *mut ChallengeState, nc: *mut u8, hl: *mut u8, lm: *mut u32, notices: *mut ChallengeNotice, pairs: *const u16, insp: *mut u32, marker: u16);
    fn ch_on_use_item(defs: *const ChallengeDef, count: u16, bucket_start: *const u16, states: *mut ChallengeState, nc: *mut u8, hl: *mut u8, lm: *mut u32, notices: *mut ChallengeNotice, pairs: *const u16, insp: *mut u32, item: u16, by_player: i32);
    fn ch_on_acquire_item(defs: *const ChallengeDef, count: u16, bucket_start: *const u16, states: *mut ChallengeState, nc: *mut u8, hl: *mut u8, lm: *mut u32, notices: *mut ChallengeNotice, pairs: *const u16, insp: *mut u32, item: u16, amount: u32, by_player: i32);
    fn ch_on_misc_stat(defs: *const ChallengeDef, count: u16, bucket_start: *const u16, states: *mut ChallengeState, nc: *mut u8, hl: *mut u8, lm: *mut u32, notices: *mut ChallengeNotice, pairs: *const u16, insp: *mut u32, stat_code: u16, amount: u32);
    fn ch_on_craft(defs: *const ChallengeDef, count: u16, bucket_start: *const u16, states: *mut ChallengeState, nc: *mut u8, hl: *mut u8, lm: *mut u32, notices: *mut ChallengeNotice, pairs: *const u16, insp: *mut u32, ingredient: u16, amount: u32);
    fn ch_on_scripted(defs: *const ChallengeDef, count: u16, bucket_start: *const u16, states: *mut ChallengeState, nc: *mut u8, hl: *mut u8, lm: *mut u32, notices: *mut ChallengeNotice, pairs: *const u16, insp: *mut u32, form: u16) -> i32;
    fn ch_pop_notice(states: *mut ChallengeState, count: u16, nc: *mut u8, hl: *mut u8, lm: *mut u32, notices: *mut ChallengeNotice, pairs: *const u16, insp: *mut u32, in_combat: i32, now_ms: u32, out: *mut ChallengeNotice) -> i32;
    fn ch_pop_reward(defs: *const ChallengeDef, count: u16, bucket_start: *const u16, states: *mut ChallengeState, nc: *mut u8, hl: *mut u8, lm: *mut u32, notices: *mut ChallengeNotice, pairs: *const u16, insp: *mut u32, player_alive: i32, out: *mut ChallengeReward);
}

pub fn build_buckets(defs: &[ChallengeDef]) -> [u16; CHALLENGE_TYPES + 1] {
    let mut b = [0u16; CHALLENGE_TYPES + 1];
    let mut i = 0usize;
    for t in 0..CHALLENGE_TYPES {
        b[t] = i as u16;
        while i < defs.len() && usize::from(defs[i].kind) == t {
            i += 1;
        }
    }
    b[CHALLENGE_TYPES] = defs.len() as u16;
    b
}

pub fn table_valid(defs: &[ChallengeDef], buckets: &[u16; CHALLENGE_TYPES + 1]) -> bool {
    unsafe { ch_table_valid(defs.as_ptr(), defs.len() as u16, buckets.as_ptr()) != 0 }
}

pub fn is_locked(def: &ChallengeDef, state: &ChallengeState) -> bool {
    unsafe { ch_is_locked(def, state) != 0 }
}

pub struct Runner {
    pub defs: Vec<ChallengeDef>,
    pub buckets: [u16; CHALLENGE_TYPES + 1],
    pub states: Vec<ChallengeState>,
    pub notice_count: u8,
    pub has_last_combat: u8,
    pub last_combat_ms: u32,
    pub notices: [ChallengeNotice; CHALLENGE_NOTICE_MAX],
    pub list_pairs: Vec<u16>, // [count, list0, mem0, list1, mem1, ...]
    pub inspected: u32,
}

impl Runner {
    pub fn new(mut defs: Vec<ChallengeDef>, pairs: &[(u16, u16)]) -> Self {
        defs.sort_by_key(|d| d.kind);
        let buckets = build_buckets(&defs);
        let states = vec![ChallengeState::default(); defs.len()];
        let mut list_pairs = Vec::with_capacity(1 + pairs.len() * 2);
        list_pairs.push(pairs.len() as u16);
        for &(l, m) in pairs {
            list_pairs.push(l);
            list_pairs.push(m);
        }
        Self {
            defs,
            buckets,
            states,
            notice_count: 0,
            has_last_combat: 0,
            last_combat_ms: 0,
            notices: [ChallengeNotice::default(); CHALLENGE_NOTICE_MAX],
            list_pairs,
            inspected: 0,
        }
    }

    pub fn unlock(&mut self, form: u16) -> bool {
        unsafe { ch_unlock(self.defs.as_ptr(), self.defs.len() as u16, self.buckets.as_ptr(), self.states.as_mut_ptr(), &mut self.notice_count, &mut self.has_last_combat, &mut self.last_combat_ms, self.notices.as_mut_ptr(), self.list_pairs.as_ptr(), &mut self.inspected, form) != 0 }
    }

    pub fn remove_recurring(&mut self, form: u16) -> bool {
        unsafe { ch_remove_recurring(self.defs.as_ptr(), self.defs.len() as u16, self.buckets.as_ptr(), self.states.as_mut_ptr(), &mut self.notice_count, &mut self.has_last_combat, &mut self.last_combat_ms, self.notices.as_mut_ptr(), self.list_pairs.as_ptr(), &mut self.inspected, form) != 0 }
    }

    pub fn on_kill(&mut self, ev: &ChallengeKillEvent) {
        unsafe { ch_on_kill(self.defs.as_ptr(), self.defs.len() as u16, self.buckets.as_ptr(), self.states.as_mut_ptr(), &mut self.notice_count, &mut self.has_last_combat, &mut self.last_combat_ms, self.notices.as_mut_ptr(), self.list_pairs.as_ptr(), &mut self.inspected, ev) };
    }

    pub fn on_hit(&mut self, ev: &ChallengeHitEvent) {
        unsafe { ch_on_hit(self.defs.as_ptr(), self.defs.len() as u16, self.buckets.as_ptr(), self.states.as_mut_ptr(), &mut self.notice_count, &mut self.has_last_combat, &mut self.last_combat_ms, self.notices.as_mut_ptr(), self.list_pairs.as_ptr(), &mut self.inspected, ev) };
    }

    pub fn on_discover(&mut self, marker: u16) {
        unsafe { ch_on_discover(self.defs.as_ptr(), self.defs.len() as u16, self.buckets.as_ptr(), self.states.as_mut_ptr(), &mut self.notice_count, &mut self.has_last_combat, &mut self.last_combat_ms, self.notices.as_mut_ptr(), self.list_pairs.as_ptr(), &mut self.inspected, marker) };
    }

    pub fn on_use_item(&mut self, item: u16, by_player: bool) {
        unsafe { ch_on_use_item(self.defs.as_ptr(), self.defs.len() as u16, self.buckets.as_ptr(), self.states.as_mut_ptr(), &mut self.notice_count, &mut self.has_last_combat, &mut self.last_combat_ms, self.notices.as_mut_ptr(), self.list_pairs.as_ptr(), &mut self.inspected, item, i32::from(by_player)) };
    }

    pub fn on_acquire_item(&mut self, item: u16, amount: u32, by_player: bool) {
        unsafe { ch_on_acquire_item(self.defs.as_ptr(), self.defs.len() as u16, self.buckets.as_ptr(), self.states.as_mut_ptr(), &mut self.notice_count, &mut self.has_last_combat, &mut self.last_combat_ms, self.notices.as_mut_ptr(), self.list_pairs.as_ptr(), &mut self.inspected, item, amount, i32::from(by_player)) };
    }

    pub fn on_misc_stat(&mut self, stat_code: u16, amount: u32) {
        unsafe { ch_on_misc_stat(self.defs.as_ptr(), self.defs.len() as u16, self.buckets.as_ptr(), self.states.as_mut_ptr(), &mut self.notice_count, &mut self.has_last_combat, &mut self.last_combat_ms, self.notices.as_mut_ptr(), self.list_pairs.as_ptr(), &mut self.inspected, stat_code, amount) };
    }

    pub fn on_craft(&mut self, ingredient: u16, amount: u32) {
        unsafe { ch_on_craft(self.defs.as_ptr(), self.defs.len() as u16, self.buckets.as_ptr(), self.states.as_mut_ptr(), &mut self.notice_count, &mut self.has_last_combat, &mut self.last_combat_ms, self.notices.as_mut_ptr(), self.list_pairs.as_ptr(), &mut self.inspected, ingredient, amount) };
    }

    pub fn on_scripted(&mut self, form: u16) -> bool {
        unsafe { ch_on_scripted(self.defs.as_ptr(), self.defs.len() as u16, self.buckets.as_ptr(), self.states.as_mut_ptr(), &mut self.notice_count, &mut self.has_last_combat, &mut self.last_combat_ms, self.notices.as_mut_ptr(), self.list_pairs.as_ptr(), &mut self.inspected, form) != 0 }
    }

    pub fn pop_notice(&mut self, in_combat: bool, now_ms: u32) -> Option<ChallengeNotice> {
        let mut out = ChallengeNotice::default();
        let ok = unsafe { ch_pop_notice(self.states.as_mut_ptr(), self.defs.len() as u16, &mut self.notice_count, &mut self.has_last_combat, &mut self.last_combat_ms, self.notices.as_mut_ptr(), self.list_pairs.as_ptr(), &mut self.inspected, i32::from(in_combat), now_ms, &mut out) };
        (ok != 0).then_some(out)
    }

    pub fn pop_reward(&mut self, player_alive: bool) -> Option<ChallengeReward> {
        let mut out = ChallengeReward::default();
        unsafe { ch_pop_reward(self.defs.as_ptr(), self.defs.len() as u16, self.buckets.as_ptr(), self.states.as_mut_ptr(), &mut self.notice_count, &mut self.has_last_combat, &mut self.last_combat_ms, self.notices.as_mut_ptr(), self.list_pairs.as_ptr(), &mut self.inspected, i32::from(player_alive), &mut out) };
        (out.valid != 0).then_some(out)
    }

    pub fn state_of(&self, form: u16) -> &ChallengeState {
        let i = self.defs.iter().position(|d| d.form == form).unwrap();
        &self.states[i]
    }
}
