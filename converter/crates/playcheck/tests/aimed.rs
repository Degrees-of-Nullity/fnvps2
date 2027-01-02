//! Aimed fire (docs/invariants.md, 23) in the yard of Kilnlight with its three rats.

mod squares;
mod walls;

use kilnlight::rats::more::{BOMB, HANDS, PEGS, PEG_GUN, POKER, RATS, RAT_KIND};
use kilnlight::{aim, tale};
use playcheck::aimed::{aimed_at_last, check, check_sized, event, now, queue, shown, Event, Limbs, Now, CHOOSES, DRAWS, LOOKS, OFF, PLAYS};
use playcheck::playing::{errands, Files, Input, Playing, CIRCLE, CROSS, DOWN, L1, L2, L3, LEFT, R1, R2, RIGHT, SELECT, SQUARE, START, TRIANGLE, UP};
use playcheck::Aligned;
use story::aim as aim_table;
use story::small::id;

fn random(seed: &mut u64) -> f32 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    (*seed >> 40) as f32 / 16777216.0
}
fn word(b: &[u8], at: usize) -> usize {
    u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize
}
/// The words written into the drawn quads, each as one string in drawing order.
fn read_quads(q: &[([i32; 4], u32, i32, [i32; 4])], style: &[u8]) -> Vec<String> {
    let u = |at: usize| u32::from_le_bytes(style[at..at + 4].try_into().unwrap()) as usize;
    let font = u(8);
    let mut glyphs = std::collections::BTreeMap::new();
    for size in 0..u(font + 8) {
        let first = font + u(font + u(font + 12) + 16 * size + 8);
        for (c, g) in (32u8..=255).zip(style[first..].chunks(8)) {
            glyphs.entry((u16::from_le_bytes([g[0], g[1]]), g[2])).or_insert((c, i32::from(g[6] as i8)));
        }
    }
    let (mut all, mut end) = (Vec::<String>::new(), (0, 0));
    for &([x, y, _, _], _, texture, [gu, gv, across, _]) in q.iter().filter(|x| x.2 < 2) {
        let Some(&(c, top)) = glyphs.get(&(gu as u16, gv as u8)) else { continue };
        let (x, line) = (x, y - top);
        match all.last_mut().filter(|_| line == end.1 && (end.0 - 3..end.0 + 10).contains(&x)) {
            Some(word) => {
                if x > end.0 + 2 {
                    word.push(' ')
                }
                word.push(char::from(c));
            }
            None => all.push(char::from(c).to_string()),
        }
        end = (x + across * 5 / 4, line);
        let _ = texture;
    }
    all
}

/// 23.10: what passes points nowhere outside; what is cut short never passes.
#[test]
fn a_damaged_table_is_refused_or_harmless() {
    let whole = aim::table().bytes();
    assert_eq!(check(&Aligned::new(&whole)), Ok(()));
    let there = Aligned::new(&whole);
    for size in 0..whole.len() {
        assert!(check_sized(&there, size).is_err(), "cut to {size} of {}", whole.len());
    }
    // One row out of order, a name without an end, and numbers that are none.
    let (weapons, parts) = (word(&whole, 12), word(&whole, 16));
    let (first_part, first_body) = (112 + 16 * weapons, 112 + 16 * weapons + 24 * parts);
    let with = |at: usize, new: &[u8]| {
        let mut b = whole.clone();
        b[at..at + new.len()].copy_from_slice(new);
        check(&Aligned::new(&b))
    };
    for (at, new, what) in [
        (0, &b"AIMX"[..], "another file"), (4, &[3, 0, 0, 0], "another version"), (12, &[0xff; 4], "more weapons than there can be"), (24, &f32::NAN.to_le_bytes(), "no number"),
        (28, &101.0f32.to_le_bytes(), "a chance above all"), (60, &[2, 0, 0, 0], "a view that there is not"), (64, &f32::NAN.to_le_bytes(), "a broken limb without a number"), (112, &[0xff; 4], "weapons out of order"), (116, &f32::INFINITY.to_le_bytes(), "a cost without end"),
        (first_part, &[b'a'; 16], "a name without an end"), (first_part, &[0], "no name"), (first_part + 16, &[101], "a part above 100"), (first_part + 17, &[0], "a part of no size"), (first_part + 18, &[24], "a condition that is none"), (first_part + 20, &[0], "a part that nothing breaks"),
        (first_body, &[0xff; 4], "bodies out of order"), (first_body + 4, &[0xff; 2], "parts outside"), (first_body + 6, &[0], "a body without parts"), (first_body + 6, &[9], "too many parts"),
        (first_body + 7, &[41], "too many bones"), (first_body + 8, &[8], "a bone of a part that is not there"), (first_body + 47, &[0], "a bone that is not there"),
    ] {
        assert!(with(at, new).is_err(), "{what} passes");
    }
    let (mut seed, mut passed) = (5u64, 0);
    for _ in 0..200_000 {
        let mut b = whole.clone();
        for _ in 0..1 + (random(&mut seed) * 3.0) as usize {
            let at = (random(&mut seed) * b.len() as f32) as usize;
            b[at] = (random(&mut seed) * 256.0) as u8;
        }
        if check(&Aligned::new(&b)).is_err() {
            continue;
        }
        passed += 1;
        let (weapons, parts, bodies) = (word(&b, 12), word(&b, 16), word(&b, 20));
        assert!(112 + weapons * 16 + parts * 24 + bodies * 48 <= b.len());
        for body in b[112 + weapons * 16 + parts * 24..].chunks(48).take(bodies) {
            let (first, many, bones) = (usize::from(u16::from_le_bytes([body[4], body[5]])), usize::from(body[6]), usize::from(body[7]));
            assert!(many <= 8 && first + many <= parts && bones <= 40);
            assert!(body[8..].iter().enumerate().all(|(k, &p)| p == 255 || (k < bones && usize::from(p) < many)), "{body:?}");
        }
    }
    assert!((1_000..190_000).contains(&passed), "{passed} of 200,000 pass");
}

/// The table names every bone of every body that Kilnlight has, and its weapons are the story's.
#[test]
fn everybody_here_can_be_aimed_at() {
    let (t, table) = (tale::make(), aim::table());
    for w in &table.weapons {
        assert!(t.story.items.iter().any(|i| i.kind == 1 && t.story.forms[usize::from(i.form)].id == w.id), "{w:?}");
    }
    for a in [kilnlight::clay::person(&kilnlight::clay::ANSA), kilnlight::clay::person(&kilnlight::clay::HELPER), kilnlight::clay::cat(), kilnlight::clay::rat()] {
        let b = table.bodies.iter().find(|b| b.id == a.id).expect("a body");
        assert_eq!(b.of.len(), a.bones.len(), "{:x}", a.id);
        let head = b.parts.iter().position(|p| p.name == "Head").unwrap();
        assert!(a.bones.iter().zip(&b.of).all(|(bone, &of)| (bone.role == 1) == (usize::from(of) == head)), "{:x}: the head", a.id);
    }
}

const PICTURE: f32 = 1.0 / 29.97;

struct Set {
    files: Files,
    story: story::Story,
    walls: Vec<[[f32; 3]; 3]>,
}
/// The yard, changed as wanted; with the table for aimed fire or without.
fn set_of(change: impl FnOnce(&mut story::Story), more: &[[[f32; 3]; 3]], table: Option<aim_table::File>) -> Set {
    let mut t = tale::make();
    change(&mut t.story);
    let mut solid = t.rooms[1].collision.triangles.clone();
    solid.extend(more);
    t.rooms[1].collision = room::Collision::build(&solid).unwrap();
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    let bytes = t.story.bytes();
    let walls = t.rooms[1].collision.triangles.clone();
    Set { files: Files::new(&table.map_or(bytes.clone(), |a| a.behind(bytes)), &rooms, &casts, &t.looks).unwrap(), story: t.story, walls }
}
fn set() -> Set {
    set_of(|_| (), &[], Some(aim::table()))
}
/// Rats that a hundred shots do not kill, a gun with 200 pegs in it, and somebody who may shoot for ever.
fn patient(s: &mut story::Story) {
    let form = |s: &story::Story, id: u32| s.known_form(id).unwrap();
    let (rat, gun) = (form(s, RAT_KIND), form(s, PEG_GUN));
    s.persons.iter_mut().find(|p| p.form == rat).unwrap().health = 30_000;
    s.items.iter_mut().find(|i| i.form == gun).unwrap().rounds = 200;
}
impl Set {
    fn f(&self, id: u32) -> story::Form {
        self.story.known_form(id).unwrap()
    }
    /// Plays to where the rats are awake and the player has just come into the yard.
    fn yard(&self) -> Playing<'_> {
        let mut p = Playing::new(&self.files, &errands(tale::ERRANDS), None);
        p.quick().told = 0xff; // what is said once has its own tests; here other notes would wait behind it
        while p.step(None, PICTURE).unwrap().errand < tale::OUT as i32 {}
        while p.step(Some(&Input::default()), PICTURE).unwrap().room == 0 {}
        rest(&mut p, 30, PICTURE);
        p
    }
    fn rats(&self) -> [story::Form; 3] {
        RATS.map(|r| self.f(r))
    }
    /// Turns until this one is in the middle of the picture.
    fn face(&self, p: &mut Playing, who: story::Form) {
        for _ in 0..60 {
            let (s, at) = (p.state(), p.walker(who).unwrap().0);
            let a = (at[1] - s.feet[1]).atan2(at[0] - s.feet[0]) - s.yaw;
            p.step(Some(&Input { look: [(-a.sin() * 2.0).clamp(-1.0, 1.0), ((-0.1 - s.pitch) * 2.0).clamp(-1.0, 1.0)], ..Default::default() }), PICTURE).unwrap();
        }
    }
}
/// Points come back at once, so that one opens it again and again.
fn quick() -> aim_table::File {
    let mut t = aim::table();
    t.rules.back = 2.0;
    t
}
const HEALTH: i32 = 16;
const AGILITY: i32 = 10;
const GUNS: i32 = 41;
/// Of the page; `play::Page`.
const NO_PAGE: i32 = 0;
const PAUSE: i32 = 2;
const AIM: i32 = 18;
fn press(p: &mut Playing, pressed: u16, dt: f32) -> Now {
    p.step(Some(&Input { pressed, held: pressed, ..Default::default() }), dt).unwrap();
    now(p)
}
/// So many pictures without a button.
fn rest(p: &mut Playing, pictures: i32, dt: f32) {
    for _ in 0..pictures {
        press(p, 0, dt);
    }
}
/// From the player's head to there is neither a wall nor somebody else. The point may lie on the far side of the one that is meant, who may lean through a wall: what
/// counts is what comes first.
fn clear(set: &Set, p: &Playing, at: [f32; 3], whom: story::Form) {
    let eye = p.state().head;
    let to = [0, 1, 2].map(|k| at[k] - eye[k]);
    let far = to.iter().map(|v| v * v).sum::<f32>().sqrt();
    let dir = to.map(|v| v / far);
    let (wall, first) = (walls::first_wall(&set.walls, eye, dir), p.skins(eye, dir, 0).unwrap_or(f32::INFINITY));
    assert!(wall > first || wall > far - 0.5, "a wall {wall} away before {far}, from {eye:?} to {at:?}");
    let skin = p.skins(eye, dir, whom).unwrap_or(f32::INFINITY);
    assert!(skin > first || skin > far - 0.5, "somebody else is before the point: {skin} of {far}, from {eye:?} to {at:?}, {:?}", set.rats().map(|r| (r == whom, p.walker(r), p.enemy(r))));
}
/// L2, and waits until everybody is looked at. None: it did not open.
fn opens(p: &mut Playing) -> Option<Now> {
    let mut n = press(p, L2, PICTURE);
    for _ in 0..70 {
        if n.state == OFF || (n.state == CHOOSES && n.looked == n.count) {
            break;
        }
        n = press(p, 0, PICTURE);
    }
    (n.state == CHOOSES && n.who != 0).then_some(n)
}

/// 23.1: the errands of Kilnlight, and fights with any buttons but that one, on a disc with the table and on one without: the same state to the last bit.
/// The limbs of this table take no harm: what breaks changes every fight (21.23).
#[test]
fn who_never_presses_it_plays_the_same_game() {
    let whole = || {
        let mut t = aim::table();
        (t.limbs.mine, t.limbs.falls) = (0.0, 0.0);
        t.bodies.iter_mut().flat_map(|b| &mut b.parts).for_each(|p| p.limb = 0);
        Some(t)
    };
    let (with, without) = (set_of(|_| (), &[], whole()), set_of(|_| (), &[], None));
    let (long, long_without) = (set_of(patient, &[], whole()), set_of(patient, &[], None));
    let list = errands(tale::ERRANDS);
    let mut games = [&with, &without].map(|s| {
        let mut p = Playing::new(&s.files, &list, None);
        p.lock_option(Some(false)); // 24.8: compare disc with/without AIMD under free aim
        p
    });
    let mut end = 0;
    for i in 0..40_000 {
        let s = games.each_mut().map(|p| p.step(None, PICTURE).unwrap());
        assert_eq!(s[0].errand, s[1].errand);
        assert!(games[0].story_state() == games[1].story_state(), "picture {i}, errand {}", s[0].errand);
        end = s[0].errand;
        if end as usize == tale::ERRANDS.len() {
            break;
        }
    }
    assert_eq!(end as usize, tale::ERRANDS.len(), "the list does not end");
    assert_eq!(games[0].digest(), games[1].digest());
    let mut shots = 0;
    for seed in 0..6u64 {
        let mut r = seed * 977 + 5;
        let mut games = [long.yard(), long_without.yard()];
        games.iter_mut().for_each(|p| { p.lock_option(Some(false)); p.give(long.f(PEGS), 500); });
        let mut input = Input::default();
        for i in 0..3_000 {
            if i % 15 == 0 {
                input.walk = [random(&mut r) * 1.6 - 0.8, random(&mut r) * 1.6 - 0.8];
                input.look = [random(&mut r) * 1.6 - 0.8, random(&mut r) * 0.6 - 0.3];
                input.held = [SQUARE, L1, L1 | R1, R1, R1, 0][(random(&mut r) * 6.0) as usize];
                games.iter_mut().for_each(|p| p.set_value(HEALTH, 100_000.0));
            }
            input.pressed = if random(&mut r) < 0.15 { [R1, R1, R1, R1, SQUARE, UP, LEFT, RIGHT, CROSS, L3, TRIANGLE, R2, CIRCLE, CIRCLE, CIRCLE, DOWN][(random(&mut r) * 16.0) as usize] } else { 0 };
            if random(&mut r) < 0.003 {
                input.pressed = START; // not the book: it has one page more with the table, and the same buttons do something else there
            }
            let given = Input { held: input.held | input.pressed, ..input };
            games.iter_mut().for_each(|p| assert_eq!(p.step(Some(&given), PICTURE).unwrap().failed, 0));
            assert!(games[0].story_state() == games[1].story_state(), "seed {seed}, picture {i}");
        }
        shots += games[0].fight().shots;
    }
    assert!(shots > 50, "{shots} shots");
}

/// 23.2, 23.4, 23.8 and half of 23.7, and "who is gone is left out" (V-5): every shot that leaves was queued with the number that was shown, and of thousands as many hit as those numbers say; each costs what it was to
/// cost and one peg; a hit hurts the one that was chosen, a miss never; and nothing stands between when it leaves.
#[test]
fn shots_hit_as_often_as_was_shown_and_whom_was_meant() {
    let set = set_of(patient, &[], Some(quick()));
    let (me, pegs) = (set.f(id::ME), set.f(PEGS));
    let (mut rolls, mut hits, mut sum, mut below, mut left_out) = (0, 0, 0.0f64, 0, 0);
    let (mut harm, mut times) = ([0.0f64; 2], [0.0f64; 2]); // of the head and of the rest
    for seed in 0..12u64 {
        let mut r = seed * 7919 + 11;
        let mut p = set.yard();
        p.give(pegs, 3_000);
        press(&mut p, R1, PICTURE);
        for _ in 0..90 {
            press(&mut p, SQUARE, PICTURE);
            press(&mut p, 0, 0.1);
        }
        for round in 0..90 {
            p.set_value(GUNS, 10.0 + random(&mut r) * 80.0);
            // Any distance: beside a rat, or as far as the yard goes.
            let rat = set.rats()[(random(&mut r) * 3.0) as usize];
            if round % 6 == 0 {
                let at = p.walker(rat).unwrap().0;
                let (a, far) = (random(&mut r) * 6.3, 40.0 + random(&mut r).powi(2) * 700.0);
                p.put([(at[0] + a.cos() * far).clamp(-600.0, 300.0), (at[1] + a.sin() * far).clamp(-500.0, 200.0), at[2]]);
            }
            p.set_value(HEALTH, 100_000.0);
            set.face(&mut p, rat);
            if p.fight().loaded < 30 {
                press(&mut p, SQUARE, 0.1);
                rest(&mut p, 40, 0.1);
            }
            let Some(mut n) = opens(&mut p) else { rest(&mut p, 20, 0.1); continue };
            let mut shown = vec![];
            for _ in 0..24 {
                let b = [R1, R1, R1, UP, DOWN, LEFT, RIGHT][(random(&mut r) * 7.0) as usize];
                let before = n;
                n = press(&mut p, b, PICTURE);
                assert_eq!(n.state, CHOOSES);
                if n.queued > before.queued {
                    let c = before.chance[before.part as usize];
                    assert!(c > 0.0 && c <= 95.0, "a hidden part is queued: {before:?}");
                    shown.push((before.who, before.part, 1, c));
                }
            }
            assert_eq!(queue(&p), shown);
            assert!(shown.len() as f32 * 20.0 <= n.points + 0.01, "{} shots for {} points", shown.len(), n.points);
            if shown.is_empty() {
                press(&mut p, L2, PICTURE);
                continue;
            }
            n = press(&mut p, CROSS, PICTURE);
            let (points, loaded, rolled) = (n.points, p.fight().loaded, n.rolls);
            let mut after = points; // when it ends they come back at once
            while n.state == PLAYS {
                let (before, health, shots) = (n, set.rats().map(|w| p.enemy(w).1), p.fight().shots);
                n = press(&mut p, [0, R1, CROSS, L1, TRIANGLE, CIRCLE, LEFT][(random(&mut r) * 7.0) as usize], 0.1);
                if n.state == PLAYS {
                    after = n.points;
                }
                if n.next > before.next && n.rolls == before.rolls {
                    left_out += n.next - before.next;
                }
                if n.rolls == before.rolls {
                    continue;
                }
                let shot = shown[before.next as usize];
                assert_eq!((n.rolls - before.rolls, p.fight().shots - shots), (1, 1));
                assert!((n.sum - before.sum - shot.3).abs() < 0.2, "rolled at {}, shown was {}", n.sum - before.sum, shot.3);
                let meant = set.rats().iter().position(|w| i32::from(*w) == shot.0).unwrap();
                let hurt = p.enemy(set.rats()[meant]).1 < health[meant];
                assert_eq!(hurt, n.hits > before.hits, "seed {seed}, round {round}");
                if hurt {
                    // The head counts double, so what a hit costs says which part it struck.
                    let k = usize::from(shot.1 == 0);
                    harm[k] += f64::from(health[meant] - p.enemy(set.rats()[meant]).1);
                    times[k] += 1.0;
                }
                // Nothing stands before the point that was aimed at, by the measure of the test.
                let (at, _) = aimed_at_last(&p, set.rats()[meant], shot.1).unwrap();
                clear(&set, &p, at, set.rats()[meant]);
                sum += f64::from(shot.3);
                below += i32::from(shot.3 < 80.0);
            }
            let left = n.rolls - rolled;
            assert_eq!(loaded - p.fight().loaded, left);
            assert!((points - after - left as f32 * 20.0).abs() < 0.01, "{left} shots cost {}", points - after);
        }
        let n = now(&p);
        rolls += n.rolls;
        hits += n.hits;
        assert!(p.count(me, pegs) >= 0);
    }
    let (told, came) = (sum / f64::from(rolls), 100.0 * f64::from(hits) / f64::from(rolls));
    println!("{rolls} shots, {below} of them below 80 %: {told:.2} % told, {came:.2} % came, {left_out} left out");
    let double = (harm[1] / times[1]) / (harm[0] / times[0]);
    println!("{times:?} hits on the rest and the head, which costs {double:.2} times as much");
    assert!(times[1] > 100.0 && (1.8..2.2).contains(&double));
    assert!(rolls > 2_000 && below > 300, "too little to say so");
    // Four times the error that chance leaves.
    assert!((told - came).abs() < 4.0 * 50.0 / f64::from(rolls).sqrt(), "{told} % told, {came} % came");
}

/// Beside the rats, wounds healed, the gun in the hand and full, and one of them in front.
fn ready(set: &Set, p: &mut Playing, whom: story::Form) {
    p.set_value(HEALTH, 100_000.0);
    if p.fight().loaded < 12 {
        p.give(set.f(PEGS), 400);
        press(p, SQUARE, 0.1);
        rest(p, 40, 0.1);
    }
    set.face(p, whom);
}
fn armed(set: &Set) -> Playing<'_> {
    let mut p = set.yard();
    p.give(set.f(PEGS), 400);
    press(&mut p, R1, PICTURE);
    p.put([-120.0, -80.0, 0.0]); // who is not near enough to be noticed is no enemy yet
    rest(&mut p, 60, PICTURE);
    p
}
/// Brings it into that state, or not. PLAYS: with so many shots.
fn into(set: &Set, p: &mut Playing, state: i32, shots: i32) -> bool {
    let rat = set.rats()[0];
    ready(set, p, rat);
    if state == DRAWS {
        // Put away first.
        for _ in 0..20 {
            p.step(Some(&Input { held: SQUARE, ..Default::default() }), PICTURE).unwrap();
        }
        rest(p, 30, PICTURE);
        return press(p, L2, PICTURE).state == DRAWS;
    }
    let mut n = press(p, L2, PICTURE);
    while n.state == LOOKS && state != LOOKS {
        n = press(p, 0, PICTURE);
    }
    if state == PLAYS {
        for _ in 0..shots {
            press(p, R1, PICTURE);
        }
        n = press(p, CROSS, PICTURE);
    }
    if n.state != state {
        println!("into {state}: {n:?} {:?} {:?} rat {:?}", p.fight(), p.state().feet, p.walker(rat));
    }
    n.state == state
}

