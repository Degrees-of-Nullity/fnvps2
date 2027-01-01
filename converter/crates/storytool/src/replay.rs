//! The same steps on our engine as NVForever's runner took (its `runner.rs`), frame by frame, and what is seen after each.
//! Reports numbers and editor names, never the game's texts.

use gamedata::story::{Made, Scope};
use gamedata::Tales;
use serde_json::{json, Map, Value};
use std::collections::BTreeMap;
use std::error::Error;
use story::Form;
use storycheck::Play;

const FRAME: f32 = 1.0 / 60.0;
const BOX: i32 = 1001;

struct Replay<'a> {
    source: &'a Tales<'a>,
    made: &'a Made,
    p: Play,
    player: Form,
    /// Frames in which no menu stood in the way: NVForever's clock.
    time: u32,
    watch: u32,
}

/// Plays all steps; returns how many observations differ.
pub fn compare(source: &Tales, made: &Made, actions: &Value, trace: &Value) -> Result<usize, Box<dyn Error>> {
    let mut p = Play::new(&made.story.bytes())?;
    let k = &made.story.known;
    let player = k.player;
    p.enter(k.start_place);
    let mut r = Replay { source, made, p, player, time: 0, watch: 0 };
    r.given(actions)?;
    // What stages that were done before the start had already done to the world.
    for e in list(&trace["events"]).iter().filter(|e| e["frame"] == 0) {
        let on = match e["kind"].as_str() {
            Some("ref_enabled") => 1,
            Some("ref_disabled") => 0,
            _ => continue,
        };
        if let Some(f) = r.known(&e["reference"]) {
            r.p.show(f, on);
        }
    }
    let seen: BTreeMap<u64, &Value> = list(&trace["observations"]).iter().filter_map(|o| Some((o["step"].as_u64()?, o))).collect();
    let starts: Vec<u64> = list(&trace["steps"]).iter().filter_map(|s| s["frame"].as_u64()).collect();
    let mut frames = Vec::new();
    let (mut same, mut different) = (0, 0);
    for (i, a) in list(&actions["actions"]).iter().enumerate() {
        frames.push(r.p.frame());
        let op = a["op"].as_str().unwrap_or("");
        let got = r.step(op, a);
        let Some(want) = seen.get(&(i as u64)) else {
            if let Err(e) = got {
                println!("step {i} {op}: {e}");
            }
            continue;
        };
        let wrong = match got {
            Ok(got) => differences(op, want, &got),
            Err(e) => vec![e],
        };
        if wrong.is_empty() {
            same += 1;
        } else {
            different += 1;
            println!("step {i} {op} {}: {}", a["quest"].as_str().unwrap_or(""), wrong.join("; "));
        }
    }
    // How somebody's fame ends, whether or not a step asks for it.
    let mut fame = BTreeMap::new();
    for e in list(&trace["events"]).iter().filter(|e| e["kind"] == "reputation_changed") {
        if let (Some(f), Some(axis), Some(x)) = (r.known(&e["reputation"]), e["axis"].as_i64(), e["value"].as_f64()) {
            fame.insert((f, axis), x);
        }
    }
    for ((f, axis), want) in fame {
        let got = r.fame(f, axis as f32);
        if (got - want).abs() <= 0.05 {
            same += 1;
        } else {
            different += 1;
            println!("fame {} {axis}: {got}, not {want}", r.number_of(f));
        }
    }
    println!("{same} observations the same, {different} different; {} faults in {} frames, NVForever took {}", r.p.faults(), r.p.frame(), trace["final"]["frames"]);
    if let Some(i) = (0..frames.len()).find(|&i| starts.get(i).is_some_and(|&s| s.abs_diff(u64::from(frames[i])) > 2)) {
        println!("the first step to begin at another time: {i}, in frame {} instead of {}", frames[i], starts[i]);
    }
    different += r.ends_as(&trace["final"]);
    r.events(trace);
    Ok(different)
}

fn list(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}

