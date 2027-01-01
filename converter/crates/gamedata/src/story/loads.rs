//! Base-game loading screens (`LSCR`, `LSCT`, and `textures\interface\loading\`),
//! read strictly from the player's own copy through NVForever.
//! No game text or picture is stored in this module: only form IDs and general skip reasons.

use crate::Game;
use fnv_esm::LoadOrder;
use fnv_nif::anim::{sequences, TrackData};
use fnv_nif::scene::{mesh_data, scene_objects, Decoded};
use fnv_nif::NifFile;
use fnv_world::loadscreen::{load_screens, ScreenLocation, TipStyle, GRID_REACH};
use std::collections::BTreeMap;
use std::error::Error;

const RAW_GRID_REACH: i32 = GRID_REACH;

/// Maximum grid distance from an indirect `LNAM` square (matching NVForever).
pub const LOAD_GRID_REACH: i32 = RAW_GRID_REACH;
/// Target image dimensions for `LOADS.DAT` blocks (`512x256`).
pub const LOAD_WIDTH: u32 = 512;
pub const LOAD_HEIGHT: u32 = 256;
pub const EMBLEM_MODEL: &str = "meshes\\interface\\circular loading\\loading01.nif";
const EMBLEM_SEQUENCE: &str = "Idle";
const EMBLEM_WHEEL_NAME: &str = "load_roulette_wheel.dds";
const EMBLEM_RING: f32 = 0.96;

/// One piece of the original loading emblem read from the player's install (`LEM2`).
#[derive(Debug, Clone, PartialEq)]
pub struct LoadEmblemPiece {
    /// Source texture basename (lower case, e.g. for diagnostics/tests only).
    pub texture: String,
    pub width: u16,
    pub height: u16,
    /// Two 4-bit coverage texels per byte, left texel in the low nibble.
    pub texels: Vec<u8>,
    /// Piece centre and pivot offsets from the wheel centre, in units of wheel ring diameter (Y down).
    pub cx: f32,
    pub cy: f32,
    pub px: f32,
    pub py: f32,
    /// Piece width and height in units of wheel ring diameter.
    pub sw: f32,
    pub sh: f32,
    /// Rest angle (radians, clockwise on screen) and revolutions per `Idle` loop (`1` clockwise, `-2` anticlockwise, `0` stationary).
    pub angle: f32,
    pub spin: i16,
}

/// Complete multi-piece emblem read from `loading01.nif` and its textures.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadEmblem {
    pub period_secs: f32,
    pub pieces: Vec<LoadEmblemPiece>,
}

/// Where a loading page belongs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadLocation {
    Direct(u32),
    Grid { world: u32, x: i16, y: i16 },
}

/// Text box style read from `LSCT` (units: 1280 wide, 960 high).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LoadTipStyle {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub font: u32,
    pub color: [u8; 3],
    pub alignment: u8,
}

impl Default for LoadTipStyle {
    fn default() -> Self {
        let s = TipStyle::FALLBACK;
        Self {
            x: s.x,
            y: s.y,
            width: s.width,
            height: s.height,
            font: s.font,
            color: s.colour.map(|v| v.round().clamp(0.0, 255.0) as u8),
            alignment: s.alignment as u8,
        }
    }
}

/// One base-game loading page record in our own types.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadPage {
    pub form_id: u32,
    /// Archive path under `textures\`, lower case with `\`.
    pub texture: String,
    pub text: String,
    pub locations: Vec<LoadLocation>,
    pub main_menu: bool,
    pub style: LoadTipStyle,
}

/// A decoded loading picture scaled to `512x256` RGBA.
#[derive(Debug, Clone, PartialEq)]
pub struct LoadPicture {
    pub path: String,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<[u8; 4]>,
}

/// General reason a base-game `LSCR` record is left off the disc.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SkipReason {
    OtherPlace,
    Vats,
    Repair,
    Companions,
    Gambling,
    Controls,
    Hardcore,
    Radiation,
    Limbs,
    WeaponMods,
    Rest,
    Magazines,
    Travel,
    Disguise,
    Crafting,
    Ammo,
    MissingTexture,
}

