//! The story of the cold kiln, set in the workshop and its yard: where everybody and everything of `story::small` stands, and the
//! models of what can be used, taken or switched.

use crate::{clay, rats, yard};
use room::{Alpha, Image, Mesh, Room};
use roomtool::pottery::{self, cloud, grain, shade, Shop};
use story::small::{call, id, n, script, small, stage_is, Lines, Said};
use story::{Event, Item, Kind, Op, Package, Placed, Quest, Sight, SightPoint, Stage, Story, Thing, COVERS_HEAD, NO_BODY, NO_INSTANCE, PLACE_HAT, Wear};

/// More forms than the small story has; its lines are 100 to 109.
pub mod more {
    pub const DOOR: u32 = 90;
    pub const DOOR_BACK: u32 = 91;
    pub const GATE: u32 = 92;
    pub const STOOL: u32 = 93;
    pub const DOOR_KIND: u32 = 94;
    pub const GATE_KIND: u32 = 95;
    pub const STOOL_KIND: u32 = 96;
    pub const HER_STOOL: u32 = 97;
    pub const HER_STOOL_KIND: u32 = 98;
    pub const NOD: u32 = 120;
    pub const NODDING: u32 = 121;
    pub const WHEEL: u32 = 122;
    pub const CUP: u32 = 640;
    pub const TILE: u32 = 641;
    pub const TWIG_KIND: u32 = 642;
    /// A cap of thick felt that hangs by the door for whoever feeds the kiln: it is worn on the place of the hat.
    pub const CAP: u32 = 643;
    /// They are part of the rooms' pictures, and can be taken out of them.
    pub const CUPS: [u32; 3] = [650, 651, 652];
    pub const ROOF_TILES: [u32; 2] = [653, 654];
    pub const TWIG: u32 = 655;
    pub const CAP_THERE: u32 = 656;
}

/// The files of the game, but for what every disc has.
pub struct Tale {
    pub story: Story,
    /// The hall, then the yard: `Place::room` counts them.
    pub rooms: Vec<Room>,
    pub casts: Vec<Vec<u8>>,
    /// The player's bodies, `MEnn.DAT`: here there is nothing to choose.
    pub looks: Vec<Vec<u8>>,
}

const DOOR_PART: u16 = 0;
const EMBERS: u16 = 1;
const ASH: u16 = 2;
const GATE_PART: u16 = 1;
const COAL: u16 = 2;
/// Behind the parts that both rooms have.
const BENCH: u16 = 7;
const REEDS: u16 = 7;
const TILL: u16 = 8;
const LEDGER: u16 = 9;
/// Of something placed: it holds up whoever walks against it.
const SOLID: u16 = 32;
/// Quarter turns, as the story counts: clockwise from +y.
const QUARTER: f32 = std::f32::consts::FRAC_PI_2;

