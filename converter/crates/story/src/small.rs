//! A small story of our own, made to use every part of the rules once: a potter who wants the kiln lit again. The tests of the
//! rules (`storycheck`) and of the menus (`playcheck`) play it.

use crate::*;

/// Our own forms, by number.
pub mod id {
    pub const ME: u32 = 1;
    pub const MY_KIND: u32 = 2;
    pub const HALL: u32 = 3;
    pub const YARD: u32 = 4;
    pub const POTTER: u32 = 10;
    pub const POTTER_KIND: u32 = 11;
    pub const CAT: u32 = 12;
    pub const CAT_KIND: u32 = 13;
    pub const COAL: u32 = 20;
    pub const COAL_HEAP: u32 = 21;
    pub const KILN: u32 = 22;
    pub const KILN_KIND: u32 = 23;
    pub const SMOKE: u32 = 24;
    pub const STEP: u32 = 25;
    pub const ASH: u32 = 26;
    pub const QUEST: u32 = 30;
    pub const CLOCK: u32 = 31;
    pub const CIRCLE: u32 = 32;
    pub const GREET: u32 = 40;
    pub const BYE: u32 = 41;
    pub const WORK: u32 = 42;
    pub const COLD: u32 = 43;
    pub const CALL: u32 = 44;
    pub const PRICE: u32 = 45;
    pub const TOPICS: [u32; 6] = [GREET, BYE, WORK, COLD, CALL, PRICE];
    pub const ASK: u32 = 50;
    pub const HOUR: u32 = 60;
    pub const DAYS: u32 = 61;
    pub const SCALE: u32 = 62;
    pub const IDLE: u32 = 70;
    pub const STOKE: u32 = 71;
    pub const STRAY: u32 = 80;
    // What a glaze is mixed from, where, and what comes of it.
    pub const PIN: u32 = 590;
    pub const KEY: u32 = 591;
    /// Locked; the ledger beside it opens it for who can read it.
    pub const TILL: u32 = 592;
    pub const TILL_KIND: u32 = 593;
    pub const LEDGER: u32 = 594;
    pub const LEDGER_KIND: u32 = 595;
    pub const PAGE: u32 = 596;
    pub const PAID: u32 = 597;
    pub const REEDS: u32 = 600;
    pub const REEDS_KIND: u32 = 601;
    pub const REED: u32 = 602;
    pub const SLIP: u32 = 603;
    pub const SAND: u32 = 604;
    pub const GLAZE: u32 = 605;
    pub const BLUE: u32 = 606;
    pub const TILE: u32 = 607;
    pub const BENCH: u32 = 610;
    pub const BENCH_KIND: u32 = 611;
    pub const SHELF: u32 = 612;
    pub const SHELF_KIND: u32 = 613;
    /// What the potter sells lies in a chest that nobody sees, and its contents come back.
    pub const STOCK: u32 = 614;
    pub const STOCK_KIND: u32 = 615;
    pub const GLAZES: u32 = 620;
    pub const WET: u32 = 621;
    pub const TILES: u32 = 622;
    pub const MIX: u32 = 630;
    pub const MIX_BLUE: u32 = 631;
    pub const MIX_BACK: u32 = 632;
    pub const PRESS_TILE: u32 = 633;
}

pub fn n() -> Piece {
    Piece::new()
}
pub fn stage_is(s: &mut Story, quest: u32, op: Op, number: i32) -> Code {
    let q = s.form(quest) as i32;
    s.place(&n().int(q).call("GetStage", 1, false).int(number).op(op))
}

/// A statement that calls a function only for what it does.
pub fn call(mut p: Piece, on: Option<Form>, name: &str, arguments: &[i32]) -> Piece {
    if let Some(f) = on {
        p = p.int(f as i32);
    }
    for &a in arguments {
        p = p.int(a);
    }
    p.call(name, arguments.len(), on.is_some()).op(Op::Pop)
}