/// 23.5, and "nothing queued, nothing plays" (V-8): while one looks for somebody and chooses, whatever is pressed, not one byte of the story's state changes, and nobody moves.
/// CROSS without a shot and START do nothing.
#[test]
fn nothing_changes_while_one_chooses() {
    let set = set_of(patient, &[], Some(quick()));
    let (mut pictures, mut queued) = (0, 0);
    for seed in 0..6u64 {
        let mut r = seed * 31 + 3;
        let mut p = armed(&set);
        for _ in 0..40 {
            let whom = set.rats()[(random(&mut r) * 3.0) as usize];
            ready(&set, &mut p, whom);
            let mut n = press(&mut p, L2, PICTURE);
            if n.state != LOOKS {
                rest(&mut p, 15, 0.1);
                continue;
            }
            n = press(&mut p, 0, PICTURE); // the picture in which it opened went on to its end
            let (before, stood, fight) = (p.story_state().to_vec(), set.rats().map(|r| p.walker(r)), p.fight());
            for _ in 0..60 {
                let b = [0, R1, R1, UP, DOWN, LEFT, RIGHT, CIRCLE, START, SELECT, SQUARE, TRIANGLE, L1, R2, L3, CROSS][(random(&mut r) * 16.0) as usize];
                if n.state < LOOKS || (b == CROSS && n.queued > 0) || (b == CIRCLE && n.queued == 0) {
                    continue;
                }
                let rays = p.fight().rays;
                let input = Input { walk: [random(&mut r) * 2.0 - 1.0, 1.0], look: [random(&mut r) * 2.0 - 1.0, 0.5], held: b | L1, pressed: b };
                p.step(Some(&input), 0.02 + random(&mut r) * 0.05).unwrap();
                n = now(&p);
                assert!(n.state == LOOKS || n.state == CHOOSES || n.state == OFF, "{n:?} after {b}");
                assert!(p.story_state() == before, "seed {seed}: button {b} changes the state");
                assert_eq!((stood, fight.shots, fight.loaded), (set.rats().map(|r| p.walker(r)), p.fight().shots, p.fight().loaded));
                assert!(n.state == OFF || n.page == AIM);
                assert!(p.fight().rays - rays <= 8, "{} lines in a picture", p.fight().rays - rays);
                pictures += 1;
                queued = queued.max(n.queued);
            }
            press(&mut p, L2, PICTURE);
            assert_eq!(now(&p).state, OFF);
        }
    }
    assert!(pictures > 3_000 && queued > 2, "{pictures} pictures, {queued} at most in the queue");
}

/// 23.6: "another weapon ends it" (V-9), "a box ends it" (V-10), a talk, a seat and death: in the very next picture, in each state, whenever they come; and "all is given back"
/// (V-11): the view is the player's own again, and they walk as fast as before.
#[test]
fn whatever_happens_ends_it_at_once() {
    let set = set_of(patient, &[], Some(quick()));
    let me = set.f(id::ME);
    let mut p = armed(&set);
    let walks = |p: &mut Playing| {
        p.put([-60.0, -40.0, 0.0]);
        let mut fast = 0.0f32;
        for _ in 0..10 {
            let from = p.state().feet;
            set.rats().iter().enumerate().for_each(|(i, &r)| p.hold(r, [-560.0, -480.0 + 60.0 * i as f32, 0.0]));
            p.step(Some(&Input { walk: [0.0, 1.0], ..Default::default() }), PICTURE).unwrap();
            let to = p.state().feet;
            fast = fast.max((to[0] - from[0]).hypot(to[1] - from[1]));
        }
        fast
    };
    ready(&set, &mut p, set.rats()[0]);
    walks(&mut p);
    let mut fast = [None; 2]; // by whether the weapon is out: that makes slower
    let mut seen = std::collections::BTreeMap::new();
    for state in [DRAWS, LOOKS, CHOOSES, PLAYS] {
        for (what, form, undo) in [(Event::Box, 0, Event::BoxCloses), (Event::Talk, set.rats()[2], Event::TalkEnds), (Event::Wear, set.f(POKER), Event::Wear), (Event::Sits, 1, Event::Sits)] {
            for later in [0, 1, 2, 5, 9, 14, 20, 30] {
                if !into(&set, &mut p, state, 4) || (0..later).any(|_| press(&mut p, 0, PICTURE).state != state) {
                    press(&mut p, L2, PICTURE);
                    rest(&mut p, 40, 0.1);
                    continue;
                }
                let shots = p.fight().shots;
                event(&mut p, what, form);
                let n = press(&mut p, 0, PICTURE);
                assert_eq!((n.state, p.fight().shots), (OFF, shots), "{what:?}, {later} pictures into state {state}");
                event(&mut p, undo, if what == Event::Wear { set.f(PEG_GUN) } else { 0 });
                rest(&mut p, 8, 0.1);
                let (n, s) = (now(&p), p.state());
                assert_eq!((n.state, n.page, n.closer), (OFF, NO_PAGE, 0.0));
                assert_eq!(n.yaw, s.yaw);
                ready(&set, &mut p, set.rats()[0]);
                walks(&mut p);
                let now_fast = walks(&mut p);
                let fast = *fast[p.fight().out as usize].get_or_insert_with(|| {
                    // The same in a game in which it was never pressed.
                    let mut other = armed(&set);
                    if p.fight().out == 0 {
                        (0..20).for_each(|_| assert_eq!(other.step(Some(&Input { held: SQUARE, ..Default::default() }), PICTURE).unwrap().failed, 0));
                        rest(&mut other, 30, PICTURE);
                    }
                    assert_eq!(other.fight().out, p.fight().out);
                    walks(&mut other);
                    walks(&mut other)
                });
                assert!((now_fast - fast).abs() < 0.03 * fast && fast > 1.0, "{now_fast} units, before {fast}: {what:?} in {state}, {later} later, {:?} {:?}", p.fight(), p.state());
                *seen.entry((state, what as i32)).or_insert(0) += 1;
            }
        }
    }
    assert!(seen.len() == 16 && seen.values().sum::<i32>() > 40, "{seen:?}");
    // Death at half speed: the player comes back, and all is as it was.
    let mut p = armed(&set);
    let died = p.deaths();
    assert!(into(&set, &mut p, PLAYS, 4));
    p.hurt(1_000_000.0);
    let n = press(&mut p, 0, PICTURE);
    assert_eq!(n.state, OFF);
    while p.deaths() == died {
        assert_eq!(press(&mut p, L2, 0.1).state, OFF);
    }
    rest(&mut p, 20, 0.1);
    assert_eq!((now(&p).state, now(&p).closer), (OFF, 0.0));
    assert!(p.count(me, set.f(PEG_GUN)) > 0);
}

/// 23.6 again, with any buttons at any moment and with whatever else may happen: no state lasts longer than it may, points and rounds never fall below nothing, and the page is up
/// exactly while one chooses.
#[test]
fn it_is_over_in_time_whatever_is_pressed() {
    let set = set_of(patient, &[], Some(quick()));
    let (mut counts, mut most) = ([0; 5], [0.0f32; 5]);
    for seed in 0..10u64 {
        let mut r = seed * 977 + 41;
        let mut p = armed(&set);
        let (mut state, mut lasted, mut box_open) = (OFF, 0.0f32, 0);
        for i in 0..4_000 {
            let n = now(&p);
            if i % 40 == 0 {
                p.set_value(HEALTH, 100_000.0);
                p.set_value(AGILITY, 1.0 + (random(&mut r) * 10.0).floor());
                if p.fight().spare < 20 {
                    p.give(set.f(PEGS), 50);
                }
            }
            if box_open > 0 {
                box_open -= 1;
                if box_open == 0 {
                    event(&mut p, Event::BoxCloses, 0);
                }
            } else if state != LOOKS && state != CHOOSES && random(&mut r) < 0.006 {
                match (random(&mut r) * 5.0) as i32 {
                    0 => (event(&mut p, Event::Box, 0), box_open = 10).0,
                    1 if state != OFF => event(&mut p, Event::Wear, set.f(POKER)),
                    2 => p.give(set.f(PEGS), -p.fight().spare - 3),
                    _ => event(&mut p, Event::Wear, set.f(PEG_GUN)),
                }
            } else if random(&mut r) < 0.03 {
                event(&mut p, Event::NotReady, 0);
            }
            let b = if n.page == PAUSE { if random(&mut r) < 0.1 { START } else { 0 } } else if n.state == OFF && random(&mut r) < 0.1 { L2 } else if random(&mut r) < 0.4 { [0, 0, R1, R1, R1, CROSS, L2, LEFT, RIGHT, UP, DOWN, CIRCLE, SQUARE, START, L1, TRIANGLE][(random(&mut r) * 16.0) as usize] } else { 0 };
            if n.state == OFF && i % 300 == 0 {
                p.put([-120.0, -80.0, 0.0]);
            }
            let dt = 1.0 / (24.0 + random(&mut r) * 36.0);
            let (s, rat) = (p.state(), p.walker(set.rats()[i / 300 % 3]).unwrap().0);
            let look = if i % 300 < 10 { [0.6, 0.0] } else { [(-((rat[1] - s.feet[1]).atan2(rat[0] - s.feet[0]) - s.yaw).sin() * 2.0).clamp(-1.0, 1.0), 0.0] };
            p.step(Some(&Input { pressed: b, held: b, look, ..Default::default() }), dt).unwrap();
            let n = now(&p);
            assert!(n.points >= 0.0 && p.fight().loaded >= 0 && p.count(set.f(id::ME), set.f(PEGS)) >= 0, "{} points, {:?}", n.points, p.fight());
            // In the picture in which it opens, and in that in which the shots begin, the page before is still up.
            let first = n.state != state && !(n.state == CHOOSES && state == LOOKS);
            let right = if n.state == LOOKS || n.state == CHOOSES { n.page == AIM } else if n.state == PLAYS { n.page == NO_PAGE } else { n.page != AIM };
            assert!(right || first, "seed {seed}, picture {i}: {n:?} after {state}");
            lasted = if n.state == state { lasted + dt } else { 0.0 };
            state = n.state;
            counts[state as usize] += 1;
            most[state as usize] = most[state as usize].max(lasted);
        }
    }
    println!("pictures in each state {counts:?}, seconds at most {most:?}");
    assert!(counts.iter().all(|&c| c > 100), "{counts:?}");
    assert!(most[DRAWS as usize] <= 2.1 && most[LOOKS as usize] <= 12.0 / 24.0 && most[PLAYS as usize] <= 60.0, "{most:?}");
}

/// START while the shots leave ends it, and the pause is there; while one chooses it does nothing (above).
#[test]
fn start_ends_it_and_pauses() {
    let set = set_of(patient, &[], Some(quick()));
    let mut p = armed(&set);
    for later in 14..25 { // for half a second after CROSS nothing hears it, as after every page
        assert!(into(&set, &mut p, PLAYS, 4));
        if (0..later).any(|_| press(&mut p, 0, PICTURE).state != PLAYS) {
            break;
        }
        let points = now(&p).points;
        let n = press(&mut p, START, PICTURE);
        assert_eq!((n.state, n.page), (OFF, PAUSE), "after {later} pictures");
        assert!((n.points - points).abs() < 0.01, "the rest of the queue costs nothing");
        rest(&mut p, 5, 0.1);
        press(&mut p, START, PICTURE);
        rest(&mut p, 20, 0.1);
        assert_eq!(now(&p).page, NO_PAGE);
    }
}

/// "Looks again before it opens" (V-2) and "drawing has an end" (V-3).
#[test]
fn it_opens_only_with_somebody_there() {
    let set = set_of(patient, &[], Some(quick()));
    let mut p = armed(&set);
    // The weapon is away; while it is drawn all of them die.
    assert!(into(&set, &mut p, DRAWS, 0));
    set.rats().iter().for_each(|&r| p.kill(r));
    let mut n = press(&mut p, 0, PICTURE);
    while n.state == DRAWS {
        n = press(&mut p, 0, PICTURE);
    }
    assert_eq!((n.state, n.page), (OFF, NO_PAGE), "{n:?}");
    // And without anybody it does not begin.
    assert_eq!(press(&mut p, L2, PICTURE).state, OFF);

    // The weapon does not come into the hand: over after two seconds, for each rate of pictures.
    for dt in [1.0 / 60.0, PICTURE, 0.05] {
        let mut p = armed(&set);
        assert!(into(&set, &mut p, DRAWS, 0));
        let mut waited = 0.0;
        while now(&p).state == DRAWS {
            event(&mut p, Event::NotReady, 0);
            press(&mut p, 0, dt);
            waited += dt;
            assert!(waited < 2.2, "still drawing");
        }
        assert!(waited > 1.8, "{waited}");
        assert_eq!(now(&p).state, OFF);
    }
}

/// "A shot waits for so long only" (V-4): a weapon that cannot shoot any more costs neither points nor rounds, and it ends.
#[test]
fn a_shot_that_cannot_leave_is_dropped() {
    let set = set_of(patient, &[], Some(quick()));
    let mut p = armed(&set);
    assert!(into(&set, &mut p, PLAYS, 3));
    let (points, loaded, many) = (now(&p).points, p.fight().loaded, queue(&p).len() as f32);
    assert!(many > 1.0);
    let mut waited = 0.0;
    while now(&p).state == PLAYS {
        event(&mut p, Event::NotReady, 0);
        p.set_value(HEALTH, 100_000.0);
        press(&mut p, 0, PICTURE);
        waited += PICTURE;
        assert!(waited < 60.0, "it waits for ever");
    }
    assert!((waited - many * 2.0 - 0.9).abs() < 0.6, "{many} shots, {waited} s");
    assert_eq!(p.fight().loaded, loaded);
    assert!((now(&p).points - points).abs() < 4.0);
}

/// The short line of our own on the display: a shot did not leave because somebody was hidden (`menu::TOLD_SHUT`).
const SHUT: i32 = 14 << 8 | 7;

/// "A shut line is waited for so long only" (V-13), a second of the slow world for the whole queue, and "what does not leave is told" (V-14): whoever steps behind something
/// when "go" has been pressed is shot at when they come out again; if they do not, that is said, and it costs nothing. Who dies there is not waited for.
#[test]
fn a_shot_waits_for_who_is_hidden_and_says_so() {
    let (x, y) = (-250.0, -300.0);
    let (a, b, c, d) = ([x, y - 60.0, 0.0], [x, y + 60.0, 0.0], [x, y + 60.0, 150.0], [x, y - 60.0, 150.0]);
    let set = set_of(patient, &[[a, b, c], [a, c, d], [a, c, b], [a, d, c]], Some(quick()));
    let (free, hidden) = ([x + 50.0, y, 0.0], [x - 70.0, y, 0.0]);
    let rat = set.rats()[0];
    for dt in [1.0 / 60.0, PICTURE, 0.05] {
        // Hidden for so many seconds of the clock from the press on, and whether it dies there.
        for (away, dies) in [(0.0, false), (2.0, false), (99.0, false), (99.0, true)] {
            let mut p = armed(&set);
            set.rats()[1..].iter().for_each(|&r| p.kill(r));
            p.put([x + 130.0, y, 0.0]);
            p.hold(rat, free);
            ready(&set, &mut p, rat);
            p.hold(rat, free);
            assert!(into_with(&mut p, 3, dt), "{:?}", now(&p));
            let (was, loaded) = (now(&p), p.fight().loaded);
            assert_eq!(queue(&p).len(), 3);
            let (mut lasted, mut waited) = (0.0, false);
            while now(&p).state == PLAYS {
                p.set_value(HEALTH, 100_000.0);
                p.hold(rat, if lasted < away { hidden } else { free });
                if dies && lasted > 0.6 && p.enemy(rat).1 > 0.0 {
                    p.kill(rat);
                }
                press(&mut p, 0, dt);
                lasted += dt;
                waited |= now(&p).state == PLAYS && now(&p).rolls == was.rolls && lasted > 1.0;
                assert!(lasted < 30.0, "it waits for ever");
            }
            let n = now(&p);
            let said = n.told == SHUT;
            println!("{dt:.3} hidden for {away} s, dies {dies}: {} shots in {lasted:.1} s, said {said}, lost {:?}", n.rolls - was.rolls, n.lost);
            match (away < 99.0, dies) {
                (true, _) => assert!(n.rolls - was.rolls == 3 && !said && (away == 0.0 || waited), "they leave"),
                (_, false) => assert!(n.rolls == was.rolls && said && n.lost[2] == 3 && (2.5..4.5).contains(&lasted), "none leaves, and it is said: {n:?} after {lasted}"),
                _ => assert!(n.rolls == was.rolls && !said && n.lost[0] == 3 && lasted < 2.5, "nobody is left to wait for: {n:?} after {lasted}"),
            }
            if away == 99.0 {
                assert!(p.fight().loaded == loaded && n.points >= was.points, "what did not leave cost something");
            }
        }
    }
}
/// L2, so many times R1 and CROSS.
fn into_with(p: &mut Playing, shots: i32, dt: f32) -> bool {
    let mut n = press(p, L2, dt);
    while n.state == LOOKS {
        n = press(p, 0, dt);
    }
    (0..shots).for_each(|_| _ = press(p, R1, dt));
    press(p, CROSS, dt).state == PLAYS
}

/// On the page R1 says nothing when it cannot: the word beside it is grey, and a line of text would only be read when the page is gone.
#[test]
fn nothing_is_said_of_a_press_that_was_grey() {
    let set = set_of(patient, &[], Some(aim::table()));
    let mut p = armed(&set);
    let rat = set.rats()[0];
    ready(&set, &mut p, rat);
    p.give(set.f(PEGS), -p.fight().spare);
    rest(&mut p, 200, 0.05); // no line is shown any more
    ready(&set, &mut p, rat);
    let before = now(&p).told;
    assert!(opens(&mut p).is_some());
    for _ in 0..20 {
        press(&mut p, R1, PICTURE); // more than points reach
    }
    let n = now(&p);
    assert!(n.queued > 1 && n.queued < 20, "{n:?}");
    assert_eq!(n.told, before);
    press(&mut p, L2, PICTURE);
    rest(&mut p, 5, PICTURE);
    assert_eq!(now(&p).told, before, "said when the page is gone");
}

/// "Points are asked again" (V-6): what lent agility runs out while the queue plays. The shots that the points no longer reach are dropped, unspent.
#[test]
fn points_are_asked_again_when_a_shot_begins() {
    let set = set_of(patient, &[], Some(quick()));
    let mut dropped = 0;
    for less in 1..10 {
        for after in 0..4 {
            let mut p = armed(&set);
            p.set_value(AGILITY, 10.0);
            rest(&mut p, 20, 0.1);
            assert!(into(&set, &mut p, PLAYS, 4));
            let many = queue(&p).len() as i32;
            let mut n = now(&p);
            while n.rolls < after && n.state == PLAYS {
                n = press(&mut p, 0, PICTURE);
            }
            p.set_value(AGILITY, 10.0 - less as f32);
            while n.state == PLAYS {
                p.set_value(HEALTH, 100_000.0);
                n = press(&mut p, 0, PICTURE);
                assert!(n.points >= 0.0);
            }
            // All that was there then: 65 and 3 for each point of agility.
            assert!(n.rolls as f32 * 20.0 <= n.all.max(after as f32 * 20.0) + 0.01, "{} shots with {} points", n.rolls, n.all);
            dropped += many - n.rolls;
        }
    }
    assert!(dropped > 0, "nothing had to be dropped");
}

/// "Rounds are counted by what one takes" (V-7).
#[test]
fn a_weapon_that_takes_two_rounds_is_counted_so() {
    let two = |s: &mut story::Story| {
        patient(s);
        let gun = s.known_form(PEG_GUN).unwrap();
        s.items.iter_mut().find(|i| i.form == gun).unwrap().rounds = 5;
        s.weapons.iter_mut().find(|w| w.item == gun).unwrap().uses = 2;
    };
    let set = set_of(two, &[], Some(quick()));
    let mut p = set.yard();
    p.give(set.f(PEGS), 100);
    press(&mut p, R1, PICTURE);
    rest(&mut p, 60, 0.1);
    press(&mut p, SQUARE, 0.1);
    rest(&mut p, 40, 0.1);
    let loaded = p.fight().loaded;
    p.put([-120.0, -80.0, 0.0]);
    set.face(&mut p, set.rats()[0]);
    p.set_value(HEALTH, 100_000.0);
    opens(&mut p).expect("somebody is there");
    for _ in 0..6 {
        press(&mut p, R1, PICTURE);
    }
    assert_eq!(queue(&p).len() as i32, loaded / 2, "{loaded} rounds");
    let before = now(&p).rolls;
    press(&mut p, CROSS, PICTURE);
    let mut waited = 0;
    while now(&p).state == PLAYS {
        press(&mut p, 0, PICTURE);
        waited += 1;
        assert!(waited < 1_000);
    }
    assert!(now(&p).rolls - before <= loaded / 2 && p.fight().loaded >= 0);
}

/// 23.7: what has a chance can be seen from the player's head, and what cannot be seen has none; behind low walls and with one before the other. Asked with the test's own lines.
#[test]
fn a_hidden_part_shows_nothing() {
    // Three low walls in the yard: the lower half of a rat, or all of it, is behind them.
    let wall = |x: f32, y: f32, high: f32| {
        let (a, b, c, d) = ([x, y - 60.0, 0.0], [x, y + 60.0, 0.0], [x, y + 60.0, high], [x, y - 60.0, high]);
        [[a, b, c], [a, c, d], [a, c, b], [a, d, c]]
    };
    let walls: Vec<_> = [wall(-350.0, -200.0, 14.0), wall(-250.0, -300.0, 25.0), wall(-380.0, -60.0, 40.0)].concat();
    let set = set_of(patient, &walls, Some(quick()));
    let (mut free, mut hidden, mut r) = (0, 0, 77u64);
    let mut p = armed(&set);
    for _ in 0..500 {
        let rat = set.rats()[(random(&mut r) * 3.0) as usize];
        let at = p.walker(rat).unwrap().0;
        let (a, far) = (random(&mut r) * 6.3, 50.0 + random(&mut r) * 400.0);
        p.put([(at[0] + a.cos() * far).clamp(-600.0, 300.0), (at[1] + a.sin() * far).clamp(-500.0, 200.0), at[2]]);
        ready(&set, &mut p, rat);
        let mut n = press(&mut p, L2, PICTURE);
        if n.state != LOOKS {
            rest(&mut p, 15, 0.1);
            continue;
        }
        for _ in 0..8 {
            n = press(&mut p, 0, PICTURE);
        }
        let eye = p.state().head;
        for who in set.rats() {
            for part in 0..8 {
                let Some((at, chance)) = aimed_at_last(&p, who, part) else { continue };
                if n.state == CHOOSES && chance > 0.0 {
                    clear(&set, &p, at, who);
                    free += 1;
                    continue;
                }
                let to = [0, 1, 2].map(|k| at[k] - eye[k]);
                let far = to.iter().map(|v| v * v).sum::<f32>().sqrt();
                let dir = to.map(|v| v / far);
                // The test's own walls let a line along an edge through: so a little to every side, too.
                let beside = [[0.0; 3], [0.003, 0.0, 0.003], [-0.003, 0.0, 0.003], [0.0, 0.003, -0.003], [0.0, -0.003, -0.003]];
                let wall = beside.iter().map(|b| walls::first_wall(&set.walls, eye, [0, 1, 2].map(|k| dir[k] + b[k]))).fold(f32::INFINITY, f32::min);
                let before = wall.min(p.skins(eye, dir, who).unwrap_or(f32::INFINITY));
                let thing = p.strike(eye, dir, far, set.f(id::ME), 0.0).0 == 2; // a jar
                assert!(thing || before < far + 0.5, "nothing hides part {part}, and it shows nothing: {before} of {far}, {chance} {} {:?}", n.state, p.strike(eye, dir, far, set.f(id::ME), 0.0));
                hidden += 1;
            }
        }
        press(&mut p, L2, PICTURE);
        press(&mut p, 0, PICTURE);
    }
    println!("{free} parts could be hit, {hidden} were hidden");
    assert!(free > 500 && hidden > 200, "{free} free, {hidden} hidden");
}

