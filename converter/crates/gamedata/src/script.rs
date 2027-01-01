//! Compiled scripts.

use crate::Records;
use fnv_script::{Expr, FunctionTable, Stmt, Token};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

/// What one compiled script asks of an engine.
pub struct Script {
    /// The record it is in, which may have several.
    pub owner: u32,
    pub functions: BTreeSet<u16>,
    pub events: BTreeSet<u16>,
    pub bytes: usize,
}

/// Names of the functions that scripts and conditions call, by number.
pub fn function_names() -> Result<BTreeMap<u16, String>, Box<dyn Error>> {
    Ok(FunctionTable::builtin()?.functions.iter().map(|(n, f)| (*n, f.name.clone())).collect())
}

fn calls(e: &Expr, out: &mut BTreeSet<u16>) {
    out.extend(e.0.iter().filter_map(|t| if let Token::Call { call } = t { Some(call.opcode) } else { None }));
}

impl Records<'_> {
    pub fn scripts(&self) -> Result<Vec<Script>, Box<dyn Error>> {
        let table = FunctionTable::builtin()?;
        let (units, _) = fnv_script::unit::read_load_order(&self.order, &self.game.records);
        Ok(units.iter().filter(|u| u.has_scda).map(|u| {
            let program = fnv_script::decode::decode_unit(u, &table).program;
            let mut functions = BTreeSet::new();
            program.walk(&mut |s| match s {
                Stmt::Call { call } => drop(functions.insert(call.opcode)),
                Stmt::Set { expr, .. } => calls(expr, &mut functions),
                Stmt::If { arms, .. } => arms.iter().for_each(|a| calls(&a.cond, &mut functions)),
                _ => {}
            });
            Script { owner: u.owner.form(), functions, events: program.blocks.iter().map(|b| b.event).collect(), bytes: u.bytes.len() }
        }).collect())
    }
}