/// Filtered base-game loading pages and optional decoded pictures.
#[derive(Debug, Clone)]
pub struct LoadSet {
    pub style: LoadTipStyle,
    pub pages: Vec<LoadPage>,
    pub pictures: Vec<LoadPicture>,
    pub skipped: Vec<(u32, SkipReason)>,
    pub total: usize,
}

/// Base-game `LSCR` form IDs whose tips describe features not present in our engine.
/// Form IDs and general reasons only; no game text.
/// Re-enable when those features land (#53.3): the 10 `SkipReason::Vats` tips once VATS is joined
/// (for those true of our engine), the 7 `SkipReason::Repair` tips once wear/repair lands, and
/// the 2 `SkipReason::Limbs` tips once limb damage lands.
pub const EXCLUDED_TIPS: &[(u32, SkipReason)] = &[
    // V.A.T.S. and action points (10)
    (0x0002_AE38, SkipReason::Vats),
    (0x0007_AE9B, SkipReason::Vats),
    (0x0007_C334, SkipReason::Vats),
    (0x0007_C341, SkipReason::Vats),
    (0x0007_CBB2, SkipReason::Vats),
    (0x0007_CBB8, SkipReason::Vats),
    (0x0007_CBBB, SkipReason::Vats),
    (0x0007_CBC3, SkipReason::Vats),
    (0x0011_33AF, SkipReason::Vats),
    (0x0016_6D7D, SkipReason::Vats),
    // Repair, wear, and condition (7)
    (0x0002_B3B6, SkipReason::Repair),
    (0x0006_11F9, SkipReason::Repair),
    (0x0006_1236, SkipReason::Repair),
    (0x0007_3852, SkipReason::Repair),
    (0x0008_8498, SkipReason::Repair),
    (0x0011_33B3, SkipReason::Repair),
    (0x0011_33B5, SkipReason::Repair),
    // Companions and companion wheel (6)
    (0x0002_AE47, SkipReason::Companions),
    (0x0016_6D7F, SkipReason::Companions),
    (0x0016_6D80, SkipReason::Companions),
    (0x0016_6D81, SkipReason::Companions),
    (0x0016_6D83, SkipReason::Companions),
    (0x0016_6D8B, SkipReason::Companions),
    // Gambling and Caravan (6)
    (0x0002_B39D, SkipReason::Gambling),
    (0x000E_F400, SkipReason::Gambling),
    (0x0016_6D6E, SkipReason::Gambling),
    (0x0016_6D6F, SkipReason::Gambling),
    (0x0016_6D70, SkipReason::Gambling),
    (0x0016_6D7B, SkipReason::Gambling),
    // Missing controls, Pip-Boy light, and iron sights (4)
    (0x0006_123A, SkipReason::Controls),
    (0x000A_3423, SkipReason::Controls),
    (0x000A_3424, SkipReason::Controls),
    (0x0016_6D6D, SkipReason::Controls),
    // Hardcore needs (3)
    (0x0007_3854, SkipReason::Hardcore),
    (0x0007_385A, SkipReason::Hardcore),
    (0x0016_6D6C, SkipReason::Hardcore),
    // Player radiation mechanics (3)
    (0x0006_1204, SkipReason::Radiation),
    (0x0007_C344, SkipReason::Radiation),
    (0x0007_CBBE, SkipReason::Radiation),
    // Crippled limbs (2)
    (0x0002_B3A6, SkipReason::Limbs),
    (0x0007_5D20, SkipReason::Limbs),
    // Weapon modifications (2)
    (0x0011_33B6, SkipReason::WeaponMods),
    (0x0011_33B7, SkipReason::WeaponMods),
    // Sleeping and rest (2)
    (0x0006_11F8, SkipReason::Rest),
    (0x0007_3857, SkipReason::Rest),
    // Temporary skill magazines (2)
    (0x0007_C333, SkipReason::Magazines),
    (0x0007_C335, SkipReason::Magazines),
    // Fast travel and over-encumbrance (1)
    (0x0007_CBC8, SkipReason::Travel),
    // Faction armour disguise (1)
    (0x0016_6D68, SkipReason::Disguise),
    // Reloading bench and companion crafting (1)
    (0x0016_6D71, SkipReason::Crafting),
    // Special ammunition types (1)
    (0x0007_3856, SkipReason::Ammo),
];

