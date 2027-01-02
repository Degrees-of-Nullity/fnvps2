//! Movement: laws 36.1 to 36.6.

use kilnlight::rats::more::{NEST, OLD, PEGS, PEG_GUN, POKER, RAT_KIND, RATS, SLY};
use kilnlight::tale;
use playcheck::aimed::{event, Event};
use playcheck::playing::{errands, gait_sizes, Files, Input, Playing, L1, R1, SQUARE, TRIANGLE};
use playcheck::Aligned;
use room::Collision;
use story::small::id;
use std::sync::Mutex;

static SWITCH: Mutex<()> = Mutex::new(());

#[cfg(target_os = "linux")]
#[repr(C)]
struct Mallinfo2 {
    arena: usize,
    ordblks: usize,
    smblks: usize,
    hblks: usize,
    hblkhd: usize,
    usmblks: usize,
    fsmblks: usize,
    uordblks: usize,
    fordblks: usize,
    keepcost: usize,
}
#[cfg(target_os = "linux")]
extern "C" {
    fn mallinfo2() -> Mallinfo2;
}
/// Bytes of the heap in use, where the C library tells it; elsewhere nothing is compared.
#[cfg(target_os = "linux")]
fn heap_in_use() -> usize { unsafe { mallinfo2().uordblks } }
#[cfg(not(target_os = "linux"))]
fn heap_in_use() -> usize { 0 }
const PICTURE: f32 = 1.0 / 29.97;

struct Set {
    files: Files,
    story: story::Story,
    font: Aligned,
}
fn set() -> Set {
    set_with(false)
}
fn set_with(open_yard: bool) -> Set {
    let mut t = tale::make();
    if open_yard {
        let floor = vec![
            [[-2000.0, -2000.0, 0.0], [2000.0, -2000.0, 0.0], [2000.0, 2000.0, 0.0]],
            [[-2000.0, -2000.0, 0.0], [2000.0, 2000.0, 0.0], [-2000.0, 2000.0, 0.0]],
        ];
        t.rooms[1].collision = Collision::build(&floor).expect("open test floor");
    }
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    Set {
        files: Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap(),
        story: t.story,
        font: Aligned::new(&roomtool::style::ours().write().unwrap()),
    }
}
fn replace_cast(orig: &[u8], room: &room::Room, bodies: &[(u16, Vec<u8>)]) -> Vec<u8> {
    let moff = u32::from_le_bytes(orig[20..24].try_into().unwrap()) as usize;
    let mlen = u32::from_le_bytes(orig[24..28].try_into().unwrap()) as usize;
    let models = (mlen > 0).then(|| &orig[moff..moff + mlen]);
    let refs: Vec<(u16, &[u8])> = bodies.iter().map(|(k, b)| (*k, b.as_slice())).collect();
    let cast = story::cast(&refs, models);
    let ways = playcheck::squares(&Aligned::new(&room.write())).map().bytes().expect("small room");
    story::with_ways(cast, &ways)
}
fn set_with_gun() -> Set {
    set_armed(PEG_GUN)
}
/// The rats are people, and each has this weapon and pegs for a gun.
fn set_armed(weapon: u32) -> Set {
    let mut t = tale::make();
    let [kind, gun, pegs] = [RAT_KIND, weapon, PEGS].map(|i| t.story.known_form(i).unwrap());
    let (first, _) = t.story.links([gun, 1, pegs, 60]);
    let rat = t.story.persons.iter_mut().find(|p| p.form == kind).unwrap();
    (rat.first_item, rat.items) = (first, 2);
    rat.flags &= !4;
    let human = kilnlight::clay::person(&kilnlight::clay::ANSA).write().unwrap();
    let cat = kilnlight::clay::cat().write().unwrap();
    let body = t.casts[1].clone();
    t.casts[1] = replace_cast(&body, &t.rooms[1], &[(1, human.clone()), (2, cat), (kilnlight::rats::RAT, human)]);
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    Set {
        files: Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap(),
        story: t.story,
        font: Aligned::new(&roomtool::style::ours().write().unwrap()),
    }
}
impl Set {
    fn f(&self, id: u32) -> story::Form {
        self.story.known_form(id).unwrap()
    }
    fn yard_play(&self, font: bool, kill_rats: bool) -> Playing<'_> {
        let mut p = Playing::new(&self.files, &errands(tale::ERRANDS), font.then_some(&self.font));
        while p.step(None, PICTURE).unwrap().errand < tale::OUT as i32 {}
        while p.step(Some(&Input::default()), PICTURE).unwrap().room == 0 {}
        for _ in 0..10 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        p.set_value(16, 1e9);
        if kill_rats {
            for &r in &RATS {
                p.kill(self.f(r));
            }
        }
        p
    }
    fn yard(&self, font: bool) -> Playing<'_> {
        self.yard_play(font, true)
    }
    fn armed_behind(&self, dt: f32) -> Playing<'_> {
        let mut p = self.yard(true);
        p.from_behind();
        p.step(Some(&Input { pressed: 512, held: 512, ..Default::default() }), dt).unwrap();
        for _ in 0..60 {
            p.step(Some(&Input::default()), dt).unwrap();
        }
        p
    }
}


fn qangle(a: &[f32; 8], b: &[f32; 8]) -> f32 {
    let d: f32 = (0..4).map(|i| a[i] * b[i]).sum::<f32>().abs().min(1.0);
    2.0 * d.acos()
}

fn matrix_angle(a: &[f32; 16], b: &[f32; 16]) -> f32 {
    // Columns 0, 1, 2 are the bone's axes in the world.
    let mut trace = 0.0;
    for c in 0..3 {
        for r in 0..3 {
            trace += a[4 * c + r] * b[4 * c + r];
        }
    }
    ((trace - 1.0) * 0.5).clamp(-1.0, 1.0).acos()
}

fn reset(seed: &mut u64) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    ((*seed >> 40) as f32) / 16_777_216.0
}

