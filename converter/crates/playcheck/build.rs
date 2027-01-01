fn main() {
    let runtime = "../../../runtime";
    let sources = |dir: &str, start: &str| -> Vec<std::path::PathBuf> {
        println!("cargo:rerun-if-changed={dir}");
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
        // And it warns of every member that a list in braces leaves out, which C++ sets to zero.
        b.flag("-Wno-missing-field-initializers");
    }
    b.cpp(true).std("c++20").warnings(true).extra_warnings(true).warnings_into_errors(true);
    for part in ["core", "story", "play"] {
        let dir = format!("{runtime}/{part}");
        b.include(&dir).files(sources(&dir, ""));
    }
    b.files(sources("src", "shim"));
    // The reading of the pad is the console's own (`runtime/ee/pad.cpp`), and so is the library it asks for: here a stub of it stands in
    // (`src/padstub`), and a fake of it plays it (`src/shim_pad.cpp`).
    println!("cargo:rerun-if-changed={runtime}/ee");
    b.include(&format!("{runtime}/ee")).include("src/padstub").file(format!("{runtime}/ee/pad.cpp"));
    // The console's own lines of the pages (`ee/game.cpp`) are compiled as they stand, in the mould `src/console_pages.cpp`, over fakes of
    // what they ask of the console. The file itself cannot be: it asks for the console's libraries.
    println!("cargo:rerun-if-changed=src/console_pages.cpp");
    let game = std::fs::read_to_string(format!("{runtime}/ee/game.cpp")).expect("runtime/ee/game.cpp");
    let lines = block(&game, "if (want_pages) {").unwrap_or_else(|| panic!("the lines of the pages were not found in runtime/ee/game.cpp: `if (want_pages) {{`"));
    let mould = std::fs::read_to_string("src/console_pages.cpp").expect("src/console_pages.cpp");
    const HERE: &str = "// @@ the console's lines @@";
    assert!(mould.contains(HERE), "src/console_pages.cpp lost its `{HERE}`");
    let made = std::path::Path::new(&std::env::var("OUT_DIR").unwrap()).join("console_pages.cpp");
    std::fs::write(&made, mould.replacen(HERE, &lines, 1)).unwrap();
    b.file(made);
    b.compile("play");
}

/// What stands in `text` from `opening`, whose last letter is `{`, to the brace that closes it, with both.
fn block<'a>(text: &'a str, opening: &str) -> Option<&'a str> {
    let start = text.find(opening)?;
    let mut depth = 0usize;
    for (at, letter) in text[start..].char_indices() {
        match letter {
            '{' => depth += 1,
            '}' if depth > 1 => depth -= 1,
            '}' => return Some(&text[start..start + at + 1]),
            _ => {}
        }
    }
    None
}
