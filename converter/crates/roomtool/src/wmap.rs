//! World map block (`WMAP` v1) writer, validator, and DXT1->4-bit encoder (`format/loads.md`, laws `30.1`–`30.4`).
//! Zero game assets are stored in this module; data comes strictly from the player's install.

use crate::loads;

pub const HEAD_SIZE: usize = 64;
pub const MARKER_SIZE: usize = 16;
pub const PALETTE_BYTES: usize = 16 * 4;
pub const MAX_W: usize = 256;
pub const MAX_H: usize = 128;
pub const MAX_MARKERS: usize = 186;
pub const MAX_NAMES: usize = 2048;
pub const MAX_BYTES: usize = 24 * 1024;
pub const FLAG_VISIBLE: u8 = 1;
pub const FLAG_DISCOVERED: u8 = 2;

#[derive(Debug, Clone, PartialEq)]
pub struct MarkerInput {
    pub id: u32,
    pub x: f32,
    pub y: f32,
    pub name: String,
    pub kind: u8,
    pub flags: u8,
}

#[derive(Debug, Clone)]
pub struct WmapInput {
    pub world_form: u32,
    pub min_x: f32,
    pub min_y: f32,
    pub max_x: f32,
    pub max_y: f32,
    /// `0` for vector-only, or power-of-two `<= 256` with `height` power-of-two `<= 128`.
    pub width: u16,
    pub height: u16,
    /// Linear `0..15` RGBA entries (alpha `<= 0x80`). Empty when `width == 0`.
    pub palette: Vec<[u8; 4]>,
    /// Packed 4-bit indexed pixels (low nibble = left pixel). Empty when `width == 0`.
    pub pixels: Vec<u8>,
    pub markers: Vec<MarkerInput>,
}

fn u16_at(b: &[u8], i: usize) -> u16 {
    u16::from_le_bytes([b[i], b[i + 1]])
}
fn u32_at(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}
fn f32_at(b: &[u8], i: usize) -> f32 {
    f32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]])
}
fn pow2_in(v: usize, hi: usize) -> bool {
    (16..=hi).contains(&v) && v.is_power_of_two()
}
fn align_up(v: usize, align: usize) -> usize {
    (v + align - 1) & !(align - 1)
}
fn ranges_overlap(a: (usize, usize), b: (usize, usize)) -> bool {
    a.0 < a.1 && b.0 < b.1 && a.0 < b.1 && b.0 < a.1
}

/// Computes IEEE CRC-32 with bytes `56..60` treated as zero.
#[must_use]
pub fn wmap_crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for (i, &b) in bytes.iter().enumerate() {
        let v = if (56..60).contains(&i) { 0 } else { b };
        crc ^= u32::from(v);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 };
        }
    }
    !crc
}

