//! Asks a story file how its things hang together: the laws of docs/story-laws.md. It works out everything that can happen, in the player's
//! favour: values are sets of numbers, what is not known is any number, and nothing that could happen once is ever taken back.
//! So what is reported as impossible is impossible, as far as this knows the engine (runtime/story/run.cpp, story.cpp, talk.cpp).

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::error::Error;
use story::{Event as E, *};

/// The numbers that something can be, or any (`None`); and in words why it is no other.
#[derive(Clone, Default)]
struct V(Option<BTreeSet<u32>>, String);
type Two = fn(f32, f32) -> f32;
impl V {
    fn any() -> V { V(None, String::new()) }
    fn one(x: f32) -> V { V(Some(BTreeSet::from([(x + 0.0).to_bits()])), String::new()) }
    fn bits(no: bool, yes: bool) -> V { V(Some([(no, 0.0f32), (yes, 1.0)].iter().filter(|b| b.0).map(|b| b.1.to_bits()).collect()), String::new()) }
    fn all(&self) -> Vec<f32> { self.0.iter().flatten().map(|b| f32::from_bits(*b)).collect() }
    fn yes(&self) -> bool { self.0.is_none() || self.all().iter().any(|x| *x != 0.0) }
    fn no(&self) -> bool { self.0.is_none() || self.all().contains(&0.0) }
    fn with(self, o: V) -> V {
        V(self.0.zip(o.0).map(|(a, b)| &a | &b).filter(|s| s.len() <= 48), if self.1 == o.1 { self.1 } else { format!("{} {}", self.1, o.1).trim().into() })
    }
    fn two(&self, o: &V, f: Two) -> V {
        if self.0.is_none() || o.0.is_none() { return V::any(); }
        V(Some(self.all().iter().flat_map(|a| o.all().into_iter().map(|b| (f(*a, b) + 0.0).to_bits()).collect::<Vec<_>>()).collect()), String::new())
    }
    fn words(&self) -> String { if self.1.is_empty() { format!("{:?}", self.all()) } else { self.1.clone() } }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum F { Runs, Stage, Ended, Shown, Done, On, Off, At, Reach, Got, Opened, Perk, Note, Orders, Offered, Says, Said, Page, Joined, Left, Used, Takes, Gives, Fades, Unfades, Block, Dead }

struct Ask<'a> {
    f: &'a [u8],
    numbers: Vec<f32>, code: Vec<u32>, forms: Vec<FormEntry>, links: Vec<u16>, scripts: Vec<Script>, blocks: Vec<Block>, instances: Vec<Instance>,
    quests: Vec<Quest>, stages: Vec<Stage>, goals: Vec<Goal>, targets: Vec<Target>, topics: Vec<Topic>, lines: Vec<Line>, persons: Vec<Person>, items: Vec<Item>,
    things: Vec<Thing>, places: Vec<Place>, placed: Vec<Placed>, packages: Vec<Package>, messages: Vec<Message>, buttons: Vec<Button>, perks: Vec<Perk>,
    fades: Vec<Fade>, lists: Vec<ListEntry>, recipes: Vec<Recipe>, known: Vec<u16>, order: Vec<u16>,
    facts: HashSet<(F, u16, u16)>,
    variables: Vec<V>, globals: Vec<V>,
    /// By place in the code: whether an `if` there could be yes, and why not.
    ifs: BTreeMap<u32, (bool, String)>,
    words: bool, changed: bool,
    vague: BTreeSet<String>,
    said: Vec<(&'static str, String, String)>,
}

fn table<T: Plain>(f: &[u8], t: usize) -> Vec<T> {
    let word = |at: usize| u32::from_le_bytes(f[at..at + 4].try_into().unwrap()) as usize;
    let (at, n, size) = (word(16 + 8 * t), word(20 + 8 * t), std::mem::size_of::<T>());
    // SAFETY: `Plain` types are numbers without gaps, so any bytes are one; the slice holds as many.
    f[at..at + n * size].chunks(size).map(|c| unsafe { std::ptr::read_unaligned(c.as_ptr().cast()) }).collect()
}

/// Questions to which run.cpp has the same answer for everybody.
const ONE: [&str; 10] = ["Unknown(", "Ignored(", "GetFurnitureMarkerID(", "IsLimbGone(", "GetGroupMemberCount(", "GetGroupTargetCount(", "GetDayOfWeek(", "IsDLCInstalled(", "GetXPForNextLevel(", "GetWeaponHealthPerc("];

/// Whom a piece runs for, with whom, and whose variables are its own.
struct For { me: V, other: V, own: u16 }

impl Ask<'_> {
    fn kind(&self, f: u16) -> u8 { self.forms.get(f as usize).map_or(0, |e| e.kind) }
    fn is(&self, f: u16, k: Kind) -> bool { f != 0 && self.kind(f) == k as u8 }
    fn index(&self, f: u16) -> usize { self.forms[f as usize].index as usize }
    fn id(&self, f: u16) -> String { format!("{:08X}", self.forms.get(f as usize).map_or(0, |e| e.id)) }
    fn same(&self, a: u16, b: u16) -> bool { a != 0 && b != 0 && self.forms[a as usize].id == self.forms[b as usize].id }
    fn has(&self, f: F, a: u16, b: u16) -> bool { self.facts.contains(&(f, a, b)) }
    fn add(&mut self, f: F, a: u16, b: u16) { self.changed |= self.facts.insert((f, a, b)); }
    fn quest(&self, f: u16) -> Option<Quest> { self.is(f, Kind::Quest).then(|| self.quests[self.index(f)]) }
    fn thing(&self, f: u16) -> Option<Placed> { self.is(f, Kind::Placed).then(|| self.placed[self.index(f)]) }
    fn base(&self, f: u16) -> u16 { self.thing(f).map_or(0, |p| p.base) }
    fn person(&self, f: u16) -> Option<Person> { let b = self.base(f); self.is(b, Kind::Person).then(|| self.persons[self.index(b)]) }
    fn run_of(&self, first: u16, n: usize) -> Vec<u16> { self.links[first as usize..first as usize + n].to_vec() }
    fn listed(&self, f: u16) -> Vec<u16> { if self.is(f, Kind::List) { let l = self.lists[self.index(f)]; self.run_of(l.first, l.count as usize) } else { vec![f] } }
    fn stage(&self, q: &Quest, n: i32) -> Option<u16> { (q.first_stage..q.first_stage + q.stages).find(|i| i32::from(self.stages[*i as usize].number) == n && self.stages[*i as usize].flags & 4 == 0) }
    fn goal(&self, q: &Quest, n: i32) -> Option<u16> { (q.first_goal..q.first_goal + q.goals).find(|i| i32::from(self.goals[*i as usize].number) == n) }
    fn instance(&self, f: u16) -> u16 {
        match self.kind(f) { 1 => self.quests[self.index(f)].instance, 5 => self.items[self.index(f)].instance, 8 => self.placed[self.index(f)].instance, _ => NO_INSTANCE }
    }
    /// Whether it can be switched off, and on.
    fn shown(&self, mut f: u16) -> (bool, bool) {
        let mut turned = false;
        while let Some(p) = self.thing(f) {
            if p.parent == 0 {
                let v = (p.flags & 1 != 0 || self.has(F::Off, f, 0), p.flags & 1 == 0 || self.has(F::On, f, 0));
                return if turned { (v.1, v.0) } else { v };
            }
            turned ^= p.flags & 2 != 0;
            f = p.parent;
        }
        (true, false)
    }
    fn reached(&self, place: u16) -> bool {
        self.is(place, Kind::Place) && { let p = self.places[self.index(place)]; self.has(F::Reach, if p.world != 0 { p.world } else { place }, 0) }
    }
    fn at(&self, f: u16) -> Vec<u16> { self.thing(f).map(|p| p.place).into_iter().chain(self.facts.iter().filter(|x| x.0 == F::At && x.1 == f).map(|x| x.2)).collect() }
    fn there(&self, f: u16) -> bool { self.shown(f).1 && self.at(f).iter().any(|p| self.reached(*p)) }
    fn openable(&self, p: &Placed) -> bool { p.flags & 8 == 0 || p.lock <= 100 || self.has(F::Got, p.key, 0) || self.has(F::Opened, p.form, 0) }
    fn go(&mut self, place: u16) {
        if !self.is(place, Kind::Place) { return; }
        let p = self.places[self.index(place)];
        if p.room != NO_ROOM { self.add(F::Reach, if p.world != 0 { p.world } else { place }, 0); }
    }
    fn get(&mut self, first: u16, n: usize) { for p in self.run_of(first, 2 * n).chunks(2) { for i in self.listed(p[0]) { self.add(F::Got, i, 0); } } }
    fn piece(&self, at: Code) -> std::ops::Range<usize> { let a = at as usize; a..a + self.code[a..].iter().position(|w| w & 255 == 0).unwrap() }

