//! The rules of play, tried on the small story of `story::small`.

use story::small::*;
use story::*;
use storycheck::{check, For, Play, Step};

const FRAME: f32 = 1.0 / 60.0;

fn run(p: &mut Play, seconds: f32) {
    for _ in 0..(seconds / FRAME).round() as u32 {
        p.tick(FRAME);
    }
}
fn until(p: &mut Play, seconds: f32, mut done: impl FnMut(&Play) -> bool) {
    for _ in 0..(seconds / FRAME) as u32 {
        if done(p) {
            return;
        }
        p.tick(FRAME);
    }
    panic!("not within {seconds} s: {:?}", p.steps().iter().rev().take(12).collect::<Vec<_>>());
}
fn told<'a>(p: &'a Play, what: &'a str) -> impl DoubleEndedIterator<Item = &'a Step> {
    p.steps().iter().filter(move |s| s.what == what)
}
fn offered(p: &Play) -> Vec<String> {
    p.answers().into_iter().map(|a| a.2).collect()
}

/// 39.6: of fourteen questions and more that can be asked, none of which ends the talk, the last makes room for the farewell.
#[test]
fn a_farewell_finds_room_among_any_number_of_questions() {
    for more in [0, 12, 13, 14, 20] {
        let mut g = small();
        let quest = g.f(id::QUEST);
        for i in 0..more {
            let form = g.s.form(2100 + i);
            let line = Lines { s: &mut g.s, quest }.add(3000 + i, form, Said { prompt: "And what is that?", says: &["A pot."], ..Default::default() });
            g.s.order.push(line);
            let (first_line, at) = (g.s.order.len() as u16 - 1, g.s.topics.len());
            g.s.define(2100 + i, Kind::Topic, at);
            g.s.topics.push(Topic { form, priority: 50.0, first_line, lines: 1, kind: 128, ..Default::default() });
        }
        let mut p = Play::new(&g.s.bytes()).unwrap();
        p.enter(g.f(id::HALL));
        p.activate(g.f(id::POTTER), g.f(id::ME));
        until(&mut p, 9.0, |p| p.speaking() == 0);
        p.choose(1);
        until(&mut p, 9.0, |p| p.speaking() == 0);
        let said = offered(&p);
        assert_eq!((said.len(), said.last().map(String::as_str)), ((more as usize + 1).min(14), Some("Until later.")), "{more}: {said:?}");
        p.choose(said.len() as i32 - 1);
        until(&mut p, 9.0, |p| p.talker() == 0);
    }
}

/// Plays it to its good end; `each` is called now and then.
fn play(g: &Small, p: &mut Play, mut each: impl FnMut(&mut Play)) {
    let f = |id| g.f(id);
    let (me, potter, kiln, quest) = (f(id::ME), f(id::POTTER), f(id::KILN), f(id::QUEST));
    p.enter(f(id::HALL));
    each(p);
    // She calls after half a second, and her script hears of the end of the line in time.
    until(p, 2.0, |p| p.variable(g.var(id::QUEST, 1)) == 1.0);
    assert_eq!(told(p, "line_started").count(), 1);
    let (called, seconds) = (p.frame(), p.variable(g.var(id::QUEST, 0)));
    assert!((0.5..0.53).contains(&seconds), "{seconds}");
    each(p);
    until(p, 4.0, |p| p.variable(g.var(id::POTTER, 0)) == 1.0);
    let took = (p.frame() - called) as f32 * FRAME;
    assert!((took - (1.1 + 10.0 / 16.0)).abs() < 0.03, "{took}");
    // The first talk: her greeting, then two answers of its own.
    p.activate(potter, me);
    assert!(p.halted() && p.talker() == potter);
    each(p);
    until(p, 9.0, |p| p.speaking() == 0);
    assert_eq!(offered(p), ["I will light it.", "Why is it cold?"]);
    each(p);
    p.choose(1);
    until(p, 4.0, |p| p.speaking() == 0);
    // Nothing of its own, no topic learned: only the way out.
    assert_eq!(offered(p), ["Until later."]);
    p.choose(0);
    until(p, 4.0, |p| p.talker() == 0);
    p.talk_to(potter, f(id::WORK));
    until(p, 5.0, |p| p.talker() == 0);
    assert_eq!((p.stage(quest), p.goal(quest, 10)), (10, 1));
    // The greeting said once is not said again; what was learned is offered, the way out last.
    p.activate(potter, me);
    until(p, 4.0, |p| p.speaking() == 0);
    assert_eq!(p.line(), f(102));
    assert_eq!(offered(p), ["What is a jug worth?", "Until later."]);
    p.choose(1);
    until(p, 4.0, |p| p.talker() == 0);
    // Without coal the kiln only tells what is missing.
    p.activate(kiln, me);
    assert_eq!((p.goal(quest, 20), p.menu()), (1, 0));
    p.enter(f(id::YARD));
    p.activate(f(id::COAL_HEAP), me);
    assert_eq!((p.count(me, f(id::COAL)), p.visible(f(id::COAL_HEAP))), (3, false));
    p.enter(f(id::HALL));
    // It asks. "Not yet" leaves everything as it is.
    p.activate(kiln, me);
    p.tick(FRAME);
    assert_eq!(p.menu(), 1001);
    each(p);
    let seconds = p.variable(g.var(id::CLOCK, 0));
    run(p, 3.0);
    assert_eq!(p.variable(g.var(id::CLOCK, 0)), seconds, "time stands still in a menu");
    p.press(1);
    p.tick(FRAME);
    p.close_menu();
    run(p, 0.5);
    assert_eq!((p.count(me, f(id::COAL)), p.stage(quest), p.halted()), (3, 10, false));
    p.activate(kiln, me);
    p.tick(FRAME);
    assert!(!p.visible(f(id::SMOKE)) && p.visible(f(id::ASH)));
    p.press(0);
    p.tick(FRAME);
    p.close_menu();
    run(p, 0.1);
    assert_eq!((p.count(me, f(id::COAL)), p.stage(quest), p.goal(quest, 10)), (0, 30, 3));
    assert_eq!(p.quest_flags(quest) & 7, 3, "completed, and still running");
    assert!(p.visible(f(id::SMOKE)) && !p.visible(f(id::ASH)), "the ash is there when the smoke is not");
    // The greeting is now one of those said in passing.
    p.activate(potter, me);
    assert!(!p.halted());
    each(p);
    run(p, 4.0);
    // The loose tile wakes the cat: it is loaded in the next frame, not at once, and only the first time.
    let cat = f(id::CAT);
    assert!(!p.visible(cat) && p.variable(g.var(id::CAT, 0)) == 0.0);
    p.touch(f(id::STEP), potter, 0);
    assert!(!p.visible(cat), "only the player is meant");
    p.touch(f(id::STEP), me, 0);
    assert!(p.visible(cat) && p.variable(g.var(id::CAT, 0)) == 0.0);
    each(p);
    p.tick(FRAME);
    assert_eq!(p.variable(g.var(id::CAT, 0)), 1.0);
    p.set_stage(quest, 40);
    assert_eq!(told(p, "stage_set").next_back().map(|s| s.b), Some(40));
    // It fails when the cat dies by the player's hand; but what is completed stays completed.
    assert!(p.hurt(cat, 30.0, me) == 20.0);
    p.hurt(cat, 30.0, me);
    assert_eq!((p.flags(cat) & 4, p.stage_done(quest, 90), p.quest_flags(quest) & 4), (4, true, 0));
    each(p);
}

#[test]
fn the_story_goes_as_written() {
    let g = small();
    let mut p = Play::new(&g.bytes).unwrap();
    play(&g, &mut p, |_| {});
    assert_eq!(p.faults(), 0);
    assert_eq!(told(&p, "stage_set").map(|s| s.b).collect::<Vec<_>>(), [10, 30, 40, 90]);
    assert_eq!(told(&p, "level").count(), 1, "250 points of experience are one level");
}

/// Saved, loaded elsewhere and gone on with: the same as without saving, at every moment tried.
#[test]
fn a_saved_game_goes_on_as_if_nothing_had_been() {
    let g = small();
    let mut a = Play::new(&g.bytes).unwrap();
    let mut moments = 0;
    play(&g, &mut a, |p| {
        moments += 1;
        let (saved, frame, steps) = (p.save(), p.frame(), p.steps().len());
        let mut here = Play::new(&g.bytes).unwrap();
        here.load(&saved).unwrap();
        assert!(saved == here.save());
        for i in 0..400 {
            p.tick(FRAME);
            here.tick(FRAME);
            assert!(p.save() == here.save(), "moment {moments}, frame {i}");
        }
        p.load(&saved).unwrap();
        p.forget_since(frame, steps);
    });
    assert_eq!(moments, 8);
}

/// Bytes of the file changed at random: it is refused, or everything in it can be played without harm.
#[test]
fn a_damaged_file_is_refused_or_harmless() {
    let g = small();
    let mut seed = 7u32;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        seed
    };
    let (mut refused, mut played) = (0, 0);
    for _ in 0..4000 {
        let mut b = g.bytes.clone();
        for _ in 0..1 + next() % 3 {
            let at = next() as usize % b.len();
            b[at] = if next() % 3 == 0 { b[at] ^ 1 << (next() % 8) } else { next() as u8 };
        }
        if check(&b).is_err() {
            refused += 1;
            continue;
        }
        played += 1;
        let mut p = Play::new(&b).unwrap();
        let forms = g.s.forms.len() as u32;
        for _ in 0..60 {
            let (x, y) = ((next() % forms) as Form, (next() % forms) as Form);
            match next() % 12 {
                0 => p.enter(x),
                1 => p.activate(x, y),
                2 => p.touch(x, y, (next() % 3) as i32),
                3 => drop(p.talk_to(x, y)),
                4 => p.choose((next() % 4) as i32),
                5 => p.close_menu(),
                6 => p.press((next() % 3) as i32),
                7 => drop(p.hurt(x, 30.0, y)),
                8 => drop(p.give(x, y, (next() % 5) as i32 - 2)),
                9 => drop(p.set_stage(x, (next() % 100) as i32)),
                10 => p.skip(),
                _ => (0..30).for_each(|_| p.tick(FRAME)),
            }
            p.orders();
        }
    }
    println!("{refused} refused, {played} played");
    assert!(refused > 500 && played > 500);
}

/// Nobody and nothing stands at a place that is no number, or beyond every world: such a file is refused.
#[test]
fn a_place_that_is_no_number_is_refused() {
    let mut g = small();
    let ways: [fn(&mut story::Placed) -> &mut f32; 6] = [|p| &mut p.at[0], |p| &mut p.at[2], |p| &mut p.turn[1], |p| &mut p.half[2], |p| &mut p.yaw, |p| &mut p.size];
    for (i, way) in ways.iter().enumerate() {
        for bad in [f32::NAN, f32::INFINITY, -1e30] {
            let was = std::mem::replace(way(&mut g.s.placed[i]), bad);
            assert!(check(&g.s.bytes()).is_err(), "{i}: {bad} is let in");
            *way(&mut g.s.placed[i]) = was;
        }
    }
    check(&g.s.bytes()).unwrap();
}

/// A script can compute any number. The last argument of every call comes from a global here; only the sanitizers of `tools/check.py full` see
/// what is wrong with one that fits in no whole number.
#[test]
fn numbers_that_fit_in_no_whole_number_do_no_harm() {
    let mut g = small();
    let days = g.s.forms[g.f(id::DAYS) as usize].index as u32;
    for at in 1..g.s.code.len() {
        if g.s.code[at] & 255 == Op::Call as u32 && g.s.code[at - 1] & 255 == Op::Int as u32 {
            g.s.code[at - 1] = Op::GetGlobal as u32 | days << 8;
        }
    }
    let bytes = g.s.bytes();
    check(&bytes).unwrap();
    for odd in [3e9, -3e9, f32::MAX, f32::INFINITY, f32::NEG_INFINITY, f32::NAN] {
        let mut p = Play::new(&bytes).unwrap();
        for who in 1..g.s.forms.len() as Form {
            for hour in [id::HOUR, id::DAYS] {
                p.set_global(g.s.forms[g.f(hour) as usize].index as u32, odd);
            }
            p.enter(who);
            p.activate(who, g.f(id::ME));
            p.set_stage(who, 1);
            (0..20).for_each(|_| p.tick(FRAME));
            p.close_menu();
            p.orders();
        }
    }
}

