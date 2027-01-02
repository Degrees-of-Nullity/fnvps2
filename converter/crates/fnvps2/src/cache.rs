//! Converted rooms, kept beside the image so that a second run is quick.

use room::Room;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::UNIX_EPOCH;

/// Made from the sources, the libraries and the compiler (build.rs), so another one with every change of the converter.
pub fn converter() -> String {
    format!("{}-{}-{}", env!("CONVERTER"), gamedata::VERSION, env!("MADE_WITH"))
}

/// The same for what is made without the story: rooms and the land.
pub fn ground() -> String {
    format!("ground {}-{}-{}", env!("GROUND"), gamedata::SHAPES, env!("MADE_WITH"))
}

/// The same for the land as it is drawn: other code makes it, which changes without the walls, the doors and the light beside it.
pub fn terrain() -> String {
    format!("terrain {}-{}-{}", env!("TERRAIN"), gamedata::SHAPES, env!("MADE_WITH"))
}

#[cfg(test)]
thread_local! {
    /// A test may make the next cache write fail as a full disk does.
    static SIMULATE_FULL: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

const MAGIC: &[u8; 8] = b"FNVPS2R1";
const HEADER: usize = 24;
const NOTE: &str = "This folder is made by fnvps2. It keeps rooms made from your own copy of Fallout: New Vegas,\r\nso that the next disc image is made faster. It contains data from your game: do not share it.\r\nYou can delete the folder at any time.\r\n";

const FOLDER: &str = "fnvps2-cache";

pub struct Cache {
    dir: PathBuf,
    key: u64,
    /// Something could not be kept, for there was no room left.
    full: AtomicBool,
}

/// What a room is made from besides its number: the game's files, the options and the converter.
/// Loose pictures, models and sounds replace the game's own, so what mods have put there counts too, by one number for all of it.
pub fn describe(root: &Path, options: &impl std::fmt::Debug, converter: &str) -> String {
    let mut files: Vec<String> = std::fs::read_dir(root.join("Data"))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().to_lowercase();
            let used = gamedata::is_plugin(&name) || gamedata::is_archive(&name);
            let m = std::fs::metadata(e.path()).ok().filter(|m| used && m.is_file())?;
            let time = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |t| t.as_nanos());
            Some(format!("{name} {} {time}", m.len()))
        })
        .collect();
    for e in std::fs::read_dir(root.join("Data")).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().to_lowercase();
        let (n, sum) = if matches!(name.as_str(), "meshes" | "textures" | "sound") { loose(&e.path(), &name) } else { (0, 0) };
        if n > 0 { files.push(format!("{name} {n} {sum:016x}")) }
    }
    files.sort();
    format!("{converter}\n{options:?}\n{}", files.join("\n"))
}

/// How many files are in a folder and all below it, and a number made from their names, sizes and times in any order.
fn loose(dir: &Path, called: &str) -> (usize, u64) {
    let (mut n, mut sum) = (0, 0u64);
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let (name, Ok(m)) = (format!("{called}/{}", e.file_name().to_string_lossy().to_lowercase()), e.metadata()) else { continue };
        if m.is_dir() {
            let below = loose(&e.path(), &name);
            (n, sum) = (n + below.0, sum.wrapping_add(below.1));
        } else {
            let time = m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |t| t.as_nanos());
            (n, sum) = (n + 1, sum.wrapping_add(hash(format!("{name} {} {time}", m.len()).as_bytes())));
        }
    }
    (n, sum)
}

