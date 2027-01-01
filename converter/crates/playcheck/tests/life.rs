//! What must hold for people who look alive (docs/invariants.md, 19.7 to 19.12), in Kilnlight.

use actor::gesture::{self, Gesture};
use kilnlight::tale;
use playcheck::playing::{blink, errands, Files, Input, Playing};
use playcheck::Aligned;
use story::small::id;

const PICTURE: f32 = 1.0 / 29.97;

struct Set {
    files: Files,
    story: story::Story,
    font: Aligned,
}
fn set() -> Set {
    with_clips(false)
}
fn with_clips(clips: bool) -> Set {
    let mut t = tale::make();
    if clips {
        // Two seconds for each response; none has a recording of its own.
        let story = &mut t.story;
        story.voiced = (0..story.responses.len()).map(|i| story::Voiced { voice: 0, zero: 0, clip: i as u32, seconds: 2.0 }).collect();
        story.responses.iter_mut().enumerate().for_each(|(i, r)| (r.first_voice, r.voices) = (i as u16, 1));
    }
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    Set { files: Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap(), story: t.story, font: Aligned::new(&roomtool::style::ours().write().unwrap()) }
}

fn random(seed: &mut u64) -> f32 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    (*seed >> 40) as f32 / 16777216.0
}

/// 19.7: nobody's face or head changes what happens. One game is never shown and never heard; in the other everybody is seen, and the
/// line is as loud as chance has it.
#[test]
fn the_story_does_not_depend_on_what_faces_do() {
    let set = set();
    let list = errands(tale::ERRANDS);
    let (mut quiet, mut lively) = (Playing::new(&set.files, &list, None), Playing::new(&set.files, &list, Some(&set.font)));
    let mut seed = 4;
    let (mut moved, mut pictures) = (0, 0);
    let ansa = set.story.known_form(id::POTTER).unwrap();
    loop {
        lively.mouth(random(&mut seed));
        let (a, b) = (quiet.step(None, PICTURE).unwrap(), lively.step(None, PICTURE).unwrap());
        assert_eq!((a.feet, a.yaw, a.pitch, a.room, a.place, a.errand, a.page, a.aim), (b.feet, b.yaw, b.pitch, b.room, b.place, b.errand, b.page, b.aim), "picture {pictures}");
        if pictures % 50 == 0 {
            assert_eq!(quiet.whole_state(), lively.whole_state());
            assert_eq!(quiet.walker(ansa), lively.walker(ansa));
            assert_eq!(quiet.points(ansa), lively.points(ansa), "what shots meet");
        }
        moved += i32::from(lively.life(ansa).is_some_and(|l| l[2].abs() > 0.05));
        pictures += 1;
        assert!(a.failed == 0 && pictures < 40_000);
        if a.errand as usize == list.len() / 12 {
            break;
        }
    }
    assert_eq!(quiet.digest(), lively.digest());
    println!("{pictures} pictures, a head was turned in {moved}");
    assert!(moved > 100);
}

/// 19.8: the head of somebody follows who walks around them, and goes back when they leave.
#[test]
fn people_look_at_who_comes_near() {
    let set = set();
    let mut p = Playing::new(&set.files, &[], Some(&set.font));
    let ansa = set.story.known_form(id::POTTER).unwrap();
    let rest = Input::default();
    for _ in 0..200 {
        p.step(Some(&rest), PICTURE).unwrap();
    }
    let (feet, yaw, _) = p.walker(ansa).expect("she is here");
    let (mut seen, mut before) = (0, None);
    for i in 0..1200 {
        // Around her once, 110 units away; the player looks at her, or she would not be drawn.
        let a = i as f32 / 1200.0 * std::f32::consts::TAU;
        p.put([feet[0] + 110.0 * a.cos(), feet[1] + 110.0 * a.sin(), feet[2]]);
        let me = p.state();
        let to = (feet[1] - me.feet[1]).atan2(feet[0] - me.feet[0]) - me.yaw;
        p.step(Some(&Input { look: [-(to.sin().atan2(to.cos()) * 2.0).clamp(-1.0, 1.0), 0.0], ..Default::default() }), PICTURE).unwrap();
        let Some([open, _, turn, ..]) = p.life(ansa) else { before = None; continue };
        assert!(open == 0.0, "she says nothing");
        assert!(before.is_none_or(|b: f32| (turn - b).abs() < 0.16), "a jump from {before:?} to {turn} in picture {i}");
        before = Some(turn);
        let side = (a - yaw).sin().atan2((a - yaw).cos());
        // On top of the animation, which has her head a little to one side itself; the limit is that of both (converter/crates/actor/tests/life.rs).
        assert!(turn.abs() <= 66f32.to_radians(), "{turn} in picture {i}");
        if (0.4..1.4).contains(&side.abs()) && turn * side > 0.0 && turn.abs() > 0.3 {
            seen += 1;
        }
    }
    println!("in {seen} pictures of 1200 she looks to the side the player is on");
    assert!(seen > 200);
}