#[test]
fn scripts_that_call_each_other_in_circles_come_to_an_end() {
    let g = small();
    let mut p = Play::new(&g.bytes).unwrap();
    p.set_stage(g.f(id::CIRCLE), 1);
    let set = told(&p, "stage_set").count();
    assert!(set < 200_000 && p.faults() > 0, "{set}");
    p.enter(g.f(id::HALL));
    until(&mut p, 2.0, |p| p.variable(g.var(id::QUEST, 1)) == 1.0);
}

/// Both functions of the game that ask for a name do so.
#[test]
fn a_script_can_ask_for_a_name() {
    let mut g = small();
    let asks = ["ShowNameMenu", "GetPlayerName"].map(|f| g.s.place(&call(n(), None, f, &[])));
    let mut p = Play::new(&g.s.bytes()).unwrap();
    p.enter(g.f(id::HALL));
    for code in asks {
        p.run(code, 0);
        p.tick(FRAME);
        assert_eq!(p.menu(), 1051);
        p.close_menu();
        p.tick(FRAME);
        assert_eq!(p.menu(), 0);
    }
}

/// Two cats that are not alike, of one kind: scripts mean both, and each has its own health.
#[test]
fn people_of_one_kind_need_not_be_alike() {
    let mut g = small();
    let s = &mut g.s;
    let (i, name) = (s.persons.len(), s.text("A stray"));
    let stray = Person { form: s.another(id::CAT_KIND, Kind::Person, i), name, health: 5, ..s.persons[2] };
    let kind = s.form(id::CAT_KIND);
    assert!(stray.form != kind);
    s.persons.push(stray);
    let form = s.define(id::STRAY, Kind::Placed, s.placed.len());
    let place = s.form(id::HALL);
    s.placed.push(Placed { form, base: stray.form, place, instance: NO_INSTANCE, kind: 1, count: 1, model: NO_BODY, ..Default::default() });
    let is_cat = s.place(&n().int(kind as i32).call("GetIsID", 1, false));
    let two_dead = s.place(&n().int(kind as i32).call("GetDeadCount", 1, false).int(2).op(Op::Eq));
    let mut p = Play::new(&s.bytes()).unwrap();
    let [me, potter, cat] = [id::ME, id::POTTER, id::CAT].map(|i| g.f(i));
    assert_eq!([form, cat, potter].map(|f| p.condition(is_cat, f, me)), [true, true, false]);
    assert_eq!([form, cat].map(|f| p.value(f, 16)), [5.0, 50.0]);
    p.kill(form, me);
    assert!(!p.condition(two_dead, me, me));
    p.kill(cat, me);
    assert!(p.condition(two_dead, me, me));
}

/// A condition may leave at the first part that fails: nothing is on the stack then, which means no.
#[test]
fn a_condition_may_stop_early() {
    let mut g = small();
    let part = |p: Piece, op: Op, number: i32| p.with(Op::GetGlobal, 0).int(number).op(op); // the hour
    let mut code = [0; 4];
    for (i, (from, to)) in [(6, 9), (9, 12), (6, 7), (9, 7)].into_iter().enumerate() {
        let mut p = part(n(), Op::Ge, from);
        let no = p.jump(Op::JumpIfNot);
        p = part(p, Op::Lt, to);
        p.land(no);
        code[i] = g.s.place(&p);
    }
    let p = Play::new(&g.s.bytes()).unwrap();
    let me = g.f(id::ME);
    assert_eq!(code.map(|c| p.condition(c, me, me)), [true, false, false, false], "it is 8 o'clock");
    g.s.quests[1].condition = code[0];
    check(&g.s.bytes()).unwrap();
    // Into the middle, where a value waits: refused as before.
    let mut p = part(n(), Op::Ge, 6);
    let no = p.jump(Op::JumpIfNot);
    p = p.int(1);
    p.land(no);
    g.s.quests[1].condition = g.s.place(&p.op(Op::Not));
    assert_eq!(check(&g.s.bytes()).unwrap_err(), "a jump into the middle");
}

#[test]
fn limbs_are_whole_at_the_start() {
    let g = small();
    let p = Play::new(&g.bytes).unwrap();
    for who in [id::ME, id::POTTER, id::CAT] {
        assert!((25..=31).all(|limb| p.value(g.f(who), limb) == 100.0));
    }
}

/// A limb is hurt by a number above nothing, where there is one, on somebody who lives and can be hurt; it breaks once, with the point that takes the last of it.
#[test]
fn a_limb_breaks_once() {
    let g = small();
    let [me, potter, cat, kiln] = [id::ME, id::POTTER, id::CAT, id::KILN].map(|i| g.f(i));
    let mut p = Play::new(&g.bytes).unwrap();
    p.enter(g.f(id::HALL));
    assert_eq!((p.hurt_limb(potter, 26, 100.0), p.value(potter, 26)), (0, 100.0), "without aimed fire there are no limbs");
    p.aims(1);
    for (who, limb, points) in [(potter, 24, 200.0), (potter, 32, 200.0), (potter, 26, 0.0), (potter, 26, -5.0), (potter, 26, f32::NAN), (kiln, 26, 200.0)] {
        assert_eq!((p.hurt_limb(who, limb, points), p.changed()), (0, 0), "{who} {limb} {points}");
    }
    for who in [me, potter] {
        assert_eq!((p.hurt_limb(who, 26, 99.0), p.value(who, 26)), (0, 1.0));
        assert_eq!((p.hurt_limb(who, 26, 1.0), p.value(who, 26)), (1, 0.0), "exactly the last of it");
        assert_eq!((p.hurt_limb(who, 26, 50.0), p.value(who, 26)), (0, 0.0), "once");
        assert_eq!((p.hurt_limb(who, 31, 500.0), p.value(who, 31), p.value(who, 25)), (1, 0.0, 100.0), "the last limb there is, and no other");
    }
    p.kill(cat, me);
    assert_eq!((p.hurt_limb(cat, 26, 200.0), p.value(cat, 26)), (0, 100.0), "the dead");
}

/// The small story with forty cats more.
fn cats() -> (Small, Vec<Form>) {
    let mut g = small();
    let s = &mut g.s;
    let (base, place) = (s.form(id::CAT_KIND), s.form(id::HALL));
    let many: Vec<Form> = (0..40).map(|i| {
        let form = s.define(7000 + i, Kind::Placed, s.placed.len());
        s.placed.push(Placed { form, base, place, instance: NO_INSTANCE, kind: 1, count: 1, model: NO_BODY, ..Default::default() });
        form
    }).collect();
    (g, many)
}

/// 21.28: when scripts alone have filled the table, a limb that is hurt takes the place of the limb that is hurt least; when there is none, it stays whole and says so,
/// and is not broken anew by every hit.
#[test]
fn a_table_full_of_scripts_has_no_place_for_limbs() {
    let (g, many) = cats();
    let mut p = Play::new(&g.s.bytes()).unwrap();
    p.aims(1);
    let set = |p: &mut Play, n: usize| for i in 0..n { p.set_value(many[i / 10], 32 + (i % 10) as i32, 50.0) };
    set(&mut p, 126);
    p.hurt_limb(many[30], 25, 30.0);
    p.hurt_limb(many[31], 26, 100.0);
    assert_eq!((p.changed(), p.broken(many[30]), p.broken(many[31]), p.broken(many[0])), (128, 0, 2, 0));
    assert_eq!((p.hurt_limb(many[32], 27, 100.0), p.changed(), p.faults()), (1, 128, 0));
    assert_eq!((p.value(many[30], 25), p.broken(many[31]), p.broken(many[32])), (100.0, 2, 4), "the one that was hurt least made room");
    // What a script has said of a limb is no wound that may be forgotten.
    let mut p = Play::new(&g.s.bytes()).unwrap();
    p.aims(1);
    p.set_value(many[33], 25, 0.0);
    set(&mut p, 127);
    for _ in 0..3 { assert_eq!((p.hurt_limb(many[30], 25, 100.0), p.value(many[30], 25), p.broken(many[30])), (0, 100.0, 0), "no place for it") }
    assert_eq!((p.broken(many[33]), p.changed(), p.faults()), (1, 128, 3));
}

/// 21.28: limbs take 96 of the places for changed values and no more, so a script always finds one. Who is dead is forgotten first, then the limb that is hurt least;
/// and nobody else's limbs, nor what a script has set, change by it.
#[test]
fn a_full_table_leaves_room_for_scripts() {
    let (g, many) = cats();
    let me = g.f(id::ME);
    let mut p = Play::new(&g.s.bytes()).unwrap();
    p.hurt_limb(many[0], 25, 50.0);
    assert_eq!((p.value(many[0], 25), p.changed()), (100.0, 0), "without the table");
    p.aims(1);
    let on = |me| storycheck::For { me, other: 0, instance: NO_INSTANCE };
    p.call("SetActorValue", Some(many[39]), &[26.0, 40.0], on(many[39])); // a script has said so: that one stays
    // 16 cats with six limbs each: the more the later. The first cat's trunk is hurt least of all, the last ones die.
    let points = |cat: usize, limb: i32| 1.0 + cat as f32 + (limb - 25) as f32 / 10.0;
    for (i, &cat) in many[..16].iter().enumerate() {
        for limb in 25..=30 { p.hurt_limb(cat, limb, points(i, limb)); }
    }
    let full = p.changed();
    assert!(full <= 97, "{full}");
    p.hurt_limb(many[20], 25, 60.0);
    assert_eq!(p.changed(), full, "one goes, one comes");
    assert_eq!((p.value(many[0], 25), p.value(many[20], 25)), (100.0, 40.0), "the one that was hurt least");
    p.kill(many[15], me);
    p.hurt_limb(many[21], 25, 60.0);
    assert_eq!((25..=30).filter(|&l| p.value(many[15], l) == 100.0).count(), 1, "of the dead first");
    assert_eq!(p.value(many[1], 25), 100.0 - points(1, 25));
    for i in 0..30 { assert!(p.hurt_limb(many[22 + i % 10], 25 + (i / 10) as i32, 100.0) == 1); }
    assert_eq!((p.changed(), p.value(many[39], 26), p.faults()), (full, 40.0, 0));
    for i in 0..30 { p.call("DamageActorValue", Some(many[i]), &[12.0, 2.0], on(many[i])); }
    assert_eq!((p.faults(), p.changed()), (0, full + 30), "every script finds a place");
}

/// 12.1: what somebody's plan had done is told once, for as long as they have it. It is done anew when they have had another one in between, or when a
/// script orders it again. Here its end gives the player a coal.
#[test]
fn what_is_done_is_told_once() {
    let mut g = small();
    let [me, potter, coal, stoke] = [id::ME, id::POTTER, id::COAL, id::STOKE].map(|i| g.f(i));
    let gives = g.s.place(&call(n(), Some(me), "AddItem", &[i32::from(coal), 1]));
    let orders = g.s.place(&call(n(), Some(potter), "AddScriptPackage", &[i32::from(stoke)]));
    let looks = g.s.place(&call(n(), Some(potter), "EvaluatePackage", &[]));
    let plan = g.s.packages.iter_mut().find(|p| p.form == stoke).unwrap();
    (plan.end, plan.condition, plan.hour, plan.hours) = (gives, Default::default(), 8, 2); // hers from eight to ten
    let bytes = g.s.bytes();
    let mut p = Play::new(&bytes).unwrap();
    p.enter(g.f(id::HALL));
    let had = p.count(me, coal);
    let done = |p: &mut Play| {
        p.package(potter, stoke, Event::OnPackageDone as i32);
        p.count(me, coal) - had
    };
    let at = |p: &mut Play, hour: f32| {
        p.set_global(0, hour);
        p.run(looks, me);
    };
    at(&mut p, 8.0);
    assert_eq!((done(&mut p), done(&mut p)), (1, 1), "the same thing done twice");
    at(&mut p, 9.0);
    assert_eq!(done(&mut p), 1, "it has been hers all the time");
    at(&mut p, 12.0);
    at(&mut p, 8.0);
    assert_eq!((done(&mut p), done(&mut p)), (2, 2), "after another plan");
    p.run(orders, me);
    assert_eq!((done(&mut p), done(&mut p)), (3, 3), "ordered again");
}

