//! Tests for laws 66.5 to 66.8 (`runtime/play/wider_pursuit.h` and `.cpp`):
//! door pursuit eligibility, timing, side-stepped placement without stacking,
//! cancellation, exactly-one-room partition, save/load, and exhaustive small cases.

use playcheck as _;

const MAX_DOORS: usize = 16;
const MAX_ACTORS: usize = 32;
const MAX_PENDING: usize = 16;

const PA_ALIVE: u8 = 1 << 0;
const PA_ENABLED: u8 = 1 << 1;
const PA_IN_COMBAT: u8 = 1 << 2;
const PA_TARGET_PLAYER: u8 = 1 << 3;
const PA_DETECTED_PLAYER: u8 = 1 << 4;
const PA_RESTRAINED: u8 = 1 << 5;
const PA_FLEEING: u8 = 1 << 6;
const PA_TEAMMATE: u8 = 1 << 7;

const PA2_CANT_OPEN_DOORS: u8 = 1 << 0;
const PA2_GUARD_CONTINUE: u8 = 1 << 1;
const PA2_HAS_DOOR_KEY: u8 = 1 << 2;
const PA2_CLEARED_ORIGIN_FOES: u8 = 1 << 3;

const BASE_OK: u8 = PA_ALIVE | PA_ENABLED | PA_IN_COMBAT | PA_TARGET_PLAYER | PA_DETECTED_PLAYER;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct PursuitDoor {
    door_id: u16,
    origin_room: u16,
    dest_room: u16,
    locked: u8,
    pad: u8,
    origin_x: f32,
    origin_y: f32,
    dest_x: f32,
    dest_y: f32,
    dest_z: f32,
    dest_yaw: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct PursuitActor {
    actor_id: u16,
    room_id: u16,
    flags: u8,
    flags2: u8,
    pad: [u8; 2],
    pos_x: f32,
    pos_y: f32,
    pos_z: f32,
    last_crossed_time: f32,
    dist_to_door: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct PendingPursuit {
    actor_idx: u16,
    door_idx: u16,
    origin_room: u16,
    dest_room: u16,
    active: u8,
    reached_door: u8,
    pad: [u8; 2],
    cross_time: f32,
    max_due_time: f32,
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct PursuitWorld {
    doors: [PursuitDoor; MAX_DOORS],
    door_count: u32,
    actors: [PursuitActor; MAX_ACTORS],
    actor_count: u32,
    pending: [PendingPursuit; MAX_PENDING],
    pending_count: u32,
    player_room: u16,
    pad: u16,
    now_s: f32,
}

impl Default for PursuitWorld {
    fn default() -> Self {
        let mut w = Self {
            doors: [PursuitDoor::default(); MAX_DOORS],
            door_count: 0,
            actors: [PursuitActor::default(); MAX_ACTORS],
            actor_count: 0,
            pending: [PendingPursuit::default(); MAX_PENDING],
            pending_count: 0,
            player_room: 1,
            pad: 0,
            now_s: 0.0,
        };
        unsafe { dp_init(&mut w) };
        w
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct PursuitSnapshot {
    doors: [PursuitDoor; MAX_DOORS],
    door_count: u32,
    actors: [PursuitActor; MAX_ACTORS],
    actor_count: u32,
    pending: [PendingPursuit; MAX_PENDING],
    pending_count: u32,
    player_room: u16,
    pad: u16,
    now_s: f32,
}

impl Default for PursuitSnapshot {
    fn default() -> Self {
        Self {
            doors: [PursuitDoor::default(); MAX_DOORS],
            door_count: 0,
            actors: [PursuitActor::default(); MAX_ACTORS],
            actor_count: 0,
            pending: [PendingPursuit::default(); MAX_PENDING],
            pending_count: 0,
            player_room: 1,
            pad: 0,
            now_s: 0.0,
        }
    }
}

unsafe extern "C" {
    fn dp_init(w: *mut PursuitWorld);
    fn dp_is_eligible(w: *const PursuitWorld, a: *const PursuitActor, d: *const PursuitDoor) -> u8;
    fn dp_player_cross_door(w: *mut PursuitWorld, door_idx: u16, now_s: f32) -> u32;
    fn dp_player_set_room(w: *mut PursuitWorld, new_room: u16, now_s: f32);
    fn dp_step(w: *mut PursuitWorld, now_s: f32) -> u32;
    fn dp_save(w: *const PursuitWorld, snap: *mut PursuitSnapshot);
    fn dp_load(w: *mut PursuitWorld, snap: *const PursuitSnapshot);
    fn dp_sizeof_world() -> u32;
    fn dp_sizeof_snapshot() -> u32;
}

fn flat_dist(a: &PursuitActor, b: &PursuitActor) -> f32 {
    let dx = a.pos_x - b.pos_x;
    let dy = a.pos_y - b.pos_y;
    (dx * dx + dy * dy).sqrt()
}

/// 66.8: Rust mirror sizes match C++ PursuitWorld and PursuitSnapshot layouts.
#[test]
fn pursuit_struct_sizes_match_cpp() {
    assert_eq!(std::mem::size_of::<PursuitWorld>() as u32, unsafe { dp_sizeof_world() });
    assert_eq!(std::mem::size_of::<PursuitSnapshot>() as u32, unsafe { dp_sizeof_snapshot() });
}

/// 66.5: All eligibility checks (1,536 u distance, detected, alive, enabled, restrained, fleeing, teammate, can open doors, Guard+Continue, 3 s cooldown, locked door with/without key).
#[test]
fn pursuit_eligibility_all_guards() {
    let mut w = PursuitWorld::default();
    w.now_s = 10.0;
    let d = PursuitDoor { door_id: 1, origin_room: 1, dest_room: 2, locked: 0, pad: 0, origin_x: 0.0, origin_y: 0.0, dest_x: 100.0, dest_y: 200.0, dest_z: 0.0, dest_yaw: 0.0 };
    let ok = PursuitActor { actor_id: 1, room_id: 1, flags: BASE_OK, flags2: 0, pad: [0; 2], pos_x: 1536.0, pos_y: 0.0, pos_z: 0.0, last_crossed_time: -10.0, dist_to_door: 0.0 };

    unsafe {
        assert_eq!(dp_is_eligible(&w, &ok, &d), 1);

        let mut bad = ok;
        bad.pos_x = 1537.0;
        assert_eq!(dp_is_eligible(&w, &bad, &d), 0);

        for flag in [PA_ALIVE, PA_ENABLED, PA_IN_COMBAT, PA_TARGET_PLAYER, PA_DETECTED_PLAYER] {
            let mut a = ok;
            a.flags &= !flag;
            assert_eq!(dp_is_eligible(&w, &a, &d), 0, "missing flag {flag}");
        }
        for flag in [PA_RESTRAINED, PA_FLEEING, PA_TEAMMATE] {
            let mut a = ok;
            a.flags |= flag;
            assert_eq!(dp_is_eligible(&w, &a, &d), 0, "blocking flag {flag}");
        }
        for flag2 in [PA2_CANT_OPEN_DOORS, PA2_GUARD_CONTINUE] {
            let mut a = ok;
            a.flags2 |= flag2;
            assert_eq!(dp_is_eligible(&w, &a, &d), 0, "blocking flag2 {flag2}");
        }

        // Cooldown: 2.9 s refused, 3.0 s allowed
        let mut cd = ok;
        cd.last_crossed_time = 7.1;
        assert_eq!(dp_is_eligible(&w, &cd, &d), 0);
        cd.last_crossed_time = 7.0;
        assert_eq!(dp_is_eligible(&w, &cd, &d), 1);

        // Locked door requires key
        let mut locked = d;
        locked.locked = 1;
        assert_eq!(dp_is_eligible(&w, &ok, &locked), 0);
        let mut keyed = ok;
        keyed.flags2 |= PA2_HAS_DOOR_KEY;
        assert_eq!(dp_is_eligible(&w, &keyed, &locked), 1);
    }
}

/// 66.6: Pursuers cross after 1.7 s (at reach) or at latest 1.7 + dist / 300.0 s, arrive fighting, and fan out 64 u apart without stacking.
#[test]
fn pursuit_timing_and_no_stacking_for_two_arrivals() {
    let mut w = PursuitWorld::default();
    w.door_count = 1;
    w.doors[0] = PursuitDoor { door_id: 1, origin_room: 1, dest_room: 2, locked: 0, pad: 0, origin_x: 0.0, origin_y: 0.0, dest_x: 500.0, dest_y: 500.0, dest_z: 10.0, dest_yaw: 0.0 };
    w.actor_count = 2;
    w.actors[0] = PursuitActor { actor_id: 1, room_id: 1, flags: BASE_OK, flags2: 0, pad: [0; 2], pos_x: 100.0, pos_y: 0.0, pos_z: 0.0, last_crossed_time: -1000.0, dist_to_door: 0.0 };
    w.actors[1] = PursuitActor { actor_id: 2, room_id: 1, flags: BASE_OK, flags2: 0, pad: [0; 2], pos_x: 600.0, pos_y: 0.0, pos_z: 0.0, last_crossed_time: -1000.0, dist_to_door: 0.0 };

    unsafe {
        let noted = dp_player_cross_door(&mut w, 0, 10.0);
        assert_eq!(noted, 2);
        assert_eq!(w.player_room, 2);
        // Both stay in room 1 until due time
        assert_eq!(w.actors[0].room_id, 1);
        assert_eq!(w.actors[1].room_id, 1);

        // At 11.6 s (1.6 s after crossing): neither crosses yet
        assert_eq!(dp_step(&mut w, 11.6), 0);
        assert_eq!(w.actors[0].room_id, 1);

        // At 11.7 s (1.7 s): actor 0 (within 128 u) crosses; actor 1 (600 u -> max 1.7 + 2.0 = 3.7 s) waits
        assert_eq!(dp_step(&mut w, 11.7), 1);
        assert_eq!(w.actors[0].room_id, 2);
        assert_eq!(w.actors[0].flags2 & PA2_CLEARED_ORIGIN_FOES, PA2_CLEARED_ORIGIN_FOES);
        assert_eq!(w.actors[1].room_id, 1);

        // At 13.7 s (3.7 s): actor 1 crosses and is offset >= 64 u from actor 0
        assert_eq!(dp_step(&mut w, 13.7), 1);
        assert_eq!(w.actors[1].room_id, 2);
        assert!(flat_dist(&w.actors[0], &w.actors[1]) >= 63.9);
    }
}

/// 66.7: Player returning, pursuer dying, leaving combat, or door locking mid-pursuit cancels without moving the actor.
#[test]
fn pursuit_cancellations_keep_actor_in_origin() {
    let make = || {
        let mut w = PursuitWorld::default();
        w.door_count = 1;
        w.doors[0] = PursuitDoor { door_id: 1, origin_room: 1, dest_room: 2, locked: 0, pad: 0, origin_x: 0.0, origin_y: 0.0, dest_x: 0.0, dest_y: 0.0, dest_z: 0.0, dest_yaw: 0.0 };
        w.actor_count = 1;
        w.actors[0] = PursuitActor { actor_id: 1, room_id: 1, flags: BASE_OK, flags2: 0, pad: [0; 2], pos_x: 50.0, pos_y: 0.0, pos_z: 0.0, last_crossed_time: -1000.0, dist_to_door: 0.0 };
        w
    };

    unsafe {
        // Player goes straight back
        let mut w = make();
        assert_eq!(dp_player_cross_door(&mut w, 0, 10.0), 1);
        dp_player_set_room(&mut w, 1, 10.5);
        assert_eq!(dp_step(&mut w, 15.0), 0);
        assert_eq!(w.actors[0].room_id, 1);

        // Pursuer dies on the way
        let mut w2 = make();
        assert_eq!(dp_player_cross_door(&mut w2, 0, 10.0), 1);
        w2.actors[0].flags &= !PA_ALIVE;
        assert_eq!(dp_step(&mut w2, 15.0), 0);
        assert_eq!(w2.actors[0].room_id, 1);

        // Pursuer leaves combat
        let mut w3 = make();
        assert_eq!(dp_player_cross_door(&mut w3, 0, 10.0), 1);
        w3.actors[0].flags &= !PA_IN_COMBAT;
        assert_eq!(dp_step(&mut w3, 15.0), 0);
        assert_eq!(w3.actors[0].room_id, 1);

        // Door locks mid-pursuit
        let mut w4 = make();
        assert_eq!(dp_player_cross_door(&mut w4, 0, 10.0), 1);
        w4.doors[0].locked = 1;
        assert_eq!(dp_step(&mut w4, 15.0), 0);
        assert_eq!(w4.actors[0].room_id, 1);
    }
}

/// 66.8: Exhaustive small-case enumeration across 2 rooms, 2 actors, lock/alive/return/save-load asserting every actor is always in exactly one room.
#[test]
fn exhaustive_small_cases_keep_every_actor_in_one_room() {
    let mut checked = 0usize;
    for &a0_elig in &[false, true] {
        for &a1_elig in &[false, true] {
            for &lock_after in &[false, true] {
                for &kill_a0 in &[false, true] {
                    for &player_back in &[false, true] {
                        for &do_save_load in &[false, true] {
                            checked += 1;
                            let mut w = PursuitWorld::default();
                            w.door_count = 1;
                            w.doors[0] = PursuitDoor { door_id: 1, origin_room: 1, dest_room: 2, locked: 0, pad: 0, origin_x: 0.0, origin_y: 0.0, dest_x: 100.0, dest_y: 100.0, dest_z: 0.0, dest_yaw: 0.0 };
                            w.actor_count = 2;
                            w.actors[0] = PursuitActor {
                                actor_id: 1,
                                room_id: 1,
                                flags: if a0_elig { BASE_OK } else { PA_ALIVE | PA_ENABLED },
                                flags2: 0,
                                pad: [0; 2],
                                pos_x: 50.0,
                                pos_y: 0.0,
                                pos_z: 0.0,
                                last_crossed_time: -1000.0,
                                dist_to_door: 0.0,
                            };
                            w.actors[1] = PursuitActor {
                                actor_id: 2,
                                room_id: 1,
                                flags: if a1_elig { BASE_OK } else { PA_ALIVE | PA_ENABLED },
                                flags2: 0,
                                pad: [0; 2],
                                pos_x: 80.0,
                                pos_y: 0.0,
                                pos_z: 0.0,
                                last_crossed_time: -1000.0,
                                dist_to_door: 0.0,
                            };

                            let count_rooms = |world: &PursuitWorld| -> (usize, usize) {
                                let mut r1 = 0;
                                let mut r2 = 0;
                                for i in 0..world.actor_count as usize {
                                    match world.actors[i].room_id {
                                        1 => r1 += 1,
                                        2 => r2 += 1,
                                        other => panic!("invalid room {other}"),
                                    }
                                }
                                assert_eq!(r1 + r2, world.actor_count as usize);
                                (r1, r2)
                            };

                            unsafe {
                                let noted = dp_player_cross_door(&mut w, 0, 10.0);
                                assert_eq!(noted, (a0_elig as u32) + (a1_elig as u32));
                                assert_eq!(count_rooms(&w), (2, 0));

                                if lock_after {
                                    w.doors[0].locked = 1;
                                }
                                if kill_a0 {
                                    w.actors[0].flags &= !PA_ALIVE;
                                }
                                if player_back {
                                    dp_player_set_room(&mut w, 1, 10.5);
                                }
                                if do_save_load {
                                    let mut snap = PursuitSnapshot::default();
                                    dp_save(&w, &mut snap);
                                    w.actors[0].room_id = 99;
                                    dp_load(&mut w, &snap);
                                }

                                let crossed = dp_step(&mut w, 15.0);
                                let (r1, r2) = count_rooms(&w);
                                let expect_a0 = a0_elig && !lock_after && !kill_a0 && !player_back;
                                let expect_a1 = a1_elig && !lock_after && !player_back;
                                let expect_total = (expect_a0 as usize) + (expect_a1 as usize);
                                assert_eq!(crossed as usize, expect_total);
                                assert_eq!((r1, r2), (2 - expect_total, expect_total));
                                if expect_a0 && expect_a1 {
                                    assert!(flat_dist(&w.actors[0], &w.actors[1]) >= 63.9);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    assert_eq!(checked, 64);
}
