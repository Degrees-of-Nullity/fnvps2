//! The way to what is to be done next: laws 9.23 and 9.24.

use kilnlight::tale::{self, more, Tale};
use playcheck::playing::{Files, Input, Playing};
use playcheck::signs::{everywhere, right, Ways, BESIDES, NEXT};
use story::small::{call, id, n, person, script};
use story::{Event, Goal, Kind, Op, Placed, Quest, Story, Target, NO_BODY, NO_INSTANCE};

const PICTURE: f32 = 1.0 / 30.0;

struct Random(u32);
impl Random {
    fn below(&mut self, n: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 % n
    }
    fn at(&mut self, wide: u32) -> [f32; 3] {
        [wide, wide, 400].map(|w| self.below(w) as f32 - w as f32 * 0.5)
    }
}

fn files(t: Tale) -> Files {
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    Files::new(&t.story.bytes(), &rooms, &t.casts.into_iter().map(Some).collect::<Vec<_>>(), &t.looks).unwrap()
}

/// More rooms than the workshop and its yard, doors between them, and a quest whose goals are everywhere. The rooms' numbers; its number.
const ROOMS: u32 = 7;
const TOWN: u32 = 900;
fn town(r: &mut Random) -> (Story, Vec<Tale>) {
    let mut t = tale::make();
    let s = &mut t.story;
    let mut places = vec![s.form(id::HALL), s.form(id::YARD)];
    for i in 2..12 {
        let form = s.define(910 + i, Kind::Place, s.places.len());
        // Some are squares of one land, and some are not on the disc.
        let room = if i == 11 { story::NO_ROOM } else { r.below(ROOMS) as u16 };
        s.places.push(story::Place { form, room, ..Default::default() });
        places.push(form);
    }
    for i in 0..r.below(70) {
        let form = s.define(1000 + i, Kind::Placed, s.placed.len());
        let (place, other) = (places[r.below(12) as usize], places[r.below(12) as usize]);
        let (at, half) = (r.at(16000), r.at(16000));
        // Switched off: 1. Locked: 8, and 255 opens only with a key.
        let flags = [0, 0, 0, 0, 1, 8, 8][r.below(7) as usize];
        s.placed.push(Placed { form, place, other, at, half, middle: [at[0] + 30.0, at[1], at[2] + 60.0], size: 90.0, flags, lock: 255, kind: 4, instance: NO_INSTANCE, model: NO_BODY, ..Default::default() });
    }
    let kind = person(s, 901, "Somebody");
    s.persons.push(kind);
    let somebody = s.form(901);
    let first_goal = s.goals.len() as u16;
    for g in 0..5 {
        let (first_target, targets) = (s.targets.len() as u16, r.below(4) as u16);
        for k in 0..targets {
            let form = s.define(1200 + g * 8 + u32::from(k), Kind::Placed, s.placed.len());
            let who = r.below(2) == 0;
            let (place, at) = (places[r.below(12) as usize], r.at(16000));
            s.placed.push(Placed { form, place, at, base: if who { somebody } else { 0 }, kind: if who { 1 } else { 2 }, count: 1, flags: u16::from(r.below(6) == 0), instance: NO_INSTANCE, model: NO_BODY, ..Default::default() });
            s.targets.push(Target { placed: form, ..Default::default() });
        }
        s.goals.push(Goal { number: g as u16 * 10, text: 0, first_target, targets });
    }
    let form = s.define(TOWN, Kind::Quest, s.quests.len());
    let name = s.text("Everywhere");
    s.quests.push(Quest { form, name, instance: NO_INSTANCE, first_goal, goals: 5, delay: 1.0, ..Default::default() });
    (std::mem::take(&mut t.story), vec![t])
}