/// The third rat fights nobody by itself, the others bite only the player, and the gun sends five at once.
fn calm(s: &mut story::Story) {
    patient(s);
    let (kind, third) = (s.known_form(RAT_KIND).unwrap(), s.known_form(RATS[2]).unwrap());
    let friend = s.define(9_901, story::Kind::Person, s.persons.len());
    let rat = s.persons.iter().find(|p| p.form == kind).unwrap().clone();
    s.persons.push(story::Person { form: friend, aggression: 0, assistance: 0, ..rat });
    s.persons.iter_mut().find(|p| p.form == kind).unwrap().aggression = 1; // or they would bite each other
    s.placed.iter_mut().find(|p| p.form == third).unwrap().base = friend;
    let gun = s.known_form(PEG_GUN).unwrap();
    s.weapons.iter_mut().find(|w| w.item == gun).unwrap().pellets = 5;
}

/// 23.11: who is no enemy is not in the list, and no aimed shot hurts them: neither a miss nor a pellet, however near they stand.
#[test]
fn a_friend_is_never_hit() {
    let set = set_of(calm, &[], Some(quick()));
    let [foe, _, friend] = set.rats();
    let (mut misses, mut r) = (0, 5u64);
    let mut p = armed(&set);
    let health = p.enemy(friend).1;
    for i in 0..900 {
        if i % 300 == 299 {
            p = armed(&set); // the one that is shot at does not live longer than about 450 rounds
        }
        p.set_value(GUNS, 0.0);
        p.enemies(foe);
        let (a, at) = (random(&mut r) * 6.3, p.walker(foe).unwrap().0);
        p.put([(at[0] + a.cos() * 350.0).clamp(-600.0, 300.0), (at[1] + a.sin() * 350.0).clamp(-500.0, 200.0), at[2]]);
        ready(&set, &mut p, foe);
        // All round the one that is meant, from right beside to where a miss goes.
        let at = p.walker(foe).unwrap().0;
        let (a, far) = (random(&mut r) * 6.3, 25.0 + random(&mut r) * 60.0);
        p.hold(friend, [at[0] + a.cos() * far, at[1] + a.sin() * far, at[2]]);
        let Some(mut n) = opens(&mut p) else { rest(&mut p, 15, 0.1); continue };
        assert_ne!(n.who, i32::from(friend));
        for b in [R1, RIGHT, R1, RIGHT, R1, DOWN, R1] {
            n = press(&mut p, b, PICTURE);
            assert_ne!(n.who, i32::from(friend));
        }
        let before = (n.rolls, n.hits);
        press(&mut p, CROSS, PICTURE);
        while now(&p).state == PLAYS {
            press(&mut p, 0, PICTURE);
            p.set_value(HEALTH, 100_000.0);
            assert_eq!(p.enemy(friend), (0, health), "the friend is hit: {:?}, {:?}", now(&p), p.fight());
        }
        n = now(&p);
        misses += n.rolls - before.0 - (n.hits - before.1);
    }
    assert!(misses > 200, "{misses} misses");
}

/// 23.6: exiting aimed fire from behind restores `behind.far` and eye on the very first picture.
#[test]
fn behind_view_stands_back_immediately_after_exit() {
    let set = set_of(patient, &[], Some(quick()));
    let mut p = armed(&set);
    press(&mut p, R2, PICTURE);
    rest(&mut p, 40, PICTURE); // settle at BEHIND_FAR = 108.0
    let before = p.state();
    assert!(before.behind == 1 && (before.far - 108.0).abs() < 0.01, "{before:?}");
    let eye_dist = |a: [f32; 3], b: [f32; 3]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();

    // Exit CHOOSES via L2 cancel and CIRCLE cancel.
    for cancel in [L2, CIRCLE] {
        ready(&set, &mut p, set.rats()[0]);
        rest(&mut p, 5, PICTURE);
        let pre = p.state();
        assert!((pre.far - 108.0).abs() < 0.01);
        assert!(opens(&mut p).is_some());
        let n = press(&mut p, cancel, PICTURE);
        assert_eq!(n.state, OFF);
        let post = p.state();
        assert!((post.far - pre.far).abs() < 0.01, "cancel {cancel}: far={} before={}", post.far, pre.far);
        assert!(eye_dist(post.eye, pre.eye) < 0.05, "cancel {cancel}: eye={:?} before={:?}", post.eye, pre.eye);
    }

    // Exit CHOOSES via external Box event.
    ready(&set, &mut p, set.rats()[0]);
    rest(&mut p, 5, PICTURE);
    let pre = p.state();
    assert!(opens(&mut p).is_some());
    event(&mut p, Event::Box, 0);
    assert_eq!(press(&mut p, 0, PICTURE).state, OFF);
    let post = p.state();
    assert!((post.far - pre.far).abs() < 0.01, "box exit: far={} before={}", post.far, pre.far);
    event(&mut p, Event::BoxCloses, 0);
    rest(&mut p, 5, PICTURE);

    // Exit PLAYS when queue ends.
    assert!(into(&set, &mut p, PLAYS, 1));
    while now(&p).state == PLAYS {
        press(&mut p, 0, PICTURE);
    }
    let post_play = p.state();
    assert!((post_play.far - 108.0).abs() < 0.5, "plays exit: far={}", post_play.far);

    // Exit LOOKS via TOLD_NOBODY when enemies vanish during LOOKS.
    let mut p2 = armed(&set);
    press(&mut p2, R2, PICTURE);
    rest(&mut p2, 40, PICTURE);
    ready(&set, &mut p2, set.rats()[0]);
    let pre2 = p2.state();
    assert_eq!(press(&mut p2, L2, PICTURE).state, LOOKS);
    set.rats().iter().for_each(|&r| p2.kill(r));
    let mut n = now(&p2);
    for _ in 0..10 {
        if n.state == OFF { break; }
        n = press(&mut p2, 0, PICTURE);
    }
    assert_eq!(n.state, OFF);
    let post2 = p2.state();
    assert!((post2.far - pre2.far).abs() < 0.01, "looks nobody exit: far={} before={}", post2.far, pre2.far);
    assert!(eye_dist(post2.eye, pre2.eye) < 0.05, "looks nobody exit: eye={:?} before={:?}", post2.eye, pre2.eye);
}

/// 23.6: entering aimed fire (`LOOKS`) and starting queued shots (`PLAYS` before `film()`)
/// keeps the view from before (`behind` or `eyes`), and `from press -> table` / `from CROSS -> first shot`
/// change view at most once.
#[test]
fn behind_view_never_flashes_eyes_entering_or_starting_aimed_fire() {
    let set = set_of(patient, &[], Some(quick()));
    let view_changes = |trace: &[bool]| trace.windows(2).filter(|w| w[0] != w[1]).count();
    for start_behind in [true, false] {
        let mut p = armed(&set);
        if start_behind {
            press(&mut p, R2, PICTURE);
            rest(&mut p, 40, PICTURE); // settle at BEHIND_FAR = 108.0
        }
        ready(&set, &mut p, set.rats()[0]);
        let pre = p.state();
        assert_eq!(pre.behind != 0, start_behind);
        if start_behind {
            assert!((pre.far - 108.0).abs() < 0.01, "{pre:?}");
        } else {
            assert_eq!(pre.far, 0.0);
        }

        // Press L2 -> track view across all LOOKS frames until CHOOSES.
        let mut enter_views = vec![pre.far > 20.0];
        let mut n = press(&mut p, L2, PICTURE);
        assert_eq!(n.state, LOOKS);
        let looks0 = p.state();
        assert!((looks0.far - pre.far).abs() < 0.01, "start_behind={start_behind} LOOKS flashed: far={} before={}", looks0.far, pre.far);
        enter_views.push(looks0.far > 20.0);
        for _ in 0..10 {
            if n.state == CHOOSES { break; }
            n = press(&mut p, 0, PICTURE);
            let s = p.state();
            if n.state == LOOKS {
                assert!((s.far - pre.far).abs() < 0.01, "start_behind={start_behind} LOOKS dropped: far={} before={}", s.far, pre.far);
            }
            enter_views.push(s.far > 20.0);
        }
        assert_eq!(n.state, CHOOSES);
        assert!(view_changes(&enter_views) <= 1, "start_behind={start_behind} enter view_changes={enter_views:?}");

        // Queue one shot and press CROSS -> track view from CROSS until first shot roll (or end of PLAYS).
        // `film()` chooses the shot camera immediately on CROSS (it may cut eyes -> behind once for AIM_BEHIND),
        // so from behind PLAYS frame 0 stays at 108.0, and in both views the camera changes at most once.
        press(&mut p, R1, PICTURE);
        let mut play_views = vec![start_behind];
        let mut n = press(&mut p, CROSS, PICTURE);
        assert_eq!(n.state, PLAYS);
        let plays0 = p.state();
        if start_behind {
            assert!((plays0.far - pre.far).abs() < 0.01, "start_behind=true PLAYS frame 0 flashed: far={} before={}", plays0.far, pre.far);
        }
        play_views.push(plays0.far > 20.0);
        let rolls0 = n.rolls;
        for _ in 0..40 {
            if n.state != PLAYS || n.rolls > rolls0 { break; }
            n = press(&mut p, 0, PICTURE);
            play_views.push(p.state().far > 20.0);
        }
        assert!(view_changes(&play_views) <= 1, "start_behind={start_behind} play view_changes={play_views:?}");
    }
}

/// 23.6: when the first enemies looked at are hidden behind a wall, `LOOKS` runs for more
/// than one picture and must keep the prior view on every single `LOOKS` picture.
#[test]
fn aimed_fire_looks_with_first_enemy_hidden_keeps_prior_view() {
    let (x, y) = (-250.0, -300.0);
    let (a, b, c, d) = ([x, y - 50.0, 0.0], [x, y + 50.0, 0.0], [x, y + 50.0, 150.0], [x, y - 50.0, 150.0]);
    let set = set_of(patient, &[[a, b, c], [a, c, d], [a, c, b], [a, d, c]], Some(quick()));
    let [rat0, rat1, rat2] = set.rats();
    let mut p = armed(&set);
    p.put([x + 220.0, y, 0.0]);
    p.hold(rat0, [x - 70.0, y - 10.0, 0.0]); // behind wall, nearest to crosshair
    p.hold(rat2, [x - 70.0, y + 10.0, 0.0]); // also behind wall (forces multi-frame LOOKS)
    p.hold(rat1, [x + 40.0, y + 120.0, 0.0]); // visible to the side
    press(&mut p, R2, PICTURE);
    rest(&mut p, 40, PICTURE);
    set.face(&mut p, rat0);
    let pre = p.state();
    assert!(pre.behind == 1 && (pre.far - 108.0).abs() < 0.01, "{pre:?}");
    let mut n = press(&mut p, L2, PICTURE);
    assert_eq!(n.state, LOOKS);
    let mut looks_frames = 0;
    for _ in 0..10 {
        if n.state != LOOKS { break; }
        looks_frames += 1;
        let s = p.state();
        assert!((s.far - pre.far).abs() < 0.01, "LOOKS frame {looks_frames} dropped view: far={} before={}", s.far, pre.far);
        n = press(&mut p, 0, PICTURE);
    }
    assert!(looks_frames >= 2, "expected multi-frame LOOKS with hidden first enemies, got {looks_frames}");
    assert_eq!(n.state, CHOOSES);
}

/// 23.6: pressing L2 while L1 zoom is held must not drop `closer` to 0 during `LOOKS`.
#[test]
fn aimed_fire_looks_with_l1_held_keeps_zoom() {
    let set = set_of(patient, &[], Some(quick()));
    let mut p = armed(&set);
    ready(&set, &mut p, set.rats()[0]);
    for _ in 0..20 {
        p.step(Some(&Input { held: L1, ..Default::default() }), PICTURE).unwrap();
    }
    let pre = now(&p);
    assert!(pre.closer > 0.2, "expected L1 zoom active before L2, got {}", pre.closer);
    p.step(Some(&Input { pressed: L2, held: L1 | L2, ..Default::default() }), PICTURE).unwrap();
    let looks = now(&p);
    assert_eq!(looks.state, LOOKS);
    assert!(looks.closer >= pre.closer * 0.99, "L1 zoom dropped during LOOKS: {} -> {}", pre.closer, looks.closer);
}

/// 23.6: entering `LOOKS` from `behind` when nobody remains leaves again with zero view change.
#[test]
fn aimed_fire_looks_with_nobody_there_never_changes_view() {
    let set = set_of(patient, &[], Some(quick()));
    let mut p = armed(&set);
    press(&mut p, R2, PICTURE);
    rest(&mut p, 40, PICTURE);
    ready(&set, &mut p, set.rats()[0]);
    let pre = p.state();
    assert!(pre.behind == 1 && (pre.far - 108.0).abs() < 0.01, "{pre:?}");
    let mut n = press(&mut p, L2, PICTURE);
    assert_eq!(n.state, LOOKS);
    let s0 = p.state();
    assert!((s0.far - pre.far).abs() < 0.01, "LOOKS frame 0 changed view: far={} before={}", s0.far, pre.far);
    set.rats().iter().for_each(|&r| p.kill(r));
    for frame in 1..=10 {
        if n.state == OFF { break; }
        n = press(&mut p, 0, PICTURE);
        let s = p.state();
        assert!((s.far - pre.far).abs() < 0.01, "frame {frame} (state={}) changed view: far={} before={}", n.state, s.far, pre.far);
    }
    assert_eq!(n.state, OFF);
}

/// 23.9: enemies nearer than 150 units count as in view whenever ahead > 0, in both eye and behind view.
#[test]
fn close_enemy_to_the_side_is_found_in_both_views() {
    let set = set_of(patient, &[], Some(quick()));
    let [rat0, rat1, rat2] = set.rats();
    for behind in [false, true] {
        let mut p = armed(&set);
        if behind {
            press(&mut p, R2, PICTURE);
            rest(&mut p, 40, PICTURE);
        }
        p.kill(rat1);
        p.kill(rat2);
        p.put([-120.0, -80.0, 0.0]);
        ready(&set, &mut p, rat0);
        let s = p.state();
        let (fx, fy) = (s.yaw.cos(), s.yaw.sin());
        let (rx, ry) = (s.yaw.sin(), -s.yaw.cos());
        // Near (<150 u), barely ahead (15 u), far to the side (85 u -> well outside horizontal FOV): must be found.
        p.hold(rat0, [s.feet[0] + fx * 15.0 + rx * 85.0, s.feet[1] + fy * 15.0 + ry * 85.0, s.feet[2]]);
        let found = opens(&mut p);
        assert!(found.is_some_and(|n| n.who == i32::from(rat0)), "behind={behind}: close side enemy not found: {found:?}");
        press(&mut p, L2, PICTURE);
        // Behind the player (ahead = -15 u) at close distance: must NOT be found.
        p.hold(rat0, [s.feet[0] - fx * 15.0 + rx * 85.0, s.feet[1] - fy * 15.0 + ry * 85.0, s.feet[2]]);
        assert_eq!(press(&mut p, L2, PICTURE).state, OFF, "behind={behind}: enemy behind player must not be found");
        // Farther than 150 u to the side (180 u side, 15 u ahead): must NOT be found.
        p.hold(rat0, [s.feet[0] + fx * 15.0 + rx * 180.0, s.feet[1] + fy * 15.0 + ry * 180.0, s.feet[2]]);
        assert_eq!(press(&mut p, L2, PICTURE).state, OFF, "behind={behind}: far side enemy must not be found");
    }
}

/// In the frame aimed fire opens, `weapon_step`, `use`, and `tick` must not run (`L2+R1` keeps last round, `L2+CROSS` leaves door alone).
#[test]
fn opening_frame_ignores_simultaneous_fire_and_use() {
    let one_round = |s: &mut story::Story| {
        patient(s);
        let gun = s.known_form(PEG_GUN).unwrap();
        s.items.iter_mut().find(|i| i.form == gun).unwrap().rounds = 1;
    };
    let set = set_of(one_round, &[], Some(quick()));
    let mut p = armed(&set);
    ready(&set, &mut p, set.rats()[0]);
    assert_eq!(p.fight().loaded, 1);
    let shots = p.fight().shots;
    let n = press(&mut p, L2 | R1, PICTURE);
    assert!(n.state == LOOKS || n.state == CHOOSES, "expected aimed fire open, got {n:?}");
    assert_eq!((p.fight().loaded, p.fight().shots), (1, shots), "L2+R1 must not fire the last round on opening frame");
    let n2 = press(&mut p, 0, PICTURE);
    assert!(n2.state == CHOOSES && p.fight().loaded == 1, "must enter CHOOSES with round intact: {n2:?} loaded={}", p.fight().loaded);
    press(&mut p, L2, PICTURE);

    // Stand directly facing DOOR_BACK in yard with a rat close ahead (<150 u), press L2 | CROSS together.
    let set2 = set_of(patient, &[], Some(quick()));
    let mut p2 = armed(&set2);
    let [rat0, rat1, rat2] = set2.rats();
    p2.kill(rat1);
    p2.kill(rat2);
    p2.put([kilnlight::yard::HALF_X - 45.0, 0.0, 0.0]);
    for _ in 0..40 {
        let s = p2.state();
        let diff = -s.yaw;
        let turn = if diff.cos() < 0.0 { 1.0 } else { (-diff.sin() * 2.0).clamp(-1.0, 1.0) };
        let look_y = ((-0.35 - s.pitch) * 2.0).clamp(-1.0, 1.0);
        p2.step(Some(&Input { look: [turn, look_y], ..Default::default() }), PICTURE).unwrap();
    }
    p2.hold(rat0, [kilnlight::yard::HALF_X - 20.0, 20.0, 0.0]);
    p2.set_value(HEALTH, 100_000.0);
    rest(&mut p2, 1, PICTURE);
    let room_before = p2.state().room;
    let loads_before = p2.state().loads;
    assert!(p2.verb().is_some(), "should be looking at yard door before L2|CROSS: state={:?}", p2.state());
    let n = press(&mut p2, L2 | CROSS, PICTURE);
    assert!(n.state == LOOKS || n.state == CHOOSES, "{n:?}");
    let after = p2.state();
    assert_eq!((after.room, after.loads), (room_before, loads_before), "L2+CROSS must not use door on opening frame");
}

/// While `DRAWS`, only `CIRCLE`, `START`, `SELECT` end it; pressing `L2` again or other buttons does nothing and the page still opens.
#[test]
fn draws_ignores_l2_and_other_buttons() {
    let set = set_of(patient, &[], Some(quick()));
    for other in [L2, R1, CROSS, TRIANGLE, L3, R2, UP, LEFT, RIGHT, DOWN, SQUARE, L1] {
        let mut p = armed(&set);
        assert!(into(&set, &mut p, DRAWS, 0));
        let n = press(&mut p, other, PICTURE);
        assert_eq!(n.state, DRAWS, "button {other} must not cancel DRAWS");
    }
    // Pressing L2 once more in every picture of DRAWS still opens the page as if pressed once.
    for delay in 0..10 {
        let mut p = armed(&set);
        assert!(into(&set, &mut p, DRAWS, 0));
        let mut still_drawing = true;
        for _ in 0..delay {
            if press(&mut p, 0, PICTURE).state != DRAWS {
                still_drawing = false;
                break;
            }
        }
        if !still_drawing {
            break;
        }
        let mut n = press(&mut p, L2, PICTURE);
        for _ in 0..60 {
            if n.state == CHOOSES || n.state == OFF {
                break;
            }
            n = press(&mut p, 0, PICTURE);
        }
        assert_eq!((n.state, n.page), (CHOOSES, AIM), "second L2 at picture {delay} of DRAWS must still open aimed fire");
    }

    for (cancel, page) in [(CIRCLE, NO_PAGE), (START, PAUSE)] {
        let mut p = armed(&set);
        assert!(into(&set, &mut p, DRAWS, 0));
        let n = press(&mut p, cancel, PICTURE);
        assert_eq!((n.state, n.page), (OFF, page), "cancel {cancel} must end DRAWS");
    }
}

/// The pot of the yard as something else, and how it is thrown.
fn thrown(change: impl Fn(&mut story::Throw)) -> impl Fn(&mut story::Story) {
    move |s| {
        patient(s);
        let pot = s.known_form(BOMB).unwrap();
        change(s.throws.iter_mut().find(|t| t.item == pot).unwrap());
    }
}
/// Awake rats near, wounds healed, and this in the hand.
fn holds(set: &Set, item: u32, many: i32) -> Playing<'_> {
    let mut p = armed(set);
    let item = set.f(item);
    p.give(item, many);
    event(&mut p, Event::Wear, item);
    p.set_value(HEALTH, 100_000.0);
    rest(&mut p, 60, PICTURE);
    p
}
/// On the ground, so far away from somebody.
fn beside(p: &mut Playing, whom: story::Form, r: &mut u64, far: f32) {
    let (a, at) = (random(r) * 6.3, p.walker(whom).unwrap().0);
    p.put([(at[0] + a.cos() * far).clamp(-600.0, 300.0), (at[1] + a.sin() * far).clamp(-500.0, 200.0), at[2]]);
    rest(p, 2, PICTURE);
}
/// Somebody stands 100 units before the player, who looks at them.
fn turn_to(set: &Set, p: &mut Playing, rat: story::Form) {
    set.face(p, rat);
    p.hold(rat, [-50.0, -80.0, 0.0]);
    p.put([-150.0, -80.0, 0.0]);
    p.step(Some(&Input::default()), PICTURE).unwrap();
    while p.state().yaw.abs() > 0.2 {
        p.hold(rat, [-50.0, -80.0, 0.0]);
        p.put([-150.0, -80.0, 0.0]);
        p.step(Some(&Input { look: [1.0, 0.0], ..Default::default() }), PICTURE).unwrap();
    }
}
/// `menu::TOLD_FAR`, as `Now::told` has it.
const TOLD_FAR: i32 = 14 << 8 | 19;
fn level(p: &Playing, whom: story::Form) -> f32 {
    let (at, feet) = (p.walker(whom).unwrap().0, p.state().feet);
    (at[0] - feet[0]).hypot(at[1] - feet[1])
}
const FLYING: fn(&Playing) -> bool = |p| p.flying().iter().any(|f| f.1[6] != 2.0 || f.1[7] >= 0.0);
const MELEE: i32 = 38;
const REACH: usize = 30; // in the settings

