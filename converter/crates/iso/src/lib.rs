//! A minimal ISO 9660 level 1 writer for PlayStation 2 homebrew discs: one
//! root directory, no subdirectories, no UDF.

const SECTOR: usize = 2048;
const DESCRIPTOR: usize = 16;
/// On a DVD the console reads the path table from sector 257, whatever the volume descriptor says
/// (`CD_newmedia` in ps2sdk's cdvdman.c). PCSX2 takes images under about 930 MB for CDs, where the
/// descriptor counts, so there a disc with the table elsewhere starts all the same.
const PATH_L: usize = 257;
const PATH_M: usize = 258;
const ROOT: usize = 259;
/// The image length is a multiple of this many sectors ...
const PAD: usize = 16;
/// ... and at least this many (1 MiB).
const MIN: usize = 512;

const DIRECTORY: u8 = 2;
const MULTI_EXTENT: u8 = 0x80;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct File {
    pub name: String,
    pub data: Vec<u8>,
}

/// Metadata for one file in a root directory, for streaming reads via `Read + Seek`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscEntry {
    pub name: String,
    pub extent_sector: u32,
    pub size: u32,
}

/// Volume metadata and root entries read from an ISO 9660 image without loading file payloads or sparse holes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DiscInfo {
    pub volume: String,
    pub total_sectors: u32,
    pub root_sector: u32,
    pub root_size: u32,
    /// True when the first file extent lies past the root directory (outer-edge layout).
    pub outer: bool,
    pub entries: Vec<DiscEntry>,
}

/// Builds a disc image. File data lies on the disc in the order of `files`.
pub fn image(volume: &str, files: &[File]) -> Result<Vec<u8>, String> {
    let (plan, files) = plan_image(volume, files.to_vec(), None, false)?;
    materialize_plan(&plan, &files)
}

fn materialize_plan(plan: &DiscPlan, files: &[File]) -> Result<Vec<u8>, String> {
    let mut out = vec![0u8; usize::try_from(plan.total_bytes).map_err(|_| "image too large".to_string())?];
    out[..plan.head.len()].copy_from_slice(&plan.head);
    for (file, &off) in files.iter().zip(&plan.extents) {
        let start = off as usize;
        out[start..start + file.data.len()].copy_from_slice(&file.data);
    }
    Ok(out)
}

/// Outer-edge DVD trial size (`4,000 MiB`: under FAT32's 4 GiB limit and well above PCSX2's ~930 MiB DVD threshold).
pub const OUTER_DVD_BYTES: u64 = 4_000 * 1024 * 1024;

/// Plan for writing an ISO 9660 PS2 disc (inner-edge compact or outer-edge sparse-friendly).
#[derive(Debug, Clone)]
pub struct DiscPlan {
    /// Sectors `0..=ROOT` (PVD, terminator, path tables, 1-sector root directory).
    pub head: Vec<u8>,
    pub data_start: u64,
    pub total_bytes: u64,
    /// Byte offset for each file returned alongside this plan.
    pub extents: Vec<u64>,
}

enum RootLimit<'a> {
    Unlimited,
    OneSector,
    Ps2TwoSector { boot: &'a str },
}

fn directory_end_offset(files: &[File], order: &[usize], target_name: &str) -> Option<usize> {
    let mut len = 68usize; // "." (34) + ".." (34)
    for &i in order {
        let name = disc_name(&files[i].name) + ";1";
        let rec_len = (33 + name.len()).next_multiple_of(2);
        if len % SECTOR + rec_len > SECTOR {
            len = len.next_multiple_of(SECTOR);
        }
        len += rec_len;
        if files[i].name == target_name {
            return Some(len);
        }
    }
    None
}

/// Plans an ISO 9660 disc with files placed contiguously at the end of `total_bytes` (`Some`),
/// or right after the root directory (`None`). Optionally enforces the PS2 1-sector root limit.
pub fn plan_image(volume: &str, files: Vec<File>, total_bytes: Option<u64>, one_sector_root: bool) -> Result<(DiscPlan, Vec<File>), String> {
    let limit = if one_sector_root { RootLimit::OneSector } else { RootLimit::Unlimited };
    plan_image_inner(volume, files, total_bytes, limit)
}

