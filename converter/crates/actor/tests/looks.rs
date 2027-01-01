//! Clothes that have two sides or lie over each other, on a figure made by formula, and what one sees of them after the reduction: from ahead,
//! from behind and from both sides.

use actor::judge::{camera, game, verdict, Verdict, SIDES};
use actor::lining::GAP;
use actor::reduce::{Body, Group, Vertex};
use actor::{cover, lining};
use gamedata::Transform;
use room::Image;

const SKIN: usize = 0;
const CLOTH: usize = 1;
const LINING: usize = 2;

fn pictures() -> Vec<Image> {
    [[200, 150, 120, 255], [160, 60, 50, 255], [12, 12, 10, 255]].iter().map(|c| Image::from_fn(8, 8, |_, _| *c)).collect()
}

/// One bone, turned, and not where the body is.
fn bones() -> Vec<Transform> {
    vec![Transform { translation: [1.0, 2.0, 60.0], rotation: [0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0], scale: 1.0 }]
}

/// A tube around (0, `y`) between two heights, as thick as `r` says, `columns` around; its outside, or its inside.
fn tube(b: &mut Body, y: f32, from: f32, to: f32, columns: u32, rows: u32, picture: usize, outside: bool, r: impl Fn(f32, f32) -> f32) {
    let first = b.vertices.len() as u32;
    let into = bones()[0].inverse();
    for row in 0..=rows {
        for column in 0..=columns {
            let v = row as f32 / rows as f32;
            // The seam is one place, to the last bit.
            let a = (column % columns) as f32 / columns as f32 * std::f32::consts::TAU;
            let r = r(a, v);
            let position = [r * a.cos(), y + r * a.sin(), from + (to - from) * v];
            let out = if outside { 1.0 } else { -1.0 };
            b.vertices.push(Vertex { position, drawn: position, normal: [a.cos() * out, a.sin() * out, 0.0], uv: [column as f32 / columns as f32, v], color: [1.0; 3], texture: picture, holds: vec![(0, 1.0, into.place(position))], group: Group::Rest, keep: false, shift: [[0.0; 3]; 2], other: None });
        }
    }
    for row in 0..rows {
        for column in 0..columns {
            let (a, c) = (first + row * (columns + 1) + column, first + (row + 1) * (columns + 1) + column);
            let two = [[a, a + 1, c + 1], [a, c + 1, c]];
            b.triangles.extend(if outside { two } else { two.map(|t| [t[0], t[2], t[1]]) });
        }
    }
    b.tri_tags.resize(b.triangles.len(), 0);
}

/// Two legs and a chest with folds, which wants many triangles.
fn figure() -> Body {
    let mut b = Body::default();
    for y in [-5.0, 5.0] { tube(&mut b, y, 0.0, 62.0, 16, 20, SKIN, true, |a, v| 3.5 + v + 0.3 * (3.0 * a + 9.0 * v).sin()) }
    tube(&mut b, 0.0, 62.0, 120.0, 40, 40, SKIN, true, |a, v| 11.0 + 1.5 * (5.0 * a).sin() * (20.0 * v).sin());
    b
}

/// As wide below as a skirt is, its hem torn, or straight if `torn` is 0; `behind`: so much nearer to the middle.
fn skirt(b: &mut Body, picture: usize, outside: bool, behind: f32, torn: f32) {
    let (first, into) = (b.vertices.len(), bones()[0].inverse());
    tube(b, 0.0, 25.0, 66.0, 40, 10, picture, outside, |_, v| 20.0 - 7.0 * v - behind);
    for (i, v) in b.vertices[first..][..41].iter_mut().enumerate() {
        v.position[2] += torn * ((i % 40) as f32 * 2.3).sin();
        v.drawn = v.position;
        v.holds[0].2 = into.place(v.position);
    }
}

fn reduced(mut b: Body, triangles: usize) -> Body {
    b.simplify(triangles, &[bones()], |v| v.position);
    assert!(b.triangles.len() <= triangles, "{}", b.triangles.len());
    b
}

