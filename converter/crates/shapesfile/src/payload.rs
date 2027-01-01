//! The payloads of units, byte for byte as `format/shapes.md` has them. What the format has no room for is refused here, not by the console.

use room::collision::normal;
use room::file::BATCH_VERTICES;
use room::packet::{self, BATCH};
use room::{Alpha, Collision, Indexed, Vertex};


const GRID: usize = 48;
const SOLID: usize = 24;
/// Points along the side of a cell's heights, and the units that one step of them is.
pub const SIDE: usize = 33;
pub const HEIGHT: f32 = 8.0;

#[derive(Debug, Clone)]
pub struct Batch {
    /// The number of its texture.
    pub texture: u32,
    pub unlit: bool,
    /// On how many surfaces it lies, one on the other, at most 3: it is drawn as many times some steps of the depth nearer than it is.
    pub lies: u8,
    /// Red and green of its hue times 64: what the brightness of its corners is multiplied by. The three colours of a hue are 3 together, so blue
    /// is not said.
    pub hue: [u8; 2],
    pub corners: Vec<Vertex>,
}

pub const GREY: [u8; 2] = [64, 64];

/// Something that stands in the world, or that a place of this cell draws though it stands elsewhere.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thing {
    pub id: u32,
    pub model: u32,
    pub at: [f32; 3],
    pub scale: f32,
    /// x, y, z, w.
    pub turn: [f32; 4],
}

pub(crate) fn words(w: &mut Vec<u8>, v: &[u32]) {
    w.extend(v.iter().flat_map(|v| v.to_le_bytes()));
}
fn floats(w: &mut Vec<u8>, v: &[f32]) {
    w.extend(v.iter().flat_map(|v| v.to_le_bytes()));
}
fn head(magic: &[u8; 4]) -> Vec<u8> {
    let mut w = magic.to_vec();
    words(&mut w, &[1]);
    w
}

fn batches_right(batches: &[Batch]) -> Result<u32, String> {
    for b in batches {
        let n = b.corners.len();
        if n == 0 || n > BATCH_VERTICES || n % 3 != 0 {
            return Err(format!("a batch of {n} corners"));
        }
        if !b.corners.iter().flat_map(|c| c.position).all(|v| v.abs() <= 8_000_000.0) {
            return Err("a corner that is nowhere, or too far away".into());
        }
    }
    u32::try_from(batches.iter().map(|b| b.corners.len()).sum::<usize>()).map_err(|_| "too many corners".into())
}

/// The table of batches and their packets, which will lie at `at`; and the box of each as it comes out. `own`: the last word of a batch says what it
/// has of its own.
fn tables(batches: &[Batch], at: usize, own: bool) -> (Vec<u8>, Vec<u8>, Vec<[[f32; 3]; 2]>) {
    let packed = packet::pack(&batches.iter().map(|b| &b.corners[..]).collect::<Vec<_>>());
    let (mut table, packets) = packet::write(&batches.iter().map(|b| b.texture).zip(&packed).collect::<Vec<_>>(), at);
    for (entry, b) in table.chunks_exact_mut(BATCH).zip(batches) {
        let last = if own { u32::from(b.unlit) | u32::from(b.lies) << 1 | u32::from(b.hue[0]) << 8 | u32::from(b.hue[1]) << 16 } else { 0 };
        entry[BATCH - 4..].copy_from_slice(&last.to_le_bytes());
    }
    (table, packets, packed.iter().map(|p| p.bounds()).collect())
}

