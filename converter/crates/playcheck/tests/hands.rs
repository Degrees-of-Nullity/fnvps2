//! The player's own arms before the own eyes (laws 9.60 to 9.65), in Kilnlight with arms made here, and with a converted game's.

use actor::file::{Actor, Animation, Bone, Corner, Hold, Point};
use kilnlight::rats::more::{PEG_GUN, POKER};
use kilnlight::tale;
use playcheck::aimed::{event, Event};
use playcheck::menus::Page;
use playcheck::playing::{errands, Files, Input, Playing, State, L1, R1, SQUARE};
use playcheck::Aligned;

const PICTURE: f32 = 1.0 / 29.97;

/// Two boxes that hang on what they hold: 13 ways to do it, each a little farther to the right.
fn arms() -> Vec<u8> {
    let mut a = Actor { id: 7, reach: 80.0, ..Default::default() };
    a.bones.push(Bone { parent: None, role: 2, faces: [[0.0; 3]; 2], name: 0, at: [20.0, -8.0, -10.0] });
    for side in [-3.0f32, 3.0] {
        let first = a.points.len();
        for i in 0..8 {
            let at = [if i & 1 == 0 { -25.0 } else { 2.0 }, side + if i & 2 == 0 { -1.5 } else { 1.5 }, if i & 4 == 0 { -6.0 } else { -3.0 }];
            a.points.push(Point { first: Hold { bone: 0, weight: 1.0, at }, second: None, normal: [0.0, 0.0, 1.0], shift: [[0.0; 3]; 2], unlit: false });
        }
        for q in [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]] {
            let c = |i: usize| Corner { point: first + q[i], uv: [0.5; 2], color: [128; 3] };
            a.triangles.extend([(0, [c(0), c(1), c(2)]), (0, [c(0), c(2), c(3)])]);
        }
    }
    a.textures = vec![room::Image::from_fn(8, 8, |_, _| [190, 140, 110, 255]).index(room::Alpha::Opaque)];
    let poses = (0..13).map(|i| vec![([0.0, 0.0, 0.0, 1.0], [20.0, -8.0 - 0.1 * i as f32, -10.0])]).collect();
    a.animations.push(Animation { role: 0, loops: false, rate: 1.0, travel: [0.0; 2], poses });
    a.write().unwrap()
}
/// The same game twice: whose player has arms, and as it was.
fn both() -> (Files, Files, story::Story) {
    let t = tale::make();
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    let armed: Vec<Vec<u8>> = t.looks.iter().map(|l| actor::ward::with_hands(l, &arms())).collect();
    let of = |looks: &[Vec<u8>]| Files::new(&t.story.bytes(), &rooms, &casts, looks).unwrap();
    (of(&armed), of(&t.looks), t.story)
}
fn font() -> Aligned {
    Aligned::new(&roomtool::style::ours().write().unwrap())
}
/// Plays the list in both games at once, step by step, and shows each picture of both.
fn side_by_side(behind: bool, mut see: impl FnMut(&State, &Playing, &Playing)) -> u32 {
    let ((with, without, _), font) = (both(), font());
    let list = errands(tale::ERRANDS);
    let (mut p, mut q) = (Playing::new(&with, &list, Some(&font)), Playing::new(&without, &list, Some(&font)));
    if behind {
        p.from_behind();
        q.from_behind();
    }
    let mut pictures = 0;
    for i in 0..60_000 {

        let (a, b) = (p.step(None, PICTURE).unwrap(), q.step(None, PICTURE).unwrap());
        assert_eq!((a.errand, a.room, a.feet, a.page, a.failed), (b.errand, b.room, b.feet, b.page, b.failed), "picture {i}");
        see(&a, &p, &q);
        pictures += 1;
        if a.failed != 0 || a.errand as usize == list.len() / 12 { break; }
    }
    assert_eq!((p.state().failed, p.state().errand as usize), (0, list.len() / 12));
    assert_eq!(p.digest(), q.digest());
    pictures
}

/// 9.61: arms are in a picture only with a weapon in the hand, seen from the player's own eyes: never from behind, never in a talk. 9.62: the game
/// comes to the same with them and without.
#[test]
fn arms_are_there_only_with_a_weapon_and_only_from_the_eyes() {
    for behind in [false, true] {
        let (mut armed, mut behinds, mut talks) = (0, 0, 0);
        let pictures = side_by_side(behind, |s, p, q| {
            let ([arms, weapon], [none, _]) = (p.before(), q.before());
            assert!(none.is_empty(), "nobody has arms in files without them");
            assert!(!arms.is_empty() || weapon.is_empty(), "a weapon that nobody holds: {s:?}");
            let talk = s.page == Page::Talk as i32;
            assert!(arms.is_empty() || (s.behind == 0 && !talk && p.mirror().is_none()), "{s:?}");
            armed += u32::from(!arms.is_empty());
            behinds += u32::from(s.behind == 1);
            talks += u32::from(talk);
        });
        println!("{pictures} pictures, {armed} with arms, {behinds} from behind, {talks} in talks");
        assert!(talks > 100 && if behind { behinds > 1000 } else { armed > 100 });
    }
}

