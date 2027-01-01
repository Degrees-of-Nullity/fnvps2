//! Nets that were drawn once for everybody, on a barrel made by formula: its layout is a sheet that is cut behind, and its left half is the image of the right one.

use actor::maths::{cross, dot, length, sub, V3};
use actor::net::{all, mark, of, put, read, Net};
use actor::reduce::{Body, Group, Vertex};
use gamedata::Transform;

const COLUMNS: usize = 24;
const ROWS: usize = 12;

fn at(column: usize, row: usize) -> u32 { (row * (COLUMNS + 1) + column) as u32 }

/// A bone that is turned and not where the body is, as that of a head.
fn bones() -> Vec<Transform> {
    vec![Transform::IDENTITY, Transform { translation: [1.0, 2.0, 110.0], rotation: [0.0, 0.0, 1.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0], scale: 1.0 }]
}

/// 6 thick, 20 high and wavy; what is ahead is the middle of the sheet, and behind it is cut. The points of the row before the last move, as a lid does.
fn barrel() -> (Body, Vec<[f32; 2]>, Vec<[u32; 3]>) {
    let (mut b, mut uvs) = (Body::default(), vec![]);
    let into = bones()[1].inverse();
    for row in 0..=ROWS {
        for column in 0..=COLUMNS {
            let (u, v) = (column as f32 / COLUMNS as f32, row as f32 / ROWS as f32);
            // The cut is one place, to the last bit.
            let a = (column % COLUMNS) as f32 / COLUMNS as f32 * std::f32::consts::TAU;
            let r = 6.0 + (v * 9.0).sin();
            let position = [-r * a.sin(), -r * a.cos(), 100.0 + 20.0 * v];
            let shift = if row == ROWS - 1 { [[0.0; 3], [0.0, 0.5, 0.0]] } else { [[0.0; 3]; 2] };
            uvs.push([u, v]);
            b.vertices.push(Vertex { position, drawn: position, normal: [-a.sin(), -a.cos(), 0.0], uv: [u * 0.5, v], color: [1.0; 3], texture: 3, holds: vec![(1, 1.0, into.place(position))], group: Group::Face, keep: false, shift, other: Some((at(COLUMNS - column, row), position[0])) });
        }
    }
    for row in 0..ROWS {
        for column in 0..COLUMNS {
            let (a, b1, c, d) = (at(column, row), at(column + 1, row), at(column, row + 1), at(column + 1, row + 1));
            // The left half has its diagonals the other way round, as an image has.
            b.triangles.extend(if column < COLUMNS / 2 { [[a, c, b1], [b1, c, d]] } else { [[a, d, b1], [a, c, d]] });
        }
    }
    b.tri_tags = vec![2; b.triangles.len()];
    let fine = b.triangles.clone();
    (b, uvs, fine)
}

/// Every third row and every third column of a half.
fn net(uvs: &[[f32; 2]], fine: &[[u32; 3]]) -> Net {
    let mut text = format!("# by formula\nn {} {} {}\n", uvs.len(), fine.len(), mark(uvs, fine));
    for row in 0..=ROWS { text += &format!("c {} {}\n", at(0, row), at(COLUMNS, row)) }
    text += &format!("l {} 300\nl {} 200\n", at(0, 3), at(6, 6));
    for row in (0..ROWS).step_by(3) {
        for column in (0..COLUMNS / 2).step_by(3) {
            let (a, b, c, d) = (at(column, row), at(column + 3, row), at(column, row + 3), at(column + 3, row + 3));
            text += &format!("t {a} {b} {c}\nt {b} {d} {c}\n");
        }
    }
    read(&text).unwrap()
}

fn worn() -> (Body, Body, Net) {
    let (before, uvs, fine) = barrel();
    let net = net(&uvs, &fine);
    let mut after = before.clone();
    assert!(put(&mut after, &uvs, &fine, &net, &bones()));
    (before, after, net)
}

