//! The head of a person, where everybody looks. Brows, a beard and short hair lie closer on the skin than a console's
//! picture could show, so they are painted on it, and its small slopes with them; that takes no triangles. The two halves of
//! a face then lose the same ones, or the mouth would hang on one side.

use crate::maths::{cross, length, sub, V3};
use crate::reduce::to_triangle;
use room::Image;
use std::collections::{BTreeMap, HashMap};

/// A shape in the pose the files were made in, where a person looks along +y.
#[derive(Clone, Copy)]
pub struct Surface<'a> {
    pub positions: &'a [V3],
    pub normals: &'a [V3],
    pub uvs: &'a [[f32; 2]],
    pub triangles: &'a [[u32; 3]],
    pub picture: &'a Image,
}

/// What is farther from the skin than this is not painted on it, in units; on top of the head, where only hair is, more.
const CLOSE: f32 = 1.2;
const CLOSE_ABOVE: f32 = 3.0;
/// A hair layer whose vertices sit farther from the skin on average, and mostly stand off it, is a shell:
/// it is not smeared onto face or neck, and its whole mesh is kept without pruning.
const SHELL_MEAN: f32 = 0.65;
const SHELL_SHARE: f32 = 0.55;
/// Skin nearer to a place than this is its own.
const SELF: f32 = 0.05;
/// A triangle with all corners nearer than this is only painted.
const FLAT: f32 = 0.7;
/// How many texels beyond the skin's edge in the picture get what is at the edge: the console mixes neighbours.
const EDGE: usize = 8;

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn unit(v: V3) -> V3 {
    let l = length(v).max(1e-9);
    v.map(|x| x / l)
}

fn mix<const N: usize>(share: [f32; 3], of: [[f32; N]; 3]) -> [f32; N] {
    std::array::from_fn(|k| (0..3).map(|i| share[i] * of[i][k]).sum())
}

/// How far along `d` from `p` a triangle is met, and the shares of its corners there.
fn meet(p: V3, d: V3, t: [V3; 3]) -> Option<(f32, [f32; 3])> {
    let (e, f) = (sub(t[1], t[0]), sub(t[2], t[0]));
    let h = cross(d, f);
    let a = dot(e, h);
    if a.abs() < 1e-9 {
        return None;
    }
    let s = sub(p, t[0]);
    let q = cross(s, e);
    let (u, v) = (dot(s, h) / a, dot(d, q) / a);
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0).then(|| (dot(f, q) / a, [1.0 - u - v, u, v]))
}

fn texel(i: &Image, uv: [f32; 2]) -> [f32; 4] {
    let at = |v: f32, side: u32| ((v * side as f32).floor() as i64).rem_euclid(i64::from(side)) as usize;
    i.rgba[at(uv[1], i.height) * i.width as usize + at(uv[0], i.width)].map(f32::from)
}

/// True when a hair layer is mostly a standing shell rather than close-cropped hair painted on the skull.
#[must_use]
pub fn is_shell(skin: &Surface, layer: &Surface) -> bool {
    if skin.triangles.is_empty() || layer.positions.is_empty() || layer.triangles.is_empty() {
        return false;
    }
    let skins: Vec<[V3; 3]> = skin.triangles.iter().map(|t| t.map(|i| skin.positions[i as usize])).collect();
    let dists: Vec<f32> = layer.positions.iter().map(|p| skins.iter().map(|t| to_triangle(*p, t)).fold(f32::MAX, f32::min).sqrt()).collect();
    let mean = dists.iter().sum::<f32>() / dists.len() as f32;
    let standing = layer.triangles.iter().filter(|t| t.iter().any(|&i| dists[i as usize] > FLAT)).count();
    mean > SHELL_MEAN && standing as f32 / layer.triangles.len() as f32 > SHELL_SHARE
}

/// The picture of the skin with the `layers` over it. `light`: how much brighter a place is for a small slope, which faces along the first, on skin that faces along the second. `bumps` is the game's picture of small
/// slopes: x and y of the normal along the picture's sides.
pub fn paint(skin: &Surface, layers: &[Surface], bumps: Option<&Image>, light: impl Fn(V3, V3) -> f32) -> Image {
    let shells: Vec<bool> = layers.iter().map(|l| is_shell(skin, l)).collect();
    paint_over(skin, layers, &shells, &[], bumps, light)
}

