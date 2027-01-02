//! One mesh file: its shapes with their materials, what is solid of it, and how it hangs on a skeleton.
//! What the files hold is described in NVForever's docs/spec-notes/nif.md and actors.md.

use crate::solid::{self, Triangle};
use crate::{Game, Transform};
use fnv_collide::shape::CollisionObject;
use fnv_nif::scene::{self, mesh_data, scene_objects, triangle_count, Decoded, SceneObject};
use fnv_nif::value::{Struct, Value};
use fnv_nif::NifFile;
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct Model {
    /// All that can be seen, in the order of the file. Nothing that is hidden or only for the editor.
    pub shapes: Vec<Shape>,
    /// The root's own transform. A placed thing's replaces it; a worn thing's does not.
    pub root: Transform,
    /// The bone that the file names for shapes without a skin.
    pub bone: Option<String>,
    /// Colour of the light in the file, 0 to 1 and more.
    pub lamp: Option<[f32; 3]>,
    /// Fires, smoke and the like that hang on it: the number of each, and where, in the root's frame.
    pub adds: Vec<(i32, [f32; 3])>,
    solids: Vec<CollisionObject>,
}

#[derive(Default)]
pub struct Shape {
    pub name: String,
    pub material: Material,
    /// In the shape's own frame.
    pub positions: Vec<[f32; 3]>,
    /// As many as positions, or none; so are the two below.
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    /// As stored, which is not always a number.
    pub colors: Vec<[f32; 4]>,
    /// Every corner is one of the positions.
    pub triangles: Vec<[u32; 3]>,
    /// Triangles as the file counts them: with those that only join strips, about as many again.
    pub counted: usize,
    /// The shape's own transform, then those of the nodes above it, with their names. The root is left out, so
    /// there is none when the shape is the root itself.
    pub path: Vec<(String, Transform)>,
    pub skin: Option<Skin>,
}

/// How a shape hangs on bones.
pub struct Skin {
    /// Bones by name with what takes a position into each, and for each position its bones and their shares.
    /// `None` when that cannot be read.
    pub holds: Option<(Vec<(String, Transform)>, Vec<Vec<(usize, f32)>>)>,
    /// The whole shape only closes the stump of a lost limb.
    pub stump: bool,
    /// The triangles that do, corners in rising order.
    pub stumps: HashSet<[u32; 3]>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Material {
    pub texture: Option<String>,
    /// Drawn as it is, whatever light there is.
    pub unlit: bool,
    /// Its own light comes from elsewhere ([`crate::Placed::lit`]).
    pub elsewhere: bool,
    /// Drawn as skin, so it takes the wearer's.
    pub skin: bool,
    /// Drawn as hair: its colours are a mask.
    pub hair: bool,
    /// The alpha of its colours counts.
    pub fades: bool,
    /// How it is mixed with what is behind it, if it is.
    pub blend: Option<Blend>,
    /// Left out where the texture's alpha is low.
    pub test: bool,
    /// Light of its own that is added to what falls on it, 0 to 1 and more; for what is drawn without light, the colour of it.
    pub shine: [f32; 3],
    /// Only where this picture is bright.
    pub glow: Option<String>,
    /// What it reflects of its surroundings.
    pub mirror: Option<Mirror>,
    /// How much of it is missing as a whole, 0 to 1, where it is mixed or tested: 1 for what only an animation makes visible.
    pub faded: f32,
    /// The picture of its bumps.
    pub relief: Option<String>,
}

/// Metal and glass: a picture of surroundings is added where another one is bright, or where its alpha is, and so much of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Mirror {
    pub around: String,
    pub mask: String,
    pub alpha: bool,
    pub scale: f32,
}

/// What the colour itself and the one behind it are multiplied by before they are added.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Blend {
    pub source: Factor,
    pub behind: Factor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Factor {
    One,
    /// A colour or what is left of it to 1.
    Color,
    /// An alpha, or nothing.
    Alpha,
}

impl Game {
    pub fn model(&self, path: &str) -> Result<Model, String> {
        read(&self.bytes(path)?, &self.meshes)
    }
}

impl Model {
    /// What stops one who walks, in the root's frame.
    pub fn collision(&self) -> Vec<Triangle> {
        self.made_of().into_iter().map(|t| t.0).collect()
    }

