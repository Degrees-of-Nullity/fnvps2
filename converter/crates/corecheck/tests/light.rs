//! The laws of docs/invariants.md about the light on people: 1.10.

mod scene;
use room::{Collision, Lights, Room, Spot};
use scene::skin::Skin;
use scene::*;

fn turned(q: [f32; 4], v: [f64; 3]) -> [f64; 3] {
    let [x, y, z, w] = q.map(f64::from);
    let cross = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let t = cross([x, y, z], v).map(|v| v * 2.0);
    let u = cross([x, y, z], t);
    std::array::from_fn(|i| v[i] + w * t[i] + u[i])
}

/// Where a point faces in the room: its normal turned by its first bone and all above it, then by the actor's yaw.
fn faces(skin: &Skin, pose: &[Joint], yaw: f32, point: usize) -> [f64; 3] {
    let (mut n, mut next) = (skin.normals[point].map(|v| f64::from(v) / 127.0), Some(skin.points[point][0].0));
    while let Some(b) = next {
        n = turned(pose[b].turn, n);
        next = skin.bones[b].0;
    }
    let (s, c) = f64::from(yaw).sin_cos();
    [c * n[0] - s * n[1], s * n[0] + c * n[1], n[2]]
}

fn lit(file: &File, pose: &[Joint], points: usize, yaw: f32, l: &Lit, console: bool) -> Vec<f32> {
    let mut out = vec![[0.0f32; 4]; points + 4];
    // Aligned, as the engine's own are.
    let skip = out.as_ptr().align_offset(16);
    unsafe { law_actor_light(file.at(), pose.as_ptr(), [30.0f32, -9.0, 4.0].as_ptr(), yaw, l, out.as_mut_ptr().add(skip), console) };
    out[skip..][..points].iter().map(|p| p[3]).collect()
}

/// A light as the engine makes them: what comes from all sides and from one is no more than all.
fn some_light(r: &mut Random) -> Lit {
    let (n, flat) = (r.point(1.0), r.unit());
    let long = dot(n, n).sqrt().max(1e-3) as f32;
    let strong = r.unit() * (1.0 - flat);
    Lit { tint: [r.unit() * 1.75, 1.0, 1.75], flat, towards: n.map(|v| v / long * strong) }
}

#[test]
fn every_point_is_as_bright_as_the_simple_sum_says() {
    let (mut worst, mut dark, mut points) = (0.0f64, 0, 0);
    for seed in 0..400 {
        let mut r = Random(seed * 7919 + 5);
        let skin = Skin::random(&mut r, 90, 0);
        let (file, pose, yaw, l) = (File::actor(&skin.write()), skin.pose(&mut r), r.around(3.14), some_light(&mut r));
        for console in [false, true] {
            for (i, got) in lit(&file, &pose, skin.points.len(), yaw, &l, console).into_iter().enumerate() {
                let n = faces(&skin, &pose, yaw, i);
                let strong: f64 = (0..3).map(|k| n[k] * f64::from(l.towards[k])).sum();
                let want = (f64::from(l.flat) + strong.max(0.0)).min(1.0);
                worst = worst.max((f64::from(got) - want).abs());
                assert!((f64::from(got) - want).abs() < 2e-5, "seed {seed}, console {console}, point {i}: {got}, not {want}");
                dark += u32::from(strong <= 0.0);
                points += 1;
            }
        }
    }
    println!("{points} points, {dark} turned away, off by {worst:.7} at most");
    assert!(dark > points / 4 && dark < points * 3 / 4);
}

