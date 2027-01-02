//! The laws of docs/invariants.md that are tested. `console` runs the engine's code with the
//! rounding of the PS2 (towards zero, no denormals).

mod scene;
use room::{Collision, Mesh, Room};
use scene::*;

/// Rooms up to `far` in size, `out` from the origin.
fn rooms_without_holes(far: f32, out: f32, rounds: u32) {
    let models = empty_models();
    let mut seen = 0;
    for seed in 0..rounds {
        let mut r = Random(seed * 7919 + 1);
        let middle = r.point(out);
        let c = camera(&mut r, middle, 100.0);
        let t = soup(&mut r, c.eye, 200, far);
        let (room, t) = rounded_room(&t, 3);
        for console in [false, true] {
            let (drawn, used) = draw(&room, &models, &Scene::new(c), console);
            assert_eq!(used.clip_lost, 0);
            let (n, hole) = holes(&Eye::new(&c), &double(&t), &drawn, &mut r, f64::from(out + far));
            assert!(hole.is_none(), "seed {seed}, console {console}: {} {c:?}", hole.unwrap());
            seen += n;
        }
    }
    println!("{seen} points seen");
    assert!(seen > 20 * rounds as usize);
}

#[test]
fn coverage_of_rooms() {
    rooms_without_holes(2000.0, 0.0, 200);
}
#[test]
fn coverage_of_large_rooms() {
    rooms_without_holes(12_000.0, 0.0, 200);
}
#[test]
fn coverage_far_from_the_origin() {
    rooms_without_holes(2000.0, 32_000.0, 200);
}

#[test]
fn coverage_of_parts() {
    let room = room_of(&[], 1);
    let (mut seen, mut called, mut listed) = (0, 0, 0);
    for seed in 0..300 {
        let mut r = Random(seed * 104_729 + 3);
        let c = camera(&mut r, [0.0; 3], 1000.0);
        let eye = Eye::new(&c);
        // One figure of eight parts, each with its own triangles.
        let shapes: Vec<Vec<Tri>> = (0..PARTS).map(|_| (0..30).map(|_| { let m = r.point(20.0); std::array::from_fn(|_| { let p = r.point(12.0); std::array::from_fn(|i| m[i] + p[i]) }) }).collect()).collect();
        let parts: Vec<Vec<Mesh>> = shapes.iter().enumerate().map(|(i, t)| painted(t, 2, i * 30)).collect();
        let models = File::models(&room::model::write(&vec![plain(); 6], &parts));
        let mut scene = Scene::new(c);
        let mut world = vec![];
        for (i, shape) in shapes.iter().enumerate() {
            let away = [15.0, 60.0, 500.0][r.below(3) as usize];
            // Half of them ahead, where many lie wholly on the screen.
            let ahead = if i % 2 == 0 { away * 2.0 } else { 0.0 };
            let q = r.point(away * if i % 2 == 0 { 0.4 } else { 1.0 });
            let p: V3 = std::array::from_fn(|k| q[k] + eye.axis[2][k] as f32 * ahead);
            let size = [1.0, 0.6, 0.2, 0.01][r.below(4) as usize];
            let f = turned(&mut r, std::array::from_fn(|k| c.eye[k] + p[k]), size);
            scene.place(i as i32, f);
            world.extend(shape.iter().map(|t| t.map(|p| placed(&f, p))));
        }
        for console in [false, true] {
            let (drawn, used) = draw(&room, &models, &scene, console);
            assert_eq!(used.clip_lost, 0);
            called += used.called;
            listed += PARTS as u32 - used.called;
            let (n, hole) = holes(&eye, &world, &drawn, &mut r, 1100.0);
            assert!(hole.is_none(), "seed {seed}, console {console}: {} {c:?}", hole.unwrap());
            seen += n;
        }
    }
    println!("{seen} points seen, {called} parts called, {listed} listed or off the screen");
    assert!(seen > 5000 && called > 500 && listed > 500);
}

#[test]
fn a_part_on_the_screen_is_not_left_out() {
    let mut r = Random(5);
    let mut near = 0;
    for _ in 0..200_000 {
        let c = camera(&mut r, [0.0; 3], 500.0);
        let eye = Eye::new(&c);
        let reach = 5.0 + r.unit() * 40.0;
        // A vertex on the screen, as far from the part's origin as the file says.
        let (z, [sx, sy]) = (8.0 + r.unit() * 300.0, scales().map(|v| v as f32 * (1.0 + c.closer).powi(2)));
        let v = [r.around(255.0) * z / sx, r.around(223.0) * z / sy, z];
        let d = r.point(1.0);
        let l = dot(d, d).sqrt() as f32;
        if l < 0.1 {
            continue;
        }
        let at: V3 = std::array::from_fn(|i| c.eye[i] + (0..3).map(|k| eye.axis[k][i] as f32 * v[k]).sum::<f32>() + d[i] / l * reach);
        let f = turned(&mut r, at, 1.0);
        assert!(!unsafe { law_misses(&c, &f, reach * 1.0001) }, "a vertex at {v:?} of the view is seen, its part of reach {reach} at {at:?} is left out: {c:?}");
        near += 1;
    }
    assert!(near > 100_000);
}

/// 1.1, called parts: what is let through uncut lies in the safe volume with all of its reach, with any lens. Parts are put where it is closest.
#[test]
fn a_part_that_is_let_through_is_safe_whole() {
    let [sx, sy] = scales();
    let (mut held, mut near) = ([0; 3], f64::MAX);
    let mut r = Random(6);
    for i in 0..300_000 {
        let lens = i % 3;
        let c = Camera { closer: [0.0, 0.3, 4.0][lens], ..camera(&mut r, [0.0; 3], 500.0) };
        let (eye, k) = (Eye::new(&c), 1.0 + f64::from(c.closer));
        let reach = 5.0 + r.unit() * 40.0;
        let z = reach + 7.0 + r.unit() * 300.0;
        // So far aside that it is a little less or more than the reach to the border.
        let limit = 0.98 * 2047.0;
        let edge = |r: &mut Random, s: f64| (r.below(2) as f64 * 2.0 - 1.0) * (limit * f64::from(z) - (0.9 + 0.3 * f64::from(r.unit())) * f64::from(reach) * limit.hypot(s * k)) / (s * k);
        let mut v = [f64::from(r.around(0.5)) * f64::from(z), f64::from(r.around(0.5)) * f64::from(z), f64::from(z)];
        if r.below(2) == 0 { v[0] = edge(&mut r, sx) } else { v[1] = edge(&mut r, sy) }
        let at: V3 = std::array::from_fn(|i| c.eye[i] + (0..3).map(|j| eye.axis[j][i] * v[j] / if j < 2 { k } else { 1.0 }).sum::<f64>() as f32);
        let f = turned(&mut r, at, 1.0);
        if !unsafe { law_holds(&c, &f, reach) } {
            continue;
        }
        held[lens] += 1;
        let seen = eye.see(at.map(f64::from));
        let free = [(limit * seen[2] - seen[0].abs() * sx) / limit.hypot(sx * k), (limit * seen[2] - seen[1].abs() * sy) / limit.hypot(sy * k), seen[2] - 6.12].into_iter().fold(f64::MAX, f64::min) - f64::from(reach);
        near = near.min(free);
        assert!(free > -1e-3, "a part of reach {reach} at {seen:?} is let through and lies {free} beyond: {c:?}");
    }
    println!("let through {held:?}, the nearest {near} from the border");
    assert!(held.iter().all(|&h| h > 10_000), "{held:?}");
}

#[test]
fn the_gun_in_the_hands_is_drawn_whole() {
    let file = roomtool::figures::build();
    let (room, models) = (room_of(&[], 1), File::models(&file));
    let u = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().unwrap()) as usize;
    let part = u(28) + GUN as usize * 16;
    let triangles: usize = (u(part)..u(part) + u(part + 4)).map(|b| u(u(32) + b * 48 + 8) / 3).sum();
    for i in 0..=20 {
        for k in 0..=26 {
            for down in [0.0, 0.2, 0.5, 3.0] {
                let mut scene = Scene::new(Camera { eye: [100.0, -50.0, 114.0], yaw: 0.7, pitch: 0.3, roll: 0.4, closer: 0.3 });
                scene.has_held = true;
                scene.held = Placed { part: GUN, tint: [1.75; 3], ..Default::default() };
                unsafe { law_held(i as f32 / 20.0, k as f32 * 0.05, down, &mut scene.held.frame) };
                for console in [false, true] {
                    let (drawn, _) = draw(&room, &models, &scene, console);
                    assert_eq!(drawn.len(), triangles, "kick {i}/20, reload {k}, down {down}");
                }
            }
        }
    }
}

/// A point that the EE takes for safe is one that VU1 draws. Points are put where it is closest.
/// Prints how much of the margin rounding uses up, for rooms at different distances.
#[test]
fn safe_points_are_drawn_by_vu1() {
    let [sx, sy] = scales().map(|s| s as f32);
    for far in [2000.0f32, 8000.0, 32_000.0] {
        let (mut worst, mut tried) = (f32::MAX, 0);
        let mut r = Random(far as u32);
        for _ in 0..300_000 {
            let c = Camera { eye: r.point(far / 1.7321), yaw: r.around(3.14), pitch: r.around(1.4), roll: r.around(3.14), closer: [0.0, 0.3, 4.0][r.below(3) as usize] };
            let nearer = 1.0 + c.closer;
            let z = 6.12 * if r.below(3) == 0 { 1.0 + r.unit() } else { 1.0 };
            let edge = |r: &mut Random, s: f32| [-1.0, 1.0, r.around(1.0)][r.below(3) as usize] * z * 2047.0 * 0.98 / s;
            let v = [edge(&mut r, sx * nearer), edge(&mut r, sy * nearer), z];
            let axis = Eye::new(&c).axis;
            let p: V3 = std::array::from_fn(|i| c.eye[i] + (0..3).map(|k| axis[k][i] as f32 * v[k] / if k < 2 { nearer } else { 1.0 }).sum::<f32>() + r.around(far * 2e-7));
            for console in [false, true] {
                let (mut planes, mut vu) = ([0.0f32; 5], [0.0f32; 4]);
                unsafe { law_point(&c, p.as_ptr(), console, planes.as_mut_ptr(), vu.as_mut_ptr()) };
                if planes.iter().any(|d| *d < 0.0) {
                    continue;
                }
                tried += 1;
                worst = worst.min(vu[3] - vu[..3].iter().map(|v| v.abs()).fold(0.0, f32::max));
                assert!(worst >= 0.0, "{c:?} {p:?} {planes:?} {vu:?}");
            }
        }
        // At least 0.1224 is there: 2 % of the least distance, and twice that for the depth.
        println!("up to {far}: {:.1} % of the margin used, {tried} points", (1.0 - worst / 0.1224) * 100.0);
        assert!(tried > 10_000);
    }
}