/// 36.1: switched off every pose is today's; switched on unarmed ground poses and every digest are the same.
#[test]
fn gait_switch_keeps_unarmed_ground_and_digests() {
    let _guard = SWITCH.lock().unwrap_or_else(|e| e.into_inner());
    let s = set();
    let me = s.f(id::ME);
    let mut r = 991u64;
    let mut inputs = Vec::new();
    for i in 0..240 {
        if i % 12 == 0 {
            inputs.push(Input { walk: [reset(&mut r) * 1.6 - 0.8, reset(&mut r) * 1.6 - 0.8], look: [reset(&mut r) * 1.6 - 0.8, reset(&mut r) * 0.5 - 0.25], ..Default::default() });
        } else {
            inputs.push(Input::default());
        }
    }
    let run = |on: bool| -> Vec<(u32, Vec<u64>)> {
        let mut p = s.yard(false);
        p.gait(Some(on));
        for _ in 0..30 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        let mut out = Vec::new();
        for input in &inputs {
            p.step(Some(input), PICTURE).unwrap();
            let pose = p.pose(me);
            let bits: Vec<u64> = pose.iter().flatten().map(|v| u64::from(v.to_bits())).collect();
            out.push((p.digest(), bits));
        }
        out
    };
    let off = run(false);
    let on = run(true);
    p_restore(true);
    assert_eq!(off, on, "unarmed ground poses or digest changed with the switch on");

    // The whole opening, its fights and its doors: the same digest at every checked step.
    let total = errands(tale::ERRANDS).len() / 12;
    let check_errands = |on: bool| -> (u32, Vec<u32>) {
        let mut p = Playing::new(&s.files, &errands(tale::ERRANDS), None);
        p.gait(Some(on));
        let mut seen = Vec::new();
        for i in 0..(60 * 400) {
            let st = p.step(None, PICTURE).unwrap();
            if i % 30 == 0 {
                seen.push(p.digest());
            }
            assert_eq!(st.failed, 0, "errand {} failed", st.errand);
            if st.errand as usize >= total {
                break;
            }
        }
        (p.digest(), seen)
    };
    let a = check_errands(false);
    let b = check_errands(true);
    p_restore(true);
    assert_eq!(a, b, "digests differ between switch off and on");
}

fn p_restore(on: bool) {
    // A tiny game switch reset, independent of any particular Playing.
    let s = set();
    let mut p = Playing::new(&s.files, &[], None);
    p.gait(Some(on));
}

/// 36.2: armed and moving, the weapon is within 2 units (except hips up/down) and 3 degrees of AIM.
#[test]
fn armed_movement_keeps_aim_weapon() {
    let _guard = SWITCH.lock().unwrap_or_else(|e| e.into_inner());
    let s = set();
    let me = s.f(id::ME);
    let dt = 1.0 / 30.0;
    let mut p = s.armed_behind(dt);
    p.gait(Some(true));
    let wb = p.find_bone(me, 2, 0);
    assert!(wb >= 0, "the player's body has a weapon bone");
    let dirs = [(0.0, 1.0), (0.7071, 0.7071), (1.0, 0.0), (0.7071, -0.7071), (0.0, -1.0), (-0.7071, -0.7071), (-1.0, 0.0), (-0.7071, 0.7071)];
    let mut checked = 0;
    for speed in [0.35f32, 0.5, 0.8] {
        for &(dx, dy) in &dirs {
            p.put([-100.0, -200.0, 0.0]);
            for _ in 0..12 {
                p.step(Some(&Input::default()), dt).unwrap();
            }
            let input = Input { walk: [dx * speed, dy * speed], ..Default::default() };
            for i in 0..28 {
                let st = p.step(Some(&input), dt).unwrap();
                if i < 4 || st.role == 0 || st.role == 3 {
                    continue;
                }
                let cur = p.bone(me, wb).expect("weapon bone");
                let aim = p.aim_bone(me, wb).expect("aim bone");
                let dx0 = cur[12] - aim[12];
                let dy0 = cur[13] - aim[13];
                let horizontal = (dx0 * dx0 + dy0 * dy0).sqrt();
                let turn = matrix_angle(&cur, &aim);
                assert!(horizontal <= 2.0, "weapon {horizontal:.3} units sideways from AIM, speed {speed}, dir {dx},{dy}");
                assert!(turn <= 3.0f32.to_radians(), "weapon turned {:.3} rad from AIM, speed {speed}, dir {dx},{dy}", turn);
                checked += 1;
            }
        }
    }
    // In the air, moving and standing, the armed weapon also keeps AIM while the held RUN legs come in and leave.
    for moving in [true, false] {
        p.put([-100.0, -200.0, 0.0]);
        for _ in 0..20 {
            p.step(Some(&Input::default()), dt).unwrap();
        }
        let walk = if moving { [0.4f32, 0.2] } else { [0.0, 0.0] };
        for i in 0..24 {
            let input = Input { walk, pressed: if i == 0 { 8 } else { 0 }, held: if i == 0 { 8 } else { 0 }, ..Default::default() };
            p.step(Some(&input), dt).unwrap();
            let cur = p.bone(me, wb).expect("weapon bone in air");
            let aim = p.aim_bone(me, wb).expect("aim bone in air");
            let dx0 = cur[12] - aim[12];
            let dy0 = cur[13] - aim[13];
            assert!((dx0 * dx0 + dy0 * dy0).sqrt() <= 2.0, "weapon in air {moving} frame {i} left AIM sideways");
            assert!(matrix_angle(&cur, &aim) <= 3.0f32.to_radians(), "weapon in air {moving} frame {i} turned from AIM");
            checked += 1;
        }
    }
    p.gait(Some(true));
    assert!(checked > 200, "checked too little ({checked})");

    // Everybody in a fight: an armed rat that walks while fighting keeps its aim too.
    let sg = set_with_gun();
    let mut np = sg.yard_play(true, false);
    let rat = sg.f(RATS[0]);
    np.enemies(rat);
    np.gait(Some(true));
    let wb = np.find_bone(rat, 2, 0);
    assert!(wb >= 0, "the rat's body has a weapon bone");
    let mut npc_checked = 0;
    for i in 0..420 {
        if i % 20 == 0 {
            np.put([-120.0, -180.0, 0.0]);
        }
        np.set_value(16, 1e9);
        np.step(Some(&Input::default()), dt).unwrap();
        let role = np.role(rat);
        if role != 1 && role != 2 && role != 9 {
            continue;
        }
        let cur = np.bone(rat, wb).expect("rat weapon bone");
        let aim = np.aim_bone(rat, wb).expect("rat aim bone");
        let dx0 = cur[12] - aim[12];
        let dy0 = cur[13] - aim[13];
        let horizontal = (dx0 * dx0 + dy0 * dy0).sqrt();
        let turn = matrix_angle(&cur, &aim);
        assert!(horizontal <= 2.0, "rat weapon {horizontal:.3} units from AIM");
        assert!(turn <= 3.0f32.to_radians(), "rat weapon turned {turn:.3} rad from AIM");
        npc_checked += 1;
    }
    np.gait(Some(true));
    assert!(npc_checked > 10, "the armed rat never moved in a fight ({npc_checked})");
}