/// The first of these errands on which the player has both hands free, with that weapon drawn.
fn drawn<'a>(files: &'a Files, list: &[u8], errand: i32, font: &'a Aligned, weapon: story::Form, rounds: &[story::Form]) -> Playing<'a> {
    let mut p = Playing::new(files, list, Some(font));
    while p.step(None, PICTURE).unwrap().errand < errand {}
    p.controls(0);
    rounds.iter().for_each(|&r| p.give(r, 200));
    p.give(weapon, 9);
    for _ in 0..60 { p.step(Some(&Input::default()), PICTURE).unwrap(); }
    if p.fight().weapon != i32::from(weapon) { event(&mut p, Event::Wear, weapon); }
    for _ in 0..60 {
        let held = if p.fight().out == 0 { SQUARE } else { 0 };
        p.step(Some(&Input { held, ..Default::default() }), PICTURE).unwrap();
    }
    p
}
/// Away and drawn, the sights, shots, blows and a guard, loading, going and turning.
fn motions() -> Vec<Input> {
    let hold = |n: usize, held: u16, walk: f32| (0..n).map(move |i| Input { held, pressed: if i == 0 { held } else { 0 }, walk: [0.0, walk], ..Default::default() });
    let mut all: Vec<Input> = hold(20, 0, 0.0).chain(hold(20, L1, 0.0)).chain(hold(25, L1 | R1, 0.0)).chain(hold(20, 0, 1.0)).collect();
    (0..6).for_each(|_| all.extend(hold(3, R1, 0.5).chain(hold(20, 0, 0.0))));
    all.extend(hold(3, SQUARE, 0.0).chain(hold(100, 0, 0.0)).chain(hold(40, R1, 0.0)).chain(hold(30, SQUARE, 0.0)).chain(hold(30, 0, 0.0)));
    all
}
/// Whether a triangle on the screen comes nearer than `far` dots to its middle. What reaches behind the eye is cut where it is 6 units ahead.
fn meets(t: &[[f32; 3]; 3], far: f32) -> bool {
    if t.iter().all(|c| c[2] < 6.0) { return false; }
    let mut cut: Vec<[f32; 2]> = vec![];
    for i in 0..3 {
        let (a, b) = (t[i], t[(i + 1) % 3]);
        let flat = |c: [f32; 3]| [c[0] * c[2], c[1] * c[2], c[2]];
        let (p, q) = (flat(a), flat(b));
        if a[2] >= 6.0 { cut.push([a[0], a[1]]); }
        if (a[2] < 6.0) != (b[2] < 6.0) {
            let k = (6.0 - p[2]) / (q[2] - p[2]);
            cut.push([0, 1].map(|j| (p[j] + (q[j] - p[j]) * k) / 6.0));
        }
    }
    let n = cut.len();
    let side = |i: usize| { let (a, b) = (cut[i], cut[(i + 1) % n]); a[0] * b[1] - a[1] * b[0] };
    let inside = (0..n).all(|i| side(i) > 0.0) || (0..n).all(|i| side(i) < 0.0);
    let near = |i: usize| {
        let (a, b) = (cut[i], cut[(i + 1) % n]);
        let (d, l) = ([b[0] - a[0], b[1] - a[1]], (b[0] - a[0]).hypot(b[1] - a[1]).max(1e-6));
        let k = (-(a[0] * d[0] + a[1] * d[1]) / (l * l)).clamp(0.0, 1.0);
        (a[0] + d[0] * k).hypot(a[1] + d[1] * k)
    };
    inside || (0..n).any(|i| near(i) < far)
}

#[test]
fn a_triangle_meets_the_cross_or_not() {
    let t = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| [[a[0], a[1], 20.0], [b[0], b[1], 20.0], [c[0], c[1], 20.0]];
    assert!(meets(&t([-9.0, -9.0], [9.0, -9.0], [0.0, 30.0]), 1.0), "around it");
    assert!(meets(&t([3.0, -90.0], [3.0, 90.0], [90.0, 0.0]), 4.0) && !meets(&t([5.0, -90.0], [5.0, 90.0], [90.0, 0.0]), 4.0), "beside it");
    // One corner behind the eye: on the screen it goes on downwards, not over the middle.
    assert!(!meets(&[[10.0, -40.0, 20.0], [20.0, -40.0, 20.0], [-600.0, 500.0, -3.0]], 4.0));
}

