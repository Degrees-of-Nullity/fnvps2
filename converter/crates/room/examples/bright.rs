//! Lists the see-through textures of room files that are bright, with how many triangles use them.
fn main() {
    for f in std::env::args().skip(1) {
        let r = room::Room::read(&std::fs::read(&f).unwrap()).unwrap();
        println!("{f}");
        for (i, t) in r.textures.iter().enumerate() {
            let used: u32 = r.batches.iter().filter(|b| b.texture as usize == i).map(|b| b.count / 3).sum();
            let shown: Vec<[u8; 4]> = t.indices.iter().map(|p| t.palette[usize::from(*p)]).filter(|c| c[3] > 40).collect();
            let mean = shown.iter().map(|c| u32::from(c[0]) + u32::from(c[1]) + u32::from(c[2])).sum::<u32>() / (3 * shown.len().max(1) as u32);
            if mean > 150 || t.alpha == room::Alpha::Cutout && mean > 110 {
                println!("  {i}: {:?} {}x{}, {} % shown, brightness {mean}, {used} triangles", t.alpha, t.width, t.height, 100 * shown.len() / t.indices.len());
            }
        }
    }
}
