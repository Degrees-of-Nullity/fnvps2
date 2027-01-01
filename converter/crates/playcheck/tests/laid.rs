//! What the player puts down, in the running game (docs/invariants.md, chapter 27): out of the bag, on the ground, in the picture and back, in the rooms and the yard of Kilnlight.

use kilnlight::rats::more::{BREAD, PEG_GUN};
use kilnlight::rats::{PEG_GUN_PART, SACK_PART};
use kilnlight::{aim, tale};
use playcheck::playing::{errands, Files, Input, Playing, State, CIRCLE, CROSS, DOWN, L1, R1, SELECT, SQUARE, TRIANGLE};
use story::small::id;
use playcheck::Aligned;
use story::Form;

const PICTURE: f32 = 1.0 / 30.0;

struct Set {
    files: Files,
    story: story::Story,
    font: Aligned,
}
fn set() -> Set {
    let t = tale::make();
    let bytes = aim::table().behind(t.story.bytes());
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    Set { files: Files::new(&bytes, &rooms, &casts, &t.looks).unwrap(), story: t.story, font: Aligned::new(&roomtool::style::ours().write().unwrap()) }
}
impl Set {
    fn f(&self, id: u32) -> Form {
        self.story.known_form(id).unwrap()
    }
    /// In the yard, calm.
    fn yard(&self) -> Playing<'_> {
        let mut p = Playing::new(&self.files, &errands(tale::ERRANDS), Some(&self.font));
        while p.step(None, PICTURE).unwrap().errand < tale::OUT as i32 {}
        while press(&mut p, 0).room == 0 {}
        for _ in 0..60 {
            press(&mut p, 0);
        }
        p
    }
}
fn press(p: &mut Playing, pressed: u16) -> State {
    p.step(Some(&Input { pressed, held: pressed, ..Default::default() }), PICTURE).unwrap()
}
fn tap(p: &mut Playing, button: u16) {
    press(p, button);
    for _ in 0..6 {
        press(p, 0);
    }
}
/// Up or down with the look, all the way.
fn look(p: &mut Playing, up: f32) {
    for _ in 0..60 {
        p.step(Some(&Input { look: [0.0, up], ..Default::default() }), PICTURE).unwrap();
    }
}
/// Out of the bag, through the pages: the row of this thing is looked for by trying.
fn puts_down(set: &Set, p: &mut Playing, item: Form, all: bool) {
    let me = set.f(id::ME);
    let had = p.count(me, item);
    for row in 0..30 {
        tap(p, SELECT);
        tap(p, R1);
        for _ in 0..row {
            tap(p, DOWN);
        }
        let before: Vec<i32> = (1..200).map(|f| p.count(me, f)).collect();
        tap(p, SQUARE);
        tap(p, if all { TRIANGLE } else { SQUARE });
        tap(p, L1); // the book opens again where it was shut
        tap(p, CIRCLE);
        let gone: Vec<i32> = (1..200).filter(|&f| p.count(me, f) != before[f as usize - 1]).map(i32::from).collect();
        if gone == [i32::from(item)] {
            assert_eq!(p.count(me, item), if all { 0 } else { had - 1 });
            return;
        }
        // Another one: up again with it.
        if !gone.is_empty() {
            look(p, -1.0);
            tap(p, CROSS);
            assert_eq!((1..200).map(|f| p.count(me, f)).collect::<Vec<_>>(), before, "what was put down comes back");
        }
    }
    panic!("it is not in the bag");
}
fn seen(p: &Playing, part: u16) -> usize {
    p.things().iter().filter(|t| t.0 == i32::from(part)).count()
}