/// 23.14 and 23.2 for blows: the player runs up to who is chosen and strikes from as near as by hand; as many hit as was shown, each costs its points once.
#[test]
fn a_blow_runs_up_to_them() {
    let set = set_of(patient, &[], Some(quick()));
    let (mut rolls, mut hits, mut told, mut ran, mut out, mut shut) = (0, 0, 0.0f64, 0, 0, 0);
    for (seed, weapon, cost) in [(1u64, POKER, 25.0), (2, HANDS, 20.0), (3, POKER, 25.0)] {
        let mut r = seed;
        let mut p = holds(&set, weapon, 1);
        let w = set.story.weapons.iter().find(|w| w.item == set.f(weapon)).unwrap();
        let numbers = set.story.settings.numbers();
        let (near, reach) = (numbers[REACH] * f32::from(w.reach) / 100.0, playcheck::aimed::reach(&numbers, &aim::table().rules, w));
        for _ in 0..120 {
            p.set_value(HEALTH, 100_000.0);
            p.set_value(MELEE, random(&mut r) * 15.0); // below what the special one asks for
            let rat = set.rats()[(random(&mut r) * 3.0) as usize];
            let far = 40.0 + random(&mut r) * 230.0;
            set.face(&mut p, rat);
            // As far as that on the same line: they come nearer while one turns.
            let (at, feet) = (p.walker(rat).unwrap().0, p.state().feet);
            let k = far / level(&p, rat).max(1.0);
            p.put([(at[0] + (feet[0] - at[0]) * k).clamp(-600.0, 300.0), (at[1] + (feet[1] - at[1]) * k).clamp(-500.0, 200.0), at[2]]);
            let Some(n) = opens(&mut p) else { rest(&mut p, 10, 0.1); continue };
            let whom = *set.rats().iter().find(|w| i32::from(**w) == n.who).unwrap();
            assert!(level(&p, whom) <= reach + 0.1, "{} away, {reach} is all", level(&p, whom));
            let before = p.story_state().to_vec();
            assert_eq!(press(&mut p, SQUARE, PICTURE).queued, 0, "too little skill for the special blow");
            assert!(p.story_state() == before);
            press(&mut p, R1, PICTURE);
            let mut n = press(&mut p, R1, PICTURE);
            let shown = queue(&p);
            assert_eq!(n.queued as usize, shown.len());
            let started = level(&p, whom);
            let points = n.points;
            n = press(&mut p, CROSS, PICTURE);
            let (first, mut spent) = (n.rolls, 0);
            for _ in 0..400 {
                if n.state != PLAYS {
                    break;
                }
                let (was, health) = (n, p.enemy(whom).1);
                n = press(&mut p, [0, R1, SQUARE][(random(&mut r) * 3.0) as usize], PICTURE);
                spent += i32::from(n.state == PLAYS && n.points < was.points - 1.0);
                if n.rolls > was.rolls {
                    told += f64::from(shown[was.next as usize].3);
                    // A corner of the yard may be between when the arm comes down.
                    let (eye, (at, _)) = (p.state().head, aimed_at_last(&p, whom, shown[was.next as usize].1).unwrap());
                    let to = [0, 1, 2].map(|k| at[k] - eye[k]);
                    let far = to.iter().map(|v| v * v).sum::<f32>().sqrt();
                    let open = walls::first_wall(&set.walls, eye, to.map(|v| v / far)) > far - 8.0;
                    shut += i32::from(!open);
                    let close = level(&p, whom) <= near + 1.0 && open;
                    ran += i32::from(started > near);
                    assert_eq!(p.enemy(whom).1 < health, n.hits > was.hits && close, "{} away, {near} is near", level(&p, whom));
                    out += i32::from(!close);
                }
                if n.state == PLAYS {
                    assert!((points - n.points - cost * spent as f32).abs() < 0.01, "{points} {} {spent}", n.points);
                }
            }
            assert_ne!(n.state, PLAYS, "a queue of blows must end");
            assert!(spent >= n.rolls - first);
        }
        let n = now(&p);
        rolls += n.rolls;
        hits += n.hits;
    }
    let (told, came) = (told / f64::from(rolls), 100.0 * f64::from(hits) / f64::from(rolls));
    println!("{rolls} blows, {ran} after a run, {out} into the air, {shut} of them at a corner: {told:.1} % told, {came:.1} % came");
    assert!(rolls > 250 && ran > 60 && out * 20 < rolls);
    assert!((told - came).abs() < 4.0 * 50.0 / f64::from(rolls).sqrt());
}

/// 23.14: a rail keeps the player from them, and it is over in time: the blow is left out, nothing is paid, and a line says so.
#[test]
fn a_blow_over_a_rail_is_left_out() {
    let (a, b, c, d) = ([-160.0, -150.0, -10.0], [-160.0, -10.0, -10.0], [-160.0, -10.0, 60.0], [-160.0, -150.0, 60.0]);
    let set = set_of(patient, &[[a, b, c], [a, c, d], [c, b, a], [d, c, a]], Some(quick()));
    let mut p = holds(&set, POKER, 1);
    let rat = set.rats()[0];
    let mut seen = 0;
    for _ in 0..12 {
        p.set_value(HEALTH, 100_000.0);
        p.hold(rat, [-50.0, -80.0, 0.0]);
        p.put([-250.0, -80.0, 0.0]);
        rest(&mut p, 2, PICTURE);
        set.face(&mut p, rat);
        let Some(n) = opens(&mut p) else { rest(&mut p, 10, 0.1); continue };
        assert_eq!(n.who, i32::from(rat));
        press(&mut p, R1, PICTURE);
        let mut n = press(&mut p, CROSS, PICTURE);
        let (points, lost, mut took) = (n.points, n.lost[3], 0.0);
        let mut said = false;
        while n.state == PLAYS {
            let was = n.points;
            p.hold(rat, [-50.0, -80.0, 0.0]);
            n = press(&mut p, 0, PICTURE);
            took += PICTURE;
            said |= n.told == TOLD_FAR;
            assert!(took < 5.0, "{n:?} {:?} {:?}", p.state().feet, p.walker(rat));
            assert!(n.state != PLAYS || n.points == was);
        }
        for _ in 0..200 {
            said |= press(&mut p, 0, PICTURE).told == TOLD_FAR; // other lines may stand before it
        }
        assert!(said, "not a word");
        assert!(points > 0.0 && n.lost[3] == lost + 1 && took < 2.0 * 1.6 + 0.2, "{took} s, {:?}", n.lost);
        assert!(p.state().feet[0] < -160.0, "through the rail: {:?}", p.state().feet);
        seen += 1;
        rest(&mut p, 60, 0.1);
    }
    assert!(seen > 5, "{seen}");
}

/// 23.14: who has gone when the arm comes down is not hit, whatever was rolled; it was struck, and so it is paid.
#[test]
fn a_blow_hits_nobody_who_has_gone() {
    let set = set_of(patient, &[], Some(quick()));
    let rat = set.rats()[0];
    let mut p = holds(&set, POKER, 1);
    let (mut rolled, mut struck) = (0, 0);
    for i in 0..80 {
        p.set_value(HEALTH, 100_000.0);
        p.set_value(MELEE, 90.0);
        turn_to(&set, &mut p, rat);
        let Some(n) = opens(&mut p) else { rest(&mut p, 10, 0.1); continue };
        if n.who != i32::from(rat) {
            press(&mut p, L2, PICTURE);
            continue;
        }
        press(&mut p, R1, PICTURE);
        let mut n = press(&mut p, CROSS, PICTURE);
        let (points, hits) = (n.points, n.hits);
        while n.state == PLAYS && n.points == points {
            n = press(&mut p, 0, PICTURE);
        }
        let health = p.enemy(rat).1;
        while n.state == PLAYS {
            if i % 2 == 0 {
                p.hold(rat, [-400.0, -80.0, 0.0]);
            }
            n = press(&mut p, 0, PICTURE);
        }
        if i % 2 == 0 {
            assert_eq!(p.enemy(rat).1, health, "struck from afar");
            rolled += n.hits - hits;
        } else {
            struck += i32::from(p.enemy(rat).1 < health);
        }
    }
    println!("{rolled} that were to hit struck the air, {struck} of the others hit");
    assert!(rolled > 10 && struck > 10);
}

/// 23.17: with the skill for it SQUARE queues the special blow: its own points instead of the usual ones, twice the damage of this one, and who is struck staggers.
#[test]
fn a_special_blow_costs_and_does_its_own() {
    let set = set_of(patient, &[], Some(quick()));
    let rat = set.rats()[0];
    let mut p = holds(&set, POKER, 1);
    let mut harm = [vec![], vec![]];
    for i in 0..160 {
        let special = i % 2;
        p.set_value(HEALTH, 100_000.0);
        p.set_value(MELEE, 60.0);
        p.hold(rat, [-50.0, -80.0, 0.0]);
        p.put([-150.0, -80.0, 0.0]);
        turn_to(&set, &mut p, rat);
        let Some(mut n) = opens(&mut p) else { rest(&mut p, 10, 0.1); continue };
        for _ in 0..12 {
            if n.who != i32::from(rat) || n.part != 1 {
                n = press(&mut p, if n.who == i32::from(rat) { DOWN } else { RIGHT }, PICTURE);
            }
        }
        if n.who != i32::from(rat) || n.part != 1 {
            println!("{i} {n:?} {rat}");
            press(&mut p, L2, PICTURE); // another one stands before it
            continue;
        }
        let mut n = press(&mut p, if special == 1 { SQUARE } else { R1 }, PICTURE);
        assert_eq!(n.queued, 1);
        let (points, hits, health) = (n.points, n.hits, p.enemy(rat).1);
        n = press(&mut p, CROSS, PICTURE);
        let mut paid = 0.0;
        while n.state == PLAYS {
            n = press(&mut p, 0, PICTURE);
            if n.state == PLAYS {
                paid = points - n.points;
            }
            if n.hits > hits && harm[special].len() < (i / 2 + 1) as usize {
                let lost = health - p.enemy(rat).1;
                if lost > 0.0 {
                    harm[special].push((lost, Limbs(&mut p, rat).flinch()));
                }
                break;
            }
        }
        while n.state == PLAYS {
            n = press(&mut p, 0, PICTURE);
        }
        assert!((paid - if special == 1 { 35.0 } else { 25.0 }).abs() < 0.01, "{paid}");
        rest(&mut p, 10, 0.1);
    }
    let least = |v: &[(f32, f32)]| v.iter().map(|x| x.0).fold(f32::INFINITY, f32::min); // no critical hit
    let (usual, special) = (least(&harm[0]), least(&harm[1]));
    println!("{} and {} blows, {usual} and {special}", harm[0].len(), harm[1].len());
    assert!(harm.iter().all(|h| h.len() > 20) && (1.7..2.3).contains(&(special / usual)));
    // As long as when a limb breaks (0.8 s), not the start that any blow gives them (0.35 s); one step of the picture has gone.
    assert!(harm[1].iter().all(|x| x.1 > 0.6) && harm[0].iter().any(|x| x.1 < 0.4), "it staggers: {harm:?}");
}

/// 23.15 and 23.16: each queued throw takes one from the belongings when it leaves, and there are never more in the queue; the picture stays until the last has
/// burst, but no longer than three seconds of the slow world; and that the hand is empty then breaks nothing.
#[test]
fn what_is_thrown_leaves_the_hand_and_is_waited_for() {
    for (seed, fuse, bursts) in [(9, 1.2, true), (9, 9.0, false), (2, 1.2, true), (3, 9.0, false), (4, 1.2, true)] {
        let set = set_of(thrown(|t| t.fuse = fuse), &[], Some(quick()));
        let me = set.f(id::ME);
        let mut r = seed;
        let mut p = holds(&set, BOMB, 1);
        let (pot, mut threw) = (set.f(BOMB), 0);
        for round in 0..24 {
            p.set_value(HEALTH, 100_000.0);
            if p.count(me, pot) == 0 {
                p.give(pot, 1 + round % 2);
                event(&mut p, Event::Wear, pot); // a second time puts it away
            }
            let have = p.count(me, pot);
            rest(&mut p, 40, PICTURE);
            let rat = set.rats()[(random(&mut r) * 3.0) as usize];
            beside(&mut p, rat, &mut r, 350.0);
            set.face(&mut p, rat);
            if opens(&mut p).is_none() {
                rest(&mut p, 10, 0.1);
                continue;
            }
            let n = (0..4).fold(now(&p), |_, _| press(&mut p, R1, PICTURE));
            assert!(n.queued <= have, "{} queued of {have}", n.queued);
            let (blasts, queued) = (p.blasts(), n.queued);
            let mut n = press(&mut p, CROSS, PICTURE);
            let (rolls, mut after) = (n.rolls, 0.0);
            while n.state == PLAYS {
                let flew = FLYING(&p);
                n = press(&mut p, 0, PICTURE);
                assert_eq!(p.count(me, pot), have - (n.rolls - rolls));
                after = if n.next >= queued { after + PICTURE } else { 0.0 };
                assert!(n.state == PLAYS || !flew || !bursts || !FLYING(&p), "it ends before it has gone off");
            }
            threw += n.rolls - rolls;
            assert_eq!(n.lost[4], 0, "the empty hand broke it off");
            assert!(after < 2.0 * (0.3 + 3.0 + 0.5) + 0.2, "{after} s");
            assert_eq!(p.blasts() - blasts, if bursts { (n.rolls - rolls) as u32 } else { 0 });
            while FLYING(&p) {
                press(&mut p, 0, PICTURE);
            }
        }
        assert!(threw > 20, "{threw} thrown");
    }
}

/// 23.15: nobody can be chosen farther away than it flies.
#[test]
fn nobody_is_thrown_at_whom_it_does_not_reach() {
    let set = set_of(thrown(|t| t.speed = 270), &[], Some(quick()));
    let rat = set.rats()[0];
    let mut p = holds(&set, BOMB, 5);
    let (mut near, mut far) = (0, 0);
    let mut r = 1;
    for _ in 0..160 {
        p.set_value(HEALTH, 100_000.0);
        turn_to(&set, &mut p, rat);
        let x = -400.0 + 60.0 + random(&mut r) * 230.0; // the yard is open here
        for (i, w) in set.rats().iter().enumerate() {
            p.hold(*w, [x, -120.0 + 40.0 * i as f32, 0.0]);
        }
        p.put([-400.0, -80.0, 0.0]);
        let all_far = set.rats().iter().all(|w| level(&p, *w) > 230.0);
        let Some(mut n) = opens(&mut p) else {
            far += i32::from(all_far);
            rest(&mut p, 10, 0.1);
            continue;
        };
        for _ in 0..3 {
            let whom = *set.rats().iter().find(|w| i32::from(**w) == n.who).unwrap();
            let away = level(&p, whom);
            // From so high up it flies about 200 units at most: 270 a second, and falling as here.
            assert!(away < 230.0, "{away} away");
            near += 1;
            n = press(&mut p, RIGHT, PICTURE);
        }
        press(&mut p, L2, PICTURE);
    }
    println!("{near} near enough, {far} times all were too far away");
    assert!(near > 20 && far > 20);
}

/// 23.15 for what hits as itself: it goes in an arc and hits whom it was meant for about as often as was shown, a miss hurts nobody.
#[test]
fn a_spear_hits_as_often_as_was_shown() {
    let spear = thrown(|t| (t.way, t.flags, t.speed, t.falls, t.fuse, t.damage, t.radius) = (story::throw::HITS, 0, 1600, 0.6, 0.0, 0, 0));
    let set = set_of(spear, &[], Some(quick()));
    let mut p = holds(&set, BOMB, 2_000);
    let (mut r, mut told, mut rolls, mut rolled, mut came, mut wrong) = (4, 0.0f64, 0, 0, 0, 0);
    for _ in 0..500 {
        p.set_value(HEALTH, 100_000.0);
        let rat = set.rats()[(random(&mut r) * 3.0) as usize];
        let far = 100.0 + random(&mut r) * 400.0;
        beside(&mut p, rat, &mut r, far);
        set.face(&mut p, rat);
        let Some(n) = opens(&mut p) else { rest(&mut p, 10, 0.1); continue };
        let whom = *set.rats().iter().find(|w| i32::from(**w) == n.who).unwrap();
        press(&mut p, R1, PICTURE);
        let health = set.rats().map(|w| p.enemy(w).1);
        let mut n = press(&mut p, CROSS, PICTURE);
        let was = n;
        while n.state == PLAYS {
            n = press(&mut p, 0, PICTURE);
        }
        if n.rolls == was.rolls {
            continue;
        }
        rolls += 1;
        told += f64::from(n.sum - was.sum);
        let hurt = set.rats().map(|w| p.enemy(w).1);
        let struck = (0..3).any(|i| set.rats()[i] == whom && hurt[i] < health[i]);
        rolled += n.hits - was.hits;
        came += i32::from(struck);
        wrong += i32::from(struck != (n.hits > was.hits));
    }
    let (told, struck) = (told / f64::from(rolls), 100.0 * f64::from(came) / f64::from(rolls));
    println!("{rolls} spears: {told:.1} % told, {rolled} rolled, {came} came ({struck:.1} %), {wrong} otherwise than rolled");
    assert!(rolls > 200 && wrong * 10 < rolls);
}

/// A weapon whose round flies and bursts is aimed as any other: one round each, which goes off there, and the picture waits for it. A mine is refused: it waits for who comes.
#[test]
fn a_launcher_is_aimed_and_a_mine_is_not() {
    let launcher = |s: &mut story::Story| {
        patient(s);
        let (gun, pot) = (s.known_form(PEG_GUN).unwrap(), s.known_form(BOMB).unwrap());
        let t = *s.throws.iter().find(|t| t.item == pot).unwrap();
        s.throws.push(story::Throw { item: gun, way: story::throw::BURSTS, falls: 0.3, speed: 1200, radius: 120, ..t });
        s.throws.sort_by_key(|t| t.item);
    };
    let set = set_of(launcher, &[], Some(quick()));
    let mut p = armed(&set);
    let (mut r, mut rolls, mut hurt) = (3, 0, 0);
    for _ in 0..60 {
        let rat = set.rats()[0];
        beside(&mut p, rat, &mut r, 400.0);
        ready(&set, &mut p, rat);
        if opens(&mut p).is_none() {
            rest(&mut p, 10, 0.1);
            continue;
        }
        press(&mut p, R1, PICTURE);
        let (loaded, blasts, health) = (p.fight().loaded, p.blasts(), p.enemy(rat).1);
        let mut n = press(&mut p, CROSS, PICTURE);
        let was = n;
        while n.state == PLAYS {
            n = press(&mut p, 0, PICTURE);
        }
        assert!(!FLYING(&p));
        assert_eq!((n.rolls - was.rolls, loaded - p.fight().loaded), ((p.blasts() - blasts) as i32, (p.blasts() - blasts) as i32));
        rolls += n.rolls - was.rolls;
        hurt += i32::from(n.hits > was.hits && p.enemy(rat).1 < health);
    }
    println!("{rolls} rounds, {hurt} burst beside the rat");
    assert!(rolls > 40 && hurt > 15);

    let mine = set_of(thrown(|t| t.way = story::throw::WAITS), &[], Some(quick()));
    let mut p = holds(&mine, BOMB, 3);
    mine.face(&mut p, mine.rats()[0]);
    while p.notes() > 0 {
        rest(&mut p, 1, PICTURE);
    }
    assert_eq!(press(&mut p, L2, PICTURE).state, OFF);
    assert!(p.notes() > 0, "and a line says so");
    assert_eq!(now(&p).told, TOLD_MINE, "the line says why: a mine is laid, not aimed");
}

/// `menu::TOLD_MINE`, as `Now::told` has it.
const TOLD_MINE: i32 = 14 << 8 | 30;

/// The page of what is thrown and bursts says when it goes off and how far it reaches, in metres (70 units), and
/// whether the player stands within that reach of the chosen enemy; of what does not burst it says nothing.
#[test]
fn a_burst_says_when_and_how_far_and_who_stands_in_it() {
    for (fuse, radius, far) in [(5.0, 750, 150.0), (5.0, 60, 150.0), (0.0, 300, 150.0), (2.5, 120, 60.0)] {
        let way = if fuse == 0.0 { story::throw::BURSTS } else { story::throw::ROLLS };
        let set = set_of(thrown(move |t| (t.way, t.fuse, t.radius) = (way, fuse, radius)), &[], Some(quick()));
        let mut p = holds(&set, BOMB, 3);
        let mut r = 7;
        let mut seen = 0;
        for _ in 0..20 {
            let rat = set.rats()[0];
            beside(&mut p, rat, &mut r, far);
            set.face(&mut p, rat);
            let Some(n) = opens(&mut p) else { rest(&mut p, 10, 0.1); continue };
            let whom = *set.rats().iter().find(|w| i32::from(**w) == n.who).unwrap();
            let away = level(&p, whom);
            assert!((n.burst[0] - fuse).abs() < 1e-3 && (n.burst[1] - f32::from(radius) / 70.0).abs() < 1e-3, "{:?} for a fuse of {fuse} s and {radius} units", n.burst);
            assert_eq!(n.near != 0, away <= f32::from(radius), "{away} units away, {radius} reach");
            seen += 1;
            press(&mut p, L2, PICTURE);
            rest(&mut p, 10, 0.1);
        }
        assert!(seen > 5, "{seen} times opened");
    }
    let spear = set_of(thrown(|t| (t.way, t.flags, t.speed, t.falls, t.fuse, t.damage, t.radius) = (story::throw::HITS, 0, 1600, 0.6, 0.0, 0, 0)), &[], Some(quick()));
    let mut p = holds(&spear, BOMB, 3);
    let mut r = 7;
    beside(&mut p, spear.rats()[0], &mut r, 150.0);
    spear.face(&mut p, spear.rats()[0]);
    let n = opens(&mut p).expect("a spear is aimed");
    assert_eq!((n.burst, n.near), ([0.0; 2], 0), "what does not burst says nothing of it");
}

