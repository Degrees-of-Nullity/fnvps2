//! The search on a barrel made by formula: a sheet that is cut behind, with its left half as the image of the right one. And, with the player's
//! own copy, whether it still comes to the file that the converter has.

use actor::maths::V3;
use headnet::heads::{Heads, Someone};
use headnet::search::{area2, Ground, Rules};
use headnet::{choose, net, obj, write};

const COLUMNS: usize = 24;
const ROWS: usize = 12;

fn barrel() -> Heads {
    let at = |column: usize, row: usize| row * (COLUMNS + 1) + column;
    let mut uvs = vec![];
    let mut people: Vec<Someone> = (0..3).map(|n| Someone { name: format!("barrel {n}"), opening: n == 0, places: vec![], normals: vec![], moves: [vec![], vec![]] }).collect();
    for row in 0..=ROWS {
        for column in 0..=COLUMNS {
            let (u, v) = (column as f32 / COLUMNS as f32, row as f32 / ROWS as f32);
            let a = (u - 0.5) * std::f32::consts::TAU;
            uvs.push([u, v]);
            for (n, one) in people.iter_mut().enumerate() {
                let r = 4.0 + n as f32 + (v * 3.0).sin();
                one.places.push([r * a.cos(), r * a.sin(), 20.0 * (1.0 - v)]);
                one.normals.push([a.cos(), a.sin(), 0.0]);
                one.moves.iter_mut().for_each(|m| m.push([0.0; 3]));
            }
        }
    }
    let mut triangles = vec![];
    for row in 0..ROWS {
        for column in 0..COLUMNS {
            let (a, b, c, d) = (at(column, row), at(column + 1, row), at(column, row + 1), at(column + 1, row + 1));
            // The left half has its diagonals the other way round, as an image has.
            triangles.extend(if column < COLUMNS / 2 { [[a, c, b], [b, c, d]] } else { [[a, d, b], [a, c, d]] });
        }
    }
    Heads { triangles, uvs, people }
}

/// A net of few triangles that is whole: it leaves no hole and covers nothing twice, stays near every barrel, and the converter's own reader takes it.
#[test]
fn a_barrel_gets_a_net_without_holes() {
    let h = barrel();
    let n = net::net(&h);
    assert_eq!(n.half.len(), h.triangles.len() / 2);
    let shapes = choose::shapes(&h, false);
    let rules = Rules { without: vec![], aside: 0.4, light: 0.3, thin: 0.0006, locked: vec![], lift: 0.25, parts: vec![], rest: 1.0, lids: ([0.0; 2], [0.0; 2], 1.0) };
    let g = Ground::new(&h, &n, &shapes, rules);
    let m = choose::look(&g, shapes.iter().map(|s| s.weight).collect(), 60, 2, &|_| {});
    let made = actor::net::read(&write(&h, &n, &m)).unwrap();
    assert!((20..=60).contains(&made.triangles.len()), "{} triangles", made.triangles.len());
    // The sheet's two ends are one place: the light there has to be of both.
    assert!(made.cuts.len() > 2 && made.cuts.iter().all(|c| c[1] - c[0] == COLUMNS as u32), "{:?}", made.cuts);
    let area: f32 = made.triangles.iter().map(|t| area2(t.map(|i| h.uvs[i as usize]))).map(|a| a * area2(h.triangles[0].map(|i| h.uvs[i])).signum()).inspect(|a| assert!(*a > 0.0, "a triangle is turned over")).sum();
    assert!((area - 1.0).abs() < 1e-3, "twice the area of half a sheet is 1, not {area}");
    let far = m.each(&g).into_iter().fold(0.0, f32::max);
    assert!(far < 0.25, "{far} units from the fine skin");

    let text = obj::with_net(&h, &made, 0.0, 0.0).unwrap();
    let lines = |what: &str| text.lines().filter(|l| l.starts_with(what)).count();
    assert_eq!(lines("f "), 2 * made.triangles.len());
    assert_eq!(lines("v "), lines("vt "));
    assert!(lines("v ") < h.uvs.len());
    // Nothing stands farther off the barrel than a point may be raised.
    for l in text.lines().filter_map(|l| l.strip_prefix("v ")) {
        let p: V3 = l.split(' ').map(|w| w.parse().unwrap()).collect::<Vec<f32>>().try_into().unwrap();
        let r = 4.0 + ((1.0 - p[2] / 20.0) * 3.0).sin();
        assert!((p[0].hypot(p[1]) - r).abs() < 0.26, "{p:?} is not on the barrel");
    }
}

#[test]
fn a_net_of_another_head_is_refused() {
    let h = barrel();
    assert!(obj::with_net(&h, &actor::net::all()[0], 0.0, 0.0).unwrap_err().contains("another head"));
}

/// `FNVPS2_GAME=<folder> cargo test --release -p headnet -- --ignored`: some minutes. The smallest of the three comes out again as it is in the converter.
#[test]
#[ignore]
fn the_far_head_comes_out_again() {
    let game = gamedata::Game::open(std::path::Path::new(&std::env::var("FNVPS2_GAME").expect("FNVPS2_GAME"))).unwrap();
    let h = headnet::heads::gather(&game, choose::OTHERS).unwrap();
    let made = choose::make(&choose::ALL[2], &h, &|_| {});
    assert_eq!(actor::net::read(&made).unwrap(), actor::net::all()[2]);
}
