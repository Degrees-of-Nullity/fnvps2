//! Room file, version 3: writing and reading. Layout in `format/room.md`.

use crate::collision::normal;
use crate::packet::{self, Packed, BATCH};
use crate::visible::{squeeze, unsqueeze, Visible};
use crate::{Alpha, Collision, Indexed, Lights, Mesh, Spot};
use std::collections::BTreeMap;

pub const MAGIC: [u8; 4] = *b"ROOM";
pub const VERSION: u32 = 3;
/// What one VU1 buffer takes: a multiple of three.
pub const BATCH_VERTICES: usize = 72;
const HEADER: usize = 96;
/// Where in the header it says where the packets are.
const PACKETS_AT: usize = 28;
/// Where in the header it says where the light on people is, and the loose things.
const LIGHT_AT: usize = 76;
const LOOSE_AT: usize = 80;
const TEXTURE: usize = 16;
const PALETTE: usize = 1024;
const GRID: usize = 48;
const SOLID: usize = 24;
const DOOR: usize = 32;
const LOOSE: usize = 8;
const RUN: usize = 4;
const LIGHT: usize = 48;
const SPOT: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vertex {
    pub position: [f32; 3],
    pub uv: [f32; 2],
    /// 128 leaves the texture as it is, 255 is about twice as bright.
    pub color: [u8; 4],
}

#[derive(Debug, Clone, PartialEq)]
pub struct Batch {
    pub texture: u32,
    pub first: u32,
    pub count: u32,
    pub min: [f32; 3],
    pub max: [f32; 3],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Door {
    pub at: [f32; 3],
    /// The number of the room behind it.
    pub target: u32,
    /// Where one's feet arrive there, and the direction faced.
    pub arrival: [f32; 3],
    pub yaw: f32,
}

/// Triangles of a batch that follow each other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Run {
    pub batch: u16,
    pub from: u8,
    pub count: u8,
}

/// Something in the room's picture that can be taken out of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loose {
    /// The number of what is placed there.
    pub id: u32,
    pub runs: Vec<Run>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Room {
    /// What doors in other rooms call this one; 0 for none.
    pub id: u32,
    pub doors: Vec<Door>,
    /// Without it, everything may be seen from everywhere.
    pub visible: Option<Visible>,
    /// On people and things that move. Without it, textures as they are.
    pub light: Option<Lights>,
    /// Where the player's feet start.
    pub spawn: [f32; 3],
    /// Radians, anticlockwise from +x, z is up.
    pub yaw: f32,
    /// Colour behind everything.
    pub background: [u8; 3],
    pub collision: Collision,
    /// Batches from here on are blended over the ones before; last come those that add.
    pub opaque: u32,
    pub textures: Vec<Indexed>,
    pub batches: Vec<Batch>,
    pub vertices: Vec<Vertex>,
    /// By number.
    pub loose: Vec<Loose>,
}

/// The GS reads an 8-bit palette (CSM1) with the two middle groups of 8 in every 32 swapped.
/// Its own inverse.
pub(crate) fn gs_index(i: usize) -> usize {
    match i & 0x18 {
        0x08 => i + 8,
        0x10 => i - 8,
        _ => i,
    }
}

impl Room {
    pub fn build(spawn: [f32; 3], yaw: f32, textures: Vec<Indexed>, meshes: &[Mesh], collision: Collision) -> Room {
        Room::build_loose(spawn, yaw, textures, meshes, &[], collision)
    }

