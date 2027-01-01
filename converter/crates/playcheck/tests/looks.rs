//! What is under the cross, and the words for it: laws 9.26 and 9.29.

use kilnlight::tale::{self, more, Tale};
use playcheck::looks::{looks, table};
use playcheck::playing::{errands, Files, Input, Playing};
use story::small::id;
use story::Form;

fn files(t: Tale) -> Files {
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    Files::new(&t.story.bytes(), &rooms, &t.casts.into_iter().map(Some).collect::<Vec<_>>(), &t.looks).unwrap()
}
fn placed(t: &mut Tale, id: u32) -> (Form, &mut story::Placed) {
    let f = t.story.known_form(id).unwrap();
    (f, &mut t.story.placed[t.story.forms[usize::from(f)].index as usize])
}

/// The one byte that says which way the corner of a box lies is right to a twentieth of the box's size.
#[test]
fn a_shape_keeps_the_box() {
    let mut worst = 0.0f32;
    for i in 0..40 * 40 * 40 {
        let h = [i % 40, i / 40 % 40, i / 1600].map(|v| (v * v) as f32 * 0.1);
        let size = h.iter().map(|v| v * v).sum::<f32>().sqrt();
        let c = story::shape(h);
        assert_eq!(c == 0, size == 0.0);
        if c != 0 {
            let (down, round) = (f32::from((c - 1) / 17) * 90.0 / 14.0, f32::from((c - 1) % 17) * 90.0 / 16.0);
            let (down, round) = (down.to_radians(), round.to_radians());
            let back = [down.sin() * round.cos(), down.sin() * round.sin(), down.cos()];
            worst = (0..3).map(|k| (back[k] - h[k] / size).abs()).fold(worst, f32::max);
        }
    }
    println!("at most {:.3} of the size wrong", worst);
    assert!(worst < 0.075, "{worst}");
}

/// 9.26 on Kilnlight, from places around everything there: every thing is named by a look at its middle, what stands low by a level look too, nothing through
/// a wall or far beside the cross, and nothing is left out that the look goes through.
#[test]
fn what_is_under_the_cross_is_named() {
    let files = files(tale::make());
    let all = looks(&files, &errands(&[(0, id::POTTER, 0)]), |_| true).unwrap();
    table(&all).iter().chain(&all.wrong).chain(all.unseen.iter().map(|u| &u.1)).for_each(|l| println!("{l}"));
    assert_eq!((all.beside, all.walled, all.missed), (0, 0, 0));
    assert!(all.looks > 500 && all.named > 50, "{} {}", all.looks, all.named);
    let sum = |k: i32| all.kinds[&k];
    for (kind, c) in &all.kinds {
        assert_eq!(c.middle, c.before, "kind {kind}");
    }
    assert!(sum(8).level == sum(8).before && sum(4).level == sum(4).before, "seats and doors, with a level look");
}

/// 9.29: where a door leads, or what its lock asks for.
#[test]
fn a_door_says_where_it_leads_or_what_it_lacks() {
    // Lock and flags; 8 is locked.
    for (lock, flags, word) in [(0, 0, "To: The yard"), (0, 8, "Pick the lock: very easy"), (100, 8, "Locked: very hard, needs 100"), (255, 8, "Locked: needs its key")] {
        let mut t = tale::make();
        let (door, p) = placed(&mut t, more::DOOR);
        (p.lock, p.flags) = (lock, p.flags | flags);
        let files = files(t);
        let mut p = Playing::new(&files, &[], None);
        let said = p.word_for(door);
        assert!(!p.useless(door), "{said}");
        assert!(said.starts_with(word), "{said}, not {word}");
    }
    // Into a land without a name; to where the disc has nothing.
    for (room, word) in [(1, "Go outside"), (story::NO_ROOM, "Not on this disc")] {
        let mut t = tale::make();
        let door = t.story.known_form(more::DOOR).unwrap();
        let (yard, land) = (t.story.known_form(id::YARD).unwrap(), t.story.known_form(id::HALL).unwrap());
        let p = t.story.places.iter_mut().find(|p| p.form == yard).unwrap();
        (p.name, p.world, p.room) = (0, land, room);
        let files = files(t);
        let mut p = Playing::new(&files, &[], None);
        assert_eq!((p.word_for(door).as_str(), p.useless(door)), (word, room == story::NO_ROOM));
    }
    let mut t = tale::make();
    let gate = placed(&mut t, more::GATE).0;
    let files = files(t);
    assert_eq!(Playing::new(&files, &[], None).word_for(gate), "Open");
}

