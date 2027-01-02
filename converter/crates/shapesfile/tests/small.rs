//! A small land made by formula, through the writer and back out of the console's reader; and every limit of the format at its edge.

mod made;

use made::*;
use room::{Alpha, Collision, Image};
use shapesfile::check::{self, Bytes, Read};
use shapesfile::file::{File, Model, Place, Use, CARD, NONE};
use shapesfile::payload::{self, Batch, Thing, GREY, SIDE};
use shapesfile::ground::{self, Near, FAR, NEAR, WHOLE};
use shapesfile::{Name, INDEX, SECTOR};
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn everything_comes_back_as_it_was_given() {
    let f = small();
    let b = taken(&f);
    let r = Read::new(&b).unwrap();
    assert_eq!(r.units.iter().filter(|u| u.kind != 6 && !u.made).count(), f.units.len());
    for (name, given) in &f.units {
        let at = r.find(name.kind(), name.key(), name.level()).unwrap_or_else(|| panic!("{name:?} is not there"));
        let u = r.units[at as usize];
        for copy in 0..u.copies {
            let p = r.payload(at, copy).unwrap();
            r.unit(at, &p).unwrap();
            assert!(p.as_ref() == &given[..], "copy {copy} of {name:?}");
        }
        assert_eq!(u.ram as usize, given.len());
    }
    assert!(r.units.iter().any(|u| u.packed) && r.units.iter().any(|u| !u.packed) && r.units.iter().any(|u| u.copies > 1), "the test shows nothing of these");
    // The head, as somebody reads it who knows only the format.
    let real = |k: usize| f32::from_bits(r.word(k));
    assert_eq!(([real(12), real(16), real(20)], [24, 28, 32, 36, 40, 44, 48, 52].map(|k| r.word(k) as i32)), ([512.0, 4096.0, 1536.0], [-3, 0, 9, 7, -1, 0, 2, 1]));
    assert_eq!((r.word(100), [real(104), real(108), real(112), real(116)], b.as_ref()[120..128].to_vec()), (6, [100.0, 200.0, 30.0, 1.5], vec![1, 2, 3, 4, 5, 6, 7, 0]));
    assert_eq!((128..164).step_by(4).map(real).collect::<Vec<_>>(), [0.25, 0.5, 0.75, 1.5, 1.25, 1.0, 0.6, 0.0, -0.8]);
    assert_eq!([168, 172, 68].map(|k| r.word(k)), [0, 0, 176]);
}

#[test]
fn corners_come_back_within_a_step() {
    let given: Vec<Batch> = (0..5).map(|s| batch(3 + 15 * s as usize, s % 2, s)).collect();
    let mut f = small();
    f.units[0].1 = payload::shape(1.0, &[2, 1, 2], &given).unwrap();
    let b = taken(&f);
    let r = Read::new(&b).unwrap();
    let p = r.payload(0, 0).unwrap();
    let back = r.batches(&p);
    assert_eq!(back.len(), 5);
    for (g, (texture, own, corners)) in given.iter().zip(&back) {
        assert_eq!((g.texture, u32::from(g.unlit) | u32::from(g.lies) << 1 | u32::from(g.hue[0]) << 8 | u32::from(g.hue[1]) << 16, g.corners.len()), (*texture, *own, corners.len()));
        for (k, (a, c)) in g.corners.iter().zip(corners).enumerate() {
            // Pictures repeat, so a triangle may lie whole pictures away from where it was, but all of it equally far.
            let first = k / 3 * 3;
            let away: [f32; 2] = std::array::from_fn(|i| (g.corners[first].uv[i] - corners[first].uv[i]).round());
            assert!((0..3).all(|i| (a.position[i] - c.position[i]).abs() <= 0.02) && (0..2).all(|i| (a.uv[i] - c.uv[i] - away[i]).abs() < 0.002), "{a:?} {c:?}");
            assert_eq!(a.color, c.color);
        }
    }
    // The box of each part holds its corners.
    let word = |at: usize| f32::from_le_bytes(p.as_ref()[at..at + 4].try_into().unwrap());
    for (part, of) in [(0usize, 0..2usize), (1, 2..3), (2, 3..5)] {
        let e = 32 + 32 * part;
        for c in back[of].iter().flat_map(|b| &b.2) {
            assert!((0..3).all(|i| word(e + 8 + 4 * i) <= c.position[i] && c.position[i] <= word(e + 20 + 4 * i)));
        }
    }
}

#[test]
fn lists_say_what_each_place_draws_and_needs() {
    let f = small();
    let b = taken(&f);
    let r = Read::new(&b).unwrap();
    let mut seen = 0;
    for at in (0..r.units.len() as u32).filter(|&i| r.units[i as usize].kind == 6) {
        for e in Read::entries(&r.payload(at, 0).unwrap()) {
            let p = f.places.iter().find(|p| p.square == e.square).expect("a place that nobody gave");
            seen += 1;
            let mut uses = vec![];
            let mut units = BTreeSet::from([at]);
            let home = (p.square.0.div_euclid(8) as i16, p.square.1.div_euclid(8) as i16);
            let find = |n: Name| r.find(n.kind(), n.key(), n.level()).unwrap();
            units.insert(find(Name::Cell(home.0, home.1)));
            units.extend(p.needs.iter().flat_map(|n| [Some(*n), n.source()]).flatten().map(find));
            // By their things, and those of one thing as they were given.
            let given = [1, 2, 0, 3].map(|k| p.uses[k]);
            for u in &given {
                let model = match u.thing % 100 { 1 if u.thing < 0xfe00_0000 => 0, 2 => 1, _ => 2 };
                uses.extend(u.thing.to_le_bytes());
                let parts = [[3, 9], [0, 0], [2, 0]][model as usize][usize::from(u.shape)];
                if u.level == CARD {
                    units.insert(find(Name::Card(model)));
                    uses.extend([u.shape, 0x1f, 1]);
                    continue;
                }
                let bytes = (parts + 7) / 8;
                uses.extend([u.shape, u.level | (bytes as u8) << 4]);
                uses.extend(&u.mask.to_le_bytes()[..bytes]);
                units.insert(find(Name::Shape(model, u.shape, u.level)));
            }
            assert_eq!((e.count, &e.uses), (4, &uses), "{:?}", p.square);
            // The list alone is enough to read it.
            let drawn: Vec<_> = given.iter().map(|u| if u.level == CARD { (u.thing, u.shape, 15, 1) } else { (u.thing, u.shape, u.level, u.mask) }).collect();
            assert_eq!(e.drawn(), Some(drawn));
            assert_eq!(e.units, units.into_iter().collect::<Vec<_>>(), "{:?}", p.square);
        }
    }
    assert_eq!(seen, f.places.len());
}

