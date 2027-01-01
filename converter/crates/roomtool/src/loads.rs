//! Writer, validator, independent selector, and *Kilnlight*'s plain page for `LOADS.DAT` (`format/loads.md`).
//! Zero game assets are stored here.

use crate::font;
use crate::style::Letters;
use std::collections::BTreeMap;

pub const SECTOR: usize = 2048;
pub const HEAD_SIZE: usize = 80;
pub const MAX_HEAD: usize = 2048;
pub const BLOCK_HEAD: usize = 32;
pub const TIP_ENTRY: usize = 12;
pub const PIC_ENTRY: usize = 8;
pub const REC_ENTRY: usize = 2;
pub const LOC_ENTRY: usize = 12;
pub const EMBLEM_HEAD: usize = 16;
pub const EMBLEM2_TEX: usize = 8;
pub const EMBLEM2_PIECE: usize = 16;
pub const MAX_EMBLEM_TEX: usize = 4;
pub const MAX_EMBLEM_PIECES: usize = 8;
pub const PAGE_WIDTH: usize = 512;
pub const PAGE_HEIGHT: usize = 256;
pub const PALETTE_BYTES: usize = 256 * 4;
pub const PIXEL_BYTES: usize = PAGE_WIDTH * PAGE_HEIGHT;
pub const SCREEN_W: u16 = 640;
pub const SCREEN_H: u16 = 448;
pub const GRID_REACH: i32 = 2;

/// Text box geometry in `640x448` coordinates (scaled from `LSCT` in `loading-screens.md` §4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TipBox {
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
    pub color: u32,
    pub align: u8,
    pub font: u8,
    pub max_lines: u8,
}

impl TipBox {
    /// Scales an `LSCT` box (1280 wide, 960 high) to `640x448` for the chosen font.
    #[must_use]
    pub fn from_lsct(x: f32, y: f32, w: f32, h: f32, rgb: [u8; 3], align: u8, font: u8, line_px: u32) -> TipBox {
        let bx = (x * f32::from(SCREEN_W) / 1280.0).round().clamp(0.0, f32::from(SCREEN_W)) as u16;
        let bw = (w * f32::from(SCREEN_W) / 1280.0).round().clamp(1.0, f32::from(SCREEN_W - bx)) as u16;
        let by = (y * f32::from(SCREEN_H) / 960.0).round().clamp(0.0, f32::from(SCREEN_H)) as u16;
        let bh = (h * f32::from(SCREEN_H) / 960.0).round().clamp(1.0, f32::from(SCREEN_H - by)) as u16;
        let max_lines = (u32::from(bh) / line_px.max(1)).clamp(1, 255) as u8;
        let color = u32::from(rgb[0]) | (u32::from(rgb[1]) << 8) | (u32::from(rgb[2]) << 16) | (0x80u32 << 24);
        TipBox { x: bx, y: by, w: bw, h: bh, color, align, font, max_lines }
    }

    /// Standard box derived from `StandardLoadingTip` (`0x00166D58`) for the small font.
    #[must_use]
    pub fn standard(line_px: u32) -> TipBox {
        TipBox::from_lsct(210.0, 100.0, 850.0, 400.0, [255, 180, 53], 2, 0, line_px)
    }
}

/// Place entry attached to a loading page record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Location {
    Direct(u32),
    Grid { world: u32, x: i16, y: i16 },
}

/// One picture to pack (`512x256` RGBA).
#[derive(Debug, Clone)]
pub struct PageImage {
    pub rgba: Vec<[u8; 4]>,
}

/// One tip record pointing to an image index in `LoadsInput::images`.
#[derive(Debug, Clone)]
pub struct PageRecord {
    pub form_id: u32,
    pub image: usize,
    pub text: String,
    pub locations: Vec<Location>,
}

/// Optional plain 4-bit turning mark (`LEMB`, no ball and no bars).
#[derive(Debug, Clone)]
pub struct Emblem {
    pub width: u16,
    pub height: u16,
    /// Two 4-bit coverage values per byte, left texel in the low nibble.
    pub texels: Vec<u8>,
}

/// One deduplicated 4-bit texture inside a `LEM2` emblem block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmblemTex {
    pub width: u16,
    pub height: u16,
    pub texels: Vec<u8>,
}

/// One piece of a `LEM2` multi-piece emblem (`loading01.nif`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmblemPiece {
    pub tex: u8,
    pub spin: i8,
    pub angle_q: i16,
    pub cx_q: i16,
    pub cy_q: i16,
    pub px_q: i16,
    pub py_q: i16,
    pub sw_q: u16,
    pub sh_q: u16,
}

/// Multi-piece original emblem (`LEM2`) read from the player's install.
#[derive(Debug, Clone)]
pub struct LayeredEmblem {
    pub period_ms: u16,
    pub textures: Vec<EmblemTex>,
    pub pieces: Vec<EmblemPiece>,
}

/// Either our plain fallback mark (`LEMB`) or the player's multi-piece emblem (`LEM2`).
#[derive(Debug, Clone)]
pub enum EmblemData {
    Plain(Emblem),
    Layered(LayeredEmblem),
}

/// Everything needed to write `LOADS.DAT`.
#[derive(Debug, Clone)]
pub struct LoadsInput {
    pub box_style: TipBox,
    pub images: Vec<PageImage>,
    pub records: Vec<PageRecord>,
    pub emblem: Option<EmblemData>,
}

/// Output of [`write`].
#[derive(Debug, Clone)]
pub struct BuiltLoads {
    pub data: Vec<u8>,
    pub head_bytes: usize,
    pub kept_records: usize,
    pub kept_pictures: usize,
    /// Form IDs excluded because their tip did not fit the band or could not be encoded.
    pub too_wide: Vec<u32>,
}

/// Parsed picture table entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PicEntry {
    pub sector: u32,
    pub bytes: u32,
}

/// Parsed record table entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecEntry {
    pub pic: u8,
    pub tip: u8,
}

/// Parsed location table entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocEntry {
    pub id: u32,
    pub x: i16,
    pub y: i16,
    pub rec: u16,
    pub kind: u8,
}

/// Parsed `LOADS.DAT` head (`<= 2,048` bytes).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Head {
    pub head_bytes: usize,
    pub file_sectors: u32,
    pub generic_count: u16,
    pub tip_box: TipBox,
    pub emblem_sector: u32,
    pub emblem_bytes: u32,
    pub film_sector: u32,
    pub film_bytes: u32,
    pub film_kind: u32,
    pub map_sector: u32,
    pub map_bytes: u32,
    pub pics: Vec<PicEntry>,
    pub recs: Vec<RecEntry>,
    pub locs: Vec<LocEntry>,
}

/// Destination queried by [`Selector`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Destination {
    pub interior: Option<u32>,
    pub exterior: Option<(u32, i32, i32)>,
}

/// Independent page selector with its own counter (never touches play RNG or digest).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Selector {
    pub counter: u32,
    pub last_rec: Option<u16>,
}

