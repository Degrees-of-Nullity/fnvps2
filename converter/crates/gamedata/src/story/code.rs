//! Compiles the game's scripts and conditions to the engine's language.

use fnv_game::cond::{Cmp, Condition, Operand, RunOn};
use fnv_game::data::GameData;
use fnv_script::ir::{Arg, Call, Expr, Stmt, Token, VarLetter, VarRef, VarSlot};
use fnv_script::unit::{RefSlot, ScriptUnit};
use fnv_script::vm::{ArgValue, Value};
use fnv_sim::FormStore;
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use story::{Code, Op, Piece, Story};

/// The pages at the town's edge make the character anew. The original's script takes everything away before it, and what is given back afterwards is a new
/// player of level 1 with the old experience. As in NVForever (`revision.rs`) nothing is taken: each page opens with what there is, and the attributes with as
/// many points as they add up to, under a number of their own; the script asks for the skills itself.
const REVISION: &str = "SCPT 0x001164A4";
const REVISED: [&str; 5] = ["SetLevel", "ResetXP", "RewardXP", "RemovePerk", "SetActorValue"];

/// Functions that would do nothing here that anybody could notice: they turn on things of the PC or of the picture alone.
const IGNORED: [&str; 14] = [
    "AddAchievement", "AgeRace", "AutoDisplayObjectives", "ClearScreenSplatter", "ResetPipboyManager", "SetScreenSplatterFade",
    "TriggerScreenSplatter", "IsPS3", "IsXBox", "PreloadWeather", "SetNoAvoidance", "SetInCharGen",
    "PipBoyRadioOff", "SetPCSleepHours",
];

/// Functions after which something placed is no longer as it was at the start: on, off, or elsewhere.
const CHANGES: [&str; 9] = ["Enable", "Disable", "MarkForDelete", "MoveTo", "SetPos", "SetAngle", "SetScale", "SetOpenState", "SetDestroyed"];

/// Functions that a quest goes on with.
const LEADS: [&str; 5] = ["StartQuest", "SetStage", "SetObjectiveDisplayed", "SetObjectiveCompleted", "CompleteQuest"];

/// What the scripts do to what is placed, for those who make its models.
#[derive(Default)]
pub(super) struct Deeds {
    /// Who a piece of code runs for, as far as that is known: set before it is compiled.
    pub(super) own: Vec<u32>,
    pub(super) changed: BTreeSet<u32>,
    /// Who is moved to what.
    pub(super) moved: BTreeSet<(u32, u32)>,
    /// Who gets which package.
    pub(super) sent: BTreeSet<(u32, u32)>,
    /// Moves of somebody whom only a variable names.
    pub(super) unnamed: u32,
    /// Quests that they start or lead on.
    pub(super) led: BTreeSet<u32>,
    /// What gets other pictures than its model's, and their paths: the first is the one with number 1.
    pub(super) pictures: BTreeMap<u32, Vec<String>>,
}

impl Deeds {
    fn see(&mut self, name: &str, c: &Call, unit: &ScriptUnit) {
        let is = |n: &str| name.eq_ignore_ascii_case(n);
        if LEADS.iter().any(|n| is(n)) {
            if let Some(RefSlot::Form(q)) = c.args.first().and_then(|a| if let Arg::Ref(r) = a { unit.slot(*r) } else { None }) {
                self.led.insert(q);
            }
        }
        let changes = CHANGES.iter().any(|n| is(n));
        if !changes && !is("AddScriptPackage") {
            return;
        }
        let who = match c.on.map(|r| unit.slot(r)) {
            None => self.own.clone(),
            Some(Some(RefSlot::Form(f))) => vec![f],
            _ => {
                self.unnamed += u32::from(is("MoveTo"));
                return;
            }
        };
        if changes {
            self.changed.extend(&who);
        }
        let Some(Arg::Ref(r)) = c.args.first() else { return };
        let Some(RefSlot::Form(to)) = unit.slot(*r) else { return };
        let list = if is("MoveTo") { &mut self.moved } else if changes { return } else { &mut self.sent };
        list.extend(who.iter().map(|w| (*w, to)));
    }
}