/// Serializes a validated `WMAP` v1 block (`<= 24 KiB`).
pub fn write_wmap(input: &WmapInput) -> Result<Vec<u8>, String> {
    if !input.min_x.is_finite() || !input.min_y.is_finite() || !input.max_x.is_finite() || !input.max_y.is_finite() || input.min_x >= input.max_x || input.min_y >= input.max_y {
        return Err("wmap: invalid bounds".into());
    }
    let has_img = input.width != 0 || input.height != 0;
    let w = usize::from(input.width);
    let h = usize::from(input.height);
    if has_img {
        if !pow2_in(w, MAX_W) || !pow2_in(h, MAX_H) {
            return Err("wmap: invalid dimensions".into());
        }
        if input.palette.len() != 16 || input.pixels.len() != w * h / 2 {
            return Err("wmap: palette or pixel buffer length mismatch".into());
        }
        if input.palette.iter().any(|c| c[3] > 0x80) {
            return Err("wmap: palette alpha exceeds 0x80".into());
        }
    } else if !input.palette.is_empty() || !input.pixels.is_empty() {
        return Err("wmap: vector-only block must omit palette and pixels".into());
    }
    if input.markers.len() > MAX_MARKERS {
        return Err("wmap: too many markers".into());
    }

    let mut names = Vec::<u8>::new();
    let mut name_offs = Vec::with_capacity(input.markers.len());
    for mk in &input.markers {
        if !mk.x.is_finite() || !mk.y.is_finite() || mk.x.abs() >= 1e7 || mk.y.abs() >= 1e7 || mk.kind > 15 {
            return Err("wmap: invalid marker entry".into());
        }
        let clean: Vec<u8> = mk.name.bytes().filter(|&b| b != 0).take(63).collect();
        let off = names.len();
        if off + clean.len() + 1 > MAX_NAMES {
            return Err("wmap: marker names exceed 2 KiB".into());
        }
        names.extend_from_slice(&clean);
        names.push(0);
        name_offs.push(off as u16);
    }

    let mut out = vec![0u8; HEAD_SIZE];
    let pal_off = if has_img {
        let at = align_up(out.len(), 16);
        out.resize(at, 0);
        for c in &input.palette {
            out.extend_from_slice(c);
        }
        at
    } else {
        0
    };
    let pix_off = if has_img {
        let at = align_up(out.len(), 16);
        out.resize(at, 0);
        out.extend_from_slice(&input.pixels);
        at
    } else {
        0
    };
    let markers_off = {
        let at = align_up(out.len(), 4);
        out.resize(at, 0);
        for (mk, &noff) in input.markers.iter().zip(&name_offs) {
            out.extend_from_slice(&mk.id.to_le_bytes());
            out.extend_from_slice(&mk.x.to_le_bytes());
            out.extend_from_slice(&mk.y.to_le_bytes());
            out.extend_from_slice(&noff.to_le_bytes());
            out.push(mk.kind);
            out.push(mk.flags);
        }
        at
    };
    let names_off = out.len();
    out.extend_from_slice(&names);
    let total = out.len();
    if total > MAX_BYTES {
        return Err(format!("wmap: block size {total} exceeds {MAX_BYTES}"));
    }

    out[0..4].copy_from_slice(b"WMAP");
    out[4..6].copy_from_slice(&1u16.to_le_bytes());
    out[6..8].copy_from_slice(&0u16.to_le_bytes());
    out[8..12].copy_from_slice(&input.world_form.to_le_bytes());
    out[12..16].copy_from_slice(&input.min_x.to_le_bytes());
    out[16..20].copy_from_slice(&input.min_y.to_le_bytes());
    out[20..24].copy_from_slice(&input.max_x.to_le_bytes());
    out[24..28].copy_from_slice(&input.max_y.to_le_bytes());
    out[28..30].copy_from_slice(&input.width.to_le_bytes());
    out[30..32].copy_from_slice(&input.height.to_le_bytes());
    out[32..34].copy_from_slice(&(input.markers.len() as u16).to_le_bytes());
    out[34..36].copy_from_slice(&(names.len() as u16).to_le_bytes());
    out[36..40].copy_from_slice(&(pal_off as u32).to_le_bytes());
    out[40..44].copy_from_slice(&(pix_off as u32).to_le_bytes());
    out[44..48].copy_from_slice(&(markers_off as u32).to_le_bytes());
    out[48..52].copy_from_slice(&(names_off as u32).to_le_bytes());
    out[52..56].copy_from_slice(&(total as u32).to_le_bytes());
    let crc = wmap_crc32(&out);
    out[56..60].copy_from_slice(&crc.to_le_bytes());
    check_wmap(&out)?;
    Ok(out)
}