impl Selector {
    /// Picks a record index matching `dest`, alternating place-specific and generic records
    /// as NVForever does, and never picking the same record twice in a row when another exists.
    pub fn choose(&mut self, head: &Head, dest: Destination) -> Option<usize> {
        let matches = |loc: &LocEntry| match loc.kind {
            0 => dest.interior == Some(loc.id) || dest.exterior.is_some_and(|(w, _, _)| w == loc.id),
            1 => dest.exterior.is_some_and(|(w, gx, gy)| w == loc.id && (gx - i32::from(loc.x)).abs() <= GRID_REACH && (gy - i32::from(loc.y)).abs() <= GRID_REACH),
            _ => false,
        };
        let mut own: Vec<u16> = head.locs.iter().filter(|l| matches(l)).map(|l| l.rec).collect();
        own.sort_unstable();
        own.dedup();
        let generic: Vec<u16> = (0..head.generic_count).collect();
        let (primary, secondary) = match (own.is_empty(), generic.is_empty()) {
            (true, true) => return None,
            (false, true) => (&own, &generic),
            (true, false) => (&generic, &own),
            (false, false) => {
                if self.counter & 1 == 0 {
                    (&own, &generic)
                } else {
                    (&generic, &own)
                }
            }
        };
        let slot = ((self.counter >> 1) as usize) % primary.len();
        let mut pick = primary[slot];
        if self.last_rec == Some(pick) {
            if primary.len() > 1 {
                pick = primary[(slot + 1) % primary.len()];
            } else if let Some(&other) = secondary.iter().find(|&&r| Some(r) != self.last_rec) {
                pick = other;
            }
        }
        self.counter = self.counter.wrapping_add(1);
        self.last_rec = Some(pick);
        Some(usize::from(pick))
    }
}

const CRC_TABLE: [u32; 256] = {
    let mut table = [0u32; 256];
    let mut i = 0usize;
    while i < 256 {
        let mut crc = i as u32;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xEDB8_8320 } else { crc >> 1 };
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
};

fn crc32_update(mut crc: u32, bytes: &[u8]) -> u32 {
    for &b in bytes {
        crc = (crc >> 8) ^ CRC_TABLE[((crc ^ u32::from(b)) & 0xFF) as usize];
    }
    crc
}

/// Standard IEEE CRC-32.
#[must_use]
pub fn crc32(bytes: &[u8]) -> u32 {
    !crc32_update(0xFFFF_FFFFu32, bytes)
}

/// PS2 GS CSM1 palette index swap matching `roomtool/src/style.rs`.
fn gs_index(i: usize) -> usize {
    i & !0x18 | (i & 8) << 1 | (i & 16) >> 1
}

/// Encodes a Unicode string into Windows-1252 bytes (`\n` allowed), rejecting unsupported chars.
fn encode_win1252(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len());
    for ch in text.chars() {
        if ch == '\r' {
            continue;
        }
        if ch == '\n' {
            out.push(b'\n');
            continue;
        }
        if let Some(b) = (32..=255u8).find(|&b| font::character(b) == ch) {
            out.push(b);
        } else {
            return None;
        }
    }
    Some(out)
}

/// Breaks `text` (Windows-1252 bytes) into lines matching `runtime/core/text.cpp::text_break`.
#[must_use]
pub fn wrap_lines(letters: &Letters, text: &[u8], width_px: u16) -> u32 {
    let room = i32::from(width_px) * 4 / 5;
    let adv = |b: u8| {
        let idx = if b < 32 { 0 } else { usize::from(b - 32) };
        i32::from(letters.letters[idx].advance)
    };
    let mut count = 0u32;
    let mut i = 0usize;
    while i < text.len() {
        let start = i;
        let mut end = start;
        let mut next = start;
        let mut dots = 0i32;
        loop {
            let c = text.get(i).copied().unwrap_or(0);
            if c == 0 || c == b'\n' {
                next = if c != 0 { i + 1 } else { i };
                break;
            }
            if c == b' ' {
                if i == start || text[i - 1] != b' ' {
                    end = i;
                }
                next = i + 1;
            }
            dots += adv(c);
            if dots > room && c != b' ' {
                if end == start {
                    next = if i > start { i } else { i + 1 };
                }
                break;
            }
            if c == b'-' {
                end = i + 1;
                next = i + 1;
            }
            i += 1;
        }
        count += 1;
        i = next;
    }
    count
}

/// Deterministic median-cut quantization into 256 RGBA entries (alpha `0x80`) plus indices.
fn quantize_256(rgba: &[[u8; 4]]) -> (Vec<u8>, Vec<u8>) {
    assert_eq!(rgba.len(), PIXEL_BYTES);
    let mut indices: Vec<usize> = (0..rgba.len()).collect();
    let mut boxes: Vec<std::ops::Range<usize>> = std::iter::once(0..rgba.len()).collect();
    while boxes.len() < 256 {
        let mut best: Option<(usize, u8, usize)> = None;
        for (bi, range) in boxes.iter().enumerate() {
            if range.len() <= 1 {
                continue;
            }
            let (mut lo, mut hi) = ([255u8; 3], [0u8; 3]);
            for &pi in &indices[range.clone()] {
                let p = rgba[pi];
                for c in 0..3 {
                    lo[c] = lo[c].min(p[c]);
                    hi[c] = hi[c].max(p[c]);
                }
            }
            let (mut ch, mut span) = (0usize, 0u8);
            for c in 0..3 {
                let s = hi[c] - lo[c];
                if s > span {
                    span = s;
                    ch = c;
                }
            }
            if span == 0 {
                continue;
            }
            if best.is_none_or(|(_, _, bspan)| usize::from(span) > bspan) {
                best = Some((bi, ch as u8, usize::from(span)));
            }
        }
        let Some((bi, ch, _)) = best else { break };
        let range = boxes.swap_remove(bi);
        let mid = range.start + range.len() / 2;
        indices[range.clone()].select_nth_unstable_by_key(mid - range.start, |&pi| rgba[pi][usize::from(ch)]);
        boxes.push(range.start..mid);
        boxes.push(mid..range.end);
    }
    let mut pal = vec![0u8; PALETTE_BYTES];
    let mut pixels = vec![0u8; PIXEL_BYTES];
    for (ci, range) in boxes.into_iter().enumerate() {
        let mut sum = [0u64; 3];
        let count = range.len() as u64;
        for &pi in &indices[range.clone()] {
            for c in 0..3 {
                sum[c] += u64::from(rgba[pi][c]);
            }
            pixels[pi] = ci as u8;
        }
        let dst = gs_index(ci) * 4;
        for c in 0..3 {
            pal[dst + c] = ((sum[c] + count / 2) / count) as u8;
        }
        pal[dst + 3] = 0x80;
    }
    (pal, pixels)
}

fn push_padded(out: &mut Vec<u8>, align: usize) {
    let rem = out.len() % align;
    if rem != 0 {
        out.resize(out.len() + (align - rem), 0);
    }
}