fn plan_image_inner(volume: &str, files: Vec<File>, total_bytes: Option<u64>, root_limit: RootLimit<'_>) -> Result<(DiscPlan, Vec<File>), String> {
    if volume.is_empty() || volume.len() > 32 || !volume.bytes().all(d_character) {
        return Err(format!("bad volume name {volume:?}: 1 to 32 of A-Z, 0-9 and _"));
    }
    for file in &files {
        check_name(&file.name)?;
        if u32::try_from(file.data.len()).is_err() {
            return Err(format!("{} is 4 GiB or larger", file.name));
        }
    }
    // Sorting without ";1" matters: ';' lies between the digits and the letters.
    let mut order: Vec<usize> = (0..files.len()).collect();
    order.sort_by_key(|&i| disc_name(&files[i].name));
    if let Some(pair) = order.windows(2).find(|p| files[p[0]].name == files[p[1]].name) {
        return Err(format!("duplicate file name {:?}", files[pair[0]].name));
    }
    // The length of the directory does not depend on the extents in it.
    let root_size = directory(0, &files, &order, &vec![0; files.len()]).len();
    match root_limit {
        RootLimit::Unlimited => {}
        RootLimit::OneSector => {
            if root_size > SECTOR {
                return Err(format!("{} files are too many: the console would not find the last ones", files.len()));
            }
        }
        RootLimit::Ps2TwoSector { boot } => {
            if root_size > 2 * SECTOR {
                return Err(format!("{} files are too many: the root directory exceeds 2 sectors", files.len()));
            }
            if directory_end_offset(&files, &order, "SYSTEM.CNF").is_none_or(|end| end > SECTOR) {
                return Err(format!("{} files are too many: SYSTEM.CNF does not fit in the first root sector", files.len()));
            }
            if directory_end_offset(&files, &order, boot).is_none_or(|end| end > SECTOR) {
                return Err(format!("{} files are too many: {boot} does not fit in the first root sector", files.len()));
            }
        }
    }
    let root_sectors = (root_size / SECTOR) as u64;
    let payload_sectors: u64 = files.iter().map(|f| (f.data.len() as u64).div_ceil(SECTOR as u64).max(1)).sum();
    let min_data_start = ROOT as u64 + root_sectors;
    let min_sectors = (min_data_start + payload_sectors).next_multiple_of(PAD as u64).max(MIN as u64);
    let (target_sectors, data_start_sector) = match total_bytes {
        Some(bytes) => {
            let target = (bytes / SECTOR as u64).max(min_sectors).next_multiple_of(PAD as u64);
            (target, target - payload_sectors)
        }
        None => (min_sectors, min_data_start),
    };
    let target_u32 = u32::try_from(target_sectors).map_err(|_| "image too large".to_string())?;
    let mut next = data_start_sector;
    let mut extents_sec = Vec::with_capacity(files.len());
    let mut extents = Vec::with_capacity(files.len());
    for file in &files {
        extents_sec.push(u32::try_from(next).map_err(|_| "image too large".to_string())?);
        extents.push(next * SECTOR as u64);
        // An empty file also gets a sector, so that its extent is always on the disc.
        next += (file.data.len() as u64).div_ceil(SECTOR as u64).max(1);
    }
    let mut head = vec![0u8; (ROOT + root_size / SECTOR) * SECTOR];
    put(&mut head, DESCRIPTOR, &descriptor(volume, target_u32, root_size as u32));
    put(&mut head, DESCRIPTOR + 1, b"\xffCD001\x01");
    put(&mut head, PATH_L, &path_table((ROOT as u32).to_le_bytes(), 1u16.to_le_bytes()));
    put(&mut head, PATH_M, &path_table((ROOT as u32).to_be_bytes(), 1u16.to_be_bytes()));
    put(&mut head, ROOT, &directory(root_size as u32, &files, &order, &extents_sec));
    Ok((DiscPlan { head, data_start: data_start_sector * SECTOR as u64, total_bytes: target_sectors * SECTOR as u64, extents }, files))
}