/// 55.31: a poker is held as what one hits with is held, by the player and by others. A body without a movement for that kind of weapon, as ours is
/// for a gun, has the one for all. And from one to the other the hands go, they do not jump.
#[test]
fn each_kind_of_weapon_is_held_in_its_own_way() {
    const AIM: u32 = 3;
    const HOLD_BLOW: u32 = actor::HOLD + 1;
    let _guard = SWITCH.lock().unwrap_or_else(|e| e.into_inner());
    let far = |a: [f32; 16], b: [f32; 16]| (12..15).map(|i| (a[i] - b[i]).powi(2)).sum::<f32>().sqrt();
    let s = set();
    let (me, poker, gun) = (s.f(id::ME), s.f(POKER), s.f(PEG_GUN));
    let mut p = s.armed_behind(PICTURE);
    p.give(poker, 1);
    let hand = p.find_bone(me, 2, 0);
    let mut last = p.bone(me, hand).unwrap();
    assert!(far(last, p.role_bone(me, AIM, hand).unwrap()) < 0.5, "a gun as everything");
    for (item, role, other) in [(poker, HOLD_BLOW, AIM), (gun, AIM, HOLD_BLOW)] {
        event(&mut p, Event::Wear, item);
        let (mut jump, mut way) = (0.0f32, 0.0);
        for _ in 0..90 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
            let now = p.bone(me, hand).unwrap();
            (jump, way, last) = (jump.max(far(now, last)), way + far(now, last), now);
        }
        assert!(far(last, p.role_bone(me, role, hand).unwrap()) < 0.5, "{item:x} is held as the movement {role} has it");
        assert!(far(last, p.role_bone(me, other, hand).unwrap()) > 8.0, "{item:x} is not held as the movement {other} has it");
        assert!(way > 8.0 && jump < way * 0.45, "the hand jumps {jump:.1} of {way:.1} units");
    }
    // And on the way, where only the upper half holds it: seen from the feet, on the ground and in the air.
    for jumps in [false, true] {
        for (item, role) in [(poker, HOLD_BLOW), (gun, AIM)] {
            p.put([-100.0, -200.0, 0.0]);
            let seen = |p: &Playing| { let (b, f) = (p.bone(me, hand).unwrap(), p.state().feet); [b[12] - f[0], b[13] - f[1], b[14] - f[2]] };
            let (mut last, mut jump, mut way, mut walked) = ([0.0f32; 3], 0.0f32, 0.0f32, 0);
            for i in 0..40 {
                if i == 15 { event(&mut p, Event::Wear, item) }
                let up = if jumps && i == 13 { 8 } else { 0 };
                let walks = p.step(Some(&Input { walk: [0.0, 0.5], pressed: up, held: up, ..Default::default() }), PICTURE).unwrap().role;
                let now = seen(&p);
                if i >= 15 {
                    let d = (0..3).map(|k| (now[k] - last[k]).powi(2)).sum::<f32>().sqrt();
                    (jump, way, walked) = (jump.max(d), way + d, walked + u32::from(walks == 1 || walks == 2));
                }
                last = now;
            }
            assert!(walked > 15, "{walked} pictures on the way");
            assert!(way > 8.0 && jump < way * 0.3, "to movement {role} on the way (in the air: {jumps}): the hand jumps {jump:.1} of {way:.1} units");
        }
    }
    // Somebody who fights with it: while they stand and do not strike just now, and while they walk.
    let armed = set_armed(POKER);
    let mut p = armed.yard_play(true, false);
    let rat = armed.f(RATS[0]);
    p.enemies(rat);
    let hand = p.find_bone(rat, 2, 0);
    let (mut stands, mut walks) = (0, 0);
    for _ in 0..600 {
        p.set_value(16, 1e9);
        p.step(Some(&Input::default()), PICTURE).unwrap();
        let (role, aim) = (p.role(rat), p.aim_bone(rat, hand).unwrap());
        if role != 3 && role != 1 && role != 2 { continue }
        assert!(far(aim, p.role_bone(rat, HOLD_BLOW, hand).unwrap()) < 0.01, "what the others call aiming is the movement of the poker");
        if role == 3 { stands += 1 } else { walks += 1 }
    }
    assert!(stands > 20 && walks > 5, "{stands} pictures standing ready, {walks} on the way");
}

/// Measure the largest slide of a grounded foot as a share of all its ways in the measured frames.
/// A foot is on the ground while its lowest point is within 0.5 units of the lowest it reaches in the walk.
fn foot_ratios(p: &mut Playing, me: story::Form, input: &Input, dt: f32, frames: usize) -> f32 {
    let mut track: Vec<([f32; 3], [f32; 3])> = Vec::new();
    for _ in 0..frames {
        p.step(Some(input), dt).unwrap();
        track.push((p.bone_low(me, 8).unwrap(), p.bone_low(me, 10).unwrap()));
    }
    let min8 = track[15..].iter().map(|f| f.0[2]).fold(f32::MAX, f32::min);
    let min10 = track[15..].iter().map(|f| f.1[2]).fold(f32::MAX, f32::min);
    let mut worst = 0.0f32;
    for (which, low) in [(0usize, min8), (1, min10)] {
        let (mut slide, mut way) = (0.0f32, 0.0f32);
        for i in 15..frames {
            let (prev, cur) = (track[i - 1], track[i]);
            let (old, now) = if which == 0 { (prev.0, cur.0) } else { (prev.1, cur.1) };
            let d = ((now[0] - old[0]).powi(2) + (now[1] - old[1]).powi(2)).sqrt();
            way += d;
            if now[2] <= low + 0.5 {
                slide += d;
            }
        }
        worst = worst.max(slide / way.max(0.001));
    }
    worst
}