fn normalize_texture(raw: &str) -> String {
    let lower = raw.trim().replace('/', "\\").to_ascii_lowercase();
    if lower.starts_with("textures\\") {
        lower
    } else {
        format!("textures\\{lower}")
    }
}

fn convert_style(style: TipStyle) -> LoadTipStyle {
    LoadTipStyle {
        x: style.x,
        y: style.y,
        width: style.width,
        height: style.height,
        font: style.font,
        color: style.colour.map(|v| v.round().clamp(0.0, 255.0) as u8),
        alignment: style.alignment as u8,
    }
}

fn excluded_reason(form_id: u32) -> Option<SkipReason> {
    EXCLUDED_TIPS.iter().find(|&&(id, _)| id == form_id).map(|&(_, r)| r)
}

/// Whether `loc` overlaps any room or exterior grid range on the disc.
pub fn location_matches_disc(loc: LoadLocation, rooms: &[u32], grids: &[(u32, [i32; 2], [i32; 2])]) -> bool {
    match loc {
        LoadLocation::Direct(id) => rooms.contains(&id) || grids.iter().any(|&(w, _, _)| w == id),
        LoadLocation::Grid { world, x, y } => grids.iter().any(|&(w, gx, gy)| {
            w == world
                && i32::from(x) >= gx[0] - LOAD_GRID_REACH
                && i32::from(x) <= gx[1] + LOAD_GRID_REACH
                && i32::from(y) >= gy[0] - LOAD_GRID_REACH
                && i32::from(y) <= gy[1] + LOAD_GRID_REACH
        }),
    }
}

/// Area-averages an RGBA picture into `dst_w x dst_h`.
pub fn downsample(src_w: u32, src_h: u32, rgba: &[[u8; 4]], dst_w: u32, dst_h: u32) -> Result<Vec<[u8; 4]>, String> {
    if src_w == 0 || src_h == 0 || dst_w == 0 || dst_h == 0 {
        return Err("picture dimensions must be non-zero".into());
    }
    if rgba.len() < (src_w as usize).saturating_mul(src_h as usize) {
        return Err("picture buffer too small".into());
    }
    if src_w == dst_w && src_h == dst_h {
        return Ok(rgba[..(dst_w * dst_h) as usize].to_vec());
    }
    let mut out = Vec::with_capacity((dst_w * dst_h) as usize);
    for dy in 0..dst_h {
        let y0 = (u64::from(dy) * u64::from(src_h) / u64::from(dst_h)) as usize;
        let y1 = ((u64::from(dy + 1) * u64::from(src_h)).div_ceil(u64::from(dst_h)) as usize).clamp(y0 + 1, src_h as usize);
        for dx in 0..dst_w {
            let x0 = (u64::from(dx) * u64::from(src_w) / u64::from(dst_w)) as usize;
            let x1 = ((u64::from(dx + 1) * u64::from(src_w)).div_ceil(u64::from(dst_w)) as usize).clamp(x0 + 1, src_w as usize);
            let mut sum = [0u32; 4];
            let mut count = 0u32;
            for y in y0..y1 {
                let row = y * src_w as usize;
                for p in &rgba[row + x0..row + x1] {
                    for c in 0..4 {
                        sum[c] += u32::from(p[c]);
                    }
                    count += 1;
                }
            }
            out.push(sum.map(|v| ((v + count / 2) / count) as u8));
        }
    }
    Ok(out)
}

fn mat3_mul(a: [f32; 9], b: [f32; 9]) -> [f32; 9] {
    // Row-major 3x3 multiply matching fnv_nif Transform::rotation.
    let mut o = [0.0f32; 9];
    for r in 0..3 {
        for c in 0..3 {
            o[r * 3 + c] = a[r * 3] * b[c] + a[r * 3 + 1] * b[3 + c] + a[r * 3 + 2] * b[6 + c];
        }
    }
    o
}

fn mat3_vec(m: [f32; 9], v: [f32; 3]) -> [f32; 3] {
    [
        m[0] * v[0] + m[1] * v[1] + m[2] * v[2],
        m[3] * v[0] + m[4] * v[1] + m[5] * v[2],
        m[6] * v[0] + m[7] * v[1] + m[8] * v[2],
    ]
}

