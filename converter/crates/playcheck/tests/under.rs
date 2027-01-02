//! Who has lost what they wore is drawn without it (docs/invariants.md, chapter 58), in the hall of Kilnlight: the potter wears a coat, a hat and glasses.

use kilnlight::{clay, tale};
use playcheck::playing::{errands, Files, Playing};
use playcheck::under::{check, Wardrobe};
use playcheck::Aligned;
use story::small::id;
use story::under::{file, Bare};
use story::{Form, Item, Kind, Placed, NO_INSTANCE};

const CLOTHES: [(u32, u32); 3] = [(990_101, 1 << 2), (990_102, 1 << 1), (990_103, 1 << 11)];
const TWIN: u32 = 990_200;
/// Somebody else in the same place, who never had any of it.
const NEIGHBOUR: u32 = 990_300;
const PICTURE: f32 = 1.0 / 30.0;
/// Pictures until whoever is in the list of people is looked at again.
const EACH: usize = 8;

struct Set {
    files: Files,
    casts: Vec<Vec<u8>>,
    story: story::Story,
    under: Vec<u8>,
}
/// The potter's body in the cast of the hall.
fn body(cast: &[u8]) -> Vec<u8> {
    let word = |at: usize| u32::from_le_bytes(cast[at..at + 4].try_into().unwrap()) as usize;
    let entry = (0..word(12)).map(|i| word(16) + 16 * i).find(|&e| word(e) == 1).unwrap();
    cast[word(entry + 4)..][..word(entry + 8)].to_vec()
}
fn set() -> Set {
    set_with(0)
}
/// With so many more like the potter beside her.
fn set_with(twins: u32) -> Set {
    set_at(twins, |k, one| [one[0] + 12.0 * (k + 1) as f32, one[1], one[2]])
}
/// The same, and where each of them stands.
fn set_at(twins: u32, at: impl Fn(u32, [f32; 3]) -> [f32; 3]) -> Set {
    let mut t = tale::make();
    let s = &mut t.story;
    let forms = CLOTHES.map(|(id, slots)| {
        let form = s.define(id, Kind::Item, s.items.len());
        s.items.push(Item { form, instance: NO_INSTANCE, kind: 2, slots, body: u16::from(slots == 4), armour: 30, ..Default::default() });
        form
    });
    let potter = s.known_form(id::POTTER_KIND).unwrap();
    let (first_item, _) = s.links(forms.iter().flat_map(|f| [*f, 1]));
    let p = s.persons.iter_mut().find(|p| p.form == potter).unwrap();
    (p.first_item, p.items) = (first_item, 3);
    let one = s.placed[usize::from(s.forms[usize::from(s.known_form(id::POTTER).unwrap())].index)].clone();
    for k in 0..twins {
        let form = s.define(TWIN + k, Kind::Placed, s.placed.len());
        s.placed.push(Placed { form, at: at(k, one.at), ..one.clone() });
    }
    let own = body(&t.casts[0]);
    let form = s.define(NEIGHBOUR, Kind::Placed, s.placed.len());
    s.placed.push(Placed { form, base: s.known_form(id::CAT_KIND).unwrap(), at: [one.at[0], one.at[1] + 40.0, one.at[2]], ..one.clone() });
    // One for each way to lack something, in the order of the bits.
    let bare = (1..8).map(|which| Bare { body: 1, without: std::array::from_fn(|k| if which >> k & 1 != 0 { forms[k] } else { 0 }), file: own.clone() }).collect();
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts = t.casts.clone();
    let files = Files::new(&s.bytes(), &rooms, &t.casts.into_iter().map(Some).collect::<Vec<_>>(), &t.looks).unwrap();
    Set { files, casts, story: t.story, under: file(&[bare]).unwrap() }
}
impl Set {
    fn f(&self, id: u32) -> Form {
        self.story.known_form(id).unwrap()
    }
    fn playing(&self) -> Playing<'_> {
        let mut p = Playing::new(&self.files, &errands(&[(0, id::POTTER, 0)]), None);
        for _ in 0..30 {
            p.step(None, PICTURE).unwrap();
        }
        p
    }
}
/// As the console does it for each picture; whether something was read, and that this ends.
fn pictures(p: &mut Playing, w: &mut Wardrobe, n: usize, fit: u32) -> usize {
    let mut read = 0;
    for _ in 0..n {
        p.step(None, PICTURE).unwrap();
        if w.turn(p) {
            w.dress(p, fit);
            read += 1;
        }
    }
    read
}

