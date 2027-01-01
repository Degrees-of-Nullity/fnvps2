//! The disc image as a file: where it may go, writing it and reading it back.

use crate::args::PROJECT;
use crate::{find, system};
use room::Room;
use roomtool::disc::VOLUME;
use std::io::{ErrorKind, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const NAME: &str = "README.TXT";
/// Written into a probe file, so a probe left by a killed run is known as ours.
const PROBE: &[u8] = b"fnvps2 probe";
/// For the output and the file on the image.
pub const WARNING: &str = "This disc image contains data from your own copy of Fallout: New Vegas.\nIt is for your personal use only. Do not share it.";
pub const NO_WARNING: &str = "This disc image contains no data from Fallout: New Vegas or any other game.";
pub const UNOFFICIAL: &str = "Unofficial. Not affiliated with or endorsed by Bethesda Softworks, ZeniMax Media,\nObsidian Entertainment, Rockstar Games, Microsoft or Sony.";
const MOVE: &str = "Left stick or d-pad: move. Right stick: look.";

pub fn controls(demo: bool) -> String {
    let rest = if demo { "R1 or R2: fire. SQUARE: reload." } else { "CROSS: open the door ahead. SELECT: next room." };
    format!("{MOVE}\n{rest}")
}

fn about() -> String {
    format!("Made with {PROJECT}. The engine is free software under the GPL-3.0-or-later.\n{UNOFFICIAL}")
}

/// The text file on the image. `rooms` are names; none for the demo.
pub fn read_me(rooms: &[String]) -> iso::File {
    let list: String = rooms.iter().enumerate().map(|(i, r)| format!("ROOM{i:02}.DAT  {r}\n")).collect();
    let text = match rooms.is_empty() {
        true => format!("KILNLIGHT\n\n{NO_WARNING}\nThe workshop, its figures and the engine are original work.\n\n{}\n\n{}\n", controls(true), about()),
        false => format!("PERSONAL COPY - DO NOT SHARE\n\n{WARNING}\n\n{list}\n{}\n\n{}\n", controls(false), about()),
    };
    iso::File { name: NAME.into(), data: text.replace('\n', "\r\n").into_bytes() }
}

/// Where an image goes when nobody has said: beside where the program was started, or in the user's own folder if nothing can be written there.
pub fn default_name(name: &str, game: Option<&Path>) -> PathBuf {
    // No character that Windows refuses in a file name.
    let name: String = name.chars().filter(|c| c.is_alphanumeric() || " -_".contains(*c)).collect();
    let here = std::env::current_dir().ok().filter(|d| find::outside_game(d, game).is_ok() && can_write(d));
    here.unwrap_or_else(|| std::env::home_dir().unwrap_or_default()).join(format!("{}.iso", name.trim()))
}

/// The full path of the image, if it may be written there. Its folder is made.
pub fn prepare(out: &Path, game: Option<&Path>) -> Result<PathBuf, String> {
    let shown = out.display();
    let mut out = std::path::absolute(out).map_err(|e| format!("{shown} is not a usable file name: {}.\nCheck the name and choose another place.", crate::system::io_words(&e)))?;
    if out.is_dir() {
        return Err(format!("{shown} is a folder. Add a file name, such as {}.", out.join("my.iso").display()));
    }
    match out.extension() {
        None => _ = out.set_extension("iso"),
        Some(e) if e.eq_ignore_ascii_case("iso") => {}
        Some(_) => return Err(format!("{shown} must end in .iso.")),
    }
    find::outside_game(&out, game)?;
    if out.exists() && !ours(&out) {
        return Err(format!("{} exists already and was not made by this tool, so it is left alone. Choose another name.", out.display()));
    }
    if system::in_use(&out) {
        return Err(format!("{} is open in another program. If it is an emulator, close the game there first, or choose another name.", out.display()));
    }
    let dir = out.parent().ok_or(format!("{shown} is not a usable file name."))?;
    std::fs::create_dir_all(dir).map_err(|e| trouble(&e, dir, 0))?;
    let (probe, mut file) = fresh(&out).map_err(|e| trouble(&e, dir, 0))?;
    let _ = file.write_all(PROBE);
    drop(file);
    let _ = std::fs::remove_file(probe);
    clear(&out);
    Ok(out)
}

/// Makes a new temporary file beside `out` without touching any file already there.
fn fresh(out: &Path) -> std::io::Result<(PathBuf, std::fs::File)> {
    let base = out.as_os_str().to_os_string();
    let pid = std::process::id();
    for add in 0..1000u32 {
        let mut name = base.clone();
        name.push(format!(".{}.part", pid.wrapping_add(add)));
        let path = PathBuf::from(name);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(file) => return Ok((path, file)),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    }
    Err(std::io::Error::new(ErrorKind::AlreadyExists, "no free temporary file name"))
}

/// Whether new files can be made in a folder that is there.
#[must_use]
pub fn can_write(dir: &Path) -> bool {
    match fresh(&dir.join("fnvps2")) {
        Ok((probe, file)) => {
            drop(file);
            let _ = std::fs::remove_file(probe);
            true
        }
        Err(_) => false,
    }
}

/// Takes away what a run cut short left of this image: `<name>.<number>.part` that is provably an image of ours, unless another run is writing it.
fn clear(out: &Path) {
    let (Some(dir), Some(name)) = (out.parent(), out.file_name().map(|n| n.to_string_lossy().into_owned())) else { return };
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let part = e.file_name().to_string_lossy().into_owned();
        let number = part.strip_prefix(&name).and_then(|r| r.strip_prefix('.')?.strip_suffix(".part"));
        if number.is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) && (part_is_our_image(&e.path()) || part_is_our_probe(&e.path())) && !system::in_use(&e.path()) {
            let _ = std::fs::remove_file(e.path());
        }
    }
}

