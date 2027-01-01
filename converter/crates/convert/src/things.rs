//! What comes with a room and has a model of its own, as a models file (format/model.md): one part for each kind and scale.

use crate::{model, texture};
use gamedata::{turn, Game, Transform};
use rayon::prelude::*;
use room::mesh::error_for;
use room::rest;
use room::sheet::{self, Piece, Spot};
use room::{Alpha, Image, Indexed, Mesh, Point};
use std::collections::{BTreeMap, BTreeSet};

/// Sheets for the pictures: small, so that each has its own palette.
const SHEET: u32 = 128;
/// Part of a sheet that pieces of all shapes fill.
const FILLED: f32 = 0.8;
/// A picture that goes on for more repeats than this is no piece of a sheet: it gets a texture of its own.
const REPEATS: f32 = 2.0;
const OWN_SIDE: u32 = 64;
/// Glass thinner than this, by the alpha of its picture where it is used, is seen through. A bottle is as good as solid, and has nothing in it.
const CLEAR: f32 = 0.6;
/// The panes of a place share a sheet: they have dust and scratches to show.
const PANES: u32 = 64;
/// What one stands before, to read it and to use it: triangles for each unit of its reach and at most, texels for each square unit, and for
/// one picture from and to. From a step away there are about 20 dots of the screen to a square unit. A small picture has less to show: of its
/// own texels it gets one of so many.
const NEAR_TRIANGLES: (f32, f32) = (40.0, 4000.0);
const NEAR_TEXELS: (f32, f32, f32) = (22.0, 4096.0, 32768.0);
const NEAR_OF: f32 = 8.0;
/// Its sheets, from the smallest: their side, and how many.
const NEAR_SHEETS: [(u32, usize); 5] = [(128, 1), (128, 2), (256, 1), (256, 2), (256, 3)];
/// How far a surface may move in what is shown of a thing that is 40 pixels across or less, as a part of its reach: a pixel and a half
/// there. The engine shows it from 20 times its reach on (`COARSE` in runtime/play/play.cpp).
const COARSE_ERROR: f32 = 0.09;

/// The hands, right and left, whose bones what is worn hangs on; and a skeleton and a movement that has them closed.
const HANDS: [&str; 2] = ["Bip01 R Hand", "Bip01 L Hand"];
const SKELETON: &str = "meshes\\characters\\_male\\skeleton.nif";
const FISTS: &str = "meshes\\characters\\_male\\h2haim.kf";
/// So many weapons can be worn: there is no more space for them in the file's header (format/model.md).
const WORN: usize = 6;
/// Triangles of what is on one hand, and how far its surface may move for that. A chain between fingers has ten times as many in the game's file.
const ON_HAND: (usize, f32) = (300, 5.0);
/// What goes around a hand is lifted so far off it, and is at least so thick: our hands have fewer triangles than the game's, and their skin came
/// through tape in patches. Tags and chains only would become thick.
const LIFTED: (f32, f32) = (0.45, 3.5);
/// Corners less than this from each other are in one place.
const SAME: f32 = 0.002;

#[derive(Debug, Clone, Default)]
pub struct Kind {
    pub model: String,
    pub scale: f32,
    /// In place of the model's own.
    pub picture: Option<String>,
    /// One stands before it and uses it.
    pub near: bool,
    /// Nodes of the model that are not shown.
    pub unseen: Vec<String>,
    /// In the hands these are seen in its place, one on the right hand and one on the left. Only for the first `fixed`.
    pub worn: Option<[String; 2]>,
}

#[derive(Debug, Default)]
pub struct Things {
    /// The models file; empty when there is nothing to see.
    pub file: Vec<u8>,
    /// The part of each kind; `None` for one with nothing that can be shown.
    pub parts: Vec<Option<u16>>,
    pub triangles: usize,
    /// What the textures take of the graphics memory.
    pub texture_bytes: usize,
    pub notes: Vec<String>,
}

/// A mesh with its picture, before it is on a sheet.
struct Shown {
    texture: String,
    alpha: Alpha,
    whole: bool,
    near: bool,
    mesh: Mesh,
    /// From far away.
    far: Mesh,
}

/// Path of a picture, what its alpha is used for, and whether that means nothing.
type Key = (String, Alpha, bool);
type Pictures = BTreeMap<Key, Option<Image>>;
/// A kind and one of its meshes, with what its picture needs of a sheet.
type Placed = ((usize, usize), Piece);

impl Shown {
    fn key(&self) -> Key {
        (self.texture.clone(), self.alpha, self.whole)
    }
}

/// The light from above only: the engine multiplies by that of the place.
fn light(up: f32) -> f32 {
    0.82 + 0.24 * up
}

/// About so much is that of the place. What shines by itself has to be as much stronger, up to what a corner can hold.
const AMID: f32 = 0.5;
const MOST: f32 = 1.9;

fn lit(own: &model::Own, up: f32) -> [f32; 3] {
    if own.unlit {
        return [1.0; 3];
    }
    let l = own.light([light(up) * AMID; 3]).map(|v| v / AMID);
    let most = l[0].max(l[1]).max(l[2]);
    l.map(|v| v * (MOST / most.max(1e-3)).min(1.0))
}

