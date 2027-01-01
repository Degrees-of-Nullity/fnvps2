//! What metal reflects, on the player's own game: FNVPS2_GAME=<folder> cargo test --release -p convert --test metal -- --ignored --nocapture

use convert::{model, texture};

#[test]
#[ignore = "needs the game"]
fn weapons_are_no_shadows() {
    let game = gamedata::Game::open(std::path::Path::new(&std::env::var("FNVPS2_GAME").expect("set FNVPS2_GAME"))).unwrap();
    let mut lighter = 0;
    let all = ["2handrifle/varmintrifle", "2handrifle/varmintriflescp", "1handpistol/9mmpistol", "1handpistol/357revolver", "2handrifle/singleshotgun", "1handmelee/machete", "1handmelee/baseballbat"];
    for name in all {
        let Ok(file) = game.model(&format!("meshes/weapons/{name}.nif")) else {
            println!("{name}: not there");
            continue;
        };
        for p in model::read(&file).parts {
            let mean = |name: &str| texture::brightness(&texture::read(&game, name, 256, false).unwrap()) * 255.0;
            let (own, seen) = (mean(texture::file(&p.texture)), mean(&p.texture));
            let mut held = texture::read(&game, &p.texture, 256, false).unwrap();
            texture::in_hand(&mut held);
            println!("{name}: {} triangles, {own:.0} of 255, with what it reflects {seen:.0}, in the hand {:.0}", p.triangles.len(), texture::brightness(&held) * 255.0);
            assert!(seen >= own - 0.5);
            lighter += usize::from(seen > own * 1.2);
        }
    }
    assert!(lighter > 0, "nothing reflects anything");
}