/// The part that aimed fire has chosen: what hangs on its bones is as bright as it can be, all else has half of its light.
#[test]
fn a_part_that_is_picked_out_shines() {
    let (mut bright, mut dim) = (0, 0);
    for seed in 0..200 {
        let mut r = Random(seed * 101 + 7);
        let skin = Skin::random(&mut r, 90, 0);
        let (file, pose, yaw, l) = (File::actor(&skin.write()), skin.pose(&mut r), r.around(3.14), some_light(&mut r));
        let numbers: Vec<u8> = (0..40).map(|_| if r.below(9) == 0 { 255 } else { r.below(6) as u8 }).collect();
        let number = r.below(6) as u8;
        for console in [false, true] {
            let before = lit(&file, &pose, skin.points.len(), yaw, &l, console);
            let mut out = vec![[0.0f32; 4]; skin.points.len() + 4];
            let skip = out.as_ptr().align_offset(16);
            unsafe { law_actor_pick(file.at(), pose.as_ptr(), [30.0f32, -9.0, 4.0].as_ptr(), yaw, &l, numbers.as_ptr(), number, out.as_mut_ptr().add(skip), console) };
            for (i, (p, w)) in out[skip..].iter().zip(&before).enumerate() {
                let own = numbers[skin.points[i][0].0] == number;
                let want = if own { 1.0 } else { 0.5 * w };
                assert!((p[3] - want).abs() < 1e-5, "seed {seed}, point {i}, own {own}: {} not {want}", p[3]);
                if own { bright += 1 } else { dim += 1 }
            }
        }
    }
    assert!(bright > 1000 && dim > bright, "{bright} and {dim}");
}

/// Whatever numbers a file holds: what goes to VU1 is from nothing to all, so no colour leaves its range.
#[test]
fn no_light_and_no_normal_leaves_the_range() {
    for seed in 0..400 {
        let mut r = Random(seed * 31 + 3);
        let mut skin = Skin::random(&mut r, 60, 0);
        skin.normals.iter_mut().for_each(|n| *n = std::array::from_fn(|_| r.next() as i8));
        // Any table of a room, through the engine.
        let mut room = Room::build([0.0; 3], 0.0, vec![], &[], Collision::build(&[]).unwrap());
        let mut any = || -> [u8; 7] { std::array::from_fn(|_| if r.below(3) == 0 { 255 } else { r.next() as u8 }) };
        let spots = (0..8).map(|_| any()).map(|b| Spot { color: [b[0], b[1], b[2]], flat: b[3], towards: [b[4] as i8, b[5] as i8, b[6] as i8] }).collect();
        room.light = Some(Lights { origin: [0.0; 3], cell: [50.0; 3], size: [2; 3], spots });
        let room = File::room(&room.write());
        let (file, pose) = (File::actor(&skin.write()), skin.pose(&mut r));
        for console in [false, true] {
            let mut l = Lit::default();
            unsafe { law_glow(room.at(), r.point(90.0).as_ptr(), &mut l, console) };
            assert!(l.tint.iter().all(|t| (0.0..=1.75).contains(t)), "{l:?}");
            for w in lit(&file, &pose, skin.points.len(), 0.3, &l, console) {
                assert!((0.0..=1.0).contains(&w), "seed {seed}: {w}");
                // Most in a corner is 145: format/actor.md.
                assert!(l.tint.iter().all(|t| (0.0..256.0).contains(&(145.0 * t * w))));
            }
        }
    }
}

/// Lit from the left: a ball is brighter on its left, whichever way it faces.
#[test]
fn a_body_is_brighter_where_the_light_comes_from() {
    let mut r = Random(12);
    let ways: Vec<V3> = (0..200).map(|_| { let n = r.point(1.0); let l = dot(n, n).sqrt().max(1e-3) as f32; n.map(|v| v / l) }).collect();
    let skin = Skin {
        bones: vec![(None, [0.0, 0.0, 50.0])],
        points: ways.iter().map(|n| vec![(0, 1.0, n.map(|v| v * 20.0))]).collect(),
        triangles: vec![(0, [0, 1, 2], [128; 3])],
        textures: 1,
        normals: ways.iter().map(|n| n.map(|v| (v * 127.0).round() as i8)).collect(),
    };
    let file = File::actor(&skin.write());
    let pose = [Joint { turn: [0.0, 0.0, 0.0, 1.0], at: [0.0, 0.0, 50.0, 1.0] }];
    for i in 0..64 {
        let yaw = i as f32 * 0.1 - 3.2;
        // Its left in the room; the light comes from there.
        let left = [-yaw.sin(), yaw.cos(), 0.0];
        let w = lit(&file, &pose, ways.len(), yaw, &Lit { tint: [1.0; 3], flat: 0.4, towards: left.map(|v| v * 0.6) }, true);
        let side = |s: f32| { let v: Vec<f32> = ways.iter().zip(&w).filter(|(n, _)| n[1] * s > 0.3).map(|(_, w)| *w).collect(); v.iter().sum::<f32>() / v.len() as f32 };
        assert!(side(1.0) > side(-1.0) * 1.5, "yaw {yaw}: {} {}", side(1.0), side(-1.0));
    }
}

