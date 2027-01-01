//! What is kept of the land on the way is found out again when a file of it is damaged: the PC can go off while the disk still writes.

use outdoors::game::{Cell, World};
use outdoors::pieces::shared::give::Given;
use shapesfile::area::squares;
use shapesfile::book::{region, Book};
use std::collections::HashSet;

/// A game with nothing in it: the head of a master, which says version, number of records, next number, author and text.
fn empty_game(at: &std::path::Path) -> gamedata::Game {
    let mut body = b"HEDR\x0c\0".to_vec();
    body.extend(1.34f32.to_le_bytes());
    body.extend([0, 0, 0, 0, 1, 0, 0, 0]);
    body.extend(b"CNAM\x01\0\0SNAM\x01\0\0");
    let mut d = b"TES4".to_vec();
    d.extend((body.len() as u32).to_le_bytes());
    d.resize(24, 0);
    d.extend(body);
    std::fs::create_dir_all(at.join("Data")).unwrap();
    std::fs::write(at.join("Data/FalloutNV.esm"), d).unwrap();
    gamedata::Game::open_base(at).unwrap()
}

#[test]
fn a_damaged_book_is_found_out_again() {
    let at = std::env::temp_dir().join(format!("fnvps2-book-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&at);
    let game = empty_game(&at);
    let places = game.places().unwrap();
    // One cell of level ground, with one spot where somebody can stand.
    let land = gamedata::Land { heights: Some(vec![100.0; gamedata::SIDE * gamedata::SIDE]), ..Default::default() };
    let cell = Cell { land: Some(land), floors: vec![[1800.0, 900.0, 100.0]], ..Default::default() };
    let world = World { name: String::new(), cells: [((0, 0), cell)].into(), models: vec![], lit: vec![], trees: Default::default(), grounds: Default::default() };
    let area = ((0, -1), (1, 0));
    let day = places.day("", [0.0; 2], gamedata::HOUR).unwrap_or_default();
    let given = Given::new(&places, &world, &day, &HashSet::new(), area);
    let all: Vec<_> = squares(&world, area).into_iter().collect();
    let dir = at.join("book");
    let lists = |eyes| Book { dir: dir.clone(), eyes, budget: 19_100.0, key: 0 }.lists(&given, &all, &|_| ());

    let whole = lists(5).unwrap();
    assert!(whole.len() > 1 && all.iter().all(|q| region(*q) == region(all[0])), "{} places", whole.len());
    let (x, y) = region(all[0]);
    let files = ["pulls", "places"].map(|kind| dir.join(format!("{x}_{y}.{kind}")));
    for file in &files {
        let good = std::fs::read(file).unwrap();
        for bad in [vec![], vec![0; good.len()], good[..10].to_vec(), good[..good.len() - 5].to_vec(), [&good[..], &[0]].concat()] {
            std::fs::write(file, &bad).unwrap();
            assert_eq!(lists(5).as_ref(), Ok(&whole), "{} of {} bytes", file.display(), bad.len());
            assert!(std::fs::read(file).unwrap() == good, "{} is whole again", file.display());
        }
    }
    // A whole book of other eyes is not damaged: it may still be wanted, and is left as it is.
    let before = files.clone().map(|f| std::fs::read(f).unwrap());
    assert!(lists(40).unwrap_err().contains("other eyes"));
    assert!(files.map(|f| std::fs::read(f).unwrap()) == before);
    let _ = std::fs::remove_dir_all(&at);
}
