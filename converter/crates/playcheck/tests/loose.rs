//! What lies about is part of a room's picture and can be taken out of it (docs/invariants.md, 14).

mod squares;

use kilnlight::tale::{self, more};
use playcheck::playing::{errands, Corner, Files, Playing};
use room::{Room, Run};
use story::small::id;
use story::Form;

const PICTURE: f32 = 1.0 / 29.97;
const STORY: u32 = 0x1234_5678;
const GO: u32 = 0;
const USE: u32 = 1;

struct Set {
    files: Files,
    rooms: Vec<Room>,
    story: story::Story,
}
impl Set {
    fn f(&self, id: u32) -> Form {
        self.story.known_form(id).unwrap()
    }
}
fn set() -> Set {
    let t = tale::make();
    let rooms: Vec<_> = t.rooms.iter().map(Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    Set { files: Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap(), rooms: rooms.iter().map(|r| Room::read(r).unwrap()).collect(), story: t.story }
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
fn until(p: &mut Playing, errand: i32) {
    for _ in 0..30 * 120 {
        let s = p.step(None, PICTURE).unwrap();
        assert_eq!((s.failed, s.lost, s.faults), (0, 0, 0), "{s:?}");
        if s.errand >= errand {
            return;
        }
    }
    panic!("not done: {:?}", p.state());
}
fn stand(p: &mut Playing, pictures: usize) {
    for _ in 0..pictures {
        p.step(Some(&Default::default()), PICTURE).unwrap();
    }
}

/// 15.1, 15.2: what is taken is gone from the picture, and still after leaving and coming back, and nothing else has changed.
#[test]
fn what_is_taken_is_gone_and_stays_gone() {
    let set = set();
    let [cup, other, _] = more::CUPS;
    let list = errands(&[(USE, cup, 0), (USE, more::DOOR, 0), (USE, more::TWIG, 0), (USE, more::ROOF_TILES[0], 0), (USE, more::DOOR_BACK, 0), (USE, other, 0), (USE, more::DOOR, 0)]);
    let mut p = Playing::new(&set.files, &list, None);
    p.with_pictures();
    let [hall, yard] = &set.rooms[..] else { panic!("two rooms") };
    stand(&mut p, 1);
    shows(&p, hall, &[], "at the beginning");
    let me = set.files.player();
    let has = |p: &Playing, kind: u32| p.count(me, set.f(kind));
    until(&mut p, 1);
    shows(&p, hall, &[cup], "a cup was taken");
    assert_eq!(has(&p, more::CUP), 1);
    until(&mut p, 2);
    shows(&p, yard, &[], "in the yard");
    until(&mut p, 3);
    shows(&p, yard, &[more::TWIG], "twigs, of two pictures");
    until(&mut p, 5);
    shows(&p, hall, &[cup], "back in the hall");
    until(&mut p, 6);
    shows(&p, hall, &[cup, other], "another cup");
    until(&mut p, 7);
    shows(&p, yard, &[more::TWIG, more::ROOF_TILES[0]], "and again in the yard");
    assert_eq!([has(&p, more::CUP), has(&p, more::TILE), has(&p, more::TWIG_KIND)], [2, 1, 1]);
}

/// 15.2, 15.3: a save holds what is gone; who goes back to a moment before finds it there again, also in the same room without a disc.
#[test]
fn a_picture_is_as_the_story_whatever_moment_one_goes_to() {
    let set = set();
    let hall = &set.rooms[0];
    let [cup, other, _] = more::CUPS;
    let list = errands(&[(USE, cup, 0), (GO, id::STEP, 0), (USE, other, 0)]);
    let mut p = Playing::new(&set.files, &list, None);
    p.with_pictures();
    until(&mut p, 2);
    let save = p.save(STORY).expect("nothing goes on");
    p.keep();
    stand(&mut p, 8);
    let loads = p.state().loads;
    until(&mut p, 3);
    shows(&p, hall, &[cup, other], "two cups");
    let later = p.save(STORY).expect("nothing goes on");
    // Death: back to the moment that was kept, and the room is the one that is there.
    p.hurt(1e6);
    stand(&mut p, 90);
    assert!(p.deaths() == 1 && p.state().loads == loads, "{:?}", p.state());
    shows(&p, hall, &[cup], "back in the moment before the second cup");
    assert!(p.visible(set.f(other)));
    for (save, gone, when) in [(&later, &[cup, other][..], "loaded"), (&save, &[cup], "an earlier save")] {
        p.take(save, STORY);
        stand(&mut p, 2);
        shows(&p, hall, gone, when);
    }
}

/// 15.1 to 15.3 with the yard cut into pieces: whichever piece comes.
#[test]
fn it_is_gone_from_every_piece_of_the_land() {
    let t = tale::make();
    let rooms: Vec<_> = t.rooms.iter().map(Room::write).collect();
    let yard = Room::read(&rooms[1]).unwrap();
    let mut casts = t.casts.into_iter().map(Some);
    let first = casts.next().unwrap();
    let mut files = Files::new(&t.story.bytes(), &rooms[..1], &[first], &t.looks).unwrap().with_land(&squares::land(&t.rooms[1], true), casts.next().unwrap().as_deref()).unwrap();
    files.slow = 10;
    let list = errands(&[(USE, more::DOOR, 0), (USE, more::ROOF_TILES[1], 0), (USE, more::ROOF_TILES[0], 0), (USE, id::COAL_HEAP, 0), (USE, more::DOOR_BACK, 0), (USE, more::DOOR, 0)]);
    let mut p = Playing::new(&files, &list, None);
    p.with_pictures();
    let mut seen = 0;
    until(&mut p, 1);
    stand(&mut p, 2);
    for _ in 0..30 * 120 {
        let s = p.step(None, PICTURE).unwrap();
        assert_eq!((s.failed, s.lost, s.faults), (0, 0, 0), "{s:?}");
        if s.room == 1 && s.loads > 1 {
            let gone: Vec<u32> = more::ROOF_TILES.into_iter().filter(|&t_| !p.visible(t.story.known_form(t_).unwrap())).collect();
            shows(&p, &yard, &gone, &format!("{s:?}"));
            seen += usize::from(!gone.is_empty());
        }
        if s.errand == 6 {
            break;
        }
    }
    let s = p.state();
    assert!(s.errand == 6 && s.exchanges >= 3 && seen > 100, "{s:?} {seen}");
}

/// 57.12: the new land draws each thing once by its number, and has no triangles of its own for what can be taken: the thing is left out as a whole,
/// in whatever table it stands; and what the story knows nothing of stays, ground and merged things too.
#[test]
fn what_is_taken_is_gone_from_the_new_land() {
    const STANDING: u32 = 1 << 31;
    let set = set();
    let [cup, other, third] = more::CUPS;
    let mut p = Playing::new(&set.files, &errands(&[(USE, cup, 0), (USE, other, 0)]), None);
    p.with_pictures();
    stand(&mut p, 1);
    // Another one's number beside theirs, one of a merged tile, and ground whose unit has the number of a cup.
    let ids = [cup | STANDING, third | STANDING, 0x00ff_fff1 | STANDING, other | STANDING, 0xfe00_0123, cup, STANDING];
    for was in [false, true] { assert_eq!(p.gone_from_the_new_land(&ids, was), [false; 7], "at the beginning") }
    until(&mut p, 1);
    for was in [false, true] { assert_eq!(p.gone_from_the_new_land(&ids, was), [true, false, false, false, false, false, false], "a cup was taken") }
    let save = p.save(STORY).expect("nothing goes on");
    until(&mut p, 2);
    assert_eq!(p.gone_from_the_new_land(&ids, false), [true, false, false, true, false, false, false], "another cup");
    p.take(&save, STORY);
    stand(&mut p, 2);
    assert_eq!(p.gone_from_the_new_land(&ids, true), [true, false, false, false, false, false, false], "an earlier save");
}