/// Missed aimed shots skip placed boxes surrounding the eye and receive no extra aimed critical chance.
#[test]
fn miss_skips_own_box_and_does_not_get_aimed_crit() {
    let jar_id = kilnlight::rats::more::JAR;
    let run = |extra_crit: f32| {
        let mut tbl = quick();
        tbl.rules.critical = extra_crit;
        tbl.rules.most = 1.0; // force misses against rat0
        let set = set_of(
            |s| {
                patient(s);
                let jar = s.known_form(jar_id).unwrap();
                let p = s.placed.iter_mut().find(|p| p.form == jar).unwrap();
                p.flags = 0;
                p.at = [-120.0, -80.0, 100.0];
                p.middle = [-120.0, -80.0, 114.0];
                p.size = 18.0;
            },
            &[],
            Some(tbl),
        );
        let [rat0, rat1, rat2] = set.rats();
        let jar = set.f(jar_id);
        let mut p = armed(&set);
        p.kill(rat2);
        p.enemies(rat0);
        p.enemies(rat1);
        p.set_value(GUNS, 0.0);
        p.set_value(11, 1.0); // LUCK = 1 (minimum base crit)
        p.set_value(14, 0.0); // CRITICAL = 0
        p.put([-120.0, -80.0, 0.0]);
        p.hold(rat0, [-260.0, -80.0, 0.0]);
        p.hold(rat1, [-260.0, -25.0, 0.0]); // 55 u to the right of rat0: directly inside aim_miss spread
        let hp_before = p.enemy(rat1).1;
        let mut jar_hits = 0;
        let mut misses = 0;
        for _ in 0..80 {
            p.put([-120.0, -80.0, 0.0]);
            p.hold(rat0, [-260.0, -80.0, 0.0]);
            p.hold(rat1, [-260.0, -25.0, 0.0]);
            ready(&set, &mut p, rat0);
            p.hold(rat0, [-260.0, -80.0, 0.0]);
            p.hold(rat1, [-260.0, -25.0, 0.0]);
            if opens(&mut p).is_none() { continue; }
            let n0 = now(&p);
            press(&mut p, R1, PICTURE);
            press(&mut p, CROSS, PICTURE);
            while now(&p).state == PLAYS {
                p.hold(rat0, [-260.0, -80.0, 0.0]);
                p.hold(rat1, [-260.0, -25.0, 0.0]);
                press(&mut p, 0, PICTURE);
                if p.fight().met == i32::from(jar) {
                    jar_hits += 1;
                }
            }
            let n1 = now(&p);
            misses += (n1.rolls - n0.rolls) - (n1.hits - n0.hits);
        }
        (jar_hits, misses, hp_before - p.enemy(rat1).1)
    };
    let (jar0, m0, dmg0) = run(0.0);
    let (jar100, m100, dmg100) = run(100.0);
    assert_eq!((jar0, jar100), (0, 0), "miss must skip surrounding box");
    assert!(m0 > 20 && m100 > 20 && dmg0 > 0.0, "insufficient miss coverage: m0={m0} m100={m100} dmg0={dmg0}");
    assert!((dmg100 - dmg0).abs() < 0.01, "miss must not receive extra aimed critical chance: dmg0={dmg0} dmg100={dmg100}");
}

/// `come()` ends aimed fire on same-room travel.
#[test]
fn come_ends_aimed_fire_in_same_room() {
    let set = set_of(patient, &[], Some(quick()));
    let mut p = armed(&set);
    assert!(into(&set, &mut p, CHOOSES, 0));
    p.go(set.f(id::YARD));
    let n = press(&mut p, 0, PICTURE);
    assert_eq!((n.state, n.page), (OFF, NO_PAGE), "come() must end aimed fire in same room: {n:?}");
}

/// Any invalid or truncated tail behind a valid story is refused with an `aim:` error.
#[test]
fn bad_tail_behind_story_is_refused() {
    let t = tale::make();
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    let base = t.story.bytes();
    assert!(Files::new(&base, &rooms, &casts, &t.looks).is_ok());
    assert!(Files::new(&aim::table().behind(base.clone()), &rooms, &casts, &t.looks).is_ok());
    let bad_magic = [b"AIMX".as_slice(), &[0u8; 60]].concat();
    for tail in [vec![0u8], vec![0u8; 16], bad_magic] {
        let mut bytes = base.clone();
        bytes.extend_from_slice(&tail);
        let err = Files::new(&bytes, &rooms, &casts, &t.looks).err().expect("bad tail must fail");
        assert!(err.starts_with("aim:"), "expected aim: error for tail len {}, got: {err}", tail.len());
    }
}

/// Exiting aimed fire clamps pitch to the walking limit `[-1.3, 1.3]`.
#[test]
fn exit_clamps_pitch_to_walking_limit() {
    let set = set_of(patient, &[], Some(quick()));
    let mut p = armed(&set);
    let [rat0, rat1, rat2] = set.rats();
    p.kill(rat1);
    p.kill(rat2);
    p.enemies(rat0);
    p.put([-120.0, -80.0, 0.0]);
    for _ in 0..40 {
        let s = p.state();
        let diff = -s.yaw;
        let turn = if diff.cos() < 0.0 { 1.0 } else { (-diff.sin() * 2.0).clamp(-1.0, 1.0) };
        p.step(Some(&Input { look: [turn, 0.0], ..Default::default() }), PICTURE).unwrap();
    }
    p.set_value(HEALTH, 100_000.0);
    p.hold(rat0, [-108.0, -80.0, 0.0]); // right at feet ahead (+X): downward pitch steeper than -1.3 rad
    let n = opens(&mut p).expect("close rat failed to open");
    let mut best_part = n.part;
    let mut best_z = n.at[n.part as usize][2];
    for _ in 0..n.parts {
        let cur = press(&mut p, DOWN, PICTURE);
        if cur.at[cur.part as usize][2] < best_z {
            best_z = cur.at[cur.part as usize][2];
            best_part = cur.part;
        }
    }
    while now(&p).part != best_part {
        press(&mut p, DOWN, PICTURE);
    }
    press(&mut p, R1, PICTURE);
    press(&mut p, R1, PICTURE);
    press(&mut p, R1, PICTURE);
    press(&mut p, CROSS, PICTURE);
    let mut min_pitch = 0.0f32;
    while now(&p).state == PLAYS {
        p.hold(rat0, [-108.0, -80.0, 0.0]);
        press(&mut p, 0, PICTURE);
        min_pitch = min_pitch.min(p.state().pitch);
    }
    assert!(min_pitch < -1.3, "test setup must reach pitch < -1.3 during PLAYS (min_pitch={min_pitch}, best_z={best_z})");
    let post = p.state();
    assert!((-1.3..=1.3).contains(&post.pitch), "exit pitch out of walking range: {}", post.pitch);
}

/// 23.9: the same buttons, one game from the eyes and one from behind: the same fight, but for which view it is.
#[test]
fn from_behind_it_is_the_same_fight() {
    let set = set_of(patient, &[], Some(quick()));
    let mut shots = 0;
    for seed in 0..6u64 {
        let mut r = seed * 13 + 9;
        let mut games = [armed(&set), armed(&set)];
        games[1].step(Some(&Input { pressed: R2, held: R2, ..Default::default() }), PICTURE).unwrap();
        games[0].step(Some(&Input::default()), PICTURE).unwrap();
        let (mut behind, mut different) = (0, None);
        for i in 0..4_000 {
            let n = now(&games[0]);
            // Outside the mode no shots and nothing that goes by what lies under the cross: from behind that is another line.
            let near = n.state == OFF && i % 50 == 0;
            if near {
                games.iter_mut().for_each(|p| p.put([-120.0, -80.0, 0.0]));
            }
            let any = [L2, L2, LEFT, RIGHT, UP, DOWN, R1, R1, R1, CROSS, CIRCLE, START];
            let b = if n.page == PAUSE { START } else if n.state == OFF { L2 } else { any[(random(&mut r) * 12.0) as usize] };
            let b = if random(&mut r) < if n.page != PAUSE && b == L2 { 0.05 } else { 0.4 } { b } else { 0 };
            let (s, rat) = (games[0].state(), games[0].walker(set.rats()[i / 300 % 3]).unwrap().0);
            let turn = (-((rat[1] - s.feet[1]).atan2(rat[0] - s.feet[0]) - s.yaw).sin() * 2.0).clamp(-1.0, 1.0);
            let input = Input { walk: [random(&mut r) - 0.5, random(&mut r) - 0.5], look: [turn, 0.0], held: b, pressed: b };
            if i % 30 == 0 {
                games.iter_mut().for_each(|p| (p.set_value(HEALTH, 100_000.0), p.give(set.f(PEGS), 5)).0);
            }
            let s = games.each_mut().map(|p| p.step(Some(&input), PICTURE).unwrap());
            behind += s[1].behind;
            assert_eq!((s[0].feet, s[0].yaw, s[0].pitch), (s[1].feet, s[1].yaw, s[1].pitch), "seed {seed}, picture {i}");
            let (a, b) = (now(&games[0]), now(&games[1]));
            assert_eq!((a.state, a.who, a.part, a.queued, a.rolls, a.hits, a.chance), (b.state, b.who, b.part, b.queued, b.rolls, b.hits, b.chance), "seed {seed}, picture {i}");
            // One byte is the view itself.
            let other: Vec<usize> = games[0].story_state().iter().zip(games[1].story_state()).enumerate().filter(|(_, (x, y))| x != y).map(|(k, _)| k).collect();
            assert!(other.len() == 1 && different.is_none_or(|d| d == other[0]), "seed {seed}, picture {i}: {other:?}");
            different = Some(other[0]);
        }
        assert!(behind > 1_000, "{behind} pictures from behind");
        shots += games[0].fight().shots;
    }
    assert!(shots > 100, "{shots} shots");
}

/// 23.8 once more: beside somebody large and near a miss would strike them all the same, and the true chance would be higher than the shown one.
#[test]
fn a_miss_never_strikes_whom_it_was_meant_for() {
    let mut table = quick();
    table.rules.chance = 0.1;
    let set = set_of(patient, &[], Some(table));
    let (mut misses, mut r) = (0, 8u64);
    let mut p = armed(&set);
    for i in 0..500 {
        let whom = set.rats()[i % 3];
        let (a, at) = (random(&mut r) * 6.3, p.walker(whom).unwrap().0);
        p.put([(at[0] + a.cos() * 45.0).clamp(-600.0, 300.0), (at[1] + a.sin() * 45.0).clamp(-500.0, 200.0), at[2]]);
        p.set_value(HEALTH, 100_000.0);
        rest(&mut p, 3, PICTURE);
        ready(&set, &mut p, whom);
        let Some(n) = opens(&mut p) else { rest(&mut p, 15, 0.1); continue };
        for b in [R1, DOWN, R1, DOWN, R1, DOWN, R1] {
            press(&mut p, b, PICTURE);
        }
        let mut n = Now { state: PLAYS, ..n };
        press(&mut p, CROSS, PICTURE);
        while n.state == PLAYS {
            let (meant, health, before) = (queue(&p).get(now(&p).next as usize).map(|s| s.0), set.rats().map(|w| p.enemy(w).1), now(&p));
            n = press(&mut p, 0, PICTURE);
            if n.rolls == before.rolls || n.hits > before.hits {
                continue;
            }
            misses += 1;
            let k = set.rats().iter().position(|w| Some(i32::from(*w)) == meant).unwrap();
            assert_eq!(p.enemy(set.rats()[k]).1, health[k], "a miss strikes them");
        }
    }
    assert!(misses > 500, "{misses} misses");
}

/// 23.9 with the camera behind the player while the shots leave (P4b): the same buttons give the same fight to the last bit; it is there only while they leave, and
/// only where the one who is shot at is seen from it.
#[test]
fn the_camera_of_the_shots_changes_nothing() {
    // Boards that hang above the head: nothing to who shoots from below, but often before the camera, which is higher.
    let board = |x: f32, y: f32| {
        let (a, b, c, d) = ([x, y - 90.0, 122.0], [x, y + 90.0, 122.0], [x, y + 90.0, 300.0], [x, y - 90.0, 300.0]);
        [[a, b, c], [a, c, d], [a, c, b], [a, d, c]]
    };
    let boards: Vec<_> = [-420.0, -300.0, -180.0, -60.0, 60.0].into_iter().flat_map(|x| [-330.0, -120.0, 90.0].into_iter().flat_map(move |y| board(x, y))).collect();
    let sets = [false, true].map(|behind| set_of(patient, &boards, Some(aim_table::File { behind, ..quick() })));
    let (mut film, mut eyes, mut seen, mut cuts, mut beside, mut both) = (0, 0, 0, 0, 0, 0);
    for seed in 0..4u64 {
        let mut r = seed * 29 + 2;
        let mut games = sets.each_ref().map(armed);
        let mut last = 0;
        for i in 0..3_000 {
            let n = now(&games[0]);
            if n.state == OFF && i % 50 == 0 {
                let rat = games[0].walker(sets[0].rats()[i / 300 % 3]).unwrap().0;
                let (a, far) = (random(&mut r) * 6.3, 60.0 + random(&mut r) * 300.0);
                let at = [(rat[0] + a.cos() * far).clamp(-500.0, 250.0), (rat[1] + a.sin() * far).clamp(-400.0, 150.0), rat[2]];
                games.iter_mut().for_each(|p| (p.put(at), p.set_value(HEALTH, 100_000.0), p.give(sets[0].f(PEGS), 5)).0);
            }
            let any = [LEFT, RIGHT, UP, DOWN, R1, R1, R1, CROSS];
            let b = if n.page == PAUSE { START } else if n.state == OFF { L2 } else { any[(random(&mut r) * 8.0) as usize] };
            let b = if random(&mut r) < 0.4 { b } else { 0 };
            let (s, rat) = (games[0].state(), games[0].walker(sets[0].rats()[i / 300 % 3]).unwrap().0);
            let turn = (-((rat[1] - s.feet[1]).atan2(rat[0] - s.feet[0]) - s.yaw).sin() * 2.0).clamp(-1.0, 1.0);
            let input = Input { walk: [random(&mut r) - 0.5, random(&mut r) - 0.5], look: [turn, 0.0], held: b, pressed: b };
            let s = games.each_mut().map(|p| p.step(Some(&input), PICTURE).unwrap());
            let (a, b) = (now(&games[0]), now(&games[1]));
            assert_eq!((a.state, a.who, a.part, a.queued, a.rolls, a.hits, a.chance), (b.state, b.who, b.part, b.queued, b.rolls, b.hits, b.chance), "seed {seed}, picture {i}");
            assert!(games[0].story_state() == games[1].story_state(), "seed {seed}, picture {i}: another state");
            assert_eq!(s[0].behind, 0);
            assert!(s[1].behind == 0 || b.state == PLAYS, "from behind in state {}", b.state);
            cuts += i32::from(s[1].behind != last);
            last = s[1].behind;
            if b.state != PLAYS {
                continue;
            }
            if s[1].behind == 0 {
                eyes += 1;
                continue;
            }
            film += 1;
            let q = queue(&games[1]);
            let k = (b.next as usize).min(q.len() - 1);
            let (who, part, ..) = q[if b.holds > 0.0 { b.next as usize - 1 } else { k }];
            let Some((at, _)) = aimed_at_last(&games[1], who as story::Form, part) else { continue };
            let to = [0, 1, 2].map(|k| at[k] - s[1].eye[k]);
            let far = to.iter().map(|v| v * v).sum::<f32>().sqrt();
            let dir = to.map(|v| v / far);
            let [first, others] = [0, who as story::Form].map(|but| games[1].skins(s[1].eye, dir, but).unwrap_or(f32::INFINITY));
            let sees = i32::from(walls::first_wall(&sets[1].walls, s[1].eye, dir) > far.min(first) - 0.5 && others > far.min(first));
            seen += sees;
            beside += b.beside;
            both += b.beside * sees;
        }
    }
    println!("{beside} beside them, in {both} seen; {film} pictures from behind, in {seen} of them the point aimed at is seen; {eyes} from the eyes; {cuts} cuts");
    assert!(film > 300 && eyes > 300 && f64::from(seen) > 0.935 * f64::from(film), "{film}, {seen}, {eyes}");
}

/// 23.12: while one chooses, the part that is chosen shines on the one who is chosen; at every other time everybody is lit alike.
#[test]
fn the_chosen_part_shines_and_no_other() {
    let set = set_of(patient, &[], Some(quick()));
    let (mut lit, mut seen) = (0, std::collections::BTreeSet::new());
    for seed in 0..3u64 {
        let (mut r, mut p) = (seed * 77 + 5, armed(&set));
        for _ in 0..25 {
            ready(&set, &mut p, set.rats()[(random(&mut r) * 3.0) as usize]);
            assert_eq!(shown(&p), None);
            let mut n = press(&mut p, L2, PICTURE);
            for _ in 0..40 {
                n = press(&mut p, [0, UP, DOWN, LEFT, RIGHT, R1, CIRCLE, CROSS][(random(&mut r) * 8.0) as usize], PICTURE);
                let want = (n.state == CHOOSES && n.who != 0).then_some((n.who, n.part));
                assert_eq!(shown(&p), want, "{n:?}");
                lit += i32::from(want.is_some());
                seen.extend(want);
            }
            while n.state != OFF {
                n = press(&mut p, if n.state == PLAYS { 0 } else { L2 }, PICTURE);
            }
        }
    }
    assert!(lit > 200 && seen.len() > 5, "{lit} pictures, {seen:?}");
}

/// Who has spent most of them and then loses agility has none left, not fewer; and they come back up to what there is now.
#[test]
fn points_are_never_below_nothing() {
    let set = set_of(patient, &[], Some(aim::table()));
    let mut p = armed(&set);
    p.set_value(AGILITY, 10.0);
    assert!(into(&set, &mut p, PLAYS, 4));
    while now(&p).state == PLAYS {
        p.set_value(HEALTH, 100_000.0);
        press(&mut p, 0, PICTURE);
    }
    let spent = now(&p).all - now(&p).points;
    assert!((50.0..=80.0).contains(&spent), "{spent}");
    p.set_value(AGILITY, 1.0);
    let n = press(&mut p, 0, PICTURE);
    let all = 65.0 + 3.0;
    assert_eq!(n.all, all);
    assert!(n.points >= 0.0 && (n.points - (all - spent).max(0.0)).abs() < 0.5, "{} points, {spent} of {all} are spent", n.points);
    let mut waited = 0.0;
    while now(&p).points < all {
        p.set_value(HEALTH, 100_000.0);
        press(&mut p, 0, 0.1);
        waited += 0.1;
        assert!(waited < 30.0, "they do not come back");
    }
}

/// 24.5 beside aimed fire: no motor runs while the world stands, and none longer than 0.6 s on the clock while it goes slower.
#[test]
fn no_motor_runs_on() {
    let set = set_of(patient, &[], Some(quick()));
    let mut p = armed(&set);
    ready(&set, &mut p, set.rats()[0]);
    p.shake_event(1, 200, 0.6);
    let mut n = press(&mut p, L2, PICTURE);
    for _ in 0..30 {
        assert!(n.state >= LOOKS && p.shake().1 == 0, "{n:?}, {:?}", p.shake());
        n = press(&mut p, 0, PICTURE);
    }
    press(&mut p, R1, PICTURE);
    n = press(&mut p, CROSS, PICTURE);
    assert_eq!(n.state, PLAYS);
    let mut ran = 0.0;
    while n.state == PLAYS && n.rolls == 0 {
        n = press(&mut p, 0, PICTURE);
    }
    p.shake_event(1, 200, 0.6);
    while p.shake().1 > 0 {
        press(&mut p, 0, PICTURE);
        ran += PICTURE;
    }
    assert!((0.3..0.6 + PICTURE).contains(&ran), "{ran} s after the last shot");
}

/// The player of code does the errands of Kilnlight with aimed fire in every fight, at three speeds, to the end.
#[test]
fn the_player_of_code_fights_with_it() {
    let set = set();
    let list = errands(&[&[(21, 0, 1)], tale::ERRANDS].concat());
    for picture in [1.0 / 25.0, PICTURE, 1.0 / 60.0] {
        let mut p = Playing::new(&set.files, &list, None);
        let mut s = p.state();
        for _ in 0..(1_300.0 / picture) as usize {
            s = p.step(None, picture).unwrap();
            if s.failed != 0 || s.errand as usize > tale::ERRANDS.len() {
                break;
            }
        }
        let n = now(&p);
        println!("{picture}: {s:?}, {} shots, {} hit", n.rolls, n.hits);
        assert!(s.failed == 0 && s.errand as usize > tale::ERRANDS.len() && n.rolls >= 3, "{s:?}, {n:?}");
    }
    // Without the table it says so at once, and does not go on without.
    let without = set_of(|_| (), &[], None);
    let mut p = Playing::new(&without.files, &list, None);
    assert!((0..60).any(|_| p.step(None, PICTURE).unwrap().failed != 0));
}

/// 24.6: hold-L1 locks onto an enemy via aiming_gather/aiming_look_at, keeps lock across reload,
/// hands locked target to VATS (`open(g, prefer)`), drops HARD, and requires a fresh L1 press after VATS.
#[test]
fn lock_hands_target_to_vats_and_requires_new_press() {
    let set = set_of(patient, &[], Some(quick()));
    let mut p = armed(&set);
    let rat = set.rats()[0];
    ready(&set, &mut p, rat);
    // Hold L1 to lock onto `rat`.
    p.step(Some(&Input { held: L1, ..Default::default() }), PICTURE).unwrap();
    let (who, _, ad, _, _) = p.lock_state();
    assert_eq!((who, ad), (rat as i32, 0), "L1 locks onto aimed enemy: state={:?} fight={:?} rat={:?}", p.state(), p.fight(), p.walker(rat));
    // Fire 1 round, start a reload (tap SQUARE while keeping L1 held): lock must persist.
    p.step(Some(&Input { held: L1 | R1, pressed: R1, ..Default::default() }), PICTURE).unwrap();
    let full = p.fight().loaded + 1;
    p.step(Some(&Input { held: L1 | SQUARE, pressed: SQUARE, ..Default::default() }), PICTURE).unwrap();
    p.step(Some(&Input { held: L1, ..Default::default() }), PICTURE).unwrap();
    assert_eq!(p.lock_state().0, rat as i32, "reload keeps lock");
    // Wait until reload completes before pressing L2.
    for _ in 0..120 {
        p.step(Some(&Input { held: L1, ..Default::default() }), PICTURE).unwrap();
        if p.fight().loaded >= full && p.lock_state().0 == rat as i32 { break; }
    }
    assert_eq!(p.lock_state().0, rat as i32, "still locked after reload finishes");
    // Press L2 while holding L1: VATS opens with `rat` chosen first, lock drops HARD.
    p.step(Some(&Input { held: L1 | L2, pressed: L2, ..Default::default() }), PICTURE).unwrap();
    let n_open = now(&p);
    let (lwho, _, lad, vw, pref) = p.lock_state();
    assert_eq!((lwho, lad, vw, pref), (0, 2, rat as i32, rat as i32), "L2 transfers lock to VATS and drops HARD");
    assert!(n_open.state >= LOOKS, "VATS opened: {n_open:?}");
    let mut n = n_open;
    for _ in 0..10 {
        if n.state == CHOOSES { break; }
        p.step(Some(&Input { held: L1, ..Default::default() }), PICTURE).unwrap();
        n = now(&p);
    }
    assert_eq!((n.state, n.who), (CHOOSES, i32::from(rat)), "VATS chose locked target first: {n:?}");
    // Close VATS with L2 while still holding L1: lock must stay off and flick must be refused.
    p.step(Some(&Input { held: L1 | L2, pressed: L2, ..Default::default() }), PICTURE).unwrap();
    p.step(Some(&Input { held: L1, look: [0.9, 0.0], ..Default::default() }), PICTURE).unwrap();
    assert_eq!((p.lock_state().0, p.lock_state().2), (0, 2), "after VATS, flick cannot reacquire until L1 released");
    // Releasing L1 clears HARD; fresh press locks again.
    p.step(Some(&Input::default()), PICTURE).unwrap();
    assert_eq!(p.lock_state().2, 0, "releasing L1 clears HARD");
}

