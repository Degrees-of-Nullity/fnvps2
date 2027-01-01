//! The small game of Kilnlight, played from the first step to the burning kiln.

use kilnlight::tale::{self, more};
use playcheck::menus::Page;
use playcheck::playing::{errands, standing, Files, Input, Playing, State, CIRCLE, CROSS, R2, UP};
use playcheck::Aligned;
use story::small::{call, id, n, stage_is};

const PICTURE: f32 = 1.0 / 29.97;

struct Set {
    files: Files,
    story: story::Story,
    font: Aligned,
    walls: Vec<Vec<[[f32; 3]; 3]>>,
}
fn set() -> Set {
    set_with(&[])
}
fn block(low: [f32; 3], high: [f32; 3]) -> Vec<[[f32; 3]; 3]> {
    let c = |i: usize| -> [f32; 3] { std::array::from_fn(|k| if i >> k & 1 == 0 { low[k] } else { high[k] }) };
    [[0, 2, 3, 1], [4, 5, 7, 6], [0, 1, 5, 4], [2, 6, 7, 3], [0, 4, 6, 2], [1, 3, 7, 5]].iter().flat_map(|q| [[c(q[0]), c(q[1]), c(q[2])], [c(q[0]), c(q[2]), c(q[3])]]).collect()
}
/// With more that is solid in the yard.
fn set_with(more: &[[[f32; 3]; 3]]) -> Set {
    let mut t = tale::make();
    if !more.is_empty() {
        let all: Vec<_> = t.rooms[1].collision.triangles.iter().chain(more).copied().collect();
        t.rooms[1].collision = room::Collision::build(&all).expect("a small yard");
    }
    set_of(t)
}
fn set_of(t: tale::Tale) -> Set {
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    let walls = t.rooms.iter().map(|r| r.collision.triangles.clone()).collect();
    Set { walls, files: Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap(), story: t.story, font: Aligned::new(&roomtool::style::ours().write().unwrap()) }
}
impl Set {
    fn f(&self, id: u32) -> story::Form {
        self.story.known_form(id).unwrap()
    }
}

#[test]
fn a_nodding_head_comes_up_without_a_jump_and_then_obeys() {
    let set = set();
    let mut p = Playing::new(&set.files, &[], None);
    let (push, rest) = (Input { walk: [0.0, 1.0], look: [1.0, 1.0], ..Default::default() }, Input::default());
    let first = p.step(Some(&push), PICTURE).unwrap();
    assert!((0..3).all(|k| (first.feet[k] - tale::AT_THE_WHEEL[k]).abs() < 2.0), "where the first script puts them: {first:?}");
    assert!(first.eye[2] - first.feet[2] < 70.0 && first.look[1] < -0.9 && first.look[2] > 0.1, "looks down, and leans to the right: {first:?}");
    let mut last = first;
    for i in 1..200 {
        // Pushes both sticks all the time but for the last moment of the movement.
        let s = p.step(Some(if (60..95).contains(&i) { &rest } else { &push }), PICTURE).unwrap();
        lawful(&s);
        if i < 78 {
            assert_eq!((s.feet, s.yaw), (first.feet, first.yaw), "picture {i}");
        }
        if i < 95 {
            for k in 0..3 {
                assert!((s.eye[k] - last.eye[k]).abs() < 3.0 && (s.look[k] - last.look[k]).abs() < 0.06, "picture {i}: from {last:?} to {s:?}");
            }
        }
        last = s;
    }
    assert!((last.eye[2] - last.feet[2] - 114.0).abs() < 1.0 && last.look[2] == 0.0 && last.feet != first.feet && last.yaw != first.yaw, "{last:?}");
}

/// What holds after every step, whatever the player does.
fn lawful(s: &State) {
    assert!(s.feet.iter().chain([&s.yaw, &s.pitch]).all(|v| v.is_finite()), "{s:?}");
    let far = if s.room == 0 { [420.0, 300.0] } else { [kilnlight::yard::HALF_X, kilnlight::yard::HALF_Y] };
    // Whoever jumps gets onto the walls, but no farther: nothing lies below there.
    let past = if s.feet[2] > 100.0 { 45.0 } else { 0.0 };
    assert!(s.feet[0].abs() < far[0] + past && s.feet[1].abs() < far[1] + past && (-1.0..300.0).contains(&s.feet[2]), "out of the room: {s:?}");
    assert_eq!((s.lost, s.faults, s.missing), (0, 0, 0), "{s:?}");
}

#[test]
fn a_player_of_code_lights_the_kiln() {
    let set = set();
    let list = errands(tale::ERRANDS);
    let mut p = Playing::new(&set.files, &list, Some(&set.font));
    let mut last = (-1, -1, -1);
    for i in 0..30 * 400 {
        let s = p.step(None, PICTURE).unwrap();
        lawful(&s);
        if (s.errand, s.page, s.room) != last {
            last = (s.errand, s.page, s.room);
            println!("{:6.1} s: errand {}, page {}, room {}, at {:.0} {:.0}", i as f32 * PICTURE, s.errand, s.page, s.room, s.feet[0], s.feet[1]);
        }
        assert!(s.failed == 0, "errand {} could not be done: {s:?}", s.errand);
        if s.errand as usize == tale::ERRANDS.len() {
            break;
        }
    }
    let s = p.state();
    assert_eq!(s.errand as usize, tale::ERRANDS.len(), "{s:?}");
    assert_eq!((p.stage(set.f(id::QUEST)), s.loads, s.helped), (30, 7, 0)); // seven rooms: the last way is back into the hall, to the kiln cap (16.7)
    let [glaze, reed, slip, sand] = [id::GLAZE, id::REED, id::SLIP, id::SAND].map(|i| p.count(set.f(id::ME), set.f(i)));
    assert_eq!((glaze, reed, slip, sand), (2, 1, 0, 2), "one green glaze was mixed from what was not sold");
    let [coal, tile] = [id::COAL, id::TILE].map(|i| p.count(set.f(id::ME), set.f(i)));
    assert_eq!((coal, tile), (1, 1), "two coals for the slip, one of them for a tile");
    println!("digest {:08x}", p.digest());
    assert!(p.visible(set.f(id::SMOKE)) && !p.visible(set.f(id::ASH)) && p.visible(set.f(id::CAT)));
}

/// 9.20: with wide letters, with narrow ones, with pictures and without a picture ever drawn the same is pressed and the same comes of it.
#[test]
fn what_the_menus_look_like_changes_nothing() {
    use roomtool::style::{ours, ours_with, Style};
    let set = set();
    let things: Vec<(u32, u8)> = set.story.items.iter().map(|i| (set.story.forms[usize::from(i.form)].id, i.kind)).collect();
    let spaced = |by: i32| {
        let mut style = ours();
        style.letters.iter_mut().flat_map(|l| &mut l.letters).for_each(|l| l.advance = (i32::from(l.advance) + by).max(3) as u8);
        style.colors[0] = [255, 255, 255, 128];
        style
    };
    let write = |s: Style| Some(Aligned::new(&s.write().unwrap()));
    let list = errands(tale::ERRANDS);
    let ends: Vec<_> = [None, write(ours_with(&things)), write(spaced(5)), write(spaced(-4))]
        .iter()
        .map(|style| {
            let mut p = Playing::new(&set.files, &list, style.as_ref());
            let steps = (0..30 * 400).find(|_| p.step(None, PICTURE).unwrap().errand as usize == tale::ERRANDS.len()).expect("an end");
            (steps, p.digest())
        })
        .collect();
    assert!(ends.iter().all(|e| *e == ends[0]), "{ends:x?}");
}

#[test]
fn a_closed_gate_stops_and_an_open_one_does_not() {
    let set = set();
    // To the well, then straight at the gate without using it.
    let list = errands(&[(1, more::DOOR, 0), (4, 0, 10)]);
    let mut p = Playing::new(&set.files, &list, None);
    while p.step(None, PICTURE).unwrap().errand < 2 {}
    let [gx, gy, _] = kilnlight::yard::GATE;
    let to = |s: &State, x: f32, y: f32| {
        let a = (y - s.feet[1]).atan2(x - s.feet[0]) - s.yaw;
        Input { walk: [-a.sin(), a.cos()], ..Default::default() }
    };
    let middle = gx + kilnlight::yard::GATE_WIDE * 0.5;
    let mut s = p.state();
    assert_eq!(s.room, 1);
    for (y, steps) in [(gy - 80.0, 200), (gy + 60.0, 300)] {
        for _ in 0..steps {
            s = p.step(Some(&to(&s, middle, y)), PICTURE).unwrap();
            lawful(&s);
        }
    }
    assert!(s.feet[1] < gy && s.feet[1] > gy - 40.0 && s.open == 0.0, "stopped before it: {s:?}");
    // Now it is looked at and opened.
    for k in 0..60 {
        let turn = (std::f32::consts::FRAC_PI_2 - s.yaw).sin();
        let input = Input { look: [(-turn * 4.0).clamp(-1.0, 1.0), if s.pitch > -0.5 { -0.4 } else { 0.0 }], pressed: if k == 50 { CROSS } else { 0 }, ..Default::default() };
        s = p.step(Some(&input), PICTURE).unwrap();
    }
    assert_eq!(s.aim, i32::from(set.f(more::GATE)), "{s:?}");
    for _ in 0..90 {
        s = p.step(Some(&to(&s, middle, gy + 60.0)), PICTURE).unwrap();
        lawful(&s);
    }
    assert!(s.open == 1.0 && s.feet[1] > gy + 40.0, "through it: {s:?}");
}

/// Who is looked at from two steps away: from the shins to the hair, but not beside the shoulders.
/// Whoever has no line to begin a talk with is looked at, and nothing is offered.
#[test]
fn who_has_nothing_to_say_is_offered_nothing() {
    for silent in [false, true] {
        let mut t = tale::make();
        let ansa = t.story.known_form(id::POTTER).unwrap();
        let i = t.story.forms[ansa as usize].index as usize;
        t.story.placed[i].flags |= if silent { 128 } else { 0 };
        let set = set_of(t);
        let list = errands(&[(0, id::POTTER, 0)]);
        let mut p = Playing::new(&set.files, &list, None);
        let mut s = p.state();
        while s.errand < 1 {
            s = p.step(None, PICTURE).unwrap();
        }
        let mut looked = 0;
        for _ in 0..200 {
            let (at, _, _) = p.walker(ansa).unwrap();
            let (x, y) = (at[0] - s.feet[0], at[1] - s.feet[1]);
            let turn = (y.atan2(x) - s.yaw + 3.0 * std::f32::consts::PI).rem_euclid(2.0 * std::f32::consts::PI) - std::f32::consts::PI;
            let rise = (76.0 - 114.0f32).atan2(x.hypot(y)) - s.pitch;
            s = p.step(Some(&Input { look: [(-turn * 5.0).clamp(-1.0, 1.0), (rise * 5.0).clamp(-1.0, 1.0)], ..Default::default() }), PICTURE).unwrap();
            if s.aim == i32::from(ansa) {
                looked += 1;
                assert_eq!(p.verb(), (!silent).then_some("Talk"));
            }
        }
        assert!(looked > 20, "{looked}");
    }
}