/// `colors`: what the place does to textures (`gamedata::Grade`). `bytes`: graphics memory for the pictures at most. The first `fixed` kinds always are the first parts, empty when there is nothing
/// to show.
pub fn build(game: &Game, kinds: &[Kind], fixed: usize, bytes: usize, colors: &[[f32; 3]; 3]) -> Things {
    let kinds_worn: Vec<(usize, &[String; 2])> = kinds.iter().take(fixed).enumerate().filter_map(|(i, k)| Some((i, k.worn.as_ref()?))).take(WORN).collect();
    let fists: Vec<Option<Bones>> = if kinds_worn.is_empty() { vec![] } else { HANDS.iter().map(|h| closed(game, h).ok()).collect() };
    let sits = &|model: &str, side: usize| -> Option<gamedata::Model> { Some(on_hand(&game.model(model).ok()?, HANDS[side], fists[side].as_ref()?)) };
    // What is worn comes behind the first parts, two for each.
    let worn: Vec<gamedata::Model> = kinds_worn.iter().flat_map(|&(_, models)| (0..2).map(move |side| sits(&models[side], side).unwrap_or_default())).collect();
    let look = |picture: &str| texture::read(game, picture, 128, true).ok();
    let one = |k: &Kind, held: bool| game.model(&k.model).map_or((vec![], 0), |m| shown(&look, k, m, held));
    let (first, others) = kinds.split_at(fixed);
    let glove = Kind { scale: 1.0, ..Default::default() };
    let mut all: Vec<(Vec<Shown>, usize)> = first.par_iter().map(|k| one(k, true)).collect();
    all.extend(worn.into_iter().map(|m| shown(&look, &glove, m, true)).map(|(shown, glows)| (plain(shown), glows)));
    all.par_extend(others.par_iter().map(|k| one(k, false)));
    let (mut read, glows): (Vec<Vec<Shown>>, Vec<usize>) = all.into_iter().unzip();
    let own = fixed;
    let fixed = fixed + 2 * kinds_worn.len();
    // Nobody sees them from so far away.
    read[own..fixed].iter_mut().flatten().for_each(|s| s.far = Mesh::default());
    let mut pictures = Pictures::new();
    for s in read.iter().flatten() {
        pictures.entry(s.key()).or_default();
    }
    let near: BTreeSet<Key> = read.iter().flatten().filter(|s| s.near).map(Shown::key).collect();
    let arms: BTreeSet<Key> = read.iter().take(fixed).flatten().map(Shown::key).collect();
    pictures.par_iter_mut().for_each(|(key, i)| {
        *i = texture::read(game, &key.0, if near.contains(key) { 1024 } else { 256 }, key.1 != Alpha::Opaque && !key.2).ok().map(|mut i| {
            i.mix(colors);
            if arms.contains(key) {
                texture::in_hand(&mut i);
            }
            i
        });
    });
    let mut out = pack(&read, &pictures, fixed, bytes);
    let gloves: Vec<Option<u16>> = out.parts.drain(own..fixed).collect();
    let wears = kinds_worn.iter().zip(gloves.as_chunks::<2>().0).map(|(w, g)| (w.0 as u16, *g));
    if !in_hands(&mut out.file, wears) {
        out.notes.push("what is worn on hands cannot be shown there".into());
    }
    let glows: usize = glows.iter().sum();
    if glows > 0 {
        out.notes.push(format!("{glows} shapes of light or smoke on things left out"));
    }
    out
}

/// Tells the engine what is seen in the hands in place of a part: on the right hand and on the left one. False when something of it cannot be told.
fn in_hands(file: &mut [u8], wears: impl Iterator<Item = (u16, [Option<u16>; 2])>) -> bool {
    let mut whole = true;
    for (n, (part, [right, left])) in wears.enumerate() {
        let entry = [Some(part), right, left.or(Some(0))].map(|p| p.and_then(|p| u8::try_from(p).ok()));
        let (Some(to), [Some(part), Some(right), Some(left)]) = (file.get_mut(40 + 4 * n..44 + 4 * n).filter(|_| n < WORN), entry) else {
            whole = false;
            continue;
        };
        to.copy_from_slice(&[part, right, left, 0]);
    }
    whole
}

/// Bones by name, and where each is.
type Bones = Vec<(String, Transform)>;

/// A hand and its fingers, in the hand's own space, as they are when it is a fist.
fn closed(game: &Game, hand: &str) -> Result<Bones, String> {
    let (skeleton, fists) = (game.skeleton(SKELETON)?, game.motion(FISTS)?);
    let first = skeleton.find(hand).ok_or("no hand")?;
    let mut at: Vec<Option<Transform>> = vec![None; skeleton.names.len()];
    at[first] = Some(Transform::IDENTITY);
    for b in first + 1..at.len() {
        let Some(above) = skeleton.parents[b].and_then(|p| at[p]) else { continue };
        let mut own = skeleton.locals[b];
        if let Some((_, t)) = fists.tracks.iter().find(|t| t.0 == skeleton.names[b]) {
            own.translation = t.translation(0.0).unwrap_or(own.translation);
            own.rotation = t.rotation(0.0).map_or(own.rotation, gamedata::from_quat);
        }
        at[b] = Some(above.after(&own));
    }
    Ok(skeleton.names.into_iter().zip(at).filter_map(|(n, t)| Some((n, t?))).collect())
}

/// What of a model hangs on one hand, in the space of that hand's bone, stiff as it is with the hand `closed`. The hand itself is left out: every
/// body has its own.
fn on_hand(file: &gamedata::Model, hand: &str, closed: &[(String, Transform)]) -> gamedata::Model {
    let side = |bone: &str| bone.split(' ').nth(1).filter(|s| matches!(*s, "L" | "R")).map(str::to_owned);
    let mut out = gamedata::Model::default();
    for s in &file.shapes {
        let Some((bones, shares)) = s.skin.as_ref().filter(|k| !k.stump && !s.material.skin).and_then(|k| k.holds.as_ref()) else { continue };
        let whole = bones.iter().find(|b| b.0 == hand).map(|b| b.1);
        // From the model into the hand's space along each of the bones; those above the hand go with it. None: it belongs to the other hand.
        let into: Vec<Option<Transform>> = bones.iter().map(|(name, into)| match closed.iter().find(|c| c.0 == *name) {
            Some((_, at)) => Some(at.after(into)),
            None => whole.filter(|_| side(name).is_none_or(|s| Some(s) == side(hand))),
        }).collect();
        let place = |v: usize| -> Option<([f32; 3], [f32; 3])> {
            let on: Vec<(&Transform, f32)> = shares[v].iter().filter_map(|&(b, share)| Some((into[b].as_ref()?, share))).collect();
            let sum: f32 = on.iter().map(|o| o.1).sum();
            if sum <= shares[v].iter().map(|s| s.1).sum::<f32>() / 2.0 { return None }
            let mean = |f: &dyn Fn(&Transform) -> [f32; 3]| on.iter().fold([0.0f32; 3], |a, (t, share)| { let p = f(t); std::array::from_fn(|i| a[i] + p[i] * share / sum) });
            let up = s.normals.get(v).map_or([0.0; 3], |n| mean(&|t| turn(&t.rotation, *n)));
            let long = up.iter().map(|u| u * u).sum::<f32>().sqrt().max(1e-6);
            Some((mean(&|t| t.place(s.positions[v])), up.map(|u| u / long)))
        };
        let placed: Vec<Option<([f32; 3], [f32; 3])>> = (0..s.positions.len()).map(place).collect();
        let triangles: Vec<[u32; 3]> = s.triangles.iter().copied().filter(|t| t.iter().all(|&i| placed[i as usize].is_some())).collect();
        if triangles.is_empty() { continue }
        out.shapes.push(gamedata::Shape {
            name: s.name.clone(),
            material: s.material.clone(),
            positions: placed.iter().map(|p| p.unwrap_or_default().0).collect(),
            normals: if s.normals.is_empty() { vec![] } else { placed.iter().map(|p| p.unwrap_or_default().1).collect() },
            uvs: s.uvs.clone(),
            colors: s.colors.clone(),
            counted: triangles.len(),
            triangles,
            ..Default::default()
        });
    }
    out
}