/// 9.60: arms never come nearer to the cross than 4 dots, with any weapon that a converted game gives the player, whatever is done with it, and
/// for each body that has arms; and no such weapon is seen without them.
/// FNVPS2_FILES=<folder made with --files> cargo test --release -p playcheck --test hands -- --ignored
#[test]
#[ignore = "needs the game's files"]
fn arms_never_cover_the_cross() {
    const ITEMS: usize = 19;
    const WEAPONS: usize = 38;
    let folder = std::path::PathBuf::from(std::env::var("FNVPS2_FILES").expect("FNVPS2_FILES"));
    let read = |name: String| std::fs::read(folder.join(name));
    let story = read("STORY.DAT".into()).unwrap();
    let rooms: Vec<Vec<u8>> = (0..).map_while(|i| read(format!("ROOM{i:02}.DAT")).ok()).collect();
    let casts: Vec<_> = (0..rooms.len()).map(|i| read(format!("CAST{i:02}.DAT")).ok()).collect();
    let looks: Vec<Vec<u8>> = (0..).map_while(|i| read(format!("ME{i:02}.DAT")).ok()).collect();
    let list = playcheck::playing::read_errands(&std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../../tools/opening.errands")).unwrap()).unwrap();
    let half = |at: usize| u16::from_le_bytes([story[at], story[at + 1]]);
    let word = |at: usize| u32::from_le_bytes(story[at..at + 4].try_into().unwrap()) as usize;
    let table = |n: usize, size: usize| (0..word(20 + 8 * n)).map(move |i| word(16 + 8 * n) + size * i);
    let rounds: Vec<u16> = table(ITEMS, 40).filter(|&i| story[i + 12] == 4).map(half).collect();
    let weapons: Vec<(u16, u8)> = table(WEAPONS, 36).filter(|&i| (1..=10).contains(&story[i + 2]) && story[i + 3] & 4 == 0).map(|i| (half(i), story[i + 2])).collect();
    let font = font();
    let (mut kinds, mut over) = ([0u32; 11], std::collections::BTreeMap::<String, (u32, usize)>::new());
    // Every dress of the first body, a few for each weapon.
    let dresses: Vec<Vec<u8>> = actor::ward::read_table(&looks[0]).unwrap().iter().map(|e| actor::ward::pick(&looks[0], e.id).unwrap().to_vec()).filter(|d| actor::ward::hands(d).1.is_some()).collect();
    assert!(dresses.len() > 1);
    for (n, &(form, kind)) in weapons.iter().enumerate() {
        for d in 0..2 {
            let me = vec![dresses[(n * 2 + d) % dresses.len()].clone(); looks.len()];
            let files = Files::new(&story, &rooms, &casts, &me).unwrap();
            let mut p = drawn(&files, &list, 11, &font, form, &rounds);
            for (i, input) in motions().iter().enumerate() {
                p.step(Some(input), PICTURE).unwrap();
                let [arms, weapon] = p.before();
                assert!(!arms.is_empty() || weapon.is_empty(), "{:08X} is held by nobody", p.id(form.into()));
                kinds[kind as usize] += u32::from(!arms.is_empty());
                if arms.iter().any(|t| meets(t, 4.0)) {
                    over.entry(format!("{:08X} of kind {kind}, dress {}", p.id(form.into()), (n * 2 + d) % dresses.len())).or_insert((0, i)).0 += 1;
                }
            }
        }
    }
    println!("{} weapons, {} dresses, pictures with arms by kind {kinds:?}", weapons.len(), dresses.len());
    assert!(over.is_empty(), "pictures with arms on the cross, and the first step: {over:#?}");
    assert!([1, 2, 3, 4, 5, 9, 10].iter().all(|&k: &usize| kinds[k] > 100));
}

/// 9.65: who fights with gloves has one on each hand before the own eyes too, and each goes with its hand.
#[test]
fn a_glove_is_on_each_hand_before_the_eyes() {
    // Arms as above, but with a bone for each hand, right and left.
    let two = {
        let mut a = Actor { id: 7, reach: 80.0, ..Default::default() };
        let at = [[20.0f32, -8.0, -10.0], [18.0, -14.0, -9.0], [18.0, 14.0, -9.0]];
        for (i, name) in [0u8, 14, 10].into_iter().enumerate() { a.bones.push(Bone { parent: None, role: if i == 0 { 2 } else { 0 }, faces: [[0.0; 3]; 2], name, at: at[i] }); }
        for bone in [1usize, 2] {
            let first = a.points.len();
            for c in [[-1.0f32, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 1.0]] {
                a.points.push(Point { first: Hold { bone, weight: 1.0, at: c }, second: None, normal: [0.0, 0.0, 1.0], shift: [[0.0; 3]; 2], unlit: false });
            }
            let c = |i: usize| Corner { point: first + i, uv: [0.5; 2], color: [128; 3] };
            a.triangles.push((0, [c(0), c(1), c(2)]));
        }
        a.textures = vec![room::Image::from_fn(8, 8, |_, _| [190, 140, 110, 255]).index(room::Alpha::Opaque)];
        let poses = (0..13).map(|_| at.iter().map(|p| ([0.0, 0.0, 0.0, 1.0], *p)).collect()).collect();
        a.animations.push(Animation { role: 0, loops: false, rate: 1.0, travel: [0.0; 2], poses });
        a.write().unwrap()
    };
    let mut t = tale::make();
    let gun = kilnlight::rats::PEG_GUN_PART as u8;
    for c in &mut t.casts {
        let models = u32::from_le_bytes(c[20..24].try_into().unwrap()) as usize;
        if models > 0 { c[models + 40..models + 44].copy_from_slice(&[kilnlight::rats::POKER_PART as u8, gun, gun, 0]); }
    }
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    let looks: Vec<Vec<u8>> = t.looks.iter().map(|l| actor::ward::with_hands(l, &two)).collect();
    let files = Files::new(&t.story.bytes(), &rooms, &casts, &looks).unwrap();
    let (font, list) = (font(), errands(tale::ERRANDS));
    let mut p = drawn(&files, &list, tale::OUT as i32, &font, t.story.known_form(POKER).unwrap(), &[]);
    let middle = |t: &[[[f32; 3]; 3]]| -> [f32; 3] {
        // Back from the screen to units.
        let all = t.iter().flatten().map(|c| [c[0] * c[2] / 333.6, c[1] * c[2] / 389.2, c[2]]);
        let n = (t.len() * 3) as f32;
        all.fold([0.0; 3], |s, c| std::array::from_fn(|k| s[k] + c[k] / n))
    };
    let (mut pictures, mut apart) = (0, [[f32::MAX, f32::MIN]; 2]);
    for input in motions() {
        p.step(Some(&input), PICTURE).unwrap();
        let [arms, held] = p.before();
        if held.is_empty() { continue }
        assert_eq!((arms.len(), held.len() % 2), (2, 0), "a pair");
        for side in 0..2 {
            let (hand, glove) = (middle(&arms[side..=side]), middle(&held[held.len() / 2 * side..held.len() / 2 * (side + 1)]));
            let far = (0..3).map(|k| (hand[k] - glove[k]).powi(2)).sum::<f32>().sqrt();
            apart[side] = [apart[side][0].min(far), apart[side][1].max(far)];
        }
        pictures += 1;
    }
    println!("{pictures} pictures, from hand to glove {apart:?}");
    assert!(pictures > 100 && apart.iter().all(|a| a[1] - a[0] < 0.1 && a[1] < 20.0), "{apart:?}");
}

/// 9.63: arms and weapon are one: whatever moves one moves the other, through a shot, the sights, the way up and loading.
#[test]
fn arms_go_where_the_weapon_goes() {
    let ((files, _, story), font) = (both(), font());
    let list = errands(tale::ERRANDS);
    for (weapon, name) in [(PEG_GUN, "gun"), (POKER, "poker")] {
        let form = story.known_form(weapon).unwrap();
        let mut p = drawn(&files, &list, tale::OUT as i32, &font, form, &[]);
        let (mut least, mut most, mut far, mut moved) = (f32::MAX, 0.0f32, 0.0f32, 0);
        let mut last = [0.0; 3];
        for input in motions() {
            p.step(Some(&input), PICTURE).unwrap();
            let [arms, held] = p.before();
            let (Some(a), Some(w)) = (arms.first(), held.first()) else { continue };
            // Back from the screen to units; one of right and up is as wide as the other for this.
            let unit = |c: [f32; 3]| [c[0] * c[2] / 333.6, c[1] * c[2] / 389.2, c[2]];
            let (a, w) = (unit(a[0]), unit(w[0]));
            let apart = (0..3).map(|k| (a[k] - w[k]).powi(2)).sum::<f32>().sqrt();
            (least, most) = (least.min(apart), most.max(apart));
            let step = (0..3).map(|k| (w[k] - last[k]).powi(2)).sum::<f32>().sqrt();
            (far, moved, last) = (far.max(step), moved + u32::from(step > 0.05), w);
        }
        println!("{name}: {least} to {most} apart, moved in {moved} pictures");
        assert!(moved > 60 && most - least < 1.5, "{name}: {least} to {most}");
    }
}
