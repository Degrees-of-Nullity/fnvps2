//! Finds and checks the player's copy of the game. Everything here only reads.

use crate::system::Hive;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};

const MASTER: &str = "FalloutNV.esm";
/// Without these there is nothing to show.
const ARCHIVES: [&str; 6] = ["Fallout - Meshes.bsa", "Fallout - Misc.bsa", "Fallout - Sound.bsa", "Fallout - Textures.bsa", "Fallout - Textures2.bsa", "Fallout - Voices1.bsa"];
/// Steam's number of the game, and of the edition for some countries.
const STEAM_IDS: [u32; 2] = [22380, 22490];
const GOG_IDS: [&str; 2] = ["1454587428", "1312824873"];

/// Resolves `.` and `..` against the current folder without turning the path into a verbatim `\\?\` path.
fn clean(path: &Path) -> PathBuf {
    let mut at = PathBuf::new();
    for part in std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()).components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir => {
                if at.parent().is_some() {
                    at.pop();
                }
            }
            other => at.push(other),
        }
    }
    at
}

/// The game folder if `path` is it, its Data folder, a file in it, or a folder with it one level
/// further down (as some shops lay it out).
pub fn root(path: &Path) -> Option<PathBuf> {
    let full = clean(path);
    let is = |p: &Path| p.join("Data").join(MASTER).is_file();
    let up = full.ancestors().take(3).find(|p| is(p)).map(Path::to_path_buf);
    let below = || {
        let mut all: Vec<PathBuf> = std::fs::read_dir(&full).ok()?.flatten().map(|e| e.path()).filter(|p| is(p)).collect();
        all.sort();
        // English first, where there is a folder for each language.
        let english = all.iter().position(|p| p.to_string_lossy().ends_with("English")).unwrap_or(0);
        (!all.is_empty()).then(|| all.swap_remove(english))
    };
    up.or_else(below)
}

/// The game folder that `path` stands for, or what is wrong, in words for the player.
pub fn check(path: &Path) -> Result<PathBuf, String> {
    let shown = path.display();
    if !path.exists() {
        return Err(format!("There is no folder {shown}.\nCheck the spelling. In a command, put quotation marks around a path with spaces."));
    }
    let Some(root) = root(path) else {
        if !path.is_dir() {
            return Err(format!("The path {shown} is a file, not a folder.\nGive the folder that has FalloutNV.exe and a folder named Data in it."));
        }
        if let Err(e) = std::fs::read_dir(path) {
            return Err(format!("The folder {shown} cannot be read: {}.\nCheck its permissions, or choose a folder that you are allowed to read.", crate::system::io_words(&e)));
        }
        if path.join("ModOrganizer.exe").is_file() || path.join("ModOrganizer.ini").is_file() {
            let game = std::fs::read_to_string(path.join("ModOrganizer.ini")).ok().and_then(|t| organizer_game(&t));
            let there = game.map(|g| format!("\nIts settings name this game folder: {g}")).unwrap_or_default();
            return Err(format!("{shown} is the folder of Mod Organizer, not of the game.\nGive the folder that has FalloutNV.exe in it.{there}"));
        }
        if path.join("vortex.deployment.json").is_file() || path.join("__vortex_staging_folder").exists() {
            return Err(format!("{shown} is a folder of the Vortex mod manager, not of the game.\nGive the folder that has FalloutNV.exe in it."));
        }
        if path.join("Data").is_dir() && !path.join("FalloutNV.exe").is_file() {
            return Err(format!("{shown} is the folder of another game, or Data\\{MASTER} is missing in it.\nGive the folder that has FalloutNV.exe in it."));
        }
        if path.join("FalloutNV.exe").is_file() {
            return Err(format!("The file Data\\{MASTER} is missing in {shown}.\nThe game cannot be read without it. In Steam: right-click the game, Properties, Installed Files, Verify integrity. In GOG Galaxy: Manage installation, Verify / Repair."));
        }
        return Err(format!("Fallout: New Vegas is not in {shown}.\nGive the folder that has FalloutNV.exe and a folder named Data in it."));
    };
    let data = root.join("Data");
    let size = |n: &str| std::fs::metadata(data.join(n)).ok().filter(|m| m.is_file()).map_or(0, |m| m.len());
    let missing: Vec<&str> = ARCHIVES.into_iter().filter(|n| size(n) == 0).collect();
    if !missing.is_empty() {
        return Err(format!("The game in {} is not complete. Missing in its Data folder:\n  {}\nLet Steam or GOG Galaxy verify and repair the game, then try again.", root.display(), missing.join("\n  ")));
    }
    for name in std::iter::once(MASTER).chain(ARCHIVES) {
        let whole = if name == MASTER { whole_master(&data.join(name)) } else { whole_archive(&data.join(name)) };
        match whole {
            Ok(true) => {}
            Err(e) if e.kind() != std::io::ErrorKind::UnexpectedEof => {
                return Err(format!("The file Data\\{name} in {} cannot be read: {}.\nIf the game or a mod manager is running, close it and try again, and check that you are allowed to read the file.", root.display(), crate::system::io_words(&e)));
            }
            _ => return Err(format!("The file Data\\{name} in {} is damaged or not all there. Let Steam or GOG Galaxy verify and repair the game, then try again.", root.display())),
        }
    }
    Ok(root)
}