/// Gives a finished image its name. If what is there cannot be replaced, or is none of ours, a name near it: hours of work are in the new one, and
/// for as long nobody has looked who else uses its name.
fn finish(part: &Path, out: &Path) -> std::io::Result<PathBuf> {
    let theirs = out.exists() && !ours(out);
    let e = if theirs { ErrorKind::AlreadyExists.into() } else {
        let Err(e) = std::fs::rename(part, out) else { return Ok(out.to_path_buf()) };
        e
    };
    if !out.exists() { return Err(e) }
    let stem = out.file_stem().unwrap_or_default().to_string_lossy().into_owned();
    let free = (2..100).map(|n| out.with_file_name(format!("{stem} ({n}).iso"))).find(|p| !p.exists()).ok_or(e)?;
    std::fs::rename(part, &free)?;
    let why = if theirs { "was not made by this tool" } else { "could not be replaced; it is probably open in another program" };
    println!("Note: {} {why}. It stays as it was, and the new image has another name: {}", out.display(), free.display());
    Ok(free)
}

/// Whether the disc's files may be written to the folder `dir` one by one: not over files that are none of ours. Those of a disc have DISC.DAT with them.
pub fn files_may_go(dir: &Path) -> Result<(), String> {
    let named = |e: std::fs::DirEntry| e.path().extension().is_some_and(|x| x.eq_ignore_ascii_case("dat"));
    let ours = std::fs::read(dir.join("DISC.DAT")).is_ok_and(|d| d.starts_with(b"DISC"));
    if ours || !std::fs::read_dir(dir).into_iter().flatten().flatten().any(named) { return Ok(()) }
    Err(format!("The folder {} has .DAT files in it that were not made by this tool, so it is left alone. Choose another one for --files.", dir.display()))
}

/// Whether this file is a disc image made by this tool (also true of a partial one that reached its volume descriptor).
pub fn ours(file: &Path) -> bool {
    let mut head = [0; 72];
    let read = std::fs::File::open(file).and_then(|mut f| {
        f.seek(SeekFrom::Start(16 * 2048))?;
        f.read_exact(&mut head)
    });
    read.is_ok() && head.starts_with(b"\x01CD001\x01") && head[40..].trim_ascii_end() == VOLUME.as_bytes()
}

fn part_is_our_image(file: &Path) -> bool {
    ours(file)
}

fn part_is_our_probe(file: &Path) -> bool {
    let mut head = [0u8; PROBE.len()];
    std::fs::File::open(file).and_then(|mut f| f.read_exact(&mut head)).is_ok() && head == PROBE
}

/// Says how much of a long image write is done, at most every five seconds.
struct Told {
    total: u64,
    done: u64,
    start: Instant,
    last: Instant,
}

impl Told {
    fn new(total: u64) -> Told {
        Told { total, done: 0, start: Instant::now(), last: Instant::now() }
    }

    fn add(&mut self, n: u64) {
        self.done = self.done.saturating_add(n);
        if self.last.elapsed() >= Duration::from_secs(5) {
            let part = (self.done.saturating_mul(100) / self.total.max(1)).min(100);
            let took = self.start.elapsed();
            let left = if self.done > 0 && self.done < self.total {
                format!("about {} left", crate::progress::time(took.mul_f64((self.total - self.done) as f64 / self.done as f64)))
            } else {
                "still writing".into()
            };
            println!("  writing the image: {part} %, {left}");
            self.last = Instant::now();
        }
    }
}

fn write_told(f: &mut std::fs::File, data: &[u8], told: &mut Told) -> std::io::Result<()> {
    for chunk in data.chunks(1 << 20) {
        f.write_all(chunk)?;
        told.add(chunk.len() as u64);
    }
    Ok(())
}