#[test]
fn packets_fit() {
    assert!(unsafe { law_packets_fit() });
}

/// The longest chains one can ask for: everything on the screen, and every texture change.
#[test]
fn chains_fit() {
    let mut r = Random(11);
    // Triangles just ahead of the near plane that cross it, so that all are cut.
    let c = Camera::default();
    let cross = |r: &mut Random| -> Tri { [[-5.0 - r.unit(), r.around(3.0), r.around(2.0)], [90.0, r.around(30.0), r.around(30.0)], [90.0, r.around(30.0), r.around(30.0)]] };
    let many: Vec<Tri> = (0..24 * 6000).map(|_| cross(&mut r)).collect();
    let mut file = Room::build([0.0; 3], 0.0, vec![plain(); 2], &painted(&many, 2, 0), Collision::build(&[]).unwrap()).write();
    let shape: Vec<Tri> = (0..24 * 60).map(|_| cross(&mut r)).collect();
    let mut model = room::model::write(&vec![plain(); 6], &vec![painted(&shape, 2, 0); PARTS]);
    // One part of the things is larger than the others.
    let pane = room::Image::from_fn(8, 8, |_, _| [255, 255, 255, 90]).index(room::Alpha::Blend);
    let mut thing = room::model::write(&[plain(), plain(), pane.clone(), pane], &(1..=9).map(|n| painted(&shape[..24 * n], 2, 0)).collect::<Vec<_>>());
    let u = |d: &[u8], at: usize| u32::from_le_bytes(d[at..at + 4].try_into().unwrap()) as usize;
    let mut scene = Scene::new(c);
    let straight = Frame { axis: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], at: [0.0; 3] };
    for i in 0..PLACED {
        scene.place((i % PARTS) as i32, straight);
    }
    scene.has_held = true;
    scene.held = scene.placed[0];
    (scene.has_other, scene.other) = (true, scene.placed[0]);
    scene.things = [Placed { part: 8, frame: straight, tint: [1.0; 3] }; THINGS];
    scene.thing_count = THINGS as u32;
    // Actors of different sizes, whose batches change texture every time.
    let skins: Vec<skin::Skin> = (0..ACTORS)
        .map(|i| {
            let is_picked = i == ACTORS - 1;
            let mut points: Vec<_> = (0..30).flat_map(|_| cross(&mut r)).map(|p| vec![(0, 1.0, p)]).collect();
            if is_picked {
                points[0][0].0 = 1;
            }
            let mut triangles: Vec<_> = if i == 0 {
                (0..4).map(|t| ((t % 2) as u32, [t * 3, t * 3 + 1, t * 3 + 2], [1, 2, 3])).collect()
            } else {
                vec![]
            };
            triangles.extend((0..24 * (3 + i)).map(|t| {
                let idx = if is_picked && t % 24 == 0 { [0, 1, 2] } else { [t % 30 * 3, t % 30 * 3 + 1, t % 30 * 3 + 2] };
                ((t / 24 % 2) as u32, idx, [1, 2, 3])
            }));
            let bones = if is_picked { vec![(None, [0.0; 3]), (Some(0), [0.0; 3])] } else { vec![(None, [0.0; 3])] };
            skin::Skin { bones, points, triangles, textures: 2, normals: vec![] }
        })
        .collect();
    let cast: Vec<File> = skins
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let mut bytes = s.write();
            if i == 0 {
                let boff = u(&bytes, 44);
                for k in 0..4 {
                    bytes[boff + k * 16 + 12..boff + k * 16 + 16].copy_from_slice(&2u32.to_le_bytes());
                }
            }
            File::actor(&bytes)
        })
        .collect();
    let pose = [Joint { turn: [0.0, 0.0, 0.0, 1.0], at: [0.0, 0.0, 0.0, 1.0] }; 2];
    let pick_parts: [u8; 2] = [0, 1];
    for i in 0..ACTORS {
        scene.stand(i as u32, &pose, [0.0; 3], 0.0);
    }
    scene.actors[ACTORS - 1].parts = pick_parts.as_ptr();
    scene.actors[ACTORS - 1].part = 1;
    scene.actors[ACTORS - 1].pick_rgb = [224, 160, 58];
    scene.actors[0].gone_mask = 1 << 1;
    scene.has_sever = true;
    scene.sever = ActorSever { who: 0, part: 2, pad: [0; 3], pose: pose.as_ptr(), feet: [0.0; 3], yaw: 0.0, lit: EVEN };
    for i in 0..SPRITES {
        scene.sprites[i] = Sprite { at: [50.0, 0.0, 0.0], size: 2.0, turn: 0.0, texture: 4 + (i as u32 & 1), color: [128; 4], add: false };
    }
    scene.sprite_count = SPRITES as u32;
    for i in 0..ACTORS {
        scene.shadows[i] = Shadow { at: [50.0, 0.0, -20.0], radius: 10.0, normal: [0.0, 0.0, 1.0], alpha: 52, pad: [0; 3] };
    }
    scene.shadow_count = ACTORS as u32;
    let texels = vec![Block([0x5a; 16]); 80 * 96 / 32];
    scene.quads.picture = texels.as_ptr().cast();
    // The first run ends with most of the quads, all others are as short as they can be.
    for i in 0..QUADS {
        let last = (i + QUAD_RUNS).saturating_sub(QUADS) as u16;
        scene.quad(Quad { at: [3, 5], size: [20, 20], texel: [0; 2], piece: [8; 2], color: 0x8010_2030, texture: last % 2 });
    }
    let all = |file: &[u8], model: &[u8], thing: &[u8], called: Option<bool>| {
        let (file, model, thing) = (File::room(file), File::models(model), File::things(thing));
        let files = Files { room: &file, models: &model, things: Some(&thing), cast: cast.iter().collect() };
        match called {
            None => paint(&files, &scene, false).used,
            Some(called) => paint_one(&files, &scene, false, called).used,
        }
    };
    let plain_order = all(&file, &model, &thing, None);
    // The files stay valid when neighbours never share a texture.
    for i in 0..u(&file, 12) {
        let at = u(&file, 24) + i * 48;
        file[at] = i as u8 & 1;
        file[at + 44] = [2, 0, 6, 0][i % 4]; // and every second one hangs on a wall
    }
    for d in [&mut model, &mut thing] {
        for i in 0..u(d, 16) {
            let at = u(d, 32) + i * 48;
            d[at] = i as u8 & 1;
        }
    }
    // The last two batches of the largest part are clear panes, which are drawn apart.
    let last = u(&thing, 28) + 8 * 16;
    let end = u(&thing, last) + u(&thing, last + 4);
    for (i, texture) in [(end - 2, 2), (end - 1, 3)] {
        let at = u(&thing, 32) + i * 48;
        thing[at] = texture;
    }
    let worst = all(&file, &model, &thing, None);
    println!("{plain_order:?}\n{worst:?}");
    assert!(worst.cut_batches >= 96 && worst.clip_lost > 0);
    assert_eq!((worst.actors, worst.quads, worst.quads_lost), (ACTORS as u32, QUADS as u32, 0));
    let listed = all(&file, &model, &thing, Some(false));
    assert_eq!(listed.words, listed.bound, "nothing is set aside in vain");
}

/// 1.14. A picture 2 units before its wall, seen from where a step of the depth is about as long: what is marked comes 2.5 steps nearer for each layer,
/// also where it is cut at the near plane, and nothing moves on the screen or changes otherwise.
#[test]
fn what_hangs_on_a_wall_is_drawn_before_it() {
    let sheet = |x: f32, half: f32, middle: f32| -> [Tri; 2] {
        let p = |y: f32, z: f32| [x, middle + y * half, middle + z * half];
        [[p(-1.0, -1.0), p(1.0, -1.0), p(1.0, 1.0)], [p(-1.0, -1.0), p(1.0, 1.0), p(-1.0, 1.0)]]
    };
    let models = empty_models();
    for (wall, lies, cut) in [(893.0, 890.9, false), (1430.0, 1427.5, false), (40.0, 38.0, true)] {
        // For what is cut, both go on behind the eye.
        let slanted = |t: Tri| -> Tri { if cut { t.map(|p| if p[1] < 0.0 { [-30.0, p[1], p[2]] } else { p }) } else { t } };
        let all: Vec<Tri> = sheet(wall, 400.0, 0.0).into_iter().zip(sheet(lies, 28.0, 2.0)).flat_map(|(w, p)| [slanted(w), slanted(p)]).collect();
        let plain_room = Room::build([0.0; 3], 0.0, vec![plain(); 2], &painted(&all, 2, 0), Collision::build(&[]).unwrap()).write();
        let u = |d: &[u8], at: usize| u32::from_le_bytes(d[at..at + 4].try_into().unwrap()) as usize;
        for console in [false, true] {
            let of = |layers: u8| {
                let mut file = plain_room.clone();
                for i in 0..u(&file, 12) {
                    let at = u(&file, 24) + i * 48;
                    if u(&file, at) == 1 { file[at + 44] = layers << 1 }
                }
                draw(&File::room(&file), &models, &Scene::new(Camera::default()), console).0
            };
            let before = of(0);
            assert_eq!(before.iter().any(|d| d.cut != 0), cut);
            // How many steps the picture is before the wall.
            let steps = |all: &[Drawn]| {
                let of = |texture: u32| all.iter().filter(move |d| d.texture == texture).flat_map(|d| d.at.map(|p| p[2]));
                of(2).fold(f32::MAX, f32::min) - of(1).fold(0.0, f32::max)
            };
            assert!(cut || steps(&before) <= 1.0, "it is lost in the wall: {}", steps(&before));
            for layers in 1..=3 {
                let now = of(layers);
                assert_eq!(now.len(), before.len());
                let mut hung = 0;
                for (a, b) in before.iter().zip(&now) {
                    // The number of a texture in the picture counts from one.
                    let more = if a.texture == 2 { hung += 1; 2.5 * f32::from(layers) } else { 0.0 };
                    for (p, q) in a.at.iter().zip(&b.at) {
                        assert_eq!(p[..2], q[..2]);
                        assert!((q[2] - p[2] - more).abs() < 1.0, "{layers} layers, {wall}: {p:?} {q:?}"); // both are whole steps
                    }
                    assert_eq!((a.color, a.uv, a.texture, a.cut), (b.color, b.uv, b.texture, b.cut));
                }
                assert!(hung >= 2 && (cut || steps(&now) >= 2.0));
            }
        }
    }
}