    /// `owners`: for each mesh the number of the thing that it is of, if that can be taken out of the picture; 0 for all others and those past its end.
    pub fn build_loose(spawn: [f32; 3], yaw: f32, textures: Vec<Indexed>, meshes: &[Mesh], owners: &[u32], collision: Collision) -> Room {
        let mut room = Room { id: 0, doors: vec![], visible: None, light: None, spawn, yaw, background: [0; 3], collision, opaque: 0, textures, batches: vec![], vertices: vec![], loose: vec![] };
        let mut runs: BTreeMap<u32, Vec<Run>> = BTreeMap::new();
        let corner = |m: &Mesh, i: u32| {
            let p = &m.points[i as usize];
            let c = p.color.map(|c| (c * 128.0).round().clamp(0.0, 255.0) as u8);
            Vertex { position: p.position, uv: p.uv, color: [c[0], c[1], c[2], 128] }
        };
        let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in meshes.iter().flat_map(|m| &m.points) {
            for i in 0..3 {
                low[i] = low[i].min(p.position[i]);
                high[i] = high[i].max(p.position[i]);
            }
        }
        let mut order: Vec<usize> = (0..room.textures.len()).collect();
        order.sort_by_key(|&t| room.textures[t].alpha.max(Alpha::Cutout));
        for texture in order {
            let mut tris: Vec<(u32, [Vertex; 3])> = meshes
                .iter()
                .zip(owners.iter().copied().chain(std::iter::repeat(0)))
                .filter(|(m, _)| m.texture == texture)
                .flat_map(|(m, owner)| m.triangles.iter().map(move |t| (owner, t.map(|i| corner(m, i)))))
                .collect();
            // Neighbours share batches, so that a batch can be skipped as a whole.
            tris.sort_by_cached_key(|(_, t)| {
                morton(std::array::from_fn(|i| {
                    let mid = t.iter().map(|v| v.position[i]).sum::<f32>() / 3.0;
                    ((mid - low[i]) / (high[i] - low[i]).max(1e-6) * 1023.0) as u32
                }))
            });
            for chunk in tris.chunks_mut(BATCH_VERTICES / 3) {
                // What is of one thing lies side by side.
                chunk.sort_by_key(|t| t.0);
                for of in chunk.chunk_by(|a, b| a.0 == b.0).filter(|of| of[0].0 != 0) {
                    let from = chunk.partition_point(|t| t.0 < of[0].0) as u8;
                    let batch = u16::try_from(room.batches.len()).expect("fewer batches than that fit in memory");
                    runs.entry(of[0].0).or_default().push(Run { batch, from, count: of.len() as u8 });
                }
                let v: Vec<Vertex> = chunk.iter().flat_map(|t| t.1).collect();
                let bound = |f: fn(f32, f32) -> f32| std::array::from_fn(|i| v.iter().map(|v| v.position[i]).reduce(f).unwrap());
                room.batches.push(Batch {
                    texture: texture as u32,
                    first: room.vertices.len() as u32,
                    count: v.len() as u32,
                    min: bound(f32::min),
                    max: bound(f32::max),
                });
                room.vertices.extend(v);
            }
            if room.textures[texture].alpha <= Alpha::Cutout {
                room.opaque = room.batches.len() as u32;
            }
        }
        room.loose = runs.into_iter().map(|(id, runs)| Loose { id, runs }).collect();
        room
    }

    pub fn triangles(&self) -> usize {
        self.batches.iter().map(|b| b.count as usize / 3).sum()
    }

    /// The batches as they will lie in the file.
    #[must_use]
    pub fn packed(&self) -> Vec<Packed> {
        packet::pack(&self.batches.iter().map(|b| &self.vertices[b.first as usize..(b.first + b.count) as usize]).collect::<Vec<_>>())
    }

    /// With every corner where the file will have it.
    #[must_use]
    pub fn rounded(mut self) -> Room {
        let packed = self.packed();
        self.vertices.clear();
        for (b, p) in self.batches.iter_mut().zip(&packed) {
            b.first = self.vertices.len() as u32;
            [b.min, b.max] = p.bounds();
            self.vertices.extend(p.corners());
        }
        self
    }

    /// Texture memory on the GS: indices and palettes, without padding.
    pub fn texture_bytes(&self) -> usize {
        self.textures.iter().map(|t| t.indices.len() + PALETTE).sum()
    }

