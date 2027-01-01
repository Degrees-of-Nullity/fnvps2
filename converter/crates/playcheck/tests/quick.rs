//! What left, right and up bring while one plays (docs/invariants.md, 24.16 to 24.18): the buttons, saving, death. The rules alone and the bag's page
//! are in `menus/quick.rs`.

use kilnlight::rats::more::{BREAD, HANDS, PEG_GUN, POKER};
use kilnlight::tale;
use playcheck::menus::Quick;
use playcheck::playing::{errands, Files, Input, Playing, LEFT, RIGHT, UP};
use story::Form;

const PICTURE: f32 = 1.0 / 29.97;
const STORY: u32 = 0x51A7;
// Told (runtime/play/menu.h).
const NO_PLACES: i32 = 32;
const NO_AID: i32 = 33;
const NONE_LEFT: i32 = 34;
const LAST_ONE: i32 = 35;
const NONE_USABLE: i32 = 36;
const TOO_MANY: i32 = 37;

struct Set {
    files: Files,
    story: story::Story,
}
/// The bread heals 4 in 4 seconds.
fn set() -> Set {
    set_with(&[story::Dose { amount: 1, seconds: 4, value: 16, ..Default::default() }], &|_, _| {})
}
/// What the bread does, and what else is different.
fn set_with(doses: &[story::Dose], more: &dyn Fn(&mut tale::Tale, Form)) -> Set {
    let mut t = tale::make();
    let (bread, first_dose) = (t.story.known_form(BREAD).unwrap(), t.story.doses.len() as u16);
    t.story.doses.extend_from_slice(doses);
    more(&mut t, bread);
    let i = t.story.items.iter_mut().find(|i| i.form == bread).unwrap();
    (i.first_dose, i.doses) = (first_dose, doses.len() as _);
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    Set { files: Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap(), story: t.story }
}
impl Set {
    fn f(&self, id: u32) -> Form {
        self.story.known_form(id).unwrap()
    }
    /// In the room where one can use things, all that is done by the errands before is done, and the hands are free: before that a press is not heard.
    fn begun(&self) -> Playing<'_> {
        let mut p = Playing::new(&self.files, &errands(&[(4, 0, 5)]), None);
        while p.step(None, PICTURE).unwrap().errand < 1 {}
        stand(&mut p, 300);
        assert_eq!(p.notes(), 0, "nothing is said any more");
        p
    }
}
fn stand(p: &mut Playing, pictures: usize) {
    (0..pictures).for_each(|_| _ = p.step(Some(&Input::default()), PICTURE).unwrap());
}
/// A short press, and time for one weapon to go down and another to come up.
fn press(p: &mut Playing, button: u16) {
    p.step(Some(&Input { pressed: button, held: button, ..Default::default() }), PICTURE).unwrap();
    stand(p, 40);
}
fn in_hand(p: &Playing) -> Form {
    p.fight().weapon as Form
}

/// 24.16 with the buttons: only what has a place comes, in the order of the places; nothing chosen: nothing changes, and a sentence says what to do.
#[test]
fn left_and_right_bring_what_was_chosen() {
    let set = set();
    let (gun, poker, hands) = (set.f(PEG_GUN), set.f(POKER), set.f(HANDS));
    let mut p = set.begun();
    for w in [gun, poker, hands] { if p.count(set.files.player(), w) == 0 { p.give(w, 1) } }
    *p.quick() = Quick::default();
    let first = in_hand(&p);
    for b in [RIGHT, LEFT] {
        press(&mut p, b);
        assert_eq!(in_hand(&p), first, "nothing is chosen, so nothing comes");
    }
    assert_eq!(p.note_told(), NO_PLACES);
    *p.quick() = Quick { weapon: [poker, 0, gun, 0, 0], ..Default::default() };
    let mut came = vec![];
    for b in [RIGHT, RIGHT, RIGHT, LEFT, LEFT] {
        press(&mut p, b);
        came.push(in_hand(&p));
    }
    // From a hand without a place back to the last one used, which is the first here.
    let expected = if first == poker { [gun, poker, gun, poker, gun] } else if first == gun { [poker, gun, poker, gun, poker] } else { [poker, gun, poker, gun, poker] };
    assert_eq!(came, expected, "began with {first}");
    // The only one that can be used stays in the hand: a press does not put it away.
    p.quick().weapon = [0, 0, gun, 0, 0];
    press(&mut p, RIGHT);
    press(&mut p, RIGHT);
    assert_eq!(in_hand(&p), gun);
    // Gone from the bag: it is passed over, and its place waits.
    p.quick().weapon = [poker, 0, gun, 0, 0];
    p.give(poker, -p.count(set.files.player(), poker));
    press(&mut p, RIGHT);
    assert_eq!((in_hand(&p), p.quick().weapon), (gun, [poker, 0, gun, 0, 0]));
    p.give(poker, 1);
    press(&mut p, RIGHT);
    assert_eq!(in_hand(&p), poker, "found again");
    // All that was chosen is gone: another sentence than for who never chose.
    p.give(poker, -p.count(set.files.player(), poker));
    p.quick().weapon = [poker, 0, 0, 0, 0];
    stand(&mut p, 300);
    press(&mut p, RIGHT);
    assert_eq!(p.note_told(), NONE_USABLE);
}

