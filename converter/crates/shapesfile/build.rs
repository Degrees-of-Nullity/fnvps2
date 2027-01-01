//! The reader of the console, compiled for the PC: what this crate writes is right when that reader takes it.
const WALK: &str = "../corecheck/src/shim_shapeland.cpp";

fn main() {
    let core = "../../../runtime/core";
    println!("cargo:rerun-if-changed={core}");
    println!("cargo:rerun-if-changed=src/shim.cpp");
    cc::Build::new()
        .cpp(true)
        .std("c++20")
        .include(core)
        .files(["shapes", "terrain", "room", "packed", "lz4"].map(|f| format!("{core}/{f}.cpp")))
        .file("src/shim.cpp")
        .warnings(true)
        .extra_warnings(true)
        .warnings_into_errors(true)
        .compile("shapesreader");
    // For the tests alone: what of this no program asks for is in none. The land is walked through as `corecheck` does it with that of the game.
    println!("cargo:rerun-if-changed=tests/shim.cpp");
    println!("cargo:rerun-if-changed={WALK}");
    cc::Build::new()
        .cpp(true)
        .std("c++20")
        .include(core)
        .files(["cast", "chain", "clip", "glow", "model", "pool", "quads", "roam", "skin", "turns", "view", "visible"].map(|f| format!("{core}/{f}.cpp")))
        .files(["tests/shim.cpp", WALK])
        .warnings(true)
        .extra_warnings(true)
        .warnings_into_errors(true)
        .compile("shapestests");
}