pub(super) struct Compiler<'a> {
    pub(super) data: &'a GameData,
    pub(super) forms: &'a FormStore,
    /// First variable and number of variables of what has a script, by number.
    pub(super) variables: HashMap<u32, (u32, u16)>,
    /// Places of the globals, and which of them hold whole numbers only.
    pub(super) globals: HashMap<u32, i32>,
    pub(super) whole: HashSet<i32>,
    /// Functions that the engine does not have, and where they are called.
    pub(super) unknown: BTreeMap<String, Vec<String>>,
    /// What is being compiled, for that.
    pub(super) at: String,
    pub(super) ignored: BTreeMap<String, u32>,
    /// Statements that could not be read.
    pub(super) unread: u32,
    pub(super) deeds: Deeds,
}

impl Compiler<'_> {
    fn number(&mut self, s: &mut Story, x: f64, to: &mut Piece) {
        if x == x.trunc() && x.abs() < 8_000_000.0 {
            to.push(Op::Int, x as i32);
        } else {
            let i = s.number(x as f32);
            to.push(Op::Number, i);
        }
    }
    fn form(&mut self, s: &mut Story, id: u32, to: &mut Piece) {
        to.push(Op::Int, i32::from(s.form(id)));
    }
    fn reference(&mut self, s: &mut Story, r: fnv_script::ir::RefIndex, unit: &ScriptUnit, to: &mut Piece) {
        match unit.slot(r) {
            Some(RefSlot::Form(f)) => self.form(s, f, to),
            Some(RefSlot::Local(i)) => to.push(Op::GetOwn, i as i32 - 1),
            _ => to.push(Op::Int, 0),
        }
    }
    /// Reads a variable, or with `set` takes the value for it from the stack; what goes below the value has been put there by
    /// [`Compiler::owner`].
    fn variable(&mut self, v: &VarRef, set: bool, unit: &ScriptUnit, to: &mut Piece) {
        let pick = |get, put| if set { put } else { get };
        match (v.var, v.on) {
            (VarSlot::Global { global }, _) => {
                let at = match unit.slot(global) {
                    Some(RefSlot::Form(f)) => self.globals.get(&f).copied(),
                    _ => None,
                };
                match at {
                    Some(i) => to.push(pick(Op::GetGlobal, Op::SetGlobal), i),
                    None => self.lost(set, to),
                }
            }
            (VarSlot::Local { index, .. }, None) => to.push(pick(Op::GetOwn, Op::SetOwn), i32::from(index) - 1),
            (VarSlot::Local { index, .. }, Some(on)) => match unit.slot(on) {
                Some(RefSlot::Form(f)) => match self.variables.get(&f) {
                    Some(&(first, n)) if index >= 1 && index <= n => to.push(pick(Op::Get, Op::Set), first as i32 + i32::from(index) - 1),
                    _ => self.lost(set, to),
                },
                _ => to.push(pick(Op::GetOf, Op::SetOf), i32::from(index) - 1),
            },
        }
    }
    fn lost(&mut self, set: bool, to: &mut Piece) {
        self.unknown.entry("a variable of something outside".into()).or_default().push(self.at.clone());
        if set { to.push(Op::Pop, 0) } else { to.push(Op::Int, 0) }
    }
    /// For a variable of whoever another variable holds: that one goes on the stack first.
    fn owner(&mut self, v: &VarRef, unit: &ScriptUnit, to: &mut Piece) {
        if let (VarSlot::Local { .. }, Some(on)) = (v.var, v.on) {
            if let Some(RefSlot::Local(i)) = unit.slot(on) {
                to.push(Op::GetOwn, i as i32 - 1);
            }
        }
    }

    fn argument(&mut self, s: &mut Story, a: &Arg, unit: &ScriptUnit, to: &mut Piece) -> usize {
        match a {
            Arg::Int(i) | Arg::Int32(i) => self.number(s, f64::from(*i), to),
            Arg::Float(x) => self.number(s, *x, to),
            Arg::Ref(r) => self.reference(s, *r, unit, to),
            Arg::Var(v) => {
                self.owner(v, unit, to);
                self.variable(v, false, unit, to);
            }
            Arg::Enum(e) => to.push(Op::Int, i32::from(*e)),
            Arg::Axis(c) => to.push(Op::Int, axis(*c)),
            Arg::FormatVars(all) => return all.iter().map(|a| self.argument(s, a, unit, to)).sum(),
            Arg::String(_) | Arg::Raw(_) => to.push(Op::Int, 0),
        }
        1
    }

    fn finish_call(&mut self, s: &mut Story, name: &str, mut given: usize, on: bool, to: &mut Piece) {
        let ignored = IGNORED.iter().any(|i| i.eq_ignore_ascii_case(name));
        let f = story::function(name).or_else(|| {
            if ignored {
                *self.ignored.entry(name.to_string()).or_default() += 1;
            } else {
                self.unknown.entry(name.to_string()).or_default().push(self.at.clone());
            }
            story::function(if ignored { "Ignored" } else { "Unknown" })
        });
        let f = f.expect("both are in the list");
        if f.number == 0 {
            // Which one it is, for those who look for what is missing.
            for _ in 0..given {
                to.push(Op::Pop, 0);
            }
            to.push(Op::Int, i32::from(s.text(name)));
            given = 1;
        }
        let mut n = given;
        while n > f.most as usize {
            to.push(Op::Pop, 0);
            n -= 1;
        }
        while n < f.least as usize {
            to.push(Op::Int, 0);
            n += 1;
        }
        to.push_call(f, n, on);
    }

    fn call(&mut self, s: &mut Story, c: &Call, unit: &ScriptUnit, to: &mut Piece) {
        let name = self.data.table.get(c.opcode).map_or_else(|| format!("0x{:04X}", c.opcode), |f| f.name.clone());
        if name.eq_ignore_ascii_case("IsWin32") {
            return to.push(Op::Int, 1);
        }
        if let ("GetGameSetting", Some(Arg::String(setting))) = (name.as_str(), c.args.first()) {
            let own = fnv_game::functions::misc::EXE_SETTINGS.iter().find(|(n, _)| n.eq_ignore_ascii_case(setting)).map(|s| s.1);
            if let Some(x) = self.forms.setting_f32(setting).or(own) {
                return self.number(s, f64::from(x), to);
            }
        }
        self.deeds.see(&name, c, unit);
        // Reference, name of the shape, path of the picture. What has only one shape with a picture is all that the opening does this to, so the shape is not kept.
        if let ("SwapTexture", [Arg::Ref(r), Arg::String(_), Arg::String(path)]) = (name.as_str(), &c.args[..]) {
            if let Some(RefSlot::Form(f)) = unit.slot(*r) {
                let all = self.deeds.pictures.entry(f).or_default();
                let path = format!("textures\\{}.dds", path.to_lowercase());
                let i = all.iter().position(|p| *p == path).unwrap_or_else(|| { all.push(path); all.len() - 1 });
                self.reference(s, *r, unit, to);
                to.push(Op::Int, i as i32 + 1);
                return self.finish_call(s, &name, 1, true, to);
            }
        }
        if unit.owner.label() == REVISION && REVISED.iter().any(|n| n.eq_ignore_ascii_case(&name)) {
            return to.push(Op::Int, 0);
        }
        if unit.owner.label() == REVISION && name.eq_ignore_ascii_case("SetSPECIALPoints") {
            to.push(Op::Int, 0);
            return self.finish_call(s, "AddSPECIALPoints", 1, false, to);
        }
        if let Some(on) = c.on {
            self.reference(s, on, unit, to);
        }
        // How long a message stays is in the message.
        let args = if name.eq_ignore_ascii_case("ShowMessage") { &c.args[..c.args.len().min(2)] } else { &c.args[..] };
        let n = args.iter().map(|a| self.argument(s, a, unit, to)).sum();
        self.finish_call(s, &name, n, c.on.is_some(), to);
    }

    fn expression(&mut self, s: &mut Story, e: &Expr, unit: &ScriptUnit, to: &mut Piece) {
        for t in &e.0 {
            match t {
                Token::Num { value, .. } => self.number(s, *value, to),
                Token::Var { var } => {
                    self.owner(var, unit, to);
                    self.variable(var, false, unit, to);
                }
                Token::Ref { r } => self.reference(s, *r, unit, to),
                Token::Call { call } => self.call(s, call, unit, to),
                Token::Op { op } => to.push(operation(*op), 0),
                Token::X { .. } | Token::Raw { .. } => {
                    self.unread += 1;
                    to.push(Op::Int, 0);
                }
            }
        }
    }

    fn body(&mut self, s: &mut Story, body: &[Stmt], unit: &ScriptUnit, to: &mut Piece, ends: &mut Vec<story::Open>) {
        for stmt in body {
            match stmt {
                Stmt::Set { target, expr } => {
                    self.owner(target, unit, to);
                    self.expression(s, expr, unit, to);
                    if matches!(target.var, VarSlot::Local { letter: VarLetter::Short, .. }) {
                        to.push(Op::Whole, 0);
                    }
                    self.variable(target, true, unit, to);
                }
                Stmt::If { arms, otherwise } => {
                    let mut outs = Vec::new();
                    for (i, arm) in arms.iter().enumerate() {
                        self.expression(s, &arm.cond, unit, to);
                        let next = to.jump(Op::JumpIfNot);
                        self.body(s, &arm.body, unit, to, ends);
                        if i + 1 < arms.len() || otherwise.as_ref().is_some_and(|o| !o.is_empty()) {
                            outs.push(to.jump(Op::Jump));
                        }
                        to.land(next);
                    }
                    if let Some(o) = otherwise {
                        self.body(s, o, unit, to, ends);
                    }
                    for o in outs {
                        to.land(o);
                    }
                }
                Stmt::Return => ends.push(to.jump(Op::Jump)),
                Stmt::Call { call } => {
                    self.call(s, call, unit, to);
                    to.push(Op::Pop, 0);
                }
                _ => self.unread += 1,
            }
        }
    }

    /// A body of statements as code of the file.
    pub(super) fn statements(&mut self, s: &mut Story, body: &[Stmt], unit: &ScriptUnit, alone: bool) -> Code {
        self.at = unit.owner.label();
        let mut p = Piece::new();
        let mut ends = Vec::new();
        self.body(s, body, unit, &mut p, &mut ends);
        for e in ends {
            p.land(e);
        }
        // What has no script around it has no place for variables of its own: they become some that everybody could use.
        let own = unit.variables.iter().map(|v| v.index).max().filter(|_| alone);
        if let Some(n) = own {
            let first = s.variables;
            s.variables += n;
            for w in &mut p.words {
                let to = match *w & 255 {
                    o if o == Op::GetOwn as u32 => Op::Get,
                    o if o == Op::SetOwn as u32 => Op::Set,
                    _ => continue,
                };
                *w = to as u32 | ((*w >> 8) + first) << 8;
            }
        }
        s.place(&p)
    }

    fn value(&mut self, s: &mut Story, v: &Value, to: &mut Piece) {
        match v {
            Value::Num(x) => self.number(s, *x, to),
            Value::Ref(f) => self.form(s, *f, to),
        }
    }

    fn condition(&mut self, s: &mut Story, c: &Condition, to: &mut Piece) {
        let name = self.data.table.get(c.opcode()).map_or_else(|| format!("0x{:04X}", c.opcode()), |f| f.name.clone());
        let id = |i: usize| match c.params.get(i) {
            Some(ArgValue::Value(Value::Ref(f))) => *f,
            _ => 0,
        };
        let whole = |i: usize| match c.params.get(i) {
            Some(ArgValue::Value(Value::Num(x))) => *x as i32,
            Some(ArgValue::Int32(x)) => *x,
            Some(ArgValue::Enum(x)) => i32::from(*x),
            _ => 0,
        };
        match name.as_str() {
            "GetQuestVariable" | "GetScriptVariable" => match self.variables.get(&id(0)) {
                Some(&(first, n)) if (1..=i32::from(n)).contains(&whole(1)) => to.push(Op::Get, first as i32 + whole(1) - 1),
                _ => self.lost(false, to),
            },
            "GetGlobalValue" => match self.globals.get(&id(0)) {
                Some(&i) => to.push(Op::GetGlobal, i),
                None => self.lost(false, to),
            },
            "IsWin32" => to.push(Op::Int, 1),
            _ => {
                let on = match c.run_on {
                    RunOn::Subject => false,
                    RunOn::Target => {
                        to.push(Op::Target, 0);
                        true
                    }
                    RunOn::Reference(f) => {
                        self.form(s, f.unwrap_or(0), to);
                        true
                    }
                    RunOn::CombatTarget => {
                        self.finish_call(s, "GetCombatTarget", 0, false, to);
                        true
                    }
                    RunOn::LinkedReference => {
                        self.finish_call(s, "GetLinkedRef", 0, false, to);
                        true
                    }
                    RunOn::Other(_) => {
                        to.push(Op::Int, 0);
                        true
                    }
                };
                for p in &c.params {
                    match p {
                        ArgValue::Value(v) => self.value(s, v, to),
                        ArgValue::Enum(e) => to.push(Op::Int, i32::from(*e)),
                        ArgValue::Int32(x) => self.number(s, f64::from(*x), to),
                        ArgValue::Axis(a) => to.push(Op::Int, axis(*a)),
                        ArgValue::Str(_) | ArgValue::Vars(_) => to.push(Op::Int, 0),
                    }
                }
                self.finish_call(s, &name, c.params.len(), on, to);
            }
        }
        match c.rhs {
            Operand::Value(x) => self.number(s, x, to),
            Operand::Global(g) => match g.and_then(|g| self.globals.get(&g).copied()) {
                Some(i) => to.push(Op::GetGlobal, i),
                None => to.push(Op::Int, 0),
            },
        }
        to.push(comparison(c.cmp), 0);
    }

    /// Conditions as code: all groups must hold, and of a group, whose members are joined by "or", one.
    pub(super) fn conditions(&mut self, s: &mut Story, all: &[Condition]) -> Code {
        let mut p = Piece::new();
        let mut ends = Vec::new();
        let groups = groups(all);
        for (i, group) in groups.iter().enumerate() {
            for (k, c) in group.iter().enumerate() {
                self.condition(s, c, &mut p);
                if k > 0 {
                    p.push(Op::Or, 0);
                }
            }
            if i + 1 < groups.len() {
                ends.push(p.jump(Op::JumpIfNot));
            }
        }
        for e in ends {
            p.land(e);
        }
        s.place(&p)
    }
}

