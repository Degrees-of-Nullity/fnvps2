//! Checks wrong, incomplete, and relocated fake game folders through the real program.

#[path = "../src/testing.rs"]
#[allow(dead_code)]
mod testing;

use std::path::{Path, PathBuf};
use std::process::Command;
use testing::game;

struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Temp {
        let dir = std::env::temp_dir().join(format!("fnvps2-game-folder-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Temp(dir)
    }
}

impl Drop for Temp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn run(cwd: &Path, args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_fnvps2")).current_dir(cwd).args(args).output().unwrap();
    assert!(!out.status.success(), "expected failure for {args:?}");
    String::from_utf8_lossy(&out.stderr).into_owned()
}

#[test]
fn truncated_master_and_relative_game_paths_say_what_is_wrong() {
    let t = Temp::new("rel");
    let right = t.0.join("Moved Game");
    game(&right);
    let textures = right.join("Data/Textures");
    std::fs::create_dir_all(&textures).unwrap();

    // Once the game folder is found, opening the made-up master fails with "cannot be read", not "is not in".
    let dot = run(&right.join("Data"), &["list", "--game", "."]);
    assert!(dot.contains("cannot be read"), "{dot}");
    let dotdot = run(&textures, &["list", "--game", ".."]);
    assert!(dotdot.contains("cannot be read"), "{dotdot}");

    let short = t.0.join("Short");
    game(&short);
    std::fs::write(short.join("Data/FalloutNV.esm"), b"TE").unwrap();
    let err = run(&t.0, &["list", "--game", &short.display().to_string()]);
    assert!(err.contains("damaged"), "{err}");
}

#[test]
fn without_its_engine_it_says_so_at_once() {
    let t = Temp::new("alone");
    let alone = t.0.join(Path::new(env!("CARGO_BIN_EXE_fnvps2")).file_name().unwrap());
    std::fs::copy(env!("CARGO_BIN_EXE_fnvps2"), &alone).unwrap();
    let out = Command::new(&alone).current_dir(&t.0).stdin(std::process::Stdio::null()).output().unwrap();
    let (said, wrong) = (String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr));
    assert!(wrong.contains("kiln.elf, is missing") && wrong.contains("unpack all files"), "{wrong}");
    assert!(!said.contains("What do you want to make"), "{said}");
}
