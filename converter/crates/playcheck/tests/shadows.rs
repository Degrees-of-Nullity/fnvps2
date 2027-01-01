//! End-to-end soft ground shadow emission, height/state hiding, switch, and digest neutrality (docs/invariants.md, 31.1-31.3).

use kilnlight::tale;
use playcheck::playing::{errands, Files, Input, Playing};
use playcheck::Aligned;

const PICTURE: f32 = 1.0 / 29.97;

fn files() -> (Files, Aligned) {
    let t = tale::make();
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    (
        Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap(),
        Aligned::new(&roomtool::style::ours().write().unwrap()),
    )
}

/// 31.1-31.3: grounded visible actors cast bounded shadows; switch, height > 200 u, bed (`sits == 2`),
/// torso-burst (`gone_mask & 1`), and bare mirror hide shadows; exact `play_digest` is unchanged.
#[test]
fn people_shadows_follow_ground_switch_and_digest() {
    let (f, font) = files();
    let list = errands(tale::ERRANDS);
    let mut on = Playing::new(&f, &list, Some(&font));
    let mut off = Playing::new(&f, &list, Some(&font));
    off.set_shadows(false);

    let mut saw_shadow = false;
    for step in 0..30 * 40 {
        let sa = on.step(None, PICTURE).unwrap();
        let sb = off.step(None, PICTURE).unwrap();
        assert_eq!(on.digest(), off.digest(), "shadow switch must never alter play_digest (step {step})");
        assert_eq!(off.shadows().0, 0, "shadows_off must emit zero shadows");
        let (count, list_on) = on.shadows();
        assert!(count <= sa.actors, "at most one shadow per drawn actor");
        for &(_at, radius, normal, alpha) in &list_on {
            assert!((12.0..=36.0).contains(&radius), "bounded radius {radius}");
            assert!(normal[2] >= 0.35, "ground normal z {}", normal[2]);
            assert!((4..=52).contains(&alpha), "bounded alpha {alpha}");
        }
        if !saw_shadow && count > 0 {
            saw_shadow = true;
            // Verify normal grounded probe emits 1 shadow, while >200 u drop, bed, burst, and bare emit 0.
            let (n0, _z0, r0, a0) = on.probe_shadow_first(0.0, -1, 0, false);
            assert!(n0 == 1 && (12.0..=36.0).contains(&r0) && a0 >= 4, "grounded actor probe ({n0}, {r0}, {a0})");
            assert_eq!(on.probe_shadow_first(250.0, -1, 0, false).0, 0, "drop > 200 u must hide shadow");
            assert_eq!(on.probe_shadow_first(0.0, 2, 0, false).0, 0, "actor in bed (sits == 2) must hide shadow");
            assert_eq!(on.probe_shadow_first(0.0, -1, 1, false).0, 0, "torso-burst (gone_mask & 1) must hide shadow");
            assert_eq!(on.probe_shadow_first(0.0, -1, 0, true).0, 0, "bare mirror must hide shadow");
        }
        if sa.errand as usize == tale::ERRANDS.len() && sb.errand as usize == tale::ERRANDS.len() {
            break;
        }
    }
    assert!(saw_shadow, "expected at least one grounded actor shadow during Kilnlight opening");
    // Idle frame with shadows off stays at zero.
    let mut idle = Playing::new(&f, &[], Some(&font));
    idle.set_shadows(false);
    idle.step(Some(&Input::default()), PICTURE).unwrap();
    assert_eq!(idle.shadows().0, 0);
}