#[must_use]
pub fn make() -> Tale {
    let mut s = small().s;
    let form = |s: &Story, id: u32| s.known_form(id).expect("the small story has it");
    let (hall, back) = (form(&s, id::HALL), form(&s, id::YARD));
    for (i, p) in s.places.iter_mut().enumerate() {
        p.room = i as u16;
    }
    for (id, body) in [(id::POTTER_KIND, 1), (id::CAT_KIND, 2)] {
        let i = s.forms[form(&s, id) as usize].index as usize;
        s.persons[i].body = body;
    }
    let kind = |s: &mut Story, id: u32, name: &str, kind: u8| {
        let form = s.define(id, Kind::Thing, s.things.len());
        let name = s.text(name);
        s.things.push(Thing { form, name, kind, ..Default::default() });
        form
    };
    let door_kind = kind(&mut s, more::DOOR_KIND, "The door", 4);
    let gate_kind = kind(&mut s, more::GATE_KIND, "The gate of the coal shed", 4);
    let stool_kind = kind(&mut s, more::STOOL_KIND, "A stool", 8);
    let her_kind = kind(&mut s, more::HER_STOOL_KIND, "The potter's stool", 8);

    let mut stand = |id: u32, at: [f32; 3], yaw: f32, middle: [f32; 3], size: f32, model: u16| {
        let i = s.forms[form(&s, id) as usize].index as usize;
        let p = &mut s.placed[i];
        (p.at, p.turn[2], p.middle, p.size, p.model) = (at, yaw, middle, size, model);
    };
    stand(id::ME, [-350.0, -40.0, 0.0], QUARTER, [0.0; 3], 0.0, NO_BODY);
    stand(id::POTTER, [-60.0, -20.0, 0.0], -QUARTER, [0.0; 3], 0.0, NO_BODY);
    stand(id::CAT, [120.0, 180.0, 0.0], -QUARTER, [0.0; 3], 0.0, NO_BODY);
    stand(id::KILN, [238.0, 0.0, 0.0], 0.0, [236.0, 0.0, 60.0], 55.0, NO_BODY);
    stand(id::SMOKE, [250.0, 0.0, 0.0], 0.0, [0.0; 3], 0.0, EMBERS);
    stand(id::ASH, [250.0, 0.0, 0.0], 0.0, [0.0; 3], 0.0, ASH);
    stand(id::STEP, [40.0, -110.0, 0.0], 0.0, [0.0; 3], 0.0, NO_BODY);
    stand(id::COAL_HEAP, [-372.0, 262.0, 0.0], 0.4, [-372.0, 262.0, 10.0], 18.0, COAL);
    stand(id::BENCH, [-140.0, -268.0, 0.0], 0.0, [-140.0, -262.0, 50.0], 40.0, BENCH);
    stand(id::SHELF, [150.0, 280.0, 0.0], 0.0, [150.0, 266.0, 104.0], 36.0, NO_BODY);
    stand(id::REEDS, [-60.0, -345.0, 0.0], 0.0, [-60.0, -345.0, 50.0], 48.0, REEDS);
    stand(id::TILL, [-20.0, -270.0, 0.0], 0.0, [-20.0, -270.0, 14.0], 20.0, TILL);
    stand(id::LEDGER, [28.0, -276.0, 0.0], 0.0, [28.0, -276.0, 52.0], 20.0, LEDGER);
    let table = s.forms[form(&s, id::BENCH) as usize].index as usize;
    s.placed[table].flags |= SOLID;
    let step = s.forms[form(&s, id::STEP) as usize].index as usize;
    s.placed[step].half = [45.0, 45.0, 40.0];
    let hall_door = Placed { base: door_kind, place: hall, kind: 4, at: [-416.0, -40.0, 0.0], turn: [0.0, 0.0, QUARTER], half: [396.0, 0.0, 0.0], yaw: -QUARTER, other: back, model: DOOR_PART, shape: story::shape([38.0, 6.0, 72.0]), middle: [-414.0, -40.0, 72.0], size: 82.0, ..Default::default() };
    let yard_door = Placed { base: door_kind, place: back, kind: 4, at: [yard::HALF_X - 5.0, 0.0, 0.0], turn: [0.0, 0.0, -QUARTER], half: [-350.0, -40.0, 0.0], yaw: QUARTER, other: hall, model: DOOR_PART, shape: story::shape([38.0, 6.0, 72.0]), middle: [yard::HALF_X - 8.0, 0.0, 72.0], size: 82.0, ..Default::default() };
    let [gx, gy, _] = yard::GATE;
    let gate = Placed { base: gate_kind, place: back, kind: 4, at: [gx, gy + 4.0, 0.0], model: GATE_PART, shape: story::shape([32.0, 6.0, 62.0]), middle: [gx + yard::GATE_WIDE * 0.5, gy + 4.0, 64.0], size: 70.0, ..Default::default() };
    // The seat of the second wheel; one sits facing the wheel.
    let stool = |base: u16, x: f32, y: f32| Placed { base, place: hall, kind: 8, at: [x, y, 0.0], half: [x, y, 0.0], yaw: QUARTER, turn: [0.0, 0.0, QUARTER], model: NO_BODY, middle: [x, y, 32.0], size: 26.0, ..Default::default() };
    let (stool, hers) = (stool(stool_kind, -306.0, -90.0), stool(her_kind, -186.0, 60.0));
    for (id, p) in [(more::DOOR, hall_door), (more::DOOR_BACK, yard_door), (more::GATE, gate), (more::STOOL, stool), (more::HER_STOOL, hers)] {
        let form = s.define(id, Kind::Placed, s.placed.len());
        s.placed.push(Placed { form, instance: NO_INSTANCE, count: 1, ..p });
    }
    lie_about(&mut s, [hall, back]);
    // Who asks first or leaves can still take the work later.
    let [work, cold, greet, quest] = [id::WORK, id::COLD, id::GREET, id::QUEST].map(|i| form(&s, i));
    let line = |s: &Story, id: u32| s.forms[form(s, id) as usize].index;
    let (nobody_fed_it, well) = (line(&s, 105), line(&s, 102));
    let (first_link, choices) = s.links([work]);
    (s.lines[nobody_fed_it as usize].first_link, s.lines[nobody_fed_it as usize].choices) = (first_link, choices as u8);
    let condition = stage_is(&mut s, id::QUEST, Op::Lt, 10);
    let still = Lines { s: &mut s, quest }.add(109, greet, Said { says: &["Still cold. Will you light it for me?"], condition, choices: &[work, cold], ..Default::default() });
    let topic = s.forms[greet as usize].index as usize;
    let (from, count) = (s.topics[topic].first_line as usize, s.topics[topic].lines as usize);
    let mut order = s.order[from..from + count].to_vec();
    let at = order.iter().position(|&l| l == well).expect("she says it when nothing else fits");
    order.insert(at, still);
    (s.topics[topic].first_line, s.topics[topic].lines) = (s.order.len() as u16, order.len() as u16);
    s.order.extend(order);
    nod(&mut s);
    rats::add(&mut s);
    rats::add_the_sly_one(&mut s);
    rats::add_the_old_one(&mut s);
    rats::add_the_nest(&mut s);
    s.fits().expect("it is small");

    let file = |a: actor::file::Actor| a.write().expect("made to fit");
    let (helper, ansa, cat, rat) = (file(clay::person(&clay::HELPER)), file(clay::person(&clay::ANSA)), file(clay::cat()), file(clay::rat()));
    let casts = [(vec![door(), embers(), ash()], vec![bench(), till(), ledger()]), (vec![door(), gate_leaf(), coal()], vec![reeds()])].map(|(parts, last)| {
        let parts: Vec<_> = parts.into_iter().chain(rats::parts()).chain(last).collect();
        let models = room::model::write(&textures(), &parts);
        story::cast(&[(1, &ansa), (2, &cat), (rats::RAT, &rat)], Some(&models))
    });
    let cups: Vec<_> = more::CUPS.iter().zip(CUPS).map(|(&id, at)| (id, move |s: &mut Shop| s.turned(pottery::GLAZE, at, &pottery::jar(7.0, 11.0), 10))).collect();
    let tiles: Vec<_> = more::ROOF_TILES.iter().zip(ROOF_TILES).map(|(&id, [x, y, z])| (id, move |s: &mut Shop| s.block(yard::CLAY, [x - 11.0, y - 8.0, z], [x + 11.0, y + 8.0, z + 4.0], 40.0))).collect();
    let [x, y, z] = TWIG;
    // Of two pictures: leaves with holes, and what holds them together.
    let twig = |s: &mut Shop| {
        s.panel(yard::LEAF, [x - 16.0, y, z], [32.0, 0.0, 0.0], [0.0, 0.0, 26.0], 32.0);
        s.block(yard::CLAY, [x - 3.0, y - 3.0, z], [x + 3.0, y + 3.0, z + 5.0], 40.0);
    };
    let cups: Vec<pottery::Loose> = cups.iter().map(|(id, make)| (*id, make as &dyn Fn(&mut Shop))).collect();
    let outside: Vec<pottery::Loose> = tiles.iter().map(|(id, make)| (*id, make as &dyn Fn(&mut Shop))).chain([(more::TWIG, &twig as &dyn Fn(&mut Shop))]).collect();
    let cap = |s: &mut Shop| s.turned(LUMPS, CAP_AT, &CAP_SHAPE, 10);
    let cups: Vec<pottery::Loose> = cups.into_iter().chain([(more::CAP_THERE, &cap as &dyn Fn(&mut Shop))]).collect();
    let rooms = vec![pottery::furnished(9, &cups), yard::build(9, &outside)];
    // Nobody drew a map of where one can walk here: the engine's own walking makes it.
    let ways = |r: &Room| playcheck::squares(&playcheck::Aligned::new(&r.write())).map().bytes().expect("small rooms");
    let casts = casts.into_iter().zip(&rooms).map(|(c, r)| story::with_ways(c, &ways(r))).collect();
    Tale { story: s, rooms, casts, looks: vec![helper] }
}