/// 27.6: out of the bag it lies at one's feet, a weapon as itself and everything else as a small bag; under the cross CROSS takes it up again. It is there after a
/// save and after a way into the house and back.
#[test]
fn it_lies_there_until_it_is_taken_up() {
    let set = set();
    let me = set.f(id::ME);
    let mut p = set.yard();
    let (gun, bread) = (set.f(PEG_GUN), set.f(BREAD));
    p.give(bread, 3);
    if p.count(me, gun) == 0 {
        p.give(gun, 1);
    }
    let (guns, breads) = (p.count(me, gun), p.count(me, bread));
    let before = (seen(&p, SACK_PART), seen(&p, PEG_GUN_PART));
    puts_down(&set, &mut p, bread, true);
    puts_down(&set, &mut p, gun, true);
    look(&mut p, -1.0);
    assert_eq!((seen(&p, SACK_PART), seen(&p, PEG_GUN_PART)), (before.0 + 1, before.1 + 1));
    let save = p.save(1).unwrap();
    for _ in 0..2 {
        tap(&mut p, CROSS);
    }
    assert_eq!((p.count(me, bread), p.count(me, gun)), (breads, guns));
    assert_eq!((seen(&p, SACK_PART), seen(&p, PEG_GUN_PART)), before);
    p.take(&save, 1);
    for _ in 0..5 {
        press(&mut p, 0);
    }
    assert_eq!((p.count(me, bread), p.count(me, gun)), (0, 0), "the save knows both");
    look(&mut p, -1.0);
    assert_eq!((seen(&p, SACK_PART), seen(&p, PEG_GUN_PART)), (before.0 + 1, before.1 + 1));
    for _ in 0..2 {
        tap(&mut p, CROSS);
    }
    assert_eq!((p.count(me, bread), p.count(me, gun)), (breads, guns));
}

/// 27.4: with sixteen piles about, one more out of the bag says that the cheapest is gone.
#[test]
fn too_much_on_the_ground_is_said() {
    const TOLD_MUCH: i32 = 23;
    let set = set();
    let mut p = set.yard();
    let me = set.f(id::ME);
    for f in set.story.items.iter().filter(|i| i.sold_as & story::NEEDED == 0).map(|i| i.form) {
        if p.count(me, f) == 0 {
            p.give(f, 1);
        }
    }
    let bag = |p: &Playing| (1..200).filter(|&f| p.count(me, f) > 0).count();
    let (mut row, mut down) = (0, 0);
    while down < 18 {
        assert!(row < 40, "{down} put down");
        tap(&mut p, SELECT);
        tap(&mut p, R1);
        for _ in 0..row {
            tap(&mut p, DOWN);
        }
        let had = bag(&p);
        tap(&mut p, SQUARE);
        tap(&mut p, TRIANGLE);
        tap(&mut p, L1);
        tap(&mut p, CIRCLE);
        if bag(&p) == had {
            row += 1; // nothing that may be put down
            continue;
        }
        down += 1;
        let said = (0..60).any(|_| {
            press(&mut p, 0);
            p.note_told() == TOLD_MUCH
        });
        assert_eq!(said, down > 16, "{down}");
    }
}

/// 27.2 in the running game: nine minutes in the house and it is there, eleven and it is gone. Both ways through the doors of the story.
#[test]
fn it_waits_ten_minutes() {
    let set = set();
    let (me, bread, yard, hall) = (set.f(id::ME), set.f(BREAD), set.f(id::YARD), set.f(id::HALL));
    let mut p = set.yard();
    p.give(bread, 2);
    puts_down(&set, &mut p, bread, true);
    look(&mut p, -1.0);
    let lies = seen(&p, SACK_PART);
    for (minutes, there) in [(9, true), (9, true), (11, false)] {
        assert!(p.go(hall));
        while press(&mut p, 0).room != 0 {}
        assert_eq!(seen(&p, SACK_PART), 0, "not in the house");
        for _ in 0..minutes * 60 * 30 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
        assert!(p.go(yard));
        while press(&mut p, 0).room == 0 {}
        look(&mut p, -1.0);
        assert_eq!(seen(&p, SACK_PART), if there { lies } else { lies - 1 }, "after {minutes} minutes");
    }
    assert_eq!(p.count(me, bread), 0);
}
