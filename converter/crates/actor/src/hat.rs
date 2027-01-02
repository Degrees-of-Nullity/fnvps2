//! Builds player headgear (`MODL` v2, <= 150 triangles) in `Bip01 Head` local space, packing its texture into one
//! `32x16` half of a shared `32x32` 8-bit texture (`2.00 KiB` GS VRAM total even when hat + face item are worn together).

use crate::judge::{Judge, Verdict};
use crate::lining;
use crate::reduce::{Body, Group, Vertex};
use crate::shape;
use gamedata::{turn, Game, Person, Transform};
use room::sheet::{self, Piece};
use room::{model, Alpha, Image, Indexed, Mesh, Point};
use std::collections::HashMap;

pub const MAX_HAT_TRIS: usize = 150;
pub const HAT_TEX_SIZE: u32 = 32;
pub const HAT_HALF_HEIGHT: u32 = 16;
const HEAD: &str = "Bip01 Head";

/// Law 1.17: quantizes a `32x16` sheet into at most 128 palette entries and embeds it in the top (`group == 0`) or bottom (`group == 1`)
/// half of a `32x32` `Indexed` texture so two headgear items combine in `hats_combine()` within one `2,048 B` GS texture.
pub fn embed_half_sheet(sheet: &Image, alpha: Alpha, group: u8) -> Indexed {
    let half = sheet.index_to(alpha, 128);
    let (colors, rows) = (128 * usize::from(group), (HAT_HALF_HEIGHT * u32::from(group)) as usize);
    let mut palette = vec![[0u8; 4]; 256];
    palette[colors..colors + 128].copy_from_slice(&half.palette[..128]);
    let mut indices = vec![0u8; (HAT_TEX_SIZE * HAT_TEX_SIZE) as usize];
    let w = sheet.width.min(HAT_TEX_SIZE) as usize;
    for (y, line) in half.indices.chunks(sheet.width as usize).take(HAT_HALF_HEIGHT as usize).enumerate() {
        let to = (rows + y) * HAT_TEX_SIZE as usize;
        indices[to..to + w].iter_mut().zip(line).for_each(|(i, &of)| *i = of + colors as u8);
    }
    Indexed { width: HAT_TEX_SIZE, height: HAT_TEX_SIZE, palette, indices, alpha }
}

/// At most `MAX_HAT_TRIS` triangles. A mask and a cap have an inside too, which takes half of them and comes through: of a hat with one side and
/// of one with both, the one that looks most like the game's (law 55.26). `head`: how the head is turned.
pub fn fewer(full: &Body, pictures: &[Image], head: &Transform) -> Body {
    let (pose, bind) = ([*head], [Transform::IDENTITY]);
    let judge = Judge::new(full, pictures, &pose, &bind);
    lining::GAPS.iter().map(|gap| {
        let mut body = full.clone();
        if *gap > 0.0 {
            lining::one_side(&mut body, &[], *gap, |_| true);
        }
        if body.triangles.len() > MAX_HAT_TRIS {
            body.simplify(MAX_HAT_TRIS, &[vec![Transform::IDENTITY]], |v| v.position);
        }
        body.triangles.truncate(MAX_HAT_TRIS);
        body.tri_tags.truncate(MAX_HAT_TRIS);
        // From one side one sees into a mask, which nobody does when it is worn: the worst side does not count.
        let sides: Vec<f32> = judge.of_body(&body, pictures, &pose, &bind).iter().map(Verdict::wrong).collect();
        (body, sides.iter().sum::<f32>() - sides.iter().copied().fold(0.0, f32::max))
    }).reduce(|a, b| if b.1 < a.1 { b } else { a }).expect("three ways").0
}