struct Dice(u32);
impl Dice {
    fn below(&mut self, n: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 % n
    }
}

/// 13.1: whatever somebody has, a recipe takes and gives exactly what it says, or nothing at all happens: too little skill, too few things, no room for
/// what comes of it. 13.2: it can be made when, and only when, `makeable` says so and there is room.
#[test]
fn making_takes_and_gives_what_the_recipe_says() {
    let g = small();
    let s = &g.s;
    let [me, potter] = [id::ME, id::POTTER].map(|i| g.f(i));
    let items: Vec<Form> = s.items.iter().map(|i| i.form).collect();
    let science = 40;
    let mut dice = Dice(77);
    let (mut made, mut refused, mut full) = (0, 0, 0);
    let mut p = Play::new(&g.bytes).unwrap();
    p.enter(g.f(id::HALL));
    for round in 0..20_000 {
        for &i in &items {
            let has = p.count(me, i);
            let to = match dice.below(40) {
                0 => 0xffff - dice.below(3) as i32,
                k => (k % 4) as i32,
            };
            p.give(me, i, to - has);
        }
        p.set_value(me, science, dice.below(100) as f32);
        let which = dice.below(s.recipes.len() as u32) as usize;
        let r = s.recipes[which];
        let pairs: Vec<(Form, i32)> = s.links[r.first as usize..][..2 * (r.takes + r.gives) as usize].chunks(2).map(|p| (p[0], p[1].into())).collect();
        let sum = |of: &[(Form, i32)], i: Form| of.iter().filter(|p| p.0 == i).map(|p| p.1).sum::<i32>();
        let (takes, gives) = pairs.split_at(r.takes as usize);
        let before: Vec<i32> = items.iter().map(|&i| p.count(me, i)).collect();
        let hers = items.iter().map(|&i| p.count(potter, i)).sum::<i32>();
        let able = (r.skill == 0 || p.value(me, r.skill.into()) >= f32::from(r.level)) && items.iter().zip(&before).all(|(&i, n)| *n >= sum(takes, i));
        let room = items.iter().zip(&before).all(|(&i, n)| sum(gives, i) == 0 || n + sum(gives, i) <= 0xffff);
        assert_eq!(p.makeable(which as i32) != 0, able, "round {round}");
        let did = p.make(which as i32) != 0;
        assert_eq!(did, able && room, "round {round}: {before:?}");
        for (&i, n) in items.iter().zip(&before) {
            let by = if did { sum(gives, i) - sum(takes, i) } else { 0 };
            assert_eq!(p.count(me, i), n + by, "round {round}, recipe {which}");
        }
        assert_eq!(items.iter().map(|&i| p.count(potter, i)).sum::<i32>(), hers);
        *(if did { &mut made } else if able { &mut full } else { &mut refused }) += 1;
    }
    println!("{made} made, {refused} refused, {full} without room");
    assert!(made > 2000 && refused > 2000 && full > 50 && p.make(99) == 0 && p.make(-1) == 0);
}

/// What a script hears about it: how many were made, and how far away somebody in another place is.
#[test]
fn scripts_hear_of_what_was_made_and_of_other_places() {
    let mut g = small();
    let [me, potter, reeds, slip, reed, sand] = [id::ME, id::POTTER, id::REEDS, id::SLIP, id::REED, id::SAND].map(|i| g.f(i));
    let to_me = |what: Form| n().int(me.into()).int(what.into());
    let made = g.s.place(&to_me(sand).int(32).call("GetPCMiscStat", 1, false).call("AddItem", 2, true).op(Op::Pop));
    let far = g.s.place(&to_me(reed).int(potter.into()).int(reeds.into()).call("GetDistance", 1, true).int(999_999).op(Op::Ge).call("AddItem", 2, true).op(Op::Pop));
    let which = g.s.recipes.iter().position(|r| g.s.forms[r.form as usize].id == id::MIX).unwrap() as i32;
    let mut p = Play::new(&g.s.bytes()).unwrap();
    p.enter(g.f(id::HALL));
    p.run(far, me);
    assert_eq!(p.count(me, reed), 1, "she is indoors, they are not");
    for i in [reed, slip, sand] {
        p.give(me, i, 20);
    }
    assert!(p.make(which) != 0 && p.make(which) != 0);
    let before = p.count(me, sand);
    p.run(made, me);
    assert_eq!(p.count(me, sand), before + 2);
}

/// 13.1 when the list of all belongings is full: nothing is taken for what would find no place in it.
#[test]
fn a_glaze_that_finds_no_place_costs_nothing() {
    let mut g = small();
    let [me, reed, slip, sand, glaze] = [id::ME, id::REED, id::SLIP, id::SAND, id::GLAZE].map(|i| g.f(i));
    let mut others = vec![];
    for i in 0..1100u32 {
        let form = g.s.define(2000 + i, Kind::Item, g.s.items.len());
        g.s.items.push(Item { form, instance: NO_INSTANCE, ..Default::default() });
        others.push(form);
    }
    let mut p = Play::new(&g.s.bytes()).unwrap();
    [(reed, 9), (slip, 9), (sand, 9)].iter().for_each(|&(i, n)| _ = p.give(me, i, n));
    let taken = others.iter().take_while(|&&i| p.give(me, i, 1) == 1).count();
    assert!(taken > 900 && taken < others.len());
    let mix = g.s.recipes.iter().position(|r| r.form == g.f(id::MIX)).unwrap() as i32;
    let has = |p: &Play| [reed, slip, sand, glaze].map(|i| p.count(me, i));
    assert_eq!((p.makeable(mix), p.make(mix), has(&p)), (1, 0, [9, 9, 9, 0]));
    p.give(me, others[0], -1);
    assert_eq!((p.make(mix), has(&p)), (1, [8, 7, 8, 2]));
}

/// The bench shows its own recipes in their order, one of them only since the potter's work was taken.
#[test]
fn a_bench_shows_what_can_be_made_there() {
    let g = small();
    let [me, bench, quest] = [id::ME, id::BENCH, id::QUEST].map(|i| g.f(i));
    let mut p = Play::new(&g.bytes).unwrap();
    p.enter(g.f(id::HALL));
    let offers = |p: &mut Play| (0..g.s.recipes.len()).filter(|&i| p.offered(i as i32) != 0).map(|i| g.s.forms[g.s.recipes[i].form as usize].id).collect::<Vec<_>>();
    assert!(offers(&mut p).is_empty(), "nowhere yet");
    p.activate(bench, me);
    assert_eq!((p.menu(), p.halted(), offers(&mut p)), (1077, true, vec![id::MIX_BLUE, id::MIX]));
    p.set_stage(quest, 10);
    assert_eq!(offers(&mut p), [id::MIX_BLUE, id::MIX, id::MIX_BACK]);
    p.close_menu();
    assert!(!p.halted());
}

/// 13.3: what is destroyed is used by nobody, neither by hand nor by a script.
#[test]
fn reeds_are_picked_once() {
    let mut g = small();
    let [me, reeds, reed, yard] = [id::ME, id::REEDS, id::REED, id::YARD].map(|i| g.f(i));
    let again = g.s.place(&call(n(), Some(reeds), "Activate", &[i32::from(me), 1]));
    let whole = g.s.place(&call(n(), Some(reeds), "SetDestroyed", &[0]));
    let mut p = Play::new(&g.s.bytes()).unwrap();
    p.enter(yard);
    for _ in 0..3 {
        p.activate(reeds, me);
        p.run(again, me);
        assert_eq!(p.count(me, reed), 2);
    }
    p.run(whole, me);
    p.activate(reeds, me);
    assert_eq!(p.count(me, reed), 4);
}

/// 13.3: what lies there and is destroyed cannot be taken up by hand, or a goal that waits for it to be hit waits for ever; a script that activates it is heard and can give it free.
#[test]
fn what_a_script_holds_fast_is_not_taken() {
    let mut g = small();
    let [me, potter, heap, coal, yard] = [id::ME, id::POTTER, id::COAL_HEAP, id::COAL, id::YARD].map(|i| g.f(i));
    let s = &mut g.s;
    let free = s.place(&call(call(n(), None, "SetDestroyed", &[0]), None, "Activate", &[]));
    let it = script(s, 0, 0, &[(Event::OnActivate, 0, free)]);
    let at = s.forms[heap as usize].index as usize;
    s.placed[at].instance = s.instance(it, heap);
    let (hold, by_script) = (s.place(&call(n(), Some(heap), "SetDestroyed", &[1])), s.place(&call(n(), Some(heap), "Activate", &[i32::from(me), 1])));
    let mut p = Play::new(&g.s.bytes()).unwrap();
    p.enter(yard);
    p.run(hold, me);
    for _ in 0..3 {
        p.activate(heap, me);
        p.frame();
        assert_eq!((p.count(me, coal), p.visible(heap)), (0, true));
    }
    p.run(by_script, potter);
    p.frame();
    assert_eq!((p.count(me, coal), p.visible(heap)), (3, false));
}

/// 10.22: what is found on somebody besides is there from their death on, and not before; a list that was changed already gets it then, once.
#[test]
fn the_dead_have_what_is_found_on_them() {
    let mut g = small();
    let [me, cat, reed, slip] = [id::ME, id::CAT, id::REED, id::SLIP].map(|i| g.f(i));
    let (first_item, items) = g.s.pairs(&[(reed, 3), (slip, 1)]);
    let found = g.s.define(0x7100, Kind::Thing, g.s.things.len());
    g.s.things.push(Thing { form: found, first_item, items, ..Default::default() });
    let place = g.s.forms[cat as usize].index as usize;
    g.s.placed[place].key = found;
    let has = |p: &Play| (p.count(cat, reed), p.count(cat, slip));
    for (touched, before) in [(false, (0, 0)), (true, (0, 2))] {
        let mut p = Play::new(&g.s.bytes()).unwrap();
        p.enter(g.f(id::YARD));
        if touched { p.give(cat, slip, 2); }
        assert_eq!(has(&p), before, "alive");
        p.kill(cat, me);
        assert_eq!(has(&p), (3, 1 + before.1), "dead");
        p.kill(cat, me);
        assert_eq!(p.give(cat, reed, -2), -2);
        assert_eq!((has(&p), p.faults()), ((1, 1 + before.1), 0), "searched");
    }
    // Who lies there dead from the beginning has it at once.
    g.s.placed[place].flags |= 4;
    assert_eq!(has(&Play::new(&g.s.bytes()).unwrap()), (3, 1));
    // The engine takes nothing else for it.
    g.s.placed[place].key = reed;
    assert!(check(&g.s.bytes()).is_err());
}