/// Like [`paint`], with explicit per-layer shell flags and eye positions to keep standing hair shells on the scalp only.
pub fn paint_over(skin: &Surface, layers: &[Surface], shells: &[bool], eyes: &[V3], bumps: Option<&Image>, light: impl Fn(V3, V3) -> f32) -> Image {
    let range_of = |k: usize| skin.positions.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p[k]), a.1.max(p[k])));
    let (y_span, z_span) = (range_of(1), range_of(2));
    let head_h = (z_span.1 - z_span.0).max(1e-3);
    let (eye_y, eye_z) = if eyes.is_empty() {
        ((y_span.0 + y_span.1) * 0.5, z_span.0 + head_h * 0.67)
    } else {
        (eyes.iter().map(|e| e[1]).sum::<f32>() / eyes.len() as f32, eyes.iter().map(|e| e[2]).sum::<f32>() / eyes.len() as f32)
    };
    let on_scalp = |at: V3, n: V3| n[2] > -0.25 && (at[2] > eye_z + 0.10 * head_h || (at[1] < eye_y - 0.18 * head_h && at[2] > eye_z - 0.12 * head_h));
    // Which triangles of the layers a point can see within reach.
    let mut near: HashMap<[i32; 3], Vec<(usize, [u32; 3])>> = HashMap::new();
    // The skin itself is the last one: a lower lip has the upper one over it, not the moustache on that.
    for (l, s) in layers.iter().chain([skin]).enumerate() {
        for t in s.triangles {
            let p = t.map(|i| s.positions[i as usize]);
            let side = |k: usize, by: f32| p.iter().map(|p| p[k] * by).fold(f32::MIN, f32::max) * by;
            let reach = CLOSE + CLOSE_ABOVE;
            let (low, high): (V3, V3) = (std::array::from_fn(|k| side(k, -1.0) - reach), std::array::from_fn(|k| side(k, 1.0) + reach));
            let (low, high) = (low.map(|v| v.floor() as i32), high.map(|v| v.floor() as i32));
            for x in low[0]..=high[0] {
                for y in low[1]..=high[1] {
                    (low[2]..=high[2]).for_each(|z| near.entry([x, y, z]).or_default().push((l, *t)));
                }
            }
        }
    }
    let (width, height) = (skin.picture.width as usize, skin.picture.height as usize);
    // For each texel of the skin the colour over it, times its share; that share; the light.
    let mut found: Vec<Option<[f32; 5]>> = vec![None; width * height];
    for t in skin.triangles {
        let c = t.map(|i| i as usize);
        let uv = c.map(|i| [skin.uvs[i][0] * width as f32 - 0.5, skin.uvs[i][1] * height as f32 - 0.5]);
        let (e, f) = ([uv[1][0] - uv[0][0], uv[1][1] - uv[0][1]], [uv[2][0] - uv[0][0], uv[2][1] - uv[0][1]]);
        let area = e[0] * f[1] - e[1] * f[0];
        if area.abs() < 1e-6 {
            continue;
        }
        let p = c.map(|i| skin.positions[i]);
        // Where the picture's own sides point on this triangle.
        let along = |a: f32, b: f32| -> V3 { let (d, g) = (sub(p[1], p[0]), sub(p[2], p[0])); unit(std::array::from_fn(|k| (d[k] * a + g[k] * b) / area)) };
        let (right, down) = (along(f[1], -e[1]), along(-f[0], e[0]));
        let range = |k: usize| {
            let (low, high) = uv.iter().fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v[k]), a.1.max(v[k])));
            low.ceil() as i64..=high.floor() as i64
        };
        for y in range(1) {
            for x in range(0) {
                let d = [x as f32 - uv[0][0], y as f32 - uv[0][1]];
                let (u, v) = ((d[0] * f[1] - d[1] * f[0]) / area, (e[0] * d[1] - e[1] * d[0]) / area);
                if u < -1e-3 || v < -1e-3 || u + v > 1.001 {
                    continue;
                }
                let share = [1.0 - u - v, u, v];
                let (at, n) = (mix(share, p), unit(mix(share, c.map(|i| skin.normals[i]))));
                let around = near.get(&at.map(|v| v.floor() as i32)).map_or(&[][..], |v| v);
                let above = |t: &[u32; 3]| meet(at, n, t.map(|i| skin.positions[i as usize])).map_or(f32::MAX, |m| if m.0 > SELF { m.0 } else { f32::MAX });
                let free = around.iter().filter(|a| a.0 == layers.len()).map(|a| above(&a.1)).fold(f32::MAX, f32::min);
                let mut by_layer: Vec<(usize, f32, [f32; 4])> = Vec::new();
                for &(l, t) in around.iter().filter(|a| a.0 < layers.len()) {
                    let shell = shells.get(l).copied().unwrap_or(false);
                    if shell && !on_scalp(at, n) {
                        continue;
                    }
                    let s = &layers[l];
                    let Some((far, share)) = meet(at, n, t.map(|i| s.positions[i as usize])) else { continue };
                    let reach = if shell { CLOSE + CLOSE_ABOVE } else { CLOSE + CLOSE_ABOVE * n[2].max(0.0) };
                    if !(-0.02..reach).contains(&far) || far >= free {
                        continue;
                    }
                    // Outward-facing only: skip back faces of double-sided brow/lash/beard cards (#235.4).
                    let ln = unit(mix(share, t.map(|i| s.normals[i as usize])));
                    if dot(ln, n) <= 0.0 {
                        continue;
                    }
                    let color = texel(s.picture, mix(share, t.map(|i| s.uvs[i as usize])));
                    if color[3] <= 0.5 {
                        continue;
                    }
                    // Count each layer at most once per texel, keeping the closest outward-facing hit.
                    if let Some(prev) = by_layer.iter_mut().find(|x| x.0 == l) {
                        if far < prev.1 {
                            *prev = (l, far, color);
                        }
                    } else {
                        by_layer.push((l, far, color));
                    }
                }
                by_layer.sort_by(|a, b| a.1.total_cmp(&b.1));
                let mut sum = [0.0f32; 5];
                for (_, _, [r, g, b, a]) in by_layer {
                    let a = a / 255.0;
                    (sum[0], sum[1], sum[2], sum[3]) = (sum[0] * (1.0 - a) + r * a, sum[1] * (1.0 - a) + g * a, sum[2] * (1.0 - a) + b * a, sum[3] * (1.0 - a) + a);
                }
                let (x, y) = (x.rem_euclid(width as i64) as usize, y.rem_euclid(height as i64) as usize);
                let bent = bumps.map_or(n, |b| {
                    let [r, g, _, _] = texel(b, [(x as f32 + 0.5) / width as f32, (y as f32 + 0.5) / height as f32]).map(|v| v / 127.5 - 1.0);
                    let up = (1.0 - r * r - g * g).max(0.0).sqrt();
                    unit(std::array::from_fn(|k| right[k] * r + down[k] * g + n[k] * up))
                });
                sum[4] = light(bent, n);
                found[y * width + x] = Some(sum);
            }
        }
    }
    for _ in 0..EDGE {
        let last = found.clone();
        for (i, f) in found.iter_mut().enumerate().filter(|(_, f)| f.is_none()) {
            let (x, y) = (i % width, i / width);
            let beside = [(x > 0).then(|| i - 1), (x + 1 < width).then(|| i + 1), (y > 0).then(|| i - width), (y + 1 < height).then(|| i + width)];
            let known: Vec<[f32; 5]> = beside.into_iter().flatten().filter_map(|i| last[i]).collect();
            if !known.is_empty() {
                *f = Some(std::array::from_fn(|k| known.iter().map(|v| v[k]).sum::<f32>() / known.len() as f32));
            }
        }
    }
    let mut out = skin.picture.clone();
    for (p, f) in out.rgba.iter_mut().zip(found) {
        let Some(f) = f else { continue };
        (0..3).for_each(|k| p[k] = ((f32::from(p[k]) * (1.0 - f[3]) + f[k]) * f[4]).round().clamp(0.0, 255.0) as u8);
        p[3] = 255;
    }
    out
}

/// Deterministic Fibonacci hemisphere direction around unit normal `n`.
fn hemi_ray(n: V3, i: usize, count: usize) -> V3 {
    let z = ((i as f32 + 0.5) / count as f32).clamp(0.05, 0.99);
    let r = (1.0 - z * z).max(0.0).sqrt();
    let phi = i as f32 * 2.399_963_1;
    let (lx, ly) = (r * phi.cos(), r * phi.sin());
    let up = if n[2].abs() < 0.9 { [0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0] };
    let t = unit(cross(up, n));
    let b = cross(n, t);
    unit([
        t[0] * lx + b[0] * ly + n[0] * z,
        t[1] * lx + b[1] * ly + n[1] * z,
        t[2] * lx + b[2] * ly + n[2] * z,
    ])
}

/// Spatial hash of occluder triangles in rest pose for fast AO ray queries (`#205`).
struct OccluderGrid {
    cell: f32,
    cells: HashMap<[i32; 3], Vec<[V3; 3]>>,
}