/// The point of the fine barrel that a point with a net was.
fn was<'a>(before: &'a Body, v: &Vertex) -> &'a Vertex {
    before.vertices.iter().find(|w| (w.uv[0] - v.uv[0]).abs() < 1e-6 && (w.uv[1] - v.uv[1]).abs() < 1e-6).expect("a point of the fine one")
}

#[test]
fn a_net_takes_its_points_from_the_fine_head_with_all_they_have() {
    let (before, after, net) = worn();
    assert_eq!(after.triangles.len(), net.triangles.len() * 2);
    assert_eq!(after.tri_tags, vec![2; after.triangles.len()], "it comes off with the head");
    for v in &after.vertices {
        let w = was(&before, v);
        assert_eq!((v.texture, v.group, v.shift, v.color, v.keep), (3, Group::Face, w.shift, w.color, true), "and nothing gives them up later");
        assert_eq!((v.holds.len(), v.holds[0].0, v.holds[0].1), (1, 1, 1.0));
        assert!(length(sub(bones()[1].place(v.holds[0].2), v.position)) < 1e-4, "{:?} hangs elsewhere than it is", v.position);
        assert_eq!(v.position, v.drawn);
        let far = length(sub(v.position, w.position));
        let raised = [(0.0, 0.25), (1.0, 0.25), (0.25, 0.5), (0.75, 0.5)].iter().position(|p| (v.uv[0] * 2.0 - p.0).abs() < 1e-5 && (v.uv[1] - p.1).abs() < 1e-5);
        // The lowest rim, that is the neck's, goes 0.4 down and 0.08 in, under the body's.
        let neck = v.uv[1] == 0.0;
        let want = match raised { Some(0 | 1) => 0.3, Some(_) => 0.2, None if neck => 0.4079, None => 0.0 };
        assert!(!neck || (v.position[2] - w.position[2] + 0.4).abs() < 1e-4 && (v.position[0].hypot(v.position[1]) - w.position[0].hypot(w.position[1]) + 0.08).abs() < 1e-4);
        assert!((far - want).abs() < 1e-4, "{:?} stands {far} off", v.uv);
    }
}

#[test]
fn both_halves_are_images_and_look_out() {
    let (_, after, _) = worn();
    let key = |p: V3| p.map(|x| (x * 1000.0).round() as i32 + 0);
    let sorted = |f: &dyn Fn(V3) -> V3| { let mut all: Vec<[[i32; 3]; 3]> = after.triangles.iter().map(|t| { let mut k = t.map(|i| key(f(after.vertices[i as usize].position))); k.sort_unstable(); k }).collect(); all.sort_unstable(); all };
    assert_eq!(sorted(&|p| p), sorted(&|p| [-p[0], p[1], p[2]]));
    for t in &after.triangles {
        let p = t.map(|i| after.vertices[i as usize].position);
        let n = cross(sub(p[1], p[0]), sub(p[2], p[0]));
        assert!(dot(n, [p[0][0], p[0][1], 0.0]) > 0.0, "a triangle at {:?} looks in", p[0]);
    }
}

#[test]
fn no_gap_opens_where_the_layout_is_cut() {
    let (_, after, _) = worn();
    // By place: every edge has two triangles, but those of the two rims.
    let key = |i: u32| after.vertices[i as usize].position.map(|x| x.to_bits());
    let mut sides = std::collections::BTreeMap::new();
    for t in &after.triangles { for k in 0..3 { let mut e = [key(t[k]), key(t[(k + 1) % 3])]; e.sort_unstable(); *sides.entry(e).or_insert(0) += 1 } }
    let rims = sides.iter().filter(|s| *s.1 != 2).map(|s| s.0.map(|p| f32::from_bits(p[2]))).collect::<Vec<_>>();
    assert_eq!(rims.len(), 2 * COLUMNS / 3, "{rims:?}");
    assert!(rims.iter().all(|r| r[0] == r[1] && ((r[0] - 99.6).abs() < 1e-4 || r[0] == 120.0)), "{rims:?}");
    // And one light on both sides.
    for v in after.vertices.iter().filter(|v| v.uv[0] == 0.0) {
        let w = after.vertices.iter().find(|w| w.uv == [0.5, v.uv[1]]).unwrap();
        assert!(length(sub(v.normal, w.normal)) < 1e-6);
    }
}