/// The format allows parts that share their batches.
#[test]
fn parts_with_the_same_batches() {
    let mut d = roomtool::figures::build();
    let u = |d: &[u8], at: usize| u32::from_le_bytes(d[at..at + 4].try_into().unwrap());
    let (parts, batches) = (u(&d, 28) as usize, u(&d, 16));
    for i in 0..PARTS {
        for (k, v) in [0, batches, 1e6f32.to_bits()].iter().enumerate() {
            d[parts + i * 16 + k * 4..][..4].copy_from_slice(&v.to_le_bytes());
        }
    }
    let models = File::models(&d);
    let mut scene = Scene::new(Camera { eye: [-300.0, 0.0, 0.0], ..Default::default() });
    for i in 0..PARTS {
        scene.place(i as i32, Frame { axis: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], at: [0.0; 3] });
    }
    draw(&room_of(&[], 1), &models, &scene, false);
}

// Movement.

const RADIUS: f64 = 18.0;
const STEP: f64 = 34.05; // with its slack
const HEIGHT: f64 = 124.0;
extern "C" {
    fn core_jump(p: *mut Player);
    fn core_crouch(p: *mut Player, room: *const Block, low: bool) -> bool;
}
const DT: f32 = 1.0 / 30.0; // short enough for one step inside player_move

/// The part of a triangle between the step and the head, seen from above.
fn band(t: &Tri, z: f64, high: f64) -> Vec<[f64; 2]> {
    let mut poly: Vec<[f64; 3]> = t.iter().map(|p| p.map(f64::from)).collect();
    for (sign, limit) in [(1.0, z + STEP), (-1.0, -(z + high))] {
        let mut out = vec![];
        for (i, a) in poly.iter().enumerate() {
            let b = poly[(i + 1) % poly.len()];
            let (da, db) = (sign * a[2] - limit, sign * b[2] - limit);
            if da >= 0.0 {
                out.push(*a);
            }
            if da * db < 0.0 {
                out.push(std::array::from_fn(|k| a[k] + (b[k] - a[k]) * da / (da - db)));
            }
        }
        poly = out;
    }
    poly.iter().map(|p| [p[0], p[1]]).collect()
}
fn from_band(poly: &[[f64; 2]], at: [f64; 2]) -> f64 {
    let (mut best, mut signs) = (f64::MAX, [true; 2]);
    for (i, a) in poly.iter().enumerate() {
        let b = poly[(i + 1) % poly.len()];
        let (d, e) = ([at[0] - a[0], at[1] - a[1]], [b[0] - a[0], b[1] - a[1]]);
        let k = ((d[0] * e[0] + d[1] * e[1]) / (e[0] * e[0] + e[1] * e[1]).max(1e-12)).clamp(0.0, 1.0);
        best = best.min((d[0] - e[0] * k).hypot(d[1] - e[1] * k));
        let turn = e[0] * d[1] - e[1] * d[0];
        signs = [signs[0] && turn > 0.0, signs[1] && turn < 0.0];
    }
    if poly.len() > 2 && (signs[0] || signs[1]) { 0.0 } else { best }
}
/// Distance from the body's axis to the nearest solid beside it; those farther than 40 do not count.
fn clearance(solid: &[Tri], feet: V3) -> f64 {
    clearance_of(solid, feet, HEIGHT)
}
/// The same for a body so high.
fn clearance_of(solid: &[Tri], feet: V3, high: f64) -> f64 {
    let [x, y, z] = feet.map(f64::from);
    let near = |t: &&Tri| (0..2).all(|k| t.iter().any(|p| p[k] > feet[k] - 40.0) && t.iter().any(|p| p[k] < feet[k] + 40.0));
    solid.iter().filter(near).map(|t| from_band(&band(t, z, high), [x, y])).fold(f64::MAX, f64::min)
}
/// Whether the way from `a` to `b` goes through a solid at the height of `a`.
fn crosses(solid: &[Tri], a: V3, b: V3) -> Option<Tri> {
    crosses_of(solid, a, b, HEIGHT)
}
fn crosses_of(solid: &[Tri], a: V3, b: V3, high: f64) -> Option<Tri> {
    let (a2, b2) = ([f64::from(a[0]), f64::from(a[1])], [f64::from(b[0]), f64::from(b[1])]);
    let side = |p: [f64; 2], q: [f64; 2], r: [f64; 2]| (q[0] - p[0]) * (r[1] - p[1]) - (q[1] - p[1]) * (r[0] - p[0]);
    solid.iter().copied().find(|t| {
        let poly = band(t, f64::from(a[2]), high);
        (0..poly.len()).any(|i| {
            let (p, q) = (poly[i], poly[(i + 1) % poly.len()]);
            side(a2, b2, p) * side(a2, b2, q) < 0.0 && side(p, q, a2) * side(p, q, b2) < 0.0
        })
    })
}
fn quad(a: V3, b: V3, c: V3, d: V3) -> [Tri; 2] {
    [[a, b, c], [a, c, d]]
}
fn block(l: V3, h: V3) -> Vec<Tri> {
    let p = |i: usize| [if i & 1 == 0 { l[0] } else { h[0] }, if i & 2 == 0 { l[1] } else { h[1] }, if i & 4 == 0 { l[2] } else { h[2] }];
    [[0, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]].iter().flat_map(|q| quad(p(q[0]), p(q[1]), p(q[2]), p(q[3]))).collect()
}
fn floor(z: f32) -> [Tri; 2] {
    quad([-600.0, -600.0, z], [600.0, -600.0, z], [600.0, 600.0, z], [-600.0, 600.0, z])
}
/// The solids as they are in a file, on whole steps.
fn rounded(solid: &[Tri]) -> Vec<Tri> {
    Collision::build(solid).unwrap().triangles
}
fn solid_room(solid: &[Tri], spawn: V3) -> File {
    File::room(&Room::build(spawn, 0.0, vec![], &[], Collision::build(solid).unwrap()).write())
}
/// A floor with low blocks to step on, walls as thin as paper, slabs overhead and loose triangles.
fn obstacles(r: &mut Random) -> Vec<Tri> {
    let mut s = floor(0.0).to_vec();
    for _ in 0..14 {
        let at = [r.around(250.0), r.around(250.0)];
        let (w, d) = (10.0 + r.unit() * 120.0, 10.0 + r.unit() * 120.0);
        match r.below(4) {
            0 => s.extend(block([at[0], at[1], 0.0], [at[0] + w, at[1] + d, 5.0 + r.unit() * 32.0])),
            1 => {
                let (a, b) = ([at[0], at[1]], [at[0] + r.around(200.0), at[1] + r.around(200.0)]);
                s.extend(quad([a[0], a[1], 0.0], [b[0], b[1], 0.0], [b[0], b[1], 250.0], [a[0], a[1], 250.0]));
            }
            2 => {
                let z = 60.0 + r.unit() * 110.0;
                s.extend(block([at[0], at[1], z], [at[0] + w, at[1] + d, z + 1.0 + r.unit() * 20.0]));
            }
            _ => {
                let p: V3 = [at[0], at[1], r.unit() * 150.0];
                s.push(std::array::from_fn(|_| { let q = r.point(80.0); std::array::from_fn(|i| p[i] + q[i]) }));
            }
        }
    }
    s
}

/// Law: who starts a step clear of all solids ends it clear; and if it starts on the ground, on the same side
/// of everything beside them.
#[test]
fn walking_keeps_clear_and_goes_through_nothing() {
    walking([0.0; 3], 500, 3e-3);
    let near = walking([0.0; 3], 300, 2e-2);
    // As far out as the farthest converted room lies: a step is still a step, less exactly.
    let far = walking([6272.0, -2672.0, 31_189.0], 300, 2e-2);
    assert!((near - far).abs() < near * 0.03, "{near} and {far} units a step");
    // Outdoors the solids keep the world's coordinates.
    let out = walking([-86_016.0, 12_288.0, 8192.0], 300, 2e-2);
    assert!((near - out).abs() < near * 0.03, "{near} and {out} units a step");
}

/// Law: who crouches keeps clear with the lower body, comes under what is too low to stand in, stands up only where there is room for the whole
/// body, and whoever has that room does stand up.
#[test]
fn crouching_keeps_clear_and_nobody_stands_up_into_anything() {
    let (mut under, mut refused, mut stood, mut steps, mut bad) = (0, 0, 0, 0, vec![]);
    for seed in 0..500 {
        let mut r = Random(seed * 40_961 + 3);
        let solid = rounded(&obstacles(&mut r));
        let room = solid_room(&solid, [0.0; 3]);
        let mut p = Player::default();
        unsafe { law_place(&mut p, room.at()) };
        let mut wish = Wish::default();
        for i in 0..400 {
            if i % 20 == 0 {
                wish = Wish { ahead: 0.6, right: r.around(0.4), turn_right: r.around(0.5), up: 0.0 };
                p.yaw = r.around(3.14);
            }
            if i % 50 == 37 {
                unsafe { core_jump(&mut p) };
            }
            let high = |p: &Player| if p.low { 77.0 } else { HEIGHT };
            if i % 15 == 7 {
                let (was, up) = (p, p.low);
                let clear = clearance_of(&solid, p.feet, high(&p)) > RADIUS + 1e-3;
                let there = clearance(&solid, p.feet);
                let does = unsafe { core_crouch(&mut p, room.at(), !up) };
                if !up {
                    assert!(does && p.low, "nothing keeps anybody from crouching");
                } else if clear {
                    refused += usize::from(!does);
                    stood += usize::from(does);
                    if does != !p.low || (does && there < RADIUS - 3e-3) || (!does && there > RADIUS + 3e-3) {
                        bad.push(format!("seed {seed} step {i}: stands {does} with {there} beside: {was:?}"));
                    }
                }
            }
            let before = p;
            unsafe { law_move(&mut p, room.at(), &wish, DT, seed % 2 == 1) };
            if clearance_of(&solid, before.feet, high(&before)) < RADIUS + 1e-3 || before.feet[2] < -900.0 {
                continue;
            }
            steps += 1;
            under += usize::from(p.low && clearance(&solid, p.feet) < RADIUS - 1.0);
            let near = clearance_of(&solid, p.feet, high(&p));
            let through = if before.grounded { crosses_of(&solid, before.feet, p.feet, high(&p)) } else { None };
            if near < RADIUS - 3e-3 || through.is_some() {
                bad.push(format!("seed {seed} step {i}: {near} from a solid, through {through:?}: {before:?} {p:?}"));
            }
        }
    }
    println!("{steps} steps, {under} under something too low to stand in; stood up {stood} times, could not {refused} times");
    assert!(bad.is_empty(), "{} bad: {:#?}", bad.len(), &bad[..bad.len().min(4)]);
    assert!(under > 2000 && refused > 100 && stood > 1000);
}