impl OccluderGrid {
    fn new(tris: Vec<[V3; 3]>, cell: f32) -> Self {
        let mut cells: HashMap<[i32; 3], Vec<[V3; 3]>> = HashMap::new();
        for t in tris {
            let mut lo = [i32::MAX; 3];
            let mut hi = [i32::MIN; 3];
            for k in 0..3 {
                let mn = t[0][k].min(t[1][k]).min(t[2][k]);
                let mx = t[0][k].max(t[1][k]).max(t[2][k]);
                lo[k] = (mn / cell).floor() as i32;
                hi[k] = (mx / cell).floor() as i32;
            }
            if (hi[0] - lo[0] + 1) * (hi[1] - lo[1] + 1) * (hi[2] - lo[2] + 1) > 64 {
                continue;
            }
            for x in lo[0]..=hi[0] {
                for y in lo[1]..=hi[1] {
                    for z in lo[2]..=hi[2] {
                        cells.entry([x, y, z]).or_default().push(t);
                    }
                }
            }
        }
        Self { cell, cells }
    }

    fn hit_dist(&self, p: V3, d: V3, min_d: f32, max_d: f32) -> Option<f32> {
        let steps = (max_d / self.cell).ceil() as i32 + 1;
        let step_t = max_d / steps as f32;
        let mut last = [i32::MIN; 3];
        let mut best: Option<f32> = None;
        for s in 0..=steps {
            let t = s as f32 * step_t;
            let q = [p[0] + d[0] * t, p[1] + d[1] * t, p[2] + d[2] * t];
            let c = q.map(|v| (v / self.cell).floor() as i32);
            if c == last {
                continue;
            }
            last = c;
            if let Some(list) = self.cells.get(&c) {
                for tri in list {
                    if let Some((dist, _)) = meet(p, d, *tri) {
                        if dist > min_d && dist < max_d && best.is_none_or(|b| dist < b) {
                            best = Some(dist);
                        }
                    }
                }
            }
            if best.is_some_and(|b| b <= t) {
                break;
            }
        }
        best
    }
}

/// Bakes gentle geometric ambient occlusion and optional `_n.dds` tangent-space bump relief
/// onto `image` using `occluders` in rest pose (`#205`).
#[allow(clippy::too_many_arguments)]
pub fn bake_ao_and_bump(
    image: &mut Image,
    positions: &[V3],
    normals: &[V3],
    uvs: &[[f32; 2]],
    triangles: &[[u32; 3]],
    occluders: &[[V3; 3]],
    bumps: Option<&Image>,
    slope: Option<&dyn Fn(V3, V3) -> f32>,
    ao_strength: f32,
    ao_reach: f32,
    ao_floor: f32,
) {
    bake_ao_and_bump_masked(image, positions, normals, uvs, triangles, occluders, bumps, slope, ao_strength, ao_reach, ao_floor, None);
}