/// 58.1: every way to lack something has its own body, whoever is alive or dead; and what comes back is seen again.
#[test]
fn what_is_taken_is_not_seen_any_more() {
    let (set, clothes) = (set(), CLOTHES.map(|c| c.0));
    let under = Aligned::new(&set.under);
    let potter = set.f(id::POTTER);
    for dead in [false, true] {
        for order in [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
            let mut p = set.playing();
            if dead {
                p.kill(potter);
            }
            let mut w = Wardrobe::new(&under).unwrap();
            assert_eq!(w.dress(&p, 6), 0);
            assert_eq!(pictures(&mut p, &mut w, 3 * EACH, 6), 0, "nothing is read as long as nothing is gone");
            assert_eq!(w.drawn(&p, potter), None);
            let mut lacks = 0;
            for k in order {
                p.hand(potter, set.f(clothes[k]), -1);
                lacks |= 1 << k;
                assert_eq!(pictures(&mut p, &mut w, EACH, 6), 1, "one is read, once");
                assert_eq!(w.drawn(&p, potter), Some(lacks - 1));
                assert_eq!((w.of(&p, set.f(NEIGHBOUR)), w.drawn(&p, set.f(NEIGHBOUR))), (None, None), "nobody else changes");
                assert_eq!(pictures(&mut p, &mut w, 3 * EACH, 6), 0, "and stays");
            }
            for k in order {
                p.hand(potter, set.f(clothes[k]), 1);
                lacks &= !(1 << k);
                pictures(&mut p, &mut w, EACH, 6);
                assert_eq!(w.drawn(&p, potter), lacks.checked_sub(1));
            }
            // All that was read is still there: nobody waits for it again.
            p.hand(potter, set.f(clothes[order[0]]), -1);
            assert_eq!(pictures(&mut p, &mut w, EACH, 6), 0);
            assert_eq!(w.drawn(&p, potter), Some((1 << order[0]) - 1));
        }
    }
}

/// 58.1: a body belongs to one place, for elsewhere the same person has other bones.
#[test]
fn the_body_of_another_place_is_not_taken() {
    let set = set();
    let bare = Bare { body: 1, without: [set.f(CLOTHES[0].0), 0, 0], file: body(&set.casts[1]) };
    let elsewhere = file(&[vec![], vec![bare]]).unwrap();
    let under = Aligned::new(&elsewhere);
    let mut p = set.playing();
    let mut w = Wardrobe::new(&under).unwrap();
    w.dress(&p, 6);
    p.hand(set.f(id::POTTER), set.f(CLOTHES[0].0), -1);
    assert_eq!(pictures(&mut p, &mut w, 4 * EACH, 6), 0);
    assert_eq!(w.drawn(&p, set.f(id::POTTER)), None);
}

/// 58.2: who comes back into the place, or loads, finds them as they were left: what is read with the place is all that is needed.
#[test]
fn it_is_so_when_one_comes_back() {
    let set = set();
    let under = Aligned::new(&set.under);
    let potter = set.f(id::POTTER);
    let mut p = set.playing();
    p.kill(potter);
    p.hand(potter, set.f(CLOTHES[0].0), -1);
    for _ in 0..60 {
        p.step(None, PICTURE).unwrap();
    }
    let kept = p.save(1).unwrap();
    let mut q = set.playing();
    q.take(&kept, 1);
    let mut w = Wardrobe::new(&under).unwrap();
    q.enter();
    assert_eq!(w.dress(&q, 6), 1);
    assert_eq!(pictures(&mut q, &mut w, 5 * EACH, 6), 0, "nothing more is read");
    assert_eq!(w.drawn(&q, potter), Some(0));
}