/// 36.3: walking and running to eight sides at three speeds, a foot slides at most 15 % of its way,
/// or no more than the forward walk itself does. Here the before and after numbers are measured.
#[test]
fn feet_slide_no_more_than_forward_walk() {
    let _guard = SWITCH.lock().unwrap_or_else(|e| e.into_inner());
    let s = set_with(true);
    let me = s.f(id::ME);
    let dt = 1.0 / 30.0;
    let dirs = [(0.0f32, 1.0f32), (0.7071, 0.7071), (1.0, 0.0), (0.7071, -0.7071), (0.0, -1.0), (-0.7071, -0.7071), (-1.0, 0.0), (-0.7071, 0.7071)];
    let speeds = [0.35f32, 0.5, 0.75];
    let measure = |on: bool| -> Vec<Vec<f32>> {
        let mut p = s.armed_behind(dt);
        p.gait(Some(on));
        let mut rows = Vec::new();
        for &speed in &speeds {
            let mut row = Vec::new();
            for &(dx, dy) in &dirs {
                p.put([0.0, 0.0, 0.0]);
                for _ in 0..40 {
                    p.step(Some(&Input::default()), dt).unwrap();
                }
                let input = Input { walk: [dx * speed, dy * speed], ..Default::default() };
                row.push(foot_ratios(&mut p, me, &input, dt, 120));
            }
            rows.push(row);
        }
        p.gait(Some(true));
        rows
    };
    let before = measure(false);
    let after = measure(true);
    let d = |x: f32| format!("{:.1}%", x * 100.0);
    for (si, speed) in speeds.iter().enumerate() {
        println!("speed {speed}: before {:?} after {:?}", before[si].iter().map(|v| d(*v)).collect::<Vec<_>>(), after[si].iter().map(|v| d(*v)).collect::<Vec<_>>());
        let forward = after[si][0];
        let bound = forward.max(0.15);
        for (di, &v) in after[si].iter().enumerate() {
            assert!(v <= bound + 1e-4, "speed {speed}, side {di}: foot slides {:.1}% of its way (forward {:.1}%)", v * 100.0, forward * 100.0);
        }
    }
    let worst_before = before.iter().flatten().fold(0.0f32, |a, b| a.max(*b));
    let worst_after = after.iter().flatten().fold(0.0f32, |a, b| a.max(*b));
    println!("worst before {:.1}%, after {:.1}%", worst_before * 100.0, worst_after * 100.0);
    assert!(worst_after < worst_before, "the new gait did not reduce the worst slide");

    // The hips take 0.15 s, never one picture.
    let mut h = s.armed_behind(dt);
    h.gait(Some(true));
    h.put([0.0, 0.0, 0.0]);
    for _ in 0..20 {
        h.step(Some(&Input::default()), dt).unwrap();
    }
    let right = Input { walk: [0.5, 0.0], ..Default::default() };
    h.step(Some(&right), dt).unwrap();
    let one = h.gait_probe(me).0[1].abs();
    assert!(one > 0.02 && one < 0.8, "hips jumped in one picture: {one}");
    for _ in 0..5 {
        h.step(Some(&right), dt).unwrap();
    }
    let done = h.gait_probe(me).0[1].abs();
    assert!((done - 1.0472).abs() < 0.12, "hips did not reach 60 deg in 0.15 s: {done}");

    // 100/80 hysteresis: no flipping to and fro.
    h.put([0.0, 0.0, 0.0]);
    for _ in 0..20 {
        h.step(Some(&Input::default()), dt).unwrap();
    }
    let dir = |deg: f32| {
        let a = deg.to_radians();
        Input { walk: [-0.5 * a.sin(), 0.5 * a.cos()], ..Default::default() }
    };
    for (deg, want) in [(95.0f32, false), (106.0, true), (90.0, true), (75.0, false)] {
        for _ in 0..25 {
            h.step(Some(&dir(deg)), dt).unwrap();
        }
        let back = h.gait_probe(me).1 & 4 != 0;
        assert_eq!(back, want, "back at {deg} deg: {back}, wanted {want}");
    }
    h.gait(Some(true));
}

/// 36.4: at 30 and 60 pictures a second no bone turns more in one picture than it does at most in RUN,
/// whatever is pressed: random ways, turns, drawing and putting away, jumps.
#[test]
fn no_bone_turns_more_than_in_run() {
    let _guard = SWITCH.lock().unwrap_or_else(|e| e.into_inner());
    let s = set();
    let me = s.f(id::ME);
    for dt in [1.0f32 / 30.0, 1.0 / 60.0] {
        // What one bone can do at most in RUN: the largest turn between two moments of a full cycle.
        let mut p = s.yard(true);
        p.gait(Some(false));
        p.from_behind();
        for _ in 0..30 {
            p.step(Some(&Input::default()), dt).unwrap();
        }
        let mut frames: Vec<Vec<[f32; 8]>> = Vec::new();
        for _ in 0..(2.0 / dt) as usize {
            p.step(Some(&Input { walk: [0.0, 1.0], ..Default::default() }), dt).unwrap();
            frames.push(p.shown(me));
        }
        let mut run_range = 0.0f32;
        for i in 0..frames.len() {
            for j in i + 1..frames.len() {
                if frames[i].is_empty() || frames[i].len() != frames[j].len() {
                    continue;
                }
                for b in 1..frames[i].len() {
                    run_range = run_range.max(qangle(&frames[i][b], &frames[j][b]));
                }
            }
        }
        assert!(run_range > 0.5, "RUN range too small: {run_range}");

        let mut p = s.armed_behind(dt);
        p.gait(Some(true));
        let mut r = 4242u64;
        let mut input = Input::default();
        let mut prev = p.shown(me);
        let mut worst = 0.0f32;
        let mut worst_at = (0usize, 0usize);
        for i in 0..12_000 {
            if i % 12 == 0 {
                input.walk = [reset(&mut r) * 2.0 - 1.0, reset(&mut r) * 2.0 - 1.0];
                let walk_len = (input.walk[0] * input.walk[0] + input.walk[1] * input.walk[1]).sqrt();
                if walk_len > 1.0 {
                    input.walk[0] /= walk_len;
                    input.walk[1] /= walk_len;
                }
                input.look = [reset(&mut r) * 2.0 - 1.0, reset(&mut r) * 0.5 - 0.25];
                let k = (reset(&mut r) * 3.0) as u32;
                input.pressed = match k {
                    0 => 512, // R1: draw
                    1 => 4,   // SQUARE: put away
                    _ => 8,   // TRIANGLE: jump
                };
                input.held = input.pressed;
            } else {
                input.pressed = 0;
                input.held &= 4;
            }
            p.step(Some(&input), dt).unwrap();
            let now = p.shown(me);
            if !prev.is_empty() && prev.len() == now.len() {
                for b in 1..now.len() {
                    let a = qangle(&prev[b], &now[b]);
                    if a > worst {
                        worst = a;
                        worst_at = (i, b);
                    }
                }
            }
            prev = now;
        }
        p.gait(Some(true));
        println!("dt {dt:.4}: RUN range {run_range:.3} rad, worst {worst:.3} rad at picture {} bone {}", worst_at.0, worst_at.1);
        assert!(worst <= run_range + 1e-4, "a bone turned {worst:.3} rad in one picture, RUN range is {run_range:.3} at dt {dt}");
    }

    // In the air (also unarmed): the held RUN pose with the feet farthest apart, taken in 0.1 s and left in 0.15 s.
    let dt = 1.0 / 60.0;
    let mut a = s.yard(false);
    a.gait(Some(true));
    a.put([-100.0, -200.0, 0.0]);
    for _ in 0..20 {
        a.step(Some(&Input::default()), dt).unwrap();
    }
    a.step(Some(&Input { pressed: 8, held: 8, ..Default::default() }), dt).unwrap();
    for _ in 0..5 {
        a.step(Some(&Input::default()), dt).unwrap();
    }
    let held = a.air_pose(me);
    let now = a.pose(me);
    assert!(!held.is_empty() && held.len() == now.len(), "no air pose cache");
    let far = now.iter().zip(&held).map(|(x, y)| qangle(x, y)).fold(0.0f32, f32::max);
    assert!(far < 0.01, "after 0.1 s in air the held RUN pose is off by {far}");
    // It was taken over time, not in one picture.
    let mut b = s.yard(false);
    b.gait(Some(true));
    b.put([-100.0, -200.0, 0.0]);
    for _ in 0..20 {
        b.step(Some(&Input::default()), dt).unwrap();
    }
    b.step(Some(&Input { pressed: 8, held: 8, ..Default::default() }), dt).unwrap();
    let bheld = b.air_pose(me);
    let bnow = b.pose(me);
    let early = bnow.iter().zip(&bheld).map(|(x, y)| qangle(x, y)).fold(0.0f32, f32::max);
    assert!(early > 0.02, "the air pose came in one picture");
    while b.state().feet[2] > 0.2 || b.state().feet[2] == 0.0 {
        b.step(Some(&Input::default()), dt).unwrap();
        if b.state().feet[2] <= 0.01 {
            break;
        }
    }
    for _ in 0..4 {
        b.step(Some(&Input::default()), dt).unwrap();
    }
    let during = b.pose(me).iter().zip(&bheld).map(|(x, y)| qangle(x, y)).fold(0.0f32, f32::max);
    assert!(during > 0.01, "the air pose left before 0.15 s after landing");
    for _ in 0..8 {
        b.step(Some(&Input::default()), dt).unwrap();
    }
    let after = b.pose(me).iter().zip(&bheld).map(|(x, y)| qangle(x, y)).fold(0.0f32, f32::max);
    assert!(after > during, "the air pose stayed after landing");
    a.gait(Some(true));
    b.gait(Some(true));
}