/// Builds a 1-part, 1-texture (`32x32`), `<= 150`-triangle `MODL` v2 for one headgear item in `Bip01 Head` local space.
/// `who.parts` must contain only the headgear's own `Role::Worn` parts (from `People::player_headgear`).
pub fn build(game: &Game, id: u32, group: u8, who: &Person, colors: &[[f32; 3]; 3]) -> Result<Vec<u8>, String> {
    let skeleton = game.skeleton(&who.skeleton).map_err(|e| format!("{}: {e}", who.skeleton))?;
    let head = skeleton.find(HEAD).ok_or("headgear skeleton has no Bip01 Head")?;
    let inv_head = skeleton.bind[head].inverse();
    let head_scale = who.scale * skeleton.bind[head].scale;

    let mut body = Body::default();
    let mut tex_paths: Vec<(String, bool)> = Vec::new();
    let mut cutout = false;

    for part in &who.parts {
        let model = game.model(&part.model).map_err(|e| format!("{}: {e}", part.model))?;
        let pf = shape::read_with_tags(model, &[], false)?;
        for s in &pf.shapes {
            let read = &pf.model.shapes[s.number];
            if !who.shows(part, &pf.model, read) {
                continue;
            }
            let Some((tex_path, _)) = who.picture(part, &pf.model, read).filter(|p| game.exists(&p.0)) else {
                continue;
            };
            let tex_key = (tex_path, s.cutout);
            cutout |= s.cutout;
            let tex_idx = tex_paths.iter().position(|t| t == &tex_key).unwrap_or_else(|| {
                tex_paths.push(tex_key);
                tex_paths.len() - 1
            });
            let hung = pf.hang(s, None, &skeleton, true);
            let first = body.vertices.len() as u32;
            for v in 0..hung.positions.len() {
                let p = inv_head.place(hung.positions[v]).map(|x| x * head_scale);
                let n = turn(&inv_head.rotation, hung.normals[v]);
                body.vertices.push(Vertex {
                    position: p,
                    drawn: p,
                    normal: n,
                    uv: s.uvs[v],
                    color: s.colors[v],
                    texture: tex_idx,
                    holds: vec![(0, 1.0, p)],
                    group: Group::Rest,
                    keep: false,
                    shift: [[0.0; 3]; 2],
                    other: None,
                });
            }
            for t in &s.triangles {
                body.triangles.push(t.map(|i| i + first));
                body.tri_tags.push(0);
            }
        }
    }
    if body.triangles.is_empty() {
        return Err(format!("headgear {id:08X}: no drawable triangles"));
    }
    body.weld();
    let pictures = tex_paths.iter().map(|(path, is_cut)| {
        let pic = game.picture(path, 512)?;
        let mut image = Image { width: pic.width, height: pic.height, rgba: pic.rgba };
        if !is_cut {
            image.rgba.iter_mut().for_each(|p| p[3] = 255);
        }
        Ok(image)
    }).collect::<Result<Vec<Image>, String>>()?;
    if body.triangles.len() > MAX_HAT_TRIS {
        body = fewer(&body, &pictures, &Transform { translation: [0.0; 3], scale: 1.0, ..skeleton.bind[head] });
    }

    let mut pieces = Vec::new();
    let mut of = Vec::new();
    for (ti, image) in pictures.into_iter().enumerate() {
        let uvs: Vec<[[f32; 2]; 3]> = body
            .triangles
            .iter()
            .filter(|t| body.vertices[t[0] as usize].texture == ti)
            .map(|t| t.map(|i| body.vertices[i as usize].uv))
            .collect();
        if uvs.is_empty() {
            continue;
        }
        let (low, high) = sheet::used(uvs.into_iter());
        pieces.push(Piece { image, low, high, weight: 1.0 });
        of.push(ti);
    }
    let (mut sheet, spots) = sheet::pack(&pieces, HAT_TEX_SIZE, HAT_HALF_HEIGHT).ok_or_else(|| format!("headgear {id:08X}: textures do not fit 32x16"))?;
    sheet.mix(colors);
    let mut spot_of = vec![None; tex_paths.len()];
    for (ti, spot) in of.into_iter().zip(spots) {
        spot_of[ti] = Some(spot);
    }
    let alpha = if cutout { Alpha::Cutout } else { Alpha::Opaque };
    let indexed = embed_half_sheet(&sheet, alpha, group);

    let mut points: Vec<Point> = Vec::new();
    let mut remap: HashMap<(usize, [u32; 3], [u32; 2]), u32> = HashMap::new();
    let mut triangles: Vec<[u32; 3]> = Vec::new();
    let (v_shift, vmin, vmax) = if group == 1 { (0.5f32, 16.52 / 32.0, 31.48 / 32.0) } else { (0.0f32, 0.52 / 32.0, 15.48 / 32.0) };
    for t in &body.triangles {
        let ti = body.vertices[t[0] as usize].texture;
        let Some(spot) = spot_of[ti] else { continue };
        let tile = sheet::tile(t.map(|i| body.vertices[i as usize].uv));
        let mut out_tri = [0u32; 3];
        for (k, &vi) in t.iter().enumerate() {
            let v = &body.vertices[vi as usize];
            let s_uv = spot.uv(std::array::from_fn(|a| v.uv[a] - tile[a]));
            let uv = [s_uv[0], (s_uv[1] * 0.5 + v_shift).clamp(vmin, vmax)];
            let key = (ti, v.position.map(|x| (x + 0.0).to_bits()), uv.map(|x| (x + 0.0).to_bits()));
            let idx = *remap.entry(key).or_insert_with(|| {
                let shade = (0.82 + 0.18 * v.normal[2]).clamp(0.65, 1.0);
                let color = v.color.map(|c| (c * shade).clamp(0.0, 1.0));
                let id = points.len() as u32;
                points.push(Point { position: v.position, normal: v.normal, uv, color });
                id
            });
            out_tri[k] = idx;
        }
        triangles.push(out_tri);
    }
    let mesh = Mesh { texture: 0, points, triangles };
    Ok(model::write(&[indexed], &[vec![mesh]]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Law 1.17: two hats share one picture and its 256 colours, so each has 128. They were the first 128 of 256, in no order, and half of a hat's own colours were lost.
    #[test]
    fn a_hat_keeps_its_colours_in_half_a_palette() {
        // A weave: light and dark straw, in the light from one side, and a red band with holes.
        let sheet = Image::from_fn(HAT_TEX_SIZE, HAT_HALF_HEIGHT, |x, y| {
            let light = |v: u32| (v * (40 + x * 2) / 100).min(255) as u8;
            match (x + y) % 3 {
                0 => [light(230), light(200), light(120), 255],
                1 => [light(120), light(90) + y as u8, light(40), 255],
                _ if y == 7 && x % 4 == 0 => [0; 4],
                _ => [light(200), y as u8 * 3, light(30), 255],
            }
        });
        for (alpha, group) in [(Alpha::Opaque, 0), (Alpha::Cutout, 0), (Alpha::Cutout, 1)] {
            let out = embed_half_sheet(&sheet, alpha, group);
            assert_eq!((out.width, out.height, out.palette.len(), out.indices.len()), (32, 32, 256, 1024));
            for (i, want) in sheet.rgba.iter().enumerate() {
                let index = out.indices[i + usize::from(group) * 512];
                assert_eq!(index >= 128, group == 1, "the other hat's colours");
                let got = out.palette[usize::from(index)];
                if alpha == Alpha::Cutout { assert_eq!(got[3], want[3]) }
                let off = (0..3).map(|k| got[k].abs_diff(want[k])).max().unwrap();
                assert!(want[3] == 0 || off <= 8, "{alpha:?} {group}: texel {i} is {got:?} and was {want:?}");
            }
        }
    }
}