/// 9.50: pressing CROSS through Playing while looking at a speaking person still opens Talk.
#[test]
fn cross_still_talks_while_speaking() {
    let mut t = tale::make();
    let ansa = t.story.known_form(id::POTTER).unwrap();
    let me = t.story.known_form(id::ME).unwrap();
    let greet = t.story.known_form(id::GREET).unwrap();
    for line in t.story.lines.iter().filter(|l| l.topic == greet) {
        let first = line.first_response as usize;
        for r in &mut t.story.responses[first..first + usize::from(line.responses)] {
            r.first_voice = t.story.voiced.len() as u16;
            r.voices = 1;
            t.story.voiced.push(story::Voiced { voice: 0, zero: 0, clip: story::NO_CLIP, seconds: 30.0 });
        }
    }
    let q = t.story.forms[t.story.known_form(id::QUEST).unwrap() as usize].index as usize;
    t.story.quests[q].delay = 0.0;
    let once_idx = t.story.globals.len() as i32;
    let _once = t.story.define(0x999, story::Kind::Global, t.story.globals.len());
    t.story.globals.push(0.0);
    let q_script = t.story.quests[q].instance as usize;
    let sc = t.story.instances[q_script].script as usize;
    let first_block = t.story.scripts[sc].first_block as usize;
    let mut blocks = t.story.blocks[first_block..first_block + t.story.scripts[sc].blocks as usize].to_vec();
    let body = call(n().int(1).with(story::Op::SetGlobal, once_idx), Some(ansa), "SayTo", &[i32::from(me), i32::from(greet)]);
    let mut words = n().with(story::Op::GetGlobal, once_idx).op(story::Op::Not).with(story::Op::JumpIfNot, 0).words;
    let body_words = body.words;
    let code = t.story.code.len() as u32;
    let end = code + (words.len() + body_words.len()) as u32;
    let jump_at = words.len() - 1;
    words[jump_at] = (story::Op::JumpIfNot as u32) | (end << 8);
    t.story.code.extend(words);
    t.story.code.extend(body_words);
    t.story.code.push(story::Op::End as u32);
    blocks.push(story::Block { event: story::Event::GameMode as u16, filter: 0, code });
    t.story.scripts[sc].first_block = t.story.blocks.len() as u16;
    t.story.scripts[sc].blocks = blocks.len() as u16;
    t.story.blocks.extend(blocks);
    let set = set_of(t);
    let list = errands(&[(0, id::POTTER, 0)]);
    let mut p = Playing::new(&set.files, &list, Some(&set.font));
    let mut s = p.state();
    while s.errand < 1 {
        s = p.step(None, PICTURE).unwrap();
    }
    let mut opened = false;
    let mut saw_speaking = false;
    for _ in 0..60 {
        let (at, _, _) = p.walker(ansa).unwrap();
        let (x, y) = (at[0] - s.feet[0], at[1] - s.feet[1]);
        let turn = (y.atan2(x) - s.yaw + 3.0 * std::f32::consts::PI).rem_euclid(2.0 * std::f32::consts::PI) - std::f32::consts::PI;
        let rise = (76.0 - 114.0f32).atan2(x.hypot(y)) - s.pitch;
        let look = [(-turn * 5.0).clamp(-1.0, 1.0), (rise * 5.0).clamp(-1.0, 1.0)];
        let raw = p.story_state();
        let speeches = u16::from_le_bytes([raw[36], raw[37]]);
        let press = if !saw_speaking && s.aim == i32::from(ansa) && p.verb() == Some("Talk") && speeches > 0 {
            saw_speaking = true;
            CROSS
        } else {
            0
        };
        s = p.step(Some(&Input { look, pressed: press, held: press, ..Default::default() }), PICTURE).unwrap();
        if saw_speaking && s.page == Page::Talk as i32 {
            opened = true;
            break;
        }
    }
    assert!(saw_speaking, "potter was never speaking while aimed at");
    assert!(opened, "CROSS did not open Talk while she was speaking");
}

/// 39.1: the game hands the story, before each step, what the console says of the line, and her mouth follows the same clock. The
/// console is made of code, as `runtime/ee/game.cpp` has it: a disc brings a voice so many pictures after it was asked for, or
/// never; it tells how many seconds of it are still to be heard, or that their number is not known.
#[test]
fn the_game_hands_the_story_what_is_still_to_be_heard() {
    /// Pictures until the disc brings a voice; how long its recording is, in pictures; its number.
    const LATE: u32 = 10;
    const SECONDS: f32 = 2.0;
    const LONG: u32 = (SECONDS / PICTURE).round() as u32;
    const CLIP: u32 = 7;
    /// What is said while the length of the voice is not known.
    const WHOLE: f32 = 1.0e9;
    /// Pictures of two seconds: the most that a sentence waits for its recording after its own time.
    const HELD: u32 = (2.0 / PICTURE).round() as u32;
    /// Pictures of the own time of the sentence that is measured here. The line of the talk is said in two parts: the first is heard
    /// in the picture the talk opens in, the second where the time of the first is over, inside the story's step. So the clock of the
    /// second starts with the picture after the one its line is heard in, and `SECONDS` needs `OWN` steps of a picture.
    const OWN: u32 = (SECONDS / PICTURE).ceil() as u32;
    // The disc brings the voice late; or never answers and says so; or never answers, and its length is never known.
    let discs = [("late", LATE, false), ("never brought", u32::MAX, false), ("of a length never known", u32::MAX, true)];
    for (what, late, unknown) in discs {
        let mut t = tale::make();
        let ansa = t.story.known_form(id::POTTER).unwrap();
        let greet = t.story.known_form(id::GREET).unwrap();
        for line in t.story.lines.iter().filter(|l| l.topic == greet) {
            let first = line.first_response as usize;
            for r in &mut t.story.responses[first..first + usize::from(line.responses)] {
                r.first_voice = t.story.voiced.len() as u16;
                r.voices = 1;
                t.story.voiced.push(story::Voiced { voice: 0, zero: 0, clip: CLIP, seconds: SECONDS });
            }
        }
        let set = set_of(t);
        let mut p = Playing::new(&set.files, &errands(&[(0, id::POTTER, 0)]), Some(&set.font));
        let mut s = p.state();
        while s.errand < 1 {
            s = p.step(None, PICTURE).unwrap();
        }
        // The console's one voice: from which picture it plays, and for how many. What was heard of the talk, in which picture. How far
        // her mouth is open in each picture: by its number, for the Talk page is up before a line is heard in it.
        let (mut voice, mut lines, mut hushed, mut open) = (None::<(u32, u32)>, vec![], None, vec![0.0; 3000]);
        for now in 0..3000 {
            let talking = s.page == Page::Talk as i32;
            let (at, _, _) = p.walker(ansa).unwrap();
            let (x, y) = (at[0] - s.feet[0], at[1] - s.feet[1]);
            let turn = (y.atan2(x) - s.yaw + 3.0 * std::f32::consts::PI).rem_euclid(2.0 * std::f32::consts::PI) - std::f32::consts::PI;
            let rise = (76.0 - 114.0f32).atan2(x.hypot(y)) - s.pitch;
            let look = [(-turn * 5.0).clamp(-1.0, 1.0), (rise * 5.0).clamp(-1.0, 1.0)];
            // CROSS on her, as often as it takes: while she greets in passing it does nothing.
            let cross = !talking && s.aim == i32::from(ansa) && p.verb() == Some("Talk");
            let input = match (cross, talking) {
                (true, _) => Input { look, pressed: CROSS, held: CROSS, ..Default::default() },
                (false, false) => Input { look, ..Default::default() },
                (false, true) => Input::default(), // listens
            };
            let comes = matches!(voice, Some((from, _)) if now >= from);
            let told = match voice {
                _ if late == u32::MAX && !unknown => 0.0,
                Some((from, long)) if comes => ((from as i64 + long as i64 - now as i64) as f32 * PICTURE).max(0.0),
                Some(_) => WHOLE,
                None => 0.0,
            };
            p.voice(told);
            p.mouth(if comes { 1.0 } else { 0.0 });
            s = p.step(Some(&input), PICTURE).unwrap();
            lawful(&s);
            if s.page != Page::Talk as i32 {
                continue;
            }
            open[now as usize] = p.life(ansa).map_or(0.0, |l| l[0]);
            for [kind, who, clip] in p.heard() {
                if who != u32::from(ansa) {
                    continue;
                }
                if kind == 0 {
                    // Another recording, or only the text: the voice begins again, or there is none.
                    voice = (clip == CLIP).then_some((now.saturating_add(late), LONG));
                    lines.push(now);
                } else if hushed.is_none() && lines.last().is_some_and(|l| *l < now) {
                    hushed = Some(now);
                }
            }
            if hushed.is_some() {
                break;
            }
        }
        let last = *lines.last().unwrap();
        let over = hushed.expect("the talk never ended") - last;
        match () {
            _ if late != u32::MAX => {
                assert_eq!(over, LATE + LONG, "{what}: heard to its end");
                // From the last picture of her own time to the one before the recording is over.
                assert!((last + OWN - 1..hushed.unwrap()).all(|now| open[now as usize] > 0.5), "{what}: her mouth goes with the recording after her own time");
            }
            _ if !unknown => assert_eq!(over, OWN, "{what}: nothing is to come, so her own clock, as before"),
            // The last of the `HELD` pictures is the one in which the sentence is over: two seconds are waited, not one picture more.
            _ => assert_eq!(over, OWN + HELD - 1, "{what}: nobody waits past two seconds"),
        }
        assert_eq!(open[hushed.unwrap() as usize], 0.0, "{what}: when it is over her mouth is shut");
    }
}

#[test]
fn the_cross_finds_people_and_not_the_air_beside_them() {
    let set = set();
    let ansa = set.f(id::POTTER);
    // Near her, by the errand that goes there.
    let list = errands(&[(0, id::POTTER, 0)]);
    let mut p = Playing::new(&set.files, &list, None);
    let mut s = p.state();
    while s.errand < 1 {
        s = p.step(None, PICTURE).unwrap();
    }
    // Two steps away and close by.
    let mut seen = vec![];
    for (near, aside) in [150.0f32, 58.0].into_iter().flat_map(|near| [-0.9f32, -0.7, -0.5, -0.3, -0.1, 0.0, 0.1, 0.3, 0.5, 0.7, 0.9].map(|a| (near, a))) {
        for _ in 0..60 {
            let (at, _, _) = p.walker(ansa).unwrap();
            let (x, y) = (at[0] - s.feet[0], at[1] - s.feet[1]);
            if x.hypot(y) > near {
                let a = y.atan2(x) - s.yaw;
                s = p.step(Some(&Input { walk: [-a.sin() * 0.6, a.cos() * 0.6], ..Default::default() }), PICTURE).unwrap();
            }
        }
        // While she sits, her wheel hides her knees.
        let sits = p.walker(ansa).unwrap().2 == 1;
        let ups = if sits { [60.0f32, 68.0, 76.0, 84.0] } else { [25.0, 60.0, 90.0, 118.0] };
        for up in ups {
            let mut off = 0.0;
            for _ in 0..40 {
                let (at, _, _) = p.walker(ansa).unwrap();
                let (x, y) = (at[0] - s.feet[0], at[1] - s.feet[1]);
                let far = x.hypot(y);
                let turn = (y.atan2(x) + aside - s.yaw + 9.0 * std::f32::consts::PI).rem_euclid(2.0 * std::f32::consts::PI) - std::f32::consts::PI;
                let rise = (up - 114.0).atan2(far) - s.pitch;
                off = turn.abs() + rise.abs();
                s = p.step(Some(&Input { look: [(-turn * 5.0).clamp(-1.0, 1.0), (rise * 5.0).clamp(-1.0, 1.0)], ..Default::default() }), PICTURE).unwrap();
            }
            let (at, _, pose) = p.walker(ansa).unwrap();
            if off > 0.05 || (pose == 1) != sits || (at[0] - s.feet[0]).hypot(at[1] - s.feet[1]) > 170.0 {
                continue; // she walks past faster than one turns, has just sat down or got up, or is too far away by now
            }
            let beside = (at[0] - s.feet[0]).hypot(at[1] - s.feet[1]) * aside.abs().sin();
            seen.push((aside, up, beside, s.aim == i32::from(ansa)));
            assert_eq!(s.page, 0);
        }
    }
    for &(aside, up, beside, aimed) in &seen {
        if beside < if up > 110.0 { 8.0 } else { 14.0 } { // a head is narrower
            assert!(aimed, "looks at her, {aside} aside, {up} up: {beside:.0} beside her");
        } else if beside > 34.0 {
            assert!(!aimed, "looks past her, {aside} aside, {up} up: {beside:.0} beside her");
        }
    }
    assert!(seen.iter().filter(|s| s.2 > 34.0).count() >= 8 && seen.iter().filter(|s| s.2 < 14.0).count() >= 8);
}