/// 24.6 and LockOn.tla Load: holding L1 across a load must leave the lock dropped HARD until a fresh press.
#[test]
fn lock_held_through_load_requires_fresh_press() {
    let set = set_of(patient, &[], Some(quick()));
    let rat = set.rats()[0];
    let mut p = armed(&set);
    ready(&set, &mut p, rat);
    for r in set.rats() {
        if p.enemy(r).0 != 0 {
            p.peace(r);
        }
    }
    let save = p.save(0x51A7).expect("calm moment with the gun in hand");
    let mut q = Playing::new(&set.files, &[], None);
    q.take(&save, 0x51A7);
    q.step(Some(&Input { held: L1, ..Default::default() }), PICTURE).unwrap();
    assert_eq!(q.lock_state().0, rat as i32, "precondition: L1 locks: {:?} {:?}", q.lock_state(), q.state());
    q.take(&save, 0x51A7);
    q.step(Some(&Input { held: L1, ..Default::default() }), PICTURE).unwrap();
    assert_eq!(q.lock_state().0, 0, "a load drops the lock HARD, even when L1 was held through it");
    assert_eq!(q.lock_state().2, 2, "L1 held through the load keeps after_drop HARD");
}

/// 12.11: a load does not keep a reload in progress, so one cannot save while reloading.
#[test]
fn nobody_saves_while_reloading() {
    let set = set_of(patient, &[], Some(quick()));
    let mut p = armed(&set);
    for r in set.rats() {
        p.kill(r);
    }
    assert_eq!(p.fight().out, 1, "the gun is in the hand");
    assert!(p.save(0x51A8).is_some(), "calm before the shot");
    let loaded = p.fight().loaded;
    press(&mut p, R1, PICTURE);
    assert!(p.fight().loaded < loaded, "the shot was fired: {:?}", p.fight());
    press(&mut p, SQUARE, PICTURE);
    p.step(Some(&Input::default()), PICTURE).unwrap();
    assert!(p.save(0x51A8).is_none(), "a reload in progress is not held by a save");
}

/// 23.19 (B1): while choosing, the camera advances from the head toward the target until it fills ~0.6 of screen height
/// (near, mid, and far), in both eyes and behind views, clamped before walls and >= 40 units from the target.
#[test]
fn vats_camera_frames_target_and_clamps_to_walls() {
    let style = Aligned::new(&roomtool::style::ours().write().unwrap());
    let wide = [
        [[-2200.0, -800.0, 0.0], [2200.0, -800.0, 0.0], [2200.0, 800.0, 0.0]],
        [[-2200.0, -800.0, 0.0], [2200.0, 800.0, 0.0], [-2200.0, 800.0, 0.0]],
    ];
    let long_gun = |s: &mut story::Story| {
        patient(s);
        let gun = s.known_form(PEG_GUN).unwrap();
        s.weapons.iter_mut().find(|w| w.item == gun).unwrap().range = 3000;
    };
    let open_set = |extra: &[[[f32; 3]; 3]]| {
        let mut t = tale::make();
        long_gun(&mut t.story);
        let mut solid: Vec<[[f32; 3]; 3]> = t.rooms[1].collision.triangles.iter().copied().filter(|tri| tri.iter().all(|p| p[2] <= 1.0)).collect();
        solid.extend(wide);
        solid.extend(extra);
        t.rooms[1].collision = room::Collision::build(&solid).unwrap();
        let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
        let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
        let mut tbl = quick();
        tbl.rules.far = 3000.0;
        let bytes = tbl.behind(t.story.bytes());
        let walls = t.rooms[1].collision.triangles.clone();
        Set { files: Files::new(&bytes, &rooms, &casts, &t.looks).unwrap(), story: t.story, walls }
    };
    let set = open_set(&[]);
    let [rat0, rat1, rat2] = set.rats();
    let dist = |a: [f32; 3], b: [f32; 3]| ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt();
    let base_scale_y = (512.0 / 2.0 / 0.767_327) * (448.0 / 3.0) / (512.0 / 4.0);

    for behind in [false, true] {
        for far in [120.0f32, 500.0, 1500.0] {
            let mut p = armed(&set);
            p.kill(rat1);
            p.kill(rat2);
            if behind {
                press(&mut p, R2, PICTURE);
                rest(&mut p, 40, PICTURE);
            }
            p.put([0.0, 0.0, 0.0]);
            p.enemies(rat0);
            p.set_value(GUNS, 100.0);
            p.hold(rat0, [far, 0.0, 0.0]);
            ready(&set, &mut p, rat0);
            for _ in 0..80 {
                let s = p.state();
                let diff = -s.yaw;
                let turn = if diff.cos() < 0.0 { 1.0 } else { (-diff.sin() * 2.0).clamp(-1.0, 1.0) };
                p.step(Some(&Input { look: [turn, (-0.1 - s.pitch).clamp(-1.0, 1.0)], ..Default::default() }), PICTURE).unwrap();
            }
            p.hold(rat0, [far, 0.0, 0.0]);
            let n = opens(&mut p).unwrap_or_else(|| panic!("behind={behind} far={far}: failed to open: now={:?} fight={:?} rat={:?} state={:?}", now(&p), p.fight(), p.walker(rat0), p.state()));
            assert_eq!(n.who, i32::from(rat0));
            rest(&mut p, 20, PICTURE); // open eases 0 -> 1 in 0.25 s
            let sc = playcheck::aimed::scene(&mut p, &style);
            assert!(sc.target_h > 1.0 && sc.chosen_found == 1, "behind={behind} far={far}: {sc:?}");
            let d = dist(sc.eye, sc.target_mid);
            let scale_y = base_scale_y * (1.0 + sc.closer);
            let share = (sc.target_h * scale_y / d) / 448.0;
            let head = p.state().head;
            let start_d = dist(head, sc.target_mid);
            let d_want = sc.target_h * scale_y / (0.6 * 448.0);
            assert!(d >= 40.0 - 0.1, "behind={behind} far={far}: camera too close d={d}");
            if start_d > d_want + 2.0 {
                assert!((share - 0.6).abs() < 0.06, "behind={behind} far={far}: share={share:.3} d={d:.1} d_want={d_want:.1}");
            } else {
                assert!(dist(sc.eye, head) < 1.0, "behind={behind} far={far}: near target should stay at head");
            }
            assert_eq!(sc.behind_shown, 0, "player body must not block zoomed VATS camera");
            assert_eq!(sc.held_shown, 0, "held weapon must not block zoomed VATS camera");
            press(&mut p, L2, PICTURE);
        }
    }

    // Wall clamp: low bar at x=300 (height 0..74) blocks the camera advance ray toward mid height
    // while leaving the rat's head ray clear so VATS reliably opens.
    let wall_x = 300.0f32;
    let wall = [
        [[wall_x, -200.0, 0.0], [wall_x, 200.0, 0.0], [wall_x, 200.0, 74.0]],
        [[wall_x, -200.0, 0.0], [wall_x, 200.0, 74.0], [wall_x, -200.0, 74.0]],
        [[wall_x, -200.0, 0.0], [wall_x, 200.0, 74.0], [wall_x, 200.0, 0.0]],
        [[wall_x, -200.0, 0.0], [wall_x, -200.0, 74.0], [wall_x, 200.0, 74.0]],
    ];
    let set2 = open_set(&wall);
    let [r0, r1, r2] = set2.rats();
    let mut p = armed(&set2);
    p.kill(r1);
    p.kill(r2);
    p.put([0.0, 0.0, 0.0]);
    p.enemies(r0);
    p.set_value(GUNS, 100.0);
    p.hold(r0, [600.0, 0.0, 0.0]);
    ready(&set2, &mut p, r0);
    for _ in 0..80 {
        let s = p.state();
        let diff = -s.yaw;
        let turn = if diff.cos() < 0.0 { 1.0 } else { (-diff.sin() * 2.0).clamp(-1.0, 1.0) };
        p.step(Some(&Input { look: [turn, (-0.1 - s.pitch).clamp(-1.0, 1.0)], ..Default::default() }), PICTURE).unwrap();
    }
    p.hold(r0, [600.0, 0.0, 0.0]);
    assert!(opens(&mut p).is_some(), "expected VATS to open over low wall: now={:?} rat={:?} state={:?}", now(&p), p.walker(r0), p.state());
    rest(&mut p, 20, PICTURE);
    let sc = playcheck::aimed::scene(&mut p, &style);
    assert!(sc.eye[0] < wall_x - 8.0, "camera crossed wall at x={wall_x}: eye={:?}", sc.eye);
}

/// 23.20 (B2): while choosing, scene is slightly darkened, unchosen body is dimmed (<= 1.0, not brightened 1.6x),
/// and chosen part is overlaid in pulsing interface colour (`STYLE_ACCENT`) before menus_draw panels.
#[test]
fn vats_highlight_dims_scene_and_pulses_chosen_part() {
    let style = Aligned::new(&roomtool::style::ours().write().unwrap());
    let accent = playcheck::aimed::style_accent(&style);
    let set = set_of(patient, &[], Some(quick()));
    let [rat0, rat1, rat2] = set.rats();
    let mut p = armed(&set);
    p.kill(rat1);
    p.kill(rat2);
    ready(&set, &mut p, rat0);
    assert!(opens(&mut p).is_some());
    rest(&mut p, 20, PICTURE);

    let sc1 = playcheck::aimed::scene(&mut p, &style);
    let q1 = playcheck::aimed::quads(&p);
    assert_eq!(sc1.chosen_found, 1);
    assert!(sc1.tint.iter().all(|&t| t <= 1.001), "unchosen body must be dimmed, not brightened: {:?}", sc1.tint);
    assert!(!q1.is_empty());
    // First quad is the full-screen darkening overlay (0, 0, 640, 448, black, 0 < alpha < 0x80).
    let (r0, c0, t0) = q1[0];
    let a0 = c0 >> 24;
    assert_eq!((r0, c0 & 0x00ff_ffff, t0), ([0, 0, 640, 448], 0, 0xffff), "missing scene dimming quad: {:?}", q1[0]);
    assert!(a0 > 0x10 && a0 < 0x70, "dimming alpha out of range: {a0:#x}");

    // No 2D scanline quads in STYLE_ACCENT (eliminates foreground bleed); chosen part uses 3D VU1 pick_rgb tint.
    let accent_rgb = [accent & 0xff, (accent >> 8) & 0xff, (accent >> 16) & 0xff];
    let has_scanlines = |qs: &[([i32; 4], u32, i32)]| -> bool {
        qs.iter().skip(1).any(|(r, c, t)| *t == 0xffff && (*c & 0x00ff_ffff) == accent && r[3] == 4)
    };
    assert!(!has_scanlines(&q1), "2D scanline quads must be removed (accent={accent:#06x})");
    assert!(sc1.pick_rgb.iter().any(|&v| v > 0), "missing 3D pick_rgb tint for chosen part");
    assert!(sc1.pick_rgb.iter().all(|&v| v <= 224), "pick_rgb must stay <= 224 (MOST_TINT): {:?}", sc1.pick_rgb);
    let dom = |rgb: [u8; 3]| rgb.iter().enumerate().max_by_key(|(_, &v)| v).unwrap().0;
    let dom_u = |rgb: [u32; 3]| rgb.iter().enumerate().max_by_key(|(_, &v)| v).unwrap().0;
    assert_eq!(dom(sc1.pick_rgb), dom_u(accent_rgb), "pick_rgb dominant channel {:?} must match accent {:?}", sc1.pick_rgb, accent_rgb);

    // Advance ~0.5 s of real time (~half a pulse cycle at 6 rad/s) and confirm 3D pick_rgb pulses plainly.
    rest(&mut p, 15, PICTURE);
    let sc2 = playcheck::aimed::scene(&mut p, &style);
    let q2 = playcheck::aimed::quads(&p);
    assert!(!has_scanlines(&q2), "2D scanline quads must stay removed on later frame");
    assert!(sc2.pick_rgb.iter().all(|&v| v <= 224), "pick_rgb must stay <= 224: {:?}", sc2.pick_rgb);
    let sum = |rgb: [u8; 3]| rgb.iter().map(|&x| i32::from(x)).sum::<i32>();
    assert!(sum(sc1.pick_rgb).abs_diff(sum(sc2.pick_rgb)) >= 25, "chosen-part pick_rgb must pulse over time: {:?} vs {:?}", sc1.pick_rgb, sc2.pick_rgb);
}

/// 23.21 (B3): opening, choosing, queueing, refusing, going, and leaving emit dedicated `Cue::VATS` cues (80..=85)
/// without emitting generic menu clicks (24..=31).
#[test]
fn vats_events_emit_dedicated_cues() {
    const MENU_RANGE: std::ops::RangeInclusive<u8> = 24..=31;
    const VATS_ENTER: u8 = 80;
    const VATS_MOVE: u8 = 81;
    const VATS_QUEUE: u8 = 82;
    const VATS_REFUSE: u8 = 83;
    const VATS_GO: u8 = 84;
    const VATS_EXIT: u8 = 85;

    let set = set_of(thrown(|t| t.way = story::throw::WAITS), &[], Some(quick()));
    let [rat0, rat1, rat2] = set.rats();
    let mut p = armed(&set);
    p.kill(rat1);
    p.kill(rat2);
    ready(&set, &mut p, rat0);

    // 1. Refuse: nobody aims with a mine (23.18).
    p.set_value(AGILITY, 1.0);
    p.give(set.f(BOMB), 1);
    event(&mut p, Event::Wear, set.f(BOMB));
    rest(&mut p, 30, PICTURE);
    press(&mut p, L2, PICTURE);
    let h_refuse = p.happens();
    assert!(h_refuse.iter().any(|h| h.0 == VATS_REFUSE && h.1 == 0), "expected VATS_REFUSE on disallowed L2, got {h_refuse:?}");
    event(&mut p, Event::Wear, set.f(PEG_GUN));
    rest(&mut p, 30, PICTURE);
    ready(&set, &mut p, rat0);

    // 2. Open -> VATS_ENTER, no generic menu click.
    let mut saw_enter = false;
    let mut n = press(&mut p, L2, PICTURE);
    for _ in 0..70 {
        let h = p.happens();
        assert!(!h.iter().any(|x| MENU_RANGE.contains(&x.0)), "generic menu click during VATS open: {h:?}");
        if h.iter().any(|x| x.0 == VATS_ENTER && x.1 == 0) {
            saw_enter = true;
        }
        if n.state == CHOOSES {
            break;
        }
        n = press(&mut p, 0, PICTURE);
    }
    assert!(saw_enter && n.state == CHOOSES, "expected VATS_ENTER when entering CHOOSES");

    // 3. Choose another part -> VATS_MOVE.
    press(&mut p, DOWN, PICTURE);
    let h_move = p.happens();
    assert!(h_move.iter().any(|x| x.0 == VATS_MOVE && x.1 == 0), "expected VATS_MOVE, got {h_move:?}");
    assert!(!h_move.iter().any(|x| MENU_RANGE.contains(&x.0)), "generic menu click on VATS move: {h_move:?}");

    // 4. Queue a shot -> VATS_QUEUE.
    press(&mut p, R1, PICTURE);
    let h_queue = p.happens();
    assert!(h_queue.iter().any(|x| x.0 == VATS_QUEUE && x.1 == 0), "expected VATS_QUEUE, got {h_queue:?}");
    assert!(!h_queue.iter().any(|x| MENU_RANGE.contains(&x.0)), "generic menu click on VATS queue: {h_queue:?}");

    // 5. Refuse on R1 once AP is spent.
    for _ in 0..8 {
        press(&mut p, R1, PICTURE);
    }
    let h_r1_refuse = p.happens();
    assert!(h_r1_refuse.iter().any(|x| x.0 == VATS_REFUSE && x.1 == 0), "expected VATS_REFUSE on unqueued R1, got {h_r1_refuse:?}");

    // 6. Go -> VATS_GO, no generic menu click.
    press(&mut p, CROSS, PICTURE);
    let h_go = p.happens();
    assert!(h_go.iter().any(|x| x.0 == VATS_GO && x.1 == 0), "expected VATS_GO, got {h_go:?}");
    assert!(!h_go.iter().any(|x| MENU_RANGE.contains(&x.0)), "generic menu click on VATS go: {h_go:?}");
    while now(&p).state == PLAYS {
        press(&mut p, 0, PICTURE);
    }

    // 7. Exit -> VATS_EXIT, no generic menu click.
    ready(&set, &mut p, rat0);
    assert!(opens(&mut p).is_some());
    press(&mut p, L2, PICTURE);
    let h_exit = p.happens();
    assert!(h_exit.iter().any(|x| x.0 == VATS_EXIT && x.1 == 0), "expected VATS_EXIT, got {h_exit:?}");
    assert!(!h_exit.iter().any(|x| MENU_RANGE.contains(&x.0)), "generic menu click on VATS exit: {h_exit:?}");
}

/// 23.4, 23.15: a throw that was drawn back before L2 is not thrown when the button comes up on the page: neither beside the queue nor without one.
#[test]
fn a_throw_drawn_back_waits_for_a_new_press() {
    let set = set_of(patient, &[], Some(quick()));
    let (me, pot, rat) = (set.f(id::ME), set.f(BOMB), set.rats()[0]);
    for goes in [true, false] {
        let mut p = holds(&set, BOMB, 6);
        ready(&set, &mut p, rat);
        let holds_it = |p: &mut Playing, pressed: u16| {
            p.step(Some(&Input { pressed, held: R1 | pressed, ..Default::default() }), PICTURE).unwrap();
        };
        holds_it(&mut p, R1);
        (0..6).for_each(|_| holds_it(&mut p, 0));
        assert_eq!(p.count(me, pot), 6);
        holds_it(&mut p, L2);
        for _ in 0..70 {
            if now(&p).state == CHOOSES && now(&p).looked == now(&p).count {
                break;
            }
            holds_it(&mut p, 0);
        }
        assert_eq!(now(&p).state, CHOOSES);
        rest(&mut p, 3, PICTURE);
        if goes {
            press(&mut p, R1, PICTURE);
            press(&mut p, CROSS, PICTURE);
        } else {
            press(&mut p, CIRCLE, PICTURE);
        }
        while now(&p).state != OFF {
            press(&mut p, 0, PICTURE);
        }
        rest(&mut p, 30, PICTURE);
        assert_eq!(p.count(me, pot), 6 - i32::from(goes), "one that nobody sent, with a queue: {goes}");
        assert!(goes || !FLYING(&p));
    }
}

/// 23.11: who makes peace while the queue plays is no enemy any more: what is still queued is left out and costs nothing, and the fight does not begin again.
#[test]
fn who_makes_peace_is_not_struck() {
    let set = set_of(calm, &[], Some(quick()));
    let rat = set.rats()[2];
    for weapon in [PEG_GUN, POKER] {
        let (mut made, mut air) = (0, 0);
        for round in 0..12 {
            let mut p = if weapon == POKER { holds(&set, POKER, 1) } else { armed(&set) };
            p.set_value(GUNS, 100.0);
            p.set_value(MELEE, 100.0);
            p.enemies(rat);
            let at = p.walker(rat).unwrap().0;
            p.put([at[0] + 90.0, at[1] + 5.0 * round as f32, at[2]]);
            rest(&mut p, 2, PICTURE);
            p.set_value(HEALTH, 100_000.0);
            set.face(&mut p, rat);
            let Some(n) = opens(&mut p).filter(|n| n.who == i32::from(rat)) else { continue };
            (0..3).for_each(|_| _ = press(&mut p, R1, PICTURE));
            let queued = now(&p).queued;
            press(&mut p, CROSS, PICTURE);
            while now(&p).state == PLAYS && now(&p).rolls == n.rolls {
                press(&mut p, 0, PICTURE);
            }
            // In the middle of the blow that follows, too: the arm comes down, and meets nobody.
            for _ in 0..round * if weapon == POKER { 4 } else { 1 } {
                press(&mut p, 0, PICTURE);
            }
            if now(&p).state != PLAYS || now(&p).next >= queued {
                continue;
            }
            p.peace(rat);
            let (health, points, rolls) = (p.enemy(rat).1, now(&p).points, now(&p).rolls);
            while now(&p).state != OFF {
                let n = press(&mut p, 0, PICTURE);
                assert_eq!(p.enemy(rat), (0, health), "struck after the peace: {n:?}");
                assert!(n.points >= points - 0.01, "paid for nothing: {points}, {n:?}");
            }
            made += 1;
            air += now(&p).rolls - rolls;
        }
        println!("{weapon}: {made} times, {air} blows into the air");
        assert!(made > 3 && (weapon != POKER || air > 1), "{made} with {weapon}, {air} into the air");
    }
}