    pub fn write(&self) -> Vec<u8> {
        let packed = self.packed();
        let batches = HEADER + self.textures.len() * TEXTURE;
        let grid = batches + self.batches.len() * BATCH;
        let c = &self.collision;
        let starts = grid + GRID;
        let indices = starts + c.starts.len() * 4;
        let solids = (indices + c.indices.len() * 2).next_multiple_of(16);
        let pixels = (solids + c.triangles.len() * SOLID).next_multiple_of(16);
        let mut w = Vec::new();
        w.extend(MAGIC);
        for v in [VERSION, self.textures.len() as u32, self.batches.len() as u32, packed.iter().map(|p| p.places.len() as u32).sum(), HEADER as u32, batches as u32, 0] {
            w.extend(v.to_le_bytes());
        }
        floats(&mut w, &self.spawn);
        floats(&mut w, &[self.yaw]);
        for v in [grid as u32, self.opaque] {
            w.extend(v.to_le_bytes());
        }
        w.extend(self.background);
        w.push(0);
        let doors = pixels + self.textures.iter().map(|t| PALETTE + t.indices.len().next_multiple_of(16)).sum::<usize>();
        let table = (doors + self.doors.len() * DOOR).next_multiple_of(16);
        for v in [self.id, self.doors.len() as u32, doors as u32, if self.visible.is_some() { table as u32 } else { 0 }] {
            w.extend(v.to_le_bytes());
        }
        w.resize(HEADER, 0); // where the light, the loose things and the packets are comes last
        let mut at = pixels;
        for t in &self.textures {
            w.extend((t.width as u16).to_le_bytes());
            w.extend((t.height as u16).to_le_bytes());
            w.extend((t.alpha as u32).to_le_bytes());
            w.extend((at as u32).to_le_bytes());
            w.extend(((at + PALETTE) as u32).to_le_bytes());
            at += PALETTE + t.indices.len().next_multiple_of(16);
        }
        w.resize(grid, 0); // the batches
        floats(&mut w, &[c.origin[0], c.origin[1], c.cell]);
        for v in [c.size[0], c.size[1], c.triangles.len() as u32, starts as u32, indices as u32, solids as u32] {
            w.extend(v.to_le_bytes());
        }
        floats(&mut w, &[c.origin[2], c.step]);
        w.resize(starts, 0);
        w.extend(c.starts.iter().flat_map(|v| v.to_le_bytes()));
        w.extend(c.indices.iter().flat_map(|v| v.to_le_bytes()));
        w.resize(solids, 0);
        for t in &c.triangles {
            w.extend(t.iter().flat_map(|p| (0..3).map(|i| ((p[i] - c.origin[i]) / c.step) as u16)).flat_map(u16::to_le_bytes));
            w.extend(normal(t).unwrap_or([0.0, 0.0, 1.0]).map(|v| (v * 32767.0).round() as i16).iter().flat_map(|v| v.to_le_bytes()));
        }
        w.resize(pixels, 0);
        for t in &self.textures {
            for i in 0..256 {
                let [r, g, b, a] = t.palette[gs_index(i)];
                w.extend([r, g, b, a.div_ceil(2)]); // the GS counts 128 as opaque
            }
            w.extend(&t.indices);
            w.resize(w.len().next_multiple_of(16), 0);
        }
        for d in &self.doors {
            floats(&mut w, &d.at);
            w.extend(d.target.to_le_bytes());
            floats(&mut w, &d.arrival);
            floats(&mut w, &[d.yaw]);
        }
        w.resize(table, 0);
        w.extend(self.visible.iter().flat_map(|v| self.visible_bytes(v, table)));
        if !self.loose.is_empty() {
            let at = w.len() as u32;
            w[LOOSE_AT..LOOSE_AT + 4].copy_from_slice(&at.to_le_bytes());
            let runs = || self.loose.iter().flat_map(|l| &l.runs);
            w.extend([self.loose.len() as u32, runs().count() as u32].iter().flat_map(|v| v.to_le_bytes()));
            let mut first = 0;
            for l in &self.loose {
                w.extend(l.id.to_le_bytes());
                w.extend([first as u16, l.runs.len() as u16].iter().flat_map(|v| v.to_le_bytes()));
                first += l.runs.len();
            }
            for r in runs() {
                w.extend(r.batch.to_le_bytes());
                w.extend([r.from, r.count]);
            }
            w.resize(w.len().next_multiple_of(16), 0);
        }
        if let Some(l) = &self.light {
            let at = w.len().next_multiple_of(16);
            w[LIGHT_AT..LIGHT_AT + 4].copy_from_slice(&(at as u32).to_le_bytes());
            w.resize(at, 0);
            floats(&mut w, &l.origin);
            floats(&mut w, &l.cell);
            for n in [l.size[0], l.size[1], l.size[2], (at + LIGHT) as u32, 0, 0] {
                w.extend(n.to_le_bytes());
            }
            for s in &l.spots {
                w.extend(spot(s));
            }
        }
        w.resize(w.len().next_multiple_of(16), 0);
        let at = w.len();
        let (table, packets) = packet::write(&self.batches.iter().map(|b| b.texture).zip(&packed).collect::<Vec<_>>(), at);
        w[PACKETS_AT..PACKETS_AT + 4].copy_from_slice(&(at as u32).to_le_bytes());
        w[batches..grid].copy_from_slice(&table);
        w.extend(packets);
        w
    }