fn seen(before: &Body, after: &Body) -> Verdict {
    let places: Vec<[f32; 3]> = before.vertices.iter().map(|v| v.position).collect();
    let of = |b: &Body, yaw: f32| game(b, &pictures(), &bones(), &bones(), &camera(&places, yaw));
    Verdict::worst(&SIDES.map(|yaw| verdict(&of(before, yaw), &of(after, yaw))))
}

fn cloth(v: &Vertex) -> bool { v.texture != SKIN }

fn count(b: &Body, picture: usize) -> usize { b.triangles.iter().filter(|t| b.vertices[t[0] as usize].texture == picture).count() }

/// 55.26. Nothing is wrong with the same, and little with the same moved by two dots, folds and all; a leg that is not there is gone, and one of another colour is a spot of its size.
#[test]
fn the_judge_sees_a_lost_leg_and_another_colour() {
    let b = figure();
    let leg = 16 * 20 * 2;
    let same = seen(&b, &b);
    assert_eq!((same.gone, same.more, same.other, same.spot), (0.0, 0.0, 0.0, 0.0));
    let mut moved = b.clone();
    let into = bones()[0].inverse();
    moved.vertices.iter_mut().for_each(|v| { v.position[1] += 1.2; v.holds[0].2 = into.place(v.position) });
    let v = seen(&b, &moved);
    assert!(v.gone == 0.0 && v.more == 0.0 && v.spot < 1.0, "{v}");
    let mut lost = b.clone();
    lost.triangles.drain(..leg);
    lost.tri_tags.drain(..leg);
    let v = seen(&b, &lost);
    assert!(v.gone > 10.0 && v.more == 0.0 && seen(&lost, &b).more > 10.0, "{v}");
    let mut other = b.clone();
    let of_leg: Vec<u32> = b.triangles[..leg].iter().flatten().copied().collect();
    of_leg.iter().for_each(|&i| other.vertices[i as usize].texture = LINING);
    let v = seen(&b, &other);
    assert!(v.gone == 0.0 && v.spot > 10.0 && v.dark > 10.0 && v.wrong() == v.other, "{v}");
}

/// 55.24. Outside and inside at the same places have no hem, so a reduction folds them up for nothing, and they have most of the triangles.
/// The first half of this is what was made before, and that the judge sees it.
#[test]
fn a_skirt_of_two_sides_is_not_lost() {
    let mut b = figure();
    skirt(&mut b, CLOTH, true, 0.0, 5.0);
    skirt(&mut b, CLOTH, false, 0.0, 5.0);
    let old = seen(&b, &reduced(b.clone(), 600));
    let mut one = b.clone();
    assert_eq!(lining::one_side(&mut one, &[bones()], GAP, cloth), (0, 800));
    let new = seen(&b, &reduced(one, 600));
    println!("before: {old}; now: {new}");
    // Which triangles go first hangs on the last digit of a sine: on Windows a spot of the wrong colour comes with the hole, on Linux the hole alone.
    assert!(old.gone > 1.0, "the fault is not there: {old}");
    assert!(new.gone < 0.5 && new.spot < 1.0, "{new}");
}

/// 55.24. Only the outside stays, whichever comes first, and nothing is there twice.
#[test]
fn the_outside_of_a_cloth_stays() {
    for behind in [0.0, 1.5] {
        for first in [true, false] {
            let mut b = figure();
            let bare = b.triangles.len();
            for outside in [first, !first] { skirt(&mut b, if outside { CLOTH } else { LINING }, outside, if outside { 0.0 } else { behind }, 0.0) }
            skirt(&mut b, CLOTH, true, 0.0, 0.0);
            let (doubles, inner) = lining::one_side(&mut b, &[bones()], GAP, cloth);
            assert_eq!((doubles, inner), (800, 800), "{behind} behind, the outside first: {first}");
            assert_eq!((count(&b, CLOTH), count(&b, LINING), b.triangles.len(), b.tri_tags.len()), (800, 0, bare + 800, bare + 800));
        }
    }
}