/// 23.14: nobody runs over an edge towards them: the blow is left out, as at a rail.
#[test]
fn a_blow_does_not_run_over_an_edge() {
    let floor = |x0: f32, x1: f32| {
        let c = [[x0, -300.0, 800.0], [x1, -300.0, 800.0], [x1, 200.0, 800.0], [x0, 200.0, 800.0]];
        [[c[0], c[1], c[2]], [c[0], c[2], c[3]]]
    };
    let (bare, steep) = (floor(-90.0, 200.0), [[-200.0, 800.0], [-90.0, 560.0]].map(|[x, z]| [[x, -300.0, z], [x, 200.0, z]]));
    let slope = [[steep[0][0], steep[1][0], steep[1][1]], [steep[0][0], steep[1][1], steep[0][1]]]; // 65 degrees: nobody stands there
    for beyond in [bare.to_vec(), [bare, slope].concat()] {
        no_run_over(&[&floor(-500.0, -200.0)[..], &beyond].concat());
    }
}
fn no_run_over(land: &[[[f32; 3]; 3]]) {
    let set = set_of(patient, land, Some(quick()));
    let mut p = holds(&set, POKER, 1);
    let rat = set.rats()[0];
    let mut seen = 0;
    for _ in 0..8 {
        p.set_value(HEALTH, 100_000.0);
        p.hold(rat, [-60.0, -80.0, 800.0]);
        p.put([-240.0, -80.0, 800.0]);
        rest(&mut p, 2, PICTURE);
        set.face(&mut p, rat);
        p.hold(rat, [-60.0, -80.0, 800.0]);
        if opens(&mut p).is_none() {
            rest(&mut p, 10, 0.1);
            continue;
        }
        press(&mut p, R1, PICTURE);
        press(&mut p, CROSS, PICTURE);
        while now(&p).state == PLAYS {
            p.hold(rat, [-60.0, -80.0, 800.0]);
            press(&mut p, 0, PICTURE);
        }
        rest(&mut p, 10, PICTURE);
        let feet = p.state().feet;
        assert!(feet[2] > 790.0 && feet[0] < -190.0, "fell: {feet:?}");
        seen += 1;
        rest(&mut p, 60, 0.1);
    }
    assert!(seen > 3, "{seen}");
}

/// 23.21: a special blow that cannot be queued is refused as a shot is; where there is none, SQUARE says nothing.
#[test]
fn a_special_blow_that_is_refused_is_heard() {
    const VATS_REFUSE: u8 = 83;
    let set = set_of(patient, &[], Some(quick()));
    let rat = set.rats()[0];
    for (melee, wanted) in [(100.0, true), (1.0, false)] {
        let mut p = holds(&set, POKER, 1);
        p.set_value(MELEE, melee);
        ready(&set, &mut p, rat);
        assert!(opens(&mut p).is_some());
        let heard = |p: &Playing| p.happens().iter().any(|x| x.0 == VATS_REFUSE);
        let mut last = -1;
        while now(&p).queued != last {
            last = now(&p).queued;
            press(&mut p, SQUARE, PICTURE);
            assert!(now(&p).queued == last || !heard(&p));
        }
        assert_eq!((heard(&p), last > 0), (wanted, wanted));
    }
}

/// 21.30, 21.35, 21.36 and 23.11: whatever is cut off by an aimed shot, the chosen part or the hand with the weapon too, the rest of the queue is left out and costs
/// nothing, nobody can aim at who lies there, and it is still gone after loading.
#[test]
fn what_an_aimed_shot_cuts_off_stays_off() {
    use playcheck::sever;
    const LAST: i32 = 3;
    let mut table = quick();
    for b in &mut table.bodies {
        b.parts.iter_mut().filter(|p| p.name == "Front legs").for_each(|p| p.limb = 28); // the arm with the weapon
    }
    let change = |s: &mut story::Story| {
        patient(s);
        let (kind, gun, poker, pot) = (s.known_form(RAT_KIND).unwrap(), s.known_form(PEG_GUN).unwrap(), s.known_form(POKER).unwrap(), s.known_form(BOMB).unwrap());
        s.persons.iter_mut().find(|p| p.form == kind).unwrap().health = 1;
        s.weapons.iter_mut().filter(|w| [gun, poker, pot].contains(&w.item)).for_each(|w| w.flags = w.flags & !0x30 | 0x10); // cuts
    };
    let set = set_of(change, &[], Some(table));
    let rat = set.rats()[0];
    let mut cut = [0; 6];
    for (weapon, rounds) in [(PEG_GUN, 24), (POKER, 24), (BOMB, 4)] {
        for round in 0..rounds {
            let mut p = if weapon == PEG_GUN { armed(&set) } else { holds(&set, weapon, 6) };
            set.rats()[1..].iter().for_each(|&w| p.kill(w));
            for skill in [GUNS, MELEE] {
                p.set_value(skill, 100.0);
            }
            let at = p.walker(rat).unwrap().0;
            p.put([(at[0] + if weapon == BOMB { 300.0 } else { 80.0 }).clamp(-600.0, 300.0), at[1], at[2]]);
            rest(&mut p, 2, PICTURE);
            ready(&set, &mut p, rat);
            if opens(&mut p).is_none() {
                continue;
            }
            (0..round % LAST).for_each(|_| _ = press(&mut p, DOWN, PICTURE));
            let part = now(&p).part;
            (0..3).for_each(|_| _ = press(&mut p, R1, PICTURE));
            let mut n = press(&mut p, CROSS, PICTURE);
            while n.state == PLAYS && p.enemy(rat).1 > 0.0 {
                n = press(&mut p, 0, PICTURE);
            }
            if p.enemy(rat).1 > 0.0 {
                continue;
            }
            let (points, gone) = (n.points, sever::mask(&mut p, rat));
            for _ in 0..200 {
                n = press(&mut p, 0, PICTURE);
                assert!(n.points >= points - 0.01, "paid for who is dead: {n:?}");
            }
            assert_eq!(n.state, OFF);
            if weapon != BOMB && gone != 0 {
                assert_eq!(gone, [1 << sever::SEVER_HEAD, gone & 1, 1 << sever::SEVER_R_ARM, 1 << sever::SEVER_R_LEG, 0][part as usize], "aimed at {part}");
            }
            (0..6).filter(|k| gone >> k & 1 != 0).for_each(|k| cut[k] += 1);
            assert!(opens(&mut p).is_none(), "one can aim at the dead");
            press(&mut p, 0, PICTURE);
            let mut kept = None;
            for _ in 0..40 {
                kept = p.save(1);
                if kept.is_some() {
                    break;
                }
                rest(&mut p, 10, 0.1);
            }
            let mut q = Playing::new(&set.files, &errands(&[]), None);
            q.take(&kept.expect("a moment to save"), 1);
            rest(&mut q, 5, PICTURE);
            assert_eq!(sever::mask(&mut q, rat), gone, "after loading");
            assert!(opens(&mut q).is_none(), "one can aim at the dead after loading");
        }
    }
    println!("cut off: {cut:?}");
    assert!(cut[usize::from(sever::SEVER_HEAD)] > 3 && cut[usize::from(sever::SEVER_R_ARM)] > 3, "{cut:?}");
}

/// From above, the parts of a queue that plays: how fast the world goes in each, and for how many real seconds.
fn parts_of(p: &mut Playing, mut n: Now, dt: f32, mut each: impl FnMut(&mut Playing, &Now) -> u16) -> Vec<(f32, f32)> {
    let mut parts: Vec<(f32, f32)> = Vec::new();
    while n.state == PLAYS {
        match parts.last_mut() {
            Some(l) if l.0 == n.speed => l.1 += dt,
            _ => parts.push((n.speed, dt)),
        }
        let b = each(p, &n);
        n = press(p, b, dt);
    }
    parts
}
const SHOT: f32 = 0.5;
const HIT: f32 = 0.25;
const LONG: f32 = 0.2;

/// 23.22 ("a hit is shown for so long only", "nothing leaves while a hit is shown"): half a second for a hit in the middle of a queue, nearly two for the last one and for one that kills; between
/// them the next one leaves in less than one. CIRCLE cuts a hit short and nothing else.
#[test]
fn a_hit_is_held_and_the_last_one_for_longer() {
    let weak = |s: &mut story::Story| {
        patient(s);
        let kind = s.known_form(RAT_KIND).unwrap();
        s.persons.iter_mut().find(|p| p.form == kind).unwrap().health = 1;
    };
    let (tough, weak) = (set_of(patient, &[], Some(quick())), set_of(weak, &[], Some(quick())));
    let mut most = 0.0f32;
    let mut killed = 0;
    for (set, dt, cuts) in [(&tough, 1.0 / 60.0, false), (&tough, PICTURE, false), (&tough, PICTURE, true), (&weak, PICTURE, false), (&weak, PICTURE, true)] {
        for round in 0..6 {
            let mut p = armed(set);
            if !into(set, &mut p, PLAYS, 3) {
                continue;
            }
            let queued = now(&p).queued;
            let rat = set.rats()[0];
            let (mut before, mut kills, mut held) = (now(&p), 0, 0);
            let n = before;
            let parts = parts_of(&mut p, n, dt, |p, n| {
                let holds = n.holds > 0.0;
                assert_eq!(n.speed, if !holds { SHOT } else if n.last == 1 || n.speed == LONG { LONG } else { HIT });
                assert!(!holds || before.holds <= 0.0 || (n.holds < before.holds && (n.rolls, n.next) == (before.rolls, before.next)), "{n:?} after {before:?}");
                if holds && before.holds <= 0.0 {
                    let dead = p.enemy(n.whom as story::Form).1 <= 0.0;
                    assert_eq!(n.speed == LONG, dead || n.next == n.queued, "{n:?}");
                    kills += i32::from(dead);
                }
                held = if holds { held + 1 } else { 0 };
                before = *n;
                if cuts && (held == 4 || !holds) { CIRCLE } else { 0 }
            });
            killed += kills;
            let n = now(&p);
            assert!(queued > 1 && n.rolls > 0, "{n:?}");
            assert!(parts.last().unwrap().0 == LONG || p.enemy(rat).1 <= 0.0, "{parts:?}");
            for (i, &(speed, real)) in parts.iter().enumerate() {
                let wanted = if speed == SHOT { None } else if cuts { Some(4.0 * dt) } else if speed == HIT { Some(0.5) } else { Some(1.8) };
                assert!(wanted.is_none_or(|w| (real - w).abs() < 1.1 * dt), "round {round}: {parts:?}");
                if speed == SHOT && i + 1 < parts.len() {
                    assert!((0.4..0.85).contains(&real), "round {round}: {parts:?}");
                    most = most.max(real);
                }
            }
            if kills == 0 {
                assert_eq!(parts.iter().filter(|p| p.0 != SHOT).count() as i32, n.rolls, "{parts:?}");
            }
        }
    }
    println!("at most {most} s until one leaves; {killed} killed");
    assert!(killed > 5);
}

/// 23.22 and 23.16: what is thrown is not held when it leaves the hand, but once, when all of it has gone off.
#[test]
fn what_is_thrown_is_held_when_it_goes_off() {
    let set = set_of(thrown(|_| ()), &[], Some(quick()));
    let rat = set.rats()[0];
    let mut held = 0;
    for _ in 0..4 {
        let mut p = holds(&set, BOMB, 6);
        let at = p.walker(rat).unwrap().0;
        p.put([(at[0] + 300.0).clamp(-600.0, 300.0), at[1], at[2]]);
        rest(&mut p, 2, PICTURE);
        if !into(&set, &mut p, PLAYS, 2) {
            continue;
        }
        let mut flew = false;
        let n = now(&p);
        let parts = parts_of(&mut p, n, PICTURE, |p, n| {
            flew |= FLYING(p);
            assert!(n.holds <= 0.0 || (!FLYING(p) && n.next == n.queued), "held while one flies: {n:?}");
            0
        });
        assert!(flew);
        assert!(parts.len() == 2 && parts[1].0 == LONG, "{parts:?}");
        held += 1;
    }
    assert!(held > 1);
}

/// The yard cut into squares, of which one is loaded at a time.
fn in_squares(change: impl FnOnce(&mut story::Story)) -> Set {
    let mut t = tale::make();
    change(&mut t.story);
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let mut casts = t.casts.into_iter().map(Some);
    let first = casts.next().unwrap();
    let bytes = quick().behind(t.story.bytes());
    let files = Files::new(&bytes, &rooms[..1], &[first], &t.looks).unwrap().with_land(&squares::land(&t.rooms[1], false), casts.next().unwrap().as_deref()).unwrap();
    Set { files, story: t.story, walls: t.rooms[1].collision.triangles.clone() }
}
/// Which square of `squares::land` that is in.
fn square(at: [f32; 3]) -> i32 {
    let k = |v: f32, low: f32| ((v - low) / 256.0).floor() as i32;
    k(at[1], -kilnlight::yard::HALF_Y - 4.0) * 4 + k(at[0], -kilnlight::yard::HALF_X - 32.0)
}
fn length(v: [f32; 3]) -> f32 {
    v.iter().map(|v| v * v).sum::<f32>().sqrt()
}
/// Where that is in the picture: right and up of the middle, 1 is the edge.
fn on_screen(eye: [f32; 3], yaw: f32, pitch: f32, closer: f32, p: [f32; 3]) -> [f32; 2] {
    let d = [0, 1, 2].map(|k| p[k] - eye[k]);
    let ((sy, cy), (sp, cp)) = (yaw.sin_cos(), pitch.sin_cos());
    let (x, y, z) = (sy * d[0] - cy * d[1], -cy * sp * d[0] - sy * sp * d[1] + cp * d[2], cy * cp * d[0] + sy * cp * d[1] + sp * d[2]);
    let k = 1.0 + closer;
    if z < 6.0 { [f32::INFINITY; 2] } else { [x * 333.6 * k / z / 256.0, y * 389.2 * k / z / 224.0] }
}
const TALL: f32 = 389.2 / 448.0; // the picture's height for one of 1 high, 1 away

/// 23.23 and 23.24: one is hit in a picture from beside them only where the land holds what is seen, nothing is between, and there are 40 units of room; otherwise from the player's eyes with
/// the lens. In both they fill the picture as told, and who falls and what is cut off stays in it.
#[test]
fn a_hit_is_seen_from_where_there_is_room() {
    use playcheck::sever;
    let style = Aligned::new(&roomtool::style::ours().write().unwrap());
    let weak = |s: &mut story::Story| {
        patient(s);
        let (kind, gun) = (s.known_form(RAT_KIND).unwrap(), s.known_form(PEG_GUN).unwrap());
        s.persons.iter_mut().find(|p| p.form == kind).unwrap().health = 1;
        s.weapons.iter_mut().filter(|w| w.item == gun).for_each(|w| w.flags = w.flags & !0x30 | 0x10); // cuts
    };
    // Somebody of the shape of a person, who falls as one, in the middle of the yard.
    const SOMEBODY: u32 = 0xc003;
    let person = |s: &mut story::Story| {
        let at = |s: &story::Story, f: story::Form| s.forms[usize::from(f)].index as usize;
        let mut placed = s.placed[at(s, s.known_form(id::POTTER).unwrap())].clone();
        let mut kind = s.persons[at(s, placed.base)].clone();
        kind.form = s.define(0xc002, story::Kind::Person, s.persons.len());
        kind.health = 30_000; // the rats are at them first
        placed.form = s.define(SOMEBODY, story::Kind::Placed, s.placed.len());
        (placed.base, placed.place, placed.at) = (kind.form, s.form(id::YARD), [-150.0, 0.0, 0.0]);
        s.persons.push(kind);
        s.placed.push(placed);
    };
    let sets = [set_of(patient, &[], Some(quick())), set_of(weak, &[], Some(quick())), in_squares(patient), set_of(person, &[], Some(quick()))];
    let (mut from, mut fallen, mut pieces, mut other, mut rags) = ([[0; 2]; 4], [0; 2], [0; 2], 0, 0);
    for (which, set) in sets.iter().enumerate() {
        let mut r = 7 + which as u64;
        for round in 0..60 {
            let mut p = armed(set);
            p.set_ragdolls(round % 2 == 0);
            let rat = if which == 3 { set.f(SOMEBODY) } else { set.rats()[round % 3] };
            if which == 3 {
                set.rats().iter().for_each(|&w| p.kill(w));
                p.enemies(rat);
                p.wound(rat, p.enemy(rat).1 - 1.0);
            }
            let at = p.walker(rat).unwrap().0;
            let (a, far) = (random(&mut r) * 6.3, 60.0 + random(&mut r) * 350.0);
            p.put([(at[0] + a.cos() * far).clamp(-440.0, 440.0), (at[1] + a.sin() * far).clamp(-340.0, 340.0), at[2]]);
            rest(&mut p, 10, PICTURE);
            ready(set, &mut p, rat);
            if opens(&mut p).is_none() {
                continue;
            }
            (0..2).for_each(|_| _ = press(&mut p, R1, PICTURE));
            let mut n = press(&mut p, CROSS, PICTURE);
            let (mut was, mut still, mut walked) = (n, [0.0f32; 3], 0);
            while n.state == PLAYS {
                if n.hit == 0 {
                    (was, n) = (n, press(&mut p, 0, PICTURE));
                    continue;
                }
                let sc = playcheck::aimed::scene(&mut p, &style);
                assert_eq!((sc.eye, sc.closer), (n.eye, n.closer), "what is drawn is what was asked");
                assert_eq!(sc.held_shown, 0);
                assert!(sc.target_h > 0.0);
                let first = was.hit == 0 || was.rolls != n.rolls;
                let away = length([0, 1, 2].map(|k| sc.target_mid[k] - sc.eye[k]));
                let share = sc.target_h * TALL * (1.0 + sc.closer) / away;
                let seen = |at| on_screen(sc.eye, sc.yaw, sc.pitch, sc.closer, at);
                if first {
                    from[which][n.beside as usize] += 1;
                    still = sc.eye;
                    let m = seen(sc.target_mid);
                    assert!(m[0].abs() < 0.35 && m[1].abs() < 0.5, "they are not in the middle: {m:?}, {n:?}");
                }
                if n.beside == 1 {
                    assert_eq!(sc.eye, still, "the camera walks about");
                    if which == 2 && first {
                        assert_eq!(square(sc.eye), n.square, "beyond what is loaded: {n:?}");
                        other += i32::from(square(sc.target_mid) != n.square);
                    }
                }
                if n.beside == 1 && first {
                    let to = [0, 1, 2].map(|k| (sc.target_mid[k] - sc.eye[k]) / away);
                    let flat = to[0].hypot(to[1]);
                    let ways = [to, [-to[1] / flat, to[0] / flat, 0.0], [to[1] / flat, -to[0] / flat, 0.0], to.map(|v| -v)];
                    for (dir, least) in ways.iter().zip([away - 1.0, 40.0, 40.0, 40.0]) {
                        let wall = walls::first_wall(&set.walls, sc.eye, *dir);
                        assert!(wall >= least, "a wall {wall} from the camera, {least} wanted: {n:?}");
                    }
                    for w in set.rats().iter().filter(|&&w| p.enemy(w).1 > 0.0) {
                        let at = p.walker(*w).unwrap().0;
                        assert!((at[0] - sc.eye[0]).hypot(at[1] - sc.eye[1]) > 35.0, "somebody stands in the camera");
                    }
                    let wanted = if n.last == 1 { 0.7 } else { 0.6 };
                    assert!((share - wanted).abs() < 0.06 || (away < 80.0 && share < wanted), "they fill {share}: {n:?}");
                } else if n.beside == 0 {
                    assert!(length([0, 1, 2].map(|k| p.state().head[k] - sc.eye[k])) < 0.1);
                    let fits = share > 0.5 && (share < 0.8 || sc.closer == 0.0);
                    assert!((0.0..=4.0).contains(&sc.closer) && (!first || fits || sc.closer > 3.99), "they fill {share}: {n:?}");
                }
                walked += 1;
                if n.last == 1 && p.enemy(n.whom as story::Form).1 <= 0.0 && walked > 8 {
                    let skin = p.drawn_points(n.whom as story::Form);
                    assert!(!skin.is_empty(), "who fell is not drawn");
                    rags += i32::from(p.ragdoll_slot_probe(n.whom as story::Form).is_some());
                    let middle: [f32; 3] = std::array::from_fn(|k| skin.iter().map(|p| p[k]).sum::<f32>() / skin.len() as f32);
                    let m = seen(middle);
                    fallen[usize::from(m[0].abs() < 0.7 && m[1].abs() < 0.7)] += 1;
                    let (flags, at, _) = sever::piece_info(&mut p);
                    if flags[2] != 0 && flags[0] == n.whom {
                        let m = seen(at);
                        pieces[usize::from(m[0].abs() < 1.0 && m[1].abs() < 1.0)] += 1;
                    }
                }
                (was, n) = (n, press(&mut p, 0, PICTURE));
            }
        }
    }
    println!("from the eyes and beside: {from:?}, {other} of them with who is hit in another square; out of the picture and in it: the fallen {fallen:?} ({rags} by their own weight), pieces {pieces:?}");
    assert!(from.iter().all(|f| f[0] > 3 && f[1] > 10), "{from:?}");
    assert!(rags > 200 && fallen[1] > 200 && fallen[0] * 50 < fallen[1], "{fallen:?}");
    assert!(pieces[1] > 100 && pieces[0] * 10 < pieces[1], "{pieces:?}");
}

/// 23.19 with squares: the page's camera never goes to where the land that is loaded does not hold what is seen; then it is the lens that brings them near.
#[test]
fn the_page_looks_only_from_where_the_land_holds() {
    let style = Aligned::new(&roomtool::style::ours().write().unwrap());
    let set = in_squares(patient);
    let mut r = 5;
    let (mut goes, mut lens) = (0, 0);
    for round in 0..60 {
        let mut p = armed(&set);
        let rat = set.rats()[round % 3];
        let at = p.walker(rat).unwrap().0;
        let (a, far) = (random(&mut r) * 6.3, 200.0 + random(&mut r) * 400.0);
        p.put([(at[0] + a.cos() * far).clamp(-440.0, 440.0), (at[1] + a.sin() * far).clamp(-340.0, 340.0), at[2]]);
        rest(&mut p, 10, PICTURE);
        ready(&set, &mut p, rat);
        if opens(&mut p).is_none() {
            continue;
        }
        rest(&mut p, 12, PICTURE);
        let (sc, n) = (playcheck::aimed::scene(&mut p, &style), now(&p));
        let gone = length([0, 1, 2].map(|k| p.state().head[k] - sc.eye[k]));
        assert!(gone <= 0.1 || square(sc.eye) == n.square, "{gone} away, in square {} and {} is loaded", square(sc.eye), n.square);
        let share = sc.target_h * TALL * (1.0 + sc.closer) / length([0, 1, 2].map(|k| sc.target_mid[k] - sc.eye[k]));
        assert!(share > 0.54 || sc.closer > 3.99, "they fill {share}: {sc:?}");
        goes += i32::from(gone > 0.1);
        lens += i32::from(sc.closer > 0.31);
    }
    println!("{goes} times nearer, {lens} times with more lens");
    assert!(goes > 5 && lens > 5);
}

