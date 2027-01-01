//! Laws 22.1 to 22.3: a call that names something of the wrong kind, nothing, or what is not here changes nothing and answers 0; a number at a border
//! is held to 32 bits, and none is 0; and after any of them the game goes on, with a state that can be saved.

use crate::calls::{self, Call};
use crate::world::*;
use story::small::id;
use storycheck::Order;

/// One form of each kind.
const KINDS: [(&str, u32); 26] = [
    ("quest", id::QUEST), ("topic", id::GREET), ("line", 100), ("global", id::HOUR), ("item", APRON), ("person", id::POTTER_KIND), ("thing", id::KILN_KIND),
    ("placed", GUARD), ("package", id::STOKE), ("message", HINT), ("perk", PERK), ("faction", RIVALS), ("list", SUPPLIES), ("place", FIELD), ("note", NOTE),
    ("voice", VOICE), ("race", RACE), ("sound", SOUND), ("fade", DUSK), ("idle", WAVE), ("world", VALLEY), ("region", REGION), ("reputation", FAME), ("habit", CRAVING),
    ("category", id::GLAZES), ("nothing that is here", ELSEWHERE),
];
fn form(kind: &str) -> Option<u32> {
    KINDS.iter().find(|k| k.0 == kind.split('/').next().unwrap()).map(|k| k.1)
}

/// Of numbers: a right one, and which whole numbers are right. What is not is of the wrong class.
fn number(kind: &str) -> (f32, std::ops::RangeInclusive<i32>) {
    const ALL: std::ops::RangeInclusive<i32> = i32::MIN..=i32::MAX;
    match kind {
        "value" => (6.0, 0..=76),
        "stat" => (3.0, 0..=42),
        "skill" => (36.0, 32..=45),
        "tag" => (1.0, 0..=3),
        "axis" => (1.0, 0..=2),
        "upright" => (2.0, 2..=2),
        "side" => (1.0, 0..=1),
        "side3" => (1.0, 0..=2),
        "size" => (2.0, 1..=5),
        "stage" | "goal" => (10.0, 10..=10),
        "count" => (2.0, 1..=i32::MAX),
        "speed" => (2.0, 1..=i32::MAX),
        "level" => (5.0, 1..=i32::MAX),
        "creature" => (3.0, 0..=7),
        "sex" | "yes" | "rank" => (1.0, ALL),
        "amount" | "points" | "percent" | "group" => (3.0, ALL),
        "menu" => (1009.0, ALL),
        _ => panic!("{kind}"),
    }
}
const BORDERS: [f32; 20] = [
    0.0, -0.0, 1.0, -1.0, 0.5, -0.5, 77.0, 300.0, 65_536.0, 16_777_216.0, 16_777_217.0, -16_777_216.0, 2_147_483_520.0, 2_147_483_648.0, -2_147_483_648.0, 1e30,
    f32::MAX, f32::INFINITY, f32::NEG_INFINITY, f32::NAN,
];

/// In the place of an argument: on whom it is called.
const ON: usize = 99;
/// What rightly does something although an argument is wrong, and why. `true`: the same as if it had not been given.
/// (An argument that may be left out, and is 0, is always taken for one that was.)
const RIGHTLY: [(&str, usize, bool, &str); 15] = [
    ("RemoveAllItems", 0, true, "what goes to a chest that is not on this disc is gone from here all the same"),
    ("KillActor", 0, true, "dead by nobody's hand"),
    ("Activate", 0, true, "by whoever the script is with"),
    ("RemoveMe", 0, true, "it is gone all the same"),
    ("SayTo", 0, true, "it is said into the air"),
    ("SayTo", 1, false, "nothing is said, and whoever waits for its end hears of it: a topic need not be on this disc"),
    ("Say", 0, false, "the same"),
    ("GetIsCurrentPackage", 0, true, "who has no package yet chooses one when asked"),
    ("MenuMode", 0, false, "0 asks for any menu"),
    ("GetFactionRank", 0, false, "-1: no member"),
    ("GetFactionRank", ON, false, "the same"),
    ("SetGlobalTimeMultiplier", 0, false, "less than 1 is slow; tested by itself"),
    ("GetIsSex", 0, false, "all but 1 means a man"),
    ("ShowLoveTesterMenuParams", 0, false, "the page opens in any case"),
    ("AddSPECIALPoints", 0, false, "the same"),
];

