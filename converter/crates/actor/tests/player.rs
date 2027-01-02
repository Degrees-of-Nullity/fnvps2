//! The player's own body, in all the looks that can be chosen: somebody looks at it from everywhere. The limits are those of `format/actor.md`.

use actor::{measure, Options, PLAYER_TRIANGLES};
use gamedata::{Game, People};

/// A little more than the largest body when this was written, 227,056 bytes.
const MOST_BYTES: usize = 230_000;
/// Of each part: the fewest triangles, how far the game's surface may be from ours and ours from the game's, in units, and holes. A closed skin does not
/// go into an armpit, between thighs or under a chest: what one sees of somebody is asked by `nothing_large_is_lost_of_anybody`.
const LIMITS: [(&str, usize, f32, f32, usize); 7] = [("hair", 0, 3.5, 1.5, 3), ("feet", 60, 1.5, 1.5, 0), ("legs", 90, 6.5, 2.0, 0), ("hands", 80, 2.0, 2.0, 0), ("head", 404, 2.0, 1.5, 0), ("arms", 120, 5.5, 2.5, 0), ("trunk", 85, 7.5, 3.8, 0)];

/// 19.15. `FNVPS2_GAME=<folder> cargo test --release -p actor --test player -- --ignored --nocapture`
#[test]
#[ignore = "needs the game"]
fn every_look_of_the_player_is_whole() {
    let game = Game::open(std::path::Path::new(&std::env::var("FNVPS2_GAME").expect("FNVPS2_GAME"))).unwrap();
    let people = game.people().unwrap();
    let options = Options { triangles: PLAYER_TRIANGLES, crouches: true, ..Options::default() };
    let looks: Vec<(u32, bool)> = [0x19, 0x38E5, 0x38E6, 0x424A].into_iter().flat_map(|r| [(r, false), (r, true)]).collect();
    let wrong: Vec<String> = looks.chunks(3).flat_map(|some| {
        std::thread::scope(|s| {
            let each: Vec<_> = some.iter().map(|look| { let (game, people, options) = (&game, &people, &options); s.spawn(move || judge(game, people, options, *look)) }).collect();
            each.into_iter().flat_map(|t| t.join().unwrap()).collect::<Vec<_>>()
        })
    }).collect();
    assert!(wrong.is_empty(), "{} are not good:\n{}", wrong.len(), wrong.join("\n"));
}

/// Triangles without those that close an end when something has come off.
fn drawn(a: &actor::Actor) -> usize { a.triangle_tags.iter().filter(|t| **t & 24 == 0).count() }

fn judge(game: &Game, people: &People, options: &Options, (race, woman): (u32, bool)) -> Vec<String> {
    let (actor, _, fits) = measure(game, &gamedata::story::player(people, race, woman).unwrap(), options).unwrap();
    let (triangles, bytes) = (drawn(&actor), actor.write().unwrap().len());
    let all = format!("{triangles} triangles, {bytes} bytes");
    let who = format!("{race:08X} {}", if woman { "woman" } else { "man" });
    println!("{who}: {all}\n{}", fits.iter().map(|f| format!("  {f}\n")).collect::<String>());
    let bad = fits.iter().zip(LIMITS).filter(|(f, l)| f.part != l.0 || f.triangles < l.1 || f.lost > l.2 || f.grown > l.3 || f.holes > l.4).map(|(f, _)| f.to_string());
    bad.chain((triangles > options.triangles || bytes > MOST_BYTES).then_some(all)).map(|w| format!("{who}: {w}")).collect()
}

/// 55.29. `FNVPS2_GAME=<folder> cargo test --release -p actor --test player -- --ignored drawn_face`
#[test]
#[ignore = "needs the game"]
fn every_look_of_the_player_has_a_drawn_face() {
    let game = Game::open(std::path::Path::new(&std::env::var("FNVPS2_GAME").expect("FNVPS2_GAME"))).unwrap();
    let people = game.people().unwrap();
    let without: Vec<String> = [0x19, 0x38E5, 0x38E6, 0x424A].into_iter().flat_map(|r| [(r, false), (r, true)]).filter_map(|(race, woman)| {
        let (_, notes) = actor::make_person(&game, &gamedata::story::player(&people, race, woman).unwrap(), &Options { triangles: PLAYER_TRIANGLES, crouches: true, ..Options::default() }).unwrap();
        (!notes.iter().any(|n| n.starts_with("the head is the net of"))).then(|| format!("{race:08X} {woman}: {notes:?}"))
    }).collect();
    assert!(without.is_empty(), "{}", without.join("\n"));
}