/// 10.23 (G4b): when HELD_MAX (1024), CHANGES (128) or PICKS (64) is full, nothing the player owns or picks up disappears silently.
#[test]
fn full_held_list_never_drops_player_or_world_items_silently() {
    let mut g = small();
    let [me, cat, reed, slip, sand] = [id::ME, id::CAT, id::REED, id::SLIP, id::SAND].map(|i| g.f(i));
    // Give the player 2 initial base items before HAS_OWN is set.
    let me_person = g.s.forms[g.s.placed[g.s.forms[me as usize].index as usize].base as usize].index as usize;
    let (first_item, items) = g.s.pairs(&[(reed, 3), (slip, 4)]);
    g.s.persons[me_person].first_item = first_item;
    g.s.persons[me_person].items = items;
    // Create 1050 distinct items and a loose world item.
    let mut others = vec![];
    for i in 0..1050u32 {
        let form = g.s.define(3000 + i, Kind::Item, g.s.items.len());
        g.s.items.push(Item { form, instance: NO_INSTANCE, ..Default::default() });
        others.push(form);
    }
    let world_item = g.s.define(4500, Kind::Placed, g.s.placed.len());
    let yard = g.f(id::YARD);
    g.s.placed.push(Placed { form: world_item, base: sand, place: yard, kind: 5, count: 1, instance: NO_INSTANCE, model: NO_BODY, ..Default::default() });
    let nothing = script(&mut g.s, 0, 0, &[]);
    let itself = g.s.instance(nothing, others[0]);
    let first = g.s.forms[others[0] as usize].index as usize;
    (g.s.items[first].instance, g.s.items[first].kind) = (itself, 2);
    g.s.wears.push(Wear { item: others[0], health: 100, covers: COVERS_BODY, costs: [1.0, 0.0], ..Default::default() });
    let mut p = Play::new(&g.s.bytes()).unwrap();
    p.enter(yard);
    // Fill HELD_MAX completely on `cat`, leaving `me` untouched (no HAS_OWN yet).
    let filled = others.iter().take_while(|&&i| p.give(cat, i, 1) == 1).count();
    assert_eq!(filled, 1024, "expected HELD_MAX = 1024, filled {filled}");
    let _ = p.orders();
    let faults_before = p.faults();
    // Try giving `me` a new item while HELD_MAX is full: `me`'s base items must ALL survive!
    assert_eq!(p.give(me, sand, 1), 0);
    assert_eq!((p.count(me, reed), p.count(me, slip)), (3, 4), "own() dropped player base items");
    assert!(p.faults() > faults_before, "faults must increment when full");
    let orders = p.orders();
    assert!(orders.iter().any(|o| o.what_to_do == 30 && o.what == 0), "expected Do::FULL(0) on give(), got {orders:?}");
    // Activating a world item while full must NOT mark it GONE!
    p.activate(world_item, me);
    assert!(p.visible(world_item) && p.flags(world_item) & 2 == 0, "world item vanished when HELD_MAX was full");
    let orders = p.orders();
    assert!(orders.iter().any(|o| o.what_to_do == 30 && o.what == 0), "expected Do::FULL(0) on world pickup");
    // A thing that gives itself to somebody (RemoveMe) stays where it is when there is no room for it.
    p.wear_out(cat, others[0], 40.0);
    p.call("RemoveMe", None, &[f32::from(me)], storycheck::For { me: 0, other: cat, instance: itself });
    assert_eq!((p.count(cat, others[0]), p.count(me, others[0])), (1, 0), "a script took it away and gave it to nobody");
    assert!((p.condition_of(cat, others[0]) - 0.6).abs() < 1e-4, "26.4: it came back as new");
    // CHANGES (128): values overflow cleanly with fault and Do::FULL(1).
    let mut extra_people = vec![];
    let mut g2 = small();
    let cat2 = g2.f(id::CAT);
    let yard2 = g2.f(id::YARD);
    let cat_base = g2.s.placed[g2.s.forms[cat2 as usize].index as usize].base;
    for i in 0..140u32 {
        let f = g2.s.define(5000 + i, Kind::Placed, g2.s.placed.len());
        g2.s.placed.push(Placed { form: f, base: cat_base, place: yard2, kind: 1, instance: NO_INSTANCE, model: NO_BODY, ..Default::default() });
        extra_people.push(f);
    }
    let mut p2 = Play::new(&g2.s.bytes()).unwrap();
    let faults_before = p2.faults();
    for &who in &extra_people {
        p2.set_value(who, 5, 7.0);
    }
    assert!(p2.faults() > faults_before, "CHANGES overflow must increment faults");
    let orders2 = p2.orders();
    assert!(orders2.iter().any(|o| o.what_to_do == 30 && o.what == 1), "expected Do::FULL(1) on CHANGES overflow, got {orders2:?}");
    // PICKS (64): picking > 64 regrowing plants increments faults and emits Do::FULL(2) without crashing.
    let mut g3 = small();
    let yard3 = g3.f(id::YARD);
    let me3 = g3.f(id::ME);
    let reeds3 = g3.f(id::REEDS);
    let reeds_base = g3.s.placed[g3.s.forms[reeds3 as usize].index as usize].base;
    let reeds_inst = g3.s.placed[g3.s.forms[reeds3 as usize].index as usize].instance;
    // What grows again is what hears that the place is as it was.
    let old = g3.s.scripts[g3.s.instances[usize::from(reeds_inst)].script as usize];
    let picked = g3.s.blocks[old.first_block as usize];
    let whole = g3.s.place(&call(n(), None, "SetDestroyed", &[0]));
    g3.s.instances[usize::from(reeds_inst)].script = script(&mut g3.s, old.kind, old.variables, &[(Event::OnActivate, picked.filter, picked.code), (Event::OnReset, 0, whole)]);
    let mut plants = vec![];
    for i in 0..70u32 {
        let f = g3.s.define(6000 + i, Kind::Placed, g3.s.placed.len());
        g3.s.placed.push(Placed { form: f, base: reeds_base, place: yard3, kind: 7, instance: reeds_inst, ..Default::default() });
        plants.push(f);
    }
    let mut p3 = Play::new(&g3.s.bytes()).unwrap();
    p3.enter(yard3);
    let f3 = p3.faults();
    for &plant in &plants {
        let destroy = For { me: plant, other: me3, instance: reeds_inst };
        p3.call("SetDestroyed", Some(plant), &[1.0], destroy);
    }
    assert!(p3.faults() > f3, "PICKS overflow must increment faults");
    let orders3 = p3.orders();
    assert!(orders3.iter().any(|o| o.what_to_do == 30 && o.what == 2), "expected Do::FULL(2) on PICKS overflow, got {orders3:?}");
}

/// 13.12: what was picked is whole again once one comes back after three days or more: not while one stays near by, and not earlier. Saves know it.
#[test]
fn picked_plants_grow_again_while_one_is_away() {
    let mut g = small();
    let [me, reeds, reed, yard, hall] = [id::ME, id::REEDS, id::REED, id::YARD, id::HALL].map(|i| g.f(i));
    let at = g.s.forms[g.f(id::DAYS) as usize].index;
    // Their script hears that the place is as it was.
    let s = &mut g.s;
    let instance = s.placed[s.forms[reeds as usize].index as usize].instance as usize;
    let old = s.scripts[s.instances[instance].script as usize];
    let picked = s.blocks[old.first_block as usize];
    let whole = s.place(&call(n(), None, "SetDestroyed", &[0]));
    s.instances[instance].script = script(s, old.kind, old.variables, &[(Event::OnActivate, picked.filter, picked.code), (Event::OnReset, 0, whole)]);
    assert_eq!((old.blocks, picked.event), (1, Event::OnActivate as u16));
    let bytes = g.s.bytes();
    let mut p = Play::new(&bytes).unwrap();
    let mut day = 1.0;
    let mut wait = |p: &mut Play, by: f32| {
        day += by;
        p.set_global(at.into(), day);
    };
    let more = |p: &mut Play| {
        let had = p.count(me, reed);
        p.activate(reeds, me);
        p.count(me, reed) - had
    };
    wait(&mut p, 0.0);
    p.enter(yard);
    assert_eq!((more(&mut p), more(&mut p)), (2, 0));
    wait(&mut p, 9.0);
    p.enter(yard);
    assert_eq!(more(&mut p), 0, "one was there all the time");
    p.enter(hall);
    wait(&mut p, 2.9);
    p.enter(yard);
    assert_eq!(more(&mut p), 0, "too early");
    p.enter(hall);
    let saved = p.save();
    let mut p = Play::new(&bytes).unwrap();
    p.load(&saved).unwrap();
    wait(&mut p, 1.5);
    p.enter(hall);
    wait(&mut p, 1.5);
    p.enter(yard);
    assert_eq!((more(&mut p), more(&mut p)), (2, 0), "grown again, once");
    p.enter(hall);
    wait(&mut p, 3.1);
    p.enter(yard);
    assert_eq!(more(&mut p), 2, "and again");
}

/// A gate between two places, one door on each side, both locked: with one lock for both (their flag 256), or each with its own.
fn gate(s: &mut Story, places: [Form; 2], one: bool) -> [Form; 2] {
    let first = s.placed.len();
    let doors = [0x900, 0x901].map(|id| s.define(id, Kind::Placed, first + id as usize - 0x900));
    for i in 0..2 {
        let (flags, link) = (if one { LOCKED | 256 } else { LOCKED }, doors[1 - i]);
        let (place, other) = (places[i], places[1 - i]);
        s.placed.push(Placed { form: doors[i], place, other, instance: NO_INSTANCE, flags, kind: 4, count: 1, link, model: NO_BODY, ..Default::default() });
    }
    doors
}
const LOCKED: u16 = 8;

/// 13.5: a script that opens a door from one side opens it from the other: whoever goes in can come out. The same for locking it.
#[test]
fn both_sides_of_a_door_have_one_lock() {
    for one in [true, false] {
        let mut g = small();
        let [me, tile, hall, yard] = [id::ME, id::TILE, id::HALL, id::YARD].map(|i| g.f(i));
        let doors = gate(&mut g.s, [yard, hall], one);
        let calls = doors.map(|on| ["Unlock", "Lock"].map(|f| g.s.place(&call(n(), Some(on), f, &[]))));
        let asks = doors.map(|on| {
            let one_more = n().int(me.into()).int(tile.into()).int(on.into()).call("GetLinkedRef", 0, true).int(1).op(Op::Add);
            g.s.place(&one_more.call("AddItem", 2, true).op(Op::Pop))
        });
        let mut p = Play::new(&g.s.bytes()).unwrap();
        p.enter(yard);
        let locked = |p: &Play| doors.map(|f| p.flags(f) & i32::from(LOCKED) != 0);
        assert_eq!(locked(&p), [true; 2]);
        for (side, [unlock, lock]) in calls.into_iter().enumerate() {
            p.run(unlock, me);
            assert_eq!(locked(&p), [0, 1].map(|i| i != side && !one));
            p.run(lock, me);
            assert_eq!(locked(&p), [true; 2]);
        }
        for a in asks {
            p.run(a, me);
        }
        // The other side is nothing that the game's files link to it; a link of theirs is no other side.
        assert_eq!(p.count(me, tile), if one { 2 } else { 2 + i32::from(doors[0]) + i32::from(doors[1]) });
    }
}

/// A lock with one side only, or with two that do not agree, is refused.
#[test]
fn locks_are_checked() {
    let mut g = small();
    let [hall, yard] = [id::HALL, id::YARD].map(|i| g.f(i));
    let doors = gate(&mut g.s, [yard, hall], true).map(|f| g.s.forms[f as usize].index as usize);
    check(&g.s.bytes()).unwrap();
    let spoilt: [fn(&mut Placed); 4] = [|d| d.link = 0, |d| d.flags = LOCKED, |d| d.flags &= !LOCKED, |d| d.kind = 7];
    for spoil in spoilt {
        for d in doors {
            let before = g.s.placed[d];
            spoil(&mut g.s.placed[d]);
            assert!(check(&g.s.bytes()).is_err());
            g.s.placed[d] = before;
        }
    }
    // A third door that calls one of the two its other side.
    let two = g.s.placed[doors[0]];
    let form = g.s.define(0x902, Kind::Placed, g.s.placed.len());
    g.s.placed.push(Placed { form, flags: 0, link: 0, ..two });
    check(&g.s.bytes()).unwrap();
    *g.s.placed.last_mut().unwrap() = Placed { form, ..two };
    assert!(check(&g.s.bytes()).is_err());
}

/// A thing that takes itself away: one of it is gone, or with whom it says, and the rest of its script is not run.
#[test]
fn a_thing_takes_itself_away() {
    for to_her in [false, true] {
        let mut g = small();
        let [me, potter, tile, slip] = [id::ME, id::POTTER, id::TILE, id::SLIP].map(|i| g.f(i));
        let whom = [i32::from(potter)];
        let away = call(n(), None, "RemoveMe", if to_her { &whom } else { &[] });
        let code = g.s.place(&call(away, Some(me), "AddItem", &[i32::from(slip), 1]));
        let script = script(&mut g.s, 0, 0, &[(Event::OnEquip, 0, code)]);
        let instance = g.s.instance(script, tile);
        let i = g.s.forms[tile as usize].index as usize;
        (g.s.items[i].instance, g.s.items[i].kind) = (instance, 2);
        let mut p = Play::new(&g.s.bytes()).unwrap();
        p.enter(g.f(id::HALL));
        p.give(me, tile, 3);
        p.use_item(tile);
        assert_eq!((p.count(me, tile), p.count(potter, tile), p.count(me, slip)), (2, i32::from(to_her), 0));
    }
}