/// Cloth and straps are often there twice in one place, once for each side, as the game leaves out what faces away. Nothing is left out here: both would
/// be seen at once, in dots and lines of one through the other. The one that faces away from the middle stays.
fn one_side(positions: &[[f32; 3]], triangles: &mut Vec<[u32; 3]>) {
    let of = |t: &[u32; 3]| t.map(|i| positions[i as usize]);
    let middle: [f32; 3] = std::array::from_fn(|k| {
        let all = triangles.iter().flatten().map(|&i| positions[i as usize][k]);
        (all.clone().fold(f32::MAX, f32::min) + all.fold(f32::MIN, f32::max)) / 2.0
    });
    let outward = |t: &[u32; 3]| -> f32 {
        let [a, b, c] = of(t);
        let [u, v, w]: [[f32; 3]; 3] = [std::array::from_fn(|k| b[k] - a[k]), std::array::from_fn(|k| c[k] - a[k]), std::array::from_fn(|k| (a[k] + b[k] + c[k]) / 3.0 - middle[k])];
        (0..3).map(|k| (u[(k + 1) % 3] * v[(k + 2) % 3] - u[(k + 2) % 3] * v[(k + 1) % 3]) * w[k]).sum()
    };
    let near = |a: &[f32; 3], b: &[f32; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < SAME);
    let twins = |a: &[u32; 3], b: &[u32; 3]| {
        let (a, b) = (of(a), of(b));
        a.iter().all(|p| b.iter().any(|q| near(p, q))) && b.iter().all(|q| a.iter().any(|p| near(p, q)))
    };
    // The two are not the same to the last digit, so in order of the lowest corner they may stand a few places from each other.
    let low = |t: &[u32; 3]| of(t).iter().map(|p| p[0]).fold(f32::MAX, f32::min);
    let mut order: Vec<usize> = (0..triangles.len()).collect();
    order.sort_by(|&a, &b| low(&triangles[a]).total_cmp(&low(&triangles[b])));
    let mut gone = vec![false; triangles.len()];
    for (n, &i) in order.iter().enumerate() {
        for &j in order[n + 1..].iter().take_while(|&&j| low(&triangles[j]) - low(&triangles[i]) < SAME) {
            if !gone[i] && !gone[j] && twins(&triangles[i], &triangles[j]) {
                gone[if outward(&triangles[i]) < outward(&triangles[j]) { i } else { j }] = true;
            }
        }
    }
    let mut gone = gone.into_iter();
    triangles.retain(|_| !gone.next().unwrap_or(false));
}

