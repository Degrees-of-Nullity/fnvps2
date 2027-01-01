//! Doors, with the engine's own code. The ignored test goes through the doors of converted rooms:
//! ROOMS="a.room;b.room" cargo test --release -p corecheck --test doors -- --ignored --nocapture

use corecheck as _; // links the C++
use room::{Collision, Door, Room};

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
struct Player {
    feet: [f32; 3],
    yaw: f32,
    pitch: f32,
    fall: f32,
    eye_lag: f32,
    grounded: bool,
    low: bool,
    sinks: f32,
    drop: f32,
    landed: f32,
    spared: bool,
}
#[repr(C)]
struct Wish([f32; 4]);
#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct Block([u8; 16]);

extern "C" {
    fn core_door_ahead(room: *const Block, p: *const Player) -> i32;
    fn core_door_enter(p: *mut Player, room: *const Block, door: *const f32);
    fn core_move(p: *mut Player, room: *const Block, wish: *const Wish, dt: f32);
}

fn memory(r: &Room) -> Vec<Block> {
    let d = r.write();
    let mut v = vec![Block([0; 16]); d.len() / 16 + 2];
    unsafe { std::ptr::copy_nonoverlapping(d.as_ptr(), v.as_mut_ptr().cast(), d.len()) };
    v
}

fn enter(room: &[Block], d: &Door) -> Player {
    let (a, b) = (d.at, d.arrival);
    let raw = [a[0], a[1], a[2], f32::from_bits(d.target), b[0], b[1], b[2], d.yaw];
    let mut p = Player::default();
    unsafe { core_door_enter(&mut p, room.as_ptr(), raw.as_ptr()) };
    p
}

/// The farthest one gets from where one arrives, walking straight in 16 directions.
fn freedom(room: &[Block], start: Player) -> f32 {
    (0..16)
        .map(|i| {
            let mut p = Player { yaw: i as f32 * std::f32::consts::TAU / 16.0, ..start };
            for _ in 0..30 {
                unsafe { core_move(&mut p, room.as_ptr(), &Wish([1.0, 0.0, 0.0, 0.0]), 1.0 / 30.0) };
            }
            (p.feet[0] - start.feet[0]).hypot(p.feet[1] - start.feet[1])
        })
        .fold(0.0, f32::max)
}

#[test]
fn the_door_ahead_is_found_and_leads_to_the_floor() {
    let s = 500.0;
    let floor = [[[-s, -s, 0.0], [s, -s, 0.0], [s, s, 0.0]], [[-s, -s, 0.0], [s, s, 0.0], [-s, s, 0.0]]];
    let mut r = Room::build([0.0; 3], 0.0, vec![], &[], Collision::build(&floor).unwrap());
    let door = |x: f32, y: f32| Door { at: [x, y, 60.0], target: 9, arrival: [x, y, 12.0], yaw: 1.0 };
    r.doors = vec![door(120.0, 0.0), door(0.0, 100.0), door(-20.0, 0.0)];
    let m = memory(&r);
    let ahead = |x: f32, yaw: f32| unsafe { core_door_ahead(m.as_ptr(), &Player { feet: [x, 0.0, 0.0], yaw, ..Default::default() }) };
    assert_eq!(ahead(30.0, 0.0), 0);
    assert_eq!(ahead(30.0, 1.8), 1);
    assert_eq!(ahead(0.0, 0.0), 2); // close enough to touch
    assert_eq!(ahead(-200.0, 3.0), -1); // behind
    assert_eq!(ahead(-280.0, 0.0), -1); // too far
    let p = enter(&m, &r.doors[0]);
    assert!(p.grounded && p.feet[2] == 0.0 && p.yaw == 1.0 && p.eye_lag == 0.0, "{p:?}");

    // Doors directly ahead in XY but too low or too high in Z are ignored.
    let mut rz = Room::build([0.0; 3], 0.0, vec![], &[], Collision::build(&floor).unwrap());
    rz.doors = vec![
        Door { at: [80.0, 0.0, -200.0], target: 9, arrival: [80.0, 0.0, 0.0], yaw: 0.0 },
        Door { at: [80.0, 0.0, 300.0], target: 9, arrival: [80.0, 0.0, 0.0], yaw: 0.0 },
    ];
    let mz = memory(&rz);
    assert_eq!(unsafe { core_door_ahead(mz.as_ptr(), &Player { feet: [0.0; 3], yaw: 0.0, ..Default::default() }) }, -1);
}

#[test]
#[ignore = "needs ROOMS, a list of room files separated by semicolons"]
fn doors_of_converted_rooms_can_be_used() {
    let rooms: Vec<Room> = std::env::var("ROOMS").expect("ROOMS").split(';').map(|f| Room::read(&std::fs::read(f).unwrap()).unwrap()).collect();
    let mut bad = 0;
    for from in &rooms {
        for d in &from.doors {
            let Some(to) = rooms.iter().find(|r| r.id == d.target) else { continue };
            let p = enter(&memory(to), d);
            let free = freedom(&memory(to), p);
            let back = to.doors.iter().any(|b| b.target == from.id);
            let ok = p.grounded && free > 60.0 && back;
            bad += u32::from(!ok);
            println!("{:08X} -> {:08X}: on the floor {}, can walk {free:.0}, way back {back}{}", from.id, to.id, p.grounded, if ok { "" } else { "  BAD" });
        }
    }
    assert_eq!(bad, 0);
}
