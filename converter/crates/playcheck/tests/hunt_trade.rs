//! Trade page while something is in flight (law 16.2: time stands still there).

use kilnlight::tale;
use playcheck::menus::Page;
use playcheck::playing::{errands, Files, Input, Playing};
use story::small::id;
use story::Form;

const PICTURE: f32 = 1.0 / 30.0;

fn set() -> (Files, story::Story) {
    let t = tale::make();
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    (Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap(), t.story)
}

/// 16.2: while the trade page is open, time stands still: what flies does not move or go off.
#[test]
fn what_flies_stands_still_while_trading() {
    let (files, story) = set();
    let bomb: Form = story.known_form(kilnlight::rats::more::BOMB).unwrap();
    let me: Form = story.known_form(id::ME).unwrap();
    let list = errands(tale::ERRANDS);
    let mut p = Playing::new(&files, &list, None);
    let mut n = 0;
    while p.state().page != Page::Trade as i32 {
        p.step(None, PICTURE).unwrap();
        n += 1;
        assert!(n < 20_000, "never reached the trade page: {:?}", p.state());
    }
    let feet = p.state().feet;
    assert!(p.throw(bomb, me, [feet[0], feet[1], feet[2] + 100.0], [0.0, 0.0, 1.0], 100.0), "the bomb is thrown");
    let first = p.flying();
    assert_eq!(first.len(), 1, "{first:?}");
    for _ in 0..5 {
        let s = p.step(Some(&Input::default()), PICTURE).unwrap();
        assert_eq!(s.page, Page::Trade as i32, "trade page stays up");
    }
    let now = p.flying();
    assert_eq!(now, first, "what flies moved while time stood still");
}
