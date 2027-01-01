//! The front door through the real program: plain errors, paths, and the laws.

#[path = "../src/testing.rs"]
#[allow(dead_code)]
mod testing;

use std::path::{Path, PathBuf};
use std::process::Command;
use testing::game;

struct Temp(PathBuf);

impl Temp {
    fn new(name: &str) -> Temp {
        let dir = std::env::temp_dir().join(format!("fnvps2-door-{name}-{}", std::process::id()));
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

fn run(cwd: &Path, args: &[&str]) -> (bool, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_fnvps2")).current_dir(cwd).args(args).output().unwrap();
    (out.status.success(), String::from_utf8_lossy(&out.stdout).into_owned(), String::from_utf8_lossy(&out.stderr).into_owned())
}

fn engine(at: &Path) {
    std::fs::write(at, b"\x7fELF not a real engine").unwrap();
}

#[cfg(unix)]
#[test]
fn an_unwritable_target_is_explained_plainly() {
    use std::os::unix::fs::PermissionsExt;
    let t = Temp::new("unwritable");
    let elf = t.0.join("engine.elf");
    engine(&elf);
    let dir = t.0.join("read only");
    std::fs::create_dir_all(&dir).unwrap();
    let mode = 0o555;
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(mode)).unwrap();
    let out = dir.join("a.iso");
    let (ok, said, wrong) = run(&t.0, &["demo", "--engine", &elf.display().to_string(), &out.display().to_string()]);
    std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
    let text = format!("{said}\n{wrong}");
    assert!(!ok, "{text}");
    assert!(!text.contains("os error") && !text.contains("panicked") && !text.contains("RUST_BACKTRACE"), "{text}");
    assert!(!text.contains("Windows does not allow"), "{text}");
    assert!(text.contains("read only") && text.contains("not allowed to write") && text.contains("Choose another place"), "{text}");
}

#[cfg(unix)]
#[test]
fn the_game_folder_is_read_only_even_when_it_cannot_be_written() {
    use std::os::unix::fs::PermissionsExt;
    fn snapshot(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut all = vec![];
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                all.extend(snapshot(&p));
            } else {
                all.push((p.strip_prefix(dir).unwrap().to_path_buf(), std::fs::read(&p).unwrap()));
            }
        }
        all.sort();
        all
    }
    fn set_mode(dir: &Path, files: u32, dirs: u32) {
        let mut folders = vec![];
        for e in std::fs::read_dir(dir).unwrap().flatten() {
            let p = e.path();
            if p.is_dir() {
                set_mode(&p, files, dirs);
                folders.push(p);
            } else {
                std::fs::set_permissions(&p, std::fs::Permissions::from_mode(files)).unwrap();
            }
        }
        for p in folders {
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(dirs)).unwrap();
        }
        std::fs::set_permissions(dir, std::fs::Permissions::from_mode(dirs)).unwrap();
    }
    let t = Temp::new("readonly-game");
    let g = t.0.join("game");
    game(&g);
    let elf = t.0.join("engine.elf");
    engine(&elf);
    let before = snapshot(&g);
    set_mode(&g, 0o444, 0o555);
    let out1 = t.0.join("one.iso");
    let out2 = t.0.join("two.iso");
    let inside = g.join("inside.iso");
    let _ = run(&t.0, &["list", "--game", &g.display().to_string()]);
    let _ = run(&t.0, &["make", "--game", &g.display().to_string(), "--start", "1", "--engine", &elf.display().to_string(), &out1.display().to_string()]);
    let _ = run(&t.0, &["opening", "--game", &g.display().to_string(), "--engine", &elf.display().to_string(), &out2.display().to_string()]);
    let (ok, _, wrong) = run(&t.0, &["make", "--game", &g.display().to_string(), "--start", "1", "--engine", &elf.display().to_string(), &inside.display().to_string()]);
    assert!(!ok && wrong.contains("inside the game"), "{wrong}");
    assert!(!inside.exists());
    assert_eq!(snapshot(&g), before, "the game folder changed");
    set_mode(&g, 0o644, 0o755);
}