#[test]
fn regions_are_checked() {
    let square = vec![vec![[0.0, 0.0], [64.0, 0.0], [64.0, 64.0], [0.0, 64.0]]];
    let make = |spoil: fn(&mut Story, usize)| {
        let mut s = small().s;
        let world = s.define(7001, Kind::World, 0);
        let r = s.region(7002, world, &square);
        let at = s.forms[r as usize].index as usize;
        spoil(&mut s, at);
        check(&s.bytes())
    };
    assert_eq!(make(|_, _| ()), Ok(()));
    let outside = Err("a region outside".to_string());
    assert_eq!(make(|s, at| s.links[at + 1] = 2), outside);
    assert_eq!(make(|s, at| s.links[at + 2] = 5), outside);
    assert_eq!(make(|s, at| s.links.truncate(at + 1)), outside);
    assert!(make(|s, at| s.links[at] = s.known_form(id::HALL).unwrap()).is_err());
}

/// A file whose recipe takes nothing of something, or something that is no item, is refused.
#[test]
fn recipes_are_checked() {
    let g = small();
    check(&g.bytes).unwrap();
    let first = g.s.recipes[0].first as usize;
    for (at, to) in [(first, 0), (first, g.f(id::KILN)), (first + 1, 0)] {
        let mut s = small().s;
        s.links[at] = to;
        assert!(check(&s.bytes()).is_err());
    }
    let mut s = small().s;
    s.recipes[1].first = s.links.len() as u16 - 1;
    assert!(check(&s.bytes()).is_err());
}

/// 20.1: a lock opens with its key, which is not used up, or once it was picked, on both sides and for good; and with nothing else.
#[test]
fn a_lock_opens_with_its_key_or_by_work() {
    let mut g = small();
    let [me, pin, key, till, hall, yard] = [id::ME, id::PIN, id::KEY, id::TILL, id::HALL, id::YARD].map(|i| g.f(i));
    let doors = gate(&mut g.s, [yard, hall], true);
    for d in doors {
        let d = g.s.forms[d as usize].index as usize;
        (g.s.placed[d].key, g.s.placed[d].lock) = (key, 50);
    }
    let bytes = g.s.bytes();
    let start = || {
        let mut p = Play::new(&bytes).unwrap();
        p.enter(yard);
        p
    };
    let shut = |p: &Play, f: Form| p.flags(f) & i32::from(LOCKED) != 0;
    const LOCKPICK: i32 = 36;
    let mut p = start();
    for (skill, pins, why) in [(49.0, 5, 2), (50.0, 0, 3), (50.0, 1, 4), (100.0, 9, 4)] {
        p.set_value(me, LOCKPICK, skill);
        p.give(me, pin, pins - p.count(me, pin));
        p.activate(doors[0], me);
        assert_eq!((p.shut(doors[0]), shut(&p, doors[0])), (why, true), "{skill} and {pins} pins");
        if why != 4 {
            p.picked(doors[0]);
            assert!(shut(&p, doors[0]), "nobody can have picked it");
        }
    }
    let (before, pins) = (p.value(me, 24), p.count(me, pin));
    p.picked(doors[1]);
    assert_eq!((shut(&p, doors[0]), shut(&p, doors[1])), (false, false), "one lock, two sides");
    assert_eq!((p.value(me, 24) - before, p.count(me, pin)), (40.0, pins), "an average lock");
    p.picked(doors[0]);
    assert_eq!(p.value(me, 24) - before, 40.0, "once");
    let kept = p.save();
    let mut q = start();
    assert!(shut(&q, doors[0]));
    q.load(&kept).unwrap();
    assert!(!shut(&q, doors[0]) && !shut(&q, doors[1]) && shut(&q, till), "and it stays so");

    let mut p = start();
    p.set_value(me, LOCKPICK, 0.0);
    p.give(me, key, 1);
    let before = p.value(me, 24);
    p.activate(doors[1], me);
    assert_eq!((shut(&p, doors[0]), shut(&p, doors[1]), shut(&p, till), p.count(me, key)), (false, false, true, 1));
    assert_eq!(p.value(me, 24), before, "nothing to learn from it");
    p.give(me, key, -1);
    assert_eq!(p.shut(doors[0]), 0, "for good");
}

/// Level 255 asks for the key whatever one can.
#[test]
fn some_locks_have_only_a_key() {
    let mut g = small();
    let [me, till, hall] = [id::ME, id::TILL, id::HALL].map(|i| g.f(i));
    let i = g.s.forms[till as usize].index as usize;
    g.s.placed[i].lock = 255;
    let mut p = Play::new(&g.s.bytes()).unwrap();
    p.enter(hall);
    p.set_value(me, 36, 100.0);
    p.activate(till, me);
    p.picked(till);
    assert_eq!((p.shut(till), p.flags(till) & 8), (1, 8));
}

/// 20.6: a terminal lets in who has the skill; an entry does what it says to the terminal's own things, answers, and leads back.
#[test]
fn a_terminal_does_what_it_says() {
    let mut g = small();
    let [me, till, ledger, page, paid, hall] = [id::ME, id::TILL, id::LEDGER, id::PAGE, id::PAID, id::HALL].map(|i| g.f(i));
    let i = g.s.forms[ledger as usize].index as usize;
    g.s.placed[i].lock = 25;
    let mut p = Play::new(&g.s.bytes()).unwrap();
    p.enter(hall);
    p.set_value(me, 40, 24.0);
    p.activate(ledger, me);
    assert_eq!((p.message(), p.shut(ledger)), (0, 2));
    p.set_value(me, 40, 25.0);
    p.activate(ledger, me);
    assert_eq!(p.message(), i32::from(page));
    p.press(1);
    p.close_menu();
    assert_eq!((p.message(), p.shut(till)), (0, 4), "it was only looked at");
    p.activate(ledger, me);
    p.press(0);
    p.close_menu();
    assert_eq!((p.message(), p.shut(till)), (i32::from(paid), 0));
    p.press(0);
    p.close_menu();
    assert_eq!(p.message(), i32::from(page));
    p.press(1);
    p.close_menu();
    assert_eq!((p.message(), p.menu(), p.faults()), (0, 0, 0));
}

/// 21.5: how much of what a trait does has a meaning here, which is what its page says; and one that changes the player's own numbers.
#[test]
fn a_choice_says_what_it_does_here() {
    let mut g = small();
    let list = g.s.define(5900, Kind::List, g.s.lists.len());
    g.s.lists.push(ListEntry::default());
    let mut perk = |effects: &[(u16, i16)], points: &[u8], list: Form, asked: u16| {
        let form = g.s.define(5000 + g.s.perks.len() as u32, Kind::Perk, g.s.perks.len());
        let first_effect = g.s.effects.len() as u16;
        g.s.effects.extend(effects.iter().map(|&(value, amount)| Effect { value, amount }));
        g.s.perks.push(Perk { form, first_effect, effects: effects.len() as u16, asked, ..Default::default() });
        g.s.odds.extend(points.iter().map(|&point| Odd { perk: form, point, doing: 3, list, number: 2.0, ..Default::default() }));
        form
    };
    let (action, throws, fast) = (perk(&[(12, 10)], &[40], 0, 0), perk(&[], &[59], list, 0), perk(&[], &[43, 40], 0, 0));
    let (weak, told, nothing) = (perk(&[(6, -1)], &[], 0, 0), perk(&[], &[], 0, 1), perk(&[], &[], 0, 0));
    let me = g.f(id::ME);
    let mut p = Play::new(&g.s.bytes()).unwrap();
    p.enter(g.f(id::HALL));
    assert_eq!([action, throws, nothing, fast, weak, told].map(|f| p.use_of(f)), [0, 2, 0, 1, 2, 2]);
    // Of all points where odds may count, these are asked.
    let asked = [0, 2, 9, 10, 34, 37, 38, 43, 47, 55, 56, 58, 59, 68];
    let mut one = small();
    let form = one.s.define(5100, Kind::Perk, one.s.perks.len());
    one.s.perks.push(Perk { form, ..Default::default() });
    one.s.odds.push(Odd { perk: form, doing: 3, number: 2.0, ..Default::default() });
    for point in 0..=255 {
        one.s.odds.last_mut().unwrap().point = point;
        assert_eq!(Play::new(&one.s.bytes()).unwrap().use_of(form), if asked.contains(&point) { 2 } else { 0 }, "point {point}");
    }
    // With aimed fire on the disc action points mean something, and so do its chance and its cost.
    p.aims(1);
    assert_eq!([action, throws, nothing, fast, weak, told].map(|f| p.use_of(f)), [2, 2, 0, 2, 2, 2]);
    for point in 0..=255 {
        one.s.odds.last_mut().unwrap().point = point;
        let mut p = Play::new(&one.s.bytes()).unwrap();
        p.aims(1);
        assert_eq!(p.use_of(form), if asked.contains(&point) || point == 6 || point == 8 || point == 40 { 2 } else { 0 }, "point {point}");
    }
    let before = p.value(me, 6);
    p.set_perk(weak, 1);
    assert_eq!((p.value(me, 6), p.odds(43, 0)), (before - 1.0, (1.0, 0.0)));
    p.set_perk(weak, 0);
    p.set_perk(fast, 1);
    p.set_perk(throws, 1);
    assert_eq!((p.value(me, 6), p.odds(43, 0)), (before, (2.0, 0.0)));
    // A damaged file is refused.
    let odd = g.s.odds[0];
    for bad in [Odd { doing: 0, ..odd }, Odd { doing: 4, ..odd }, Odd { perk: list, ..odd }, Odd { list: odd.perk, ..odd }, Odd { number: f32::NAN, ..odd }] {
        g.s.odds[0] = bad;
        assert!(check(&g.s.bytes()).is_err(), "{bad:?}");
    }
    g.s.odds[0] = odd;
    assert_eq!(check(&g.s.bytes()), Ok(()));
    let doses = g.s.doses.len() as u16;
    g.s.items[0].doses = 1;
    g.s.items[0].first_dose = doses;
    assert!(check(&g.s.bytes()).is_err(), "a dose that is not there");
}

/// 21.2: each part of an aid has a condition of its own, as the usual healing item has one for each way to play.
#[test]
fn an_aid_gives_what_its_conditions_allow() {
    let mut g = small();
    let ask = |g: &mut Small, hard: i32| g.s.place(&Piece::new().call("IsHardcore", 0, false).int(hard).op(Op::Eq));
    let (soft, hard) = (ask(&mut g, 0), ask(&mut g, 1));
    let harden = g.s.place(&Piece::new().int(1).call("SetHardcore", 1, false).op(Op::Pop));
    let first_dose = g.s.doses.len() as u16;
    g.s.doses.extend([Dose { amount: 30, value: 16, condition: soft, ..Default::default() }, Dose { amount: 5, seconds: 6, value: 16, condition: hard, ..Default::default() }]);
    let form = g.s.define(5950, Kind::Item, g.s.items.len());
    g.s.items.push(Item { form, kind: 3, first_dose, doses: 2, aid: 2, instance: NO_INSTANCE, ..Default::default() });
    let me = g.f(id::ME);
    let mut p = Play::new(&g.s.bytes()).unwrap();
    p.enter(g.f(id::HALL));
    p.set_value(me, 37, 17.0);
    assert_eq!(p.heals(form), 40.0, "30 at a skill of 17");
    p.give(me, form, 1);
    p.hurt(me, 50.0, 0);
    let before = p.value(me, 16);
    p.use_item(form);
    assert_eq!(p.value(me, 16), before + 40.0);
    p.run(harden, me);
    assert_eq!(p.heals(form), 36.0, "6 in each of 6 seconds");
}

