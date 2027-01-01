//! Programs made by chance, run by our engine and by NVForever's interpreter (law 22.5 of docs/invariants.md): variables of all kinds, sums,
//! comparisons, conditions in conditions, jumps, and calls that need no world. Both begin with the same variables and must end with the same.
//!
//! Our numbers are single, theirs double, and ours end at 32 bits. What comes of that is no fault, but it is not waved through either: `model` runs
//! each program a third and a fourth time, with their numbers and with ours. The first must come to what NVForever came to, the second to what
//! our engine came to, always; and where nothing on the way was rounded or cut, the two engines to the same.
//!
//! PROGRAMS=100000 in the environment: so many (`tools/check.py full`).

use fnv_game::functions::Ctx;
use fnv_game::{Game, GameConfig, GameData};
use fnv_script::ir::{Arg as TArg, Arm, Call, Expr, Op as TOp, RefIndex, Stmt, Token, VarLetter, VarRef, VarSlot};
use fnv_script::table::FunctionTable;
use fnv_script::vm::{to_int_storage, ArgValue, Host, RunOpts, Value, Vm};
use fnv_sim::forms::FormStore;
use fnv_sim::world::{SimConfig, World};
use fnv_sim::{FormId, RefTable};
use proptest::prelude::*;
use proptest::test_runner::{Config, RngAlgorithm, TestCaseError, TestError, TestRng, TestRunner};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::path::Path;
use story::{Event, Op, Piece, Placed, Story, NO_BODY, NO_INSTANCE};
use storycheck::Play;

// Of whom a program speaks: whose script it is, who set it off, somebody without a script, nobody. The first three are their places in the table.
const NOBODY: u8 = 0;
const ME: u8 = 1;
const OTHER: u8 = 2;
const PLAIN: u8 = 3;
/// Variables of `ME` and of `OTHER`: the first half holds whole numbers.
const EACH: usize = 6;
const WHOLE: usize = 3;
const GLOBALS: usize = 3;
const ALL: usize = 2 * EACH + GLOBALS;

#[derive(Clone, Copy, Debug, PartialEq)]
enum V { Own(u8), At(u8, u8), Of(u8, u8), Global(u8) }
impl V {
    /// Where it lies among all; none: whoever it is of has none.
    fn place(self) -> Option<usize> {
        match self {
            V::Own(i) => Some(i.into()),
            V::At(who, i) | V::Of(who, i) => (who == ME || who == OTHER).then(|| usize::from(who - ME) * EACH + usize::from(i)),
            V::Global(i) => Some(2 * EACH + usize::from(i)),
        }
    }
    fn whole(self) -> bool {
        matches!(self, V::Own(i) | V::At(_, i) | V::Of(_, i) if usize::from(i) < WHOLE)
    }
}
/// What a function of theirs can be given.
#[derive(Clone, Copy, Debug)]
enum A { Num(f64), Who(u8), Var(V) }
#[derive(Clone, Copy, Debug)]
enum F { Abs(A), GetSelf, GetActionRef, IsActionRef(A), GetIsReference(Option<u8>, A) }
#[derive(Clone, Debug)]
enum X { Num(f64), Who(u8), Me, Other, Var(V), Neg(Box<X>), Not(Box<X>), Two(TOp, Box<X>, Box<X>), Call(F) }
#[derive(Clone, Debug)]
enum S { Set(V, X), If(Vec<(X, Vec<S>)>, Option<Vec<S>>), Return, Call(F) }
#[derive(Clone, Debug)]
struct Program { begins: Vec<f32>, body: Vec<S> }

// --- made by chance ---

