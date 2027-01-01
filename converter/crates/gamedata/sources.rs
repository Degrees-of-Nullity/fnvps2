//! For build scripts: a number made from source files, for a version that changes with every change of them.

use std::path::{Path, PathBuf};

/// `without`: files and folders, by their name, that are not looked at.
pub fn number(folders: &[PathBuf], without: &[&str]) -> String {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for dir in folders {
        println!("cargo::rerun-if-changed={}", dir.display());
        for file in files(dir, without) {
            // Without the \r that git may add, so that the number is the same everywhere.
            for b in std::fs::read(&file).unwrap_or_default().into_iter().filter(|b| *b != b'\r') {
                hash = (hash ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
            }
        }
    }
    format!("{hash:016x}")
}

/// The same for what is not ours: every library in its version, and the compiler. With others the same sources may make other bytes.
#[allow(dead_code)]
pub fn made_with(libraries: &[u8], compiler: &str) -> String {
    let of = libraries.iter().filter(|b| **b != b'\r').chain(compiler.trim().as_bytes());
    format!("{:016x}", of.fold(0xcbf2_9ce4_8422_2325u64, |hash, b| (hash ^ u64::from(*b)).wrapping_mul(0x100_0000_01b3)))
}

fn files(dir: &Path, without: &[&str]) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())).flatten().map(|e| e.path()).collect();
    all.retain(|p| !without.iter().any(|w| p.ends_with(w)));
    all.sort();
    all.into_iter().flat_map(|p| if p.is_dir() { files(&p, without) } else { vec![p] }).collect()
}