/// 24.17: up takes what was chosen, of which one is enough; never another thing, and with none left it says so.
#[test]
fn up_takes_what_was_chosen_and_nothing_else() {
    let set = set();
    let (bread, me) = (set.f(BREAD), set.files.player());
    let mut p = set.begun();
    p.give(bread, 4 - p.count(me, bread));
    p.hurt(15.0);
    *p.quick() = Quick { told: 16, ..Default::default() };
    press(&mut p, UP);
    assert_eq!((p.count(me, bread), p.note_told()), (4, NO_AID), "nothing is chosen: nothing is taken, and it is told");
    p.quick().aid = bread;
    press(&mut p, UP);
    assert_eq!(p.count(me, bread), 3);
    p.give(bread, -3);
    stand(&mut p, 300);
    p.hurt(10.0);
    press(&mut p, UP);
    assert_eq!((p.count(me, bread), p.note_told(), p.quick().aid), (0, NONE_LEFT, bread), "none is left: it says so, and the choice stays");
}

/// What mends limbs only is kept for a limb that is hurt.
#[test]
fn up_keeps_what_mends_limbs_for_a_limb() {
    let set = set_with(&[story::Dose { amount: 100, value: 25, how: story::DOSE_LIMBS | story::DOSE_FIXED, ..Default::default() }], &|_, _| {});
    let (bread, me) = (set.f(BREAD), set.files.player());
    let mut p = set.begun();
    p.give(bread, 4 - p.count(me, bread));
    p.quick().aid = bread;
    p.hurt(15.0);
    press(&mut p, UP);
    assert_eq!(p.count(me, bread), 4, "all limbs are whole: it would mend nothing");
    p.hurt_limb(28, 40.0);
    press(&mut p, UP);
    assert_eq!(p.count(me, bread), 3);
    press(&mut p, UP);
    assert_eq!(p.count(me, bread), 3, "it is mended");
}

/// A press that takes nothing says why, whatever the reason; only to who is well it says nothing. Pressed again, it is said again.
#[test]
fn up_says_why_it_takes_nothing() {
    let once = story::Dose { amount: 1, seconds: 600, value: 5, how: story::DOSE_LENT, ..Default::default() };
    let of_use = |t: &mut tale::Tale, bread: Form| {
        let first = t.story.links.len() as u16;
        t.story.links.extend([bread, 1, bread, 1]);
        t.story.recipes.push(story::Recipe { first, takes: 1, gives: 1, ..Default::default() });
    };
    let nothing = |_: &mut tale::Tale, _: Form| {};
    // Of what works for a while there is room for 48.
    for (doses, more, has, why) in [(vec![once], &nothing as &dyn Fn(&mut tale::Tale, Form), 0, NONE_LEFT), (vec![once], &of_use, 1, LAST_ONE), (vec![once; 49], &nothing, 2, TOO_MANY)] {
        let set = set_with(&doses, more);
        let (bread, me) = (set.f(BREAD), set.files.player());
        let mut p = set.begun();
        p.give(bread, has - p.count(me, bread));
        p.quick().aid = bread;
        stand(&mut p, 300);
        for _ in 0..3 {
            press(&mut p, UP);
            assert_eq!((p.note_told(), p.count(me, bread)), (why, has));
        }
    }
}

/// Somebody hurt who has something against it and never chose is told once.
#[test]
fn who_is_hurt_is_told_once_that_one_can_choose() {
    let set = set();
    let (bread, me) = (set.f(BREAD), set.files.player());
    let mut p = set.begun();
    p.give(bread, 4 - p.count(me, bread));
    *p.quick() = Quick::default();
    stand(&mut p, 30);
    assert!(p.quick().told & 16 == 0, "nobody is hurt");
    p.hurt(p.fight().health * 0.5);
    let said = p.notes();
    stand(&mut p, 30);
    assert!(p.quick().told & 16 > 0 && p.notes() == said + 1, "{} notes before, {} after", said, p.notes());
    stand(&mut p, 600);
    assert!(p.notes() <= said + 1, "only once");
}

/// 24.18: what was chosen comes back with a save and stays when one dies; a save from before has zeros there, and nothing is chosen.
#[test]
fn what_was_chosen_is_saved_and_outlives_a_death() {
    let set = set();
    let mine = Quick { weapon: [set.f(POKER), 0, set.f(PEG_GUN), 0, set.f(HANDS)], aid: set.f(BREAD), last: 2, told: 19 };
    let mut p = set.begun();
    *p.quick() = mine;
    let save = (0..200).find_map(|_| { stand(&mut p, 1); p.save(STORY) }).expect("a calm moment");
    let mut q = Playing::new(&set.files, &[], None);
    assert_eq!(*q.quick(), Quick::default(), "a new game begins with none");
    q.take(&save, STORY);
    assert_eq!(*q.quick(), mine);
    // From before one could choose.
    let mut old = save.clone();
    old[104..128].fill(0);
    let sum = !old[12..].iter().fold(!0u32, |s, b| (0..8).fold(s ^ u32::from(*b), |s, _| s >> 1 ^ if s & 1 == 1 { 0xedb8_8320 } else { 0 }));
    old[8..12].copy_from_slice(&sum.to_le_bytes());
    q.take(&old, STORY);
    assert_eq!(*q.quick(), Quick::default());
    // Death.
    p.keep();
    stand(&mut p, 8);
    let died = p.deaths();
    p.hurt(1e6);
    stand(&mut p, 120);
    assert_eq!((p.deaths(), *p.quick()), (died + 1, mine));
    p.again();
    assert_eq!(*p.quick(), Quick::default(), "a new game over this one begins with none");
}