#[test]
fn what_is_late_has_something_coarser() {
    let f = small();
    let b = taken(&f);
    let r = Read::new(&b).unwrap();
    let root = |n: Name| r.units[r.root(r.find(n.kind(), n.key(), n.level()).unwrap()) as usize];
    let next = |n: Name| { let u = r.units[r.find(n.kind(), n.key(), n.level()).unwrap() as usize]; r.units[u.fallback as usize] };
    assert_eq!([root(Name::Shape(0, 1, 0)).level, next(Name::Shape(0, 1, 0)).level], [2, 1]);
    assert_eq!([root(Name::Texture(1, 3)).level, next(Name::Texture(1, 3)).level], [0, 2]);
    // Of ground it is what it is made from; that has nothing, and whole cells have the index.
    for (x, y) in [(-1, 0), (0, 0)] {
        assert_eq!([next(Name::Ground(x, y, 0, 1, false)).key, next(Name::Ground(x, y, 5, 8, true)).key], [Name::Ground(x, y, NEAR, 1, false).key(), Name::Ground(x, y, FAR, 1, true).key()]);
        for n in [Name::Ground(x, y, NEAR, 1, false), Name::Ground(x, y, FAR, 1, true), Name::Ground(x, y, WHOLE, 32, true)] {
            assert_eq!(r.units[r.find(3, n.key(), 0).unwrap() as usize].fallback, NONE);
        }
    }
    // What stands for others is marked, and nothing else.
    for (i, u) in r.units.iter().enumerate() {
        let marked = r.word(r.word(68) as usize + 32 * i) >> 17 & 1 == 1;
        assert_eq!(marked, u.fallback == i as u32, "{u:?}");
    }
}

#[test]
fn the_same_land_gives_the_same_bytes_whatever_the_order() {
    let a = taken(&small());
    let mut f = small();
    f.units.reverse();
    f.patches.reverse();
    f.places.reverse();
    f.places.iter_mut().for_each(|p| p.needs.reverse());
    assert!(a.as_ref() == written(&f).unwrap().as_ref());
}

#[test]
fn a_file_with_everything_once_is_smaller_and_right() {
    let mut f = small();
    let copies = taken(&f).as_ref().len();
    f.side = 0;
    let once = taken(&f);
    assert!(once.as_ref().len() < copies);
    assert!(Read::new(&once).unwrap().units.iter().all(|u| u.copies == u32::from(!u.made)));
}

#[test]
fn parts_and_corners_at_their_edges() {
    let of = |parts: usize, corners: usize| payload::shape(0.0, &vec![1; parts], &(0..parts as u32).map(|s| batch(corners, 0, s)).collect::<Vec<_>>());
    let mut f = small();
    f.units[1].1 = of(64, 72).unwrap();
    let p = f.places.iter_mut().find(|p| p.square == (-2, 1)).unwrap();
    assert_eq!(p.uses[1].level, 1);
    p.uses[1].mask = u64::MAX;
    f.places.iter_mut().filter(|p| p.square.0.rem_euclid(3) == 1 && p.square != (-2, 1)).for_each(|p| p.uses[1].mask = 1 << 63);
    taken(&f);
    for bad in [of(65, 3), of(0, 3), of(1, 75), of(1, 0), of(1, 4), payload::shape(-1.0, &[1], &[batch(3, 0, 0)]), payload::shape(f32::INFINITY, &[1], &[batch(3, 0, 0)]), payload::shape(0.0, &[1, 0], &[batch(3, 0, 0)]), payload::shape(0.0, &[2], &[batch(3, 0, 0)])] {
        assert!(bad.is_err());
    }
    let at = |v: f32| { let mut b = batch(3, 0, 0); b.corners[1].position[2] = v; payload::shape(0.0, &[1], &[b]) };
    assert!(at(8_000_000.0).is_ok() && at(8_000_001.0).is_err() && at(f32::NAN).is_err());
}

#[test]
fn a_mask_names_only_parts_that_are() {
    let mut f = small();
    f.places[0].uses[1].mask = 0b1000;
    assert!(refused(&f).contains("parts"));
    f.places[0].uses[1] = Use { thing: FIRST + 1, shape: 0, level: 7, mask: 1 };
    assert!(refused(&f).contains("level"));
    f.places[0].uses[1] = Use { thing: FIRST + 101, shape: 0, level: 0, mask: 1 };
    assert!(refused(&f).contains("not in its cell"));
    let mut f = small();
    f.units.retain(|u| u.0 != Name::Card(1));
    assert!(refused(&f).contains("Card"));
}

#[test]
fn pictures_at_their_edges() {
    let flat = |w, h| Image::from_fn(w, h, |x, _| [x as u8, 0, 0, 255]);
    for (few, colours) in [(true, 16), (false, 256)] {
        let mut f = small();
        for ((w, h), u) in [(8, 256), (256, 8), (256, 256), (8, 8)].into_iter().zip(f.units.iter_mut().filter(|u| matches!(u.0, Name::Texture(0, _)))) {
            u.1 = payload::texture(&flat(w, h).index_to(Alpha::Blend, colours), few).unwrap();
        }
        let card = f.units.iter_mut().find(|u| u.0 == Name::Card(1)).unwrap();
        card.1 = payload::card(&flat(8, 256).index_to(Alpha::Cutout, 16), 0.5, 1.0).unwrap();
        taken(&f);
        for (w, h) in [(4, 16), (16, 512), (24, 16)] {
            assert!(payload::texture(&flat(w, h).index_to(Alpha::Opaque, colours), few).is_err(), "{w} {h}");
        }
    }
    assert!(payload::texture(&flat(32, 32).index_to(Alpha::Opaque, 256), true).is_err(), "more than 16 colours in half a byte");
    let i = flat(16, 16).index_to(Alpha::Cutout, 16);
    assert!(payload::card(&i, 0.0, 5.0).is_err() && payload::card(&i, 5.0, f32::NAN).is_err());
    // The GS counts 128 as opaque, and has the palette of 256 in another order.
    let p = payload::texture(&flat(256, 8).index_to(Alpha::Opaque, 256), false).unwrap();
    assert!((0..256).all(|k| p[16 + 4 * k + 3] == 128));
    let i = flat(256, 8).index_to(Alpha::Opaque, 256);
    assert!((0..256usize).all(|k| p[16 + 4 * [0, 2, 1, 3][k >> 3 & 3] * 8 + 4 * (k & 7) + 128 * (k >> 5)] == i.palette[k][0]), "colour k lies where the GS looks for it");
}