/// Written under another name first, so that an old image is only replaced by a whole one. Returns where it is.
pub fn write(out: &Path, image: &[u8]) -> Result<PathBuf, String> {
    let dir = out.parent().unwrap_or(Path::new("."));
    if let Some(free) = system::free_space(dir).filter(|f| *f < image.len() as u64) {
        return Err(full(dir, image.len(), Some(free)));
    }
    let (part, mut f) = fresh(out).map_err(|e| trouble(&e, dir, image.len()))?;
    let _ = f.try_lock();
    let _ = f.write_all(PROBE);
    let _ = f.seek(SeekFrom::Start(0));
    let write = || -> std::io::Result<PathBuf> {
        let mut told = Told::new(image.len() as u64);
        // Put our volume descriptor down first so a later run can know a part left by a kill is ours.
        let seal = 16 * 2048;
        if image.len() >= seal + 72 {
            f.seek(SeekFrom::Start(seal as u64))?;
            f.write_all(&image[seal..seal + 72])?;
            f.seek(SeekFrom::Start(0))?;
        }
        write_told(&mut f, image, &mut told)?;
        f.sync_all()?;
        drop(f);
        finish(&part, out)
    };
    write().map_err(|e| {
        let _ = std::fs::remove_file(&part);
        trouble(&e, dir, image.len())
    })
}

/// Whether the disk is full. Windows has two numbers for it, and Rust knows only one of them.
pub fn is_full(e: &std::io::Error) -> bool {
    matches!(e.kind(), ErrorKind::StorageFull | ErrorKind::QuotaExceeded) || cfg!(windows) && matches!(e.raw_os_error(), Some(39 | 112))
}

pub(crate) fn trouble(e: &std::io::Error, dir: &Path, size: usize) -> String {
    let why = crate::system::io_words(e);
    match e.kind() {
        _ if is_full(e) => full(dir, size, None),
        ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => format!("This program is not allowed to write in {}: {why}. Choose another place, such as your Documents folder.", dir.display()),
        _ => format!("The file cannot be written in {}: {why}. Check that the folder exists and that you are allowed to write there, then try again.", dir.display()),
    }
}

pub(crate) fn full(dir: &Path, size: usize, free: Option<u64>) -> String {
    let mb = |n: u64| n.div_ceil(1 << 20);
    let need = if size > 0 { format!(" The image needs {} MB{}.", mb(size as u64), free.map_or(String::new(), |f| format!(", {} MB are free", mb(f)))) } else { String::new() };
    format!("The disk is full: {}.{need} Make room or choose another drive, then start again. What is already converted is kept for that.", dir.display())
}

/// Whether there is room for all of the work, before it begins: `needs` are folders that are there, and what will be written in each.
pub fn room_for(needs: &[(&Path, u64)], free: &dyn Fn(&Path) -> Option<u64>) -> Result<(), String> {
    let drive = |p: &Path| std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf()).components().next().map(|c| c.as_os_str().to_ascii_lowercase());
    for (dir, _) in needs {
        let all: u64 = needs.iter().filter(|n| drive(n.0) == drive(dir)).map(|n| n.1).sum();
        if let Some(f) = free(dir).filter(|f| *f < all) {
            let mb = |n: u64| n.div_ceil(1 << 20);
            return Err(format!("There is too little room on the drive of {}: about {} MB will be written, and {} MB are free.\nMake room there, or choose a place on another drive. Nothing has been changed.", dir.display(), mb(all), mb(f)));
        }
    }
    Ok(())
}

/// Result of attempting a sparse outer-edge write; `at`: where the image is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Written {
    Outer { total_bytes: u64, at: PathBuf },
    InnerFallback { reason: &'static str },
}

/// Writes a planned disc image directly by seeking (used for compact inner-edge fallback without duplicating in RAM).
pub fn write_planned(out: &Path, plan: &iso::DiscPlan, files: &[iso::File]) -> Result<PathBuf, String> {
    let dir = out.parent().unwrap_or(Path::new("."));
    if let Some(free) = system::free_space(dir).filter(|f| *f < plan.total_bytes) {
        return Err(full(dir, plan.total_bytes as usize, Some(free)));
    }
    let (part, mut f) = fresh(out).map_err(|e| trouble(&e, dir, plan.total_bytes as usize))?;
    let _ = f.try_lock();
    let _ = f.write_all(PROBE);
    let _ = f.seek(SeekFrom::Start(0));
    let write = || -> std::io::Result<PathBuf> {
        let mut told = Told::new(plan.total_bytes);
        write_told(&mut f, &plan.head, &mut told)?;
        for (file, &off) in files.iter().zip(&plan.extents) {
            f.seek(SeekFrom::Start(off))?;
            write_told(&mut f, &file.data, &mut told)?;
        }
        f.set_len(plan.total_bytes)?;
        f.sync_all()?;
        drop(f);
        finish(&part, out)
    };
    write().map_err(|e| {
        let _ = std::fs::remove_file(&part);
        trouble(&e, dir, plan.total_bytes as usize)
    })
}

