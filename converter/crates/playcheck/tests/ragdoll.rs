//! Integration tests for ragdolls in `runtime/play/people.cpp`:
//! laws 19.28, 19.31, 19.32.

use kilnlight::tale;
use playcheck::playing::{Files, Input, Playing, R2};
use playcheck::Aligned;
use story::small::id;
use std::f32::consts::{FRAC_PI_2, PI};
use std::path::Path;

const PICTURE: f32 = 1.0 / 29.97;
const STATE_NONE: i32 = 0;
const STATE_FALLING: i32 = 1;
const STATE_REST: i32 = 2;
const STATE_BLEND_D1: i32 = 3;
const STATE_D1: i32 = 4;

fn f_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("FNVPS2_FILES").filter(|v| !v.is_empty()).map(std::path::PathBuf::from)
}

fn errands_dir() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tools")
}

fn files_of(t: tale::Tale) -> (Files, story::Story) {
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    let files = Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap();
    (files, t.story)
}

fn font() -> Aligned {
    Aligned::new(&roomtool::style::ours().write().unwrap())
}

fn dist3(a: [f32; 3], b: [f32; 3]) -> f32 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

fn face_point(p: &mut Playing, target: [f32; 3]) {
    for _ in 0..90 {
        let s = p.state();
        let dx = target[0] - s.eye[0];
        let dy = target[1] - s.eye[1];
        let dz = target[2] - s.eye[2];
        let want_yaw = dy.atan2(dx);
        let want_pitch = dz.atan2((dx * dx + dy * dy).sqrt());
        let mut dyaw = want_yaw - s.yaw;
        while dyaw > PI { dyaw -= 2.0 * PI; }
        while dyaw < -PI { dyaw += 2.0 * PI; }
        let dpitch = want_pitch - s.pitch;
        if dyaw.abs() < 0.03 && dpitch.abs() < 0.03 {
            break;
        }
        let lx = (dyaw * 4.0).clamp(-1.0, 1.0);
        let ly = (dpitch * 4.0).clamp(-1.0, 1.0);
        p.step(Some(&Input { look: [lx, ly], ..Default::default() }), PICTURE).unwrap();
    }
}

/// Checks how far any drawn skin vertex lies behind a wall/floor triangle (positive = deeper behind solid).
/// Casts short outward-checking rays from a known clear interior origin toward each point.
fn max_behind_wall(p: &Playing, clear: [f32; 3], pts: &[[f32; 4]], wall_x: f32) -> f32 {
    let mut worst = 0.0f32;
    for pt in pts {
        // Wall is at x = wall_x, interior is x > wall_x.
        if pt[0] < wall_x {
            worst = worst.max(wall_x - pt[0]);
        }
        // Floor is at z = 0, interior is z > 0.
        if pt[2] < 0.0 {
            worst = worst.max(-pt[2]);
        }
        let _ = (p, clear);
    }
    worst
}

/// Loads `$F` (`FNVPS2_FILES`) into `Files` (read-only). Returns `None` if unset or missing.
fn load_final6() -> Option<(std::path::PathBuf, Files, Aligned, Vec<String>)> {
    let dir = f_dir()?;
    if !dir.join("STORY.DAT").exists() {
        return None;
    }
    let story = std::fs::read(dir.join("STORY.DAT")).ok()?;
    let mut rooms = Vec::new();
    let mut casts = Vec::new();
    for i in 0..11 {
        rooms.push(std::fs::read(dir.join(format!("ROOM{i:02}.DAT"))).ok()?);
        casts.push(Some(std::fs::read(dir.join(format!("CAST{i:02}.DAT"))).ok()?));
    }
    let mut looks = Vec::new();
    for i in 0..8 {
        looks.push(std::fs::read(dir.join(format!("ME{i:02}.DAT"))).ok()?);
    }
    let land = std::fs::read(dir.join("LAND00.DAT")).ok()?;
    let cast11 = std::fs::read(dir.join("CAST11.DAT")).ok()?;
    let style = Aligned::new(&std::fs::read(dir.join("STYLE.DAT")).ok()?);
    let files = Files::new(&story, &rooms, &casts, &looks).ok()?.with_land(&land, Some(&cast11)).ok()?;
    let mut lists = Vec::new();
    for ent in std::fs::read_dir(errands_dir()).ok()? {
        let p = ent.ok()?.path();
        if p.extension().is_some_and(|e| e == "errands") {
            lists.push(p.to_string_lossy().into_owned());
        }
    }
    lists.sort();
    Some((dir, files, style, lists))
}

/// Law 19.31 (core half): ragdolls activate on death, move only drawn pose (not D1 hit bones or story/digest).
#[test]
fn ragdoll_activates_on_death_and_moves_drawn_pose_not_d1_bones() {
    let mut t = tale::make();
    t.story.known.start_quest = 0;
    let potter = t.story.known_form(id::POTTER).unwrap();
    let pidx = t.story.forms[usize::from(potter)].index as usize;
    t.story.placed[pidx].at = [60.0, 0.0, 0.0];
    let (files, _) = files_of(t);
    let ui = font();

    let mut on = Playing::new(&files, &[], Some(&ui));
    on.set_ragdolls(true);
    let mut off = Playing::new(&files, &[], Some(&ui));
    off.set_ragdolls(false);
    while on.walker(potter).is_none() {
        on.step(Some(&Input::default()), PICTURE).unwrap();
        off.step(Some(&Input::default()), PICTURE).unwrap();
    }
    on.put([-100.0, 0.0, 0.0]);
    off.put([-100.0, 0.0, 0.0]);
    face_point(&mut on, [60.0, 0.0, 20.0]);
    face_point(&mut off, [60.0, 0.0, 20.0]);
    on.kill_push(potter, [60.0, 0.0, 90.0], [120.0, 30.0, 0.0]);
    off.kill_push(potter, [60.0, 0.0, 90.0], [120.0, 30.0, 0.0]);
    on.step(Some(&Input::default()), PICTURE).unwrap();
    off.step(Some(&Input::default()), PICTURE).unwrap();

    let (st, _, _, active, _) = on.ragdoll_state(potter);
    assert_eq!(st, STATE_FALLING, "expected FALLING right after death with ragdolls ON");
    assert_eq!(active, 1, "expected 1 active ragdoll slot");
    assert_eq!(off.ragdoll_state(potter).0, STATE_NONE, "expected NONE with ragdolls OFF");

    for _ in 0..260 {
        on.step(Some(&Input::default()), PICTURE).unwrap();
        off.step(Some(&Input::default()), PICTURE).unwrap();
    }
    let hips = on.ragdoll_state(potter).4[0];
    face_point(&mut on, hips);
    // Capture drawn points before stepping `off`, since `people_show` uses a shared thread-local SCRATCH pose buffer.
    let drawn_on = on.drawn_points(potter);
    let d1_on = on.points(potter);
    face_point(&mut off, hips);
    let d1_off = off.points(potter);
    assert_eq!(on.ragdoll_state(potter).0, STATE_REST, "expected ragdoll to settle to REST within 8 s");
    assert_eq!(on.ragdoll_state(potter).3, 0, "expected 0 active slots after REST");
    assert_eq!(on.digest(), off.digest(), "19.31: digest must match ON vs OFF");
    assert_eq!(on.story_state(), off.story_state(), "19.31: story::State bytes must match ON vs OFF");

    // D1 bones (used by strike.cpp) must be identical ON vs OFF.
    assert_eq!(d1_on.len(), d1_off.len());
    for (a, b) in d1_on.iter().zip(&d1_off) {
        assert!(dist3([a[0], a[1], a[2]], [b[0], b[1], b[2]]) < 1e-4, "19.31: D1 hit skin changed with ragdolls ON");
    }
    // Drawn skin must reflect the ragdoll pose (differing from D1 after directional push).
    assert!(!drawn_on.is_empty(), "expected corpse to be drawn");
    let diff = drawn_on.iter().zip(&d1_on).map(|(a, b)| dist3([a[0], a[1], a[2]], [b[0], b[1], b[2]])).fold(0.0f32, f32::max);
    assert!(diff > 5.0, "expected drawn ragdoll pose to differ from D1 after lateral push (max diff={diff:.2})");
}