#[test]
fn numbers_of_names_at_their_edges() {
    for good in [Name::Shape((1 << 24) - 1, 255, 6), Name::Texture(u32::MAX - 1, 3), Name::Ground(-128, 127, 16, 32, true), Name::Ground(127, -128, 15, 8, false), Name::Ground(0, 0, NEAR, 1, false), Name::Ground(0, 0, FAR, 1, true), Name::Cell(i16::MIN, i16::MAX)] {
        good.check().unwrap();
    }
    for bad in [Name::Shape(1 << 24, 0, 0), Name::Texture(0, 4), Name::Texture(u32::MAX, 0), Name::Ground(-129, 0, 0, 1, false), Name::Ground(0, 128, 0, 1, false), Name::Ground(0, 0, 19, 1, false), Name::Ground(0, 0, NEAR, 1, true), Name::Ground(0, 0, FAR, 1, false), Name::Ground(0, 0, NEAR, 2, false), Name::Ground(0, 0, 0, 16, false), Name::Ground(0, 0, 3, 1, true), Name::Ground(0, 0, WHOLE, 8, true), Name::Ground(0, 0, WHOLE, 32, false), Name::Ground(0, 0, 0, 3, false)] {
        assert!(bad.check().is_err(), "{bad:?}");
        let mut f = small();
        f.units.push((bad, vec![0; 64]));
        assert!(refused(&f).contains("no room"));
    }
    // Only patches of the ground are made, and only from what is there.
    let mut f = small();
    f.patches.push(Name::Ground(0, 0, NEAR, 1, false));
    assert!(refused(&f).contains("no patch") || refused(&f).contains("not made"));
    let mut f = small();
    f.units.push((Name::Ground(0, 0, 3, 1, false), vec![0; 64]));
    assert!(refused(&f).contains("the console makes it"));
    let mut f = small();
    f.patches.push(f.patches[0]);
    assert!(refused(&f).contains("twice"));
    let shape = |texture: u32| { let mut f = small(); f.units[0].1 = payload::shape(0.0, &[1], &[Batch { texture, ..batch(3, 0, 0) }]).unwrap(); f.places.iter_mut().flat_map(|p| &mut p.uses).filter(|u| u.level == 0).for_each(|u| u.mask = 1); check::whole(&written(&f).unwrap()) };
    assert!(shape(0).is_ok() && shape(NONE).is_err(), "only ground may have none");
    // No two names have one key.
    let keys: BTreeSet<_> = (-3..3).flat_map(|x| (-3..3).flat_map(move |y| (0..19).flat_map(move |p| (0..6).flat_map(move |s| [false, true].map(|f| Name::Ground(x, y, p, 1 << s, f).key()))))).collect();
    assert_eq!(keys.len(), 6 * 6 * 19 * 6 * 2);
    let far = [i16::MIN, -256, -1, 0, 1, 255, 256, i16::MAX];
    let keys: BTreeSet<_> = far.iter().flat_map(|&x| far.map(|y| Name::Cell(x, y).key())).collect();
    assert_eq!(keys.len(), far.len() * far.len());
}

#[test]
fn heights_and_things_at_their_edges() {
    let with = |h: f32| { let mut all = vec![0.0; SIDE * SIDE]; all[SIDE * SIDE - 1] = h; payload::cell((0, 0), &[], Some(&all)) };
    assert_eq!(with(32767.0 * 8.0).unwrap()[24 + 2 * (SIDE * SIDE - 1)..][..2], i16::MAX.to_le_bytes());
    assert_eq!(with(-32768.0 * 8.0).unwrap()[24 + 2 * (SIDE * SIDE - 1)..][..2], i16::MIN.to_le_bytes());
    assert!(with(32768.0 * 8.0).is_err() && with(-32769.0 * 8.0).is_err() && with(f32::NAN).is_err());
    assert!(payload::cell((0, 0), &[], Some(&[0.0; 5])).is_err());
    let thing = |f: &dyn Fn(&mut Thing)| { let mut t = Thing { id: 1, model: 0, at: [0.0; 3], scale: 1.0, turn: [0.0, 0.0, 0.0, 1.0] }; f(&mut t); payload::cell((0, 0), &[t], None) };
    assert!(thing(&|_| {}).is_ok());
    let two = |a, b| payload::cell((0, 0), &[a, b].map(|id| Thing { id, model: 0, at: [0.0; 3], scale: 1.0, turn: [0.0; 4] }), None);
    assert!(two(1, 2).is_ok() && two(2, 2).is_err() && two(2, 1).is_err());
    assert!(thing(&|t| t.scale = 0.0).is_err() && thing(&|t| t.at[1] = f32::NAN).is_err() && thing(&|t| t.turn[0] = 1.1).is_err());
    let mut f = small();
    let c = f.units.iter_mut().find(|u| u.0 == Name::Cell(0, 0)).unwrap();
    c.1 = payload::cell((0, 0), &[Thing { id: 101, model: 3, at: [0.0; 3], scale: 1.0, turn: [0.0; 4] }], None).unwrap();
    assert!(refused(&f).contains("model 3"));
}

#[test]
fn grids_at_their_edges() {
    // 4,096 places are 256 cells of 16.
    for (low, high) in [((0, 0), (4095, 0)), ((-4096, 7), (-1, 7)), ((3, -2048), (3, 2047)), ((32767 - 4095, 32767), (32767, 32767)), ((-32768, -32768), (-32768 + 4095, -32768))] {
        taken(&empty(&[low, high]));
    }
    assert!(refused(&empty(&[(0, 0), (4096, 0)])).contains("4097 places"));
    assert!(refused(&empty(&[(0, -1), (0, 4095)])).contains("4097 places"));
    assert!(refused(&empty(&[(-1, 0), (4094, 0)])).contains("257 cells"));
    assert!(refused(&empty(&[(32768, 0)])).contains("32768"));
    assert!(refused(&empty(&[])).contains("without places"));
    assert!(refused(&empty(&[(1, 1), (1, 1)])).contains("twice"));
    // All sixteen places of a block, and the grid beginning in the middle of one.
    taken(&empty(&(0..16).map(|k| (k & 3, k >> 2)).collect::<Vec<_>>()));
    taken(&empty(&[(3, 3), (4, 4)]));
    // Cells far from the places need room in the grid too.
    let mut f = empty(&[(0, 0)]);
    f.units.push((Name::Cell(255, 0), payload::cell((255, 0), &[], None).unwrap()));
    taken(&f);
    f.units.push((Name::Cell(256, 0), payload::cell((256, 0), &[], None).unwrap()));
    assert!(refused(&f).contains("257 cells"));
}

#[test]
fn an_index_of_four_megabytes_and_no_more() {
    let mut f = empty(&[(0, 0)]);
    let (head, table, blocks, cells) = (176, 32 + 8, 16, 4);
    let most = (INDEX - (head + table) as usize - 8 - blocks - cells) / 32; // 8: the models begin at a multiple of 16
    f.models = vec![Model::default(); most];
    let b = taken(&f);
    assert_eq!(Read::new(&b).unwrap().word(8) as usize, INDEX);
    f.models.push(Model::default());
    let why = refused(&f);
    assert!(why.contains(&format!("at most {INDEX}")) && why.contains(&format!("{} models", most + 1)), "{why}");
}

#[test]
fn the_largest_unit_is_half_of_the_store() {
    let half = 64 * SECTOR;
    let crowd = |n: u32| (0..n).map(|i| Thing { id: i, model: 0, at: [i as f32, 0.0, 0.0], scale: 1.0, turn: [0.0, 0.0, 0.0, 1.0] }).collect::<Vec<_>>();
    // A cell that no place is near: it need not lie in the store beside a second one. Its head takes 24 bytes of the first 32.
    let with = |n: u32| {
        let mut f = empty(&[(0, 0)]);
        f.store = 2 * half as u32;
        f.models = vec![Model::default()];
        f.units.push((Name::Cell(5, 5), payload::cell((5, 5), &crowd(n), None).unwrap()));
        f
    };
    let most = half as u32 / 32 - 1;
    let b = taken(&with(most));
    let r = Read::new(&b).unwrap();
    assert_eq!((r.word(60) as usize, r.units[0].packed), (half, false), "packed it would need more than there is");
    assert!(refused(&with(most + 1)).contains("half of the store"));
    // With a little more in the store it is packed.
    let mut f = with(most + 1);
    f.store += 8 * SECTOR as u32;
    let b = taken(&f);
    let r = Read::new(&b).unwrap();
    assert!(r.units[0].packed && r.units[0].room % 64 == 0);
    let mut f = empty(&[(0, 0)]);
    f.store = 32 << 20;
    taken(&f);
    f.store += 1;
    assert!(refused(&f).contains("store"));
}

