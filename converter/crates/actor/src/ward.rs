//! Wardrobe container (`WARD` v1) packed inside `MEnn.DAT`: bare underwear (`id = 0`) and each reachable body armour,
//! each stored as a complete `ACTR` v3 file aligned to 2,048-byte disc sectors so the console reads only the active one.

pub const SECTOR: usize = 2048;
pub const HEADER: usize = 16;
pub const ENTRY: usize = 12;
/// Most entries whose table fits inside the first 2,048-byte sector.
pub const MAX_ENTRIES: usize = (SECTOR - HEADER) / ENTRY;
pub const MAGIC: &[u8; 4] = b"WARD";
pub const VERSION: u32 = 1;

/// The entry of a body with the arms behind it that the player sees before the own eyes: `actor_hands` in runtime/core/skin.h finds them by the
/// last 16 bytes. Without them the body is the entry, as before.
#[must_use]
pub fn with_hands(body: &[u8], hands: &[u8]) -> Vec<u8> {
    let mut out = body.to_vec();
    out.resize(out.len().next_multiple_of(16), 0);
    let at = out.len();
    out.extend_from_slice(hands);
    out.resize(out.len().next_multiple_of(16), 0);
    let bytes = out.len() - at;
    out.extend_from_slice(b"HAND");
    [1, at as u32, bytes as u32].iter().for_each(|v| out.extend(v.to_le_bytes()));
    out
}

/// The body of an entry, and the arms if there are any.
#[must_use]
pub fn hands(entry: &[u8]) -> (&[u8], Option<&[u8]>) {
    let note = entry.len().checked_sub(16).filter(|n| n % 16 == 0 && entry[*n..].starts_with(b"HAND"));
    let word = |at: usize| u32::from_le_bytes(entry[at..at + 4].try_into().unwrap()) as usize;
    match note.map(|n| (n, word(n + 4), word(n + 8), word(n + 12))) {
        Some((n, 1, at, bytes)) if at >= 96 && at % 16 == 0 && at.checked_add(bytes) == Some(n) => (&entry[..at], Some(&entry[at..n])),
        _ => (entry, None),
    }
}

/// One entry in a `WARD` v1 table: `(armor_form_id, sector_offset, byte_len)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WardEntry {
    pub id: u32,
    pub sector: u32,
    pub bytes: u32,
}

/// Packs `(armor_form_id, actr_bytes)` entries into a `WARD` v1 container.
/// Must be non-empty, fit in one sector header, include `id == 0` (bare), have unique IDs, and contain valid `ACTR` headers.
pub fn pack(entries: &[(u32, &[u8])]) -> Result<Vec<u8>, String> {
    if entries.is_empty() {
        return Err("ward: empty".into());
    }
    if entries.len() > MAX_ENTRIES {
        return Err(format!("ward: {} entries, at most {MAX_ENTRIES}", entries.len()));
    }
    if !entries.iter().any(|(id, _)| *id == 0) {
        return Err("ward: missing bare entry (id 0)".into());
    }
    let mut seen = std::collections::BTreeSet::new();
    for (id, data) in entries {
        if !seen.insert(*id) {
            return Err(format!("ward: duplicate entry {id:08X}"));
        }
        if data.len() < 96 || &data[..4] != b"ACTR" {
            return Err(format!("ward: entry {id:08X} is not an ACTR file"));
        }
    }
    let mut out = vec![0u8; SECTOR];
    out[..4].copy_from_slice(MAGIC);
    out[4..8].copy_from_slice(&VERSION.to_le_bytes());
    out[8..12].copy_from_slice(&(entries.len() as u32).to_le_bytes());
    let mut next_sector: u32 = 1;
    for (i, (id, data)) in entries.iter().enumerate() {
        let off = HEADER + i * ENTRY;
        out[off..off + 4].copy_from_slice(&id.to_le_bytes());
        out[off + 4..off + 8].copy_from_slice(&next_sector.to_le_bytes());
        out[off + 8..off + 12].copy_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(data);
        let padded = out.len().next_multiple_of(SECTOR);
        out.resize(padded, 0);
        next_sector = (padded / SECTOR) as u32;
    }
    Ok(out)
}