/// "Or" binds more tightly than "and": a condition marked so goes together with the next one.
pub(super) fn groups(all: &[Condition]) -> Vec<&[Condition]> {
    let mut out = Vec::new();
    let mut first = 0;
    for (i, c) in all.iter().enumerate() {
        if !c.or || i + 1 == all.len() {
            out.push(&all[first..=i]);
            first = i + 1;
        }
    }
    out
}

fn axis(c: char) -> i32 {
    match c.to_ascii_uppercase() {
        'Y' => 1,
        'Z' => 2,
        _ => 0,
    }
}
fn comparison(c: Cmp) -> Op {
    match c {
        Cmp::Eq => Op::Eq,
        Cmp::Ne => Op::Ne,
        Cmp::Gt => Op::Gt,
        Cmp::Ge => Op::Ge,
        Cmp::Lt => Op::Lt,
        Cmp::Le => Op::Le,
    }
}
fn operation(o: fnv_script::ir::Op) -> Op {
    use fnv_script::ir::Op as O;
    match o {
        O::Eq => Op::Eq,
        O::Ne => Op::Ne,
        O::Lt => Op::Lt,
        O::Le => Op::Le,
        O::Gt => Op::Gt,
        O::Ge => Op::Ge,
        O::And => Op::And,
        O::Or => Op::Or,
        O::Add => Op::Add,
        O::Sub => Op::Sub,
        O::Mul => Op::Mul,
        O::Div => Op::Div,
        O::Mod => Op::Mod,
        O::Neg => Op::Neg,
    }
}