#[test]
fn a_place_and_its_neighbour_just_fit() {
    // What they need: their list and cells, the solids of both, and the coarsest of all that has levels; the finer ones and the third place do not count.
    let mut f = small();
    f.side = 0;
    // Nothing large, or the half of the store that one unit may take is what counts.
    for (name, payload) in &mut f.units {
        match *name {
            Name::Texture(t, _) => *payload = picture(16, 16, t == 1, t),
            Name::Shape(0, s, 0) => *payload = shape(1, [&[2usize, 1, 3][..], &[1; 9][..]][usize::from(s)], 3),
            _ => {}
        }
    }
    let all = |f: &File, store: u32| { let mut g = File { units: f.units.clone(), patches: f.patches.clone(), coarse: f.coarse.clone(), models: f.models.clone(), places: f.places.clone(), ..*f }; g.store = store; written(&g).map(|b| check::whole(&b)) };
    let fits = |store: u32| all(&f, store).is_ok_and(|r| r.is_ok());
    let (mut no, mut yes) = (0u32, 512);
    assert!(!fits(no) && fits(yes * SECTOR as u32));
    while yes - no > 1 {
        let middle = (no + yes) / 2;
        if fits(middle * SECTOR as u32) { yes = middle } else { no = middle }
    }
    let b = { f.store = yes * SECTOR as u32; taken(&f) };
    let r = Read::new(&b).unwrap();
    let mut lists = std::collections::HashMap::new();
    for at in (0..r.units.len() as u32).filter(|&i| r.units[i as usize].kind == 6) {
        lists.extend(Read::entries(&r.payload(at, 0).unwrap()).into_iter().map(|e| (e.square, e.units)));
    }
    let need = |a: (i32, i32), b: (i32, i32)| {
        let mut all = BTreeSet::new();
        // For ground the index stands, which takes nothing of the store.
        for q in [a, b] { all.extend(lists.get(&q).into_iter().flatten().filter(|&&u| r.units[u as usize].kind != 3).map(|&u| r.root(u))) }
        // Cells, lists, cards and solids of all nine places count, whichever neighbour one goes to.
        for (x, y) in (-1..2).flat_map(|y| (-1..2).map(move |x| (a.0 + x, a.1 + y))) {
            all.extend(lists.get(&(x, y)).into_iter().flatten().filter(|&&u| ![0, 2, 3, 7].contains(&r.units[u as usize].kind)));
        }
        all.iter().map(|&u| u64::from(r.units[u as usize].memory())).sum::<u64>()
    };
    let most = lists.keys().flat_map(|&a| lists.keys().filter(move |b| (a.0 - b.0).abs() <= 1 && (a.1 - b.1).abs() <= 1).map(move |&b| (a, b))).map(|(a, b)| need(a, b)).max().unwrap();
    let sum = most + u64::from(r.word(60));
    assert!(sum <= u64::from(f.store) && sum + SECTOR as u64 > u64::from(f.store), "{sum} of {}", f.store);
}

#[test]
fn a_place_draws_sixty_five_thousand_things_and_no_more() {
    let mut f = small();
    let card = f.places[0].uses[0];
    f.places[0].uses = vec![card; 65_535];
    taken(&f);
    f.places[0].uses.push(card);
    assert!(refused(&f).contains("65536 uses"));
}

#[test]
fn a_head_at_its_edges() {
    let with = |f: &dyn Fn(&mut File)| { let mut w = small(); f(&mut w); written(&w).map(|b| check::whole(&b).unwrap()) };
    assert!(with(&|f| f.reach = 256.0).is_ok() && with(&|f| f.reach = 255.9).is_err());
    assert!(with(&|f| f.yaw = 99.9).is_ok() && with(&|f| f.yaw = 100.0).is_err() && with(&|f| f.yaw = f32::NAN).is_err());
    let day = |k: usize, i: usize, v: f32| with(&move |f: &mut File| f.sun[k][i] = v);
    for k in 0..2 {
        assert!(day(k, 1, 0.0).is_ok() && day(k, 1, 8.0).is_ok() && day(k, 2, 8.001).is_err() && day(k, 0, -0.001).is_err() && day(k, 0, f32::NAN).is_err());
    }
    let long = |l: f32| with(&move |f: &mut File| f.sun[2] = [0.0, l, 0.0]);
    assert!(long(0.991).is_ok() && long(-1.009).is_ok() && long(0.989).is_err() && long(1.011).is_err() && day(2, 0, f32::NAN).is_err());
    assert!(with(&|f| f.light[7] = 1).is_err() && with(&|f| f.start[2] = f32::NAN).is_err());
    let sides = |place: f32, cell: f32| { let mut f = empty(&[(0, 0), (9, 3)]); (f.place, f.cell) = (place, cell); written(&f).map(|b| check::whole(&b).unwrap()) };
    assert!(sides(256.0, 256.0).is_ok() && sides(256.0, 512.0).is_ok() && sides(255.0, 510.0).is_err() && sides(512.0, 256.0).is_err() && sides(512.0, 768.0).is_err());
}

#[test]
fn a_solid_at_its_edges() {
    let c = slab(65_535);
    let p = payload::solid(&c).unwrap();
    assert!(p.len() > 1 << 20);
    let mut f = small();
    f.store = 32 << 20;
    f.units.iter_mut().find(|u| u.0 == Name::Solid(0)).unwrap().1 = p;
    taken(&f);
    assert!(payload::solid(&Collision { triangles: vec![], ..c.clone() }).is_err());
    assert!(payload::solid(&Collision { triangles: vec![[[0.0; 3]; 3]; 65_536], ..c }).is_err());
    // A model whose solid is not there, and the other way round.
    let mut f = small();
    f.models[0].solid = false;
    assert!(refused(&f).contains("model 0"));
    f.models[0].solid = true;
    f.models[1].low[0] = 61.0;
    assert!(refused(&f).contains("model 1"));
}

#[test]
fn the_reader_finds_what_happens_to_a_file() {
    let b = taken(&small());
    let index = Read::new(&b).unwrap().word(8) as usize;
    // Every byte of the units themselves, a few of each sector; the ends of sectors are nobody's.
    let mut found = 0;
    for at in (index..b.as_ref().len()).step_by(97) {
        let mut c = Bytes::of(b.as_ref());
        c.as_mut()[at] ^= 0x10;
        found += usize::from(check::whole(&c).is_err());
    }
    let r = Read::new(&b).unwrap();
    let used: usize = r.copies.iter().map(|c| c.1 as usize).sum();
    let tried = (b.as_ref().len() - index).div_ceil(97);
    let inside = used as f64 / (b.as_ref().len() - index) as f64;
    assert!(found as f64 > tried as f64 * inside * 0.9, "{found} of {tried}, {inside} of the bytes are used");
}