/// Puts the meshes of each kind on as few textures as `bytes` allow, and writes the file.
fn pack(read: &[Vec<Shown>], pictures: &Pictures, fixed: usize, bytes: usize) -> Things {
    let mut out = Things::default();
    // Pieces of sheets, for each kind together, the few pictures that repeat, clear panes, and what is looked at from near by.
    let (mut pieces, mut alone): (Vec<Vec<(usize, Piece)>>, BTreeMap<Key, Vec<(usize, usize)>>) = (vec![], BTreeMap::new());
    let (mut panes, mut near): (Vec<Placed>, Vec<Placed>) = (vec![], vec![]);
    for (k, all) in read.iter().enumerate() {
        let mut own = vec![];
        for (i, s) in all.iter().enumerate() {
            let Some(image) = &pictures[&s.key()] else { continue };
            let (low, high) = sheet::used(s.mesh.triangles.iter().map(|t| t.map(|i| s.mesh.points[i as usize].uv)));
            let clear = s.alpha == Alpha::Blend;
            if !clear && (0..2).any(|a| high[a] - low[a] > REPEATS) {
                alone.entry(s.key()).or_default().push((k, i));
                continue;
            }
            let texels = (0..2).map(|a| (high[a] - low[a]) * [image.width, image.height][a] as f32).product::<f32>();
            let piece = Piece { image: image.clone(), low, high, weight: (area(&s.mesh) * 2.0).clamp(300.0, 9000.0).min(texels) };
            if clear {
                panes.push(((k, i), piece));
                continue;
            }
            if s.near {
                let weight = (area(&s.mesh) * NEAR_TEXELS.0).min(texels / NEAR_OF).clamp(NEAR_TEXELS.1, NEAR_TEXELS.2);
                near.push(((k, i), Piece { weight: weight.min(texels), ..piece.clone() }));
            }
            own.push((i, piece));
        }
        pieces.push(own);
    }
    let mut textures: Vec<Indexed> = vec![];
    // For each kind and mesh: its texture, and its place on the sheet if it is on one.
    let mut spots: BTreeMap<(usize, usize), (usize, Option<Spot>)> = BTreeMap::new();
    let mut left = bytes;
    for (key, users) in &alone {
        let cost = room::gsmem::texture(OWN_SIDE, OWN_SIDE);
        let Some(image) = pictures[key].clone().filter(|_| left >= cost) else {
            out.notes.push("a picture that repeats does not fit, what uses it is left out".into());
            continue;
        };
        left -= cost;
        textures.push(texture::even(&texture::smaller(image, OWN_SIDE)).index(key.1));
        users.iter().for_each(|u| _ = spots.insert(*u, (textures.len() - 1, None)));
    }
    // The panes last, but their space first: without one a thing is only without its dust.
    let pane_cost = room::gsmem::texture(PANES, PANES);
    if !panes.is_empty() && left >= pane_cost + room::gsmem::texture(SHEET, SHEET) {
        left -= pane_cost;
    } else if !std::mem::take(&mut panes).is_empty() {
        out.notes.push("clear panes do not fit, they are left out".into());
    }
    // What is looked at from near by has sheets of its own when they fit beside those that all others want.
    let full = |side: u32| (side * side) as f32 * FILLED;
    let others: f32 = pieces.iter().enumerate().flat_map(|(k, p)| p.iter().map(move |p| (k, p))).filter(|(k, p)| !read[*k][p.0].near).map(|(_, p)| p.1.weight).sum();
    let spare = left.saturating_sub((others / full(SHEET)).ceil() as usize * room::gsmem::texture(SHEET, SHEET));
    let much: f32 = near.iter().map(|p| p.1.weight).sum();
    let fits: Vec<(u32, usize)> = NEAR_SHEETS.into_iter().filter(|(side, n)| room::gsmem::texture(*side, *side) * n <= spare).collect();
    let own = fits.iter().find(|(side, n)| much <= full(*side) * *n as f32).or(fits.last()).filter(|_| much > 0.0);
    if let Some(&(side, count)) = own {
        near.sort_by(|a, b| b.1.weight.total_cmp(&a.1.weight).then(a.0.cmp(&b.0)));
        let mut on: Vec<Vec<Placed>> = vec![vec![]; count];
        let filled = |s: &Vec<Placed>| s.iter().map(|p| p.1.weight).sum::<f32>();
        for p in near {
            on.iter_mut().min_by(|a, b| filled(a).total_cmp(&filled(b))).expect("at least one sheet").push(p);
        }
        for s in on.iter().filter(|s| !s.is_empty()) {
            let Some((image, places)) = sheet::pack(&s.iter().map(|p| p.1.clone()).collect::<Vec<_>>(), side, side) else { continue };
            left -= room::gsmem::texture(side, side);
            let cutout = s.iter().any(|p| read[p.0.0][p.0.1].alpha == Alpha::Cutout);
            textures.push(image.index(if cutout { Alpha::Cutout } else { Alpha::Opaque }));
            s.iter().zip(places).for_each(|(p, at)| _ = spots.insert(p.0, (textures.len() - 1, Some(at))));
        }
        out.notes.push(format!("pictures of what is used: {count} sheets of {side} for {:.1}", much / full(side)));
        pieces.iter_mut().enumerate().for_each(|(k, all)| all.retain(|p| !spots.contains_key(&(k, p.0))));
    }
    let wanted = |k: usize| pieces[k].iter().map(|p| p.1.weight).sum::<f32>();
    let total: f32 = (0..pieces.len()).map(wanted).sum();
    let most = left / room::gsmem::texture(SHEET, SHEET);
    let sheets = ((total / ((SHEET * SHEET) as f32 * FILLED)).ceil() as usize).min(most);
    if sheets < (total / ((SHEET * SHEET) as f32 * FILLED)).ceil() as usize {
        out.notes.push(format!("pictures of things made smaller: {sheets} sheets for {:.1}", total / ((SHEET * SHEET) as f32 * FILLED)));
    }
    // The kinds with most to show first, each on the sheet with most left.
    let mut order: Vec<usize> = (0..pieces.len()).filter(|&k| !pieces[k].is_empty()).collect();
    order.sort_by(|&a, &b| wanted(b).total_cmp(&wanted(a)).then(a.cmp(&b)));
    let mut on: Vec<(f32, Vec<usize>)> = vec![(0.0, vec![]); sheets];
    for k in order {
        let Some(s) = on.iter_mut().min_by(|a, b| a.0.total_cmp(&b.0)) else { break };
        s.0 += wanted(k);
        s.1.push(k);
    }
    for (_, kinds) in on.iter().filter(|s| !s.1.is_empty()) {
        let on_it: Vec<(usize, usize, &Piece)> = kinds.iter().flat_map(|&k| pieces[k].iter().map(move |(i, p)| (k, *i, p))).collect();
        let all: Vec<Piece> = on_it.iter().map(|p| p.2.clone()).collect();
        let Some((image, places)) = sheet::pack(&all, SHEET, SHEET) else {
            out.notes.push(format!("{} pictures do not fit on a sheet, what uses them is left out", all.len()));
            continue;
        };
        let cutout = on_it.iter().any(|&(k, i, _)| read[k][i].alpha == Alpha::Cutout);
        textures.push(image.index(if cutout { Alpha::Cutout } else { Alpha::Opaque }));
        on_it.iter().zip(places).for_each(|(&(k, i, _), s)| _ = spots.insert((k, i), (textures.len() - 1, Some(s))));
    }
    // The engine draws the batches of a part from its first clear one on after everything solid, so their texture is the last.
    let on: Vec<Piece> = panes.iter().map(|p| p.1.clone()).collect();
    if let Some((image, places)) = (!on.is_empty()).then(|| sheet::pack(&on, PANES, PANES)).flatten() {
        textures.push(image.index(Alpha::Blend));
        panes.iter().zip(places).for_each(|(p, at)| _ = spots.insert(p.0, (textures.len() - 1, Some(at))));
    }

    let part = |k: usize, which: fn(&Shown) -> &Mesh| -> Vec<Mesh> {
        let mut meshes: BTreeMap<usize, Mesh> = BTreeMap::new();
        for (i, s) in read[k].iter().enumerate() {
            let Some(&(texture, spot)) = spots.get(&(k, i)).filter(|_| !which(s).triangles.is_empty()) else { continue };
            let mesh = meshes.entry(texture).or_insert_with(|| Mesh { texture, ..Default::default() });
            for t in &which(s).triangles {
                let points = t.map(|i| which(s).points[i as usize]);
                let first = sheet::tile(points.map(|p| p.uv));
                let at = mesh.points.len() as u32;
                mesh.points.extend(points.map(|p| Point { uv: spot.map_or(p.uv, |s| s.uv(std::array::from_fn(|a| p.uv[a] - first[a]))), ..p }));
                mesh.triangles.push([at, at + 1, at + 2]);
            }
        }
        meshes.into_values().collect()
    };
    let count = |p: &[Mesh]| p.iter().map(|m| m.triangles.len()).sum::<usize>();
    let (mut parts, mut coarse, mut fewer) = (vec![], vec![], [0; 2]);
    for k in 0..read.len() {
        let fine = part(k, |s| &s.mesh);
        let shows = !fine.is_empty();
        out.parts.push(shows.then_some(parts.len() as u16));
        if shows {
            let far = part(k, |s| &s.far);
            if count(&far) > 0 && count(&far) * 5 <= count(&fine) * 3 {
                fewer = [fewer[0] + count(&fine), fewer[1] + count(&far)];
                coarse.push((parts.len(), far));
            }
        }
        if shows || k < fixed {
            parts.push(fine);
        }
    }
    out.triangles = parts.iter().map(|p| count(p)).sum();
    if !coarse.is_empty() {
        out.notes.push(format!("{} of {} things are shown with {} triangles in place of {} from far away", coarse.len(), parts.len(), fewer[1], fewer[0]));
    }
    let mut instead = vec![0; parts.len()];
    for (fine, far) in coarse {
        instead[fine] = parts.len() as u32;
        parts.push(far);
    }
    out.texture_bytes = textures.iter().map(|t| room::gsmem::texture(t.width, t.height)).sum();
    if parts.iter().any(|p| !p.is_empty()) {
        out.file = room::model::write_coarse(&textures, &parts, &instead);
    }
    out
}