/// Slip, sand and `others` count how often anybody came by them, and how often the player did, whose script does `more` then.
fn hears_of_being_taken(others: usize, more: impl Fn(&Small) -> Piece) -> (Small, Vec<Form>) {
    let mut g = small();
    let me = g.f(id::ME);
    let count = |i: i32| n().with(Op::GetOwn, i).int(1).op(Op::Add).with(Op::SetOwn, i);
    let anybody = g.s.place(&count(0));
    let mut mine = count(1);
    mine.append(&more(&g));
    let mine = g.s.place(&mine);
    let hears = script(&mut g.s, 0, 2, &[(Event::OnAdd, 0, anybody), (Event::OnAdd, me, mine)]);
    let mut items = vec![g.f(id::SLIP), g.f(id::SAND)];
    for i in 0..others {
        let form = g.s.define(2000 + i as u32, Kind::Item, g.s.items.len());
        g.s.items.push(Item { form, value: 1, sold_as: 128, instance: NO_INSTANCE, ..Default::default() });
        items.push(form);
    }
    for &item in &items {
        let instance = g.s.instance(hears, item);
        let i = g.s.forms[item as usize].index as usize;
        g.s.items[i].instance = instance;
    }
    (g, items)
}
fn heard(g: &Small, p: &Play, item: Form) -> (f32, f32) {
    let first = g.s.instances.iter().find(|n| n.owner == item).unwrap().first_variable;
    (p.variable(first), p.variable(first + 1))
}

/// 13.13: a thing's script hears of it once for each time that somebody comes by it, whoever that is, however many pieces come and in whichever way.
#[test]
fn a_thing_hears_once_when_somebody_comes_by_it() {
    let (mut g, items) = hears_of_being_taken(130, |_| n());
    let (slip, sand) = (items[0], items[1]);
    let [me, potter, hall, shelf, stock, glazes, coal] = [id::ME, id::POTTER, id::HALL, id::SHELF, id::STOCK, id::GLAZES, id::COAL].map(|i| g.f(i));
    let list = g.s.define(1990, Kind::List, g.s.lists.len());
    let (first, count) = g.s.links([slip, sand]);
    g.s.lists.push(ListEntry { first, count: count as _, ..Default::default() });
    let mut code = |on: Form, name: &str, a: &[i32]| g.s.place(&call(n(), Some(on), name, a));
    let to_me = code(me, "AddItem", &[slip.into(), 3]);
    let to_her = code(potter, "AddItem", &[slip.into(), 2]);
    let both = code(me, "AddItem", &[list.into(), 1]);
    let gone = code(me, "RemoveItem", &[slip.into(), 1]);
    let all = code(shelf, "RemoveAllItems", &[me.into()]);
    let away = code(me, "RemoveAllItems", &[]);
    let sells = code(potter, "ShowBarterMenu", &[0]);
    let mixes = code(me, "ShowRecipeMenu", &[glazes.into()]);
    let bytes = g.s.bytes();
    let mut p = Play::new(&bytes).unwrap();
    p.enter(hall);
    let both_heard = |p: &Play| (heard(&g, p, slip), heard(&g, p, sand));
    p.run(to_me, me);
    assert_eq!(both_heard(&p), ((1.0, 1.0), (0.0, 0.0)), "three pieces at once");
    p.run(to_her, me);
    assert_eq!(both_heard(&p), ((2.0, 1.0), (0.0, 0.0)), "she is not the player");
    p.run(both, me);
    p.run(gone, me);
    assert_eq!(both_heard(&p), ((3.0, 2.0), (1.0, 1.0)), "a list; what is taken away is not heard of");
    // More kinds at once than can wait for the next picture.
    for &i in &items[2..] {
        p.give(shelf, i, 2);
    }
    p.orders();
    p.run(all, me);
    p.orders();
    assert_eq!(both_heard(&p), ((4.0, 3.0), (2.0, 2.0)));
    assert!(items[2..].iter().all(|&i| heard(&g, &p, i) == (1.0, 1.0) && p.count(me, i) == 2));
    p.run(away, me);
    p.give(me, coal, 500);
    p.give(stock, slip, 5);
    p.run(sells, potter);
    assert_eq!(p.trade(&[(slip, 4)], &[]).0, 0);
    assert_eq!(p.trade(&[], &[(slip, 4)]).0, 0);
    assert_eq!(both_heard(&p), ((5.0, 4.0), (2.0, 2.0)), "bought, and sold again");
    p.close_menu();
    p.set_stage(g.f(id::QUEST), 10);
    p.give(me, g.f(id::GLAZE), 2);
    p.run(mixes, me);
    let back = g.s.recipes.iter().position(|r| r.form == g.f(id::MIX_BACK)).unwrap();
    assert_eq!(p.make(back as i32), 1);
    assert_eq!(both_heard(&p), ((6.0, 5.0), (3.0, 3.0)), "made, slip twice in one recipe");
    assert_eq!(p.faults(), 0);
}

/// 13.13 and 27.1: what was put down and is taken up again is heard of at once, whether all of it fits into the bag or not.
#[test]
fn what_is_taken_up_from_the_ground_is_heard_of() {
    let (g, items) = hears_of_being_taken(0, |_| n());
    let (me, slip) = (g.f(id::ME), items[0]);
    for (more, stays) in [(0, 0), (65_534, 2)] {
        let mut p = Play::new(&g.s.bytes()).unwrap();
        p.enter(g.f(id::HALL));
        p.stands(true);
        p.give(me, slip, 3);
        assert_eq!((p.lay(slip, 3), p.count(me, slip)), (3, 0));
        p.give(me, slip, more);
        assert_eq!(heard(&g, &p, slip), (0.0, 0.0), "what the test gives nobody hears of");
        assert!(p.take_laid(0));
        assert_eq!((heard(&g, &p, slip), p.count(me, slip)), ((1.0, 1.0), more + 3 - stays));
        assert_eq!((p.laid().len(), p.faults()), (usize::from(stays > 0), 0));
    }
}

/// 13.13 when the script of a thing gives something itself: what it gives is heard of too, and one that gives itself comes to an end.
#[test]
fn what_a_taken_thing_brings_is_heard_of_too() {
    // As a box of cards: whoever comes by any of them gets all that lies on the shelf, and those are heard of as well, each once.
    let (mut g, items) = hears_of_being_taken(60, |g| call(n(), Some(g.f(id::SHELF)), "RemoveAllItems", &[g.f(id::ME).into()]));
    let [me, shelf, hall] = [id::ME, id::SHELF, id::HALL].map(|i| g.f(i));
    let gives = g.s.place(&call(n(), Some(me), "AddItem", &[items[2].into(), 1]));
    let mut p = Play::new(&g.s.bytes()).unwrap();
    p.enter(hall);
    for &i in &items[3..] {
        p.give(shelf, i, 1);
    }
    p.orders();
    p.run(gives, me);
    for &i in &items {
        assert_eq!(heard(&g, &p, i), (1.0, 1.0));
    }
    assert_eq!(p.faults(), 0);

    for twice in [false, true] {
        let (mut g, items) = hears_of_being_taken(0, |g| {
            let slip = [g.f(id::SLIP).into(), 1];
            let one = call(n(), Some(g.f(id::ME)), "AddItem", &slip);
            if twice { call(one, Some(g.f(id::ME)), "AddItem", &slip) } else { one }
        });
        let gives = g.s.place(&call(n(), Some(me), "AddItem", &[items[0].into(), 1]));
        let mut p = Play::new(&g.s.bytes()).unwrap();
        p.enter(hall);
        p.run(gives, me);
        let has = p.count(me, items[0]);
        assert!(has > 1 && (twice || has < 40) && p.faults() > 0, "{has}");
        until(&mut p, 2.0, |p| p.variable(g.var(id::QUEST, 1)) == 1.0);
    }
}

/// Two at the kiln: the potter begins, the cat's keeper answers. Topic by topic what is said, which topics it leads to, and whether it is a goodbye.
struct Chat {
    p: Play,
    her: Form,
    him: Form,
    me: Form,
    begins: Code,
    g: Small,
}
const FIRST: u32 = 2100;
fn chat(topics: &[(&[&[u32]], u16)]) -> Chat {
    let mut g = small();
    let [me, her, him] = [id::ME, id::POTTER, id::CAT].map(|i| g.f(i));
    let i = g.s.forms[him as usize].index as usize;
    g.s.placed[i].flags = 0;
    let quest = g.f(id::QUEST);
    let forms: Vec<Form> = (0..topics.len() as u32).map(|i| g.s.form(FIRST + i)).collect();
    let mut number = 3000;
    for (i, (lines, flags)) in topics.iter().enumerate() {
        let first_line = g.s.order.len() as u16;
        for choices in *lines {
            let choices: Vec<Form> = choices.iter().map(|&c| forms[c as usize]).collect();
            let line = Lines { s: &mut g.s, quest }.add(number, forms[i], Said { flags: *flags, says: &["So it is."], choices: &choices, ..Default::default() });
            g.s.lines[line as usize].kind = 1;
            g.s.order.push(line);
            number += 1;
        }
        g.s.define(FIRST + i as u32, Kind::Topic, g.s.topics.len());
        g.s.topics.push(Topic { form: forms[i], priority: 50.0, first_line, lines: lines.len() as u16, kind: 1, ..Default::default() });
    }
    let begins = g.s.place(&call(n(), Some(her), "StartConversation", &[him.into(), forms.first().copied().unwrap_or(0).into()]));
    let mut p = Play::new(&g.s.bytes()).unwrap();
    p.enter(g.f(id::HALL));
    p.set_variable(g.var(id::QUEST, 1), 1.0); // she does not call the player
    p.run(begins, me);
    Chat { p, her, him, me, begins, g }
}
impl Chat {
    /// Who said something, in order.
    fn heard(&self) -> Vec<Form> {
        told(&self.p, "line_started").map(|s| s.a as Form).collect()
    }
    fn over(&mut self) -> bool {
        run(&mut self.p, 0.5);
        told(&self.p, "line_started").count() == told(&self.p, "line_ended").count() + told(&self.p, "line_cut").count()
    }
}

/// 13.14: what a line between two people leads on to is said by the other, by turns, until there is nothing more to say.
#[test]
fn two_people_talk_by_turns() {
    let mut c = chat(&[(&[&[1]], 0), (&[&[2]], 0), (&[&[]], 0)]);
    run(&mut c.p, 20.0);
    assert_eq!(c.heard(), [c.her, c.him, c.her]);
    assert!(c.over() && c.p.talker() == 0 && !c.p.halted(), "the player has nothing to do with it");
    assert_eq!(c.p.flags(c.her) & 2048, 0, "nor has she talked with the player");
    // A goodbye ends it, but not one that leads on.
    let mut c = chat(&[(&[&[1]], GOODBYE), (&[&[]], GOODBYE)]);
    run(&mut c.p, 20.0);
    assert_eq!(c.heard(), [c.her, c.him]);
    // No topic comes twice, so that nobody goes on for ever.
    let mut c = chat(&[(&[&[1]], 0), (&[&[0, 1]], 0)]);
    run(&mut c.p, 60.0);
    assert_eq!(c.heard(), [c.her, c.him]);
    assert!(c.over());
    // Lines that name each other as what follows come to an end too, by turns.
    let mut c = chat(&[(&[&[]], 0), (&[&[]], 0)]);
    let lines: Vec<Form> = [3000, 3001].map(|i| c.g.f(i)).into();
    for (i, follows) in [(0, lines[1]), (1, lines[0])] {
        let (first, _) = c.g.s.links([follows]);
        let l = c.g.s.lines.iter_mut().find(|l| l.form == lines[i]).unwrap();
        (l.first_link, l.follows) = (first, 1);
    }
    let mut p = Play::new(&c.g.s.bytes()).unwrap();
    p.enter(c.g.f(id::HALL));
    p.set_variable(c.g.var(id::QUEST, 1), 1.0);
    p.run(c.begins, c.me);
    c.p = p;
    run(&mut c.p, 60.0);
    let heard = c.heard();
    assert!(heard.len() == 12 && heard.chunks(2).all(|two| two == [c.her, c.him]) && c.over(), "{heard:?}");
    // Of several topics one, and each of them sometimes.
    let mut c = chat(&[(&[&[1, 2]], 0), (&[&[]], 0), (&[&[]], 0)]);
    let mut seen = [0; 2];
    for _ in 0..40 {
        run(&mut c.p, 9.0);
        let last = told(&c.p, "line_started").next_back().unwrap().b as usize;
        seen[c.g.s.forms[last].id as usize - 3001] += 1;
        c.p.run(c.begins, c.me);
    }
    assert!(seen[0] > 8 && seen[1] > 8, "{seen:?}");
}

