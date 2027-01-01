//! What a script is told, or does, by several things at once: each of them alone changes the answer.

use crate::world::*;
use story::small::{id::*, n, small};
use story::{Event, Op};
use storycheck::{Now, Play};

/// What the one block of the clock's script leaves in its variable, and how many faults there were.
fn counted(code: &[(Op, i32)]) -> (f32, u32) {
    let mut g = small();
    let code = g.s.place(&code.iter().fold(n(), |p, (op, a)| p.with(*op, *a)).with(Op::SetOwn, 0));
    let i = g.s.instances.iter().position(|i| i.owner == g.f(CLOCK)).unwrap();
    let block = g.s.scripts[g.s.instances[i].script as usize].first_block as usize;
    g.s.blocks[block].code = code;
    let bytes = g.s.bytes();
    let mut p = Play::new(&bytes).unwrap();
    p.enter(g.f(HALL));
    p.set_variable(g.var(CLOCK, 0), -77.0);
    p.start_quest(g.f(CLOCK));
    for _ in 0..60 { p.tick(0.1) }
    (p.variable(g.var(CLOCK, 0)), p.faults())
}

#[test]
fn every_operation_answers_as_in_the_game() {
    let two = |a: i32, b: i32, op: Op| counted(&[(Op::Int, a), (Op::Int, b), (op, 0)]);
    #[rustfmt::skip]
    let rows = [
        (Op::Add, [(2, 3, 5.0), (-2, 2, 0.0)]), (Op::Sub, [(2, 3, -1.0), (3, 2, 1.0)]), (Op::Mul, [(2, -3, -6.0), (0, 5, 0.0)]),
        // By nothing: as it was.
        (Op::Div, [(3, 2, 1.5), (3, 0, 3.0)]), (Op::Mod, [(7, 4, 3.0), (7, 0, 7.0)]), (Op::Mod, [(-7, 4, -3.0), (7, -1, 0.0)]),
        (Op::Eq, [(2, 2, 1.0), (2, 3, 0.0)]), (Op::Ne, [(2, 2, 0.0), (2, 3, 1.0)]),
        (Op::Lt, [(2, 3, 1.0), (3, 3, 0.0)]), (Op::Le, [(3, 3, 1.0), (4, 3, 0.0)]), (Op::Gt, [(3, 3, 0.0), (4, 3, 1.0)]), (Op::Ge, [(3, 3, 1.0), (2, 3, 0.0)]),
        (Op::And, [(2, -1, 1.0), (2, 0, 0.0)]), (Op::And, [(0, 2, 0.0), (0, 0, 0.0)]), (Op::Or, [(2, 0, 1.0), (0, -1, 1.0)]), (Op::Or, [(0, 0, 0.0), (2, 2, 1.0)]),
    ];
    for (op, both) in rows {
        for (a, b, wanted) in both { assert_eq!(two(a, b, op), (wanted, 0), "{op:?} of {a} and {b}") }
    }
    for (a, not) in [(0, 1.0), (3, 0.0)] { assert_eq!(counted(&[(Op::Int, a), (Op::Not, 0)]), (not, 0)) }
    assert_eq!(counted(&[(Op::Int, 4), (Op::Neg, 0)]), (-4.0, 0));
    assert_eq!(counted(&[(Op::Int, -7), (Op::Int, 2), (Op::Div, 0), (Op::Whole, 0)]), (-3.0, 0));
}

/// A script may name a variable of what has none on this disc: the run ends there, and nothing is written.
#[test]
fn a_variable_of_nobody_ends_the_run() {
    let g = small();
    let [quest, hall] = [QUEST, HALL].map(|i| i32::from(g.f(i)));
    assert_eq!(counted(&[(Op::Int, quest), (Op::GetOf, 1)]).1, 0, "the quest has two");
    // Not there; a place, which never has any; and one more than the quest has.
    for (owner, which) in [(0, 0), (hall, 0), (quest, 2)] {
        let (left, faults) = counted(&[(Op::Int, owner), (Op::GetOf, which)]);
        assert!(left == -77.0 && faults > 0, "{owner} {which}: {left}, {faults} faults");
        let (left, faults) = counted(&[(Op::Int, owner), (Op::Int, 5), (Op::SetOf, which), (Op::Int, 1)]);
        assert!(left == -77.0 && faults > 0, "{owner} {which}: {left}, {faults} faults");
    }
}