    fn exec(&mut self, from: Code, who: &For) -> V {
        if from == 0 { return V::one(1.0); }
        let end = self.piece(from).end;
        let (mut s, mut live, mut alive): (Vec<V>, BTreeSet<usize>, bool) = (vec![], BTreeSet::new(), true);
        let mut out: Option<V> = None;
        for at in from as usize..=end {
            if live.contains(&at) {
                if at == end { out.get_or_insert_with(|| V::one(0.0)); } else if !alive { s.clear(); }
                if at != end { alive = true; }
            }
            if !alive { continue; }
            let (w, a) = (self.code[at], self.code[at] as i32 >> 8);
            let own = |n: i32, a: &Self| if who.own == NO_INSTANCE { usize::MAX } else { a.instances[who.own as usize].first_variable as usize + n as usize };
            let read = |me: &Self, i: usize| { let mut v = me.variables.get(i).cloned().unwrap_or_else(V::any); if me.words { v.1 = format!("variable {} {:?}", me.whose(i), v.all()); } v };
            match w & 255 {
                0 => { let v = s.pop().unwrap_or_else(|| V::one(0.0)); out = Some(match out { Some(o) => { let why = v.1.clone(); let mut v = v.with(o); v.1 = why; v } None => v }); }
                1 => s.push(V::one(self.numbers[a as usize])),
                2 => s.push(V::one(a as f32)),
                3 => s.push(who.me.clone()),
                4 => s.push(who.other.clone()),
                5 => s.push(read(self, a as usize)),
                6 => s.push(read(self, own(a, self))),
                8 => s.push({ let mut v = self.globals.get(a as usize).cloned().unwrap_or_else(V::any); if self.words { v.1 = format!("global {a} {:?}", v.all()); } v }),
                7 | 11 => {
                    let v = if w & 255 == 11 { s.pop() } else { None };
                    let of = s.pop().unwrap();
                    let mut got: Option<V> = None;
                    for f in of.all() {
                        let i = self.instance(f as u16);
                        if i == NO_INSTANCE || a >= i32::from(self.scripts[self.instances[i as usize].script as usize].variables) { continue; }
                        let k = self.instances[i as usize].first_variable as usize + a as usize;
                        if let Some(v) = &v { self.put(k, v.clone()); }
                        let one = read(self, k);
                        got = Some(match got { Some(g) => g.with(one), None => one });
                    }
                    if v.is_none() { s.push(if of.0.is_none() { V::any() } else { got.unwrap_or_else(|| V::one(0.0)) }); }
                }
                9 => { let v = s.pop().unwrap(); self.put(a as usize, v); }
                10 => { let v = s.pop().unwrap(); self.put(own(a, self), v); }
                12 => { let v = s.pop().unwrap(); let new = self.globals[a as usize].clone().with(v); if new.0 != self.globals[a as usize].0 { self.globals[a as usize] = new; self.changed = true; } }
                13 => { let v = s.pop().unwrap(); let mut n = v.two(&V::one(0.0), |a, _| a.trunc()); n.1 = v.1; s.push(n); }
                19 => { let v = s.pop().unwrap(); s.push(v.two(&V::one(0.0), |a, _| -a)); }
                20 => { let v = s.pop().unwrap(); let mut n = V::bits(v.yes(), v.no()); if self.words { n.1 = format!("not ({})", v.words()); } s.push(n); }
                op @ (14..=18 | 21..=28) => {
                    let (y, x) = (s.pop().unwrap(), s.pop().unwrap());
                    let mut v = match op {
                        27 => V::bits(x.no() || y.no(), x.yes() && y.yes()),
                        28 => V::bits(x.no() && y.no(), x.yes() || y.yes()),
                        _ => {
                            let f: Two = [|a, b| a + b, |a, b| a - b, |a, b| a * b, |a, b| if b == 0.0 { a } else { a / b }, |a, b| if b as i32 == 0 { a } else { (a as i32).wrapping_rem(b as i32) as f32 },
                                |_, _| 0.0, |_, _| 0.0, |a, b| f32::from(a == b), |a, b| f32::from(a != b), |a, b| f32::from(a < b), |a, b| f32::from(a <= b), |a, b| f32::from(a > b), |a, b| f32::from(a >= b)][op as usize - 14];
                            let v = x.two(&y, f);
                            if op >= 21 && v.0.is_none() { V::bits(true, true) } else { v }
                        }
                    };
                    if self.words {
                        const SIGNS: [&str; 15] = ["+", "-", "*", "/", "%", "", "", "==", "!=", "<", "<=", ">", ">=", "and", "or"];
                        v.1 = match op { 27 if !x.yes() => x.words(), 27 if !y.yes() => y.words(), 27 => String::new(), _ => format!("{} {} {}", x.words(), SIGNS[op as usize - 14], y.words()) };
                    }
                    s.push(v);
                }
                29 => { live.insert(a as usize); alive = false; }
                30 => {
                    let v = s.pop().unwrap();
                    let i = self.ifs.entry(at as u32).or_default();
                    i.0 |= v.yes();
                    if self.words { i.1 = v.words(); }
                    if v.no() { live.insert(a as usize); if self.words && a as usize == end { out = Some(V(Some([0].into()), v.words())); } }
                    alive = v.yes();
                }
                31 => {
                    let args = s.split_off(s.len() - (a >> 16 & 15) as usize);
                    let on = if a >> 23 & 1 != 0 { s.pop().unwrap() } else { who.me.clone() };
                    let name = function_name(a as u16).unwrap_or("?");
                    let mut got = self.call(name, &on, &args, who);
                    if self.words {
                        let show = |v: &V| v.all().iter().map(|x| if *x >= 1.0 && x.fract() == 0.0 && (*x as usize) < self.forms.len() { self.id(*x as u16) } else { x.to_string() }).collect::<Vec<_>>().join("|");
                        got.1 = format!("{name}({}{}) {}", if a >> 23 & 1 != 0 { format!("on {}; ", show(&on)) } else { String::new() }, if name == "Unknown" { self.text(args[0].all()[0] as usize) } else { args.iter().map(show).collect::<Vec<_>>().join(", ") }, if got.0.is_none() { "any".into() } else { format!("{:?}", got.all()) });
                    }
                    s.push(got);
                }
                _ => { s.pop(); }
            }
        }
        let mut out = out.unwrap_or_else(|| V::one(0.0));
        if live.contains(&end) && out.0.is_some() { let why = out.1.clone(); out = out.with(V::one(0.0)); out.1 = why; }
        out
    }
    fn put(&mut self, i: usize, v: V) {
        let Some(old) = self.variables.get(i) else { return };
        let new = old.clone().with(v);
        if new.0 != old.0 { self.variables[i] = V(new.0, String::new()); self.changed = true; }
    }