/// Plans a PS2 ISO 9660 disc that boots `elf` under `boot` (up to 2 root sectors if `SYSTEM.CNF` and `boot` stay in sector 0).
/// The only difference between inner and outer layouts is the first sector of the file data:
/// `Some(target)` places payloads contiguously at the end of `target` (sparse-friendly outer edge);
/// `None` places payloads right after the root directory (compact inner edge).
pub fn plan_ps2_disc(volume: &str, boot: &str, elf: Vec<u8>, rest: Vec<File>, total_bytes: Option<u64>) -> Result<(DiscPlan, Vec<File>), String> {
    if !elf.starts_with(b"\x7fELF") {
        return Err(format!("{boot} is not an ELF file"));
    }
    // Without an extension the name on the disc is "NAME.;1", which "\NAME;1" does not match.
    if !boot.contains('.') {
        return Err(format!("boot file name {boot:?} needs an extension"));
    }
    let config = format!("BOOT2 = cdrom0:\\{boot};1\r\nVER = 1.00\r\nVMODE = NTSC\r\n");
    let mut files = vec![
        File { name: "SYSTEM.CNF".into(), data: config.into_bytes() },
        File { name: boot.into(), data: elf },
    ];
    files.extend(rest);
    plan_image_inner(volume, files, total_bytes, RootLimit::Ps2TwoSector { boot })
}

/// Builds a compact inner-edge disc that boots `elf` under the name `boot`, such as "KILN_000.01". About 43 files fit.
pub fn ps2_disc(volume: &str, boot: &str, elf: Vec<u8>, rest: Vec<File>) -> Result<Vec<u8>, String> {
    let (plan, files) = plan_ps2_disc(volume, boot, elf, rest, None)?;
    materialize_plan(&plan, &files)
}

/// Reads volume metadata and root directory entries via `Read + Seek`, without loading payloads or holes.
pub fn inspect<R: std::io::Read + std::io::Seek>(reader: &mut R) -> Result<DiscInfo, String> {
    use std::io::SeekFrom;
    let file_len = reader.seek(SeekFrom::End(0)).map_err(|e| e.to_string())?;
    let mut pvd = [0u8; SECTOR];
    let read_at = |r: &mut R, sector: u32, buf: &mut [u8]| -> Result<(), String> {
        let start = u64::from(sector) * SECTOR as u64;
        if start.checked_add(buf.len() as u64).is_none_or(|end| end > file_len) {
            return Err(format!("sector {sector} with {} bytes is outside the image", buf.len()));
        }
        r.seek(SeekFrom::Start(start)).map_err(|e| e.to_string())?;
        r.read_exact(buf).map_err(|e| e.to_string())
    };
    read_at(reader, DESCRIPTOR as u32, &mut pvd)?;
    if !pvd.starts_with(b"\x01CD001\x01") {
        return Err("no ISO 9660 primary volume descriptor".into());
    }
    if pvd[128..132] != both16(SECTOR as u16) {
        return Err("the block size is not 2048".into());
    }
    let volume = String::from_utf8_lossy(&pvd[40..72]).trim_end_matches(' ').to_string();
    let total_sectors = get_both32(&pvd[80..88])?;
    let root_sector = get_both32(&pvd[158..166])?;
    let root_size = get_both32(&pvd[166..174])?;
    let mut root = vec![0u8; root_size as usize];
    read_at(reader, root_sector, &mut root)?;

    let mut entries = Vec::new();
    let mut total = 0u64;
    for sector in root.chunks(SECTOR) {
        let mut rest = sector;
        // A zero length means that the remaining records are in the next sector.
        while let Some(&length) = rest.first().filter(|&&length| length != 0) {
            let length = length as usize;
            if length < 34 || length > rest.len() || 33 + rest[32] as usize > length {
                return Err("damaged directory record".into());
            }
            let (record, tail) = rest.split_at(length);
            rest = tail;
            if record[25] & DIRECTORY != 0 {
                continue;
            }
            if record[25] & MULTI_EXTENT != 0 {
                return Err("files with several extents are not supported".into());
            }
            let extent_sector = get_both32(&record[2..10])?;
            let size = get_both32(&record[10..18])?;
            let start = u64::from(extent_sector) * SECTOR as u64;
            if start.checked_add(u64::from(size)).is_none_or(|end| end > file_len) {
                return Err(format!("sector {extent_sector} with {size} bytes is outside the image"));
            }
            // Overlapping files in a damaged image could otherwise use up all memory.
            total += u64::from(size);
            if total > file_len {
                return Err("the files are larger than the image".into());
            }
            let raw_name = &record[33..33 + record[32] as usize];
            if !raw_name.iter().all(u8::is_ascii_graphic) {
                return Err("damaged file name".into());
            }
            let name = String::from_utf8_lossy(raw_name);
            let name = name.split(';').next().unwrap_or_default();
            let name = name.strip_suffix('.').unwrap_or(name).to_string();
            entries.push(DiscEntry { name, extent_sector, size });
        }
    }
    entries.sort_by_key(|e| e.extent_sector);
    let root_sectors = root_size.div_ceil(SECTOR as u32);
    let outer = entries.first().is_some_and(|e| e.extent_sector > root_sector + root_sectors);
    Ok(DiscInfo { volume, total_sectors, root_sector, root_size, outer, entries })
}