    /// The same, each with the code of its material (`floor_name` and `material` say what that is).
    pub fn made_of(&self) -> Vec<(Triangle, Option<u32>)> {
        self.solids.iter().flat_map(solid::triangles).collect()
    }
}

fn read(data: &[u8], schema: &fnv_nif::Schema) -> Result<Model, String> {
    let file = NifFile::parse(data, Some(schema)).map_err(|e| e.to_string())?;
    let dec = Decoded::new(&file, data, schema);
    let objects = scene_objects(&file, &dec);
    let by_block: HashMap<usize, &SceneObject> = objects.iter().map(|o| (o.block, o)).collect();
    let root = objects.iter().find(|o| o.parent.is_none());
    Ok(Model {
        shapes: objects.iter().filter(|o| !o.is_node).filter_map(|o| shape(&dec, o, &by_block)).collect(),
        root: root.map_or(Transform::IDENTITY, |r| Transform::from_file(r.transform)),
        bone: root.and_then(|r| bone(&dec, r.block)),
        lamp: file.blocks.iter().enumerate().filter(|(_, b)| matches!(b.type_name.as_str(), "NiPointLight" | "NiSpotLight")).find_map(|(i, _)| lamp(dec.blocks[i].as_ref().ok()?)),
        adds: objects.iter().filter(|o| o.is_node).filter_map(|o| add(&dec, o, &by_block)).collect(),
        solids: fnv_collide::nif::collision_objects(&file, &dec).0,
    })
}

fn add(dec: &Decoded, o: &SceneObject, by_block: &HashMap<usize, &SceneObject>) -> Option<(i32, [f32; 3])> {
    let name = o.name.as_deref()?.to_ascii_lowercase();
    let number = name.strip_prefix("addonnode")?.parse().ok()?;
    let chain = ancestry(o, by_block);
    if chain.iter().any(|o| hidden(dec, o.block)) {
        return None;
    }
    Some((number, chain[..chain.len() - 1].iter().fold([0.0; 3], |p, o| Transform::from_file(o.transform).place(p))))
}

fn shape(dec: &Decoded, o: &SceneObject, by_block: &HashMap<usize, &SceneObject>) -> Option<Shape> {
    let chain = ancestry(o, by_block);
    if chain.iter().any(|o| hidden(dec, o.block)) {
        return None;
    }
    let s = dec.get(i32::try_from(o.block).ok()?)?;
    let geometry = dec.get(s.block_ref("data")?)?;
    let m = mesh_data(geometry);
    let n = m.positions.len();
    let name = |o: &SceneObject| o.name.clone().unwrap_or_default();
    Some(Shape {
        name: name(o),
        material: material(dec, &chain),
        normals: if m.normals.len() == n { m.normals } else { vec![] },
        uvs: m.uv_sets.into_iter().next().filter(|u| u.len() == n).unwrap_or_default(),
        colors: if m.colors.len() == n { m.colors } else { vec![] },
        triangles: m.triangles.into_iter().filter(|t| t.iter().all(|&i| (i as usize) < n)).collect(),
        counted: triangle_count(geometry),
        path: chain[..chain.len() - 1].iter().map(|o| (name(o), Transform::from_file(o.transform))).collect(),
        skin: s.block_ref("skin_instance").filter(|r| *r >= 0).map(|r| skin(dec, r, by_block, n)),
        positions: m.positions,
    })
}

/// The shape, then its parents up to the root.
fn ancestry<'a>(o: &'a SceneObject, by_block: &HashMap<usize, &'a SceneObject>) -> Vec<&'a SceneObject> {
    let mut chain = vec![o];
    // A broken file can go round in circles.
    while let Some(p) = chain[chain.len() - 1].parent.and_then(|p| by_block.get(&p)).filter(|p| chain.iter().all(|c| c.block != p.block)) {
        chain.push(p);
    }
    chain
}

fn hidden(dec: &Decoded, block: usize) -> bool {
    let Ok(s) = &dec.blocks[block] else { return false };
    let editor = s.text("name").is_some_and(|n| n.to_ascii_lowercase().starts_with("editormarker"));
    editor || s.int("flags").unwrap_or(0) & 1 != 0
}