fn random(seed: &mut u64) -> f32 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    (*seed >> 40) as f32 / 16777216.0
}

/// Somebody who presses anything at any time: nothing breaks, nobody leaves the room, and the game knows where the player stands.
#[test]
fn any_input_keeps_the_laws() {
    let set = set();
    let (trigger, step) = (set.f(id::STEP), set.story.placed.iter().find(|p| p.form == set.f(id::STEP)).unwrap());
    let (mut inside, mut rooms, mut pages, mut open, mut seats) = (0, [0; 2], [0; 21], 0, 0); // pictures
    for seed in 0..96u64 {
        let mut r = seed * 7919 + 1;
        // From where the story begins, from a seat, from the yard.
        let list = errands(&[(1, [more::DOOR, more::STOOL, more::DOOR][seed as usize % 3], 0), (4, 0, 5)]);
        let mut p = Playing::new(&set.files, if seed % 3 == 0 { &[] } else { &list }, (seed % 4 == 0).then_some(&set.font));
        while seed % 3 != 0 && p.step(None, PICTURE).unwrap().errand < 2 {}
        let (mut input, mut page) = (Input::default(), 0);
        for i in 0..4000 {
            if i % 15 == 0 {
                input.walk = [random(&mut r) * 1.4 - 0.7, random(&mut r) * 1.6 - 0.5];
                input.look = [random(&mut r) * 1.6 - 0.8, random(&mut r) * 0.6 - 0.3];
            }
            let button = if random(&mut r) < 0.12 { 1u16 << (random(&mut r) * 16.0) as u16 } else { 0 } | if random(&mut r) < 0.05 { CROSS } else { 0 };
            input.pressed = button;
            input.held = button;
            let s = p.step(Some(&input), if random(&mut r) < 0.02 { 0.2 } else { PICTURE }).unwrap();
            lawful(&s);
            rooms[s.room as usize] += 1;
            pages[s.page as usize] += 1;
            open += i32::from(s.open == 1.0);
            seats += i32::from(s.seat != 0);
            // Worked out again from where it stands and how large the trigger is; the body is 18 wide on each side, and felt from 5 above its feet.
            // In the picture in which a page closes one moves already, and is felt in the next.
            let paged = std::mem::replace(&mut page, s.page) != 0;
            if let (Some(told), 0, false) = (p.inside(trigger), s.page, paged) {
                let truly = (0..2).all(|k| (s.feet[k] - step.at[k]).abs() < step.half[k] + 18.0) && s.feet[2] + 5.0 < step.half[2];
                assert_eq!(told, truly, "{s:?}");
                inside += i32::from(told);
            }
        }
    }
    println!("inside {inside}, rooms {rooms:?}, pages {pages:?}, open {open}, seated {seats}");
    assert!(inside > 100 && rooms.iter().all(|&n| n > 1000) && open > 100 && seats > 5, "the test sees too little");
}

type V3 = [f64; 3];
fn sub(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] - b[i])
}
fn dot(a: V3, b: V3) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}
fn cross(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[(i + 1) % 3] * b[(i + 2) % 3] - a[(i + 2) % 3] * b[(i + 1) % 3])
}
fn apart(p: V3, t: &[[f32; 3]; 3]) -> f64 {
    let v = |i: usize| t[i % 3].map(f64::from);
    let n = cross(sub(v(1), v(0)), sub(v(2), v(0)));
    if dot(n, n) > 0.0 && (0..3).all(|i| dot(cross(sub(v(i + 1), v(i)), sub(p, v(i))), n) >= 0.0) {
        return dot(sub(p, v(0)), n).abs() / dot(n, n).sqrt();
    }
    let edge = |i: usize| {
        let (a, e) = (sub(p, v(i)), sub(v(i + 1), v(i)));
        let along = (dot(a, e) / dot(e, e).max(1e-12)).clamp(0.0, 1.0);
        let d: V3 = std::array::from_fn(|k| a[k] - e[k] * along);
        dot(d, d).sqrt()
    };
    edge(0).min(edge(1)).min(edge(2))
}
/// How far a point is from the nearest of the walls. One whose box is farther than what was found needs no closer look.
fn nearest_wall(p: V3, walls: &[[[f32; 3]; 3]]) -> f64 {
    walls.iter().fold(f64::MAX, |least, t| {
        let out: V3 = std::array::from_fn(|k| {
            let [a, b, c] = t.map(|v| f64::from(v[k]));
            (a.min(b).min(c) - p[k]).max(p[k] - a.max(b).max(c)).max(0.0)
        });
        if dot(out, out) >= least * least { least } else { least.min(apart(p, t)) }
    })
}
/// How far a point is from the leaf of the gate, which hangs at one end and is so far open.
fn from_gate(p: V3, open: f64) -> f64 {
    let [gx, gy, _] = kilnlight::yard::GATE.map(f64::from);
    let (s, c) = (open * open * (3.0 - 2.0 * open) * 1.6).sin_cos();
    let (x, y) = (p[0] - gx, p[1] - gy - 4.0);
    let (along, over) = (c * x + s * y, c * y - s * x);
    let out = [along - along.clamp(1.0, f64::from(kilnlight::yard::GATE_WIDE) - 1.0), over - over.clamp(-2.5, 2.5), p[2] - p[2].clamp(2.0, 124.0)];
    dot(out, out).sqrt()
}

/// Places on the way that the camera's ball takes. It begins above the feet, no higher than the head, which just after a step down may
/// be too high; up there first, then out.
fn way_of_the_camera(s: &State) -> [V3; 13] {
    let (head, eye) = (s.head.map(f64::from), s.eye.map(f64::from));
    let ((sy, cy), (sp, cp)) = (f64::from(s.look[0]).sin_cos(), f64::from(s.look[1]).sin_cos());
    let out = [28.0 * sy - 6.0 * cy * sp - 104.0 * cy * cp, -28.0 * cy - 6.0 * sy * sp - 104.0 * sy * cp, 6.0 * cp - 104.0 * sp];
    let out = out.map(|v| v / dot(out, out).sqrt() * f64::from(s.far));
    let start = sub(eye, out);
    let low = [head[0], head[1], (f64::from(s.feet[2]) + 114.0).min(head[2])];
    assert!((0..2).all(|k| (start[k] - head[k]).abs() < 0.1) && start[2] < head[2] + 0.1 && start[2] > low[2] - 0.1 || s.seat != 0, "{start:?} {s:?}");
    std::array::from_fn(|k| std::array::from_fn(|i| if k < 5 { low[i] + (start[i] - low[i]) * k as f64 / 4.0 } else { start[i] + out[i] * (k - 4) as f64 / 8.0 }))
}

/// Down a high step and under a low roof beside it: for a moment the head is too high for the roof, and the view does not jump into it.
#[test]
fn the_camera_stays_out_under_a_low_roof_after_a_step_down() {
    let set = set_with(&[block([200.0, -20.0, 0.0], [340.0, 150.0, 32.0]), block([20.0, -20.0, 124.5], [171.0, 150.0, 125.5])].concat());
    let (mut above, mut under) = (0, 0);
    for n in 0..60 {
        let y = 20.0 + n as f32 * 1.7;
        let mut p = Playing::new(&set.files, &errands(&[(1, more::DOOR, 0), (4, 0, 5)]), Some(&set.font));
        while p.step(None, PICTURE).unwrap().errand < 2 {}
        let mut s = p.step(Some(&Input { pressed: R2, ..Default::default() }), PICTURE).unwrap();
        for (to, near) in [([300.0f32, y], 12.0f32), ([60.0, y], 12.0)] {
            for _ in 0..600 {
                let (x, y) = (to[0] - s.feet[0], to[1] - s.feet[1]);
                if x.hypot(y) < near { break }
                let off = (y.atan2(x) - s.yaw).sin().atan2((y.atan2(x) - s.yaw).cos());
                let input = Input { look: [(-off * 4.0).clamp(-1.0, 1.0), 0.0], walk: [0.0, if off.abs() < 0.2 { 1.0 } else { 0.0 }], ..Default::default() };
                s = p.step(Some(&input), if n % 2 == 0 { PICTURE } else { 0.05 }).unwrap();
                let roofed = s.feet[2] < 1.0 && s.feet[0] < 171.0 && s.feet[0] > 20.0;
                under += i32::from(roofed);
                above += i32::from(roofed && s.head[2] > 116.0);
                assert!(s.behind == 1, "{s:?}");
                assert!(!roofed || s.far > 5.0, "walk {n}: jumps into the head: {s:?}");
                for (k, at) in way_of_the_camera(&s).into_iter().enumerate() {
                    let least = nearest_wall(at, &set.walls[1]);
                    assert!(least > 8.9, "walk {n}: {least} from a wall, {k}/12 of the way: {s:?}");
                }
            }
            assert!((s.feet[0] - to[0]).abs() < 14.0, "walk {n} gets to {to:?}: {s:?}");
        }
    }
    println!("{under} pictures under the roof, {above} with the head too high for it");
    assert!(above > 30);
}

