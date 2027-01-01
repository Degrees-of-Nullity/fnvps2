//! Lists NVForever's descriptions of the game's formats, so that a new file there is taken along by itself,
//! and makes a number from all that decides how the game is read.

mod sources;

use std::fmt::Write as _;
use std::path::Path;

fn main() {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    let theirs = here.join("../../../third_party/NVForever");
    let schemas = theirs.join("schemas");
    let mut from = vec![here.join("src"), schemas.clone()];
    from.extend(["actor", "bsa", "collide", "combat", "dds", "esm", "inflate", "nav", "nif", "util", "vfs", "world"].map(|c| theirs.join(format!("crates/fnv-{c}/src"))));
    println!("cargo::rustc-env=READER={}", sources::number(&from, &[]));
    // Those that `lib.rs` has only with the feature `story`.
    println!("cargo::rustc-env=SHAPES={}", sources::number(&from, &["src/story", "src/music.rs", "src/person.rs", "src/seat.rs", "src/sound.rs", "src/voice.rs"]));
    let mut code = String::new();
    for (name, folder) in [("RECORDS", "fnv"), ("MESHES", "nif")] {
        let folder = schemas.join(folder);
        println!("cargo::rerun-if-changed={}", folder.display());
        let mut files: Vec<_> = std::fs::read_dir(&folder).expect("third_party/NVForever is missing: git submodule update --init").map(|e| e.expect("a file").path()).collect();
        files.retain(|f| f.extension().is_some_and(|e| e == "json"));
        files.sort();
        let each: String = files.iter().map(|f| format!("({:?}, include_str!({f:?})), ", f.file_name().expect("a name"))).collect();
        writeln!(code, "pub const {name}: [(&str, &str); {}] = [{each}];", files.len()).expect("text");
    }
    std::fs::write(Path::new(&std::env::var("OUT_DIR").expect("cargo sets it")).join("schemas.rs"), code).expect("written");
}