/// 36.5: every point of the body stays in the box (or the box grows with them).
#[test]
fn gait_body_stays_in_box_and_parts_attached() {
    let _guard = SWITCH.lock().unwrap_or_else(|e| e.into_inner());
    let s = set();
    let me = s.f(id::ME);
    let dt = 1.0 / 30.0;
    let mut p = s.armed_behind(dt);
    p.gait(Some(true));
    let mut r = 77u64;
    let mut input = Input::default();
    let mut checked = 0;
    for i in 0..900 {
        if i % 10 == 0 {
            input.walk = [reset(&mut r) * 2.0 - 1.0, reset(&mut r) * 2.0 - 1.0];
            input.look = [reset(&mut r) * 1.2 - 0.6, reset(&mut r) * 0.4 - 0.2];
            input.pressed = if (reset(&mut r) * 5.0) as u32 == 0 { 8 } else { 0 };
        } else {
            input.pressed = 0;
        }
        input.held = input.pressed;
        let st = p.step(Some(&input), dt).unwrap();
        let Some((low, high)) = p.body_box(me) else { continue };
        let yaw = p.seen_yaw(me);
        let (c, s) = (yaw.cos(), yaw.sin());
        for q in p.points(me) {
            let dx = q[0] - st.feet[0];
            let dy = q[1] - st.feet[1];
            let x = c * dx + s * dy;
            let y = -s * dx + c * dy;
            let z = q[2] - st.feet[2];
            assert!(x >= low[0] - 1e-3 && x <= high[0] + 1e-3, "point x {x} out of [{}, {}]", low[0], high[0]);
            assert!(y >= low[1] - 1e-3 && y <= high[1] + 1e-3, "point y {y} out of [{}, {}]", low[1], high[1]);
            assert!(z >= low[2] - 1e-3 && z <= high[2] + 1e-3, "point z {z} out of [{}, {}]", low[2], high[2]);
            checked += 1;
        }
    }
    p.gait(Some(true));
    assert!(checked > 5000, "checked too few points: {checked}");
}

/// 36.6: no allocation, static memory grows by at most 512 bytes, and at most two more movements are
/// sampled for a person, none for who is still or unarmed.
#[test]
fn gait_static_memory_and_samples_bounded() {
    let _guard = SWITCH.lock().unwrap_or_else(|e| e.into_inner());
    let s = set();
    let me = s.f(id::ME);
    let dt = 1.0 / 30.0;
    let sizes = gait_sizes();
    // At base: Walker 240 B, People 9,944 B, Game 51,664 B, Behind 272 B; now <= +512 B. Not of the gait: 56 B that the talks (39) and
    // the aiming by hand and walking (37) added to Game when they were joined, plus 56 B (52 B + 4 B align) of B3 ragdoll strength fields (law 19.34),
    // plus 1,296 B for the 2nd RagdollSlot + DeathPush (law 19.35),
    // plus 88 B (2 x 44 B) for B4 ragdoll fields (law 19.34),
    // plus 16 B for Menus::Cure cache,
    // plus 56 B for the two blasts that can be seen at once (48 B, law 11.48) and how hard a blast throws up (2 x 4 B, law 19.36).
    const BASE: u32 = 51_664 + 56 + 56 + 1_296 + 88 + 16 + 56;
    println!("sizes {:?} (Game grew by {} B)", sizes, i64::from(sizes[2]) - i64::from(BASE));
    assert!(sizes[2] <= BASE + 512, "static Game memory grew by more than 512 bytes: {sizes:?}");

    // Still and unarmed: one movement, never extra.
    let mut p = s.yard(false);
    p.gait(Some(true));
    for _ in 0..30 {
        p.step(Some(&Input::default()), dt).unwrap();
    }
    p.samples(true);
    let pose = p.pose(me);
    let still_unarmed = p.samples(true);
    assert!(!pose.is_empty() && still_unarmed <= 1, "still unarmed sampled {still_unarmed} animations");

    // Armed and still: still one movement (AIM itself).
    let mut p = s.armed_behind(dt);
    p.gait(Some(true));
    p.samples(true);
    let pose = p.pose(me);
    let still_armed = p.samples(true);
    assert!(!pose.is_empty() && still_armed <= 1, "still armed sampled {still_armed} animations");

    // Armed and moving: at most two movements more than one (split walk + aim).
    for i in 0..25 {
        p.step(Some(&Input { walk: [0.3, 0.5], ..Default::default() }), dt).unwrap();
        let _ = i;
    }
    p.samples(true);
    let pose = p.pose(me);
    let moving_armed = p.samples(true);
    assert!(!pose.is_empty() && moving_armed <= 3, "moving armed sampled {moving_armed} animations");

    // While blending in or out, no more than two movements more than the old two.
    p.step(Some(&Input { pressed: 4, held: 4, ..Default::default() }), dt).unwrap();
    p.samples(true);
    let pose = p.pose(me);
    let blending = p.samples(true);
    assert!(!pose.is_empty() && blending <= 4, "blending sampled {blending} animations");

    // In the air unarmed: the base and the held pose, at most two more.
    let mut p = s.yard(false);
    p.gait(Some(true));
    for _ in 0..20 {
        p.step(Some(&Input::default()), dt).unwrap();
    }
    p.step(Some(&Input { pressed: 8, held: 8, ..Default::default() }), dt).unwrap();
    p.samples(true);
    let pose = p.pose(me);
    let airborne = p.samples(true);
    assert!(!pose.is_empty() && airborne <= 2, "airborne unarmed sampled {airborne} animations");

    // The first picture in the air works out no more poses than one on the ground: the moment of the held RUN pose is
    // known from when the person appeared, not looked for over the whole RUN in that picture.
    let mut p = s.yard(false);
    p.gait(Some(true));
    let mut ground = 0;
    for _ in 0..20 {
        p.samples(true);
        p.step(Some(&Input::default()), dt).unwrap();
        ground = ground.max(p.samples(true));
    }
    let mut air = 0;
    for i in 0..12 {
        let input = if i == 0 { Input { pressed: 8, held: 8, ..Default::default() } } else { Input::default() };
        p.samples(true);
        p.step(Some(&input), dt).unwrap();
        air = air.max(p.samples(true));
    }
    let (probe, _) = p.gait_probe(me);
    println!("poses worked out in one picture: {ground} on the ground, at most {air} in a jump; air moment {}", probe[6]);
    assert!(probe[6] >= 0.0, "no moment for the air pose");
    assert!(air <= ground + 2, "a picture in the air worked out {air} poses, one on the ground {ground}");

    // Nothing on the gait path is allocated: heap in use is unchanged across moving steps, poses and boxes.
    let mut p = s.armed_behind(dt);
    p.gait(Some(true));
    p.put([-100.0, -200.0, 0.0]);
    let moving = Input { walk: [0.4, 0.2], ..Default::default() };
    for _ in 0..20 {
        p.step(Some(&moving), dt).unwrap();
        let _ = p.body_box(me);
        let _ = p.bone(me, 1);
    }
    let before_heap = heap_in_use();
    for _ in 0..200 {
        p.step(Some(&moving), dt).unwrap();
        let _ = p.body_box(me);
        let _ = p.bone(me, 1);
    }
    let after_heap = heap_in_use();
    assert_eq!(before_heap, after_heap, "gait path allocated heap bytes: {before_heap} -> {after_heap}");

    // Out of view: when no picture is drawn, moving walkers sample no animation.
    let mut p = s.yard(false);
    p.gait(Some(true));
    for _ in 0..10 {
        p.step_no_show(dt);
    }
    p.samples(true);
    for _ in 0..20 {
        p.step_no_show(dt);
    }
    assert_eq!(p.samples(false), 0, "out-of-view walkers sampled animations");
    // A jump without a picture samples none either: the feet-apart search reads RUN's poses directly,
    // it does not sample a movement of the person.
    p.put([-100.0, -200.0, 0.0]);
    for _ in 0..20 {
        p.step(Some(&Input::default()), dt).unwrap();
    }
    p.samples(true);
    p.step(Some(&Input { pressed: 8, held: 8, ..Default::default() }), dt).unwrap();
    assert_eq!(p.samples(false), 0, "out-of-view jump sampled animations");
    p.gait(Some(true));
}

