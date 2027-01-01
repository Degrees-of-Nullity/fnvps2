//! Which things have pieces in a merged tile that is not that of their cell: edges <game> <low x> <low y> <high x> <high y>

use outdoors::game::World;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let game = gamedata::Game::open(std::path::Path::new(&a[0]))?;
    let of = |k: usize| a[k].parse::<i32>();
    let world = World::read(&game.places()?, "WastelandNV", (of(1)?, of(2)?), (of(3)?, of(4)?))?;
    println!("the smallest number of a thing: {:08x}", world.cells.values().flat_map(|c| &c.items).map(|i| i.id).min().unwrap_or(0));
    let moved = world.cells.iter().flat_map(|(g, c)| c.items.iter().map(move |i| (g, i))).filter(|(g, i)| outdoors::game::grid_of(i.at.translation[0], i.at.translation[1]) != **g).count();
    println!("{} things in {} cells, {moved} of them noted in another cell than they stand in\nBY THE MIDDLE OF EACH PIECE\n{}\nAS THEY ARE\n{}", world.cells.values().map(|c| c.items.len()).sum::<usize>(), world.cells.len(), outdoors::pieces::shared::edge::count(&game, &world, false), outdoors::pieces::shared::edge::count(&game, &world, true));
    Ok(())
}