#[test]
fn the_light_is_that_of_the_fine_head() {
    let (before, after, _) = worn();
    for v in &after.vertices {
        let w = was(&before, v);
        assert!((length(v.normal) - 1.0).abs() < 1e-4 && dot(v.normal, w.normal) > 0.98, "{:?} instead of {:?}", v.normal, w.normal);
    }
    // One point with a wrong normal, in the middle of others: today it would light a whole star of large triangles.
    let (mut b, uvs, fine) = barrel();
    let dent = at(9, 6) as usize;
    b.vertices[dent].normal = [0.0, 0.0, 1.0];
    let net = net(&uvs, &fine);
    assert!(put(&mut b, &uvs, &fine, &net, &bones()));
    let v = b.vertices.iter().find(|v| (v.uv[0] - uvs[dent][0] * 0.5).abs() < 1e-6 && (v.uv[1] - uvs[dent][1]).abs() < 1e-6).unwrap();
    assert!(v.normal[2] < 0.5, "{:?}", v.normal);
}

#[test]
fn another_head_is_left_as_it_is() {
    let (b, uvs, fine) = barrel();
    let net = net(&uvs, &fine);
    let same = |b: &mut Body, uvs: &[[f32; 2]], fine: &[[u32; 3]], what: &str| {
        let before = format!("{:?}", (&b.vertices, &b.triangles, &b.tri_tags));
        assert!(!put(b, uvs, fine, &net, &bones()), "{what}");
        assert_eq!(before, format!("{:?}", (&b.vertices, &b.triangles, &b.tri_tags)), "{what}");
    };
    let mut other = uvs.clone();
    other[40][0] += 1e-3;
    same(&mut b.clone(), &other, &fine, "a layout that somebody changed");
    let mut other = fine.clone();
    other[7] = [other[7][0], other[7][1], other[7][2] + 1];
    same(&mut b.clone(), &uvs, &other, "other triangles");
    same(&mut b.clone(), &uvs[1..], &fine, "a point less");
    let mut less = b.clone();
    less.triangles.pop();
    less.tri_tags.pop();
    same(&mut less, &uvs, &fine, "a body that has lost some of it already");
    let mut odd = b.clone();
    odd.vertices[30].other = None;
    same(&mut odd, &uvs, &fine, "halves that are not alike");
    same(&mut Body::default(), &uvs, &fine, "no head at all");
}

#[test]
fn skin_under_hair_lies_deeper_but_no_rim_and_nothing_that_moves() {
    let (before, uvs, fine) = barrel();
    let net = net(&uvs, &fine);
    // Hair 0.3 over the right half, from the lower rim to the upper one, and a hat far above the left one, or a hood close to it.
    for (high, left) in [(2.0, 0.0), (0.3, 0.8)] {
    let mut b = before.clone();
    let over = |b: &mut Body, group: Group, off: f32, right: bool| {
        for t in before.triangles.iter().filter(|t| t.iter().all(|&i| (before.vertices[i as usize].position[0] > -1e-3) == right || before.vertices[i as usize].position[0].abs() < 1e-3)) {
            let first = b.vertices.len() as u32;
            for i in t { let v = &before.vertices[*i as usize]; b.vertices.push(Vertex { position: std::array::from_fn(|k| v.position[k] + v.normal[k] * off), group, texture: 5, other: None, ..v.clone() }) }
            b.triangles.push([first, first + 1, first + 2]);
            b.tri_tags.push(2);
        }
    };
    over(&mut b, Group::Hair, 0.3, true);
    over(&mut b, Group::Rest, high, false);
    assert!(put(&mut b, &uvs, &fine, &net, &bones()));
    let (mut deeper, mut others) = (0, 0);
    for v in b.vertices.iter().filter(|v| v.group == Group::Face) {
        let w = was(&before, v);
        let off = dot(sub(v.position, w.position), w.normal);
        let still = w.shift == [[0.0; 3]; 2];
        let inner = w.position[2] > 100.5 && w.position[2] < 119.5;
        let edge = w.position[0].abs() < 1e-3 && left == 0.0;
        let want = if w.position[2] < 100.5 { 0.08 } else if !inner { 0.0 } else if w.position[0] > 1.0 && still { 0.25 } else if w.position[0] < -1.0 { left } else if edge && still { 0.0 } else { continue };
        if want == 0.8 && !still { continue }
        // Where the hair ends the skin stays, or more of it would be behind the hair.
        // And what the net raises stays raised where nothing lies on it.
        assert!((off + want).abs() < 1e-3 || want == 0.0 && ((off - 0.2).abs() < 1e-3 || (off - 0.3).abs() < 1e-3), "{:?}: {off}, not {want} deeper", v.uv);
        if want == 0.25 { deeper += 1 } else { others += 1 }
    }
    assert!(deeper >= 9 && others >= 20, "{deeper} {others}");
    }
}

