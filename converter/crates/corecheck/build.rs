fn main() {
    let core = "../../../runtime/core";
    println!("cargo:rerun-if-changed={core}");
    println!("cargo:rerun-if-changed=src");
    let sources = |dir: &str, start: &str| -> Vec<std::path::PathBuf> {
        let mut found: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|f| f.unwrap().path())
            .filter(|p| p.extension().is_some_and(|e| e == "cpp") && p.file_name().unwrap().to_str().unwrap().starts_with(start))
            .collect();
        found.sort();
        found
    };
    let mut b = cc::Build::new();
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|o| o == "linux") {
        // gcc 13 with -O3 warns of a box in two axes that its third number is not set; nobody asks for it.
        b.flag("-Wno-maybe-uninitialized");
    }
    b.cpp(true)
        .std("c++20")
        .include(core)
        .files(sources(core, ""))
        .files(sources("src", "shim"))
        .warnings(true)
        .extra_warnings(true)
        .warnings_into_errors(true)
        .compile("core");
}