#[test]
fn the_same_work_gives_the_same_image_from_another_path_and_place() {
    let t = Temp::new("same-image");
    let elf = t.0.join("engine.elf");
    engine(&elf);
    let one = t.0.join("one");
    let two = t.0.join("a much longer folder name for the same work");
    std::fs::create_dir_all(&one).unwrap();
    std::fs::create_dir_all(&two).unwrap();
    let out1 = one.join("a.iso");
    let out2 = two.join("other name.iso");
    for n in ["z.txt", "a.txt"] { std::fs::write(one.join(n), b"x").unwrap(); }
    for n in ["a.txt", "z.txt"] { std::fs::write(two.join(n), b"y").unwrap(); }
    let first = Command::new(env!("CARGO_BIN_EXE_fnvps2"))
        .current_dir(&one)
        .env("TZ", "UTC")
        .env("LANG", "C")
        .args(["demo", "--engine", elf.to_str().unwrap(), "a.iso"])
        .output()
        .unwrap();
    assert!(first.status.success(), "{}", String::from_utf8_lossy(&first.stderr));
    let second = Command::new(env!("CARGO_BIN_EXE_fnvps2"))
        .current_dir(&two)
        .env("TZ", "Pacific/Kiritimati")
        .env("LANG", "fr_FR.UTF-8")
        .env("LC_ALL", "fr_FR.UTF-8")
        .args(["demo", "--engine", elf.to_str().unwrap(), "other name.iso"])
        .output()
        .unwrap();
    assert!(second.status.success(), "{}", String::from_utf8_lossy(&second.stderr));
    assert_eq!(std::fs::read(&out1).unwrap(), std::fs::read(&out2).unwrap());
}

#[cfg(unix)]
#[test]
fn two_runs_on_one_target_leave_one_whole_image() {
    let t = Temp::new("twice");
    let elf = t.0.join("engine.elf");
    let mut bytes = vec![0u8; 4 << 20];
    bytes[..4].copy_from_slice(b"\x7fELF");
    std::fs::write(&elf, bytes).unwrap();
    let out = t.0.join("same.iso");
    let bin = env!("CARGO_BIN_EXE_fnvps2");
    let args = ["demo", "--engine", elf.to_str().unwrap(), out.to_str().unwrap()];
    let first = Command::new(bin).args(args).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().unwrap();
    assert!(first.success());
    let reference = std::fs::read(&out).unwrap();
    std::fs::remove_file(&out).unwrap();
    let mut a = Command::new(bin).args(args).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap();
    let mut b = Command::new(bin).args(args).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap();
    assert!(a.wait().unwrap().success() && b.wait().unwrap().success(), "both runs must finish");
    assert_eq!(std::fs::read(&out).unwrap(), reference);
}

#[test]
fn strange_paths_are_accepted() {
    let t = Temp::new("paths");
    let elf_dir = t.0.join("engine folder with spaces");
    std::fs::create_dir_all(&elf_dir).unwrap();
    let elf = elf_dir.join("my engine.elf");
    engine(&elf);
    let mut nested = t.0.join("thư mục có dấu và 中文");
    nested.push("a folder with spaces");
    for _ in 0..8 {
        nested.push("a long part of a path that passes two hundred and sixty characters in all");
    }
    std::fs::create_dir_all(&nested).unwrap();
    assert!(nested.as_os_str().len() > 260);
    let out = nested.join("hình ảnh đĩ.iso");
    let (ok, _, wrong) = run(&t.0, &["demo", "--engine", &elf.display().to_string(), &out.display().to_string()]);
    assert!(ok && out.is_file(), "{wrong}");

    #[cfg(unix)]
    {
        let g = t.0.join("game");
        game(&g);
        let link = t.0.join("link to the game");
        std::os::unix::fs::symlink(&g, &link).unwrap();
        let (ok, _, wrong) = run(&t.0, &["list", "--game", &link.display().to_string()]);
        assert!(!ok && !wrong.contains("no folder") && !wrong.contains("is not in") && !wrong.contains("os error"), "{wrong}");
    }

    let root_path = if cfg!(windows) { t.0.ancestors().last().unwrap().to_string_lossy().into_owned() } else { "/".to_string() };
    let (ok, _, wrong) = run(&t.0, &["demo", "--engine", &elf.display().to_string(), &root_path]);
    assert!(!ok && wrong.contains("is a folder") && !wrong.contains("os error"), "{wrong}");
}

