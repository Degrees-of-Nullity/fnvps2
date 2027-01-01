//! Isolated test binary for law 19.34 (#195.1) so toggling global `RAGDOLL_STRENGTH_ON`
//! never races with parallel tests inside `tests/ragdoll.rs`.
use kilnlight::tale;
use playcheck::playing::{Files, Playing};
use story::small::id;

const PICTURE: f32 = 1.0 / 30.0;
const STATE_FALLING: i32 = 1;
const STATE_REST: i32 = 2;

fn files_of(t: tale::Tale) -> Files {
    let story_bytes = t.story.bytes();
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    Files::new(&story_bytes, &rooms, &casts, &t.looks).unwrap()
}

/// Law 19.34 (#195.1, #219.1): B4 strength decay defaults ON, keeps digest/story bytes bit-identical,
/// slows initial chest drop into 0.6-0.9 s range, and settles cleanly to REST.
#[test]
fn b3_strength_keeps_digests_and_settles_cleanly() {
    assert!(Playing::ragdoll_strength(None), "19.34: RAGDOLL_STRENGTH_ON must default ON (#219.1)");

    let run = |strength: bool| -> (u32, Vec<u8>, i32, Option<usize>, usize) {
        let mut t = tale::make();
        t.story.known.start_quest = 0;
        let potter = t.story.known_form(id::POTTER).unwrap();
        let pidx = t.story.forms[usize::from(potter)].index as usize;
        t.story.placed[pidx].at = [60.0, 0.0, 0.0];
        let files = files_of(t);
        let _ = Playing::ragdoll_strength(Some(strength));
        let mut p = Playing::new(&files, &[], None);
        while p.walker(potter).is_none() {
            p.step_no_show(PICTURE);
        }
        p.kill_push(potter, [60.0, 0.0, 90.0], [120.0, 0.0, 0.0]);
        p.step_no_show(PICTURE);
        let mut drop_frame = None;
        let mut rest_frame = 0usize;
        for f in 1..=290 {
            p.step_no_show(PICTURE);
            let (st, _, _, _, pts) = p.ragdoll_state(potter);
            if drop_frame.is_none() && pts[2][2] < 40.0 {
                drop_frame = Some(f);
            }
            if rest_frame == 0 && st != STATE_FALLING {
                rest_frame = f;
            }
        }
        (p.digest(), p.story_state().to_vec(), p.ragdoll_state(potter).0, drop_frame, rest_frame)
    };

    let (da, sa, sta, drop_a, rest_a) = run(false);
    let (db, sb, stb, drop_b, rest_b) = run(true);
    let _ = Playing::ragdoll_strength(Some(true));
    assert_eq!(da, db, "19.34: digest must match with RAGDOLL_STRENGTH_ON OFF vs ON");
    assert_eq!(sa, sb, "19.34: story::State bytes must match OFF vs ON");
    assert_eq!((sta, stb), (STATE_REST, STATE_REST), "both A and B3 settle to REST");
    let (ta, tb) = (drop_a.unwrap() as f32 * PICTURE, drop_b.unwrap() as f32 * PICTURE);
    println!("19.34 playcheck: A chest<40={ta:.2}s rest={rest_a}f | B3 chest<40={tb:.2}s rest={rest_b}f");
    assert!(tb > ta, "B3 must hold posture longer than A ({tb:.2}s vs {ta:.2}s)");
    assert!((0.55..=0.95).contains(&tb), "B3 chest<40 should be ~0.6-0.9 s, got {tb:.2}s");
}