/// 36.7: once a place is loaded, no step works out a pose for the air, whether on the first jump or fall
/// or when somebody with another body file appears later; the moment is worked out once for each body file while loading.
#[test]
fn gait_air_moment_costs_at_most_two_bones() {
    let _guard = SWITCH.lock().unwrap_or_else(|e| e.into_inner());
    let s = set_with(true);
    let dt = 1.0 / 30.0;
    let mut stand = s.yard(false);
    stand.gait(Some(true));
    stand.put([0.0, 0.0, 0.0]);
    for _ in 0..20 {
        stand.step(Some(&Input::default()), dt).unwrap();
    }
    stand.gait_bones(true);
    stand.step(Some(&Input::default()), dt).unwrap();
    let standing = stand.gait_bones(true);

    let mut jump = s.yard(false);
    jump.gait(Some(true));
    jump.put([0.0, 0.0, 0.0]);
    for _ in 0..20 {
        jump.step(Some(&Input::default()), dt).unwrap();
    }
    jump.gait_bones(true);
    jump.step(Some(&Input { pressed: 8, held: 8, ..Default::default() }), dt).unwrap();
    let jumped = jump.gait_bones(true);
    println!("poses with bones in one step: stand {standing}, first jump {jumped}");
    assert!(jumped <= standing + 2, "the first jump worked out {jumped} poses with bones, standing {standing}: at most two more are allowed");

    // The first fall of somebody else in a fight costs no more either.
    let mut np = s.yard_play(false, false);
    let rat = s.f(RATS[0]);
    np.gait(Some(true));
    for _ in 0..10 {
        np.step(Some(&Input::default()), dt).unwrap();
    }
    assert!(np.walker(rat).is_some(), "the rat is not here");
    np.gait_bones(true);
    np.drop_from(rat, [-100.0, -200.0, 120.0]);
    np.step(Some(&Input::default()), dt).unwrap();
    let fallen = np.gait_bones(true);
    println!("poses with bones in one step: first fall {fallen}");
    assert!(fallen <= standing + 2, "the first fall worked out {fallen} poses with bones, standing {standing}: at most two more are allowed");

    // Load and play through Kilnlight's errands: once a place has loaded, no later step (including
    // whoever appears later in that place) may search for an air pose.
    let plain = set();
    let mut load = Playing::new(&plain.files, &errands(tale::ERRANDS), None);
    let mut prev_loads = -1;
    let mut loading = 0u32;
    let mut after_load = 0u32;
    let mut max_after_step = 0u32;
    let mut steps = 0usize;
    loop {
        load.gait_bones(true);
        let st = load.step(None, PICTURE).unwrap();
        let b = load.gait_bones(true);
        if st.loads != prev_loads {
            loading += b;
            prev_loads = st.loads;
        } else if b > 0 {
            after_load += b;
            max_after_step = max_after_step.max(b);
            println!("after load: errand {} room {} loads {} bones {b}", st.errand, st.room, st.loads);
        }
        steps += 1;
        assert!(steps < 10_000, "errands stuck at errand {} room {}", st.errand, st.room);
        if st.errand >= tale::ERRANDS.len() as i32 {
            break;
        }
    }
    println!("poses with bones: loading {loading}, after load {after_load} (worst step {max_after_step})");
    assert_eq!(after_load, 0, "steps after loading worked out {after_load} poses with bones (worst step {max_after_step})");
    assert!(loading > 0 && loading % 82 == 0, "loading worked out {loading} poses with bones, expected a positive multiple of 82");
    // The moment found for each file is exactly today's (bits from before the change).
    let me_form = s.f(id::ME);
    assert_eq!(stand.gait_probe(me_form).0[6].to_bits(), 0x3e00_f5c3, "the player's air moment changed");
    assert_eq!(np.gait_probe(rat).0[6].to_bits(), 0, "the rat's air moment changed");
    stand.gait(Some(true));
    jump.gait(Some(true));
    np.gait(Some(true));
}

// ---------------------------------------------------------------------------
// Law 36.1 for fights: the switch must not change any fight decision.
// ---------------------------------------------------------------------------

#[derive(Clone, PartialEq, Eq)]
enum Val {
    Text(String),
    Bytes(Vec<u8>),
}