/// 9.23: in towns made by chance the first door is the one that the slow way finds, and so is every mark.
#[test]
fn the_mark_leads_to_the_first_door_of_the_way() {
    let mut n = [0; 4];
    for seed in 1..=60 {
        let mut r = Random(seed * 7919);
        let (story, mut rest) = town(&mut r);
        let quest = story.known_form(TOWN).unwrap();
        let mut t = rest.pop().unwrap();
        t.story = story;
        let files = files(t);
        let mut p = Playing::new(&files, &[], None);
        let ways = Ways::of(&p);
        for _ in 0..200 {
            let (room, from, to_room, to) = (r.below(ROOMS) as i32, r.at(16000), r.below(ROOMS) as i32, r.at(16000));
            let (door, way) = p.first_door(room, from, to_room, to);
            let (best, far) = ways.best(room, from, to_room, to);
            assert_eq!((door == 0, way >= 1e30), (best.is_empty(), far.is_infinite()), "seed {seed}, {room} to {to_room}: {door} {way}, right would be {best:?} {far}");
            assert!(door == 0 || best.iter().any(|d| d.form == door), "seed {seed}: {door} {way}, right would be {best:?} {far}");
            assert!(far.is_infinite() || (f64::from(way) - far).abs() <= far * 1e-5 + 0.1, "seed {seed}: {way} is {far}");
            n[0] += usize::from(door != 0);
            n[1] += usize::from(far > 2e5 && far.is_finite());
            n[2] += usize::from(far.is_infinite());
        }
        let spots: Vec<_> = (0..12).map(|_| (r.below(ROOMS) as i32, r.at(16000))).collect();
        n[3] += everywhere(&mut p, &[quest], &spots).unwrap_or_else(|e| panic!("seed {seed}: {e}"))[0];
    }
    println!("{} ways through doors, {} through more than one, {} without a way; {} marks", n[0], n[1], n[2], n[3]);
    assert!(n[0] > 2000 && n[1] > 500 && n[2] > 500 && n[3] > 1000, "{n:?}");
}

/// 9.23: a door that is destroyed or taken away afterwards is no way any more, and one that is unlocked is one again.
#[test]
fn a_way_that_is_shut_is_none() {
    let mut t = tale::make();
    let s = &mut t.story;
    // A second door from the yard into the hall, nearer to where the player stands, but locked.
    let back = s.define(1000, Kind::Placed, s.placed.len());
    let (place, other) = (s.form(id::YARD), s.form(id::HALL));
    s.placed.push(Placed { form: back, place, other, at: [0.0, 0.0, 0.0], half: [0.0; 3], flags: 8, lock: 255, kind: 4, instance: NO_INSTANCE, model: NO_BODY, ..Default::default() });
    let usual = i32::from(s.form(more::DOOR_BACK));
    let files = files(t);
    let mut p = Playing::new(&files, &[], None);
    let to_kiln = |p: &Playing| p.first_door(1, [10.0, 0.0, 0.0], 0, [238.0, 0.0, 0.0]).0;
    assert_eq!(to_kiln(&p), usual, "a lock is gone round");
    p.flags(back, 0, 8);
    assert_eq!(to_kiln(&p), i32::from(back), "the nearer one");
    p.flags(back, 32, 0);
    assert_eq!(to_kiln(&p), usual, "it is destroyed");
    p.flags(back, 1, 32);
    assert_eq!(to_kiln(&p), usual, "it is not there");
    p.flags(back, 8, 1);
    p.flags(usual as u16, 8, 0);
    assert_ne!(to_kiln(&p), 0, "both are locked: the way is still the way");
    p.flags(usual as u16, 1, 0);
    p.flags(back, 1, 0);
    assert_eq!(to_kiln(&p), 0, "no door at all");
    let quest = p.followed_after(id::QUEST, &files);
    assert!(p.marks(Some((1, [10.0, 0.0, 0.0]))).is_empty(), "rather none than a wrong one, {quest}");
}

trait Follows {
    fn followed_after(&mut self, id: u32, files: &Files) -> i32;
}
impl Follows for Playing<'_> {
    /// The quest with this number has its first goal and is followed.
    fn followed_after(&mut self, id: u32, _: &Files) -> i32 {
        let quest = (1..2000).find(|&f| self.id(f) == id).unwrap();
        assert!(self.only_goal(quest as u16, 0));
        quest
    }
}

