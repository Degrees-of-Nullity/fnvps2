//! Time stands still for flying items while a talk page is open (laws 16.2, 21.13).

use kilnlight::tale;
use playcheck::menus::Page;
use playcheck::playing::{Files, Input, Playing};
use story::small::id;
use story::Form;

const PICTURE: f32 = 1.0 / 30.0;

fn set() -> (Files, story::Story) {
    let t = tale::make();
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    (Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap(), t.story)
}

/// 16.2 / 21.13: while a talk is open, what flies does not move or go off.
#[test]
fn what_flies_stands_still_while_talking() {
    let (files, story) = set();
    let bomb: Form = story.known_form(kilnlight::rats::more::BOMB).unwrap();
    let me: Form = story.known_form(id::ME).unwrap();
    let potter: Form = story.known_form(id::POTTER).unwrap();
    let mut p = Playing::new(&files, &[], None);
    for _ in 0..150 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    p.use_thing(potter);
    let mut n = 0;
    while p.state().page != Page::Talk as i32 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
        n += 1;
        assert!(n < 200, "never reached the talk page: {:?}", p.state());
    }
    let feet = p.state().feet;
    assert!(p.throw(bomb, me, [feet[0], feet[1], feet[2] + 100.0], [0.0, 0.0, 1.0], 100.0), "the bomb is thrown");
    let first = p.flying();
    assert_eq!(first.len(), 1, "{first:?}");
    for _ in 0..5 {
        let s = p.step(Some(&Input::default()), PICTURE).unwrap();
        assert_eq!(s.page, Page::Talk as i32, "talk page stays up");
    }
    let now = p.flying();
    assert_eq!(now, first, "what flies moved while time stood still in a talk");
}