fn mat3_transpose(m: [f32; 9]) -> [f32; 9] {
    [m[0], m[3], m[6], m[1], m[4], m[7], m[2], m[5], m[8]]
}

fn quat_to_mat3(q: [f32; 4]) -> [f32; 9] {
    // q = [w, x, y, z]
    let [w, x, y, z] = q;
    let (xx, yy, zz) = (x * x, y * y, z * z);
    let (xy, xz, yz) = (x * y, x * z, y * z);
    let (wx, wy, wz) = (w * x, w * y, w * z);
    [
        1.0 - 2.0 * (yy + zz), 2.0 * (xy - wz), 2.0 * (xz + wy),
        2.0 * (xy + wz), 1.0 - 2.0 * (xx + zz), 2.0 * (yz - wx),
        2.0 * (xz - wy), 2.0 * (yz + wx), 1.0 - 2.0 * (xx + yy),
    ]
}

fn to_root_mat(objects: &[fnv_nif::scene::SceneObject], by_block: &BTreeMap<usize, usize>, mut idx: usize) -> ([f32; 9], [f32; 3]) {
    let mut m = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0];
    let mut t = [0.0f32; 3];
    for _ in 0..64 {
        let o = &objects[idx];
        let s = o.transform.scale;
        let sm = [
            o.transform.rotation[0] * s, o.transform.rotation[1] * s, o.transform.rotation[2] * s,
            o.transform.rotation[3] * s, o.transform.rotation[4] * s, o.transform.rotation[5] * s,
            o.transform.rotation[6] * s, o.transform.rotation[7] * s, o.transform.rotation[8] * s,
        ];
        let rotated = mat3_vec(sm, t);
        t = [rotated[0] + o.transform.translation[0], rotated[1] + o.transform.translation[1], rotated[2] + o.transform.translation[2]];
        m = mat3_mul(sm, m);
        match o.parent.and_then(|p| by_block.get(&p)) {
            Some(&p) => idx = p,
            None => break,
        }
    }
    (m, t)
}

fn shape_texture_path(dec: &Decoded, block: usize) -> Option<String> {
    let s = dec.get(i32::try_from(block).ok()?)?;
    for &r in s.refs("properties").unwrap_or_default() {
        let Some(p) = dec.get(r) else { continue };
        let tex = match p.block_ref("texture_set").and_then(|t| dec.get(t)) {
            Some(set) => set.list("textures").and_then(|l| l.first()).and_then(|v| v.to_json().as_str().map(str::to_owned)),
            None => p.text("file_name").map(str::to_owned),
        };
        if let Some(t) = tex.filter(|t| !t.trim().is_empty()) {
            return Some(normalize_texture(&fnv_vfs::texture_path(&t)));
        }
    }
    None
}

fn emblem_target_size(src_w: u32, src_h: u32, uv_w: f32, uv_h: f32) -> (u16, u16) {
    let crop_w = (src_w as f32 * uv_w).round().max(1.0) as u32;
    let crop_h = (src_h as f32 * uv_h).round().max(1.0) as u32;
    let pick = |v: u32, lo: u32, hi: u32| -> u16 {
        let p = v.next_power_of_two().clamp(lo, hi);
        p as u16
    };
    if crop_w > crop_h * 2 {
        (pick(crop_w, 64, 128), pick(crop_h, 16, 32))
    } else if crop_w <= 64 && crop_h <= 64 {
        (pick(crop_w, 16, 32), pick(crop_h, 16, 32))
    } else {
        (pick(crop_w, 32, 64), pick(crop_h, 32, 64))
    }
}