/// The colour of the skin in the middle of the head's picture and of the body's, as this one has it.
fn skins(game: &Game, people: &People, race: u32, woman: bool) -> [[f32; 3]; 2] {
    let who = gamedata::story::player(people, race, woman).unwrap();
    let mut out = [None; 2];
    for part in &who.parts {
        let model = game.model(&part.model).unwrap();
        for shape in &model.shapes {
            let Some((path, Some(complexion))) = who.picture(part, &model, shape) else { continue };
            let mut picture = game.picture(&path, 256).unwrap();
            game.tint(&who, &complexion, &mut picture);
            let mut all: Vec<[u8; 4]> = picture.rgba.clone();
            all.sort_by_key(|p| p[..3].iter().map(|&c| u32::from(c)).sum::<u32>());
            let middle = &all[all.len() * 2 / 5..all.len() * 3 / 5];
            out[usize::from(part.role != gamedata::Role::Head)].get_or_insert(std::array::from_fn(|k| middle.iter().map(|p| f32::from(p[k])).sum::<f32>() / middle.len() as f32));
        }
    }
    out.map(Option::unwrap)
}

/// 9.34: who can be chosen has a skin that is not black, and the same on head and body.
#[test]
#[ignore = "needs the game"]
fn head_and_body_have_one_skin() {
    let game = Game::open(std::path::Path::new(&std::env::var("FNVPS2_GAME").expect("FNVPS2_GAME"))).unwrap();
    let people = game.people().unwrap();
    let mut wrong = vec![];
    for (race, woman) in [0x19, 0x38E5, 0x38E6, 0x424A].into_iter().flat_map(|r| [(r, false), (r, true)]) {
        let [head, body] = skins(&game, &people, race, woman);
        println!("{race:08X} {woman}: head {head:.0?}, body {body:.0?}");
        if body[0] < 45.0 || (0..3).any(|k| (head[k] - body[k]).abs() > 45.0) { wrong.push((race, woman)) }
    }
    assert!(wrong.is_empty(), "{wrong:X?}");
}

/// 19.17: wearing body armour `00104184` changes the player's actor from bare underwear, keeps the head and full height, and fits within `MOST_BYTES`.
#[test]
#[ignore = "needs the game"]
fn a_player_wearing_00104184_differs_from_bare() {
    let game = Game::open(std::path::Path::new(&std::env::var("FNVPS2_GAME").expect("FNVPS2_GAME"))).unwrap();
    let people = game.people().unwrap();
    let options = Options { triangles: PLAYER_TRIANGLES, crouches: true, ..Options::default() };
    for (race, woman) in [0x19, 0x38E5, 0x38E6, 0x424A].into_iter().flat_map(|r| [(r, false), (r, true)]) {
        let bare = gamedata::story::player(&people, race, woman).unwrap();
        let suited = gamedata::story::player_wearing(&people, race, woman, 0x0010_4184).unwrap();
        assert_ne!(bare.look(), suited.look(), "{race:08X} {woman}: look unchanged");
        let (a_bare, _) = actor::make_person(&game, &bare, &options).unwrap();
        let (a_suit, _) = actor::make_person(&game, &suited, &options).unwrap();
        let (b_bare, b_suit) = (a_bare.write().unwrap(), a_suit.write().unwrap());
        let head = a_suit.bones.iter().position(|b| b.role == 1).expect("head bone");
        let head_pts = a_suit.points.iter().filter(|p| p.first.bone == head || p.second.is_some_and(|s| s.bone == head)).count();
        println!("{race:08X} {woman}: bare h={:.1} t={} b={}, suit h={:.1} t={} head_pts={} b={}", a_bare.height, a_bare.triangles.len(), b_bare.len(), a_suit.height, a_suit.triangles.len(), head_pts, b_suit.len());
        assert_ne!(b_bare, b_suit, "{race:08X} {woman}: actor bytes unchanged");
        assert!(a_suit.triangles.len() >= 1000 && drawn(&a_suit) <= options.triangles, "{race:08X} {woman}: suit tris {}", a_suit.triangles.len());
        assert!(a_suit.height >= a_bare.height - 3.0, "{race:08X} {woman}: suit height {:.1} vs bare {:.1}", a_suit.height, a_bare.height);
        assert!(head_pts >= 100, "{race:08X} {woman}: only {head_pts} points on head bone");
        assert!(!a_suit.textures.is_empty(), "{race:08X} {woman}: no texture sheet");
        assert!(b_suit.len() <= MOST_BYTES, "{race:08X} {woman}: suit {} bytes > {MOST_BYTES}", b_suit.len());
    }
}