fn number() -> impl Strategy<Value = f64> {
    let borders = prop::sample::select(vec![
        0.0, -0.0, 1.0, -1.0, 2.0, 0.5, -0.5, 7.5, -7.5, 0.1, 100.0, 8_388_607.0, 8_388_608.0, 16_777_216.0, 16_777_217.0, -16_777_217.0, 2_147_483_520.0,
        2_147_483_647.0, 2_147_483_648.0, -2_147_483_648.0, 3e9, 1e30, -1e30, 1e-30,
    ]);
    prop_oneof![12 => (-20..20i32).prop_map(f64::from), 4 => (-400..400i32).prop_map(|x| f64::from(x) / 8.0), 2 => borders, 1 => any::<i32>().prop_map(f64::from)]
}
fn variable() -> impl Strategy<Value = V> {
    let i = 0..EACH as u8;
    prop_oneof![
        6 => i.clone().prop_map(V::Own),
        2 => (ME..=OTHER, i.clone()).prop_map(|(w, i)| V::At(w, i)),
        20 => (ME..=OTHER, i.clone()).prop_map(|(w, i)| V::Of(w, i)),
        1 => (prop::sample::select(vec![NOBODY, PLAIN]), i).prop_map(|(w, i)| V::Of(w, i)),
        2 => (0..GLOBALS as u8).prop_map(V::Global),
    ]
}
fn argument() -> impl Strategy<Value = A> {
    prop_oneof![number().prop_map(A::Num), (NOBODY..=PLAIN).prop_map(A::Who), variable().prop_map(A::Var)]
}
fn function() -> impl Strategy<Value = F> {
    prop_oneof![
        3 => argument().prop_map(F::Abs),
        1 => Just(F::GetSelf),
        1 => Just(F::GetActionRef),
        1 => (NOBODY..=PLAIN).prop_map(|w| F::IsActionRef(A::Who(w))),
        1 => (prop::option::of(NOBODY..=PLAIN), NOBODY..=PLAIN).prop_map(|(on, w)| F::GetIsReference(on, A::Who(w))),
    ]
}
fn expression() -> impl Strategy<Value = X> {
    use TOp::*;
    let leaf = prop_oneof![5 => number().prop_map(X::Num), 6 => variable().prop_map(X::Var), 1 => (NOBODY..=PLAIN).prop_map(X::Who), 1 => Just(X::Me), 1 => Just(X::Other), 2 => function().prop_map(X::Call)];
    leaf.prop_recursive(3, 8, 2, |x| {
        let two = prop::sample::select(vec![Add, Sub, Mul, Div, Mod, Mod, Eq, Ne, Lt, Le, Gt, Ge, And, Or]);
        prop_oneof![
            1 => x.clone().prop_map(|x| X::Neg(x.into())),
            1 => x.clone().prop_map(|x| X::Not(x.into())),
            8 => (two, x.clone(), x).prop_map(|(o, a, b)| X::Two(o, a.into(), b.into())),
        ]
    })
}
fn statements() -> impl Strategy<Value = Vec<S>> {
    let leaf = prop_oneof![12 => (variable(), expression()).prop_map(|(v, x)| S::Set(v, x)), 1 => Just(S::Return), 1 => function().prop_map(S::Call)];
    let one = leaf.prop_recursive(3, 12, 3, |s| {
        let body = prop::collection::vec(s, 0..3);
        (prop::collection::vec((expression(), body.clone()), 1..3), prop::option::of(body)).prop_map(|(arms, other)| S::If(arms, other))
    });
    prop::collection::vec(one, 1..7)
}
fn program() -> impl Strategy<Value = Program> {
    (prop::collection::vec(number(), ALL), statements()).prop_map(|(b, body)| {
        let begins = b.iter().enumerate().map(|(i, x)| if i < 2 * EACH && i % EACH < WHOLE { narrow_whole(*x) as f32 } else { *x as f32 }).collect();
        Program { begins, body }
    })
}

// --- in our code ---