impl Cache {
    /// Makes the folder `dir` if it is not there.
    pub fn open(dir: &Path, description: &str) -> std::io::Result<Cache> {
        std::fs::create_dir_all(dir)?;
        // Tried now: a folder that is there may still refuse new files, and that would be found out only by the next run.
        let pid = std::process::id();
        let mut probe = None;
        for add in 0..1000u32 {
            let path = dir.join(format!("{:08X}-{:016x}.{}.new", 0, 0, pid.wrapping_add(add)));
            match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut f) => {
                    let _ = f.write_all(MAGIC);
                    drop(f);
                    probe = Some(path);
                    break;
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e),
            }
        }
        let Some(probe) = probe else { return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "no free probe name")) };
        let _ = std::fs::remove_file(probe);
        let note = dir.join("READ ME.txt");
        if !note.exists() {
            std::fs::write(note, NOTE)?;
        }
        Ok(Cache { dir: dir.to_path_buf(), key: hash(description.as_bytes()), full: AtomicBool::new(false) })
    }

    /// Of what all in it is made from.
    #[must_use]
    pub fn key(&self) -> u64 {
        self.key
    }

    fn file(&self, id: u32) -> PathBuf {
        self.dir.join(format!("{id:08X}-{:016x}.room", self.key))
    }

    /// The room, if it is there and whole.
    pub fn get(&self, id: u32) -> Option<Room> {
        Room::read(&self.read(&self.file(id))?).ok().filter(|r| r.id == id)
    }

    pub fn put(&self, room: &Room) -> std::io::Result<()> {
        self.write(&self.file(room.id), &room.write())
    }

    /// Anything else, by a name that says all it was made from besides the game and the converter.
    pub fn get_part(&self, name: &str) -> Option<Vec<u8>> {
        self.read(&self.part(name))
    }

    pub fn put_part(&self, name: &str, body: &[u8]) -> std::io::Result<()> {
        self.write(&self.part(name), body)
    }

    /// Keeps it. A full disk ends the work at once, while it is easy to go on later; without anything else that goes wrong
    /// here this is only made again next time.
    pub fn keep_part(&self, name: &str, body: &[u8]) -> Result<(), String> {
        match self.put_part(name, body) {
            Err(e) if crate::output::is_full(&e) => {
                self.full.store(true, Ordering::Relaxed);
                self.goes_on()
            }
            _ => Ok(()),
        }
    }

    /// Whether more can be kept: so of many pieces of work no other one begins on a full disk, and it is said once.
    pub fn goes_on(&self) -> Result<(), String> {
        if self.full.load(Ordering::Relaxed) { Err(crate::output::full(&self.dir, 0, None)) } else { Ok(()) }
    }

    /// Bytes in the folder that are for one of `these`, and those that are for another version or another copy of the game.
    #[must_use]
    pub fn sizes(dir: &Path, these: &[&Cache]) -> (u64, u64) {
        let keys: Vec<String> = these.iter().map(|c| format!("{:016x}", c.key)).collect();
        let mut sums = (0, 0);
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let Some((key, _)) = kind(&name).filter(|k| !k.1.ends_with(".new")) else { continue };
            let size = e.metadata().map_or(0, |m| m.len());
            if keys.iter().any(|k| k == key) { sums.0 += size } else { sums.1 += size }
        }
        sums
    }

    fn part(&self, name: &str) -> PathBuf {
        self.dir.join(format!("{:016x}-{:016x}.part", hash(name.as_bytes()), self.key))
    }

    fn read(&self, file: &Path) -> Option<Vec<u8>> {
        let d = std::fs::read(file).ok()?;
        let (head, body) = d.split_at_checked(HEADER)?;
        let number = |at: usize| u64::from_le_bytes(head[at..at + 8].try_into().unwrap());
        if &head[..8] != MAGIC || number(8) != self.key || number(16) != hash(body) {
            return None;
        }
        Some(body.to_vec())
    }

    /// Written under another name first, so that a run cut short leaves no half of a room.
    fn write(&self, file: &Path, body: &[u8]) -> std::io::Result<()> {
        #[cfg(test)]
        if SIMULATE_FULL.with(|full| full.get()) {
            return Err(std::io::Error::new(std::io::ErrorKind::StorageFull, "simulated full disk"));
        }
        if file.exists() && !ours_entry(&file) {
            return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "a file that is not a cache entry is in the way"));
        }
        let pid = std::process::id();
        for add in 0..1000u32 {
            let part = file.with_extension(format!("{}.new", pid.wrapping_add(add)));
            match std::fs::OpenOptions::new().write(true).create_new(true).open(&part) {
                Ok(mut f) => {
                    let mut result = Ok(());
                    for d in [&MAGIC[..], &self.key.to_le_bytes(), &hash(body).to_le_bytes(), body] {
                        if let Err(e) = f.write_all(d) {
                            result = Err(e);
                            break;
                        }
                    }
                    if result.is_ok() {
                        result = f.sync_all();
                    }
                    drop(f);
                    if result.is_ok() {
                        result = std::fs::rename(&part, file);
                    }
                    if result.is_err() {
                        let _ = std::fs::remove_file(&part);
                    }
                    return result;
                }
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e),
            }
        }
        Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "no free cache temporary name"))
    }
}