#[test]
fn hues_and_brightness_at_their_edges() {
    let with = |hue: [u8; 2], bright: u8| { let mut b = batch(3, 0, 2); b.hue = hue; b.corners[2].color[3] = bright; payload::shape(0.0, &[1], &[b]) };
    for hue in [[192, 0], [0, 192], [0, 0], [96, 96], GREY] {
        let mut f = small();
        f.units[0].1 = with(hue, 127).unwrap();
        f.places.iter_mut().flat_map(|p| &mut p.uses).filter(|u| (u.shape, u.level, u.mask) == (0, 0, 0b101)).for_each(|u| u.mask = 1);
        taken(&f);
    }
    assert!(with([192, 1], 0).is_err() && with([97, 96], 0).is_err() && with([255, 255], 0).is_err() && with(GREY, 128).is_err());
}

/// What the writer refuses the reader refuses too: words of a file that is right are changed, and the checksum made right again.
#[test]
fn the_reader_knows_the_light_and_the_hues() {
    let b = taken(&small());
    let r = Read::new(&b).unwrap();
    for (at, v) in [(128, (-0.1f32).to_bits()), (140, 8.1f32.to_bits()), (152, 0.7f32.to_bits()), (160, f32::NAN.to_bits()), (164, 1), (168, 1), (172, 1)] {
        let mut c = Bytes::of(b.as_ref());
        c.as_mut()[at..at + 4].copy_from_slice(&v.to_le_bytes());
        assert!(check::whole(&c).is_err(), "{at}");
    }
    // The word `word` of the first batch of a unit that is not packed, in every copy.
    let with = |at: u32, word: usize, v: u32| {
        let (mut c, u) = (Bytes::of(b.as_ref()), r.units[at as usize]);
        assert!(!u.packed);
        let from = (0..u.copies).map(|k| r.copies[(u.first + k) as usize].0 as usize * SECTOR).collect::<Vec<_>>();
        let batches = 32 + 32 * r.word(from[0] + 8) as usize;
        from.iter().for_each(|f| c.as_mut()[f + batches + word..][..4].copy_from_slice(&v.to_le_bytes()));
        let crc = shapesfile::crc32(&c.as_ref()[from[0]..from[0] + u.ram as usize]);
        let entry = r.word(68) as usize + 32 * at as usize;
        c.as_mut()[entry + 28..entry + 32].copy_from_slice(&crc.to_le_bytes());
        check::whole(&c)
    };
    let shape = r.units.iter().position(|u| u.kind == 0 && !u.packed).expect("a shape that is not packed") as u32;
    for (own, right) in [(192 << 8, true), (192 << 16, true), (193 << 8, false), (100 << 8 | 93 << 16, false), (2, true), (6, true), (8, false), (128, false), (1 << 24, false)] {
        assert_eq!(with(shape, 44, own).is_ok(), right, "{own:x}: {:?}", with(shape, 44, own));
    }
    assert!(with(shape, 0, 1).is_ok() && with(shape, 0, NONE).is_err() && with(shape, 0, 2).is_err());
}

/// A patch by the rule as the format has it, corner by corner, with nothing of `ground`: position, uv and colour of each, by batches.
#[allow(clippy::type_complexity)]
fn by_hand(cell: (i16, i16), patch: usize, s: usize, far: bool) -> Vec<(u32, Vec<([f32; 3], [f32; 2], [u8; 4])>)> {
    let all = heights(cell);
    let (whole, n) = (patch == 16, if patch == 16 { 32 } else { 8 });
    let (px, py) = if whole { (0, 0) } else { (patch % 4 * 8, patch / 4 * 8) };
    let kinds = squares(2);
    let mut of: BTreeMap<u32, Vec<_>> = BTreeMap::new();
    for (j, i) in (0..n / s).flat_map(|j| (0..n / s).map(move |i| (py + j * s, px + i * s))) {
        let t = if far { NONE } else { u32::from(kinds[s.trailing_zeros() as usize][j / s * (32 / s) + i / s]) };
        for (i, j) in [(i, j), (i + s, j), (i + s, j + s), (i, j), (i + s, j + s), (i, j + s)] {
            let place = [f32::from(cell.0) * 4096.0 + 128.0 * i as f32, f32::from(cell.1) * 4096.0 + 128.0 * j as f32, all[j * SIDE + i]];
            let color = if whole { colors(9)[j / 16 * 3 + i / 16] } else if far { colors(289)[j / 2 * 17 + i / 2] } else {
                let c = colors(SIDE * SIDE)[j * SIDE + i];
                std::array::from_fn(|k| ((f64::from(c[k]) * f64::from(TWO[t as usize].1[k]) / 256.0 + 0.5).floor() as u64).min(255) as u8)
            };
            let uv = if far { [i, j].map(|v| v as f32 / 16.0 - 1.0) } else { [i - px, j - py].map(|v| v as f32 / 2.0 - 2.0) };
            of.entry(t).or_default().push((place, uv, [color[0], color[1], color[2], 128]));
        }
    }
    of.into_iter().flat_map(|(t, all)| all.chunks(72).map(|c| (t, c.to_vec())).collect::<Vec<_>>()).collect()
}

#[test]
fn every_patch_is_made_as_the_format_says() {
    let f = small();
    // The reader has made each of them with the console's code and with ours, and both were the same.
    let b = taken(&f);
    let r = Read::new(&b).unwrap();
    assert_eq!(f.patches.len(), 2 * (16 * 7 + 2));
    for name in &f.patches {
        let Name::Ground(x, y, patch, step, far) = *name else { panic!() };
        let at = r.find(3, name.key(), 0).unwrap();
        let (u, p) = (r.units[at as usize], r.payload(at, 0).unwrap());
        assert_eq!((u.made, u.copies, u.first, u.packed, u.ram as usize, u.crc), (true, 0, 0, false, p.as_ref().len(), shapesfile::crc32(p.as_ref())));
        let hand = by_hand((x, y), patch.into(), step.into(), far);
        let back = r.batches(&p);
        assert_eq!(back.iter().map(|b| (b.0, b.2.iter().map(|c| (c.position, c.uv, c.color)).collect::<Vec<_>>())).collect::<Vec<_>>(), hand, "{name:?}");
        let word = |at: usize| u32::from_le_bytes(p.as_ref()[at..at + 4].try_into().unwrap());
        let corners: usize = hand.iter().map(|b| b.1.len()).sum();
        assert_eq!([word(12), word(16), word(20), word(24), word(28)], [u32::from(patch) | u32::from(step) << 8 | u32::from(far) << 16, hand.len() as u32, corners as u32, 32 + 48 * hand.len() as u32, 0]);
        for (k, (_, of)) in hand.iter().enumerate() {
            let real = |i: usize| f32::from_bits(word(32 + 48 * k + 4 * i));
            assert_eq!(([real(3), real(7)], word(32 + 48 * k + 44)), ([4096.0, 1.0], 0));
            for a in 0..3 {
                assert_eq!([real(4 + a), real(8 + a)], [of.iter().map(|c| c.0[a]).fold(f32::MAX, f32::min), of.iter().map(|c| c.0[a]).fold(f32::MIN, f32::max)]);
            }
        }
    }
    let batches = |n: Name| r.batches(&r.payload(r.find(3, n.key(), 0).unwrap(), 0).unwrap()).len();
    assert_eq!([batches(Name::Ground(0, 0, 0, 1, false)), batches(Name::Ground(0, 0, 0, 2, true)), batches(Name::Ground(0, 0, WHOLE, 16, true))], [6, 2, 1], "64 squares of two textures, 16 of none, 4");
}