/// 58.1, 58.2: a save from before, loaded where one stands: they have their clothes again, from the first picture on, and nothing is read for them.
#[test]
fn in_a_save_from_before_they_are_dressed_at_once() {
    let set = set();
    let under = Aligned::new(&set.under);
    let potter = set.f(id::POTTER);
    let mut p = set.playing();
    for _ in 0..60 {
        p.step(None, PICTURE).unwrap();
    }
    let kept = p.save(1).unwrap();
    let mut w = Wardrobe::new(&under).unwrap();
    w.dress(&p, 6);
    p.hand(potter, set.f(CLOTHES[0].0), -1);
    pictures(&mut p, &mut w, EACH + 1, 6);
    assert_eq!(w.drawn(&p, potter), Some(0));
    p.take(&kept, 1);
    w.left();
    p.enter();
    let read = w.dress(&p, 6);
    for n in 0..3 * EACH {
        assert_eq!((w.of(&p, potter), w.drawn(&p, potter)), (None, None), "picture {n}");
        assert_eq!(pictures(&mut p, &mut w, 1, 6), 0);
    }
    assert_eq!(read, 0, "nobody lacks anything");
}

/// 58.3: what does not fit is not asked for in every picture, and they stay dressed.
#[test]
fn what_does_not_fit_is_asked_for_once() {
    let set = set();
    let under = Aligned::new(&set.under);
    let potter = set.f(id::POTTER);
    let mut p = set.playing();
    let mut w = Wardrobe::new(&under).unwrap();
    w.dress(&p, 0);
    p.hand(potter, set.f(CLOTHES[0].0), -1);
    assert_eq!(pictures(&mut p, &mut w, 100, 0), 1);
    assert_eq!((w.drawn(&p, potter), w.of(&p, potter)), (None, Some(0)));
}

/// 58.1, 58.3: a body that did not fit sits behind those that have not failed, and is dropped from spare slots once nobody needs it.
#[test]
fn a_body_that_did_not_fit_does_not_block_another() {
    let set = set_with(1);
    let under = Aligned::new(&set.under);
    let (potter, twin) = (set.f(id::POTTER), set.f(TWIN));
    let mut p = set.playing();
    let mut w = Wardrobe::new(&under).unwrap();
    w.dress(&p, 0);
    p.hand(potter, set.f(CLOTHES[0].0), -1);
    assert_eq!(pictures(&mut p, &mut w, EACH, 0), 1);
    assert_eq!((w.of(&p, potter), w.drawn(&p, potter)), (Some(0), None));
    // Now strip the twin with a different entry; it must precede the unfit entry so trimming from the back keeps it.
    p.hand(twin, set.f(CLOTHES[1].0), -1);
    assert_eq!(w.wants(&p), vec![1, 0], "unfit entry must sit after a new entry");
    // Put the potter's coat back on: the unneeded unfit entry must not stay in spare cache slots.
    p.hand(potter, set.f(CLOTHES[0].0), 1);
    assert_eq!(w.wants(&p), vec![1], "unneeded unfit entry must not take a spare slot");
}

/// 58.3: seven stand there, and each of them lacks something else.
#[test]
fn of_more_than_six_the_farthest_stays_dressed() {
    let set = set_with(6);
    let under = Aligned::new(&set.under);
    let mut p = set.playing();
    let mut all: Vec<Form> = (0..6).map(|k| set.f(TWIN + k)).collect();
    all.push(set.f(id::POTTER));
    for (k, who) in all.iter().enumerate() {
        for (c, clothes) in CLOTHES.iter().enumerate().filter(|c| (k + 1) >> c.0 & 1 != 0) {
            assert!(c < 3);
            p.hand(*who, set.f(clothes.0), -1);
        }
    }
    let mut w = Wardrobe::new(&under).unwrap();
    // They walk about: it counts who is near when the bodies are read, and that is in the first picture.
    assert_eq!(pictures(&mut p, &mut w, 1, 6), 1);
    let me = p.state().feet;
    let far = |who: Form| { let at = p.place(who); (0..3).map(|k| (at[k] - me[k]).powi(2)).sum::<f32>() };
    let mut order: Vec<usize> = (0..7).collect();
    order.sort_by(|a, b| far(all[*a]).total_cmp(&far(all[*b])));
    assert_eq!(pictures(&mut p, &mut w, 4 * EACH, 6), 0, "what has no place is not asked for again");
    let drawn: Vec<Option<usize>> = order.iter().map(|&k| w.drawn(&p, all[k])).collect();
    let wants: Vec<Option<usize>> = order.iter().enumerate().map(|(n, &k)| (n < 6).then_some(k)).collect();
    assert_eq!(drawn, wants);
}