/// What a script orders is over when it is done, but not what has no end; and only the plan that was ordered ends it.
#[test]
fn an_order_ends_with_its_plan() {
    for (kind, ends) in [(0, true), (1, false), (2, true), (3, false), (4, false), (5, false), (6, true), (7, false), (8, true), (9, true), (10, true), (12, false), (13, true), (14, false), (15, true), (16, true), (17, true), (40, true)] {
        let mut g = small();
        let [stoke, day, potter, me] = [STOKE, IDLE, POTTER, ME].map(|i| g.f(i));
        g.s.packages.iter_mut().for_each(|p| p.kind = kind); // the other plan could end as well
        let bytes = g.s.bytes();
        let mut p = Play::new(&bytes).unwrap();
        p.enter(g.f(HALL));
        let nobody = storycheck::For { me: 0, other: 0, instance: story::NO_INSTANCE };
        p.call("AddScriptPackage", Some(potter), &[stoke.into()], nobody);
        assert_eq!(p.ordered(potter), stoke);
        p.package(potter, day, Event::OnPackageDone as i32);
        p.package(potter, stoke, Event::OnPackageStart as i32);
        p.package(me, stoke, Event::OnPackageDone as i32);
        assert_eq!(p.ordered(potter), stoke, "kind {kind}: another plan, another event, somebody else");
        p.package(potter, stoke, Event::OnPackageDone as i32);
        assert_eq!(p.ordered(potter) == 0, ends, "kind {kind}");
    }
}

/// Hers from an hour on for so many, over midnight too. No hours, or no hour of the day: always.
#[test]
fn a_plan_has_its_hours() {
    for (hour, hours, when) in [(8, 2, "8 9"), (22, 4, "0 1 22 23"), (0, 1, "0"), (23, 1, "23"), (8, 0, "*"), (255, 3, "*"), (24, 3, "*")] {
        let mut g = small();
        let [stoke, potter] = [STOKE, POTTER].map(|i| g.f(i));
        let plan = g.s.packages.iter_mut().find(|p| p.form == stoke).unwrap();
        (plan.condition, plan.hour, plan.hours) = (Default::default(), hour, hours);
        let bytes = g.s.bytes();
        let mut p = Play::new(&bytes).unwrap();
        p.enter(g.f(HALL));
        let nobody = storycheck::For { me: 0, other: 0, instance: story::NO_INSTANCE };
        let got: Vec<_> = (0..24).filter(|h| {
            p.set_global(0, *h as f32 + 0.5);
            p.call("EvaluatePackage", Some(potter), &[], nobody);
            p.call("GetIsCurrentPackage", Some(potter), &[stoke.into()], nobody).0 != 0.0
        }).map(|h| h.to_string()).collect();
        let all: Vec<_> = (0..24).map(|h| h.to_string()).collect();
        assert_eq!(got.join(" "), if when == "*" { all.join(" ") } else { when.into() }, "from {hour} for {hours}");
    }
}

/// One weapon in the hand and one thing at each place of the body; what is broken, or not there, is not taken.
#[test]
fn what_is_put_on_takes_its_place() {
    let mut w = W::new();
    // The apron has place 4, the token place 8.
    for i in [APRON, TOKEN, AXE] { w.ask("AddItem", ME, &[I(i), N(1.0)]); w.ask("EquipItem", ME, &[I(i)]); }
    for i in [APRON, TOKEN, AXE] { w.is("GetEquipped", ME, &[I(i)], 1.0) }
    let token = w.f(TOKEN);
    let mut g = story();
    g.s.items.iter_mut().find(|i| i.form == token).unwrap().slots = 12;
    w.p = Play::new(&g.s.bytes()).unwrap();
    for i in [APRON, TOKEN] { w.ask("AddItem", ME, &[I(i), N(1.0)]); w.ask("EquipItem", ME, &[I(i)]); }
    w.is("GetEquipped", ME, &[I(TOKEN)], 1.0);
    w.is("GetEquipped", ME, &[I(APRON)], 0.0);

    let (me, axe, potter) = (w.f(ME), w.f(AXE), w.f(POTTER));
    w.p.use_item(axe);
    assert!(w.p.worn_by(me, axe) == 0, "there is none");
    w.p.give(me, axe, 1);
    w.p.use_item(potter);
    w.p.use_item(axe);
    assert!(w.p.worn_by(me, axe) != 0);
    w.p.use_item(axe);
    assert!(w.p.worn_by(me, axe) == 0, "the second time puts it away");
}