/// 55.24. What is thick has two sides, and so have two cloths that only lie together in one pose; skin is not touched.
#[test]
fn what_is_thick_or_comes_apart_keeps_both_sides() {
    let mut b = figure();
    skirt(&mut b, CLOTH, true, 0.0, 0.0);
    skirt(&mut b, LINING, false, 2.5, 0.0);
    let all = b.triangles.len();
    assert_eq!(lining::one_side(&mut b, &[bones()], GAP, cloth), (0, 0));
    let mut b = figure();
    skirt(&mut b, CLOTH, true, 0.0, 0.0);
    let first = b.vertices.len();
    skirt(&mut b, LINING, false, 1.0, 0.0);
    b.vertices[first..].iter_mut().for_each(|v| v.holds[0].0 = 1);
    let two = |by: f32| { let mut p = bones(); p.push(bones()[0]); p[1].translation[0] += by; p };
    assert_eq!(lining::one_side(&mut b.clone(), &[two(0.0), two(6.0)], GAP, cloth), (0, 0));
    assert_eq!(lining::one_side(&mut b.clone(), &[two(0.0), two(0.0)], GAP, |_| false), (0, 0));
    assert_eq!(b.triangles.len(), all);
    assert_eq!(lining::one_side(&mut b, &[two(0.0)], GAP, cloth), (0, 800));
}

/// 55.25. A dark cloth close under another one: both lose other points, and what is under comes through. Drawn in it does not, and what is
/// seen of it stays where it is. The first half is what was made before.
#[test]
fn what_lies_under_cloth_does_not_come_through() {
    let mut b = Body::default();
    // The lower one is longer: its end is seen.
    tube(&mut b, 0.0, 25.0, 66.0, 40, 10, CLOTH, true, |_, v| 20.0 - 7.0 * v * v);
    tube(&mut b, 0.0, 15.0, 66.0, 32, 13, LINING, true, |_, v| 19.5 - 7.0 * (v * 1.25 - 0.25).powi(2));
    let facing = |v: &Vertex, pose: &[Transform]| gamedata::turn(&pose[0].after(&bones()[0].inverse()).rotation, v.normal);
    let under = cover::under(&b, &bones(), cloth, cloth, facing);
    let plain = reduced(b.clone(), 200);
    let mut drawn = plain.clone();
    cover::draw_in(&mut drawn, &under, &bones());
    let (old, new) = (seen(&b, &plain), seen(&b, &drawn));
    println!("before: {old}; now: {new}; {} places", under.len());
    assert!(old.spot > 5.0, "the fault is not there: {old}");
    assert!(new.spot < 0.5 && new.gone < 0.5, "{new}");
    let mut moved = 0;
    for (a, b) in plain.vertices.iter().zip(&drawn.vertices) {
        let far = actor::maths::length(actor::maths::sub(a.position, b.position));
        let at = actor::shape::at(&b.holds, &bones());
        assert!((0..3).all(|k| (at[k] - b.position[k]).abs() < 1e-3), "its bone has it elsewhere");
        assert!(far == 0.0 || a.texture == LINING && a.position[2] > 25.0 && far <= 5.0, "{far} at {:?}", a.position);
        moved += usize::from(far > 1.0);
    }
    assert!(moved > 5, "{moved}");
}