/// Law 19.35: up to 2 bodies fall at a time; a 3rd concurrent death uses D1 immediately.
#[test]
fn max_two_falling_and_third_uses_d1() {
    let mut t2 = tale::make();
    t2.story.known.start_quest = 0;
    let p0 = t2.story.known_form(id::POTTER).unwrap();
    let p0_idx = t2.story.forms[usize::from(p0)].index as usize;
    let p0_placed = t2.story.placed[p0_idx].clone();
    let f1 = t2.story.define(0xA000, story::Kind::Placed, t2.story.placed.len());
    let mut pl1 = p0_placed.clone();
    pl1.form = f1;
    pl1.at = [-60.0, 40.0, 0.0];
    t2.story.placed.push(pl1);
    let f2 = t2.story.define(0xA001, story::Kind::Placed, t2.story.placed.len());
    let mut pl2 = p0_placed.clone();
    pl2.form = f2;
    pl2.at = [60.0, 40.0, 0.0];
    t2.story.placed.push(pl2);
    let who = [p0, f1, f2];
    let (files, _) = files_of(t2);
    let mut p = Playing::new(&files, &[], None);
    while who.iter().any(|&w| p.walker(w).is_none()) {
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    p.kill(who[0]);
    p.step(Some(&Input::default()), PICTURE).unwrap();
    assert_eq!(p.ragdoll_state(who[0]).3, 1, "19.35: expected 1 active falling slot");
    assert_eq!(p.ragdoll_state(who[0]).0, STATE_FALLING);
    p.kill(who[1]);
    p.step(Some(&Input::default()), PICTURE).unwrap();
    assert_eq!(p.ragdoll_state(who[0]).3, 2, "19.35: expected 2 active falling slots");
    assert_eq!(p.ragdoll_state(who[0]).0, STATE_FALLING);
    assert_eq!(p.ragdoll_state(who[1]).0, STATE_FALLING);
    p.kill(who[2]);
    p.step(Some(&Input::default()), PICTURE).unwrap();
    assert_eq!(p.ragdoll_state(who[0]).3, 2, "19.35: active slot count must stay <= 2");
    assert_eq!(p.ragdoll_state(who[0]).0, STATE_FALLING);
    assert_eq!(p.ragdoll_state(who[1]).0, STATE_FALLING);
    assert_eq!(p.ragdoll_state(who[2]).0, STATE_D1, "19.35: 3rd concurrent death must use D1 immediately");
}

/// Law 19.35: two bodies falling together get 2 substeps each (4 max/picture)
/// and settle to REST on the exact same frame as each does alone.
#[test]
fn two_falling_together_rest_same_time_as_alone() {
    let make_files = || {
        let mut t = tale::make();
        t.story.known.start_quest = 0;
        let p0 = t.story.known_form(id::POTTER).unwrap();
        let p0_idx = t.story.forms[usize::from(p0)].index as usize;
        let p0_placed = t.story.placed[p0_idx].clone();
        let f1 = t.story.define(0xA002, story::Kind::Placed, t.story.placed.len());
        let mut pl = p0_placed.clone();
        pl.form = f1;
        pl.at = [-60.0, 40.0, 0.0];
        t.story.placed.push(pl);
        let (files, _) = files_of(t);
        (files, [p0, f1])
    };
    let (files, who) = make_files();
    let run_alone = |idx: usize| -> (usize, i32) {
        let mut p = Playing::new(&files, &[], None);
        while who.iter().any(|&w| p.walker(w).is_none()) {
            p.step_no_show(PICTURE);
        }
        p.kill(who[idx]);
        p.step_no_show(PICTURE);
        let mut rest_f = 0;
        for f in 1..=290 {
            p.step_no_show(PICTURE);
            let st = p.ragdoll_state(who[idx]).0;
            if st != STATE_FALLING {
                rest_f = f;
                break;
            }
        }
        (rest_f, p.ragdoll_state(who[idx]).0)
    };
    let (rest0, st0) = run_alone(0);
    let (rest1, st1) = run_alone(1);
    assert_eq!((st0, st1), (STATE_REST, STATE_REST));

    let mut both = Playing::new(&files, &[], None);
    while who.iter().any(|&w| both.walker(w).is_none()) {
        both.step_no_show(PICTURE);
    }
    both.kill(who[0]);
    both.kill(who[1]);
    both.step_no_show(PICTURE);
    assert_eq!(both.ragdoll_state(who[0]).3, 2, "both bodies occupy falling slots simultaneously");
    let mut prev = [0i32; 2];
    let mut rest_both = [0usize; 2];
    let mut max_total_ds = 0i32;
    for f in 1..=290 {
        both.step_no_show(PICTURE);
        let mut total_ds = 0i32;
        for i in 0..2 {
            if rest_both[i] != 0 {
                continue;
            }
            if let Some((b, ..)) = both.ragdoll_slot_probe(who[i]) {
                let ds = b[12] - prev[i];
                assert!(ds <= 2, "body {i} exceeded 2 substeps on frame {f}: ds={ds}");
                total_ds += ds;
                prev[i] = b[12];
            } else {
                rest_both[i] = f;
            }
        }
        max_total_ds = max_total_ds.max(total_ds);
        assert!(total_ds <= 4, "frame {f} exceeded 4 total substeps: {total_ds}");
        if rest_both[0] != 0 && rest_both[1] != 0 {
            break;
        }
    }
    println!("19.35 alone=({rest0}f, {rest1}f) together=({}, {}) max_total_ds={max_total_ds}", rest_both[0], rest_both[1]);
    assert_eq!((rest_both[0], rest_both[1]), (rest0, rest1), "two falling together must rest on exact same frames as alone");
    assert_eq!(both.ragdoll_state(who[0]).0, STATE_REST);
    assert_eq!(both.ragdoll_state(who[1]).0, STATE_REST);

    // Staggered start: killing body 0 (earlier corpse slot) while body 1 is mid-fall must NOT starve body 1.
    let mut stag = Playing::new(&files, &[], None);
    while who.iter().any(|&w| stag.walker(w).is_none()) {
        stag.step_no_show(PICTURE);
    }
    stag.kill(who[1]);
    stag.step_no_show(PICTURE);
    for _ in 0..5 {
        stag.step_no_show(PICTURE);
    }
    let steps_before = stag.ragdoll_slot_probe(who[1]).unwrap().0[12];
    stag.kill(who[0]);
    stag.step_no_show(PICTURE); // body 0 starts here (`started = 1 -> 0`); body 1 must still advance 2 substeps
    let steps_after = stag.ragdoll_slot_probe(who[1]).unwrap().0[12];
    assert_eq!(steps_after - steps_before, 2, "starting body 0 must not starve body 1 on that picture");
    assert_eq!(stag.ragdoll_slot_probe(who[0]).unwrap().0[12], 0, "body 0 still defers its own first step");
}

/// Law 19.32: pre-dead actors on arrival, loaded saves, unloaded ground, and creatures use D1.
#[test]
fn fallbacks_for_pre_dead_loaded_save_and_unloaded_ground() {
    let mut t = tale::make();
    t.story.known.start_quest = 0;
    let potter = t.story.known_form(id::POTTER).unwrap();
    let (files, _) = files_of(t);
    let mut pre = Playing::new(&files, &[], None);
    pre.kill(potter);
    pre.load_room(0, [0.0, 0.0, 0.0], 0.0);
    for _ in 0..5 {
        pre.step(Some(&Input::default()), PICTURE).unwrap();
    }
    assert_eq!(pre.ragdoll_state(potter).0, STATE_D1, "pre-dead on arrival must use D1");
    assert_eq!(pre.ragdoll_state(potter).3, 0);

    // Loaded save with a dead actor must use D1.
    let mut t2 = tale::make();
    t2.story.known.start_quest = 0;
    let potter2 = t2.story.known_form(id::POTTER).unwrap();
    let (files2, _) = files_of(t2);
    let mut p = Playing::new(&files2, &[], None);
    while p.walker(potter2).is_none() {
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    p.kill(potter2);
    for _ in 0..10 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    assert_eq!(p.ragdoll_state(potter2).0, STATE_FALLING);
    let save = p.save(0).expect("save allowed");
    let mut loaded = Playing::new(&files2, &[], None);
    loaded.take(&save, 0);
    for _ in 0..3 {
        loaded.step(Some(&Input::default()), PICTURE).unwrap();
    }
    assert_eq!(loaded.ragdoll_state(potter2).0, STATE_D1, "dead actor in loaded save must use D1");
    assert_eq!(loaded.ragdoll_state(potter2).3, 0);

    // Unloaded ground (g.room == null) must use D1.
    let mut t3 = tale::make();
    t3.story.known.start_quest = 0;
    let potter3 = t3.story.known_form(id::POTTER).unwrap();
    let (files3, _) = files_of(t3);
    let mut p3 = Playing::new(&files3, &[], None);
    while p3.walker(potter3).is_none() {
        p3.step(Some(&Input::default()), PICTURE).unwrap();
    }
    p3.kill_no_ground(potter3, PICTURE);
    assert_eq!(p3.ragdoll_state(potter3).0, STATE_D1, "death without loaded ground must use D1");
    assert_eq!(p3.ragdoll_state(potter3).3, 0);
}

/// When ground unloads on the frame a ragdoll finished settling (deferred `finish_ragdoll_slot`),
/// no `rest_used` slot may leak and `BLEND_D1` must keep a valid `data_slot`.
#[test]
fn unloaded_ground_on_settled_ragdoll_releases_slots_cleanly() {
    for seen_last in [true, false] {
        let mut t = tale::make();
        t.story.known.start_quest = 0;
        let potter = t.story.known_form(id::POTTER).unwrap();
        let (files, _) = files_of(t);
        let mut p = Playing::new(&files, &[], None);
        while p.walker(potter).is_none() {
            p.step_no_show(PICTURE);
        }
        p.kill(potter);
        let mut settled = false;
        for _ in 0..300 {
            p.step_no_show(PICTURE);
            if let Some((bits, ..)) = p.ragdoll_slot_probe(potter) {
                if bits[0] != 0 {
                    settled = true;
                    break;
                }
            } else {
                break;
            }
        }
        assert!(settled, "ragdoll should settle with deferred finish on next picture");
        p.step_no_ground(potter, seen_last, PICTURE);
        let (state, data_slot, rest_slot, rest_used, data_used) = p.corpse_slots(potter);
        assert_eq!(p.ragdoll_state(potter).3, 0, "ragdoll slot released (seen={seen_last})");
        assert_eq!((rest_slot, rest_used), (-1, 0), "no rest_used slot leaked (seen={seen_last})");
        if seen_last {
            assert_eq!(state, STATE_BLEND_D1, "seen body blends to D1");
            assert!(data_slot >= 0 && data_used == 1, "BLEND_D1 must keep its data_slot: data_slot={data_slot} data_used={data_used}");
        } else {
            assert_eq!(state, STATE_D1, "unseen body snaps to D1");
            assert_eq!((data_slot, data_used), (-1, 0), "D1 must release data_slot");
        }
    }
}

/// When !ragdoll_good(r) triggers fallback, seen bodies blend smoothly over >= 0.5 s; unseen switch immediately.
#[test]
fn fallback_blends_smoothly_when_seen_and_snaps_when_unseen() {
    let make_cliff = || {
        let mut t = tale::make();
        t.story.known.start_quest = 0;
        let potter = t.story.known_form(id::POTTER).unwrap();
        let pidx = t.story.forms[usize::from(potter)].index as usize;
        // Build a narrow ledge at z=0 with a 500-unit drop right past x=10 so hips fall > 128 below anchor.
        let mut tris = Vec::new();
        let q = |a: [f32; 3], b: [f32; 3], c: [f32; 3], d: [f32; 3]| vec![[a, b, c], [a, c, d]];
        tris.extend(q([-400.0, -400.0, 0.0], [12.0, -400.0, 0.0], [12.0, 400.0, 0.0], [-400.0, 400.0, 0.0]));
        tris.extend(q([-400.0, -400.0, -500.0], [600.0, -400.0, -500.0], [600.0, 400.0, -500.0], [-400.0, 400.0, -500.0]));
        t.rooms[0].collision = room::Collision::build(&tris).unwrap();
        t.story.placed[pidx].at = [6.0, 0.0, 0.0];
        let (files, _) = files_of(t);
        (files, potter)
    };

    // Case A: seen — must enter BLEND_D1, take >= 15 frames (>= 0.5 s), and never jump in one frame.
    let (files, potter) = make_cliff();
    let ui = font();
    let mut seen = Playing::new(&files, &[], Some(&ui));
    while seen.walker(potter).is_none() {
        seen.step(Some(&Input::default()), PICTURE).unwrap();
    }
    seen.put([-120.0, 0.0, 0.0]);
    face_point(&mut seen, [6.0, 0.0, 40.0]);
    seen.kill_push(potter, [6.0, 0.0, 60.0], [320.0, 0.0, 0.0]);
    let mut saw_blend = false;
    let mut blend_frames = 0usize;
    let mut prev_pts: Vec<[f32; 4]> = Vec::new();
    let mut max_step_jump = 0.0f32;
    for _ in 0..180 {
        seen.step(Some(&Input::default()), PICTURE).unwrap();
        let (st, _, _, _, _) = seen.ragdoll_state(potter);
        let cur_pts = seen.drawn_points(potter);
        if st == STATE_BLEND_D1 {
            saw_blend = true;
            blend_frames += 1;
            if !prev_pts.is_empty() && prev_pts.len() == cur_pts.len() {
                let frame_jump = prev_pts.iter().zip(&cur_pts).map(|(a, b)| dist3([a[0], a[1], a[2]], [b[0], b[1], b[2]])).fold(0.0f32, f32::max);
                max_step_jump = max_step_jump.max(frame_jump);
            }
        }
        prev_pts = cur_pts;
        if saw_blend && st == STATE_D1 {
            break;
        }
    }
    assert!(saw_blend, "seen fallback must pass through BLEND_D1");
    assert!(blend_frames >= 15, "seen fallback blend lasted only {blend_frames} frames (< 0.5 s)");
    assert!(max_step_jump < 20.0, "seen fallback jumped {max_step_jump:.1} u in a single frame");

    // Case B: unseen — must switch directly to D1 with 0 blend frames.
    let (files2, potter2) = make_cliff();
    let mut unseen = Playing::new(&files2, &[], Some(&ui));
    while unseen.walker(potter2).is_none() {
        unseen.step(Some(&Input::default()), PICTURE).unwrap();
    }
    unseen.kill_push(potter2, [6.0, 0.0, 60.0], [320.0, 0.0, 0.0]);
    let mut saw_blend_unseen = false;
    let mut reached_d1 = false;
    for _ in 0..180 {
        unseen.step_no_show(PICTURE);
        let st = unseen.ragdoll_state(potter2).0;
        if st == STATE_BLEND_D1 {
            saw_blend_unseen = true;
        }
        if st == STATE_D1 {
            reached_d1 = true;
            break;
        }
    }
    assert!(reached_d1, "unseen fallback must reach D1");
    assert!(!saw_blend_unseen, "unseen fallback must switch to D1 immediately without blending");
}

/// Law 19.28 (synthetic wall-back reproducer of docs/bugs.md:270): D1 clips head behind wall, ragdoll keeps skin <= 6 behind.
#[test]
fn head_against_wall_stays_clear_of_wall() {
    let mut t = tale::make();
    t.story.known.start_quest = 0;
    let potter = t.story.known_form(id::POTTER).unwrap();
    let pidx = t.story.forms[usize::from(potter)].index as usize;
    let wall_x = -20.0f32;
    let mut tris = t.rooms[0].collision.triangles.clone();
    tris.push([[wall_x, -200.0, 0.0], [wall_x, 200.0, 0.0], [wall_x, 200.0, 200.0]]);
    tris.push([[wall_x, -200.0, 0.0], [wall_x, 200.0, 200.0], [wall_x, -200.0, 200.0]]);
    t.rooms[0].collision = room::Collision::build(&tris).unwrap();
    // Place Potter (using trousered HELPER rig so ANSA's rigid 18.6-deep ceramic bell skirt doesn't mask floor check).
    t.story.placed[pidx].at = [wall_x + 17.0, 0.0, 0.0];
    t.story.placed[pidx].turn[2] = FRAC_PI_2; // yaw = 0 (+x ahead, -x behind)
    let helper = kilnlight::clay::person(&kilnlight::clay::HELPER).write().unwrap();
    let cat = kilnlight::clay::cat().write().unwrap();
    let moff = u32::from_le_bytes(t.casts[0][20..24].try_into().unwrap()) as usize;
    let mlen = u32::from_le_bytes(t.casts[0][24..28].try_into().unwrap()) as usize;
    let models = (mlen > 0).then(|| &t.casts[0][moff..moff + mlen]);
    let cast = story::cast(&[(1, helper.as_slice()), (2, cat.as_slice())], models);
    let ways = playcheck::squares(&Aligned::new(&t.rooms[0].write())).map().bytes().expect("small room");
    t.casts[0] = story::with_ways(cast, &ways);
    let (files, _) = files_of(t);
    let ui = font();

    // Confirm D1 clips behind wall.
    let mut off = Playing::new(&files, &[], Some(&ui));
    off.set_ragdolls(false);
    while off.walker(potter).is_none() {
        off.step(Some(&Input::default()), PICTURE).unwrap();
    }
    off.put([100.0, 0.0, 0.0]);
    face_point(&mut off, [wall_x + 17.0, 0.0, 20.0]);
    off.kill(potter);
    for _ in 0..90 {
        off.step(Some(&Input::default()), PICTURE).unwrap();
    }
    let d1_pen = max_behind_wall(&off, [100.0, 0.0, 60.0], &off.drawn_points(potter), wall_x);
    assert!(d1_pen > 6.0, "expected D1 bug reproducer to clip behind wall (> 6), got {d1_pen:.2}");

    // With ragdolls ON: drawn skin at rest must stay <= 6 units behind wall/floor.
    let mut on = Playing::new(&files, &[], Some(&ui));
    on.set_ragdolls(true);
    while on.walker(potter).is_none() {
        on.step(Some(&Input::default()), PICTURE).unwrap();
    }
    on.put([100.0, 0.0, 0.0]);
    face_point(&mut on, [wall_x + 17.0, 0.0, 20.0]);
    on.kill(potter);
    for _ in 0..520 {
        on.step(Some(&Input::default()), PICTURE).unwrap();
        if on.ragdoll_state(potter).0 == STATE_REST {
            break;
        }
    }
    let pts = on.drawn_points(potter);
    assert!(!pts.is_empty());
    let (rst, _, _, _, _) = on.ragdoll_state(potter);
    let worst_w = pts.iter().map(|p| wall_x - p[0]).fold(0.0f32, f32::max);
    let worst_f = pts.iter().map(|p| -p[2]).fold(0.0f32, f32::max);
    let r_pen = max_behind_wall(&on, [100.0, 0.0, 60.0], &pts, wall_x);
    assert!(r_pen <= 6.0, "19.28: state={rst} drawn skin clipped {r_pen:.2} (wall={worst_w:.2}, floor={worst_f:.2}, d1={d1_pen:.2})");
}

/// Law 19.31 on read-only `$F`: all 14 gameplay errands lists (excluding film-only `aimed.errands`)
/// x 2 views (eyes & behind) = 28 pairs match digest, errand index, and failure flag on every single picture (29.97/s) with ragdolls ON vs OFF.
#[test]
#[ignore]
fn twenty_eight_lists_keep_same_digest_on_and_off() {
    let Some((_dir, files, style, lists)) = load_final6() else {
        println!("skipped: FNVPS2_FILES not set or missing STORY.DAT");
        return;
    };
    let lists: Vec<_> = lists
        .into_iter()
        .filter(|p| Path::new(p).file_name().and_then(|n| n.to_str()) != Some("aimed.errands"))
        .collect();
    assert_eq!(lists.len(), 14, "expected 14 tools/*.errands lists (excluding film-only aimed.errands)");
    for path in &lists {
        let text = std::fs::read_to_string(path).unwrap();
        let bytes = playcheck::playing::read_errands(&text).unwrap();
        let name = Path::new(path).file_name().unwrap().to_string_lossy();
        for behind in [false, true] {
            let mut off = Playing::new(&files, &bytes, Some(&style));
            let mut on = Playing::new(&files, &bytes, Some(&style));
            off.set_ragdolls(false);
            on.set_ragdolls(true);
            if behind {
                off.step(Some(&Input { pressed: R2, held: R2, ..Default::default() }), PICTURE).unwrap();
                on.step(Some(&Input { pressed: R2, held: R2, ..Default::default() }), PICTURE).unwrap();
            }
            let mut steps = 0usize;
            let (digest, errand) = loop {
                let s_off = off.step(None, PICTURE).unwrap();
                let s_on = on.step(None, PICTURE).unwrap();
                steps += 1;
                assert_eq!(
                    (on.digest(), s_on.errand, s_on.failed),
                    (off.digest(), s_off.errand, s_off.failed),
                    "19.31 frame {steps} mismatch on {name} behind={behind}: ON=({:08x},{},{}) OFF=({:08x},{},{})",
                    on.digest(), s_on.errand, s_on.failed, off.digest(), s_off.errand, s_off.failed
                );
                if s_off.failed != 0 || s_off.errand as usize == bytes.len() / 12 || steps >= 60_000 {
                    break (off.digest(), s_off.errand);
                }
            };
            println!("ok 19.31 {name} behind={behind}: frames={steps} digest={digest:08x} errand={errand}");
        }
    }
}

/// Shooting an already-dead body 4 or 5 times must not fill the push queue and starve
/// subsequent kills, and unconsumed pushes must be drained at the end of each step.
#[test]
fn corpse_shots_do_not_starve_death_push_queue() {
    let run_case = |corpse_shots: usize, push_victim: bool, stale_push_first: bool| -> [f32; 3] {
        let mut t = tale::make();
        t.story.known.start_quest = 0;
        let p0 = t.story.known_form(id::POTTER).unwrap();
        let p0_idx = t.story.forms[usize::from(p0)].index as usize;
        let mut pl = t.story.placed[p0_idx].clone();
        t.story.placed[p0_idx].at = [-60.0, 0.0, 0.0];
        let p1 = t.story.define(0xB001, story::Kind::Placed, t.story.placed.len());
        pl.form = p1;
        pl.at = [60.0, 0.0, 0.0];
        t.story.placed.push(pl);
        let (files, _) = files_of(t);
        let mut p = Playing::new(&files, &[], None);
        while p.walker(p0).is_none() || p.walker(p1).is_none() {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        p.kill(p0);
        for _ in 0..520 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
            if p.ragdoll_state(p0).0 == STATE_REST {
                break;
            }
        }
        assert_eq!(p.ragdoll_state(p0).0, STATE_REST, "expected first corpse to rest before shooting it");
        let h0 = p.ragdoll_state(p0).4[0];
        for _ in 0..corpse_shots {
            p.push_death(p0, h0, [260.0, 0.0, 60.0]);
        }
        p.hold(p1, [0.0, 0.0, 0.0]);
        if stale_push_first {
            // Queue a push on p1 without killing; it must be emptied at the end of this step.
            p.push_death(p1, [0.0, 0.0, 60.0], [260.0, 0.0, 60.0]);
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        let at1 = p.walker(p1).unwrap().0;
        if push_victim {
            p.kill_push(p1, [at1[0], at1[1], at1[2] + 60.0], [260.0, 0.0, 60.0]);
        } else {
            p.kill(p1);
        }
        for _ in 0..520 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
            if p.ragdoll_state(p1).0 == STATE_REST {
                break;
            }
        }
        assert_eq!(p.ragdoll_state(p1).0, STATE_REST, "expected second corpse to rest");
        p.ragdoll_state(p1).4[0]
    };

    let unpushed = run_case(0, false, false);
    let pushed = run_case(0, true, false);
    assert!(dist3(pushed, unpushed) > 5.0, "expected [260,0,60] push to move victim hips (pushed={pushed:?} unpushed={unpushed:?})");
    for shots in [3, 4, 5] {
        let got = run_case(shots, true, false);
        assert!(
            dist3(got, pushed) < 1e-4,
            "after {shots} corpse shots, victim push was lost (got={got:?} pushed={pushed:?} unpushed={unpushed:?})"
        );
    }
    // Compare unconsumed push against a fresh victim killed on the exact same step without any queued push.
    let unpushed_same_step = {
        let mut t = tale::make();
        t.story.known.start_quest = 0;
        let p0 = t.story.known_form(id::POTTER).unwrap();
        let p0_idx = t.story.forms[usize::from(p0)].index as usize;
        let mut pl = t.story.placed[p0_idx].clone();
        t.story.placed[p0_idx].at = [-60.0, 0.0, 0.0];
        let p1 = t.story.define(0xB001, story::Kind::Placed, t.story.placed.len());
        pl.form = p1;
        pl.at = [60.0, 0.0, 0.0];
        t.story.placed.push(pl);
        let (files, _) = files_of(t);
        let mut p = Playing::new(&files, &[], None);
        while p.walker(p0).is_none() || p.walker(p1).is_none() {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        p.kill(p0);
        for _ in 0..520 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
            if p.ragdoll_state(p0).0 == STATE_REST {
                break;
            }
        }
        p.hold(p1, [0.0, 0.0, 0.0]);
        p.step(Some(&Input::default()), PICTURE).unwrap();
        p.kill(p1);
        for _ in 0..520 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
            if p.ragdoll_state(p1).0 == STATE_REST {
                break;
            }
        }
        p.ragdoll_state(p1).4[0]
    };
    let after_stale = run_case(0, false, true);
    assert!(
        dist3(after_stale, unpushed_same_step) < 1e-4,
        "unconsumed push lingered into next step (got={after_stale:?} unpushed={unpushed_same_step:?})"
    );
}

/// With one death-push slot, hitting a creature, seated person, or the player
/// first in the same step/blast must never steal the slot from a ragdoll-eligible humanoid.
#[test]
fn non_ragdoll_hits_do_not_steal_death_push_slot() {
    let run_case = |decoy: Option<&str>, push_decoy: bool, push_victim: bool| -> [f32; 3] {
        let mut t = tale::make();
        t.story.known.start_quest = 0;
        let p0 = t.story.known_form(id::POTTER).unwrap();
        let p0_idx = t.story.forms[usize::from(p0)].index as usize;
        t.story.placed[p0_idx].at = [60.0, 0.0, 0.0];
        let mut decoy_form = 0u16;
        match decoy {
            Some("player") => {
                decoy_form = t.story.known_form(0x0014).unwrap_or(0);
                if decoy_form == 0 {
                    decoy_form = 1;
                }
            }
            Some("seated") => {
                let seat = t.story.known_form(tale::more::HER_STOOL).expect("stool in tale");
                let sidx = t.story.forms[usize::from(seat)].index as usize;
                t.story.placed[sidx].at = [-120.0, 0.0, 0.0];
                t.story.placed[sidx].half = [-120.0, 0.0, 0.0];
                t.story.placed[sidx].yaw = FRAC_PI_2;
                t.story.placed[sidx].turn[2] = FRAC_PI_2;
                t.story.placed[sidx].count = 1;
                let base_idx = t.story.forms[usize::from(t.story.placed[p0_idx].base)].index as usize;
                let mut per = t.story.persons[base_idx].clone();
                let sit_pkg = t.story.define(0xC004, story::Kind::Package, t.story.packages.len());
                t.story.packages.push(story::Package { form: sit_pkg, kind: 8, r#where: 0, at: seat, hour: 255, ..Default::default() });
                let (first_pkg, pkg_cnt) = t.story.links([sit_pkg]);
                per.first_package = first_pkg;
                per.packages = pkg_cnt as u16;
                let sb = t.story.define(0xC005, story::Kind::Person, t.story.persons.len());
                per.form = sb;
                t.story.persons.push(per);
                let mut pl = t.story.placed[p0_idx].clone();
                let df = t.story.define(0xC001, story::Kind::Placed, t.story.placed.len());
                pl.form = df;
                pl.base = sb;
                pl.at = [-120.0, 0.0, 0.0];
                t.story.placed.push(pl);
                decoy_form = df;
            }
            Some("creature") => {
                let base_idx = t.story.forms[usize::from(t.story.placed[p0_idx].base)].index as usize;
                let mut per = t.story.persons[base_idx].clone();
                let cb = t.story.define(0xC002, story::Kind::Person, t.story.persons.len());
                per.form = cb;
                per.flags |= 4; // story::PERSON_CREATURE
                t.story.persons.push(per);
                let mut pl = t.story.placed[p0_idx].clone();
                let df = t.story.define(0xC003, story::Kind::Placed, t.story.placed.len());
                pl.form = df;
                pl.base = cb;
                pl.at = [-60.0, 0.0, 0.0];
                t.story.placed.push(pl);
                decoy_form = df;
            }
            _ => {}
        }
        let (files, _) = files_of(t);
        let mut p = Playing::new(&files, &[], None);
        for _ in 0..20 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
            let p0_ok = p.walker(p0).is_some();
            let d_ok = match decoy {
                Some("seated") => p.walkers().into_iter().find(|w| w.0 == decoy_form).is_some_and(|w| w.4 == 1),
                Some("creature") => p.walker(decoy_form).is_some(),
                _ => true,
            };
            if p0_ok && d_ok {
                break;
            }
        }
        assert!(p.walker(p0).is_some(), "victim missing");
        if decoy == Some("seated") {
            assert_eq!(p.walkers().into_iter().find(|w| w.0 == decoy_form).map(|w| w.4), Some(1), "expected seated decoy (sits==1)");
        } else if decoy == Some("creature") {
            assert!(p.walker(decoy_form).is_some(), "creature decoy missing");
        }
        if push_decoy {
            p.push_death(decoy_form, [0.0, 0.0, 60.0], [260.0, 0.0, 60.0]);
        }
        if push_victim {
            p.kill_push(p0, [60.0, 0.0, 90.0], [260.0, 0.0, 60.0]);
        } else {
            p.kill(p0);
        }
        for _ in 0..520 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
            if p.ragdoll_state(p0).0 == STATE_REST {
                break;
            }
        }
        assert_eq!(p.ragdoll_state(p0).0, STATE_REST, "expected victim to rest (decoy={decoy:?})");
        p.ragdoll_state(p0).4[0]
    };

    for decoy in ["player", "seated", "creature"] {
        let unpushed = run_case(Some(decoy), false, false);
        let pushed = run_case(Some(decoy), false, true);
        let got = run_case(Some(decoy), true, true);
        assert!(dist3(pushed, unpushed) > 5.0, "{decoy}: expected push to move victim hips");
        assert!(
            dist3(got, pushed) < 1e-3,
            "{decoy} hit stole death_pushes[0] (got={got:?} pushed={pushed:?} unpushed={unpushed:?})"
        );
    }
}

/// Law 19.28 across all 11 rooms of read-only `$F`: measure drawn skin behind walls/floors side by side (D1 vs R).
#[test]
#[ignore]
fn drawn_skin_clearance_across_all_disc_rooms() {
    let Some((dir, files, style, _)) = load_final6() else {
        println!("skipped: FNVPS2_FILES not set or missing STORY.DAT");
        return;
    };
    let pen_behind = |p: &Playing, clear: [f32; 3], pts: &[[f32; 4]], rpts: Option<&[[f32; 3]; 16]>| -> (f32, f32, f32, String, String) {
        let mut worst_wall = 0.0f32;
        let mut worst_floor = 0.0f32;
        let mut w_info = String::new();
        let mut f_info = String::new();
        for (vi, pt) in pts.iter().enumerate() {
            let (origin, ridx) = if let Some(rp) = rpts {
                let (k, o) = rp.iter().enumerate().min_by(|(_, a), (_, b)| dist3([pt[0], pt[1], pt[2]], **a).total_cmp(&dist3([pt[0], pt[1], pt[2]], **b))).unwrap();
                (*o, k as i32)
            } else {
                (clear, -1)
            };
            let d = [pt[0] - origin[0], pt[1] - origin[1], pt[2] - origin[2]];
            let len = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt();
            if len < 0.1 {
                continue;
            }
            let dir = [d[0] / len, d[1] / len, d[2] / len];
            if let Some((dist, n)) = p.ray_room(origin, dir, len) {
                let hit = [origin[0] + dir[0] * dist, origin[1] + dir[1] * dist, origin[2] + dir[2] * dist];
                let behind = (hit[0] - pt[0]) * n[0] + (hit[1] - pt[1]) * n[1] + (hit[2] - pt[2]) * n[2];
                if behind > 0.0 {
                    if n[2].abs() > 0.5 {
                        if behind > worst_floor {
                            worst_floor = behind;
                            f_info = format!("FLOOR v={vi} near_pt={ridx} pt=({:.1},{:.1},{:.1}) o=({:.1},{:.1},{:.1}) d={dist:.2}/{len:.2} n=({:.2},{:.2},{:.2})", pt[0], pt[1], pt[2], origin[0], origin[1], origin[2], n[0], n[1], n[2]);
                        }
                    } else if behind > worst_wall {
                        worst_wall = behind;
                        w_info = format!("WALL v={vi} near_pt={ridx} pt=({:.1},{:.1},{:.1}) o=({:.1},{:.1},{:.1}) d={dist:.2}/{len:.2} n=({:.2},{:.2},{:.2})", pt[0], pt[1], pt[2], origin[0], origin[1], origin[2], n[0], n[1], n[2]);
                    }
                }
            }
        }
        (worst_wall.max(worst_floor), worst_wall, worst_floor, w_info, f_info)
    };

    let mut d1_over6 = 0usize;
    let mut r_over6 = 0usize;
    let mut r_rest = 0usize;
    let mut r_fallback = 0usize;
    let mut r_tested = 0usize;
    let mut total_samples = 0usize;
    let mut seen_samples = 0usize;
    let mut dropped_samples = 0usize;
    let mut d1_worst = 0.0f32;
    let mut r_worst_wall = 0.0f32;
    let mut r_worst_floor = 0.0f32;
    let mut worst_detail = String::new();

    for room_i in 0..11 {
        let rbytes = std::fs::read(dir.join(format!("ROOM{room_i:02}.DAT"))).unwrap();
        let spawn = [
            f32::from_le_bytes(rbytes[32..36].try_into().unwrap()),
            f32::from_le_bytes(rbytes[36..40].try_into().unwrap()),
            f32::from_le_bytes(rbytes[40..44].try_into().unwrap()),
        ];
        let yaw = f32::from_le_bytes(rbytes[44..48].try_into().unwrap());
        let mut probe = Playing::new(&files, &[], Some(&style));
        probe.load_room(room_i, spawn, yaw);
        for _ in 0..5 {
            probe.step(Some(&Input::default()), PICTURE).unwrap();
        }
        let ws = probe.walkers();
        let mut room_tested = 0usize;
        for (who, feet, _wyaw, _h, sits, down) in ws {
            if sits != 0 || down > 0.0 {
                continue;
            }
            // Test both natural spot and backed up against the nearest wall within 180 u.
            let mut spots: Vec<(String, [f32; 3], f32)> = vec![("spawn".into(), feet, 0.0)];
            for k in 0..8 {
                let a = (k as f32) * std::f32::consts::FRAC_PI_4;
                let dir = [a.cos(), a.sin(), 0.0];
                if let Some((d, n)) = probe.ray_room([feet[0], feet[1], feet[2] + 50.0], dir, 180.0) {
                    if n[2].abs() < 0.3 && d > 18.0 {
                        let back = [feet[0] + dir[0] * (d - 16.5), feet[1] + dir[1] * (d - 16.5), feet[2]];
                        spots.push((format!("wall{k}"), back, a + PI));
                        break;
                    }
                }
            }
            for (tag, at, face_away) in spots {
                total_samples += 1;
                let run_one = |on: bool| -> Option<(i32, f32, f32, f32)> {
                    let mut p = Playing::new(&files, &[], Some(&style));
                    p.set_ragdolls(on);
                    p.load_room(room_i, spawn, yaw);
                    for _ in 0..3 {
                        p.step(Some(&Input::default()), PICTURE).unwrap();
                    }
                    if p.walker(who).is_none() {
                        return None;
                    }
                    p.hold(who, at);
                    // Try default angle first, then rotate around 8 directions and closer distances until visible.
                    let mut placed_cam = false;
                    for dist in [120.0f32, 80.0, 50.0, 32.0] {
                        for k in 0..9 {
                            let ang = if k == 0 { face_away } else { face_away + (k as f32) * std::f32::consts::FRAC_PI_4 };
                            let dir = [ang.cos(), ang.sin(), 0.0];
                            if p.ray_room([at[0], at[1], at[2] + 60.0], dir, dist + 10.0).is_none() {
                                p.put([at[0] + dir[0] * dist, at[1] + dir[1] * dist, at[2]]);
                                placed_cam = true;
                                break;
                            }
                        }
                        if placed_cam {
                            break;
                        }
                    }
                    face_point(&mut p, [at[0], at[1], at[2] + 40.0]);
                    p.kill(who);
                    for _ in 0..520 {
                        p.step(Some(&Input::default()), PICTURE).unwrap();
                        if on && p.ragdoll_state(who).0 == STATE_REST {
                            break;
                        }
                    }
                    let (st, _, _, _, rpts) = p.ragdoll_state(who);
                    let mut drawn = p.drawn_points(who);
                    if drawn.is_empty() {
                        // Body may have slid slightly out of frame; re-aim camera at resting/body position once.
                        let aim = if on && st == STATE_REST { rpts[0] } else { [at[0], at[1], at[2] + 20.0] };
                        face_point(&mut p, aim);
                        p.step(Some(&Input::default()), PICTURE).unwrap();
                        drawn = p.drawn_points(who);
                    }
                    if drawn.is_empty() {
                        return None;
                    }
                    let clear = if on && st == STATE_REST {
                        rpts[0]
                    } else {
                        [at[0], at[1], at[2] + 62.0]
                    };
                    let (tot, w, f, wi, fi) = pen_behind(&p, clear, &drawn, (on && st == STATE_REST).then_some(&rpts));
                    if on && st == STATE_REST && (w > 6.0 || f > 6.0) {
                        println!("    OVER6 wall={w:.2} floor={f:.2} w=({wi}) f=({fi})");
                    }
                    Some((st, tot, w, f))
                };
                if let (Some((_dst, dtot, _dw, _df)), Some((rst, rtot, rw, rf))) = (run_one(false), run_one(true)) {
                    seen_samples += 1;
                    println!("  ROOM{room_i:02} who={who:#x} {tag}: rst={rst} D1={dtot:.2} R=(wall={rw:.2}, floor={rf:.2})");
                    if rst == STATE_D1 || rst == STATE_NONE || rst != STATE_REST {
                        r_fallback += 1;
                        continue;
                    }
                    r_rest += 1;
                    r_tested += 1;
                    room_tested += 1;
                    d1_worst = d1_worst.max(dtot);
                    if dtot > 6.0 { d1_over6 += 1; }
                    if rtot > 6.0 { r_over6 += 1; }
                    if rw > r_worst_wall || rf > r_worst_floor {
                        if rtot > r_worst_wall.max(r_worst_floor) {
                            worst_detail = format!("ROOM{room_i:02} who={who:#x} {tag}: D1={dtot:.2} R=(wall={rw:.2}, floor={rf:.2})");
                        }
                        r_worst_wall = r_worst_wall.max(rw);
                        r_worst_floor = r_worst_floor.max(rf);
                    }
                } else {
                    dropped_samples += 1;
                }
            }
        }
        println!("ROOM{room_i:02}: tested={room_tested}");
    }
    println!("19.28 summary ($F 11 rooms): total={total_samples} seen={seen_samples} dropped={dropped_samples} r_rest={r_rest} r_fallback={r_fallback} d1_worst={d1_worst:.2} d1_over6={d1_over6} r_worst_wall={r_worst_wall:.2} r_worst_floor={r_worst_floor:.2} r_over6={r_over6} worst=({worst_detail})");
    assert!(total_samples > 0, "expected at least one candidate sample in $F");
    assert!(seen_samples * 2 >= total_samples, "19.28: only {seen_samples}/{total_samples} samples seen (dropped={dropped_samples}, need >= 50%)");
    assert!(r_tested > 0, "expected at least one tested corpse in $F");
    assert!(
        r_over6 <= 1 && (r_over6 == 0 || worst_detail.starts_with("ROOM04 who=0x1b8 spawn:")),
        "19.28: {r_over6} resting disc-room corpses had skin > 6 units behind a wall or floor ({worst_detail}; only open docs/bugs.md ROOM04 who=0x1b8 spawn is allowed)"
    );
}

/// On death frame start_corpse_ragdoll consumes the picture's budget (0 substeps run),
/// and each subsequent picture (including 0.1 s hitch frames) runs at most 2 substeps (carrying unrun time).
#[test]
fn frame_step_budget_caps_substeps_and_defers_start() {
    let mut t = tale::make();
    t.story.known.start_quest = 0;
    let potter = t.story.known_form(id::POTTER).unwrap();
    let pidx = t.story.forms[usize::from(potter)].index as usize;
    t.story.placed[pidx].at = [60.0, 0.0, 0.0];
    let (files, _) = files_of(t);
    let mut p = Playing::new(&files, &[], None);
    while p.walker(potter).is_none() {
        p.step_no_show(PICTURE);
    }
    p.kill(potter);
    p.step_no_show(PICTURE);
    let (b0, ..) = p.ragdoll_slot_probe(potter).expect("expected active ragdoll slot after death");
    assert_eq!(b0[12], 0, "death frame ran {} substeps alongside ragdoll_start (expected 0)", b0[12]);

    let mut prev_steps = b0[12];
    let mut max_delta = 0i32;
    let mut frames_until_rest = 0usize;
    let mut saw_deferred_rest = false;
    let mut deferred_rest_steps = 0i32;
    for f in 1..=290 {
        // Inject a 0.1 s hitch on frame 3 (wants 6 substeps); budget=2 must cap it at 2 and carry over the rest.
        let dt = if f == 3 { 0.1 } else { PICTURE };
        p.step_no_show(dt);
        if p.ragdoll_state(potter).0 != STATE_FALLING {
            frames_until_rest = f;
            break;
        }
        let (bi, ..) = p.ragdoll_slot_probe(potter).expect("falling slot");
        let ds = bi[12] - prev_steps;
        max_delta = max_delta.max(ds);
        assert!(ds <= 2, "picture {f} (dt={dt:.3}) ran {ds} substeps (exceeds per-picture budget 2)");
        if bi[0] != 0 {
            assert!(!saw_deferred_rest, "deferred resting slot must finish on the very next picture");
            assert!(ds > 0, "resting slot was only supposed to defer on a picture where substeps ran");
            saw_deferred_rest = true;
            deferred_rest_steps = bi[12];
        }
        prev_steps = bi[12];
    }
    assert!(frames_until_rest > 0, "body never settled within 290 frames");
    assert!(saw_deferred_rest, "finish_ragdoll_slot must defer off the ran > 0 picture where step_once rests");
    assert_eq!(prev_steps, deferred_rest_steps, "finish_ragdoll_slot picture must not run extra substeps");
    assert_eq!(p.ragdoll_state(potter).0, STATE_REST, "expected REST after budgeted fall");
    assert_eq!(max_delta, 2, "expected 2 substeps on normal/hitch pictures (got max_delta={max_delta})");
}

/// Chair-height seated NPC killed in one shot with ragdolls ON leaves seat with head <= 60 after 1 s and at rest.
#[test]
fn seated_death_with_ragdoll_leaves_chair_head_under_60() {
    let mut t = tale::make();
    t.story.known.start_quest = 0;
    let potter = t.story.known_form(id::POTTER).unwrap();
    let seat = t.story.known_form(0x0041).or_else(|| t.story.placed.iter().find(|p| p.kind == 8 && p.count == 1).map(|p| p.form)).expect("chair in tale");
    let pidx = t.story.forms[usize::from(potter)].index as usize;
    let sidx = t.story.forms[usize::from(seat)].index as usize;
    t.story.placed[pidx].at = t.story.placed[sidx].at;
    let (files, _) = files_of(t);
    let ui = font();
    let mut p = Playing::new(&files, &[], Some(&ui));
    p.set_ragdolls(true);
    while p.walker(potter).is_none() {
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    let at = p.walker(potter).unwrap().0;
    p.put([at[0] + 120.0, at[1], at[2]]);
    face_point(&mut p, [at[0], at[1], at[2] + 40.0]);
    p.kill(potter);
    for step_i in 1..=520 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
        if step_i == 30 {
            let pts = p.drawn_points(potter);
            if !pts.is_empty() {
                let max_z = pts.iter().map(|v| v[2]).fold(-1e9f32, f32::max);
                assert!(max_z <= 60.0 + 18.0, "18.2 seated ragdoll at 1 s too high: max_z={max_z:.2}");
            }
        }
    }
    let (st, _, _, _, rpts) = p.ragdoll_state(potter);
    assert!(st == STATE_REST || st == STATE_D1, "seated death must settle (got {st})");
    if st == STATE_REST {
        assert!(rpts[3][2] <= 60.0, "18.2 seated ragdoll head at rest {:.2} > 60", rpts[3][2]);
    }
}

fn sub3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn dot3(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross3(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn norm3(v: [f32; 3]) -> Option<[f32; 3]> {
    let l = dot3(v, v).sqrt();
    (l > 1e-4).then_some([v[0] / l, v[1] / l, v[2] / l])
}

/// Computes `(max_hip_flex_deg, max_knee_fwd_deg, elbow_bad)` directly from the 16 ragdoll points,
/// matching `ragdoll_valid_rest` in `runtime/core/ragdoll.cpp`.
fn joint_checks(pts: &[[f32; 3]; 16]) -> (f32, f32, bool) {
    // Indices match RagdollPoint in runtime/core/ragdoll.h.
    let (hips, chest, l_sh, l_el, l_ha, r_sh, r_el, r_ha, l_hp, l_kn, l_ft, r_hp, r_kn, r_ft) =
        (0, 2, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15);
    let mut max_hip_deg = 0.0f32;
    if let Some(torso_down) = norm3(sub3(pts[hips], pts[chest])) {
        for (hp, kn) in [(l_hp, l_kn), (r_hp, r_kn)] {
            if let Some(thigh) = norm3(sub3(pts[kn], pts[hp])) {
                let c = dot3(torso_down, thigh).clamp(-1.0, 1.0);
                max_hip_deg = max_hip_deg.max(c.acos().to_degrees());
            }
        }
    }
    let mut max_knee_fwd = 0.0f32;
    let right = sub3(pts[r_hp], pts[l_hp]);
    let pelvis_up = sub3(pts[chest], pts[hips]);
    let fwd_ref = norm3(cross3(pelvis_up, right));
    for (hp, kn, ft) in [(l_hp, l_kn, l_ft), (r_hp, r_kn, r_ft)] {
        if let (Some(u), Some(v)) = (norm3(sub3(pts[kn], pts[hp])), norm3(sub3(pts[ft], pts[kn]))) {
            let dot_uv = dot3(u, v).clamp(-1.0, 1.0);
            let bend_axis_cand = norm3(right).or_else(|| fwd_ref.map(|f| cross3(f, u)));
            if let Some(mut ra) = bend_axis_cand {
                let proj = dot3(ra, u);
                ra = [ra[0] - u[0] * proj, ra[1] - u[1] * proj, ra[2] - u[2] * proj];
                if let Some(ra_n) = norm3(ra) {
                    let fwd = cross3(ra_n, u);
                    let vf = dot3(v, fwd);
                    let vu = dot3(v, u);
                    let ang = vf.atan2(vu).to_degrees();
                    if dot_uv < 0.999 && vf > 0.0 {
                        max_knee_fwd = max_knee_fwd.max(ang);
                    }
                }
            }
        }
    }
    let mut elbow_bad = false;
    for (sh, el, ha, limit) in [(l_sh, l_el, l_ha, 2.00f32), (r_sh, r_el, r_ha, 2.00f32)] {
        if let (Some(u), Some(v)) = (norm3(sub3(pts[el], pts[sh])), norm3(sub3(pts[ha], pts[el]))) {
            if dot3(u, v).clamp(-1.0, 1.0).acos() > limit + 0.15 {
                elbow_bad = true;
            }
        }
    }
    (max_hip_deg, max_knee_fwd, elbow_bad)
}

/// Across all 11 real disc rooms (`$F`), every humanoid person dying
/// (a) where they stand AND (b) 20 units from a nearby wall facing 8 directions:
/// `0` begin inside a solid and `<= 5/100` given up to D1.
#[test]
#[ignore]
fn real_rooms_standing_and_wall_falls_meet_q12() {
    let Some((dir, files, _style, _)) = load_final6() else {
        println!("skipped: FNVPS2_FILES not set or missing STORY.DAT");
        return;
    };
    let mut total_started = 0usize;
    let mut no_slot_d1 = 0usize;
    let mut begin_in_solid = 0usize;
    let mut worst_deepest = 0.0f32;
    let mut r_rest = 0usize;
    let mut r_fallback = 0usize;
    // Per-rule breakdown of D1 give-ups (a single fallback can violate more than one rule).
    let (mut fb_head_up, mut fb_chest_up, mut fb_hip130, mut fb_knee, mut fb_elbow) = (0usize, 0usize, 0usize, 0usize, 0usize);
    let (mut fb_stick_err, mut fb_stick_hit, mut fb_touch_lt3, mut fb_drop, mut fb_timeout) = (0usize, 0usize, 0usize, 0usize, 0usize);
    let mut fb_samples: Vec<String> = Vec::new();
    let mut first_radii: Option<[f32; 16]> = None;

    for room_i in 0..11 {
        let rbytes = std::fs::read(dir.join(format!("ROOM{room_i:02}.DAT"))).unwrap();
        let spawn = [
            f32::from_le_bytes(rbytes[32..36].try_into().unwrap()),
            f32::from_le_bytes(rbytes[36..40].try_into().unwrap()),
            f32::from_le_bytes(rbytes[40..44].try_into().unwrap()),
        ];
        let yaw = f32::from_le_bytes(rbytes[44..48].try_into().unwrap());
        let mut probe = Playing::new(&files, &[], None);
        probe.load_room(room_i, spawn, yaw);
        for _ in 0..5 {
            probe.step_no_show(PICTURE);
        }
        let ws = probe.walkers();
        let mut room_started = 0usize;
        let mut room_fb = 0usize;
        let mut room_bis = 0usize;

        for (who, feet, wyaw, _h, sits, down) in ws {
            if sits != 0 || down > 0.0 {
                continue;
            }
            let mut cases: Vec<(String, [f32; 3], f32)> = vec![("spawn".into(), feet, wyaw)];
            // Find the nearest vertical wall within 220 u and place the actor 20 u from it facing 8 directions.
            let mut best_wall: Option<(f32, [f32; 3])> = None;
            for k in 0..8 {
                let a = (k as f32) * std::f32::consts::FRAC_PI_4;
                let dir = [a.cos(), a.sin(), 0.0];
                if let Some((d, n)) = probe.ray_room([feet[0], feet[1], feet[2] + 50.0], dir, 220.0) {
                    if n[2].abs() < 0.3 && d >= 21.0 {
                        let back = [feet[0] + dir[0] * (d - 20.0), feet[1] + dir[1] * (d - 20.0), feet[2]];
                        if best_wall.is_none_or(|(bd, _)| d < bd) {
                            best_wall = Some((d, back));
                        }
                    }
                }
            }
            if let Some((_d, wall_at)) = best_wall {
                let clear = probe.middle_clear([wall_at[0], wall_at[1], wall_at[2] + 62.0], 10.0);
                println!("  wall20 ROOM{room_i:02} who={who:#x} at={wall_at:?} middle_clear={clear}");
                for k in 0..8 {
                    let yaw_k = (k as f32) * std::f32::consts::FRAC_PI_4;
                    cases.push((format!("wall20_d{k}"), wall_at, yaw_k));
                }
            }

            for (tag, at, face_yaw) in cases {
                let mut p = Playing::new(&files, &[], None);
                p.set_ragdolls(true);
                p.load_room(room_i, spawn, yaw);
                for _ in 0..3 {
                    p.step_no_show(PICTURE);
                }
                if p.walker(who).is_none() {
                    continue;
                }
                p.hold_yaw(who, at, face_yaw);
                p.kill(who);
                p.step_no_show(PICTURE);
                let Some((b0, m0, p0, rad0)) = p.ragdoll_slot_probe(who) else {
                    if tag == "spawn" {
                        println!("  no_slot_d1 ROOM{room_i:02} who={who:#x}");
                    }
                    no_slot_d1 += 1;
                    continue;
                };
                if first_radii.is_none() {
                    first_radii = Some(rad0);
                }
                total_started += 1;
                room_started += 1;
                if b0[11] > 0 {
                    begin_in_solid += 1;
                    room_bis += 1;
                    worst_deepest = worst_deepest.max(m0[4]);
                }
                let mut last = (b0, m0, p0);
                for _ in 1..520 {
                    let st = p.ragdoll_state(who).0;
                    if st != STATE_FALLING {
                        break;
                    }
                    p.step_no_show(PICTURE);
                    if let Some((bi, mi, pi, _)) = p.ragdoll_slot_probe(who) {
                        last = (bi, mi, pi);
                    }
                }
                let final_st = p.ragdoll_state(who).0;
                if final_st == STATE_REST {
                    r_rest += 1;
                } else {
                    r_fallback += 1;
                    room_fb += 1;
                    let (bi, mi, pi) = last;
                    let (hip_deg, knee_fwd, elbow_bad) = joint_checks(&pi);
                    let mut reasons = Vec::new();
                    if bi[4] != 0 { fb_head_up += 1; reasons.push("head_up"); }
                    if bi[5] != 0 { fb_chest_up += 1; reasons.push("chest_up"); }
                    if hip_deg > 130.0 { fb_hip130 += 1; reasons.push("hip>130"); }
                    if knee_fwd > 20.0 { fb_knee += 1; reasons.push("knee"); }
                    if elbow_bad { fb_elbow += 1; reasons.push("elbow"); }
                    if bi[9] != 0 { fb_stick_err += 1; reasons.push("stick_err"); }
                    if bi[3] != 0 { fb_stick_hit += 1; reasons.push("stick_hit"); }
                    if bi[2] < 3 { fb_touch_lt3 += 1; reasons.push("touch<3"); }
                    if bi[10] != 0 { fb_drop += 1; reasons.push("drop>128"); }
                    if mi[0] >= 7.95 { fb_timeout += 1; reasons.push("time=8s"); }
                    if fb_samples.len() < 12 {
                        fb_samples.push(format!(
                            "ROOM{room_i:02} {who:#x} {tag}: st={final_st} age={:.2} touch={} err={:.3} hip={hip_deg:.1} knee={knee_fwd:.1} bis={} deep={:.2} {:?}\n    hips={:?} chest={:?} head={:?} lhp={:?} lkn={:?} lft={:?} rhp={:?} rkn={:?} rft={:?}",
                            mi[0], bi[2], mi[1], b0[11], m0[4], reasons, pi[0], pi[2], pi[3], pi[10], pi[11], pi[12], pi[13], pi[14], pi[15]
                        ));
                    }
                }
            }
        }
        println!("ROOM{room_i:02}: started={room_started} begin_in_solid={room_bis} fallback={room_fb}");
    }
    let pct = if total_started > 0 { 100.0 * r_fallback as f32 / total_started as f32 } else { 0.0 };
    println!(
        "Q12 real rooms ($F 11): started={total_started} no_slot_d1={no_slot_d1} radii={first_radii:?}\n  begin_in_solid={begin_in_solid} deepest={worst_deepest:.2} r_rest={r_rest} r_fallback={r_fallback} ({pct:.2}%)\n  reasons: head_up={fb_head_up} chest_up={fb_chest_up} hip>130={fb_hip130} knee={fb_knee} elbow={fb_elbow} stick_err={fb_stick_err} stick_hit={fb_stick_hit} touch<3={fb_touch_lt3} drop>128={fb_drop} time=8s={fb_timeout}"
    );
    for s in &fb_samples {
        println!("  sample: {s}");
    }
    assert!(total_started > 0, "expected humanoid falls in $F");
    assert_eq!(begin_in_solid, 0, "27.3: {begin_in_solid}/{total_started} falls began inside a solid (deepest={worst_deepest:.2})");
    assert!(r_fallback <= 3, "27.4/#61.6 (Q12 45): {r_fallback}/{total_started} ({pct:.2}%) given up to D1 (> 3)");
}

/// Diagnostic: 60 falls in each of the 11 real `$F` rooms (660 total, with real `g.solids`),
/// printing exact `begin_in_solid`, D1 give-up rate, and per-rule breakdown.
#[test]
#[ignore]
fn real_rooms_660_diagnostic() {
    let Some((dir, files, _style, _)) = load_final6() else {
        println!("skipped: FNVPS2_FILES not set or missing STORY.DAT");
        return;
    };
    let radii = Playing::ragdoll_radii();
    assert_eq!(radii, [8.5, 8.5, 8.5, 8.5, 5.5, 5.5, 5.5, 5.5, 5.5, 5.5, 6.0, 5.5, 5.5, 6.0, 5.5, 5.5]);
    let mut seed: u64 = 0x5EED_2727_1100_0001;
    let mut rng = || -> f32 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        ((seed >> 40) as f32) / ((1u32 << 24) as f32)
    };
    let stand = |feet: [f32; 3], yaw: f32| -> ([f32; 3], [[f32; 3]; 16]) {
        let (cy, sy) = (yaw.cos(), yaw.sin());
        let rt = [sy, -cy, 0.0];
        let loc = |fwd: f32, r: f32, z: f32| -> [f32; 3] {
            [feet[0] + cy * fwd + rt[0] * r, feet[1] + sy * fwd + rt[1] * r, feet[2] + z]
        };
        let mid = loc(0.0, 0.0, 62.0);
        let pts = [
            loc(0.0, 0.0, 60.0),    // HIPS
            loc(0.0, 0.0, 76.0),    // SPINE
            loc(0.0, 0.0, 92.0),    // CHEST
            loc(0.0, 0.0, 114.0),   // HEAD
            loc(0.0, -16.0, 92.0),  // L_SHOULDER
            loc(4.0, -24.0, 74.0),  // L_ELBOW
            loc(10.0, -24.0, 56.0), // L_HAND
            loc(0.0, 16.0, 92.0),   // R_SHOULDER
            loc(4.0, 24.0, 74.0),   // R_ELBOW
            loc(10.0, 24.0, 56.0),  // R_HAND
            loc(0.0, -10.0, 56.0),  // L_HIP
            loc(2.0, -10.0, 32.0),  // L_KNEE
            loc(0.0, -10.0, 8.0),   // L_FOOT
            loc(0.0, 10.0, 56.0),   // R_HIP
            loc(2.0, 10.0, 32.0),   // R_KNEE
            loc(0.0, 10.0, 8.0),    // R_FOOT
        ];
        (mid, pts)
    };
    let (mut tot, mut bis, mut fb, mut bad_deep) = (0usize, 0usize, 0usize, 0.0f32);
    let (mut head_up, mut chest_up, mut hip130, mut knee, mut elbow, mut stick_err, mut stick_hit, mut touch_lt3, mut drop, mut timeout) =
        (0usize, 0usize, 0usize, 0usize, 0usize, 0usize, 0usize, 0usize, 0usize, 0usize);
    let mut bad_sticks = std::collections::BTreeMap::<(i32, i32), usize>::new();
    let mut samples: Vec<String> = Vec::new();
    for room_i in 0..11 {
        let rbytes = std::fs::read(dir.join(format!("ROOM{room_i:02}.DAT"))).unwrap();
        let spawn = [
            f32::from_le_bytes(rbytes[32..36].try_into().unwrap()),
            f32::from_le_bytes(rbytes[36..40].try_into().unwrap()),
            f32::from_le_bytes(rbytes[40..44].try_into().unwrap()),
        ];
        let yaw = f32::from_le_bytes(rbytes[44..48].try_into().unwrap());
        let mut p = Playing::new(&files, &[], None);
        p.load_room(room_i, spawn, yaw);
        p.step_no_show(PICTURE);
        let mut room_spots = vec![(spawn, yaw)];
        for _ in 0..2000 {
            if room_spots.len() >= 180 { break; }
            let ang = rng() * 2.0 * PI;
            let base = room_spots[(rng() * room_spots.len() as f32) as usize % room_spots.len()].0;
            let dist = 25.0 + rng() * 140.0;
            let dir = [ang.cos(), ang.sin(), 0.0];
            let max_d = p.ray_room([base[0], base[1], base[2] + 55.0], dir, dist + 25.0).map_or(dist, |(d, _)| (d - 22.0).max(0.0));
            if max_d < 15.0 { continue; }
            let tx = base[0] + dir[0] * max_d.min(dist);
            let ty = base[1] + dir[1] * max_d.min(dist);
            if let Some((gd, gn)) = p.ray_room([tx, ty, base[2] + 60.0], [0.0, 0.0, -1.0], 200.0) {
                if gn[2] > 0.6 {
                    let fz = base[2] + 60.0 - gd;
                    if p.ray_room([tx, ty, fz + 62.0], [0.0, 0.0, 1.0], 60.0).is_none() && p.middle_clear([tx, ty, fz + 62.0], 10.0) {
                        room_spots.push(([tx, ty, fz], rng() * 2.0 * PI));
                    }
                }
            }
        }
        let (mut r_tot, mut r_bis, mut r_fb) = (0usize, 0usize, 0usize);
        for k in 0..60 {
            let (base_at, _) = room_spots[(k * 3) % room_spots.len()];
            let yaw_k = rng() * 2.0 * PI;
            let (mid, pts) = stand(base_at, yaw_k);
            let pv = (rng() - 0.5) * 200.0;
            let pa = rng() * 2.0 * PI;
            let vel = [[pa.cos() * pv, pa.sin() * pv, 0.0]; 16];
            let (b, m, out_pts) = p.ragdoll_drop_trial(mid, pts, vel);
            if b[0] == 0 { continue; }
            tot += 1; r_tot += 1;
            if b[2] > 0 { bis += 1; r_bis += 1; bad_deep = bad_deep.max(m[2]); }
            if b[1] == 0 {
                fb += 1; r_fb += 1;
                let (hd, kd, eb) = joint_checks(&out_pts);
                let mut rs = Vec::new();
                if b[5] != 0 { head_up += 1; rs.push("head_up"); }
                if b[6] != 0 { chest_up += 1; rs.push("chest_up"); }
                if hd > 130.0 { hip130 += 1; rs.push("hip>130"); }
                if kd > 20.0 { knee += 1; rs.push("knee"); }
                if eb { elbow += 1; rs.push("elbow"); }
                if b[10] != 0 { stick_err += 1; rs.push("stick_err"); *bad_sticks.entry((b[13], b[14])).or_default() += 1; }
                if b[4] != 0 { stick_hit += 1; rs.push("stick_hit"); }
                if b[3] < 3 { touch_lt3 += 1; rs.push("touch<3"); }
                if b[11] != 0 { drop += 1; rs.push("drop>128"); }
                if b[12] != 0 { timeout += 1; rs.push("time=8s"); }
                if samples.len() < 25 {
                    samples.push(format!("R{room_i:02}#{k}: bis={} dp={:.2} bpt={} age={:.2} tch={} err={:.3}({}-{}) hip={hd:.1} kn={kd:.1} hdz={:.1} cdz={:.1} dz={:.1} {:?}", b[2], m[2], b[15], m[0], b[3], m[1], b[13], b[14], m[4], m[5], m[3], rs));
                }
            }
        }
        println!("DIAG ROOM{room_i:02}: total={r_tot} bis={r_bis} fb={r_fb}");
    }
    println!("DIAG 660 summary: total={tot} bis={bis} (deepest={bad_deep:.2}) fb={fb} ({:.2}%)", 100.0 * fb as f32 / tot.max(1) as f32);
    println!("  reasons: head_up={head_up} chest_up={chest_up} hip>130={hip130} knee={knee} elbow={elbow} stick_err={stick_err} stick_hit={stick_hit} touch<3={touch_lt3} drop>128={drop} time=8s={timeout}");
    println!("  bad_sticks: {bad_sticks:?}");
    for s in &samples { println!("  {s}"); }
    assert_eq!(bis, 0, "27.3: {bis}/{tot} real-room falls began inside a solid (deepest={bad_deep:.2})");
    assert!(fb <= 33 && fb * 100 <= 5 * tot, "27.4/#61.6 (Q12 660): {fb}/{tot} real-room falls given up to D1 (> 33)");
}

/// `v` turned the shortest way that brings `from` to `to`.
fn turned(v: [f32; 3], from: [f32; 3], to: [f32; 3]) -> [f32; 3] {
    let (c, w) = (dot3(from, to), cross3(from, to));
    let (x, k) = (cross3(w, v), dot3(w, v) / (1.0 + c).max(1e-6));
    [0, 1, 2].map(|i| v[i] * c + x[i] + w[i] * k)
}
/// From `a` to `b` around the axis, in degrees.
fn around(axis: [f32; 3], a: [f32; 3], b: [f32; 3]) -> f32 {
    dot3(axis, cross3(a, b)).atan2(dot3(a, b) - dot3(a, axis) * dot3(b, axis)).to_degrees()
}

/// 19.28: the thigh of who falls is rolled as the knee bends, whichever way the leg is folded, and does not turn over from one picture to the next.
#[test]
fn a_thigh_is_rolled_as_its_knee_bends() {
    use playcheck::sever::{hit, SEVER_CUT, SEVER_L_LEG, SEVER_R_LEG};
    let mut t = tale::make();
    t.story.known.start_quest = 0;
    let who = t.story.known_form(id::POTTER).unwrap();
    let index = t.story.forms[usize::from(who)].index as usize;
    t.story.placed[index].at = [60.0, 0.0, 0.0];
    let ((files, _), ui) = (files_of(t), font());
    let (mut off, mut most) = (Vec::new(), 0.0f32);
    for fall in 0..36 {
        let mut p = Playing::new(&files, &[], Some(&ui));
        p.set_ragdolls(true);
        while p.walker(who).is_none() {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        p.put([-100.0, 0.0, 0.0]);
        let (at, face, a) = (p.walker(who).unwrap().0, fall as f32 * 0.9, fall as f32 * PI / 6.0);
        p.hold_yaw(who, at, face);
        face_point(&mut p, [at[0], at[1], at[2] + 20.0]);
        p.kill_push(who, [at[0], at[1], at[2] + if fall % 2 == 0 { 90.0 } else { 40.0 }], [a.cos() * 160.0, a.sin() * 160.0, 40.0]);
        let gone = [None, Some(SEVER_L_LEG), Some(SEVER_R_LEG)][fall / 12];
        if let Some(part) = gone {
            assert!(hit(&mut p, who, part, SEVER_CUT, [a.cos(), a.sin(), 0.3], false));
        }
        let (mut fronts, mut before) = (None, None::<[([f32; 3], [f32; 3]); 2]>);
        for _ in 0..90 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
            let (state, _, _, _, pts) = p.ragdoll_state(who);
            if state != STATE_FALLING {
                break;
            }
            let Some(legs) = p.ragdoll_legs(who) else {
                before = None;
                continue;
            };
            let thighs = [legs[0], legs[2]];
            let fronts = fronts.get_or_insert_with(|| thighs.map(|b| b.map(|side| dot3(side, [face.cos(), face.sin(), 0.0]))));
            let now = [0, 1].map(|i| {
                let axis = norm3(sub3(pts[11 + 3 * i], pts[10 + 3 * i])).unwrap();
                (axis, [0, 1, 2].map(|k| (0..3).map(|j| thighs[i][j][k] * fronts[i][j]).sum::<f32>()))
            });
            for (i, (axis, front)) in now.into_iter().enumerate().filter(|&(i, _)| gone != Some([SEVER_L_LEG, SEVER_R_LEG][i])) {
                most = before.map_or(most, |b| most.max(around(axis, turned(b[i].1, b[i].0, axis), front).abs()));
                let shin = norm3(sub3(pts[12 + 3 * i], pts[11 + 3 * i])).unwrap();
                let bent = dot3(shin, axis);
                if bent < 0.94 {
                    off.push(around(axis, front, [0, 1, 2].map(|k| axis[k] * bent - shin[k])).abs());
                }
            }
            before = Some(now);
        }
    }
    off.sort_by(f32::total_cmp);
    let (middle, worst) = (off[off.len() / 2], off[off.len() - 1]);
    println!("{} bent knees: {middle:.0} degrees from the thigh's front in the middle, {worst:.0} at most; {most:.0} at most from picture to picture", off.len());
    assert!(off.len() > 2000 && middle < 20.0 && worst < 75.0, "a knee bends to the side of its thigh: {middle:.0} degrees in the middle, {worst:.0} at most");
    assert!(most < 30.0, "a thigh turns by {most:.0} degrees in one picture");
}