fn number(d: &[u8], at: usize) -> u64 {
    d.get(at..at + 4).map_or(0, |b| {
        let mut w = [0u8; 4];
        w.copy_from_slice(b);
        u64::from(u32::from_le_bytes(w))
    })
}

/// Whether the groups of records fill the file to its last byte. Reads the head of each only.
fn whole_master(file: &Path) -> std::io::Result<bool> {
    const HEAD: u64 = 24;
    let mut f = std::fs::File::open(file)?;
    let (all, mut at, mut head) = (f.metadata()?.len(), 0, [0; HEAD as usize]);
    while at < all {
        f.seek(SeekFrom::Start(at))?;
        f.read_exact(&mut head)?;
        // A group's size counts its head, a record's does not.
        at += match &head[..4] {
            b"TES4" if at == 0 => HEAD + number(&head, 4),
            b"GRUP" if at > 0 && number(&head, 4) >= HEAD => number(&head, 4),
            _ => return Ok(false),
        };
    }
    Ok(at == all && all > 0)
}

/// Whether every file in an archive ends before the archive does. Reads its list only.
fn whole_archive(file: &Path) -> std::io::Result<bool> {
    const HEAD: usize = 36;
    let mut f = std::fs::File::open(file)?;
    let (all, mut head) = (f.metadata()?.len(), [0; HEAD]);
    f.read_exact(&mut head)?;
    let (folders, files, names) = (number(&head, 16), number(&head, 20), number(&head, 24));
    let named = head[12] & 1 != 0; // the name of each folder stands before its files, behind a byte that says how long it is
    let records = 16u64.checked_mul(folders.checked_add(files).unwrap_or(u64::MAX));
    let list = records.and_then(|r| {
        if named { names.checked_add(folders).and_then(|n| r.checked_add(n)) } else { Some(r) }
    });
    let Some(list) = list else { return Ok(false) };
    if !head.starts_with(b"BSA\0") || (HEAD as u64).checked_add(list).is_none_or(|end| end > all) { return Ok(false) }
    let Ok(list) = usize::try_from(list) else { return Ok(false) };
    let mut d = vec![0; list];
    f.read_exact(&mut d)?;
    let (folders, files, names) = (folders as usize, files as usize, names as usize);
    if folders > list / 16 || folders.checked_mul(16).is_none() { return Ok(false) }
    let records = folders * 16;
    let data_start = HEAD as u64 + list as u64;
    let (mut at, mut seen_files, mut seen_names) = (records, 0usize, 0usize);
    for i in 0..folders {
        if named {
            let Some(&len) = d.get(at) else { return Ok(false) };
            let len = usize::from(len);
            let Some(next) = at.checked_add(1 + len) else { return Ok(false) };
            if next > list { return Ok(false) }
            seen_names = seen_names.saturating_add(len);
            at = next;
        }
        let count = number(&d, 16 * i + 8);
        let Ok(count) = usize::try_from(count) else { return Ok(false) };
        if count > (list - at) / 16 || count > files.saturating_sub(seen_files) { return Ok(false) }
        for _ in 0..count {
            let size = number(&d, at + 8) & 0x3fff_ffff;
            let offset = number(&d, at + 12);
            // The two highest bits of a size say how the file is packed; the data lies after the list.
            if offset < data_start || offset.checked_add(size).is_none_or(|end| end > all) { return Ok(false) }
            at += 16;
            seen_files += 1;
        }
    }
    Ok(at == list && seen_files == files && (!named || seen_names == names))
}