/// A shape or something merged for far away. `parts`: how many batches each has, one after the other. The four bytes of a corner are read as
/// numbers from -128 to 127: its normal times 127, and how bright it is, 64 being as it is.
pub fn shape(error: f32, parts: &[usize], batches: &[Batch]) -> Result<Vec<u8>, String> {
    if parts.is_empty() || parts.len() > 64 {
        return Err(format!("a shape of {} parts, 1 to 64 are possible", parts.len()));
    }
    if parts.contains(&0) || parts.iter().sum::<usize>() != batches.len() {
        return Err("the parts of a shape do not divide its batches".into());
    }
    if !(0.0..f32::MAX).contains(&error) {
        return Err(format!("a shape with an error of {error}"));
    }
    if batches.iter().any(|b| u32::from(b.hue[0]) + u32::from(b.hue[1]) > 192) {
        return Err("a batch with more red and green than a hue has".into());
    }
    if batches.iter().any(|b| b.lies > 3) {
        return Err("a batch that lies on more surfaces than there is room for".into());
    }
    if batches.iter().flat_map(|b| &b.corners).any(|c| c.color[3] > 127) {
        return Err("a corner so bright that it would be read as less than nothing".into());
    }
    let corners = batches_right(batches)?;
    let at = (32 + parts.len() * 32 + batches.len() * BATCH).next_multiple_of(16);
    let (table, packets, boxes) = tables(batches, at, true);
    let mut w = head(b"SHPL");
    words(&mut w, &[parts.len() as u32, batches.len() as u32, corners, at as u32]);
    floats(&mut w, &[error]);
    words(&mut w, &[0]);
    let mut first = 0;
    for &n in parts {
        let of = &boxes[first..first + n];
        words(&mut w, &[first as u32, n as u32]);
        floats(&mut w, &std::array::from_fn::<f32, 3, _>(|i| of.iter().map(|b| b[0][i]).fold(f32::MAX, f32::min)));
        floats(&mut w, &std::array::from_fn::<f32, 3, _>(|i| of.iter().map(|b| b[1][i]).fold(f32::MIN, f32::max)));
        first += n;
    }
    w.extend(table);
    w.resize(at, 0);
    w.extend(packets);
    Ok(w)
}

/// A height of the ground in the steps of the file.
pub(crate) fn height(h: f32) -> Result<i16, String> {
    let steps = (h / HEIGHT).round();
    if (-32768.0..=32767.0).contains(&steps) { Ok(steps as i16) } else { Err(format!("ground at a height of {h}")) }
}

fn side(v: u32) -> Result<u16, String> {
    if v.is_power_of_two() && (8..=256).contains(&v) { Ok(v as u16) } else { Err(format!("a picture with a side of {v}")) }
}

/// The GS counts 128 as opaque.
fn dot(c: [u8; 4]) -> [u8; 4] {
    [c[0], c[1], c[2], c[3].div_ceil(2)]
}

/// Two dots a byte, the first in the lower half.
fn halves(indices: &[u8]) -> Result<Vec<u8>, String> {
    if indices.iter().any(|&i| i > 15) {
        return Err("a picture of 16 colours that names another one".into());
    }
    Ok(indices.chunks(2).map(|c| c[0] | c.get(1).unwrap_or(&0) << 4).collect())
}

/// `few`: with 16 colours, which are the first of its palette.
pub fn texture(i: &Indexed, few: bool) -> Result<Vec<u8>, String> {
    let (width, height) = (side(i.width)?, side(i.height)?);
    if i.indices.len() != usize::from(width) * usize::from(height) || i.palette.len() < 256 {
        return Err("a picture with too few dots or colours".into());
    }
    let mut w = head(b"STEX");
    w.extend([width, height].iter().flat_map(|v| v.to_le_bytes()));
    w.extend([if few { 4 } else { 8 }, match i.alpha { Alpha::Opaque => 0, Alpha::Cutout => 1, Alpha::Blend => 2, Alpha::Add => 3 }, 0, 0]);
    if few {
        w.extend(i.palette[..16].iter().flat_map(|&c| dot(c)));
        w.extend(halves(&i.indices)?);
    } else {
        // The GS wants the two middle groups of eight in every 32 swapped.
        w.extend((0..256usize).flat_map(|k| dot(i.palette[match k & 0x18 { 0x08 => k + 8, 0x10 => k - 8, _ => k }])));
        w.extend(&i.indices);
    }
    w.resize(w.len().next_multiple_of(16), 0);
    Ok(w)
}