/// Regression for obtainable suit `000EE47B` losing the head on male looks when `undress` raises `share_of_things()`.
#[test]
#[ignore = "needs the game"]
fn a_player_wearing_000ee47b_keeps_head_on_all_looks() {
    let game = Game::open(std::path::Path::new(&std::env::var("FNVPS2_GAME").expect("FNVPS2_GAME"))).unwrap();
    let people = game.people().unwrap();
    let options = Options { triangles: PLAYER_TRIANGLES, crouches: true, ..Options::default() };
    for (race, woman) in [0x19, 0x38E5, 0x38E6, 0x424A].into_iter().flat_map(|r| [(r, false), (r, true)]) {
        let bare = gamedata::story::player(&people, race, woman).unwrap();
        let suited = gamedata::story::player_wearing(&people, race, woman, 0x000E_E47B).unwrap();
        let (a_bare, _) = actor::make_person(&game, &bare, &options).unwrap();
        let (a_suit, _) = actor::make_person(&game, &suited, &options).unwrap();
        let b_suit = a_suit.write().unwrap();
        let head = a_suit.bones.iter().position(|b| b.role == 1).expect("head bone");
        let head_pts = a_suit.points.iter().filter(|p| p.first.bone == head || p.second.is_some_and(|s| s.bone == head)).count();
        println!("{race:08X} {woman}: bare h={:.1}, suit h={:.1} t={} head_pts={} b={}", a_bare.height, a_suit.height, a_suit.triangles.len(), head_pts, b_suit.len());
        assert!(a_suit.triangles.len() >= 1000 && drawn(&a_suit) <= options.triangles, "{race:08X} {woman}: suit tris {}", a_suit.triangles.len());
        assert!(a_suit.height >= a_bare.height - 3.0, "{race:08X} {woman}: suit height {:.1} vs bare {:.1}", a_suit.height, a_bare.height);
        assert!(head_pts >= 100, "{race:08X} {woman}: only {head_pts} points on head bone");
        assert!(b_suit.len() <= MOST_BYTES, "{race:08X} {woman}: suit {} bytes > {MOST_BYTES}", b_suit.len());
        if !woman {
            if let Ok(dir) = std::env::var("FNVPS2_PROOF_DIR") {
                save_proof(&a_suit, &b_suit, &dir, &format!("{race:08X}-man-000EE47B.png"));
            }
        }
    }
}

fn save_proof(a: &actor::Actor, bytes: &[u8], dir: &str, name: &str) {
    std::fs::create_dir_all(dir).unwrap();
    let loaded = actor::preview::Loaded::new(a, bytes).unwrap();
    let still = |yaw| loaded.draw(&actor::preview::Moment { animation: 0, seconds: 0.0, towards: None, face: [0.0; 2] }, yaw, 1.0);
    let head_view = loaded.draw(&actor::preview::Moment { animation: 0, seconds: 0.0, towards: None, face: [0.0; 2] }, 0.5, 5.0);
    let (rgb, width, height) = actor::preview::sheet(&[still(0.0), still(std::f32::consts::FRAC_PI_2), still(std::f32::consts::PI), head_view], 4);
    let path = std::path::Path::new(dir).join(name);
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path).unwrap()), width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header().unwrap().write_image_data(&rgb).unwrap();
}

/// Visual proof for the other two outfits rescued by the `reduce.rs` `Prune` guard (`00000019` man and woman wearing `00075201`).
#[test]
#[ignore = "needs the game"]
fn a_player_wearing_00075201_keeps_all_kept_parts() {
    let game = Game::open(std::path::Path::new(&std::env::var("FNVPS2_GAME").expect("FNVPS2_GAME"))).unwrap();
    let people = game.people().unwrap();
    let options = Options { triangles: PLAYER_TRIANGLES, crouches: true, ..Options::default() };
    let dir = std::env::var("FNVPS2_PROOF_DIR").ok();
    for woman in [false, true] {
        let bare = gamedata::story::player(&people, 0x19, woman).unwrap();
        let suited = gamedata::story::player_wearing(&people, 0x19, woman, 0x0007_5201).unwrap();
        let (a_bare, _) = actor::make_person(&game, &bare, &options).unwrap();
        let (a_suit, _) = actor::make_person(&game, &suited, &options).unwrap();
        let b_suit = a_suit.write().unwrap();
        let head = a_suit.bones.iter().position(|b| b.role == 1).expect("head bone");
        let head_pts = a_suit.points.iter().filter(|p| p.first.bone == head || p.second.is_some_and(|s| s.bone == head)).count();
        println!("00000019 {woman} 00075201: bare h={:.1}, suit h={:.1} t={} head_pts={} b={}", a_bare.height, a_suit.height, a_suit.triangles.len(), head_pts, b_suit.len());
        assert!(a_suit.triangles.len() >= 1190 && drawn(&a_suit) <= options.triangles);
        assert!(a_suit.height >= a_bare.height - 3.0);
        assert!(head_pts >= 100);
        assert!(b_suit.len() <= MOST_BYTES);
        if let Some(d) = &dir {
            save_proof(&a_suit, &b_suit, d, &format!("00000019-{}-00075201.png", if woman { "woman" } else { "man" }));
        }
    }
}