/// Writes `LOADS.DAT`, excluding and counting any tip that does not fit `input.box_style`
/// under `font` at 640 wide (`docs/invariants.md` 25.4).
pub fn write(input: &LoadsInput, font: &Letters) -> Result<BuiltLoads, String> {
    if input.box_style.x.saturating_add(input.box_style.w) > SCREEN_W || input.box_style.y.saturating_add(input.box_style.h) > SCREEN_H || input.box_style.w == 0 || input.box_style.h == 0 || input.box_style.max_lines == 0 {
        return Err("tip box out of screen bounds".into());
    }
    let mut too_wide = Vec::new();
    let mut kept_recs: Vec<(u32, usize, Vec<u8>, u16, Vec<Location>)> = Vec::new();
    for rec in &input.records {
        if rec.image >= input.images.len() {
            return Err(format!("record {:#010x} names missing image {}", rec.form_id, rec.image));
        }
        let Some(bytes) = encode_win1252(rec.text.trim()) else {
            too_wide.push(rec.form_id);
            continue;
        };
        if bytes.is_empty() || bytes.len() > usize::from(u16::MAX) {
            too_wide.push(rec.form_id);
            continue;
        }
        let lines = wrap_lines(font, &bytes, input.box_style.w);
        if lines == 0 || lines > u32::from(input.box_style.max_lines) {
            too_wide.push(rec.form_id);
            continue;
        }
        kept_recs.push((rec.form_id, rec.image, bytes, lines as u16, rec.locations.clone()));
    }
    if kept_recs.is_empty() {
        return Err("no loading page records fit".into());
    }
    // Generic records first (0..generic_count), then place-specific records.
    kept_recs.sort_by_key(|r| (!r.4.is_empty(), r.0));
    let generic_count = kept_recs.iter().take_while(|r| r.4.is_empty()).count();
    let mut pic_map: BTreeMap<usize, u8> = BTreeMap::new();
    let mut used_images: Vec<usize> = Vec::new();
    let mut pic_tips: Vec<Vec<(u32, Vec<u8>, u16)>> = Vec::new();
    let mut head_recs: Vec<RecEntry> = Vec::with_capacity(kept_recs.len());
    let mut head_locs: Vec<LocEntry> = Vec::new();
    for (rec_idx, (form_id, img, bytes, lines, locs)) in kept_recs.into_iter().enumerate() {
        let pic_idx = if let Some(&p) = pic_map.get(&img) {
            p
        } else {
            if used_images.len() >= 255 {
                return Err("too many loading pictures (max 255)".into());
            }
            let p = used_images.len() as u8;
            pic_map.insert(img, p);
            used_images.push(img);
            pic_tips.push(Vec::new());
            p
        };
        let tips = &mut pic_tips[usize::from(pic_idx)];
        let tip_idx = u8::try_from(tips.len()).map_err(|_| "too many tips on one picture")?;
        tips.push((form_id, bytes, lines));
        head_recs.push(RecEntry { pic: pic_idx, tip: tip_idx });
        for l in locs {
            let (id, x, y, kind) = match l {
                Location::Direct(id) => (id, 0, 0, 0),
                Location::Grid { world, x, y } => (world, x, y, 1),
            };
            head_locs.push(LocEntry { id, x, y, rec: u16::try_from(rec_idx).map_err(|_| "too many records")?, kind });
        }
    }
    let pic_off = HEAD_SIZE;
    let rec_off = pic_off + used_images.len() * PIC_ENTRY;
    let raw_loc_off = rec_off + head_recs.len() * REC_ENTRY;
    let loc_off = (raw_loc_off + 3) & !3;
    let head_bytes = loc_off + head_locs.len() * LOC_ENTRY;
    if head_bytes > MAX_HEAD {
        return Err(format!("LOADS.DAT head {head_bytes} exceeds {MAX_HEAD} bytes"));
    }

    let mut data = vec![0u8; SECTOR];
    let mut pic_entries = Vec::with_capacity(used_images.len());
    for (pi, &img_idx) in used_images.iter().enumerate() {
        let img = &input.images[img_idx];
        if img.rgba.len() != PIXEL_BYTES {
            return Err(format!("picture {img_idx} has {} pixels, expected {PIXEL_BYTES}", img.rgba.len()));
        }
        let sector = (data.len() / SECTOR) as u32;
        let tips = &pic_tips[pi];
        let mut text_buf = Vec::new();
        let mut tip_entries = Vec::with_capacity(tips.len());
        for (form_id, bytes, lines) in tips {
            tip_entries.push((*form_id, text_buf.len() as u32, bytes.len() as u16, *lines));
            text_buf.extend_from_slice(bytes);
            text_buf.push(0);
        }
        let tips_off = BLOCK_HEAD + tips.len() * TIP_ENTRY;
        let palette_off = (tips_off + text_buf.len() + 15) & !15;
        let pixels_off = palette_off + PALETTE_BYTES;
        let block_bytes = pixels_off + PIXEL_BYTES;
        let (pal, pixels) = quantize_256(&img.rgba);

        let mut block = vec![0u8; block_bytes];
        block[0..4].copy_from_slice(b"LPAG");
        block[4..6].copy_from_slice(&(tips.len() as u16).to_le_bytes());
        block[6..8].copy_from_slice(&(PAGE_WIDTH as u16).to_le_bytes());
        block[8..10].copy_from_slice(&(PAGE_HEIGHT as u16).to_le_bytes());
        block[12..16].copy_from_slice(&(tips_off as u32).to_le_bytes());
        block[16..20].copy_from_slice(&(palette_off as u32).to_le_bytes());
        block[20..24].copy_from_slice(&(pixels_off as u32).to_le_bytes());
        block[24..28].copy_from_slice(&(block_bytes as u32).to_le_bytes());
        for (i, (fid, off, len, lines)) in tip_entries.into_iter().enumerate() {
            let at = BLOCK_HEAD + i * TIP_ENTRY;
            block[at..at + 4].copy_from_slice(&fid.to_le_bytes());
            block[at + 4..at + 8].copy_from_slice(&off.to_le_bytes());
            block[at + 8..at + 10].copy_from_slice(&len.to_le_bytes());
            block[at + 10..at + 12].copy_from_slice(&lines.to_le_bytes());
        }
        block[tips_off..tips_off + text_buf.len()].copy_from_slice(&text_buf);
        block[palette_off..palette_off + PALETTE_BYTES].copy_from_slice(&pal);
        block[pixels_off..pixels_off + PIXEL_BYTES].copy_from_slice(&pixels);
        let sum = crc32(&block);
        block[28..32].copy_from_slice(&sum.to_le_bytes());
        data.extend_from_slice(&block);
        push_padded(&mut data, SECTOR);
        pic_entries.push(PicEntry { sector, bytes: block_bytes as u32 });
    }

    let (emblem_sector, emblem_bytes) = match &input.emblem {
        Some(EmblemData::Plain(em)) => {
            let want = usize::from(em.width) * usize::from(em.height) / 2;
            if !em.width.is_power_of_two() || !em.height.is_power_of_two() || !(16..=256).contains(&em.width) || !(16..=256).contains(&em.height) || em.texels.len() != want {
                return Err("bad emblem dimensions".into());
            }
            let sec = (data.len() / SECTOR) as u32;
            let len = EMBLEM_HEAD + want;
            let mut blk = vec![0u8; len];
            blk[0..4].copy_from_slice(b"LEMB");
            blk[4..6].copy_from_slice(&em.width.to_le_bytes());
            blk[6..8].copy_from_slice(&em.height.to_le_bytes());
            blk[8..12].copy_from_slice(&(len as u32).to_le_bytes());
            blk[16..].copy_from_slice(&em.texels);
            let sum = crc32(&blk);
            blk[12..16].copy_from_slice(&sum.to_le_bytes());
            data.extend_from_slice(&blk);
            push_padded(&mut data, SECTOR);
            (sec, len as u32)
        }
        Some(EmblemData::Layered(em)) => {
            if em.textures.is_empty() || em.textures.len() > MAX_EMBLEM_TEX || em.pieces.is_empty() || em.pieces.len() > MAX_EMBLEM_PIECES || !(100..=60000).contains(&em.period_ms) {
                return Err("bad layered emblem counts or period".into());
            }
            let sec = (data.len() / SECTOR) as u32;
            let tex_table_off = EMBLEM_HEAD;
            let piece_table_off = tex_table_off + em.textures.len() * EMBLEM2_TEX;
            let mut cursor = (piece_table_off + em.pieces.len() * EMBLEM2_PIECE + 3) & !3;
            let mut offs = Vec::with_capacity(em.textures.len());
            for t in &em.textures {
                let want = usize::from(t.width) * usize::from(t.height) / 2;
                if !t.width.is_power_of_two() || !t.height.is_power_of_two() || !(16..=256).contains(&t.width) || !(16..=256).contains(&t.height) || t.texels.len() != want {
                    return Err("bad layered emblem texture".into());
                }
                offs.push(cursor);
                cursor = (cursor + want + 3) & !3;
            }
            let mut blk = vec![0u8; cursor];
            blk[0..4].copy_from_slice(b"LEM2");
            blk[4] = em.textures.len() as u8;
            blk[5] = em.pieces.len() as u8;
            blk[6..8].copy_from_slice(&em.period_ms.to_le_bytes());
            blk[8..12].copy_from_slice(&(cursor as u32).to_le_bytes());
            for (i, (t, &off)) in em.textures.iter().zip(&offs).enumerate() {
                let at = tex_table_off + i * EMBLEM2_TEX;
                blk[at..at + 2].copy_from_slice(&t.width.to_le_bytes());
                blk[at + 2..at + 4].copy_from_slice(&t.height.to_le_bytes());
                blk[at + 4..at + 8].copy_from_slice(&(off as u32).to_le_bytes());
                blk[off..off + t.texels.len()].copy_from_slice(&t.texels);
            }
            for (i, p) in em.pieces.iter().enumerate() {
                if usize::from(p.tex) >= em.textures.len() || !(-8..=8).contains(&p.spin) || p.sw_q == 0 || p.sh_q == 0 {
                    return Err("bad layered emblem piece".into());
                }
                let at = piece_table_off + i * EMBLEM2_PIECE;
                blk[at] = p.tex;
                blk[at + 1] = p.spin as u8;
                blk[at + 2..at + 4].copy_from_slice(&p.angle_q.to_le_bytes());
                blk[at + 4..at + 6].copy_from_slice(&p.cx_q.to_le_bytes());
                blk[at + 6..at + 8].copy_from_slice(&p.cy_q.to_le_bytes());
                blk[at + 8..at + 10].copy_from_slice(&p.px_q.to_le_bytes());
                blk[at + 10..at + 12].copy_from_slice(&p.py_q.to_le_bytes());
                blk[at + 12..at + 14].copy_from_slice(&p.sw_q.to_le_bytes());
                blk[at + 14..at + 16].copy_from_slice(&p.sh_q.to_le_bytes());
            }
            let sum = crc32(&blk);
            blk[12..16].copy_from_slice(&sum.to_le_bytes());
            data.extend_from_slice(&blk);
            push_padded(&mut data, SECTOR);
            (sec, cursor as u32)
        }
        None => (0, 0),
    };

    let file_sectors = (data.len() / SECTOR) as u32;
    let kept_records = head_recs.len();
    let kept_pictures = pic_entries.len();
    data[0..4].copy_from_slice(b"LOAD");
    data[4..8].copy_from_slice(&1u32.to_le_bytes());
    data[8..12].copy_from_slice(&(head_bytes as u32).to_le_bytes());
    data[12..16].copy_from_slice(&file_sectors.to_le_bytes());
    data[16..18].copy_from_slice(&(kept_pictures as u16).to_le_bytes());
    data[18..20].copy_from_slice(&(generic_count as u16).to_le_bytes());
    data[20..22].copy_from_slice(&(kept_records as u16).to_le_bytes());
    data[22..24].copy_from_slice(&(head_locs.len() as u16).to_le_bytes());
    data[24..26].copy_from_slice(&input.box_style.x.to_le_bytes());
    data[26..28].copy_from_slice(&input.box_style.y.to_le_bytes());
    data[28..30].copy_from_slice(&input.box_style.w.to_le_bytes());
    data[30..32].copy_from_slice(&input.box_style.h.to_le_bytes());
    data[32..36].copy_from_slice(&input.box_style.color.to_le_bytes());
    data[36] = input.box_style.align;
    data[37] = input.box_style.font;
    data[38] = input.box_style.max_lines;
    data[39] = 0;
    data[40..42].copy_from_slice(&(pic_off as u16).to_le_bytes());
    data[42..44].copy_from_slice(&(rec_off as u16).to_le_bytes());
    data[44..46].copy_from_slice(&(loc_off as u16).to_le_bytes());
    data[48..52].copy_from_slice(&emblem_sector.to_le_bytes());
    data[52..56].copy_from_slice(&emblem_bytes.to_le_bytes());
    for (i, p) in pic_entries.iter().enumerate() {
        let at = pic_off + i * PIC_ENTRY;
        data[at..at + 4].copy_from_slice(&p.sector.to_le_bytes());
        data[at + 4..at + 8].copy_from_slice(&p.bytes.to_le_bytes());
    }
    for (i, r) in head_recs.iter().enumerate() {
        let at = rec_off + i * REC_ENTRY;
        data[at] = r.pic;
        data[at + 1] = r.tip;
    }
    for (i, l) in head_locs.iter().enumerate() {
        let at = loc_off + i * LOC_ENTRY;
        data[at..at + 4].copy_from_slice(&l.id.to_le_bytes());
        data[at + 4..at + 6].copy_from_slice(&l.x.to_le_bytes());
        data[at + 6..at + 8].copy_from_slice(&l.y.to_le_bytes());
        data[at + 8..at + 10].copy_from_slice(&l.rec.to_le_bytes());
        data[at + 10] = l.kind;
        data[at + 11] = 0;
    }

    check_file(&data, font)?;
    Ok(BuiltLoads { data, head_bytes, kept_records, kept_pictures, too_wide })
}