/// True when `bytes` starts with a `WARD` magic.
#[must_use]
pub fn is_ward(bytes: &[u8]) -> bool {
    bytes.len() >= HEADER && &bytes[..4] == MAGIC
}

/// Parses and validates a `WARD` v1 directory sector against total file size.
pub fn read_table(bytes: &[u8]) -> Result<Vec<WardEntry>, String> {
    if !is_ward(bytes) {
        return Err("ward: bad magic".into());
    }
    let version = u32::from_le_bytes(bytes[4..8].try_into().unwrap());
    let count = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
    let reserved = u32::from_le_bytes(bytes[12..16].try_into().unwrap());
    if version != VERSION || reserved != 0 {
        return Err(format!("ward: unsupported version {version} or reserved {reserved}"));
    }
    if count == 0 || count > MAX_ENTRIES || bytes.len() < SECTOR {
        return Err("ward: bad entry count or truncated header".into());
    }
    let total_sectors = bytes.len().div_ceil(SECTOR) as u64;
    let mut entries = Vec::with_capacity(count);
    let mut seen = std::collections::BTreeSet::new();
    let mut ranges: Vec<(u64, u64)> = Vec::with_capacity(count);
    for i in 0..count {
        let off = HEADER + i * ENTRY;
        let id = u32::from_le_bytes(bytes[off..off + 4].try_into().unwrap());
        let sector = u32::from_le_bytes(bytes[off + 4..off + 8].try_into().unwrap());
        let len = u32::from_le_bytes(bytes[off + 8..off + 12].try_into().unwrap());
        if !seen.insert(id) {
            return Err(format!("ward: duplicate id {id:08X}"));
        }
        let sectors = u64::from(len).div_ceil(SECTOR as u64);
        let start = u64::from(sector);
        let end = start + sectors;
        if len < 96 || start == 0 || end > total_sectors {
            return Err(format!("ward: entry {id:08X} out of bounds"));
        }
        let byte_start = start as usize * SECTOR;
        let byte_end = byte_start + len as usize;
        if byte_end > bytes.len() || &bytes[byte_start..byte_start + 4] != b"ACTR" {
            return Err(format!("ward: entry {id:08X} is not a valid ACTR slice"));
        }
        ranges.push((start, end));
        entries.push(WardEntry { id, sector, bytes: len });
    }
    ranges.sort_unstable();
    if ranges.windows(2).any(|w| w[0].1 > w[1].0) {
        return Err("ward: overlapping entries".into());
    }
    if !seen.contains(&0) {
        return Err("ward: missing bare entry (id 0)".into());
    }
    Ok(entries)
}

/// Selects the `ACTR` slice for `armor_id` (falling back to bare `id == 0`). Plain `ACTR` files pass through unchanged.
pub fn pick(bytes: &[u8], armor_id: u32) -> Result<&[u8], String> {
    if !is_ward(bytes) {
        return if bytes.len() >= 96 && &bytes[..4] == b"ACTR" { Ok(bytes) } else { Err("ward: not WARD or ACTR".into()) };
    }
    let table = read_table(bytes)?;
    let entry = table.iter().find(|e| e.id == armor_id && armor_id != 0).or_else(|| table.iter().find(|e| e.id == 0)).ok_or("ward: missing bare entry")?;
    let start = entry.sector as usize * SECTOR;
    Ok(&bytes[start..start + entry.bytes as usize])
}

/// Returns the largest single `ACTR` entry in a `WARD` container (or the whole slice for a plain `ACTR` file).
pub fn largest_entry(bytes: &[u8]) -> Result<&[u8], String> {
    if !is_ward(bytes) {
        return pick(bytes, 0);
    }
    let table = read_table(bytes)?;
    let entry = table.iter().max_by_key(|e| e.bytes).ok_or("ward: empty")?;
    let start = entry.sector as usize * SECTOR;
    Ok(&bytes[start..start + entry.bytes as usize])
}

pub const HATS_MAGIC: &[u8; 4] = b"HATS";
pub const HATS_VERSION: u32 = 1;
pub const HATS_HEADER: usize = 16;
pub const HATS_ENTRY: usize = 16;
pub const MAX_HATS: usize = (SECTOR - HATS_HEADER - HATS_HEADER) / HATS_ENTRY;
pub const HAT_HIDES_HAIR: u8 = 1;
pub const HAT_ALSO_FACE: u8 = 2;