/// All that came of a call.
#[derive(Debug, PartialEq)]
struct Came {
    answer: u32,
    state: Vec<u8>,
    heard: Vec<Order>,
}
struct Tries {
    w: W,
    /// Moments in which it is tried: at the start, and in the middle of things.
    moments: Vec<Vec<u8>>,
    wrong: Vec<String>,
    calls: usize,
}
impl Tries {
    fn new() -> Tries {
        let mut w = W::new();
        let mut moments = vec![w.p.save()];
        // Things given and worn, a fight, a perk, a quest under way, a page open, a message waiting.
        w.ask("AddItem", id::ME, &[I(TOKEN), N(3.0)]);
        w.ask("EquipItem", id::ME, &[I(TOKEN)]);
        w.ask("SetStage", 0, &[I(id::QUEST), N(10.0)]);
        w.ask("AddPerk", 0, &[I(PERK)]);
        w.ask("AddNote", 0, &[I(NOTE)]);
        w.ask("SetActorValue", id::POTTER, &[N(6.0), N(8.0)]);
        w.ask("DamageActorValue", id::POTTER, &[N(16.0), N(20.0)]);
        w.ask("StartCombat", GUARD, &[I(id::ME)]);
        w.ask("ShowMessage", 0, &[I(id::ASK)]);
        w.ask("ApplyImageSpaceModifier", 0, &[I(DUSK)]);
        w.ask("SetTagSkills", 0, &[N(3.0)]);
        moments.push(w.p.save());
        Tries { w, moments, wrong: vec![], calls: 0 }
    }
    fn call(&mut self, moment: usize, c: &Call, on: f32, args: &[f32]) -> Came {
        let w = &mut self.w;
        w.p.load(&self.moments[moment]).unwrap();
        w.p.forget_since(0, 0);
        self.calls += 1;
        let (answer, _) = w.p.call(c.name, Some(to_form(on)), args, w.run);
        let heard = w.p.orders();
        let state = w.p.save();
        // Whatever it was: the game goes on, and a save holds only numbers.
        let sound = |p: &storycheck::Play| p.unsound();
        let (at_once, answered) = (sound(&w.p), answer.is_finite());
        for _ in 0..3 {
            w.p.tick(0.05);
        }
        let later = sound(&w.p);
        w.p.orders();
        if at_once + later != 0 || !answered {
            self.wrong.push(format!("{} on {on} with {args:?}: answers {answer}, {at_once} and then {later} unsound numbers in the state", c.name));
        }
        // No number is like another none, and 0 has no sign that anybody should see.
        Came { answer: (answer + 0.0).to_bits(), state, heard }
    }
    /// The laws of one wrong call.
    fn nothing(&mut self, moment: usize, c: &Call, on: f32, args: &[f32], why: &str) {
        let came = self.call(moment, c, on, args);
        let mut what = vec![];
        if came.answer != 0 { what.push(format!("answers {}", f32::from_bits(came.answer))) }
        if came.state != self.moments[moment] { what.push("changes the state".into()) }
        if !came.heard.is_empty() { what.push(format!("wants {:?}", came.heard)) }
        if !what.is_empty() { self.wrong.push(format!("{} {}: {why}: {}", c.name, moment, what.join(", "))) }
    }
}
/// As `to_form` in run.cpp.
fn to_form(x: f32) -> u16 {
    if x >= 1.0 && x < 65_535.0 { x as u16 } else { 0 }
}

/// The right arguments of a call; those that may be left out are there too.
pub fn right(w: &W, c: &Call) -> Vec<f32> {
    c.args.iter().map(|(kind, _)| form(kind).map_or_else(|| number(kind).0, |id| w.f(id).into())).collect()
}
fn whom(w: &W, c: &Call) -> f32 {
    if c.on == "-" { 0.0 } else { w.f(id::POTTER).into() }
}
/// What is of another kind than this, with a name for it.
fn others(w: &W, kind: &str) -> Vec<(String, f32)> {
    let mut all: Vec<(String, f32)> = KINDS.iter().filter(|k| !kind.split('/').any(|a| a == k.0)).map(|k| (k.0.to_string(), w.f(k.1).into())).collect();
    all.extend([0.0, -3.0, 0.5, 60_000.0, 1e9, f32::INFINITY, f32::NAN].map(|x| (format!("{x}"), x)));
    all
}
fn finish(t: Tries, least: usize) {
    // One line for each function and kind of fault is enough to read.
    let mut said: Vec<&String> = t.wrong.iter().collect();
    said.dedup_by_key(|l| l.split(": ").next().unwrap().to_string());
    assert!(t.wrong.is_empty(), "{} of {} calls:\n{}", t.wrong.len(), t.calls, said.iter().map(|s| s.chars().take(260).collect::<String>()).collect::<Vec<_>>().join("\n"));
    assert!(t.calls > least, "{} calls", t.calls);
}

