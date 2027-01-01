//! The shapes of one body part file: what is drawn, and how it hangs on the skeleton.
//! What the files hold is described in NVForever's docs/spec-notes/actors.md and nif.md.

use crate::maths::{cross, length, sub, V3};
use gamedata::{turn, Factor, Model, Skeleton, Transform};
use std::collections::HashMap;

/// How much of a vertex hangs on a bone of the skeleton, and its place there.
pub type Holds = Vec<(usize, f32, V3)>;

/// A shape that is drawn.
pub struct Shape {
    /// Its number in the file.
    pub number: usize,
    pub cutout: bool,
    pub unlit: bool,
    pub shine: [f32; 3],
    pub glow: Option<String>,
    pub positions: Vec<V3>,
    pub normals: Vec<V3>,
    pub uvs: Vec<[f32; 2]>,
    pub colors: Vec<V3>,
    pub triangles: Vec<[u32; 3]>,
    /// Packed `ActorBatch::zero` severing tags parallel to `triangles` (`0` = torso/stump/default).
    pub tags: Vec<u32>,
    /// The bones, by their name here, with what takes a vertex into each.
    bones: Vec<(String, Transform)>,
    weights: Vec<Vec<(usize, f32)>>,
    /// For a shape without a skin: its place below the root, and the nodes between, nearest first.
    own: Transform,
    above: Vec<(String, Transform)>,
}

pub struct PartFile {
    pub model: Model,
    pub shapes: Vec<Shape>,
    /// Shapes left out because they blend with what is behind them in a way that cannot be shown.
    pub blended: usize,
}

const HEAD: &str = "Bip01 Head";

pub fn read(model: Model) -> Result<PartFile, String> {
    read_with_tags(model, &[], false)
}

/// Reads a body part's shapes with per-triangle `ActorBatch::zero` severing tags from `Game::shape_part_tags()`.
/// When `keep_caps` is true, hidden `101..=113` / `201..=213` cap partitions are retained for severing (law 21.33).
pub fn read_with_tags(model: Model, part_tags: &[HashMap<[u32; 3], u32>], keep_caps: bool) -> Result<PartFile, String> {
    const CAP_BITS: u32 = (1 << 3) | (1 << 4);
    let (mut shapes, mut blended) = (vec![], 0);
    for (number, s) in model.shapes.iter().enumerate() {
        let whole_cap = s.skin.as_ref().is_some_and(|s| s.stump);
        if whole_cap && !keep_caps {
            continue;
        }
        let m = &s.material;
        if (m.test || m.blend.is_some()) && m.faded >= 0.99 {
            blended += 1;
            continue;
        }
        if !m.test && m.blend.is_some_and(|b| b.behind == Factor::One || b.source == Factor::Color || b.behind == Factor::Color) {
            blended += 1;
            continue;
        }
        let map = part_tags.get(number);
        let mut triangles = Vec::new();
        let mut tags = Vec::new();
        for &t in &s.triangles {
            let mut key = t;
            key.sort_unstable();
            let in_stumps = s.skin.as_ref().is_some_and(|sk| sk.stumps.contains(&key));
            let tag = map.and_then(|m| m.get(&key).copied()).unwrap_or(0);
            if in_stumps && (!keep_caps || tag & CAP_BITS == 0) {
                continue;
            }
            if whole_cap && tag & CAP_BITS == 0 {
                continue;
            }
            triangles.push(t);
            tags.push(tag);
        }
        if s.uvs.is_empty() || triangles.is_empty() || s.positions.iter().flatten().chain(s.uvs.as_flattened()).any(|v| !v.is_finite()) {
            continue;
        }
        let normals = if s.normals.is_empty() { smooth(&s.positions, &triangles) } else { s.normals.clone() };
        let colors = if s.colors.is_empty() || m.hair {
            vec![[1.0; 3]; s.positions.len()]
        } else {
            s.colors.iter().map(|c| [c[0], c[1], c[2]].map(|v| if v.is_finite() { v.clamp(0.0, 1.0).powf(1.0 / 2.2) } else { 1.0 })).collect()
        };
        let (bones, weights) = match &s.skin {
            Some(skin) => skin.holds.clone().ok_or("a skin that cannot be read")?,
            None => Default::default(),
        };
        shapes.push(Shape {
            number, cutout: m.test || m.blend.is_some(), unlit: m.unlit, shine: m.shine, glow: m.glow.clone(),
            positions: s.positions.clone(), normals, uvs: s.uvs.clone(), colors, triangles, tags, bones, weights,
            own: s.path.first().map_or(Transform::IDENTITY, |p| p.1),
            above: s.path.iter().skip(1).cloned().collect(),
        });
    }
    Ok(PartFile { model, shapes, blended })
}

fn smooth(positions: &[V3], triangles: &[[u32; 3]]) -> Vec<V3> {
    let mut sums = vec![[0.0f32; 3]; positions.len()];
    for t in triangles {
        let p = t.map(|i| positions[i as usize]);
        let n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
        t.iter().for_each(|&i| (0..3).for_each(|k| sums[i as usize][k] += n[k]));
    }
    sums.into_iter().map(|n| if length(n) > 1e-9 { n.map(|v| v / length(n)) } else { [0.0, 0.0, 1.0] }).collect()
}

/// Where a shape's vertices hang on the skeleton.
pub struct Hung {
    /// For each vertex; the weights make 1.
    pub holds: Vec<Holds>,
    /// In the pose the files were made in, in the actor's space.
    pub positions: Vec<V3>,
    pub normals: Vec<V3>,
    /// Names of bones that the skeleton does not have.
    pub lost: Vec<String>,
}

