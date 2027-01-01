//! The small game's own hat: a kiln cap by the door of the hall. The converter writes it into the story on the place of the hat and of nothing else; it is part of the
//! room's picture until it is taken; and the player of code puts it on, and takes it off, from the page of belongings with the buttons alone (docs/invariants.md, 16.7
//! and 16.8). At the end of the whole story it is on the head, and a save keeps it there (16.9).

use kilnlight::tale::{self, more};
use playcheck::playing::{errands, good, Corner, Files, Playing};
use room::{Room, Run};
use story::PLACE_HAT;

const PICTURE: f32 = 1.0 / 29.97;
const STORY: u32 = 0x1234_5678;
/// `Page::BOOK`: its second page is the belongings.
const BOOK: i32 = 3;
const USE: u32 = 1;
const WEAR: u32 = 22;
const ON: i32 = 0;
const OFF: i32 = 1;
/// What is worn in the file is 2, as `ItemType` says.
const WORN: u8 = 2;

struct Set {
    files: Files,
    hall: Room,
    cap: story::Form,
}
fn set() -> Set {
    let t = tale::make();
    let cap = t.story.known_form(more::CAP).expect("the small game has a cap");
    let item = t.story.items.iter().find(|i| i.form == cap).expect("the cap is a thing");
    assert_eq!((item.kind, item.slots), (WORN, PLACE_HAT), "the cap is worn, on the place of the hat and of nothing else");
    let last = tale::ERRANDS.len() - 2;
    assert_eq!(&tale::ERRANDS[last..], [(USE, more::CAP_THERE, 0), (WEAR, more::CAP, 0)], "the story ends with the cap on the head");
    let rooms: Vec<_> = t.rooms.iter().map(Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    let hall = Room::read(&rooms[0]).unwrap();
    Set { files: Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap(), hall, cap }
}

/// The room's picture without these things: every other corner as in the file, theirs with the alpha 0.
fn without(room: &Room, gone: &[u32]) -> Vec<Corner> {
    let mut all: Vec<Corner> = vec![];
    let mut first = vec![];
    for b in &room.batches {
        first.push(all.len());
        all.extend(room.vertices[b.first as usize..][..b.count as usize].iter().map(|v| Corner { position: v.position, uv: v.uv, color: v.color }));
    }
    for id in gone {
        let thing = room.loose.iter().find(|l| l.id == *id).unwrap_or_else(|| panic!("{id} is not in the picture"));
        for &Run { batch, from, count } in &thing.runs {
            all[first[batch as usize] + usize::from(from) * 3..][..usize::from(count) * 3].iter_mut().for_each(|c| c.color[3] = 0);
        }
    }
    all
}
fn shows(p: &Playing, room: &Room, gone: &[u32], when: &str) {
    let (is, wanted) = (p.corners(), without(room, gone));
    assert_eq!(is.len(), wanted.len(), "{when}");
    for (i, (is, wanted)) in is.iter().zip(&wanted).enumerate() {
        assert!(is == wanted, "{when}: corner {i} should be {wanted:?} and is {is:?}");
    }
}
fn stand(p: &mut Playing, pictures: usize) {
    for _ in 0..pictures {
        p.step(Some(&Default::default()), PICTURE).unwrap();
    }
}

/// 16.7 and 16.8 in the running game: the cap lies in the picture of the hall, goes from there into the hand and out of the picture, and is put on and taken off
/// from the page of belongings only: it changes while the book is open, and each errand ends when the book is closed.
#[test]
fn the_kiln_cap_goes_from_the_floor_on_the_head_from_the_book() {
    let set = set();
    let me = set.files.player();
    let list = errands(&[(USE, more::CAP_THERE, 0), (WEAR, more::CAP, ON), (WEAR, more::CAP, OFF), (WEAR, more::CAP, ON)]);
    let mut p = Playing::new(&set.files, &list, None);
    p.with_pictures();
    stand(&mut p, 1);
    shows(&p, &set.hall, &[], "at the beginning the cap is in the picture");
    assert!(!p.worn(me, set.cap) && p.count(me, set.cap) == 0);
    // For each errand: whether the cap is on and the book open in the first picture of it, and whether it is carried.
    let mut began: Vec<(bool, bool, bool)> = vec![(false, false, false)];
    // Each picture in which the cap goes on or off: the errand, the page and how many are carried.
    let mut changed = vec![];
    let mut was = false;
    let mut taken = None;
    for i in 0..30 * 120 {
        let s = p.step(None, PICTURE).unwrap();
        assert_eq!((s.failed, s.lost, s.faults), (0, 0, 0), "{s:?}");
        let on = p.worn(me, set.cap);
        if on != was {
            changed.push((s.errand, s.page, p.count(me, set.cap)));
        }
        was = on;
        if s.errand as usize >= began.len() {
            assert_ne!(s.page, BOOK, "errand {} ends with the book closed", s.errand);
            began.push((on, s.page == BOOK, p.count(me, set.cap) == 1));
        }
        if s.errand == 1 && taken.is_none() {
            taken = Some(i);
            shows(&p, &set.hall, &[more::CAP_THERE], "the cap is taken: gone from the picture");
        }
        if s.errand == 4 {
            break;
        }
    }
    let last = p.state();
    assert_eq!((last.errand, last.failed), (4, 0), "{last:?}");
    assert!(taken.is_some(), "the cap was taken");
    assert_eq!(began[1..], [(false, false, true), (true, false, true), (false, false, true), (true, false, true)], "each errand begins as the last ended: carried, on, off, on");
    assert_eq!(changed, [(1, BOOK, 1), (2, BOOK, 1), (3, BOOK, 1)], "it changes only while the book is open, in the errand that asks for it");
    shows(&p, &set.hall, &[more::CAP_THERE], "it does not come back into the picture");
}

/// The whole story, as errands, ends with the cap on the head; and a save of that moment, taken as after a new start of the console, has it on too (16.9).
#[test]
fn the_whole_story_ends_with_the_cap_on_and_a_save_keeps_it() {
    let set = set();
    let me = set.files.player();
    let last = tale::ERRANDS.len() as i32;
    let mut p = Playing::new(&set.files, &errands(tale::ERRANDS), None);
    let (mut open, mut steps) = (0, 0);
    let mut first_on = None;
    let s = loop {
        let s = p.step(None, PICTURE).unwrap();
        assert_eq!((s.failed, s.lost, s.faults), (0, 0, 0), "{s:?}");
        open += (s.page == BOOK && s.errand == last - 1) as i32;
        if p.worn(me, set.cap) {
            if first_on.is_none() {
                first_on = Some((s.errand, s.page, p.count(me, set.cap)));
            }
        } else {
            assert!(first_on.is_none(), "it went off again in errand {}", s.errand);
        }
        if s.errand == last {
            break s;
        }
        steps += 1;
        assert!(steps < 30 * 60 * 25, "the list does not end: {:?}", p.state());
    };
    assert!((s.room, s.page) == (0, 0), "{s:?}: in the hall, no page open");
    assert_eq!(first_on, Some((last - 1, BOOK, 1)), "put on in the last errand, while the book was open");
    assert!(open > 0, "the book was open for the last errand");
    assert_eq!((p.count(me, set.cap), p.worn(me, set.cap)), (1, true));
    let save = p.save(STORY).expect("nothing goes on");
    // A save of the game as it was with a file of version 17 is not read: its story has another sum, and its state was 144 bytes shorter.
    let state = p.story_state().len() as u32;
    assert!(good(&save, STORY, state) && !good(&save, STORY ^ 1, state) && !good(&save, STORY, state - 144));
    p.give(set.cap, -1);
    assert!(!p.worn(me, set.cap));
    p.take(&save, STORY);
    stand(&mut p, 8);
    assert_eq!((p.count(me, set.cap), p.worn(me, set.cap)), (1, true), "the save has what is worn");
}