pub struct Lines<'a> {
    pub s: &'a mut Story,
    pub quest: Form,
}
#[derive(Default)]
pub struct Said<'a> {
    pub flags: u16,
    pub prompt: &'a str,
    pub says: &'a [&'a str],
    pub condition: Code,
    pub choices: &'a [Form],
    pub end: Code,
}
impl Lines<'_> {
    pub fn add(&mut self, id: u32, topic: Form, l: Said) -> u16 {
        let first_response = self.s.responses.len() as u16;
        for t in l.says {
            let text = self.s.text(t);
            self.s.responses.push(Response { text, ..Default::default() });
        }
        let (first_link, choices) = self.s.links(l.choices.iter().copied());
        let index = self.s.lines.len();
        let form = self.s.define(id, Kind::Line, index);
        let prompt = self.s.text(l.prompt);
        self.s.lines.push(Line {
            form,
            topic,
            quest: self.quest,
            flags: l.flags,
            prompt,
            first_response,
            first_link,
            responses: l.says.len() as u8,
            choices: choices as u8,
            condition: l.condition,
            end: l.end,
            ..Default::default()
        });
        index as u16
    }
}
pub const GOODBYE: u16 = 1;
pub const RANDOM: u16 = 2;
pub const ONCE: u16 = 4;

pub struct Small {
    pub bytes: Vec<u8>,
    pub s: Story,
}
impl Small {
    pub fn f(&self, id: u32) -> Form {
        self.s.known_form(id).unwrap()
    }
    pub fn var(&self, owner: u32, i: u32) -> u32 {
        let f = self.f(owner);
        self.s.instances.iter().find(|n| n.owner == f).unwrap().first_variable + i
    }
}

pub fn script(s: &mut Story, kind: u8, variables: u16, blocks: &[(Event, Form, Code)]) -> u16 {
    s.scripts.push(Script { variables, first_block: s.blocks.len() as u16, blocks: blocks.len() as u16, kind, zero: 0 });
    s.blocks.extend(blocks.iter().map(|&(e, filter, code)| Block { event: e as u16, filter, code }));
    (s.scripts.len() - 1) as u16
}

pub fn person(s: &mut Story, id: u32, name: &str) -> Person {
    let form = s.define(id, Kind::Person, s.persons.len());
    let name = s.text(name);
    Person { form, name, level: 1, special: [5; 7], skills: [20; 14], health: 50, body: NO_BODY, ..Default::default() }
}