fn crop_and_pack_4bit(src_w: u32, src_h: u32, rgba: &[[u8; 4]], uv_min: [f32; 2], uv_max: [f32; 2], dst_w: u16, dst_h: u16) -> Result<Vec<u8>, String> {
    let x0 = (uv_min[0].clamp(0.0, 1.0) * src_w as f32).floor() as usize;
    let y0 = (uv_min[1].clamp(0.0, 1.0) * src_h as f32).floor() as usize;
    let x1 = ((uv_max[0].clamp(0.0, 1.0) * src_w as f32).ceil() as usize).clamp(x0 + 1, src_w as usize);
    let y1 = ((uv_max[1].clamp(0.0, 1.0) * src_h as f32).ceil() as usize).clamp(y0 + 1, src_h as usize);
    let cw = x1 - x0;
    let ch = y1 - y0;
    let mut cropped = Vec::with_capacity(cw * ch);
    for y in y0..y1 {
        let row = y * src_w as usize;
        cropped.extend_from_slice(&rgba[row + x0..row + x1]);
    }
    let scaled = downsample(cw as u32, ch as u32, &cropped, u32::from(dst_w), u32::from(dst_h))?;
    let mut texels = vec![0u8; usize::from(dst_w) * usize::from(dst_h) / 2];
    for (i, p) in scaled.iter().enumerate() {
        // Textures are white + alpha (loading-screens.md §4); pack luminance-modulated alpha into 4-bit coverage.
        let lum = (u32::from(p[0]) + u32::from(p[1]) + u32::from(p[2]) + 1) / 3;
        let cov = ((u32::from(p[3]) * lum + 127) / 255 * 15 + 127) / 255;
        let v = cov.min(15) as u8;
        let byte = &mut texels[i / 2];
        if i & 1 == 0 {
            *byte |= v;
        } else {
            *byte |= v << 4;
        }
    }
    Ok(texels)
}

