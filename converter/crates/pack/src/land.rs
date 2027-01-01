//! The pieces of a file of land (format/land.md), each packed by itself.

use crate::unpack;
use rayon::prelude::*;

const SECTOR: usize = 2048;
const HEADER: usize = 96;
const ENTRY: usize = 32;

fn word(d: &[u8], at: usize) -> usize {
    u32::from_le_bytes(d[at..at + 4].try_into().unwrap()) as usize
}

/// The same land with every piece made anew by `make`; the index is told what it has to know of that.
fn each(file: &[u8], make: impl Fn(&[u8]) -> Result<Vec<u8>, &'static str> + Sync) -> Result<Vec<u8>, &'static str> {
    let bad = "not a file of land";
    if file.len() < HEADER || file[..4] != *b"LAND" || word(file, 8) > file.len() || HEADER + word(file, 12) * word(file, 16) * ENTRY > word(file, 8) {
        return Err(bad);
    }
    let entries: Vec<usize> = (0..word(file, 12) * word(file, 16)).map(|i| HEADER + i * ENTRY).filter(|&e| word(file, e + 4) > 0).collect();
    let made: Vec<Vec<u8>> = entries.par_iter().map(|&e| {
        let (at, packed) = (word(file, e) * SECTOR, word(file, e + 20));
        make(file.get(at..at + if packed > 0 { packed } else { word(file, e + 4) }).ok_or(bad)?)
    }).collect::<Result<_, _>>()?;
    let mut out = file[..word(file, 8)].to_vec();
    // The memory that any piece needs, packed or not: the plain land says it, too.
    let mut memory = word(file, 72);
    for (e, d) in entries.into_iter().zip(made) {
        let (packed, room) = if d.starts_with(b"PACK") { (d.len(), word(&d, 8)) } else { (0, 0) };
        memory = memory.max((room - packed).next_multiple_of(64) + d.len()).next_multiple_of(SECTOR);
        for (at, v) in [(e, out.len() / SECTOR), (e + 20, packed), (e + 24, room)] {
            out[at..at + 4].copy_from_slice(&(v as u32).to_le_bytes());
        }
        out.extend(d);
        out.resize(out.len().next_multiple_of(SECTOR), 0);
    }
    out[72..76].copy_from_slice(&(memory as u32).to_le_bytes());
    Ok(out)
}

/// With every piece packed by `pack`, which may be `whole` or remember what it did.
pub fn pack_land(file: &[u8], pack: impl Fn(&[u8]) -> Vec<u8> + Sync) -> Result<Vec<u8>, &'static str> {
    each(file, |d| Ok(if d.starts_with(b"PACK") { d.to_vec() } else { pack(d) }))
}

/// With no piece packed, for whoever looks at them where they lie.
pub fn plain_land(file: &[u8]) -> Result<Vec<u8>, &'static str> {
    each(file, |d| if d.starts_with(b"PACK") { unpack(d) } else { Ok(d.to_vec()) })
}