fn ours_number(s: &mut Story, x: f64, p: &mut Piece) {
    let small = x.fract() == 0.0 && x.abs() < 8_388_608.0 && x.to_bits() != (-0.0f64).to_bits();
    let (op, a) = if small { (Op::Int, x as i32) } else { (Op::Number, s.number(x as f32)) };
    p.push(op, a);
}
fn ours_get(v: V, p: &mut Piece) {
    match v {
        V::Own(i) => p.push(Op::GetOwn, i.into()),
        V::At(..) => p.push(Op::Get, v.place().unwrap() as i32),
        V::Of(w, i) => { p.push(Op::Int, w.into()); p.push(Op::GetOf, i.into()); }
        V::Global(i) => p.push(Op::GetGlobal, i.into()),
    }
}
fn ours_argument(s: &mut Story, a: A, p: &mut Piece) {
    match a {
        A::Num(x) => ours_number(s, x, p),
        A::Who(w) => p.push(Op::Int, w.into()),
        A::Var(v) => ours_get(v, p),
    }
}
fn ours_call(s: &mut Story, f: F, p: &mut Piece) {
    if let F::GetIsReference(Some(on), _) = f { p.push(Op::Int, on.into()) }
    let given = argument_of(f);
    if let Some(a) = given { ours_argument(s, a, p) }
    p.push_call(story::function(name_of(f)).unwrap(), usize::from(given.is_some()), matches!(f, F::GetIsReference(Some(_), _)));
}
fn ours_expression(s: &mut Story, x: &X, p: &mut Piece) {
    match x {
        X::Num(x) => ours_number(s, *x, p),
        X::Who(w) => p.push(Op::Int, (*w).into()),
        X::Me => p.push(Op::Own, 0),
        X::Other => p.push(Op::Target, 0),
        X::Var(v) => ours_get(*v, p),
        X::Neg(x) => { ours_expression(s, x, p); p.push(Op::Neg, 0); }
        X::Not(x) => { ours_expression(s, x, p); p.push(Op::Not, 0); }
        X::Two(o, a, b) => {
            ours_expression(s, a, p);
            ours_expression(s, b, p);
            use TOp::*;
            p.push(match o { Add => Op::Add, Sub => Op::Sub, Mul => Op::Mul, Div => Op::Div, Mod => Op::Mod, Eq => Op::Eq, Ne => Op::Ne, Lt => Op::Lt, Le => Op::Le, Gt => Op::Gt, Ge => Op::Ge, And => Op::And, Or => Op::Or, Neg => unreachable!() }, 0);
        }
        X::Call(f) => ours_call(s, *f, p),
    }
}
fn ours_statements(s: &mut Story, all: &[S], p: &mut Piece, ends: &mut Vec<story::Open>) {
    for one in all {
        match one {
            S::Set(v, x) => {
                if let V::Of(w, _) = v { p.push(Op::Int, (*w).into()) }
                ours_expression(s, x, p);
                if v.whole() { p.push(Op::Whole, 0) }
                match v {
                    V::Own(i) => p.push(Op::SetOwn, (*i).into()),
                    V::At(..) => p.push(Op::Set, v.place().unwrap() as i32),
                    V::Of(_, i) => p.push(Op::SetOf, (*i).into()),
                    V::Global(i) => p.push(Op::SetGlobal, (*i).into()),
                }
            }
            S::If(arms, other) => {
                let mut over = vec![];
                for (x, body) in arms {
                    ours_expression(s, x, p);
                    let next = p.jump(Op::JumpIfNot);
                    ours_statements(s, body, p, ends);
                    over.push(p.jump(Op::Jump));
                    p.land(next);
                }
                ours_statements(s, other.as_deref().unwrap_or_default(), p, ends);
                for o in over { p.land(o) }
            }
            S::Return => ends.push(p.jump(Op::Jump)),
            S::Call(f) => { ours_call(s, *f, p); p.push(Op::Pop, 0); }
        }
    }
}
/// The file with the program as the script of `ME`, and its code.
fn ours_file(program: &Program) -> (Vec<u8>, Vec<u32>) {
    let mut s = Story::new();
    let mut p = Piece::new();
    let mut ends = vec![];
    ours_statements(&mut s, &program.body, &mut p, &mut ends);
    for e in ends { p.land(e) }
    let code = s.place(&p);
    for (id, owner) in [(ME, true), (OTHER, true), (PLAIN, false)] {
        let form = s.define(id.into(), story::Kind::Placed, s.placed.len());
        assert_eq!(form, u16::from(id));
        let instance = if owner {
            let blocks = usize::from(id == ME);
            s.scripts.push(story::Script { variables: EACH as u16, first_block: 0, blocks: blocks as u16, ..Default::default() });
            if id == ME { s.blocks.push(story::Block { event: Event::OnActivate as u16, filter: 0, code }) }
            s.instance(s.scripts.len() as u16 - 1, form)
        } else { NO_INSTANCE };
        s.placed.push(Placed { form, instance, kind: 7, model: NO_BODY, ..Default::default() });
    }
    // A story needs a player, who has nothing to do with it.
    let kind = story::small::person(&mut s, 5, "");
    s.persons.push(kind);
    s.known.player_person = kind.form;
    s.known.player = s.define(4, story::Kind::Placed, s.placed.len());
    s.placed.push(Placed { form: s.known.player, base: kind.form, instance: NO_INSTANCE, kind: 1, model: NO_BODY, ..Default::default() });
    s.globals.extend(&program.begins[2 * EACH..]);
    (s.bytes(), s.code[code as usize..].to_vec())
}
fn ours(file: &[u8], program: &Program) -> Result<Vec<f32>, String> {
    let mut p = Play::new(file)?;
    for (i, x) in program.begins[..2 * EACH].iter().enumerate() { p.set_variable(i as u32, *x) }
    p.activate(ME.into(), OTHER.into());
    Ok((0..2 * EACH).map(|i| p.variable(i as u32)).chain((0..GLOBALS).map(|i| p.global(i as u32))).collect())
}

