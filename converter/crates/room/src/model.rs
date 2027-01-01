//! Models file, version 2: writing, and reading what was written. Layout in `format/model.md`.

use crate::file::{gs_index, BATCH_VERTICES};
use crate::packet::{self, Packed};
use crate::{Alpha, Indexed, Mesh, Vertex};

/// `parts`: the meshes of each part, in its own space.
#[must_use]
pub fn write(textures: &[Indexed], parts: &[Vec<Mesh>]) -> Vec<u8> {
    write_coarse(textures, parts, &[])
}

/// `instead`: for the first parts the number of another one that is shown from far away; 0: none.
#[must_use]
pub fn write_coarse(textures: &[Indexed], parts: &[Vec<Mesh>], instead: &[u32]) -> Vec<u8> {
    let (mut table, mut batches) = (vec![], Vec::<(u32, Packed)>::new());
    for (n, part) in parts.iter().enumerate() {
        let first = batches.len() as u32;
        let corners: Vec<(u32, Vec<Vertex>)> = part
            .iter()
            .flat_map(|m| m.triangles.chunks(BATCH_VERTICES / 3).map(move |c| (m, c)))
            .map(|(m, chunk)| {
                let corner = |&i: &u32| {
                    let p = &m.points[i as usize];
                    let [r, g, b] = p.color.map(|c| (c * 128.0).round().clamp(0.0, 145.0) as u8);
                    Vertex { position: p.position, uv: p.uv, color: [r, g, b, 128] }
                };
                (m.texture as u32, chunk.as_flattened().iter().map(corner).collect())
            })
            .collect();
        let packed = packet::pack(&corners.iter().map(|c| c.1.as_slice()).collect::<Vec<_>>());
        let reach = packed.iter().flat_map(Packed::corners).map(|v| v.position.iter().map(|v| v * v).sum::<f32>().sqrt()).fold(0.0, f32::max);
        batches.extend(corners.iter().map(|c| c.0).zip(packed));
        for v in [first, batches.len() as u32 - first, reach.to_bits(), instead.get(n).copied().unwrap_or(0)] {
            table.extend(v.to_le_bytes());
        }
    }
    let texture_at = 64;
    let part_at = texture_at + textures.len() * 16;
    let batch_at = part_at + table.len();
    let mut at = batch_at + batches.len() * packet::BATCH;
    let packet_at = at + textures.iter().map(|t| 1024 + t.indices.len().next_multiple_of(16)).sum::<usize>();
    let corners: usize = batches.iter().map(|b| b.1.places.len()).sum();
    let (entries, packets) = packet::write(&batches.iter().map(|(t, p)| (*t, p)).collect::<Vec<_>>(), packet_at);
    let mut w = b"MODL".to_vec();
    for v in [2, textures.len(), parts.len(), batches.len(), corners, texture_at, part_at, batch_at, packet_at] {
        w.extend((v as u32).to_le_bytes());
    }
    w.resize(texture_at, 0);
    for t in textures {
        w.extend((t.width as u16).to_le_bytes());
        w.extend((t.height as u16).to_le_bytes());
        for v in [t.alpha as usize, at, at + 1024] {
            w.extend((v as u32).to_le_bytes());
        }
        at += 1024 + t.indices.len().next_multiple_of(16);
    }
    w.extend(table);
    w.extend(entries);
    for t in textures {
        for i in 0..256 {
            let [r, g, b, a] = t.palette[gs_index(i)];
            w.extend([r, g, b, a.div_ceil(2)]);
        }
        w.extend(&t.indices);
        w.resize(w.len().next_multiple_of(16), 0);
    }
    w.extend(packets);
    w
}

/// The textures of a models file, and for each part its batches: the texture and the corners of each.
#[allow(clippy::type_complexity)]
pub fn read(d: &[u8]) -> Result<(Vec<Indexed>, Vec<Vec<(usize, Vec<Vertex>)>>), String> {
    let bytes = |at: usize, n: usize| at.checked_add(n).and_then(|e| d.get(at..e)).ok_or("a models file ends too early");
    let u = |at: usize| bytes(at, 4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    if bytes(0, 4)? != b"MODL" || u(4)? != 2 {
        return Err("not a version 2 models file".into());
    }
    let (count, parts, texture_at, part_at, batch_at) = (u(8)?, u(12)?, u(24)?, u(28)?, u(32)?);
    let texture = |at: usize| -> Result<Indexed, String> {
        let (width, height) = ((u(at)? & 0xffff) as u32, (u(at)? >> 16) as u32);
        let alpha = [Alpha::Opaque, Alpha::Cutout, Alpha::Blend, Alpha::Add].into_iter().find(|a| matches!(u(at + 4), Ok(k) if k == *a as usize)).ok_or("unknown texture kind")?;
        let colors = bytes(u(at + 8)?, 1024)?;
        let palette = (0..256).map(|i| std::array::from_fn(|k| if k == 3 { colors[gs_index(i) * 4 + 3].saturating_mul(2) } else { colors[gs_index(i) * 4 + k] })).collect();
        Ok(Indexed { width, height, palette, indices: bytes(u(at + 12)?, (width * height) as usize)?.to_vec(), alpha })
    };
    let part = |at: usize| (u(at)?..u(at)? + u(at + 4)?).map(|b| packet::read(d, batch_at + b * packet::BATCH).map(|(t, p)| (t as usize, p.corners()))).collect::<Result<Vec<_>, String>>();
    Ok(((0..count).map(|i| texture(texture_at + i * 16)).collect::<Result<_, _>>()?, (0..parts).map(|i| part(part_at + i * 16)).collect::<Result<_, _>>()?))
}