/// Reads one file entry's payload bytes by seeking directly to its extent.
pub fn read_entry<R: std::io::Read + std::io::Seek>(reader: &mut R, entry: &DiscEntry) -> Result<Vec<u8>, String> {
    use std::io::SeekFrom;
    reader.seek(SeekFrom::Start(u64::from(entry.extent_sector) * SECTOR as u64)).map_err(|e| e.to_string())?;
    let mut data = vec![0u8; entry.size as usize];
    reader.read_exact(&mut data).map_err(|e| e.to_string())?;
    Ok(data)
}

/// Reads metadata and all file payloads one by one via `Read + Seek`, never reading sparse holes.
pub fn read_streaming<R: std::io::Read + std::io::Seek>(reader: &mut R) -> Result<(DiscInfo, Vec<File>), String> {
    let info = inspect(reader)?;
    let mut files = Vec::with_capacity(info.entries.len());
    for entry in &info.entries {
        files.push(File { name: entry.name.clone(), data: read_entry(reader, entry)? });
    }
    Ok((info, files))
}

/// Reads the files of the root directory, in the order of their data on the
/// disc, which is the order given to [`image`]. Subdirectories are skipped.
pub fn read(image: &[u8]) -> Result<Vec<File>, String> {
    let mut cursor = std::io::Cursor::new(image);
    Ok(read_streaming(&mut cursor)?.1)
}

fn d_character(c: u8) -> bool {
    c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_'
}

fn check_name(name: &str) -> Result<(), String> {
    let (base, extension) = match name.split_once('.') {
        Some((base, extension)) => (base, Some(extension)),
        None => (name, None),
    };
    if !base.bytes().chain(extension.unwrap_or("").bytes()).all(d_character) {
        return Err(format!("bad file name {name:?}: only A-Z, 0-9, _ and one dot"));
    }
    if !(1..=8).contains(&base.len()) || extension.is_some_and(|e| !(1..=3).contains(&e.len())) {
        return Err(format!("bad file name {name:?}: at most 8 characters, a dot and 3 characters"));
    }
    Ok(())
}

/// The dot is on the disc even if there is no extension.
fn disc_name(name: &str) -> String {
    if name.contains('.') { name.into() } else { format!("{name}.") }
}

fn descriptor(volume: &str, sectors: u32, root_size: u32) -> Vec<u8> {
    let mut d = vec![0; SECTOR];
    put_at(&mut d, 0, b"\x01CD001\x01");
    d[8..72].fill(b' ');
    put_at(&mut d, 8, b"PLAYSTATION");
    put_at(&mut d, 40, volume.as_bytes());
    put_at(&mut d, 80, &both32(sectors));
    put_at(&mut d, 120, &both16(1)); // volumes in the set
    put_at(&mut d, 124, &both16(1)); // number of this volume
    put_at(&mut d, 128, &both16(SECTOR as u16));
    put_at(&mut d, 132, &both32(path_table([0; 4], [0; 2]).len() as u32));
    put_at(&mut d, 140, &(PATH_L as u32).to_le_bytes());
    put_at(&mut d, 148, &(PATH_M as u32).to_be_bytes());
    put_at(&mut d, 156, &record(&[0], ROOT as u32, root_size, DIRECTORY));
    d[190..813].fill(b' '); // set, publisher, preparer, application and three file names
    put_at(&mut d, 574, b"PLAYSTATION");
    // Digits, then the time zone as a binary number. All zeros: not specified.
    put_at(&mut d, 813, b"2026010100000000\0"); // created
    put_at(&mut d, 830, b"2026010100000000\0"); // modified
    put_at(&mut d, 847, b"0000000000000000\0"); // expires
    put_at(&mut d, 864, b"0000000000000000\0"); // effective
    d[881] = 1;
    d
}