#[test]
fn a_file_that_is_not_a_net_is_refused() {
    let head = "n 10 20 5\n";
    assert!(read(&format!("{head}t 0 1 9\n")).is_ok());
    for wrong in ["", "t 0 1 2\n", "n 10 20 5\n", "n 10 20 5\nt 0 1 10\n", "n 10 20 5\nt 0 1\n", "n 10 20 5\nt 0 1 -2\n", "n 10 20 5\nl 3 5000\nt 0 1 2\n", "n 10 20 5\nx 1 2\nt 0 1 2\n", "n 10 20 5\nt 0 1 1.5\n"] {
        assert!(read(wrong).is_err(), "{wrong:?}");
    }
}

/// Our own net without the game: only numbers of points, but they must hang together.
#[test]
fn the_net_of_people_is_whole() {
    assert_eq!(all().each_ref().map(|n| n.triangles.len() * 2), [636, 404, 190], "the least that a face has where somebody talks, where somebody fights, and what a crowd can give");
    assert!(of(true).iter().all(|n| n.triangles.len() == 95) && of(false).iter().all(|n| n.triangles.len() > 200), "a net without a hole for the mouth is only for who never opens it");
    for net in all() {
    let mut place: Vec<u32> = (0..net.of.0 as u32).collect();
    for c in &net.cuts { let (a, b) = (place[c[0] as usize].min(place[c[1] as usize]), place[c[0] as usize].max(place[c[1] as usize])); place.iter_mut().filter(|p| **p == b).for_each(|p| *p = a) }
    let (mut ways, mut seen) = (std::collections::BTreeMap::new(), std::collections::BTreeSet::new());
    for t in &net.triangles {
        let mut q = t.map(|i| place[i as usize]);
        assert!(q[0] != q[1] && q[1] != q[2] && q[0] != q[2], "{t:?} is a line");
        for k in 0..3 { assert!(ways.insert([q[k], q[(k + 1) % 3]], t).is_none(), "two triangles go the same way along an edge of {t:?}") }
        q.sort_unstable();
        assert!(seen.insert(q), "{t:?} is there twice");
    }
    // The rims of a half: one that goes over the middle, the neck and the mouth, and one around the eye.
    let mut open: std::collections::BTreeMap<u32, u32> = ways.keys().filter(|w| !ways.contains_key(&[w[1], w[0]])).map(|w| (w[0], w[1])).collect();
    let mut rings = vec![];
    while let Some((&first, _)) = open.iter().next() {
        let (mut n, mut p) = (0, first);
        while let Some(q) = open.remove(&p) { p = q; n += 1 }
        assert_eq!(p, first, "a rim that does not close");
        rings.push(n);
    }
    rings.sort_unstable();
    assert_eq!(rings.len(), 2, "{rings:?}");
    assert!(if net.triangles.len() == 95 { rings[0] == 5 } else { (8..=18).contains(&rings[0]) }, "the eye has {} points", rings[0]);
    // What is raised is raised a little, and is a point of the net.
    let used: std::collections::BTreeSet<u32> = net.triangles.iter().flatten().copied().collect();
    assert!(net.lifts.iter().all(|(p, l)| used.contains(p) && l.abs() <= 0.25), "{:?}", net.lifts);
    }
}