impl Game {
    /// Reads the original loading-screen emblem (`loading01.nif` + `load_roulette_*.dds`) from the
    /// player's install (`loading-screens.md` §4). Returns `Ok(None)` when missing or unreadable so
    /// callers fall back to our plain turning mark (with no ball and no bars).
    pub fn loading_emblem(&self) -> Result<Option<LoadEmblem>, Box<dyn Error>> {
        let Ok(bytes) = self.bytes(EMBLEM_MODEL) else { return Ok(None) };
        let Ok(f) = NifFile::parse(&bytes, Some(&self.meshes)) else { return Ok(None) };
        let dec = Decoded::new(&f, &bytes, &self.meshes);
        let objects = scene_objects(&f, &dec);
        let by_block: BTreeMap<usize, usize> = objects.iter().enumerate().map(|(i, o)| (o.block, i)).collect();
        let hidden = |mut i: usize| -> bool {
            for _ in 0..64 {
                let o = &objects[i];
                if dec.get(o.block as i32).and_then(|s| s.int("flags")).unwrap_or(0) & 1 != 0 {
                    return true;
                }
                match o.parent.and_then(|p| by_block.get(&p)) {
                    Some(&p) => i = p,
                    None => return false,
                }
            }
            false
        };
        let Some(seq) = sequences(&f, &dec).into_iter().find(|s| s.name.as_deref() == Some(EMBLEM_SEQUENCE)) else { return Ok(None) };
        let period = (seq.stop_time - seq.start_time).max(0.0);
        let mut spins: BTreeMap<String, (i16, [f32; 2])> = BTreeMap::new();
        for tr in &seq.tracks {
            let (Some(name), TrackData::Transform(track)) = (tr.node_name.as_deref(), &tr.data) else { continue };
            let Some(i) = objects.iter().position(|o| o.name.as_deref() == Some(name)) else { continue };
            let o = &objects[i];
            let parent = o.parent.and_then(|p| by_block.get(&p)).map_or([1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0], |&p| to_root_mat(&objects, &by_block, p).0);
            let bind_inv = mat3_transpose(o.transform.rotation);
            let parent_inv = mat3_transpose(parent);
            let turn_at = |t: f32| -> Option<f32> {
                let q = track.rotation_at(t)?;
                let ch = mat3_mul(mat3_mul(parent, quat_to_mat3(q)), mat3_mul(bind_inv, parent_inv));
                let x = mat3_vec(ch, [1.0, 0.0, 0.0]);
                // Screen Y runs down, so atan2(y, x) is clockwise radians directly.
                Some(x[1].atan2(x[0]))
            };
            let samples = 16usize;
            let mut total = 0.0f32;
            let mut prev = turn_at(seq.start_time).unwrap_or(0.0);
            for k in 1..=samples {
                let t = seq.start_time + period * (k as f32 / samples as f32);
                let cur = turn_at(t).unwrap_or(prev);
                let mut d = cur - prev;
                while d > std::f32::consts::PI { d -= std::f32::consts::TAU; }
                while d < -std::f32::consts::PI { d += std::f32::consts::TAU; }
                total += d;
                prev = cur;
            }
            let revs = (total / std::f32::consts::TAU).round() as i16;
            let (_, root_t) = to_root_mat(&objects, &by_block, i);
            spins.insert(name.to_string(), (revs, [root_t[0], root_t[1]]));
        }

        struct RawPiece {
            depth: f32,
            node: String,
            centre: [f32; 2],
            size: [f32; 2],
            angle: f32,
            uv_min: [f32; 2],
            uv_max: [f32; 2],
            texture: String,
        }
        let mut raw_pieces = Vec::new();
        for (i, o) in objects.iter().enumerate().filter(|(_, o)| !o.is_node) {
            if hidden(i) {
                continue;
            }
            let Some(shape) = dec.get(o.block as i32) else { continue };
            let Some(data) = shape.block_ref("data").and_then(|d| dec.get(d)) else { continue };
            let mesh = mesh_data(data);
            let Some(uvs) = mesh.uv_sets.first() else { continue };
            if mesh.positions.len() != 4 || uvs.len() != 4 {
                continue;
            }
            let Some(texture) = shape_texture_path(&dec, o.block) else { continue };
            let (m, t) = to_root_mat(&objects, &by_block, i);
            let pts: Vec<[f32; 3]> = mesh.positions.iter().map(|&p| {
                let r = mat3_vec(m, p);
                [r[0] + t[0], r[1] + t[1], r[2] + t[2]]
            }).collect();
            let centre = [
                pts.iter().map(|p| p[0]).sum::<f32>() / 4.0,
                pts.iter().map(|p| p[1]).sum::<f32>() / 4.0,
            ];
            let lo = [
                uvs.iter().map(|u| u[0]).fold(f32::INFINITY, f32::min).clamp(0.0, 1.0),
                uvs.iter().map(|u| u[1]).fold(f32::INFINITY, f32::min).clamp(0.0, 1.0),
            ];
            let hi = [
                uvs.iter().map(|u| u[0]).fold(f32::NEG_INFINITY, f32::max).clamp(0.0, 1.0),
                uvs.iter().map(|u| u[1]).fold(f32::NEG_INFINITY, f32::max).clamp(0.0, 1.0),
            ];
            let corner = |tu: f32, tv: f32| -> usize {
                (0..4).min_by(|&a, &b| {
                    let da = (uvs[a][0] - tu).hypot(uvs[a][1] - tv);
                    let db = (uvs[b][0] - tu).hypot(uvs[b][1] - tv);
                    da.total_cmp(&db)
                }).unwrap()
            };
            let (tl, tr, bl) = (corner(lo[0], lo[1]), corner(hi[0], lo[1]), corner(lo[0], hi[1]));
            let right = [pts[tr][0] - pts[tl][0], pts[tr][1] - pts[tl][1]];
            let down = [pts[bl][0] - pts[tl][0], pts[bl][1] - pts[tl][1]];
            let size = [right[0].hypot(right[1]), down[0].hypot(down[1])];
            let angle = right[1].atan2(right[0]);
            let node = o.parent.and_then(|p| by_block.get(&p)).and_then(|&p| objects[p].name.clone()).unwrap_or_default();
            let depth = pts.iter().map(|p| p[2]).sum::<f32>() / 4.0;
            raw_pieces.push(RawPiece { depth, node, centre, size, angle, uv_min: lo, uv_max: hi, texture });
        }
        if raw_pieces.is_empty() {
            return Ok(None);
        }
        raw_pieces.sort_by(|a, b| b.depth.total_cmp(&a.depth));
        let Some(wheel) = raw_pieces.iter().find(|p| p.texture.ends_with(EMBLEM_WHEEL_NAME)) else {
            return Ok(None);
        };
        let anchor = wheel.centre;
        let diam = (wheel.size[0] * EMBLEM_RING).max(1e-3);
        let mut pieces = Vec::new();
        for p in &raw_pieces {
            let Ok(pic) = self.picture(&p.texture, 512) else { return Ok(None) };
            let (dw, dh) = emblem_target_size(pic.width, pic.height, p.uv_max[0] - p.uv_min[0], p.uv_max[1] - p.uv_min[1]);
            let Ok(texels) = crop_and_pack_4bit(pic.width, pic.height, &pic.rgba, p.uv_min, p.uv_max, dw, dh) else { return Ok(None) };
            let (spin, pivot) = spins.get(&p.node).copied().unwrap_or((0, anchor));
            let base = p.texture.rsplit('\\').next().unwrap_or(&p.texture).to_string();
            pieces.push(LoadEmblemPiece {
                texture: base,
                width: dw,
                height: dh,
                texels,
                cx: (p.centre[0] - anchor[0]) / diam,
                cy: (p.centre[1] - anchor[1]) / diam,
                px: (pivot[0] - anchor[0]) / diam,
                py: (pivot[1] - anchor[1]) / diam,
                sw: p.size[0] / diam,
                sh: p.size[1] / diam,
                angle: p.angle,
                spin,
            });
        }
        Ok(Some(LoadEmblem { period_secs: period, pieces }))
    }