/// 55.26. A mask, half a shell with a nose and hollows for the eyes, painted outside and dark inside. The first half is what was made before.
#[test]
fn the_inside_of_a_mask_does_not_come_through() {
    let mut b = Body::default();
    for (picture, outside, behind) in [(CLOTH, true, 0.0), (LINING, false, 0.1)] {
        tube(&mut b, 0.0, 108.0, 128.0, 48, 20, picture, outside, |a, v| {
            let at = |y: f32, z: f32, wide: f32| (-((a.sin() - y).powi(2) + (v - z).powi(2)) * wide).exp();
            7.0 * (1.0 - (2.0 * v - 1.0).powi(2) * 0.5) + 2.0 * at(0.0, 0.45, 40.0) - 1.2 * (at(0.4, 0.6, 50.0) + at(-0.4, 0.6, 50.0)) - behind
        });
    }
    // Only what is ahead of the ears.
    b.triangles.retain(|t| t.iter().all(|&i| b.vertices[i as usize].position[0] > -0.01));
    b.tri_tags.truncate(b.triangles.len());
    let places: Vec<[f32; 3]> = b.vertices.iter().map(|v| v.position).collect();
    // Ahead, left and right: from behind one looks into it.
    let outside = |after: &Body| Verdict::worst(&[SIDES[0], SIDES[2], SIDES[3]].map(|yaw| {
        let of = |b: &Body| game(b, &pictures(), &bones(), &bones(), &camera(&places, yaw));
        verdict(&of(&b), &of(after))
    }));
    let old = outside(&reduced(b.clone(), actor::hat::MAX_HAT_TRIS));
    let made = actor::hat::fewer(&b, &pictures(), &bones()[0]);
    let new = outside(&made);
    println!("{} triangles; before: {old}; now: {new}", b.triangles.len());
    assert!(made.triangles.len() <= actor::hat::MAX_HAT_TRIS);
    assert!(old.spot > 5.0, "the fault is not there: {old}");
    assert!(new.spot < 1.0 && new.gone < 1.0, "{new}");
}

/// 55.26. `FNVPS2_GAME=<folder> cargo test --release -p actor --test looks -- --ignored --nocapture`. The player in clothes that lost their
/// skirts, as every people and both men and women, and somebody near by; `FNVPS2_ARMORS=<id,...>`, `FNVPS2_PEOPLE=<id,...>`: others.
#[test]
#[ignore = "needs the game"]
fn nothing_large_is_lost_of_anybody() {
    let game = gamedata::Game::open(std::path::Path::new(&std::env::var("FNVPS2_GAME").expect("FNVPS2_GAME"))).unwrap();
    let people = game.people().unwrap();
    let ids = |name: &str, or: &str| std::env::var(name).unwrap_or(or.into()).split(',').filter(|i| !i.is_empty()).map(String::from).collect::<Vec<_>>();
    let player = actor::Options { crouches: true, closed: false, ..Default::default() };
    let near = actor::Options { triangles: 1616, ..Default::default() };
    let mut all: Vec<(String, gamedata::Person, &actor::Options)> = ids("FNVPS2_PEOPLE", "00104F05").into_iter().map(|id| { let who = people.who(&id).unwrap(); (id, who, &near) }).collect();
    for armor in ids("FNVPS2_ARMORS", "000EE47E,000EE480,000EF1CC,000EE47B") {
        for (race, woman) in [0x19, 0x38E5, 0x38E6, 0x424A].into_iter().flat_map(|r| [(r, false), (r, true)]) {
            all.push((format!("{race:08X} {} {armor}", if woman { "woman" } else { "man" }), gamedata::story::player_wearing(&people, race, woman, u32::from_str_radix(&armor, 16).unwrap()).unwrap(), &player));
        }
    }
    let (next, wrong) = (std::sync::atomic::AtomicUsize::new(0), std::sync::Mutex::new(vec![]));
    std::thread::scope(|s| for _ in 0..4 { s.spawn(|| while let Some((name, who, options)) = all.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
        let (a, _, m, pictures) = actor::beside(&game, who, options).unwrap();
        let v = Verdict::worst(&actor::judge::Judge::new(&m.full, &pictures, &m.still, &m.bind).of(&a, &a.write().unwrap()).unwrap());
        println!("{name}: {v}");
        if v.gone > 2.5 || v.other > 5.0 { wrong.lock().unwrap().push(format!("{name}: {v}")) }
    }); });
    assert!(wrong.lock().unwrap().is_empty(), "{:#?}", wrong.lock().unwrap());
}
