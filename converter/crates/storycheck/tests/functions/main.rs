//! Every function that a script can call (runtime/story/functions.def), with every class of argument: laws 22.1 to 22.4.
//! `wrong.rs`: what is of the wrong kind, nothing, not here, or a number at a border; made from the list of `calls.rs`.
//! `right.rs`: one line for each function, with what NVForever does.

mod calls;
mod cases;
mod right;
mod world;
mod wrong;

use std::collections::BTreeSet;
use story::small::id;
use storycheck::Now;
use world::{I, N, W};

/// The functions with code of their own in run.cpp.
fn with_code() -> BTreeSet<&'static str> {
    let code = include_str!("../../../../../runtime/story/run.cpp");
    let code = &code[code.find("float Story::call(").unwrap()..];
    let code = &code[..code.find("\n}\n").unwrap()];
    // As written there: `case A:` and `case A: case B:` at the depth of the one big switch.
    code.lines().filter(|l| l.starts_with("    case ")).flat_map(|l| l.split("case ").skip(1)).filter_map(|l| l.split(':').next()).collect()
}

/// Every function of the engine's list is in both of ours, and what is said to do nothing has no code or a reason.
#[test]
fn no_function_is_left_out() {
    let all: Vec<&str> = story::FUNCTIONS.lines().filter_map(|l| l.strip_prefix("F(")?.split(',').next()).collect();
    let called: Vec<&str> = calls::all().iter().map(|c| c.name).collect();
    let mut shown: Vec<&str> = right::ROWS.iter().map(|r| r.0).chain(right::NOTHING.iter().map(|r| r.0)).collect();
    shown.sort_unstable();
    let twice: Vec<_> = shown.windows(2).filter(|w| w[0] == w[1]).collect();
    assert!(twice.is_empty(), "{twice:?}");
    for f in &all {
        assert!(called.contains(f), "{f} is not in calls.rs");
        assert!(shown.contains(f), "{f} is not in right.rs");
    }
    assert_eq!((called.len(), shown.len()), (all.len(), all.len()), "one that the engine does not have");
    let code = with_code();
    assert!(code.len() > 150, "run.cpp is written in another way");
    for f in &all {
        assert_eq!(code.contains(f), right::ROWS.iter().any(|r| r.0 == *f) || right::CONSTANT.contains(f), "{f}: has it code of its own?");
    }
}

/// A number of a script is as large as the script likes. Here is what is made of several such numbers, or of one that is kept and used later.
#[test]
fn what_is_made_of_large_numbers_stays_within_bounds() {
    const MOST: f32 = 2_147_483_520.0;
    let mut w = W::new();
    // Each goes far beyond where the other is, again and again.
    for _ in 0..3 {
        w.does("MoveTo", id::POTTER, &[I(id::CAT), N(MOST), N(-3e9), N(1.0)]);
        w.does("MoveTo", id::CAT, &[I(id::POTTER), N(MOST), N(-3e9), N(1.0)]);
    }
    for (axis, x) in [(0.0, MOST), (1.0, -2_147_483_648.0), (2.0, 6.0)] {
        w.is("GetPos", id::CAT, &[N(axis)], x);
    }
    w.does("SetActorValue", id::ME, &[N(5.0), N(MOST)]);
    w.does("AddSPECIALPoints", 0, &[N(255.0)]);
    assert_eq!(w.p.now(Now::AttributePoints), 65_535.0);
    // The page of the ledger asks later on whose behalf it was opened. 65,536 more than its number is nobody.
    for (more, open) in [(65_536.0, false), (-65_536.0, false), (3e9, false), (0.0, true)] {
        let mut w = W::new();
        w.does("ShowMessage", 0, &[I(id::PAGE), N(f32::from(w.f(id::LEDGER)) + more)]);
        w.p.press(0);
        assert_eq!(w.p.shut(w.f(id::TILL)) == 0, open, "{more}");
    }
}