/// What the player should know about a copy with mods.
pub fn remarks(root: &Path) -> Vec<&'static str> {
    let data = root.join("Data");
    let mut all = vec![];
    let names: Vec<String> = std::fs::read_dir(&data).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    let plugin = |n: &str| n.to_ascii_lowercase().ends_with(".esm") || n.to_ascii_lowercase().ends_with(".esp");
    if names.iter().any(|n| plugin(n) && !gamedata::is_plugin(n)) {
        all.push("There are mods in the Data folder. Their plugins are not used.");
    }
    if names.iter().any(|n| n.eq_ignore_ascii_case("textures") || n.eq_ignore_ascii_case("meshes")) {
        all.push("Loose textures or models in the Data folder replace the game's own, as they do in the game. If the result looks wrong, try with a game without mods.");
    }
    if root.join("nvse_loader.exe").is_file() && all.is_empty() {
        all.push("Mods that a mod manager keeps in folders of its own are not used.");
    }
    all
}

/// Where the shops say the game is; only folders that hold it, each once.
pub fn installed(registry: &dyn Fn(Hive, &str, &str) -> Option<String>) -> Vec<PathBuf> {
    let machine = |key: &str, value: &str| {
        // A 32-bit installer's keys are in WOW6432Node.
        ["SOFTWARE\\WOW6432Node\\", "SOFTWARE\\"].iter().find_map(|s| registry(Hive::Machine, &format!("{s}{key}"), value))
    };
    let mut places: Vec<PathBuf> = vec![];
    let steam = [registry(Hive::User, "Software\\Valve\\Steam", "SteamPath"), machine("Valve\\Steam", "InstallPath")];
    for steam in steam.into_iter().flatten() {
        places.extend(steam_games(Path::new(&steam)));
    }
    places.extend(GOG_IDS.iter().filter_map(|id| machine(&format!("GOG.com\\Games\\{id}"), "path")).map(PathBuf::from));
    places.extend(machine("Bethesda Softworks\\FalloutNV", "Installed Path").map(PathBuf::from));
    let (mut seen, mut found) = (vec![], vec![]);
    for root in places.iter().filter_map(|p| root(p)) {
        let same = root.canonicalize().unwrap_or_else(|_| root.clone());
        if !seen.contains(&same) {
            seen.push(same);
            found.push(root);
        }
    }
    found
}

/// Folders where Steam, installed in `steam`, may have the game.
fn steam_games(steam: &Path) -> Vec<PathBuf> {
    let mut libraries = vec![steam.to_path_buf()];
    for list in ["steamapps/libraryfolders.vdf", "config/libraryfolders.vdf"] {
        let text = std::fs::read(steam.join(list)).unwrap_or_default();
        libraries.extend(libraries_in(&String::from_utf8_lossy(&text)));
    }
    let mut games = vec![];
    for apps in libraries.iter().map(|l| l.join("steamapps")) {
        for id in STEAM_IDS {
            let text = std::fs::read(apps.join(format!("appmanifest_{id}.acf"))).unwrap_or_default();
            let pairs = pairs(&String::from_utf8_lossy(&text));
            games.extend(pairs.into_iter().filter(|(k, _)| k.eq_ignore_ascii_case("installdir")).map(|(_, v)| apps.join("common").join(v)));
        }
        games.push(apps.join("common").join("Fallout New Vegas"));
    }
    games
}

/// The folders in a `libraryfolders.vdf`: `"path" "D:\\Games"`, in old ones `"1" "D:\\Games"`.
fn libraries_in(vdf: &str) -> Vec<PathBuf> {
    let named = |k: &str| k.eq_ignore_ascii_case("path") || (!k.is_empty() && k.bytes().all(|b| b.is_ascii_digit()));
    // The numbers of the games in a library look like the old form, but have no path.
    pairs(vdf).into_iter().filter(|(k, v)| named(k) && v.contains(['\\', '/'])).map(|(_, v)| PathBuf::from(v)).collect()
}