#[test]
fn the_index_says_of_every_cell_what_it_is_from_afar() {
    let mut f = small();
    land(&mut f, (1, 3));
    let b = taken(&f);
    let r = Read::new(&b).unwrap();
    let at = r.word(164) as usize;
    assert_eq!((at % 16, [0, 4, 8, 12].map(|k| r.word(at + k) as i32)), (0, [-1, 0, 3, 4]));
    for (k, cell) in (0..4i16).flat_map(|y| (-1..2i16).map(move |x| (x, y))).enumerate() {
        let c = &b.as_ref()[at + 16 + 48 * k..][..48];
        if !f.coarse.contains_key(&cell) {
            assert_eq!(c, [0; 48]);
            continue;
        }
        let high: Vec<f32> = c[..18].chunks(2).map(|h| f32::from(i16::from_le_bytes([h[0], h[1]])) * 8.0).collect();
        let all = heights(cell);
        assert_eq!(high, [0, 16, 32].iter().flat_map(|j| [0, 16, 32].map(|i| all[j * SIDE + i])).collect::<Vec<_>>());
        assert_eq!((&c[18..45], &c[45..]), (colors(9).as_flattened(), &[1, 0, 0][..]));
    }
    // A cell of a patch that the index does not know; and one of a unit.
    f.coarse.remove(&(1, 3));
    assert!(refused(&f).contains("the index says nothing"));
    f.patches.retain(|n| !matches!(n, Name::Ground(1, 3, ..)));
    assert!(refused(&f).contains("the index says nothing"));
    // 256 cells in a row, from the first to the last number that a key has room for.
    let mut f = small();
    let one = f.coarse[&(0, 0)];
    f.coarse.extend([((-128, -128), one), ((127, 127), one)]);
    taken(&f);
    f.coarse.insert((128, 0), one);
    assert!(refused(&f).contains("257 cells of ground"));
}

#[test]
fn textures_of_the_ground_at_their_edges() {
    let some = |n: u32| (0..n).map(|t| (t, [t as u16 * 4000, 255, 65535])).collect::<Vec<_>>();
    for n in [1, 15, 16] {
        let mut f = small();
        for t in 2..n {
            f.units.push((Name::Texture(t, 0), picture(16, 16, true, t)));
            f.places.iter_mut().for_each(|p| p.needs.push(Name::Texture(t, 0)));
        }
        let of = near((0, 0), &some(n)).unwrap();
        assert_eq!(of.len(), (16 + 12 * n as usize + 5 * SIDE * SIDE + 680).next_multiple_of(16));
        f.units.iter_mut().find(|u| u.0 == Name::Ground(0, 0, NEAR, 1, false)).unwrap().1 = of;
        taken(&f);
    }
    assert!(near((0, 0), &[]).is_err() && near((0, 0), &some(17)).is_err() && near((0, 0), &[TWO[1], TWO[0]]).is_err() && near((0, 0), &[TWO[0], TWO[0]]).is_err() && near((0, 0), &[(NONE, [1; 3])]).is_err());
    let with = |colors: usize, squares: &[u8]| ground::near(&Near { cell: (0, 0), textures: &TWO, heights: &heights((0, 0)), colors: &vec![[1; 3]; colors], squares: [squares, &[0; 256], &[0; 64], &[0; 16]] });
    assert!(with(1089, &[1; 1024]).is_ok() && with(1089, &[2; 1024]).is_err() && with(1089, &[0; 1023]).is_err() && with(1088, &[0; 1024]).is_err());
    assert!(ground::far((0, 0), &heights((0, 0)), &[[0; 3]; 288]).is_err() && ground::far((0, 0), &[0.0; 289], &[[0; 3]; 289]).is_err());
    let mut high = heights((0, 0));
    high[0] = 262_136.0;
    assert!(ground::far((0, 0), &high, &[[0; 3]; 289]).is_ok() && ground::coarse(&high, &[[0; 3]; 9]).is_ok());
    high[0] = 262_144.0;
    assert!(ground::far((0, 0), &high, &[[0; 3]; 289]).is_err() && ground::coarse(&high, &[[0; 3]; 9]).is_err());
    // What a colour is multiplied by: a texture that is all white shows it by 128 of 255, one as dark as the colour by 128 of 128.
    assert_eq!([1.0, 100.0 / 255.0, 0.5 / 255.0, 0.0].map(ground::factor), [129, 328, 65535, 65535]);
    assert_eq!([255, 100].map(|c: u32| (c * u32::from(ground::factor(c as f32 / 255.0)) + 128) >> 8), [128, 128]);
}