/// The table has one entry, the root, which is its own parent (number 1).
fn path_table(extent: [u8; 4], parent: [u8; 2]) -> Vec<u8> {
    [&[1, 0][..], &extent, &parent, &[0, 0]].concat()
}

fn directory(size: u32, files: &[File], order: &[usize], extents: &[u32]) -> Vec<u8> {
    // "." and ".." have the names 0 and 1. The parent of the root is the root.
    let mut out = record(&[0], ROOT as u32, size, DIRECTORY);
    out.extend(record(&[1], ROOT as u32, size, DIRECTORY));
    for &i in order {
        let name = disc_name(&files[i].name) + ";1";
        let record = record(name.as_bytes(), extents[i], files[i].data.len() as u32, 0);
        if out.len() % SECTOR + record.len() > SECTOR {
            out.resize(out.len().next_multiple_of(SECTOR), 0);
        }
        out.extend(record);
    }
    out.resize(out.len().next_multiple_of(SECTOR), 0);
    out
}

fn record(name: &[u8], extent: u32, size: u32, flags: u8) -> Vec<u8> {
    let length = (33 + name.len()).next_multiple_of(2);
    let mut r = vec![0; length];
    r[0] = length as u8;
    put_at(&mut r, 2, &both32(extent));
    put_at(&mut r, 10, &both32(size));
    put_at(&mut r, 18, &[126, 1, 1]); // years since 1900, month, day; then midnight
    r[25] = flags;
    put_at(&mut r, 28, &both16(1)); // volume number
    r[32] = name.len() as u8;
    put_at(&mut r, 33, name);
    r
}

fn put(out: &mut [u8], sector: usize, bytes: &[u8]) {
    put_at(out, sector * SECTOR, bytes);
}

fn put_at(out: &mut [u8], at: usize, bytes: &[u8]) {
    out[at..at + bytes.len()].copy_from_slice(bytes);
}

/// Most numbers are stored twice: little-endian, then big-endian.
fn both32(n: u32) -> [u8; 8] {
    (u64::from(n.swap_bytes()) << 32 | u64::from(n)).to_le_bytes()
}

fn both16(n: u16) -> [u8; 4] {
    (u32::from(n.swap_bytes()) << 16 | u32::from(n)).to_le_bytes()
}