// --- in theirs ---

// Their lists of references: 0 to 3 are who, then the globals.
fn theirs_variable(v: V) -> VarRef {
    let local = |i: u8| VarSlot::Local { index: i.into(), letter: if usize::from(i) < WHOLE { VarLetter::Short } else { VarLetter::Float } };
    match v {
        V::Own(i) => VarRef { on: None, var: local(i) },
        V::At(w, i) | V::Of(w, i) => VarRef { on: Some(RefIndex(w.into())), var: local(i) },
        V::Global(i) => VarRef { on: None, var: VarSlot::Global { global: RefIndex(4 + u16::from(i)) } },
    }
}
fn theirs_number(x: f64) -> Token {
    Token::Num { value: x, text: format!("{x:.60}") } // with a point: one without is held to 32 bits when it is read, which the converter does
}
fn argument_of(f: F) -> Option<A> {
    match f { F::Abs(a) | F::IsActionRef(a) | F::GetIsReference(_, a) => Some(a), F::GetSelf | F::GetActionRef => None }
}
fn name_of(f: F) -> &'static str {
    match f { F::Abs(_) => "Abs", F::GetSelf => "GetSelf", F::GetActionRef => "GetActionRef", F::IsActionRef(_) => "IsActionRef", F::GetIsReference(..) => "GetIsReference" }
}
fn theirs_call(t: &FunctionTable, f: F) -> Call {
    let args: Vec<TArg> = argument_of(f).into_iter().map(|a| match a { A::Num(x) => TArg::Float(x), A::Who(w) => TArg::Ref(RefIndex(w.into())), A::Var(v) => TArg::Var(theirs_variable(v)) }).collect();
    let on = if let F::GetIsReference(on, _) = f { on.map(|w| RefIndex(w.into())) } else { None };
    Call { on, opcode: t.by_name(name_of(f)).unwrap(), has_params: !args.is_empty(), args }
}
fn theirs_expression(t: &FunctionTable, x: &X, to: &mut Vec<Token>) {
    match x {
        X::Num(x) => to.push(theirs_number(*x)),
        X::Who(w) => to.push(Token::Ref { r: RefIndex((*w).into()) }),
        X::Me => to.push(Token::Ref { r: RefIndex(ME.into()) }),
        X::Other => to.push(Token::Ref { r: RefIndex(OTHER.into()) }),
        X::Var(v) => to.push(Token::Var { var: theirs_variable(*v) }),
        X::Neg(x) => { theirs_expression(t, x, to); to.push(Token::Op { op: TOp::Neg }); }
        X::Not(x) => { theirs_expression(t, x, to); to.extend([theirs_number(0.0), Token::Op { op: TOp::Eq }]); } // they have none
        X::Two(o, a, b) => { theirs_expression(t, a, to); theirs_expression(t, b, to); to.push(Token::Op { op: *o }); }
        X::Call(f) => to.push(Token::Call { call: theirs_call(t, *f) }),
    }
}
fn theirs_statements(t: &FunctionTable, all: &[S]) -> Vec<Stmt> {
    let of = |x: &X| { let mut to = vec![]; theirs_expression(t, x, &mut to); Expr(to) };
    all.iter().map(|s| match s {
        S::Set(v, x) => Stmt::Set { target: theirs_variable(*v), expr: of(x) },
        S::If(arms, other) => Stmt::If { arms: arms.iter().map(|(x, b)| Arm { cond: of(x), body: theirs_statements(t, b) }).collect(), otherwise: other.as_ref().map(|b| theirs_statements(t, b)) },
        S::Return => Stmt::Return,
        S::Call(f) => Stmt::Call { call: theirs_call(t, *f) },
    }).collect()
}
/// The smallest host: variables as NVForever's own keeps them (`GameHost`), and its functions.
struct Small<'a, 'd> { game: &'a mut Game<'d>, variables: Vec<Value> }
impl Small<'_, '_> {
    fn place(&self, v: &VarRef) -> Result<usize, String> {
        match (v.on, v.var) {
            (_, VarSlot::Global { global }) => Ok(2 * EACH + usize::from(global.0) - 4),
            (None, VarSlot::Local { index, .. }) => Ok(index.into()),
            (Some(r), VarSlot::Local { index, .. }) => V::Of(r.0 as u8, index as u8).place().ok_or_else(|| "it has no script".into()),
        }
    }
}
fn who(w: u32) -> Value { Value::Ref(w) }
impl Host for Small<'_, '_> {
    fn get_var(&mut self, v: &VarRef) -> Result<Value, String> { self.place(v).map(|i| self.variables[i]) }
    fn set_var(&mut self, v: &VarRef, x: Value) -> Result<(), String> {
        let i = self.place(v)?;
        self.variables[i] = match v.var {
            VarSlot::Global { .. } => Value::Num(f64::from(x.num() as f32)), // theirs are single too
            VarSlot::Local { letter: VarLetter::Short, .. } => Value::Num(f64::from(to_int_storage(x.num()))),
            VarSlot::Local { .. } => x,
        };
        Ok(())
    }
    fn ref_value(&mut self, r: RefIndex) -> Result<Value, String> { Ok(who(r.0.into())) }
    fn call(&mut self, opcode: u16, on: Option<Value>, args: &[ArgValue]) -> Result<Value, String> {
        let on = match on.map(Value::as_form) { Some(None) => return Ok(Value::ZERO), Some(f) => f.map(FormId), None => None };
        let ctx = Ctx { unit: "a program".into(), opcode, on, self_ref: Some(FormId(ME.into())), action_ref: Some(FormId(OTHER.into())), quest: None, inst: None, in_condition: false };
        Ok(self.game.call_function(&ctx, args))
    }
}
fn theirs(game: &mut Game, table: &FunctionTable, program: &Program) -> Vec<f64> {
    let mut host = Small { game, variables: program.begins.iter().map(|x| Value::Num(f64::from(*x))).collect() };
    let code = theirs_statements(table, &program.body);
    let _ = Vm::new(table, &mut host, RunOpts::default()).run(&code); // an error ends the script; what was done stays
    host.variables.iter().map(|v| v.num()).collect()
}