/// Like [`bake_ao_and_bump`], scaling AO strength per surface point by `ao_mask(pos)` (`0.0..=1.0`).
#[allow(clippy::too_many_arguments)]
pub fn bake_ao_and_bump_masked(
    image: &mut Image,
    positions: &[V3],
    normals: &[V3],
    uvs: &[[f32; 2]],
    triangles: &[[u32; 3]],
    occluders: &[[V3; 3]],
    bumps: Option<&Image>,
    slope: Option<&dyn Fn(V3, V3) -> f32>,
    ao_strength: f32,
    ao_reach: f32,
    ao_floor: f32,
    ao_mask: Option<&dyn Fn(V3) -> f32>,
) {
    let (w, h) = (image.width as usize, image.height as usize);
    if w == 0 || h == 0 || triangles.is_empty() {
        return;
    }
    if ao_strength > 0.0 && ao_reach > 0.0 && !occluders.is_empty() {
        let grid = OccluderGrid::new(occluders.to_vec(), 4.0);
        let aw = w.min(96);
        let ah = h.min(96);
        let mut ao_buf: Vec<Option<f32>> = vec![None; aw * ah];
        const RAYS: usize = 8;
        for t in triangles {
            let c = t.map(|i| i as usize);
            let mut raw_uv = c.map(|i| uvs[i]);
            let tile = [
                (raw_uv.iter().map(|u| u[0]).fold(f32::MAX, f32::min) + 0.02).floor(),
                (raw_uv.iter().map(|u| u[1]).fold(f32::MAX, f32::min) + 0.02).floor(),
            ];
            for u in &mut raw_uv {
                u[0] -= tile[0];
                u[1] -= tile[1];
            }
            let uv = raw_uv.map(|u| [u[0] * aw as f32 - 0.5, u[1] * ah as f32 - 0.5]);
            let (e, f) = ([uv[1][0] - uv[0][0], uv[1][1] - uv[0][1]], [uv[2][0] - uv[0][0], uv[2][1] - uv[0][1]]);
            let area = e[0] * f[1] - e[1] * f[0];
            if area.abs() < 1e-6 {
                continue;
            }
            let p = c.map(|i| positions[i]);
            let nrm = c.map(|i| normals[i]);
            let x0 = uv.iter().map(|v| v[0]).fold(f32::MAX, f32::min).floor() as i64;
            let x1 = uv.iter().map(|v| v[0]).fold(f32::MIN, f32::max).ceil() as i64;
            let y0 = uv.iter().map(|v| v[1]).fold(f32::MAX, f32::min).floor() as i64;
            let y1 = uv.iter().map(|v| v[1]).fold(f32::MIN, f32::max).ceil() as i64;
            if (x1 - x0) > aw as i64 + 4 || (y1 - y0) > ah as i64 + 4 {
                continue;
            }
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let px = x.rem_euclid(aw as i64) as usize;
                    let py = y.rem_euclid(ah as i64) as usize;
                    if ao_buf[py * aw + px].is_some() {
                        continue;
                    }
                    let d = [x as f32 - uv[0][0], y as f32 - uv[0][1]];
                    let (u, v) = ((d[0] * f[1] - d[1] * f[0]) / area, (e[0] * d[1] - e[1] * d[0]) / area);
                    if u < -0.02 || v < -0.02 || u + v > 1.02 {
                        continue;
                    }
                    let share = [1.0 - u - v, u, v];
                    let at = mix(share, p);
                    let mask = ao_mask.map_or(1.0, |m| m(at).clamp(0.0, 1.0));
                    if mask <= 0.001 {
                        ao_buf[py * aw + px] = Some(1.0);
                        continue;
                    }
                    let n = unit(mix(share, nrm));
                    let origin = [at[0] + n[0] * 0.14, at[1] + n[1] * 0.14, at[2] + n[2] * 0.14];
                    let mut occ = 0.0f32;
                    for ri in 0..RAYS {
                        let rd = hemi_ray(n, ri, RAYS);
                        if let Some(dist) = grid.hit_dist(origin, rd, 0.18, ao_reach) {
                            occ += (1.0 - dist / ao_reach).powf(0.85);
                        }
                    }
                    ao_buf[py * aw + px] = Some((1.0 - (occ / RAYS as f32) * ao_strength * mask).clamp(ao_floor, 1.0));
                }
            }
        }
        for _ in 0..4 {
            let last = ao_buf.clone();
            for i in 0..ao_buf.len() {
                if ao_buf[i].is_some() {
                    continue;
                }
                let (x, y) = (i % aw, i / aw);
                let mut s = 0.0f32;
                let mut c = 0u32;
                for nb in [(x > 0).then(|| i - 1), (x + 1 < aw).then(|| i + 1), (y > 0).then(|| i - aw), (y + 1 < ah).then(|| i + aw)].into_iter().flatten() {
                    if let Some(v) = last[nb] {
                        s += v;
                        c += 1;
                    }
                }
                if c > 0 {
                    ao_buf[i] = Some(s / c as f32);
                }
            }
        }
        let src: Vec<f32> = ao_buf.iter().map(|v| v.unwrap_or(1.0)).collect();
        let mut smooth = vec![1.0f32; aw * ah];
        for y in 0..ah {
            for x in 0..aw {
                let mut s = 0.0f32;
                let mut c = 0.0f32;
                for dy in -1i32..=1 {
                    for dx in -1i32..=1 {
                        let nx = (x as i32 + dx).clamp(0, aw as i32 - 1) as usize;
                        let ny = (y as i32 + dy).clamp(0, ah as i32 - 1) as usize;
                        let wt = if dx == 0 && dy == 0 { 4.0 } else { 1.0 };
                        s += src[ny * aw + nx] * wt;
                        c += wt;
                    }
                }
                smooth[y * aw + x] = s / c;
            }
        }
        for y in 0..h {
            let fy = ((y as f32 + 0.5) * ah as f32 / h as f32 - 0.5).clamp(0.0, (ah - 1) as f32);
            let y0 = fy.floor() as usize;
            let y1 = (y0 + 1).min(ah - 1);
            let ty = fy - y0 as f32;
            for x in 0..w {
                let fx = ((x as f32 + 0.5) * aw as f32 / w as f32 - 0.5).clamp(0.0, (aw - 1) as f32);
                let x0 = fx.floor() as usize;
                let x1 = (x0 + 1).min(aw - 1);
                let tx = fx - x0 as f32;
                let top = smooth[y0 * aw + x0] * (1.0 - tx) + smooth[y0 * aw + x1] * tx;
                let bot = smooth[y1 * aw + x0] * (1.0 - tx) + smooth[y1 * aw + x1] * tx;
                let ao = top * (1.0 - ty) + bot * ty;
                let p = &mut image.rgba[y * w + x];
                for k in 0..3 {
                    p[k] = (f32::from(p[k]) * ao).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
    if let (Some(bump), Some(slope_fn)) = (bumps, slope) {
        let mut mul: Vec<Option<f32>> = vec![None; w * h];
        for t in triangles {
            let c = t.map(|i| i as usize);
            let mut raw_uv = c.map(|i| uvs[i]);
            let tile = [
                (raw_uv.iter().map(|u| u[0]).fold(f32::MAX, f32::min) + 0.02).floor(),
                (raw_uv.iter().map(|u| u[1]).fold(f32::MAX, f32::min) + 0.02).floor(),
            ];
            for u in &mut raw_uv {
                u[0] -= tile[0];
                u[1] -= tile[1];
            }
            let uv = raw_uv.map(|u| [u[0] * w as f32 - 0.5, u[1] * h as f32 - 0.5]);
            let (e, f) = ([uv[1][0] - uv[0][0], uv[1][1] - uv[0][1]], [uv[2][0] - uv[0][0], uv[2][1] - uv[0][1]]);
            let area = e[0] * f[1] - e[1] * f[0];
            if area.abs() < 1e-6 {
                continue;
            }
            let p = c.map(|i| positions[i]);
            let nrm = c.map(|i| normals[i]);
            let along = |a: f32, b: f32| -> V3 {
                let (d, g) = (sub(p[1], p[0]), sub(p[2], p[0]));
                unit(std::array::from_fn(|k| (d[k] * a + g[k] * b) / area))
            };
            let (right, down) = (along(f[1], -e[1]), along(-f[0], e[0]));
            let x0 = uv.iter().map(|v| v[0]).fold(f32::MAX, f32::min).ceil() as i64;
            let x1 = uv.iter().map(|v| v[0]).fold(f32::MIN, f32::max).floor() as i64;
            let y0 = uv.iter().map(|v| v[1]).fold(f32::MAX, f32::min).ceil() as i64;
            let y1 = uv.iter().map(|v| v[1]).fold(f32::MIN, f32::max).floor() as i64;
            if (x1 - x0) > w as i64 + 4 || (y1 - y0) > h as i64 + 4 {
                continue;
            }
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let d = [x as f32 - uv[0][0], y as f32 - uv[0][1]];
                    let (u, v) = ((d[0] * f[1] - d[1] * f[0]) / area, (e[0] * d[1] - e[1] * d[0]) / area);
                    if u < -1e-3 || v < -1e-3 || u + v > 1.001 {
                        continue;
                    }
                    let n = unit(mix([1.0 - u - v, u, v], nrm));
                    let px = x.rem_euclid(w as i64) as usize;
                    let py = y.rem_euclid(h as i64) as usize;
                    let [r, g, _, _] = texel(bump, [(px as f32 + 0.5) / w as f32, (py as f32 + 0.5) / h as f32]).map(|v| v / 127.5 - 1.0);
                    let up = (1.0 - r * r - g * g).max(0.0).sqrt();
                    let bent = unit(std::array::from_fn(|k| right[k] * r + down[k] * g + n[k] * up));
                    mul[py * w + px] = Some(slope_fn(bent, n));
                }
            }
        }
        for (p, m) in image.rgba.iter_mut().zip(mul) {
            if let Some(f) = m {
                for k in 0..3 {
                    p[k] = (f32::from(p[k]) * f).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
}

/// The triangles of a layer that stand off the skin, which painting does not replace.
pub fn standing(skin: &Surface, layer: &Surface) -> Vec<[u32; 3]> {
    let skins: Vec<[V3; 3]> = skin.triangles.iter().map(|t| t.map(|i| skin.positions[i as usize])).collect();
    let off: Vec<bool> = layer.positions.iter().map(|p| skins.iter().all(|t| to_triangle(*p, t) > FLAT * FLAT)).collect();
    layer.triangles.iter().copied().filter(|t| t.iter().any(|&i| off[i as usize])).collect()
}

/// For each vertex the one in its place on the other half of the face, itself in the middle. `None` when the two
/// halves are not alike. `positions` are those of the file: what makes a face somebody's moves both halves differently.
pub fn halves(positions: &[V3], uvs: &[[f32; 2]]) -> Option<Vec<u32>> {
    let place = |p: V3, uv: [f32; 2]| [p[0], p[1], p[2], uv[0] * 10.0, uv[1] * 10.0];
    let all: Vec<[f32; 5]> = positions.iter().zip(uvs).map(|(p, uv)| place(*p, *uv)).collect();
    let mut worst = 0.0f32;
    let pairs: Vec<u32> = positions.iter().zip(uvs).map(|(p, uv)| {
        let other = place([-p[0], p[1], p[2]], [1.0 - uv[0], uv[1]]);
        let far = |q: &[f32; 5]| (0..5).map(|k| (q[k] - other[k]).powi(2)).sum::<f32>();
        let (i, d) = all.iter().map(far).enumerate().min_by(|a, b| a.1.total_cmp(&b.1)).expect("there is one at least");
        worst = worst.max(d);
        i as u32
    }).collect();
    (worst < 0.25).then_some(pairs)
}

/// Eyes and mouth: where they are in the pose, how far they reach, and how many times larger than they are they count.
pub struct Features {
    places: Vec<(V3, f32, f32)>,
    /// The corners in the picture of what lies between brows and chin.
    middle: Option<([f32; 2], [f32; 2])>,
    /// The edges of the skin around the mouth and around the eyes.
    pub lips: Vec<usize>,
    pub lids: Vec<usize>,
}

const EYE: (f32, f32) = (1.6, 3.0);
const MOUTH: (f32, f32) = (2.4, 2.0);

/// Finds the mouth of a face whose eyes are known: the other hole in the skin, below them.
pub fn features(skin: &Surface, eyes: &[V3]) -> Features {
    let key = |i: u32| skin.positions[i as usize].map(|v| (v * 100.0).round() as i32);
    let mut edges: BTreeMap<[[i32; 3]; 2], (u32, u32)> = BTreeMap::new(); // in order: lips and lids are listed as they come
    for (a, b) in skin.triangles.iter().flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]) {
        let mut e = [key(a), key(b)];
        e.sort_unstable();
        edges.entry(e).or_insert((0, a)).0 += 1;
    }
    let mut places: Vec<(V3, f32, f32)> = eyes.iter().map(|e| (*e, EYE.0, EYE.1)).collect();
    let Some(eye) = eyes.first() else { return Features { places, middle: None, lips: vec![], lids: vec![] } };
    let rim: Vec<usize> = edges.values().filter(|e| e.0 == 1).map(|e| e.1 as usize).collect();
    let lips: Vec<usize> = rim.iter().copied().filter(|&i| { let p = skin.positions[i]; p[1] > eye[1] - 1.5 && p[2] < eye[2] - 2.0 && p[2] > eye[2] - 8.0 }).collect();
    let lids = rim.iter().copied().filter(|&i| eyes.iter().any(|e| length(sub(skin.positions[i], *e)) < EYE.0));
    let lids: Vec<usize> = lids.collect();
    let all: Vec<[f32; 2]> = lids.iter().chain(&lips).copied().map(|i| skin.uvs[i]).collect();
    if lips.is_empty() || all.len() == lips.len() {
        return Features { places, middle: None, lips, lids };
    }
    let n = lips.len() as f32;
    places.push((std::array::from_fn(|k| lips.iter().map(|&i| skin.positions[i][k]).sum::<f32>() / n), MOUTH.0, MOUTH.1));
    let side = |k: usize| all.iter().fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v[k]), a.1.max(v[k])));
    let (u, v) = (side(0), side(1));
    // From the brows to the chin.
    let (w, h) = (u.1 - u.0, v.1 - v.0);
    Features { places, middle: Some(([u.0 - w * 0.1, v.0 - h * 0.3], [u.1 + w * 0.1, v.1 + h * 0.3])), lips, lids }
}