    /// What a function gives, for all it can be called on; what it does becomes a fact.
    fn call(&mut self, name: &str, on: &V, a: &[V], who: &For) -> V {
        let n = |i: usize, or: f32| a.get(i).map_or(vec![or], V::all);
        let form = |i: usize| n(i, 0.0).into_iter().filter(|x| *x >= 1.0).map(|x| x as u16).collect::<Vec<_>>();
        let me = self.known[0];
        // First those that do not ask on whom.
        match name {
            "GetStage" | "GetStageDone" | "SetStage" | "SetObjectiveDisplayed" | "SetObjectiveCompleted" | "GetObjectiveDisplayed" | "GetObjectiveCompleted" => {
                let mut got = V::one(0.0);
                for q in form(0) {
                    let Some(quest) = self.quest(q) else { continue };
                    if name == "GetStage" {
                        for i in quest.first_stage..quest.first_stage + quest.stages { if self.has(F::Stage, i, 0) { got = got.with(V::one(f32::from(self.stages[i as usize].number))); } }
                        continue;
                    }
                    for x in n(1, 0.0) {
                        let (stage, goal) = (self.stage(&quest, x as i32), self.goal(&quest, x as i32));
                        match (name, stage, goal) {
                            ("SetStage", Some(s), _) => { self.add(F::Stage, s, 0); got = got.with(V::one(1.0)); }
                            ("GetStageDone", Some(s), _) if self.has(F::Stage, s, 0) => got = got.with(V::one(1.0)),
                            ("SetObjectiveDisplayed", _, Some(g)) if n(2, 1.0).iter().any(|x| *x != 0.0) || a[2].0.is_none() => { self.add(F::Shown, g, 0); self.add(F::Runs, q, 0); }
                            ("SetObjectiveCompleted", _, Some(g)) if n(2, 1.0).iter().any(|x| *x != 0.0) || a[2].0.is_none() => self.add(F::Done, g, 0),
                            ("GetObjectiveDisplayed", _, Some(g)) if self.has(F::Shown, g, 0) => got = got.with(V::one(1.0)),
                            ("GetObjectiveCompleted", _, Some(g)) if self.has(F::Done, g, 0) => got = got.with(V::one(1.0)),
                            _ => {}
                        }
                    }
                    if a[1].0.is_none() { self.vague.insert(format!("{name} with a number that is not known")); if name.starts_with("Get") { return V::any(); } }
                }
                return if a[0].0.is_none() { V::any() } else { got };
            }
            "StartQuest" => { for q in form(0) { self.add(F::Runs, q, 0); } return V::one(1.0); }
            "CompleteQuest" | "FailQuest" => { for q in form(0) { self.add(F::Ended, q, u16::from(name == "FailQuest")); } return V::one(1.0); }
            "CompleteAllObjectives" => { for q in form(0) { if let Some(q) = self.quest(q) { for g in q.first_goal..q.first_goal + q.goals { self.add(F::Done, g, 0); } } } return V::one(1.0); }
            "GetQuestRunning" => return V::bits(true, form(0).iter().any(|q| self.has(F::Runs, *q, 0))),
            "GetQuestCompleted" => return V::bits(true, form(0).iter().any(|q| self.has(F::Ended, *q, 0) || self.has(F::Ended, *q, 1))),
            "GetQuestFailed" => return V::bits(true, form(0).iter().any(|q| self.has(F::Ended, *q, 1))),
            "GetSelf" => return who.me.clone(),
            "GetActionRef" => return who.other.clone(),
            "IsActionRef" => return if who.other.0.is_none() { V::bits(true, true) } else { V::bits(true, form(0).iter().any(|f| who.other.all().contains(&f32::from(*f)))) },
            "AddPerk" => { for f in form(0) { self.add(F::Perk, f, 0); } return V::one(1.0); }
            "HasPerk" => return V::bits(true, form(0).iter().any(|f| self.has(F::Perk, *f, 0))),
            "AddNote" => { for f in form(0) { self.add(F::Note, f, 0); } return V::one(1.0); }
            "GetHasNote" => return V::bits(true, form(0).iter().any(|f| self.has(F::Note, *f, 0))),
            "AddTopic" => { for f in form(0) { self.add(F::Offered, 0, f); } return V::one(1.0); }
            "ShowMessage" => { for f in form(0) { self.add(F::Page, f, 0); } return V::one(1.0); }
            "ApplyImageSpaceModifier" => { for f in form(0) { self.add(F::Fades, f, 0); } return V::one(1.0); }
            "RemoveImageSpaceModifier" => { for f in form(0) { self.add(F::Unfades, f, 0); } return V::one(1.0); }
            "IsImageSpaceActive" => return V::bits(true, form(0).iter().any(|f| self.has(F::Fades, *f, 0))),
            "EnablePlayerControls" | "DisablePlayerControls" => {
                for i in 0..7usize {
                    let on = if name.starts_with('E') { a.get(i).is_none_or(V::yes) } else { a.get(i).map_or(i < 3, V::yes) };
                    if on { self.add(if name.starts_with('E') { F::Gives } else { F::Takes }, i as u16, 0); }
                }
                return V::one(1.0);
            }
            "MenuMode" | "GetPlayerControlsDisabled" | "IsHardcore" | "IsPlayerTagSkill" => return V::bits(true, true),
            // Always nothing: run.cpp has no case for them, or one that says so.
            _ if ONE.iter().any(|f| f.trim_end_matches('(') == name) => return V::one(if name == "GetWeaponHealthPerc" { 100.0 } else { 0.0 }),
            _ => {}
        }
        let does = matches!(name, "Enable" | "Disable" | "MarkForDelete" | "MoveTo" | "Activate" | "Lock" | "Unlock" | "AddItem" | "AddItemHealthPercent" | "Say" | "SayTo" | "StartConversation" | "AddScriptPackage" | "AddToFaction" | "SetFactionRank" | "RemoveFromFaction" | "ShowBarterMenu" | "KillActor" | "RemoveAllItems" | "RemoveMe" | "RemoveItem");
        if on.0.is_none() {
            if does { self.vague.insert(format!("{name} on somebody who is not known")); }
            return V::any();
        }
        let mut got: Option<V> = None;
        for f in on.all().into_iter().map(|x| if x >= 1.0 && (x as usize) < self.forms.len() { x as u16 } else { 0 }).collect::<Vec<_>>() {
            let (thing, person, base) = (self.thing(f), self.person(f), self.base(f));
            let ok = thing.is_some();
            let v = match name {
                "Enable" => { if ok { self.add(F::On, f, 0); } V::one(1.0) }
                "Disable" | "MarkForDelete" => { if ok { self.add(F::Off, f, 0); } V::one(1.0) }
                "GetDisabled" => { let s = self.shown(f); V::bits(!ok || s.1, ok && s.0) }
                "MoveTo" => {
                    for to in form(0) { for p in self.at(to) { if ok { self.add(F::At, f, p); if f == me { self.go(p); } } } }
                    V::one(1.0)
                }
                "Activate" => { if ok { self.add(F::Used, f, 0); } V::one(1.0) }
                "Unlock" => { if ok { self.add(F::Opened, f, 0); if let Some(p) = thing { if p.flags & 256 != 0 { self.add(F::Opened, p.link, 0); } } } V::one(1.0) }
                "AddItem" | "AddItemHealthPercent" => { for i in form(0) { for i in self.listed(i) { if ok { self.add(F::Got, i, 0); } } } V::one(1.0) }
                "GetItemCount" | "GetEquipped" if f == me => { let has = form(0).iter().any(|i| self.listed(*i).iter().any(|i| self.has(F::Got, *i, 0))); if !has { V::one(0.0) } else if name == "GetEquipped" { V::bits(true, true) } else { V::any() } }
                "AddScriptPackage" => { for p in form(0) { if ok { self.add(F::Orders, f, p); } } V::one(1.0) }
                "GetIsCurrentPackage" => { let own = person.map_or(vec![], |p| self.run_of(p.first_package, p.packages as usize)); V::bits(true, form(0).iter().any(|p| own.contains(p) || self.has(F::Orders, f, *p))) }
                "Say" => { for t in form(0) { if ok { self.add(F::Says, f, t); } } V::one(1.0) }
                "SayTo" => { for t in form(1) { if ok { self.add(F::Says, f, t); } } V::one(1.0) }
                "StartConversation" => {
                    for to in form(0) {
                        let mut t = form(1);
                        if t.is_empty() { t.push(self.known[2]); }
                        for t in t { let who = if f == me { to } else { f }; if ok { self.add(if f == me || to == me { F::Offered } else { F::Says }, who, t); } }
                    }
                    V::one(1.0)
                }
                "AddToFaction" | "SetFactionRank" => { for x in form(0) { self.add(F::Joined, f, x); } V::one(1.0) }
                "RemoveFromFaction" => { for x in form(0) { self.add(F::Left, f, x); } V::one(1.0) }
                "GetInFaction" | "GetFactionRank" => {
                    let own = person.map_or(vec![], |p| self.run_of(p.first_faction, p.factions as usize));
                    let (mut no, mut yes) = (false, false);
                    for x in form(0) { let i = own.contains(&x); yes |= i || self.has(F::Joined, f, x); no |= !i || self.has(F::Left, f, x); }
                    if name == "GetInFaction" { V::bits(no, yes) } else if yes { V::any() } else { V::one(-1.0) }
                }
                "GetIsID" => { let y = form(0).iter().any(|x| self.same(base, *x)); V::bits(!y, y) }
                "GetIsReference" => { let y = form(0).contains(&f); V::bits(!y, y) }
                "GetIsRace" if f != me => { let y = person.is_some_and(|p| form(0).contains(&p.race)); V::bits(!y, y) }
                "GetIsSex" if f != me => { let y = person.is_some_and(|p| n(0, 0.0).contains(&f32::from(p.flags & 1))); V::bits(!y, y) }
                "GetIsVoiceType" => { let y = person.is_some_and(|p| form(0).iter().any(|x| self.listed(*x).contains(&p.voice))); V::bits(!y, y) }
                "IsInList" => { let y = form(0).iter().any(|l| self.is(*l, Kind::List) && self.listed(*l).iter().any(|x| *x == f || self.same(*x, base))); V::bits(!y, y) }
                "GetInCell" => V::bits(true, form(0).iter().any(|p| if f == me { self.reached(*p) } else { self.at(f).contains(p) })),
                "GetInWorldspace" => V::bits(true, form(0).iter().any(|w| if f == me { self.has(F::Reach, *w, 0) } else { self.at(f).iter().any(|p| self.is(*p, Kind::Place) && self.places[self.index(*p)].world == *w) })),
                "GetInSameCell" | "IsInInterior" | "GetLocked" | "GetDestroyed" | "GetTalkedToPC" | "IsTalking" | "GetUnconscious" | "IsInCombat" | "GetIsAlerted" | "GetPlayerTeammate" | "GetDetected" | "GetLineOfSight" | "IsSneaking" => V::bits(true, ok),
                "GetDead" => V::bits(true, person.is_some()),
                "GetLinkedRef" => V::one(f32::from(thing.filter(|p| p.flags & 256 == 0).map_or(0, |p| p.link))),
                "GetParentRef" => V::one(f32::from(thing.map_or(0, |p| p.parent))),
                "KillActor" => { if ok { self.add(F::Dead, f, 0); } V::one(1.0) }
                _ => V::any(),
            };
            got = Some(match got { Some(g) => g.with(v), None => v });
        }
        got.unwrap_or_else(|| V::one(0.0))
    }