/// One headgear entry appended behind `WARD` v1 inside `MEnn.DAT`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HatEntry {
    pub id: u32,
    pub group: u8,
    pub flags: u8,
    pub sector: u32,
    pub bytes: u32,
}

/// Appends sector-aligned `MODL` v2 headgear entries and a `HATS` v1 directory+trailer sector after `WARD` v1.
pub fn append_hats(mut ward_bytes: Vec<u8>, hats: &[(u32, u8, u8, &[u8])]) -> Result<Vec<u8>, String> {
    if hats.is_empty() {
        return Ok(ward_bytes);
    }
    if hats.len() > MAX_HATS {
        return Err(format!("hats: {} entries, at most {MAX_HATS}", hats.len()));
    }
    let aligned_base = ward_bytes.len().next_multiple_of(SECTOR);
    ward_bytes.resize(aligned_base, 0);
    let mut next_sector = (aligned_base / SECTOR) as u32;
    let mut seen = std::collections::BTreeSet::new();
    let mut entries = Vec::with_capacity(hats.len());
    for &(id, group, flags, data) in hats {
        if id == 0 || !seen.insert(id) {
            return Err(format!("hats: duplicate or zero id {id:08X}"));
        }
        if group > 1 || (flags & !3) != 0 {
            return Err(format!("hats: bad group/flags for {id:08X}"));
        }
        if data.len() < 64 || &data[..4] != b"MODL" {
            return Err(format!("hats: entry {id:08X} is not a MODL file"));
        }
        entries.push(HatEntry { id, group, flags, sector: next_sector, bytes: data.len() as u32 });
        ward_bytes.extend_from_slice(data);
        let padded = ward_bytes.len().next_multiple_of(SECTOR);
        ward_bytes.resize(padded, 0);
        next_sector = (padded / SECTOR) as u32;
    }
    let dir_sector = next_sector;
    let mut dir = vec![0u8; SECTOR];
    dir[..4].copy_from_slice(HATS_MAGIC);
    dir[4..8].copy_from_slice(&HATS_VERSION.to_le_bytes());
    dir[8..12].copy_from_slice(&(entries.len() as u32).to_le_bytes());
    for (i, e) in entries.iter().enumerate() {
        let off = HATS_HEADER + i * HATS_ENTRY;
        dir[off..off + 4].copy_from_slice(&e.id.to_le_bytes());
        dir[off + 4..off + 8].copy_from_slice(&e.sector.to_le_bytes());
        dir[off + 8..off + 12].copy_from_slice(&e.bytes.to_le_bytes());
        dir[off + 12] = e.group;
        dir[off + 13] = e.flags;
    }
    let tail = SECTOR - HATS_HEADER;
    dir[tail..tail + 4].copy_from_slice(HATS_MAGIC);
    dir[tail + 4..tail + 8].copy_from_slice(&HATS_VERSION.to_le_bytes());
    dir[tail + 8..tail + 12].copy_from_slice(&dir_sector.to_le_bytes());
    dir[tail + 12..tail + 16].copy_from_slice(&(entries.len() as u32).to_le_bytes());
    ward_bytes.extend_from_slice(&dir);
    Ok(ward_bytes)
}