/// What the engine adds for people: `BACK` and `BRIGHTER` of runtime/core/glow.h.
fn on_people(s: &Spot, n: V3) -> V3 {
    let flat = f32::from(s.flat) / 255.0;
    let facing = (0..3).map(|k| n[k] * f32::from(s.towards[k]) / 127.0).sum::<f32>().max(0.0);
    let color = s.color.map(|c| f32::from(c) / 128.0);
    let more = (1.75 / color.iter().copied().fold(0.0, f32::max)).min(1.35);
    color.map(|c| c * more * (flat + (1.0 - flat) * (0.3 + 0.7 * facing)).min(1.0))
}

/// In the middle of a place the engine has what the file says, with that; between places it is never outside of what they say.
#[test]
fn the_engine_finds_the_place() {
    let mut r = Random(6);
    let floor = [[-400.0f32, -300.0, 12.0], [500.0, -300.0, 12.0], [-400.0, 200.0, 12.0]];
    let upstairs = floor.map(|p| [p[0], p[1], p[2] + 256.0]);
    let lights = Lights::over(&[floor, upstairs], |p, n| [0.6 + 0.3 * n[0] * (p[0] / 500.0), 0.5 + p[2] / 1000.0, 0.4]);
    let mut room = Room::build([0.0; 3], 0.0, vec![], &[], Collision::build(&[floor]).unwrap());
    room.light = Some(lights.clone());
    let file = File::room(&room.write());
    let at = |p: V3, console| { let mut l = Lit::default(); unsafe { law_glow(file.at(), [p[0], p[1], p[2] - room::light::CHEST].as_ptr(), &mut l, console) }; l };
    for console in [false, true] {
        for (i, s) in lights.spots.iter().enumerate() {
            let l = at(lights.at(i), console);
            for _ in 0..4 {
                let n = r.point(1.0);
                let n = n.map(|v| v / dot(n, n).sqrt().max(1e-3) as f32);
                let w = (l.flat + (0..3).map(|k| n[k] * l.towards[k]).sum::<f32>().max(0.0)).min(1.0);
                assert!((0..3).all(|k| (l.tint[k] * w - on_people(s, n)[k]).abs() < 0.012), "place {i}: {l:?} {s:?}");
            }
        }
        for _ in 0..2000 {
            let l = at(r.point(900.0), console);
            let range = |k: usize| lights.spots.iter().map(|s| f32::from(s.color[k]) / 128.0).fold((9.0f32, 0.0f32), |a, v| (a.0.min(v), a.1.max(v)));
            assert!((0..3).all(|k| (range(k).0 - 1e-4..=range(k).1 * 1.35 + 1e-4).contains(&l.tint[k])), "{l:?}");
        }
    }
    let nan = at([f32::NAN, 0.0, f32::INFINITY], false);
    assert!(nan.sound(), "{nan:?}");
}

/// Halfway between two lamps from opposite sides nobody stands in the dark: a body has as much light as at either on average.
#[test]
fn lights_that_cancel_leave_their_light() {
    let spot = |x: i8| Spot { color: [128; 3], flat: 26, towards: [x, 0, 0] };
    let mut room = Room::build([0.0; 3], 0.0, vec![], &[], Collision::build(&[]).unwrap());
    room.light = Some(Lights { origin: [0.0; 3], cell: [100.0; 3], size: [2, 1, 1], spots: vec![spot(127), spot(-127)] });
    let file = File::room(&room.write());
    let mean = |x: f32| {
        let mut l = Lit::default();
        unsafe { law_glow(file.at(), [x, 0.0, 0.0].as_ptr(), &mut l, true) };
        // A ball has a quarter of a light from one side.
        l.tint[0] * (l.flat + dot(l.towards, l.towards).sqrt() as f32 * 0.25)
    };
    for x in [10.0, 30.0, 50.0, 80.0] {
        assert!((mean(x) - mean(0.0)).abs() < 0.13 * mean(0.0), "{x}: {} {}", mean(x), mean(0.0));
    }
}