#[derive(Clone)]
struct Snap {
    fields: Vec<(String, Val)>,
}

impl Snap {
    fn new() -> Snap {
        Snap { fields: Vec::new() }
    }
    fn text(&mut self, key: impl Into<String>, value: impl Into<String>) {
        self.fields.push((key.into(), Val::Text(value.into())));
    }
    fn int(&mut self, key: impl Into<String>, value: impl Into<i64>) {
        self.fields.push((key.into(), Val::Text(value.into().to_string())));
    }
    fn float(&mut self, key: impl Into<String>, value: f32) {
        self.fields.push((key.into(), Val::Text(format!("{:08x}", value.to_bits()))));
    }
    fn floats(&mut self, key: impl Into<String>, values: &[f32]) {
        self.fields.push((key.into(), Val::Text(values.iter().map(|v| format!("{:08x}", v.to_bits())).collect::<Vec<_>>().join(","))));
    }
    fn bytes(&mut self, key: impl Into<String>, values: &[u8]) {
        self.fields.push((key.into(), Val::Bytes(values.to_vec())));
    }
    fn diff(&self, other: &Snap) -> Option<String> {
        let n = self.fields.len().max(other.fields.len());
        for i in 0..n {
            let (ka, va) = self.fields.get(i).map_or(("<missing>", None), |(k, v)| (k.as_str(), Some(v)));
            let (kb, vb) = other.fields.get(i).map_or(("<missing>", None), |(k, v)| (k.as_str(), Some(v)));
            if ka != kb || va != vb {
                let show = |v: Option<&Val>| match v {
                    None => "<missing>".to_string(),
                    Some(Val::Text(s)) => {
                        if let Ok(bits) = u32::from_str_radix(s, 16) {
                            let f = f32::from_bits(bits);
                            format!("{s} ({f:?})")
                        } else {
                            s.clone()
                        }
                    }
                    Some(Val::Bytes(b)) => format!("{} bytes {:02x?}", b.len(), &b[..b.len().min(16)]),
                };
                if let (Some(Val::Bytes(a)), Some(Val::Bytes(b))) = (va, vb) {
                    let at = a.iter().zip(b).position(|(x, y)| x != y);
                    return Some(format!("{ka}: first byte {} ({} vs {}), lens {} vs {}", at.map_or("end".to_string(), |x| x.to_string()), a.get(at.unwrap_or(0)).copied().unwrap_or(0), b.get(at.unwrap_or(0)).copied().unwrap_or(0), a.len(), b.len()));
                }
                return Some(format!("{ka} [{i}] = {} vs {}", show(va), show(vb)));
            }
        }
        None
    }
}

fn snap(p: &mut Playing, on: bool, forms: &[story::Form]) -> Snap {
    p.gait(Some(on));
    let mut s = Snap::new();
    s.int("digest", i64::from(p.digest()));
    let st = p.state();
    s.text("state.feet", format!("{:?}", st.feet.map(f32::to_bits)));
    s.text("state.yaw/pitch", format!("{:08x}/{:08x}", st.yaw.to_bits(), st.pitch.to_bits()));
    for (k, v) in [
        ("room", st.room), ("place", st.place), ("aim", st.aim), ("page", st.page), ("loads", st.loads),
        ("people", st.people), ("missing", st.missing), ("helped", st.helped), ("lost", st.lost),
        ("faults", st.faults), ("errand", st.errand), ("failed", st.failed), ("seat", st.seat),
        ("heard", st.heard), ("solids", st.solids), ("triggers", st.triggers), ("hour", st.hour),
        ("exchanges", st.exchanges), ("late", st.late), ("kept", st.kept), ("waiting", st.waiting),
        ("map", st.map), ("waits", st.waits), ("behind", st.behind),
    ] {
        s.int(format!("state.{k}"), i64::from(v));
    }
    s.float("state.open", st.open);
    s.text("state.look", format!("{:?}", st.look.map(f32::to_bits)));
    s.int("hud_rounds", i64::from(p.hud_rounds()));
    s.int("dead", i64::from(p.dead()));
    s.int("deaths", i64::from(p.deaths()));
    s.int("blasts", i64::from(p.blasts()));
    let f = p.fight();
    s.int("fight.weapon", i64::from(f.weapon));
    s.int("fight.loaded", i64::from(f.loaded));
    s.int("fight.spare", i64::from(f.spare));
    s.int("fight.out", i64::from(f.out));
    s.int("fight.shots", i64::from(f.shots));
    s.int("fight.hits", i64::from(f.hits));
    s.int("fight.rays", i64::from(f.rays));
    s.int("fight.foes", i64::from(f.foes));
    s.int("fight.met", i64::from(f.met));
    s.int("fight.sparks", i64::from(f.sparks));
    s.int("fight.held", i64::from(f.held));
    s.float("fight.health", f.health);
    s.float("fight.most", f.most);
    s.int("fight.hidden", i64::from(f.hidden));
    s.int("fight.known", i64::from(f.known));
    s.int("fight.low", i64::from(f.low));
    s.float("fight.guard", f.guard);
    s.int("fight.strikes", i64::from(f.strikes));
    s.int("fight.borne", i64::from(f.borne));

    // Where each shot begins and where it goes.
    let (from, dir) = p.line(10000.0);
    s.floats("line.from", &from);
    s.floats("line.dir", &dir);

    // Every row of chance numbers.
    s.text("chance", format!("{:?}", p.chance_state()));

    // What was heard/happened this picture, with where.
    let hs = p.happens();
    s.int("happens.count", hs.len() as i64);
    for i in 0..hs.len() {
        let (what, at, normal) = p.happening_at(i as i32);
        s.text(format!("happens[{i}]"), format!("{:?} {:?} {:?} {:?}", what, at.map(f32::to_bits), normal.map(f32::to_bits), hs[i]));
    }
    let heard = p.heard();
    s.int("heard.count", heard.len() as i64);
    for (i, h) in heard.iter().enumerate() {
        s.text(format!("heard[{i}]"), format!("{h:?}"));
    }
    let flying = p.flying();
    s.int("flying.count", flying.len() as i64);
    for (i, (item, at)) in flying.iter().enumerate() {
        s.text(format!("flying[{i}]"), format!("{item} {:?}", at.map(f32::to_bits)));
    }

    for &who in forms {
        let id = p.id(i32::from(who));
        if let Some((out, flags)) = p.body_probe(who) {
            s.text(format!("body[{id:#x}].f"), format!("{:?}", out.map(f32::to_bits)));
            s.text(format!("body[{id:#x}].f_i"), format!("{flags:?}"));
        } else {
            s.text(format!("body[{id:#x}]"), "absent");
        }
        if let Some((out, info)) = p.person_probe(who) {
            s.text(format!("person[{id:#x}].f"), format!("{:?}", out.map(f32::to_bits)));
            s.text(format!("person[{id:#x}].i"), format!("{info:?}"));
        }
        if let Some((out, info)) = p.foe_probe(who) {
            s.text(format!("foe[{id:#x}].f"), format!("{:?}", out.map(f32::to_bits)));
            s.text(format!("foe[{id:#x}].i"), format!("{info:?}"));
        } else {
            s.text(format!("foe[{id:#x}]"), "absent");
        }
        if id != id::ME && p.decision_probe(who).is_some() {
            let (out, digest) = p.decision_probe(who).unwrap();
            s.text(format!("decision[{id:#x}].f"), format!("{:?}", out.map(f32::to_bits)));
            s.text(format!("decision[{id:#x}].bones"), format!("{digest:?}"));
        }
    }
    // Every byte of the story's state: health, limbs, dead, rounds, enemies, dice, packages, doors, quests.
    s.bytes("story_state", p.story_state());
    s
}

