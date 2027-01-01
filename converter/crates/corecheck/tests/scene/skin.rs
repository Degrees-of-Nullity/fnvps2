//! Actor files made here byte by byte from format/actor.md, and where their points should be, in double precision.

use super::*;

/// A point's share on a bone, and its place in it.
pub type Hold = (usize, f32, V3);
#[derive(Clone, Default)]
pub struct Skin {
    /// The parent, which comes earlier, and the place in it.
    pub bones: Vec<(Option<usize>, V3)>,
    /// One hold, or two whose shares make 1.
    pub points: Vec<Vec<Hold>>,
    /// Texture, points, colour. Neighbours with the same texture share a batch.
    pub triangles: Vec<(u32, [usize; 3], [u8; 3])>,
    pub textures: usize,
    /// For each point, times 127, in its first bone. What is missing is zero.
    pub normals: Vec<[i8; 3]>,
}

/// Every corner has texture coordinates of its own.
pub fn uv_of(corner: usize) -> [f32; 2] {
    [corner as f32, -(corner as f32)]
}

impl Skin {
    /// A tree of bones with points around them, triangles between points that are near each other in the list.
    pub fn random(r: &mut Random, triangles: usize, first_name: usize) -> Skin {
        let count = 2 + r.below(12) as usize;
        let bones: Vec<_> = (0..count).map(|i| (if i == 0 { None } else { Some(r.below(i as u32) as usize) }, r.point(if i == 0 { 60.0 } else { 25.0 }))).collect();
        let points: Vec<Vec<Hold>> = (0..triangles + 2)
            .map(|_| {
                let a = (r.below(count as u32) as usize, 1.0, r.point(12.0));
                match bones[a.0].0 {
                    Some(parent) if r.below(2) == 0 => {
                        let share = 0.1 + r.unit() * 0.8;
                        vec![(a.0, share, a.2), (parent, 1.0 - share, r.point(12.0))]
                    }
                    _ => vec![a],
                }
            })
            .collect();
        let triangles = (0..triangles).map(|i| ((i * 3 / triangles) as u32, [i, i + 1, i + 2], name(first_name + i))).collect();
        let normals = (0..points.len()).map(|_| { let n = r.point(1.0); let l = dot(n, n).sqrt().max(1e-3) as f32; n.map(|v| (v / l * 127.0).round() as i8) }).collect();
        Skin { bones, points, triangles, textures: 3, normals }
    }

    pub fn write(&self) -> Vec<u8> {
        let mut w: Vec<u8> = vec![0; 96];
        let mut set: Vec<(usize, u32)> = vec![];
        fn table(w: &mut Vec<u8>, set: &mut Vec<(usize, u32)>, field: usize) {
            w.resize(w.len().next_multiple_of(16), 0);
            set.push((field, w.len() as u32));
        }
        let words = |w: &mut Vec<u8>, v: &[u32]| v.iter().for_each(|v| w.extend(v.to_le_bytes()));
        w[..4].copy_from_slice(b"ACTR");
        table(&mut w, &mut set, 40);
        // All textures share one picture.
        let picture = (w.len() + self.textures * 16) as u32;
        for _ in 0..self.textures {
            words(&mut w, &[8 | 8 << 16, 0, picture, picture + 1024]);
        }
        w.resize(w.len() + 1024 + 64, 7);
        table(&mut w, &mut set, 44);
        let (mut batches, mut first) = (0, 0);
        for group in self.triangles.chunk_by(|a, b| a.0 == b.0) {
            for b in group.chunks(24) {
                words(&mut w, &[group[0].0, first, b.len() as u32 * 3, 0]);
                first += b.len() as u32 * 3;
                batches += 1;
            }
        }
        table(&mut w, &mut set, 48);
        for i in 0..self.triangles.len() * 3 {
            let [r, g, b] = self.triangles[i / 3].2;
            words(&mut w, &uv_of(i).map(f32::to_bits));
            w.extend([r, g, b, 128]);
        }
        table(&mut w, &mut set, 52);
        self.triangles.iter().flat_map(|t| t.1).for_each(|p| w.extend((p as u16).to_le_bytes()));
        table(&mut w, &mut set, 56);
        for (_, share, at) in self.points.iter().flatten() {
            words(&mut w, &[at[0] * share, at[1] * share, at[2] * share, *share].map(f32::to_bits));
        }
        table(&mut w, &mut set, 60);
        for p in &self.points {
            w.extend([p[0].0 as u8, p.get(1).map_or(255, |h| h.0 as u8), 1, 0]);
        }
        table(&mut w, &mut set, 84);
        for i in 0..self.points.len() {
            let [x, y, z] = self.normals.get(i).copied().unwrap_or_default().map(|v| v as u8);
            w.extend([x, y, z, 0]);
        }
        table(&mut w, &mut set, 64);
        for (parent, at) in &self.bones {
            words(&mut w, &[parent.map_or(u32::MAX, |p| p as u32), 0, at[0].to_bits(), at[1].to_bits(), at[2].to_bits(), 0, 0, 0]);
        }
        table(&mut w, &mut set, 68);
        let holds = self.points.iter().map(Vec::len).sum::<usize>();
        let counts = [self.textures, batches, self.triangles.len() * 3, self.points.len(), holds, self.points.len(), self.bones.len(), 0];
        set.extend(counts.iter().enumerate().map(|(i, n)| (8 + i * 4, *n as u32)));
        set.extend([(4, 3), (72, 500f32.to_bits()), (76, 100f32.to_bits())]);
        set.into_iter().for_each(|(at, v)| w[at..at + 4].copy_from_slice(&v.to_le_bytes()));
        w
    }

    /// Every bone turned any way.
    pub fn pose(&self, r: &mut Random) -> Vec<Joint> {
        self.bones
            .iter()
            .map(|(_, at)| {
                let q: [f32; 4] = loop {
                    let q: [f32; 4] = std::array::from_fn(|_| r.around(1.0));
                    if q.iter().map(|v| v * v).sum::<f32>() > 0.1 {
                        break q;
                    }
                };
                let long = q.iter().map(|v| v * v).sum::<f32>().sqrt();
                Joint { turn: q.map(|v| v / long), at: [at[0], at[1], at[2], 1.0] }
            })
            .collect()
    }

    /// The triangles in the room.
    pub fn stands(&self, pose: &[Joint], feet: V3, yaw: f32) -> Vec<[[f64; 3]; 3]> {
        let (s, c) = f64::from(yaw).sin_cos();
        let feet = feet.map(f64::from);
        // Follows a place from its bone to the room.
        let follow = |bone: usize, at: V3| {
            let (mut p, mut next) = (at.map(f64::from), Some(bone));
            while let Some(b) = next {
                let [x, y, z, w] = pose[b].turn.map(f64::from);
                let v = p;
                let cross = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
                let t = cross([x, y, z], v).map(|v| v * 2.0);
                let u = cross([x, y, z], t);
                p = std::array::from_fn(|i| v[i] + w * t[i] + u[i] + f64::from(pose[b].at[i]));
                next = self.bones[b].0;
            }
            [feet[0] + c * p[0] - s * p[1], feet[1] + s * p[0] + c * p[1], feet[2] + p[2]]
        };
        let points: Vec<[f64; 3]> = self
            .points
            .iter()
            .map(|holds| {
                let parts: Vec<_> = holds.iter().map(|(bone, share, at)| follow(*bone, *at).map(|v| v * f64::from(*share))).collect();
                std::array::from_fn(|i| parts.iter().map(|p| p[i]).sum())
            })
            .collect();
        self.triangles.iter().map(|t| t.1.map(|p| points[p])).collect()
    }
}
