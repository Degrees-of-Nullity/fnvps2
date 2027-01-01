//! The rules of docs/modules.md, checked by tools/check_modules.py, and that it sees each of them broken.

use std::path::Path;
use std::process::Command;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../..");

fn check(root: &Path) -> (bool, String) {
    let run = |python: &str| Command::new(python).arg("-B").arg(Path::new(ROOT).join("tools/check_modules.py")).arg(root).output();
    let out = run("python").or_else(|_| run("python3")).expect("Python is needed for tools/check_modules.py");
    (out.status.success(), String::from_utf8_lossy(&[out.stdout, out.stderr].concat()).into_owned())
}

#[test]
fn the_modules_keep_to_their_rules() {
    let (kept, said) = check(Path::new(ROOT));
    assert!(kept, "{said}");
}

#[test]
fn every_broken_rule_is_seen() {
    let root = Path::new(env!("CARGO_TARGET_TMPDIR")).join("modules");
    let write = |path: &str, text: &str| {
        let file = root.join(path);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    };
    let good = [
        ("Cargo.toml", "[workspace]"),
        ("converter/crates/gamedata/Cargo.toml", "fnv-esm = { path = \"../../../third_party/NVForever/crates/fnv-esm\" }"),
        ("converter/crates/gamedata/src/lib.rs", "use fnv_esm::raw::{Plugin, Record as Stored};\npub(crate) struct Open(Plugin);\npub struct Own {\n    inner: Stored,\n}\n"),
        ("converter/crates/story/Cargo.toml", "gamedata = { path = \"../gamedata\" }"),
        ("converter/crates/story/src/lib.rs", "use gamedata::Game; // not fnv_esm::Plugin\n"),
        ("runtime/core/room.h", "#include <stdint.h>\n"),
        ("runtime/core/skin.h", "#include \"room.h\"\n"),
        ("runtime/story/quest.h", "#include <span>\n"),
        ("runtime/story/quest.cpp", "#include \"quest.h\"\n#include \"room.h\"\n"),
        ("runtime/ee/renderer.h", "#include <dma.h>\n"),
    ];
    let bad = [
        ("Cargo.toml", "[workspace.dependencies]\nfnv-esm = { path = \"third_party/NVForever/crates/fnv-esm\" }"),
        ("converter/crates/story/Cargo.toml", "fnv-script = \"1\""),
        ("converter/crates/story/Cargo.toml", "script = { path = \"../../../third_party/NVForever/crates/fnv-script\" }"),
        ("converter/crates/story/src/lib.rs", "use fnv_script::Expr;"),
        ("converter/crates/story/src/lib.rs", "fn f() -> fnv_script::Expr {}"),
        ("converter/crates/story/src/lib.rs", "const S: &str = include_str!(\"../../../../third_party/NVForever/schemas/fnv/ai.json\");"),
        ("converter/crates/gamedata/src/lib.rs", "pub use fnv_esm::Plugin;"),
        ("converter/crates/gamedata/src/lib.rs", "use fnv_esm::Plugin;\npub fn plugin() -> Plugin {}"),
        ("runtime/core/skin.h", "#include <kernel.h>"),
        ("runtime/core/skin.h", "#include \"../ee/renderer.h\""),
        ("runtime/core/skin.h", "#include \"renderer.h\""),
        ("runtime/story/quest.cpp", "#include <libcdvd.h>"),
        ("runtime/story/quest.cpp", "#include \"skin.h\""),
        ("runtime/story/quest.cpp", "#include \"../core/skin.h\""),
        ("runtime/story/quest.cpp", "#include \"../ee/renderer.h\""),
    ];
    let _ = std::fs::remove_dir_all(&root);
    good.iter().for_each(|(path, text)| write(path, text));
    let (kept, said) = check(&root);
    assert!(kept, "{said}");
    for (path, text) in bad {
        write(path, text);
        let (kept, said) = check(&root);
        assert!(!kept && said.lines().count() == 1 && said.starts_with(path), "{path} with {text}:\n{said}");
        let old = good.iter().find(|g| g.0 == path).unwrap().1;
        write(path, old);
    }
    // The console's objects lie in one folder, so two files of the same name are one too many, wherever they stand.
    write("runtime/ee/quest.cpp", "");
    let (kept, said) = check(&root);
    assert!(!kept && said.lines().count() == 1 && said.starts_with("runtime/story/quest.cpp"), "two files of one name:\n{said}");
}
