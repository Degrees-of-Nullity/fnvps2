//! Opening world map reader (`WMAP` v1 input) from the player's own install.
//! Reads strictly through NVForever; zero game assets or names are stored here.

use super::loads::downsample;
use super::Tales;
use crate::Game;
use fnv_world::fields::winner;
use std::error::Error;

pub const WMAP_WIDTH: u32 = 256;
pub const WMAP_HEIGHT: u32 = 128;
pub const WMAP_MAX_MARKERS: usize = 186;
pub const WMAP_MAX_NAMES: usize = 2048;
pub const WMAP_FLAG_VISIBLE: u8 = 1;
pub const WMAP_FLAG_DISCOVERED: u8 = 2;
const FLAG_INITIALLY_DISABLED: u32 = 0x0800;
const CELL_SIZE: f32 = 4096.0;
const BASE_WORLD_FORM: u32 = 0x000D_A726;
const HIGH_RES_MAP_TEX: &str = "textures\\interface\\worldmap\\wasteland_nv_2048_no_map.dds";

#[derive(Debug, Clone, PartialEq)]
pub struct WorldMapMarker {
    pub id: u32,
    pub x: f32,
    pub y: f32,
    pub name: String,
    pub kind: u8,
    pub flags: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorldMapData {
    pub world_form: u32,
    pub min_x: f32,
    pub min_y: f32,
    pub max_x: f32,
    pub max_y: f32,
    pub width: u16,
    pub height: u16,
    pub rgba: Vec<[u8; 4]>,
    pub markers: Vec<WorldMapMarker>,
}

/// Normalizes a plugin map texture path to lowercase backslash form under `textures\`.
fn normalize_map_path(raw: &str) -> String {
    let mut s = raw.trim().replace('/', "\\").to_ascii_lowercase();
    if !s.starts_with("textures\\") {
        s = format!("textures\\{s}");
    }
    s
}

/// Chooses the highest-resolution available world map texture path, or `None` if absent.
fn choose_map_texture(world_form: u32, icon: Option<&str>, exists: impl Fn(&str) -> bool) -> Option<String> {
    if world_form == BASE_WORLD_FORM && exists(HIGH_RES_MAP_TEX) {
        return Some(HIGH_RES_MAP_TEX.to_string());
    }
    let path = normalize_map_path(icon?);
    exists(&path).then_some(path)
}

/// Parses a `WRLD` `MNAM` 16-byte block: `(usable_w, usable_h, nw_x, nw_y, se_x, se_y)`.
fn parse_mnam(raw: &[u8]) -> Option<(u32, u32, f32, f32, f32, f32)> {
    if raw.len() < 16 {
        return None;
    }
    let uw = i32::from_le_bytes(raw[0..4].try_into().ok()?);
    let uh = i32::from_le_bytes(raw[4..8].try_into().ok()?);
    let nw_x = i16::from_le_bytes(raw[8..10].try_into().ok()?);
    let nw_y = i16::from_le_bytes(raw[10..12].try_into().ok()?);
    let se_x = i16::from_le_bytes(raw[12..14].try_into().ok()?);
    let se_y = i16::from_le_bytes(raw[14..16].try_into().ok()?);
    if nw_x > se_x || se_y > nw_y {
        return None;
    }
    let min_x = f32::from(nw_x) * CELL_SIZE;
    let max_x = (i32::from(se_x) + 1) as f32 * CELL_SIZE;
    let min_y = f32::from(se_y) * CELL_SIZE;
    let max_y = (i32::from(nw_y) + 1) as f32 * CELL_SIZE;
    let uw = if uw > 0 { uw as u32 } else { 0 };
    let uh = if uh > 0 { uh as u32 } else { 0 };
    Some((uw, uh, min_x, min_y, max_x, max_y))
}

/// Computes a `2:1` world-aspect crop rectangle covering `play_min..play_max`, clamped to `world_bounds`,
/// snapped to integer pixels inside `[0..usable_w] x [0..usable_h]`.
/// Returns `(px0, py0, px1, py1, world_min_x, world_min_y, world_max_x, world_max_y)`.
pub fn crop_rect(
    usable_w: u32,
    usable_h: u32,
    world_bounds: [f32; 4], // [min_x, min_y, max_x, max_y]
    play_min: [f32; 2],
    play_max: [f32; 2],
) -> Result<(usize, usize, usize, usize, [f32; 4]), String> {
    let [w_min_x, w_min_y, w_max_x, w_max_y] = world_bounds;
    let ww = w_max_x - w_min_x;
    let wh = w_max_y - w_min_y;
    if usable_w < 2 || usable_h < 2 || ww <= 0.0 || wh <= 0.0 {
        return Err("wmap: invalid world bounds or texture dimensions".into());
    }
    let pw = (play_max[0] - play_min[0]).max(CELL_SIZE);
    let ph = (play_max[1] - play_min[1]).max(CELL_SIZE);
    let pad_y = (ph * 0.25).max(CELL_SIZE);
    let mut crop_h = (ph + 2.0 * pad_y).max(pw * 0.5 + 2.0 * CELL_SIZE).max(49_152.0);
    let mut crop_w = crop_h * 2.0;
    if crop_w > ww {
        crop_w = ww;
        crop_h = crop_w * 0.5;
    }
    if crop_h > wh {
        crop_h = wh;
        crop_w = (crop_h * 2.0).min(ww);
    }
    let cx = (play_min[0] + play_max[0]) * 0.5;
    let cy = (play_min[1] + play_max[1]) * 0.5;
    let x0 = (cx - crop_w * 0.5).clamp(w_min_x, (w_max_x - crop_w).max(w_min_x));
    let y0 = (cy - crop_h * 0.5).clamp(w_min_y, (w_max_y - crop_h).max(w_min_y));
    let x1 = (x0 + crop_w).min(w_max_x);
    let y1 = (y0 + crop_h).min(w_max_y);

    let px0 = (((x0 - w_min_x) / ww) * usable_w as f32).floor().clamp(0.0, (usable_w - 2) as f32) as usize;
    let px1 = (((x1 - w_min_x) / ww) * usable_w as f32).ceil().clamp((px0 + 2) as f32, usable_w as f32) as usize;
    // DDS row 0 is north (w_max_y), bottom row is south (w_min_y).
    let py0 = (((w_max_y - y1) / wh) * usable_h as f32).floor().clamp(0.0, (usable_h - 2) as f32) as usize;
    let py1 = (((w_max_y - y0) / wh) * usable_h as f32).ceil().clamp((py0 + 2) as f32, usable_h as f32) as usize;

    let min_x = w_min_x + (px0 as f32 / usable_w as f32) * ww;
    let max_x = w_min_x + (px1 as f32 / usable_w as f32) * ww;
    let max_y = w_max_y - (py0 as f32 / usable_h as f32) * wh;
    let min_y = w_max_y - (py1 as f32 / usable_h as f32) * wh;
    Ok((px0, py0, px1, py1, [min_x, min_y, max_x, max_y]))
}

/// Applies one deterministic brightness-lift curve so the dark base-game map texture
/// shows roads, contours, and hills clearly on the PS2 GS without washing out shadows.
pub fn lift_brightness(rgba: &mut [[u8; 4]]) {
    for p in rgba {
        for c in &mut p[..3] {
            let v = f32::from(*c) / 255.0;
            let lifted = ((v * 2.2).powf(0.55) * 0.92).clamp(0.0, 1.0);
            *c = (lifted * 255.0).round() as u8;
        }
        p[3] = 255;
    }
}

/// Builds the opening `WorldMapData` (`256x128` lifted RGBA + opening markers in bounds).
/// Returns `Ok(None)` cleanly when the world map texture is absent from the player's install.
pub fn world_map_for_opening(
    game: &Game,
    tales: &Tales,
    world_form: u32,
    play_min: [f32; 2],
    play_max: [f32; 2],
) -> Result<Option<WorldMapData>, Box<dyn Error>> {
    let Some(fields) = tales.places.fields(world_form).map(|(_, f)| f) else {
        return Ok(None);
    };
    let icon = fields.string(b"ICON");
    let Some(tex_path) = choose_map_texture(world_form, icon.as_deref(), |p| game.exists(p)) else {
        return Ok(None);
    };
    let Some(mnam_raw) = fields.raw(b"MNAM").map(|s| s.data.as_slice()) else {
        return Ok(None);
    };
    let Some((mnam_w, mnam_h, w_min_x, w_min_y, w_max_x, w_max_y)) = parse_mnam(mnam_raw) else {
        return Ok(None);
    };

    let pic = game.picture(&tex_path, 2048)?;
    let usable_w = if mnam_w > 0 && mnam_w <= pic.width { mnam_w } else { pic.width };
    let usable_h = if mnam_h > 0 && mnam_h <= pic.height { mnam_h } else { pic.height };
    let (px0, py0, px1, py1, [min_x, min_y, max_x, max_y]) = crop_rect(
        usable_w,
        usable_h,
        [w_min_x, w_min_y, w_max_x, w_max_y],
        play_min,
        play_max,
    )?;

    let cw = px1 - px0;
    let ch = py1 - py0;
    let mut cropped = Vec::with_capacity(cw * ch);
    for y in py0..py1 {
        let row = y * pic.width as usize;
        cropped.extend_from_slice(&pic.rgba[row + px0..row + px1]);
    }
    let mut rgba = downsample(cw as u32, ch as u32, &cropped, WMAP_WIDTH, WMAP_HEIGHT)?;
    lift_brightness(&mut rgba);

    let mut raw_markers: Vec<(u32, f32, f32, u8, u8)> = tales
        .refs
        .refs
        .values()
        .filter_map(|p| {
            let mk = p.map_marker?;
            if p.flags & FLAG_INITIALLY_DISABLED != 0 {
                return None;
            }
            let cell = p.cell?;
            let info = tales.places.index.cells.get(&cell.0)?;
            if info.world != Some(world_form) {
                return None;
            }
            let (x, y) = (p.pos[0], p.pos[1]);
            if x < min_x || x > max_x || y < min_y || y > max_y {
                return None;
            }
            // FNAM bit 2 (0x04) is "Show All" Hidden; bit 0 (0x01) starts visible/discovered.
            // Keep non-hidden markers visible so menu_map.cpp shows undiscovered squares and lights
            // them up as the player walks within WMAP_DISCOVER_DIST.
            let flags = (if mk.flags & 4 == 0 { WMAP_FLAG_VISIBLE } else { 0 })
                | (if mk.flags & 1 != 0 { WMAP_FLAG_DISCOVERED } else { 0 });
            Some((p.id.0, x, y, mk.kind.min(15), flags))
        })
        .collect();
    raw_markers.sort_by_key(|m| m.0);

    let mut markers = Vec::new();
    let mut names_bytes = 0usize;
    for (id, x, y, kind, flags) in raw_markers {
        if markers.len() >= WMAP_MAX_MARKERS {
            break;
        }
        let full = winner(&tales.places.order, id)
            .and_then(|_| tales.places.fields(id))
            .and_then(|(_, f)| f.string(b"FULL"))
            .unwrap_or_default();
        let clean: String = full.chars().filter(|&c| c != '\0').take(63).collect();
        let need = clean.len() + 1;
        if names_bytes + need > WMAP_MAX_NAMES {
            break;
        }
        names_bytes += need;
        markers.push(WorldMapMarker { id, x, y, name: clean, kind, flags });
    }

    Ok(Some(WorldMapData {
        world_form,
        min_x,
        min_y,
        max_x,
        max_y,
        width: WMAP_WIDTH as u16,
        height: WMAP_HEIGHT as u16,
        rgba,
        markers,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choose_map_texture_returns_none_when_missing() {
        assert_eq!(choose_map_texture(BASE_WORLD_FORM, Some("interface\\worldmap\\missing.dds"), |_| false), None);
        assert_eq!(choose_map_texture(BASE_WORLD_FORM, None, |_| false), None);
        assert_eq!(
            choose_map_texture(BASE_WORLD_FORM, Some("interface/worldmap/fallback.dds"), |p| p == "textures\\interface\\worldmap\\fallback.dds"),
            Some("textures\\interface\\worldmap\\fallback.dds".to_string())
        );
        assert_eq!(
            choose_map_texture(BASE_WORLD_FORM, Some("interface/worldmap/fallback.dds"), |_| true),
            Some(HIGH_RES_MAP_TEX.to_string())
        );
    }

    #[test]
    fn crop_rect_preserves_2_to_1_aspect_and_clamps_inside_world() {
        let bounds = [-143_360.0, -102_400.0, 106_496.0, 147_456.0];
        let (px0, py0, px1, py1, [min_x, min_y, max_x, max_y]) = crop_rect(
            2048,
            2048,
            bounds,
            [-86_016.0, -20_480.0],
            [-57_344.0, 16_384.0],
        )
        .unwrap();
        assert!(px1 > px0 && py1 > py0 && px1 <= 2048 && py1 <= 2048);
        assert!(min_x >= bounds[0] && max_x <= bounds[2] && min_y >= bounds[1] && max_y <= bounds[3]);
        assert!(min_x <= -86_016.0 && max_x >= -57_344.0 && min_y <= -20_480.0 && max_y >= 16_384.0);
        let ratio = (max_x - min_x) / (max_y - min_y);
        assert!((ratio - 2.0).abs() < 0.05, "aspect ratio {ratio} must be close to 2:1");
    }

    #[test]
    fn lift_brightness_raises_dark_pixels_without_clipping() {
        let mut dark = vec![[12, 10, 8, 255]; 4];
        let mut bright = vec![[240, 235, 220, 255]; 4];
        let before_dark: u32 = dark[0][..3].iter().map(|&c| u32::from(c)).sum();
        lift_brightness(&mut dark);
        lift_brightness(&mut bright);
        let after_dark: u32 = dark[0][..3].iter().map(|&c| u32::from(c)).sum();
        assert!(after_dark > before_dark * 4, "dark pixels lifted: {before_dark} -> {after_dark}");
        assert!(bright[0][0] >= 220);
        assert_eq!(dark[0][3], 255);
    }
}