/// A card: half as wide and as tall as what it stands for, with 16 colours. Where it stands and how wide it is from the other side is said by the box of the model.
pub fn card(i: &Indexed, half_wide: f32, tall: f32) -> Result<Vec<u8>, String> {
    let (width, height) = (side(i.width)?, side(i.height)?);
    let right = |v: f32| v > 0.0 && v.is_finite();
    if !right(half_wide) || !right(tall) {
        return Err(format!("a card {half_wide} wide and {tall} tall"));
    }
    if i.indices.len() != usize::from(width) * usize::from(height) || i.palette.len() < 16 {
        return Err("a card with too few dots or colours".into());
    }
    let mut w = head(b"CARD");
    w.extend([width, height].iter().flat_map(|v| v.to_le_bytes()));
    floats(&mut w, &[half_wide, tall]);
    words(&mut w, &[0]);
    w.extend(i.palette[..16].iter().flat_map(|&c| dot(c)));
    w.extend(halves(&i.indices)?);
    w.resize(w.len().next_multiple_of(16), 0);
    Ok(w)
}

/// A solid: the grid and the triangles of a room, laid out as in a room and counted from the beginning of the payload.
pub fn solid(c: &Collision) -> Result<Vec<u8>, String> {
    if c.triangles.is_empty() || c.triangles.len() > usize::from(u16::MAX) {
        return Err(format!("a solid of {} triangles", c.triangles.len()));
    }
    let starts = 16 + GRID;
    let indices = starts + c.starts.len() * 4;
    let solids = (indices + c.indices.len() * 2).next_multiple_of(16);
    let mut w = head(b"SOLI");
    words(&mut w, &[(solids + c.triangles.len() * SOLID - 16) as u32, 0]);
    floats(&mut w, &[c.origin[0], c.origin[1], c.cell]);
    words(&mut w, &[c.size[0], c.size[1], c.triangles.len() as u32, starts as u32, indices as u32, solids as u32]);
    floats(&mut w, &[c.origin[2], c.step]);
    words(&mut w, &[0]);
    words(&mut w, &c.starts);
    w.extend(c.indices.iter().flat_map(|v| v.to_le_bytes()));
    w.resize(solids, 0);
    for t in &c.triangles {
        w.extend(t.iter().flat_map(|p| (0..3).map(|i| ((p[i] - c.origin[i]) / c.step) as u16)).flat_map(u16::to_le_bytes));
        w.extend(normal(t).unwrap_or([0.0, 0.0, 1.0]).map(|v| (v * 32767.0).round() as i16).iter().flat_map(|v| v.to_le_bytes()));
    }
    Ok(w)
}

/// What stands in a cell, by rising numbers so that one can be found by halves, and the heights of its ground from south to north, each row from west to east.
pub fn cell(cell: (i16, i16), things: &[Thing], heights: Option<&[f32]>) -> Result<Vec<u8>, String> {
    if things.windows(2).any(|t| t[0].id >= t[1].id) {
        return Err(format!("the things of the cell {cell:?} are not in order, or one is there twice"));
    }
    let end = 24 + things.len() * 32;
    let mut w = head(b"CELL");
    w.extend([cell.0, cell.1].iter().flat_map(|v| v.to_le_bytes()));
    words(&mut w, &[u32::try_from(things.len()).map_err(|_| "too many things")?]);
    w.extend([u8::from(heights.is_some()), 0, 0, 0]);
    words(&mut w, &[if heights.is_some() { end as u32 } else { 0 }]);
    for t in things {
        if !t.at.iter().all(|v| v.is_finite()) || !(t.scale > 0.0 && t.scale.is_finite()) || !t.turn.iter().all(|v| v.abs() <= 1.001) {
            return Err(format!("the thing {:08x} stands nowhere", t.id));
        }
        words(&mut w, &[t.id, t.model]);
        floats(&mut w, &t.at);
        floats(&mut w, &[t.scale]);
        w.extend(t.turn.iter().flat_map(|v| ((v * 32767.0).round().clamp(-32767.0, 32767.0) as i16).to_le_bytes()));
    }
    if let Some(h) = heights {
        if h.len() != SIDE * SIDE {
            return Err(format!("a cell with {} heights", h.len()));
        }
        for h in h {
            w.extend(height(*h)?.to_le_bytes());
        }
        w.resize(w.len().next_multiple_of(4), 0);
    }
    Ok(w)
}