/// How much one sees of a picture where these triangles use it, 0 to 1.
fn covers(image: &Image, uvs: &[[f32; 2]], triangles: &[[u32; 3]]) -> f32 {
    let at = |uv: [f32; 2]| {
        let [x, y]: [u32; 2] = std::array::from_fn(|a| { let side = [image.width, image.height][a]; (uv[a].rem_euclid(1.0) * side as f32) as u32 % side });
        f32::from(image.rgba[(y * image.width + x) as usize][3]) / 255.0
    };
    // Many places on each: a pane may be two triangles.
    const STEPS: u32 = 12;
    let places: Vec<[f32; 3]> = (0..STEPS).flat_map(|a| (0..STEPS - a).map(move |b| [a, b].map(|v| (v as f32 + 0.33) / STEPS as f32))).map(|[a, b]| [a, b, 1.0 - a - b]).collect();
    let (mut sum, mut all) = (0.0, 0.0);
    for t in triangles {
        let c = t.map(|i| uvs[i as usize]);
        sum += places.iter().map(|w| at(std::array::from_fn(|a| (0..3).map(|i| c[i][a] * w[i]).sum()))).sum::<f32>();
        all += places.len() as f32;
    }
    sum / f32::max(all, 1.0)
}

/// The meshes of a kind, reduced, in its own space; and how many shapes only add light. `held`: it can be in somebody's hand, where nothing is
/// drawn after everything solid. `look`: a picture, small, to see how clear it is.
fn shown(look: &dyn Fn(&str) -> Option<Image>, kind: &Kind, mut file: gamedata::Model, held: bool) -> (Vec<Shown>, usize) {
    file.shapes.retain(|s| !kind.unseen.iter().any(|n| s.name == *n || s.path.iter().any(|p| p.0 == *n)));
    let mut all: Vec<Shown> = vec![];
    let mut glows = 0;
    for mut p in model::read(&file).amid(AMID).parts {
        if let Some(picture) = &kind.picture {
            p.texture.clone_from(picture);
        }
        if p.alpha == Alpha::Add {
            glows += 1;
            continue;
        }
        if held {
            one_side(&p.positions, &mut p.triangles);
        }
        let clear = || look(&p.texture).is_some_and(|i| covers(&i, &p.uvs, &p.triangles) < CLEAR);
        let alpha = match p.alpha {
            Alpha::Cutout => Alpha::Cutout,
            Alpha::Blend if !held && !p.whole && clear() => Alpha::Blend,
            _ => Alpha::Opaque,
        };
        let points = (0..p.positions.len()).map(|i| {
            let lit = lit(&p.own, p.normals[i][2]);
            Point { position: p.positions[i].map(|v| v * kind.scale), normal: [0.0; 3], uv: p.uvs[i], color: std::array::from_fn(|c| p.colors[i][c] * lit[c]) }
        });
        let i = all.iter().position(|s| s.texture == p.texture && s.alpha == alpha && s.whole == p.whole).unwrap_or_else(|| {
            all.push(Shown { texture: p.texture.clone(), alpha, whole: p.whole, near: kind.near, mesh: Mesh::default(), far: Mesh::default() });
            all.len() - 1
        });
        let mesh = &mut all[i].mesh;
        let first = mesh.points.len() as u32;
        mesh.points.extend(points);
        mesh.triangles.extend(p.triangles.iter().map(|t| t.map(|i| i + first)));
    }
    let reach = all.iter().flat_map(|s| &s.mesh.points).map(|p| p.position.iter().map(|v| v * v).sum::<f32>().sqrt()).fold(0.0, f32::max);
    // A bottle has less to show than a door.
    let budget = if kind.near { (reach * NEAR_TRIANGLES.0).clamp(150.0, NEAR_TRIANGLES.1) } else { (reach * 6.0).clamp(150.0, 700.0) } as usize;
    let pieces: Vec<Vec<Mesh>> = all.iter().map(|s| s.mesh.weld().pieces()).collect();
    let at = |e: f32| -> Vec<Vec<Mesh>> { pieces.iter().map(|p| p.iter().map(|m| m.simplify_piece(e, &[])).collect()).collect() };
    let error = error_for(budget, reach.max(1.0) / 8.0, |e| at(e).iter().flatten().map(|m| m.triangles.len()).sum()).unwrap_or(reach.max(1.0) / 8.0);
    let far = pieces.iter().map(|p| joined(p.iter().map(|m| m.simplify_far(reach * COARSE_ERROR, 1.0))));
    let mut near = at(error).into_iter().flatten().collect::<Vec<_>>();
    rest::keep_before(&pieces.concat(), &mut near, crate::BEFORE, |_| false);
    let mut near = near.into_iter();
    for (s, (pieces, far)) in all.iter_mut().zip(pieces.iter().zip(far)) {
        (s.mesh, s.far) = (joined(near.by_ref().take(pieces.len())), far);
    }
    all.retain(|s| !s.mesh.triangles.is_empty());
    (all, glows)
}

/// What a hand wears without the detail that nobody sees there, as `shown` keeps every edge of a picture and every small piece.
fn plain(mut all: Vec<Shown>) -> Vec<Shown> {
    let count = |all: &[Mesh]| all.iter().map(|m| m.triangles.len()).sum::<usize>();
    let at = |e: f32| -> Vec<Mesh> { all.iter().map(|s| joined(s.mesh.pieces().iter().map(|m| m.simplify_far(e, 1.0)))).collect() };
    if all.iter().map(|s| s.mesh.triangles.len()).sum::<usize>() > ON_HAND.0 {
        let error = error_for(ON_HAND.0, ON_HAND.1, |e| count(&at(e))).unwrap_or(ON_HAND.1);
        let less = at(error);
        all.iter_mut().zip(less).for_each(|(s, m)| s.mesh = m);
        all.retain(|s| !s.mesh.triangles.is_empty());
    }
    all.iter_mut().for_each(|s| s.mesh = joined(s.mesh.pieces().into_iter().map(lifted)));
    all
}

/// A piece that goes around a hand, a little larger.
fn lifted(mut m: Mesh) -> Mesh {
    let side = |k: usize| m.points.iter().map(|p| p.position[k]).fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v), a.1.max(v)));
    if (0..3).map(side).any(|(low, high)| high - low < LIFTED.1) { return m }
    // The points in one place go one way, whatever picture they have.
    let at = |m: &Mesh, i: u32| m.points[i as usize].position.map(|v| (v + 0.0).to_bits());
    let mut ways: BTreeMap<[u32; 3], [f32; 3]> = BTreeMap::new();
    for t in &m.triangles {
        let [a, b, c] = t.map(|i| m.points[i as usize].position);
        let [u, v]: [[f32; 3]; 2] = [std::array::from_fn(|k| b[k] - a[k]), std::array::from_fn(|k| c[k] - a[k])];
        for i in t {
            let way = ways.entry(at(&m, *i)).or_default();
            (0..3).for_each(|k| way[k] += u[(k + 1) % 3] * v[(k + 2) % 3] - u[(k + 2) % 3] * v[(k + 1) % 3]);
        }
    }
    for i in 0..m.points.len() {
        let Some(way) = ways.get(&at(&m, i as u32)) else { continue };
        let long = way.iter().map(|w| w * w).sum::<f32>().sqrt().max(1e-6);
        (0..3).for_each(|k| m.points[i].position[k] += way[k] / long * LIFTED.0);
    }
    m
}