/// Every key with a text in Valve's format, whatever block it is in.
fn pairs(vdf: &str) -> Vec<(String, String)> {
    let (mut out, mut key) = (vec![], None);
    let mut it = vdf.chars().peekable();
    while let Some(c) = it.next() {
        match c {
            '/' if it.peek() == Some(&'/') => {
                for next in it.by_ref() {
                    if next == '\n' {
                        break;
                    }
                }
            }
            '{' | '}' => key = None,
            '"' => {
                let mut text = String::new();
                while let Some(c) = it.next().filter(|c| *c != '"') {
                    text.push(if c == '\\' { it.next().unwrap_or(c) } else { c });
                }
                match key.take() {
                    Some(k) => out.push((k, text)),
                    None => key = Some(text),
                }
            }
            _ => {}
        }
    }
    out
}

/// The game folder in a `ModOrganizer.ini`: `gamePath=@ByteArray(D:\\Games\\...)`.
fn organizer_game(ini: &str) -> Option<String> {
    let value = ini.lines().find_map(|l| l.trim().strip_prefix("gamePath="))?;
    let value = value.strip_prefix("@ByteArray(").and_then(|v| v.strip_suffix(')')).unwrap_or(value);
    Some(value.trim_matches('"').replace("\\\\", "\\")).filter(|v| !v.is_empty())
}

/// Whether `path`, which need not exist yet, would be in `dir`, however the two are spelled.
pub fn inside(path: &Path, dir: &Path) -> bool {
    let plain = |p: &Path| PathBuf::from(real(p).to_string_lossy().to_lowercase());
    plain(path).starts_with(plain(dir))
}

/// Where a path leads once the folders on it that are missing have been made: links are followed as far as they are there. Only Windows takes `..` out by itself.
fn real(path: &Path) -> PathBuf {
    let mut at = PathBuf::new();
    for part in std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf()).components() {
        if part == Component::ParentDir {
            at.pop();
        } else {
            at.push(part);
            at = at.canonicalize().unwrap_or(at);
        }
    }
    at
}