/// Reads and validates an optional `HATS` v1 trailer sector at the end of `MEnn.DAT`.
pub fn read_hats(bytes: &[u8]) -> Result<Vec<HatEntry>, String> {
    if bytes.len() < SECTOR || bytes.len() % SECTOR != 0 {
        return Ok(Vec::new());
    }
    let tail = &bytes[bytes.len() - HATS_HEADER..];
    if &tail[..4] != HATS_MAGIC {
        return Ok(Vec::new());
    }
    let word = |slice: &[u8], at: usize| u32::from_le_bytes(slice[at..at + 4].try_into().unwrap());
    let total_sectors = (bytes.len() / SECTOR) as u32;
    let version = word(tail, 4);
    let dir_sector = word(tail, 8);
    let count = word(tail, 12) as usize;
    if version != HATS_VERSION || dir_sector + 1 != total_sectors || count == 0 || count > MAX_HATS {
        return Err("hats: bad trailer".into());
    }
    let dir = &bytes[dir_sector as usize * SECTOR..];
    if &dir[..4] != HATS_MAGIC || word(dir, 4) != HATS_VERSION || word(dir, 8) as usize != count || word(dir, 12) != 0 {
        return Err("hats: bad directory header".into());
    }
    let mut entries = Vec::with_capacity(count);
    let mut seen = std::collections::BTreeSet::new();
    let mut ranges = Vec::with_capacity(count);
    for i in 0..count {
        let off = HATS_HEADER + i * HATS_ENTRY;
        let id = word(dir, off);
        let sector = word(dir, off + 4);
        let len = word(dir, off + 8);
        let group = dir[off + 12];
        let flags = dir[off + 13];
        let zero = u16::from_le_bytes([dir[off + 14], dir[off + 15]]);
        if id == 0 || !seen.insert(id) || group > 1 || (flags & !3) != 0 || zero != 0 {
            return Err(format!("hats: bad entry {id:08X}"));
        }
        let sectors = u64::from(len).div_ceil(SECTOR as u64);
        let start = u64::from(sector);
        if len < 64 || start == 0 || start + sectors > u64::from(dir_sector) {
            return Err(format!("hats: entry {id:08X} out of bounds"));
        }
        let bstart = start as usize * SECTOR;
        if &bytes[bstart..bstart + 4] != b"MODL" {
            return Err(format!("hats: entry {id:08X} is not a MODL slice"));
        }
        ranges.push((start, start + sectors));
        entries.push(HatEntry { id, group, flags, sector, bytes: len });
    }
    ranges.sort_unstable();
    if ranges.windows(2).any(|w| w[0].1 > w[1].0) {
        return Err("hats: overlapping entries".into());
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_actr(tag: u8, len: usize) -> Vec<u8> {
        let mut v = vec![tag; len];
        v[..4].copy_from_slice(b"ACTR");
        v
    }

    #[test]
    fn hats_pack_read_and_preserve_ward_v1() {
        let bare = fake_actr(0, 128);
        let ward = pack(&[(0, &bare)]).unwrap();
        let mut hat = vec![1u8; 320];
        hat[..4].copy_from_slice(b"MODL");
        let mut glasses = vec![2u8; 256];
        glasses[..4].copy_from_slice(b"MODL");
        let combined = append_hats(
            ward.clone(),
            &[(0x000E_2DD0, 0, HAT_HIDES_HAIR, &hat), (0x0001_C296, 1, 0, &glasses)],
        )
        .unwrap();
        assert_eq!(combined.len() % SECTOR, 0);
        // WARD v1 stays completely readable and untouched.
        assert_eq!(read_table(&combined).unwrap().len(), 1);
        assert_eq!(pick(&combined, 0).unwrap(), bare.as_slice());
        assert_eq!(largest_entry(&combined).unwrap(), bare.as_slice());
        // HATS v1 round-trips cleanly.
        let hats = read_hats(&combined).unwrap();
        assert_eq!(hats.len(), 2);
        assert_eq!((hats[0].id, hats[0].group, hats[0].flags, hats[0].bytes), (0x000E_2DD0, 0, HAT_HIDES_HAIR, 320));
        assert_eq!((hats[1].id, hats[1].group, hats[1].flags, hats[1].bytes), (0x0001_C296, 1, 0, 256));
        let s0 = hats[0].sector as usize * SECTOR;
        let s1 = hats[1].sector as usize * SECTOR;
        assert_eq!(&combined[s0..s0 + 320], &hat[..]);
        assert_eq!(&combined[s1..s1 + 256], &glasses[..]);
        // Plain WARD without trailer yields empty list.
        assert!(read_hats(&ward).unwrap().is_empty());
        // Corrupt trailer rejected.
        let mut bad = combined.clone();
        let tail = bad.len() - 16;
        bad[tail + 4] = 2;
        assert!(read_hats(&bad).is_err());
        // Corrupt entry overlap rejected.
        let mut overlap = combined;
        let dir = overlap.len() - SECTOR;
        overlap[dir + HATS_HEADER + HATS_ENTRY + 4..dir + HATS_HEADER + HATS_ENTRY + 8].copy_from_slice(&hats[0].sector.to_le_bytes());
        assert!(read_hats(&overlap).is_err());
    }

    #[test]
    fn ward_packs_selects_falls_back_and_passes_plain_actr() {
        let bare = fake_actr(0, 128);
        let suit = fake_actr(1, 2100);
        let coat = fake_actr(2, 512);
        let packed = pack(&[(0, &bare), (0x0010_4184, &suit), (0x0002_0423, &coat)]).unwrap();
        assert_eq!(packed.len() % SECTOR, 0);
        assert!(is_ward(&packed));
        assert_eq!(read_table(&packed).unwrap().len(), 3);
        assert_eq!(pick(&packed, 0).unwrap(), bare.as_slice());
        assert_eq!(pick(&packed, 0x0010_4184).unwrap(), suit.as_slice());
        assert_eq!(pick(&packed, 0x0002_0423).unwrap(), coat.as_slice());
        assert_eq!(pick(&packed, 0xDEAD_BEEF).unwrap(), bare.as_slice());
        assert_eq!(largest_entry(&packed).unwrap(), suit.as_slice());
        // Plain ACTR stays compatible (e.g., Kilnlight).
        assert!(!is_ward(&bare));
        assert_eq!(pick(&bare, 0x0010_4184).unwrap(), bare.as_slice());
        assert_eq!(largest_entry(&bare).unwrap(), bare.as_slice());
    }

    #[test]
    fn hands_lie_behind_the_body_and_a_body_alone_has_none() {
        let (body, arms) = (fake_actr(3, 100), fake_actr(4, 128));
        let both = with_hands(&body, &arms);
        assert_eq!(hands(&both), (&both[..112], Some(arms.as_slice())));
        assert_eq!(&both[..100], body.as_slice());
        assert_eq!(hands(&body), (body.as_slice(), None));
        let packed = pack(&[(0, &both)]).unwrap();
        assert_eq!(hands(pick(&packed, 0).unwrap()).1, Some(arms.as_slice()));
        // A note that says something else than what is there is none.
        for (at, v) in [(4, 2), (8, 96), (12, 64)] {
            let mut bad = both.clone();
            let n = bad.len() - 16 + at;
            bad[n] = v;
            assert_eq!(hands(&bad).1, None, "{at}");
        }
    }

    #[test]
    fn ward_rejects_bad_containers() {
        let bare = fake_actr(0, 128);
        let suit = fake_actr(1, 128);
        assert!(pack(&[]).is_err());
        assert!(pack(&[(0x0010_4184, &suit)]).is_err());
        assert!(pack(&[(0, &bare), (0, &suit)]).is_err());
        assert!(pack(&[(0, b"NOPE")]).is_err());
        let too_many: Vec<(u32, &[u8])> = (0..=MAX_ENTRIES as u32).map(|i| (i, bare.as_slice())).collect();
        assert!(pack(&too_many).is_err());

        let good = pack(&[(0, &bare), (7, &suit)]).unwrap();
        let mut bad_ver = good.clone();
        bad_ver[4] = 2;
        assert!(read_table(&bad_ver).is_err());
        let mut bad_res = good.clone();
        bad_res[12..16].copy_from_slice(&1u32.to_le_bytes());
        assert!(read_table(&bad_res).is_err());
        let mut bad_cnt = good.clone();
        bad_cnt[8..12].copy_from_slice(&200u32.to_le_bytes());
        assert!(read_table(&bad_cnt).is_err());
        let mut overlap = good.clone();
        overlap[HEADER + ENTRY + 4..HEADER + ENTRY + 8].copy_from_slice(&1u32.to_le_bytes());
        assert!(read_table(&overlap).is_err());
        let mut trunc = good.clone();
        trunc.truncate(SECTOR + 10);
        assert!(read_table(&trunc).is_err());
        let mut bad_magic = good.clone();
        bad_magic[HEADER + ENTRY..HEADER + ENTRY + 4].copy_from_slice(&7u32.to_le_bytes());
        bad_magic[SECTOR * 2] = b'X';
        assert!(read_table(&bad_magic).is_err());
        let mut no_zero = good.clone();
        no_zero[HEADER..HEADER + 4].copy_from_slice(&99u32.to_le_bytes());
        assert!(read_table(&no_zero).is_err());
    }
}