    /// The table of what is visible, which will lie at `table`.
    fn visible_bytes(&self, v: &Visible, table: usize) -> Vec<u8> {
        let mut w = vec![];
        let places = table + 48;
        let sets = (places + v.places.len() * 2).next_multiple_of(4);
        floats(&mut w, &v.origin);
        floats(&mut w, &v.place);
        for n in [v.size[0], v.size[1], v.size[2], v.sets.len() as u32, places as u32, sets as u32] {
            w.extend(n.to_le_bytes());
        }
        w.extend(v.places.iter().flat_map(|p| p.to_le_bytes()));
        w.resize(sets - table, 0);
        let packed: Vec<Vec<u8>> = v.sets.iter().map(|s| squeeze(s)).collect();
        let mut at = sets + (packed.len() + 1) * 4;
        for p in &packed {
            w.extend((at as u32).to_le_bytes());
            at += p.len();
        }
        w.extend((at as u32).to_le_bytes());
        w.extend(packed.concat());
        w.resize(w.len().next_multiple_of(16), 0);
        w
    }

    pub fn read(d: &[u8]) -> Result<Room, String> {
        let bytes = |at: usize, n: usize| at.checked_add(n).and_then(|e| d.get(at..e)).ok_or_else(|| format!("file ends before byte {at}+{n}"));
        let u = |at: usize| bytes(at, 4).map(|b| u32::from_le_bytes(b.try_into().unwrap()));
        let f = |at: usize| u(at).map(f32::from_bits);
        let f3 = |at: usize| Ok::<_, String>([f(at)?, f(at + 4)?, f(at + 8)?]);
        if bytes(0, 4)? != MAGIC || u(4)? != VERSION {
            return Err("not a version 3 room".into());
        }
        if !d.len().is_multiple_of(16) {
            return Err("cut short: every part is filled up to 16 bytes".into());
        }
        let [nt, nb, nv, ot, ob, packets] = [u(8)?, u(12)?, u(16)?, u(20)?, u(24)?, u(PACKETS_AT)?].map(|v| v as usize);
        // Checked first, so that a broken count cannot ask for gigabytes.
        for (at, n, size) in [(ot, nt, TEXTURE), (ob, nb, BATCH), (packets, 0, 1)] {
            bytes(at, n.checked_mul(size).ok_or("count too large")?)?;
        }
        let back = bytes(56, 3)?;
        let mut room = Room {
            spawn: f3(32)?,
            yaw: f(44)?,
            id: u(60)?,
            doors: vec![],
            visible: None,
            light: None,
            background: [back[0], back[1], back[2]],
            collision: read_collision(d, u(48)? as usize)?,
            opaque: u(52)?,
            textures: vec![],
            batches: vec![],
            vertices: vec![],
            loose: vec![],
        };
        if room.opaque as usize > nb {
            return Err("more opaque batches than batches".into());
        }
        let (doors, at) = (u(64)? as usize, u(68)? as usize);
        bytes(at, doors.checked_mul(DOOR).ok_or("count too large")?)?;
        for d in (0..doors).map(|i| at + i * DOOR) {
            room.doors.push(Door { at: f3(d)?, target: u(d + 12)?, arrival: f3(d + 16)?, yaw: f(d + 28)? });
        }
        if u(72)? != 0 {
            let at = u(72)? as usize;
            let size = [u(at + 24)?, u(at + 28)?, u(at + 32)?];
            let count = size.iter().try_fold(1u32, |n, s| n.checked_mul(*s)).ok_or("too many places")? as usize;
            let (sets, places, table) = (u(at + 36)? as usize, u(at + 40)? as usize, u(at + 44)? as usize);
            let place = f3(at + 12)?;
            if !place.iter().all(|p| *p > 0.0 && p.is_finite()) {
                return Err("places without a size".into());
            }
            let places: Vec<u16> = bytes(places, count.checked_mul(2).ok_or("too many places")?)?.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).collect();
            bytes(table, sets.checked_mul(4).ok_or("too many sets")?)?;
            let set = |i: usize| {
                let (from, to) = (u(table + i * 4)? as usize, u(table + i * 4 + 4)? as usize);
                unsqueeze(bytes(from, to.checked_sub(from).ok_or("sets out of order")?)?, nb.div_ceil(8)).ok_or_else(|| format!("set {i} is damaged"))
            };
            room.visible = Some(Visible { origin: f3(at)?, place, size, places, sets: (0..sets).map(set).collect::<Result<_, String>>()? });
        }
        if u(LIGHT_AT)? != 0 {
            let at = u(LIGHT_AT)? as usize;
            let size = [u(at + 24)?, u(at + 28)?, u(at + 32)?];
            let count = size.iter().try_fold(1u32, |n, s| n.checked_mul(*s)).and_then(|n| (n as usize).checked_mul(SPOT)).ok_or("too many places")?;
            let spots = bytes(u(at + 36)? as usize, count)?.as_chunks::<SPOT>().0.iter();
            let spots = spots.map(|s| Spot { color: [s[0], s[1], s[2]], flat: s[3], towards: [s[4] as i8, s[5] as i8, s[6] as i8] }).collect();
            room.light = Some(Lights { origin: f3(at)?, cell: f3(at + 12)?, size, spots });
        }
        for t in (0..nt).map(|i| ot + i * TEXTURE) {
            let size = u(t)?;
            let (width, height) = (size & 0xffff, size >> 16);
            let pal = bytes(u(t + 8)? as usize, PALETTE)?;
            let palette = (0..256)
                .map(|i| {
                    let p = &pal[gs_index(i) * 4..][..4];
                    [p[0], p[1], p[2], p[3].saturating_mul(2)]
                })
                .collect();
            let alpha = match u(t + 4)? {
                0 => Alpha::Opaque,
                1 => Alpha::Cutout,
                2 => Alpha::Blend,
                3 => Alpha::Add,
                n => return Err(format!("texture kind {n}")),
            };
            let indices = bytes(u(t + 12)? as usize, (width * height) as usize)?.to_vec();
            room.textures.push(Indexed { width, height, palette, indices, alpha });
        }
        let mut end = packets;
        for b in (0..nb).map(|i| ob + i * BATCH) {
            let ((texture, p), at) = (packet::read(d, b)?, u(b + 4)? as usize);
            if texture as usize >= nt || at < end {
                return Err("batch out of range".into());
            }
            end = at + packet::size(p.places.len());
            let [min, max] = p.bounds();
            room.batches.push(Batch { texture, first: room.vertices.len() as u32, count: p.places.len() as u32, min, max });
            room.vertices.extend(p.corners());
        }
        if room.vertices.len() != nv {
            return Err("not as many corners as the file says".into());
        }
        if let at @ 1.. = u(LOOSE_AT)? as usize {
            let (things, runs) = (u(at)? as usize, u(at + 4)? as usize);
            let short = |b: &[u8], i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
            let things = bytes(at + 8, things.checked_mul(LOOSE).ok_or("count too large")?)?;
            let runs = bytes(at + 8 + things.len(), runs.checked_mul(RUN).ok_or("count too large")?)?;
            for t in things.as_chunks::<LOOSE>().0 {
                let (first, count) = (short(t, 4) as usize, short(t, 6) as usize);
                let of = runs.get(first * RUN..(first + count) * RUN).ok_or("runs out of range")?;
                let runs: Vec<Run> = of.as_chunks::<RUN>().0.iter().map(|r| Run { batch: short(r, 0), from: r[2], count: r[3] }).collect();
                if runs.iter().any(|r| room.batches.get(r.batch as usize).is_none_or(|b| (u32::from(r.from) + u32::from(r.count)) * 3 > b.count)) {
                    return Err("runs out of range".into());
                }
                room.loose.push(Loose { id: u32::from_le_bytes([t[0], t[1], t[2], t[3]]), runs });
            }
        }
        Ok(room)
    }
}