/// 13.14: and it ends when one of them dies, is taken away, or is talked to by the player, whoever is speaking just then.
#[test]
fn a_talk_of_two_ends_when_one_is_gone() {
    let long: Vec<Vec<u32>> = (1..=8).map(|i| vec![i]).collect();
    let topics: Vec<Vec<&[u32]>> = long.iter().map(|c| vec![&c[..]]).chain([vec![&[][..]]]).collect();
    let topics: Vec<(&[&[u32]], u16)> = topics.iter().map(|t| (&t[..], 0)).collect();
    let mut all = chat(&topics);
    run(&mut all.p, 40.0);
    assert_eq!(all.heard().len(), 9);
    for lines in 1..5 {
        for what in 0..3 {
            for hers in [false, true] {
                let mut c = chat(&topics);
                until(&mut c.p, 20.0, |p| told(p, "line_started").count() == lines);
                run(&mut c.p, 0.3);
                let one = if hers { c.her } else { c.him };
                match what {
                    0 => c.p.kill(one, 0),
                    1 => c.p.show(one, 0),
                    _ => {
                        assert!(c.p.talk_to(one, c.g.f(id::WORK)));
                        until(&mut c.p, 9.0, |p| p.talker() == 0);
                    }
                }
                run(&mut c.p, 20.0);
                let said = c.heard().len() - usize::from(what == 2);
                assert_eq!(said, lines, "{lines} {what} {hers}: {:?}", c.p.steps());
                assert!(c.over());
                assert_eq!(c.p.faults(), 0);
            }
        }
    }
}

/// 39.4: looking ahead for CIRCLE's way out changes nothing. Once a line begins, the answers that would come after it are made for a
/// copy of the talk. Where one of them is a line by chance, a number is drawn to choose it, and that number is given back with the
/// count of runs: so the line of chance that is offered after her greeting is the one the dice give first, which is the one she says
/// when she is asked for it at once and nobody has looked. Her greeting is made to offer her call, which has two lines by chance.
#[test]
fn looking_ahead_draws_no_number_that_stays_drawn() {
    let mut g = small();
    let (greet, calls) = (g.f(id::GREET), g.f(id::CALL));
    let by_chance = [106, 107].map(|id| g.f(id));
    let (first, many) = g.s.links([calls]);
    let hello = g.s.lines.iter_mut().find(|l| l.topic == greet && l.choices == 2).unwrap();
    (hello.first_link, hello.choices) = (first, many as u8);
    g.bytes = g.s.bytes();
    let asked = |topic: Form| {
        let mut p = Play::new(&g.bytes).unwrap();
        p.enter(g.f(id::HALL));
        p.set_variable(g.var(id::QUEST, 1), 1.0); // she does not call the player
        assert!(p.talk_to(g.f(id::POTTER), topic));
        p
    };
    // Asked for at once: nobody looked before it, so the dice give their first number to it.
    let at_once = asked(calls);
    let said = told(&at_once, "line_started").next().unwrap().b as Form;
    assert!(by_chance.contains(&said) && at_once.faults() == 0, "{said}");
    // After her greeting, which looked ahead to its answers before it was said.
    let mut after = asked(greet);
    until(&mut after, 9.0, |p| p.speaking() == 0 && p.talker() != 0);
    let offered = after.answers().into_iter().find(|a| a.0 == calls).map(|a| a.1).expect("her call is offered");
    assert_eq!(offered, said, "a number was drawn for the look ahead, and not given back");
    assert_eq!(after.faults(), 0);
}

/// 13.15: a weapon with a script of its own hears whom it hit, after the one who was hit, whether that is somebody or a thing.
#[test]
fn a_weapon_hears_whom_it_hit() {
    let mut g = small();
    let [me, potter, kiln, tile] = [id::ME, id::POTTER, id::KILN, id::TILE].map(|i| g.f(i));
    let stage = |g: &mut Small, by: i32| g.s.place(&n().with(Op::GetOwn, 0).int(by).op(Op::Mul).call("GetActionRef", 0, false).op(Op::Add).with(Op::SetOwn, 0));
    let hits = stage(&mut g, 10);
    let hears = script(&mut g.s, 0, 1, &[(Event::OnHit, potter, hits)]);
    let instance = g.s.instance(hears, tile);
    let i = g.s.forms[tile as usize].index as usize;
    g.s.items[i].instance = instance;
    let bytes = g.s.bytes();
    let mut p = Play::new(&bytes).unwrap();
    p.enter(g.f(id::HALL));
    let heard = |p: &Play| p.variable(g.var(id::TILE, 0));
    p.hurt_with(kiln, 0.0, me, tile);
    p.hurt_with(me, 1.0, potter, tile);
    p.hurt(potter, 1.0, me);
    assert_eq!(heard(&p), 0.0, "not whom it waits for, or not by it");
    p.hurt_with(potter, 1.0, me, tile);
    assert_eq!(heard(&p), f32::from(me));
    p.hurt_with(potter, 1000.0, me, tile);
    assert_eq!(heard(&p), f32::from(me) * 11.0, "also when it kills");
}

/// 13.15: a weapon can ask who that was, although its script runs for nobody.
#[test]
fn a_weapon_can_ask_whom_it_hit() {
    let mut g = small();
    let [me, potter, kiln, tile] = [id::ME, id::POTTER, id::KILN, id::TILE].map(|i| g.f(i));
    let asks = g.s.place(&n().call("GetOwnerLastTarget", 0, false).with(Op::SetOwn, 0));
    let hears = script(&mut g.s, 0, 1, &[(Event::OnHit, 0, asks)]);
    let instance = g.s.instance(hears, tile);
    let i = g.s.forms[tile as usize].index as usize;
    g.s.items[i].instance = instance;
    let bytes = g.s.bytes();
    let mut p = Play::new(&bytes).unwrap();
    p.enter(g.f(id::HALL));
    for (who, by) in [(potter, me), (kiln, me), (me, potter)] {
        p.hurt_with(who, 0.0, by, tile);
        assert_eq!(p.variable(g.var(id::TILE, 0)), f32::from(who));
    }
}

/// 13.16: who belongs to which group, with which rank, is what scripts said last, or the file where none said anything, also in a saved game.
#[test]
fn groups_and_ranks_are_what_was_said_last() {
    let mut g = small();
    let groups: Vec<Form> = (0..4).map(|i| g.s.define(2200 + i, Kind::Faction, i as usize)).collect();
    let who = [id::ME, id::POTTER, id::CAT].map(|i| g.f(i));
    let (first, count) = g.s.links([groups[0], groups[2]]);
    let kind = g.f(id::POTTER_KIND);
    let her = g.s.persons.iter_mut().find(|p| p.form == kind).unwrap();
    (her.first_faction, her.factions) = (first, count as _);
    // By person, group and what is done; by group what is asked.
    let mut does = vec![];
    for (w, &person) in who.iter().enumerate() {
        for (k, &group) in groups.iter().enumerate() {
            for (name, rank) in [("AddToFaction", 0), ("AddToFaction", 3), ("SetFactionRank", 1), ("RemoveFromFaction", -1)] {
                let all = [i32::from(group), rank];
                let code = g.s.place(&call(n(), Some(person), name, &all[..if rank < 0 { 1 } else { 2 }]));
                does.push((w, k, rank, code));
            }
        }
    }
    let member: Vec<Code> = groups.iter().map(|&k| g.s.place(&n().int(k.into()).call("GetInFaction", 1, false))).collect();
    let ranks: Vec<Vec<Code>> = groups.iter().map(|&k| (-1..5).map(|r| g.s.place(&n().int(k.into()).call("GetFactionRank", 1, false).int(r).op(Op::Eq))).collect()).collect();
    let mut p = Play::new(&g.s.bytes()).unwrap();
    let mut is = [[-1; 4]; 3];
    (is[1][0], is[1][2]) = (0, 0);
    let mut dice = Dice(5);
    for round in 0..400 {
        for (w, &person) in who.iter().enumerate() {
            for k in 0..4 {
                assert_eq!(p.condition(member[k], person, 0), is[w][k] >= 0, "round {round}: {w} {k}");
                for r in -1..5 {
                    assert_eq!(p.condition(ranks[k][(r + 1) as usize], person, 0), is[w][k] == r, "round {round}: {w} {k}, rank {r}");
                }
            }
        }
        let (w, k, rank, code) = does[dice.below(does.len() as u32) as usize];
        p.run(code, who[0]);
        is[w][k] = rank;
        if round % 50 == 7 {
            let saved = p.save();
            p = Play::new(&g.s.bytes()).unwrap();
            p.load(&saved).unwrap();
        }
    }
    assert_eq!(p.faults(), 0);
}

/// A perk with ranks for a new level: each brings this value so much, and an odd of twice, three times .. for hits; asked for `level`.
fn ranked(g: &mut Small, id: u32, level: u8, amounts: &[i16]) -> Vec<Form> {
    let mut all = vec![];
    for (i, &amount) in amounts.iter().enumerate() {
        let form = if i == 0 { g.s.define(id, Kind::Perk, g.s.perks.len()) } else { g.s.another(id, Kind::Perk, g.s.perks.len()) };
        if i > 0 {
            g.s.perks.last_mut().unwrap().next = form;
        }
        let first_effect = g.s.effects.len() as u16;
        g.s.effects.push(Effect { value: 5, amount });
        g.s.perks.push(Perk { form, level, flags: 2 | u8::from(i == 0) << 2, first_effect, effects: 1, ..Default::default() });
        g.s.odds.push(Odd { perk: form, point: 0, doing: 3, number: 2.0 + i as f32, ..Default::default() });
        all.push(form);
    }
    all
}

/// 21.7: a choice at every second level, none lost when two come at once; what is offered waits for its level.
#[test]
fn every_second_level_brings_a_choice() {
    let mut g = small();
    (g.s.settings.level_first, g.s.settings.level_step) = (100.0, 0.0);
    let (early, late) = (ranked(&mut g, 5100, 2, &[1])[0], ranked(&mut g, 5101, 6, &[1])[0]);
    let mut p = Play::new(&g.s.bytes()).unwrap();
    p.enter(g.f(id::HALL));
    let offers = |p: &Play| (0..g.s.perks.len()).map(|i| p.offers(i as i32)).filter(|f| *f != 0).collect::<Vec<_>>();
    assert_eq!((p.choices(), offers(&p)), (0, vec![]), "level 1");
    p.award(100.0);
    assert_eq!((p.choices(), offers(&p)), (1, vec![early]), "level 2");
    p.award(100.0);
    assert_eq!(p.choices(), 1, "level 3");
    p.award(300.0);
    assert_eq!((p.choices(), offers(&p)), (3, vec![early, late]), "level 6 from 3");
    // What waits is in a saved game.
    let saved = p.save();
    let mut later = Play::new(&g.s.bytes()).unwrap();
    later.load(&saved).unwrap();
    assert_eq!((later.choices(), offers(&later)), (3, vec![early, late]), "after loading");
    p.set_perk(early, 1);
    assert_eq!(offers(&p), [late], "one that has no other rank is not offered again");
}

/// 21.1: perks for what is learned: more experience for everything, more points at a new level.
#[test]
fn some_learn_faster() {
    let mut g = small();
    (g.s.settings.level_first, g.s.settings.level_step) = (100.0, 0.0);
    let (keen, wise) = (ranked(&mut g, 5100, 1, &[1])[0], ranked(&mut g, 5101, 1, &[1])[0]);
    let n = g.s.odds.len();
    g.s.odds[n - 2] = Odd { perk: keen, point: 9, doing: 3, number: 1.5, ..Default::default() };
    g.s.odds[n - 1] = Odd { perk: wise, point: 10, doing: 2, number: 3.0, ..Default::default() };
    let play = |perks: &[Form], experience: f32| {
        let mut p = Play::new(&g.s.bytes()).unwrap();
        p.enter(g.f(id::HALL));
        perks.iter().for_each(|&f| p.set_perk(f, 1));
        p.award(experience);
        (p.level(), p.points())
    };
    let (level, points) = play(&[], 100.0);
    assert_eq!(level, 2);
    assert_eq!((play(&[], 80.0).0, play(&[keen], 80.0).0), (1, 2), "80 are 120");
    assert_eq!(play(&[wise], 100.0), (2, points + 3));
}