/// 9.24: only what is followed is marked, one mark counts more than the others, and the last thing to do is the one that must be done.
#[test]
fn one_task_is_marked_and_one_mark_counts() {
    let mut t = tale::make();
    let s = &mut t.story;
    let [potter, kiln, heap, shelf] = [id::POTTER, id::KILN, id::COAL_HEAP, id::SHELF].map(|i| s.form(i));
    let first = s.targets.len() as u16;
    s.targets.extend([potter, heap, kiln, shelf].map(|placed| Target { placed, ..Default::default() }));
    let first_goal = s.goals.len() as u16;
    s.goals.extend([(1, 0, 1), (2, 1, 1), (3, 2, 2)].map(|(number, from, targets)| Goal { number, text: 0, first_target: first + from, targets }));
    let other = s.define(TOWN, Kind::Quest, s.quests.len());
    let name = s.text("Something else");
    s.quests.push(Quest { form: other, name, instance: NO_INSTANCE, first_goal, goals: 3, delay: 1.0, ..Default::default() });
    let work = s.form(id::QUEST);
    let files = files(t);
    let mut p = Playing::new(&files, &[], None);
    for _ in 0..20 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    p.follow(0);
    assert_eq!((p.followed(), p.marks(None).len()), (0, 0), "nothing is to be done yet");
    assert!(p.only_goal(work, 0) && p.also_goal(other, 2));
    let spot = Some((0, [100.0, 0.0, 0.0]));
    p.goal_state(other, 0, 1);
    p.follow(other);
    assert_eq!(p.followed(), other);
    let marks = p.marks(spot);
    let kinds: Vec<_> = marks.iter().map(|m| m.1).collect();
    assert_eq!(kinds.iter().filter(|&&k| k == NEXT).count(), 1, "{marks:?}");
    assert_eq!(kinds.iter().filter(|&&k| k == BESIDES).count(), 2, "{marks:?}");
    let yaw = marks.iter().find(|m| m.1 == NEXT).unwrap().0;
    assert!(yaw.abs() < 0.2, "the kiln is nearer than the shelf, and must be done after what the potter wants: {marks:?}");
    p.follow(work);
    assert_eq!(p.marks(spot).len(), 1, "the kiln, once");
    // What is followed is done: the other one.
    p.goal_state(work, 0, 3);
    assert_eq!(p.followed(), other);
    [0, 2].iter().for_each(|&i| p.goal_state(other, i, 3));
    assert_eq!((p.followed(), p.marks(spot).len()), (0, 0));
    // From the yard there is one door for all of it, and one mark.
    p.goal_state(other, 2, 1);
    let ways = Ways::of(&p);
    assert_eq!(p.marks(Some((1, [0.0; 3]))).len(), 1);
    assert!(p.only_goal(other, 2));
    assert_eq!(right(&mut p, &ways, other, 2, 1, [0.0; 3]), Ok(1));
}

/// 9.28: a new task does not take the place of the one that is followed, not even while that one has nothing to do for a moment.
#[test]
fn what_is_followed_stays_followed() {
    let mut t = tale::make();
    let s = &mut t.story;
    let kiln = s.form(id::KILN);
    let first_goal = s.goals.len() as u16;
    let first_target = s.targets.len() as u16;
    s.targets.push(Target { placed: kiln, ..Default::default() });
    s.goals.extend([1, 2].map(|number| Goal { number, text: 0, first_target, targets: 1 }));
    let other = s.define(TOWN, Kind::Quest, s.quests.len());
    let name = s.text("Something else");
    s.quests.push(Quest { form: other, name, instance: NO_INSTANCE, first_goal, goals: 2, delay: 1.0, ..Default::default() });
    let work = s.form(id::QUEST);
    let files = files(t);
    let mut p = Playing::new(&files, &[], None);
    let mut show = |goals: &[(u16, i32, i32)]| {
        goals.iter().for_each(|g| p.show_goal(g.0, g.1, g.2));
        p.step(Some(&Input::default()), PICTURE).unwrap();
        p.followed()
    };
    assert_eq!(show(&[(other, 1, 1), (work, 10, 1)]), other, "the first of two in one moment");
    assert_eq!(show(&[(other, 1, 2)]), work, "nothing to do in the first one for now");
    assert_eq!(show(&[(work, 20, 1)]), work);
    assert_eq!(show(&[(other, 2, 1)]), other, "again");
    p.quest_over(other);
    assert_eq!(p.followed(), work);
}

