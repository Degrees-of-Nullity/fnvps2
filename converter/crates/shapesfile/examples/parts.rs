//! What the parts of models are: parts <game> <a part of the path>... ; with =<number> where a thing stands

use outdoors::game::World;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let game = gamedata::Game::open(std::path::Path::new(&a[0]))?;
    let world = World::read(&game.places()?, "WastelandNV", (-21 - 11, -3 - 11), (-14 + 11, 4 + 11))?;
    for n in a[1..].iter().filter_map(|w| u32::from_str_radix(w.strip_prefix('=')?, 16).ok()) {
        for i in world.cells.values().flat_map(|c| &c.items).filter(|i| i.id == n) {
            println!("{n:08x}: {} at {:?} scale {}", world.models[i.model], i.at.translation, i.at.scale);
        }
    }
    for path in world.models.iter().filter(|p| a[1..].iter().any(|w| p.to_lowercase().contains(w))) {
        let Ok(file) = game.model(path) else { continue };
        let m = convert::model::read(&file);
        println!("{path}: {} parts, without a picture {}, darkening {}, hidden {}, fading {}", m.parts.len(), m.untextured, m.darkening, m.hidden, m.fading);
        for p in &m.parts {
            let size: [f32; 3] = std::array::from_fn(|i| { let v = || p.positions.iter().map(|q| q[i]); v().fold(f32::MIN, f32::max) - v().fold(f32::MAX, f32::min) });
            println!("  {} {:?} whole {} blends {} glow {:?} own {:?}: {} triangles, size {size:?}", p.texture, p.alpha, p.whole, p.blends, p.glow, p.own, p.triangles.len());
        }
    }
    Ok(())
}