fn joined(pieces: impl Iterator<Item = Mesh>) -> Mesh {
    let mut all = Mesh::default();
    for m in pieces {
        let first = all.points.len() as u32;
        all.points.extend(&m.points);
        all.triangles.extend(m.triangles.iter().map(|t| t.map(|i| i + first)));
    }
    all
}

fn area(m: &Mesh) -> f32 {
    m.triangles.iter().map(|t| crate::area(&t.map(|i| m.points[i as usize].position))).sum()
}

#[cfg(test)]
mod tests {
    use super::*;
    use playcheck::{check_cast, Aligned};

    /// A square board of 20 units whose picture goes on `times` times.
    fn board(texture: &str, times: f32) -> Vec<Shown> {
        let corner = |x: f32, y: f32| Point { position: [x * 20.0, y * 20.0, 0.0], normal: [0.0; 3], uv: [x * times, y * times], color: [0.5; 3] };
        let mesh = Mesh { points: vec![corner(0.0, 0.0), corner(1.0, 0.0), corner(1.0, 1.0), corner(0.0, 1.0)], triangles: vec![[0, 1, 2], [0, 2, 3]], ..Default::default() };
        vec![Shown { texture: texture.into(), alpha: Alpha::Opaque, whole: true, near: false, mesh, far: Mesh::default() }]
    }
    fn picture(side: u32, texel: [u8; 4]) -> Option<Image> {
        Some(Image { width: side, height: side, rgba: vec![texel; (side * side) as usize] })
    }
    /// Texels under a square board of `side` units with its whole picture on it.
    fn texels(t: &Things, part: usize, texture: usize) -> f32 {
        let (textures, parts) = room::model::read(&t.file).unwrap();
        let at = parts[part].iter().filter(|b| b.0 == texture).flat_map(|b| &b.1).map(|v| v.uv);
        let ends = at.fold([[f32::MAX; 2], [f32::MIN; 2]], |[l, h], uv| [[l[0].min(uv[0]), l[1].min(uv[1])], [h[0].max(uv[0]), h[1].max(uv[1])]]);
        (ends[1][0] - ends[0][0]) * textures[texture].width as f32 * (ends[1][1] - ends[0][1]) * textures[texture].height as f32
    }

    /// The machine in the first room was a grey board: its pane, which is clear but for some dust, was drawn as solid as the rest.
    #[test]
    fn a_clear_pane_stays_clear_and_comes_last() {
        let pane = |texture: &str| Shown { alpha: Alpha::Blend, whole: false, ..board(texture, 1.0).remove(0) };
        // The pane comes first in the model, and one thing is nothing but a pane whose picture goes on and on.
        let read = [vec![pane("dust"), board("sign", 1.0).remove(0)], vec![Shown { mesh: board("", 9.0).remove(0).mesh, ..pane("dust") }], board("plate", 1.0)];
        let pictures: Pictures = [(("dust", Alpha::Blend, false), [90, 80, 70, 24]), (("sign", Alpha::Opaque, true), [10, 90, 40, 255]), (("plate", Alpha::Opaque, true), [200, 90, 40, 255])]
            .map(|((n, a, w), c)| ((n.to_string(), a, w), picture(64, c))).into();
        let t = pack(&read, &pictures, 0, 100_000);
        assert_eq!((t.parts.clone(), t.triangles), (vec![Some(0), Some(1), Some(2)], 8));
        check_cast(&Aligned::new(&story::cast(&[], Some(&t.file)))).unwrap();
        let (textures, parts) = room::model::read(&t.file).unwrap();
        let kinds = |part: usize| parts[part].iter().map(|b| textures[b.0].alpha).collect::<Vec<_>>();
        assert_eq!([kinds(0), kinds(1), kinds(2)], [vec![Alpha::Opaque, Alpha::Blend], vec![Alpha::Blend], vec![Alpha::Opaque]]);
        let clear = &textures[parts[0][1].0];
        let alpha = |uv: [f32; 2]| clear.palette[clear.indices[((uv[1] * clear.height as f32) as u32 * clear.width + (uv[0] * clear.width as f32) as u32) as usize] as usize][3];
        assert!(parts[0][1].1.iter().all(|v| alpha(v.uv).abs_diff(24) <= 2));
        // Without space for it the thing is there without its pane, not behind a board.
        let t = pack(&read, &pictures, 0, gsmem(SHEET));
        assert_eq!((t.parts.clone(), t.triangles), (vec![Some(0), None, Some(1)], 4));
        assert!(!t.notes.is_empty());
    }

    #[test]
    fn glass_is_told_by_its_picture_where_it_is_used() {
        // The left half is dust, the right half a label.
        let image = Image::from_fn(64, 64, |x, _| [90, 80, 70, if x < 32 { 20 } else { 255 }]);
        let covers = |low: f32, high: f32| super::covers(&image, &[[low, 0.0], [high, 0.0], [high, 1.0], [low, 1.0]], &[[0, 1, 2], [0, 2, 3]]);
        let (dust, label, both) = (covers(0.0, 0.5), covers(1.5, 2.0), covers(-1.0, 0.0));
        assert!((0.07..0.12).contains(&dust) && label > 0.95 && (0.45..0.65).contains(&both), "{dust} {label} {both}");
    }

