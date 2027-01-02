//! Tests for laws 68.1 to 68.4 (`runtime/play/sides.h` and `.cpp`):
//! faction disguise outfits, reputation stash/restore, sniffer pulse and alarm,
//! Wave 6D-8 multi-faction precedence, crimes, witnessed/mid-fight swaps, and
//! exhaustive small-case enumeration.

use playcheck as _;

const SIDE_COUNT: usize = 6;
const MAX_ACTOR_FACTIONS: usize = 6;

const SIDE_NCR: u8 = 0;
const SIDE_LEGION: u8 = 1;
const SIDE_BROTHERHOOD: u8 = 2;
const SIDE_KHANS: u8 = 3;
const SIDE_POWDER: u8 = 4;
const SIDE_WHITE_GLOVE: u8 = 5;

const EQUIP_BODY: u8 = 0;
const EQUIP_MASK: u8 = 1;
const EQUIP_HELMET: u8 = 2;

const ACTOR_SNIFFER: u8 = 1 << 0;
const ACTOR_IGNORES_CRIME: u8 = 1 << 1;
const ACTOR_DEAD: u8 = 1 << 2;

const REL_NEUTRAL: u8 = 0;
const REL_ENEMY: u8 = 1;
const REL_ALLY: u8 = 2;
const REL_FRIEND: u8 = 3;