/// Whoever presses anything, seen from behind: nothing solid is between the head and the camera nor near it, it comes back slowly, and
/// what is named lies under the cross and within reach of the player. What the player does and where they get is the same in both views.
#[test]
fn the_camera_behind_goes_through_nothing() {
    // The second yard has a high step beside a low roof: who goes down it has their head too high for the roof for a moment.
    let sets = [set(), set_with(&[block([200.0, -20.0, 0.0], [340.0, 150.0, 32.0]), block([20.0, -20.0, 124.5], [171.0, 150.0, 125.5])].concat())];
    let (mut behind, mut near, mut closed, mut high, mut aims, mut below, mut roles, mut hidden, mut by_gate) = (0, 0, 0, 0, 0, 0, [0; 6], 0, 0);
    for seed in 0..36u64 {
        let set = &sets[usize::from(seed % 3 == 2)];
        let mut r = seed * 104_729 + 3;
        let list = errands(&[(1, [more::DOOR, more::STOOL, more::DOOR][seed as usize % 3], 0), (4, 0, 5)]);
        let mut p = Playing::new(&set.files, &list, Some(&set.font));
        while p.step(None, PICTURE).unwrap().errand < 2 {}
        // The same without ever looking from behind.
        let mut other = Playing::new(&set.files, &list, None);
        while other.step(None, PICTURE).unwrap().errand < 2 {}
        let mut last = p.step(Some(&Input { pressed: R2, ..Default::default() }), PICTURE).unwrap();
        other.step(Some(&Input::default()), PICTURE).unwrap();
        let (mut input, alike) = (Input::default(), seed % 2 == 0);
        for i in 0..3000 {
            if i % 20 == 0 {
                input.walk = [random(&mut r) * 1.4 - 0.7, random(&mut r) * 1.6 - 0.5];
                input.look = [random(&mut r) * 1.6 - 0.8, random(&mut r) * 0.9 - 0.45];
            }
            input.pressed = if !alike && random(&mut r) < 0.05 { CROSS } else { 0 };
            input.held = input.pressed;
            let seconds = if random(&mut r) < 0.02 { 0.1 } else { PICTURE };
            let s = p.step(Some(&input), seconds).unwrap();
            lawful(&s);
            if alike {
                let o = other.step(Some(&input), seconds).unwrap();
                assert_eq!((s.feet, s.yaw, s.pitch, s.page, s.room), (o.feet, o.yaw, o.pitch, o.page, o.room), "seed {seed}, picture {i}");
            }
            roles[s.role as usize] += 1;
            if s.behind == 0 {
                assert_eq!(s.eye, s.head, "from the eyes: {s:?}");
                last = s;
                continue;
            }
            behind += 1;
            closed += i32::from(s.far == 0.0);
            near += i32::from(s.far < 60.0);
            hidden += i32::from(s.far < 40.0);
            assert!(s.far <= 108.01 && (s.far <= last.far + 110.0 * seconds + 0.01 || s.loads != last.loads), "comes back slowly: {last:?} {s:?}");
            let (head, eye) = (s.head.map(f64::from), s.eye.map(f64::from));
            assert!((dot(sub(eye, head), sub(eye, head)).sqrt() - f64::from(s.far)).abs() < 34.1, "{s:?}");
            if s.far > 0.0 {
                high += i32::from(f64::from(s.head[2] - s.feet[2]) > 119.0);
                for (k, at) in way_of_the_camera(&s).into_iter().enumerate() {
                    let least = nearest_wall(at, &set.walls[s.room as usize]);
                    assert!(least > 8.9, "seed {seed}, picture {i}: {least} from a wall, {k}/12 of the way: {s:?}");
                    if s.room == 1 {
                        let gate = from_gate(at, f64::from(s.open));
                        assert!(gate > 8.9, "seed {seed}, picture {i}: {gate} from the gate: {s:?}");
                        by_gate += i32::from(gate < 60.0);
                    }
                }
            }
            // What is named, worked out again for things that never move.
            if let Some(q) = set.story.placed.iter().find(|q| s.aim != 0 && i32::from(q.form) == s.aim && q.kind > 2 && !(s.open > 0.0 && q.kind == 4 && q.other == 0)) {
                let middle = q.middle.map(f64::from);
                let (sp, cp, sy, cy) = (f64::from(s.look[1]).sin(), f64::from(s.look[1]).cos(), f64::from(s.look[0]).sin(), f64::from(s.look[0]).cos());
                let along = dot(sub(middle, eye), [cy * cp, sy * cp, sp]);
                let off = (dot(sub(middle, eye), sub(middle, eye)) - along * along).max(0.0).sqrt();
                let size = f64::from(q.size);
                // Or it stands low and close below the look: then the look passes over it.
                let (to, seen) = (sub(middle, head), sub(middle, eye));
                let over = to[2] < size && (sy * seen[0] - cy * seen[1]).abs() < size + 0.1 && to[0].hypot(to[1]) < 120.1 + size;
                below += i32::from(off > size + 3.1 + along * 0.04);
                assert!((along > 0.0 && off <= size + 3.1 + along * 0.04) || over, "not under the cross: {q:?} {s:?}");
                assert!(dot(sub(middle, head), sub(middle, head)).sqrt() <= 180.1 + size, "out of the player's reach: {q:?} {s:?}");
                aims += 1;
            }
            last = s;
        }
        if alike {
            assert_eq!(p.digest(), other.digest());
        }
    }
    println!("{behind} pictures from behind, {near} nearer than 60, {hidden} nearer than 40, {closed} in the head, {high} just after a step down, {aims} with something named, {below} of it below the look, {by_gate} places near the gate, roles {roles:?}");
    assert!(behind > 40_000 && near > 1000 && hidden > 200 && aims > 500 && by_gate > 500 && roles[..3].iter().all(|n| *n > 1000));
}

/// 13.17: who sits down or gets up goes there while the movement changes, turning on the way: no part of their skin is far from where it was a
/// picture before.
#[test]
fn nobody_jumps_onto_a_chair() {
    let set = set();
    let list = errands(tale::ERRANDS);
    let mut p = Playing::new(&set.files, &list, None);
    let who = set.f(id::POTTER);
    let (mut was, mut sat, mut changes, mut most): (Vec<[f32; 4]>, _, _, _) = (vec![], None, [0; 2], 0.0f32);
    for _ in 0..12_000 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
        let points = p.points(who);
        let sits = p.walker(who).map(|w| w.2 == 1);
        if let (Some(now), Some(before)) = (sits, sat) {
            changes[usize::from(now)] += i32::from(now != before);
            most = was.iter().zip(&points).map(|(a, b)| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt()).fold(most, f32::max);
        }
        (was, sat) = (points, sits);
    }
    println!("sat down {}, got up {}, at most {most} in a picture", changes[1], changes[0]);
    assert!(changes[0] > 1 && changes[1] > 1);
    // Up to 9 for the way, 21 for a hand that goes half round, 10 for the movement, in one of the 7 pictures of a quarter second.
    assert!(most < 40.0, "a part of her jumps {most}");
}

/// The body goes where the player goes, turned that way, and sits where they sit; the button and the page of options choose the view,
/// a door does not change it, and there is no view from behind while somebody speaks or without a body.
#[test]
fn the_player_has_a_body_and_chooses_the_view() {
    let set = set();
    let list = errands(&[(1, more::STOOL, 0), (4, 0, 10), (1, more::DOOR, 0), (4, 0, 5)]);
    let mut p = Playing::new(&set.files, &list, Some(&set.font));
    while p.step(None, PICTURE).unwrap().errand < 2 {}
    let press = |b: u16| Input { pressed: b, held: b, ..Default::default() };
    let s = p.step(Some(&press(R2)), PICTURE).unwrap();
    assert!(s.seat != 0 && s.role == 4 && s.behind == 1, "sits: {s:?}");
    let before = p.step(Some(&Input::default()), PICTURE).unwrap().actors;
    while p.step(None, PICTURE).unwrap().errand < 4 {}
    let s = p.state();
    assert!(s.room == 1 && s.behind == 1, "kept through the door: {s:?}");
    for (walk, role, way) in [([0.0, 0.4], 1, 0.0f32), ([0.0, 1.0], 2, 0.0), ([0.0, -1.0], 2, std::f32::consts::PI), ([0.0, 0.0], 0, std::f32::consts::PI)] {
        let mut s = p.state();
        for _ in 0..12 {
            s = p.step(Some(&Input { walk, ..Default::default() }), PICTURE).unwrap();
        }
        let off = (s.body_yaw - s.yaw - way).sin().abs();
        assert!(s.role == role && off < 0.1 && (s.body_yaw - s.yaw - way).cos() > 0.9, "{walk:?}: {s:?}");
    }
    let s = p.step(Some(&press(R2)), PICTURE).unwrap();
    assert!(s.behind == 0 && s.eye == s.head);
    // Pause, options, the fourth row, and out again.
    for b in [16384u16, 32, 1, 32, 32, 32, 1, 2, 2] {
        p.step(Some(&press(b)), PICTURE).unwrap();
        for _ in 0..10 { p.step(Some(&Input::default()), PICTURE).unwrap(); }
    }
    let s = p.state();
    assert!(s.behind == 1 && s.page == 0, "chosen on the page: {s:?}");
    // The two rows below: how loud sounds and music are, from silent to twice as loud and no further; then past the pad's motors, the hints, the aim mode and the difficulty to Back.
    let mut presses = vec![16384u16, 32, 1, 32, 32, 32, 32];
    presses.extend([128; 9]);
    presses.push(32);
    presses.extend([64; 7]);
    presses.extend([32, 32, 32, 32, 32, 32, 1, 2]); // past the vibration, the hints, the aim mode, the difficulty and day/night
    for b in presses {
        p.step(Some(&press(b)), PICTURE).unwrap();
        for _ in 0..10 { p.step(Some(&Input::default()), PICTURE).unwrap(); }
    }
    assert_eq!((&p.options(None)[3..], p.state().page), (&[10, 0][..], 0));
    println!("{before} actors while sitting");
}

/// format/room.md: turned about x, then y, then z, all clockwise when seen against the axis.
#[test]
fn things_stand_as_the_file_says() {
    let mut r = 5;
    for _ in 0..500 {
        let turn: [f32; 3] = std::array::from_fn(|_| random(&mut r) * 12.0 - 6.0);
        let about = |i: usize, a: f64| {
            let (s, c) = (-a).sin_cos();
            let (j, k) = ((i + 1) % 3, (i + 2) % 3);
            let mut m = [[0.0; 3]; 3];
            (m[i][i], m[j][j], m[j][k], m[k][j], m[k][k]) = (1.0, c, -s, s, c);
            m
        };
        let mul = |a: [[f64; 3]; 3], b: [[f64; 3]; 3]| -> [[f64; 3]; 3] { std::array::from_fn(|i| std::array::from_fn(|j| (0..3).map(|k| a[i][k] * b[k][j]).sum())) };
        let m = mul(mul(about(0, turn[0].into()), about(1, turn[1].into())), about(2, turn[2].into()));
        let axis = standing(turn);
        for (column, a) in axis.iter().enumerate() {
            for (row, v) in a.iter().enumerate() {
                assert!((f64::from(*v) - m[row][column]).abs() < 1e-5, "{turn:?}: {axis:?} {m:?}");
            }
        }
    }
}

/// From everybody's place and every door to every goal, seat and door, in both rooms.
#[test]
fn everybody_gets_everywhere() {
    let set = set();
    for (room, trips) in [(0, 9), (1, 7)] {
        let t = playcheck::trips::tour(&set.files, room, 1000, 60.0, 2);
        println!("{}\n{}", playcheck::trips::HEAD, playcheck::trips::line(&t));
        assert_eq!((t.trips.len(), t.count(0)), (trips, trips));
    }
}

/// Into the shed behind the gate: people open it, and it is closed again when they are gone.
#[test]
fn people_open_a_gate_and_close_it() {
    let set = set();
    let mut p = Playing::new(&set.files, &[], None);
    let [gx, gy, _] = kilnlight::yard::GATE;
    let middle = gx + kilnlight::yard::GATE_WIDE * 0.5;
    let there = playcheck::trips::trip(&mut p, 1, [middle, gy - 250.0, 0.0], [middle, gy + 60.0, 0.0], 22.0);
    assert!(there.how == 0 && there.seconds < 6.0, "{there:?}");
    assert!(p.state().open > 0.5, "{:?}", p.state());
    let mut s = p.state();
    for _ in 0..60 { s = p.step(Some(&Input::default()), PICTURE).unwrap() }
    assert_eq!(s.open, 0.0);
}

/// While a script holds the player's walking nothing can be used either: a door would lead away from the script that gives it back.
/// 9.32: whoever hurries through a talk to its end does not begin it again with the next press; a moment later they can.
#[test]
fn a_goodbye_is_a_goodbye() {
    let set = set();
    let ansa = set.f(id::POTTER);
    let list = errands(&[(0, id::POTTER, 0)]);
    let mut p = Playing::new(&set.files, &list, Some(&set.font));
    let mut s = p.state();
    while s.errand < 1 {
        s = p.step(None, PICTURE).unwrap();
    }
    let (mut ends, mut begins, mut was) = (vec![], vec![], false);
    for i in 0..30 * 90 {
        let (at, _, _) = p.walker(ansa).unwrap();
        let (x, y) = (at[0] - s.feet[0], at[1] - s.feet[1]);
        let turn = (y.atan2(x) - s.yaw + 3.0 * std::f32::consts::PI).rem_euclid(2.0 * std::f32::consts::PI) - std::f32::consts::PI;
        let rise = (76.0 - 114.0f32).atan2(x.hypot(y)) - s.pitch;
        let look = [(-turn * 5.0).clamp(-1.0, 1.0), (rise * 5.0).clamp(-1.0, 1.0)];
        let look = if s.page == 0 { look } else { [0.0; 2] };
        s = p.step(Some(&Input { look, pressed: if i % 4 == 0 { CROSS } else { 0 }, ..Default::default() }), PICTURE).unwrap();
        let talks = s.page == Page::Talk as i32;
        if talks != was { if talks { begins.push(i) } else { ends.push(i) } }
        was = talks;
    }
    let rests: Vec<_> = ends.iter().zip(&begins[1..]).map(|(e, b)| b - e).collect();
    assert!(!rests.is_empty() && rests.iter().all(|r| (44..90).contains(r)), "{begins:?} {ends:?}: {rests:?} pictures between");
}

