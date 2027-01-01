//! The bodies of those who have lost what they wore, made of the game's own people: `format/under.md`.

use actor::{make_person_styled, Options, Style};
use playcheck::Aligned;
use story::under::{file, Bare};

/// 58.4. `FNVPS2_GAME=<folder> cargo test --release -p fnvps2 --test under -- --ignored --nocapture`. `FNVPS2_PEOPLE=<id,...>`: others.
#[test]
#[ignore = "needs the game"]
fn what_is_left_of_somebody_stands_on_their_own_bones() {
    let game = gamedata::Game::open(std::path::Path::new(&std::env::var("FNVPS2_GAME").expect("FNVPS2_GAME"))).unwrap();
    let people = game.people().unwrap();
    let ids = std::env::var("FNVPS2_PEOPLE").unwrap_or("00104C7F,00171B38,00104F05,00104C76".into());
    let options = Options { triangles: 600, sheet: [128, 64], ..Options::default() };
    let mut others = 0;
    for id in ids.split(',') {
        let base = u32::from_str_radix(id, 16).unwrap();
        let own = make_person_styled(&game, &people.placed(base, base).unwrap(), &options, &Style::default()).unwrap().0;
        let bytes = own.write().unwrap();
        let cast = Aligned::new(&story::cast(&[(1, &bytes)], None));
        let ways = people.stripped(base, base).unwrap();
        assert!(!ways.is_empty(), "{id} wears nothing");
        for (gone, left) in ways {
            let make = |style: &Style| make_person_styled(&game, &left, &options, style).unwrap().0.write().unwrap();
            let fits = |body: Vec<u8>| playcheck::under::check(&Aligned::new(&file(&[vec![Bare { body: 1, without: [1, 0, 0], file: body }]]).unwrap()), std::slice::from_ref(&cast));
            let bare = make(&Style { hangs: own.hangs.clone(), ..Style::default() });
            println!("{id} without {gone:08X?}: {} bytes, dressed {}", bare.len(), bytes.len());
            assert!(bare.len() < bytes.len() + bytes.len() / 20, "{id} without {gone:08X?}: {} bytes, dressed {}", bare.len(), bytes.len());
            fits(bare).unwrap_or_else(|e| panic!("{id} without {gone:08X?}: {e}"));
            others += usize::from(fits(make(&Style::default())).is_err());
        }
    }
    println!("{others} of them would hang on other bones if nobody named them");
}