/// 9.42: a quest stopped by StopQuest (flags = 0, neither completed nor failed) while a goal stays displayed remains followed and marked,
/// even when another quest runs alongside it; once completed or with no displayed undone goals, the running quest takes over.
#[test]
fn a_stopped_open_quest_stays_followed() {
    let mut t = tale::make();
    let s = &mut t.story;
    let [kiln, shelf] = [id::KILN, id::SHELF].map(|i| s.form(i));
    let first_target = s.targets.len() as u16;
    s.targets.push(Target { placed: shelf, ..Default::default() });
    let first_goal = s.goals.len() as u16;
    s.goals.push(Goal { number: 1, text: 0, first_target, targets: 1 });
    let other = s.define(TOWN, Kind::Quest, s.quests.len());
    let name = s.text("Other");
    s.quests.push(Quest { form: other, name, instance: NO_INSTANCE, first_goal, goals: 1, delay: 1.0, ..Default::default() });
    let work = s.form(id::QUEST);
    let files = files(t);
    let mut p = Playing::new(&files, &[], None);
    let spot = Some((0, [100.0, 0.0, 0.0]));
    assert!(p.only_goal(work, 0) && p.also_goal(other, 0));
    p.stop_quest(work);
    assert_eq!(p.followed(), work, "stopped with an open goal, still active");
    let marks = p.marks(spot);
    assert_eq!(marks.len(), 1, "{marks:?}");
    let kiln_yaw = (p.place(kiln)[1] - 0.0f32).atan2(p.place(kiln)[0] - 100.0f32);
    let shelf_yaw = (p.place(shelf)[1] - 0.0f32).atan2(p.place(shelf)[0] - 100.0f32);
    assert!((marks[0].0 - kiln_yaw).abs() < 0.01 && (marks[0].0 - shelf_yaw).abs() > 0.1, "marks {marks:?}, kiln {kiln_yaw}, shelf {shelf_yaw}");
    p.follow_if_none(other);
    assert_eq!(p.followed(), work, "another quest starting does not replace a stopped open quest");
    // Switching away and back in the book still keeps following the stopped open quest.
    p.follow(other);
    assert_eq!(p.followed(), other);
    p.follow(work);
    assert_eq!(p.followed(), work);
    // Done goal or completed quest yields to the running quest; a stopped quest with no open goals gives up active_quest so re-showing a goal later does not steal focus.
    p.goal_state(work, 0, 3);
    assert_eq!(p.followed(), other);
    p.follow_if_none(other);
    p.goal_state(work, 0, 1);
    assert_eq!(p.followed(), other, "stopped quest with no open goals yielded active_quest");
    p.follow(work);
    p.quest_over(work);
    assert_eq!(p.followed(), other);
}

