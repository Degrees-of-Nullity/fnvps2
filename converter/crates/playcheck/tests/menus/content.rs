//! The small story of our own with all that the menus can show: names for attributes and skills, peoples, oddities, things to
//! carry, a chest, long talk, messages of every kind, fades. The words are ours.

use story::small::{call, id, n, script, small_after, Lines, Said, Small};
use story::*;

pub mod more {
    pub const RACES: u32 = 200;
    pub const TRAITS: u32 = 210;
    pub const ITEMS: u32 = 220;
    pub const CHEST: u32 = 240;
    pub const CHEST_KIND: u32 = 241;
    pub const LOCKED: u32 = 242;
    pub const LONGING: u32 = 245;
    pub const NOTES: u32 = 250;
    pub const MESSAGES: u32 = 260;
    pub const FADES: u32 = 280;
    pub const TALES: u32 = 300;
    pub const TASK: u32 = 290;
    pub const STORY: u32 = 299;
    /// Two talks without a way out.
    pub const CORNER: u32 = 330;
}

pub struct Full {
    pub bytes: Vec<u8>,
    /// Numbers and types of the things, for their pictures.
    pub things: Vec<(u32, u8)>,
    pub me: Form,
    pub potter: Form,
    pub hall: Form,
    pub chest: Form,
    pub locked: Form,
    pub ledger: Form,
    pub pin: Form,
    pub tales: Form,
    pub tale: Form,
    pub items: Vec<Form>,
    pub traits: Vec<Form>,
    /// Two ranks of a perk for level 2, and one for level 6.
    pub learned: Vec<Form>,
    /// A perk that does nothing.
    pub nothing: Form,
    pub races: Vec<Form>,
    pub tasks: Vec<Form>,
    pub name: Code,
    pub looks: Code,
    pub attributes: Code,
    /// One attribute may grow by one.
    pub one_more: Code,
    pub skills: Code,
    pub tags_rev: Code,
    pub traits_menu: Code,
    /// Attributes and skills again under the skills' number, then traits, then the name.
    pub all_again: Code,
    /// What is made at the bench, and everything that is made wet: more than has room on the page.
    pub recipes: [Code; 2],
    /// The potter shows what she sells: all that is in the glaze chest, and tiles.
    pub trade: Code,
    /// Each of two says a long tale in passing.
    pub aloud: Vec<Code>,
    pub messages: Vec<Code>,
    pub fades: Vec<Code>,
    pub notes: Vec<Code>,
    /// Talks without a way out (39.4): a question that has to be answered, and one whose only end gives a piece of coal, so it acts.
    pub no_way_out: NoWayOut,
}
pub struct NoWayOut {
    pub asks: Form,
    pub deals: Form,
    pub coal: Form,
}

/// The name that the page for it offers.
pub const OFFERED: &str = "Ilva";

const LONG_ANSWER: &str = "And if I told you that the whole of last year's salt ware went down with the barge at the lower weir, every jug and every plate of it, and that nobody but the two of us and the lock keeper's daughter ever heard of it, would you still ask me for the money before the snow is gone?";
const LONG_TALE: &str = "The old kiln stood where the plum tree is now. My grandmother fired it twice a year, in spring for the dairies and in autumn for the wine. She said that a kiln is like a horse: it knows who feeds it. One autumn the rain came through the roof on the second night, and she sat on the arch with a tarpaulin over her until morning, because clay forgives neglect but never water. When they opened it, every piece was whole, and blue as a mussel. Nobody has had that blue since. I have her book, but the page with the glaze is missing, and I do not think that it is lost.";

