//! The language of scripts and conditions (`story::Op`), and pieces of it.

/// In the order of `story::Op`.
#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    End, Number, Int, Own, Target, Get, GetOwn, GetOf, GetGlobal, Set, SetOwn, SetOf, SetGlobal, Whole, Add, Sub, Mul, Div, Mod, Neg, Not, Eq, Ne,
    Lt, Le, Gt, Ge, And, Or, Jump, JumpIfNot, Call, Pop,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Function {
    pub number: u16,
    pub least: u8,
    pub most: u8,
}

/// What the engine can call: its own list.
pub const FUNCTIONS: &str = include_str!("../../../../runtime/story/functions.def");

fn entries() -> impl Iterator<Item = &'static str> {
    FUNCTIONS.lines().filter_map(|l| l.strip_prefix("F(")?.strip_suffix(')'))
}

pub fn function(name: &str) -> Option<Function> {
    entries().enumerate().find_map(|(i, l)| {
        let mut p = l.split(", ");
        let (n, least, most) = (p.next()?, p.next()?.parse().ok()?, p.next()?.parse().ok()?);
        (n == name).then_some(Function { number: i as u16, least, most })
    })
}

pub fn function_name(number: u16) -> Option<&'static str> {
    entries().nth(number.into())?.split(',').next()
}

/// A piece of code. Its jumps are relative to its beginning until it is placed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Piece {
    pub words: Vec<u32>,
}

/// A jump whose goal is not known yet.
#[derive(Debug)]
#[must_use]
pub struct Open(usize);

impl Piece {
    pub fn new() -> Piece {
        Piece::default()
    }
    pub fn push(&mut self, op: Op, a: i32) {
        assert!((-(1 << 23)..1 << 23).contains(&a), "{op:?} {a}");
        self.words.push(op as u32 | (a << 8) as u32);
    }
    pub fn op(mut self, op: Op) -> Piece {
        self.push(op, 0);
        self
    }
    pub fn with(mut self, op: Op, a: i32) -> Piece {
        self.push(op, a);
        self
    }
    pub fn int(self, x: i32) -> Piece {
        self.with(Op::Int, x)
    }
    /// Calls a function on what lies below the arguments (`on`), or on whom the code runs for.
    pub fn call(mut self, name: &str, arguments: usize, on: bool) -> Piece {
        let f = function(name).unwrap_or_else(|| panic!("no function {name}"));
        self.push_call(f, arguments, on);
        self
    }
    pub fn push_call(&mut self, f: Function, arguments: usize, on: bool) {
        assert!(arguments < 16);
        self.words.push(Op::Call as u32 | (f.number as u32 | (arguments as u32) << 16 | u32::from(on) << 23) << 8);
    }
    pub fn append(&mut self, other: &Piece) {
        let by = self.words.len() as i32;
        self.words.extend(other.words.iter().map(|&w| moved(w, by)));
    }
    /// A jump on, to where [`Piece::land`] is called with it. The stack must be empty at both.
    pub fn jump(&mut self, op: Op) -> Open {
        self.push(op, 0);
        Open(self.words.len() - 1)
    }
    pub fn land(&mut self, open: Open) {
        self.words[open.0] |= (self.words.len() as u32) << 8;
    }
    /// The words as they are when the piece begins at `first`. A jump to the end meets the `End` that is put behind it.
    pub(crate) fn at(&self, first: u32) -> Vec<u32> {
        self.words.iter().map(|&w| moved(w, first as i32)).collect()
    }
}

fn is_jump(w: u32) -> bool {
    w & 255 == Op::Jump as u32 || w & 255 == Op::JumpIfNot as u32
}
fn moved(w: u32, by: i32) -> u32 {
    if is_jump(w) {
        w & 255 | ((w >> 8) + by as u32) << 8
    } else {
        w
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn functions_have_the_numbers_of_their_order() {
        assert_eq!(function("Unknown"), Some(Function { number: 0, least: 0, most: 15 }));
        assert_eq!(function("GetStage").unwrap().number, 1);
        assert_eq!(function("Nonsense"), None);
        let names: Vec<_> = FUNCTIONS.lines().filter(|l| l.starts_with("F(")).collect();
        let once: std::collections::HashSet<_> = names.iter().map(|l| l.split(',').next()).collect();
        assert_eq!(names.len(), once.len());
        for (i, l) in names.iter().enumerate() {
            let name = l[2..].split(',').next().unwrap();
            assert_eq!((function(name).unwrap().number as usize, function_name(i as u16)), (i, Some(name)));
        }
    }

    #[test]
    fn jumps_move_with_their_piece() {
        let mut inner = Piece::new().int(1);
        let over = inner.jump(Op::JumpIfNot);
        inner.push(Op::Set, 4);
        inner.land(over);
        let mut outer = Piece::new().op(Op::Pop);
        outer.append(&inner);
        assert_eq!(outer.at(10)[2] >> 8, 14);
    }
}