/// 19.9: the pause between two times that somebody's eyes close is 1.5 to 5 seconds, each takes a fifth of a second, and a crowd does
/// not do it at once.
#[test]
fn eyes_close_now_and_then_and_not_all_together() {
    let (mut least, mut most, mut together, mut nobody) = (u32::MAX, 0, 0, 0);
    for start in [0, 7_000_000, u32::MAX - 600_000] {
        let (mut last, mut open) = ([None; 24], 0);
        for t in (0..300_000).step_by(10) {
            let mut shut = 0;
            for (who, last) in last.iter_mut().enumerate() {
                let (now, before) = (blink(start + t, who as u32 * 7 + 40), if t == 0 { 1.0 } else { blink(start + t - 10, who as u32 * 7 + 40) });
                assert!((0.0..=1.0).contains(&now));
                shut += i32::from(now > 0.5);
                if now > 0.0 && before == 0.0 {
                    if let Some(l) = last.replace(t) {
                        (least, most) = (least.min(t - l), most.max(t - l));
                    }
                }
            }
            open = if shut > 0 { 0 } else { open + 10 };
            (together, nobody) = (together.max(shut), nobody.max(open));
        }
    }
    println!("{least} to {most} ms apart, at most {together} of 24 at once, nobody for {nobody} ms at most");
    assert!(least >= 1490 && most <= 5010 && together <= 8 && nobody < 1300);
    assert!((0..5000).any(|t| blink(t, 3) == 1.0), "shut all the way");
}

/// 19.11: a movement of the hands begins and ends without a jump, only who speaks makes one, it turns nothing below the hips, and no bone
/// changes its place.
#[test]
fn hands_move_with_the_line_and_never_jump() {
    let (seated, standing) = (movements(3), movements(6));
    assert!(seated.len() > 2, "the row goes on when what the line names is not for how she is: {seated:?}");
    assert!(standing.contains(&6), "what the line names comes");
}
/// Which there were when every line names that one.
fn movements(named: u8) -> std::collections::BTreeSet<u8> {
    let mut r = 11;
    let mut turn = |most: f32| {
        let v = [0; 3].map(|_| (random(&mut r) - 0.5) * most);
        [v[0], v[1], v[2], (1.0 - v.iter().map(|v| v * v).sum::<f32>()).sqrt()]
    };
    // Slow turns between poses that are far from where the arms hang.
    let acts: Vec<Gesture> = (0..6).map(|i| {
        let (a, b): ([[f32; 4]; 14], [[f32; 4]; 14]) = (std::array::from_fn(|_| turn(0.7)), std::array::from_fn(|_| turn(0.7)));
        let steps = 12 + i * 4;
        let poses = (0..=steps).map(|k| std::array::from_fn(|n| between(a[n], b[n], k as f32 / steps as f32))).collect();
        Gesture { seconds: steps as f32 / 8.0, loops: i == 4, sits: i == 2, poses }
    }).collect();
    // The third is for who sits; it and the sixth are only had by name.
    let rows = [std::array::from_fn(|i| [1, 2, 4, 1, 2, 4, 1, 5][i % 8]); 21];
    let mut set = with_clips(true);
    set.files = set.files.with_acts(&gesture::write(&acts, &rows, &[[named, 0]; 40])).unwrap();
    let list = errands(tale::ERRANDS);
    let mut p = Playing::new(&set.files, &list, Some(&set.font));
    let potter = set.story.known_form(id::POTTER).unwrap();
    let (mut before, mut last, mut acted, mut most, mut kinds) = (vec![], [0.0; 6], 0, 0.0f32, std::collections::BTreeSet::new());
    let mut spoke = false;
    for i in 0..12_000 {
        p.mouth(if i % 80 < 60 { 0.5 } else { 0.0 });
        if p.step(None, PICTURE).unwrap().errand as usize == list.len() / 12 {
            break;
        }
        let Some(life) = p.life(potter) else { before.clear(); continue };
        let shown = p.shown(potter);
        kinds.insert(life[4] as u8);
        // She sits down now and then, so who she is with the third is asked when it begins.
        if life[4] != last[4] && life[4] > 0.0 {
            let sits = p.walker(potter).unwrap().2 == 1;
            assert!(sits || life[4] != 3.0, "what is for who sits, and she stands, in picture {i}");
            assert!(!sits || life[4] != 6.0, "what is for who stands, and she sits, in picture {i}");
        }
        spoke |= life[0] > 0.0;
        assert!(spoke || life[4] == 0.0, "a movement before she says anything, in picture {i}");
        if !before.is_empty() {
            assert!((life[5] - last[5]).abs() < 0.2, "an act comes or goes at once: {} after {}", life[5], last[5]);
        }
        if life[5] > 0.0 && last[5] > 0.0 && before.len() == shown.len() {
            for (n, (a, b)) in before.iter().zip(&shown).enumerate() {
                let (a, b): (&[f32; 8], &[f32; 8]) = (a, b);
                let far = 2.0 * (0..4).map(|k| a[k] * b[k]).sum::<f32>().abs().min(1.0).acos();
                most = most.max(far);
                assert!(far < 0.3, "bone {n} turns by {far} in picture {i}, act {} after {}, weight {} after {}", life[4], last[4], life[5], last[5]);
            }
            acted += 1;
        }
        if life[5] == 1.0 && life[0] > 0.0 {
            assert!(shown.iter().skip(1).all(|b| b[4..7].iter().all(|v| v.abs() < 60.0)));
        }
        (before, last) = (shown, life);
    }
    println!("{acted} pictures with a movement, {kinds:?}; the fastest turn is {most} in one picture");
    assert!(acted > 150 && kinds.len() > 1);
    kinds
}
fn between(a: [f32; 4], b: [f32; 4], k: f32) -> [f32; 4] {
    let s = if (0..4).map(|i| a[i] * b[i]).sum::<f32>() < 0.0 { -k } else { k };
    let q: [f32; 4] = std::array::from_fn(|i| a[i] * (1.0 - k) + b[i] * s);
    let l = q.iter().map(|v| v * v).sum::<f32>().sqrt() * if q[3] < 0.0 { -1.0 } else { 1.0 };
    q.map(|v| v / l)
}