pub fn small() -> Small {
    small_after(&[])
}
/// These are mentioned first, and so have the numbers from 1 on.
pub fn small_after(first: &[u32]) -> Small {
    let mut s = Story::new();
    for &id in first {
        s.form(id);
    }
    for (id, x) in [(id::HOUR, 8.0), (id::DAYS, 0.0), (id::SCALE, 30.0)] {
        s.define(id, Kind::Global, s.globals.len());
        s.globals.push(x);
    }
    for (id, name) in [(id::HALL, "The kiln hall"), (id::YARD, "The yard")] {
        let form = s.define(id, Kind::Place, s.places.len());
        let name = s.text(name);
        s.places.push(Place { form, name, ..Default::default() });
    }
    // Mentioned before they are described: only their numbers matter.
    let [me, potter, cat, coal, kiln, smoke, step, quest, clock, ask] =
        [id::ME, id::POTTER, id::CAT, id::COAL, id::KILN, id::SMOKE, id::STEP, id::QUEST, id::CLOCK, id::ASK].map(|i| s.form(i));
    let [greet, bye, work, cold, calls, price] = id::TOPICS.map(|i| s.form(i));

    // --- scripts ---
    // The quest counts the seconds until the potter calls: variable 0 counts, variable 1 says whether she has.
    let half = s.number(0.5);
    let mut p = n().with(Op::GetOwn, 1).op(Op::Not);
    let has_called = p.jump(Op::JumpIfNot);
    p = p.with(Op::GetOwn, 0).call("GetSecondsPassed", 0, false).op(Op::Add).with(Op::SetOwn, 0);
    p = p.with(Op::GetOwn, 0).with(Op::Number, half).op(Op::Ge);
    let not_yet = p.jump(Op::JumpIfNot);
    p = call(p.int(1).with(Op::SetOwn, 1), Some(potter), "SayTo", &[me as i32, calls as i32]);
    p.land(not_yet);
    p.land(has_called);
    let quest_code = s.place(&p);
    // Runs once in every second and counts.
    let counts = s.place(&n().with(Op::GetOwn, 0).int(1).op(Op::Add).with(Op::SetOwn, 0));
    // The kiln: with three pieces of coal it asks whether to light it. Variable 0: waits for the answer; 1: who used it; 2: the button.
    let mut p = n().call("GetActionRef", 0, false).with(Op::SetOwn, 1);
    p = p.int(me as i32).int(coal as i32).call("GetItemCount", 1, true).int(3).op(Op::Lt);
    let enough = p.jump(Op::JumpIfNot);
    p = call(p, None, "SetObjectiveDisplayed", &[quest as i32, 20, 1]);
    let done = p.jump(Op::Jump);
    p.land(enough);
    p = call(p.int(1).with(Op::SetOwn, 0), None, "ShowMessage", &[ask as i32]);
    p.land(done);
    let kiln_used = s.place(&p);
    let mut p = n().with(Op::GetOwn, 0).int(1).op(Op::Eq);
    let idle = p.jump(Op::JumpIfNot);
    p = p.call("GetButtonPressed", 0, false).with(Op::SetOwn, 2).with(Op::GetOwn, 2).int(0).op(Op::Eq);
    let not_yes = p.jump(Op::JumpIfNot);
    p = call(p.int(0).with(Op::SetOwn, 0), Some(me), "RemoveItem", &[coal as i32, 3]);
    p = call(p, None, "SetStage", &[quest as i32, 30]);
    p.land(not_yes);
    p = p.with(Op::GetOwn, 2).int(1).op(Op::Eq);
    let not_no = p.jump(Op::JumpIfNot);
    p = p.int(0).with(Op::SetOwn, 0);
    p.land(not_no);
    p.land(idle);
    let kiln_waits = s.place(&p);
    // Who steps on the loose tile wakes the cat, once.
    let mut p = n().with(Op::GetOwn, 0).op(Op::Not);
    let again = p.jump(Op::JumpIfNot);
    p = call(p, Some(cat), "Enable", &[]);
    p.land(again);
    p = p.with(Op::GetOwn, 0).int(1).op(Op::Add).with(Op::SetOwn, 0); // how often somebody stepped on it
    let step_code = s.place(&p);
    let cat_dies = s.place(&call(n(), None, "SetStage", &[quest as i32, 90]));

    let quest_script = script(&mut s, 1, 2, &[(Event::GameMode, 0, quest_code)]);
    let clock_script = script(&mut s, 1, 1, &[(Event::GameMode, 0, counts)]);
    let potter_script = script(&mut s, 0, 1, &[(Event::SayToDone, calls, counts)]);
    let cat_script = script(&mut s, 0, 1, &[(Event::OnLoad, 0, counts), (Event::OnDeath, me, cat_dies)]);
    let kiln_script = script(&mut s, 0, 3, &[(Event::OnActivate, me, kiln_used), (Event::GameMode, 0, kiln_waits), (Event::MenuMode, 1001, kiln_waits)]);
    let step_script = script(&mut s, 0, 1, &[(Event::OnTriggerEnter, me, step_code)]);
    let quest_instance = s.instance(quest_script, quest);
    let clock_instance = s.instance(clock_script, clock);
    let potter_instance = s.instance(potter_script, potter);
    let cat_instance = s.instance(cat_script, cat);
    let kiln_instance = s.instance(kiln_script, kiln);
    let step_instance = s.instance(step_script, step);

    // --- quests ---
    let p = call(n(), None, "SetObjectiveDisplayed", &[quest as i32, 10, 1]);
    let accepted = s.place(&call(p, None, "AddTopic", &[price as i32]));
    let p = call(n(), None, "SetObjectiveCompleted", &[quest as i32, 10, 1]);
    let burning = s.place(&call(call(p, Some(smoke), "Enable", &[]), None, "RewardXP", &[250]));
    let woman = s.place(&n().int(1).call("GetIsSex", 1, false));
    let man = s.place(&n().int(0).call("GetIsSex", 1, false));
    let seen = s.place(&call(n(), None, "ModPCMiscStat", &[3, 1]));
    s.define(id::QUEST, Kind::Quest, 0);
    s.define(id::CLOCK, Kind::Quest, 1);
    // Stage 40 has three entries, of which two are for this player.
    for (number, flags, condition, result) in
        [(10, 0, 0, accepted), (30, 1, 0, burning), (40, 0, woman, seen), (40, 4, man, seen), (40, 4, 0, seen), (90, 2, 0, 0)]
    {
        s.stages.push(Stage { number, flags, condition, result, log: 0, quest: 0 });
    }
    s.targets.push(Target { placed: kiln, ..Default::default() });
    for (number, text, targets) in [(10, "Light the kiln", 1), (20, "Find three pieces of coal", 0)] {
        let text = s.text(text);
        s.goals.push(Goal { number, text, first_target: 0, targets });
    }
    let name = s.text("The cold kiln");
    s.quests.push(Quest { form: quest, name, instance: quest_instance, priority: 50, flags: 1, stages: 6, goals: 2, delay: 0.01, ..Default::default() });
    s.quests.push(Quest { form: clock, instance: clock_instance, priority: 10, flags: 1, delay: 1.0, ..Default::default() });

    // Two stages that set each other, twice each: with 24 runs in each other that would be 16 million.
    let circle = s.form(id::CIRCLE);
    s.define(id::CIRCLE, Kind::Quest, 2);
    s.quests.push(Quest { form: circle, instance: NO_INSTANCE, flags: 2, first_stage: s.stages.len() as u16, stages: 2, ..Default::default() });
    for (number, other) in [(1, 2), (2, 1)] {
        let p = call(n(), None, "SetStage", &[circle as i32, other]);
        let result = s.place(&call(p, None, "SetStage", &[circle as i32, other]));
        s.stages.push(Stage { number, result, quest: 2, ..Default::default() });
    }

    // --- talk ---
    let before_work = stage_is(&mut s, id::QUEST, Op::Lt, 10);
    let burns = stage_is(&mut s, id::QUEST, Op::Ge, 30);
    let accept = s.place(&call(n(), None, "SetStage", &[quest as i32, 10]));
    let sells = s.place(&call(n(), Some(potter), "ShowBarterMenu", &[0]));
    let mut l = Lines { s: &mut s, quest };
    let cold_kiln = &["You are up early.", "The kiln is cold, and the salt ware waits."];
    let lines = [
        vec![
            l.add(100, greet, Said { flags: ONCE, says: cold_kiln, condition: before_work, choices: &[work, cold], ..Default::default() }),
            l.add(101, greet, Said { flags: GOODBYE, says: &["It burns! Look at that."], condition: burns, ..Default::default() }),
            l.add(102, greet, Said { says: &["Well?"], ..Default::default() }),
        ],
        vec![l.add(103, bye, Said { flags: GOODBYE, prompt: "Until later.", says: &["Mind the loose tile."], ..Default::default() })],
        vec![l.add(104, work, Said { flags: GOODBYE, prompt: "I will light it.", says: &["Three pieces, no less."], end: accept, ..Default::default() })],
        vec![l.add(105, cold, Said { prompt: "Why is it cold?", says: &["Nobody fed it."], ..Default::default() })],
        vec![
            l.add(106, calls, Said { flags: RANDOM, says: &["Over here!"], ..Default::default() }),
            l.add(107, calls, Said { flags: RANDOM, says: &["You there!"], ..Default::default() }),
        ],
        vec![l.add(108, price, Said { prompt: "What is a jug worth?", says: &["More than you carry."], end: sells, ..Default::default() })],
    ];
    for (i, lines) in lines.into_iter().enumerate() {
        let form = s.define(id::TOPICS[i], Kind::Topic, i);
        let first_line = s.order.len() as u16;
        s.order.extend(&lines);
        s.topics.push(Topic { form, priority: 50.0, first_line, lines: lines.len() as u16, ..Default::default() });
    }

    // --- people and things ---
    let day = s.define(id::IDLE, Kind::Package, 0);
    let stoke = s.define(id::STOKE, Kind::Package, 1);
    s.packages.push(Package { form: day, kind: 12, hour: 255, ..Default::default() });
    s.packages.push(Package { form: stoke, kind: 8, hour: 255, condition: burns, ..Default::default() });
    let (first_package, packages) = s.links([stoke, day]);
    let mine = person(&mut s, id::MY_KIND, "");
    s.persons.push(mine);
    let ansa = Person { flags: 1, deals_in: 128, first_package, packages: packages as u16, ..person(&mut s, id::POTTER_KIND, "Ansa") };
    s.persons.push(ansa);
    let grey = person(&mut s, id::CAT_KIND, "The grey cat");
    s.persons.push(grey);
    let name = s.text("Coal");
    s.define(id::COAL, Kind::Item, 0);
    s.items.push(Item { form: coal, name, value: 1, weight: 1.0, instance: NO_INSTANCE, ..Default::default() });
    let name = s.text("The kiln");
    let kiln_kind = s.define(id::KILN_KIND, Kind::Thing, 0);
    s.things.push(Thing { form: kiln_kind, name, kind: 7, ..Default::default() });
    let [hall, yard, my_kind, ansa, grey] = [id::HALL, id::YARD, id::MY_KIND, id::POTTER_KIND, id::CAT_KIND].map(|i| s.form(i));
    #[rustfmt::skip]
    let placed = [
        (id::ME, my_kind, hall, NO_INSTANCE, 0, 1, [0.0; 3], 0),
        (id::POTTER, ansa, hall, potter_instance, 0, 1, [100.0, 0.0, 0.0], 0),
        (id::CAT, grey, hall, cat_instance, 1 | 128, 1, [0.0, 300.0, 0.0], 0),
        (id::COAL_HEAP, coal, yard, NO_INSTANCE, 0, 5, [10.0, 0.0, 0.0], 0),
        (id::KILN, kiln_kind, hall, kiln_instance, 0, 7, [0.0, 400.0, 0.0], 0),
        (id::SMOKE, 0, hall, NO_INSTANCE, 1, 0, [0.0, 400.0, 90.0], 0),
        (id::ASH, 0, hall, NO_INSTANCE, 2, 0, [0.0, 400.0, 10.0], smoke),
        (id::STEP, 0, hall, step_instance, 0, 3, [0.0, 50.0, 0.0], 0),
    ];
    for (i, (id, base, place, instance, flags, kind, at, parent)) in placed.into_iter().enumerate() {
        let form = s.define(id, Kind::Placed, i);
        let count = if kind == 5 { 3 } else { 1 };
        s.placed.push(Placed { form, base, place, instance, flags, kind, count, parent, at, model: NO_BODY, ..Default::default() });
    }
    crafts(&mut s);
    let title = s.text("The kiln");
    let text = s.text("Three pieces of coal. Light it?");
    s.define(id::ASK, Kind::Message, 0);
    s.messages.push(Message { form: ask, title, text, first_button: 0, buttons: 2, r#box: 1, seconds: 0 });
    for t in ["Light it", "Not yet"] {
        let text = s.text(t);
        s.buttons.push(Button { text, ..Default::default() });
    }
    // What is written in the ledger: whose turn it is there is asked of the ledger itself.
    let opens = s.place(&n().call("GetLinkedRef", 0, false).call("Unlock", 0, true).op(Op::Pop));
    let (page, paid) = (s.form(id::PAGE), s.form(id::PAID));
    let [title, asks, says, pays, leaves, back] = ["The ledger", "Paid until spring. One entry is open.", "The till springs open.", "Settle it", "Close it", "Back"].map(|t| s.text(t));
    s.messages.push(Message { form: page, title, text: asks, first_button: 2, buttons: 2, r#box: 1, seconds: 0 });
    s.messages.push(Message { form: paid, title, text: says, first_button: 4, buttons: 1, r#box: 1, seconds: 0 });
    s.buttons.push(Button { text: pays, then: paid, does: opens, ..Default::default() });
    s.buttons.push(Button { text: leaves, ..Default::default() });
    s.buttons.push(Button { text: back, then: page, ..Default::default() });
    let [hour, days, time_scale] = [id::HOUR, id::DAYS, id::SCALE].map(|i| s.form(i));
    s.known = Known {
        pin: s.form(id::PIN),
        player: me,
        player_person: my_kind,
        greeting: greet,
        farewell: bye,
        hour,
        days,
        time_scale,
        money: coal,
        start_quest: quest,
        start_place: hall,
        ..Default::default()
    };
    s.fits().unwrap();
    Small { bytes: s.bytes(), s }
}

/// Reeds that can be picked once, a shelf with white slip and sand, and a bench at which a glaze is mixed.
fn crafts(s: &mut Story) {
    /// A skill that everybody has a little of.
    const SCIENCE: u16 = 40;
    let [me, hall, yard, glazes, wet, tiles] = [id::ME, id::HALL, id::YARD, id::GLAZES, id::WET, id::TILES].map(|i| s.form(i));
    let [reed, slip, sand, glaze, blue, tile] =
        [(id::REED, "Reed ash", 1, 16), (id::SLIP, "White slip", 2, 128), (id::SAND, "River sand", 1, 128), (id::GLAZE, "Green glaze", 12, 128), (id::BLUE, "Blue glaze", 30, 128), (id::TILE, "A tile", 1, 128)].map(|(id, name, value, sold_as)| {
            let form = s.define(id, Kind::Item, s.items.len());
            let name = s.text(name);
            s.items.push(Item { form, name, value, sold_as, weight: 0.5, instance: NO_INSTANCE, ..Default::default() });
            form
        });
    let accepted = stage_is(s, id::QUEST, Op::Ge, 10);
    // In the order of their names. The blue one asks for more than anybody here knows; tiles are made at another bench.
    type Pairs<'a> = &'a [(Form, u16)];
    let all: [(u32, &str, Form, Pairs, Pairs, (u16, u16), Code); 4] = [
        (id::MIX_BLUE, "Blue glaze", glazes, &[(glaze, 1), (sand, 1)], &[(blue, 1)], (SCIENCE, 90), 0),
        (id::MIX, "Green glaze", glazes, &[(reed, 1), (slip, 2), (sand, 1)], &[(glaze, 2)], (SCIENCE, 10), 0),
        (id::MIX_BACK, "Slip from what is left", glazes, &[(glaze, 1), (glaze, 1)], &[(slip, 1), (slip, 1), (sand, 1)], (0, 0), accepted),
        (id::PRESS_TILE, "Tile", tiles, &[(slip, 1)], &[(tile, 1)], (0, 0), 0),
    ];
    for (id, name, category, takes, gives, (skill, level), condition) in all {
        let (first, _) = s.links(takes.iter().chain(gives).flat_map(|p| [p.0, p.1]));
        let (form, name) = (s.form(id), s.text(name));
        s.recipes.push(Recipe { form, name, category, subcategory: wet, first, takes: takes.len() as u8, gives: gives.len() as u8, skill, level, condition });
    }

    // Picked once, then nobody can use them any more.
    let picked = call(n(), Some(me), "AddItem", &[i32::from(reed), 2]);
    let picked = s.place(&call(picked, None, "SetDestroyed", &[1]));
    let mixes = s.place(&call(n(), None, "ShowRecipeMenu", &[i32::from(glazes)]));
    let picked = script(s, 0, 0, &[(Event::OnActivate, me, picked)]);
    let mixes = script(s, 0, 0, &[(Event::OnActivate, me, mixes)]);
    let (first_item, _) = s.links([slip, 4, sand, 3]);
    for (id, name, weight) in [(id::PIN, "A bent wire", 0.0), (id::KEY, "The key of the till", 0.1)] {
        let form = s.define(id, Kind::Item, s.items.len());
        let name = s.text(name);
        s.items.push(Item { form, name, weight, sold_as: 128, instance: NO_INSTANCE, ..Default::default() });
    }
    let mut stand = |id: u32, kind_id: u32, name: &str, kind: u8, place: Form, at: [f32; 3], script: Option<u16>| {
        let base = s.define(kind_id, Kind::Thing, s.things.len());
        let name = s.text(name);
        let items = if kind == 6 { 2 } else { 0 };
        s.things.push(Thing { form: base, name, first_item, items, kind, ..Default::default() });
        let form = s.define(id, Kind::Placed, s.placed.len());
        let instance = script.map_or(NO_INSTANCE, |script| s.instance(script, form));
        s.placed.push(Placed { form, base, place, instance, kind, count: 1, at, model: NO_BODY, ..Default::default() });
    };
    stand(id::REEDS, id::REEDS_KIND, "Reeds", 7, yard, [30.0, 0.0, 0.0], Some(picked));
    stand(id::BENCH, id::BENCH_KIND, "The glaze bench", 7, hall, [0.0, 200.0, 0.0], Some(mixes));
    stand(id::SHELF, id::SHELF_KIND, "The shelf", 6, hall, [50.0, 200.0, 0.0], None);
    stand(id::STOCK, id::STOCK_KIND, "", 6, 0, [0.0; 3], None);
    let (coal, stock, potter) = (s.form(id::COAL), s.form(id::STOCK), s.form(id::POTTER));
    let (first_item, _) = s.links([coal, 60, tile, 5, glaze, 1, blue, 1, reed, 2]);
    let last = s.things.last_mut().expect("just made");
    (last.first_item, last.items, last.flags) = (first_item, 5, 4);
    let i = s.forms[potter as usize].index as usize;
    s.placed[i].other = stock;
    till(s, hall);
}

fn till(s: &mut Story, hall: Form) {
    let [key, blue, pin] = [id::KEY, id::BLUE, id::PIN].map(|i| s.form(i));
    let [till, page, _] = [(id::TILL, Kind::Placed, s.placed.len()), (id::PAGE, Kind::Message, 1), (id::PAID, Kind::Message, 2)].map(|(i, kind, at)| s.define(i, kind, at));
    let (first_item, _) = s.links([blue, 1]);
    for (kind_id, name, kind, items) in [(id::TILL_KIND, "The till", 6, 1), (id::LEDGER_KIND, "The ledger", 7, 0)] {
        let form = s.define(kind_id, Kind::Thing, s.things.len());
        let name = s.text(name);
        s.things.push(Thing { form, name, first_item, items, kind, ..Default::default() });
    }
    let (first_item, _) = s.links([pin, 5]);
    let mine = s.form(id::MY_KIND);
    let mine = s.forms[mine as usize].index as usize;
    (s.persons[mine].first_item, s.persons[mine].items) = (first_item, 1);
    let till_kind = s.form(id::TILL_KIND);
    s.placed.push(Placed { form: till, base: till_kind, place: hall, instance: NO_INSTANCE, flags: 8, kind: 6, count: 1, at: [90.0, 200.0, 0.0], model: NO_BODY, key, ..Default::default() });
    let (form, base) = (s.define(id::LEDGER, Kind::Placed, s.placed.len()), s.form(id::LEDGER_KIND));
    s.placed.push(Placed { form, base, place: hall, instance: NO_INSTANCE, kind: 7, count: 1, link: till, other: page, lock: 0, at: [110.0, 200.0, 0.0], model: NO_BODY, ..Default::default() });
}