/// Writes an outer-edge DVD layout as a sparse file (`FSCTL_SET_SPARSE`).
/// If the drive refuses sparse files, removes the temp file without writing 4 GB of zeros and returns `InnerFallback`.
pub fn write_sparse_with(out: &Path, plan: &iso::DiscPlan, files: &[iso::File], mark_sparse: impl FnOnce(&std::fs::File) -> bool) -> Result<Written, String> {
    let dir = out.parent().unwrap_or(Path::new("."));
    let data_bytes = plan.head.len() as u64 + files.iter().map(|f| f.data.len() as u64).sum::<u64>();
    let mut made: Option<PathBuf> = None;
    let attempt = || -> std::io::Result<Written> {
        let (part, mut f) = fresh(out)?;
        let _ = f.try_lock();
        let _ = f.write_all(PROBE);
        let _ = f.seek(SeekFrom::Start(0));
        made = Some(part.clone());
        if !mark_sparse(&f) {
            drop(f);
            let _ = std::fs::remove_file(&part);
            made = None;
            return Ok(Written::InnerFallback { reason: "this drive does not support sparse files (FAT32, exFAT, or network share)" });
        }
        if let Some(free) = system::free_space(dir).filter(|fr| *fr < data_bytes) {
            return Err(std::io::Error::new(ErrorKind::StorageFull, format!("need {data_bytes}, free {free}")));
        }
        let mut told = Told::new(data_bytes);
        write_told(&mut f, &plan.head, &mut told)?;
        for (file, &off) in files.iter().zip(&plan.extents) {
            f.seek(SeekFrom::Start(off))?;
            write_told(&mut f, &file.data, &mut told)?;
        }
        f.set_len(plan.total_bytes)?;
        f.sync_all()?;
        drop(f);
        Ok(Written::Outer { total_bytes: plan.total_bytes, at: finish(&part, out)? })
    };
    attempt().map_err(|e| {
        if let Some(part) = &made {
            let _ = std::fs::remove_file(part);
        }
        if is_full(&e) {
            return full(dir, data_bytes as usize, system::free_space(dir));
        }
        trouble(&e, dir, data_bytes as usize)
    })
}

/// Writes an outer-edge DVD layout sparsely, falling back cleanly when the drive does not support sparse files.
pub fn write_sparse(out: &Path, plan: &iso::DiscPlan, files: &[iso::File]) -> Result<Written, String> {
    write_sparse_with(out, plan, files, system::set_sparse)
}

fn read_iso_entry(f: &mut std::fs::File, lba: u32, size: u32, limit: u64) -> Result<Vec<u8>, String> {
    let start = u64::from(lba) * 2048;
    let end = start.checked_add(u64::from(size)).ok_or("an entry points outside the image")?;
    if end > limit {
        return Err("an entry points outside the image".into());
    }
    let mut buf = vec![0u8; size as usize];
    f.seek(SeekFrom::Start(start)).map_err(|e| crate::system::io_words(&e))?;
    f.read_exact(&mut buf).map_err(|e| crate::system::io_words(&e))?;
    if buf.starts_with(b"PACK") {
        pack::unpack(&buf).map_err(|_| "a packed file on the image is damaged".into())
    } else {
        Ok(buf)
    }
}

