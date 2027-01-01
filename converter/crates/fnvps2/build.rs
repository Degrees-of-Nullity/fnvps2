//! The converter has no version of its own that changes with every change, so a number is made from
//! its sources. Rooms kept from an older converter are then made again.

#[path = "../gamedata/sources.rs"]
mod sources;

fn main() {
    // The look of the window's parts and its size on fine screens stand in a list inside the program.
    if std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|e| e == "msvc") {
        println!("cargo::rustc-link-arg-bins=/MANIFEST:EMBED");
        println!("cargo::rustc-link-arg-bins=/MANIFESTINPUT:{}/fnvps2.manifest", env!("CARGO_MANIFEST_DIR"));
        println!("cargo::rerun-if-changed=fnvps2.manifest");
    }
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let number = |names: &[&str], without: &[&str]| sources::number(&names.iter().map(|n| crates.join(n).join("src")).collect::<Vec<_>>(), without);
    println!("cargo::rustc-env=CONVERTER={}", number(&["actor", "convert", "gamedata", "outdoors", "pack", "room", "roomtool", "shapesfile", "speech", "story"], &[]));
    let lock = crates.join("../../Cargo.lock");
    println!("cargo::rerun-if-changed={}", lock.display());
    let compiler = std::process::Command::new(std::env::var_os("RUSTC").expect("cargo says which compiler")).arg("-V").output().expect("the compiler says its version");
    let compiler = String::from_utf8_lossy(&compiler.stdout).trim().to_string();
    println!("cargo::rustc-env=MADE_WITH={}", sources::made_with(&std::fs::read(&lock).unwrap_or_else(|e| panic!("{}: {e}", lock.display())), &compiler));
    println!("cargo::rustc-env=COMPILER={compiler}");
    // Rooms and the land, together with `gamedata::SHAPES`: nearly all of the time goes into them, and the story changes far more often.
    // Tests in `cache.rs` compare the list with what these crates need.
    let ground = ["convert", "outdoors", "pack", "room"];
    println!("cargo::rustc-env=GROUND={}", number(&ground, &["things.rs", "shared.rs", "shared", "walk.rs", "main.rs"])); // `things.rs` makes only what comes with the story, `shared` the land as it is drawn, `main.rs` nothing
    println!("cargo::rustc-env=TERRAIN={}", number(&["convert", "outdoors", "pack", "room", "shapesfile"], &["things.rs"]));
    println!("cargo::rustc-env=GROUND_OF={}", ground.join(" "));
}