/// What the shape and its parents say about how it is drawn; the nearest that says something counts.
fn material(dec: &Decoded, chain: &[&SceneObject]) -> Material {
    let properties = || chain.iter().filter_map(|o| dec.blocks[o.block].as_ref().ok()).flat_map(|s| s.refs("properties").unwrap_or_default()).copied();
    let mut out = Material::default();
    let shaders = properties().filter(|&r| dec.is_a(r as usize, "BSShaderProperty")).filter_map(|r| Some((r, dec.get(r)?)));
    // One without a texture does not hide one further up that has one.
    for (i, (r, p)) in shaders.enumerate() {
        let texture = match p.block_ref("texture_set").and_then(|t| dec.get(t)) {
            Some(set) => set.list("textures").and_then(|l| l.first()).and_then(|v| v.to_json().as_str().map(str::to_owned)),
            None => p.text("file_name").map(str::to_owned),
        };
        let texture = texture.filter(|t| !t.trim().is_empty()).map(|t| fnv_vfs::texture_path(&t));
        if i > 0 && texture.is_none() {
            continue;
        }
        let flag = |bit: u32| p.int("shader_flags").unwrap_or(0) >> bit & 1 != 0;
        // On faces and hair the third picture is something else.
        let third = p.block_ref("texture_set").and_then(|t| dec.get(t)).filter(|_| !flag(10) && !flag(18)).and_then(|s| s.list("textures")?.get(2)?.to_json().as_str().map(str::to_owned));
        out.glow = third.filter(|t| !t.trim().is_empty()).map(|t| fnv_vfs::texture_path(&t));
        out.unlit = dec.is_a(r as usize, "BSShaderNoLightingProperty");
        let slot = |i: usize| {
            let path = p.block_ref("texture_set").and_then(|t| dec.get(t))?.list("textures")?.get(i)?.to_json().as_str().map(str::to_owned)?;
            (!path.trim().is_empty()).then(|| fnv_vfs::texture_path(&path))
        };
        // Environment_Mapping. Without a mask the alpha of the picture of its bumps is one.
        let scale = p.float("environment_map_scale").unwrap_or(1.0);
        let masked = || slot(5).map(|m| (m, false)).or_else(|| Some((slot(1)?, true)));
        out.mirror = slot(4).filter(|_| flag(7) && !out.unlit && scale > 0.0).zip(masked()).map(|(around, (mask, alpha))| Mirror { around, mask, alpha, scale });
        out.relief = slot(1);
        out.skin = p.int("shader_type") == Some(14);
        out.hair = flag(18);
        out.elsewhere = flag(29); // External_Emittance
        out.fades = flag(3) || flag(19); // Vertex_Alpha, Dynamic_Alpha
        out.texture = texture;
        if out.texture.is_some() {
            break;
        }
    }
    let own = properties().find(|&r| r >= 0 && dec.is_a(r as usize, "NiMaterialProperty")).and_then(|r| dec.get(r));
    out.faded = 1.0 - own.and_then(|m| m.float("alpha")).unwrap_or(1.0).clamp(0.0, 1.0);
    let strength = own.and_then(|m| m.float("emissive_mult")).unwrap_or(1.0);
    if let Some(c) = own.and_then(|m| m.floats("emissive_color")).filter(|c| c.len() >= 3) {
        out.shine = std::array::from_fn(|i| (c[i] * strength).max(0.0));
    }
    let alpha = properties().find(|&r| r >= 0 && dec.is_a(r as usize, "NiAlphaProperty"));
    (out.blend, out.test) = alpha_flags(alpha.and_then(|r| dec.get(r)).and_then(|p| p.int("flags")).unwrap_or(0) as i64);
    out
}

/// Bit 0 blends, bits 1 to 4 are the source factor, 5 to 8 the destination factor, bit 9 tests.
fn alpha_flags(flags: i64) -> (Option<Blend>, bool) {
    let factor = |v: i64| match v & 15 {
        0 => Factor::One,
        2..=5 => Factor::Color,
        _ => Factor::Alpha,
    };
    ((flags & 1 != 0).then(|| Blend { source: factor(flags >> 1), behind: factor(flags >> 5) }), flags >> 9 & 1 != 0)
}

fn lamp(s: &Struct) -> Option<[f32; 3]> {
    let c = s.floats("diffuse_color").filter(|c| c.len() >= 3)?;
    let dimmer = s.float("dimmer").unwrap_or(1.0);
    Some([c[0] * dimmer, c[1] * dimmer, c[2] * dimmer])
}

