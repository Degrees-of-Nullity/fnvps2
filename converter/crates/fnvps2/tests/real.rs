//! With a real game, only on request; nothing of it is kept in the repository:
//! FNVPS2_GAME=<folder> FNVPS2_ENGINE=<kiln.elf> FNVPS2_OUT=<folder> [FNVPS2_START=<id>]
//! cargo test --release -p fnvps2 --test real -- --ignored --nocapture

use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

fn files(dir: &Path) -> Vec<(PathBuf, u64, SystemTime)> {
    let mut all = vec![];
    for e in std::fs::read_dir(dir).unwrap().flatten() {
        let m = e.metadata().unwrap();
        if m.is_dir() { all.extend(files(&e.path())) } else { all.push((e.path(), m.len(), m.modified().unwrap())) }
    }
    all.sort();
    all
}

#[test]
#[ignore = "needs the game"]
fn from_the_game_to_an_image() {
    let var = |n: &str| std::env::var(n).unwrap_or_else(|_| panic!("set {n}"));
    let (game, engine, dir) = (var("FNVPS2_GAME"), var("FNVPS2_ENGINE"), PathBuf::from(var("FNVPS2_OUT")));
    let start = std::env::var("FNVPS2_START").unwrap_or("000D7504".into());
    let out = dir.join("real.iso");
    let make = |out: &Path| fnvps2::run(&["make", "--game", &game, "--start", &start, "--rooms", "3", "--engine", &engine, &out.display().to_string()].map(String::from));
    let before = files(Path::new(&game));

    make(&out).unwrap();
    let first = std::fs::read(&out).unwrap();
    for f in iso::read(&first).unwrap().iter().filter(|f| f.name.starts_with("ROOM") || f.name.starts_with("CAST")) {
        let raw = if f.data.starts_with(b"PACK") { pack::unpack(&f.data).unwrap() } else { f.data.clone() };
        assert!(pack::pack(&raw).is_none() || f.data.starts_with(b"PACK"), "{} was left unpacked", f.name);
    }
    let read = roomtool::disc::read(&first).unwrap();
    let names: Vec<&str> = read.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["SYSTEM.CNF", "KILN_000.01", "DISC.DAT", "MODELS.DAT", "STYLE.DAT", "ROOM00.DAT", "ROOM01.DAT", "ROOM02.DAT", "SOUNDS.DAT", "README.TXT"]);
    assert!(String::from_utf8_lossy(&read[9].data).contains("Do not share it"));
    let rooms: Vec<room::Room> = read[5..8].iter().map(|f| room::Room::read(&f.data).unwrap()).collect();
    let ids: Vec<u32> = read[2].data.chunks(4).skip(5).map(|b| u32::from_le_bytes(b.try_into().unwrap())).collect();
    assert_eq!(rooms.iter().map(|r| r.id).collect::<Vec<_>>(), ids);
    assert_eq!(ids[0], u32::from_str_radix(&start, 16).unwrap());
    assert!(rooms.iter().all(|r| r.triangles() > 1000 && !r.collision.triangles.is_empty()));

    let again = Instant::now();
    make(&out).unwrap();
    assert!(again.elapsed().as_secs() < 30, "the kept rooms were not used");
    assert_eq!(first, std::fs::read(&out).unwrap());
    let refused = Path::new(&game).join("Data/x.iso");
    assert!(make(&refused).unwrap_err().contains("inside the game"));
    assert!(before == files(Path::new(&game)), "the game's folder has changed");
}

#[test]
#[ignore = "needs the game"]
fn the_opening() {
    let var = |n: &str| std::env::var(n).unwrap_or_else(|_| panic!("set {n}"));
    let (game, engine, dir) = (var("FNVPS2_GAME"), var("FNVPS2_ENGINE"), PathBuf::from(var("FNVPS2_OUT")));
    let out = dir.join("opening-test.iso");
    let make = || fnvps2::run(&["opening", "--game", &game, "--engine", &engine, &out.display().to_string()].map(String::from));
    let before = files(Path::new(&game));

    make().unwrap();
    let first = std::fs::read(&out).unwrap();
    for f in iso::read(&first).unwrap().iter().filter(|f| f.name.starts_with("ROOM") || f.name.starts_with("CAST")) {
        let raw = if f.data.starts_with(b"PACK") { pack::unpack(&f.data).unwrap() } else { f.data.clone() };
        assert!(pack::pack(&raw).is_none() || f.data.starts_with(b"PACK"), "{} was left unpacked", f.name);
    }
    let read = roomtool::disc::read(&first).unwrap();
    let named = |start: &str| read.iter().filter(|f| f.name.starts_with(start)).collect::<Vec<_>>();
    let (rooms, casts) = (named("ROOM"), named("CAST"));
    assert_eq!((rooms.len(), casts.len(), named("STORY").len(), named("SPEECH").len()), (12, 12, 1, 1));
    assert!(casts.iter().all(|c| c.data.starts_with(b"CAST")));
    assert_eq!(room::Room::read(&rooms[0].data).unwrap().id, 0x0010_3df9);

    let again = Instant::now();
    make().unwrap();
    assert!(again.elapsed().as_secs() < 30, "what was kept was not used");
    assert_eq!(first, std::fs::read(&out).unwrap());
    assert!(before == files(Path::new(&game)), "the game's folder has changed");
}