// --- what it should come to, with their numbers and with ours ---

/// Why the two may differ, in the order in which it weighs.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Why { Single, Above24Bits, Beyond32Bits }

/// As `to_whole` in runtime/story/file.h.
fn narrow_whole(x: f64) -> f64 {
    if x.is_nan() { 0.0 } else { x.clamp(-2_147_483_648.0, 2_147_483_520.0).trunc() }
}
struct Model { narrow: bool, variables: Vec<f64>, why: Option<Why> }
impl Model {
    fn because(&mut self, w: Why) { self.why = self.why.max(Some(w)) }
    fn fit(&mut self, x: f64) -> f64 {
        let n = f64::from(x as f32);
        if n != x && !x.is_nan() {
            self.because(if x.abs() >= 2_147_483_648.0 { Why::Beyond32Bits } else if x.fract() == 0.0 { Why::Above24Bits } else { Why::Single });
        }
        if self.narrow { n } else { x }
    }
    fn whole(&mut self, x: f64) -> f64 {
        if narrow_whole(x) != x.trunc() { self.because(Why::Beyond32Bits) }
        let w = if self.narrow { narrow_whole(x) } else { f64::from(to_int_storage(x)) };
        self.fit(w)
    }
    fn get(&mut self, v: V) -> Option<f64> { v.place().map(|i| self.variables[i]) }
    fn argument(&mut self, a: A) -> Option<f64> {
        match a { A::Num(x) => Some(self.fit(x)), A::Who(w) => Some(w.into()), A::Var(v) => self.get(v) }
    }
    fn call(&mut self, f: F) -> Option<f64> {
        Some(match f {
            F::Abs(a) => {
                let x = self.argument(a)?;
                // Every number that a function of ours is given is held to 32 bits (law 22.3).
                let held = if x.is_nan() { 0.0 } else { x.clamp(-2_147_483_648.0, 2_147_483_520.0) };
                if held != x { self.because(Why::Beyond32Bits) }
                if self.narrow { held.abs() } else { x.abs() }
            }
            F::GetSelf => ME.into(),
            F::GetActionRef => OTHER.into(),
            F::IsActionRef(a) => f64::from(self.argument(a)? == f64::from(OTHER)),
            F::GetIsReference(on, a) => { let on = on.unwrap_or(ME); f64::from(self.argument(a)? == f64::from(on) && on != NOBODY) }
        })
    }
    /// None: the script ends here.
    fn eval(&mut self, x: &X) -> Option<f64> {
        let yes = f64::from;
        Some(match x {
            X::Num(x) => self.fit(*x),
            X::Who(w) => (*w).into(),
            X::Me => ME.into(),
            X::Other => OTHER.into(),
            X::Var(v) => self.get(*v)?,
            X::Neg(x) => -self.eval(x)?,
            X::Not(x) => yes(self.eval(x)? == 0.0),
            X::Call(f) => self.call(*f)?,
            X::Two(o, a, b) => {
                let (a, b) = (self.eval(a)?, self.eval(b)?);
                use TOp::*;
                match o {
                    Eq => yes(a == b), Ne => yes(a != b), Lt => yes(a < b), Le => yes(a <= b), Gt => yes(a > b), Ge => yes(a >= b),
                    And => yes(a != 0.0 && b != 0.0), Or => yes(a != 0.0 || b != 0.0),
                    Add => self.fit(a + b), Sub => self.fit(a - b), Mul => self.fit(a * b),
                    Div => if b == 0.0 { a } else { self.fit(a / b) },
                    Mod => {
                        if narrow_whole(a) != a.trunc() || narrow_whole(b) != b.trunc() { self.because(Why::Beyond32Bits) }
                        let whole = |x: f64| if self.narrow { narrow_whole(x) as i64 } else { x as i64 };
                        let (p, q) = (whole(a), whole(b));
                        self.fit(if q == 0 { p } else { p.checked_rem(q).unwrap_or(0) } as f64)
                    }
                    Neg => unreachable!(),
                }
            }
        })
    }
    fn run(&mut self, all: &[S]) -> Option<()> {
        for s in all {
            match s {
                S::Set(v, x) => {
                    let mut x = self.eval(x)?;
                    if v.whole() { x = self.whole(x) }
                    if matches!(v, V::Global(_)) { x = f64::from(x as f32) }
                    self.variables[v.place()?] = x;
                }
                S::If(arms, other) => {
                    let mut taken = other.as_deref();
                    for (x, body) in arms { if self.eval(x)? != 0.0 { taken = Some(body); break } }
                    self.run(taken.unwrap_or_default())?;
                }
                S::Return => return None,
                S::Call(f) => { self.call(*f)?; }
            }
        }
        Some(())
    }
}
fn model(narrow: bool, program: &Program) -> Model {
    let mut m = Model { narrow, variables: program.begins.iter().map(|x| f64::from(*x)).collect(), why: None };
    m.run(&program.body);
    m
}