/// Validates a `WMAP` v1 block byte-for-byte with the engine rules (`30.1`).
pub fn check_wmap(buf: &[u8]) -> Result<(), String> {
    if buf.len() < HEAD_SIZE || buf.len() > MAX_BYTES || &buf[0..4] != b"WMAP" {
        return Err("wmap: bad magic or size".into());
    }
    if u16_at(buf, 4) != 1 || u16_at(buf, 6) != 0 || u32_at(buf, 60) != 0 {
        return Err("wmap: bad version or flags".into());
    }
    let total = u32_at(buf, 52) as usize;
    if total != buf.len() || wmap_crc32(buf) != u32_at(buf, 56) {
        return Err("wmap: bad length or CRC".into());
    }
    let (min_x, min_y, max_x, max_y) = (f32_at(buf, 12), f32_at(buf, 16), f32_at(buf, 20), f32_at(buf, 24));
    if [min_x, min_y, max_x, max_y].iter().any(|v| !v.is_finite() || v.abs() >= 1e7) || min_x >= max_x || min_y >= max_y {
        return Err("wmap: bad bounds".into());
    }
    let (w, h) = (usize::from(u16_at(buf, 28)), usize::from(u16_at(buf, 30)));
    let has_img = w != 0 || h != 0;
    if has_img && (!pow2_in(w, MAX_W) || !pow2_in(h, MAX_H)) {
        return Err("wmap: bad dimensions".into());
    }
    let (mcount, nbytes) = (usize::from(u16_at(buf, 32)), usize::from(u16_at(buf, 34)));
    if mcount > MAX_MARKERS || nbytes > MAX_NAMES {
        return Err("wmap: table too large".into());
    }
    let (pal_off, pix_off, mk_off, nm_off) = (u32_at(buf, 36) as usize, u32_at(buf, 40) as usize, u32_at(buf, 44) as usize, u32_at(buf, 48) as usize);
    let pal_len = if has_img { PALETTE_BYTES } else { 0 };
    let pix_len = if has_img { w * h / 2 } else { 0 };
    let mk_len = mcount * MARKER_SIZE;
    if has_img && (!pal_off.is_multiple_of(16) || !pix_off.is_multiple_of(16) || pal_off < HEAD_SIZE || pix_off < HEAD_SIZE) {
        return Err("wmap: bad image alignment".into());
    }
    if !mk_off.is_multiple_of(4) || (mk_len > 0 && mk_off < HEAD_SIZE) || (nbytes > 0 && nm_off < HEAD_SIZE) {
        return Err("wmap: bad table alignment".into());
    }
    let segs = [(pal_off, pal_off + pal_len), (pix_off, pix_off + pix_len), (mk_off, mk_off + mk_len), (nm_off, nm_off + nbytes)];
    for i in 0..4 {
        if segs[i].1 > total {
            return Err("wmap: section out of bounds".into());
        }
        for j in (i + 1)..4 {
            if ranges_overlap(segs[i], segs[j]) {
                return Err("wmap: overlapping sections".into());
            }
        }
    }
    if has_img && (0..16).any(|i| buf[pal_off + i * 4 + 3] > 0x80) {
        return Err("wmap: palette alpha > 0x80".into());
    }
    for i in 0..mcount {
        let at = mk_off + i * MARKER_SIZE;
        let (mx, my) = (f32_at(buf, at + 4), f32_at(buf, at + 8));
        let noff = usize::from(u16_at(buf, at + 12));
        if !mx.is_finite() || !my.is_finite() || mx.abs() >= 1e7 || my.abs() >= 1e7 || buf[at + 14] > 15 {
            return Err("wmap: bad marker".into());
        }
        if nbytes == 0 {
            if noff != 0 {
                return Err("wmap: bad marker name offset".into());
            }
        } else if noff >= nbytes || !buf[nm_off + noff..nm_off + nbytes].contains(&0) {
            return Err("wmap: unterminated marker name".into());
        }
    }
    Ok(())
}

/// Appends a validated `WMAP` v1 block at the end of a `LOADS.DAT` buffer, raising its version to `2`.
pub fn attach_wmap(loads_data: &mut Vec<u8>, wmap_data: &[u8]) -> Result<u32, String> {
    check_wmap(wmap_data)?;
    let _ = loads::check_head(loads_data)?;
    let pad = (loads::SECTOR - (loads_data.len() % loads::SECTOR)) % loads::SECTOR;
    loads_data.resize(loads_data.len() + pad, 0);
    let map_sec = (loads_data.len() / loads::SECTOR) as u32;
    let map_bytes = wmap_data.len() as u32;
    loads_data.extend_from_slice(wmap_data);
    let tail_pad = (loads::SECTOR - (loads_data.len() % loads::SECTOR)) % loads::SECTOR;
    loads_data.resize(loads_data.len() + tail_pad, 0);
    let total_secs = (loads_data.len() / loads::SECTOR) as u32;
    loads_data[4..8].copy_from_slice(&2u32.to_le_bytes());
    loads_data[12..16].copy_from_slice(&total_secs.to_le_bytes());
    loads_data[72..76].copy_from_slice(&map_sec.to_le_bytes());
    loads_data[76..80].copy_from_slice(&map_bytes.to_le_bytes());
    let _ = loads::check_head(loads_data)?;
    Ok(map_sec)
}