/// 58.3: the dead lie all around, of seven looks, and who is near enough to be drawn hangs on where one looks: the game stood still for half a
/// second twice in each turn.
#[test]
fn who_turns_about_among_many_does_not_wait_each_time() {
    const RING: u32 = 16;
    let feet = set().playing().state().feet;
    let set = set_at(RING, |k, _| {
        let a = k as f32 * std::f32::consts::TAU / RING as f32;
        [feet[0] + 1500.0 * a.cos(), feet[1] + 1500.0 * a.sin(), feet[2]]
    });
    let under = Aligned::new(&set.under);
    let mut p = set.playing();
    for k in 0..RING {
        let who = set.f(TWIN + k);
        p.kill(who);
        for clothes in CLOTHES.iter().enumerate().filter(|c| (k % 7 + 1) >> c.0 & 1 != 0) {
            p.hand(who, set.f(clothes.1.0), -1);
        }
    }
    let mut w = Wardrobe::new(&under).unwrap();
    pictures(&mut p, &mut w, 60, 6);
    let mut read = vec![];
    for i in 0..1800 {
        p.turn_to(i as f32 * PICTURE * std::f32::consts::TAU / 6.0, 0.0);
        if pictures(&mut p, &mut w, 1, 6) > 0 {
            read.push(i / 30);
        }
    }
    assert!(!read.is_empty() && read.windows(2).all(|r| r[1] - r[0] >= 20), "read in these seconds: {read:?}");
}

/// 58.1, 58.3: what is taken from somebody is not seen any more, however short ago something was read.
#[test]
fn what_is_taken_does_not_wait() {
    let set = set();
    let under = Aligned::new(&set.under);
    let potter = set.f(id::POTTER);
    let mut p = set.playing();
    let mut w = Wardrobe::new(&under).unwrap();
    let mut lacks = 0;
    for next in [1, 2, 3, 4, 5, 6, 7, 1, 2, 3] {
        for (k, clothes) in CLOTHES.iter().enumerate().filter(|c| (lacks ^ next) >> c.0 & 1 != 0) {
            p.hand(potter, set.f(clothes.0), if next >> k & 1 != 0 { -1 } else { 1 });
        }
        lacks = next;
        pictures(&mut p, &mut w, EACH, 6);
        assert_eq!(w.drawn(&p, potter), Some(lacks - 1));
    }
}

/// 58.4: a body on other bones is refused, and so is a file cut short, or a table that points outside.
#[test]
fn a_file_that_does_not_belong_to_the_casts_is_refused() {
    let set = set();
    let casts: Vec<Aligned> = set.casts.iter().map(|c| Aligned::new(c)).collect();
    check(&Aligned::new(&set.under), &casts).unwrap();
    let rat = clay::rat().write().unwrap();
    // The same person with one bone a little farther on: the poses of the dressed one would tear that body.
    let mut moved = body(&set.casts[0]);
    let bones = u32::from_le_bytes(moved[64..68].try_into().unwrap()) as usize;
    let x = f32::from_le_bytes(moved[bones + 32 + 8..][..4].try_into().unwrap());
    moved[bones + 32 + 8..][..4].copy_from_slice(&(x + 0.01).to_le_bytes());
    for other in [rat, moved] {
        let wrong = file(&[vec![Bare { body: 1, without: [set.f(CLOTHES[0].0), 0, 0], file: other }]]).unwrap();
        assert!(check(&Aligned::new(&wrong), &casts).unwrap_err().contains("bones"));
    }
    assert!(check(&Aligned::new(&set.under[..set.under.len() - 2048]), &casts).is_err());
    for at in [28usize, 32] {
        let mut bad = set.under.clone();
        bad[at + 2] = 0xff;
        assert!(check(&Aligned::new(&bad), &casts).is_err(), "{at}");
    }
    let mut nothing = set.under.clone();
    nothing[20..26].fill(0);
    assert!(check(&Aligned::new(&nothing), &casts).is_err());
}