/// 23.26: while it plays there is nothing over the picture but who is hit and how they are; what is to be said waits.
#[test]
fn nothing_is_written_over_the_shots() {
    let style = Aligned::new(&roomtool::style::ours().write().unwrap());
    let set = set_of(patient, &[], Some(quick()));
    let mut p = armed(&set);
    let mut seen = 0;
    for _ in 0..4 {
        rest(&mut p, 200, PICTURE);
        p.give(set.f(BOMB), 1); // a line that says so
        rest(&mut p, 2, PICTURE);
        assert!(p.notes() == 1 && into(&set, &mut p, PLAYS, 2), "{}", p.notes());
        assert_eq!(now(&p).page, AIM); // for this one picture still
        press(&mut p, 0, PICTURE);
        while now(&p).state == PLAYS {
            _ = playcheck::aimed::scene(&mut p, &style);
            let all = playcheck::aimed::quads(&p);
            // A name of up to 240 in the middle, and the bar with its ground; and the edges turn red when the player is hurt.
            assert!(!all.is_empty() && all.iter().all(|(r, ..)| r[2] == 640 || r[3] == 448 || r[0] >= 200 && r[0] + r[2] <= 440 && r[1] >= 230 && r[1] + r[3] <= 275), "{all:?}");
            assert_eq!(p.notes(), 1, "it is gone unread");
            seen += 1;
            press(&mut p, 0, PICTURE);
        }
        rest(&mut p, 5, PICTURE);
        _ = playcheck::aimed::scene(&mut p, &style);
        assert!(p.notes() == 1 && playcheck::aimed::quads(&p).len() > 40, "it is not shown afterwards");
    }
    assert!(seen > 200);
}

/// 23.22: who hits the player while a hit is shown takes nothing; while the shots leave the part that the table says, and afterwards all.
#[test]
fn what_is_shown_costs_the_player_nothing() {
    let set = set_of(patient, &[], Some(quick()));
    let (me, gun, rat) = (set.f(id::ME), set.f(PEG_GUN), set.rats()[0]);
    let mut p = armed(&set);
    let hits = |p: &mut Playing| {
        let had = p.fight().health;
        for _ in 0..5 {
            p.strike_as(rat, me, gun);
        }
        had - p.fight().health
    };
    let mut lost = [(0, 0.0f32); 3];
    for _ in 0..3 {
        rest(&mut p, 200, PICTURE);
        assert!(into(&set, &mut p, PLAYS, 3));
        loop {
            let n = now(&p);
            let k = if n.state != PLAYS { 2 } else { usize::from(n.holds > 0.0) };
            let harm = hits(&mut p);
            assert_eq!(harm > 0.0, k != 1, "{harm} lost: {n:?}");
            lost[k] = (lost[k].0 + 1, lost[k].1 + harm);
            if k == 2 {
                break;
            }
            press(&mut p, 0, PICTURE);
        }
    }
    let [leaves, _, after] = lost.map(|(n, sum)| sum / n as f32);
    println!("{lost:?}");
    assert!((leaves / after - 0.75).abs() < 0.1, "{leaves} of {after}");
}

/// 23.23 and 23.9: in every picture, also in that in which a hit begins to be shown or ends, one looks from the player's eyes, from behind the player or, while it is shown, from beside
/// them; never from a place that belongs to the picture before.
#[test]
fn no_picture_is_seen_from_where_the_last_one_was() {
    let set = set_of(patient, &[], Some(quick()));
    let mut seen = [0; 4];
    for behind in [false, true] {
        for round in 0..12 {
            let mut p = armed(&set);
            if behind {
                press(&mut p, R2, PICTURE);
                rest(&mut p, 40, PICTURE);
            }
            let rat = set.rats()[round % 3];
            let at = p.walker(rat).unwrap().0;
            let a = round as f32 * 0.7;
            p.put([(at[0] + a.cos() * 220.0).clamp(-440.0, 440.0), (at[1] + a.sin() * 220.0).clamp(-340.0, 340.0), at[2]]);
            rest(&mut p, 10, PICTURE);
            ready(&set, &mut p, rat);
            if opens(&mut p).is_none() {
                continue;
            }
            (0..3).for_each(|_| _ = press(&mut p, R1, PICTURE));
            let (mut n, mut after, mut i) = (press(&mut p, CROSS, PICTURE), 0, 0);
            while after < 10 {
                let from = length([0, 1, 2].map(|k| n.eye[k] - p.state().head[k]));
                let s = p.state();
                if n.beside == 1 {
                    assert!(n.hit == 1 && s.behind == 1 && from > 30.0, "{n:?}");
                    seen[0] += 1;
                } else if s.behind == 1 {
                    assert!(n.hit == 0, "from behind while a hit is shown: {n:?}");
                    // As `behind_from` has it for the way that is looked in: behind the head and no farther than there.
                    let ahead = (n.eye[0] - s.head[0]) * s.yaw.cos() + (n.eye[1] - s.head[1]) * s.yaw.sin();
                    assert!(from < 135.0 && (from < 12.0 || ahead < 0.0), "{from} from the head, {ahead} ahead: {n:?}");
                    seen[1] += 1;
                } else {
                    assert!(from < 0.1, "{from} from the head: {n:?}");
                    seen[2 + usize::from(n.hit == 1)] += 1;
                }
                after += i32::from(n.state != PLAYS);
                i += 1;
                // Once let go early, too.
                n = press(&mut p, if round % 3 == 2 && i % 7 == 0 && n.state == PLAYS { CIRCLE } else { 0 }, PICTURE);
            }
        }
    }
    println!("pictures from beside, from behind, from the eyes, from the eyes with a hit: {seen:?}");
    assert!(seen.iter().all(|&n| n > 50), "{seen:?}");
}

#[test]
fn a_standing_target_keeps_their_head_in_the_hit_camera() {
    let style = Aligned::new(&roomtool::style::ours().write().unwrap());
    const SOMEBODY: u32 = 0xc004;
    let person = |s: &mut story::Story| {
        let at = |s: &story::Story, f: story::Form| s.forms[usize::from(f)].index as usize;
        let mut placed = s.placed[at(s, s.known_form(id::POTTER).unwrap())].clone();
        let mut kind = s.persons[at(s, placed.base)].clone();
        kind.form = s.define(0xc005, story::Kind::Person, s.persons.len());
        kind.health = 30_000;
        placed.form = s.define(SOMEBODY, story::Kind::Placed, s.placed.len());
        (placed.base, placed.place, placed.at) = (kind.form, s.form(id::YARD), [-150.0, 0.0, 0.0]);
        s.persons.push(kind);
        s.placed.push(placed);
    };
    let set = set_of(person, &[], Some(quick()));
    let mut checked = 0;
    for round in 0..24 {
        let mut p = armed(&set);
        let target = set.f(SOMEBODY);
        set.rats().iter().for_each(|&w| p.kill(w));
        p.enemies(target);
        let at = p.walker(target).unwrap().0;
        let a = round as f32 * 0.4;
        p.put([(at[0] + a.cos() * 180.0).clamp(-440.0, 440.0), (at[1] + a.sin() * 180.0).clamp(-340.0, 340.0), at[2]]);
        rest(&mut p, 10, PICTURE);
        ready(&set, &mut p, target);
        if opens(&mut p).is_none() {
            continue;
        }
        press(&mut p, R1, PICTURE);
        let mut n = press(&mut p, CROSS, PICTURE);
        let mut walked = 0;
        while n.state == PLAYS {
            if n.hit == 1 && n.last == 1 && n.beside == 1 {
                walked += 1;
                if walked == 1 {
                    let sc0 = playcheck::aimed::scene(&mut p, &style);
                    let pos0 = p.walker(target).unwrap().0;
                    // Target steps 35% closer toward the fixed side hit camera (as in vats-tu-sau-lung.mp4 ~0:22-0:23).
                    let moved = [pos0[0] + (sc0.eye[0] - pos0[0]) * 0.35, pos0[1] + (sc0.eye[1] - pos0[1]) * 0.35, pos0[2]];
                    p.hold(target, moved);
                }
                if walked >= 12 && p.enemy(target).1 > 0.0 {
                    let sc = playcheck::aimed::scene(&mut p, &style);
                    let pos = p.walker(target).unwrap().0;
                    let head_top = [pos[0], pos[1], pos[2] + sc.target_h];
                    let top = on_screen(sc.eye, sc.yaw, sc.pitch, sc.closer, head_top);
                    println!("round {round}: standing last hit-cam top_y={:.3} target_h={:.1} eye={:?} pos={:?}", top[1], sc.target_h, sc.eye, pos);
                    checked += 1;
                    assert!(top[1] <= 0.98, "round {round}: standing target head clipped above frame (top_y={:.3})", top[1]);
                    break;
                }
            }
            n = press(&mut p, 0, PICTURE);
        }
    }
    assert!(checked > 0, "did not observe standing Framed::LAST side hit camera");
}

/// 23.24: who stands after the last shot and falls only later is followed by the camera, too, and not with a jerk.
#[test]
fn the_hit_camera_follows_a_late_fall_without_a_jerk() {
    let style = Aligned::new(&roomtool::style::ours().write().unwrap());
    let set = set_of(|_| {}, &[], Some(quick()));
    let (mut seen, mut most) = ([0; 2], 0.0_f32);
    for round in 0..24 {
        let mut p = armed(&set);
        let target = set.rats()[0];
        let at = p.walker(target).unwrap().0;
        let a = round as f32 * 0.4;
        p.put([(at[0] + a.cos() * 180.0).clamp(-440.0, 440.0), (at[1] + a.sin() * 180.0).clamp(-340.0, 340.0), at[2]]);
        rest(&mut p, 10, PICTURE);
        ready(&set, &mut p, target);
        if opens(&mut p).is_none() {
            continue;
        }
        press(&mut p, R1, PICTURE);
        let mut n = press(&mut p, CROSS, PICTURE);
        let (mut pictures, mut before) = (0, None::<f32>);
        while n.state == PLAYS {
            if n.hit == 1 && n.last == 1 {
                let pitch = playcheck::aimed::scene(&mut p, &style).pitch;
                let turned = before.map_or(0.0, |b| (pitch - b).to_degrees().abs());
                most = most.max(turned);
                assert!(turned < 3.0, "round {round}, beside {}, picture {pictures}: the camera turns by {turned:.1} degrees at once", n.beside);
                before = Some(pitch);
                pictures += 1;
                if pictures == 24 {
                    p.kill(target);
                    seen[n.beside as usize] += 1;
                }
            }
            n = press(&mut p, 0, PICTURE);
        }
    }
    println!("{seen:?}, {most:.2} degrees at most");
    assert!(seen[0] > 0 && seen[1] > 0, "{seen:?}: not both cameras");
}

/// Pin somebody in place while turning to them, so a distance to the edge is exact.
fn face_pinned(p: &mut Playing, who: story::Form, at: [f32; 3]) {
    for _ in 0..60 {
        p.hold(who, at);
        let s = p.state();
        let mut a = (at[1] - s.feet[1]).atan2(at[0] - s.feet[0]) - s.yaw;
        while a > std::f32::consts::PI {
            a -= 2.0 * std::f32::consts::PI;
        }
        while a < -std::f32::consts::PI {
            a += 2.0 * std::f32::consts::PI;
        }
        let turn = if a.abs() > 2.0 { -a.signum() } else { -a.sin() * 2.0 };
        p.step(Some(&Input { look: [turn.clamp(-1.0, 1.0), ((-0.1 - s.pitch) * 2.0).clamp(-1.0, 1.0)], ..Default::default() }), PICTURE).unwrap();
    }
    p.hold(who, at);
}
/// L2 while pinning somebody in place.
fn open_pinned(p: &mut Playing, who: story::Form, at: [f32; 3]) -> Now {
    p.hold(who, at);
    let mut n = press(p, L2, PICTURE);
    for _ in 0..70 {
        if n.state == CHOOSES && n.who != 0 || n.state == OFF {
            break;
        }
        p.hold(who, at);
        n = press(p, 0, PICTURE);
    }
    n
}

/// 45.1: on the aimed-fire sheet of a weapon that is thrown and bursts, its own fuse and reach are told;
/// standing within its reach of the chosen enemy turns that line to the warning colour and says "you are in it".
#[test]
fn aimed_sheet_says_fuse_and_reach_and_warns_in_blast() {
    let bytes = roomtool::style::ours().write().unwrap();
    let style = Aligned::new(&bytes);
    let wrong = playcheck::aimed::style_wrong(&style);
    let mut seed = 0x51a7u64;
    let mut checked = 0;
    let (mut inside_edges, mut outside_edges) = (0, 0);

    // Both sides of the edge, for a weapon without a fuse and one with it.
    for (which, radius, fuse, way) in [
        (0, 140.0f32, 0.0f32, story::throw::BURSTS),
        (1, 300.0f32, 5.0f32, story::throw::ROLLS),
    ] {
        let set = set_of(thrown(move |t| (t.way, t.fuse, t.radius) = (way, fuse, radius as u16)), &[], Some(quick()));
        let rat = set.rats()[0];
        let pos = [0.0, -80.0, 0.0];
        for (side, dist) in [0, 1].iter().zip([radius - 1.0, radius + 1.0]) {
            let mut p = holds(&set, BOMB, 10);
            for &other in &set.rats()[1..] {
                p.kill(other);
            }
            p.put([-dist, -80.0, 0.0]);
            face_pinned(&mut p, rat, pos);
            let n = open_pinned(&mut p, rat, pos);
            assert_eq!((n.state, n.who), (CHOOSES, i32::from(rat)), "trial {which} side {side}: {n:?}");
            let feet = p.state().feet;
            let at = p.walker(rat).unwrap().0;
            let actual = ((at[0] - feet[0]).powi(2) + (at[1] - feet[1]).powi(2) + (at[2] - feet[2]).powi(2)).sqrt();
            let (f, r, warn) = (n.burst[0], n.burst[1], n.near != 0);
            assert!((f - fuse).abs() < 1e-3 && (r - radius / 70.0).abs() < 1e-3, "sheet data {f}/{r}");
            assert_eq!(warn, actual <= radius, "warn {warn} at {actual}, reach {radius}");
            if *side == 0 {
                assert!(actual < radius, "edge inside was {actual} of {radius}");
                assert!(warn);
                inside_edges += 1;
            } else {
                assert!(actual > radius, "edge outside was {actual} of {radius}");
                assert!(!warn);
                outside_edges += 1;
            }
            let _ = playcheck::aimed::scene(&mut p, &style);
            let q = playcheck::aimed::quads_uv(&p);
            let said = read_quads(&q, &bytes).join(" ");
            let metres = (radius / 70.0).round() as i32;
            assert!(said.contains("reaches") && said.contains(&format!("{metres} m")), "reach missing in {said:?}");
            if fuse > 0.0 {
                assert!(said.contains("goes off after") && said.contains(&format!("{fuse:.0} s")), "fuse missing in {said:?}");
            } else {
                assert!(!said.contains("goes off after"), "fuse shown for one without: {said:?}");
            }
            if warn {
                assert!(said.contains("you are in it"), "warning missing in {said:?}");
            } else {
                assert!(!said.contains("you are in it"), "warning outside: {said:?}");
            }
            let warning_ink = q.iter().any(|&(_, c, t, _)| t < 2 && (c & 0xffffff) == wrong);
            assert_eq!(warning_ink, warn, "warning colour at {actual} of {radius}");
            checked += 1;
        }
    }

    // Many throws, weapons, fuses and distances by chance.
    for trial in 0..16 {
        let launcher = trial % 3 == 0;
        let radius = (70.0 + (random(&mut seed) * 240.0).floor()) as u16;
        let fuse = match (trial / 2) % 3 {
            0 => 0.0,
            1 => 1.8,
            _ => 5.0,
        };
        let way = if fuse == 0.0 { story::throw::BURSTS } else { [story::throw::ROLLS, story::throw::JUMPS, story::throw::BURSTS][trial % 3] };
        let set = if launcher {
            set_of(
                move |s| {
                    patient(s);
                    let (gun, pot) = (s.known_form(PEG_GUN).unwrap(), s.known_form(BOMB).unwrap());
                    let t = *s.throws.iter().find(|t| t.item == pot).unwrap();
                    s.throws.push(story::Throw { item: gun, way, fuse, radius, falls: 0.3, speed: 1200, ..t });
                    s.throws.sort_by_key(|t| t.item);
                },
                &[],
                Some(quick()),
            )
        } else {
            set_of(thrown(move |t| (t.way, t.fuse, t.radius) = (way, fuse, radius)), &[], Some(quick()))
        };
        let mut p = if launcher { armed(&set) } else { holds(&set, BOMB, 10) };
        let rat = set.rats()[0];
        for &other in &set.rats()[1..] {
            p.kill(other);
        }
        if launcher {
            ready(&set, &mut p, rat);
        }
        let dist = 5.0 + random(&mut seed) * f32::from(radius) * 1.35;
        let pos = [0.0, -80.0, 0.0];
        p.put([-dist, -80.0, 0.0]);
        face_pinned(&mut p, rat, pos);
        let n = open_pinned(&mut p, rat, pos);
        assert_eq!((n.state, n.who), (CHOOSES, i32::from(rat)), "trial {trial}: {n:?}");
        let (before_state, before_digest) = (p.story_state().to_vec(), p.digest());
        let feet = p.state().feet;
        let at = p.walker(rat).unwrap().0;
        let actual = ((at[0] - feet[0]).powi(2) + (at[1] - feet[1]).powi(2) + (at[2] - feet[2]).powi(2)).sqrt();
        let (f, r, warn) = (n.burst[0], n.burst[1], n.near != 0);
        assert!((f - fuse).abs() < 1e-3 && (r - f32::from(radius) / 70.0).abs() < 1e-3, "trial {trial}: sheet data");
        assert_eq!(warn, actual <= f32::from(radius), "trial {trial}: warn at {actual} of {radius}");
        let _ = playcheck::aimed::scene(&mut p, &style);
        let q = playcheck::aimed::quads_uv(&p);
        let said = read_quads(&q, &bytes).join(" ");
        let metres = (f32::from(radius) / 70.0).round() as i32;
        assert!(said.contains("reaches") && said.contains(&format!("{metres} m")), "trial {trial}: {said:?}");
        assert_eq!(said.contains("you are in it"), warn, "trial {trial}: warning in {said:?}");
        let warning_ink = q.iter().any(|&(_, c, t, _)| t < 2 && (c & 0xffffff) == wrong);
        assert_eq!(warning_ink, warn, "trial {trial}: warning colour");
        assert_eq!((p.story_state(), p.digest()), (before_state.as_slice(), before_digest), "trial {trial}: showing the sheet changed the game");
        checked += 1;
    }
    assert!(checked >= 20 && inside_edges == 2 && outside_edges == 2, "checked {checked}, edges {inside_edges}/{outside_edges}");
}

/// 45.2: a mine in hand with L2 says why aimed fire does not open; if a mine already lies there,
/// say where it is and leave it.
#[test]
fn mine_in_hand_says_why_and_where_an_old_one_lies() {
    const MINE_TOLD: i32 = 30;
    let bytes = roomtool::style::ours().write().unwrap();
    let style = Aligned::new(&bytes);
    let set = set_of(thrown(|t| t.way = story::throw::WAITS), &[], Some(quick()));
    let (me, pot, rat) = (set.f(id::ME), set.f(BOMB), set.rats()[0]);
    let mut p = holds(&set, BOMB, 3);
    for &other in &set.rats()[1..] {
        p.kill(other);
    }
    p.put([-150.0, -80.0, 0.0]);
    face_pinned(&mut p, rat, [-50.0, -80.0, 0.0]);
    for _ in 0..200 {
        if p.notes() == 0 {
            break;
        }
        rest(&mut p, 10, 0.1);
    }
    // No mine lies there: a line says why it does not go.
    let n = press(&mut p, L2, PICTURE);
    assert_eq!((n.state, n.page), (OFF, NO_PAGE));
    assert_eq!(p.note_told(), MINE_TOLD, "mine refusal is not told");
    let _ = playcheck::aimed::scene(&mut p, &style);
    let q = playcheck::aimed::quads_uv(&p);
    let said = read_quads(&q, &bytes).join(" ");
    assert!(said.contains("mine") && said.contains("put down") && said.contains("waits"), "why missing: {said:?}");
    assert!(p.notes() > 0);

    // One lies ahead already: say where and leave it.
    p.kill(rat);
    for _ in 0..200 {
        if p.notes() == 0 {
            break;
        }
        rest(&mut p, 10, 0.1);
    }
    let feet = p.state().feet;
    let yaw = p.state().yaw;
    let at = [feet[0] + yaw.cos() * 140.0, feet[1] + yaw.sin() * 140.0, 30.0];
    assert!(p.throw(pot, me, at, [0.0, 0.0, -1.0], 80.0), "a mine cannot be laid");
    for _ in 0..400 {
        if p.flying().iter().any(|f| f.1[6] == 2.0) {
            break;
        }
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    let lying = p.flying();
    assert!(lying.iter().any(|f| f.1[6] == 2.0 && f.1[7] < 0.0), "mine does not lie: {lying:?}");
    let was = lying[0].1;
    let n = press(&mut p, L2, PICTURE);
    assert_eq!((n.state, n.page), (OFF, NO_PAGE));
    assert_eq!(p.note_told(), MINE_TOLD);
    let _ = playcheck::aimed::scene(&mut p, &style);
    let q = playcheck::aimed::quads_uv(&p);
    let said = read_quads(&q, &bytes).join(" ");
    for part in ["mine", "put down", "waits", "not aimed", "lies", "2 m ahead", "Leave it"] {
        assert!(said.contains(part), "{part:?} missing in {said:?}");
    }
    assert!(!said.contains('\u{85}') && !said.contains('…'), "note cut short: {said:?}");
    let left = p.flying();
    assert_eq!(left.len(), 1, "the old mine was taken: {left:?}");
    assert!(left[0].1[6] == 2.0 && left[0].1[7] < 0.0 && left[0].1[0] == was[0] && left[0].1[1] == was[1], "the old mine moved: {left:?}");
}

/// 24.9: pressing L2 to scroll while a menu is open must not silence Hint 4 (VATS).
#[test]
fn scrolling_a_menu_with_l2_does_not_silence_the_vats_hint() {
    let set = set_of(patient, &[], Some(quick()));
    let mut p = armed(&set);
    let rat = set.rats()[0];
    ready(&set, &mut p, rat);
    p.lock_option(Some(false));
    p.hints_option(Some(true));
    // Open the Pip-Boy (busy == true) and press L2 as when scrolling up.
    p.open_page(playcheck::menus::Page::Book, 0);
    p.step(Some(&Input { held: L2, pressed: L2, ..Default::default() }), PICTURE).unwrap();
    p.open_page(playcheck::menus::Page::None, 0);
    for _ in 0..400 {
        if p.notes() == 0 {
            break;
        }
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    // Wait with enemy in sight and weapon drawn: Hint 4 (shown == 4) must appear after ~4 s.
    let mut saw_vats_hint = false;
    for _ in 0..200 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
        if p.hints_state().1 == 4 {
            saw_vats_hint = true;
            break;
        }
    }
    assert!(saw_vats_hint, "L2 pressed while a menu was open silenced Hint 4 (hints={:?})", p.hints_state());
}
