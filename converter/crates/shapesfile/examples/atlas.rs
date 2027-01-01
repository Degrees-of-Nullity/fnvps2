//! A picture of the game's as plain colours, to look at: atlas <game> <path> <longest side> <out.rgba>. Says its size and how clear it is.

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let game = gamedata::Game::open(std::path::Path::new(&a[0]))?;
    for (name, clear) in [("as stored", None), ("as read with holes", Some(true)), ("as read without", Some(false))] {
        let side = a[2].parse()?;
        let (w, h, rgba) = match clear {
            None => game.picture(&a[1], side).map(|p| (p.width, p.height, p.rgba)),
            Some(c) => convert::texture::read(&game, &a[1], side, c).map(|p| (p.width, p.height, p.rgba)),
        }?;
        let share = |f: &dyn Fn(u8) -> bool| rgba.iter().filter(|p| f(p[3])).count() as f32 * 100.0 / rgba.len() as f32;
        println!("{name}: {w} x {h}, alpha 0 {:.1} %, below 128 {:.1} %, 255 {:.1} %", share(&|a| a == 0), share(&|a| a < 128), share(&|a| a == 255));
        if clear.is_none() {
            std::fs::write(&a[3], rgba.concat())?;
        }
    }
    Ok(())
}