fn get_both32(b: &[u8]) -> Result<u32, String> {
    let n = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
    if b == both32(n) { Ok(n) } else { Err("the two byte orders of a number differ".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn materialize(plan: &DiscPlan, files: &[File]) -> Vec<u8> {
        let mut out = vec![0u8; plan.total_bytes as usize];
        out[..plan.head.len()].copy_from_slice(&plan.head);
        for (file, &off) in files.iter().zip(&plan.extents) {
            let start = off as usize;
            out[start..start + file.data.len()].copy_from_slice(&file.data);
        }
        out
    }

    #[test]
    fn inner_and_outer_plans_have_identical_files_and_1_sector_root() {
        let rest: Vec<File> = (0..41).map(|i| File { name: format!("FILE{i:02}.DAT"), data: vec![i as u8; 100 + i * 7] }).collect();
        let (inner, inner_files) = plan_ps2_disc("KILNLIGHT", "KILN_000.01", b"\x7fELF".to_vec(), rest.clone(), None).unwrap();
        let (outer, outer_files) = plan_ps2_disc("KILNLIGHT", "KILN_000.01", b"\x7fELF".to_vec(), rest.clone(), Some(16 * 1024 * 1024)).unwrap();
        assert_eq!(inner_files, outer_files);
        assert_eq!(inner_files.len(), 43);
        assert_eq!(inner.data_start, ((ROOT + 1) * SECTOR) as u64);
        assert_eq!(outer.total_bytes, 16 * 1024 * 1024);
        assert_eq!(outer.head.len(), (ROOT + 1) * SECTOR);
        assert_eq!(outer.total_bytes - outer.data_start, 43 * SECTOR as u64);
        assert_eq!(get_both32(&outer.head[DESCRIPTOR * SECTOR + 80..][..8]).unwrap() as u64 * SECTOR as u64, outer.total_bytes);
        let img_in = materialize(&inner, &inner_files);
        let img_out = materialize(&outer, &outer_files);
        assert_eq!(img_in, ps2_disc("KILNLIGHT", "KILN_000.01", b"\x7fELF".to_vec(), rest).unwrap());
        assert_eq!(read(&img_in).unwrap(), read(&img_out).unwrap());
        // Determinism: running twice produces identical bytes including zeroed holes.
        let (outer2, outer_files2) = plan_ps2_disc("KILNLIGHT", "KILN_000.01", b"\x7fELF".to_vec(), (0..41).map(|i| File { name: format!("FILE{i:02}.DAT"), data: vec![i as u8; 100 + i * 7] }).collect(), Some(16 * 1024 * 1024)).unwrap();
        assert_eq!(img_out, materialize(&outer2, &outer_files2));
        let too_many: Vec<File> = (0..42).map(|i| File { name: format!("FILE{i:02}.DAT"), data: vec![1] }).collect();
        assert!(plan_ps2_disc("KILNLIGHT", "KILN_000.01", b"\x7fELF".to_vec(), too_many.clone(), None).is_err());
        assert!(plan_ps2_disc("KILNLIGHT", "KILN_000.01", b"\x7fELF".to_vec(), too_many, Some(16 * 1024 * 1024)).is_err());
    }

    #[test]
    fn two_sector_root_allowed_when_system_cnf_and_boot_stay_in_sector_0() {
        let mut rest: Vec<File> = (0..41).map(|i| File { name: format!("FILE{i:02}.DAT"), data: vec![i as u8; 16] }).collect();
        rest.push(File { name: "TITLES.DAT".into(), data: vec![0x42; 128] });
        rest.push(File { name: "ZLAST.DAT".into(), data: vec![0x99; 64] });
        let (plan, files) = plan_ps2_disc("KILNLIGHT", "KILN_000.01", b"\x7fELF".to_vec(), rest, None).expect("tail files may spill into sector 1");
        assert_eq!(plan.head.len(), (ROOT + 2) * SECTOR);
        assert_eq!(plan.data_start, ((ROOT + 2) * SECTOR) as u64);
        let img = materialize(&plan, &files);
        let info = inspect(&mut std::io::Cursor::new(&img)).unwrap();
        assert_eq!(info.root_size, (2 * SECTOR) as u32);
        assert!(info.entries.iter().any(|e| e.name == "TITLES.DAT"));
        assert!(info.entries.iter().any(|e| e.name == "ZLAST.DAT"));
    }

    #[test]
    fn two_sector_root_refused_if_boot_or_system_cnf_spills() {
        // 42 FILE00..41 pushes SYSTEM.CNF into sector 1; A-prefixed files push both boot and SYSTEM.CNF.
        let spill_sys: Vec<File> = (0..42).map(|i| File { name: format!("FILE{i:02}.DAT"), data: vec![1] }).collect();
        assert!(plan_ps2_disc("KILNLIGHT", "KILN_000.01", b"\x7fELF".to_vec(), spill_sys, None).is_err());

        let spill_boot: Vec<File> = (0..43).map(|i| File { name: format!("AAAA{i:02}.DAT"), data: vec![1] }).collect();
        assert!(plan_ps2_disc("KILNLIGHT", "KILN_000.01", b"\x7fELF".to_vec(), spill_boot, None).is_err());
    }

    #[test]
    fn root_over_two_sectors_refused() {
        let mut rest: Vec<File> = (0..86).map(|i| File { name: format!("TFILE{i:02}.DAT"), data: vec![1] }).collect();
        rest.push(File { name: "ZEXTRA.DAT".into(), data: vec![1] });
        assert!(plan_ps2_disc("KILNLIGHT", "KILN_000.01", b"\x7fELF".to_vec(), rest, None).is_err());
    }

    #[test]
    fn root_directory_sector_boundary_and_one_sector_limit() {
        // 1. OneSector limit rejects > 1 sector and accepts == 1 sector.
        let one_ok: Vec<File> = (0..43).map(|i| File { name: format!("FILE{i:02}.DAT"), data: vec![1] }).collect();
        assert!(plan_image("KILNLIGHT", one_ok, None, true).is_ok());
        let one_too_many: Vec<File> = (0..44).map(|i| File { name: format!("FILE{i:02}.DAT"), data: vec![1] }).collect();
        assert!(plan_image("KILNLIGHT", one_too_many, None, true).is_err());

        // 2. directory_end_offset exact boundary (2048), spill (> 2048), and wrap near 4096 (uses %, not /).
        // Each "F00.DAT;1" has name len 9 -> rec_len = 42. "." + ".." = 68.
        // Choose filler record lengths to land at exact offset 2000: 68 + 42*46 = 2000.
        let mut exact_files: Vec<File> = (0..42).map(|i| File { name: format!("AFILE{i:02}.DAT"), data: vec![1] }).collect();
        // "SYSTEM.CNF;1" (12) -> rec_len 46 (not 48). Wait: use name len 12 + ";1" = 14 -> rec_len 48.
        exact_files.push(File { name: "ZEXACT12.DAT".into(), data: vec![1] }); // 12 + 2 = 14 -> (33+14)=47 -> 48
        let mut order: Vec<usize> = (0..exact_files.len()).collect();
        order.sort_by_key(|&i| disc_name(&exact_files[i].name));
        assert_eq!(directory_end_offset(&exact_files, &order, "ZEXACT12.DAT"), Some(SECTOR));

        // Spill strictly past 2048 by adding a 43rd filler before ZSPILL.
        let mut wrap_files: Vec<File> = (0..43).map(|i| File { name: format!("AFILE{i:02}.DAT"), data: vec![1] }).collect();
        wrap_files.push(File { name: "ZSPILL12.DAT".into(), data: vec![1] });
        let mut wrap_order: Vec<usize> = (0..wrap_files.len()).collect();
        wrap_order.sort_by_key(|&i| disc_name(&wrap_files[i].name));
        assert_eq!(directory_end_offset(&wrap_files, &wrap_order, "ZSPILL12.DAT"), Some(SECTOR + 48));

        // Wrap across sector 1 -> sector 2 boundary (len near 4096 so % != /).
        // 43 fillers in sector 0 (2046), 44 fillers in sector 1 (2048 + 44*46 = 4072), then ZWRAP200 (48) wraps to 4096.
        let mut wrap2: Vec<File> = (0..87).map(|i| File { name: format!("AFILE{i:02}.DAT"), data: vec![1] }).collect();
        wrap2.push(File { name: "ZWRAP200.DAT".into(), data: vec![1] });
        let mut wrap2_order: Vec<usize> = (0..wrap2.len()).collect();
        wrap2_order.sort_by_key(|&i| disc_name(&wrap2[i].name));
        let last_off = directory_end_offset(&wrap2, &wrap2_order, "ZWRAP200.DAT").unwrap();
        assert_eq!(last_off, 2 * SECTOR + 48);

        // 3. plan_ps2_disc accepts SYSTEM.CNF ending at exact byte 2048 (boot earlier in sector 0).
        // "A00.DA;1" (len 8) -> rec_len 42. "K00000.1;1" (len 10) -> rec_len 44. "SYSTEM.CNF;1" (len 12) -> rec_len 46.
        // 68 + 45 * 42 + 44 + 46 = 2048 exact.
        let mut sys_exact: Vec<File> = (0..45).map(|i| File { name: format!("A{i:02}.DA"), data: vec![1] }).collect();
        assert!(plan_ps2_disc("KILNLIGHT", "K00000.1", b"\x7fELF".to_vec(), sys_exact.clone(), None).is_ok());

        // 4. plan_ps2_disc accepts boot ending at exact byte 2048 (SYSTEM.CNF earlier in sector 0).
        // 68 + 45 * 42 + 46 (SYSTEM.CNF) + 44 (T00000.1) = 2048 exact.
        let boot_exact: Vec<File> = (0..45).map(|i| File { name: format!("A{i:02}.DA"), data: vec![1] }).collect();
        assert!(plan_ps2_disc("KILNLIGHT", "T00000.1", b"\x7fELF".to_vec(), boot_exact, None).is_ok());

        // 5. plan_ps2_disc refuses when SYSTEM.CNF is inside sector 0 and ONLY boot spills past 2048.
        sys_exact.push(File { name: "S00.DA".into(), data: vec![1] });
        assert!(plan_ps2_disc("KILNLIGHT", "T00000.1", b"\x7fELF".to_vec(), sys_exact, None).is_err());
    }
}