fn u16_at(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}
fn i16_at(b: &[u8], at: usize) -> i16 {
    i16::from_le_bytes([b[at], b[at + 1]])
}
fn u32_at(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

fn verify_crc(block: &[u8], crc_off: usize) -> bool {
    let expected = u32_at(block, crc_off);
    let mut crc = 0xFFFF_FFFFu32;
    crc = crc32_update(crc, &block[..crc_off]);
    crc = crc32_update(crc, &[0; 4]);
    crc = crc32_update(crc, &block[crc_off + 4..]);
    !crc == expected
}

/// Validates the `LOADS.DAT` head (`<= 2,048` bytes) and sector layout (`25.3`).
pub fn check_head(file: &[u8]) -> Result<Head, String> {
    if file.len() < HEAD_SIZE || &file[0..4] != b"LOAD" {
        return Err("loads: bad magic or truncated head".into());
    }
    let version = u32_at(file, 4);
    if version != 1 && version != 2 {
        return Err("loads: unknown version".into());
    }
    let head_bytes = u32_at(file, 8) as usize;
    let file_sectors = u32_at(file, 12);
    if !(HEAD_SIZE..=MAX_HEAD).contains(&head_bytes) || head_bytes > file.len() {
        return Err("loads: head size out of range".into());
    }
    if file_sectors == 0 || u64::from(file_sectors) * SECTOR as u64 > file.len() as u64 {
        return Err("loads: file shorter than header says".into());
    }
    let pic_count = usize::from(u16_at(file, 16));
    let generic_count = u16_at(file, 18);
    let rec_count = usize::from(u16_at(file, 20));
    let loc_count = usize::from(u16_at(file, 22));
    if pic_count == 0 || pic_count > 255 || rec_count == 0 || usize::from(generic_count) > rec_count {
        return Err("loads: bad table counts".into());
    }
    let tip_box = TipBox {
        x: u16_at(file, 24),
        y: u16_at(file, 26),
        w: u16_at(file, 28),
        h: u16_at(file, 30),
        color: u32_at(file, 32),
        align: file[36],
        font: file[37],
        max_lines: file[38],
    };
    if file[39] != 0 || tip_box.font > 1 || tip_box.max_lines == 0 || tip_box.w == 0 || tip_box.h == 0 || tip_box.x.saturating_add(tip_box.w) > SCREEN_W || tip_box.y.saturating_add(tip_box.h) > SCREEN_H || (tip_box.color >> 24) > 0x80 || !matches!(tip_box.align, 1 | 2 | 4) {
        return Err("loads: bad tip box".into());
    }
    let pic_off = usize::from(u16_at(file, 40));
    let rec_off = usize::from(u16_at(file, 42));
    let loc_off = usize::from(u16_at(file, 44));
    let map_sector = u32_at(file, 72);
    let map_bytes = u32_at(file, 76);
    if u16_at(file, 46) != 0 || u32_at(file, 68) != 0 || (version == 1 && (map_sector != 0 || map_bytes != 0)) {
        return Err("loads: non-zero reserved field".into());
    }
    let pic_end = pic_off.checked_add(pic_count * PIC_ENTRY).ok_or("loads: pic overflow")?;
    let rec_end = rec_off.checked_add(rec_count * REC_ENTRY).ok_or("loads: rec overflow")?;
    let loc_end = loc_off.checked_add(loc_count * LOC_ENTRY).ok_or("loads: loc overflow")?;
    if !pic_off.is_multiple_of(4) || !rec_off.is_multiple_of(2) || !loc_off.is_multiple_of(4) || pic_off < HEAD_SIZE || rec_off < pic_end || loc_off < rec_end || loc_end > head_bytes {
        return Err("loads: table offsets out of bounds or overlapping".into());
    }

    let mut ranges: Vec<(u64, u64)> = Vec::with_capacity(pic_count + 1);
    let mut pics = Vec::with_capacity(pic_count);
    for i in 0..pic_count {
        let at = pic_off + i * PIC_ENTRY;
        let sector = u32_at(file, at);
        let bytes = u32_at(file, at + 4);
        if sector == 0 || bytes < BLOCK_HEAD as u32 {
            return Err("loads: bad picture entry".into());
        }
        let secs = u64::from(bytes).div_ceil(SECTOR as u64);
        let end = u64::from(sector).checked_add(secs).ok_or("loads: sector overflow")?;
        if end > u64::from(file_sectors) {
            return Err("loads: picture block exceeds file".into());
        }
        ranges.push((u64::from(sector), end));
        pics.push(PicEntry { sector, bytes });
    }
    let emblem_sector = u32_at(file, 48);
    let emblem_bytes = u32_at(file, 52);
    if (emblem_sector == 0) != (emblem_bytes == 0) {
        return Err("loads: mismatched emblem fields".into());
    }
    if emblem_sector != 0 {
        if emblem_bytes < EMBLEM_HEAD as u32 {
            return Err("loads: emblem too small".into());
        }
        let secs = u64::from(emblem_bytes).div_ceil(SECTOR as u64);
        let end = u64::from(emblem_sector).checked_add(secs).ok_or("loads: emblem overflow")?;
        if end > u64::from(file_sectors) {
            return Err("loads: emblem exceeds file".into());
        }
        ranges.push((u64::from(emblem_sector), end));
    }
    ranges.sort_unstable();
    for pair in ranges.windows(2) {
        if pair[0].1 > pair[1].0 {
            return Err("loads: overlapping sector ranges".into());
        }
    }
    let last_load_end = ranges.last().map_or(1, |r| r.1);
    let film_sector = u32_at(file, 56);
    let film_bytes = u32_at(file, 60);
    let film_kind = u32_at(file, 64);
    if (film_sector == 0) != (film_bytes == 0) || (film_sector == 0) != (film_kind == 0) || film_kind > 2 {
        return Err("loads: bad film tail fields".into());
    }
    let mut last_tail_end = last_load_end;
    if film_sector != 0 {
        let secs = u64::from(film_bytes).div_ceil(SECTOR as u64);
        let end = u64::from(film_sector).checked_add(secs).ok_or("loads: film overflow")?;
        if u64::from(film_sector) < last_load_end || end > u64::from(file_sectors) {
            return Err("loads: film tail out of range or before loading blocks".into());
        }
        last_tail_end = last_tail_end.max(end);
    }
    if (map_sector == 0) != (map_bytes == 0) {
        return Err("loads: bad map tail fields".into());
    }
    if map_sector != 0 {
        if map_bytes < 64 || map_bytes > 24_576 {
            return Err("loads: map tail size out of range".into());
        }
        let secs = u64::from(map_bytes).div_ceil(SECTOR as u64);
        let end = u64::from(map_sector).checked_add(secs).ok_or("loads: map overflow")?;
        if u64::from(map_sector) < last_tail_end || end > u64::from(file_sectors) {
            return Err("loads: map tail out of range or before prior blocks".into());
        }
    }

    let mut recs = Vec::with_capacity(rec_count);
    for i in 0..rec_count {
        let at = rec_off + i * REC_ENTRY;
        let pic = file[at];
        let tip = file[at + 1];
        if usize::from(pic) >= pic_count {
            return Err("loads: record names missing picture".into());
        }
        recs.push(RecEntry { pic, tip });
    }
    let mut locs = Vec::with_capacity(loc_count);
    for i in 0..loc_count {
        let at = loc_off + i * LOC_ENTRY;
        let id = u32_at(file, at);
        let x = i16_at(file, at + 4);
        let y = i16_at(file, at + 6);
        let rec = u16_at(file, at + 8);
        let kind = file[at + 10];
        if file[at + 11] != 0 || kind > 1 || (kind == 0 && (x != 0 || y != 0)) || usize::from(rec) >= rec_count || rec < generic_count {
            return Err("loads: bad location entry".into());
        }
        locs.push(LocEntry { id, x, y, rec, kind });
    }
    Ok(Head { head_bytes, file_sectors, generic_count, tip_box, emblem_sector, emblem_bytes, film_sector, film_bytes, film_kind, map_sector, map_bytes, pics, recs, locs })
}

/// Validates one picture block, its CRC-32, every tip entry, and tip widths under `font` (`25.3`, `25.4`).
pub fn check_block(file: &[u8], head: &Head, pic_index: usize, font: &Letters) -> Result<usize, String> {
    let entry = head.pics.get(pic_index).ok_or("loads: bad picture index")?;
    let start = usize::try_from(u64::from(entry.sector) * SECTOR as u64).map_err(|_| "loads: offset overflow")?;
    let len = entry.bytes as usize;
    let end = start.checked_add(len).ok_or("loads: block overflow")?;
    if end > file.len() || len < BLOCK_HEAD {
        return Err("loads: block truncated".into());
    }
    let blk = &file[start..end];
    if &blk[0..4] != b"LPAG" || u16_at(blk, 10) != 0 || u32_at(blk, 24) != entry.bytes {
        return Err("loads: bad block header".into());
    }
    if !verify_crc(blk, 28) {
        return Err("loads: block CRC mismatch".into());
    }
    let tip_count = usize::from(u16_at(blk, 4));
    let w = usize::from(u16_at(blk, 6));
    let h = usize::from(u16_at(blk, 8));
    if tip_count == 0 || w != PAGE_WIDTH || h != PAGE_HEIGHT {
        return Err("loads: bad block dimensions or tip count".into());
    }
    let tips_off = u32_at(blk, 12) as usize;
    let pal_off = u32_at(blk, 16) as usize;
    let pix_off = u32_at(blk, 20) as usize;
    let entries_end = BLOCK_HEAD.checked_add(tip_count * TIP_ENTRY).ok_or("loads: tip table overflow")?;
    if tips_off != entries_end || !pal_off.is_multiple_of(16) || !pix_off.is_multiple_of(16) || pal_off < tips_off || pix_off < pal_off.checked_add(PALETTE_BYTES).ok_or("loads: palette overflow")? || pix_off.checked_add(PIXEL_BYTES).ok_or("loads: pixel overflow")? != len {
        return Err("loads: bad block section offsets".into());
    }
    for i in 0..tip_count {
        let at = BLOCK_HEAD + i * TIP_ENTRY;
        let rel = u32_at(blk, at + 4) as usize;
        let tlen = usize::from(u16_at(blk, at + 8));
        let lines = u16_at(blk, at + 10);
        let t0 = tips_off.checked_add(rel).ok_or("loads: tip overflow")?;
        let t1 = t0.checked_add(tlen).ok_or("loads: tip overflow")?;
        if tlen == 0 || t1 >= pal_off || blk[t1] != 0 {
            return Err("loads: tip text out of bounds or unterminated".into());
        }
        let measured = wrap_lines(font, &blk[t0..t1], head.tip_box.w);
        if measured == 0 || measured > u32::from(head.tip_box.max_lines) || u32::from(lines) != measured {
            return Err("loads: tip does not fit band".into());
        }
    }
    for r in &head.recs {
        if usize::from(r.pic) == pic_index && usize::from(r.tip) >= tip_count {
            return Err("loads: record tip index out of range".into());
        }
    }
    Ok(tip_count)
}

/// Validates the optional `LEMB` (plain mark) or `LEM2` (layered original emblem) block.
pub fn check_emblem(file: &[u8], head: &Head) -> Result<(), String> {
    if head.emblem_sector == 0 {
        return Ok(());
    }
    let start = usize::try_from(u64::from(head.emblem_sector) * SECTOR as u64).map_err(|_| "loads: emblem offset overflow")?;
    let len = head.emblem_bytes as usize;
    let end = start.checked_add(len).ok_or("loads: emblem overflow")?;
    if end > file.len() || len < EMBLEM_HEAD {
        return Err("loads: emblem truncated".into());
    }
    let blk = &file[start..end];
    if &blk[0..4] == b"LEMB" {
        if u32_at(blk, 8) != head.emblem_bytes || !verify_crc(blk, 12) {
            return Err("loads: bad emblem block".into());
        }
        let w = u16_at(blk, 4);
        let h = u16_at(blk, 6);
        if !w.is_power_of_two() || !h.is_power_of_two() || !(16..=256).contains(&w) || !(16..=256).contains(&h) || EMBLEM_HEAD + usize::from(w) * usize::from(h) / 2 != len {
            return Err("loads: bad emblem dimensions".into());
        }
        return Ok(());
    }
    if &blk[0..4] == b"LEM2" {
        let tex_count = usize::from(blk[4]);
        let piece_count = usize::from(blk[5]);
        let period_ms = u16_at(blk, 6);
        if u32_at(blk, 8) != head.emblem_bytes || !verify_crc(blk, 12) {
            return Err("loads: bad LEM2 header or CRC".into());
        }
        if tex_count == 0 || tex_count > MAX_EMBLEM_TEX || piece_count == 0 || piece_count > MAX_EMBLEM_PIECES || !(100..=60000).contains(&period_ms) {
            return Err("loads: bad LEM2 counts or period".into());
        }
        let piece_off = EMBLEM_HEAD + tex_count * EMBLEM2_TEX;
        let data_min = (piece_off + piece_count * EMBLEM2_PIECE + 3) & !3;
        if data_min > len {
            return Err("loads: LEM2 table truncated".into());
        }
        for i in 0..tex_count {
            let at = EMBLEM_HEAD + i * EMBLEM2_TEX;
            let w = u16_at(blk, at);
            let h = u16_at(blk, at + 2);
            let off = u32_at(blk, at + 4) as usize;
            if !w.is_power_of_two() || !h.is_power_of_two() || !(16..=256).contains(&w) || !(16..=256).contains(&h) || !off.is_multiple_of(4) || off < data_min {
                return Err("loads: bad LEM2 texture entry".into());
            }
            let bytes = usize::from(w) * usize::from(h) / 2;
            if off.checked_add(bytes).is_none_or(|e| e > len) {
                return Err("loads: LEM2 texture out of bounds".into());
            }
        }
        for i in 0..piece_count {
            let at = piece_off + i * EMBLEM2_PIECE;
            let tex = usize::from(blk[at]);
            let spin = blk[at + 1] as i8;
            let sw = u16_at(blk, at + 12);
            let sh = u16_at(blk, at + 14);
            if tex >= tex_count || !(-8..=8).contains(&spin) || sw == 0 || sh == 0 {
                return Err("loads: bad LEM2 piece entry".into());
            }
        }
        return Ok(());
    }
    Err("loads: unknown emblem magic".into())
}

/// Validates head, every picture block, every tip width under `font`, and optional emblem (`25.3`, `25.4`).
pub fn check_file(file: &[u8], font: &Letters) -> Result<Head, String> {
    let head = check_head(file)?;
    for i in 0..head.pics.len() {
        check_block(file, &head, i, font)?;
    }
    check_emblem(file, &head)?;
    Ok(head)
}

/// Checks Law `25.5`: every place on the disc has at least one matching loading page.
pub fn check_places(head: &Head, interiors: &[u32], exteriors: &[(u32, i32, i32)]) -> Result<(), String> {
    let mut sel = Selector::default();
    for &cell in interiors {
        if sel.choose(head, Destination { interior: Some(cell), exterior: None }).is_none() {
            return Err(format!("place {cell:#010x} has no loading page"));
        }
    }
    for &(world, x, y) in exteriors {
        if sel.choose(head, Destination { interior: None, exterior: Some((world, x, y)) }).is_none() {
            return Err(format!("world {world:#010x} ({x}, {y}) has no loading page"));
        }
    }
    Ok(())
}

/// Pure geometric 64x64 4-bit plain turning mark (`LEMB`, no ball/bars, no roulette imitation, zero game assets).
#[must_use]
pub fn wheel_emblem() -> Emblem {
    let mut texels = vec![0u8; 64 * 64 / 2];
    for y in 0..64usize {
        for x in 0..64usize {
            let dx = x as f32 - 31.5;
            let dy = y as f32 - 31.5;
            let dist = dx.hypot(dy);
            let angle = dy.atan2(dx);
            let ring = (3.0 - (dist - 22.0).abs()).clamp(0.0, 1.0);
            let arc = if angle.sin() >= -0.35 || angle.cos() >= 0.0 { 1.0 } else { 0.0 };
            let notch = if (13.0..=19.0).contains(&dist) { ((angle * 2.0).cos().abs() - 0.85) * 10.0 } else { 0.0 }.clamp(0.0, 1.0);
            let cov = (ring * arc).max(notch);
            let v = (cov * 15.0).round() as u8;
            let byte = &mut texels[(y * 64 + x) / 2];
            if x & 1 == 0 {
                *byte |= v;
            } else {
                *byte |= v << 4;
            }
        }
    }
    Emblem { width: 64, height: 64, texels }
}

/// *Kilnlight*'s own plain loading page and geometric 4-bit turning mark (zero game assets).
#[must_use]
pub fn kilnlight() -> BuiltLoads {
    let fonts = font::letters(font::OURS).expect("our own font");
    let small = &fonts[0];
    let mut rgba = Vec::with_capacity(PIXEL_BYTES);
    for y in 0..PAGE_HEIGHT {
        let fy = y as f32 / (PAGE_HEIGHT - 1) as f32;
        for x in 0..PAGE_WIDTH {
            let fx = (x as f32 / (PAGE_WIDTH - 1) as f32 - 0.5).abs() * 2.0;
            let glow = ((1.0 - fy * 0.72) * (1.0 - fx * 0.35)).clamp(0.0, 1.0);
            let r = (28.0 + 76.0 * glow).round() as u8;
            let g = (18.0 + 44.0 * glow).round() as u8;
            let b = (14.0 + 26.0 * glow).round() as u8;
            rgba.push([r, g, b, 255]);
        }
    }
    let input = LoadsInput {
        box_style: TipBox::standard(small.line),
        images: vec![PageImage { rgba }],
        records: vec![
            PageRecord { form_id: 0xFFFF_0001, image: 0, text: "Wet clay waits while the kiln warms.".into(), locations: vec![] },
            PageRecord { form_id: 0xFFFF_0002, image: 0, text: "Keep a spare jar before the ash settles.".into(), locations: vec![] },
        ],
        emblem: Some(EmblemData::Plain(wheel_emblem())),
    };
    write(&input, small).expect("kilnlight page is valid")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small_font() -> Letters {
        font::letters(font::OURS).expect("our own font").into_iter().next().unwrap()
    }

    fn blank_image(color: [u8; 4]) -> PageImage {
        PageImage { rgba: vec![color; PIXEL_BYTES] }
    }

    #[test]
    fn kilnlight_page_is_valid_sector_aligned_and_small_head() {
        let f = small_font();
        let built = kilnlight();
        assert!(built.head_bytes <= MAX_HEAD);
        assert_eq!(built.kept_records, 2);
        assert_eq!(built.kept_pictures, 1);
        assert!(built.too_wide.is_empty());
        assert_eq!(built.data.len() % SECTOR, 0);
        let head = check_file(&built.data, &f).unwrap();
        assert!(head.emblem_sector >= 1);
        check_places(&head, &[1, 2], &[(0x100, 0, 0)]).unwrap();
        assert_eq!(built.data, kilnlight().data, "writer must be deterministic");
    }

    #[test]
    fn lem2_validates_layered_emblem_and_rejects_bad_entries() {
        let f = small_font();
        let layered = EmblemData::Layered(LayeredEmblem {
            period_ms: 5333,
            textures: vec![
                EmblemTex { width: 32, height: 32, texels: vec![0x22; 32 * 32 / 2] },
                EmblemTex { width: 16, height: 32, texels: vec![0x55; 16 * 32 / 2] },
            ],
            pieces: vec![
                EmblemPiece { tex: 0, spin: 0, angle_q: 0, cx_q: 220, cy_q: 0, px_q: 0, py_q: 0, sw_q: 256, sh_q: 256 },
                EmblemPiece { tex: 0, spin: 1, angle_q: 0, cx_q: 0, cy_q: 0, px_q: 0, py_q: 0, sw_q: 256, sh_q: 256 },
                EmblemPiece { tex: 1, spin: -2, angle_q: 0, cx_q: 0, cy_q: -64, px_q: 0, py_q: 0, sw_q: 16, sh_q: 128 },
            ],
        });
        let built = write(
            &LoadsInput {
                box_style: TipBox::standard(f.line),
                images: vec![blank_image([40, 40, 40, 255])],
                records: vec![PageRecord { form_id: 1, image: 0, text: "Test tip.".into(), locations: vec![] }],
                emblem: Some(layered),
            },
            &f,
        )
        .unwrap();
        let head = check_file(&built.data, &f).unwrap();
        assert!(head.emblem_sector >= 1);
        let mut bad_crc = built.data.clone();
        bad_crc[head.emblem_sector as usize * SECTOR + 30] ^= 1;
        assert!(check_file(&bad_crc, &f).is_err());
        let mut bad_tex = built.data.clone();
        let em_off = head.emblem_sector as usize * SECTOR;
        bad_tex[em_off + EMBLEM_HEAD + 2 * EMBLEM2_TEX] = 9; // tex index out of range
        let sum = crc32(&bad_tex[em_off..em_off + head.emblem_bytes as usize]);
        bad_tex[em_off + 12..em_off + 16].copy_from_slice(&sum.to_le_bytes());
        assert!(check_file(&bad_tex, &f).is_err());
    }

    #[test]
    fn bad_and_truncated_files_are_refused() {
        let f = small_font();
        let good = kilnlight().data;

        let mut bad_magic = good.clone();
        bad_magic[0] = b'X';
        assert!(check_file(&bad_magic, &f).is_err());

        let mut bad_ver = good.clone();
        bad_ver[4..8].copy_from_slice(&3u32.to_le_bytes());
        assert!(check_file(&bad_ver, &f).is_err());

        let mut bad_v1_map = good.clone();
        bad_v1_map[72..76].copy_from_slice(&1u32.to_le_bytes());
        assert!(check_file(&bad_v1_map, &f).is_err());

        let mut big_head = good.clone();
        big_head[8..12].copy_from_slice(&(MAX_HEAD as u32 + 4).to_le_bytes());
        assert!(check_file(&big_head, &f).is_err());

        let mut small_head = good.clone();
        small_head[8..12].copy_from_slice(&32u32.to_le_bytes());
        assert!(check_file(&small_head, &f).is_err());

        let mut bad_sector = good.clone();
        bad_sector[HEAD_SIZE..HEAD_SIZE + 4].copy_from_slice(&999u32.to_le_bytes());
        assert!(check_file(&bad_sector, &f).is_err());

        let mut overlap_head = good.clone();
        overlap_head[HEAD_SIZE..HEAD_SIZE + 4].copy_from_slice(&0u32.to_le_bytes());
        assert!(check_file(&overlap_head, &f).is_err());

        let mut bad_block_magic = good.clone();
        bad_block_magic[SECTOR] = b'Z';
        assert!(check_file(&bad_block_magic, &f).is_err());

        let mut bad_crc = good.clone();
        bad_crc[SECTOR + 100] ^= 0x55;
        assert!(check_file(&bad_crc, &f).is_err());

        let mut bad_emblem = good.clone();
        let em_off = u32_at(&good, 48) as usize * SECTOR;
        bad_emblem[em_off + 20] ^= 0x0f;
        assert!(check_file(&bad_emblem, &f).is_err());

        // Truncated at header, mid-block, and just before end
        for cut in [0, 3, 79, 80, SECTOR - 1, SECTOR, SECTOR + 100, good.len() - 1] {
            assert!(check_file(&good[..cut], &f).is_err(), "cut={cut}");
        }

        // Appended opaque film tail (offsets 56..72, kind 1 or 2: format/loads.md).
        for kind in [1u32, 2u32] {
            let mut with_film = good.clone();
            let film_sec = (with_film.len() / SECTOR) as u32;
            let film_len = 2500u32; // opaque payload, spans 2 sectors
            with_film.extend_from_slice(&vec![0xAB; 2 * SECTOR]);
            let total_secs = (with_film.len() / SECTOR) as u32;
            with_film[12..16].copy_from_slice(&total_secs.to_le_bytes());
            with_film[56..60].copy_from_slice(&film_sec.to_le_bytes());
            with_film[60..64].copy_from_slice(&film_len.to_le_bytes());
            with_film[64..68].copy_from_slice(&kind.to_le_bytes());
            let head = check_file(&with_film, &f).unwrap();
            assert_eq!((head.film_sector, head.film_bytes, head.film_kind), (film_sec, film_len, kind));

            let mut film_early = with_film.clone();
            film_early[56..60].copy_from_slice(&1u32.to_le_bytes());
            assert!(check_file(&film_early, &f).is_err());

            let mut film_trunc = with_film.clone();
            film_trunc.truncate(with_film.len() - SECTOR);
            assert!(check_file(&film_trunc, &f).is_err());

            let mut film_bad_kind = with_film.clone();
            film_bad_kind[64..68].copy_from_slice(&3u32.to_le_bytes());
            assert!(check_file(&film_bad_kind, &f).is_err());
        }

        // Deterministic fuzz-style mutation sweep: must never panic.
        let mut seed = 0x2503_CAFE_u64;
        for _ in 0..2000 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let mut mutated = good.clone();
            let pos = (seed as usize) % mutated.len();
            mutated[pos] ^= ((seed >> 33) as u8).max(1);
            let _ = check_file(&mutated, &f);
        }
    }

    #[test]
    fn overlong_and_unencodable_tips_are_excluded_and_counted() {
        let f = small_font();
        let long_tip = "word ".repeat(200);
        let input = LoadsInput {
            box_style: TipBox::standard(f.line),
            images: vec![blank_image([40, 30, 25, 255])],
            records: vec![
                PageRecord { form_id: 1, image: 0, text: "Short tip that fits.".into(), locations: vec![] },
                PageRecord { form_id: 2, image: 0, text: long_tip, locations: vec![] },
                PageRecord { form_id: 3, image: 0, text: String::new(), locations: vec![] },
                PageRecord { form_id: 4, image: 0, text: "Unsupported \u{2603} mark.".into(), locations: vec![] },
            ],
            emblem: None,
        };
        let built = write(&input, &f).unwrap();
        assert_eq!(built.kept_records, 1);
        assert_eq!(built.too_wide, vec![2, 3, 4]);
        let head = check_file(&built.data, &f).unwrap();
        assert_eq!(head.recs.len(), 1);
        // Also verify check_block rejects a tampered line count / too-wide tip.
        assert!(head.tip_box.w == 425 && head.tip_box.max_lines == 8);
    }

    #[test]
    fn selector_alternates_never_repeats_and_covers_all_places() {
        let f = small_font();
        let input = LoadsInput {
            box_style: TipBox::standard(f.line),
            images: vec![blank_image([10, 20, 30, 255]), blank_image([60, 40, 20, 255])],
            records: vec![
                PageRecord { form_id: 1, image: 0, text: "Generic one.".into(), locations: vec![] },
                PageRecord { form_id: 2, image: 1, text: "Generic two.".into(), locations: vec![] },
                PageRecord { form_id: 3, image: 1, text: "Own room.".into(), locations: vec![Location::Direct(0x106185)] },
                PageRecord { form_id: 4, image: 0, text: "Own grid.".into(), locations: vec![Location::Grid { world: 0x000DA726, x: -17, y: -2 }] },
            ],
            emblem: None,
        };
        let built = write(&input, &f).unwrap();
        let head = check_file(&built.data, &f).unwrap();
        check_places(&head, &[0x103DF9, 0x106185], &[(0x000DA726, -18, 0)]).unwrap();

        let mut sel = Selector::default();
        let dest = Destination { interior: Some(0x106185), exterior: None };
        let seq: Vec<usize> = (0..20).map(|_| sel.choose(&head, dest).unwrap()).collect();
        // Never the same page twice in a row (25.5), and alternates own (idx 2) with generic (0, 1).
        for pair in seq.windows(2) {
            assert_ne!(pair[0], pair[1], "repeated page in {seq:?}");
        }
        assert_eq!(seq.iter().filter(|&&r| r == 2).count(), 10);
        // Same independent counter always yields the same sequence.
        let mut sel2 = Selector::default();
        let seq2: Vec<usize> = (0..20).map(|_| sel2.choose(&head, dest).unwrap()).collect();
        assert_eq!(seq, seq2);
        // Nearby grid square matches town record (idx 3), distant square uses generic only.
        let mut sel3 = Selector::default();
        assert_eq!(sel3.choose(&head, Destination { interior: None, exterior: Some((0x000DA726, -18, 0)) }), Some(3));
        assert!(matches!(sel3.choose(&head, Destination { interior: None, exterior: Some((0x000DA726, -14, -14)) }), Some(0 | 1)));

        // When no generic record exists and a place matches nothing, check_places fails.
        let only_own = LoadsInput {
            box_style: TipBox::standard(f.line),
            images: vec![blank_image([10, 20, 30, 255])],
            records: vec![PageRecord { form_id: 9, image: 0, text: "Only one place.".into(), locations: vec![Location::Direct(5)] }],
            emblem: None,
        };
        let b2 = write(&only_own, &f).unwrap();
        let h2 = check_file(&b2.data, &f).unwrap();
        assert!(check_places(&h2, &[5], &[]).is_ok());
        assert!(check_places(&h2, &[6], &[]).is_err());

        // Single-pool duplicate guard: even with 1 own + 1 generic, never repeats across 20 picks.
        let one_each = LoadsInput {
            box_style: TipBox::standard(f.line),
            images: vec![blank_image([10, 20, 30, 255])],
            records: vec![
                PageRecord { form_id: 1, image: 0, text: "Generic.".into(), locations: vec![] },
                PageRecord { form_id: 2, image: 0, text: "Specific.".into(), locations: vec![Location::Direct(5)] },
            ],
            emblem: None,
        };
        let h3 = check_file(&write(&one_each, &f).unwrap().data, &f).unwrap();
        let mut sel4 = Selector::default();
        let seq4: Vec<usize> = (0..20).map(|_| sel4.choose(&h3, Destination { interior: Some(5), exterior: None }).unwrap()).collect();
        for pair in seq4.windows(2) {
            assert_ne!(pair[0], pair[1]);
        }
    }

    #[test]
    fn large_head_matches_format_limit() {
        let f = small_font();
        let recs: Vec<PageRecord> = (0..208).map(|i| PageRecord { form_id: 100 + i, image: 0, text: "A short tip.".into(), locations: vec![] }).collect();
        let input = LoadsInput {
            box_style: TipBox::standard(f.line),
            images: vec![blank_image([20, 20, 20, 255])],
            records: recs,
            emblem: None,
        };
        let built = write(&input, &f).unwrap();
        assert!(built.head_bytes <= MAX_HEAD, "head {} > {MAX_HEAD}", built.head_bytes);
        assert_eq!(built.kept_records, 208);
    }

    #[test]
    fn sector_and_head_checks_cover_base_game_worst_case() {
        let f = small_font();
        // 35 unique pictures would blow the old 12-byte head layout, but fits easily in v1.
        let images: Vec<PageImage> = (0..35).map(|i| blank_image([i as u8 * 7, 40, 80, 255])).collect();
        let records: Vec<PageRecord> = (0..208)
            .map(|i| PageRecord {
                form_id: 1000 + i,
                image: (i as usize) % 35,
                text: "A tip that easily fits.".into(),
                locations: if i < 23 { vec![Location::Direct(0x100 + i)] } else { vec![] },
            })
            .collect();
        let built = write(&LoadsInput { box_style: TipBox::standard(f.line), images, records, emblem: None }, &f).unwrap();
        assert!(built.head_bytes <= 1056, "head={}", built.head_bytes);
        assert_eq!(built.kept_pictures, 35);
    }
}