    fn holds(&mut self, c: Code, me: u16, other: u16) -> V { self.holds_with(c, me, Some(other)) }
    fn holds_with(&mut self, c: Code, me: u16, other: Option<u16>) -> V {
        let v = self.exec(c, &For { me: V::one(f32::from(me)), other: other.map_or_else(V::any, |o| V::one(f32::from(o))), own: NO_INSTANCE });
        if v.yes() { V::one(1.0) } else { V(v.0.clone(), v.words()) }
    }
    fn runs(&mut self, c: Code, me: u16, other: Option<u16>, own: u16) {
        self.exec(c, &For { me: V::one(f32::from(me)), other: other.map_or_else(V::any, |o| V::one(f32::from(o))), own });
    }

    /// Whether the engine tells this owner of such an event at all (A13).
    fn told(&self, owner: u16, b: &Block) -> bool {
        use story::Event::*;
        let of = |all: &[E]| all.iter().any(|e| *e as u16 == b.event);
        const MENUS: [u16; 10] = [0, 1001, 1009, 1036, 1048, 1051, 1053, 1074, 1077, 1084];
        if b.event == MenuMode as u16 { return MENUS.contains(&b.filter); }
        match (self.kind(owner), self.thing(owner).map(|p| p.kind)) {
            (1, _) => of(&[GameMode]),
            (5, _) => of(&[GameMode, OnAdd, OnEquip, OnUnequip, OnDrop, OnHit]),
            (_, Some(k)) => of(&[GameMode, OnActivate, OnLoad, SayToDone]) || k >= 4 && self.thing(owner).is_some_and(|p| p.size > 0.0 && p.model != NO_BODY) && of(&[OnHit, OnHitWith]) || k == 5 && of(&[OnAdd]) || k != 1 && of(&[OnPackageDone, OnReset]) || k == 3 && of(&[OnTrigger, OnTriggerEnter, OnTriggerLeave]) || matches!(k, 1 | 6) && of(&[OnOpen, OnClose])
                || k == 1 && of(&[OnDeath, OnHit, OnHitWith, OnCombatEnd, OnStartCombat, OnPackageStart, OnPackageDone, OnPackageChange]),
            _ => false,
        }
    }