    /// Reads base-game `LSCR`/`LSCT` records (excluding add-ons) and optionally decodes
    /// their unique pictures via `Game::picture(path, 512)`.
    pub fn loading_pages(&self, disc_rooms: &[u32], disc_grids: &[(u32, [i32; 2], [i32; 2])], with_pictures: bool) -> Result<LoadSet, Box<dyn Error>> {
        let base = self.plugins.first().ok_or("no base plugin loaded")?;
        let lo = LoadOrder::new(std::slice::from_ref(base))?;
        let raw = load_screens(&lo, &self.records);
        let total = raw.len();
        let style = raw.iter().find_map(|s| s.tip).map(convert_style).unwrap_or_default();
        let mut pages = Vec::new();
        let mut skipped = Vec::new();
        let mut tex_seen: BTreeMap<String, usize> = BTreeMap::new();
        for s in raw {
            if let Some(reason) = excluded_reason(s.form_id) {
                skipped.push((s.form_id, reason));
                continue;
            }
            let locs: Vec<LoadLocation> = s
                .locations
                .into_iter()
                .filter_map(|l| match l {
                    ScreenLocation::Direct(id) => Some(LoadLocation::Direct(id)),
                    ScreenLocation::Grid { world, x, y } => Some(LoadLocation::Grid {
                        world,
                        x: i16::try_from(x).ok()?,
                        y: i16::try_from(y).ok()?,
                    }),
                })
                .collect();
            if !locs.is_empty() && !locs.iter().any(|&l| location_matches_disc(l, disc_rooms, disc_grids)) {
                skipped.push((s.form_id, SkipReason::OtherPlace));
                continue;
            }
            let Some(icon) = s.texture.as_deref() else {
                skipped.push((s.form_id, SkipReason::MissingTexture));
                continue;
            };
            let path = normalize_texture(icon);
            if !tex_seen.contains_key(&path) {
                let idx = tex_seen.len();
                tex_seen.insert(path.clone(), idx);
            }
            pages.push(LoadPage {
                form_id: s.form_id,
                texture: path,
                text: s.text,
                locations: locs.into_iter().filter(|&l| location_matches_disc(l, disc_rooms, disc_grids)).collect(),
                main_menu: s.main_menu,
                style: s.tip.map(convert_style).unwrap_or(style),
            });
        }
        let mut pictures = Vec::new();
        if with_pictures {
            let mut ordered: Vec<(usize, String)> = tex_seen.into_iter().map(|(p, i)| (i, p)).collect();
            ordered.sort_by_key(|(i, _)| *i);
            for (_, path) in ordered {
                let pic = self.picture(&path, LOAD_WIDTH)?;
                let rgba = downsample(pic.width, pic.height, &pic.rgba, LOAD_WIDTH, LOAD_HEIGHT)?;
                pictures.push(LoadPicture { path, width: LOAD_WIDTH, height: LOAD_HEIGHT, rgba });
            }
        }
        Ok(LoadSet { style, pages, pictures, skipped, total })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;
    use std::path::Path;

    #[test]
    fn excluded_list_is_unique() {
        let mut seen = BTreeSet::new();
        for &(id, _) in EXCLUDED_TIPS {
            assert!(seen.insert(id), "duplicate excluded form ID {id:#010x}");
        }
        assert_eq!(EXCLUDED_TIPS.len(), 51);
    }

    #[test]
    fn disc_location_matching_respects_grid_reach() {
        let world = 0x000D_A726;
        let grids = [(world, [-21, -15], [-5, 2]), (world, [-16, -15], [3, 3])];
        let rooms = [0x0010_3DF9, 0x0010_6185];
        assert!(location_matches_disc(LoadLocation::Grid { world, x: -17, y: -2 }, &rooms, &grids));
        assert!(location_matches_disc(LoadLocation::Grid { world, x: -18, y: 0 }, &rooms, &grids));
        assert!(!location_matches_disc(LoadLocation::Grid { world, x: -14, y: -14 }, &rooms, &grids));
        assert!(!location_matches_disc(LoadLocation::Grid { world, x: 12, y: 5 }, &rooms, &grids));
        assert!(location_matches_disc(LoadLocation::Direct(0x0010_6185), &rooms, &grids));
        assert!(!location_matches_disc(LoadLocation::Direct(0x0010_D2D4), &rooms, &grids));
    }

    #[test]
    fn downsample_averages_2x2_blocks() {
        let src = vec![
            [0, 0, 0, 255], [100, 0, 0, 255], [0, 200, 0, 255], [0, 200, 0, 255],
            [0, 0, 0, 255], [100, 0, 0, 255], [0, 200, 0, 255], [0, 200, 0, 255],
        ];
        let dst = downsample(4, 2, &src, 2, 1).unwrap();
        assert_eq!(dst, vec![[50, 0, 0, 255], [0, 200, 0, 255]]);
        assert!(downsample(0, 2, &src, 1, 1).is_err());
        assert!(downsample(4, 2, &src[..2], 2, 1).is_err());
    }

    #[test]
    #[ignore = "needs the player's own game install"]
    fn base_game_loading_pages_match_survey() {
        let folder = std::env::var("FNVPS2_GAME").expect("set FNVPS2_GAME");
        let game = Game::open_base(Path::new(&folder)).unwrap();
        let grids = [(0x000D_A726, [-21, -15], [-5, 2]), (0x000D_A726, [-16, -15], [3, 3])];
        let set = game.loading_pages(&[0x0010_3DF9, 0x0010_6185], &grids, true).unwrap();
        assert_eq!(set.total, 208);
        assert_eq!(set.skipped.len(), 62);
        assert_eq!(set.pages.len(), 146);
        assert_eq!(set.pictures.len(), 34);
        assert_eq!(set.pages.iter().filter(|p| !p.locations.is_empty()).count(), 1);
        assert!(set.pictures.iter().all(|p| p.width == 512 && p.height == 256 && p.rgba.len() == 512 * 256));
    }

    #[test]
    fn emblem_pack_and_target_size_work() {
        assert_eq!(emblem_target_size(256, 256, 1.0, 1.0), (64, 64));
        assert_eq!(emblem_target_size(64, 256, 1.0, 1.0), (64, 64));
        assert_eq!(emblem_target_size(256, 64, 1.0, 1.0), (128, 32));
        let rgba = vec![[255, 255, 255, 255]; 4 * 4];
        let packed = crop_and_pack_4bit(4, 4, &rgba, [0.0, 0.0], [1.0, 1.0], 2, 2).unwrap();
        assert_eq!(packed, vec![0xFF, 0xFF]);
    }

    #[test]
    #[ignore = "needs the player's own game install"]
    fn inspect_original_emblem() {
        let folder = std::env::var("FNVPS2_GAME").expect("set FNVPS2_GAME");
        let game = Game::open_base(Path::new(&folder)).unwrap();
        let em = game.loading_emblem().unwrap().expect("loading01.nif emblem");
        println!("period={:.4}s pieces={}", em.period_secs, em.pieces.len());
        for (i, p) in em.pieces.iter().enumerate() {
            println!(
                "  [{i}] {} {}x{} ({} B) c=({:.3},{:.3}) p=({:.3},{:.3}) s=({:.3},{:.3}) angle={:.3} spin={}",
                p.texture, p.width, p.height, p.texels.len(), p.cx, p.cy, p.px, p.py, p.sw, p.sh, p.angle, p.spin
            );
        }
        assert!(em.pieces.len() >= 3);
    }
}