/// `count` of these places, as far from each other as they can be.
pub fn spread(positions: &[V3], of: &[usize], count: usize) -> Vec<usize> {
    let mut out: Vec<usize> = of.iter().copied().min_by(|a, b| positions[*a][0].abs().total_cmp(&positions[*b][0].abs())).into_iter().collect();
    while !out.is_empty() && out.len() < count {
        let far = |i: usize| out.iter().map(|&o| length(sub(positions[i], positions[o]))).fold(f32::MAX, f32::min);
        let Some(next) = of.iter().copied().max_by(|a, b| far(*a).total_cmp(&far(*b))).filter(|&i| far(i) > 0.15) else { break };
        out.push(next);
    }
    out
}

impl Features {
    /// Where a place is in a drawing that makes eyes and mouth large: what keeps that drawing keeps them.
    #[must_use]
    pub fn drawn(&self, p: V3) -> V3 {
        let mut out = p;
        for (c, reach, times) in &self.places {
            let d = sub(p, *c);
            let l = length(d).max(1e-6);
            (0..3).for_each(|k| out[k] += d[k] / l * l.min(*reach) * (times - 1.0));
        }
        out
    }

    /// Gives the middle of a face twice as many texels on each side as the rest of the head, and changes `uvs` with it.
    pub fn widen(&self, picture: &Image, uvs: &mut [[f32; 2]]) -> Image {
        let Some((low, high)) = self.middle else { return picture.clone() };
        const STEPS: usize = 512;
        // For each side: how far one is in the new picture at each step of the old one.
        let to: [Vec<f32>; 2] = std::array::from_fn(|k| {
            let share = |i: usize| {
                let v = (i as f32 + 0.5) / STEPS as f32;
                1.0 + (1.0 - ((low[k] - v).max(v - high[k]).max(0.0) / 0.08)).max(0.0)
            };
            let sum: f32 = (0..STEPS).map(share).sum();
            let mut at = 0.0;
            std::iter::once(0.0).chain((0..STEPS).map(|i| { at += share(i) / sum; at })).collect()
        });
        let there = |k: usize, v: f32| {
            let at = v.clamp(0.0, 1.0) * STEPS as f32;
            let i = (at as usize).min(STEPS - 1);
            to[k][i] + (to[k][i + 1] - to[k][i]) * (at - i as f32)
        };
        let back = |k: usize, v: f32| {
            let i = to[k].partition_point(|t| *t <= v).clamp(1, STEPS) - 1;
            (i as f32 + (v - to[k][i]) / (to[k][i + 1] - to[k][i])) / STEPS as f32
        };
        for uv in uvs {
            *uv = std::array::from_fn(|k| if (0.0..=1.0).contains(&uv[k]) { there(k, uv[k]) } else { uv[k] });
        }
        let (w, h) = (picture.width as f32, picture.height as f32);
        Image::from_fn(picture.width, picture.height, |x, y| {
            let at = [back(0, (x as f32 + 0.5) / w) * w - 0.5, back(1, (y as f32 + 0.5) / h) * h - 0.5];
            let (x, y) = (at[0].floor(), at[1].floor());
            let part = |d: f32, f: f32| if d > 0.0 { f } else { 1.0 - f };
            let mut sum = [0.0f32; 4];
            for (dx, dy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
                let t = texel(picture, [(x + dx + 0.5).clamp(0.5, w - 0.5) / w, (y + dy + 0.5).clamp(0.5, h - 0.5) / h]);
                (0..4).for_each(|k| sum[k] += t[k] * part(dx, at[0] - x) * part(dy, at[1] - y));
            }
            sum.map(|v| v.round().clamp(0.0, 255.0) as u8)
        })
    }
}

