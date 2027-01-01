//! `UNDER.DAT`, the bodies of those who have lost some of what they wore: `format/under.md`, read by `runtime/play/under.h`.

use crate::Form;

pub const FILE: &str = "UNDER.DAT";
const SECTOR: usize = 2048;
const HEAD: usize = 2 * SECTOR;
const ENTRY: usize = 20;
pub const MOST: usize = (HEAD - 16) / ENTRY;

/// One body of a cast without some of what it wears.
#[derive(Debug, Clone)]
pub struct Bare {
    pub body: u16,
    /// What is gone: from the chest, on the head, before the face. 0: that is still there, or never was.
    pub without: [Form; 3],
    /// An actor file.
    pub file: Vec<u8>,
}

/// `casts`: those of each place, by the number of its cast file.
pub fn file(casts: &[Vec<Bare>]) -> Result<Vec<u8>, String> {
    let all: Vec<(usize, &Bare)> = casts.iter().enumerate().flat_map(|(place, c)| c.iter().map(move |b| (place, b))).collect();
    if all.len() > MOST {
        return Err(format!("{} bodies without clothes are too many, {MOST} fit", all.len()));
    }
    let mut out = [b"UNDR".to_vec(), 1u32.to_le_bytes().to_vec(), vec![0; 4], (all.len() as u32).to_le_bytes().to_vec()].concat();
    let mut sector = HEAD / SECTOR;
    for (place, b) in &all {
        [*place as u16, b.body, b.without[0], b.without[1], b.without[2], 0].iter().for_each(|v| out.extend(v.to_le_bytes()));
        [sector as u32, b.file.len() as u32].iter().for_each(|v| out.extend(v.to_le_bytes()));
        sector += b.file.len().div_ceil(SECTOR);
    }
    out.resize(HEAD, 0);
    for (_, b) in &all {
        out.extend(&b.file);
        out.resize(out.len().next_multiple_of(SECTOR), 0);
    }
    let size = (out.len() as u32).to_le_bytes();
    out[8..12].copy_from_slice(&size);
    Ok(out)
}
