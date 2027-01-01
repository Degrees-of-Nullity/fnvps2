//! `TERRAIN.DAT` (`format/shapes.md`): the land with every shape once, written, checked by the console's own reader, and shown.
//!
//! What the format leaves open is settled here: the keys of ground, cells and lists (`Name::key`), what the colours of the ground mean
//! (`payload::ground`), and how a list draws what stands in another cell (`file::Cell`).

pub mod area;
pub mod book;
pub mod check;
pub mod file;
pub mod gather;
pub mod ground;
pub mod layout;
pub mod payload;
pub mod reads;
pub mod show;

pub const SECTOR: usize = 2048;
/// The index may not be larger.
pub const INDEX: usize = 4 << 20;

/// What a unit is. In the order of the file: by kind, key and level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Name {
    /// Model, shape of it, and level: 0 is the finest.
    Shape(u32, u8, u8),
    Card(u32),
    /// Its number, and which side: 16, 32, 64 or 128 dots.
    Texture(u32, u8),
    /// Cell from west to east and from south to north, patch (16: the whole cell), step, and whether it is the one for far away. The patches
    /// `ground::NEAR` and `ground::FAR` are what the others are made from; they have a step of 1.
    Ground(i16, i16, u8, u8, bool),
    Solid(u32),
    Cell(i16, i16),
    /// The block of 4 x 4 places.
    List(i16, i16),
    Far(u32, u8, u8),
}

pub const KINDS: [&str; 8] = ["shapes", "cards", "textures", "ground", "solids", "cells", "lists", "far"];

impl Name {
    #[must_use]
    pub fn kind(&self) -> u8 {
        match self {
            Name::Shape(..) => 0,
            Name::Card(_) => 1,
            Name::Texture(..) => 2,
            Name::Ground(..) => 3,
            Name::Solid(_) => 4,
            Name::Cell(..) => 5,
            Name::List(..) => 6,
            Name::Far(..) => 7,
        }
    }

    /// The format says of ground, cells and lists only that they are packed into the key. Here: the two numbers of the cell or block, each with half
    /// of its range added, the southern one in the upper half; of ground each in 8 bits, then the patch, the step as a power of two and the last bit.
    #[must_use]
    pub fn key(&self) -> u32 {
        let two = |x: i16, y: i16| u32::from(y as u16 ^ 0x8000) << 16 | u32::from(x as u16 ^ 0x8000);
        match *self {
            Name::Shape(m, s, _) | Name::Far(m, s, _) => m << 8 | u32::from(s),
            Name::Card(m) | Name::Solid(m) | Name::Texture(m, _) => m,
            Name::Ground(x, y, patch, step, far) => ((y + 128) as u32) << 24 | ((x + 128) as u32) << 16 | u32::from(patch) << 8 | step.trailing_zeros() << 1 | u32::from(far),
            Name::Cell(x, y) | Name::List(x, y) => two(x, y),
        }
    }

    #[must_use]
    pub fn level(&self) -> u8 {
        match *self {
            Name::Shape(_, _, l) | Name::Far(_, _, l) | Name::Texture(_, l) => l,
            _ => 0,
        }
    }

    /// Whether its numbers are among those that the format and the key have room for.
    pub fn check(&self) -> Result<(), String> {
        let right = match *self {
            Name::Shape(m, ..) | Name::Far(m, ..) => m < 1 << 24,
            // The last number says that there is no texture.
            Name::Texture(t, l) => t < u32::MAX && l <= 3,
            Name::Ground(x, y, patch, step, far) => (-128..128).contains(&x) && (-128..128).contains(&y) && match patch {
                ground::WHOLE => far && (step == 16 || step == 32),
                ground::NEAR => !far && step == 1,
                ground::FAR => far && step == 1,
                p => p < ground::WHOLE && step.is_power_of_two() && step <= 8 && (step > 1 || !far),
            },
            _ => true,
        };
        if right { Ok(()) } else { Err(format!("{self:?} has numbers that the format has no room for")) }
    }

    /// Whether the console makes it: it lies nowhere on the disc.
    #[must_use]
    pub fn made(&self) -> bool {
        matches!(self, Name::Ground(_, _, patch, ..) if *patch <= ground::WHOLE)
    }

    /// Of a patch of the ground the unit that it is made from. Whole cells are made from what the index says.
    #[must_use]
    pub fn source(&self) -> Option<Name> {
        match *self {
            Name::Ground(x, y, patch, _, far) if patch < ground::WHOLE => Some(Name::Ground(x, y, if far { ground::FAR } else { ground::NEAR }, 1, far)),
            _ => None,
        }
    }

    /// The order of the unit table.
    #[must_use]
    pub fn order(&self) -> (u8, u32, u8) {
        (self.kind(), self.key(), self.level())
    }
}

/// CRC-32 as zip files have it.
#[must_use]
pub fn crc32(bytes: &[u8]) -> u32 {
    const TABLE: [u32; 256] = {
        let mut t = [0; 256];
        let mut i = 0;
        while i < 256 {
            let (mut c, mut k) = (i as u32, 0);
            while k < 8 {
                c = if c & 1 == 1 { c >> 1 ^ 0xedb8_8320 } else { c >> 1 };
                k += 1;
            }
            t[i] = c;
            i += 1;
        }
        t
    };
    !bytes.iter().fold(!0, |c, b| c >> 8 ^ TABLE[((c ^ u32::from(*b)) & 255) as usize])
}
