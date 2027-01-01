//! Dead bodies, speaker turns, held weapons, talk framing, and behind-camera occlusion:
//! laws 19.19 to 19.21 and 9.51 to 9.52 (docs/seen.md 3, 4, 5, 11, 16, 17, 18, 19).

use actor::file::Animation;
use kilnlight::rats::more::{PEGS, PEG_GUN, POKER, RATS};
use kilnlight::{clay, rats, tale};
use playcheck::playing::{errands, Files, Input, Playing, CROSS, L1, R1, R2};
use playcheck::Aligned;
use story::small::id;
use story::{Form, Kind, Op, Package, Stage};
use std::f32::consts::{FRAC_PI_2, PI};

const PICTURE: f32 = 1.0 / 29.97;
const QUARTER: f32 = FRAC_PI_2;

fn angle(a: f32) -> f32 {
    let mut x = a;
    while x > PI {
        x -= 2.0 * PI;
    }
    while x < -PI {
        x += 2.0 * PI;
    }
    x
}

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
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

fn files_of(t: tale::Tale) -> (Files, story::Story) {
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    let files = Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap();
    (files, t.story)
}

fn project(cam: [f32; 7], pt: [f32; 3]) -> Option<(f32, f32, f32)> {
    let eye = [cam[0], cam[1], cam[2]];
    let (sy, cy) = cam[3].sin_cos();
    let (sp, cp) = cam[4].sin_cos();
    let (sr, cr) = cam[5].sin_cos();
    let scale_x = 512.0 / 2.0 / 0.76732699 * (1.0 + cam[6]);
    let scale_y = scale_x * (448.0 / 3.0) / (512.0 / 4.0);
    let r0 = [sy, -cy, 0.0];
    let u0 = [-cy * sp, -sy * sp, cp];
    let right = [r0[0] * cr - u0[0] * sr, r0[1] * cr - u0[1] * sr, r0[2] * cr - u0[2] * sr];
    let up = [u0[0] * cr + r0[0] * sr, u0[1] * cr + r0[1] * sr, u0[2] * cr + r0[2] * sr];
    let ahead = [cy * cp, sy * cp, sp];
    let d = [pt[0] - eye[0], pt[1] - eye[1], pt[2] - eye[2]];
    let z = dot(d, ahead);
    if z <= 1.0 {
        return None;
    }
    Some((256.0 + dot(d, right) / z * scale_x, 224.0 - dot(d, up) / z * scale_y, z))
}

fn seg_hits_cyl(a: [f32; 3], b: [f32; 3], feet: [f32; 3], height: f32, radius: f32) -> bool {
    let d = [b[0] - a[0], b[1] - a[1]];
    let len2 = d[0] * d[0] + d[1] * d[1];
    if len2 < 1e-4 {
        return false;
    }
    let t = (((feet[0] - a[0]) * d[0] + (feet[1] - a[1]) * d[1]) / len2).clamp(0.02, 0.98);
    let px = a[0] + d[0] * t - feet[0];
    let py = a[1] + d[1] * t - feet[1];
    let pz = a[2] + (b[2] - a[2]) * t;
    px * px + py * py < radius * radius && pz >= feet[2] && pz <= feet[2] + height
}

fn board_tris(center: [f32; 2], base_z: f32, half: f32, slope: [f32; 2]) -> Vec<[[f32; 3]; 3]> {
    let corner = |a: f32, b: f32| [center[0] + a, center[1] + b, base_z + a * slope[0] + b * slope[1]];
    vec![[corner(-half, -half), corner(half, -half), corner(half, half)], [corner(-half, -half), corner(half, half), corner(-half, half)]]
}

fn stairs_tris(center: [f32; 2], base_z: f32, rise: f32, tread: f32) -> Vec<[[f32; 3]; 3]> {
    let mut tris = Vec::new();
    let half_y = 90.0;
    for k in -2..=2 {
        let x0 = center[0] + k as f32 * tread - tread * 0.5;
        let x1 = x0 + tread;
        let z = base_z + (k + 2) as f32 * rise;
        let y0 = center[1] - half_y;
        let y1 = center[1] + half_y;
        tris.push([[x0, y0, z], [x1, y0, z], [x1, y1, z]]);
        tris.push([[x0, y0, z], [x1, y1, z], [x0, y1, z]]);
        // Riser on x0 edge
        if k > -2 {
            let zp = z - rise;
            tris.push([[x0, y0, zp], [x0, y1, zp], [x0, y1, z]]);
            tris.push([[x0, y0, zp], [x0, y1, z], [x0, y0, z]]);
        }
    }
    tris
}

fn stair_height(center_x: f32, base_z: f32, rise: f32, tread: f32, x: f32) -> f32 {
    let k = ((x - center_x + tread * 0.5) / tread).floor().clamp(-2.0, 2.0);
    base_z + (k + 2.0) * rise
}

/// A human actor with a distinct ANIMATION_LIE (role 5) lifted to mattress height 34, legs bent apart.
fn human_with_lie() -> Vec<u8> {
    let mut a = clay::person(&clay::ANSA);
    let n = a.bones.len();
    let mut pose = a.animations[0].poses[0].clone();
    // Rotate pelvis 90 degrees onto its back at mattress height 46 (legs/skin bottom ~34), and bend knees apart.
    let q = [0.0, -FRAC_PI_2.sin() * 0.5_f32.sqrt() * 2.0_f32.sqrt(), 0.0, (FRAC_PI_2 * 0.5).cos()];
    let _ = q;
    let half = -0.25 * PI;
    pose[0] = ([0.0, half.sin(), 0.0, half.cos()], [0.0, 0.0, 48.0]);
    // Splay thighs out to the sides so pose clearly differs from rigidly rotated idle.
    let splay = 0.55f32;
    pose[7].0 = [(splay * 0.5).sin(), 0.0, 0.0, (splay * 0.5).cos()];
    pose[9].0 = [(-splay * 0.5).sin(), 0.0, 0.0, (splay * 0.5).cos()];
    pose[8].0 = [0.0, 0.45f32.sin(), 0.0, 0.45f32.cos()];
    pose[10].0 = [0.0, 0.35f32.sin(), 0.0, 0.35f32.cos()];
    assert_eq!(pose.len(), n);
    a.animations.push(Animation { role: 5, loops: false, rate: 10.0, travel: [0.0, 0.0], poses: vec![pose] });
    a.reach = a.reach.max(180.0);
    a.write().expect("valid actor with lie")
}

/// A creature without ANIMATION_LIE whose wide body extends past +/- 26 in Y (sinks when rotated by lay()).
fn wide_creature() -> Vec<u8> {
    let mut a = clay::rat();
    // Widen body points along Y so rolling 90 degrees around X puts lowest point far below 0.16 * height.
    for p in &mut a.points {
        p.first.at[1] *= 2.8;
        if let Some(s) = &mut p.second {
            s.at[1] *= 2.8;
        }
    }
    a.reach = a.reach.max(140.0);
    a.write().expect("valid wide creature")
}