/// 21.9: of several ranks the highest counts alone, and all go together; what is meant against somebody counts against nobody else.
#[test]
fn a_rank_takes_the_place_of_the_one_before() {
    let mut g = small();
    let ranks = ranked(&mut g, 5100, 1, &[1, 3, 4]);
    let woman = g.s.place(&n().int(1).call("GetIsSex", 1, false));
    let foe = g.s.define(5200, Kind::Perk, g.s.perks.len());
    g.s.perks.push(Perk { form: foe, ..Default::default() });
    g.s.odds.push(Odd { perk: foe, point: 2, doing: 3, number: 1.5, whom: woman, ..Default::default() });
    let (me, potter, cat) = (g.f(id::ME), g.f(id::POTTER), g.f(id::CAT));
    let mut p = Play::new(&g.s.bytes()).unwrap();
    p.enter(g.f(id::HALL));
    let before = p.value(me, 5);
    for (i, more) in [(0, 1.0), (1, 3.0), (2, 4.0), (2, 4.0)] {
        assert_eq!(p.offers(0), if p.value(me, 5) == before + 4.0 { 0 } else { ranks[i] });
        p.set_perk(ranks[i], 1); // as the page does, which shows the next one
        assert_eq!((p.value(me, 5) - before, p.odds(0, 0)), (more, (2.0 + i as f32, 0.0)), "rank {}", i + 1);
    }
    p.set_perk(ranks[0], 0);
    assert_eq!((p.value(me, 5), p.odds(0, 0), p.offers(0)), (before, (1.0, 0.0), ranks[0]));
    // The first alone goes as well, and one that nobody has takes nothing away.
    p.set_perk(ranks[0], 1);
    p.set_perk(ranks[0], 0);
    p.set_perk(ranks[0], 0);
    assert_eq!((p.value(me, 5), p.odds(0, 0), p.offers(0)), (before, (1.0, 0.0), ranks[0]));
    p.set_perk(foe, 1);
    assert_eq!([potter, cat, me, 0].map(|w| p.odds_against(2, 0, w).0), [1.5, 1.0, 1.0, 1.0]);
    // What it asks of the player is asked first, of the player: here to have the first of the ranks.
    let first = g.s.place(&n().int(i32::from(ranks[0])).call("HasPerk", 1, false));
    (g.s.odds.last_mut().unwrap().mine, g.s.odds.last_mut().unwrap().whom) = (first, 0);
    let mut p = Play::new(&g.s.bytes()).unwrap();
    p.set_perk(foe, 1);
    let without = p.odds_against(2, 0, potter).0;
    p.set_perk(ranks[0], 1);
    assert_eq!((without, p.odds_against(2, 0, potter).0), (1.0, 1.5));
    // Ranks in a circle are refused.
    g.s.perks[2].next = ranks[0];
    assert!(check(&g.s.bytes()).is_err());
}

/// 21.10
#[test]
fn a_stage_does_all_that_holds_and_starts_its_quest() {
    let g = small();
    let quest = g.f(id::QUEST);
    let mut p = Play::new(&g.s.bytes()).unwrap();
    p.enter(g.f(id::HALL));
    p.stop_quest(quest);
    assert_eq!(p.quest_flags(quest) & 1, 0);
    let nobody = For { me: 0, other: 0, instance: NO_INSTANCE };
    let seen = |p: &mut Play| p.call("GetPCMiscStat", None, &[3.0], nobody).0;
    let before = seen(&mut p);
    assert!(p.set_stage(quest, 40));
    assert_eq!(p.quest_flags(quest) & 1, 1, "it runs again");
    // Three entries: the first is for a woman, the other two count once each.
    assert_eq!(seen(&mut p) - before, 2.0);
}

#[test]
fn a_perk_sets_its_stage_once() {
    let mut g = small();
    let (quest, stage) = (g.f(id::QUEST), g.s.stages[0].number);
    let form = ranked(&mut g, 5100, 1, &[1])[0];
    (g.s.perks[0].quest, g.s.perks[0].stage) = (quest, stage);
    let mut p = Play::new(&g.s.bytes()).unwrap();
    p.enter(g.f(id::HALL));
    assert!(!p.stage_done(quest, i32::from(stage)));
    p.set_perk(form, 1);
    assert!(p.stage_done(quest, i32::from(stage)));
    assert_eq!(p.use_of(form), 2);
}

/// 21.7: what is offered only to some is offered to nobody else, and to them once it holds.
#[test]
fn a_choice_waits_for_what_it_asks() {
    let mut g = small();
    let rank = ranked(&mut g, 5100, 1, &[1])[0];
    let me = g.f(id::ME);
    let strong = g.s.place(&n().int(5).call("GetActorValue", 1, false).int(8).op(Op::Ge));
    g.s.perks.last_mut().unwrap().condition = strong;
    let mut p = Play::new(&g.s.bytes()).unwrap();
    p.enter(g.f(id::HALL));
    p.set_value(me, 5, 7.0);
    assert_eq!(p.offers(0), 0);
    p.set_value(me, 5, 8.0);
    assert_eq!(p.offers(0), rank);
}

/// 11.30: a file in which something flies as nothing can, or somebody fights as nobody can, is refused.
#[test]
fn throws_and_manners_are_checked() {
    let with = |change: &dyn Fn(&mut Story, [Form; 3])| {
        let mut s = small().s;
        let coal = s.form(id::COAL);
        let (name, stones) = (s.text("A stone"), [5300, 5301].map(|i| s.define(i, Kind::Item, s.items.len() + i as usize - 5300)));
        for item in stones {
            s.items.push(Item { form: item, name, kind: 1, damage: 5, seconds: 0.5, instance: NO_INSTANCE, ..Default::default() });
            s.weapons.push(Weapon { item, kind: 9, pellets: 1, uses: 1, reach: 100, chance: 1.0, part: NO_BODY, ..Default::default() });
            s.throws.push(Throw { item, way: throw::ROLLS, speed: 900, falls: 1.0, fuse: 2.0, jumps: 1.0, damage: 10, radius: 100, ..Default::default() });
        }
        s.manners.resize(s.persons.len(), Manner::default());
        change(&mut s, [stones[0], stones[1], coal]);
        check(&s.bytes())
    };
    with(&|_, _| ()).unwrap();
    for (what, change) in [("hits, without a blast", Throw { way: throw::HITS, radius: 0, fuse: 0.0, ..Default::default() }), ("bursts without waiting", Throw { way: throw::BURSTS, radius: 9, fuse: 0.0, ..Default::default() })] {
        with(&|s, _| s.throws[0] = Throw { item: s.throws[0].item, speed: 1, falls: 1.0, jumps: 1.0, ..change }).expect(what);
    }
    type Bad = (&'static str, fn(&mut Throw, [Form; 3]), &'static str);
    let bad: [Bad; 14] = [
        ("of nothing", |t, _| t.item = 0, "throws out of order"),
        ("twice the same", |t, f| t.item = f[0], "throws out of order"),
        ("no weapon", |t, f| t.item = f[2], "what is thrown is no weapon"),
        ("no such way", |t, _| t.way = 5, "a throw that cannot be"),
        ("no such mark", |t, _| t.flags = 4, "a throw that cannot be"),
        ("without speed", |t, _| t.speed = 0, "a throw that cannot be"),
        ("no such sound", |t, _| t.sound = 0xffff, "a throw that cannot be"),
        ("a blast without room", |t, _| t.radius = 0, "a throw that cannot be"),
        ("rolls for ever", |t, _| t.fuse = 0.0, "a throw without an end"),
        ("rolls too long", |t, _| t.fuse = 61.0, "a throw without an end"),
        ("jumps for ever", |t, _| (t.way, t.fuse) = (throw::JUMPS, 0.0), "a throw without an end"),
        ("no number", |t, _| t.falls = f32::NAN, ""),
        ("no number", |t, _| t.jumps = f32::INFINITY, ""),
        ("no number", |t, _| t.fuse = f32::NAN, ""),
    ];
    for (what, change, why) in bad {
        let said = with(&|s, f| change(&mut s.throws[1], f)).expect_err(what);
        assert!(said.contains(why), "{what}: {said}");
    }
    let manners: [fn(&mut Manner); 7] = [|m| m.guards = 101, |m| m.guards_struck = 101, |m| (m.least, m.most) = (2, 1), |m| m.throws = 2, |m| m.cover = 101, |m| (m.hides_least, m.hides_most) = (2, 1), |m| (m.fires_least, m.fires_most) = (2, 1)];
    for (i, change) in manners.into_iter().enumerate() {
        assert!(with(&|s, _| change(&mut s.manners[0])).expect_err("a manner").contains("a manner that cannot be"), "{i}");
    }
}

/// What a value is without wounds: with what is worn and what was learned, but not what is lost for now.
#[test]
fn what_is_permanent_leaves_wounds_out() {
    let g = small();
    let (me, potter) = (g.f(id::ME), g.f(id::POTTER));
    let mut p = Play::new(&g.s.bytes()).unwrap();
    p.enter(g.f(id::HALL));
    let nobody = For { me: 0, other: 0, instance: NO_INSTANCE };
    let mut ask = |name: &str, who: Form, with: &[f32]| p.call(name, Some(who), with, nobody).0;
    for value in [5.0, 12.0, 41.0] {
        let whole = ask("GetPermanentActorValue", me, &[value]);
        assert_eq!(whole, ask("GetActorValue", me, &[value]));
        ask("DamageActorValue", me, &[value, 2.0]);
        assert_eq!((ask("GetActorValue", me, &[value]), ask("GetPermanentActorValue", me, &[value])), (whole - 2.0, whole), "value {value}");
        ask("ModActorValue", me, &[value, 3.0]);
        assert_eq!(ask("GetPermanentActorValue", me, &[value]), whole + 3.0, "value {value}");
    }
    // Karma and experience have no wounds, and there is no value before the first and after the last.
    for value in [23.0, 24.0, -1.0, 77.0, 500.0] {
        assert_eq!(ask("GetPermanentActorValue", me, &[value]), ask("GetActorValue", me, &[value]), "value {value}");
    }
    assert_eq!(ask("GetPermanentActorValue", potter, &[5.0]), ask("GetActorValue", potter, &[5.0]));
}

/// 11.43: of what somebody carries only guns that are a part of the body are taken in turns, and as many as are asked for; and what is thrown is known by its number.
#[test]
fn guns_of_the_body_are_told_apart() {
    let mut g = small();
    let name = g.s.text("A gun");
    let cat = g.f(id::CAT);
    // Kind and marks: 4 of the body, 8 that only the player chooses; what is swung is kind 3, pistols 4, launchers 8, what is thrown 9.
    let kinds = [(4, 4), (8, 4), (5, 4), (5, 0), (5, 12), (3, 4), (9, 4)];
    let guns: Vec<Form> = kinds.iter().enumerate().map(|(i, &(kind, flags))| {
        let item = g.s.define(5400 + i as u32, Kind::Item, g.s.items.len());
        g.s.items.push(Item { form: item, name, kind: 1, damage: 5, seconds: 0.5, instance: NO_INSTANCE, ..Default::default() });
        g.s.weapons.push(Weapon { item, kind, flags, pellets: 1, uses: 1, reach: 100, chance: 1.0, part: NO_BODY, ..Default::default() });
        item
    }).collect();
    g.s.throws.push(Throw { item: guns[6], way: throw::BURSTS, speed: 900, falls: 1.0, jumps: 1.0, damage: 10, radius: 100, ..Default::default() });
    let coal = g.f(id::COAL);
    let mut p = Play::new(&g.s.bytes()).unwrap();
    p.enter(g.f(id::HALL));
    assert_eq!(p.grown(cat, 8), []);
    p.give(cat, coal, 3);
    for &f in &guns { p.give(cat, f, 1); }
    let sorted = |mut all: Vec<Form>| { all.sort_unstable(); all };
    assert_eq!(sorted(p.grown(cat, 8)), guns[..3]);
    let two = p.grown(cat, 2);
    assert!(two.len() == 2 && two.iter().all(|f| guns[..3].contains(f)), "{two:?}");
}