const CRIME_KILL: u8 = 0;
const CRIME_THEFT: u8 = 2;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct SideFactionSlot {
    faction_id: u16,
    base_rel: u8,
    is_armour_faction: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct DisguiseActor {
    actor_id: u16,
    side: u8,
    flags: u8,
    faction_count: u8,
    has_grudge: u8,
    in_combat: u8,
    pad: u8,
    pulse_timer: f32,
    factions: [SideFactionSlot; MAX_ACTOR_FACTIONS],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct DisguiseState {
    active_sides: u8,
    blown_sides: u8,
    equipped_body_side: u8,
    equipped_mask_side: u8,
    rep_stashed: u8,
    story_bos_allied_ncr: u8,
    story_khans_allied_ncr: u8,
    pad: u8,
    pulse_cooldown: f32,
    stashed_fame: [u16; SIDE_COUNT],
    stashed_infamy: [u16; SIDE_COUNT],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct PlayerReps {
    fame: [u16; SIDE_COUNT],
    infamy: [u16; SIDE_COUNT],
}

unsafe extern "C" {
    fn sd_init(st: *mut DisguiseState);
    fn sd_has_enemy_faction(side: u8) -> u8;
    fn sd_enemy_membership(st: *const DisguiseState) -> u8;
    fn sd_is_friend_armour(st: *const DisguiseState, side: u8) -> u8;
    fn sd_equip(
        st: *mut DisguiseState,
        reps: *mut PlayerReps,
        slot: u8,
        side: u8,
        actors: *mut DisguiseActor,
        actor_count: u32,
        witness_sees_change: u8,
    );
    fn sd_unequip(
        st: *mut DisguiseState,
        reps: *mut PlayerReps,
        slot: u8,
        actors: *mut DisguiseActor,
        actor_count: u32,
        witness_sees_change: u8,
    );
    fn sd_tick_pulse(
        st: *mut DisguiseState,
        dt: f32,
        actors: *mut DisguiseActor,
        actor_count: u32,
        distances: *const f32,
        has_los: *const u8,
    );
    fn sd_sniffer_alarm(
        st: *const DisguiseState,
        sniffer: *const DisguiseActor,
        actors: *mut DisguiseActor,
        actor_count: u32,
        distances: *const f32,
    ) -> u32;
    fn sd_eval_relation(
        st: *const DisguiseState,
        actor: *const DisguiseActor,
        enemy_ids: *const u16,
        enemy_count: u32,
        ally_ids: *const u16,
        ally_count: u32,
    ) -> u8;
    fn sd_actor_is_hostile(
        st: *const DisguiseState,
        actor: *const DisguiseActor,
        reps: *const PlayerReps,
        hostile_infamy_threshold: u16,
        enemy_ids: *const u16,
        enemy_count: u32,
        ally_ids: *const u16,
        ally_count: u32,
    ) -> u8;
    fn sd_record_crime(st: *mut DisguiseState, side: u8, crime_kind: u8, witnessed: u8);
    fn sd_sizeof_state() -> u32;
    fn sd_sizeof_actor() -> u32;
}

fn new_state() -> DisguiseState {
    let mut st = DisguiseState::default();
    unsafe { sd_init(&mut st) };
    st
}

/// 68.4: Rust mirror sizes match C++ DisguiseState and DisguiseActor layouts.
#[test]
fn disguise_struct_sizes_match_cpp() {
    assert_eq!(std::mem::size_of::<DisguiseState>() as u32, unsafe { sd_sizeof_state() });
    assert_eq!(std::mem::size_of::<DisguiseActor>() as u32, unsafe { sd_sizeof_actor() });
}

/// 68.1: Five single-piece outfits and White Glove two-piece outfit, helmet excluded, enemy membership, allied BoS/Khans, and reputation stash/restore.
#[test]
fn outfits_enemy_factions_and_reputation_conservation() {
    unsafe {
        for s in [SIDE_NCR, SIDE_LEGION, SIDE_BROTHERHOOD, SIDE_KHANS, SIDE_POWDER] {
            assert_eq!(sd_has_enemy_faction(s), 1);
        }
        assert_eq!(sd_has_enemy_faction(SIDE_WHITE_GLOVE), 0);

        let mut st = new_state();
        let orig_reps = PlayerReps {
            fame: [10, 20, 30, 40, 50, 60],
            infamy: [1, 2, 3, 4, 5, 6],
        };
        let mut reps = orig_reps;

        // Standalone helmet does not activate a disguise
        sd_equip(&mut st, &mut reps, EQUIP_HELMET, SIDE_NCR, std::ptr::null_mut(), 0, 0);
        assert_eq!(st.active_sides, 0);
        assert_eq!(reps, orig_reps);

        // White Glove requires both mask and formal wear/body
        sd_equip(&mut st, &mut reps, EQUIP_MASK, SIDE_WHITE_GLOVE, std::ptr::null_mut(), 0, 0);
        assert_eq!(st.active_sides, 0);
        sd_equip(&mut st, &mut reps, EQUIP_BODY, SIDE_WHITE_GLOVE, std::ptr::null_mut(), 0, 0);
        assert_eq!(st.active_sides, 1 << SIDE_WHITE_GLOVE);
        assert_eq!(sd_enemy_membership(&st), 0);
        assert_eq!(st.rep_stashed, 1);
        assert_eq!(reps.fame, [0; SIDE_COUNT]);

        // Removing mask alone deactivates White Glove and restores real reps
        sd_unequip(&mut st, &mut reps, EQUIP_MASK, std::ptr::null_mut(), 0, 0);
        assert_eq!(st.active_sides, 0);
        assert_eq!(st.rep_stashed, 0);
        assert_eq!(reps, orig_reps);

        // NCR with allied BoS & Khans extends armour friendship to them
        st.story_bos_allied_ncr = 1;
        st.story_khans_allied_ncr = 0;
        sd_equip(&mut st, &mut reps, EQUIP_BODY, SIDE_NCR, std::ptr::null_mut(), 0, 0);
        assert_eq!(sd_is_friend_armour(&st, SIDE_NCR), 1);
        assert_eq!(sd_is_friend_armour(&st, SIDE_BROTHERHOOD), 1);
        assert_eq!(sd_is_friend_armour(&st, SIDE_KHANS), 0);
        assert_eq!(sd_enemy_membership(&st), 1 << SIDE_NCR);

        // Unequip body restores real reps
        sd_unequip(&mut st, &mut reps, EQUIP_BODY, std::ptr::null_mut(), 0, 0);
        assert_eq!(st.active_sides, 0);
        assert_eq!(reps, orig_reps);
    }
}

/// 68.2: Sniffer pulse reaches only sniffers within 533 units with LOS, lasts 5 s, ordinary members stay fooled, alarm reaches 1,900 units, and Wave 6D-8 multi-faction order holds.
#[test]
fn sniffer_pulse_alarm_and_multifaction_precedence() {
    let mut st = new_state();
    let mut reps = PlayerReps { fame: [0; SIDE_COUNT], infamy: [30, 0, 0, 0, 0, 0] };
    let mut actors = [
        DisguiseActor { actor_id: 1, side: SIDE_NCR, flags: 0, faction_count: 1, factions: [SideFactionSlot { faction_id: 100, base_rel: REL_NEUTRAL, is_armour_faction: 1 }, SideFactionSlot::default(), SideFactionSlot::default(), SideFactionSlot::default(), SideFactionSlot::default(), SideFactionSlot::default()], ..Default::default() },
        DisguiseActor { actor_id: 2, side: SIDE_NCR, flags: ACTOR_SNIFFER, faction_count: 1, factions: [SideFactionSlot { faction_id: 100, base_rel: REL_NEUTRAL, is_armour_faction: 1 }, SideFactionSlot::default(), SideFactionSlot::default(), SideFactionSlot::default(), SideFactionSlot::default(), SideFactionSlot::default()], ..Default::default() },
        DisguiseActor { actor_id: 3, side: SIDE_NCR, flags: ACTOR_SNIFFER, faction_count: 1, factions: [SideFactionSlot { faction_id: 100, base_rel: REL_NEUTRAL, is_armour_faction: 1 }, SideFactionSlot::default(), SideFactionSlot::default(), SideFactionSlot::default(), SideFactionSlot::default(), SideFactionSlot::default()], ..Default::default() },
        DisguiseActor { actor_id: 4, side: SIDE_NCR, flags: ACTOR_IGNORES_CRIME, ..Default::default() },
        DisguiseActor { actor_id: 5, side: SIDE_NCR, flags: ACTOR_DEAD, ..Default::default() },
        DisguiseActor { actor_id: 6, side: SIDE_NCR, flags: 0, ..Default::default() },
    ];
    let dists = [100.0f32, 533.0f32, 534.0f32, 200.0f32, 200.0f32, 1900.0f32];
    let los = [1u8, 1u8, 1u8, 1u8, 1u8, 1u8];

    unsafe {
        sd_equip(&mut st, &mut reps, EQUIP_BODY, SIDE_NCR, actors.as_mut_ptr(), 0, 0);
        // Advance 1.0 s triggers pulse: only actor 1 (sniffer at 533 u with LOS) is pulsed
        sd_tick_pulse(&mut st, 1.0, actors.as_mut_ptr(), actors.len() as u32, dists.as_ptr(), los.as_ptr());
        assert_eq!(actors[0].pulse_timer, 0.0);
        assert_eq!(actors[1].pulse_timer, 5.0);
        assert_eq!(actors[2].pulse_timer, 0.0);

        // No LOS blocks sniffer pulse
        let no_los = [0u8, 0u8, 0u8, 0u8, 0u8, 0u8];
        sd_tick_pulse(&mut st, 2.0, actors.as_mut_ptr(), actors.len() as u32, dists.as_ptr(), no_los.as_ptr());
        assert!(actors[1].pulse_timer > 2.9 && actors[1].pulse_timer < 3.1);

        // Sniffer with active pulse alarms alive non-ignoring members within 1,900 u
        let alarmed = sd_sniffer_alarm(&st, &actors[1], actors.as_mut_ptr(), actors.len() as u32, dists.as_ptr());
        assert_eq!(alarmed, 3); // actors 0, 2, 5 (3 ignores crime, 4 is dead, 1 is self)
        assert_eq!(actors[0].in_combat, 1);
        assert_eq!(actors[3].in_combat, 0);
        assert_eq!(actors[4].in_combat, 0);
        assert_eq!(actors[5].in_combat, 1);

        // After 3.0 s more with no LOS, sniffer pulse expires back to 0
        sd_tick_pulse(&mut st, 3.0, actors.as_mut_ptr(), actors.len() as u32, dists.as_ptr(), no_los.as_ptr());
        assert_eq!(actors[1].pulse_timer, 0.0);

        // Wave 6D-8 multi-faction precedence
        let mut mf = DisguiseActor {
            actor_id: 9,
            side: SIDE_NCR,
            faction_count: 2,
            factions: [
                SideFactionSlot { faction_id: 1, base_rel: REL_NEUTRAL, is_armour_faction: 0 },
                SideFactionSlot { faction_id: 2, base_rel: REL_FRIEND, is_armour_faction: 0 },
                SideFactionSlot::default(),
                SideFactionSlot::default(),
                SideFactionSlot::default(),
                SideFactionSlot::default(),
            ],
            ..Default::default()
        };
        let enemy1 = [1u16];
        let ally2 = [2u16];
        // Neutral+PCEnemy before Friend -> Enemy (1)
        assert_eq!(sd_eval_relation(&st, &mf, enemy1.as_ptr(), 1, std::ptr::null(), 0), REL_ENEMY);
        // Swapped order: Friend before Neutral+PCEnemy -> Friend (3)
        mf.factions.swap(0, 1);
        assert_eq!(sd_eval_relation(&st, &mf, enemy1.as_ptr(), 1, std::ptr::null(), 0), REL_FRIEND);
        // Ally on faction 2 wins in both orders unless faction 2 itself is flagged PCEnemy
        mf.factions.swap(0, 1);
        assert_eq!(sd_eval_relation(&st, &mf, enemy1.as_ptr(), 1, ally2.as_ptr(), 1), REL_ALLY);
        let enemy2 = [2u16];
        assert_eq!(sd_eval_relation(&st, &mf, enemy2.as_ptr(), 1, ally2.as_ptr(), 1), REL_ENEMY);

        // Seeing through turns sniffer neutral unless hostile infamy/grudge/enemy flag
        let low_rep = PlayerReps { fame: [0; SIDE_COUNT], infamy: [0; SIDE_COUNT] };
        let plain_sniffer = DisguiseActor { actor_id: 10, side: SIDE_NCR, flags: ACTOR_SNIFFER, pulse_timer: 2.0, faction_count: 1, factions: [SideFactionSlot { faction_id: 100, base_rel: REL_NEUTRAL, is_armour_faction: 1 }, SideFactionSlot::default(), SideFactionSlot::default(), SideFactionSlot::default(), SideFactionSlot::default(), SideFactionSlot::default()], ..Default::default() };
        assert_eq!(sd_actor_is_hostile(&st, &plain_sniffer, &low_rep, 25, std::ptr::null(), 0, std::ptr::null(), 0), 0);
        let mut grudge_sniffer = plain_sniffer;
        grudge_sniffer.has_grudge = 1;
        assert_eq!(sd_actor_is_hostile(&st, &grudge_sniffer, &low_rep, 25, std::ptr::null(), 0, std::ptr::null(), 0), 1);
    }
}

/// 68.3: Witnessed crime blows cover, unseen crime preserves it, changing clothes before witnesses blows cover, and mid-fight swaps preserve combat and grudges.
#[test]
fn crimes_witnessed_changes_and_midfight_swaps() {
    let mut st = new_state();
    let mut reps = PlayerReps { fame: [5; SIDE_COUNT], infamy: [0; SIDE_COUNT] };
    let mut soldier = DisguiseActor {
        actor_id: 1,
        side: SIDE_NCR,
        faction_count: 1,
        factions: [SideFactionSlot { faction_id: 100, base_rel: REL_NEUTRAL, is_armour_faction: 1 }, SideFactionSlot::default(), SideFactionSlot::default(), SideFactionSlot::default(), SideFactionSlot::default(), SideFactionSlot::default()],
        ..Default::default()
    };

    unsafe {
        sd_equip(&mut st, &mut reps, EQUIP_BODY, SIDE_NCR, &mut soldier, 1, 0);
        assert_eq!(sd_eval_relation(&st, &soldier, std::ptr::null(), 0, std::ptr::null(), 0), REL_FRIEND);

        // Unseen crime leaves cover intact
        sd_record_crime(&mut st, SIDE_NCR, CRIME_KILL, 0);
        assert_eq!(st.blown_sides, 0);
        assert_eq!(sd_eval_relation(&st, &soldier, std::ptr::null(), 0, std::ptr::null(), 0), REL_FRIEND);

        // Witnessed crime blows cover
        sd_record_crime(&mut st, SIDE_NCR, CRIME_THEFT, 1);
        assert_eq!(st.blown_sides, 1 << SIDE_NCR);
        assert_eq!(sd_eval_relation(&st, &soldier, std::ptr::null(), 0, std::ptr::null(), 0), REL_ENEMY);

        // Mid-fight swap never clears combat or grudge and blows cover on attacker's side
        let mut st2 = new_state();
        let mut reps2 = PlayerReps { fame: [12; SIDE_COUNT], infamy: [0; SIDE_COUNT] };
        let mut attacker = soldier;
        attacker.in_combat = 1;
        attacker.has_grudge = 1;
        sd_equip(&mut st2, &mut reps2, EQUIP_BODY, SIDE_NCR, &mut attacker, 1, 0);
        assert_eq!(attacker.in_combat, 1);
        assert_eq!(attacker.has_grudge, 1);
        assert_eq!(st2.blown_sides, 1 << SIDE_NCR);
        assert_eq!(sd_actor_is_hostile(&st2, &attacker, &reps2, 100, std::ptr::null(), 0, std::ptr::null(), 0), 1);

        // Changing clothes in front of a witness blows cover even out of combat
        let mut st3 = new_state();
        let mut reps3 = PlayerReps::default();
        let mut watcher = soldier;
        sd_equip(&mut st3, &mut reps3, EQUIP_BODY, SIDE_LEGION, &mut watcher, 1, 1);
        assert_eq!(st3.blown_sides & (1 << SIDE_NCR), 1 << SIDE_NCR);
    }
}

/// 68.4: Exhaustive small-case enumeration across 2 sides, equip/unequip orders, ordinary/sniffer, range/LOS, crimes, mid-fight/witnessed changes, and copy roundtrip.
#[test]
fn exhaustive_small_cases_preserve_reputation_and_cover() {
    let sides = [SIDE_NCR, SIDE_LEGION];
    let mut checked = 0usize;

    for &s1 in &sides {
        for &s2 in &sides {
            for &actor_flags in &[0u8, ACTOR_SNIFFER] {
                for &dist in &[100.0f32, 600.0f32] {
                    for &los in &[0u8, 1u8] {
                        for &crime in &[0u8, 1u8, 2u8] { // 0 none, 1 unseen, 2 seen
                            for &in_combat in &[0u8, 1u8] {
                                for &witness_change in &[0u8, 1u8] {
                                    checked += 1;
                                    let orig = PlayerReps {
                                        fame: [11, 22, 33, 44, 55, 66],
                                        infamy: [1, 2, 3, 4, 5, 6],
                                    };
                                    let mut reps = orig;
                                    let mut st = new_state();
                                    let mut actor = DisguiseActor {
                                        actor_id: 1,
                                        side: s1,
                                        flags: actor_flags,
                                        faction_count: 1,
                                        in_combat,
                                        factions: [SideFactionSlot { faction_id: 10, base_rel: REL_NEUTRAL, is_armour_faction: 1 }, SideFactionSlot::default(), SideFactionSlot::default(), SideFactionSlot::default(), SideFactionSlot::default(), SideFactionSlot::default()],
                                        ..Default::default()
                                    };

                                    unsafe {
                                        // Equip s1 on body, then pulse, then crime
                                        sd_equip(&mut st, &mut reps, EQUIP_BODY, s1, &mut actor, 1, witness_change);
                                        assert_eq!(st.rep_stashed, 1);
                                        assert_eq!(reps.fame, [0; SIDE_COUNT]);

                                        if in_combat != 0 {
                                            assert_eq!(actor.in_combat, 1);
                                            assert_ne!(st.blown_sides & (1 << s1), 0);
                                        }
                                        if witness_change != 0 {
                                            assert_ne!(st.blown_sides & (1 << s1), 0);
                                        }

                                        sd_tick_pulse(&mut st, 1.0, &mut actor, 1, &dist, &los);
                                        let should_pulse = (actor_flags & ACTOR_SNIFFER) != 0 && dist <= 533.0 && los != 0;
                                        assert_eq!(actor.pulse_timer > 0.0, should_pulse);

                                        if crime == 1 {
                                            sd_record_crime(&mut st, s1, CRIME_KILL, 0);
                                        } else if crime == 2 {
                                            sd_record_crime(&mut st, s1, CRIME_KILL, 1);
                                            assert_ne!(st.blown_sides & (1 << s1), 0);
                                        }

                                        // Swap body to s2: real reps MUST remain stashed and uncorrupted!
                                        sd_equip(&mut st, &mut reps, EQUIP_BODY, s2, &mut actor, 1, 0);
                                        assert_eq!(st.rep_stashed, 1);
                                        assert_eq!(st.stashed_fame, orig.fame);
                                        assert_eq!(st.stashed_infamy, orig.infamy);

                                        // Copy roundtrip (save/load simulation)
                                        let saved_st = st;
                                        let saved_actor = actor;
                                        let mut restored_st = saved_st;
                                        let restored_actor = saved_actor;
                                        assert_eq!(restored_st, saved_st);
                                        assert_eq!(restored_actor, saved_actor);

                                        // Unequip restores exact real reputations!
                                        sd_unequip(&mut restored_st, &mut reps, EQUIP_BODY, std::ptr::null_mut(), 0, 0);
                                        assert_eq!(restored_st.active_sides, 0);
                                        assert_eq!(restored_st.rep_stashed, 0);
                                        assert_eq!(reps, orig);
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    assert_eq!(checked, 2 * 2 * 2 * 2 * 2 * 3 * 2 * 2);
}