/// Mirrors the head's texture and UVs onto its right half (`u >= 0.5`) when left and right match
/// and no triangle crosses `u = 0.5`, doubling face texels at zero memory cost (`#233.1`, `#235.3`).
pub fn mirror_half_if_symmetric(picture: &Image, uvs: &mut [[f32; 2]], triangles: &[[u32; 3]], max_mean_diff: f32) -> Option<f32> {
    let (w, h) = (picture.width as usize, picture.height as usize);
    if w < 16 || h < 16 || triangles.is_empty() {
        return None;
    }
    for &t in triangles {
        let us = t.map(|i| uvs[i as usize][0]);
        if us.iter().any(|&u| !u.is_finite() || u < -0.02 || u > 1.02) {
            return None;
        }
        if us.iter().any(|&u| u < 0.495) && us.iter().any(|&u| u > 0.505) {
            return None;
        }
    }
    let (y0, y1) = (h / 4, h * 3 / 4);
    let (x0, x1) = (w / 4, w / 2);
    let mut sum = 0.0f64;
    let mut n = 0.0f64;
    for y in y0..y1 {
        for x in x0..x1 {
            let a = picture.rgba[y * w + x];
            let b = picture.rgba[y * w + (w - 1 - x)];
            sum += ((a[0] as f64 - b[0] as f64).abs() + (a[1] as f64 - b[1] as f64).abs() + (a[2] as f64 - b[2] as f64).abs()) / 3.0;
            n += 1.0;
        }
    }
    let mean_diff = (sum / n.max(1.0)) as f32;
    if mean_diff > max_mean_diff {
        return None;
    }
    let block = (w / 32).max(4);
    for by in (y0..y1).step_by(block) {
        for bx in (x0..x1).step_by(block) {
            let (mut bs, mut bn) = (0.0f64, 0.0f64);
            for y in by..(by + block).min(y1) {
                for x in bx..(bx + block).min(x1) {
                    let a = picture.rgba[y * w + x];
                    let b = picture.rgba[y * w + (w - 1 - x)];
                    bs += ((a[0] as f64 - b[0] as f64).abs() + (a[1] as f64 - b[1] as f64).abs() + (a[2] as f64 - b[2] as f64).abs()) / 3.0;
                    bn += 1.0;
                }
            }
            if bn > 0.0 && (bs / bn) as f32 > max_mean_diff * 2.5 {
                return None;
            }
        }
    }
    for uv in uvs.iter_mut() {
        uv[0] = 0.5 + (uv[0] - 0.5).abs();
    }
    Some(mean_diff)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bake_ao_darkens_occluded_surface_and_keeps_open_surface() {
        let mut img = Image::from_fn(32, 32, |_, _| [200, 200, 200, 255]);
        let positions = [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [4.0, 4.0, 0.0], [0.0, 4.0, 0.0]];
        let normals = [[0.0, 0.0, 1.0]; 4];
        let uvs = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let tris = [[0, 1, 2], [0, 2, 3]];
        // Close ceiling directly above the quad blocks the upper hemisphere.
        let roof = [
            [[-1.0, -1.0, 1.2], [5.0, -1.0, 1.2], [5.0, 5.0, 1.2]],
            [[-1.0, -1.0, 1.2], [5.0, 5.0, 1.2], [-1.0, 5.0, 1.2]],
        ];
        bake_ao_and_bump(&mut img, &positions, &normals, &uvs, &tris, &roof, None, None, 0.42, 10.0, 0.60);
        let center = img.rgba[16 * 32 + 16][0];
        assert!(center < 170 && center >= 115, "occluded texel should darken within floor, got {center}");

        let mut open_img = Image::from_fn(32, 32, |_, _| [200, 200, 200, 255]);
        bake_ao_and_bump(&mut open_img, &positions, &normals, &uvs, &tris, &[], None, None, 0.42, 10.0, 0.60);
        assert_eq!(open_img.rgba[16 * 32 + 16][0], 200, "unoccluded texel must stay unchanged");
    }

    /// A square of `n` by `n` places, `side` units wide, `high` above the ground, with its picture on it once.
    struct Sheet {
        positions: Vec<V3>,
        normals: Vec<V3>,
        uvs: Vec<[f32; 2]>,
        triangles: Vec<[u32; 3]>,
        picture: Image,
    }

    impl Sheet {
        fn new(n: u32, left: f32, side: f32, high: f32, picture: Image) -> Sheet {
            let all = || (0..n).flat_map(|y| (0..n).map(move |x| [x as f32 / (n - 1) as f32, y as f32 / (n - 1) as f32]));
            let quads = (0..n - 1).flat_map(|y| (0..n - 1).map(move |x| y * n + x));
            Sheet {
                positions: all().map(|[u, v]| [left + u * side, v * 10.0, high]).collect(),
                normals: all().map(|_| [0.0, 0.0, 1.0]).collect(),
                uvs: all().collect(),
                triangles: quads.flat_map(|i| [[i, i + 1, i + n], [i + 1, i + n + 1, i + n]]).collect(),
                picture,
            }
        }
        fn surface(&self) -> Surface<'_> {
            Surface { positions: &self.positions, normals: &self.normals, uvs: &self.uvs, triangles: &self.triangles, picture: &self.picture }
        }
    }

    fn plain(color: [u8; 4]) -> Image {
        Image::from_fn(64, 64, |_, _| color)
    }

    #[test]
    fn what_is_close_is_painted_and_what_is_far_stands() {
        let skin = Sheet::new(9, 0.0, 10.0, 0.0, plain([200, 100, 50, 255]));
        let beard = Sheet::new(5, 0.0, 5.0, 0.3, plain([10, 20, 30, 255]));
        let haze = Sheet::new(5, 5.0, 2.5, 0.2, plain([0, 0, 0, 128]));
        // As far as a hat's brim over a face that looks ahead: over the top of a head it would still be painted.
        let hat = Sheet::new(5, 7.5, 2.5, CLOSE + CLOSE_ABOVE + 0.1, plain([255, 0, 255, 255]));
        let layers = [beard.surface(), haze.surface(), hat.surface()];
        let out = paint(&skin.surface(), &layers, None, |n, _| 0.5 * n[2]);
        let at = |x: usize| out.rgba[32 * 64 + x];
        assert_eq!(at(10), [5, 10, 15, 255], "a beard hides the skin and takes the light");
        assert_eq!(at(40), [50, 25, 12, 255], "half of the skin is seen through a haze");
        assert_eq!(at(58), [100, 50, 25, 255], "a hat is not painted");
        let left: Vec<usize> = layers.iter().map(|l| standing(&skin.surface(), l).len()).collect();
        assert_eq!(left, [0, 0, hat.triangles.len()]);
    }

    #[test]
    fn a_layer_below_another_is_painted_first() {
        let skin = Sheet::new(3, 0.0, 10.0, 0.0, plain([0, 0, 0, 255]));
        let (low, high) = (Sheet::new(3, 0.0, 10.0, 0.1, plain([255, 0, 0, 255])), Sheet::new(3, 0.0, 10.0, 0.5, plain([0, 255, 0, 255])));
        for layers in [[low.surface(), high.surface()], [high.surface(), low.surface()]] {
            assert_eq!(paint(&skin.surface(), &layers, None, |_, _| 1.0).rgba[32 * 64 + 32], [0, 255, 0, 255]);
        }
    }

    /// The upper half of the picture lies as a flap over the lower one, as a lip over the other, with hair just over it: the hair is on the flap alone.
    #[test]
    fn a_lip_over_the_other_keeps_its_hair_off_it() {
        let (mut skin, over) = (Sheet::new(3, 0.0, 10.0, 0.0, plain([200, 100, 50, 255])), Sheet::new(3, 0.0, 10.0, 0.4, plain([0; 4])));
        let n = skin.positions.len() as u32;
        let half = |uvs: &[[f32; 2]], at: f32| uvs.iter().map(|v| [v[0], v[1] / 2.0 + at]).collect::<Vec<_>>();
        skin.uvs = [half(&skin.uvs, 0.5), half(&over.uvs, 0.0)].concat();
        skin.positions.extend(&over.positions);
        skin.normals.extend(&over.normals);
        skin.triangles.extend(over.triangles.iter().map(|t| t.map(|i| i + n)));
        let hair = Sheet::new(3, 0.0, 10.0, 0.6, plain([10, 20, 30, 255]));
        let out = paint(&skin.surface(), &[hair.surface()], None, |_, _| 1.0);
        let at = |y: usize| out.rgba[y * 64 + 32];
        assert_eq!((at(16), at(48)), ([10, 20, 30, 255], [200, 100, 50, 255]), "the flap, and what is under it");
    }

    #[test]
    fn halves_that_are_not_alike_are_told() {
        let mut face = Sheet::new(9, -5.0, 10.0, 0.0, plain([0; 4]));
        let pairs = halves(&face.positions, &face.uvs).expect("both halves are alike");
        assert!((0..81).all(|i| pairs[i] as usize == i / 9 * 9 + 8 - i % 9));
        face.positions[12][1] += 1.0;
        assert_eq!(halves(&face.positions, &face.uvs), None);
    }

    /// 19.13: what depends on an order by chance comes out otherwise in one of a few runs in the same program.
    #[test]
    fn a_face_is_found_the_same_each_time() {
        // A skin that stands upright, 20 units each way, with a hole for an eye and one for a mouth.
        let n = 41;
        let mut skin = Sheet::new(n, -10.0, 20.0, 0.0, plain([0; 4]));
        for p in &mut skin.positions {
            *p = [p[0] + p[1] * 0.003, 0.3 * (p[0] * 0.9).sin(), p[1] * 2.0 - 10.0];
        }
        let near = |t: &[u32; 3], x: f32, z: f32, far: f32| t.iter().any(|&i| { let p = skin.positions[i as usize]; (p[0] - x).hypot(p[2] - z) < far });
        let left: Vec<[u32; 3]> = skin.triangles.iter().filter(|t| !near(t, 3.0, 4.0, 0.7) && !near(t, 0.0, -1.0, 1.1)).copied().collect();
        skin.triangles = left;
        let first = features(&skin.surface(), &[[3.0, 0.0, 4.0]]);
        assert!(first.lips.len() > 8 && first.lids.len() > 4 && first.middle.is_some(), "{} lips, {} lids", first.lips.len(), first.lids.len());
        for _ in 0..8 {
            let again = features(&skin.surface(), &[[3.0, 0.0, 4.0]]);
            assert_eq!((&again.lips, &again.lids), (&first.lips, &first.lids));
            assert_eq!(again.places, first.places, "to the last bit");
        }
    }

    /// Where the picture is wider the coordinates are too: every place keeps its colour.
    #[test]
    fn a_widened_face_shows_the_same() {
        let picture = Image::from_fn(256, 256, |x, y| [x as u8, y as u8, 0, 255]);
        let mut uvs: Vec<[f32; 2]> = (0..400).map(|i| [(i % 20) as f32 / 20.0 + 0.02, (i / 20) as f32 / 20.0 + 0.02]).collect();
        let before = uvs.clone();
        let out = Features { places: vec![], middle: Some(([0.35, 0.3], [0.65, 0.6])), lips: vec![], lids: vec![] }.widen(&picture, &mut uvs);
        for (uv, old) in uvs.iter().zip(&before) {
            let (new, was) = (texel(&out, *uv), texel(&picture, *old));
            assert!((0..2).all(|k| (new[k] - was[k]).abs() < 3.0), "{old:?} went to {uv:?}: {was:?} became {new:?}");
        }
        let wide = |a: f32, b: f32| { let i = |v: f32| before.iter().position(|u| (u[0] - v).abs() < 1e-3).unwrap(); uvs[i(b)][0] - uvs[i(a)][0] };
        assert!((wide(0.42, 0.57) / wide(0.02, 0.17) - 2.0).abs() < 0.05, "the middle has twice the texels");
    }

    /// A standing hair shell wraps a head box: lower hair near the cheek/jaw/neck must not smear onto skin,
    /// while the scalp behind the ears (farther than CLOSE) must receive hair colour.
    #[test]
    fn a_standing_hair_shell_stays_off_the_face_and_neck() {
        // Upright front-back head box: x in -5..5, y in -5..5 (+y ahead), z in 0..20.
        let face_skin = |x_at: f32, y_at: f32, z_at: f32, nx: f32, ny: f32, nz: f32, side: f32| {
            let mut s = Sheet::new(3, 0.0, side, 0.0, plain([200, 150, 100, 255]));
            for (i, p) in s.positions.iter_mut().enumerate() {
                let (u, v) = (s.uvs[i][0] - 0.5, s.uvs[i][1] - 0.5);
                *p = if ny.abs() > 0.5 {
                    [x_at + u * side, y_at, z_at + v * side]
                } else {
                    [x_at, y_at + u * side, z_at + v * side]
                };
                s.normals[i] = [nx, ny, nz];
            }
            s
        };
        // Combine a cheek strip (front, z=8..14), a back-of-head strip (back, y=-5, z=10..16), and top crown (z=20).
        let mut skin = face_skin(0.0, 5.0, 10.0, 0.0, 1.0, 0.0, 6.0);
        let back = face_skin(0.0, -5.0, 13.0, 0.0, -1.0, 0.0, 6.0);
        let mut combined_uv: Vec<[f32; 2]> = skin.uvs.iter().map(|uv| [uv[0] * 0.5, uv[1]]).collect();
        let n0 = skin.positions.len() as u32;
        skin.positions.extend(back.positions);
        skin.normals.extend(back.normals);
        combined_uv.extend(back.uvs.iter().map(|uv| [0.5 + uv[0] * 0.5, uv[1]]));
        skin.triangles.extend(back.triangles.iter().map(|t| t.map(|i| i + n0)));
        skin.uvs = combined_uv;

        // Hair shell: 0.9 units in front of the lower cheek/jaw (inside CLOSE=1.2) and 1.8 units behind the back of the head (outside CLOSE=1.2).
        let mut hair = face_skin(0.0, 5.9, 10.0, 0.0, 1.0, 0.0, 6.0);
        let hback = face_skin(0.0, -6.8, 13.0, 0.0, -1.0, 0.0, 6.0);
        let hn0 = hair.positions.len() as u32;
        hair.positions.extend(hback.positions);
        hair.normals.extend(hback.normals);
        hair.uvs.extend(hback.uvs);
        hair.triangles.extend(hback.triangles.iter().map(|t| t.map(|i| i + hn0)));
        hair.picture = plain([30, 20, 15, 255]);

        let out = paint(&skin.surface(), &[hair.surface()], None, |_, _| 1.0);
        let cheek = out.rgba[32 * 64 + 16];
        let back_scalp = out.rgba[32 * 64 + 48];
        assert_eq!(cheek, [200, 150, 100, 255], "standing hair must not smear onto the cheek");
        assert_eq!(back_scalp, [30, 20, 15, 255], "standing hair must still cover the back of the head");
    }

    #[test]
    fn paint_over_applies_each_layer_once_outward_with_porter_duff_alpha() {
        // Skin faces +y at y = 0, RGB = [200, 150, 120].
        let skin = Sheet::new(3, 0.0, 4.0, 0.0, plain([200, 150, 120, 255]));
        // Single brow layer has: (a) an outward-facing quad at y = 0.2, (b) a back-facing quad at y = 0.3,
        // and (c) a second outward-facing overlapping quad at y = 0.4 — all semi-transparent black alpha=128.
        let mut brow = Sheet::new(3, 0.0, 4.0, 0.2, plain([0, 0, 0, 128]));
        let n0 = brow.positions.len() as u32;
        let back = Sheet::new(3, 0.0, 4.0, 0.3, plain([0, 0, 0, 128]));
        brow.positions.extend(back.positions);
        brow.normals.extend(back.normals.into_iter().map(|n| [n[0], -n[1], n[2]]));
        brow.uvs.extend(back.uvs);
        brow.triangles.extend(back.triangles.iter().map(|t| [t[0] + n0, t[2] + n0, t[1] + n0]));
        let n1 = brow.positions.len() as u32;
        let front = Sheet::new(3, 0.0, 4.0, 0.4, plain([0, 0, 0, 128]));
        brow.positions.extend(front.positions);
        brow.normals.extend(front.normals);
        brow.uvs.extend(front.uvs);
        brow.triangles.extend(front.triangles.iter().map(|t| t.map(|i| i + n1)));

        let out = paint_over(&skin.surface(), &[brow.surface()], &[false], &[], None, |_, _| 1.0);
        let mid = out.rgba[32 * 64 + 32];
        // Closest outward hit from one layer blends once at ~50% alpha -> [100, 75, 60], never crushed to [0, 0, 0].
        assert!(mid[0] >= 92 && mid[0] <= 108, "expected ~100 R (single outward hit), got {mid:?}");
        assert!(mid[1] >= 68 && mid[1] <= 82, "expected ~75 G (single outward hit), got {mid:?}");
        assert!(mid[2] >= 54 && mid[2] <= 66, "expected ~60 B (single outward hit), got {mid:?}");

        // Two distinct outward layers at alpha=192 (0.75) over [200, 200, 200] must keep Porter-Duff remaining 0.0625 * 200 = 12.5.
        let l1 = Sheet::new(3, 0.0, 4.0, 0.2, plain([0, 0, 0, 192]));
        let l2 = Sheet::new(3, 0.0, 4.0, 0.4, plain([0, 0, 0, 192]));
        let white = Sheet::new(3, 0.0, 4.0, 0.0, plain([200, 200, 200, 255]));
        let out2 = paint_over(&white.surface(), &[l1.surface(), l2.surface()], &[false, false], &[], None, |_, _| 1.0);
        let mid2 = out2.rgba[32 * 64 + 32];
        assert!(mid2[0] >= 10 && mid2[0] <= 16, "Porter-Duff alpha must not crush past 1.0, got {mid2:?}");
    }

    #[test]
    fn mouth_ao_mask_keeps_upper_lip_clear_and_cheeks_shaded() {
        let mut img = Image::from_fn(32, 32, |_, _| [200, 200, 200, 255]);
        let positions = [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [4.0, 4.0, 0.0], [0.0, 4.0, 0.0]];
        let normals = [[0.0, 0.0, 1.0]; 4];
        let uvs = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        let tris = [[0, 1, 2], [0, 2, 3]];
        let roof = [
            [[-1.0, -1.0, 1.2], [5.0, -1.0, 1.2], [5.0, 5.0, 1.2]],
            [[-1.0, -1.0, 1.2], [5.0, 5.0, 1.2], [-1.0, 5.0, 1.2]],
        ];
        // Mask out left half (x < 2.0) completely, keep right half (x >= 2.0) shaded.
        let mask = |p: V3| if p[0] < 2.0 { 0.0 } else { 1.0 };
        bake_ao_and_bump_masked(&mut img, &positions, &normals, &uvs, &tris, &roof, None, None, 0.42, 10.0, 0.60, Some(&mask));
        assert!(img.rgba[16 * 32 + 4][0] >= 195, "masked upper-lip side must stay bright, got {}", img.rgba[16 * 32 + 4][0]);
        assert!(img.rgba[16 * 32 + 28][0] <= 170, "unmasked cheek side must keep AO shade, got {}", img.rgba[16 * 32 + 28][0]);
    }

    #[test]
    fn mirror_half_folds_symmetric_and_refuses_asymmetric_or_crossing() {
        let sym = Image::from_fn(64, 64, |x, _| {
            let d = (x as i32 - 32).unsigned_abs() as u8;
            [120 + d, 90 + d, 70 + d, 255]
        });
        let mut uvs = [[0.1, 0.2], [0.4, 0.2], [0.5, 0.8], [0.9, 0.2]];
        let tris = [[0, 1, 2]];
        assert!(mirror_half_if_symmetric(&sym, &mut uvs, &tris, 12.0).is_some());
        assert!((uvs[0][0] - 0.9).abs() < 1e-4 && (uvs[2][0] - 0.5).abs() < 1e-4);

        // Midline-crossing triangle rejected.
        let mut cross_uv = [[0.2, 0.2], [0.8, 0.2], [0.5, 0.8]];
        assert!(mirror_half_if_symmetric(&sym, &mut cross_uv, &[[0, 1, 2]], 12.0).is_none());

        // Localized scar/eyepatch asymmetry rejected.
        let mut scar = sym.clone();
        for y in 24..34 {
            for x in 18..28 {
                scar.rgba[y * 64 + x] = [255, 255, 255, 255];
            }
        }
        let mut scar_uv = [[0.1, 0.2], [0.4, 0.2], [0.5, 0.8]];
        assert!(mirror_half_if_symmetric(&scar, &mut scar_uv, &[[0, 1, 2]], 12.0).is_none());
    }
}