/// Returns how far one gets in a step.
fn walking(out: V3, rooms: u32, slack: f64) -> f64 {
    let mut gone = 0.0;
    let (mut steps, mut air, mut unclear, mut rose, mut passed) = (0, 0, 0, 0, 0);
    let mut bad = vec![];
    for seed in 0..rooms {
        let mut r = Random(seed * 65_537 + 9);
        let solid: Vec<Tri> = obstacles(&mut r).iter().map(|t| t.map(|p| std::array::from_fn(|i| p[i] + out[i]))).collect();
        let solid = rounded(&solid);
        let room = solid_room(&solid, out);
        let console = seed % 2 == 1;
        let mut p = Player::default();
        unsafe { law_place(&mut p, room.at()) };
        let mut wish = Wish::default();
        for i in 0..400 {
            if i % 20 == 0 {
                wish = Wish { ahead: 1.0, right: r.around(0.7), turn_right: r.around(0.5), up: 0.0 };
                p.yaw = r.around(3.14);
            }
            if i % 50 == 37 {
                unsafe { core_jump(&mut p) };
            }
            let before = p;
            unsafe { law_move(&mut p, room.at(), &wish, DT, console) };
            air += usize::from(!before.grounded);
            if clearance(&solid, before.feet) < RADIUS + slack / 3.0 {
                unclear += 1;
                continue;
            }
            if before.feet[2] < out[2] - 900.0 {
                continue; // fell past the edge of the floor and is put back at the start, which may lie inside something
            }
            if !before.grounded {
                // Clear as well; but one may pass above or below something, so that is only counted.
                passed += usize::from(crosses(&solid, before.feet, p.feet).is_some());
                if clearance(&solid, p.feet) < RADIUS - slack {
                    bad.push(format!("seed {seed} step {i}, in the air: {before:?} {p:?}"));
                }
                continue;
            }
            steps += 1;
            gone += f64::from((p.feet[0] - before.feet[0]).hypot(p.feet[1] - before.feet[1]));
            rose += usize::from(p.feet[2] > before.feet[2]);
            let near = clearance(&solid, p.feet);
            let through = crosses(&solid, before.feet, p.feet);
            if near < RADIUS - slack || through.is_some() {
                bad.push(format!("seed {seed} step {i}: {near} from a solid, through {through:?}: {before:?} {p:?}"));
            }
        }
    }
    println!("{steps} steps, {rose} up, {air} in the air (of these {passed} go through something), {unclear} from a place that was not clear, {} bad", bad.len());
    assert!(bad.is_empty(), "{:#?}", &bad[..bad.len().min(5)]);
    assert!(steps > 60 * rooms as usize && air > 60 * rooms as usize && rose > rooms as usize / 2);
    assert!(unclear * 50 < steps + air, "who starts inside something does not get out");
    gone / steps as f64
}

/// Found by the test above: on a step under a low slab that reaches through a wall, the way out from
/// under the slab led through the wall.
#[test]
fn a_low_slab_over_a_step_does_not_push_through_a_wall() {
    let mut solid = floor(0.0).to_vec();
    solid.extend(quad([-300.0, 0.0, 0.0], [300.0, 0.0, 0.0], [300.0, 0.0, 300.0], [-300.0, 0.0, 300.0]));
    solid.extend(block([60.0, -200.0, 0.0], [300.0, 200.0, 30.0]));
    solid.extend(block([-200.0, -5.0, 135.0], [300.0, 200.0, 140.0]));
    let room = solid_room(&solid, [0.0, 18.5, 0.0]);
    let mut p = Player::default();
    unsafe { law_place(&mut p, room.at()) };
    for _ in 0..60 {
        unsafe { law_move(&mut p, room.at(), &Wish { ahead: 1.0, ..Default::default() }, DT, false) };
        assert!(p.feet[1] > 0.0, "behind the wall: {p:?}");
    }
}

/// 3.5: a valley may be as deep as it likes: whoever walks or falls into it stays there. Only who has nothing at all below is put back.
#[test]
fn a_deep_valley_is_not_the_end_of_the_world() {
    let mut solid = floor(0.0).to_vec();
    solid.extend(quad([600.0, -600.0, 0.0], [4600.0, -600.0, -1800.0], [4600.0, 600.0, -1800.0], [600.0, 600.0, 0.0]));
    solid.extend(quad([4600.0, -600.0, -5000.0], [6000.0, -600.0, -5000.0], [6000.0, 600.0, -5000.0], [4600.0, 600.0, -5000.0]));
    let room = solid_room(&solid, [0.0; 3]);
    let mut p = Player::default();
    unsafe { law_place(&mut p, room.at()) };
    let mut far = 0.0f32;
    for _ in 0..1200 {
        unsafe { law_move(&mut p, room.at(), &Wish { ahead: 1.0, ..Default::default() }, DT, false) };
        assert!(p.feet[0] >= far, "put back from {far}: {p:?}");
        far = p.feet[0];
    }
    assert!(p.feet[2] == -5000.0 && p.grounded, "{p:?}");
    p.feet = [9000.0, 0.0, 0.0];
    p.grounded = false;
    for _ in 0..200 {
        unsafe { law_move(&mut p, room.at(), &Wish::default(), DT, false) };
    }
    assert_eq!(p.feet, [0.0; 3], "nothing was below");
}

/// A closed room whose walls lean, steeper than a floor: a funnel, or one upside down.
fn funnel(r: &mut Random) -> Vec<Tri> {
    let (low, high) = (60.0 + r.unit() * 140.0, 200.0 + r.unit() * 400.0);
    let top = (low + r.around(0.55) * high).max(40.0);
    let p = |i: usize| {
        let w = if i & 4 == 0 { low } else { top };
        [if i & 1 == 0 { -w } else { w }, if i & 2 == 0 { -w } else { w }, if i & 4 == 0 { 0.0 } else { high }]
    };
    [[0, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]].iter().flat_map(|q| quad(p(q[0]), p(q[1]), p(q[2]), p(q[3]))).collect()
}

/// Law: who has a floor below him always has one. Without one, above a wall that leans too much to stand on, one slides
/// down along it to the floor, and not through it. Also in pictures that take a tenth of a second.
#[test]
fn nobody_falls_through_a_steep_wall() {
    let (mut falls, mut above, mut out) = (0, 0, vec![]);
    for seed in 0..2000 {
        let mut r = Random(seed * 7_919 + 1);
        let solid = funnel(&mut r);
        let room = solid_room(&solid, [0.0; 3]);
        let (low, high, top) = (solid[0][0][0].abs(), solid[2][0][2], solid[2][0][0].abs());
        for _ in 0..10 {
            // Also at the end of a long fall: more than his own height in one picture.
            let fall = if r.below(2) == 0 { 0.0 } else { r.unit() * 2500.0 };
            let mut p = Player { feet: [r.around(top), r.around(top), high - 126.0], fall, ..Default::default() };
            if clearance(&solid, p.feet) < RADIUS + 0.01 || (0..2).any(|k| p.feet[k].abs() > low + (top - low) * p.feet[2] / high) {
                continue;
            }
            falls += 1;
            let floored = p.feet[0].abs() < low && p.feet[1].abs() < low;
            above += usize::from(floored);
            let wish = Wish { ahead: r.unit(), right: r.around(1.0), ..Default::default() };
            let dt = if r.below(2) == 0 { 0.1 } else { DT };
            let start = p;
            for _ in 0..120 {
                unsafe { law_move(&mut p, room.at(), &wish, dt, seed % 2 == 1) };
                // Whoever is lost is put back at the start, on the floor: that does not count as an end there.
                if p.feet[2] < if floored { -0.1 } else { -34.1 } {
                    break;
                }
            }
            // The body stands at most a little past the edge of the floor, where the wall is still farther out.
            if !p.grounded || p.feet[2].abs() > 0.1 || (0..2).any(|k| p.feet[k].abs() > low + 9.0) {
                out.push(format!("seed {seed} in steps of {dt}, {low} to {top} wide, {high} high: {start:?} {p:?}"));
            }
        }
    }
    println!("{falls} falls, {above} with a floor below, {} did not end on it", out.len());
    assert!(out.is_empty(), "{:#?}", &out[..out.len().min(4)]);
    assert!(above > 3000 && falls - above > 1000);
}

/// 21.22: a fall is as deep as from its highest point to where it ends, whatever the pictures take, and is told once. Who was put into the air is spared.
#[test]
fn a_fall_is_as_deep_as_from_its_highest_point() {
    let room = solid_room(&block([-200.0, -200.0, 0.0], [200.0, 200.0, 4000.0]), [0.0; 3]);
    let mut r = Random(77);
    for i in 0..4000 {
        let (high, up, dt) = (60.0 + r.unit() * 1500.0, r.unit() * 400.0, [1.0 / 60.0, DT, 0.04, 0.1][i % 4]);
        let mut p = Player { feet: [0.0, 0.0, high], fall: -up, spared: i % 5 == 0, ..Default::default() };
        let mut steps = 0;
        while !p.grounded {
            assert!(steps < 1000 && p.landed.to_bits() == 0);
            unsafe { law_move(&mut p, room.at(), &Wish::default(), dt, i % 2 == 1) };
            steps += 1;
        }
        let deep = if i % 5 == 0 { 0.0 } else { high + up * up / (2.0 * 686.7) };
        assert!((p.landed - deep).abs() < 1.0 && !p.spared, "{} instead of {deep}, pictures of {dt}", p.landed);
        p.landed = 0.0;
        for _ in 0..20 {
            unsafe { law_move(&mut p, room.at(), &Wish { ahead: 0.3, ..Default::default() }, dt, i % 2 == 1) };
        }
        assert_eq!((p.landed.to_bits(), p.drop.to_bits()), (0, 0));
    }
}