/// 19.12
#[test]
fn a_damaged_file_of_acts_is_refused() {
    let act = || Gesture { seconds: 1.0, loops: false, sits: false, poses: vec![[[0.1, 0.0, 0.0, 0.995]; 14]; 9] };
    let good = gesture::write(&[act(), act()], &[[1; 32]; 21], &[[2, 0], [0, 6]]);
    let table = 32 + 21 * 32;
    let with = |change: &dyn Fn(&mut Vec<u8>)| { let mut d = good.clone(); change(&mut d); set().files.with_acts(&d).err().unwrap_or_default() };
    assert_eq!(with(&|_| ()), "");
    assert_eq!(with(&|d| d[0] = 0), "acts: not a file of acts");
    assert_eq!(with(&|d| d[4] = 2), "acts: unknown version");
    assert_eq!(with(&|d| d[16] = 13), "acts: other bones than ours, or too many");
    assert_eq!(with(&|d| d[8] = 3), "acts: table out of range");
    assert_eq!(with(&|d| d[12] = 200), "acts: table out of range");
    assert_eq!(with(&|d| d[40] = 3), "acts: an act that is not there");
    assert_eq!(with(&|d| d[table + 16] = 200), "acts: bad act");
    assert_eq!(with(&|d| d[table + 4..table + 6].fill(0)), "acts: bad act");
    assert_eq!(with(&|d| d[table + 8..table + 12].fill(0)), "acts: bad act");
    assert_eq!(with(&|d| d[table + 32..table + 36].copy_from_slice(&[0, 127, 0, 127])), "acts: bad turn");
    assert_eq!(with(&|d| d[table + 20] = 60), "acts: bad act");
    let lines = u32::from_le_bytes(good[24..28].try_into().unwrap()) as usize;
    assert_eq!(good[lines..lines + 4], [2, 0, 0, 6]);
    assert_eq!(with(&|d| d[lines + 3] = 7), "acts: an act that is not there");
    assert_eq!(with(&|d| d[lines] = 3), "acts: an act that is not there");
    assert!(with(&|d| d.truncate(table + 100)) != "");
    assert_eq!(with(&|d| d.truncate(table - 4)), "acts: not a file of acts");
    assert_eq!(with(&|d| d[8..10].fill(255)), "acts: other bones than ours, or too many");
    for to in [20, lines as u32 + 1, good.len() as u32 + 2] { assert_eq!(with(&|d| d[24..28].copy_from_slice(&to.to_le_bytes())), "acts: table out of range") }
    for rate in [0.1f32, 100.0, f32::NAN] { assert_eq!(with(&|d| d[table + 8..table + 12].copy_from_slice(&rate.to_le_bytes())), "acts: bad act") }
}

/// 19.10: only who speaks opens the mouth, as far as the line is loud, and it is shut when the line is over, however loud it is then.
#[test]
fn only_who_speaks_opens_the_mouth() {
    let set = set();
    let list = errands(tale::ERRANDS);
    let mut p = Playing::new(&set.files, &list, Some(&set.font));
    let ansa = set.story.known_form(id::POTTER).unwrap();
    // Open; shut because it is not loud; shut although it is, before she ever spoke and after.
    let (mut spoke, mut soft, mut before, mut after) = (0, 0, 0, 0);
    for i in 0..6000 {
        let loud = if i % 90 < 60 { 0.7 } else { 0.0 };
        p.mouth(loud);
        if p.step(None, PICTURE).unwrap().errand as usize == list.len() / 12 {
            break;
        }
        let Some([open, ..]) = p.life(ansa) else { continue };
        assert!(open == 0.0 || open == loud);
        *(if open > 0.0 { &mut spoke } else if loud == 0.0 { &mut soft } else if spoke == 0 { &mut before } else { &mut after }) += 1;
    }
    println!("open in {spoke} pictures, shut in {soft} soft ones, in {before} loud ones before she spoke and in {after} later");
    assert!(spoke > 50 && soft > 50 && before + after > 50 && after > 10);
}