/// 19.19: dead people with ANIMATION_LIE use it and rest on the ground across flat ground, slopes, and stairs.
#[test]
fn dead_people_lie_relaxed_and_on_the_ground() {
    let lie_actor = human_with_lie();
    let plain_actor = clay::person(&clay::ANSA).write().unwrap();
    let cat = clay::cat().write().unwrap();
    let rat = clay::rat().write().unwrap();

    let run = |actor_bytes: &[u8], more: Vec<[[f32; 3]; 3]>, slope: [f32; 2], base_z: f32| -> (Vec<[f32; 4]>, [f32; 3]) {
        let mut t = tale::make();
        let potter = t.story.known_form(id::POTTER).unwrap();
        let pidx = t.story.forms[usize::from(potter)].index as usize;
        t.story.placed[pidx].at = [-60.0, -20.0, base_z];
        t.story.placed[pidx].turn[2] = -QUARTER;
        if !more.is_empty() {
            let mut tris = t.rooms[0].collision.triangles.clone();
            tris.extend(more);
            t.rooms[0].collision = room::Collision::build(&tris).unwrap();
        }
        t.casts[0] = replace_cast(&t.casts[0], &t.rooms[0], &[(1, actor_bytes.to_vec()), (2, cat.clone()), (rats::RAT, rat.clone())]);
        let (files, _) = files_of(t);
        let mut p = Playing::new(&files, &[], None);
        while p.walker(potter).is_none() {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        p.kill(potter);
        for _ in 0..60 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        let pts = p.points(potter);
        let feet = p.walker(potter).unwrap().0;
        let _ = slope;
        (pts, feet)
    };

    // Flat ground: compare ANIMATION_LIE pose vs plain rotated idle pose.
    let (pts_lie, feet_lie) = run(&lie_actor, vec![], [0.0, 0.0], 0.0);
    let (pts_plain, _) = run(&plain_actor, vec![], [0.0, 0.0], 0.0);
    let min_z_lie = pts_lie.iter().map(|q| q[2]).fold(f32::MAX, f32::min);
    assert!(min_z_lie >= -0.8 && min_z_lie <= 1.2, "human with ANIMATION_LIE min_z={min_z_lie:.2}, expected flush on ground (not mattress or sunk)");
    // Splayed legs widen the corpse footprint compared to legs-together idle.
    let span_y_lie = pts_lie.iter().map(|q| q[1]).fold(f32::MIN, f32::max) - pts_lie.iter().map(|q| q[1]).fold(f32::MAX, f32::min);
    let span_y_plain = pts_plain.iter().map(|q| q[1]).fold(f32::MIN, f32::max) - pts_plain.iter().map(|q| q[1]).fold(f32::MAX, f32::min);
    assert!(span_y_lie > span_y_plain + 15.0, "expected splayed ANIMATION_LIE (span_y={span_y_lie:.1}) vs stiff idle (span_y={span_y_plain:.1}), feet={feet_lie:?}");

    // Slopes: lowest point stays flush with the tilted ground plane.
    for slope in [[0.35f32, 0.0], [0.0, -0.4]] {
        let base_z = 22.0;
        let (pts, _) = run(&lie_actor, board_tris([-60.0, -20.0], base_z, 120.0, slope), slope, base_z);
        let long = (1.0 + slope[0] * slope[0] + slope[1] * slope[1]).sqrt();
        let perp = pts
            .iter()
            .map(|q| (q[2] - base_z - (q[0] + 60.0) * slope[0] - (q[1] + 20.0) * slope[1]) / long)
            .fold([f32::MAX, f32::MIN], |m, h| [m[0].min(h), m[1].max(h)]);
        assert!(perp[0] >= -0.8 && perp[0] <= 1.5, "slope {slope:?}: perp={perp:?}");
    }

    // Stairs: corpse sits on top of the stair edges instead of slicing down into risers.
    let (rise, tread, base_z) = (10.0, 28.0, 8.0);
    let (pts, _) = run(&lie_actor, stairs_tris([-60.0, -20.0], base_z, rise, tread), [0.0, 0.0], base_z);
    let min_clear = pts
        .iter()
        .map(|q| q[2] - stair_height(-60.0, base_z, rise, tread, q[0]))
        .fold(f32::MAX, f32::min);
    assert!(min_clear >= -1.5, "human corpse on stairs slices into riser: min_clear={min_clear:.2}");
}

/// 19.19: dead creatures without ANIMATION_LIE rest on top of the ground without sinking.
#[test]
fn dead_creatures_do_not_sink_into_the_ground() {
    let creature = wide_creature();
    let ansa = clay::person(&clay::ANSA).write().unwrap();
    let cat = clay::cat().write().unwrap();

    let run = |more: Vec<[[f32; 3]; 3]>, base_z: f32| -> Vec<[f32; 4]> {
        let mut t = tale::make();
        let rat = t.story.known_form(RATS[0]).unwrap();
        let ridx = t.story.forms[usize::from(rat)].index as usize;
        let place = t.story.known_form(id::HALL).unwrap();
        t.story.placed[ridx].place = place;
        t.story.placed[ridx].flags &= !1; // visible
        t.story.placed[ridx].at = [-60.0, -20.0, base_z];
        if !more.is_empty() {
            let mut tris = t.rooms[0].collision.triangles.clone();
            tris.extend(more);
            t.rooms[0].collision = room::Collision::build(&tris).unwrap();
        }
        t.casts[0] = replace_cast(&t.casts[0], &t.rooms[0], &[(1, ansa.clone()), (2, cat.clone()), (rats::RAT, creature.clone())]);
        let (files, _) = files_of(t);
        let mut p = Playing::new(&files, &[], None);
        while p.walker(rat).is_none() {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        p.kill(rat);
        for _ in 0..60 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        p.points(rat)
    };

    let pts = run(vec![], 0.0);
    let min_z = pts.iter().map(|q| q[2]).fold(f32::MAX, f32::min);
    assert!(min_z >= -0.8 && min_z <= 1.2, "wide creature sank or hovered on flat ground: min_z={min_z:.2}");

    for slope in [[0.4f32, 0.0], [0.0, -0.5]] {
        let base_z = 22.0;
        let pts = run(board_tris([-60.0, -20.0], base_z, 120.0, slope), base_z);
        let long = (1.0 + slope[0] * slope[0] + slope[1] * slope[1]).sqrt();
        let min_perp = pts
            .iter()
            .map(|q| (q[2] - base_z - (q[0] + 60.0) * slope[0] - (q[1] + 20.0) * slope[1]) / long)
            .fold(f32::MAX, f32::min);
        assert!(min_perp >= -0.8 && min_perp <= 1.5, "wide creature on slope {slope:?}: min_perp={min_perp:.2}");
    }

    let (rise, tread, base_z) = (10.0, 28.0, 8.0);
    let pts = run(stairs_tris([-60.0, -20.0], base_z, rise, tread), base_z);
    let min_clear = pts
        .iter()
        .map(|q| q[2] - stair_height(-60.0, base_z, rise, tread, q[0]))
        .fold(f32::MAX, f32::min);
    assert!(min_clear >= -1.5, "wide creature on stairs slices into riser: min_clear={min_clear:.2}");
}

/// 9.51: during talks the camera keeps the speaker's face clear of the panel and of third persons, without moving `g.me`.
#[test]
fn talk_camera_keeps_speaker_face_clear_of_panel_and_others() {
    let mut t = tale::make();
    t.story.known.start_quest = 0; // start directly at ME's placed spot without the nodding cutscene
    let potter = t.story.known_form(id::POTTER).unwrap();
    let cat = t.story.known_form(id::CAT).unwrap();
    let hall = t.story.known_form(id::HALL).unwrap();
    let me = t.story.known_form(id::ME).unwrap();
    let greeting = t.story.known_form(id::GREET).unwrap();
    // Place potter facing player, and add a tall stack of answers on the greeting line so the panel reaches y ~ 225.
    let pidx = t.story.forms[usize::from(potter)].index as usize;
    t.story.placed[pidx].at = [-60.0, -20.0, 0.0];
    t.story.placed[pidx].turn[2] = -QUARTER;
    let midx = t.story.forms[usize::from(me)].index as usize;
    t.story.placed[midx].at = [-190.0, -20.0, 0.0];
    t.story.placed[midx].turn[2] = QUARTER;
    // Put a third person (cat with human height) directly between player and potter.
    let cidx = t.story.forms[usize::from(cat)].index as usize;
    t.story.placed[cidx].place = hall;
    t.story.placed[cidx].at = [-125.0, -20.0, 0.0];
    t.story.placed[cidx].flags &= !1;
    let ckind = t.story.known_form(id::CAT_KIND).unwrap();
    let ckidx = t.story.forms[usize::from(ckind)].index as usize;
    t.story.persons[ckidx].flags &= !4;
    let ansa = clay::person(&clay::ANSA).write().unwrap();
    let rat = clay::rat().write().unwrap();
    t.casts[0] = replace_cast(&t.casts[0], &t.rooms[0], &[(1, ansa.clone()), (2, ansa), (rats::RAT, rat)]);
    // Make the greeting offer 5 choices so panel_top is near the middle of the screen.
    let mut choices = Vec::new();
    for k in 0..5u32 {
        let f = t.story.define(700 + k, Kind::Topic, t.story.topics.len());
        let name = t.story.text("Ask a long question about the kiln and the clay");
        t.story.topics.push(story::Topic { form: f, name, ..Default::default() });
        choices.push(f);
    }
    let gidx = t.story.forms[usize::from(greeting)].index as usize;
    let (fl, nc) = (t.story.topics[gidx].first_line as usize, t.story.topics[gidx].lines as usize);
    for l in 0..nc {
        let lf = t.story.order[fl + l];
        let li = t.story.forms[usize::from(lf)].index as usize;
        let (first, count) = t.story.links(choices.iter().copied());
        t.story.lines[li].first_link = first;
        t.story.lines[li].choices = count as u8;
    }

    let font = Aligned::new(&roomtool::style::ours().write().unwrap());
    let (files, _) = files_of(t);
    let list = errands(&[(1, id::POTTER, 0)]);
    let mut shown = Playing::new(&files, &list, Some(&font));
    let mut quiet = Playing::new(&files, &list, None);
    let mut saw_panel = false;
    let mut saw_blocker_frame = false;
    for frame in 0..450 {
        let a = shown.step(None, PICTURE).unwrap();
        let b = quiet.step(None, PICTURE).unwrap();
        // D7: visual camera framing must never alter player state.
        assert_eq!((a.feet, a.yaw, a.pitch), (b.feet, b.yaw, b.pitch), "frame {frame}: talk camera changed g.me");
        if shown.talker() != i32::from(potter) {
            continue;
        }
        // Hold the third person right between player head and potter face so wandering never shifts it out.
        if let Some(pface) = shown.face(potter) {
            let mid = [0.5 * (b.head[0] + pface[0]), 0.5 * (b.head[1] + pface[1]), 0.0];
            shown.hold(cat, mid);
            quiet.hold(cat, mid);
        }
        let cam = shown.scene_camera();
        let eye = [cam[0], cam[1], cam[2]];
        let face = shown.face(potter).expect("potter visible");
        let top = shown.panel_top();
        if let Some((_, fy, _)) = project(cam, face) {
            if top < 340 {
                saw_panel = true;
                assert!(fy >= 20.0 && fy + 25.0 <= top as f32, "frame {frame}: face y={fy:.1} covered by panel_top={top} (cam={cam:?})");
            }
        } else {
            panic!("frame {frame}: speaker face not in front of camera");
        }
        if let Some((cfeet, _, _)) = shown.walker(cat) {
            if seg_hits_cyl(b.head, face, cfeet, 120.0, 14.0) {
                saw_blocker_frame = true;
                assert!(!seg_hits_cyl(eye, face, cfeet, 120.0, 16.0), "frame {frame}: third person still blocks eye={eye:?} -> face={face:?} (cat={cfeet:?})");
            }
        }
        if saw_panel && saw_blocker_frame && frame > 120 {
            break;
        }
    }
    assert!(saw_panel, "never reached a frame with a tall talk panel");
    assert!(saw_blocker_frame, "never tested with the third person blocking the direct line");
}

/// 19.20: a standing speaker facing away turns quickly to the player; a seated speaker side-on turns the head toward the player.
#[test]
fn speaker_turns_to_player_and_seated_speaker_turns_head() {
    let font = Aligned::new(&roomtool::style::ours().write().unwrap());

    // Part A: standing speaker facing ~170 degrees away turns to face player within 0.25 s.
    {
        let mut t = tale::make();
        t.story.known.start_quest = 0;
        let potter = t.story.known_form(id::POTTER).unwrap();
        let me = t.story.known_form(id::ME).unwrap();
        let pidx = t.story.forms[usize::from(potter)].index as usize;
        let midx = t.story.forms[usize::from(me)].index as usize;
        t.story.placed[pidx].at = [-60.0, -20.0, 0.0];
        t.story.placed[pidx].turn[2] = QUARTER; // faces +x (away from player at -x)
        t.story.placed[midx].at = [-145.0, -20.0, 0.0];
        t.story.placed[midx].turn[2] = QUARTER;
        let font = Aligned::new(&roomtool::style::ours().write().unwrap());
        let (files, _) = files_of(t);
        let mut p = Playing::new(&files, &[], Some(&font));
        for _ in 0..5 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        let (_, yaw0, _) = p.walker(potter).unwrap();
        let to_me = (-20.0f32 - (-20.0)).atan2(-145.0 - (-60.0));
        assert!(angle(to_me - yaw0).abs().to_degrees() > 150.0, "setup should face away: {yaw0}");
        // Press CROSS to start talking (wait a moment so menus_uses allows pressing).
        let mut started = false;
        let mut last_verb = None;
        for i in 0..45 {
            let pressed = if i >= 12 && i % 8 == 0 { CROSS } else { 0 };
            p.step(Some(&Input { pressed, held: pressed, ..Default::default() }), PICTURE).unwrap();
            if p.verb().is_some() {
                last_verb = p.verb().map(str::to_owned);
            }
            if p.talker() == i32::from(potter) {
                started = true;
                break;
            }
        }
        assert!(started, "failed to start talk with potter (verb={last_verb:?}, walker={:?}, s={:?})", p.walker(potter), p.state());
        for _ in 0..8 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        let (feet, yaw1, _) = p.walker(potter).unwrap();
        let s = p.state();
        let off = angle((s.feet[1] - feet[1]).atan2(s.feet[0] - feet[0]) - yaw1).abs().to_degrees();
        assert!(off < 15.0, "standing speaker only turned to {off:.1} deg off after ~0.27 s");
    }

    // Part B: seated speaker side-on turns head toward the player.
    {
        let mut t = tale::make();
        t.story.known.start_quest = 0;
        let potter = t.story.known_form(id::POTTER).unwrap();
        let me = t.story.known_form(id::ME).unwrap();
        let stool = t.story.known_form(tale::more::HER_STOOL).unwrap();
        let sidx = t.story.forms[usize::from(stool)].index as usize;
        t.story.placed[sidx].at = [-120.0, 0.0, 0.0];
        t.story.placed[sidx].half = [-120.0, 0.0, 0.0];
        t.story.placed[sidx].yaw = QUARTER; // seated facing +x
        t.story.placed[sidx].turn[2] = QUARTER;
        let pidx = t.story.forms[usize::from(potter)].index as usize;
        t.story.placed[pidx].at = [-120.0, 0.0, 0.0];
        let sit_pkg = t.story.define(750, Kind::Package, t.story.packages.len());
        t.story.packages.push(Package { form: sit_pkg, kind: 8, r#where: 0, at: stool, hour: 255, ..Default::default() });
        let (first_pkg, pkg_cnt) = t.story.links([sit_pkg]);
        let pkind = t.story.known_form(id::POTTER_KIND).unwrap();
        let pkidx = t.story.forms[usize::from(pkind)].index as usize;
        (t.story.persons[pkidx].first_package, t.story.persons[pkidx].packages) = (first_pkg, pkg_cnt as u16);
        let midx = t.story.forms[usize::from(me)].index as usize;
        t.story.placed[midx].at = [-120.0, 85.0, 0.0]; // 90 deg to potter's left (+y)
        t.story.placed[midx].turn[2] = PI; // face -y toward potter
        let (files, _) = files_of(t);
        let mut p = Playing::new(&files, &[], Some(&font));
        // Walk onto talk while potter takes her seat; first verify via `use` on seated potter once `walker.2 == 1`.
        let mut sat = false;
        for _ in 0..300 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
            if p.walker(potter).is_some_and(|w| w.2 == 1) {
                sat = true;
                break;
            }
        }
        assert!(sat, "potter never sat on her stool");
        let (sfeet, syaw, _) = p.walker(potter).unwrap();
        // Stand 85 units to her left (+90 deg from her body facing).
        let side = syaw + QUARTER;
        let px = sfeet[0] + side.cos() * 85.0;
        let py = sfeet[1] + side.sin() * 85.0;
        p.put([px, py, sfeet[2]]);
        let to_her = (-side).atan2(0.0); // placeholder; we'll aim directly using input look
        let _ = to_her;
        let mut started = false;
        for i in 0..45 {
            let s = p.state();
            let aim = (sfeet[1] - s.feet[1]).atan2(sfeet[0] - s.feet[0]);
            let look_x = (-angle(aim - s.yaw) * 3.0).clamp(-1.0, 1.0);
            let pressed = if i > 10 && i % 5 == 0 { CROSS } else { 0 };
            p.step(Some(&Input { look: [look_x, 0.0], pressed, held: pressed, ..Default::default() }), PICTURE).unwrap();
            if p.talker() == i32::from(potter) {
                started = true;
                break;
            }
        }
        assert!(started, "failed to talk to seated potter");
        for _ in 0..35 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        let life = p.life(potter).expect("potter life");
        assert!(life[2].abs() > 0.75, "seated side-on speaker did not turn head toward player: life={life:?}");
    }
}

/// 19.21: when ANIMATION_STRIKE moves BONE_WEAPON far from R Hand (`name == 14`), `people_hold` keeps the weapon in the hand.
#[test]
fn held_weapon_stays_in_the_hand_during_strike() {
    let mut a = clay::person(&clay::ANSA);
    // Bone 6 is right forearm in clay::person; mark it R Hand (name 14), and set BONE_WEAPON (bone 11) parent to 6 with bind offset (6.17, 1.99, 0.76).
    let wb = a.bones.iter().position(|b| b.role == 2).expect("weapon bone");
    let rh = 6usize;
    a.bones[rh].name = 14;
    a.bones[wb].parent = Some(rh);
    a.bones[wb].at = [6.17, 1.99, 0.76];
    for anim in &mut a.animations {
        let val = if anim.role == 6 { [45.0, -8.0, 22.0] } else { [6.17, 1.99, 0.76] };
        for pose in &mut anim.poses {
            pose[wb].1 = val;
        }
    }
    a.reach = a.reach.max(220.0);
    let actor_bytes = a.write().expect("valid actor");

    let mut t = tale::make();
    let rat0 = t.story.known_form(RATS[0]).unwrap();
    let rkind = t.story.known_form(rats::more::RAT_KIND).unwrap();
    let kidx = t.story.forms[usize::from(rkind)].index as usize;
    t.story.persons[kidx].flags &= !4; // not a creature so human weapon rules apply
    let ansa = clay::person(&clay::ANSA).write().unwrap();
    let cat = clay::cat().write().unwrap();
    t.casts[1] = replace_cast(&t.casts[1], &t.rooms[1], &[(1, ansa), (2, cat), (rats::RAT, actor_bytes)]);
    // Give rat kind only the poker so rat0 enters ANIMATION_STRIKE in melee range.
    let poker = t.story.known_form(POKER).unwrap();
    let (first_item, _) = t.story.links([poker, 1]);
    let rat_person = t.story.persons.iter_mut().find(|p| p.form == rkind).unwrap();
    (rat_person.first_item, rat_person.items) = (first_item, 1);
    let _ = (Form::from(0u16), Op::Eq, Package::default(), Stage::default());
    let font = Aligned::new(&roomtool::style::ours().write().unwrap());
    let (files, _) = files_of(t);
    let mut p = Playing::new(&files, &errands(tale::ERRANDS), Some(&font));
    while p.step(None, PICTURE).unwrap().errand < tale::OUT as i32 {}
    while p.step(Some(&Input::default()), PICTURE).unwrap().room == 0 {}
    let me = files_of_me(&p);
    p.enemies(rat0);
    let mut saw_detached_pose = false;
    let mut seen_held = 0;
    let mut max_raw = 0.0f32;
    let mut last_foe = (0, 0);
    for _ in 0..300 {
        p.set_value(24, 500.0); // keep health high while rat0 swings
        if let Some((rfeet, ..)) = p.walker(rat0) {
            p.put([rfeet[0] + 75.0, rfeet[1], rfeet[2]]);
        }
        let _ = me;
        p.step(Some(&Input::default()), PICTURE).unwrap();
        last_foe = p.foe(rat0);
        if let Some(h) = p.held_check(rat0) {
            if h[9] > 0.5 {
                seen_held += 1;
                let raw_dist = ((h[3] - h[0]).powi(2) + (h[4] - h[1]).powi(2) + (h[5] - h[2]).powi(2)).sqrt();
                let drawn_dist = ((h[6] - h[0]).powi(2) + (h[7] - h[1]).powi(2) + (h[8] - h[2]).powi(2)).sqrt();
                max_raw = max_raw.max(raw_dist);
                if raw_dist > 20.0 {
                    saw_detached_pose = true;
                    assert!(drawn_dist <= 10.0, "weapon drawn {drawn_dist:.1} units from R Hand (raw bone was {raw_dist:.1})");
                }
            }
        }
    }
    assert!(saw_detached_pose, "rat0 never entered ANIMATION_STRIKE with detached weapon bone (seen_held={seen_held}, max_raw={max_raw:.1}, last_foe={last_foe:?})");
}

/// 19.22: gloves are worn: the models file tells which part sits on the right hand and which on the left in place of the weapon's own, and each stays on
/// the bone of its hand, whatever the arms do, a blow too.
#[test]
fn gloves_sit_on_both_hands() {
    const HANDS: [(usize, u8); 2] = [(6, 14), (4, 10)]; // the ends of the two arms, right and left, and the names of hands
    let mut a = clay::person(&clay::ANSA);
    HANDS.iter().for_each(|&(bone, name)| a.bones[bone].name = name);
    let actor_bytes = a.write().expect("valid actor");
    let mut t = tale::make();
    let rat0 = t.story.known_form(RATS[0]).unwrap();
    let rkind = t.story.known_form(rats::more::RAT_KIND).unwrap();
    let kidx = t.story.forms[usize::from(rkind)].index as usize;
    t.story.persons[kidx].flags &= !4;
    let (ansa, cat) = (clay::person(&clay::ANSA).write().unwrap(), clay::cat().write().unwrap());
    t.casts[1] = replace_cast(&t.casts[1], &t.rooms[1], &[(1, ansa), (2, cat), (rats::RAT, actor_bytes)]);
    // The poker is a pair of gloves now: two other parts of the file.
    let models = u32::from_le_bytes(t.casts[1][20..24].try_into().unwrap()) as usize;
    let gloves = [rats::PEG_GUN_PART as u8, rats::BOMB_PART as u8];
    t.casts[1][models + 40..models + 44].copy_from_slice(&[rats::POKER_PART as u8, gloves[0], gloves[1], 0]);
    let poker = t.story.known_form(POKER).unwrap();
    let (first_item, _) = t.story.links([poker, 1]);
    let rat_person = t.story.persons.iter_mut().find(|p| p.form == rkind).unwrap();
    (rat_person.first_item, rat_person.items) = (first_item, 1);
    let font = Aligned::new(&roomtool::style::ours().write().unwrap());
    let (files, _) = files_of(t);
    let mut p = Playing::new(&files, &errands(tale::ERRANDS), Some(&font));
    while p.step(None, PICTURE).unwrap().errand < tale::OUT as i32 {}
    while p.step(Some(&Input::default()), PICTURE).unwrap().room == 0 {}
    p.enemies(rat0);
    let (mut seen, mut low, mut high) = (0, [f32::MAX; 2], [f32::MIN; 2]);
    for i in 0..300 {
        p.set_value(24, 500.0);
        if let Some((at, ..)) = p.walker(rat0) { p.put([at[0] + 75.0, at[1], at[2]]); }
        p.step(Some(&Input::default()), PICTURE).unwrap();
        let things = p.frames();
        assert!(things.iter().all(|t| t.0 != i32::from(rats::POKER_PART)), "picture {i}: the pair as it lies on the ground is in a hand");
        for (side, &(bone, _)) in HANDS.iter().enumerate() {
            let bone = p.bone(rat0, bone as i32).expect("he is there");
            // His kind has them too: others may be in sight.
            let far = |at: [f32; 3]| (0..3).map(|r| (at[r] - bone[12 + r]).powi(2)).sum::<f32>();
            let Some((_, frame)) = things.iter().filter(|t| t.0 == i32::from(gloves[side])).min_by(|a, b| far(a.1[3]).total_cmp(&far(b.1[3]))) else { continue };
            for (k, axis) in frame.iter().enumerate() {
                assert!((0..3).all(|r| (axis[r] - bone[k * 4 + r]).abs() < 1e-3), "picture {i}, side {side}: {frame:?} is not at {bone:?}");
            }
            (low[side], high[side]) = (low[side].min(frame[3][2]), high[side].max(frame[3][2]));
            seen += 1;
        }
    }
    println!("{seen} gloves, between {low:?} and {high:?}");
    assert!(seen > 200 && (0..2).all(|s| high[s] - low[s] > 5.0), "nobody struck: {seen}, {low:?} to {high:?}");
}

fn files_of_me(_p: &Playing) {}

/// 9.52: in `play_show()`, the behind camera slides forward along `v.ahead` when a person crosses the sight line, keeping the shot line unchanged.
#[test]
fn behind_camera_pulls_in_for_person_in_the_way() {
    let mut t = tale::make();
    t.story.known.start_quest = 0;
    let potter = t.story.known_form(id::POTTER).unwrap();
    let me = t.story.known_form(id::ME).unwrap();
    let pidx = t.story.forms[usize::from(potter)].index as usize;
    let midx = t.story.forms[usize::from(me)].index as usize;
    // Place player facing +x in open hall; behind eye sits at (-249, -40, 120) looking along +x.
    t.story.placed[midx].at = [-145.0, -12.0, 0.0];
    t.story.placed[midx].turn[2] = QUARTER; // yaw = 0 -> ahead = +x
    t.story.placed[pidx].at = [-200.0, -40.0, 0.0];
    let font = Aligned::new(&roomtool::style::ours().write().unwrap());
    let (files, _) = files_of(t);
    let mut shown = Playing::new(&files, &[], Some(&font));
    let mut quiet = Playing::new(&files, &[], None);
    let s = shown.step(Some(&Input { pressed: R2, held: R2, ..Default::default() }), PICTURE).unwrap();
    let q = quiet.step(Some(&Input { pressed: R2, held: R2, ..Default::default() }), PICTURE).unwrap();
    assert_eq!(s.behind, 1, "camera should switch to behind view");
    assert_eq!(s.eye, q.eye, "D6 visual slide must not alter g.behind.eye");

    let mut saw_slide = false;
    for i in 0..25 {
        // Sweep potter across the forward sight line at x = -200 (between g.behind.eye.x = -249 and head.x = -145).
        let y = -85.0 + i as f32 * 4.0;
        shown.hold(potter, [-200.0, y, 0.0]);
        quiet.hold(potter, [-200.0, y, 0.0]);
        let ls = shown.step(Some(&Input::default()), PICTURE).unwrap();
        let lq = quiet.step(Some(&Input::default()), PICTURE).unwrap();
        assert_eq!(ls.eye, lq.eye, "frame {i}: g.behind.eye changed");
        assert_eq!(shown.line(3000.0), quiet.line(3000.0), "frame {i}: shot line changed");

        let cam = shown.scene_camera();
        let eye = [cam[0], cam[1], cam[2]];
        let (sy, cy) = lq.look[0].sin_cos();
        let (sp, cp) = lq.look[1].sin_cos();
        let ahead = [cy * cp, sy * cp, sp];
        let diff = [eye[0] - lq.eye[0], eye[1] - lq.eye[1], eye[2] - lq.eye[2]];
        let along = dot(diff, ahead);
        let perp = ((diff[0] - ahead[0] * along).powi(2) + (diff[1] - ahead[1] * along).powi(2) + (diff[2] - ahead[2] * along).powi(2)).sqrt();
        assert!(along >= -1e-3 && along <= 104.01, "frame {i}: invalid forward slide {along:.3}");
        assert!(perp < 1e-2, "frame {i}: camera moved {perp:.4} off the shot line (diff={diff:?})");
        assert!((cam[3] - lq.look[0]).abs() < 1e-5 && (cam[4] - lq.look[1]).abs() < 1e-5, "frame {i}: camera angles changed");

        if (y - lq.eye[1]).abs() < 12.0 && along > 1.0 {
            saw_slide = true;
            assert!(eye[0] > -200.0 + 16.0, "frame {i}: camera did not clear crossing walker: eye={eye:?}");
        }
    }
    assert!(saw_slide, "camera never slid forward for crossing walker");
}

/// 9.53: muzzle flashes stay compact, translucent, and below the crosshair while aiming so the target stays visible.
#[test]
fn muzzle_flash_keeps_target_visible_while_shooting() {
    let font = Aligned::new(&roomtool::style::ours().write().unwrap());

    // Part A: player aiming and firing PEG_GUN in first person.
    {
        let (files, _) = files_of(tale::make());
        let mut p = Playing::new(&files, &errands(tale::ERRANDS), Some(&font));
        while p.step(None, PICTURE).unwrap().errand < tale::OUT as i32 {}
        while p.step(Some(&Input::default()), PICTURE).unwrap().room == 0 {}
        // Draw the gun, wait until aimed, then fire one shot.
        for i in 0..50 {
            let pressed = if i == 0 && p.fight().out == 0 { R1 } else { 0 };
            p.step(Some(&Input { pressed, held: L1 | pressed, ..Default::default() }), PICTURE).unwrap();
        }
        let mut saw_fp_flash = false;
        let shots_before = p.fight().shots;
        for i in 0..30 {
            let pressed = if i == 0 { R1 } else { 0 };
            p.step(Some(&Input { pressed, held: L1 | pressed, ..Default::default() }), PICTURE).unwrap();
            if p.fight().shots > shots_before {
                let cam = p.scene_camera();
                let scale_y = (512.0 / 2.0 / 0.76732699 * (1.0 + cam[6])) * (448.0 / 3.0) / (512.0 / 4.0);
                for sp in p.sprites() {
                    if sp[4] != 5.0 {
                        continue;
                    }
                    if let Some((_, sy, sz)) = project(cam, [sp[0], sp[1], sp[2]]) {
                        if sz > 25.0 && sz < 80.0 {
                            saw_fp_flash = true;
                            let size = sp[3];
                            let alpha = sp[5];
                            let diam_deg = 2.0 * (size / sz).atan().to_degrees();
                            let top_edge = sy - size / sz * scale_y;
                            assert!(diam_deg <= 16.0, "first-person muzzle flash too wide: {diam_deg:.1} deg (size={size}, sz={sz:.1})");
                            assert!(alpha <= 0.9, "first-person muzzle flash too opaque: alpha={alpha:.2}");
                            assert!(top_edge >= 220.0, "first-person muzzle flash covers crosshair: top_edge={top_edge:.1} (sy={sy:.1}, size={size})");
                        }
                    }
                }
                if saw_fp_flash {
                    break;
                }
            }
        }
        assert!(saw_fp_flash, "never saw first-person muzzle flash after firing (shots={shots_before}->{}, fight={:?}, sprites={:?})", p.fight().shots, p.fight(), p.sprites());
    }

    // Part B: NPC firing PEG_GUN emits a compact muzzle flash (minds.cpp).
    {
        let mut t = tale::make();
        let rat0 = t.story.known_form(RATS[0]).unwrap();
        let [kind, gun_form, pegs] = [rats::more::RAT_KIND, PEG_GUN, PEGS].map(|i| t.story.known_form(i).unwrap());
        let (first_item, _) = t.story.links([gun_form, 1, pegs, 60]);
        let rat = t.story.persons.iter_mut().find(|p| p.form == kind).unwrap();
        (rat.first_item, rat.items) = (first_item, 2);
        let (files, _) = files_of(t);
        let mut p = Playing::new(&files, &errands(tale::ERRANDS), Some(&font));
        while p.step(None, PICTURE).unwrap().errand < tale::OUT as i32 {}
        let mut s = p.step(Some(&Input::default()), PICTURE).unwrap();
        while s.room == 0 {
            s = p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        p.enemies(rat0);
        p.put([0.0, -250.0, 0.0]);
        p.hold(rat0, [-250.0, -250.0, 0.0]);
        let mut saw_npc_flash = false;
        let mut max_sp = 0usize;
        for _ in 0..300 {
            p.set_value(24, 500.0);
            p.step(Some(&Input::default()), PICTURE).unwrap();
            let sp_list = p.sprites();
            max_sp = max_sp.max(sp_list.len());
            for sp in sp_list {
                if sp[4] == 5.0 && sp[3] > 2.5 {
                    let cam = p.scene_camera();
                    let d = ((sp[0] - cam[0]).powi(2) + (sp[1] - cam[1]).powi(2) + (sp[2] - cam[2]).powi(2)).sqrt();
                    if d > 80.0 {
                        saw_npc_flash = true;
                        assert!(sp[3] <= 6.5, "NPC muzzle flash too large: size={:.1} (dist={d:.1})", sp[3]);
                    }
                }
            }
            if saw_npc_flash {
                break;
            }
        }
        assert!(saw_npc_flash, "never saw NPC muzzle flash (max_sp={max_sp}, foe={:?})", p.foe(rat0));
    }
}

fn chair_box_tris(cx: f32, cy: f32, half: f32, height: f32) -> Vec<[[f32; 3]; 3]> {
    let (x0, x1, y0, y1) = (cx - half, cx + half, cy - half, cy + half);
    let (z0, z1) = (0.0, height);
    vec![
        // top
        [[x0, y0, z1], [x1, y0, z1], [x1, y1, z1]],
        [[x0, y0, z1], [x1, y1, z1], [x0, y1, z1]],
        // sides
        [[x0, y0, z0], [x1, y0, z0], [x1, y0, z1]],
        [[x0, y0, z0], [x1, y0, z1], [x0, y0, z1]],
        [[x1, y0, z0], [x1, y1, z0], [x1, y1, z1]],
        [[x1, y0, z0], [x1, y1, z1], [x1, y0, z1]],
        [[x1, y1, z0], [x0, y1, z0], [x0, y1, z1]],
        [[x1, y1, z0], [x0, y1, z1], [x1, y1, z1]],
        [[x0, y1, z0], [x0, y0, z0], [x0, y0, z1]],
        [[x0, y1, z0], [x0, y0, z1], [x0, y1, z1]],
    ]
}

fn make_seated_tale(solid_chair: bool, seat_count: u8, start_at: [f32; 3]) -> (Files, story::Form, story::Form, story::Form) {
    let mut t = tale::make();
    t.story.known.start_quest = 0;
    let potter = t.story.known_form(id::POTTER).unwrap();
    let me = t.story.known_form(id::ME).unwrap();
    let stool = t.story.known_form(tale::more::HER_STOOL).unwrap();
    let sidx = t.story.forms[usize::from(stool)].index as usize;
    t.story.placed[sidx].at = [-120.0, 0.0, 0.0];
    t.story.placed[sidx].half = [-120.0, 0.0, 0.0];
    t.story.placed[sidx].yaw = QUARTER;
    t.story.placed[sidx].turn[2] = QUARTER;
    t.story.placed[sidx].count = seat_count;
    let pidx = t.story.forms[usize::from(potter)].index as usize;
    t.story.placed[pidx].at = start_at;
    let sit_pkg = t.story.define(751, Kind::Package, t.story.packages.len());
    t.story.packages.push(Package { form: sit_pkg, kind: 8, r#where: 0, at: stool, hour: 255, ..Default::default() });
    let (first_pkg, pkg_cnt) = t.story.links([sit_pkg]);
    let pkind = t.story.known_form(id::POTTER_KIND).unwrap();
    let pkidx = t.story.forms[usize::from(pkind)].index as usize;
    (t.story.persons[pkidx].first_package, t.story.persons[pkidx].packages) = (first_pkg, pkg_cnt as u16);
    let midx = t.story.forms[usize::from(me)].index as usize;
    t.story.placed[midx].at = [-240.0, -40.0, 0.0];
    t.story.placed[midx].turn[2] = QUARTER;
    if solid_chair {
        let mut tris = t.rooms[0].collision.triangles.clone();
        tris.extend(chair_box_tris(-120.0, 0.0, 20.0, 25.0));
        t.rooms[0].collision = room::Collision::build(&tris).unwrap();
    }
    let lie_actor = human_with_lie();
    let cat = clay::cat().write().unwrap();
    let rat = clay::rat().write().unwrap();
    t.casts[0] = replace_cast(&t.casts[0], &t.rooms[0], &[(1, lie_actor), (2, cat), (rats::RAT, rat)]);
    let door = t.story.known_form(tale::more::DOOR).unwrap();
    let (files, _) = files_of(t);
    (files, potter, door, stool)
}

fn travel_between(p: &mut Playing, target_room: i32, door_at: [f32; 3], aim_yaw: f32) {
    let start_room = p.state().room;
    assert_ne!(start_room, target_room);
    for i in 0..80 {
        p.put(door_at);
        let s = p.state();
        let look_x = (-angle(aim_yaw - s.yaw) * 4.0).clamp(-1.0, 1.0);
        let pressed = if i > 5 && i % 4 == 0 { CROSS } else { 0 };
        let st = p.step(Some(&Input { look: [look_x, 0.0], pressed, held: pressed, ..Default::default() }), PICTURE).unwrap();
        if st.room == target_room {
            return;
        }
    }
    panic!("failed to travel from room {start_room} to room {target_room}");
}

fn assert_lies_on_floor(p: &Playing, who: story::Form, label: &str) {
    let (feet, _, sits) = p.walker(who).expect("walker present");
    let face = p.face(who).expect("head bone present");
    let pts = p.points(who);
    let (min_z, max_z) = pts.iter().fold((f32::MAX, f32::MIN), |(lo, hi), q| (lo.min(q[2]), hi.max(q[2])));
    assert_eq!(sits, 0, "{label}: dead seated person still has sits={sits} (feet={feet:?}, face_z={:.1}, max_z={max_z:.1})", face[2]);
    assert!(face[2] <= 60.0, "{label}: head bone still {:.1} over floor (feet={feet:?}, max_z={max_z:.1})", face[2]);
    assert!(max_z <= 60.0, "{label}: skin/head vertex still {max_z:.1} over floor (feet={feet:?}, face_z={:.1})", face[2]);
    assert!(min_z >= -1.5 && min_z <= 2.0, "{label}: corpse not resting on floor (min_z={min_z:.1}, feet={feet:?}, face_z={:.1}, max_z={max_z:.1})", face[2]);
}

/// 19.19 (ANSWERS #18.2): someone killed in one blow while sitting on a chair (w.sits == 1) leaves the seat and lies on the floor.
#[test]
fn seated_person_killed_in_one_shot_lies_on_the_floor() {
    let font = Aligned::new(&roomtool::style::ours().write().unwrap());

    // (a) Walked to seat and sat down, killed in one shot with no prior fight.
    {
        let (files, potter, ..) = make_seated_tale(false, 1, [-120.0, -90.0, 0.0]);
        let mut p = Playing::new(&files, &[], Some(&font));
        let mut sat = false;
        for _ in 0..300 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
            if p.walker(potter).is_some_and(|w| w.2 == 1) {
                sat = true;
                break;
            }
        }
        assert!(sat, "potter never walked to stool and sat down");
        p.kill(potter);
        for _ in 0..30 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        assert_lies_on_floor(&p, potter, "walked-to-seat");
    }

    // (b1) Living NPC loaded via appear() sitting in a solid chair (height 25), killed in one shot.
    {
        let (files, potter, ..) = make_seated_tale(true, 1, [-120.0, -90.0, 0.0]);
        let mut p = Playing::new(&files, &[], Some(&font));
        let mut sat = false;
        for _ in 0..300 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
            if p.walker(potter).is_some_and(|w| w.2 == 1) {
                sat = true;
                break;
            }
        }
        assert!(sat, "potter never sat down before leaving room");
        // Leave hall -> yard so potter unloads with seat still set, then return so appear() seats her.
        travel_between(&mut p, 1, [-365.0, -40.0, 0.0], PI);
        assert!(p.walker(potter).is_none(), "potter should unload in yard");
        travel_between(&mut p, 0, [yard_door_x(), 0.0, 0.0], 0.0);
        assert!(p.walker(potter).is_some_and(|w| w.2 == 1), "appear() should seat potter on her stool");
        p.kill(potter);
        for _ in 0..30 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        assert_lies_on_floor(&p, potter, "appear-living-solid-chair");
    }

    // (b2) Already-dead NPC with seat set loaded via appear() in a solid chair room must not re-sit upright.
    {
        let (files, potter, ..) = make_seated_tale(true, 1, [-120.0, -90.0, 0.0]);
        let mut p = Playing::new(&files, &[], Some(&font));
        let mut sat = false;
        for _ in 0..300 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
            if p.walker(potter).is_some_and(|w| w.2 == 1) {
                sat = true;
                break;
            }
        }
        assert!(sat, "potter never sat down before leaving room");
        travel_between(&mut p, 1, [-365.0, -40.0, 0.0], PI);
        p.kill(potter);
        travel_between(&mut p, 0, [yard_door_x(), 0.0, 0.0], 0.0);
        for _ in 0..30 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        assert_lies_on_floor(&p, potter, "appear-dead-solid-chair");
    }

    // (c) Someone in a bed (sits == 2) stays in bed when killed.
    {
        let (files, potter, ..) = make_seated_tale(false, 2, [-120.0, -90.0, 0.0]);
        let mut p = Playing::new(&files, &[], Some(&font));
        let mut in_bed = false;
        for _ in 0..300 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
            if p.walker(potter).is_some_and(|w| w.2 == 2) {
                in_bed = true;
                break;
            }
        }
        assert!(in_bed, "potter never lay in bed (sits==2)");
        p.kill(potter);
        for _ in 0..30 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        assert_eq!(p.walker(potter).unwrap().2, 2, "person in bed (sits==2) should stay in bed");
    }
}

fn yard_door_x() -> f32 { kilnlight::yard::HALF_X - 45.0 }

/// 9.52 (ANSWERS #18 D should): in behind view, a person nearer than 20 units to the drawn camera eye is omitted (with held weapon), leaving 1st-person unchanged.
#[test]
fn near_camera_person_hidden_in_behind_view() {
    let mut a = clay::person(&clay::ANSA);
    let wb = a.bones.iter().position(|b| b.role == 2).expect("weapon bone");
    a.bones[6].name = 14;
    a.bones[wb].parent = Some(6);
    a.reach = a.reach.max(220.0);
    let actor_bytes = a.write().expect("valid actor");

    let mut t = tale::make();
    let rat0 = t.story.known_form(RATS[0]).unwrap();
    let rkind = t.story.known_form(rats::more::RAT_KIND).unwrap();
    let kidx = t.story.forms[usize::from(rkind)].index as usize;
    t.story.persons[kidx].flags &= !4;
    let ansa = clay::person(&clay::ANSA).write().unwrap();
    let cat = clay::cat().write().unwrap();
    t.casts[1] = replace_cast(&t.casts[1], &t.rooms[1], &[(1, ansa), (2, cat), (rats::RAT, actor_bytes)]);
    let poker = t.story.known_form(POKER).unwrap();
    let (first_item, _) = t.story.links([poker, 1]);
    let rat_rec = t.story.persons.iter_mut().find(|p| p.form == rkind).unwrap();
    (rat_rec.first_item, rat_rec.items) = (first_item, 1);
    let font = Aligned::new(&roomtool::style::ours().write().unwrap());
    let (files, _) = files_of(t);

    // Helper: enter the open yard facing +x (yaw = 0).
    let enter_yard = |behind: bool| {
        let mut p = Playing::new(&files, &errands(tale::ERRANDS), Some(&font));
        while p.step(None, PICTURE).unwrap().errand < tale::OUT as i32 {}
        while p.step(Some(&Input::default()), PICTURE).unwrap().room == 0 {}
        if behind {
            let s0 = p.step(Some(&Input { pressed: R2, held: R2, ..Default::default() }), PICTURE).unwrap();
            assert_eq!(s0.behind, 1);
        }
        // Turn player to yaw = 0 (+x).
        for _ in 0..80 {
            let s = p.state();
            if angle(s.yaw).abs() < 0.02 && s.pitch.abs() < 0.02 {
                break;
            }
            let lx = (angle(s.yaw) * 4.0).clamp(-1.0, 1.0);
            let ly = (-s.pitch * 4.0).clamp(-1.0, 1.0);
            p.step(Some(&Input { look: [lx, ly], ..Default::default() }), PICTURE).unwrap();
        }
        p.enemies(rat0);
        p
    };

    // Behind view: wait until rat0 draws its poker beyond 20 units, then hold it 10 units ahead of the slid eye.
    let mut p = enter_yard(true);
    let mut far_state = None;
    for _ in 0..120 {
        p.set_value(24, 500.0);
        p.put([-145.0, -12.0, 0.0]);
        p.hold(rat0, [-108.0, -40.0, 0.0]);
        let st = p.step(Some(&Input::default()), PICTURE).unwrap();
        let cam = p.scene_camera();
        let d = ((cam[0] - (-108.0)).powi(2) + (cam[1] - (-40.0)).powi(2)).sqrt();
        if d > 25.0 && p.held_check(rat0).is_some_and(|h| h[9] > 0.5) {
            far_state = Some((st.actors, st.things, cam));
            break;
        }
    }
    let (far_actors, far_things, far_cam) = far_state.unwrap_or_else(|| panic!("rat0 with drawn poker should be visible beyond 20 units (held={:?}, foe={:?}, cam={:?})", p.held_check(rat0), p.foe(rat0), p.scene_camera()));

    p.put([-145.0, -12.0, 0.0]);
    p.hold(rat0, [-135.0, -40.0, 0.0]); // 10 units ahead of slid camera eye (-145, -40)
    let near = p.step(Some(&Input::default()), PICTURE).unwrap();
    let near_cam = p.scene_camera();
    let dist_near = ((near_cam[0] - (-135.0)).powi(2) + (near_cam[1] - (-40.0)).powi(2)).sqrt();
    assert!(dist_near < 20.0, "expected rat0 within 20 units of drawn eye, got {dist_near:.2} (far_cam={far_cam:?}, near_cam={near_cam:?})");
    assert_eq!(near.actors, far_actors - 1, "person within 20 units of behind camera eye must be omitted from Scene::actors");
    assert!(near.things < far_things, "held weapon of omitted person must also be omitted (near={}, far={})", near.things, far_things);

    // First-person view: person 12 units straight ahead is NOT omitted by the behind-view guard.
    let mut fp = enter_yard(false);
    let mut fp_actors_far = None;
    for _ in 0..120 {
        fp.set_value(24, 500.0);
        fp.put([-145.0, -12.0, 0.0]);
        fp.hold(rat0, [-110.0, -12.0, 0.0]);
        let st = fp.step(Some(&Input::default()), PICTURE).unwrap();
        if st.actors >= 1 && fp.held_check(rat0).is_some() {
            fp_actors_far = Some(st.actors);
            break;
        }
    }
    let fp_far = fp_actors_far.expect("rat0 should be visible at 35 units in 1st-person");
    fp.put([-145.0, -12.0, 0.0]);
    fp.hold(rat0, [-133.0, -12.0, 0.0]); // 12 units ahead in 1st-person
    let fp_near = fp.step(Some(&Input::default()), PICTURE).unwrap();
    assert_eq!(fp_near.actors, fp_far, "1st-person view must not omit person within 20 units");
}

/// 19.19 / 10.5: `people_rest` leaves `w.ground[2]` unset while `g.room` is null or `w.waits` is true, then fills it once ground is loaded.
#[test]
fn people_rest_waits_for_loaded_room_and_ground() {
    let mut t = tale::make();
    t.story.known.start_quest = 0;
    let potter = t.story.known_form(id::POTTER).unwrap();
    let (files, _) = files_of(t);
    let mut p = Playing::new(&files, &[], None);
    while p.walker(potter).is_none() {
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    p.kill(potter);
    assert_eq!(p.rest_probe(potter, true, false), 0.0, "people_rest must skip when g.room is null");
    assert_eq!(p.rest_probe(potter, false, true), 0.0, "people_rest must skip when w.waits is true");
    let nz = p.rest_probe(potter, false, false);
    assert!(nz > 0.0, "people_rest must compute ground[2] once room and ground are present, got {nz}");
}