fn read_collision(d: &[u8], at: usize) -> Result<Collision, String> {
    let table = |at: u32, n: u32, size: usize| {
        let at = at as usize;
        (n as usize).checked_mul(size).and_then(|n| at.checked_add(n)).and_then(|end| d.get(at..end)).ok_or("collision table out of range")
    };
    let h: Vec<u32> = table(at as u32, 11, 4)?.as_chunks::<4>().0.iter().map(|b| u32::from_le_bytes(*b)).collect();
    let f = |i: usize| f32::from_bits(h[i]);
    let cells = h[3].checked_mul(h[4]).and_then(|n| n.checked_add(1)).ok_or("collision grid too large")?;
    let starts: Vec<u32> = table(h[6], cells, 4)?.as_chunks::<4>().0.iter().map(|b| u32::from_le_bytes(*b)).collect();
    let indices: Vec<u16> = table(h[7], *starts.last().unwrap_or(&0), 2)?.as_chunks::<2>().0.iter().map(|b| u16::from_le_bytes(*b)).collect();
    if cells < 2 || f(2) <= 0.0 || f(10) <= 0.0 || !starts.is_sorted() || indices.iter().any(|i| u32::from(*i) >= h[5]) {
        return Err("collision grid out of range".into());
    }
    let (origin, step) = ([f(0), f(1), f(9)], f(10));
    let triangles = table(h[8], h[5], SOLID)?
        .as_chunks::<SOLID>()
        .0
        .iter()
        .map(|b| std::array::from_fn(|p| std::array::from_fn(|k| origin[k] + f32::from(u16::from_le_bytes([b[p * 6 + k * 2], b[p * 6 + k * 2 + 1]])) * step)))
        .collect();
    Ok(Collision { origin, step, cell: f(2), size: [h[3], h[4]], starts, indices, triangles })
}