/// Cups in the hall; roof tiles and a bunch of twigs in the yard.
const CUPS: [[f32; 3]; 3] = [[-124.0, -262.0, 44.0], [70.0, -240.0, 0.0], [92.0, -232.0, 0.0]];
const ROOF_TILES: [[f32; 3]; 2] = [[-40.0, -260.0, 0.0], [150.0, -30.0, 0.0]];
const TWIG: [f32; 3] = [60.0, 40.0, 0.0];

fn lie_about(s: &mut Story, [hall, back]: [u16; 2]) {
    for (id, name, value, weight) in [(more::CUP, "A cup", 3, 0.5), (more::TILE, "A roof tile", 1, 2.0), (more::TWIG_KIND, "Twigs", 0, 0.25)] {
        let form = s.define(id, Kind::Item, s.items.len());
        let name = s.text(name);
        s.items.push(Item { form, name, value, weight, instance: NO_INSTANCE, ..Default::default() });
    }
    let (form, name) = (s.define(more::CAP, Kind::Item, s.items.len()), s.text("A kiln cap"));
    s.items.push(Item { form, name, value: 4, weight: 0.3, kind: 2, slots: PLACE_HAT, armour: 3, instance: NO_INSTANCE, ..Default::default() });
    s.wears.push(Wear { item: form, health: 100, covers: COVERS_HEAD, costs: [1.0, 0.0], ..Default::default() });
    let cups = more::CUPS.iter().zip(CUPS).map(|(&id, at)| (id, more::CUP, hall, at, 5.5, 9.0));
    let tiles = more::ROOF_TILES.iter().zip(ROOF_TILES).map(|(&id, at)| (id, more::TILE, back, at, 2.0, 14.0));
    for (id, kind, place, at, up, size) in cups.chain(tiles).chain([(more::TWIG, more::TWIG_KIND, back, TWIG, 13.0, 20.0)]) {
        let (form, base) = (s.define(id, Kind::Placed, s.placed.len()), s.form(kind));
        s.placed.push(Placed { form, base, place, kind: 5, count: 1, at, middle: [at[0], at[1], at[2] + up], size, flags: story::LOOSE, instance: NO_BODY, model: NO_BODY, ..Default::default() });
    }
    let (form, base) = (s.define(more::CAP_THERE, Kind::Placed, s.placed.len()), s.form(more::CAP));
    s.placed.push(Placed { form, base, place: hall, kind: 5, count: 1, at: CAP_AT, middle: [CAP_AT[0], CAP_AT[1], CAP_AT[2] + 5.0], size: 16.0, flags: story::LOOSE, instance: NO_INSTANCE, model: NO_BODY, ..Default::default() });
}