/// Reads the file back using seek (never loads a 4,000 MiB sparse DVD wholly into RAM): every room must be there and whole.
/// Player discs (`with_errands = false`) require `README.TXT`; trial discs (`true`) carry `ERRANDS.DAT` instead (#58).
pub fn verify(out: &Path, with_errands: bool) -> Result<Vec<u32>, String> {
    let bad = |e: String| format!("The image {} was written but cannot be read back: {e}. The drive may be damaged; try another one.", out.display());
    let mut f = std::fs::File::open(out).map_err(|e| bad(crate::system::io_words(&e)))?;
    let file_len = f.metadata().map_err(|e| bad(crate::system::io_words(&e)))?.len();
    let pvd = read_iso_entry(&mut f, 16, 2048, file_len).map_err(bad)?;
    if !pvd.starts_with(b"\x01CD001\x01") {
        return Err(bad("no ISO 9660 primary volume descriptor".into()));
    }
    let root_lba = u32::from_le_bytes(pvd[158..162].try_into().unwrap());
    let root_size = u32::from_le_bytes(pvd[166..170].try_into().unwrap());
    let root = read_iso_entry(&mut f, root_lba, root_size, file_len).map_err(bad)?;
    let mut entries = std::collections::BTreeMap::<String, (u32, u32)>::new();
    let mut pos = 0usize;
    while pos < root.len() && root[pos] != 0 {
        let len = root[pos] as usize;
        if len < 34 || pos + len > root.len() || 33 + root[pos + 32] as usize > len {
            return Err(bad("damaged directory record".into()));
        }
        let rec = &root[pos..pos + len];
        pos += len;
        if rec[25] & 2 != 0 {
            continue;
        }
        let start = u32::from_le_bytes(rec[2..6].try_into().unwrap());
        let size = u32::from_le_bytes(rec[10..14].try_into().unwrap());
        if u64::from(start) * 2048 + u64::from(size) > file_len {
            return Err(bad("file extends past image".into()));
        }
        let raw_name = String::from_utf8_lossy(&rec[33..33 + rec[32] as usize]);
        let name = raw_name.split(';').next().unwrap_or_default().strip_suffix('.').unwrap_or_else(|| raw_name.split(';').next().unwrap_or_default()).to_string();
        entries.insert(name, (start, size));
    }
    let data = |f: &mut std::fs::File, n: &str| -> Result<Vec<u8>, String> {
        let &(lba, sz) = entries.get(n).ok_or_else(|| bad(format!("{n} is missing")))?;
        read_iso_entry(f, lba, sz, file_len).map_err(bad)
    };
    let index: Vec<u32> = data(&mut f, "DISC.DAT")?.as_chunks::<4>().0.iter().map(|b| u32::from_le_bytes(*b)).collect();
    let _ = data(&mut f, if with_errands { "ERRANDS.DAT" } else { NAME })?;
    let ids = index.get(5..).filter(|ids| ids.len() == index[3] as usize).ok_or_else(|| bad("DISC.DAT is damaged".into()))?;
    for (i, id) in ids.iter().enumerate() {
        let name = format!("ROOM{i:02}.DAT");
        let room_bytes = data(&mut f, &name)?;
        let room = Room::read(&room_bytes).map_err(|e| bad(format!("{name}: {e}")))?;
        if room.id != *id {
            return Err(bad(format!("{name} is another room")));
        }
    }
    Ok(ids.to_vec())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;
    use roomtool::disc::{build, Video};

    #[test]
    fn a_place_for_the_image() {
        let f = Folder::new("place");
        assert_eq!(prepare(&f.path("new/my image"), None).unwrap(), f.path("new/my image.iso"));
        assert_eq!(std::fs::read_dir(f.path("new")).unwrap().count(), 0, "the probe is gone");
        assert!(prepare(&f.path("new"), None).unwrap_err().contains("is a folder"));
        assert!(prepare(&f.path("a.esm"), None).unwrap_err().contains("end in .iso"));
        std::fs::write(f.path("other.iso"), vec![0; 40000]).unwrap();
        assert!(prepare(&f.path("other.iso"), None).unwrap_err().contains("left alone"));
        std::fs::create_dir_all(f.path("game/Data")).unwrap();
        assert!(prepare(&f.path("game/x/a.iso"), Some(&f.path("game"))).unwrap_err().contains("inside the game"));
        assert!(!f.path("game/x").exists());
    }

    #[test]
    fn an_image_that_is_open_stays_and_the_new_one_gets_a_name_near_it() {
        let f = Folder::new("open");
        let out = f.path("a.iso");
        let image = build(b"\x7fELF".to_vec(), Video::Auto, &[], vec![read_me(&[])]).unwrap().image;
        assert_eq!(write(&out, &image).unwrap(), out);
        if cfg!(windows) {
            let open = hold_open(&out);
            assert!(prepare(&out, None).unwrap_err().contains("open in another program"));
            assert_eq!(write(&out, &image).unwrap(), f.path("a (2).iso"));
            assert_eq!(write(&out, &image).unwrap(), f.path("a (3).iso"));
            drop(open);
            assert_eq!(prepare(&out, None).unwrap(), out);
        }
        assert_eq!(write(&out, &image).unwrap(), out);
    }

    /// Between the look at the name and the finished image lie hours.
    #[test]
    fn what_somebody_put_there_meanwhile_stays() {
        let f = Folder::new("meanwhile");
        let out = prepare(&f.path("a.iso"), None).unwrap();
        std::fs::write(&out, b"theirs").unwrap();
        std::fs::write(f.path("a (2).iso"), b"theirs").unwrap();
        let image = build(b"\x7fELF".to_vec(), Video::Auto, &[], vec![read_me(&[])]).unwrap().image;
        assert_eq!(write(&out, &image).unwrap(), f.path("a (3).iso"));
        for n in ["a.iso", "a (2).iso"] { assert_eq!(std::fs::read(f.path(n)).unwrap(), b"theirs", "{n}"); }
        assert_eq!(std::fs::read_dir(f.path("")).unwrap().count(), 3, "and nothing else is left");
    }

    #[test]
    fn the_files_of_the_disc_go_over_none_of_others() {
        let f = Folder::new("files");
        assert_eq!(files_may_go(&f.path("new")), Ok(()));
        std::fs::write(f.path("letter.txt"), b"theirs").unwrap();
        assert_eq!(files_may_go(&f.path("")), Ok(()));
        std::fs::write(f.path("Sounds.dat"), b"theirs").unwrap();
        assert!(files_may_go(&f.path("")).unwrap_err().contains("left alone"));
        std::fs::write(f.path("DISC.DAT"), b"theirs").unwrap();
        assert!(files_may_go(&f.path("")).is_err());
        std::fs::write(f.path("DISC.DAT"), b"DISC\x03\0\0\0").unwrap();
        assert_eq!(files_may_go(&f.path("")), Ok(()), "those of the disc before");
    }

    /// As an emulator does: others may read and write it, but not take it away.
    #[cfg(windows)]
    fn hold_open(file: &Path) -> std::fs::File {
        use std::os::windows::fs::OpenOptionsExt;
        std::fs::File::options().read(true).share_mode(3).open(file).unwrap()
    }
    #[cfg(not(windows))]
    fn hold_open(file: &Path) -> std::fs::File {
        std::fs::File::open(file).unwrap()
    }

    #[test]
    fn files_not_made_by_this_tool_are_never_removed_or_overwritten() {
        let f = Folder::new("strangers");
        let out = f.path("a.iso");
        let numbered = f.path("a.iso.123.part");
        let same_pid = f.path(format!("a.iso.{}.part", std::process::id()));
        for p in [&numbered, &same_pid] {
            std::fs::write(p, b"theirs").unwrap();
        }
        let dir = f.path("probe");
        std::fs::create_dir_all(&dir).unwrap();
        let probe = dir.join(format!("fnvps2.{}.part", std::process::id()));
        std::fs::write(&probe, b"theirs").unwrap();
        assert!(can_write(&dir));
        assert_eq!(std::fs::read(&probe).unwrap(), b"theirs");
        prepare(&out, None).unwrap();
        for p in [&numbered, &same_pid] {
            assert_eq!(std::fs::read(p).unwrap(), b"theirs", "{} was touched", p.display());
        }
    }

    #[test]
    fn a_part_being_written_by_another_run_is_kept_and_our_probe_is_taken_away() {
        let f = Folder::new("in-use");
        let out = f.path("a.iso");
        let image = build(b"\x7fELF".to_vec(), Video::Auto, &[], vec![read_me(&[])]).unwrap().image;
        let held_path = f.path("a.iso.123.part");
        std::fs::write(&held_path, &image).unwrap();
        let held = std::fs::File::options().read(true).write(true).open(&held_path).unwrap();
        held.try_lock().unwrap();
        let probe_path = f.path("a.iso.777.part");
        std::fs::write(&probe_path, PROBE).unwrap();
        prepare(&out, None).unwrap();
        assert!(held_path.exists(), "the part another run is writing is kept");
        assert!(!probe_path.exists(), "a probe left by a killed run is taken away");
        drop(held);
        prepare(&out, None).unwrap();
        assert!(!held_path.exists(), "an unused old image of ours is taken away");
    }

    #[test]
    fn what_a_run_cut_short_left_of_the_image_is_taken_away() {
        let f = Folder::new("left");
        let image = build(b"\x7fELF".to_vec(), Video::Auto, &[], vec![read_me(&[])]).unwrap().image;
        std::fs::write(f.path("a.iso.123.part"), &image).unwrap();
        for n in ["a.iso.456.part", "a.iso.mine.part", "b.iso.123.part", "a.iso.part"] { std::fs::write(f.path(n), b"half").unwrap(); }
        prepare(&f.path("a.iso"), None).unwrap();
        assert!(!f.path("a.iso.123.part").exists(), "a part that is an image of ours is gone");
        for n in ["a.iso.456.part", "a.iso.mine.part", "b.iso.123.part", "a.iso.part"] { assert!(f.path(n).exists(), "{n} is none of ours"); }
    }

    #[test]
    fn too_little_room_is_said_before_the_work() {
        let f = Folder::new("room");
        let (a, b) = (f.path("x"), f.path("y"));
        let free = |_: &Path| Some(1000 << 20);
        assert!(room_for(&[(&a, 600 << 20), (&b, 300 << 20)], &free).is_ok());
        let e = room_for(&[(&a, 600 << 20), (&b, 500 << 20)], &free).unwrap_err();
        assert!(e.contains("1100 MB will be written") && e.contains("1000 MB are free"), "{e}");
        assert!(room_for(&[(&a, u64::MAX / 4)], &|_| None).is_ok(), "not known is no reason to stop");
    }

    #[test]
    fn written_and_read_back() {
        let f = Folder::new("back");
        let out = f.path("a.iso");
        let mut a = roomtool::pottery::build(1);
        a.id = 9;
        let image = build(b"\x7fELF".to_vec(), Video::Auto, &[a], vec![read_me(&["Clay Hall".into()])]).unwrap().image;
        write(&out, &image).unwrap();
        assert_eq!(verify(&out, false), Ok(vec![9]));
        assert_eq!(prepare(&out, None).unwrap(), out, "our own image may be replaced");
        let mut bad = image.clone();
        let room = image.windows(8).position(|w| w == b"ROOM\x03\0\0\0").unwrap();
        bad[room..room + 4].fill(0);
        write(&out, &bad).unwrap();
        assert!(verify(&out, false).is_err());
    }

    fn build_opening_kind(with_errands: bool) -> (Vec<u8>, Vec<String>) {
        let rooms: Vec<Room> = (0..11)
            .map(|i| {
                let mut r = roomtool::pottery::build(1);
                r.id = 0x100 + i;
                r
            })
            .collect();
        let casts: Vec<Vec<u8>> = (0..11).map(|_| vec![1u8]).collect();
        let mut extra = vec![
            iso::File { name: "STORY.DAT".into(), data: vec![1] },
            iso::File { name: "STYLE.DAT".into(), data: vec![1] },
            iso::File { name: "LOADS.DAT".into(), data: vec![1] },
            iso::File { name: "SOUNDS.DAT".into(), data: vec![1] },
            iso::File { name: "SPEECH.DAT".into(), data: vec![1] },
            roomtool::icon::file(),
            iso::File { name: "CAST11.DAT".into(), data: vec![1] },
            iso::File { name: "LAND00.DAT".into(), data: vec![1] },
        ];
        if !with_errands {
            extra.push(read_me(&["Room".into()]));
        }
        extra.extend((0..8).map(|i| iso::File { name: format!("ME{i:02}.DAT"), data: vec![1] }));
        if with_errands {
            extra.push(iso::File { name: "ERRANDS.DAT".into(), data: vec![1] });
        }
        let image = roomtool::disc::with_casts(b"\x7fELF".to_vec(), Video::Auto, &rooms, &casts, extra).unwrap().image;
        let mut expected = vec![
            "SYSTEM.CNF".to_string(),
            roomtool::disc::BOOT.to_string(),
            "DISC.DAT".to_string(),
            "MODELS.DAT".to_string(),
            "STORY.DAT".to_string(),
            "STYLE.DAT".to_string(),
            "LOADS.DAT".to_string(),
            "SOUNDS.DAT".to_string(),
            "SPEECH.DAT".to_string(),
            "ICON.DAT".to_string(),
            "LAND00.DAT".to_string(),
            if with_errands { "ERRANDS.DAT" } else { NAME }.to_string(),
        ];
        expected.extend((0..11).map(|i| format!("ROOM{i:02}.DAT")));
        expected.extend((0..12).map(|i| format!("CAST{i:02}.DAT")));
        expected.extend((0..8).map(|i| format!("ME{i:02}.DAT")));
        expected.sort();
        (image, expected)
    }

    #[test]
    fn opening_player_disc_has_43_files_with_readme() {
        let f = Folder::new("open_player");
        let out = f.path("player.iso");
        let (image, expected) = build_opening_kind(false);
        write(&out, &image).unwrap();
        let mut names: Vec<String> = roomtool::disc::read(&image).unwrap().into_iter().map(|x| x.name).collect();
        names.sort();
        assert_eq!(names.len(), 43);
        assert_eq!(names, expected);
        assert_eq!(verify(&out, false).unwrap().len(), 11);
        assert!(verify(&out, true).is_err(), "player disc has no ERRANDS.DAT");
    }

    #[test]
    fn opening_trial_disc_has_43_files_with_errands() {
        let f = Folder::new("open_trial");
        let out = f.path("trial.iso");
        let (image, expected) = build_opening_kind(true);
        write(&out, &image).unwrap();
        let mut names: Vec<String> = roomtool::disc::read(&image).unwrap().into_iter().map(|x| x.name).collect();
        names.sort();
        assert_eq!(names.len(), 43);
        assert_eq!(names, expected);
        assert_eq!(verify(&out, true).unwrap().len(), 11);
        assert!(verify(&out, false).is_err(), "trial disc has no README.TXT");
    }

    #[test]
    fn every_room_and_cast_on_disc_is_packed_if_smaller() {
        // Compressible synthetic CAST11 payload: opening::land_cast_file must emit PACK when packing shrinks it.
        let mut raw = vec![0u8; 4096];
        raw[0..4].copy_from_slice(b"CAST");
        let cast_file = crate::opening::land_cast_file(11, &raw);
        assert!(pack::pack(&raw).is_some());
        assert!(cast_file.data.starts_with(b"PACK"), "{} was left unpacked even though packing shrinks it", cast_file.name);
        let room = roomtool::pottery::build(1);
        let (files, _, _) = roomtool::disc::prepare_with_casts(Video::Auto, &[room], &[raw.clone()], vec![cast_file]).unwrap();
        for f in files.iter().filter(|f| f.name.starts_with("ROOM") || f.name.starts_with("CAST")) {
            let unpacked = if f.data.starts_with(b"PACK") { pack::unpack(&f.data).unwrap() } else { f.data.clone() };
            let smaller = pack::pack(&unpacked).is_some();
            assert!(!smaller || f.data.starts_with(b"PACK"), "{} was left unpacked", f.name);
        }
    }

    #[test]
    fn outer_dvd_places_files_at_end_and_verifies_by_seek() {
        let f = Folder::new("outer");
        let out = f.path("outer.iso");
        let out2 = f.path("outer2.iso");
        let inner_out = f.path("inner.iso");
        let mut a = roomtool::pottery::build(1);
        a.id = 0x1234;
        let (files, _, _) = roomtool::disc::prepare_with_casts(Video::Auto, &[a], &[vec![1, 2, 3]], vec![read_me(&["Hall".into()])]).unwrap();
        let target = 16 * 1024 * 1024u64;
        let (plan, placed) = iso::plan_ps2_disc(VOLUME, roomtool::disc::BOOT, b"\x7fELF".to_vec(), files.clone(), Some(target)).unwrap();
        let (plan2, placed2) = iso::plan_ps2_disc(VOLUME, roomtool::disc::BOOT, b"\x7fELF".to_vec(), files.clone(), Some(target)).unwrap();
        let (inner_plan, inner_placed) = iso::plan_ps2_disc(VOLUME, roomtool::disc::BOOT, b"\x7fELF".to_vec(), files, None).unwrap();
        assert_eq!(plan.total_bytes, target);
        assert!(plan.data_start > target / 2, "expected outer placement, got data_start={}", plan.data_start);
        assert!(plan.extents.iter().all(|&off| off >= plan.data_start && off < plan.total_bytes));
        assert_eq!(write_sparse(&out, &plan, &placed).unwrap(), Written::Outer { total_bytes: target, at: out.clone() });
        assert_eq!(write_sparse(&out2, &plan2, &placed2).unwrap(), Written::Outer { total_bytes: target, at: out2.clone() });
        write_planned(&inner_out, &inner_plan, &inner_placed).unwrap();
        assert_eq!(std::fs::metadata(&out).unwrap().len(), target);
        assert_eq!(verify(&out, false), Ok(vec![0x1234]));
        assert_eq!(verify(&inner_out, false), Ok(vec![0x1234]));
        // Determinism (holes read back as zeros) and inner/outer file equivalence.
        assert_eq!(std::fs::read(&out).unwrap(), std::fs::read(&out2).unwrap());
        assert_eq!(iso::read(&std::fs::read(&out).unwrap()).unwrap(), iso::read(&std::fs::read(&inner_out).unwrap()).unwrap());
    }

    #[test]
    fn sparse_unsupported_falls_back_without_writing_4gb() {
        let f = Folder::new("no_sparse");
        let out = f.path("disc.iso");
        let mut a = roomtool::pottery::build(1);
        a.id = 0x5678;
        let (files, _, _) = roomtool::disc::prepare_with_casts(Video::Auto, &[a], &[vec![9, 8]], vec![read_me(&["Hall".into()])]).unwrap();
        let (plan, placed) = iso::plan_ps2_disc(VOLUME, roomtool::disc::BOOT, b"\x7fELF".to_vec(), files.clone(), Some(iso::OUTER_DVD_BYTES)).unwrap();
        let res = write_sparse_with(&out, &plan, &placed, |_| false).unwrap();
        assert!(matches!(res, Written::InnerFallback { .. }), "got {res:?}");
        assert!(!out.exists(), "must not create a 4 GB file when sparse is unsupported");
        assert_eq!(std::fs::read_dir(out.parent().unwrap()).unwrap().count(), 0, "temp file must be removed");
        let (inner_plan, inner_placed) = iso::plan_ps2_disc(VOLUME, roomtool::disc::BOOT, b"\x7fELF".to_vec(), files, None).unwrap();
        write_planned(&out, &inner_plan, &inner_placed).unwrap();
        assert!(std::fs::metadata(&out).unwrap().len() < 4 * 1024 * 1024);
        assert_eq!(verify(&out, false), Ok(vec![0x5678]));
    }

    #[test]
    fn the_text_says_whose_data_it_is() {
        let text = |r: &[String]| String::from_utf8(read_me(r).data).unwrap();
        let mine = text(&["Clay Hall".into()]);
        assert!(mine.contains("Do not share it") && mine.contains("ROOM00.DAT  Clay Hall\r\n"));
        let demo = text(&[]);
        assert!(demo.contains("contains no data from Fallout") && !demo.contains("share"));
    }

    #[test]
    fn an_oversized_entry_in_an_image_is_refused_without_reading_it() {
        let f = Folder::new("oversized");
        let out = f.path("a.iso");
        let image = build(b"\x7fELF".to_vec(), Video::Auto, &[], vec![read_me(&[])]).unwrap().image;
        write(&out, &image).unwrap();
        let mut bad = std::fs::read(&out).unwrap();
        let at = 16 * 2048 + 166;
        bad[at..at + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        std::fs::write(&out, bad).unwrap();
        let e = verify(&out, false).unwrap_err();
        assert!(e.contains("cannot be read back") && e.contains("outside the image") && !e.contains("os error"), "{e}");
    }

    #[test]
    fn an_unknown_write_error_is_plain() {
        let e = trouble(&std::io::Error::from_raw_os_error(5), Path::new("some folder"), 1 << 20);
        assert!(!e.contains("os error") && !e.contains("Nothing can be written in some folder:"), "{e}");
        assert!(e.contains("some folder") && e.contains("Make room") || e.contains("Choose another place") || e.contains("try again"), "{e}");
    }

    #[test]
    fn a_full_disk_is_named() {
        let e = trouble(&ErrorKind::StorageFull.into(), Path::new("D:\\"), 3 << 20);
        assert!(e.contains("disk is full") && e.contains("3 MB"), "{e}");
    }
}