#[test]
fn the_reader_knows_the_ground() {
    let b = taken(&small());
    let r = Read::new(&b).unwrap();
    let find = |n: Name| r.find(n.kind(), n.key(), 0).unwrap();
    let entry = |n: Name| r.word(68) as usize + 32 * find(n) as usize;
    // Changes a number of the file, and says what the reader does.
    let with = |at: usize, v: &[u8]| { let mut c = Bytes::of(b.as_ref()); c.as_mut()[at..at + v.len()].copy_from_slice(v); check::whole(&c) };
    let patch = Name::Ground(0, 0, 5, 2, false);
    let word = |v: u32| v.to_le_bytes();
    // Its flags, bytes, room, what it is made from, copies and checksum.
    for (at, v) in [(2, [0, 0, 0, 0]), (2, [6, 0, 0, 0]), (12, word(64)), (16, word(find(Name::Ground(0, 0, FAR, 1, true)))), (16, word(find(Name::Ground(-1, 0, NEAR, 1, false)))), (16, word(NONE)), (16, word(find(patch))), (20, word(1)), (24, word(1))] {
        let v = if at == 2 { &v[..2] } else { &v[..] };
        assert!(with(entry(patch) + at, v).is_err(), "{at} {v:?}");
    }
    for at in [8, 28] {
        assert!(with(entry(patch) + at, &word(r.word(entry(patch) + at) + 16)).unwrap_err().contains("make"), "{at}");
    }
    // What lies on the disc is not made, and a whole cell not from a unit.
    assert!(with(entry(Name::Ground(0, 0, NEAR, 1, false)) + 2, &[4]).is_err() && with(entry(Name::Texture(0, 0)) + 2, &[6]).is_err());
    assert!(with(entry(Name::Ground(0, 0, WHOLE, 16, true)) + 16, &word(find(Name::Ground(0, 0, FAR, 1, true)))).is_err());
    // The table of the cells: its size, whether a cell is there, and what is nobody's.
    let table = r.word(164) as usize;
    for (at, v) in [(0, 0i32), (8, 1), (8, 0), (8, 257), (12, 0), (12, 200), (0, -129)] {
        assert!(with(table + at, &v.to_le_bytes()).is_err(), "{at} {v}");
    }
    assert!(with(table + 16 + 45, &[0]).is_err() && with(table + 16 + 45, &[2]).is_err() && with(table + 16 + 46, &[1]).is_err() && with(table + 16, &[1]).unwrap_err().contains("make"));
    assert!(with(164, &word(0)).is_err() && with(164, &word(table as u32 + 4)).is_err() && with(164, &word(r.word(8))).is_err());
    // The units: one that names a texture that is not there, a square of a third one, and a byte behind the end.
    let unit = |n: Name, change: &dyn Fn(&mut Vec<u8>)| { let mut f = small(); change(&mut f.units.iter_mut().find(|u| u.0 == n).unwrap().1); written(&f).and_then(|b| check::whole(&b)) };
    let (close, away) = (Name::Ground(0, 0, NEAR, 1, false), Name::Ground(0, 0, FAR, 1, true));
    assert_eq!((unit(close, &|_| {}), unit(away, &|_| {})), (Ok(()), Ok(())));
    let squares = 16 + 24 + 5 * SIDE * SIDE;
    let bad: [(Name, &dyn Fn(&mut Vec<u8>)); 9] = [(close, &|p| p[28] = 9), (close, &|p| p[squares] = 2), (close, &|p| p[squares + 679] = 32), (close, &|p| p[9] = 1), (close, &|p| p[26] = 1), (close, &|p| p[4] = 1), (close, &|p| *p.last_mut().unwrap() = 1), (away, &|p| p[8] = 1), (away, &|p| *p.last_mut().unwrap() = 1)];
    for (k, (n, change)) in bad.into_iter().enumerate() {
        assert!(unit(n, change).is_err(), "{k}");
    }
    // A place that names a patch and not what it is made from: the reader wants both.
    let list = r.units.iter().position(|u| u.kind == 6).unwrap() as u32;
    let entries = Read::entries(&r.payload(list, 0).unwrap());
    let units = &entries[0].units;
    let k = units.iter().position(|&u| r.units[u as usize].kind == 3 && !r.units[u as usize].made).expect("ground near by");
    let u = r.units[list as usize];
    let from = r.copies[u.first as usize].0 as usize * SECTOR;
    let end = r.word(from + 20) as usize - 4 * units.len() + 4 * k;
    let other = (units[k - 1] + 1..units[k + 1]).find(|u| !units.contains(u)).expect("a patch that it does not name");
    let mut c = Bytes::of(b.as_ref());
    for copy in 0..u.copies {
        let from = r.copies[(u.first + copy) as usize].0 as usize * SECTOR;
        c.as_mut()[from + end..from + end + 4].copy_from_slice(&word(other));
    }
    let crc = shapesfile::crc32(&c.as_ref()[from..from + u.ram as usize]);
    c.as_mut()[r.word(68) as usize + 32 * list as usize + 28..][..4].copy_from_slice(&word(crc));
    assert!(check::whole(&c).unwrap_err().contains("not what it is made from"));
}

#[test]
fn the_reader_compares_the_length_of_a_mask_with_the_shape() {
    let b = taken(&small());
    let r = Read::new(&b).unwrap();
    // The first list, whose first place draws a shape of three parts, one of nine, a card and a tile of two.
    let at = r.units.iter().position(|u| u.kind == 6).unwrap() as u32;
    let (u, p) = (r.units[at as usize], r.payload(at, 0).unwrap());
    assert!(!u.packed);
    let first = r.word(r.copies[u.first as usize].0 as usize * SECTOR + 16) as usize + 8;
    let bytes = &p.as_ref()[first..first + 29];
    assert_eq!([bytes[5] >> 4, bytes[12] >> 4, bytes[20], bytes[21], bytes[27] >> 4], [1, 2, 0x1f, 1, 1]);
    let with = |changes: &[(usize, u8)]| {
        let mut c = Bytes::of(b.as_ref());
        let from: Vec<usize> = (0..u.copies).map(|k| r.copies[(u.first + k) as usize].0 as usize * SECTOR).collect();
        for (f, (k, v)) in from.iter().flat_map(|f| changes.iter().map(move |c| (f, c))) {
            c.as_mut()[f + first + k] = *v;
        }
        let crc = shapesfile::crc32(&c.as_ref()[from[0]..from[0] + u.ram as usize]);
        let entry = r.word(68) as usize + 32 * at as usize;
        c.as_mut()[entry + 28..entry + 32].copy_from_slice(&crc.to_le_bytes());
        check::whole(&c)
    };
    assert_eq!(with(&[]), Ok(()));
    let level = |k: usize| bytes[k] & 15;
    for (what, changes) in [
        ("no mask", vec![(5, level(5))]),
        ("a mask of nine bytes", vec![(5, level(5) | 0x90)]),
        // The next use begins a byte sooner or later, so that the sum of all is right.
        ("two bytes for three parts, and one for nine", vec![(5, level(5) | 0x20)]),
        ("one byte for nine parts", vec![(12, level(12) | 0x10)]),
        ("a card of two bytes", vec![(20, 0x2f)]),
        ("a card that is not drawn", vec![(21, 0)]),
        ("two cards in one", vec![(21, 3)]),
        ("a level of seven", vec![(5, 0x17)]),
        ("a level of fourteen", vec![(5, 0x1e)]),
        ("a fourth part of three", vec![(6, 8)]),
    ] {
        assert!(with(&changes).is_err(), "{what}");
    }
}