/// Refuses a place to write that is in the game folder `game`, or in any other copy of the game.
pub fn outside_game(path: &Path, game: Option<&Path>) -> Result<(), String> {
    let full = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    // Data can be a link to somewhere else.
    let given = game.is_some_and(|g| inside(path, g) || inside(path, &g.join("Data")));
    let another = full.ancestors().chain(real(path).ancestors()).any(|p| p.join("FalloutNV.exe").is_file() || p.join("Data").join(MASTER).is_file() || p.join(MASTER).is_file());
    if given || another {
        return Err(format!("{} is inside the game's folder. Nothing is ever written there. Choose another place, such as your Documents folder.", path.display()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Folder;

    /// A made-up game; none of the game's data is in it.
    fn game(at: &Path) {
        crate::testing::game(at);
    }

    #[test]
    fn steam_libraries_are_read_in_both_forms() {
        let new = r#""libraryfolders" { "0" { "path" "C:\\Steam" "apps" { "22380" "9876" } } "1" { "path" "D:\\Big \"Games\"" } }"#;
        assert_eq!(libraries_in(new), [Path::new("C:\\Steam"), Path::new("D:\\Big \"Games\"")]);
        assert_eq!(libraries_in(r#""LibraryFolders" { "TimeNextStatsReport" "123" "1" "E:\\Steam" }"#), [Path::new("E:\\Steam")]);
        assert!(libraries_in("\"path\" \"").is_empty());
    }

    /// 59.7: VDF comments and empty keys do not desync or add fake Steam library paths.
    #[test]
    fn steam_vdf_ignores_comments_and_empty_keys() {
        let vdf = "// \"ignored\" \"Z:\\\\Fake\"\n\"libraryfolders\" { \"\" \"Y:\\\\EmptyKey\" \"0\" { \"path\" \"C:\\\\Steam\" } }";
        assert_eq!(libraries_in(vdf), [Path::new("C:\\Steam")]);
    }

    #[test]
    fn every_shop_is_looked_at_and_each_game_named_once() {
        let f = Folder::new("shops");
        let (steam, second, gog) = (f.path("Steam"), f.path("Library"), f.path("GOG"));
        game(&second.join("steamapps/common/Renamed"));
        game(&gog);
        std::fs::create_dir_all(steam.join("steamapps")).unwrap();
        let vdf = format!("\"libraryfolders\" {{ \"1\" {{ \"path\" \"{}\" }} }}", second.display().to_string().replace('\\', "\\\\"));
        std::fs::write(steam.join("steamapps/libraryfolders.vdf"), vdf).unwrap();
        std::fs::write(second.join("steamapps/appmanifest_22380.acf"), "\"AppState\" { \"installdir\" \"Renamed\" }").unwrap();
        let registry = |hive, key: &str, value: &str| match (hive, key, value) {
            (Hive::User, "Software\\Valve\\Steam", "SteamPath") => Some(steam.display().to_string()),
            (Hive::Machine, "SOFTWARE\\WOW6432Node\\GOG.com\\Games\\1454587428", "path") => Some(gog.display().to_string()),
            (Hive::Machine, "SOFTWARE\\Bethesda Softworks\\FalloutNV", "Installed Path") => Some(format!("{}\\", gog.display())),
            _ => None,
        };
        let found = installed(&registry);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found[0].ends_with("Renamed") && found[1].ends_with("GOG"));
        assert!(installed(&|_, _, _| None).is_empty());
    }

    #[test]
    fn a_folder_near_the_game_is_understood() {
        let f = Folder::new("near");
        let shop = f.path("Epic/Fallout New Vegas");
        game(&shop.join("Fallout New Vegas German"));
        game(&shop.join("Fallout New Vegas English"));
        let right = shop.join("Fallout New Vegas English");
        std::fs::write(right.join("FalloutNV.exe"), b"").unwrap();
        for given in [right.clone(), right.join("Data"), right.join("FalloutNV.exe"), right.join("Data").join(MASTER), shop] {
            assert_eq!(check(&given).unwrap(), right, "{}", given.display());
        }
    }

    #[test]
    fn what_is_wrong_is_said() {
        let f = Folder::new("wrong");
        let says = |p: &Path, words: &str| {
            let e = check(p).unwrap_err();
            assert!(e.contains(words), "{e}");
        };
        says(&f.path("nowhere"), "no folder");
        std::fs::create_dir_all(f.path("empty")).unwrap();
        says(&f.path("empty"), "is not in");
        std::fs::create_dir_all(f.path("half/Data")).unwrap();
        says(&f.path("half"), "the folder of another game, or Data\\FalloutNV.esm is missing");
        std::fs::write(f.path("half/FalloutNV.exe"), b"MZ").unwrap();
        says(&f.path("half"), "Verify integrity");
        game(&f.path("thin"));
        std::fs::remove_file(f.path("thin/Data").join(ARCHIVES[1])).unwrap();
        says(&f.path("thin"), ARCHIVES[1]);
        // A download cut short: every length but the whole one.
        game(&f.path("cut"));
        for name in [MASTER, ARCHIVES[0]] {
            let file = f.path("cut/Data").join(name);
            let whole = std::fs::read(&file).unwrap();
            assert_eq!(check(&f.path("cut")), Ok(f.path("cut")));
            // Cut between two groups it looks whole: that is one chance in millions.
            for n in (1..whole.len()).filter(|n| name != MASTER || ![27, 56].contains(n)) {
                std::fs::write(&file, &whole[..n]).unwrap();
                says(&f.path("cut"), "not all there");
            }
            std::fs::write(&file, &whole).unwrap();
        }
        game(&f.path("bad"));
        std::fs::write(f.path("bad/Data").join(MASTER), b"<html>").unwrap();
        says(&f.path("bad"), "damaged");
        std::fs::create_dir_all(f.path("mo2")).unwrap();
        std::fs::write(f.path("mo2/ModOrganizer.ini"), "[General]\ngamePath=@ByteArray(D:\\\\Stock Game)\n").unwrap();
        says(&f.path("mo2"), "this game folder: D:\\Stock Game");
        game(&f.path("short0"));
        std::fs::write(f.path("short0/Data").join(MASTER), b"").unwrap();
        says(&f.path("short0"), "damaged");
        game(&f.path("short2"));
        std::fs::write(f.path("short2/Data").join(MASTER), b"TE").unwrap();
        says(&f.path("short2"), "damaged");
        game(&f.path("dir_bsa"));
        std::fs::remove_file(f.path("dir_bsa/Data").join(ARCHIVES[0])).unwrap();
        std::fs::create_dir_all(f.path("dir_bsa/Data").join(ARCHIVES[0])).unwrap();
        says(&f.path("dir_bsa"), ARCHIVES[0]);
    }

    #[test]
    fn mods_are_remarked() {
        let f = Folder::new("mods");
        let g = f.path("game");
        game(&g);
        std::fs::write(g.join("Data/DeadMoney.esm"), b"").unwrap();
        assert!(remarks(&g).is_empty());
        std::fs::write(g.join("nvse_loader.exe"), b"").unwrap();
        assert_eq!(remarks(&g).len(), 1);
        std::fs::write(g.join("Data/YUP.esm"), b"").unwrap();
        std::fs::create_dir_all(g.join("Data/Textures")).unwrap();
        assert_eq!(remarks(&g).len(), 2);
    }

    #[cfg(unix)]
    #[test]
    fn a_file_and_an_unreadable_folder_or_file_are_explained() {
        use std::os::unix::fs::PermissionsExt;
        let restore = |p: &Path, mode: u32| std::fs::set_permissions(p, std::fs::Permissions::from_mode(mode)).unwrap();
        let f = Folder::new("plain-errors");
        let file = f.path("plain.txt");
        std::fs::write(&file, b"hello").unwrap();
        let e = check(&file).unwrap_err();
        assert!(e.contains("is a file") && e.contains("not a folder") && e.contains("plain.txt"), "{e}");

        let closed = f.path("closed");
        crate::testing::game(&closed);
        restore(&closed, 0o000);
        let e = check(&closed).unwrap_err();
        restore(&closed, 0o755);
        assert!(e.contains("cannot be read") && e.contains("not allowed") && !e.contains("os error"), "{e}");

        crate::testing::game(&f.path("locked-data"));
        let master = f.path("locked-data").join("Data").join(MASTER);
        restore(&master, 0o000);
        let e = check(&f.path("locked-data")).unwrap_err();
        restore(&master, 0o644);
        assert!(e.contains("cannot be read") && e.contains("not allowed") && e.contains(MASTER) && !e.contains("os error"), "{e}");
    }

    #[test]
    fn a_damaged_archive_is_refused_at_once() {
        let f = Folder::new("damaged-archive");
        let g = f.path("game");
        crate::testing::game(&g);
        let p = g.join("Data").join(ARCHIVES[0]);
        let mut d = std::fs::read(&p).unwrap();
        // The folder record claims more files than the whole archive could hold.
        d[36 + 8..36 + 12].copy_from_slice(&u32::MAX.to_le_bytes());
        std::fs::write(&p, d).unwrap();
        let (send, receive) = std::sync::mpsc::channel();
        let path = p.clone();
        std::thread::spawn(move || {
            let _ = send.send(matches!(whole_archive(&path), Ok(false)));
        });
        let refused = receive.recv_timeout(std::time::Duration::from_secs(10)).expect("the damaged archive must be refused at once, not read in a loop");
        assert!(refused, "the damaged archive was not refused");
    }

    #[test]
    fn nothing_is_written_in_a_game_folder() {
        let f = Folder::new("refuse");
        let (a, b) = (f.path("Game"), f.path("Other"));
        game(&a);
        game(&b);
        let refused = |p: &Path| outside_game(p, Some(&a)).is_err();
        assert!(refused(&a.join("my.iso")));
        assert!(refused(&a.join("new/folder/my.iso")));
        assert!(refused(&f.path("x/../Game/my.iso")));
        assert!(refused(&b.join("Data/my.iso")), "another copy");
        assert!(refused(&f.path("x/../Other/my.iso")), "another copy, by a folder that is not there");
        assert!(outside_game(&b.join("my.iso"), None).is_err(), "the demo too");
        if cfg!(windows) {
            assert!(refused(&f.path("GAME/my.iso")));
        }
        assert!(!refused(&f.path("Game 2/my.iso")));
        assert!(!refused(&f.path("my.iso")));
    }
}