/// `FNVPS2_GAME=<folder> cargo test --release -p actor --test net -- --ignored --nocapture`. Who talks near by, who fights outdoors, and who is one of many; `FNVPS2_PEOPLE=<id,...>`: others.
#[test]
#[ignore = "needs the game"]
fn people_who_are_seen_from_near_have_the_net_and_no_triangle_more() {
    let game = gamedata::Game::open(std::path::Path::new(&std::env::var("FNVPS2_GAME").expect("FNVPS2_GAME"))).unwrap();
    let people = game.people().unwrap();
    let ids = std::env::var("FNVPS2_PEOPLE").unwrap_or("00104C0C,00104E84,00104C7F,00104C76".into());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let ids: Vec<&str> = ids.split(',').collect();
    std::thread::scope(|s| for _ in 0..2 { s.spawn(|| while let Some(id) = ids.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
        let who = people.who(id).unwrap();
        for (triangles, own) in [(600usize, 190usize), (1066, 404), (1616, 636)] {
            let options = actor::Options { triangles, ..actor::Options::default() };
            let (a, notes, models, _) = actor::beside(&game, &who, &options).unwrap();
            assert!(notes.iter().any(|n| *n == format!("the head is the net of {own} triangles")), "{id}, {triangles}: {notes:?}");
            let body = &models.made;
            let of = |g: Group| (0..body.triangles.len()).filter(|&i| body.vertices[body.triangles[i][0] as usize].group == g && body.tri_tags.get(i).is_none_or(|t| t & 24 == 0)).map(|i| body.triangles[i]).collect::<Vec<_>>();
            let face = of(Group::Face);
            assert_eq!(face.len(), own, "{id}, {triangles}: the net has lost triangles, or something else is a face too");
            // Its holes: two eyes, the neck, and a mouth where it can open.
            let place = |i: u32| body.vertices[i as usize].position.map(|x| (x + 0.0).to_bits());
            let ways: std::collections::BTreeSet<_> = face.iter().flat_map(|t| (0..3).map(|k| (place(t[k]), place(t[(k + 1) % 3])))).collect();
            let mut open: std::collections::BTreeMap<_, _> = ways.iter().filter(|w| !ways.contains(&(w.1, w.0))).copied().collect();
            let mut holes = 0;
            while let Some((&first, _)) = open.iter().next() { let mut p = first; while let Some(q) = open.remove(&p) { p = q } holes += 1 }
            let moving = |k: usize| a.points.iter().filter(|p| length(p.shift[k]) > 0.05).count();
            if triangles < 800 {
                assert_eq!((holes, of(Group::Mouth).len(), moving(0)), (3, 0, 0), "{id}: a mouth that never opens needs neither a hole nor what is behind it");
                // Without a net it had 600 and at most 16 of the closed skin's caps.
                assert!(a.triangles.len() <= 600, "{id}: {} triangles", a.triangles.len());
                println!("{id}, {triangles}: {} triangles, {} points", a.triangles.len(), a.points.len());
                continue
            }
            assert_eq!(holes, 4, "{id}, {triangles}");
            // The face's share is 0.35 and 70 more for what moves; what the net leaves of it is not used, and a closed skin gives up 12 more. The caps come on top.
            let most = triangles - ((triangles as f32 * 0.35) as usize + 70).saturating_sub(own) - if triangles < 1600 { 12 } else { 0 } + 32;
            assert!(a.triangles.len() <= most, "{id}, {triangles}: {} triangles, {most} at most", a.triangles.len());
            assert!(moving(0) >= 40 && moving(1) >= 6, "{id}, {triangles}: {} points of the mouth and {} of the lids move", moving(0), moving(1));
            println!("{id}, {triangles}: {} triangles, {} points; {} move with the mouth, {} with the lids", a.triangles.len(), a.points.len(), moving(0), moving(1));
        }
    }); });
}