/// 39.4: CIRCLE leaves a talk in the game, and law 9.32 holds after it as after any farewell: for a moment CROSS does not begin
/// the same talk again.
#[test]
fn circle_leaves_and_the_same_talk_does_not_begin_at_once() {
    let set = set();
    let ansa = set.f(id::POTTER);
    let mut p = Playing::new(&set.files, &errands(&[(0, id::POTTER, 0)]), Some(&set.font));
    let mut s = p.state();
    while s.errand < 1 {
        s = p.step(None, PICTURE).unwrap();
    }
    let (mut ends, mut begins, mut was) = (vec![], vec![], false);
    for i in 0..30 * 60 {
        let talking = s.page == Page::Talk as i32;
        let (at, _, _) = p.walker(ansa).unwrap();
        let (x, y) = (at[0] - s.feet[0], at[1] - s.feet[1]);
        let turn = (y.atan2(x) - s.yaw + 3.0 * std::f32::consts::PI).rem_euclid(2.0 * std::f32::consts::PI) - std::f32::consts::PI;
        let rise = (76.0 - 114.0f32).atan2(x.hypot(y)) - s.pitch;
        let look = if talking { [0.0; 2] } else { [(-turn * 5.0).clamp(-1.0, 1.0), (rise * 5.0).clamp(-1.0, 1.0)] };
        // In the world CROSS begins the talk; in the talk nobody presses CROSS, so what ends it there is CIRCLE alone.
        let pressed = match (talking, i % 4) {
            (true, 0) => CIRCLE,
            (false, 0) => CROSS,
            _ => 0,
        };
        s = p.step(Some(&Input { look, pressed, ..Default::default() }), PICTURE).unwrap();
        lawful(&s);
        let talks = s.page == Page::Talk as i32;
        if talks != was {
            if talks {
                begins.push(i)
            } else {
                ends.push(i)
            }
        }
        was = talks;
    }
    assert!(ends.len() >= 2, "{begins:?} {ends:?}: CIRCLE did not leave the talk");
    let rests: Vec<_> = ends.iter().zip(&begins[1..]).map(|(e, b)| b - e).collect();
    assert!(rests.iter().all(|r| (44..90).contains(r)), "{begins:?} {ends:?}: {rests:?} pictures between");
}

#[test]
fn who_may_not_walk_uses_nothing() {
    for held in [false, true] {
        let mut t = tale::make();
        let s = &mut t.story;
        let work = s.forms[s.known_form(104).unwrap() as usize].index as usize;
        let mut takes = call(n(), None, "SetStage", &[i32::from(s.known_form(id::QUEST).unwrap()), 10]);
        if held {
            takes = call(takes, None, "DisablePlayerControls", &[]);
        }
        s.lines[work].end = s.place(&takes);
        let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
        let files = Files::new(&t.story.bytes(), &rooms, &t.casts.into_iter().map(Some).collect::<Vec<_>>(), &t.looks).unwrap();
        let font = Aligned::new(&roomtool::style::ours().write().unwrap());
        // She is spoken to, and then the player stands before the door and wants to go out.
        let list = errands(&[(1, id::POTTER, 0), (2, id::WORK, 0), (1, more::DOOR, 0)]);
        let mut p = Playing::new(&files, &list, Some(&font));
        let mut last = State::default();
        for _ in 0..30 * 30 {
            let s = p.step(None, PICTURE).unwrap();
            if s.errand == 2 && s.page != Page::Talk as i32 && last.page == Page::Talk as i32 {
                p.put([-330.0, -40.0, 0.0]);
            }
            last = s;
        }
        assert_eq!((last.room, last.errand), if held { (0, 2) } else { (1, 3) }, "{last:?}");
    }
}

/// Who was sent to talk with the player does it once, whoever speaks first.
#[test]
fn a_talk_is_a_talk_whoever_begins_it() {
    let mut t = tale::make();
    let condition = stage_is(&mut t.story, id::QUEST, story::Op::Ge, 10);
    let comes = t.story.define(0x7001, story::Kind::Package, t.story.packages.len());
    t.story.packages.push(story::Package { form: comes, kind: 15, hour: 255, condition, ..Default::default() });
    let day = t.story.known_form(id::IDLE).unwrap();
    let (first, all) = t.story.links([comes, day]);
    let potter = t.story.known_form(id::POTTER_KIND).unwrap();
    let ansa = t.story.persons.iter_mut().find(|p| p.form == potter).unwrap();
    (ansa.first_package, ansa.packages) = (first, all as u16);
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let files = Files::new(&t.story.bytes(), &rooms, &t.casts.into_iter().map(Some).collect::<Vec<_>>(), &t.looks).unwrap();
    let font = Aligned::new(&roomtool::style::ours().write().unwrap());
    // Once the work is taken she is sent. The player stays and is spoken to; or is far away by then, and speaks to her on her way.
    let taken = [(1, id::POTTER, 0), (2, id::WORK, 0)];
    for (away, more, begun) in [(false, &[(4, 0, 300)][..], [1, 2]), (true, &[(4, 0, 15), (1, id::POTTER, 0), (4, 0, 300)], [1, 4])] {
        let list = errands(&[&taken, more].concat());
        let mut p = Playing::new(&files, &list, Some(&font));
        let (mut talks, mut last) = (Vec::new(), State::default());
        for _ in 0..30 * 60 {
            let s = p.step(None, PICTURE).unwrap();
            assert!(s.failed == 0, "{s:?}");
            // From the page of trading one comes back into the same talk.
            if s.page == Page::Talk as i32 && ![Page::Talk as i32, Page::Trade as i32].contains(&last.page) {
                talks.push(s.errand);
            }
            if away && s.errand == 2 && s.page != Page::Talk as i32 && last.page == Page::Talk as i32 {
                p.put([340.0, 230.0, 0.0]);
            }
            last = s;
        }
        assert_eq!(talks, begun, "the errands at which a talk began: {:?}", p.state());
    }
}

/// The kiln fills its place: one is there when one stands before it, and does not walk to and fro.
#[test]
fn who_walks_to_something_solid_is_there_before_it() {
    let set = set();
    let mut p = Playing::new(&set.files, &[], None);
    let there = playcheck::trips::trip(&mut p, 0, [-60.0, 0.0, 0.0], [238.0, 0.0, 0.0], 22.0);
    assert!(there.how == 0 && there.seconds < 6.0, "{there:?}");
}

/// From 100 times its size on a thing is not drawn at all: it would be 8 pixels small. Here all of them say that they reach 4 units far.
#[test]
fn what_would_be_a_few_pixels_small_is_left_out() {
    let mut t = tale::make();
    let file = t.casts[0].as_mut_slice();
    let at = file.windows(4).position(|w| w == b"MODL").unwrap();
    let word = |f: &[u8], i: usize| u32::from_le_bytes(f[i..i + 4].try_into().unwrap());
    let (parts, table) = (word(file, at + 12) as usize, at + word(file, at + 28) as usize);
    for i in 0..parts {
        file[table + 16 * i + 8..table + 16 * i + 12].copy_from_slice(&4.0f32.to_le_bytes());
    }
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let files = Files::new(&t.story.bytes(), &rooms, &t.casts.into_iter().map(Some).collect::<Vec<_>>(), &t.looks).unwrap();
    let font = Aligned::new(&roomtool::style::ours().write().unwrap());
    let list = errands(tale::ERRANDS);
    let mut p = Playing::new(&files, &list, Some(&font));
    let mut seen = 0;
    for _ in 0..1500 {
        p.step(None, PICTURE).unwrap();
        for (_, away) in p.things().into_iter().filter(|_| p.state().room == 0) {
            seen += 1;
            assert!(away <= 400.1, "{away} away");
        }
    }
    assert!(seen > 100, "{seen}");
}

/// From 20 times its size on a thing is drawn with the part that the file has for that, nearer with its own.
#[test]
fn a_thing_far_away_has_its_coarse_part() {
    let mut t = tale::make();
    let file = t.casts[0].as_mut_slice();
    let at = file.windows(4).position(|w| w == b"MODL").unwrap();
    let word = |f: &[u8], i: usize| u32::from_le_bytes(f[i..i + 4].try_into().unwrap());
    let (parts, table) = (word(file, at + 12), at + word(file, at + 28) as usize);
    let reach: Vec<f32> = (0..parts as usize).map(|i| f32::from_bits(word(file, table + 16 * i + 8))).collect();
    // Every part but the smallest gets that one.
    let least = (0..reach.len()).min_by(|a, b| reach[*a].total_cmp(&reach[*b])).unwrap();
    assert!(least > 0, "0 means none");
    for i in (0..reach.len()).filter(|i| *i != least) {
        file[table + 16 * i + 12..table + 16 * i + 16].copy_from_slice(&(least as u32).to_le_bytes());
    }
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let files = Files::new(&t.story.bytes(), &rooms, &t.casts.into_iter().map(Some).collect::<Vec<_>>(), &t.looks).unwrap();
    let font = Aligned::new(&roomtool::style::ours().write().unwrap());
    let list = errands(tale::ERRANDS);
    let mut p = Playing::new(&files, &list, Some(&font));
    let (mut near, mut far) = (0, 0);
    for _ in 0..1500 {
        p.step(None, PICTURE).unwrap();
        for (part, away) in p.things().into_iter().filter(|_| p.state().room == 0) {
            if part as usize == least {
                far += 1;
                assert!(reach.iter().any(|r| away > 20.0 * r), "a coarse part {away} away");
            } else {
                near += 1;
                assert!(away <= 20.0 * reach[part as usize] + 0.1, "part {part}, {away} away, reaches {}", reach[part as usize]);
            }
        }
    }
    assert!(near > 100 && far > 100, "{near} near, {far} far");
}

/// Law 13.8. Two points that lead to each other: at each the one who walks gets something, each time she comes there.
#[test]
fn a_point_on_the_way_does_its_part_at_each_arrival() {
    let mut t = tale::make();
    let s = &mut t.story;
    let hall = s.known_form(id::HALL).unwrap();
    let points = [0x7011u32, 0x7012].map(|i| s.form(i));
    let gifts = [id::SAND, id::REED].map(|i| s.known_form(i).unwrap());
    for (i, at) in [[60.0, -60.0, 0.0], [-120.0, 120.0, 0.0]].into_iter().enumerate() {
        let code = s.place(&call(n(), None, "AddItem", &[i32::from(gifts[i]), 1]));
        let script = story::small::script(s, 0, 0, &[(story::Event::OnPackageDone, 0, code)]);
        let instance = s.instance(script, points[i]);
        s.define(0x7011 + i as u32, story::Kind::Placed, s.placed.len());
        s.placed.push(story::Placed { form: points[i], place: hall, instance, kind: 2, count: 1, link: points[1 - i], at, model: story::NO_BODY, ..Default::default() });
    }
    let walks = s.define(0x7010, story::Kind::Package, s.packages.len());
    s.packages.push(story::Package { form: walks, kind: 13, at: points[0], hour: 255, ..Default::default() });
    let (first, _) = s.links([walks]);
    let potter = s.known_form(id::POTTER_KIND).unwrap();
    let ansa = s.persons.iter_mut().find(|p| p.form == potter).unwrap();
    (ansa.first_package, ansa.packages) = (first, 1);
    let set = set_of(t);
    let mut p = Playing::new(&set.files, &[], None);
    let who = [id::POTTER, id::CAT, id::ME].map(|i| set.f(i));
    let count = |p: &Playing| who.map(|w| gifts.map(|g| p.count(w, g)));
    let (begun, mut last, mut came) = (count(&p), count(&p), vec![]);
    for _ in 0..30 * 40 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
        let now = count(&p);
        for i in 0..2 {
            if now[0][i] != last[0][i] {
                assert_eq!(now[0][i], last[0][i] + 1);
                came.push(i);
            }
        }
        last = now;
    }
    println!("{came:?}");
    assert!(came.len() >= 6 && came.iter().enumerate().all(|(k, i)| k % 2 == *i), "{came:?}");
    assert_eq!(last[1..], begun[1..], "only who walks there");
}