/// Everybody who fights counts, but the dead do not, nor who fights somebody else; and nobody fights themselves, what is no body, or the dead.
#[test]
fn who_fights_whom() {
    let mut w = W::new();
    for (who, with) in [(ME, GUARD), (GUARD, GUARD), (GUARD, 0), (GUARD, COAL), (KILN, ME)] {
        w.ask("StartCombat", who, &[I(with)]);
        w.is("IsInCombat", GUARD, &[], 0.0);
        w.is("IsInCombat", ME, &[], 0.0);
    }
    w.ask("StartCombat", GUARD, &[I(CAT)]);
    w.is("IsInCombat", GUARD, &[], 1.0);
    w.is("GetIsAlerted", GUARD, &[], 1.0);
    w.is("IsInCombat", ME, &[], 0.0);
    w.ask("StopCombat", GUARD, &[]);
    w.is("GetIsAlerted", GUARD, &[], 0.0);
    w.is("GetIsAlerted", KILN, &[], 0.0);
    w.ask("StartCombat", GUARD, &[I(ME)]);
    w.ask("StartCombat", GUARD, &[I(ME)]);
    w.silent(); // it is so already
    w.is("IsInCombat", ME, &[], 1.0);
    w.ask("KillActor", GUARD, &[]);
    w.is("IsInCombat", ME, &[], 0.0);
    w.ask("StartCombat", GUARD, &[I(ME)]);
    w.ask("StartCombat", POTTER, &[I(GUARD)]);
    w.is("IsInCombat", GUARD, &[], 0.0);
    w.is("IsInCombat", POTTER, &[], 0.0);
}

/// Who comes back has the values they were made with; everybody else keeps what a script gave them. The player only gets up.
#[test]
fn who_comes_back_is_made_anew() {
    const STRENGTH: f32 = 5.0;
    let mut w = W::new();
    for who in [POTTER, GUARD, ME] { w.ask("SetActorValue", who, &[N(STRENGTH), N(9.0)]); }
    w.ask("KillActor", POTTER, &[]);
    w.does("ResurrectActor", POTTER, &[N(1.0)]);
    w.is("GetActorValue", POTTER, &[N(STRENGTH)], 9.0); // as they were, if the script wants it
    w.ask("KillActor", POTTER, &[]);
    w.does("ResurrectActor", POTTER, &[]);
    w.does("ResurrectActor", ME, &[]);
    for (who, has) in [(POTTER, 5.0), (GUARD, 9.0), (ME, 9.0)] { w.is("GetActorValue", who, &[N(STRENGTH)], has) }
}

/// Whom the story needs falls asleep instead, but once dead they are dead; the player has no such protection.
#[test]
fn whom_the_story_needs_does_not_die() {
    let mut w = W::new();
    w.ask("SetEssential", 0, &[I(GUARD_KIND), N(1.0)]);
    let (guard, me) = (w.f(GUARD), w.f(ME));
    w.ask("KillActor", GUARD, &[]);
    w.is("GetDead", GUARD, &[], 0.0);
    w.is("GetUnconscious", GUARD, &[], 1.0);
    w.ask("KillActor", KILN, &[]);
    w.is("GetDead", KILN, &[], 0.0);
    w.p.kill(guard, me);
    w.ask("KillActor", ME, &[]);
    w.is("GetDead", ME, &[], 1.0);
}

/// Places of one world have a way between them, others have none.
#[test]
fn how_far_it_is_from_place_to_place() {
    let mut w = W::new();
    w.is("GetDistance", ME, &[I(POST)], 1e6); // in the hall, which is in no world
    w.is("GetDistance", ME, &[I(COAL)], 0.0);
    w.outdoors();
    let far = 1400f32.sqrt();
    w.is("GetDistance", BACK, &[I(POST)], far);
    w.is("GetDistance", POST, &[I(BACK)], far);
    w.is("GetDistance", POST, &[I(DOOR)], 1e6);
    w.is("GetDistance", POST, &[I(0)], 0.0);
}

/// Both sides of what people think are kept apart, for each of those who think it.
#[test]
fn a_name_has_two_sides() {
    let mut w = W::new();
    w.ask("SetReputation", 0, &[I(FAME), N(0.0), N(30.0)]);
    w.ask("SetReputation", 0, &[I(FAME), N(1.0), N(12.0)]);
    for (axis, much) in [(0.0, 30.0), (1.0, 12.0), (2.0, 0.0), (-1.0, 0.0)] { w.is("GetReputation", 0, &[I(FAME), N(axis)], much) }
    w.is("GetReputation", 0, &[I(GUILD), N(0.0)], 0.0);
}

/// The first level takes so much, each one so much more than the one before; there is an end of it, and a disc without that number has no levels.
#[test]
fn levels_come_one_after_another() {
    let mut g = small();
    let mut p = Play::new(&g.s.bytes()).unwrap();
    let mut last = p.level();
    assert_eq!(last, 1);
    for _ in 0..400 {
        p.award(1000.0);
        assert!(p.level() >= last && p.level() <= 50);
        last = p.level();
    }
    assert!(last == 50 && p.now(Now::Level) == 50.0, "{last}");
    g.s.settings.level_first = 0.0;
    let mut p = Play::new(&g.s.bytes()).unwrap();
    p.award(1e6);
    assert_eq!(p.level(), 1);
}
