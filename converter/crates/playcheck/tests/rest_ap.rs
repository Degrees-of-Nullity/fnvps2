//! Resting restores all spent action points, even past the current maximum (law 28.7).

use kilnlight::tale;
use playcheck::playing::{Files, Input, Playing, State};

const PICTURE: f32 = 1.0 / 29.97;
const ACTION_POINTS: i32 = 12;
const REST: i32 = 20;

fn set() -> Files {
    let t = tale::make();
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    Files::new(&kilnlight::aim::table().behind(t.story.bytes()), &rooms, &casts, &t.looks).unwrap()
}

fn press(p: &mut Playing, button: u16) -> State {
    p.step(Some(&Input { held: button, pressed: button, ..Default::default() }), PICTURE).unwrap();
    p.step(Some(&Input::default()), PICTURE).unwrap()
}

/// 28.7: one hour of rest gives back all action points that were spent.
#[test]
fn a_rest_restores_all_spent_action_points() {
    let files = set();
    let mut p = Playing::new(&files, &[], None);
    for _ in 0..120 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    assert_eq!(p.state().page, 0);
    assert_eq!(press(&mut p, playcheck::playing::DOWN).page, REST, "rest page: refused {}", p.note_told());
    for _ in 0..20 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    let all = p.value(ACTION_POINTS);
    assert!(all > 10.0, "action points: {all}");
    p.spend(all + 50.0);
    assert_eq!(p.value(ACTION_POINTS), 0.0, "all points spent and more");
    press(&mut p, playcheck::playing::CROSS);
    let mut n = 0;
    loop {
        let s = p.step(Some(&Input::default()), PICTURE).unwrap();
        if s.page != REST {
            break;
        }
        n += 1;
        assert!(n < 30 * 14, "rest does not end: {:?}", p.rest());
    }
    assert!(
        (p.value(ACTION_POINTS) - all).abs() < 0.01,
        "rest must give back all {all} points, got {}, note {}, rest {:?}",
        p.value(ACTION_POINTS),
        p.note_told(),
        p.rest()
    );
}

/// 12.11, 28.5: while hours go by on the rest page nothing is saved.
#[test]
fn nothing_is_saved_while_the_hours_go_by() {
    let files = set();
    let mut p = Playing::new(&files, &[], None);
    for _ in 0..120 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    assert_eq!(press(&mut p, playcheck::playing::DOWN).page, REST, "rest page: refused {}", p.note_told());
    for _ in 0..15 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    let before = p.rest();
    press(&mut p, playcheck::playing::CROSS);
    assert_eq!(p.state().page, REST, "the hours are going by: {:?}", p.rest());
    assert!(p.save(0x1234_5678).is_none(), "nothing is saved while hours go by on the rest page: {:?}", p.rest());
    let mut n = 0;
    while p.state().page == REST {
        p.step(Some(&Input::default()), PICTURE).unwrap();
        n += 1;
        assert!(n < 30 * 4, "the hour did not end: {:?}", p.rest());
    }
    let after = p.rest();
    assert!((after.days - before.days) * 24.0 + after.hour - before.hour > 0.5, "an hour went by: {before:?} -> {after:?}");
    assert!(p.save(0x1234_5678).is_some(), "after the rest a calm save is possible");
}