impl PartFile {
    /// `moved`: its vertices, when a face has other ones than the file.
    /// `person`: hats, hair and eyes without a skin are in the skeleton's axes, not the head's.
    pub fn hang(&self, shape: &Shape, moved: Option<&[V3]>, skeleton: &Skeleton, person: bool) -> Hung {
        let from = moved.unwrap_or(&shape.positions);
        let mut lost = vec![];
        let n = shape.positions.len();
        let holds: Vec<Holds> = if shape.bones.is_empty() {
            let (bone, at) = self.rigid(shape, skeleton, person);
            from.iter().map(|p| vec![(bone, 1.0, at.place(*p))]).collect()
        } else {
            let known: Vec<Option<usize>> = shape.bones.iter().map(|b| skeleton.find(&b.0)).collect();
            lost.extend(shape.bones.iter().zip(&known).filter(|k| k.1.is_none()).map(|b| b.0 .0.clone()));
            (0..n)
                .map(|v| {
                    let mut h: Holds = shape.weights[v].iter().filter_map(|&(b, w)| Some((known[b]?, w, shape.bones[b].1.place(from[v])))).collect();
                    if h.is_empty() {
                        h.push((0, 1.0, from[v]));
                    }
                    let sum: f32 = h.iter().map(|h| h.1).sum();
                    h.iter_mut().for_each(|h| h.1 /= sum);
                    h
                })
                .collect()
        };
        let positions = holds.iter().map(|h| at(h, &skeleton.bind)).collect();
        let normals = (0..n)
            .map(|v| {
                let mut sum = [0.0f32; 3];
                if shape.bones.is_empty() {
                    let (bone, at) = self.rigid(shape, skeleton, person);
                    sum = turn(&skeleton.bind[bone].after(&at).rotation, shape.normals[v]);
                }
                for &(b, w) in &shape.weights.get(v).cloned().unwrap_or_default() {
                    let Some(s) = skeleton.find(&shape.bones[b].0) else { continue };
                    let n = turn(&skeleton.bind[s].after(&shape.bones[b].1).rotation, shape.normals[v]);
                    (0..3).for_each(|k| sum[k] += n[k] * w);
                }
                if length(sum) > 1e-6 { sum.map(|v| v / length(sum)) } else { [0.0, 0.0, 1.0] }
            })
            .collect();
        Hung { holds, positions, normals, lost }
    }

    fn rigid(&self, shape: &Shape, skeleton: &Skeleton, person: bool) -> (usize, Transform) {
        let mut below = shape.own;
        if !person {
            for (name, t) in &shape.above {
                if let Some(b) = skeleton.find(name) {
                    return (b, below);
                }
                below = t.after(&below);
            }
        } else {
            below = shape.above.iter().fold(below, |b, (_, t)| t.after(&b));
        }
        let name = self.model.bone.as_deref().or(person.then_some(HEAD));
        let Some(bone) = name.and_then(|n| skeleton.find(n)) else { return (0, below) };
        let whole = self.model.root.after(&below);
        if !person || skeleton.names[bone] != HEAD {
            return (bone, whole);
        }
        // On a head: a root that undoes the bone's own turn makes it an ordinary child; otherwise
        // that turn is undone here, unless the shape already lies along the bone's axes.
        let undo = Transform { translation: [0.0; 3], ..skeleton.bind[bone].inverse() };
        let same = undo.rotation.iter().zip(&self.model.root.rotation).all(|(a, b)| (a - b).abs() < 0.02);
        let up = turn(&undo.rotation, [0.0, 0.0, 1.0]);
        let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in shape.positions.iter().map(|p| whole.place(*p)) {
            (0..3).for_each(|k| (low[k], high[k]) = (low[k].min(p[k]), high[k].max(p[k])));
        }
        let middle: V3 = std::array::from_fn(|k| (low[k] + high[k]) / 2.0);
        let along = (0..3).map(|k| middle[k] * up[k]).sum::<f32>() / length(middle).max(1e-6);
        if same || (low[2] <= 0.0 && high[2] >= 0.0 && along >= 0.9) { (bone, whole) } else { (bone, undo.after(&whole)) }
    }
}

/// Where the bones put it.
pub fn at(holds: &Holds, bones: &[Transform]) -> V3 {
    let mut out = [0.0; 3];
    for (b, w, p) in holds {
        let q = bones[*b].place(*p);
        (0..3).for_each(|k| out[k] += q[k] * w);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use gamedata::{Blend, Material, Shape as GameShape};

    fn tri_shape(name: &str, material: Material) -> GameShape {
        GameShape {
            name: name.into(),
            material,
            positions: vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            normals: vec![[0.0, 0.0, 1.0]; 3],
            uvs: vec![[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]],
            colors: vec![],
            triangles: vec![[0, 1, 2]],
            counted: 1,
            path: vec![],
            skin: None,
        }
    }

    #[test]
    fn additive_and_faded_overlays_are_left_out() {
        let screen = tri_shape("Screen01:0", Material { unlit: true, shine: [1.5, 1.5, 1.5], ..Default::default() });
        let glare = tri_shape(
            "Screenreflection01:0",
            Material { blend: Some(Blend { source: Factor::One, behind: Factor::One }), test: false, ..Default::default() },
        );
        let faded = tri_shape(
            "HiddenFade:0",
            Material { blend: Some(Blend { source: Factor::Alpha, behind: Factor::Alpha }), test: false, faded: 1.0, ..Default::default() },
        );
        let mut model = Model::default();
        model.shapes = vec![screen, glare, faded];
        let parsed = read(model).unwrap();
        assert_eq!(parsed.shapes.len(), 1, "only the unlit screen should remain");
        assert_eq!(parsed.shapes[0].number, 0);
        assert_eq!(parsed.blended, 2, "both additive glare and faded overlay must be counted as skipped");
    }
}