    /// A grid of 4 by 4 squares of 2 units, bent into an arch; `back`: the same places from below.
    fn arch(name: &str, back: bool) -> gamedata::Shape {
        let positions = (0..25u8).map(|i| { let (x, y) = (f32::from(i % 5) - 2.0, f32::from(i / 5) - 2.0); [x * 2.0, y * 2.0, 4.0 - x * x] }).collect();
        let quads = (0..16u32).map(|i| i / 4 * 5 + i % 4);
        let triangles = quads.flat_map(|a| [[a, a + 1, a + 6], [a, a + 6, a + 5]]).map(|[a, b, c]| if back { [a, c, b] } else { [a, b, c] }).collect();
        let material = gamedata::Material { texture: Some("cloth".into()), ..Default::default() };
        let normals = vec![[0.0, 0.0, if back { -1.0 } else { 1.0 }]; 25];
        gamedata::Shape { name: name.into(), material, positions, normals, uvs: (0..25u8).map(|i| [f32::from(i % 5) / 4.0, f32::from(i / 5) / 4.0]).collect(), triangles, ..Default::default() }
    }
    fn of(shapes: Vec<gamedata::Shape>, kind: Kind, held: bool) -> Mesh {
        let mut file = gamedata::Model::default();
        file.shapes = shapes;
        joined(shown(&|_| None, &Kind { scale: 1.0, ..kind }, file, held).0.into_iter().map(|s| s.mesh))
    }
    /// How far a triangle faces up.
    fn up(m: &Mesh, t: &[u32; 3]) -> f32 {
        let [a, b, c] = t.map(|i| m.points[i as usize].position);
        (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
    }

    /// A strap was full of dots: it has a surface for each side in one place, and both were drawn.
    #[test]
    fn a_strap_with_two_sides_is_drawn_once() {
        let once = of(vec![arch("strap", false)], Kind::default(), true);
        // Both sides in one shape, the lower one first.
        let mut both = arch("strap", true);
        let (upper, n) = (arch("strap", false), both.positions.len() as u32);
        both.triangles.extend(upper.triangles.iter().map(|t| t.map(|i| i + n)));
        // They are there twice as in the game's file: not the same to the last digit.
        both.positions.extend(upper.positions.iter().enumerate().map(|(i, p)| p.map(|v| v + [0.0004, -0.0004][i % 2])));
        both.normals.extend(&upper.normals);
        both.uvs.extend(&upper.uvs);
        let strap = of(vec![both], Kind::default(), true);
        assert!((area(&strap) - area(&once)).abs() < 1.0, "{} units of cloth, one side has {}", area(&strap), area(&once));
        assert!(strap.triangles.iter().all(|t| up(&strap, t) > 0.0), "the side that one sees is the outer one");
        // Nothing else goes: two sides with something between them are two.
        let mut thick = arch("strap", true);
        thick.positions.iter_mut().for_each(|p| p[2] -= 0.5);
        assert!(area(&of(vec![arch("a", false), thick], Kind::default(), true)) > 1.9 * area(&once));
    }

    /// A box of rounds hung in the air below a gun: the game's file switches it off, until the gun is loaded.
    #[test]
    fn what_is_switched_off_is_not_in_the_hand() {
        let rounds = || gamedata::Shape { path: vec![("##Rounds:0".into(), Transform::IDENTITY), ("##Rounds".into(), Transform { translation: [0.0, 0.0, -30.0], ..Transform::IDENTITY })], ..arch("##Rounds:0", false) };
        let low = |m: &Mesh| m.points.iter().map(|p| p.position[2]).fold(f32::MAX, f32::min);
        let kind = |unseen: &[&str]| Kind { unseen: unseen.iter().map(|s| s.to_string()).collect(), ..Default::default() };
        assert!(low(&of(vec![arch("gun", false), rounds()], kind(&[]), true)) < -20.0);
        assert!(low(&of(vec![arch("gun", false), rounds()], kind(&["##Rounds"]), true)) > -1.0);
        assert!(of(vec![rounds()], kind(&["##Rounds"]), true).triangles.is_empty());
    }

    /// A pair of gloves was on the right hand, both of them.
    #[test]
    fn a_glove_fits_the_hand_that_it_is_for() {
        let move_by = |x: f32, y: f32, z: f32| Transform { translation: [x, y, z], ..Transform::IDENTITY };
        let bones = |names: &[(&str, Transform)]| names.iter().map(|(n, t)| (n.to_string(), *t)).collect::<Vec<_>>();
        // As the model has them, a hand is 50 units to its side and 80 up, its finger 4 further down; closed, the finger turns from z to x.
        let skin = |hold: usize, side: f32| {
            let l = if side > 0.0 { ["Bip01 R Forearm", "Bip01 R Hand", "Bip01 R Finger1"] } else { ["Bip01 L Forearm", "Bip01 L Hand", "Bip01 L Finger1"] };
            let into = [move_by(-40.0 * side, 0.0, -90.0), move_by(-50.0 * side, 0.0, -80.0), move_by(-50.0 * side, 0.0, -76.0)];
            gamedata::Skin { holds: Some((bones(&[(l[0], into[0]), (l[1], into[1]), (l[2], into[2])]), vec![vec![(hold, 1.0)]; 25])), stump: false, stumps: Default::default() }
        };
        let at = |side: f32, down: f32| -> Vec<[f32; 3]> { arch("", false).positions.iter().map(|p| [p[0] + 50.0 * side, p[1], p[2] + 80.0 - down]).collect() };
        let glove = |hold: usize, side: f32| gamedata::Shape { positions: at(side, if hold == 2 { 4.0 } else { 0.0 }), skin: Some(skin(hold, side)), ..arch("glove", false) };
        let hand = gamedata::Shape { material: gamedata::Material { skin: true, ..arch("", false).material }, ..glove(1, 1.0) };
        let mut file = gamedata::Model::default();
        file.shapes = vec![glove(1, 1.0), glove(0, 1.0), glove(2, 1.0), glove(1, -1.0), hand];
        let bent = Transform { translation: [0.0, 0.0, -4.0], rotation: [0.0, 0.0, 1.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0], scale: 1.0 };
        let closed = |s: &str| bones(&[(&format!("Bip01 {s} Hand"), Transform::IDENTITY), (&format!("Bip01 {s} Finger1"), bent)]);
        let right = on_hand(&file, HANDS[0], &closed("R"));
        assert_eq!(right.shapes.len(), 3, "without the other hand's, and without the hand itself");
        let (flat, near) = (arch("", false).positions, |a: &[f32; 3], b: [f32; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-3));
        for s in &right.shapes[..2] {
            assert!(s.skin.is_none() && s.positions.iter().zip(&flat).all(|(a, b)| near(a, *b)), "the wrist goes with the hand");
        }
        assert!(right.shapes[2].positions.iter().zip(&flat).all(|(a, b)| near(a, [b[2], b[1], -4.0 - b[0]])), "the finger is bent");
        assert!(right.shapes[2].normals.iter().all(|n| near(n, [1.0, 0.0, 0.0])));
        let left = on_hand(&file, HANDS[1], &closed("L"));
        assert!(left.shapes.len() == 1 && left.shapes[0].positions.iter().zip(&flat).all(|(a, b)| near(a, *b)));
        // One model may have something for each hand; what goes from one to the other is left out.
        let mut both = glove(1, 1.0);
        let (first, other) = (both.positions.len() as u32, glove(1, -1.0));
        let (names, shares) = (other.skin.as_ref().unwrap().holds.clone().unwrap(), both.skin.as_mut().unwrap().holds.as_mut().unwrap());
        shares.0.extend(names.0);
        shares.1.extend(vec![vec![(4, 1.0)]; 25]);
        both.positions.extend(&other.positions);
        both.normals.extend(&other.normals);
        both.uvs.extend(&other.uvs);
        both.triangles.extend(other.triangles.iter().map(|t| t.map(|i| i + first)));
        both.triangles.push([0, 1, first]);
        file.shapes = vec![both];
        for (hand, side) in HANDS.iter().zip(["R", "L"]) {
            assert_eq!(on_hand(&file, hand, &closed(side)).shapes[0].triangles.len(), 32);
        }
    }

    /// Skin came through tape in patches.
    #[test]
    fn what_goes_around_a_hand_is_lifted_off_it() {
        // A box of these sides around the origin, every face with its own points, seen from outside.
        let block = |half: [f32; 3]| {
            let mut m = Mesh::default();
            for (axis, sign) in [(0, 1.0), (1, 1.0), (2, 1.0), (0, -1.0), (1, -1.0), (2, -1.0f32)] {
                let first = m.points.len() as u32;
                for (a, b) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0f32)] {
                    let mut p = [0.0; 3];
                    (p[axis], p[(axis + 1) % 3], p[(axis + 2) % 3]) = (sign * half[axis], sign * a * half[(axis + 1) % 3], b * half[(axis + 2) % 3]);
                    m.points.push(Point { position: p, normal: [0.0; 3], uv: [a, b], color: [1.0; 3] });
                }
                m.triangles.extend([[0, 1, 2], [0, 2, 3]].map(|t: [u32; 3]| t.map(|i| i + first)));
            }
            m
        };
        let far = |m: &Mesh| m.points.iter().map(|p| p.position.iter().map(|v| v * v).sum::<f32>().sqrt()).fold([f32::MAX, 0.0f32], |a, d| [a[0].min(d), a[1].max(d)]);
        let (before, after) = (far(&block([3.0; 3])), far(&lifted(block([3.0; 3]))));
        assert!((0..2).all(|k| after[k] - before[k] > LIFTED.0 * 0.9 && after[k] - before[k] < LIFTED.0 * 1.01), "{before:?} {after:?}");
        assert_eq!(far(&lifted(block([3.0, 5.0, 0.1]))), far(&block([3.0, 5.0, 0.1])), "a tag is as thick as it was");
    }

    #[test]
    fn the_engine_is_told_which_glove_is_for_which_hand() {
        let read: Vec<_> = (0..4).map(|_| board("sign", 1.0)).collect();
        let pictures: Pictures = [(("sign".to_string(), Alpha::Opaque, true), picture(64, [10, 90, 40, 255]))].into();
        let file = pack(&read, &pictures, 4, 100_000).file;
        let table = |wears: &[(u16, [Option<u16>; 2])]| {
            let mut file = file.clone();
            let whole = in_hands(&mut file, wears.iter().copied());
            (whole, file[40..64].to_vec(), check_cast(&Aligned::new(&story::cast(&[], Some(&file)))).is_ok())
        };
        let told = |first: &[u8]| [first, &vec![0; 24 - first.len()]].concat();
        assert_eq!(table(&[]), (true, told(&[]), true));
        assert_eq!(table(&[(0, [Some(2), Some(3)]), (1, [Some(3), None])]), (true, told(&[0, 2, 3, 0, 1, 3, 0, 0]), true));
        assert_eq!(table(&[(0, [Some(2), Some(4)])]).2, false, "the engine takes no glove that is not there");
        // What cannot be told is not told by half.
        assert_eq!(table(&[(0, [None, Some(3)])]), (false, told(&[]), true));
        assert_eq!(table(&[(0, [Some(300), None])]), (false, told(&[]), true));
        assert!(!table(&[(0, [Some(1), None]); WORN + 1]).0);
    }

    /// What one stands before and looks at has a picture that can be read, as far as there is space; everything else is as it was.
    #[test]
    fn what_is_used_has_a_picture_that_can_be_read() {
        let used = |texture: &str| vec![Shown { near: true, ..board(texture, 1.0).remove(0) }];
        let pictures: Pictures = ["sign", "plate"].map(|n| ((n.to_string(), Alpha::Opaque, true), picture(256, [10, 90, 40, 255]))).into();
        let of = |bytes: usize, near: bool| {
            let t = pack(&[if near { used("sign") } else { board("sign", 1.0) }, board("plate", 1.0)], &pictures, 0, bytes);
            assert!(t.texture_bytes <= bytes, "{} of {bytes}", t.texture_bytes);
            check_cast(&Aligned::new(&story::cast(&[], Some(&t.file)))).unwrap();
            let (textures, parts) = room::model::read(&t.file).unwrap();
            (texels(&t, 0, parts[0][0].0), texels(&t, 1, parts[1][0].0), textures.len())
        };
        let before = of(200_000, false);
        assert_eq!(before.2, 1);
        let after = of(200_000, true);
        println!("{before:?} {after:?}");
        assert!(after.0 >= 8000.0 && after.1 >= before.1, "a board of 20 by 20 units");
        // With less space it is on a sheet with the others, as before.
        assert_eq!(of(gsmem(SHEET), true), before);
    }

    #[test]
    fn things_share_sheets_and_keep_to_their_space() {
        let read = [board("sign", 1.0), vec![], board("fence", 6.0), board("plate", 1.0), board("lost", 1.0)];
        let mut pictures: Pictures = [("sign", 10), ("fence", 90), ("plate", 200)].map(|(n, c)| ((n.to_string(), Alpha::Opaque, true), picture(64, [c, 90, 40, 255]))).into();
        pictures.insert(("lost".into(), Alpha::Opaque, true), None);

        let sheet = gsmem(SHEET);
        let t = pack(&read, &pictures, 0, 100_000);
        assert_eq!((t.parts, t.triangles, t.texture_bytes), (vec![Some(0), None, Some(1), Some(2), None], 6, sheet + gsmem(OWN_SIDE)));
        check_cast(&Aligned::new(&story::cast(&[], Some(&t.file)))).unwrap();

        let t = pack(&read, &pictures, 2, 100_000);
        assert_eq!(t.parts, [Some(0), None, Some(2), Some(3), None], "the second has its place, and nothing to show");
        check_cast(&Aligned::new(&story::cast(&[], Some(&t.file)))).unwrap();
        let t = pack(&read, &pictures, 0, sheet);
        assert!(t.texture_bytes <= sheet && !t.notes.is_empty(), "{:?}", t.notes);
        let t = pack(&read, &pictures, 0, 0);
        assert_eq!((t.parts, t.file.len()), (vec![None; 5], 0));
    }

    fn gsmem(side: u32) -> usize {
        room::gsmem::texture(side, side)
    }
}