#[test]
fn what_is_of_the_wrong_kind_changes_nothing() {
    let mut t = Tries::new();
    for c in calls::all() {
        let (args, on) = (right(&t.w, &c), whom(&t.w, &c));
        for m in 0..2 {
            for (i, (kind, _)) in c.args.iter().enumerate().filter(|(_, a)| form(a.0).is_some()) {
                let rightly = RIGHTLY.iter().find(|r| (r.0, r.1) == (c.name, i));
                let with = |x: f32| { let mut a = args.clone(); a[i] = x; a };
                let none = t.call(m, &c, on, &with(0.0));
                for (what, x) in others(&t.w, kind) {
                    if c.args[i].1 && (to_form(x) == 0 || x >= t.w.g.s.forms.len() as f32) {
                        if t.call(m, &c, on, &with(x)) != none { t.wrong.push(format!("{} {m}: argument {i} is {what}: not the same as without it", c.name)) }
                        continue;
                    }
                    match rightly {
                        None => t.nothing(m, &c, on, &with(x), &format!("argument {i} is {what}")),
                        Some((.., as_none, _)) => {
                            let came = t.call(m, &c, on, &with(x));
                            if *as_none && came != none { t.wrong.push(format!("{} {m}: argument {i} is {what}: not the same as without it", c.name)) }
                        }
                    }
                }
            }
            if c.on == "-" || RIGHTLY.iter().any(|r| (r.0, r.1) == (c.name, ON)) { continue }
            for (what, x) in others(&t.w, "placed") {
                // Who is not named may be the player.
                if c.on == "me" && to_form(x) == 0 { continue }
                t.nothing(m, &c, x, &args, &format!("on {what}"));
            }
            if c.on != "placed" {
                let kiln = t.w.f(id::KILN).into();
                t.nothing(m, &c, kiln, &args, "on a kiln");
            }
        }
    }
    finish(t, 12_000);
}

#[test]
fn numbers_at_the_borders() {
    let mut t = Tries::new();
    for c in calls::all() {
        let (args, on) = (right(&t.w, &c), whom(&t.w, &c));
        for (i, (kind, _)) in c.args.iter().enumerate().filter(|(_, a)| form(a.0).is_none()) {
            let fits = number(kind).1;
            let with = |x: f32| { let mut a = args.clone(); a[i] = x; a };
            let rightly = RIGHTLY.iter().any(|r| (r.0, r.1) == (c.name, i));
            for m in 0..2 {
                for x in BORDERS {
                    if !rightly && !fits.contains(&(x as i32)) { t.nothing(m, &c, on, &with(x), &format!("argument {i} is {x}")) } else { t.call(m, &c, on, &with(x)); }
                }
                // What is no number is 0, 0 has no sign, and what does not fit into 32 bits is held to them.
                for (a, b) in [(f32::NAN, 0.0), (-0.0, 0.0), (f32::INFINITY, 2_147_483_520.0), (1e30, 2_147_483_520.0), (f32::NEG_INFINITY, -2_147_483_648.0)] {
                    let (a_came, b_came) = (t.call(m, &c, on, &with(a)), t.call(m, &c, on, &with(b)));
                    if a_came != b_came { t.wrong.push(format!("{} {m}: argument {i}: {a} is not taken for {b}", c.name)) }
                }
            }
        }
    }
    finish(t, 2_000);
}

/// A list that holds itself: each thing in it once, and an end.
#[test]
fn a_list_that_holds_itself_has_an_end() {
    let mut w = W::new();
    w.does("AddItem", id::ME, &[I(ENDLESS), N(3.0)]);
    w.is("GetItemCount", id::ME, &[I(id::COAL)], 3.0);
    w.is("GetItemCount", id::ME, &[I(ENDLESS)], 3.0);
    w.is("GetEquipped", id::ME, &[I(ENDLESS)], 0.0);
    w.is("IsInList", id::COAL_HEAP, &[I(ENDLESS)], 1.0);
    w.does("RemoveItem", id::ME, &[I(ENDLESS), N(1.0)]);
    w.is("GetItemCount", id::ME, &[I(id::COAL)], 2.0);
}

/// Everything wrong at once, in every place: nothing but the game's own answers, whatever the function.
#[test]
fn nothing_but_nonsense() {
    let mut t = Tries::new();
    let nonsense: Vec<f32> = KINDS.iter().map(|k| t.w.f(k.1).into()).chain(BORDERS).collect();
    let mut dice = 1u32;
    let mut one = || { dice ^= dice << 13; dice ^= dice >> 17; dice ^= dice << 5; nonsense[dice as usize % nonsense.len()] };
    for l in story::FUNCTIONS.lines().filter_map(|l| l.strip_prefix("F(")?.strip_suffix(')')) {
        let mut p = l.split(", ");
        let (name, least, most) = (p.next().unwrap(), p.next().unwrap().parse::<usize>().unwrap(), p.next().unwrap().parse::<usize>().unwrap());
        // Its number of the text of a name is the converter's.
        if name == "Unknown" { continue }
        for k in 0..60 {
            let args: Vec<f32> = (0..least + k % (most - least + 1)).map(|_| one()).collect();
            let on = one();
            t.call(k % 2, &Call { name, on: "-", args: vec![] }, on, &args);
        }
    }
    finish(t, 10_000);
}