/// 9.43: a targetless goal (targets = 0) whose placed objects carry an ON_HIT script calling SetObjectiveCompleted(quest, number, 1)
/// marks every enabled un-hit object, dropping each mark once hit (its tested own variable becomes non-zero) or hidden.
#[test]
fn targetless_on_hit_goal_marks_remaining_targets() {
    let mut t = tale::make();
    let s = &mut t.story;
    let yard = s.form(id::YARD);
    let first_goal = s.goals.len() as u16;
    s.goals.push(Goal { number: 10, text: 0, first_target: s.targets.len() as u16, targets: 0 });
    let quest = s.define(TOWN, Kind::Quest, s.quests.len());
    let name = s.text("Targets");
    s.quests.push(Quest { form: quest, name, instance: NO_INSTANCE, first_goal, goals: 1, delay: 1.0, ..Default::default() });
    let mut hit = n().with(Op::GetOwn, 0).int(0).with(Op::Eq, 0);
    let skip = hit.jump(Op::JumpIfNot);
    hit = hit.int(1).with(Op::SetOwn, 0);
    hit.append(&call(n(), None, "SetObjectiveCompleted", &[i32::from(quest), 10, 1]));
    hit.land(skip);
    let code = s.place(&hit);
    let sc = script(s, 0, 1, &[(Event::OnHitWith, 0, code)]);
    let mut bottles = vec![];
    for (i, at) in [[200.0f32, 0.0, 0.0], [200.0, 120.0, 0.0], [200.0, -120.0, 0.0]].into_iter().enumerate() {
        let form = s.define(1300 + i as u32, Kind::Placed, s.placed.len());
        let inst = s.instance(sc, form);
        s.placed.push(Placed { form, place: yard, at, kind: 0, instance: inst, model: NO_BODY, ..Default::default() });
        bottles.push(form);
    }
    let files = files(t);
    let mut p = Playing::new(&files, &[], None);
    assert!(p.only_goal(quest, 0));
    let marks = p.marks(Some((1, [0.0, 0.0, 0.0])));
    assert_eq!(marks.len(), 3, "all three un-hit objects should be marked: {marks:?}");
    assert_eq!(marks.iter().filter(|m| m.1 == NEXT).count(), 1, "{marks:?}");
    // Mark first bottle hit (own var 0 = 1): only two remain.
    p.set_own(bottles[0], 0, 1.0);
    let marks = p.marks(Some((1, [0.0, 0.0, 0.0])));
    assert_eq!(marks.len(), 2, "hit object should lose its mark: {marks:?}");
    // Hide second bottle (PLACED_OFF = 1): only one remains.
    p.flags(bottles[1], 1, 0);
    let marks = p.marks(Some((1, [0.0, 0.0, 0.0])));
    assert_eq!(marks.len(), 1, "disabled object should lose its mark: {marks:?}");
    assert_eq!(marks[0].1, NEXT, "{marks:?}");
}

/// Helper for law 9.42: the tale with two more quests behind its own: (its own, earlier, later).
fn three_quests() -> (Files, [story::Form; 3]) {
    let mut t = tale::make();
    let s = &mut t.story;
    let shelf = s.form(id::SHELF);
    let mut more = vec![s.form(id::QUEST)];
    for i in 0..2 {
        let first_target = s.targets.len() as u16;
        s.targets.push(Target { placed: shelf, ..Default::default() });
        let first_goal = s.goals.len() as u16;
        s.goals.push(Goal { number: 1, text: 0, first_target, targets: 1 });
        let q = s.define(900 + i, Kind::Quest, s.quests.len());
        let name = s.text("Other");
        s.quests.push(Quest { form: q, name, instance: NO_INSTANCE, first_goal, goals: 1, delay: 1.0, ..Default::default() });
        more.push(q);
    }
    (files(t), [more[0], more[1], more[2]])
}

/// 9.42: what is followed was stopped and has nothing left to do; a new task begins: it is the new one that is followed.
#[test]
fn a_new_task_takes_over_from_a_stopped_one_with_nothing_left() {
    let (f, [work, early, late]) = three_quests();
    let mut p = Playing::new(&f, &[], None);
    assert!(p.only_goal(work, 0));
    p.goal_state(work, 0, 3);
    p.stop_quest(work);
    assert!(p.also_goal(early, 0) && p.also_goal(late, 0));
    p.follow_if_none(late); // as a script that shows its goal
    assert_eq!(p.followed(), late, "own {work}, early {early}, late {late}");
}

/// 9.42: what is followed is over: one that runs goes before one that was stopped long ago with a goal left.
#[test]
fn one_that_runs_goes_before_one_that_was_stopped() {
    let (f, [work, early, late]) = three_quests();
    let mut p = Playing::new(&f, &[], None);
    assert!(p.only_goal(work, 0) && p.also_goal(early, 0) && p.also_goal(late, 0));
    p.stop_quest(early);
    p.quest_over(work);
    assert_eq!(p.followed(), late, "own {work}, early (stopped) {early}, late (runs) {late}");
}