/// The cap, on the floor inside the door of the hall.
const CAP_AT: [f32; 3] = [-388.0, 28.0, 0.0];
/// Its outline from the brim: radius and height.
const CAP_SHAPE: [(f32, f32); 6] = [(12.0, 0.0), (12.0, 1.5), (10.5, 3.0), (9.0, 8.0), (5.0, 11.0), (0.0, 12.0)];

/// The player has nodded off over the wheel, and lifts their head: it looks down and leans to the right, then ahead and a little aside.
fn nod(s: &mut Story) {
    const POINTS: u16 = 40;
    let nod = s.define(more::NOD, Kind::Package, s.packages.len());
    s.packages.push(Package { form: nod, kind: 12, hour: 255, ..Default::default() });
    s.sights.push(Sight { package: nod, points: POINTS, rate: 15, again: 0, first: s.sight_points.len() as u32 });
    for i in 0..POINTS {
        let t = f32::from(i) / f32::from(POINTS - 1);
        let bowed = 1.0 - t * t * (3.0 - 2.0 * t);
        let ((sd, cd), (sl, cl), (sa, ca)) = ((-0.55 * bowed - 0.03).sin_cos(), (0.15 * bowed).sin_cos(), (-0.1 * t).sin_cos());
        let [x, y, z, w] = [sd * cl, cd * sl, sd * sl, cd * cl];
        let turn = [ca * x - sa * y, ca * y + sa * x, ca * z + sa * w, ca * w - sa * z].map(|v| (v * 32767.0) as i16);
        s.sight_points.push(SightPoint { at: [0.0, 14.0 * bowed, 114.0 - 50.0 * bowed].map(|v| (v * 16.0) as i16), zero: 0, turn });
    }
    // The game begins with this: at the wheel, not where the file has the player.
    let (me, quest, hall) = (s.form(id::ME), s.form(more::NODDING), s.form(id::HALL));
    let wheel = s.define(more::WHEEL, Kind::Placed, s.placed.len());
    s.placed.push(Placed { form: wheel, place: hall, kind: 2, at: AT_THE_WHEEL, turn: [0.0, 0.0, QUARTER], instance: NO_INSTANCE, model: NO_BODY, ..Default::default() });
    let begins = s.place(&call(call(n(), Some(me), "MoveTo", &[i32::from(wheel)]), Some(me), "AddScriptPackage", &[i32::from(nod)]));
    // The movement is seen to its end although the package goes at once.
    let goes = s.place(&call(call(n(), Some(me), "RemoveScriptPackage", &[]), None, "StopQuest", &[i32::from(quest)]));
    let script = script(s, 1, 0, &[(Event::GameMode, 0, goes)]);
    let instance = s.instance(script, quest);
    let index = s.define(more::NODDING, Kind::Quest, s.quests.len());
    s.quests.push(Quest { form: index, instance, first_stage: s.stages.len() as u16, stages: 1, delay: 0.01, ..Default::default() });
    s.stages.push(Stage { number: 0, result: begins, quest: s.quests.len() as u16 - 1, ..Default::default() });
    s.known.start_quest = quest;
}
/// Where the player nods off.
pub const AT_THE_WHEEL: [f32; 3] = [-330.0, -58.0, 0.0];