fn fight_switch_random(seed: &mut u64) -> f32 {
    *seed ^= *seed << 13;
    *seed ^= *seed >> 7;
    *seed ^= *seed << 17;
    ((*seed >> 40) as f32) / 16_777_216.0
}

fn armed_yard(s: &Set, on: bool) -> Playing<'_> {
    let mut p = Playing::new(&s.files, &errands(tale::ERRANDS), None);
    let step = |p: &mut Playing, input: Option<&Input>| {
        p.gait(Some(on));
        p.step(input, PICTURE).unwrap()
    };
    while step(&mut p, None).errand < tale::OUT as i32 {}
    while step(&mut p, Some(&Input::default())).room == 0 {}
    for _ in 0..10 {
        step(&mut p, Some(&Input::default()));
    }
    p.gait(Some(on));
    p
}

/// 36.1 for a fight: the same start and the same presses, with the movement switch off and on, side by side,
/// picture by picture, at 30 and 60 pictures a second and many seeds. Every decision must agree bit for bit.
#[test]
fn gait_switch_keeps_fight_decisions() {
    let _guard = SWITCH.lock().unwrap_or_else(|e| e.into_inner());
    let sg = set_with_gun();
    let forms = [id::ME, RATS[0], RATS[1], RATS[2], id::POTTER, id::CAT, SLY, OLD, NEST[0], NEST[1]].map(|i| sg.f(i));
    let save_story = 0x36_01_00_01u32;
    for dt in [1.0f32 / 30.0, 1.0 / 60.0] {
        let steps = if dt > 0.02 { 210 } else { 420 };
        for seed0 in 0..6u64 {
            for mode in 0..2 {
                let mut sa = armed_yard(&sg, false);
                let mut sb = armed_yard(&sg, true);
                sa.keep();
                sb.keep();
                let save_a = sa.save(save_story).expect("calm save before the fight");
                let save_b = sb.save(save_story).expect("calm save before the fight");
                let mut seed = seed0.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x5EED_36_01 ^ (mode as u64 + 1) * 0x1000_0001;
                assert_eq!(save_a, save_b, "seed {seed0} mode {mode}: the calm save differs between switch off and on");

                // Mode 0: armed people against the player. Mode 1: armed people against each other.
                let rat = |i: usize| forms[1 + i];
                match mode {
                    0 => {
                        for &r in &forms[1..4] {
                            sa.enemies(r);
                            sb.enemies(r);
                        }
                    }
                    _ => {
                        for &(a, b) in &[(rat(0), rat(1)), (rat(1), rat(0))] {
                            sa.fight_between(a, b);
                            sb.fight_between(a, b);
                        }
                    }
                }
                // A full picture snapshot right after setup is step 0.
                let first = snap(&mut sa, false, &forms);
                let second = snap(&mut sb, true, &forms);
                if let Some(d) = first.diff(&second) {
                    panic!("seed {seed0}, mode {mode}, dt {dt}: step 0 differs: {d}");
                }
                let mut input = Input::default();
                for i in 1..=steps {
                    if i % 8 == 0 {
                        if mode == 0 {
                            let dirs = [(0.0f32, 1.0f32), (0.707, 0.707), (1.0, 0.0), (0.707, -0.707), (0.0, -1.0), (-0.707, -0.707), (-1.0, 0.0), (-0.707, 0.707)];
                            let d = dirs[(fight_switch_random(&mut seed) * 8.0) as usize % 8];
                            let speed = 0.35 + 0.65 * fight_switch_random(&mut seed);
                            input.walk = [d.0 * speed, d.1 * speed];
                        } else {
                            input.walk = [fight_switch_random(&mut seed) * 2.0 - 1.0, fight_switch_random(&mut seed) * 2.0 - 1.0];
                        }
                        input.look = [fight_switch_random(&mut seed) * 1.2 - 0.6, fight_switch_random(&mut seed) * 0.4 - 0.2];
                        input.held = if (i / 8) % 3 != 0 { L1 } else { 0 };
                    }
                    input.pressed = 0;
                    if mode == 0 {
                        if i % 6 == 0 {
                            input.pressed |= R1;
                        }
                        if i % 37 == 0 {
                            input.pressed |= TRIANGLE; // jump while armed
                            input.held |= TRIANGLE;
                        }
                        if i % 53 == 0 {
                            input.pressed |= SQUARE;
                        }
                    } else {
                        if i % 59 == 0 {
                            input.pressed |= TRIANGLE;
                            input.held |= TRIANGLE;
                        }
                    }
                    if i == steps / 4 {
                        // Somebody dies.
                        let dead = rat(2);
                        sa.kill(dead);
                        sb.kill(dead);
                    }
                    if i == steps / 2 {
                        // The player dies once, keeping what a calm moment holds.
                        sa.hurt(1e9);
                        sb.hurt(1e9);
                    }
                    if i == (steps * 3) / 4 {
                        // Load the saved game, then start the fight again from there.
                        sa.take(&save_a, save_story);
                        sb.take(&save_b, save_story);
                        match mode {
                            0 => {
                                for &r in &forms[1..4] {
                                    sa.enemies(r);
                                    sb.enemies(r);
                                }
                            }
                            _ => {
                                for &(a, b) in &[(rat(0), rat(1)), (rat(1), rat(0))] {
                                    sa.fight_between(a, b);
                                    sb.fight_between(a, b);
                                }
                            }
                        }
                    }
                    sa.gait(Some(false));
                    sa.step(Some(&input), dt).unwrap();
                    sb.gait(Some(true));
                    sb.step(Some(&input), dt).unwrap();
                    let (a, b) = (snap(&mut sa, false, &forms), snap(&mut sb, true, &forms));
                    if let Some(d) = a.diff(&b) {
                        panic!("seed {seed0}, mode {mode}, dt {dt:.5}: first difference at step {i}: {d}\ninput {input:?}");
                    }
                }
                // Never leave the single global where the test found it.
                sa.gait(Some(true));
                sb.gait(Some(true));
            }
        }
    }
    p_restore(true);
}