// --- together ---

fn alike(a: &[f64], b: &[f64]) -> bool {
    a.iter().zip(b).all(|(a, b)| a == b || (a.is_nan() && b.is_nan()))
}
// --- made smaller ---

// `proptest` makes numbers and lists smaller, but never puts a part in the place of the whole: a sum stays a sum, what stands in a condition stays there.
fn smaller_expression(x: &X) -> Vec<X> {
    let zero = |x: f64| (x != 0.0).then_some(X::Num(0.0)).into_iter();
    match x {
        X::Num(x) => zero(*x).chain((*x != x.trunc()).then(|| X::Num(x.trunc()))).collect(),
        X::Neg(a) => std::iter::once((**a).clone()).chain(smaller_expression(a).into_iter().map(|a| X::Neg(a.into()))).collect(),
        X::Not(a) => std::iter::once((**a).clone()).chain(smaller_expression(a).into_iter().map(|a| X::Not(a.into()))).collect(),
        X::Two(o, a, b) => [(**a).clone(), (**b).clone()].into_iter()
            .chain(smaller_expression(a).into_iter().map(|a| X::Two(*o, a.into(), b.clone())))
            .chain(smaller_expression(b).into_iter().map(|b| X::Two(*o, a.clone(), b.into()))).collect(),
        X::Who(_) | X::Me | X::Other | X::Var(_) | X::Call(_) => vec![X::Num(0.0), X::Num(1.0)],
    }
}
fn smaller_statements(all: &[S]) -> Vec<Vec<S>> {
    let mut out = vec![];
    for (i, s) in all.iter().enumerate() {
        let mut instead = |with: Vec<S>| out.push([&all[..i], &with, &all[i + 1..]].concat());
        instead(vec![]);
        match s {
            S::Set(v, x) => for x in smaller_expression(x) { instead(vec![S::Set(*v, x)]) },
            S::If(arms, other) => {
                for (_, body) in arms { instead(body.clone()) }
                if let Some(body) = other { instead(body.clone()); instead(vec![S::If(arms.clone(), None)]) }
                for (k, (x, body)) in arms.iter().enumerate() {
                    let mut arm = |with: Vec<(X, Vec<S>)>| instead(vec![S::If([&arms[..k], &with, &arms[k + 1..]].concat(), other.clone())]);
                    if arms.len() > 1 { arm(vec![]) }
                    for x in smaller_expression(x) { arm(vec![(x, body.clone())]) }
                    for body in smaller_statements(body) { arm(vec![(x.clone(), body)]) }
                }
                for body in other.iter().flat_map(|b| smaller_statements(b)) { instead(vec![S::If(arms.clone(), Some(body))]) }
            }
            S::Return | S::Call(_) => (),
        }
    }
    out
}