/// "Prn" among the root's extra data.
fn bone(dec: &Decoded, root: usize) -> Option<String> {
    let extra = dec.blocks[root].as_ref().ok()?.refs("extra_data").unwrap_or_default();
    extra.iter().filter_map(|&e| dec.get(e)).find(|x| x.text("name").is_some_and(|n| n.eq_ignore_ascii_case("Prn")))?.text("string_data").map(str::to_owned)
}

fn structs<'a>(s: &'a Struct, name: &str) -> impl Iterator<Item = &'a Struct> {
    s.list(name).unwrap_or_default().iter().filter_map(|v| match v {
        Value::Struct(s) => Some(s),
        _ => None,
    })
}

fn skin(dec: &Decoded, at: i32, by_block: &HashMap<usize, &SceneObject>, positions: usize) -> Skin {
    let Some(s) = dec.get(at) else { return Skin { holds: None, stump: false, stumps: HashSet::new() } };
    let parts: Vec<&Struct> = structs(s, "partitions").collect();
    let shown = |p: &Struct| p.int("part_flag").unwrap_or(1) & 1 != 0;
    Skin { holds: holds(dec, s, by_block, positions), stump: !parts.is_empty() && !parts.iter().any(|p| shown(p)), stumps: stumps(dec, s, &parts, shown) }
}

/// Parts numbered from 100 to 299 are the caps of stumps.
fn stumps(dec: &Decoded, skin: &Struct, parts: &[&Struct], shown: impl Fn(&Struct) -> bool) -> HashSet<[u32; 3]> {
    let mut out = HashSet::new();
    let Some(data) = skin.block_ref("skin_partition").and_then(|r| dec.get(r)) else { return out };
    let sorted = |mut t: [u32; 3]| {
        t.sort_unstable();
        t
    };
    for (p, tables) in parts.iter().zip(structs(data, "partitions")) {
        if shown(p) || !(100..300).contains(&p.int("body_part").unwrap_or(0)) {
            continue;
        }
        let map = tables.ints("vertex_map").map(<[i64]>::to_vec).unwrap_or_default();
        let vertex = |i: i64| if map.is_empty() { i as u32 } else { map.get(i as usize).map_or(u32::MAX, |v| *v as u32) };
        for t in tables.ints("triangles").unwrap_or_default().as_chunks::<3>().0 {
            out.insert(sorted(t.map(vertex)));
        }
        for strip in tables.list("strips").unwrap_or_default() {
            if let Value::IntList(strip) = strip {
                out.extend(strip.windows(3).map(|w| sorted([vertex(w[0]), vertex(w[1]), vertex(w[2])])));
            }
        }
    }
    out
}

#[allow(clippy::type_complexity)]
fn holds(dec: &Decoded, skin: &Struct, by_block: &HashMap<usize, &SceneObject>, positions: usize) -> Option<(Vec<(String, Transform)>, Vec<Vec<(usize, f32)>>)> {
    let names = skin.refs("bones")?.iter().map(|&b| by_block.get(&usize::try_from(b).ok()?)?.name.clone());
    let data = skin.block_ref("data").and_then(|r| dec.get(r))?;
    let mut shares = vec![vec![]; positions];
    let mut into = vec![];
    for (b, bone) in structs(data, "bone_list").enumerate() {
        into.push(scene::Transform::from_struct(bone.strukt("skin_transform")?).map(Transform::from_file).filter(Transform::is_finite)?);
        for w in structs(bone, "vertex_weights") {
            let (i, share) = (w.int("index")? as usize, w.float("weight")?);
            if share > 0.0 && share.is_finite() && i < positions {
                shares[i].push((b, share));
            }
        }
    }
    let bones = names.collect::<Option<Vec<_>>>()?.into_iter().zip(into).collect();
    Some((bones, shares))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn alpha_flags_say_how_to_draw() {
        let blend = |source, behind| Some(Blend { source, behind });
        assert_eq!(alpha_flags(0), (None, false));
        assert_eq!(alpha_flags(0x12EC), (None, true));
        assert_eq!(alpha_flags(0x12ED), (blend(Factor::Alpha, Factor::Alpha), true));
        assert_eq!(alpha_flags(0x000D), (blend(Factor::Alpha, Factor::One), false));
        assert_eq!(alpha_flags(0x0001), (blend(Factor::One, Factor::One), false));
        assert_eq!(alpha_flags(1 | 1 << 1 | 2 << 5), (blend(Factor::Alpha, Factor::Color), false));
    }
}