/// Law 13.9. Something on the ground that notices who steps into it, and that can be used from beside it.
#[test]
fn a_trap_is_seen_and_used_and_catches_who_walks_into_it() {
    let mut t = tale::make();
    let s = &mut t.story;
    let hall = s.known_form(id::HALL).unwrap();
    let [me, sand, reed] = [id::ME, id::SAND, id::REED].map(|i| s.known_form(i).unwrap());
    let gives = |s: &mut story::Story, what: u16| s.place(&call(n(), Some(me), "AddItem", &[i32::from(what), 1]));
    let blocks = [(story::Event::OnActivate, 0, gives(s, sand)), (story::Event::OnTriggerEnter, 0, gives(s, reed))];
    let script = story::small::script(s, 0, 0, &blocks);
    let trap = s.define(0x7021, story::Kind::Placed, s.placed.len());
    let instance = s.instance(script, trap);
    let at = [-230.0, -40.0, 0.0];
    s.placed.push(story::Placed { form: trap, place: hall, instance, kind: 3, count: 1, at, half: [14.0, 14.0, 10.0], middle: [at[0], at[1], 6.0], size: 18.0, model: story::NO_BODY, ..Default::default() });
    let set = set_of(t);
    let list = errands(&[(1, 0x7021, 0)]);
    let mut p = Playing::new(&set.files, &list, None);
    let had = |p: &Playing| [sand, reed].map(|i| p.count(me, i));
    let begun = had(&p);
    for _ in 0..30 * 10 {
        if p.step(None, PICTURE).unwrap().errand > 0 { break }
    }
    assert_eq!((had(&p)[0], p.state().failed), (begun[0] + 1, 0), "it was used: {:?}", p.state());
    p.put([-150.0, -40.0, 0.0]);
    let before = had(&p)[1];
    p.step(Some(&Input::default()), PICTURE).unwrap();
    assert_eq!(had(&p)[1], before, "beside it nothing happens");
    p.put(at);
    p.step(Some(&Input::default()), PICTURE).unwrap();
    assert_eq!(had(&p)[1], before + 1, "who steps into it is caught");
}

/// A thing that a script gives another picture is drawn with the part that has it: so many behind its own. What can be used or taken keeps its own.
#[test]
fn a_thing_with_another_picture_is_another_part() {
    for (kind, turns) in [(0, true), (5, false)] {
        let mut t = tale::make();
        let s = &mut t.story;
        let hall = s.known_form(id::HALL).unwrap();
        let at = [-230.0, -40.0, 0.0];
        let board = s.define(0x7022, story::Kind::Placed, s.placed.len());
        s.placed.push(story::Placed { form: board, place: hall, kind, count: 1, at: [at[0] - 60.0, at[1], 40.0], size: 18.0, model: 0, ..Default::default() });
        let turn = s.place(&call(n(), Some(board), "SwapTexture", &[2]));
        let script = story::small::script(s, 0, 0, &[(story::Event::OnTriggerEnter, 0, turn)]);
        let trap = s.define(0x7021, story::Kind::Placed, s.placed.len());
        let instance = s.instance(script, trap);
        s.placed.push(story::Placed { form: trap, place: hall, instance, kind: 3, count: 1, at, half: [14.0, 14.0, 10.0], middle: [at[0], at[1], 6.0], size: 18.0, model: story::NO_BODY, ..Default::default() });
        let set = set_of(t);
        let font = Aligned::new(&roomtool::style::ours().write().unwrap());
        let mut p = Playing::new(&set.files, &[], Some(&font));
        // Its part, by how far it is from the eye; the player turns until it is in the picture.
        let part = |p: &mut Playing| {
            for _ in 0..200 {
                let s = p.step(Some(&Input { look: [0.5, 0.0], ..Default::default() }), PICTURE).unwrap();
                let away = (0..3).map(|a| (s.eye[a] - [at[0] - 60.0, at[1], 40.0][a]).powi(2)).sum::<f32>().sqrt();
                if let Some(t) = p.things().into_iter().find(|t| (t.1 - away).abs() < 0.01) { return Some(t.0) }
            }
            None
        };
        for _ in 0..120 { p.step(Some(&Input::default()), PICTURE).unwrap(); } // gets up
        p.put([at[0] + 60.0, at[1], 0.0]);
        assert_eq!(part(&mut p), Some(0), "kind {kind}");
        p.put(at);
        p.step(Some(&Input::default()), PICTURE).unwrap();
        p.put([at[0] + 60.0, at[1], 0.0]);
        assert_eq!(part(&mut p), Some(if turns { 2 } else { 0 }), "kind {kind}");
    }
}

/// 3.8: whoever is put into the air comes down to the floor, alive or dead, without walking a step; not who has no floor below.
#[test]
fn who_does_not_walk_falls_too() {
    const DEAD: u16 = 4;
    for (dead, dt) in [(false, 1.0 / 25.0), (false, PICTURE), (true, PICTURE), (false, 1.0 / 60.0)] {
        for (at, floor) in [([120.0, 180.0, 37.0], 0.0), ([120.0, 180.0, 160.0], 0.0), ([120.0, 180.0, 20.0], 0.0), ([3000.0, 180.0, 60.0], 60.0)] {
            let mut t = tale::make();
            let cat = t.story.known_form(id::CAT).unwrap();
            let p = &mut t.story.placed[t.story.forms[cat as usize].index as usize];
            p.at = at;
            p.flags = if dead { DEAD } else { 0 };
            let set = set_of(t);
            let mut p = Playing::new(&set.files, &[], None);
            let mut last = at[2];
            for i in 0..(2.0 / dt) as i32 {
                p.step(Some(&Input::default()), dt).unwrap();
                let (feet, _, _) = p.walker(cat).expect("it is here");
                assert!(feet[2] <= last + 0.01 && feet[2] >= floor - 0.01, "picture {i}: from {last} to {feet:?}");
                last = feet[2];
            }
            assert!((last - floor).abs() < 0.01, "put to {at:?}, dead: {dead}, and stays {last} high");
        }
    }
}

/// A tale in which the end of its potter opens the page of looks, and the potter.
fn looking() -> (Set, story::Form) {
    let mut t = tale::make();
    // The potter's end opens the page.
    let asks = t.story.place(&call(n(), None, "ShowRaceMenu", &[]));
    let hears = story::small::script(&mut t.story, 0, 1, &[(story::Event::OnDeath, 0, asks)]);
    let potter = t.story.known_form(id::POTTER).unwrap();
    let i = t.story.forms[potter as usize].index as usize;
    let own = usize::from(t.story.placed[i].instance);
    t.story.instances[own].script = hears;
    t.looks.push(t.looks[0].clone()); // the other sex has a body too
    (set_of(t), potter)
}

/// 9.14: who keeps another look stands, looks and sees as before, from the first picture on.
#[test]
fn to_look_different_moves_nothing() {
    let (set, potter) = looking();
    let mut p = Playing::new(&set.files, &[], Some(&set.font));
    for i in 0..260 {
        p.step(Some(&Input { walk: [0.0, if i < 200 { 1.0 } else { 0.0 }], look: if i < 200 { [0.3, -0.2] } else { [0.0; 2] }, ..Default::default() }), PICTURE).unwrap();
    }
    let before = p.state();
    assert!(before.pitch != 0.0 && before.page == 0, "{before:?}");
    p.kill(potter);
    let mut pages = vec![];
    let mut bodies = vec![];
    for i in 0..90 {
        let pressed = match i { 20 => 128, 30 => 16384, 50 => CROSS, _ => 0 }; // the other sex, START, and yes
        let by = Input { pressed, ..Default::default() };
        let s = p.step(Some(&by), PICTURE).unwrap();
        // 9.15: beside the list stands the player as the choice is, all of them, and faces who looks.
        let seen = p.mirror();
        assert_eq!(seen.is_some(), s.page == Page::Looks as i32, "picture {i}: {seen:?}");
        if let Some([x, low, head_x, high, faces, body]) = seen {
            assert!((110.0..150.0).contains(&x) && (x - head_x).abs() < 2.0 && low > -215.0 && high < 215.0 && high - low > 380.0, "{seen:?}");
            assert!(faces > 0.99, "{seen:?}");
            bodies.push(body);
        }
        assert_eq!((s.feet, s.yaw, s.pitch, s.eye), (before.feet, before.yaw, before.pitch, before.eye), "picture {i}, page {}", s.page);
        pages.push(s.page);
    }
    pages.dedup();
    println!("{pages:?}");
    assert_eq!(pages[pages.len() - 2..], [Page::Looks as i32, 0]);
    bodies.dedup();
    assert_eq!(bodies.len(), 2, "the other sex is seen before it is kept: {bodies:?}");
}

/// 9.33: on the page of looks the right stick turns the body, all the way round, and comes near its face; what is chosen, and where the player stands, stays.
#[test]
fn one_looks_at_oneself_from_all_sides() {
    let (set, potter) = looking();
    let mut p = Playing::new(&set.files, &[], Some(&set.font));
    (0..200).for_each(|_| _ = p.step(Some(&Input::default()), PICTURE).unwrap()); // the story moves the eyes by itself at first
    p.kill(potter);
    while p.state().page != Page::Looks as i32 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    let before = p.state();
    let by = |p: &mut Playing, look: [f32; 2], n: usize| -> Vec<[f32; 6]> {
        (0..n).map(|_| { p.step(Some(&Input { look, ..Default::default() }), PICTURE).unwrap(); p.mirror().unwrap() }).collect()
    };
    let round = by(&mut p, [1.0, 0.0], 90);
    assert!(round.iter().any(|m| m[4] < -0.98) && round.iter().any(|m| m[4].abs() < 0.1), "never seen from behind");
    assert!(round.iter().skip(40).any(|m| m[4] > 0.98), "not all the way round");
    let near = by(&mut p, [0.0, 1.0], 60);
    let [.., last] = near.as_slice() else { unreachable!() };
    assert!(last[3] - last[1] > 1000.0 && (0.0..224.0).contains(&last[3]), "the face is not near and in the picture: {last:?}");
    let far = by(&mut p, [0.0, -1.0], 60);
    assert!(far[59][3] - far[59][1] < 415.0, "{:?}", far[59]);
    let after = p.state();
    assert_eq!((after.feet, after.yaw, after.pitch, after.page), (before.feet, before.yaw, before.pitch, before.page));
}

/// The potter's end opens the page of skills, on which `marked` are marked already. What the player has marked at the end of the list, how far the list came,
/// and whether it could not go on.
fn marks_after(marked: &[i32], opens: bool, list: &[(u32, u32, i32)]) -> (Vec<i32>, i32, bool) {
    let mut t = tale::make();
    let mut asks: Vec<_> = marked.iter().enumerate().map(|(i, skill)| t.story.place(&call(n(), None, "SetPlayerTagSkill", &[*skill, i as i32]))).collect();
    if opens {
        asks.push(t.story.place(&call(n(), None, "SetTagSkills", &[3])));
    }
    let on: Vec<_> = asks.iter().map(|a| (story::Event::OnDeath, 0, *a)).collect();
    let hears = story::small::script(&mut t.story, 0, 1, &on);
    let potter = t.story.known_form(id::POTTER).unwrap();
    let own = usize::from(t.story.placed[t.story.forms[potter as usize].index as usize].instance);
    t.story.instances[own].script = hears;
    let set = set_of(t);
    let mut p = Playing::new(&set.files, &errands(list), None);
    p.step(Some(&Input::default()), PICTURE).unwrap();
    p.kill(potter);
    for _ in 0..600 {
        let s = p.step(None, PICTURE).unwrap();
        if s.failed != 0 || s.errand as usize == list.len() {
            return (p.made().marks, s.errand, s.failed != 0);
        }
    }
    panic!("the list neither ends nor fails: {:?}", p.state())
}