#[cfg(unix)]
#[test]
fn too_little_memory_is_said_before_the_long_work() {
    let t = Temp::new("memory");
    let g = t.0.join("game");
    game(&g);
    let elf = t.0.join("engine.elf");
    engine(&elf);
    let out = t.0.join("opening.iso");
    let line = format!(
        "ulimit -v 2097152; exec \"{}\" opening --game \"{}\" --engine \"{}\" \"{}\"",
        env!("CARGO_BIN_EXE_fnvps2"),
        g.display(),
        elf.display(),
        out.display()
    );
    let result = Command::new("sh").arg("-c").arg(line).output().unwrap();
    let said = String::from_utf8_lossy(&result.stdout);
    let wrong = String::from_utf8_lossy(&result.stderr);
    let text = format!("{said}\n{wrong}");
    assert!(!text.contains("panicked") && !text.contains("os error"), "{text}");
    let warning = said.find("free memory").unwrap_or_else(|| panic!("low memory was not said:\n{text}"));
    let step = said.find("Step 1").unwrap_or_else(|| panic!("the work did not go on after the warning:\n{text}"));
    assert!(warning < step, "the memory warning came after the long work began:\n{said}");
    assert!(said.contains("needs about") && said.contains("MB") && said.contains("available"), "{text}");
    let lower = said.to_lowercase();
    assert!(lower.contains("slow") && lower.contains("stop") && lower.contains("fewer jobs"), "{text}");
    assert!(!text.contains("not enough free memory"), "low memory was refused instead of said:\n{text}");
}

#[cfg(unix)]
#[test]
fn killed_at_many_moments_and_started_again_gives_the_same_image() {
    use std::time::Instant;
    let t = Temp::new("killed");
    let elf = t.0.join("engine.elf");
    let mut bytes = vec![0u8; 16 << 20];
    bytes[..4].copy_from_slice(b"\x7fELF");
    std::fs::write(&elf, bytes).unwrap();
    let out = t.0.join("demo.iso");
    let bin = env!("CARGO_BIN_EXE_fnvps2");
    let args = ["demo", "--engine", elf.to_str().unwrap(), out.to_str().unwrap()];
    let began = Instant::now();
    let first = Command::new(bin).args(args).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().unwrap();
    assert!(first.success());
    let took = began.elapsed();
    let reference = std::fs::read(&out).unwrap();
    let mut killed = 0;
    for i in 0..30 {
        let delay = took.mul_f64((i as f64 + 1.0) / 31.0);
        let mut child = Command::new(bin).args(args).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn().unwrap();
        std::thread::sleep(delay);
        if child.try_wait().unwrap().is_none() {
            child.kill().unwrap();
            let _ = child.wait();
            killed += 1;
        }
        if out.exists() {
            assert_eq!(std::fs::read(&out).unwrap(), reference, "after a kill at moment {i}, the image is not whole");
        }
        let again = Command::new(bin).args(args).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).status().unwrap();
        assert!(again.success(), "restart after kill {i} failed");
        assert_eq!(std::fs::read(&out).unwrap(), reference, "restart after kill {i} gave another image");
    }
    assert!(killed >= 10, "only {killed} of 30 moments were killed; a run took {took:?}");
    let leftovers: Vec<String> = std::fs::read_dir(&t.0)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".part"))
        .collect();
    assert!(leftovers.is_empty(), "half files of ours were left: {leftovers:?}");
}

#[test]
fn a_missing_errands_list_is_explained_plainly() {
    let t = Temp::new("errands");
    let g = t.0.join("game");
    game(&g);
    let elf = t.0.join("engine.elf");
    engine(&elf);
    let missing = t.0.join("no such list.txt");
    let out = t.0.join("opening.iso");
    let (ok, said, wrong) = run(&t.0, &["opening", "--game", &g.display().to_string(), "--engine", &elf.display().to_string(), "--errands", &missing.display().to_string(), &out.display().to_string()]);
    let text = format!("{said}\n{wrong}");
    assert!(!ok, "{text}");
    assert!(!text.contains("os error") && !text.contains("panicked") && !text.contains("RUST_BACKTRACE"), "{text}");
    assert!(text.contains("no such list.txt") && text.contains("Check"), "{text}");
}