pub fn full() -> Full {
    crowded(0)
}
/// Bread is good for limbs, too, and salt mends all of them.
pub fn with_splints() -> Full {
    made(0, |s, items| {
        let at = |f: Form| s.items.iter().position(|i| i.form == f).unwrap();
        let (bread, salt, dose) = (at(items[5]), at(items[13]), s.doses.len() as u16);
        let first = usize::from(s.items[bread].first_dose);
        s.doses[first].how = DOSE_LIMBS;
        s.doses.push(Dose { amount: 100, value: 25, how: DOSE_LIMBS | DOSE_FIXED, ..Default::default() });
        (s.items[salt].kind, s.items[salt].first_dose, s.items[salt].doses) = (3, dose, 1);
    })
}
/// The numbers of the limbs, 25 to 30, are things', too: the hat, bread, brandy, honey, the balls and the key.
pub fn with_things_for_limbs() -> Full {
    let first: Vec<_> = (0..21).map(|i| 900_000 + i).chain((0..9).map(|i| more::ITEMS + i)).collect();
    made_after(&first, 0, |_, items| assert!((25..=30).all(|n| items.contains(&n))))
}
/// The brandy heals nothing; it only lends something for a while.
pub fn with_a_drug() -> Full {
    made(0, |s, items| {
        let i = s.items.iter_mut().find(|i| i.form == items[6]).unwrap();
        (i.first_dose, i.doses) = (i.first_dose + 1, i.doses - 1);
    })
}
/// The brandy heals nothing and carries only a long addiction-counting dose (`DOSE_COUNTS`).
pub fn with_a_counting_drug() -> Full {
    made(0, |s, items| {
        let dose = s.doses.len() as u16;
        s.doses.push(Dose { amount: 1, seconds: 3600, value: 0, how: DOSE_COUNTS | DOSE_FIXED, ..Default::default() });
        let i = s.items.iter_mut().find(|i| i.form == items[6]).unwrap();
        (i.first_dose, i.doses) = (dose, 1);
    })
}
/// Who knows more gets more out of the bread (a cook), the brandy (a doctor) and the honey (both).
pub fn with_skilled_aids() -> Full {
    made(0, |s, items| (5..8).for_each(|n| s.items.iter_mut().find(|i| i.form == items[n]).unwrap().aid = n as u8 - 4))
}
/// Six of the other things are weapons, too: more than there are places for.
pub fn with_weapons() -> Full {
    made(0, |s, items| {
        for (n, &form) in items[11..17].iter().enumerate() {
            let i = s.items.iter_mut().find(|i| i.form == form).unwrap();
            (i.kind, i.damage, i.sold_as) = (1, 5 + n as u16, 1);
            s.weapons.push(Weapon { item: form, kind: 2, pellets: 1, reach: 100, ..Default::default() });
            s.wears.push(Wear { item: form, health: 100, costs: [1.0, 0.2], ..Default::default() });
        }
    })
}
/// Everybody can make something of a bread: the last one is kept.
pub fn with_a_use_for_bread() -> Full {
    made(0, |s, items| {
        let first = s.links.len() as u16;
        s.links.extend([items[5], 1, items[6], 1]);
        s.recipes.push(story::Recipe { first, takes: 1, gives: 1, ..Default::default() });
    })
}
/// The honey is something that a task needs.
pub fn with_a_task() -> Full {
    made(0, |s, items| s.items.iter_mut().find(|i| i.form == items[7]).unwrap().sold_as = story::NEEDED)
}
/// A talk line ending with `ShowBarterMenu(10)` (talk -> trade -> talk).
pub fn with_trade_talk() -> (Full, Form) {
    let mut topic_form = 0;
    let f = made(0, |s, _| {
        let potter = s.form(id::POTTER);
        let quest = s.form(id::QUEST);
        let barter = s.place(&call(n(), Some(potter), "ShowBarterMenu", &[10]));
        let topic = s.form(more::CORNER + 20);
        let again = s.form(more::CORNER + 21);
        let mut l = Lines { s, quest };
        let l1 = l.add(more::CORNER + 120, topic, Said { flags: 16384, says: &["Let us look at the shelf then."], choices: &[again], end: barter, ..Default::default() });
        let l2 = l.add(more::CORNER + 121, again, Said { prompt: "Back to the ware.", says: &["Good enough."], ..Default::default() });
        for (i, line) in [l1, l2].into_iter().enumerate() {
            let form = s.define(more::CORNER + 20 + i as u32, Kind::Topic, s.topics.len());
            let first_line = s.order.len() as u16;
            s.order.push(line);
            s.topics.push(Topic { form, priority: 50.0, first_line, lines: 1, ..Default::default() });
        }
        topic_form = topic;
    });
    (f, topic_form)
}