/// A closed room full of furniture that one can climb, with gaps behind it that are too narrow for the body. Or only its
/// floor, with nothing around it.
fn furnished(r: &mut Random, walls: bool) -> Vec<Tri> {
    let mut s = block([-200.0, -200.0, 0.0], [200.0, 200.0, 400.0]);
    if !walls {
        s.truncate(2);
    }
    for _ in 0..12 {
        // Along a wall: `along` it, `gap` away from it. Some of it leans.
        let (along, gap) = (r.around(170.0), r.unit() * 34.0);
        let (wide, deep, high) = (15.0 + r.unit() * 60.0, 6.0 + r.unit() * 40.0, 10.0 + r.unit() * 24.0);
        let (low, turn, lean) = (r.below(4) as f32 * 22.0, r.below(4), if r.below(3) == 0 { r.around(0.5) } else { 0.0 });
        let place = |p: V3| {
            let q = [along + p[0], 200.0 - gap - p[1] - p[2] * lean];
            let q = match turn { 0 => q, 1 => [-q[1], q[0]], 2 => [-q[0], -q[1]], _ => [q[1], -q[0]] };
            [q[0], q[1], low + p[2]]
        };
        s.extend(block([-wide, 0.0, 0.0], [wide, deep, high]).iter().map(|t| t.map(place)));
    }
    s
}

/// Law: nobody gets out of a closed room or falls off the edge of the world, whatever stands there; and who is clear of
/// all solids stays so. Found by walking through every converted interior: in one of twenty the player fell into a gap behind some
/// furniture, and the next step pushed him out through the wall.
#[test]
fn nobody_leaves_a_closed_room() {
    let (mut steps, mut air, mut still, mut starts, mut caught) = (0, 0, 0, 0, 0);
    let mut out = vec![];
    for seed in 0..400 {
        let mut r = Random(seed * 40_503 + 3);
        let walls = seed % 4 < 2;
        let solid = rounded(&furnished(&mut r, walls));
        let room = solid_room(&solid, [0.0; 3]);
        for _ in 0..10 {
            // Dropped from under the ceiling, where nothing stands.
            let mut p = Player { feet: [r.around(180.0), r.around(180.0), 200.0], ..Default::default() };
            starts += 1;
            let mut wish = Wish::default();
            for i in 0..360 {
                if i % 30 == 0 {
                    wish = Wish { ahead: r.unit(), right: r.around(0.7), turn_right: r.around(0.8), up: 0.0 };
                    p.yaw = r.around(3.14);
                }
                if i % 60 == 47 {
                    unsafe { core_jump(&mut p) };
                }
                let before = p;
                unsafe { law_move(&mut p, room.at(), &wish, if i % 9 == 0 { 0.1 } else { DT }, seed % 2 == 1) };
                steps += 1;
                air += usize::from(!p.grounded);
                still += usize::from(p.feet == before.feet);
                caught += usize::from(clearance(&solid, p.feet) < RADIUS - 3e-3);
                // Without walls one may stand on what juts out over the edge.
                if walls && (0..2).any(|k| p.feet[k].abs() > 200.0) || p.feet[2] < -0.1 {
                    out.push(format!("seed {seed} step {i}: {before:?} {p:?}"));
                    break;
                }
            }
        }
    }
    println!("{starts} starts, {steps} steps, {air} in the air, {still} without moving, {caught} not clear, {} got out", out.len());
    assert!(out.is_empty(), "{:#?}", &out[..out.len().min(5)]);
    assert_eq!(caught, 0);
    assert!(air > steps / 50 && still < steps / 4);
}

// Pathfinding.

struct Map {
    nav: *mut Nav,
    across: i32,
    down: i32,
    reached: i32,
    cell: f32,
}
impl Drop for Map {
    fn drop(&mut self) {
        unsafe { law_nav_end(self.nav) };
    }
}
const WAYS: [[i32; 2]; 4] = [[1, 0], [0, 1], [-1, 0], [0, -1]];
impl Map {
    fn new(room: &File) -> Map {
        let nav = unsafe { law_nav(room.at()) };
        let (mut size, mut cell) = ([0; 3], 0.0);
        unsafe { law_nav_size(nav, size.as_mut_ptr(), &mut cell) };
        Map { nav, across: size[0], down: size[1], reached: size[2], cell }
    }
    fn cells(&self) -> (Vec<u8>, Vec<u8>, Vec<u16>) {
        let n = (self.across * self.down) as usize;
        let (mut links, mut known, mut distance) = (vec![0; n], vec![0; n], vec![0; n]);
        unsafe { law_nav_cells(self.nav, links.as_mut_ptr(), known.as_mut_ptr(), distance.as_mut_ptr()) };
        (links, known, distance)
    }
    fn beside(&self, c: i32, way: usize) -> Option<i32> {
        let (x, y) = (c % self.across + WAYS[way][0], c / self.across + WAYS[way][1]);
        (x >= 0 && y >= 0 && x < self.across && y < self.down).then(|| y * self.across + x)
    }
    fn centre(&self, c: i32) -> V3 {
        let mut at = [0.0; 3];
        unsafe { law_nav_centre(self.nav, c, at.as_mut_ptr()) };
        at
    }
    fn cell(&self, at: V3) -> i32 {
        unsafe { law_nav_cell(self.nav, at.as_ptr()) }
    }
    fn way(&self, at: V3) -> Option<[f32; 2]> {
        let mut dir = [0.0; 2];
        unsafe { law_nav_way(self.nav, at.as_ptr(), dir.as_mut_ptr()) }.then_some(dir)
    }
    fn goal(&self, at: V3) {
        unsafe { law_nav_goal(self.nav, at.as_ptr()) };
    }
}
/// Walks straight from one place to another as nav_build does.
fn walks(room: &File, from: V3, to: V3) -> bool {
    let mut p = Player { feet: from, grounded: true, ..Default::default() };
    for _ in 0..12 {
        let (x, y) = (to[0] - p.feet[0], to[1] - p.feet[1]);
        let far = x.hypot(y);
        if far < 2.0 {
            return true;
        }
        p.yaw = y.atan2(x);
        let (dt, before) = ((far / 230.0).min(0.09), p.feet);
        unsafe { law_move(&mut p, room.at(), &Wish { ahead: 1.0, ..Default::default() }, dt, false) };
        if !p.grounded || (p.feet[0] - before[0]).hypot(p.feet[1] - before[1]) < 0.5 * 230.0 * dt {
            return false;
        }
    }
    false
}

#[test]
fn ways_are_shortest_and_lead_nearer() {
    let (mut links_seen, mut one_way, mut tried, mut cells) = (0, 0, 0, 0);
    for seed in 0..150u32 {
        let mut r = Random(seed * 31 + 7);
        let room = solid_room(&obstacles(&mut r), [0.0; 3]);
        let map = Map::new(&room);
        let goal = r.point(300.0);
        map.goal(goal);
        let (links, known, distance) = map.cells();
        assert!(map.across * map.down <= 4096 && known.iter().map(|k| i32::from(*k)).sum::<i32>() == map.reached);
        cells += map.reached;
        // Links join known squares, both ways.
        for c in 0..map.across * map.down {
            for way in 0..4 {
                if links[c as usize] >> way & 1 == 0 {
                    continue;
                }
                let to = map.beside(c, way).expect("a link out of the map");
                assert!(known[c as usize] == 1 && known[to as usize] == 1 && links[to as usize] >> ((way + 2) & 3) & 1 == 1);
                links_seen += 1;
                one_way += usize::from(!walks(&room, map.centre(c), map.centre(to)));
            }
        }
        // Distances: one more than the least neighbour's, and 0 only at the goal.
        for c in (0..map.across * map.down).filter(|c| known[*c as usize] == 1) {
            let d = distance[c as usize];
            let least = (0..4).filter(|w| links[c as usize] >> w & 1 == 1).map(|w| distance[map.beside(c, w).unwrap() as usize]).min();
            match (d, least) {
                (0, _) | (0xffff, None | Some(0xffff)) => {}
                (d, Some(l)) => assert_eq!(d, l + 1),
                _ => panic!("{d} {least:?}"),
            }
        }
        if distance.iter().filter(|d| **d == 0).count() != 1 {
            assert!(distance.iter().all(|d| *d == 0xffff));
            continue;
        }
        // Straight on in the direction given, the next square is nearer to the goal.
        for _ in 0..300 {
            let at = r.point(300.0);
            let c = map.cell(at);
            if c < 0 || known[c as usize] == 0 || matches!(distance[c as usize], 0 | 0xffff) {
                continue;
            }
            let dir = map.way(at).expect("no way from a square with a distance");
            let next = (1..400).map(|i| map.cell([at[0] + dir[0] * i as f32 * 0.25, at[1] + dir[1] * i as f32 * 0.25, 0.0])).find(|n| *n != c).unwrap();
            assert!(next >= 0 && distance[next as usize] < distance[c as usize], "seed {seed}: from {at:?} to {next}");
            tried += 1;
        }
    }
    println!("{cells} squares, {links_seen} links, {one_way} of them cannot be walked this way, {tried} ways");
    assert!(tried > 3000);
}

/// In the demo, following the ways really leads there: from every square to several goals.
/// The program of VU1 arrives whole and in order: VIF1 takes at most 256 pairs at once, written as 0, and only from a place that eight divides.
#[test]
fn a_program_arrives_whole() {
    extern "C" {
        fn law_program(at: *mut u32, code: *const u32, pairs: u32) -> u32;
    }
    for pairs in [1usize, 2, 127, 128, 255, 256, 257, 511, 512, 513, 1000] {
        let code: Vec<u32> = (0..pairs as u32 * 2).map(|i| i.wrapping_mul(0x0100_0193).wrapping_add(7)).collect();
        let most = unsafe { law_program(std::ptr::null_mut(), code.as_ptr(), pairs as u32) } as usize;
        // On sixteen bytes, as the engine has it, with something behind to see whether that is left alone.
        let mut memory = vec![0u128; most.div_ceil(4) + 8];
        let words = memory.as_mut_ptr().cast::<u32>();
        let words = unsafe { std::slice::from_raw_parts_mut(words, memory.len() * 4) };
        words.fill(0x5a5a_5a5a);
        unsafe { law_program(words.as_mut_ptr(), code.as_ptr(), pairs as u32) };
        let quads = (words[0] & 0xffff) as usize;
        assert_eq!(words[0] >> 28, 1, "a tag with its data behind it");
        let end = 4 + quads * 4;
        assert_eq!(words[end] >> 28, 7, "{pairs}: the chain ends there");
        assert!(end + 4 <= most && words[end + 4..].iter().all(|w| *w == 0x5a5a_5a5a), "{pairs}: {} words of {most}", end + 4);
        let (mut i, mut got, mut setup) = (4, vec![], vec![]);
        while i < end {
            let (order, count, at) = (words[i] >> 24, (words[i] >> 16 & 255) as usize, (words[i] & 0xffff) as usize);
            i += 1;
            if order == 0x4a {
                let n = if count == 0 { 256 } else { count };
                assert!(i % 2 == 0 && at * 2 == got.len(), "{pairs}: {n} pairs for {at}, at word {i}");
                got.extend_from_slice(&words[i..i + n * 2]);
                i += n * 2;
            } else if order != 0 {
                assert!(got.is_empty());
                setup.push(order);
            }
        }
        assert_eq!(got, code, "{pairs}");
        assert_eq!(setup, [0x11, 0x01, 0x03, 0x02], "waits for the last program, then writes without gaps, then the two buffers");
    }
}