#[test]
fn passing_words_stand_above_the_action_points() {
    use playcheck::menus::{Game, Hud};
    use playcheck::Aligned;
    let mut t = tale::make();
    let potter = t.story.known_form(id::POTTER).unwrap();
    let line_idx = t.story.lines.iter().position(|l| l.responses > 0).expect("tale::make has a line") as u16;
    let text = t.story.text("These passing words stay above the action points bar when points are spent.");
    let resp_idx = t.story.lines[line_idx as usize].first_response;
    t.story.responses[resp_idx as usize].text = text;
    let story_bytes = Aligned::new(&t.story.bytes());
    let style = Aligned::new(&roomtool::style::ours().write().unwrap());
    let mut g = Game::new(&story_bytes).unwrap();
    g.say(potter, line_idx, 0);
    let mut hud = Hud::default();
    hud.aim.all = 100.0;
    hud.aim.points = 60.0;
    let q = g.draw(&style, &hud);
    let glyphs: Vec<_> = q.list[..q.count as usize]
        .iter()
        .filter(|quad| quad.texture == 0 && quad.x >= 220 && quad.x < 550 && quad.y >= 290 && quad.y < 354)
        .collect();
    assert!(glyphs.len() >= 10, "expected passing subtitle glyphs, found {}", glyphs.len());
    for quad in &glyphs {
        let h = if quad.height > 0 { quad.height } else { quad.down as i16 };
        assert!(quad.y + h <= 332, "subtitle overlaps AP bar (y={}, h={}, bottom={})", quad.y, h, quad.y + h);
    }
}

/// 9.26: who fights the player, or would, is offered nothing, nor is what stands behind them. The dead are searched.
#[test]
fn who_fights_the_player_is_offered_nothing() {
    let mut t = tale::make();
    let ansa = placed(&mut t, id::POTTER).0;
    let files = files(t);
    // Awake, and near her.
    let list = errands(&[(0, id::POTTER, 0)]);
    let mut p = Playing::new(&files, &list, None);
    while p.step(None, 1.0 / 30.0).unwrap().errand < 1 {}
    p.step(Some(&Input::default()), 1.0 / 30.0).unwrap();
    let mut n = 0;
    for i in 0..64 {
        if p.stand_before(ansa, i) != Some(true) {
            continue;
        }
        let (_, [yaw, pitch]) = p.looks_from();
        if p.named(yaw, pitch) != i32::from(ansa) {
            continue; // her wheel is in the way
        }
        n += 1;
        assert_eq!(p.word_for(ansa), "Talk");
        p.fights_me(ansa, true);
        assert_eq!(p.named(yaw, pitch), 0);
        p.flags(ansa, 4, 0);
        assert_eq!((p.named(yaw, pitch), p.word_for(ansa).as_str()), (i32::from(ansa), "Search"));
        p.fights_me(ansa, false);
        p.flags(ansa, 0, 4);
    }
    assert!(n > 5, "{n}");
}

/// 9.29: a door that a script holds shut until later has a label too, and says so.
#[test]
fn a_door_that_must_wait_says_so() {
    let mut t = tale::make();
    let door = placed(&mut t, more::DOOR).0;
    let files = files(t);
    let list = errands(&[(0, id::POTTER, 0)]);
    let mut p = Playing::new(&files, &list, None);
    while p.step(None, 1.0 / 30.0).unwrap().errand < 1 {}
    p.flags(door, 32, 0);
    let mut n = 0;
    for i in 0..64 {
        if p.stand_before(door, i) == Some(true) {
            let (_, [yaw, pitch]) = p.looks_from();
            assert_eq!(p.named(yaw, pitch), i32::from(door));
            n += 1;
        }
    }
    assert!(n > 0);
    assert_eq!((p.word_for(door).as_str(), p.useless(door)), ("Will not open now", true));
}