/// With so many more kinds of things in the chest, and as many notes.
pub fn crowded(extra: usize) -> Full {
    made(extra, |_, _| ())
}
fn made(extra: usize, change: impl FnOnce(&mut story::Story, &[Form])) -> Full {
    made_after(&[], extra, change)
}
fn made_after(first: &[u32], extra: usize, change: impl FnOnce(&mut story::Story, &[Form])) -> Full {
    let Small { mut s, .. } = small_after(first);
    let me = s.form(id::ME);
    let mine = s.form(id::MY_KIND);
    let offered = s.text(OFFERED);
    s.persons.iter_mut().filter(|p| p.form == mine).for_each(|p| (p.items, p.name) = (0, offered)); // what the player has here is given to them
    // --- attributes and skills ---
    let attributes = [
        ("Back", "Bac", "How much clay you lift in one go, and how hard you hit when it comes to that."),
        ("Eye", "Eye", "You see the crack before the pot breaks, and who comes up the path before the dog does."),
        ("Breath", "Bre", "Long nights at the fire hole. How much you can take, and how long you last."),
        ("Tongue", "Ton", "People buy from you, tell you things, and forgive you."),
        ("Wits", "Wit", "Glazes, sums, letters. With more of it you learn faster, and some things are said only to those who can follow them; with little of it, others are said more slowly."),
        ("Hands", "Han", "Quick and quiet hands."),
        ("Luck", "Luc", "A little of everything."),
    ];
    let skills = [
        "Haggling", "Heavy tools", "Fire", "Locks and lids", "Powder", "Healing herbs", "Close work", "Mending", "Glazes and other science", "Slings",
        "Walking softly", "Talk", "Living outdoors", "Bare hands",
    ];
    for (i, (name, short, text)) in attributes.into_iter().enumerate() {
        let (name, short_name, text) = (s.text(name), s.text(short), s.text(text));
        s.values.push(ValueEntry { value: 5 + i as u16, name, short_name, text });
    }
    for (i, name) in skills.into_iter().enumerate() {
        let text = s.text(&format!("{name}: what one learns in seven years at the wheel and forgets in one winter without it. Who is good at it finds ways that others do not even see, and is asked for by name in three valleys."));
        let name = s.text(name);
        s.values.push(ValueEntry { value: 32 + i as u16, name, short_name: name, text });
    }
    // --- peoples and oddities ---
    let mut races = vec![];
    for (i, (name, offered)) in [("River people", 1), ("Hill people", 1), ("Cats", 0), ("People from over the sea", 1)].into_iter().enumerate() {
        let name = s.text(name);
        let f = s.define(more::RACES + i as u32, Kind::Race, name as usize);
        s.forms[f as usize].flags = offered;
        if offered != 0 {
            races.push(f);
        }
    }
    s.persons[0].race = races[1];
    let never = s.place(&n().int(0));
    let mut traits = vec![];
    for (i, name) in ["Left-handed", "Never cold", "Sings while working", "Forbidden", "Counts everything twice"].into_iter().enumerate() {
        let form = s.define(more::TRAITS + i as u32, Kind::Perk, s.perks.len());
        let text = s.text(&format!("{name}. It has been so since you were small, and nobody in the family can say where it comes from. It helps you with one thing and stands in your way with another."));
        let name = s.text(name);
        let first_effect = s.effects.len() as u16;
        s.effects.push(Effect { value: 5 + i as u16, amount: 1 });
        s.perks.push(Perk { form, name, text, flags: 1, level: 1, first_effect, effects: 1, condition: if i == 3 { never } else { 0 }, ..Default::default() });
        if i == 4 {
            s.odds.push(Odd { perk: form, point: 40, doing: 3, number: 0.5, ..Default::default() });
        }
        traits.push(form);
    }
    let nothing = s.define(more::TRAITS + 9, Kind::Perk, s.perks.len());
    s.perks.push(Perk { form: nothing, ..Default::default() });
    // For a new level: one with two ranks, and one that nobody has reached yet.
    let mut learned = vec![];
    for (i, (name, level, rank)) in [("Steady hands", 2, 0), ("Steady hands", 2, 1), ("Knows every glaze", 6, 0)].into_iter().enumerate() {
        let (id, at) = (more::TRAITS + 4 + u32::from(level) / 2, s.perks.len());
        let form = if rank == 0 { s.define(id, Kind::Perk, at) } else { s.another(id, Kind::Perk, at) };
        if rank > 0 {
            s.perks[at - 1].next = form;
        }
        let (name, text) = (s.text(name), s.text("It took years, and now it goes by itself."));
        let first_effect = s.effects.len() as u16;
        s.effects.push(Effect { value: 10, amount: 1 + i as i16 });
        s.perks.push(Perk { form, name, text, flags: 2 | u8::from(rank == 0) << 2, level, first_effect, effects: 1, ..Default::default() });
        learned.push(form);
    }
    // --- things ---
    let mut items = vec![s.form(id::COAL)];
    #[rustfmt::skip]
    let things: [(&str, u8, u16, u16, u16, u32, f32); 18] = [
        ("Sling", 1, 9, 0, 0, 12, 0.5), ("Fire iron", 1, 14, 0, 0, 8, 3.5), ("Leather apron", 2, 0, 35, 0, 20, 4.0), ("Felt hat", 2, 0, 5, 0, 6, 0.3),
        ("Bread", 3, 0, 0, 12, 1, 0.4), ("Plum brandy", 3, 0, 0, 30, 9, 0.7), ("Honey", 3, 0, 0, 18, 7, 0.5), ("Clay balls", 4, 0, 0, 0, 1, 0.1),
        ("Key to the glaze cupboard", 5, 0, 0, 0, 0, 0.0), ("Grandmother's book of glazes, without its last page", 6, 0, 0, 0, 60, 1.2),
        ("Cracked jug", 0, 0, 0, 0, 1, 1.1), ("Blue bowl", 0, 0, 0, 0, 40, 0.8), ("Salt", 0, 0, 0, 0, 2, 5.0), ("Rope", 0, 0, 0, 0, 3, 2.0),
        ("Lamp oil", 0, 0, 0, 0, 4, 1.0), ("Spy hole plug", 0, 0, 0, 0, 0, 0.2), ("Turning wheel", 0, 0, 0, 0, 75, 40.0), ("Seger cones", 0, 0, 0, 0, 5, 0.1),
    ];
    for (i, (name, kind, damage, armour, heals, value, weight)) in things.into_iter().enumerate() {
        let form = s.define(more::ITEMS + i as u32, Kind::Item, s.items.len());
        let name = s.text(name);
        let slots = if kind == 2 { 1 << (i & 1) } else { 0 };
        let (first_dose, mut doses) = if heals > 0 { (s.dose(heals), 1) } else { (0, 0) };
        if i == 5 { // the brandy also lends something for a while, and takes something
            s.doses.push(Dose { amount: 2, seconds: 240, value: 5, how: DOSE_LENT, ..Default::default() });
            s.doses.push(Dose { amount: 1, seconds: 90, value: 9, how: DOSE_LENT | DOSE_TAKES | DOSE_FIXED, ..Default::default() });
            s.doses.push(Dose { amount: 9, seconds: 90, value: 13, how: DOSE_LENT, ..Default::default() }); // of which the file has no name
            doses = 4;
        }
        if i == 6 { // honey does it slowly
            *s.doses.last_mut().unwrap() = Dose { amount: heals / 6, seconds: 6, value: 16, ..Default::default() };
        }
        s.items.push(Item { form, name, value, weight, kind, slots, damage, armour, first_dose, doses, sold_as: [128, 1, 2, 16, 1, 0, 8][usize::from(kind)], instance: NO_INSTANCE, rounds: if i == 0 { 1 } else { 0 }, ..Default::default() });
        if kind == 1 {
            let (kind, range) = if i == 0 { (5, 3000) } else { (2, 0) };
            s.weapons.push(Weapon { item: form, kind, range, pellets: 1, reach: 100, ..Default::default() });
        }
        items.push(form);
        if kind == 1 || kind == 2 {
            s.wears.push(Wear { item: form, health: 100, covers: if kind == 2 { COVERS_BODY } else { 0 }, costs: [1.0, 0.2], ..Default::default() });
        }
    }
    // A list of what it takes, as most weapons of the game have one: a list has no name.
    let takes = s.define(5990, Kind::List, s.lists.len());
    let (first, _) = s.links([items[8]]);
    s.lists.push(ListEntry { first, count: 1 });
    s.items.iter_mut().filter(|i| i.form == items[1]).for_each(|i| i.ammo = takes);
    let longing = s.define(more::LONGING, Kind::Habit, s.habits.len());
    let (name, first_dose) = (s.text("Thinks of the brandy"), s.doses.len() as u16);
    s.doses.push(Dose { amount: 1, seconds: 0xffff, value: 11, how: DOSE_LENT | DOSE_TAKES | DOSE_FIXED, ..Default::default() });
    s.habits.push(Habit { form: longing, first_dose, name, doses: 1, ..Default::default() });
    let brandy = s.items.iter_mut().find(|i| i.form == items[6]).unwrap();
    (brandy.habit, brandy.chance) = (s.habits.len() as u8, 100);
    let mut inside = items[1..15].to_vec();
    for i in 0..extra {
        let form = s.define(1000 + i as u32, Kind::Item, s.items.len());
        let name = s.text(&format!("Shard {i}"));
        s.items.push(Item { form, name, weight: 0.1, value: i as _, sold_as: 128, instance: NO_INSTANCE, ..Default::default() });
        items.push(form);
        inside.push(form);
    }
    let (first_item, _) = s.links(inside.iter().flat_map(|&f| [f, 1 + f % 4]).collect::<Vec<_>>());
    let name = s.text("Glaze chest");
    let kind = s.define(more::CHEST_KIND, Kind::Thing, s.things.len());
    s.things.push(Thing { form: kind, name, first_item, items: inside.len() as u16, kind: 6, ..Default::default() });
    let coal = s.form(id::COAL);
    let [stock, seller] = [id::STOCK_KIND, id::POTTER_KIND].map(|i| s.form(i));
    let (first_item, _) = s.links(inside.iter().flat_map(|&f| [f, 1 + f % 4]).chain([coal, 60]).collect::<Vec<_>>());
    let i = s.things.iter().position(|t| t.form == stock).unwrap();
    (s.things[i].first_item, s.things[i].items) = (first_item, inside.len() as u16 + 1);
    s.persons.iter_mut().find(|p| p.form == seller).unwrap().deals_in = 0xff;
    let hall = s.form(id::HALL);
    let mut chests = vec![];
    for (i, flags) in [(more::CHEST, 0), (more::LOCKED, 8)] {
        let form = s.define(i, Kind::Placed, s.placed.len());
        s.placed.push(Placed { form, base: kind, place: hall, instance: NO_INSTANCE, flags, kind: 6, count: 1, model: NO_BODY, ..Default::default() });
        chests.push(form);
    }
    // --- tasks ---
    let mut tasks = vec![s.form(id::QUEST)];
    for t in 0..3u32 {
        let form = s.define(more::TASK + t, Kind::Quest, s.quests.len());
        let name = s.text(["The blue of the plum tree year", "A lid for every pot", "What the river took"][t as usize]);
        let first_goal = s.goals.len() as u16;
        for i in 0..[9, 2, 1][t as usize] {
            let text = s.text(&format!("{} {}", i + 1, ["ask the lock keeper's daughter what she saw on the night when the barge went down, and whether anybody else was there", "find a lid"][(i % 2) as usize]));
            s.goals.push(Goal { number: 10 * (i + 1) as u16, text, ..Default::default() });
        }
        let goals = s.goals.len() as u16 - first_goal;
        let (first_stage, quest) = (s.stages.len() as u16, s.quests.len() as u16);
        s.stages.push(Stage { number: 100, flags: if t == 2 { 2 } else { 1 }, quest, ..Default::default() });
        s.quests.push(Quest { form, name, instance: NO_INSTANCE, first_stage, stages: 1, first_goal, goals, ..Default::default() });
        tasks.push(form);
    }
    // --- talk: many answers, a long one, a long tale ---
    let quest = s.form(id::QUEST);
    let topics: Vec<Form> = (0..21).map(|i| s.form(more::TALES + i)).collect();
    let mut l = Lines { s: &mut s, quest };
    let mut lines = vec![
        l.add(more::STORY, topics[0], Said { says: &["Ask."], choices: &topics[1..18], ..Default::default() }),
        l.add(more::STORY + 100, topics[1], Said { prompt: "Tell me about the old kiln.", says: &[LONG_TALE, "And that is that."], ..Default::default() }),
    ];
    for i in 2..18usize {
        let short = format!("What about the {} shelf?", ["second", "third", "fourth", "fifth", "sixth", "seventh"][i % 6]);
        let prompt = if i == 4 { LONG_ANSWER } else if i == 6 { "" } else { short.as_str() };
        lines.push(l.add(more::STORY + 100 + i as u32, topics[i], Said { flags: if i % 5 == 0 { 512 } else if i == 2 { 16 } else { 0 }, prompt, says: &[if i == 3 { LONG_TALE } else { "That one is for bowls." }], ..Default::default() }));
    }
    // A talk that goes on until one says goodbye.
    lines.push(l.add(more::STORY + 118, topics[18], Said { says: &["Well?"], choices: &topics[19..], ..Default::default() }));
    lines.push(l.add(more::STORY + 119, topics[19], Said { prompt: "Is it warm yet?", says: &["No."], choices: &topics[19..], ..Default::default() }));
    lines.push(l.add(more::STORY + 120, topics[20], Said { flags: 1, prompt: "I must go.", says: &["Go, then."], ..Default::default() }));
    for (i, line) in lines.into_iter().enumerate() {
        let form = s.define(more::TALES + i as u32, Kind::Topic, s.topics.len());
        let first_line = s.order.len() as u16;
        s.order.push(line);
        s.topics.push(Topic { form, priority: 50.0, first_line, lines: 1, ..Default::default() });
    }
    // --- talks without a way out ---
    // A question that has to be answered: both of its answers lead back to it, so the story offers no farewell. And a talk whose
    // only end does something (16384: its results act): the player is given a piece of coal.
    let [asks, left, right, deals, goes] = [0, 1, 2, 3, 4].map(|i| s.form(more::CORNER + i));
    let coal = s.form(id::COAL);
    let gives = s.place(&call(n(), Some(me), "AddItem", &[coal as i32, 1]));
    let mut l = Lines { s: &mut s, quest };
    let lines = [
        l.add(more::CORNER + 100, asks, Said { says: &["The left hand or the right one."], choices: &[left, right], ..Default::default() }),
        l.add(more::CORNER + 101, left, Said { prompt: "The left hand.", says: &["It is noted."], choices: &[asks], ..Default::default() }),
        l.add(more::CORNER + 102, right, Said { prompt: "The right hand.", says: &["It is noted."], choices: &[asks], ..Default::default() }),
        l.add(more::CORNER + 103, deals, Said { says: &["Going is written down."], choices: &[goes], ..Default::default() }),
        l.add(more::CORNER + 104, goes, Said { flags: 16384 | 1, prompt: "I am going.", says: &["A piece of coal for the road."], end: gives, ..Default::default() }),
    ];
    for (i, line) in lines.into_iter().enumerate() {
        let form = s.define(more::CORNER + i as u32, Kind::Topic, s.topics.len());
        let first_line = s.order.len() as u16;
        s.order.push(line);
        s.topics.push(Topic { form, priority: 50.0, first_line, lines: 1, ..Default::default() });
    }
    // --- messages ---
    let mut messages = vec![];
    let long = "Rules of the kiln hall\r\n\r\n".to_string()
        + &(1..15).map(|i| format!("{i}. Who takes the last log brings two, and who leaves the damper open sits up the next night with the fire.\r\n")).collect::<String>();
    #[rustfmt::skip]
    let boxes: [(&str, &str, bool, u16, &[(&str, Code)]); 12] = [
        ("Warm", "The stones are warm. Somebody was here before you.", false, 4, &[]),
        ("", "Press &sUActnActivate; at the kiln to look into it, and &-sUActnMenumode; for the day book. Move with &-sUActnForward;&-sUActnSldleft;&-sUActnBack;&-sUActnSldright;.", false, 6, &[]),
        ("The scales", "It weighs %.1f pounds, and %.0f is written on it. 100%% clay.", true, 0, &[]),
        ("The board", &long, true, 0, &[]),
        ("The cupboard", "Nine drawers, and not one with a name on it. Which one?", true, 0, &[
            ("The first", 0), ("The one with the brass handle that was polished more often than all of the others together", 0), ("Never seen", never), ("The third", 0),
            ("The fourth", 0), ("The fifth", 0), ("The sixth", 0), ("The seventh", 0), ("The last", 0), ("None", 0)]),
        ("", "All of it is gone.", true, 0, &[("Nobody can press this", never)]),
        ("The board", &long, true, 0, &[("I will", 0), ("I will not", 0)]),
        ("Strange", "&sNobodyKnows; is no button of ours, 5% is no number, and & stands alone.", true, 0, &[]),
        ("Empty", "", true, 0, &[("Yes", 0), ("No", 0)]),
        ("A trick", "Fly with &sUActnFly;.", false, 4, &[]),
        ("Silence", "", false, 4, &[]),
        ("A hard winter", "It promises what is not here.", true, 0, &[("No", 0), ("Yes", 0)]),
    ];
    let five = s.number(12.5);
    for (i, (title, text, r#box, seconds, buttons)) in boxes.into_iter().enumerate() {
        let form = s.define(if i == 11 { 0x0011_E661 } else { more::MESSAGES + i as u32 }, Kind::Message, s.messages.len());
        let (title, text) = (s.text(title), s.text(text));
        let first_button = s.buttons.len() as u16;
        for &(t, condition) in buttons {
            let text = s.text(t);
            s.buttons.push(Button { text, condition, ..Default::default() });
        }
        s.messages.push(Message { form, title, text, first_button, buttons: buttons.len() as u8, r#box: r#box.into(), seconds });
        messages.push(s.place(&n().int(form as i32).with(Op::Number, five).int(40).call("ShowMessage", 3, false).op(Op::Pop)));
    }
    // --- fades and notes ---
    let mut fades = vec![];
    for (i, (lasts, seconds, keys)) in [
        (0, 2.0, vec![(0.0, [0, 0, 0, 0]), (0.5, [0, 0, 0, 255]), (1.0, [0, 0, 0, 0])]),
        (1, 1.0, vec![(0.0, [255, 240, 220, 128]), (1.0, [255, 240, 220, 0])]),
        (1, 1.0, vec![]),
    ].into_iter().enumerate() {
        let form = s.define(more::FADES + i as u32, Kind::Fade, s.fades.len());
        let first_key = s.fade_keys.len() as u16;
        s.fade_keys.extend(keys.iter().map(|&(at, colour)| FadeKey { at, colour }));
        s.fades.push(Fade { form, first_key, keys: keys.len() as u8, lasts, seconds, ..Default::default() });
        fades.push(s.place(&call(n(), None, "ApplyImageSpaceModifier", &[form as i32])));
    }
    let mut notes = vec![];
    let own = [format!("To whoever lights it next\n{LONG_TALE}"), "Milk, salt, string".into(), String::new()];
    for (i, text) in own.into_iter().chain((0..extra).map(|i| format!("Leaf {i}"))).enumerate() {
        let text = s.text(&text);
        let form = s.define(if i < 3 { more::NOTES } else { 5000 } + i as u32, Kind::Note, text as usize);
        notes.push(s.place(&call(n(), None, "AddNote", &[form as i32])));
    }
    // --- recipes, one of them of more things than have room ---
    let (glazes, wet) = (i32::from(s.form(id::GLAZES)), i32::from(s.form(id::WET)));
    for i in 0..24usize {
        let takes = if i == 3 { 9 } else { 1 + i % 4 };
        let (first, _) = s.links((0..takes).map(|k| items[1 + (i * 3 + k) % 18]).chain([items[1 + i % 18]]).flat_map(|f| [f, 1 + f % 3]).collect::<Vec<_>>());
        let name = s.text(&format!("{} of the {i}th kind, as the old book has it", ["Lustre", "Slip", "Wash"][i % 3]));
        let (form, category) = (s.form(3000 + i as u32), s.form(id::WET));
        s.recipes.push(Recipe { form, name, category, first, takes: takes as u8, gives: 1, skill: if i % 2 == 0 { 40 } else { 0 }, level: 12, ..Default::default() });
    }
    // --- what opens the pages of making a character ---
    let mut menu = |calls: &[(&str, &[i32])]| {
        let p = calls.iter().fold(n(), |p, (f, a)| call(p, None, f, a));
        s.place(&p)
    };
    let name = menu(&[("ShowNameMenu", &[])]);
    let looks = menu(&[("ShowRaceMenu", &[])]);
    let attributes = menu(&[("ShowLoveTesterMenuParams", &[40])]);
    let one_more = menu(&[("AddSPECIALPoints", &[1])]);
    let skills = menu(&[("SetTagSkills", &[3])]);
    let tags_rev = menu(&[("SetPlayerTagSkill", &[45, 0]), ("SetPlayerTagSkill", &[44, 1]), ("SetPlayerTagSkill", &[43, 2]), ("SetPlayerTagSkill", &[42, 3]), ("SetTagSkills", &[3])]);
    let traits_menu = menu(&[("ShowTraitMenu", &[])]);
    let all_again = menu(&[("SetSPECIALPoints", &[42]), ("SetTagSkills", &[4]), ("ShowTraitMenu", &[]), ("GetPlayerName", &[])]);
    let recipes = [glazes, wet].map(|c| menu(&[("ShowRecipeMenu", &[c])]));
    let (potter, cat) = (s.form(id::POTTER), s.form(id::CAT));
    let trade = s.place(&call(n(), Some(potter), "ShowBarterMenu", &[10]));
    let aloud = [potter, cat].map(|who| s.place(&call(call(n(), Some(who), "Enable", &[]), Some(who), "SayTo", &[me as i32, topics[1] as i32]))).to_vec();
    // In a script that nobody has, so that the check of the file sees what the tests run.
    let all: Vec<_> = [name, looks, attributes, one_more, skills, tags_rev, traits_menu, all_again, recipes[0], recipes[1], trade].iter().chain(&aloud).chain(&messages).chain(&fades).chain(&notes).map(|&c| (Event::OnAlarm, 0, c)).collect();
    script(&mut s, 0, 0, &all);
    let ledger = s.form(id::LEDGER);
    s.placed.iter_mut().find(|p| p.form == ledger).unwrap().lock = 25;
    s.fits().unwrap();
    change(&mut s, &items);
    Full {
        bytes: s.bytes(), things: s.items.iter().map(|i| (s.forms[usize::from(i.form)].id, i.kind)).collect(), me, potter, hall, chest: chests[0], locked: chests[1], ledger, pin: s.form(id::PIN), tales: topics[0], tale: topics[1], items, traits, learned, nothing, races, tasks, name, looks,
        attributes, one_more, skills, tags_rev, traits_menu, all_again, recipes, trade, aloud, messages, fades, notes, no_way_out: NoWayOut { asks, deals, coal },
    }
}