    /// Everything that can follow now from what is already known to be possible.
    fn pass(&mut self) {
        let me = self.known[0];
        // A new game begins with this one (play.cpp, play_begin).
        if let Some(q) = self.quest(self.known[11]) { self.add(F::Runs, q.form, 0); if q.stages > 0 && self.stages[q.first_stage as usize].number == 0 { self.add(F::Stage, q.first_stage, 0); } }
        for q in self.quests.clone() {
            if q.flags & 1 != 0 { self.add(F::Runs, q.form, 0); }
            for i in q.first_stage..q.first_stage + q.stages {
                let first = (q.first_stage..=i).rev().find(|k| self.stages[*k as usize].flags & 4 == 0).unwrap();
                if !self.has(F::Stage, first, 0) { continue; }
                self.add(F::Runs, q.form, 0);
                let s = self.stages[i as usize];
                if !self.holds(s.condition, me, me).yes() { continue; }
                self.runs(s.result, 0, Some(0), q.instance);
                if s.flags & 3 != 0 { self.add(F::Ended, q.form, s.flags >> 1 & 1); }
            }
        }
        for (i, n) in self.instances.clone().into_iter().enumerate() {
            let s = self.scripts[n.script as usize];
            for k in s.first_block..s.first_block + s.blocks {
                let b = self.blocks[k as usize];
                if !self.told(n.owner, &b) { continue; }
                let e = b.event;
                let thing = self.thing(n.owner);
                let can = match thing {
                    None if self.is(n.owner, Kind::Quest) => self.has(F::Runs, n.owner, 0),
                    None => self.has(F::Got, n.owner, 0),
                    Some(p) if e == E::OnActivate as u16 => self.has(F::Used, n.owner, 0) || self.there(n.owner) && (p.size > 0.0 || p.kind == 1),
                    // A point on somebody's way: who may come there is not asked.
                    Some(p) if p.kind != 1 && e == E::OnPackageDone as u16 => self.at(n.owner).iter().any(|p| self.reached(*p)),
                    Some(_) if (E::OnPackageStart as u16..=E::OnPackageChange as u16).contains(&e) => self.there(n.owner) && (b.filter == 0 || self.has(F::Orders, n.owner, b.filter) || self.person(n.owner).is_some_and(|p| self.run_of(p.first_package, p.packages as usize).contains(&b.filter))),
                    Some(_) if e == E::SayToDone as u16 => self.facts.iter().any(|f| f.0 == F::Says && f.1 == n.owner && (b.filter == 0 || f.2 == b.filter)),
                    Some(_) if e == E::GameMode as u16 || e == E::MenuMode as u16 => self.at(n.owner).iter().any(|p| self.reached(*p)),
                    Some(_) => self.there(n.owner),
                };
                if !can { continue; }
                self.add(F::Block, i as u16, k);
                let other = if e == E::OnActivate as u16 && !self.has(F::Used, n.owner, 0) || thing.is_none() { Some(me) } else { None };
                if thing.is_some_and(|p| p.kind != 1) && e == E::OnPackageDone as u16 {
                    self.exec(b.code, &For { me: V::any(), other: V::any(), own: i as u16 });
                    continue;
                }
                self.runs(b.code, if thing.is_some() { n.owner } else { 0 }, if self.is(n.owner, Kind::Quest) { Some(0) } else { other }, i as u16);
            }
        }
        for p in self.placed.clone() {
            if !self.there(p.form) { continue; }
            if p.kind == 1 && p.form != me {
                self.add(F::Offered, p.form, self.known[2]);
                for t in [8, 9, 10] { self.add(F::Says, p.form, self.known[t]); }
                if let Some(q) = self.person(p.form) {
                    self.get(q.first_item, q.items as usize);
                    let orders: Vec<u16> = self.facts.iter().filter(|f| f.0 == F::Orders && f.1 == p.form).map(|f| f.2).collect();
                    for k in self.run_of(q.first_package, q.packages as usize).into_iter().chain(orders) {
                        if !self.is(k, Kind::Package) { continue; }
                        let k = self.packages[self.index(k)];
                        if !self.holds(k.condition, p.form, 0).yes() { continue; }
                        for c in [k.begin, k.end, k.change] { self.runs(c, p.form, Some(0), NO_INSTANCE); }
                        if k.topic != 0 { self.add(F::Says, p.form, k.topic); self.add(F::Offered, p.form, k.topic); }
                    }
                }
                if let Some(c) = self.thing(p.other) { if self.is(c.base, Kind::Thing) { let t = self.things[self.index(c.base)]; self.get(t.first_item, t.items as usize); } }
                continue;
            }
            if p.size <= 0.0 || !self.openable(&p) { continue; }
            match p.kind {
                4 => self.go(p.other),
                5 => self.add(F::Got, p.base, 0),
                6 if self.is(p.base, Kind::Thing) => { let t = self.things[self.index(p.base)]; self.get(t.first_item, t.items as usize); }
                7 if p.other != 0 => self.add(F::Page, p.other, p.form),
                _ => {}
            }
        }
        for m in 0..self.messages.len() {
            let m = self.messages[m];
            let owners: Vec<u16> = self.facts.iter().filter(|f| f.0 == F::Page && f.1 == m.form).map(|f| f.2).collect();
            for (o, b) in owners.iter().flat_map(|o| (m.first_button..m.first_button + u16::from(m.buttons)).map(move |b| (*o, b))) {
                let b = self.buttons[b as usize];
                if !self.holds(b.condition, o, me).yes() { continue; }
                self.runs(b.does, o, Some(me), NO_INSTANCE);
                if b.then != 0 { self.add(F::Page, b.then, o); }
            }
        }
        for r in self.recipes.clone() {
            let takes = self.run_of(r.first, 2 * r.takes as usize);
            if takes.chunks(2).all(|p| self.has(F::Got, p[0], 0)) && self.holds(r.condition, me, me).yes() { self.get(r.first + 2 * u16::from(r.takes), r.gives as usize); }
        }
        for p in self.perks.clone() { if p.flags & 1 != 0 { self.add(F::Perk, p.form, 0); } }
        // Talk: who can be offered what, and what they can say to it.
        let people: Vec<u16> = self.placed.iter().filter(|p| p.kind != 5 && p.form != me).map(|p| p.form).filter(|f| self.there(*f)).collect();
        let (mut all, mut own): (Vec<u16>, HashMap<u16, Vec<u16>>) = (self.topics.iter().filter(|t| t.kind & 128 != 0).map(|t| t.form).chain([self.known[3]]).collect(), HashMap::new());
        for f in &self.facts { if matches!(f.0, F::Offered | F::Says) { if f.1 == 0 { all.push(f.2) } else { own.entry(f.1).or_default().push(f.2) } } }
        for p in people {
            let mut topics: BTreeSet<u16> = own.get(&p).into_iter().flatten().copied().collect();
            if self.person(p).is_some() && topics.contains(&self.known[2]) { topics.extend(&all); }
            for t in topics {
                if !self.is(t, Kind::Topic) { continue; }
                let t = self.topics[self.index(t)];
                let to = if self.has(F::Says, p, t.form) { None } else { Some(me) };
                for l in self.order[t.first_line as usize..(t.first_line + t.lines) as usize].to_vec() { self.say(p, l, to); }
            }
        }
    }
    fn can_say(&mut self, p: u16, l: u16, to: Option<u16>) -> V {
        let l = self.lines[l as usize];
        let no = |why: String| V(Some([0].into()), why);
        if l.speaker != 0 && !self.same(l.speaker, self.base(p)) { return no("GetIsID as speaker".into()); }
        let Some(q) = self.quest(l.quest) else { return no("no quest".into()) };
        if !self.has(F::Runs, l.quest, 0) { return no(format!("quest {} never runs", self.id(l.quest))); }
        if l.speaker == 0 && l.flags & 1024 == 0 && self.person(p).is_some_and(|x| x.voice != 0 && self.forms[x.voice as usize].flags & 1 != 0) { return no("GetIsVoiceType as voice".into()); }
        let v = self.holds_with(q.condition, p, to);
        if v.yes() { self.holds_with(l.condition, p, to) } else { v }
    }
    fn say(&mut self, p: u16, l: u16, to: Option<u16>) {
        if !self.can_say(p, l, to).yes() { return; }
        let new = !self.has(F::Said, p, l);
        self.add(F::Said, p, l);
        let of = self.lines[l as usize];
        for c in [of.begin, of.end] { self.runs(c, p, Some(self.known[0]), NO_INSTANCE); }
        if !new { return; }
        let p = if of.kind == 1 { 0 } else { p }; // between two people the other goes on, whoever that is
        let (choices, learned, follows) = (of.choices as usize, of.learned as usize, of.follows as usize);
        let links = self.run_of(of.first_link, choices + learned + follows);
        for t in &links[..choices] { self.add(F::Offered, p, *t); }
        for t in &links[choices..choices + learned] { self.add(F::Offered, 0, *t); }
        for n in &links[choices + learned..] { if self.is(*n, Kind::Line) { let t = self.lines[self.index(*n)].topic; self.add(F::Offered, p, t); } }
        let t = self.topics[self.index(of.topic)];
        for t in self.run_of(t.first_linked, t.linked as usize) { self.add(F::Offered, p, t); }
    }