/// `skill`: the player of code marks what the list asks for and fills up from above, and says so when it cannot.
#[test]
fn an_errand_marks_a_skill() {
    const SKILL: u32 = 20;
    let end = (4, 0, 60); // long enough for the page to come and go
    let of = |row: usize| (32..=45).filter(|v| *v != 33).nth(row).unwrap();
    let sorted = |marked: &[i32], list: &[(u32, u32, i32)]| {
        let (mut marks, at, failed) = marks_after(marked, true, list);
        assert_eq!((at as usize, failed), (list.len(), false), "{list:?}");
        marks.sort_unstable();
        marks
    };
    assert_eq!(sorted(&[], &[end]), [of(0), of(1), of(2)]);
    assert_eq!(sorted(&[], &[(SKILL, 0, 6), end]), [of(0), of(1), of(6)]);
    assert_eq!(sorted(&[], &[(SKILL, 0, 12), (SKILL, 0, 6), end]), [of(0), of(6), of(12)]);
    // The page comes full: one of those that nobody asked for makes room.
    let left = sorted(&[of(3), of(6), of(9)], &[(SKILL, 0, 6), (SKILL, 0, 11), end]);
    assert!(left.contains(&of(6)) && left.contains(&of(11)) && left.len() == 3, "{left:?}");
    // It cannot be: no such skill, more than there is room for, and no page.
    for n in [-1, 13] {
        let (_, at, failed) = marks_after(&[], true, &[(SKILL, 0, n), end]);
        assert!(failed && at == 0, "{n}");
    }
    let (_, at, failed) = marks_after(&[], true, &[(SKILL, 0, 1), (SKILL, 0, 2), (SKILL, 0, 3), (SKILL, 0, 4), end]);
    assert!(failed && at == 4, "while the page is up, not at the end: {at}");
    let (_, at, failed) = marks_after(&[], false, &[(SKILL, 0, 6), end]);
    assert!(failed && at == 0, "it says which errand: {at}");
}

/// 9.22: who eats something has given nothing away: no note says so. What is really taken away has one.
#[test]
fn what_is_used_makes_no_note() {
    let set = set();
    let (player, bread) = (set.files.player(), set.f(kilnlight::rats::more::BREAD));
    let mut p = Playing::new(&set.files, &errands(&[(4, 0, 5)]), None);
    while p.step(None, PICTURE).unwrap().errand < 1 {}
    p.give(bread, 3);
    for _ in 0..900 { p.step(Some(&Input::default()), PICTURE).unwrap(); }
    let has = p.count(player, bread);
    assert!(p.notes() == 0 && has >= 3, "{} notes, {has}", p.notes());
    p.hurt(50.0);
    p.quick().aid = bread;
    for i in 0..60 {
        p.step(Some(&Input { pressed: if i == 0 { UP } else { 0 }, ..Default::default() }), PICTURE).unwrap();
        assert_eq!(p.notes(), 0, "picture {i}");
    }
    assert_eq!(p.count(player, bread), has - 1, "eaten");
    p.give(bread, -1);
    p.step(Some(&Input::default()), PICTURE).unwrap();
    assert_eq!(p.notes(), 1);
}

/// 9.21: the quick key does not eat the last of what a recipe takes that everybody can make: a task may ask for just that. The book still does, and of two one goes.
#[test]
fn the_quick_key_leaves_what_a_first_recipe_takes() {
    for (level, left) in [(0, 1), (25, 0)] {
        let mut t = tale::make();
        let bread = t.story.known_form(kilnlight::rats::more::BREAD).unwrap();
        let first = t.story.links.len() as u16;
        t.story.links.extend([bread, 1, bread, 2]);
        let skill = if level > 0 { 34 } else { 0 };
        t.story.recipes.push(story::Recipe { first, takes: 1, gives: 1, skill, level, ..Default::default() });
        let set = set_of(t);
        let player = set.files.player();
        let mut p = Playing::new(&set.files, &errands(&[(4, 0, 5)]), None);
        while p.step(None, PICTURE).unwrap().errand < 1 {}
        p.give(bread, 2 - p.count(player, bread));
        p.quick().aid = bread; // up takes only what was chosen (24.17)
        for _ in 0..4 {
            p.hurt(30.0);
            for i in 0..600 {
                p.step(Some(&Input { pressed: if i == 0 { UP } else { 0 }, ..Default::default() }), PICTURE).unwrap();
            }
        }
        assert_eq!(p.count(player, bread), left, "a recipe that asks for {level}");
    }
}

/// 9.21: quick-heal (d-pad UP) does nothing at full health or while active healing already covers missing health.
#[test]
fn quick_heal_does_nothing_at_full_health() {
    let mut t = tale::make();
    let bread = t.story.known_form(kilnlight::rats::more::BREAD).unwrap();
    let first_dose = t.story.doses.len() as u16;
    // 1 HP/s for 4 s (4 HP total, same shape as 0013B2B9/0013B2BA): scores positive in menus_cure even at lost == 0.
    t.story.doses.push(story::Dose { amount: 1, seconds: 4, value: 16, ..Default::default() });
    let i = t.story.items.iter().position(|it| it.form == bread).unwrap();
    (t.story.items[i].first_dose, t.story.items[i].doses) = (first_dose, 1);
    let set = set_of(t);
    let player = set.files.player();
    let mut p = Playing::new(&set.files, &errands(&[(4, 0, 5)]), None);
    while p.step(None, PICTURE).unwrap().errand < 1 {}
    p.give(bread, 3);
    p.quick().aid = bread; // up takes only what was chosen (24.17)
    for _ in 0..900 { p.step(Some(&Input::default()), PICTURE).unwrap(); }
    let has = p.count(player, bread);
    assert!(has >= 3, "{has}");
    // Full health: pressing UP must not consume the small aid item.
    for i in 0..30 {
        p.step(Some(&Input { pressed: if i == 0 { UP } else { 0 }, ..Default::default() }), PICTURE).unwrap();
    }
    assert_eq!(p.count(player, bread), has, "must not consume at full health");
    // Hurt by 2 HP: pressing UP consumes 1 (4 HP over 4 s covers the 2 HP loss).
    p.hurt(2.0);
    for i in 0..10 {
        p.step(Some(&Input { pressed: if i == 0 { UP } else { 0 }, ..Default::default() }), PICTURE).unwrap();
    }
    assert_eq!(p.count(player, bread), has - 1, "must consume when hurt");
    // Still covered by the 4 HP active heal: a second UP must not consume another.
    for i in 0..10 {
        p.step(Some(&Input { pressed: if i == 0 { UP } else { 0 }, ..Default::default() }), PICTURE).unwrap();
    }
    assert_eq!(p.count(player, bread), has - 1, "must not consume when active healing covers missing health");
}

/// 9.40: a pit too deep to jump out of is found, with the way into it, and one that is not so deep is none.
#[test]
fn a_pit_without_a_way_out_is_found() {
    // Four walls around a square of 100, and a step outside from which one gets onto them.
    let pit = |high: f32| {
        let (x, y) = (-180.0, 60.0); // far from the walls of the yard: over those one would get out of it
        let wall = |low: [f32; 2], to: [f32; 2]| block([x + low[0], y + low[1], 0.0], [x + to[0], y + to[1], high]);
        [wall([-90.0, -90.0], [90.0, -50.0]), wall([-90.0, 50.0], [90.0, 90.0]), wall([-90.0, -50.0], [-50.0, 50.0]), wall([50.0, -50.0], [90.0, 50.0]), block([x + 90.0, y - 90.0, 0.0], [x + 170.0, y + 90.0, 55.0])].concat()
    };
    let hall = playcheck::traps::traps(&set().files, 0, 5000.0, 0.0, 3);
    assert!(hall.cells > 30 && hall.traps.is_empty() && hall.falls.is_empty(), "{hall:?}");
    for (more, traps) in [(vec![], 0), (pit(80.0), 0), (pit(140.0), 1)] {
        let found = playcheck::traps::traps(&set_with(&more).files, 1, 5000.0, 0.0, 3);
        println!("{found:?}");
        assert!(found.cells > 100 && found.doors > 0 && found.falls.is_empty(), "{found:?}");
        assert_eq!(found.traps.len(), traps, "{found:?}");
        for t in &found.traps {
            assert!((t.at[0] + 180.0).abs() < 50.0 && (t.at[1] - 60.0).abs() < 50.0 && t.at[2] < 1.0, "{t:?}");
            assert!(t.from[2] > 50.0, "one gets into it from above: {t:?}");
        }
    }
}

/// 9.41: somebody who does whatever comes to their mind, and then what the story wants: every page can be left, nothing stops the game and no law is broken.
#[test]
fn who_strays_finds_no_page_without_a_way_out() {
    use playcheck::strays::{strays, End, Way};
    let set = set();
    let run = |files, runs, aims| strays(files, &errands(tale::ERRANDS), runs, 1, Way { seconds: 40.0, gentle: false, aims, told: false }).unwrap();
    let runs = run(&set.files, 60, false);
    let mut pages = [0; 32];
    for r in &runs {
        assert!(!matches!(r.end, End::Stuck(_) | End::Broken(_)) && r.laws.is_empty(), "{r:?}");
        (0..32).for_each(|i| pages[i] += r.pages[i]);
    }
    let done = runs.iter().filter(|r| r.end == End::Done).count();
    println!("{done} of 60 came to the end; pictures in each page: {pages:?}");
    assert!(done > 30 && pages.iter().filter(|&&n| n > 0).count() > 7, "the test sees too little: {done} done, {pages:?}");
    // With the table for aimed fire, and L2 again and again.
    let t = tale::make();
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.iter().cloned().map(Some).collect();
    let runs = run(&Files::new(&kilnlight::aim::table().behind(t.story.bytes()), &rooms, &casts, &t.looks).unwrap(), 40, true);
    for r in &runs {
        assert!(!matches!(r.end, End::Stuck(_) | End::Broken(_)) && r.laws.is_empty(), "{r:?}");
    }
    let (done, aimed) = (runs.iter().filter(|r| r.end == End::Done).count(), runs.iter().map(|r| r.pages[18]).sum::<u32>());
    println!("{done} of 40 came to the end; {aimed} pictures of aimed fire");
    assert!(done > 20 && aimed > 200, "{done} done, {aimed} pictures");
}

/// Everything at once and by chance (`playcheck wild`): every weapon, aimed fire, limbs of anybody, levels of difficulty, saving and loading in the middle.
#[test]
fn who_does_everything_at_once_breaks_nothing() {
    use playcheck::wild::{all, Way};
    let t = tale::make();
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.iter().cloned().map(Some).collect();
    let files = Files::new(&kilnlight::aim::table().behind(t.story.bytes()), &rooms, &casts, &t.looks).unwrap();
    let games = all(&files, &errands(tale::ERRANDS), 24, 1, Way { seconds: 30.0, mild: true, told: false, fate: 0, who: 0, uneven: true }, None).unwrap();
    for g in &games {
        assert!(g.wrong.is_empty() && !g.end.starts_with("BROKEN") && !g.end.starts_with("NO MOMENT"), "{g:?}");
    }
    let (done, saves, loads) = (games.iter().filter(|g| g.end == "Done").count(), games.iter().map(|g| g.saves).sum::<u32>(), games.iter().map(|g| g.loads).sum::<u32>());
    println!("{done} of 24 came to the end; {saves} saves, {loads} loads");
    assert!(done > 12 && saves > 5 && loads > 5, "{done} done, {saves} saves, {loads} loads: {:?}", games.iter().map(|g| (&g.end, g.deaths, &g.did)).collect::<Vec<_>>());
}

