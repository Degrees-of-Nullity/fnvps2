//! `thing <game> <room.dat> <cast.dat> <form id> <out folder>`: a thing that has a model of its own, as the game's model is and as it is on the disc: from right in front of it, from two
//! steps before it, and from the start of the room. The pictures show the game's art: they stay in build/. The things of the cast are drawn where the story puts the first of each part.
use gamedata::Game;
use room::preview::{draw_deep, Camera, HEIGHT, WIDTH};
use room::{Alpha, Collision, Image, Mesh, Point, Room};
use std::collections::BTreeMap;

fn made(textures: Vec<room::Indexed>, meshes: &[Mesh]) -> Room {
    let mut r = Room::build([0.0; 3], 0.0, textures, meshes, Collision::build(&[]).unwrap());
    r.background = [0; 3];
    r
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().collect();
    let hex = |s: &str| u32::from_str_radix(s, 16);
    let game = Game::open(std::path::Path::new(&a[1]))?;
    let places = game.places()?;
    let room = Room::read(&std::fs::read(&a[2])?)?;
    let cast = std::fs::read(&a[3])?;
    let models = cast.windows(8).position(|w| w == b"MODL\x02\0\0\0").ok_or("no models")?;
    let (textures, parts) = room::model::read(&cast[models..])?;
    let it = places.placed(room.id).into_iter().find(|p| Some(p.id) == hex(&a[4]).ok()).ok_or("it is not in that room")?;
    let path = it.base.and_then(|b| places.thing(b)).and_then(|t| t.model).ok_or("no model")?;
    let file = game.model(&path)?;
    let grade = places.grade(room.id).texture();
    std::fs::create_dir_all(&a[5])?;
    // The light on it, as the engine takes it from the nearest place.
    let light = room.light.as_ref().map_or([1.0; 3], |l| {
        let near = (0..l.spots.len()).min_by(|x, y| { let d = |i: usize| (0..3).map(|k| (l.at(i)[k] - it.at.translation[k]).powi(2)).sum::<f32>(); d(*x).total_cmp(&d(*y)) }).unwrap_or(0);
        let s = &l.spots[near];
        s.color.map(|c| f32::from(c) / 128.0 * (0.5 + f32::from(s.flat) / 510.0))
    });
    println!("light on it {light:.2?}");
    let place = |p: [f32; 3], scale: f32| it.at.place(p.map(|v| v / scale.max(1e-6)));
    // The game's own: every shape, its whole pictures, the same light.
    let model = convert::model::read(&file).amid(0.5);
    let (mut pictures, mut meshes) = (vec![], vec![]);
    let mut order: Vec<_> = model.parts.iter().collect();
    order.sort_by_key(|p| p.alpha);
    for p in order {
        let Ok(i) = game.picture(convert::texture::file(&p.texture), 1024) else { continue };
        let mut i = Image { width: i.width, height: i.height, rgba: i.rgba };
        i.mix(&grade);
        let up = |n: [f32; 3]| 0.82 + 0.24 * n[2];
        let points = (0..p.positions.len()).map(|k| Point { position: place(p.positions[k], 1.0), normal: [0.0; 3], uv: p.uvs[k], color: std::array::from_fn(|c| (p.colors[k][c] * up(p.normals[k]) * light[c]).min(1.9)) }).collect();
        println!("game's: {:5} triangles, {}x{} {:?} {}", p.triangles.len(), i.width, i.height, p.alpha, p.texture);
        meshes.push(Mesh { texture: pictures.len(), points, triangles: p.triangles.clone() });
        pictures.push(i.index(p.alpha));
    }
    let real = made(pictures, &meshes);
    // As it is on the disc: the part whose reach and place are those of this model.
    let far = |v: &mut dyn Iterator<Item = [f32; 3]>| v.map(|p| p.iter().map(|x| x * x).sum::<f32>().sqrt()).fold(0.0, f32::max);
    let reach = far(&mut model.parts.iter().flat_map(|p| p.positions.iter().map(|q| q.map(|v| v * it.at.scale))));
    let which = std::env::var("PART").ok().and_then(|p| p.parse().ok()).unwrap_or_else(|| (0..parts.len()).min_by(|x, y| { let d = |i: usize| (far(&mut parts[i].iter().flat_map(|b| b.1.iter().map(|v| v.position))) - reach).abs(); d(*x).total_cmp(&d(*y)) }).unwrap());
    let mut by: BTreeMap<usize, Mesh> = BTreeMap::new();
    for (t, corners) in &parts[which] {
        let m = by.entry(*t).or_insert_with(|| Mesh { texture: *t, ..Default::default() });
        for v in corners {
            m.triangles.extend((m.points.len() % 3 == 0).then_some([0, 1, 2].map(|k| m.points.len() as u32 + k)));
            m.points.push(Point { position: place(v.position, it.at.scale), normal: [0.0; 3], uv: v.uv, color: std::array::from_fn(|c| f32::from(v.color[c]) / 128.0 * light[c]) });
        }
    }
    for (t, m) in &by { println!("disc's part {which}: {:5} triangles on texture {t} of {}x{} {:?}", m.triangles.len(), textures[*t].width, textures[*t].height, textures[*t].alpha) }
    let mut disc: Vec<Mesh> = by.into_values().collect();
    disc.sort_by_key(|m| textures[m.texture].alpha);
    let ours = made(textures.clone(), &disc);
    // Its front: that of the pane or, without one, of what is asked for.
    let middle: [f32; 3] = std::array::from_fn(|k| { let v: Vec<f32> = meshes.iter().flat_map(|m| &m.points).map(|p| p.position[k]).collect(); (v.iter().copied().fold(f32::MAX, f32::min) + v.iter().copied().fold(f32::MIN, f32::max)) / 2.0 });
    let front: [f32; 2] = std::env::var("FRONT").ok().map(|f| f.parse::<f32>().unwrap().to_radians()).map_or_else(|| {
        let p = meshes.iter().zip(&real.textures).find(|(_, t)| t.alpha == Alpha::Blend).map_or(&meshes[0], |m| m.0);
        let q = p.triangles[0].map(|i| p.points[i as usize].position);
        let n = room::collision::normal(&q).unwrap();
        [n[0], n[1]]
    }, |f| [f.cos(), f.sin()]);
    let turn = |x: f32, y: f32| y.atan2(x);
    let eye = room.spawn[2] + 114.0;
    let before = |d: f32| { let e = [middle[0] + front[0] * d, middle[1] + front[1] * d, eye]; Camera { eye: e, yaw: turn(-front[0], -front[1]), pitch: ((middle[2] - eye) / d).atan() } };
    let start = room.spawn;
    let start = [std::env::var("FROM_X").map_or(start[0], |v| v.parse().unwrap()), std::env::var("FROM_Y").map_or(start[1], |v| v.parse().unwrap()), eye];
    let views = [("front", before(75.0)), ("steps", before(170.0)), ("bed", Camera { eye: start, yaw: turn(middle[0] - start[0], middle[1] - start[1]), pitch: -0.05 })];
    for (name, cam) in &views {
        let (c, d, _) = draw_deep(&room, cam);
        let over = |with: &Room| -> Vec<u8> {
            let (tc, td, _) = draw_deep(with, cam);
            (0..WIDTH * HEIGHT).flat_map(|i| { let from = if td[i] > d[i] { &tc } else { &c }; [from[i * 3], from[i * 3 + 1], from[i * 3 + 2]] }).collect()
        };
        for (whose, with) in [("game", &real), ("disc", &ours)] {
            let mut f = format!("P6\n{WIDTH} {HEIGHT}\n255\n").into_bytes();
            f.extend(over(with));
            std::fs::write(format!("{}/{name}_{whose}.ppm", a[5]), f)?;
        }
    }
    Ok(())
}