/// Who stands where no square is known goes to the nearest known one around them, also at the rim of the map; from anywhere else there is no way.
#[test]
fn who_stands_beside_the_ways_goes_back_to_them() {
    let (mut back, mut none, mut rim) = (0, 0, 0);
    for seed in 0..40u32 {
        let mut r = Random(seed * 17 + 3);
        let room = solid_room(&obstacles(&mut r), [0.0; 3]);
        let map = Map::new(&room);
        assert_eq!(map.way([0.0; 3]), None, "nobody has said where to");
        map.goal([0.0; 3]);
        let (_, known, distance) = map.cells();
        let middle = map.centre(0);
        for _ in 0..300 {
            // Anywhere on the map and a little beyond it.
            let at = [middle[0] + (r.unit() * (map.across + 2) as f32 - 1.5) * map.cell, middle[1] + (r.unit() * (map.down + 2) as f32 - 1.5) * map.cell, 0.0];
            let (x, y) = (((at[0] - middle[0]) / map.cell + 0.5).floor() as i32, ((at[1] - middle[1]) / map.cell + 0.5).floor() as i32);
            let inside = x >= 0 && y >= 0 && x < map.across && y < map.down;
            let c = y * map.across + x;
            assert_eq!(map.cell(at), if inside { c } else { -1 }, "{at:?}");
            if inside && known[c as usize] == 1 { continue }
            let far = |c: &i32| (map.centre(*c)[0] - at[0]).hypot(map.centre(*c)[1] - at[1]);
            let around = (-1..=1).flat_map(|j| (-1..=1).map(move |i| (x + i, y + j))).filter(|(i, j)| *i >= 0 && *j >= 0 && *i < map.across && *j < map.down).map(|(i, j)| j * map.across + i);
            let nearest = around.filter(|c| inside && known[*c as usize] == 1).min_by(|a, b| far(a).total_cmp(&far(b)));
            let open = nearest.filter(|c| distance[*c as usize] != 0xffff);
            match (open, map.way(at)) {
                (Some(c), Some(d)) => {
                    let to = map.centre(c);
                    assert!((d[0] * (to[1] - at[1]) - d[1] * (to[0] - at[0])).abs() < 0.01 * map.cell && d[0] * (to[0] - at[0]) + d[1] * (to[1] - at[1]) >= 0.0, "{at:?}: {d:?} and not to {to:?}");
                    back += 1;
                    rim += usize::from(x == 0 || y == 0 || x == map.across - 1 || y == map.down - 1);
                }
                (None, None) => none += 1,
                (want, got) => panic!("{at:?}: {got:?}, the nearest is {want:?}"),
            }
        }
    }
    println!("{back} went back, {rim} of them from the rim; {none} had no way");
    assert!(back > 100 && rim > 10 && none > 100);
}

#[test]
fn who_follows_the_ways_arrives() {
    let room = File::room(&roomtool::pottery::build(9).write());
    let map = Map::new(&room);
    let known = map.cells().1;
    let all: Vec<i32> = (0..map.across * map.down).filter(|c| known[*c as usize] == 1).collect();
    let mut r = Random(3);
    let (mut lost, mut walks) = (vec![], 0);
    for _ in 0..12 {
        let goal = all[r.below(all.len() as u32) as usize];
        map.goal(map.centre(goal));
        let distance = map.cells().2;
        for &start in &all {
            if distance[start as usize] == 0xffff {
                continue;
            }
            let mut p = Player { feet: map.centre(start), grounded: true, ..Default::default() };
            let mut frames = 0;
            while map.cell(p.feet) != goal && frames < 900 {
                if let Some(d) = map.way(p.feet) {
                    p.yaw = d[1].atan2(d[0]);
                }
                unsafe { law_move(&mut p, room.at(), &Wish { ahead: 0.52, ..Default::default() }, DT, false) };
                frames += 1;
            }
            walks += 1;
            if frames == 900 {
                lost.push((map.centre(start), p.feet, map.centre(goal)));
            }
        }
    }
    println!("{walks} walks, {} never arrive, squares of {}", lost.len(), map.cell);
    assert!(lost.is_empty(), "{:?}", &lost[..lost.len().min(5)]);
}

// Rays.

/// Distance along a ray to a triangle, exact enough to judge single precision.
fn cross(from: V3, d: V3, t: &Tri, edge: f64) -> Option<f64> {
    let sub = |a: V3, b: V3| -> [f64; 3] { std::array::from_fn(|i| f64::from(a[i]) - f64::from(b[i])) };
    let x = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (u, v, w, d) = (sub(t[1], t[0]), sub(t[2], t[0]), sub(from, t[0]), d.map(f64::from));
    let p = x(d, v);
    let det = dot(u, p);
    if det.abs() < 1e-3 {
        return None;
    }
    let (a, q) = (dot(w, p) / det, x(w, u));
    let (b, far) = (dot(d, q) / det, dot(v, q) / det);
    (a >= edge && b >= edge && a + b <= 1.0 - edge && far >= 0.0).then_some(far)
}

/// Every hit that lies well inside a triangle is found, and nothing nearer than it is missed.
#[test]
fn rays_miss_nothing() {
    let (mut hits, mut late, mut worst) = (0, vec![], 0.0f64);
    for seed in 0..30u32 {
        let mut r = Random(seed * 271 + 5);
        let (far, out) = ([300.0, 3000.0, 6000.0][seed as usize % 3], [0.0, 30_000.0][seed as usize / 3 % 2]);
        let middle = r.point(out);
        let solid: Vec<Tri> = (0..3000).map(|_| { let m = r.point(far); let size = 4.0 + r.unit() * 120.0; std::array::from_fn(|_| { let p = r.point(size); std::array::from_fn(|i| middle[i] + m[i] * [1.0, 1.0, 0.1][i] + p[i]) }) }).collect();
        let solid = rounded(&solid);
        let room = solid_room(&solid, [0.0; 3]);
        for _ in 0..1500 {
            let p = r.point(far * 1.1);
            let from = std::array::from_fn(|i| middle[i] + p[i] * [1.0, 1.0, 0.1][i]);
            let d = r.point(1.0);
            let mut d = [d[0], d[1], d[2] * 0.1];
            match r.below(8) { 0 => d[0] = 0.0, 1 => d[1] = 0.0, _ => {} }
            let l = dot(d, d).sqrt() as f32;
            let d = d.map(|v| v / l);
            let reach = far * 2.5;
            let true_hit = solid.iter().filter_map(|t| cross(from, d, t, 2e-3)).fold(f64::MAX, f64::min);
            for console in [false, true] {
                let mut hit = Hit::default();
                let found = unsafe { law_ray(room.at(), from.as_ptr(), d.as_ptr(), reach, console, &mut hit) };
                if true_hit < f64::from(reach) - 0.1 {
                    hits += 1;
                    let more = if found { f64::from(hit.distance) - true_hit } else { f64::MAX };
                    if more > 0.1 {
                        late.push(format!("seed {seed} console {console}: {from:?} {d:?} hits at {true_hit}, found {found} {}", hit.distance));
                    } else {
                        worst = worst.max(more);
                    }
                    assert!(!found || (0..3).map(|i| hit.normal[i] * d[i]).sum::<f32>() <= 0.0);
                }
            }
        }
    }
    println!("{hits} hits, {} missed, others at most {worst} too far", late.len());
    assert!(late.is_empty(), "{:#?}", &late[..late.len().min(4)]);
    assert!(hits > 20_000);
}