/// The folder to keep things in: one beside the image, or the one the player chose. If that holds other things, one of our own in it:
/// for the player is told that they can delete the folder. So it is when the image itself is made in there.
pub fn place(chosen: Option<&Path>, out: &Path) -> PathBuf {
    let Some(dir) = chosen else { return out.with_file_name(FOLDER) };
    if crate::find::inside(out, dir) { return dir.join(FOLDER) }
    let names: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    let noted = || std::fs::read(dir.join("READ ME.txt")).is_ok_and(|d| d.starts_with(NOTE.lines().next().unwrap_or(NOTE).as_bytes()));
    let ours = || {
        names.iter().any(|n| {
            kind(n).is_some_and(|(_, kind)| !kind.ends_with(".new")) && std::fs::File::open(dir.join(n)).is_ok_and(|mut f| {
                let mut head = [0u8; 8];
                f.read_exact(&mut head).is_ok() && &head == MAGIC
            })
        })
    };
    if names.is_empty() || noted() || ours() { dir.to_path_buf() } else { dir.join(FOLDER) }
}

/// Whether a file under an entry's name in our cache folder is ours: its first bytes match our magic,
/// or it is empty or holds a prefix of our magic from a write cut short before the magic was whole.
fn ours_entry(file: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(file) else { return false };
    if !meta.is_file() {
        return false;
    }
    if meta.len() == 0 {
        return true;
    }
    let n = (meta.len() as usize).min(MAGIC.len());
    let mut head = [0u8; 8];
    std::fs::File::open(file).and_then(|mut f| f.read_exact(&mut head[..n])).is_ok() && MAGIC.starts_with(&head[..n])
}

/// What stands behind the two numbers in a name that we give to a file, and the second number: it says what the file was made from.
fn kind(name: &str) -> Option<(&str, &str)> {
    let (id, (key, kind)) = name.split_once('-').and_then(|(id, rest)| Some((id, rest.split_once('.')?)))?;
    let number = |s: &str| s.bytes().all(|b| b.is_ascii_hexdigit());
    let half = || kind.strip_suffix(".new").is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()));
    (matches!(id.len(), 8 | 16) && key.len() == 16 && number(id) && number(key) && (matches!(kind, "room" | "part") || half())).then_some((key, kind))
}

/// Holds the folder for this run, until it is dropped or the program ends in whatever way, and takes away what a run cut short left there.
pub fn hold(dir: &Path) -> Result<Option<std::fs::File>, String> {
    let Ok(f) = std::fs::File::options().create(true).truncate(false).write(true).open(dir.join("in use")) else { return Ok(None) };
    match f.try_lock() {
        Err(std::fs::TryLockError::WouldBlock) => {
            return Err(format!("fnvps2 is already at work with the folder {}.\nLet it finish in its own window, or close that window first: what is ready is kept.", dir.display()));
        }
        Err(std::fs::TryLockError::Error(_)) => return Ok(None), // some network drives cannot do this
        Ok(()) => {}
    }
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        let old_part = kind(&name).is_some_and(|k| k.1.ends_with(".new"));
        let ours = std::fs::File::open(e.path()).is_ok_and(|mut f| {
            let mut head = [0u8; 8];
            f.read_exact(&mut head).is_ok() && &head == MAGIC
        });
        if old_part && ours { let _ = std::fs::remove_file(e.path()); }
    }
    Ok(Some(f))
}