pub(crate) const BOARDS: usize = 0;
pub(crate) const IRON: usize = 1;
const FIRE: usize = 2;
pub(crate) const LUMPS: usize = 3;

pub(crate) fn shop() -> Shop {
    Shop { meshes: (0..4).map(|texture| Mesh { texture, ..Default::default() }).collect(), detail: 8 }
}
pub(crate) fn done(mut s: Shop, glows: bool) -> Vec<Mesh> {
    for p in s.meshes.iter_mut().flat_map(|m| &mut m.points) {
        p.color = if glows { [1.1; 3] } else { [0.76 + 0.24 * p.normal[2] + 0.08 * p.normal[0]; 3] };
    }
    s.meshes.retain(|m| !m.triangles.is_empty());
    s.meshes.iter().map(Mesh::weld).collect()
}
/// Boards with two bands of iron, `wide` from 0 along x.
fn leaf(s: &mut Shop, from: f32, wide: f32, high: f32) {
    let boards = (wide / 16.0).round();
    for i in 0..boards as u32 {
        let x = from + i as f32 * wide / boards;
        s.block(BOARDS, [x + 0.5, -2.5, 2.0], [x + wide / boards - 0.5, 2.5, high - (i % 2) as f32], 40.0);
    }
    for z in [high * 0.2, high * 0.78] {
        s.block(IRON, [from + 1.0, -3.6, z], [from + wide - 1.0, 3.6, z + 6.0], 30.0);
    }
    s.block(IRON, [from + wide - 12.0, -6.0, high * 0.47], [from + wide - 8.0, 6.0, high * 0.47 + 9.0], 30.0);
}
/// The door of the workshop; its middle is at the origin.
fn door() -> Vec<Mesh> {
    let mut s = shop();
    leaf(&mut s, -38.0, 76.0, 146.0);
    done(s, false)
}
/// The gate; it hangs at the origin.
fn gate_leaf() -> Vec<Mesh> {
    let mut s = shop();
    leaf(&mut s, 0.0, yard::GATE_WIDE, 126.0);
    done(s, false)
}
/// What is seen in the mouth of the kiln while it burns, facing -x.
fn embers() -> Vec<Mesh> {
    let mut s = shop();
    s.panel(FIRE, [-3.0, 26.0, 2.0], [0.0, -52.0, 0.0], [0.0, 0.0, 80.0], 80.0);
    done(s, true)
}
/// And while it is cold.
fn ash() -> Vec<Mesh> {
    let mut s = shop();
    s.turned(LUMPS, [-10.0, 0.0, 0.0], &[(20.0, 0.0), (15.0, 5.0), (0.0, 8.0)], 9);
    done(s, false)
}
fn coal() -> Vec<Mesh> {
    let mut s = shop();
    for (i, [x, y, r]) in [[0.0, 0.0, 9.0], [12.0, 5.0, 7.0], [3.0, 12.0, 6.5]].into_iter().enumerate() {
        s.turned(LUMPS, [x, y, 0.0], &[(r * 0.5, 0.0), (r, r * 0.4), (r * 0.8, r), (0.0, r * (1.2 + 0.1 * i as f32))], 6);
    }
    done(s, false)
}

