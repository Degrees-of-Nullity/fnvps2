//! Visual Studio's linker needs to be told where the tables of the coverage begin and end, and that `main` is in libFuzzer.
fn main() {
    println!("cargo:rerun-if-changed=ends.c");
    if std::env::var("CARGO_CFG_WINDOWS").is_ok() {
        cc::Build::new().file("ends.c").cargo_metadata(false).compile("ends");
        println!("cargo:rustc-link-search=native={}", std::env::var("OUT_DIR").expect("cargo sets it"));
        println!("cargo:rustc-link-lib=static:+whole-archive=ends");
        println!("cargo:rustc-link-arg-bins=/include:main");
    }
}