/// Creates `dir` if needed, acquires the folder lock before probing or writing `READ ME.txt`, and opens each cache description.
pub fn open_held(dir: &Path, descriptions: &[&str]) -> Result<(Option<std::fs::File>, Vec<Cache>), String> {
    std::fs::create_dir_all(dir).map_err(|e| crate::output::trouble(&e, dir, 0))?;
    let held = hold(dir)?;
    let mut caches = Vec::with_capacity(descriptions.len());
    for desc in descriptions {
        caches.push(Cache::open(dir, desc).map_err(|e| crate::output::trouble(&e, dir, 0))?);
    }
    Ok((held, caches))
}

/// FNV-1a.
pub fn hash(d: &[u8]) -> u64 {
    d.iter().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;
    use convert::Options;

    #[test]
    fn the_key_follows_all_that_matters() {
        let f = Folder::new("key");
        let data = f.path("Data");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(data.join("FalloutNV.esm"), b"one").unwrap();
        let say = || describe(&f.path(""), &Options::default(), "v1");
        let first = say();
        assert_eq!(first, say());
        for other in ["notes.txt", "SomeMod.esp", "SomeMod.bsa"] {
            std::fs::write(data.join(other), b"x").unwrap();
        }
        assert_eq!(first, say(), "files that are not used");
        std::fs::create_dir_all(data.join("Textures/clay")).unwrap();
        assert_eq!(first, say(), "a folder with nothing in it");
        std::fs::write(data.join("Textures/clay/pot.dds"), b"x").unwrap();
        let modded = say();
        assert_ne!(first, modded, "a picture that replaces the game's");
        std::fs::write(data.join("Textures/clay/pot.dds"), b"xy").unwrap();
        assert_ne!(modded, say(), "another picture in its place");
        std::fs::remove_dir_all(data.join("Textures")).unwrap();
        assert_eq!(first, say());
        std::fs::create_dir_all(data.join("Sound/voice")).unwrap();
        std::fs::write(data.join("Sound/voice/line.ogg"), b"x").unwrap();
        assert_ne!(first, say(), "a voice that replaces the game's");
        std::fs::remove_dir_all(data.join("Sound")).unwrap();
        assert_eq!(first, say());
        assert_ne!(first, describe(&f.path(""), &Options::default(), "v2"));
        assert_ne!(first, describe(&f.path(""), &Options { budget: 1, ..Options::default() }, "v1"));
        std::fs::write(data.join("Fallout - Meshes.bsa"), b"x").unwrap();
        let second = say();
        assert_ne!(first, second);
        let f = std::fs::File::options().write(true).open(data.join("FalloutNV.esm")).unwrap();
        f.set_modified(UNIX_EPOCH + std::time::Duration::from_secs(5)).unwrap();
        assert_ne!(second, say());
    }

    #[test]
    fn the_description_does_not_name_the_folder_or_the_order_of_files() {
        let f = Folder::new("describe-order");
        let make = |at: &Path, reverse: bool| {
            let data = at.join("Data");
            std::fs::create_dir_all(data.join("Textures/clay")).unwrap();
            let mut files = vec![("FalloutNV.esm", b"one".as_slice()), ("Fallout - Meshes.bsa", b"two".as_slice()), ("Textures/clay/a.dds", b"aa".as_slice()), ("Textures/clay/b.dds", b"bb".as_slice())];
            if reverse { files.reverse(); }
            let at = UNIX_EPOCH + std::time::Duration::from_secs(12345);
            for (name, body) in files {
                let p = data.join(name);
                std::fs::write(&p, body).unwrap();
                let f = std::fs::File::options().write(true).open(&p).unwrap();
                f.set_modified(at).unwrap();
            }
        };
        let (a, b) = (f.path("one"), f.path("a much longer folder name"));
        make(&a, false);
        make(&b, true);
        assert_eq!(describe(&a, &Options::default(), "v1"), describe(&b, &Options::default(), "v1"));
    }

    /// Every crate of ours that the land needs is in its key; of `gamedata` the part that it is built with (`cargo check -p outdoors`).
    #[test]
    fn the_key_of_the_land_names_all_that_it_is_made_with() {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let (mut all, mut next) = (std::collections::BTreeSet::new(), vec!["outdoors".to_string()]);
        while let Some(name) = next.pop() {
            if name == "gamedata" || !all.insert(name.clone()) {
                continue;
            }
            let text = std::fs::read_to_string(crates.join(&name).join("Cargo.toml")).unwrap();
            let needs = text.split("[dependencies]").nth(1).unwrap_or("").split("\n[").next().unwrap();
            next.extend(needs.lines().filter_map(|l| Some(l.split_once("path = \"../")?.1.split('"').next()?.to_string())));
            if name == "outdoors" || name == "convert" {
                assert!(needs.contains("gamedata\", default-features = false"), "{name} would be built with the story");
            }
        }
        assert_eq!(all.into_iter().collect::<Vec<_>>().join(" "), env!("GROUND_OF"));
        assert_ne!(ground(), converter());
        // `things.rs` is left out of the number, so nothing of these may use it.
        let mut looked = 0;
        for name in env!("GROUND_OF").split(' ') {
            for f in std::fs::read_dir(crates.join(name).join("src")).unwrap().flatten().map(|f| f.path()).filter(|f| f.is_file() && !f.ends_with("things.rs")) {
                let text = std::fs::read_to_string(&f).unwrap();
                assert!(!text.contains("things::"), "{} uses what is not in the key", f.display());
                looked += 1;
            }
        }
        assert!(looked > 10, "{looked}");
        // What makes the land as it is drawn is left out as well: of all that is in the key only the tool's own main file and tests use it.
        let pieces = std::fs::read_to_string(crates.join("outdoors/src/pieces.rs")).unwrap();
        assert!(crates.join("outdoors/src/pieces/shared.rs").is_file() && crates.join("outdoors/src/walk.rs").is_file());
        let others = std::fs::read_dir(crates.join("outdoors/src")).unwrap().flatten().map(|f| f.path()).filter(|f| f.is_file() && !["main.rs", "walk.rs", "pieces.rs"].iter().any(|n| f.ends_with(n)));
        for text in others.map(|f| std::fs::read_to_string(f).unwrap()).chain([pieces.split("#[cfg(test)]\nmod tests").next().unwrap().to_string()]) {
            assert!(!text.contains("shared::") && !text.contains("walk::"), "the old land uses what is not in its key");
        }
        assert!(terrain() != ground() && terrain() != converter());
    }

    /// A newer library or compiler may make other bytes of the same sources.
    #[test]
    fn what_is_kept_knows_the_libraries_and_the_compiler() {
        use crate::sources;
        let lock = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../Cargo.lock")).unwrap();
        let now = sources::made_with(&lock, env!("COMPILER"));
        assert!(env!("COMPILER").starts_with("rustc ") && [converter(), ground(), terrain()].iter().all(|k| k.contains(&now)), "{now}: {} {} {}", converter(), ground(), terrain());
        let text = String::from_utf8(lock.clone()).unwrap();
        let newer = text.replacen("version = \"", "version = \"9", 1);
        assert!(newer != text && sources::made_with(newer.as_bytes(), env!("COMPILER")) != now);
        assert_ne!(sources::made_with(&lock, "rustc 1.0.0"), now);
        assert_eq!(sources::made_with(text.replace('\r', "").replace('\n', "\r\n").as_bytes(), env!("COMPILER")), now, "git may add line ends");
    }

    #[test]
    fn only_one_run_works_in_a_folder() {
        let f = Folder::new("hold");
        let dir = f.path("kept");
        let one = Cache::open(&dir, "a").unwrap();
        one.put_part("a kiln", b"hot").unwrap();
        let left = dir.join("00000001-00000000000000ab.4242.new");
        std::fs::write(&left, [&MAGIC[..], b"half"].concat()).unwrap();
        let held = hold(&dir).unwrap();
        assert!(held.is_some() && !left.exists(), "what a run cut short left is gone");
        assert!(hold(&dir).unwrap_err().contains("already at work"));
        drop(held);
        assert!(hold(&dir).unwrap().is_some() && one.get_part("a kiln").is_some());
    }

    /// Who names for the cache the folder where the image is made would be told to delete their image with it.
    #[test]
    fn the_folder_that_may_be_deleted_does_not_hold_the_image() {
        let f = Folder::new("with-the-image");
        for (disc, image) in [("new", "a.iso"), ("deeper", "more/a.iso")] {
            let (again, disc) = (f.path(format!("other/../{disc}")), f.path(disc));
            let image = disc.join(image);
            // The first time the folder is new and empty; then the image lies there, and what was converted.
            std::fs::create_dir_all(&disc).unwrap();
            for named in [&disc, &again, &disc] {
                let dir = place(Some(named), &image);
                assert_eq!(dir, named.join(FOLDER));
                Cache::open(&dir, "a").unwrap().put_part("a kiln", b"hot").unwrap();
                std::fs::create_dir_all(image.parent().unwrap()).unwrap();
                std::fs::write(&image, b"an image").unwrap();
            }
        }
        // Beside the image it is the folder itself, also for the next run.
        let own = f.path("own");
        assert_eq!(place(Some(&own), &f.path("a.iso")), own);
        // One of ours from before, with an image put into it later.
        Cache::open(&own, "a").unwrap();
        assert_eq!(place(Some(&own), &own.join("b.iso")), own.join(FOLDER));
    }

    /// The player may name a folder that holds other things: nothing of them is taken away, counted, or in the folder that they are told to delete.
    #[test]
    fn what_is_not_ours_stays_in_a_folder_that_the_player_chose() {
        let f = Folder::new("chosen");
        let (chosen, image) = (f.path("Backup"), f.path("a.iso"));
        std::fs::create_dir_all(&chosen).unwrap();
        let theirs = ["letter.new", "2026.new", "holiday-film.mkv.part", "a-b.4242.new", "READ ME.txt"];
        for n in theirs { std::fs::write(chosen.join(n), b"theirs").unwrap(); }
        for _ in 0..2 {
            let dir = place(Some(&chosen), &image);
            let cache = Cache::open(&dir, "a").unwrap();
            cache.put_part("a kiln", b"hot").unwrap();
            drop(hold(&dir).unwrap());
            for n in theirs { assert_eq!(std::fs::read(chosen.join(n)).ok().as_deref(), Some(&b"theirs"[..]), "{n}"); }
            assert_eq!(dir, chosen.join(FOLDER), "a folder that may be deleted holds nothing else");
        }
        // The same names in a folder of ours: whoever put them there may want them back.
        let dir = place(None, &image);
        assert_eq!(dir, f.path(FOLDER));
        let cache = Cache::open(&dir, "a").unwrap();
        for n in &theirs[..4] { std::fs::write(dir.join(n), b"theirs").unwrap(); }
        drop(hold(&dir).unwrap());
        for n in &theirs[..4] { assert!(dir.join(n).exists(), "{n}"); }
        assert_eq!(Cache::sizes(&dir, &[&cache]), (0, 0));
        // A new one, an empty one and one that was used before are taken as they are.
        let own = f.path("own");
        assert_eq!(place(Some(&own), &image), own);
        std::fs::create_dir_all(&own).unwrap();
        assert_eq!(place(Some(&own), &image), own);
        let cache = Cache::open(&own, "a").unwrap();
        assert_eq!(place(Some(&own), &image), own, "by its note");
        cache.put_part("a kiln", b"hot").unwrap();
        std::fs::remove_file(own.join("READ ME.txt")).unwrap();
        assert_eq!(place(Some(&own), &image), own, "by its files");
    }

    /// A write that reports a full disk ends the work.
    #[test]
    fn a_full_disk_ends_the_work() {
        let f = Folder::new("full");
        let cache = Cache::open(&f.path("kept"), "a").unwrap();
        assert_eq!(cache.goes_on(), Ok(()));
        SIMULATE_FULL.with(|full| full.set(true));
        let e = cache.keep_part("land", &[1; 1 << 16]).unwrap_err();
        SIMULATE_FULL.with(|full| full.set(false));
        assert_eq!(cache.goes_on(), Err(e.clone()), "nothing else begins");
        assert!(e.contains("disk is full") && e.contains("already converted is kept"), "{e}");
        assert_eq!(cache.keep_part("land", b"hot"), Ok(()));
        // Anything else is no reason to stop: it is only made again.
        std::fs::remove_dir_all(f.path("kept")).unwrap();
        assert_eq!(cache.keep_part("land", b"hot"), Ok(()));
    }

    #[test]
    fn what_another_version_left_is_counted() {
        let f = Folder::new("others");
        let (old, new) = (Cache::open(&f.path("kept"), "0.0.1").unwrap(), Cache::open(&f.path("kept"), "0.1.0").unwrap());
        old.put_part("land", &[1; 1000]).unwrap();
        new.put_part("land", &[1; 100]).unwrap();
        let head = HEADER as u64;
        assert_eq!(Cache::sizes(&f.path("kept"), &[&new]), (100 + head, 1000 + head));
        assert_eq!(Cache::sizes(&f.path("kept"), &[&new, &old]), (1100 + 2 * head, 0));
    }

    #[test]
    fn files_of_others_are_kept_and_not_taken_for_cache() {
        let f = Folder::new("cache-strangers");
        let chosen = f.path("chosen");
        std::fs::create_dir_all(&chosen).unwrap();
        let image = f.path("a.iso");
        let fake_room = chosen.join("12345678-0123456789abcdef.room");
        std::fs::write(&fake_room, b"theirs").unwrap();
        assert_eq!(place(Some(&chosen), &image), chosen.join(FOLDER), "not ours by its name alone");

        let own = f.path("own");
        Cache::open(&own, "a").unwrap();
        let new_sentinel = own.join("12345678-0123456789abcdef.42.new");
        std::fs::write(&new_sentinel, b"theirs").unwrap();
        let probe_sentinel = own.join(format!("00000000-0000000000000000.{}.new", std::process::id()));
        std::fs::write(&probe_sentinel, b"theirs").unwrap();
        let cache = Cache::open(&own, "a").unwrap();
        let mut room = roomtool::pottery::build(1).rounded();
        room.id = 77;
        let target = cache.file(77);
        std::fs::write(&target, b"theirs and not ours").unwrap();
        assert!(cache.put(&room).is_err(), "must not overwrite a file that begins with another program's bytes");
        drop(hold(&own).unwrap());
        for p in [&fake_room, &new_sentinel, &probe_sentinel] {
            assert_eq!(std::fs::read(p).unwrap(), b"theirs", "{} was touched", p.display());
        }
        assert_eq!(std::fs::read(&target).unwrap(), b"theirs and not ours", "{} was touched", target.display());
    }

    #[test]
    fn only_whole_rooms_come_back() {
        let f = Folder::new("cache");
        let mut room = roomtool::pottery::build(1).rounded();
        room.id = 77;
        let cache = Cache::open(&f.path("kept"), "a").unwrap();
        assert_eq!(cache.get(77), None);
        cache.put(&room).unwrap();
        assert_eq!(cache.get(77), Some(room.clone()));
        assert_eq!(Cache::open(&f.path("kept"), "b").unwrap().get(77), None);
        let file = cache.file(77);
        let good = std::fs::read(&file).unwrap();
        let mut changed = good.clone();
        changed[good.len() / 2] ^= 1;
        for bad in [&changed[..], &good[..good.len() - 1], &good[..10], &[]] {
            std::fs::write(&file, bad).unwrap();
            assert_eq!(cache.get(77), None);
            cache.put(&room).unwrap();
            assert_eq!(cache.get(77), Some(room.clone()), "a damaged entry of ours is healed by the next run");
            assert_eq!(std::fs::read(&file).unwrap(), good);
        }
        std::fs::remove_file(&file).unwrap();
        cache.put(&room).unwrap();
        assert_eq!(cache.get(77), Some(room));
        assert_eq!(std::fs::read_dir(f.path("kept")).unwrap().count(), 2, "nothing half written is left");
        cache.put_part("a kiln", b"hot").unwrap();
        assert_eq!((cache.get_part("a kiln"), cache.get_part("a mill")), (Some(b"hot".to_vec()), None));
        assert_eq!(Cache::open(&f.path("kept"), "b").unwrap().get_part("a kiln"), None);
    }

    /// Every damage of an entry of ours heals on the next run, and the run after that takes it from the cache.
    #[test]
    fn damaged_entries_heal_by_themselves() {
        let f = Folder::new("cache-heal");
        let dir = f.path("kept");
        let mut room = roomtool::pottery::build(1).rounded();
        room.id = 77;
        let cache = Cache::open(&dir, "a").unwrap();
        cache.put(&room).unwrap();
        let file = cache.file(77);
        let good = std::fs::read(&file).unwrap();
        // Cut short at each byte of its head and a little behind it, then at a hundred places in the rest.
        let near = 2 * HEADER;
        let cuts = (0..near).chain((near..good.len()).step_by(good.len() / 100)).chain([good.len() - 1]);
        let mut damages: Vec<Vec<u8>> = cuts.map(|cut| good[..cut].to_vec()).collect();
        damages.push(Vec::new());
        for at in [8, 16, HEADER, good.len() / 2, good.len() - 1] {
            let mut bad = good.clone();
            bad[at] ^= 1;
            damages.push(bad);
        }
        for (i, bad) in damages.iter().enumerate() {
            std::fs::write(&file, bad).unwrap();
            assert_eq!(cache.get(77), None, "damage {i} was taken for a whole entry");
            cache.put(&room).unwrap();
            assert_eq!(std::fs::read(&file).unwrap(), good, "damage {i} was not replaced whole");
            let second = Cache::open(&dir, "a").unwrap();
            assert_eq!(second.get(77), Some(room.clone()), "damage {i} was not taken from the cache by the next run");
        }
        let mut other_beginning = good.clone();
        other_beginning[0] ^= 1;
        std::fs::write(&file, &other_beginning).unwrap();
        assert!(cache.put(&room).is_err(), "a file that does not begin with our magic is left alone");
        assert_eq!(std::fs::read(&file).unwrap(), other_beginning);
    }

    /// 59.8: a short file of another program under a cache entry name is never overwritten.
    #[test]
    fn short_file_of_another_program_is_not_overwritten_by_cache() {
        let f = Folder::new("short-stranger");
        let cache = Cache::open(&f.path("kept"), "a").unwrap();
        let mut room = roomtool::pottery::build(1).rounded();
        room.id = 77;
        let room_file = cache.file(77);
        let part_file = cache.part("kiln");
        std::fs::write(&room_file, b"theirs").unwrap();
        std::fs::write(&part_file, b"x").unwrap();
        assert!(cache.put(&room).is_err(), "must not overwrite a short stranger room file");
        assert!(cache.put_part("kiln", b"hot").is_err(), "must not overwrite a 1-byte stranger part file");
        assert_eq!(std::fs::read(&room_file).unwrap(), b"theirs");
        assert_eq!(std::fs::read(&part_file).unwrap(), b"x");
    }

    /// 59.8: a second run on a held cache folder is refused before probing or writing READ ME.txt.
    #[test]
    fn a_second_run_is_refused_without_touching_a_held_cache_folder() {
        let f = Folder::new("open-held");
        let dir = f.path("kept");
        std::fs::create_dir_all(&dir).unwrap();
        let held = hold(&dir).unwrap();
        assert!(held.is_some());
        let err = open_held(&dir, &["a"]).err().expect("a second run on a held folder must be refused");
        assert!(err.contains("already at work"), "{err}");
        assert!(!dir.join("READ ME.txt").exists(), "a refused run must not write READ ME.txt");
        let has_new = std::fs::read_dir(&dir).unwrap().flatten().any(|e| e.file_name().to_string_lossy().ends_with(".new"));
        assert!(!has_new, "a refused run must not leave probe files");
        drop(held);
        let (held2, caches) = open_held(&dir, &["a"]).unwrap();
        assert!(held2.is_some() && caches.len() == 1);
        assert!(dir.join("READ ME.txt").exists());
    }
}