/// A console walks through the table of a place and the one before it at once, by these numbers.
#[test]
fn what_a_place_names_is_in_order() {
    let b = taken(&small());
    let r = Read::new(&b).unwrap();
    let lists: Vec<u32> = (0..r.units.len() as u32).filter(|&i| r.units[i as usize].kind == 6).collect();
    let p = r.payload(lists[0], 0).unwrap();
    let entry = u32::from_le_bytes(p.as_ref()[16..20].try_into().unwrap()) as usize;
    let end = u32::from_le_bytes(p.as_ref()[20..24].try_into().unwrap()) as usize;
    let e = &Read::entries(&p)[0];
    let kind = |k: usize| r.units[e.units[k] as usize].kind;
    let both = |c: &Bytes, console: &str, says: &str| {
        let (reader, own) = (check::whole(c).unwrap_err(), check::order(&Read::new(c).unwrap()).unwrap_err());
        assert!(reader.starts_with("shapes: ") && reader.contains(console) && own.contains(says), "{reader}; {own}");
    };
    // Two uses of seven bytes change places: a card, and the tile behind it. All else is as it was.
    let uses = entry + 8 + 15..entry + 8 + 29;
    assert_eq!([p.as_ref()[uses.start + 5], p.as_ref()[uses.start + 12] & 0xf0], [0x1f, 0x10]);
    both(&changed(&b, lists[0], &|p| p[uses.clone()].rotate_left(7)), "fall", "fall");
    // Two units change places; and the solid, that nothing asks for, is a second time what stands before it.
    let last = (0..e.units.len()).find(|&k| kind(k) == 4).expect("a solid");
    let at = end - 4 * e.units.len();
    both(&changed(&b, lists[0], &|p| p[at..at + 8].rotate_left(4)), "out of order", "do not rise");
    both(&changed(&b, lists[0], &|p| p.copy_within(at + 4 * last - 4..at + 4 * last, at + 4 * last)), "out of order", "do not rise");
    // A thing with the number of a unit of the ground, in its cell and wherever it is drawn; one more, and it is as before.
    let ground = *e.units.iter().rfind(|&&u| r.units[u as usize].kind == 3).unwrap();
    let home = r.find(5, Name::Cell(-1, 0).key(), 0).unwrap();
    let called = |id: u32| lists.iter().chain([&home]).fold(Bytes::of(b.as_ref()), |c, &unit| changed(&c, unit, &|p| {
        for k in 0..p.len() - 3 {
            if p[k..k + 4] == (FIRST + 1).to_le_bytes() { p[k..k + 4].copy_from_slice(&id.to_le_bytes()) }
        }
    }));
    let most = lists.iter().flat_map(|&l| Read::entries(&r.payload(l, 0).unwrap())).flat_map(|e| e.units).filter(|&u| r.units[u as usize].kind == 3).max().unwrap();
    assert_eq!(check::whole(&called(most + 1)), Ok(()));
    both(&called(ground), "not larger than the units of", "not larger than the units of");
    // The writer sorts, and refuses what it cannot make right.
    let mut f = small();
    f.places.iter_mut().for_each(|p| p.uses.sort_by_key(|u| u.thing));
    assert!(taken(&f).as_ref() == b.as_ref(), "in whatever order they are given");
    for (u, p) in &mut f.units {
        if *u == Name::Cell(-1, 0) { p[24..28].copy_from_slice(&1u32.to_le_bytes()) }
    }
    f.places.iter_mut().flat_map(|p| &mut p.uses).filter(|u| u.thing == FIRST + 1).for_each(|u| u.thing = 1);
    assert!(refused(&f).contains("not larger than the unit"));
}

#[test]
fn each_place_names_the_pictures_of_what_it_draws() {
    let without = |change: &dyn Fn(&mut Place)| { let mut f = small(); change(&mut f.places[2]); written(&f).and_then(|b| check::whole(&b)) };
    assert_eq!(without(&|_| ()), Ok(()));
    let picture = |t: u32, n: &Name| matches!(n, Name::Texture(k, _) if *k == t);
    for t in 0..2 {
        let said = without(&|p| p.needs.retain(|n| !picture(t, n))).unwrap_err();
        assert!(said.contains("does not name"), "{said}");
    }
    let said = without(&|p| p.needs.push(Name::Texture(0, 3))).unwrap_err();
    assert!(said.contains("in two sizes"), "{said}");
}

#[test]
fn show_counts_what_a_console_has_to_hold() {
    // Every place draws a card, parts 0 and 2 of the first shape (2 + 3 batches), three of one batch of the second, and one of the tile; its ground is
    // one batch far away and two near.
    let said = shapesfile::show::show(&taken(&small())).unwrap();
    for (what, count) in [("things or shapes to draw", ["4"; 3]), ("cards to draw", ["1"; 3]), ("batches of the parts to draw", ["9"; 3]), ("batches of the ground", ["7", "7", "3"])] {
        let line = said.lines().find(|l| l.contains(what)).unwrap();
        assert_eq!(line.split_whitespace().rev().take(3).collect::<Vec<_>>(), count, "{line}");
    }
}

#[test]
fn each_place_names_the_ground_under_it() {
    // The place (1, 1) lies in the patch 0 of the cell (0, 0).
    let said = |change: &dyn Fn(&mut Vec<Name>)| { let mut f = small(); let p = f.places.iter_mut().find(|p| p.square == (1, 1)).unwrap(); change(&mut p.needs); written(&f).and_then(|b| check::whole(&b)) };
    let near = |n: &Name| matches!(n, Name::Ground(.., false));
    assert_eq!(said(&|_| ()), Ok(()));
    for other in [None, Some(Name::Ground(0, 0, 1, 4, false)), Some(Name::Ground(-1, 0, 0, 4, false)), Some(Name::Ground(0, 0, 0, 4, true))] {
        let said = said(&|n| { n.retain(|n| !near(n)); n.extend(other) }).unwrap_err();
        assert!(said.contains("the place (1, 1) does not name the ground under it"), "{other:?}: {said}");
    }
    assert_eq!(said(&|n| { n.retain(|n| !near(n)); n.push(Name::Ground(0, 0, 0, 2, false)) }), Ok(()), "whatever its step");
}

/// Law 57.26: the grain of the distant ground changes how bright a dot is, not how bright the land is, and nobody sees where it begins again.
#[test]
fn the_grain_of_distant_ground_keeps_its_light_and_has_no_edge() {
    extern "C" { fn reader_grain(pixels: *mut u8, palette: *mut u32); }
    const SIDE: usize = 64;
    let (mut pixels, mut palette) = ([0u8; SIDE * SIDE / 2], [0u32; 16]);
    unsafe { reader_grain(pixels.as_mut_ptr(), palette.as_mut_ptr()) }
    for c in palette { assert!(c >> 24 == 128 && c & 255 == c >> 8 & 255 && c & 255 == c >> 16 & 255, "{c:08x} is no grey") }
    assert!(palette.windows(2).all(|p| p[0] & 255 < p[1] & 255), "{palette:x?}");
    let at = |x: usize, y: usize| { let i = y % SIDE * SIDE + x % SIDE; f64::from(palette[usize::from(pixels[i / 2] >> (4 * (i % 2)) & 15)] & 255) };
    let all = || (0..SIDE).flat_map(|y| (0..SIDE).map(move |x| (x, y)));
    let mean = all().map(|(x, y)| at(x, y)).sum::<f64>() / (SIDE * SIDE) as f64;
    assert!((mean - 128.0).abs() < 0.5, "the land is {mean} of 128 as bright");
    let much = (all().map(|(x, y)| (at(x, y) - mean).powi(2)).sum::<f64>() / (SIDE * SIDE) as f64).sqrt();
    assert!((6.0..32.0).contains(&much), "{much} of 128 is no grain, or a pattern");
    // From one dot to the next, along each line of the picture and across it: where it begins again as anywhere else.
    for across in [false, true] {
        let step = |k: usize| (0..SIDE).map(|i| if across { (at(i, k + 1) - at(i, k)).abs() } else { (at(k + 1, i) - at(k, i)).abs() }).sum::<f64>();
        let most = (0..SIDE - 1).map(step).fold(0.0, f64::max);
        assert!(step(SIDE - 1) <= most, "its edge: {} where {most} is the most elsewhere", step(SIDE - 1));
    }
}