/// Quantizes an RGBA image to a 16-colour linear palette (`alpha <= 0x80`) and packed 4-bit pixels (low nibble first)
/// using deterministic grayscale-ramp + 4x4 luminance buckets (no external deps, zero game assets).
#[must_use]
pub fn quantize_4bit(rgba: &[[u8; 4]], width: usize, height: usize) -> (Vec<[u8; 4]>, Vec<u8>) {
    assert_eq!(rgba.len(), width * height);
    let mut sum = [[0u64; 3]; 16];
    let mut cnt = [0u64; 16];
    let mut lums = Vec::with_capacity(rgba.len());
    for p in rgba {
        let l = (u32::from(p[0]) * 77 + u32::from(p[1]) * 150 + u32::from(p[2]) * 29) >> 8;
        lums.push(l as u8);
    }
    let mut sorted = lums.clone();
    sorted.sort_unstable();
    let mut bins = [0u8; 16];
    for (i, slot) in bins.iter_mut().enumerate() {
        *slot = sorted.get(i * sorted.len() / 16).copied().unwrap_or(0);
    }
    let bin_of = |l: u8| -> usize {
        let mut b = 0usize;
        for i in 1..16 {
            if l >= bins[i] {
                b = i;
            }
        }
        b
    };
    for (p, &l) in rgba.iter().zip(&lums) {
        let b = bin_of(l);
        sum[b][0] += u64::from(p[0]);
        sum[b][1] += u64::from(p[1]);
        sum[b][2] += u64::from(p[2]);
        cnt[b] += 1;
    }
    let mut pal = Vec::with_capacity(16);
    for i in 0..16 {
        if cnt[i] > 0 {
            pal.push([(sum[i][0] / cnt[i]) as u8, (sum[i][1] / cnt[i]) as u8, (sum[i][2] / cnt[i]) as u8, 0x80]);
        } else {
            let v = (i * 17) as u8;
            pal.push([v, v, v, 0x80]);
        }
    }
    let mut packed = vec![0u8; width * height / 2];
    for (i, &l) in lums.iter().enumerate() {
        let idx = bin_of(l) as u8;
        if i & 1 == 0 {
            packed[i >> 1] = idx;
        } else {
            packed[i >> 1] |= idx << 4;
        }
    }
    (pal, packed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_wmap() -> WmapInput {
        let mut rgba = Vec::with_capacity(MAX_W * MAX_H);
        for y in 0..MAX_H {
            for x in 0..MAX_W {
                rgba.push([(x & 255) as u8, ((y * 2) & 255) as u8, ((x + y) & 255) as u8, 255]);
            }
        }
        let (palette, pixels) = quantize_4bit(&rgba, MAX_W, MAX_H);
        WmapInput {
            world_form: 0x000D_A726,
            min_x: -139_264.0,
            min_y: -32_768.0,
            max_x: -8_192.0,
            max_y: 32_768.0,
            width: MAX_W as u16,
            height: MAX_H as u16,
            palette,
            pixels,
            markers: vec![
                MarkerInput { id: 0x000C_DF51, x: -70_992.0, y: 2_560.0, name: "Point A".into(), kind: 3, flags: FLAG_VISIBLE | FLAG_DISCOVERED },
                MarkerInput { id: 0x0015_31FB, x: -58_630.0, y: -5_567.0, name: "Point B".into(), kind: 5, flags: FLAG_VISIBLE },
            ],
        }
    }

    #[test]
    fn wmap_roundtrip_and_attach_v2() {
        let w = write_wmap(&sample_wmap()).unwrap();
        assert!(w.len() <= MAX_BYTES);
        check_wmap(&w).unwrap();
        let mut loads_buf = loads::kilnlight().data;
        let sec = attach_wmap(&mut loads_buf, &w).unwrap();
        let head = loads::check_head(&loads_buf).unwrap();
        assert_eq!((head.map_sector, head.map_bytes), (sec, w.len() as u32));
        // Corrupt byte fails CRC.
        let mut bad = w.clone();
        bad[HEAD_SIZE + 8] ^= 1;
        assert!(check_wmap(&bad).is_err());
        // Vector-only block valid and compact.
        let vec_only = write_wmap(&WmapInput {
            world_form: 0x000D_A726,
            min_x: -10.0,
            min_y: -10.0,
            max_x: 10.0,
            max_y: 10.0,
            width: 0,
            height: 0,
            palette: vec![],
            pixels: vec![],
            markers: vec![],
        })
        .unwrap();
        assert_eq!(vec_only.len(), HEAD_SIZE);
        check_wmap(&vec_only).unwrap();
    }

    #[test]
    fn wmap_rejects_bad_and_survives_fuzz() {
        let good = write_wmap(&sample_wmap()).unwrap();
        for cut in [0, 4, 63, 64, 128, good.len() - 1] {
            assert!(check_wmap(&good[..cut]).is_err());
        }
        let mut seed = 0x3001_CAFEu64;
        for _ in 0..1000 {
            seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
            let mut m = good.clone();
            let pos = (seed as usize) % m.len();
            m[pos] ^= ((seed >> 33) as u8).max(1);
            let _ = check_wmap(&m);
        }
    }
}
