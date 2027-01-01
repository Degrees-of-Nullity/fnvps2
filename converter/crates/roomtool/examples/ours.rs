//! Our own style as a file, to play somebody else's story with it (law 9.20): `cargo run --release -p roomtool --example ours -- <STYLE.DAT>`.
fn main() {
    let out = std::env::args().nth(1).expect("a name");
    std::fs::write(out, roomtool::style::ours().write().expect("our own style")).expect("a place for it");
}
