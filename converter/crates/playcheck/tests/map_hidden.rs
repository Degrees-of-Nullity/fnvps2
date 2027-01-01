//! Hidden quest targets and hidden exterior doors are omitted on the map HUD (law 30.3).

use kilnlight::tale;
use playcheck::menus::button::SELECT;
use playcheck::playing::{Files, Input, Playing};
use story::small::id;
use story::{Goal, Kind, Quest, Target, NO_INSTANCE};

const PICTURE: f32 = 1.0 / 30.0;

#[test]
fn a_hidden_target_is_not_on_the_map() {
    let mut t = tale::make();
    let s = &mut t.story;
    let world = s.define(0x000D_A726, Kind::World, 0);
    let hall = s.places[0].form;
    (s.places[0].world, s.places[0].x, s.places[0].y, s.places[0].room) = (world, -18, 0, 0);
    let potter = s.known_form(id::POTTER).unwrap();
    let pi = usize::from(s.forms[potter as usize].index);
    s.placed[pi].place = hall;
    s.placed[pi].at = [-70_000.0, 2_000.0, 0.0];
    let first_target = s.targets.len() as u16;
    s.targets.push(Target { placed: potter, ..Default::default() });
    let first_goal = s.goals.len() as u16;
    s.goals.push(Goal { number: 1, text: 0, first_target, targets: 1 });
    let quest = s.define(0x0010_4EAE, Kind::Quest, s.quests.len());
    let name = s.text("Find the potter");
    s.quests.push(Quest { form: quest, name, instance: NO_INSTANCE, first_goal, goals: 1, delay: 1.0, ..Default::default() });
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    let files = Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap();
    let mut p = Playing::new(&files, &[], None);
    for _ in 0..30 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    assert!(p.only_goal(quest, 0), "the target goal is shown");
    let press = |p: &mut Playing| {
        p.step(Some(&Input { held: SELECT, pressed: SELECT, ..Default::default() }), PICTURE).unwrap();
        p.step(Some(&Input::default()), PICTURE).unwrap();
    };
    press(&mut p);
    assert!(p.map_hud().3, "a visible target has a map goal");
    p.flags(potter, 1, 0);
    p.step(Some(&Input::default()), PICTURE).unwrap();
    assert!(!p.map_hud().3, "a hidden target must not have a map goal");
}

#[test]
fn a_hidden_exterior_door_is_not_the_map_link() {
    let mut t = tale::make();
    let s = &mut t.story;
    let world = s.define(0x000D_A726, Kind::World, 0);
    let inside = s.places[0].form;
    let outside = s.define(0x000E_19C5, Kind::Place, s.places.len());
    s.places.push(story::Place { form: outside, world, x: -18, y: 0, room: 1, ..Default::default() });
    let dummy = s.define(0x000F_0001, Kind::Placed, s.placed.len());
    s.placed.push(story::Placed { form: dummy, kind: 0, place: inside, ..Default::default() });
    let mut door = |fid: u32, at: [f32; 3]| {
        let out = s.define(fid, Kind::Placed, s.placed.len());
        let d = s.define(fid + 1, Kind::Placed, s.placed.len() + 1);
        s.placed.push(story::Placed { form: out, kind: 4, flags: 256, place: outside, other: inside, link: d, at, ..Default::default() });
        s.placed.push(story::Placed { form: d, kind: 4, flags: 256, place: inside, other: outside, link: out, at, ..Default::default() });
        d
    };
    let hidden = door(0x000F_0002, [-70_123.0, 2_345.0, 8_000.0]);
    door(0x000F_0004, [-65_000.0, 5_000.0, 8_000.0]);
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    let files = Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap();
    let mut p = Playing::new(&files, &[], None);
    for _ in 0..30 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    p.flags(hidden, 1, 0);
    let press = |p: &mut Playing| {
        p.step(Some(&Input { held: SELECT, pressed: SELECT, ..Default::default() }), PICTURE).unwrap();
        p.step(Some(&Input::default()), PICTURE).unwrap();
    };
    press(&mut p);
    let (has, px, py, _, _, _) = p.map_hud();
    assert!(has && (px - -65_000.0).abs() < 1.0 && (py - 5_000.0).abs() < 1.0, "hidden link used: {has} {px} {py}");
}