/// How far a point is from a triangle: from its plane, if it is over it, else from an edge.
fn apart(p: [f64; 3], t: &Tri) -> f64 {
    let v = |i: usize| t[i].map(f64::from);
    let sub = |a: [f64; 3], b: [f64; 3]| -> [f64; 3] { std::array::from_fn(|i| a[i] - b[i]) };
    let x = |a: [f64; 3], b: [f64; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let n = x(sub(v(1), v(0)), sub(v(2), v(0)));
    let over = (0..3).all(|i| dot(x(sub(v((i + 1) % 3), v(i)), sub(p, v(i))), n) >= 0.0);
    if over && dot(n, n) > 0.0 {
        return dot(sub(p, v(0)), n).abs() / dot(n, n).sqrt();
    }
    let edge = |i: usize| {
        let (a, e) = (sub(p, v(i)), sub(v((i + 1) % 3), v(i)));
        let along = (dot(a, e) / dot(e, e).max(1e-12)).clamp(0.0, 1.0);
        let d: [f64; 3] = std::array::from_fn(|k| a[k] - e[k] * along);
        dot(d, d).sqrt()
    };
    edge(0).min(edge(1)).min(edge(2))
}

/// All along the way that the ball is told to be free nothing is nearer than its radius; and it seldom stops without a reason.
#[test]
fn a_ball_goes_through_nothing() {
    let mut near = [0.0f32; 2];
    unsafe { law_near(near.as_mut_ptr()) };
    assert!(near[0] + 0.5 < near[1], "the camera's ball holds the near plane: {near:?}");
    let (mut stops, mut early, mut free, mut at_once, mut worst) = (0, 0, 0, 0, 0.0f64);
    for seed in 0..60u32 {
        let mut r = Random(seed * 613 + 11);
        let out: V3 = [[0.0; 3], [-86_016.0, 12_288.0, 8192.0]][seed as usize % 2];
        let solid: Vec<Tri> = obstacles(&mut r).iter().map(|t| t.map(|p| std::array::from_fn(|i| p[i] + out[i]))).collect();
        let room = solid_room(&solid, out);
        for _ in 0..400 {
            let p = r.point(1.0);
            let from: V3 = [p[0] * 250.0 + out[0], p[1] * 250.0 + out[1], 60.0 + p[2] * 55.0 + out[2]];
            let d = r.point(1.0);
            let l = dot(d, d).sqrt() as f32;
            let (d, reach) = (d.map(|v| v / l), 20.0 + r.unit() * 150.0);
            let at = |t: f64| -> [f64; 3] { std::array::from_fn(|i| f64::from(from[i]) + f64::from(d[i]) * t) };
            let nearest = |t: f64| solid.iter().map(|s| apart(at(t), s)).fold(f64::MAX, f64::min);
            for console in [false, true] {
                let far = f64::from(unsafe { law_ball(room.at(), from.as_ptr(), d.as_ptr(), reach, 9.0, console) });
                if far == 0.0 {
                    assert!(nearest(0.0) < 9.1, "seed {seed}: stays at {from:?} though nothing is near");
                    at_once += 1;
                    continue;
                }
                for k in 0..=40 {
                    let least = nearest(far * f64::from(k) / 40.0);
                    worst = worst.max(9.0 - least);
                    assert!(least > 9.0 - 0.03, "seed {seed}, console {console}: {least} from something, {k}/40 of {far} from {from:?} to {d:?}");
                }
                if far < f64::from(reach) {
                    stops += 1;
                    early += i32::from(nearest(far) > 9.0 + 0.2);
                } else {
                    free += 1;
                }
            }
        }
    }
    println!("{stops} stopped, {early} of them early, {free} free, {at_once} not at all; at most {worst:.4} too near");
    assert!(stops > 5000 && free > 5000 && early * 50 < stops);
}

#[test]
fn a_ball_goes_through_no_box() {
    let (mut r, mut stops) = (Random(77), 0);
    for i in 0..60_000 {
        let at = r.point(100.0);
        let f = turned(&mut r, at, 1.0);
        let (low, high): (V3, V3) = (std::array::from_fn(|_| -r.unit() * 100.0), std::array::from_fn(|_| r.unit() * 100.0));
        let (from, d) = (r.point(110.0), r.point(1.0));
        let l = dot(d, d).sqrt() as f32;
        let d = d.map(|v| v / l);
        let far = unsafe { law_ball_box(&f, low.as_ptr(), high.as_ptr(), from.as_ptr(), d.as_ptr(), 150.0, 9.0, i % 2 == 0) };
        stops += i32::from(far > 0.0 && far < 150.0);
        for k in (0..=20).filter(|_| far > 0.0) {
            let p: V3 = std::array::from_fn(|i| from[i] + d[i] * far * k as f32 / 20.0 - f.at[i]);
            let out: V3 = std::array::from_fn(|k| { let v = dot(p, f.axis[k]) as f32; v - v.clamp(low[k], high[k]) });
            assert!(dot(out, out).sqrt() > 8.98, "{f:?} {low:?} {high:?} from {from:?} to {d:?}");
        }
    }
    assert!(stops > 5000, "{stops}");
}

// Files.

/// Memory that ends where the file ends: a read behind it, or before it, stops the test.
#[cfg(windows)]
struct Fenced {
    start: *mut u8,
    file: *const Block,
}
#[cfg(windows)]
impl Fenced {
    fn new(d: &[u8]) -> Fenced {
        const PAGE: usize = 4096;
        extern "system" {
            fn VirtualAlloc(at: *mut u8, size: usize, kind: u32, protect: u32) -> *mut u8;
        }
        let pages = d.len().div_ceil(PAGE);
        // Reserved throughout, usable between the first page and the last.
        let start = unsafe { VirtualAlloc(std::ptr::null_mut(), (pages + 2) * PAGE, 0x2000, 1) };
        let inner = unsafe { VirtualAlloc(start.add(PAGE), pages * PAGE, 0x1000, 4) };
        assert!(!start.is_null() && !inner.is_null());
        let at = pages * PAGE - d.len().next_multiple_of(16);
        unsafe { std::ptr::copy_nonoverlapping(d.as_ptr(), inner.add(at), d.len()) };
        Fenced { start, file: unsafe { inner.add(at).cast() } }
    }
    fn at(&self) -> *const Block {
        self.file
    }
}
#[cfg(windows)]
impl Drop for Fenced {
    fn drop(&mut self) {
        extern "system" {
            fn VirtualFree(at: *mut u8, size: usize, kind: u32) -> i32;
        }
        unsafe { VirtualFree(self.start, 0, 0x8000) };
    }
}

/// Damages a file in ways that the check may let through, and uses all of it.
#[cfg(windows)]
#[test]
fn accepted_files_are_read_within_their_bounds() {
    let mut good = Room::build([0.0; 3], 0.0, vec![plain(); 3], &painted(&obstacles(&mut Random(8)), 3, 0), Collision::build(&obstacles(&mut Random(8))).unwrap());
    good.light = Some(room::Lights::over(&obstacles(&mut Random(8)), |p, n| [0.4 + 0.3 * n[0], 0.5, p[1] * 1e-3]));
    let good = good.write();
    let figures = roomtool::figures::build();
    let u = |d: &[u8], at: usize| u32::from_le_bytes(d[at..at + 4].try_into().unwrap()) as usize;
    let (batch, grid, light) = (u(&good, 24), u(&good, 48), u(&good, 76));
    let mut r = Random(4242);
    let (mut rooms, mut models) = (0, 0);
    let odd = [f32::NAN.to_bits(), f32::INFINITY.to_bits(), 0x7f7f_ffff, 0xff7f_ffff, 1, 0x4b00_0000, 0xcb00_0000, 0];
    for round in 0..1500 {
        let mut d = good.clone();
        for _ in 0..1 + r.below(3) {
            let at = match r.below(6) {
                5 => light + r.below(12) as usize * 4,
                0 => r.below(20) as usize * 4,
                1 => grid + r.below(12) as usize * 4,
                2 => batch + r.below(u(&good, 12) as u32 * 12) as usize * 4,
                3 => grid + 48 + r.below((good.len() - grid - 48) as u32 / 4) as usize * 4,
                _ => r.below(good.len() as u32 / 4) as usize * 4,
            };
            let v = match r.below(4) {
                0 => odd[r.below(8) as usize],
                1 => (u(&d, at) as u32).wrapping_add(r.below(9)).wrapping_sub(4),
                2 => r.below(300),
                _ => u(&d, at) as u32 ^ 1 << r.below(32),
            };
            d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        let f = Fenced::new(&d);
        if !unsafe { core_room_check(f.at(), d.len() as u32) }.is_null() {
            continue;
        }
        rooms += 1;
        let mut p = Player::default();
        unsafe { law_place(&mut p, f.at()) };
        let (mut hit, mut lit) = (Hit::default(), Lit::default());
        for i in 0..20 {
            let far = [100.0, 1e4, 1e30][i % 3];
            let mut from = r.point(far);
            if i == 7 {
                from[r.below(3) as usize] = f32::NAN;
            }
            let d = r.point(0.57);
            unsafe {
                law_ray(f.at(), from.as_ptr(), d.as_ptr(), 1e4, i % 2 == 0, &mut hit);
                law_glow(f.at(), from.as_ptr(), &mut lit, i % 2 == 0);
                assert!(lit.sound(), "{lit:?}");
                law_move(&mut p, f.at(), &Wish { ahead: 1.0, turn_right: 0.4, ..Default::default() }, 0.1, i % 2 == 0);
                let mut q = Player { feet: from, ..p };
                law_move(&mut q, f.at(), &Wish { ahead: 1.0, ..Default::default() }, 0.1, i % 2 == 0);
            }
        }
        if round % 4 == 0 {
            unsafe {
                let fight = law_fight(f.at(), 4, 77 + round);
                for _ in 0..40 {
                    law_fight_step(fight, &Wish::default(), true, false, true, 0.1, false);
                }
                law_fight_end(fight);
            }
        }
        assert!(unsafe { law_ready(f.at(), d.len() as u32, false) }, "round {round}");
        // Chains: any numbers may be drawn, but no more words written than were set aside.
        let m = Fenced::new(&figures);
        let scene = Scene::new(Camera { eye: [0.0, 0.0, 114.0], yaw: r.around(3.0), ..Default::default() });
        let _ = attempt(&CFiles::new(f.at(), m.at()), &scene, false, true);
    }
    let room = File::room(&good);
    for _ in 0..1500 {
        let mut d = figures.clone();
        let tables = 64 + 6 * 16 + 8 * 16 + u(&figures, 16) * 48;
        for _ in 0..1 + r.below(2) {
            let at = r.below(tables as u32 / 4) as usize * 4;
            let v = if r.below(2) == 0 { (u(&d, at) as u32).wrapping_add(r.below(5)).wrapping_sub(2) } else { u(&d, at) as u32 ^ 1 << r.below(32) };
            d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        let m = Fenced::new(&d);
        if !unsafe { core_model_check(m.at(), d.len() as u32) }.is_null() {
            continue;
        }
        models += 1;
        let mut scene = Scene::new(Camera { eye: [-100.0, 0.0, 0.0], ..Default::default() });
        for i in 0..PLACED {
            scene.place((i % PARTS) as i32, Frame { axis: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], at: [0.0; 3] });
        }
        let (_, problem) = attempt(&CFiles::new(room.at(), m.at()), &scene, false, true);
        assert!(!problem.is_err_and(|e| e.contains("set aside")), "runs are longer than what is set aside");
    }
    println!("{rooms} rooms and {models} models of 1500 each were accepted");
    assert!(rooms > 200 && models > 50);
}

// The fight.

#[test]
fn fights_stay_within_their_bounds_and_go_on() {
    let room = File::room(&roomtool::pottery::build(9).write());
    let (mut beaten, mut cleared) = (0, 0);
    for seed in 1..=16u32 {
        let f = unsafe { law_fight(room.at(), 1 + (seed % 4) as i32, seed * 99_991) };
        let mut r = Random(seed);
        let (mut last, mut down_for, mut quiet_for) = (State::default(), 0.0f32, 0.0f32);
        let mut wish = Wish::default();
        for i in 0..6000 {
            let dt = if r.below(16) == 0 { 0.1 } else { DT };
            if i % 30 == 0 {
                wish = Wish { ahead: r.around(1.0), right: r.around(1.0), turn_right: r.around(1.0), up: r.around(0.3) };
            }
            let mut s = State::default();
            unsafe {
                law_fight_step(f, &wish, r.below(3) == 0, r.below(40) == 0, seed % 3 != 0, dt, seed % 2 == 0);
                law_fight_state(f, &mut s);
            }
            let at = format!("seed {seed} step {i}: {last:?} {s:?}");
            assert!((0.0..=100.0).contains(&s.health) && (0..=8).contains(&s.rounds) && s.rounds >= last.rounds.min(8) - 1, "{at}");
            assert!((0..96).contains(&s.next_puff) && s.puffs <= 96 && s.pellets <= 24 && s.aiming <= 2 && s.finite == 1, "{at}");
            assert!(s.standing == 0 || (s.lowest > 0.0 && s.highest <= 100.0), "{at}");
            assert!((s.down > 0.0) == (s.health == 0.0), "{at}");
            down_for = if s.down > 0.0 { down_for + dt } else { 0.0 };
            quiet_for = if s.standing == 0 && s.down <= 0.0 { quiet_for + dt } else { 0.0 };
            assert!(down_for < 3.3 && quiet_for < 5.8, "{at}");
            if last.down > 0.0 && s.down <= 0.0 {
                assert!(s.wave == 1 && s.standing > 0 && s.rounds == 8 && s.health == 100.0, "{at}");
                beaten += 1;
            } else if s.wave != last.wave && i > 0 {
                assert!(s.wave == last.wave + 1 && last.standing == 0 && s.standing > 0, "{at}");
                cleared += 1;
            }
            last = s;
        }
        unsafe { law_fight_end(f) };
    }
    println!("beaten {beaten} times, {cleared} waves cleared");
    assert!(beaten > 5 && cleared > 5);
}

/// Laws 31.1 to 31.3: soft ground shadows emit 2 triangles per valid visible actor,
/// stay flat and lifted 0.5 u along their normal, clip safely near the camera, and fit chain_words.
#[test]
fn soft_shadows_stay_on_ground_and_bound() {
    let room = room_of(&[], 1);
    let models = empty_models();
    let cam = Camera::default();

    let empty = Scene::new(cam);
    let (drawn0, used0) = draw(&room, &models, &empty, false);
    assert_eq!(drawn0.len(), 0);
    assert!(used0.words <= used0.bound);

    let mut full = Scene::new(cam);
    for i in 0..ACTORS {
        full.shadows[i] = Shadow { at: [60.0 + i as f32 * 5.0, 0.0, -20.0], radius: 14.0, normal: [0.0, 0.0, 1.0], alpha: 52, pad: [0; 3] };
    }
    full.shadow_count = ACTORS as u32;
    let (drawn12, used12) = draw(&room, &models, &full, false);
    assert_eq!(drawn12.len(), ACTORS * 2, "2 triangles per visible actor shadow");
    assert_eq!(used12.clip_lost, 0);
    assert!(used12.words <= used12.bound);
    assert_eq!(used12.words - used0.words, 16 + 448, "1 texture switch + 1 batch of 72 vertices");

    let mut skipped = Scene::new(cam);
    skipped.shadows[0] = Shadow { at: [60.0, 0.0, -20.0], radius: 14.0, normal: [0.0, 0.0, 1.0], alpha: 0, pad: [0; 3] };
    skipped.shadows[1] = Shadow { at: [60.0, 0.0, -20.0], radius: 14.0, normal: [0.0, 0.0, 0.0], alpha: 52, pad: [0; 3] };
    skipped.shadows[2] = Shadow { at: [60.0, 0.0, -20.0], radius: 0.0, normal: [0.0, 0.0, 1.0], alpha: 52, pad: [0; 3] };
    skipped.shadow_count = 3;
    let (drawn_skip, used_skip) = draw(&room, &models, &skipped, false);
    assert_eq!(drawn_skip.len(), 0);
    assert_eq!(used_skip.words, used0.words, "empty/zero shadows emit nothing");

    let mut near = Scene::new(cam);
    near.shadows[0] = Shadow { at: [6.5, 0.0, -2.0], radius: 18.0, normal: [0.0, 0.0, 1.0], alpha: 52, pad: [0; 3] };
    near.shadow_count = 1;
    let (drawn_near, used_near) = draw(&room, &models, &near, false);
    assert!(!drawn_near.is_empty(), "shadow crossing near plane is clipped, not dropped whole");
    assert_eq!(used_near.clip_lost, 0);
    assert!(used_near.words <= used_near.bound);
}

/// 9.61: arms that are held before the eyes are drawn there however the camera stands, before everything in the room; and in place of the one whose
/// packets they take, never beside it.
#[test]
fn arms_before_the_eyes_are_drawn_from_everywhere_and_never_beside_their_body() {
    let mut r = Random(960);
    let at = |x: f32, y: f32, z: f32| vec![(0, 1.0, [x, y, z])];
    // One is wholly before the eyes, one reaches behind them.
    let arms = skin::Skin {
        bones: vec![(None, [0.0; 3])],
        points: vec![at(20.0, -8.0, -10.0), at(24.0, -5.0, -10.0), at(22.0, -6.0, -4.0), at(-30.0, 9.0, -20.0)],
        triangles: vec![(0, [0, 1, 2], [90, 91, 92]), (0, [0, 1, 3], [93, 94, 95])],
        textures: 1,
        normals: vec![],
    };
    let (arms, models) = (File::actor(&arms.write()), File::models(&roomtool::figures::build()));
    // A wall all around, nearer than the arms.
    let room = room_of(&soup(&mut r, [0.0; 3], 40, 30.0), 1);
    let pose = [Joint { turn: [0.0, 0.0, 0.0, 1.0], at: [0.0, 0.0, 0.0, 1.0] }];
    for _ in 0..200 {
        let mut scene = Scene::new(Camera { eye: r.point(4000.0), yaw: r.around(3.1), pitch: r.around(1.4), roll: r.around(0.4), closer: 0.0 });
        let files = Files { room: &room, models: &models, things: None, cast: vec![&arms] };
        let without = paint(&files, &scene, true);
        scene.has_hands = true;
        scene.hands = Actor { pose: pose.as_ptr(), feet: r.point(9000.0), ..scene.hands };
        let with = paint(&files, &scene, true);
        let (n, used) = (with.drawn.len() - without.drawn.len(), &with.used);
        assert!((2..=4).contains(&n), "the first whole, the second cut: {n}");
        assert!(used.words <= used.bound && used.actors == 1);
        // Everything of the arms is nearer than anything of the room may be.
        let depth = |d: &Drawn| d.at.iter().map(|p| p[2]).fold(f32::MAX, f32::min);
        let (own, others): (Vec<&Drawn>, Vec<&Drawn>) = with.drawn.iter().partition(|d| !without.drawn.iter().any(|o| o.at == d.at));
        assert!(own.iter().all(|a| others.iter().all(|o| depth(a) > o.at.iter().map(|p| p[2]).fold(f32::MIN, f32::max))));
        // Where the body is drawn, its packets are taken.
        scene.stand(0, &pose, scene.camera.eye, 0.0);
        assert_eq!(paint(&files, &scene, true).used.actors, without.used.actors + 1);
    }
}

/// #179.4 / #176.6: ray_room skips collision triangles outside the ray segment's Z interval
/// in each grid cell without changing hit/miss results on any edge case (including EDGE=1e-4f).
#[test]
fn ray_room_skips_triangles_outside_z_interval() {
    let mut r = Random(1794);
    let mut high_tris: Vec<Tri> = (0..120)
        .map(|i| {
            let x = (i % 12) as f32 * 100.0;
            let y = (i / 12) as f32 * 100.0;
            [[x, y, 500.0], [x + 80.0, y, 520.0], [x + 40.0, y + 80.0, 620.0]]
        })
        .collect();
    // Anchor Z floor at 0 so the grid Z origin spans 0..620 cleanly.
    high_tris.push([[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 0.0]]);
    let high_tris = rounded(&high_tris);
    let room = solid_room(&high_tris, [0.0; 3]);
    for z in [100.0f32, 300.0, 800.0] {
        for console in [false, true] {
            let from = [-50.0, 350.0, z];
            let dir = [1.0, 0.0, 0.0];
            let mut hit = Hit::default();
            let mut found = false;
            let tests = unsafe { law_ray_counted(room.at(), from.as_ptr(), dir.as_ptr(), 1500.0, console, &mut hit, &mut found) };
            assert!(!found, "z={z} console={console} should miss");
            assert_eq!(tests, 0, "z={z} console={console} should skip all Z-disjoint triangles, tested {tests}");
        }
    }
    // Verify huge Z-span triangles, vertical rays, grazing corners, and shrinking `best` match brute-force.
    let mut mixed: Vec<Tri> = (0..80)
        .map(|_| {
            let m = r.point(400.0);
            let s = 10.0 + r.unit() * 140.0;
            std::array::from_fn(|_| {
                let p = r.point(s);
                [m[0] + p[0], m[1] + p[1], (m[2] + p[2]) * 8.0]
            })
        })
        .collect();
    // Include one full-height triangle spanning bottom to top.
    mixed.push([[-200.0, -200.0, -3200.0], [200.0, -200.0, -3200.0], [0.0, 200.0, 3200.0]]);
    let mixed = rounded(&mixed);
    let room2 = solid_room(&mixed, [0.0; 3]);
    let mut hits = 0u32;
    for _ in 0..800 {
        let p = r.point(600.0);
        let from = [p[0], p[1], p[2] * 6.0];
        let mut d = r.point(1.0);
        match r.below(10) {
            0 => d = [0.0, 0.0, if r.below(2) == 0 { 1.0 } else { -1.0 }],
            1 => d[2] = 0.0,
            2 => d[0] = 0.0,
            _ => {}
        }
        let l = dot(d, d).sqrt() as f32;
        if l < 1e-4 {
            continue;
        }
        let d = d.map(|v| v / l);
        let reach = 2000.0;
        let expected = mixed.iter().filter_map(|t| cross(from, d, t, 2e-3)).fold(f64::MAX, f64::min);
        for console in [false, true] {
            let mut hit = Hit::default();
            let mut found = false;
            let _tests = unsafe { law_ray_counted(room2.at(), from.as_ptr(), d.as_ptr(), reach, console, &mut hit, &mut found) };
            if expected < f64::from(reach) - 0.1 {
                hits += 1;
                assert!(found, "expected hit at {expected} missed for from={from:?} d={d:?} console={console}");
                assert!(f64::from(hit.distance) <= expected + 0.1, "late hit {} > {expected}", hit.distance);
                assert!((0..3).map(|i| hit.normal[i] * d[i]).sum::<f32>() <= 0.0);
            }
        }
    }
    assert!(hits > 100, "too few hits exercised: {hits}");
}