    fn alarm(&mut self, law: &'static str, what: String, why: String) { self.said.push((law, what, why)); }
    fn note(&mut self, law: &'static str, what: String, why: String) { println!("{law} note: {what}: {why}"); }
    /// Whether two places are one, or squares of one land.
    fn together(&self, a: u16, b: u16) -> bool { let w = |f: u16| if self.is(f, Kind::Place) { self.places[self.index(f)].world } else { 0 }; a == b || w(a) != 0 && w(a) == w(b) }
    fn text(&self, i: usize) -> String {
        let (at, letters): (Vec<u32>, Vec<u8>) = (table(self.f, 0), table(self.f, 1));
        letters[at[i] as usize..].iter().take_while(|c| **c != 0).map(|c| char::from(*c)).collect()
    }
    /// A variable by whose it is, which no change of the file moves.
    fn whose(&self, i: usize) -> String {
        let n = self.instances.iter().rev().find(|n| n.first_variable as usize <= i && i < n.first_variable as usize + self.scripts[n.script as usize].variables as usize);
        n.map_or_else(|| "of a result".into(), |n| format!("{} of {}", i - n.first_variable as usize + 1, self.id(n.owner)))
    }

    /// Every piece of code, and where it belongs.
    fn pieces(&self) -> Vec<(String, Code)> {
        let mut all = vec![];
        for s in &self.stages { let q = self.id(self.quests[s.quest as usize].form); all.push((format!("stage {q} {}", s.number), s.result)); all.push((format!("condition of stage {q} {}", s.number), s.condition)); }
        for n in &self.instances { let s = self.scripts[n.script as usize]; for b in &self.blocks[s.first_block as usize..(s.first_block + s.blocks) as usize] { all.push((format!("script of {} {}, event {}", self.kind(n.owner), self.id(n.owner), b.event), b.code)); } }
        for l in &self.lines { all.push((format!("line {}", self.id(l.form)), l.begin)); all.push((format!("line {}", self.id(l.form)), l.end)); all.push((format!("condition of line {}", self.id(l.form)), l.condition)); }
        for k in &self.packages { for c in [k.begin, k.end, k.change] { all.push((format!("package {}", self.id(k.form)), c)); } }
        for (i, b) in self.buttons.iter().enumerate() { all.push((format!("button {i}"), b.does)); }
        all.retain(|p| p.1 != 0);
        all
    }
    /// The calls of a piece with a form and a number written into it: name, form, number.
    fn named(&self, c: Code) -> Vec<(&'static str, u16, i32)> {
        let r = self.piece(c);
        let number = |w: u32| match w & 255 { 1 => Some(self.numbers[(w >> 8) as usize]), 2 => Some((w as i32 >> 8) as f32), _ => None };
        r.clone().filter(|i| self.code[*i] & 255 == 31).filter_map(|i| {
            let n = (self.code[i] >> 24 & 15) as usize;
            let a: Vec<Option<f32>> = (i.saturating_sub(n).max(r.start)..i).map(|k| number(self.code[k])).collect();
            (a.len() == n && n >= 1).then_some(())?;
            Some((function_name((self.code[i] >> 8) as u16)?, a[0]? as u16, a.get(1).copied().flatten().unwrap_or(0.0) as i32))
        }).collect()
    }

    fn laws(&mut self) {
        let me = self.known[0];
        let name = |s: &Self, p: &Placed| format!("{} of {} kind {}", s.id(p.form), s.id(p.base), p.kind);
        let hung: HashSet<u16> = self.pieces().iter().flat_map(|c| self.piece(c.1).filter(|i| self.code[*i] & 255 == 2).map(|i| (self.code[i] >> 8) as u16).collect::<Vec<_>>()).chain(self.placed.iter().map(|p| p.parent)).collect();
        let room = |s: &Self, f: u16| s.is(f, Kind::Place) && s.places[s.index(f)].room != NO_ROOM;
        for p in self.placed.clone() {
            // Two locks, one after the other: N1. A key that nobody has, while there is another way: N2.
            if p.kind == 4 && p.other != 0 && p.flags & 256 == 0 && p.flags & 8 != 0 && room(self, p.place) && room(self, p.other) {
                let far = |q: &&Placed| (0..3).map(|k| (q.at[k] - p.half[k]).powi(2)).sum::<f32>();
                let back = self.placed.iter().filter(|q| q.kind == 4 && q.other != 0 && self.together(q.place, p.other) && self.together(q.other, p.place)).min_by(|a, b| far(a).total_cmp(&far(b)));
                if back.is_some_and(|q| q.flags & 8 != 0) { let w = name(self, &p); self.note("N1", w, "a lock on each side".into()); }
            }
            if ![0, 25, 50, 75, 100, 255].contains(&p.lock) { let w = name(self, &p); self.alarm("A3", w, format!("lock {}", p.lock)); }
            let here = self.at(p.form).iter().any(|x| self.reached(*x));
            if p.flags & 8 != 0 && here && !self.openable(&p) { let w = name(self, &p); self.alarm("A4", w, format!("key {}", self.id(p.key))); }
            else if p.flags & 8 != 0 && here && p.key != 0 && !self.has(F::Got, p.key, 0) { let w = name(self, &p); self.note("N2", w, format!("nobody has the key {}", self.id(p.key))); }
            if here && !self.shown(p.form).1 && (p.parent != 0 || hung.contains(&p.form)) {
                let mut top = p.form;
                while let Some(t) = self.thing(top).filter(|t| t.parent != 0) { top = t.parent; }
                let w = name(self, &p);
                self.alarm("A14", w, format!("nothing switches {} {}", self.id(top), if self.thing(top).unwrap().flags & 1 != 0 { "on" } else { "off" }));
            }
        }
        for p in self.places.clone() { if p.room != NO_ROOM && !self.reached(p.form) { let w = self.id(p.form); self.alarm("A5", w, "no way in".into()); } }
        let (pieces, mut set, mut missing) = (self.pieces(), HashMap::<(bool, u16), Vec<String>>::new(), vec![]);
        for (at, c) in &pieces {
            for (f, q, n) in self.named(*c) {
                let (stage, goal) = (matches!(f, "SetStage" | "GetStageDone"), f.contains("Objective") && f != "CompleteAllObjectives");
                let Some(quest) = self.quest(q).filter(|_| stage || goal) else { continue };
                match if stage { self.stage(&quest, n) } else { self.goal(&quest, n) } {
                    Some(i) => if f.starts_with("Set") { set.entry((stage, i)).or_default().push(at.clone()); },
                    None => missing.push((at.clone(), format!("{f} {} {n}", self.id(q)))),
                }
            }
        }
        for (at, why) in missing { self.alarm("A7", at, why); }
        for q in self.quests.clone() {
            let id = self.id(q.form);
            for i in q.first_stage..q.first_stage + q.stages {
                let s = self.stages[i as usize];
                if self.has(F::Stage, i, 0) || s.flags & 4 != 0 || s.result == 0 && s.log == 0 && s.flags & 3 == 0 { continue; }
                if let Some(w) = set.get(&(true, i)) { self.alarm("A8", format!("stage {id} {}", s.number), format!("set only by {}", w.join(", "))); }
            }
            let ends = self.has(F::Ended, q.form, 0) || self.has(F::Ended, q.form, 1);
            for g in q.first_goal..q.first_goal + q.goals {
                if self.has(F::Shown, g, 0) && !self.has(F::Done, g, 0) && !ends { let n = self.goals[g as usize].number; self.alarm("A9", format!("goal {id} {n}"), "never done".into()); }
                let of = self.goals[g as usize];
                for t in self.targets[of.first_target as usize..(of.first_target + of.targets) as usize].to_vec() {
                    if t.placed != 0 && self.has(F::Shown, g, 0) && !self.there(t.placed) { let why = if self.shown(t.placed).1 { "in no place that one reaches" } else { "never switched on" }; self.alarm("A6", format!("goal {id} {} points to {}", of.number, self.id(t.placed)), why.into()); }
                }
            }
            if q.goals > 0 && self.has(F::Runs, q.form, 0) && !ends { self.alarm("A10", format!("quest {id}"), "neither completed nor failed".into()); }
        }
        // Lines: why not, by whoever comes nearest to saying it.
        self.words = true;
        let people: Vec<u16> = self.placed.iter().filter(|p| p.form != me && p.kind != 5 && p.kind != 4).map(|p| p.form).collect();
        let said: HashSet<u16> = self.facts.iter().filter(|f| f.0 == F::Said).map(|f| f.2).collect();
        for l in (0..self.lines.len() as u16).filter(|l| !said.contains(l)) {
            let of = self.lines[l as usize];
            if self.topics[self.index(of.topic)].kind & 127 > 1 { continue; }
            let mut why = "nobody it could be is in the file".to_string();
            for p in &people {
                let v = self.can_say(*p, l, Some(me));
                let w = if v.yes() { if self.there(*p) { "its topic is never offered".into() } else { format!("{} is never there", self.id(*p)) } } else { v.1 };
                if !["GetIsID", "GetIsVoice", "GetInFaction", "GetIsReference", "GetIsSex", "GetIsRace", "IsInList", "GetInCell", "GetInWorld"].iter().any(|k| w.starts_with(k)) { why = w; if v.0.is_some() && self.there(*p) { break; } }
            }
            self.alarm("A11", format!("line {} of topic {} of quest {}", self.id(of.form), self.id(of.topic), self.id(of.quest)), why);
        }
        for (i, n) in self.instances.clone().into_iter().enumerate() {
            let s = self.scripts[n.script as usize];
            for k in s.first_block..s.first_block + s.blocks {
                let b = self.blocks[k as usize];
                let who = format!("{} of kind {}/{}", self.id(n.owner), self.kind(n.owner), self.thing(n.owner).map_or(0, |p| p.kind));
                if self.is(n.owner, Kind::Item) && (!self.has(F::Got, n.owner, 0) || b.event != 1 && b.filter != 0 && b.filter != me) { continue; }
                if !self.told(n.owner, &b) { self.alarm("A13", who, format!("event {} {} is not told to such", b.event, if b.event == 1 { b.filter.to_string() } else { self.id(b.filter) })); }
                else if !self.has(F::Block, i as u16, k) && (self.thing(n.owner).is_none() || self.there(n.owner)) { self.alarm("A13", who, format!("event {} of {} cannot happen", b.event, self.id(b.filter))); }
            }
        }
        self.pass(); // once more, with words
        let mut done = BTreeSet::new();
        for (at, c) in pieces { for i in self.piece(c) { if let Some((false, why)) = self.ifs.get(&(i as u32)).cloned() { if ONE.iter().any(|f| why.contains(f)) && done.insert(i) { self.alarm("A15", format!("{at} at {i}"), why); } } } }
        for i in 0..7 { if self.has(F::Takes, i, 0) && !self.has(F::Gives, i, 0) { self.alarm("A16", format!("control {i}"), "never given back".into()); } }
        for f in self.fades.clone() { if f.lasts != 0 && self.has(F::Fades, f.form, 0) && !self.has(F::Unfades, f.form, 0) { let w = self.id(f.form); self.alarm("A16", format!("fade {w}"), "never taken off".into()); } }
    }
}

/// `ask <file.story> [judged.txt]`: tells what is new, and ends with 1 if there is any. A new cause can be judged by copying its line.
fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let f = std::fs::read(args.first().ok_or("ask <file.story> [judged.txt]")?)?;
    storycheck::check(&f)?;
    let variables = u32::from_le_bytes(f[12..16].try_into()?) as usize;
    let globals: Vec<f32> = table(&f, 6);
    let mut a = Ask {
        numbers: table(&f, 2), code: table(&f, 3), forms: table(&f, 4), links: table(&f, 5), scripts: table(&f, 7), blocks: table(&f, 8), instances: table(&f, 9), quests: table(&f, 10),
        stages: table(&f, 11), goals: table(&f, 12), targets: table(&f, 13), topics: table(&f, 14), lines: table(&f, 15), persons: table(&f, 18), items: table(&f, 19), things: table(&f, 20),
        places: table(&f, 21), placed: table(&f, 22), packages: table(&f, 23), messages: table(&f, 24), buttons: table(&f, 25), perks: table(&f, 26), fades: table(&f, 28), lists: table(&f, 30),
        recipes: table(&f, 40), known: table(&f, 34), order: table(&f, 35), facts: HashSet::new(), variables: vec![V::one(0.0); variables], globals: globals.into_iter().map(V::one).collect(),
        ifs: BTreeMap::new(), words: false, changed: true, vague: BTreeSet::new(), said: vec![], f: &f,
    };
    for i in [4, 5, 6] { if a.known[i] != 0 { let k = a.index(a.known[i]); a.globals[k] = V::any(); } } // the clock
    let start = [a.thing(a.known[0]).map_or(0, |p| p.place), a.known[12]];
    start.into_iter().for_each(|p| a.go(p));
    let mut rounds = 0;
    while std::mem::take(&mut a.changed) { a.pass(); rounds += 1; }
    a.laws();
    println!("{rounds} rounds, {} things can happen; not followed: {:?}", a.facts.len(), a.vague);
    // Judged: law | how many at most | cause | why it is so.
    let judged = args.get(1).map_or(Ok(String::new()), std::fs::read_to_string)?;
    let judged: Vec<Vec<&str>> = judged.lines().filter(|l| !l.starts_with('#')).map(|l| l.split(" | ").collect()).collect();
    let mut by: BTreeMap<(&str, &str), Vec<&str>> = BTreeMap::new();
    for (law, what, why) in &a.said { by.entry((law, why)).or_default().push(what); }
    let mut new = 0;
    for ((law, why), what) in &by {
        if judged.iter().any(|j| j.len() == 4 && j[0] == *law && j[2] == *why && j[1].parse().is_ok_and(|n: usize| what.len() <= n)) { continue; }
        new += 1;
        println!("{law} | {} | {why} | ?\n    {}", what.len(), what.join("; "));
    }
    let gone = judged.iter().filter(|j| j.len() == 4 && !by.contains_key(&(j[0], j[2]))).count();
    println!("{} alarms, {} causes: {new} new; {gone} of the judged are gone", a.said.len(), by.len());
    std::process::exit(i32::from(new > 0))
}