/// The hall with a closet in its corner that nobody gets out of on foot but by its own door to the yard; the cat has one plan, `plan` of what is at [60, -60] in the hall and
/// at [-100, -100] in the yard. Where the cat is first: in the yard or in the hall beside the closet.
fn with_a_closet(outside: bool, plan: impl Fn(&mut tale::Tale, [story::Form; 2]) -> story::Package) -> Set {
    let mut t = tale::make();
    let all: Vec<_> = t.rooms[0].collision.triangles.iter().copied().chain(block([270.0, -310.0, 0.0], [280.0, -150.0, 130.0])).chain(block([270.0, -160.0, 0.0], [420.0, -150.0, 130.0])).collect();
    t.rooms[0].collision = room::Collision::build(&all).expect("a small hall");
    // A map of the walking has both parts, as those of the game do: the one that begins where the player does, and the closet.
    let begins = std::mem::replace(&mut t.rooms[0].spawn, [340.0, -230.0, 0.0]);
    let closet = playcheck::squares(&Aligned::new(&t.rooms[0].write()));
    t.rooms[0].spawn = begins;
    let mut both = playcheck::squares(&Aligned::new(&t.rooms[0].write()));
    for (i, l) in closet.links.iter().enumerate().filter(|l| *l.1 != 0) { (both.links[i], both.height[i]) = (*l, closet.height[i]); }
    let map = both.map();
    assert_eq!(map.areas().1, 2);
    let ways = map.bytes().expect("a small room");
    t.casts[0] = story::with_ways(std::mem::take(&mut t.casts[0]), &ways);
    let s = &mut t.story;
    let [hall, yard, cat, kind, door] = [id::HALL, id::YARD, id::CAT, id::CAT_KIND, more::DOOR_KIND].map(|i| s.known_form(i).unwrap());
    let mut put = |id: u32, p: story::Placed| { let form = s.define(id, story::Kind::Placed, s.placed.len()); s.placed.push(story::Placed { form, instance: story::NO_INSTANCE, count: 1, model: story::NO_BODY, ..p }); form };
    put(0x7101, story::Placed { base: door, place: hall, kind: 4, at: [396.0, -230.0, 0.0], half: [100.0, -290.0, 0.0], other: yard, ..Default::default() });
    put(0x7102, story::Placed { base: door, place: yard, kind: 4, at: [100.0, -330.0, 0.0], half: [340.0, -230.0, 0.0], other: hall, ..Default::default() });
    let points = [put(0x7103, story::Placed { place: hall, kind: 2, at: [60.0, -60.0, 0.0], ..Default::default() }), put(0x7104, story::Placed { place: yard, kind: 2, at: [-100.0, -100.0, 0.0], ..Default::default() })];
    let package = plan(&mut t, points);
    let s = &mut t.story;
    let form = s.define(0x7105, story::Kind::Package, s.packages.len());
    s.packages.push(story::Package { form, hour: 255, ..package });
    let (first, _) = s.links([form]);
    let [cat, kind] = [cat, kind].map(|f| s.forms[f as usize].index as usize);
    (s.persons[kind].first_package, s.persons[kind].packages) = (first, 1);
    let at = if outside { (yard, [-200.0, -200.0, 0.0]) } else { (hall, [225.0, -190.0, 0.0]) };
    (s.placed[cat].place, s.placed[cat].at, s.placed[cat].flags) = (at.0, at.1, 0);
    set_of(t)
}

/// 10.13: who comes in, or goes out, takes a door from which they get to where they are going, not the one that is nearest through the walls.
#[test]
fn who_comes_in_takes_a_door_they_get_on_from() {
    for outside in [true, false] {
        let set = with_a_closet(outside, |_, points| story::Package { kind: 6, r#where: 0, at: points[usize::from(!outside)], ..Default::default() });
        let (mut p, cat, goal) = (Playing::new(&set.files, &[], None), set.f(id::CAT), set.f(if outside { id::HALL } else { id::YARD }));
        p.step(Some(&Input::default()), PICTURE).unwrap();
        p.put([225.0, -240.0, 0.0]);
        p.plans(cat);
        let (mut came, mut before) = (None, p.place(cat));
        for i in 0..30 * 60 {
            let s = p.step(Some(&Input::default()), PICTURE).unwrap();
            let at = p.place(cat);
            assert!(p.square(cat) != set.f(id::HALL) || at[0] < 270.0 || at[1] > -150.0, "picture {i}: in the closet, {at:?}");
            assert_eq!(s.helped, 0, "picture {i}: {at:?}");
            if came.is_none() && p.square(cat) == goal {
                came = Some(i);
                assert!(outside || before[0] < -300.0, "went out at {before:?}, far from the door");
            }
            before = at;
        }
        let (at, to) = (p.place(cat), if outside { [60.0, -60.0] } else { [-100.0, -100.0] });
        assert!(came.is_some() && (at[0] - to[0]).hypot(at[1] - to[1]) < 80.0, "outside {outside}: came {came:?}, and is at {at:?}");
    }
}

/// Some points where people are to go hang in the air, more than a person high: they come to the ground below, and stand there.
#[test]
fn a_goal_in_the_air_is_reached_on_the_ground_below() {
    for high in [0.0, 100.0, 140.0, 200.0] {
        let set = with_a_closet(false, |t, points| {
            let s = &mut t.story;
            let i = s.forms[points[0] as usize].index as usize;
            s.placed[i].at[2] = high;
            story::Package { kind: 6, r#where: 0, at: points[0], ..Default::default() }
        });
        let (mut p, cat) = (Playing::new(&set.files, &[], None), set.f(id::CAT));
        p.step(Some(&Input::default()), PICTURE).unwrap();
        p.put([225.0, -240.0, 0.0]);
        p.plans(cat);
        for _ in 0..30 * 15 { p.step(Some(&Input::default()), PICTURE).unwrap(); }
        let at = p.place(cat);
        assert!((at[0] - 60.0).hypot(at[1] + 60.0) < 30.0 && at[2] < 1.0, "{high} high: {at:?}");
        for i in 0..30 * 10 {
            assert_eq!(p.step(Some(&Input::default()), PICTURE).unwrap().helped, 0);
            let now = p.place(cat);
            assert!((now[0] - at[0]).hypot(now[1] - at[1]) < 1.0, "{high} high, picture {i}: walks about below it, {at:?} {now:?}");
        }
    }
}

/// Two who stand side by side in the way of who walks are walked around: they push back by as much as one goes.
#[test]
fn who_stands_in_the_way_is_walked_around() {
    let run = |stand: &[[f32; 3]]| {
        let set = with_a_closet(false, |t, points| {
            let s = &mut t.story;
            let [potter, base] = [id::POTTER, id::POTTER_KIND].map(|f| s.forms[s.known_form(f).unwrap() as usize].index as usize);
            s.persons[base].packages = 0;
            for (i, &at) in stand.iter().enumerate() {
                let form = s.define(0x7110 + i as u32, story::Kind::Placed, s.placed.len());
                s.placed.push(story::Placed { form, at, instance: story::NO_INSTANCE, ..s.placed[potter].clone() });
            }
            story::Package { kind: 6, r#where: 0, at: points[0], ..Default::default() }
        });
        let (mut p, cat) = (Playing::new(&set.files, &[], None), set.f(id::CAT));
        p.step(Some(&Input::default()), PICTURE).unwrap();
        p.put([225.0, -240.0, 0.0]);
        p.plans(cat);
        let way: Vec<[f32; 3]> = (0..30 * 12).map(|_| { assert_eq!(p.step(Some(&Input::default()), PICTURE).unwrap().helped, 0); p.place(cat) }).collect();
        for (i, at) in stand.iter().enumerate() { assert_eq!(p.place(set.f(0x7110 + i as u32)), *at, "stands there"); }
        way
    };
    let there = |at: &[f32; 3]| (at[0] - 60.0).hypot(at[1] + 60.0) < 30.0;
    let free = run(&[]);
    assert!(there(free.last().unwrap()), "{:?}", free.last());
    // On its way half-way, 36 apart, across it.
    let half = free.iter().position(there).unwrap() / 2;
    let (at, on) = (free[half], free[half + 5]);
    let (x, y) = (on[0] - at[0], on[1] - at[1]);
    let long = x.hypot(y);
    let beside = |side: f32, back: f32| [at[0] + (-y * side - x * back) / long, at[1] + (x * side - y * back) / long, 0.0];
    // Nobody else, or two more who close the way around on one side.
    for closed in [0.0, 1.0, -1.0] {
        let mut stand = vec![beside(18.0, 0.0), beside(-18.0, 0.0)];
        if closed != 0.0 { stand.extend([beside(closed * 40.0, 24.0), beside(closed * 44.0, 56.0)]); }
        let way = run(&stand);
        println!("{closed}: {:?}", way.iter().step_by(30).collect::<Vec<_>>());
        assert!(there(way.last().unwrap()), "{closed}: before those at {at:?}: {:?}", way.last());
    }
}

/// Who follows somebody in another room is with them there, not in the middle of it, and not inside of them.
#[test]
fn who_follows_out_of_sight_stands_beside_the_other() {
    let set = with_a_closet(false, |t, _| {
        let s = &mut t.story;
        let [potter, yard] = [id::POTTER, id::YARD].map(|i| s.known_form(i).unwrap());
        let i = s.forms[potter as usize].index as usize;
        (s.placed[i].place, s.placed[i].at) = (yard, [-250.0, -200.0, 0.0]);
        story::Package { kind: 1, r#where: 255, target: potter, radius: 128.0, ..Default::default() }
    });
    let mut p = Playing::new(&set.files, &[], None);
    let [cat, potter, yard] = [id::CAT, id::POTTER, id::YARD].map(|i| set.f(i));
    for _ in 0..30 * 90 { p.step(Some(&Input::default()), PICTURE).unwrap(); }
    let apart = |p: &Playing| { let (a, b) = (p.place(cat), p.place(potter)); (a[0] - b[0]).hypot(a[1] - b[1]) };
    assert!(p.square(cat) == yard && apart(&p) < 200.0, "{:?} and {:?}", p.place(cat), p.place(potter));
    // The player comes to them.
    p.put([-380.0, -40.0, 0.0]);
    let list = errands(&[(1, more::DOOR, 0), (4, 0, 4)]);
    let kept = loop { p.step(Some(&Input::default()), PICTURE).unwrap(); if let Some(k) = p.save(0) { break k } };
    let mut p = Playing::new(&set.files, &list, None);
    p.take(&kept, 0);
    for _ in 0..30 * 20 { if p.step(None, PICTURE).unwrap().errand > 1 { break } }
    for _ in 0..30 * 5 { p.step(Some(&Input::default()), PICTURE).unwrap(); }
    let s = p.state();
    assert!(s.room == 1 && (30.0..250.0).contains(&apart(&p)), "{:?} and {:?}, {s:?}", p.place(cat), p.place(potter));
}

/// 40.5: the option for subtitles is on from the start, and can be turned off.
#[test]
fn subtitles_start_on_and_can_be_turned_off() {
    let set = set();
    let mut p = Playing::new(&set.files, &[], None);
    let usual = p.options(None);
    assert_eq!(usual[2], 1, "subtitles are on from the start");
    p.options(Some([usual[0], usual[1], 0, usual[3], usual[4]]));
    assert_eq!(p.options(None)[2], 0);
}