#[derive(Debug, Default)]
struct Seen {
    programs: usize,
    /// How often each operation of ours stood in a program.
    operations: BTreeMap<u32, usize>,
    /// Programs that ended otherwise than in NVForever, by why they may.
    otherwise: BTreeMap<Option<Why>, usize>,
    exact: usize,
}
/// One program with everything. What is wrong, if anything is.
fn compare(game: &mut Game, table: &FunctionTable, program: &Program, seen: &mut Seen) -> Result<(), String> {
    let (file, code) = ours_file(program);
    let o: Vec<f64> = ours(&file, program)?.into_iter().map(f64::from).collect();
    let t = theirs(game, table, program);
    let (wide, narrow) = (model(false, program), model(true, program));
    seen.programs += 1;
    for w in &code { *seen.operations.entry(w & 255).or_default() += 1 }
    let said = || format!("{} operations\nours   {o:?}\ntheirs {t:?}", code.len());
    if !alike(&t, &wide.variables) { return Err(format!("NVForever does not do what this test takes it to do: {:?}\n{}", wide.variables, said())) }
    let single: Vec<f64> = t.iter().map(|x| f64::from(*x as f32)).collect();
    if !alike(&o, &single) { *seen.otherwise.entry(wide.why).or_default() += 1 }
    seen.exact += usize::from(wide.why.is_none());
    if wide.why.is_none() && !alike(&o, &t) { return Err(format!("not as NVForever, and nothing was rounded\n{}", said())) }
    if !alike(&o, &narrow.variables) { return Err(format!("not as NVForever's rules with our numbers: {:?}\n{}", narrow.variables, said())) }
    Ok(())
}
fn many(programs: u32, seed: u8) -> Seen {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../third_party/NVForever/schemas");
    let none: &[fnv_esm::Plugin] = &[];
    let lo = fnv_esm::LoadOrder::new(none).unwrap();
    let schema = fnv_esm::schema::Schema::load_dir(root.join("fnv")).unwrap();
    let table = root.join("script/functions.json");
    let catalog = serde_json::from_str(&std::fs::read_to_string(&table).unwrap()).unwrap();
    let (forms, refs) = (FormStore::build(&lo, &schema), RefTable::build(&lo, &schema));
    let table = FunctionTable::load(&table).unwrap();
    let data = GameData::build(&lo, &schema, table.clone(), &catalog, &refs);
    let game = RefCell::new(Game::new(&data, World::new(&forms, &refs, SimConfig::default()), GameConfig::default()));
    let seen = RefCell::new(Seen::default());
    let config = Config { cases: programs, failure_persistence: None, max_shrink_iters: 100_000, ..Config::default() };
    let mut runner = TestRunner::new_with_rng(config, TestRng::from_seed(RngAlgorithm::ChaCha, &[seed; 32]));
    let began = std::time::Instant::now();
    let first = std::cell::Cell::new(None);
    let ended = runner.run(&program(), |p| {
        let same = compare(&mut game.borrow_mut(), &table, &p, &mut seen.borrow_mut());
        same.map_err(|e| {
            if first.get().is_none() { first.set(Some((seen.borrow().programs, began.elapsed()))) }
            TestCaseError::fail(e)
        })
    });
    if let Err(e) = ended {
        let TestError::Fail(why, p) = e else { panic!("{e}") };
        let (n, found) = first.get().unwrap();
        let (mut p, mut why) = (p, why.to_string());
        let wrong = |p: &Program| compare(&mut game.borrow_mut(), &table, p, &mut Seen::default()).err();
        while let Some((q, w)) = smaller_statements(&p.body).into_iter().find_map(|body| { let q = Program { body, ..p.clone() }; wrong(&q).map(|w| (q, w)) }) { (p, why) = (q, w) }
        panic!("program {n}, found after {found:.1?}, made small after {:.1?}\n{p:#?}\n{why}", began.elapsed());
    }
    seen.into_inner()
}

#[test]
fn programs_by_chance_end_as_nvforevers() {
    let programs: u32 = std::env::var("PROGRAMS").ok().map_or(4_000, |n| n.parse().unwrap());
    let threads = if programs > 4_000 { 4 } else { 1 };
    let all: Vec<Seen> = std::thread::scope(|s| {
        let work: Vec<_> = (0..threads).map(|i| s.spawn(move || many(programs / threads, 7 + i as u8))).collect();
        work.into_iter().map(|w| w.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    });
    let mut sum = Seen::default();
    for s in all {
        sum.programs += s.programs;
        sum.exact += s.exact;
        for (k, n) in s.operations { *sum.operations.entry(k).or_default() += n }
        for (k, n) in s.otherwise { *sum.otherwise.entry(k).or_default() += n }
    }
    println!("{sum:?}");
    // It is worth something only if everything comes up, and most of it where the two must be the same.
    let rare: Vec<u32> = (0..Op::Pop as u32 + 1).filter(|o| sum.operations.get(o).copied().unwrap_or(0) < sum.programs / 100).collect();
    assert!(rare.is_empty(), "operations that hardly any program has: {rare:?}");
    assert!(sum.exact > sum.programs / 2, "{} of {} programs without rounding", sum.exact, sum.programs);
}