/// A table with a mortar and two bowls.
fn bench() -> Vec<Mesh> {
    let mut s = shop();
    s.block(BOARDS, [-56.0, -20.0, 38.0], [56.0, 20.0, 44.0], 40.0);
    for x in [-50.0, 42.0] {
        s.block(BOARDS, [x, -16.0, 0.0], [x + 8.0, 16.0, 38.0], 40.0);
    }
    for (x, r) in [(-32.0, 11.0), (0.0, 14.0), (34.0, 9.0)] {
        s.turned(IRON, [x, 0.0, 44.0], &[(r * 0.5, 0.0), (r, r * 0.8), (r * 0.8, r * 0.8), (0.0, r * 0.3)], 9);
    }
    done(s, false)
}
/// A box with a lid and a lock in front.
fn till() -> Vec<Mesh> {
    let mut s = shop();
    s.block(BOARDS, [-18.0, -11.0, 0.0], [18.0, 11.0, 18.0], 40.0);
    s.block(BOARDS, [-19.0, -12.0, 18.5], [19.0, 12.0, 24.0], 40.0);
    s.block(IRON, [-4.0, 11.0, 9.0], [4.0, 13.0, 18.0], 20.0);
    done(s, false)
}
/// A desk that is only a post, and the open book on it.
fn ledger() -> Vec<Mesh> {
    let mut s = shop();
    s.block(BOARDS, [-3.0, -3.0, 0.0], [3.0, 3.0, 46.0], 40.0);
    s.block(BOARDS, [-15.0, -10.0, 46.0], [15.0, 10.0, 49.0], 40.0);
    s.block(LUMPS, [-12.0, -7.0, 49.0], [12.0, 7.0, 52.0], 30.0);
    done(s, false)
}
/// A tuft of stalks.
fn reeds() -> Vec<Mesh> {
    let mut s = shop();
    for i in 0..14 {
        let (a, r) = (i as f32 * 2.4, 4.0 + i as f32 * 1.5);
        let (x, y, high) = (a.cos() * r, a.sin() * r, 70.0 + grain(i, 3, 97) * 34.0);
        s.block(BOARDS, [x - 0.7, y - 0.7, 0.0], [x + 0.7, y + 0.7, high], 40.0);
        s.block(IRON, [x - 1.8, y - 1.8, high - 16.0], [x + 1.8, y + 1.8, high], 20.0);
    }
    done(s, false)
}