/// As the console has it.
#[must_use]
pub fn spot(s: &Spot) -> [u8; SPOT] {
    let [r, g, b] = s.color;
    let [x, y, z] = s.towards.map(|v| v as u8);
    [r, g, b, s.flat, x, y, z, 0]
}

pub(crate) fn floats(w: &mut Vec<u8>, v: &[f32]) {
    w.extend(v.iter().flat_map(|f| f.to_le_bytes()));
}

/// Interleave three 10-bit numbers.
fn morton(p: [u32; 3]) -> u32 {
    (0..10).fold(0, |m, bit| (0..3).fold(m, |m, i| m | ((p[i] >> bit) & 1) << (bit * 3 + i)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Image, Point};

    fn sample() -> Room {
        let tex = Image::from_fn(16, 8, |x, y| [x as u8 * 9, y as u8 * 30, 50, if x < 3 { 0 } else { 255 }]);
        let mut m = Mesh::default();
        for i in 0..100u32 {
            for c in 0..3u32 {
                let position = [i as f32, (c % 2) as f32, (c / 2) as f32];
                m.points.push(Point { position, normal: [0.0; 3], uv: [0.5, c as f32], color: [1.0, 0.5, 9.0] });
            }
            m.triangles.push([i * 3, i * 3 + 1, i * 3 + 2]);
        }
        let glass = Mesh { texture: 0, ..m.clone() };
        m.texture = 1;
        let solid: Vec<_> = m.triangles.iter().map(|t| t.map(|i| m.points[i as usize].position)).collect();
        let mut r = Room::build([1.0, 2.0, 3.0], 0.5, vec![tex.index(Alpha::Blend), tex.index(Alpha::Cutout)], &[glass, m], Collision::build(&solid).unwrap());
        r.id = 77;
        r.doors = vec![Door { at: [1.0, 2.0, 3.0], target: 5, arrival: [4.0, 5.0, 6.0], yaw: 0.5 }; 2];
        r.visible = Some(crate::visible::find(&r));
        r.light = Some(Lights::over(&solid, |p, n| [0.5 + 0.2 * n[0], p[0] * 0.01, 0.1]));
        r.rounded()
    }

    #[test]
    fn round_trip() {
        let r = sample();
        assert_eq!(r.triangles(), 200);
        assert_eq!((r.batches.len(), r.opaque, r.batches[0].texture), (10, 5, 1));
        assert_eq!(r.vertices[0].color, [128, 64, 255, 128]);
        assert_eq!(Room::read(&r.write()).unwrap(), r);
    }

    #[test]
    fn each_triangle_of_a_loose_thing_is_in_its_runs() {
        let none = sample();
        let textures = none.textures.clone();
        // Three things amid the others' triangles, one of them with two pictures.
        let sheet = |texture: usize, from: u32, step: u32| {
            let mut m = Mesh { texture, ..Default::default() };
            for i in (from..100).step_by(step as usize) {
                let n = m.points.len() as u32;
                m.points.extend([[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]].map(|p| Point { position: [i as f32, p[0], p[1] + from as f32], normal: [0.0; 3], uv: [0.0; 2], color: [1.0; 3] }));
                m.triangles.push([n, n + 1, n + 2]);
            }
            m
        };
        let meshes = [sheet(0, 0, 1), sheet(0, 3, 7), sheet(1, 0, 2), sheet(1, 3, 7), sheet(1, 5, 30)];
        let r = Room::build_loose([0.0; 3], 0.0, textures.clone(), &meshes, &[0, 9, 0, 9, 4], Collision::build(&[]).unwrap()).rounded();
        assert_eq!(Room::read(&r.write()).unwrap(), r);
        assert_eq!(r.loose.iter().map(|l| l.id).collect::<Vec<_>>(), [4, 9]);
        for (l, of) in r.loose.iter().zip([vec![4], vec![1, 3]]) {
            let mut there: Vec<_> = l.runs.iter().flat_map(|u| { let b = &r.batches[u.batch as usize]; r.vertices[(b.first + u32::from(u.from) * 3) as usize..][..usize::from(u.count) * 3].iter().map(|v| (b.texture, v.position.map(f32::to_bits))) }).collect();
            let mut own: Vec<_> = of.into_iter().flat_map(|i: usize| meshes[i].points.iter().map(move |p| (i, p))).map(|(i, p)| (meshes[i].texture as u32, p.position.map(f32::to_bits))).collect();
            (there.sort_unstable(), own.sort_unstable());
            assert_eq!(there, own);
            assert!(l.runs.windows(2).all(|w| w[0].batch != w[1].batch), "one run in a batch");
        }
        // Without owners the same triangles are in the same batches.
        let plain = Room::build([0.0; 3], 0.0, textures, &meshes, Collision::build(&[]).unwrap()).rounded();
        assert_eq!(plain.batches, r.batches);
    }

    #[test]
    fn what_adds_comes_last() {
        let tex = Image::from_fn(8, 8, |_, _| [90, 80, 70, 60]);
        let point = |x: f32, y: f32| Point { position: [x, y, 0.0], normal: [0.0; 3], uv: [0.0; 2], color: [1.0; 3] };
        let mesh = |texture| Mesh { texture, points: vec![point(0.0, 0.0), point(1.0, 0.0), point(0.0, 1.0)], triangles: vec![[0, 1, 2]] };
        let kinds = [Alpha::Add, Alpha::Blend, Alpha::Opaque, Alpha::Cutout];
        let meshes: Vec<Mesh> = (0..4).map(mesh).collect();
        let r = Room::build([0.0; 3], 0.0, kinds.map(|k| tex.index(k)).to_vec(), &meshes, Collision::build(&[]).unwrap()).rounded();
        assert_eq!(r.batches.iter().map(|b| b.texture).collect::<Vec<_>>(), [2, 3, 1, 0]);
        assert_eq!(r.opaque, 2);
        assert_eq!(r.textures[0].palette[r.textures[0].indices[0] as usize], [90, 80, 70, 60]);
        assert_eq!(Room::read(&r.write()).unwrap(), r);
    }

    #[test]
    fn damaged_files_are_errors() {
        let d = sample().write();
        for n in (0..d.len()).step_by(37) {
            assert!(Room::read(&d[..n]).is_err());
        }
        let grid = u32::from_le_bytes(d[48..52].try_into().unwrap()) as usize;
        for at in (4..32).step_by(4).chain([48, 52]).chain((grid + 12..grid + 36).step_by(4)) {
            let mut bad = d.clone();
            bad[at..at + 4].fill(0xff);
            assert!(Room::read(&bad).is_err(), "field at {at}");
        }
    }

    #[test]
    fn palette_order_is_its_own_inverse() {
        assert!((0..256).all(|i| gs_index(gs_index(i)) == i));
        assert_eq!([gs_index(7), gs_index(8), gs_index(16), gs_index(24)], [7, 16, 8, 24]);
    }
}