/// Fields that are not as they were; seconds may differ by two frames.
fn differences(op: &str, want: &Value, got: &Map<String, Value>) -> Vec<String> {
    let mut out = Vec::new();
    for (k, w) in want.as_object().into_iter().flatten() {
        if matches!(k.as_str(), "label" | "step" | "cell" | "pos" | "destroyed") {
            continue;
        }
        let g = got.get(k).unwrap_or(&Value::Null);
        // NVForever's runner does not move the calendar: only its engine does. Ours has passed some seconds of the day.
        let near = match (k.as_str(), op) {
            ("seconds", _) => 2.5 / 60.0,
            ("value", "get_global") => 0.01,
            _ => 1e-4,
        };
        let same = match (w.as_f64(), g.as_f64()) {
            (Some(a), Some(b)) => (a - b).abs() <= near,
            _ => w == g,
        };
        if !same {
            out.push(format!("{k} is {g}, not {w}"));
        }
    }
    out
}

const NOBODY: storycheck::For = storycheck::For { me: 0, other: 0, instance: story::NO_INSTANCE };

impl Replay<'_> {
    fn form(&self, name: &str) -> Result<Form, String> {
        let id = self.source.resolve(name).ok_or_else(|| format!("nothing is called {name}"))?;
        self.made.story.known_form(id).ok_or_else(|| format!("{name} is not in the file"))
    }
    fn of(&self, a: &Value, key: &str) -> Result<Form, String> {
        self.form(a[key].as_str().ok_or_else(|| format!("no {key}"))?)
    }
    /// A number written as text, if it is in the file.
    fn known(&self, v: &Value) -> Option<Form> {
        self.made.story.known_form(u32::from_str_radix(v.as_str()?.strip_prefix("0x")?, 16).ok()?)
    }
    /// The quests of the scope as they stand at the end, asked for or not.
    fn ends_as(&mut self, end: &Value) -> usize {
        // Where the player walked, and what is left of a picture's time when a clock runs out.
        const OWN: [&str; 3] = ["var.PlayerPositionX", "var.PlayerPositionY", "var.fTimer"];
        let scope = Scope::opening().quests;
        let (mut same, mut out, mut wrong) = (0, 0, vec![]);
        for want in end["quests"].as_object().into_iter().flatten().map(|(_, q)| q) {
            let Some(name) = scope.iter().find(|n| want["edid"].as_str().is_some_and(|e| e.eq_ignore_ascii_case(n))) else { continue };
            let Ok(q) = self.form(name) else {
                wrong.push(format!("{name} is not in the file"));
                continue;
            };
            let mut fields = vec![("running".to_string(), want["running"].clone()), ("stage".into(), want["stage"].clone())];
            fields.extend(["completed", "failed"].map(|k| (k.to_string(), want[k].clone())));
            fields.extend(list(&want["stages_done"]).iter().map(|n| (format!("done.{n}"), json!(true))));
            for (n, o) in want["objectives"].as_object().into_iter().flatten() {
                fields.extend(["displayed", "completed"].map(|k| (format!("objective.{n}.{k}"), o[k].clone())));
            }
            fields.extend(want["vars"].as_object().into_iter().flatten().map(|(v, x)| (format!("var.{v}"), x.clone())));
            for (f, want) in fields.into_iter().filter(|f| !OWN.contains(&f.0.as_str())) {
                match self.field(q, &f) {
                    Ok(got) if got == want || got.as_f64().zip(want.as_f64()).is_some_and(|(a, b)| (a - b).abs() < 0.05) => same += 1,
                    Ok(got) => wrong.push(format!("{name} {f}: {got}, not {want}")),
                    Err(_) => out += 1,
                }
            }
        }
        println!("at the end {same} fields of quests are the same, {} differ, {out} nothing in the file asks for", wrong.len());
        wrong.iter().take(40).for_each(|w| println!("end {w}"));
        wrong.len()
    }
    /// Bad fame is axis 0, good fame 1.
    fn fame(&mut self, reputation: Form, axis: f32) -> f64 {
        f64::from(self.p.call("GetReputation", None, &[reputation as f32, axis], NOBODY).0)
    }
    fn number_of(&self, f: Form) -> String {
        format!("0x{:08X}", self.made.story.forms[f as usize].id)
    }
    fn variable(&self, owner: Form, name: &str) -> Result<u32, String> {
        let id = self.made.story.forms[owner as usize].id;
        self.made.variables.get(&(id, name.to_ascii_lowercase())).copied().ok_or_else(|| format!("no variable {name}"))
    }
    fn frames(&mut self, n: u64) {
        for _ in 0..n {
            self.time += u32::from(self.p.menu() == 0);
            self.p.tick(FRAME);
            self.p.orders();
        }
    }

    fn given(&mut self, actions: &Value) -> Result<(), String> {
        for g in list(&actions["given"]) {
            match g["kind"].as_str() {
                Some("quest") => {
                    let Ok(q) = self.of(g, "quest") else { continue }; // of an add-on that is not there
                    match g["running"].as_bool() {
                        Some(true) => self.p.start_quest(q),
                        Some(false) => self.p.stop_quest(q),
                        None => {}
                    }
                    for (name, x) in g["vars"].as_object().into_iter().flatten() {
                        let v = self.variable(q, name)?;
                        self.p.set_variable(v, x.as_f64().unwrap_or(0.0) as f32);
                    }
                    let current = g["stage"].as_i64().unwrap_or(0);
                    for n in list(&g["done"]).iter().filter_map(Value::as_i64) {
                        self.p.mark_stage(q, n as i32, current as i32);
                    }
                    if g["completed"] == true {
                        self.p.call("CompleteQuest", None, &[q as f32], NOBODY);
                    }
                }
                Some("actor_value") => {
                    // The numbers of the file, from 5 on and from 32 on.
                    const FIRST: [&str; 7] = ["Strength", "Perception", "Endurance", "Charisma", "Intelligence", "Agility", "Luck"];
                    const SKILLS: [&str; 14] = ["Barter", "BigGuns", "EnergyWeapons", "Explosives", "Lockpick", "Medicine", "MeleeWeapons", "Repair", "Science", "Guns", "Sneak", "Speech", "Survival", "Unarmed"];
                    let who = self.of(g, "of")?;
                    let at = |names: &[&str], first: i32| names.iter().position(|n| g["av"] == *n).map(|i| first + i as i32);
                    let v = at(&FIRST, 5).or(at(&SKILLS, 32)).ok_or("an unknown value")?;
                    self.p.set_value(who, v, g["value"].as_f64().unwrap_or(0.0) as f32);
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn field(&self, q: Form, f: &str) -> Result<Value, String> {
        let flags = self.p.quest_flags(q);
        Ok(match f {
            "running" => json!(flags & 1 != 0),
            "completed" => json!(flags & 6 != 0),
            "failed" => json!(flags & 4 != 0),
            "stage" => json!(self.p.stage(q)),
            _ => {
                if let Some(n) = f.strip_prefix("done.") {
                    json!(self.p.stage_done(q, n.parse().map_err(|_| "a bad field")?))
                } else if let Some(v) = f.strip_prefix("var.") {
                    json!(self.p.variable(self.variable(q, v)?))
                } else {
                    let (n, which) = f.strip_prefix("objective.").and_then(|r| r.split_once('.')).ok_or("a bad field")?;
                    let goal = self.p.goal(q, n.parse().map_err(|_| "a bad field")?);
                    json!(goal & if which == "displayed" { 1 } else { 2 } != 0)
                }
            }
        })
    }

    fn until(&mut self, most: u64, holds: impl Fn(&Self) -> Result<bool, String>) -> Result<bool, String> {
        for k in 0..=most {
            if holds(self)? {
                return Ok(true);
            }
            if k < most {
                self.frames(1);
            }
        }
        Ok(false)
    }
    fn waited(&mut self, a: &Value, out: &mut Map<String, Value>, holds: impl Fn(&Self) -> Result<bool, String>) -> Result<(), String> {
        self.until(a["max_frames"].as_u64().unwrap_or(0), &holds)?;
        self.frames(1);
        let found = holds(self)?;
        out.insert("found".into(), json!(found));
        if found && a["stopwatch"] == true {
            out.insert("seconds".into(), json!(f64::from(self.time - self.watch) / 60.0));
        }
        Ok(())
    }
    /// Until the player is asked, or the conversation is over.
    fn listened(&mut self, most: u64) -> Result<(), String> {
        let over = |r: &Self| Ok(r.p.talker() == 0 || r.p.speaking() != 1);
        if self.until(most, over)? { Ok(()) } else { Err(format!("still speaking after {most} frames")) }
    }

    fn step(&mut self, op: &str, a: &Value) -> Result<Map<String, Value>, String> {
        let mut out = Map::new();
        let mut after = 1;
        let most = a["max_frames"].as_u64().unwrap_or(3600);
        let done = (|| -> Result<(), String> {
            match op {
                "note" => after = 0,
                "close_menus" => {
                    after = 4;
                    while self.p.menu() != 0 {
                        self.p.close_menu();
                    }
                }
                "start_stopwatch" => {
                    self.watch = self.time;
                    after = 3;
                }
                "dismiss_message_boxes" => {
                    after = 0;
                    let mut closed = 0;
                    for _ in 0..a["max"].as_u64().unwrap_or(1) {
                        self.until(a["wait_frames"].as_u64().unwrap_or(0), |r| Ok(r.p.menu() == BOX))?;
                        closed += i32::from(self.p.menu() == BOX);
                        self.p.close_menu();
                        self.frames(3);
                    }
                    out.insert("closed".into(), json!(closed));
                }
                "get_quest" => {
                    after = 0;
                    let q = self.of(a, "quest")?;
                    for f in list(&a["fields"]).iter().filter_map(Value::as_str) {
                        out.insert(f.into(), self.field(q, f)?);
                        self.frames(1);
                    }
                }
                "wait_quest" => {
                    after = 0;
                    let q = self.of(a, "quest")?;
                    let f = a["field"].as_str().ok_or("no field")?;
                    let number = |v: &Value| v.as_f64().or(v.as_bool().map(|b| f64::from(u8::from(b))));
                    let want = number(&a["value"]);
                    self.waited(a, &mut out, |r| Ok(number(&r.field(q, f)?) == want))?;
                }
                "wait_menu" => {
                    after = 0;
                    let m = a["menu"].as_i64().unwrap_or(0) as i32;
                    self.waited(a, &mut out, |r| Ok(r.p.menu() == m))?;
                }
                "get_menus" => {
                    after = 0;
                    for m in list(&a["menus"]).iter().filter_map(Value::as_i64) {
                        out.insert(format!("menu.{m}"), json!(i64::from(self.p.menu()) == m));
                        self.frames(1);
                    }
                }
                "get_tag_skills" => {
                    after = 0;
                    const NAMES: [&str; 14] = [
                        "Barter", "BigGuns", "EnergyWeapons", "Explosives", "Lockpick", "Medicine", "MeleeWeapons", "Repair", "Science", "Guns", "Sneak", "Speech",
                        "Survival", "Unarmed",
                    ];
                    for n in list(&a["skills"]).iter().filter_map(Value::as_str) {
                        let skill = 32 + NAMES.iter().position(|x| *x == n).ok_or("an unknown skill")? as i32;
                        out.insert(format!("tag.{n}"), json!((0..4).any(|i| self.p.tag(i) == skill)));
                        self.frames(1);
                    }
                }
                "trigger_enter" => {
                    let what = self.of(a, "trigger")?;
                    let who = if a["actor"].is_null() { self.player } else { self.of(a, "actor")? };
                    self.p.touch(what, who, i32::from(a["event"] == "inside"));
                }
                "player_activate" => {
                    let what = self.of(a, "target")?;
                    self.p.activate(what, self.player);
                }
                "set_objective" => {
                    after = 11;
                    let (q, n) = (self.of(a, "quest")?, a["index"].as_i64().unwrap_or(0) as i32);
                    for (key, bit) in [("displayed", 1), ("completed", 2)] {
                        if let Some(on) = a[key].as_bool() {
                            self.p.set_goal(q, n, bit, i32::from(on));
                        }
                    }
                }
                "set_ref_var" => {
                    after = 11;
                    let v = self.variable(self.of(a, "ref")?, a["var"].as_str().unwrap_or(""))?;
                    self.p.set_variable(v, a["value"].as_f64().unwrap_or(0.0) as f32);
                }
                "wait_talk" => {
                    if a["start"] == true {
                        if !self.until(most, |r| Ok(r.p.talker() != 0))? {
                            return Err(format!("no conversation started in {most} frames"));
                        }
                        out.insert("actor".into(), json!(self.number_of(self.p.talker())));
                    }
                    self.listened(most)?;
                    out.insert("state".into(), json!(if self.p.talker() != 0 { "choosing" } else { "ended" }));
                    out.insert("choices".into(), json!(self.p.answers().len()));
                }
                "end_talk" => {
                    if self.p.talker() != 0 {
                        self.p.end_talk();
                    }
                }
                // To where somebody or something stands in the files: nobody walks here.
                "move_player" => {
                    let to = self.of(a, "to")?;
                    let at = self.made.story.placed[self.made.story.forms[to as usize].index as usize].at;
                    self.p.enter(self.p.place_of(to));
                    self.p.is_at(self.player, at[0], at[1], at[2]);
                }
                // `who.Function form ...`: no numbers yet.
                "call" => {
                    let line = a["line"].as_str().unwrap_or("");
                    let (who, rest) = line.split_once('.').ok_or("a call on nobody")?;
                    let mut words = rest.split_whitespace();
                    let name = words.next().ok_or("a call of nothing")?;
                    let on = self.form(who)?;
                    let form = |w: &str| self.form(w).or_else(|e| self.known(&json!(format!("0x{w}"))).ok_or(e));
                    let arguments = words.map(|w| form(w).map(|f| f as f32)).collect::<Result<Vec<_>, _>>()?;
                    let run = storycheck::For { me: on, other: 0, instance: story::NO_INSTANCE };
                    after = 10;
                    self.p.call(name, Some(on), &arguments, run);
                }
                "choose" => {
                    self.listened(most)?;
                    let t = self.of(a, "topic")?;
                    let all = self.p.answers();
                    let i = all.iter().position(|x| x.0 == t).ok_or_else(|| format!("{} is not among the {} offered", a["topic"], all.len()))?;
                    out.insert("info".into(), json!(self.number_of(all[i].1)));
                    self.p.choose(i as i32);
                }
                "talk" => {
                    let who = self.of(a, "actor")?;
                    if !self.p.talk_to(who, 0) {
                        return Err("nothing to say".into());
                    }
                    out.insert("info".into(), json!(self.number_of(self.p.line())));
                }
                "press_button" => {
                    self.p.press(a["button"].as_i64().unwrap_or(0) as i32);
                    self.frames(1);
                    self.p.close_menu();
                }
                "advance_seconds" => after = (a["seconds"].as_f64().unwrap_or(0.0) * 60.0).round() as u64,
                "get_global" => {
                    let i = self.made.story.forms[self.of(a, "name")? as usize].index;
                    out.insert("value".into(), json!(self.p.global(u32::from(i))));
                }
                "say_info" => {
                    let (line, who) = (self.of(a, "info")?, self.of(a, "speaker")?);
                    self.p.say_at_once(who, line);
                }
                "say_first" => {
                    let who = self.of(a, "speaker")?;
                    for name in list(&a["infos"]).iter().filter_map(Value::as_str) {
                        let line = self.form(name)?;
                        let condition = self.made.story.lines[self.made.story.forms[line as usize].index as usize].condition;
                        if self.p.condition(condition, who, self.player) {
                            self.p.say_at_once(who, line);
                            out.insert("said".into(), json!(self.number_of(line)));
                            return Ok(());
                        }
                    }
                    return Err("none of the lines can be said".into());
                }
                "package" => {
                    let which = match a["event"].as_str() {
                        Some("start") => story::Event::OnPackageStart,
                        Some("change") => story::Event::OnPackageChange,
                        _ => story::Event::OnPackageDone,
                    };
                    let (who, what) = (self.of(a, "actor")?, self.of(a, "package")?);
                    self.p.package(who, what, which as i32);
                }
                "kill" => {
                    after = 61;
                    let who = self.of(a, "actor")?;
                    let by = if a["killer"].is_null() { 0 } else { self.of(a, "killer")? };
                    self.p.kill(who, by);
                }
                "get_reputation" => {
                    let f = self.of(a, "rep")?;
                    for (name, axis) in [("infamy", 0.0), ("fame", 1.0)] {
                        if list(&a["fields"]).iter().any(|x| x == name) {
                            out.insert(name.into(), json!(self.fame(f, axis)));
                        }
                    }
                }
                "get_ref" => {
                    let f = self.of(a, "of")?;
                    out.insert("disabled".into(), json!(!self.p.visible(f)));
                    out.insert("dead".into(), json!(self.p.flags(f) & 4 != 0));
                }
                "get_item_count" => out = Map::from_iter([("count".to_string(), json!(self.p.count(self.of(a, "of")?, self.of(a, "item")?)))]),
                "add_item" | "remove_item" => {
                    after = 11;
                    let (whose, sign) = if a["op"] == "add_item" { ("to", 1) } else { ("from", -1) };
                    let (who, what) = (self.of(a, whose)?, self.of(a, "item")?);
                    self.p.give(who, what, sign * a["count"].as_i64().unwrap_or(1) as i32);
                }
                _ => return Err("a step that the comparison does not know".into()),
            }
            Ok(())
        })();
        self.frames(after);
        done.map(|()| out)
    }

    /// Compares the order of what happened, kind by kind: only what is in the file.
    fn events(&self, trace: &Value) {
        let mut nobody = BTreeMap::new();
        for s in self.p.steps().iter().filter(|s| s.what == "nobody") {
            *nobody.entry(story::function_name(s.a as u16)).or_insert(0) += 1;
        }
        println!("called on nobody: {nobody:?}");
        // Our name, NVForever's, and its fields for our two numbers.
        const KINDS: [(&str, &str, &str); 13] = [
            ("ref_enabled", "reference", ""),
            ("ref_disabled", "reference", ""),
            ("stage_set", "quest", "stage"),
            ("stage_ignored", "quest", "stage"),
            ("quest_completed", "quest", ""),
            ("quest_stopped", "quest", ""),
            ("line_started", "speaker", "info"),
            ("line_ended", "speaker", "info"),
            ("no_line", "speaker", "topic"),
            ("message_shown", "message", ""),
            ("choice_made", "actor", "info"),
            ("package_chosen", "actor", "package"),
            ("item_added", "to", "item"),
        ];
        let name = |f: i32| self.source.name(self.made.story.forms.get(f as usize).map_or(0, |f| f.id));
        for (kind, first, second) in KINDS {
            let ours: Vec<(u32, i32, i32)> = self.p.steps().iter().filter(|s| s.what == kind && s.frame != 0).map(|s| (s.frame, s.a, if second.is_empty() { 0 } else { s.b })).collect();
            let theirs: Vec<(u32, i32, i32)> = list(&trace["events"])
                .iter()
                .filter(|e| e["kind"] == kind && e["frame"] != 0)
                .filter_map(|e| {
                    let b = match second {
                        "" => 0,
                        "stage" => e[second].as_i64()? as i32,
                        _ => i32::from(self.known(&e[second])?),
                    };
                    Some((e["frame"].as_u64()? as u32, i32::from(self.known(&e[first])?), b))
                })
                .collect();
            // How many pieces come at once from a list by level is chance: only what comes.
            let (mut ours, mut theirs) = (ours, theirs);
            if kind == "item_added" {
                ours.dedup_by_key(|x| (x.1, x.2));
                theirs.dedup_by_key(|x| (x.1, x.2));
            }
            // It also tells when a package that is done is chosen once more.
            if kind == "package_chosen" {
                for all in [&mut ours, &mut theirs] {
                    let mut last = BTreeMap::new();
                    all.retain(|x| last.insert(x.1, x.2) != Some(x.2));
                }
            }
            let equal = ours.iter().zip(&theirs).take_while(|(a, b)| (a.1, a.2) == (b.1, b.2)).count();
            let all = equal == ours.len() && equal == theirs.len();
            println!("{kind}: {} of ours, {} of NVForever's, {}", ours.len(), theirs.len(), if all { "in the same order".to_string() } else { format!("the first {equal} the same") });
            if !all {
                let show = |v: &[(u32, i32, i32)]| {
                    v.iter().skip(equal).take(4).map(|x| format!("{} {} {} in {}", name(x.1), if second == "stage" { x.2.to_string() } else { name(x.2) }, "", x.0)).collect::<Vec<_>>().join(" | ")
                };
                println!("    ours: {}\n    NVForever's: {}", show(&ours), show(&theirs));
            }
        }
    }
}