fn textures() -> Vec<room::Indexed> {
    [
        Image::from_fn(64, 64, |x, y| shade([128.0, 88.0, 56.0], 0.68 + 0.42 * cloud(x * 8 % 64, y, 8, 64, 91) + 0.1 * grain(x, y, 92))),
        Image::from_fn(32, 32, |x, y| shade([92.0, 88.0, 90.0], if x % 16 < 3 && y % 16 < 3 { 1.5 } else { 0.8 + 0.3 * cloud(x, y, 8, 32, 93) })),
        Image::from_fn(64, 64, |x, y| {
            let (u, v) = ((x as f32 - 31.5) / 32.0, 1.0 - y as f32 / 64.0);
            let heat = (1.25 - u * u * 0.6 - v * 0.95 - 0.5 * cloud(x, y, 8, 64, 94) * v).clamp(0.0, 1.2);
            [(70.0 + 250.0 * heat).min(255.0) as u8, (12.0 + 190.0 * heat * heat).min(255.0) as u8, (8.0 + 70.0 * heat.powi(4)) as u8, 255]
        }),
        Image::from_fn(32, 32, |x, y| shade([70.0, 66.0, 72.0], 0.5 + 0.9 * grain(x / 5, y / 4, 95) + 0.1 * grain(x, y, 96))),
    ]
    .iter()
    .map(|t| t.index(Alpha::Opaque))
    .collect()
}

/// The whole story from the first step to the burning kiln, the yard without rats, a green glaze, a small trade, a rat that is crept up on, one whose blows are taken without and behind a guard, two that a pot with a wick is thrown at, and the kiln cap that is
/// taken by the door of the hall and put on from the page of belongings, as errands for `runtime/play/bot.h`: what, whose number, a number.
/// So many of them until the yard is without rats; the rest is the glaze.
pub const HUNTED: usize = 24;
/// So many errands, and the player goes out to the rats, who are awake.
pub const OUT: usize = 19;
pub const ERRANDS: &[(u32, u32, i32)] = &[
    (USE, id::POTTER, 0),
    (ANSWER, id::COLD, 0),
    (ANSWER, id::WORK, 0),
    (STAGE, id::QUEST, 10),
    (GO, id::STEP, 0),
    (TAKE, id::SHELF, 0),
    (USE, id::POTTER, 0),
    (ANSWER, id::PRICE, 0),
    (SELL, id::SLIP, 2),
    (BUY, id::TILE, 1),
    (USE, id::KILN, 0),
    (USE, more::STOOL, 0),
    (WAIT, 0, 10),
    (USE, id::COAL_HEAP, 0),
    (USE, id::KILN, 0),
    (STAGE, id::QUEST, 30),
    (USE, id::POTTER, 0),
    (WAIT, 0, 40),
    (USE, more::DOOR, 0),
    (HIT, rats::more::JAR, 0),
    (KILL, rats::more::RATS[0], 0),
    (KILL, rats::more::RATS[1], 0),
    (KILL, rats::more::RATS[2], 0),
    (STAGE, rats::more::HUNT, 20),
    (USE, id::REEDS, 0),
    (USE, id::BENCH, 0),
    (ANSWER, id::MIX, 0),
    (WAIT, 0, 20),
    (USE, more::CUPS[1], 0),
    (PICK, id::TILL, 0),
    (TAKE, id::TILL, 0),
    (SNEAK, 0, 1),
    (STAGE, rats::more::QUIET, 10),
    (USE, more::DOOR, 0),
    (HIT, rats::more::SLY, 1),
    (STAGE, rats::more::QUIET, 20),
    (KILL, rats::more::SLY, 0),
    (SNEAK, 0, 0),
    (BEAR, rats::more::OLD, 3),
    (BEAR, rats::more::OLD, -3),
    (KILL, rats::more::OLD, 1),
    (THROW, rats::more::NEST[0], 0),
    (KILL, rats::more::NEST[0], 0),
    (KILL, rats::more::NEST[1], 0),
    (USE, more::DOOR_BACK, 0),
    (USE, more::CAP_THERE, 0),
    (WEAR, more::CAP, 0),
];
const GO: u32 = 0;
const USE: u32 = 1;
const ANSWER: u32 = 2;
const STAGE: u32 = 3;
const WAIT: u32 = 4;
const HIT: u32 = 7;
const KILL: u32 = 8;
const TAKE: u32 = 11;
const BUY: u32 = 12;
const SELL: u32 = 13;
const PICK: u32 = 14;
const SNEAK: u32 = 15;
const BEAR: u32 = 16;
const THROW: u32 = 17;
const WEAR: u32 = 22;
