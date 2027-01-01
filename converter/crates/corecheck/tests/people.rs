//! The laws of docs/invariants.md about actors: 1.5 and 1.6.

mod scene;
use scene::skin::{uv_of, Skin};
use scene::*;
use room::{Alpha, Collision, Image, Mesh, Room};

/// A place `ahead` of the eye, and as far to the side as `aside` says.
fn before(r: &mut Random, eye: &Eye, ahead: f32, aside: f32) -> V3 {
    let q = r.point(aside);
    std::array::from_fn(|k| eye.at[k] + q[k] + eye.axis[2][k] as f32 * ahead)
}

/// Every triangle of an actor that is on the screen is drawn there, with its own texture; and it is drawn either whole
/// by VU1 or in pieces by the cutter, never both.
#[test]
fn coverage_of_actors() {
    let room = room_of(&[], 1);
    let models = empty_models();
    let (mut seen, mut whole, mut pieces, mut away, mut called) = (0, 0, 0, 0, 0);
    for seed in 0..600 {
        let mut r = Random(seed * 104_729 + 17);
        let out = [0.0, 0.0, 30_000.0][seed as usize % 3];
        let middle = r.point(out);
        let c = camera(&mut r, middle, 1000.0);
        let eye = Eye::new(&c);
        let skins: Vec<Skin> = (0..3).map(|i| Skin::random(&mut r, 90, i * 90)).collect();
        let files: Vec<File> = skins.iter().map(|s| File::actor(&s.write())).collect();
        let poses: Vec<Vec<Joint>> = skins.iter().map(|s| s.pose(&mut r)).collect();
        let mut scene = Scene::new(c);
        let mut world = vec![];
        for i in 0..3 {
            let (ahead, aside) = [(0.0, 40.0), (60.0, 80.0), (500.0, 300.0), (0.0, 400.0)][r.below(4) as usize];
            let (feet, yaw) = (before(&mut r, &eye, ahead, aside), r.around(3.14));
            scene.stand(i as u32, &poses[i], feet, yaw);
            world.extend(skins[i].stands(&poses[i], feet, yaw));
        }
        for console in [false, true] {
            let p = paint(&Files { room: &room, models: &models, things: None, cast: files.iter().collect() }, &scene, console);
            assert_eq!(p.used.clip_lost, 0);
            called += p.used.called;
            away += 3 - p.used.actors;
            let (n, hole) = holes(&eye, &world, &p.drawn, &mut r, f64::from(out + 2000.0));
            assert!(hole.is_none(), "seed {seed}, console {console}: {} {c:?}", hole.unwrap());
            seen += n;
            let mut times = vec![[0; 2]; 270];
            for d in &p.drawn {
                let i = usize::from(d.color[0][0]) + usize::from(d.color[0][1]) * 145;
                times[i][d.cut as usize] += 1;
                // The room's texture, the models' six, then three for each file; TEX0 counts from 1.
                assert_eq!(d.texture as usize, 1 + 6 + i / 90 * 3 + i % 90 / 30 + 1, "seed {seed}: {d:?}");
                if d.cut == 0 {
                    assert_eq!(d.uv, std::array::from_fn(|k| uv_of(i % 90 * 3 + k)));
                }
            }
            for (i, [a, b]) in times.iter().enumerate() {
                assert!(*a <= 1 && (*a == 0 || *b == 0), "seed {seed}, console {console}: triangle {i} is drawn {a} times whole and in {b} pieces");
                whole += a;
                pieces += b;
            }
        }
    }
    println!("{seen} points seen, {whole} triangles whole, {pieces} pieces, {called} actors called, {away} left out");
    assert!(seen > 20_000 && whole > 20_000 && pieces > 5000 && called > 300 && away > 300);
}

/// People with the same file are drawn as if each had its own.
#[test]
fn people_who_share_a_file() {
    let mut r = Random(99);
    let (room, models) = (room_of(&[], 1), empty_models());
    let skin = Skin::random(&mut r, 90, 0);
    let bytes = skin.write();
    let (shared, copies) = (File::actor(&bytes), [0; 4].map(|_| File::actor(&bytes)));
    for _ in 0..50 {
        let c = camera(&mut r, [0.0; 3], 100.0);
        let eye = Eye::new(&c);
        let poses: Vec<_> = (0..4).map(|_| skin.pose(&mut r)).collect();
        let mut scene = Scene::new(c);
        for (i, pose) in poses.iter().enumerate() {
            let ahead = r.unit() * 400.0;
            let feet = before(&mut r, &eye, ahead, 60.0);
            scene.stand(i as u32, pose, feet, r.around(3.0));
            scene.actors[i].lit = Lit { tint: [r.unit(), 1.0, 1.75], flat: r.unit(), towards: r.point(0.5) };
        }
        // One who is named twice is drawn once, and one who is not in the cast not at all.
        scene.actors[4] = scene.actors[1];
        scene.actors[5] = Actor { who: 4, ..scene.actors[1] };
        scene.actor_count = 6;
        let draw = |cast: Vec<&File>| paint(&Files { room: &room, models: &models, things: None, cast }, &scene, false);
        let (a, b) = (draw(vec![&shared; 4]), draw(copies.iter().collect()));
        let same = |a: &Drawn, b: &Drawn| a.at == b.at && a.color == b.color && a.uv == b.uv && (a.texture - 8) % 3 == (b.texture - 8) % 3;
        assert!(a.drawn.len() == b.drawn.len() && a.drawn.iter().zip(&b.drawn).all(|(a, b)| same(a, b)));
        assert!(a.drawn.iter().all(|d| (8..11).contains(&d.texture)) && a.used.actors <= 4);
    }
}

/// Who stands so near that they are cut is lit on the pieces as on the rest: half the light, half the colour.
#[test]
fn pieces_have_the_light_of_their_points() {
    let (room, models) = (room_of(&[], 1), empty_models());
    let (mut whole, mut pieces) = (0, 0);
    for seed in 0..60 {
        let mut r = Random(seed * 7 + 1);
        let c = camera(&mut r, [0.0; 3], 100.0);
        let eye = Eye::new(&c);
        let mut skin = Skin::random(&mut r, 90, 0);
        skin.triangles.iter_mut().for_each(|t| t.2 = [120, 80, 40]);
        let (file, pose) = (File::actor(&skin.write()), skin.pose(&mut r));
        let (feet, yaw) = (before(&mut r, &eye, 10.0, 30.0), r.around(3.0));
        for flat in [1.0f32, 0.5] {
            let mut scene = Scene::new(c);
            scene.stand(0, &pose, feet, yaw);
            scene.actors[0].lit.flat = flat;
            for d in &paint(&Files { room: &room, models: &models, things: None, cast: vec![&file] }, &scene, false).drawn {
                for color in d.color {
                    assert!((0..3).all(|k| (f32::from(color[k]) - [120.0, 80.0, 40.0][k] * flat).abs() <= 1.0), "seed {seed}, {flat}: {d:?}");
                }
                *if d.cut == 0 { &mut whole } else { &mut pieces } += 1;
            }
        }
    }
    println!("{whole} whole, {pieces} pieces");
    assert!(whole > 500 && pieces > 500);
}

/// An actor that is left out was not on the screen, even with its arms held out as far as they go: here a point as
/// far from the feet as any can be lies just inside the edge of the screen.
#[test]
fn an_actor_on_the_screen_is_not_left_out() {
    let (room, models) = (room_of(&[], 1), empty_models());
    let mut r = Random(3);
    let mut near = 0;
    for _ in 0..4000 {
        let c = camera(&mut r, [0.0; 3], 500.0);
        let eye = Eye::new(&c);
        // Three bones in a line, bent in the file and stretched in the pose.
        let long = 5.0 + r.unit() * 40.0;
        let bones = vec![(None, [long, 0.0, 0.0]), (Some(0), [0.0, long, 0.0]), (Some(1), [0.0, 0.0, long])];
        let hold = |y: f32| vec![(2, 1.0, [long, y, 0.0])];
        let skin = Skin { bones, points: vec![hold(0.0), hold(0.02), hold(-0.02)], triangles: vec![(0, [0, 1, 2], [1, 2, 3])], textures: 1, normals: vec![] };
        let half = std::f32::consts::FRAC_1_SQRT_2;
        // The first turns what is on y to x, the second what is on z to y, the last what is on x to z.
        let turns = [[0.0, 0.0, -half, half], [-half, 0.0, 0.0, half], [0.0, -half, 0.0, half]];
        let pose: Vec<Joint> = skin.bones.iter().zip(turns).map(|(b, turn)| Joint { turn, at: [b.1[0], b.1[1], b.1[2], 1.0] }).collect();
        let tip = skin.stands(&pose, [0.0; 3], 0.0)[0][0];
        assert!((tip[0] - f64::from(4.0 * long)).abs() < 1e-3, "{tip:?}");
        let (z, [sx, sy]) = (8.0 + r.unit() * 300.0, scales().map(|v| v as f32 * (1.0 + c.closer).powi(2)));
        let v = match r.below(4) {
            0 => [254.0, r.around(222.0)],
            1 => [-254.0, r.around(222.0)],
            2 => [r.around(254.0), 222.0],
            _ => [r.around(254.0), -222.0],
        };
        let v = [v[0] * z / sx, v[1] * z / sy, z];
        let yaw = r.around(3.14);
        let feet: V3 = std::array::from_fn(|i| c.eye[i] + (0..3).map(|k| eye.axis[k][i] as f32 * v[k]).sum::<f32>() - [yaw.cos(), yaw.sin(), 0.0][i] * 4.0 * long);
        let mut scene = Scene::new(c);
        scene.stand(0, &pose, feet, yaw);
        let file = File::actor(&skin.write());
        let p = paint_one(&Files { room: &room, models: &models, things: None, cast: vec![&file] }, &scene, false, true);
        assert!(p.used.actors == 1 && !p.drawn.is_empty(), "a point at {v:?} of the view, {long} times 4 from the feet: {c:?}");
        near += 1;
    }
    println!("{near} actors at the edge");
}

/// Things that came with the room go the same way as the engine's own parts.
#[test]
fn coverage_of_things() {
    let room = room_of(&[], 2);
    let models = empty_models();
    let mut seen = 0;
    for seed in 0..200 {
        let mut r = Random(seed * 7919 + 5);
        let c = camera(&mut r, [0.0; 3], 500.0);
        let eye = Eye::new(&c);
        let shapes: Vec<Vec<Tri>> = (0..20).map(|_| (0..12).map(|_| { let m = r.point(20.0); std::array::from_fn(|_| { let p = r.point(12.0); std::array::from_fn(|i| m[i] + p[i]) }) }).collect()).collect();
        let parts: Vec<_> = shapes.iter().enumerate().map(|(i, t)| painted(t, 4, i * 12)).collect();
        let things = File::things(&room::model::write(&vec![plain(); 9], &parts));
        let mut scene = Scene::new(c);
        let mut world = vec![];
        for (i, shape) in shapes.iter().enumerate() {
            let away = [15.0, 60.0, 500.0][r.below(3) as usize];
            let at = before(&mut r, &eye, if i % 2 == 0 { away } else { 0.0 }, away);
            let f = turned(&mut r, at, 1.0);
            scene.things[i] = Placed { part: i as i32, frame: f, tint: [1.0; 3] };
            world.extend(shape.iter().map(|t| t.map(|p| placed(&f, p))));
        }
        // A part that the file does not have.
        scene.things[20] = Placed { part: 20, ..scene.things[0] };
        scene.thing_count = 21;
        for console in [false, true] {
            let p = paint(&Files { room: &room, models: &models, things: Some(&things), cast: vec![] }, &scene, console);
            let (n, hole) = holes(&eye, &world, &p.drawn, &mut r, 1100.0);
            assert!(hole.is_none(), "seed {seed}, console {console}: {} {c:?}", hole.unwrap());
            // The room's two textures and the models' six come first.
            assert!(p.drawn.iter().all(|d| (9..13).contains(&d.texture)));
            seen += n;
        }
    }
    println!("{seen} points seen");
    assert!(seen > 5000);
}

/// A clear pane of a thing hides nothing: it comes after everything solid and what the room itself has of glass, before what only adds
/// light. Drawn with the solid ones, it was a board that nothing could be seen behind.
#[test]
fn clear_panes_of_things_come_after_everything_solid() {
    let texture = |alpha| Image::from_fn(8, 8, |_, _| [200, 200, 200, 90]).index(alpha);
    let models = empty_models();
    let mut seen = [0; 2];
    for seed in 0..100 {
        let mut r = Random(seed * 7919 + 7);
        let c = camera(&mut r, [0.0; 3], 500.0);
        let eye = Eye::new(&c);
        let shape = |r: &mut Random, n: usize| -> Vec<Tri> { (0..n).map(|_| { let m = r.point(20.0); std::array::from_fn(|_| { let p = r.point(12.0); std::array::from_fn(|i| m[i] + p[i]) }) }).collect() };
        // Of the room 30 of each: solid, glass, light. Of the things two solid pictures and a clear one, and some that are nothing but glass.
        let walls: Vec<Tri> = shape(&mut r, 90).into_iter().map(|t| t.map(|p| std::array::from_fn(|i| p[i] * 10.0))).collect();
        let room = File::room(&Room::build([0.0; 3], 0.0, vec![texture(Alpha::Opaque), texture(Alpha::Blend), texture(Alpha::Add)], &painted(&walls, 3, 12 * 90), Collision::build(&[]).unwrap()).write());
        let shapes: Vec<Vec<Tri>> = (0..12).map(|_| shape(&mut r, 90)).collect();
        let parts: Vec<Vec<Mesh>> = shapes.iter().enumerate().map(|(i, t)| {
            let glass = i % 4 == 3;
            let mut all = painted(t, if glass { 1 } else { 3 }, i * 90);
            all.last_mut().unwrap().texture = 2;
            all
        }).collect();
        let things = File::things(&room::model::write(&[texture(Alpha::Opaque), texture(Alpha::Cutout), texture(Alpha::Blend)], &parts));
        let mut scene = Scene::new(c);
        let mut world = vec![];
        for (i, shape) in shapes.iter().enumerate() {
            let away = [15.0, 60.0, 500.0][r.below(3) as usize];
            let at = before(&mut r, &eye, if i % 2 == 0 { away } else { 0.0 }, away);
            let f = turned(&mut r, at, 1.0);
            scene.things[i] = Placed { part: i as i32, frame: f, tint: [1.0; 3] };
            world.extend(shape.iter().map(|t| t.map(|p| placed(&f, p))));
        }
        scene.thing_count = shapes.len() as u32;
        for console in [false, true] {
            let p = paint(&Files { room: &room, models: &models, things: Some(&things), cast: vec![] }, &scene, console);
            // The room's three textures come first, counted from 1, then the models' six.
            let order: Vec<u32> = p.drawn.iter().map(|d| match d.texture { 1 => 0, 2 => 2, 3 => 4, 10 | 11 => 1, 12 => 3, _ => 9 }).collect();
            assert!(order.is_sorted(), "seed {seed}: {order:?}");
            let (n, hole) = holes(&eye, &world, &p.drawn, &mut r, 1100.0);
            assert!(hole.is_none(), "seed {seed}, console {console}: {} {c:?}", hole.unwrap());
            seen = [seen[0] + n, seen[1] + order.iter().filter(|o| **o == 1).count()];
        }
    }
    println!("{seen:?}");
    assert!(seen[0] > 2000 && seen[1] > 2000);
}

/// Damages an actor in ways that the check may let through, and draws it.
#[test]
fn accepted_actors_write_no_more_than_was_set_aside() {
    let (room, models) = (room_of(&[], 1), empty_models());
    let mut r = Random(77);
    let mut accepted = 0;
    for _ in 0..1500 {
        let skin = Skin::random(&mut r, 60, 0);
        let mut d = skin.write();
        for _ in 0..1 + r.below(3) {
            let at = if r.below(3) == 0 { 8 + r.below(16) as usize * 4 } else { 96 + r.below((d.len() - 96) as u32 / 4) as usize * 4 };
            let old = u32::from_le_bytes(d[at..at + 4].try_into().unwrap());
            let v = if r.below(2) == 0 { old.wrapping_add(r.below(9)).wrapping_sub(4) } else { old ^ 1 << r.below(32) };
            d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        }
        let f = File::new(&d);
        if message(unsafe { core_actor_check(f.at(), f.1) }).is_err() {
            continue;
        }
        accepted += 1;
        let mut pose = skin.pose(&mut r);
        pose.resize(40, pose[0]);
        let mut scene = Scene::new(Camera { eye: [-60.0, 0.0, 0.0], ..Default::default() });
        scene.stand(0, &pose, [0.0; 3], 0.0);
        paint(&Files { room: &room, models: &models, things: None, cast: vec![&f] }, &scene, false);
    }
    println!("{accepted} of 1500 were accepted");
    assert!(accepted > 300);
}

/// 23.20: `Actor::pick_rgb` tints pure-chosen batches and mixed-batch chosen triangles in 3D without duplicating them.
#[test]
fn picked_actor_part_uses_3d_pick_rgb_tint() {
    let (room, models) = (room_of(&[], 1), empty_models());
    let bones = vec![(None, [0.0, 0.0, 0.0]), (Some(0), [0.0, 0.0, 40.0])];
    let p = |b: usize, x: f32, y: f32, z: f32| vec![(b, 1.0, [x, y, z])];
    // Batch 0 (tex 0): pure unchosen (bone 0); Batch 1 (tex 1): pure chosen (bone 1); Batch 2 (tex 0): mixed (1 unchosen + 1 chosen tri).
    let skin = Skin {
        bones,
        points: vec![
            p(0, 0.0, -20.0, -10.0), p(0, 0.0, -5.0, -10.0), p(0, 0.0, -12.0, 10.0),
            p(1, 0.0, 5.0, -10.0), p(1, 0.0, 20.0, -10.0), p(1, 0.0, 12.0, 10.0),
            p(0, 0.0, -20.0, 20.0), p(0, 0.0, -5.0, 20.0), p(0, 0.0, -12.0, 35.0),
            p(1, 0.0, 5.0, 20.0), p(1, 0.0, 20.0, 20.0), p(1, 0.0, 12.0, 35.0),
        ],
        triangles: vec![
            (0, [0, 1, 2], [128, 128, 128]),
            (1, [3, 4, 5], [128, 128, 128]),
            (0, [6, 7, 8], [128, 128, 128]),
            (0, [9, 10, 11], [128, 128, 128]),
        ],
        textures: 2,
        normals: vec![],
    };
    let file = File::actor(&skin.write());
    let pose = [Joint { turn: [0.0, 0.0, 0.0, 1.0], at: [0.0, 0.0, 0.0, 1.0] }, Joint { turn: [0.0, 0.0, 0.0, 1.0], at: [0.0, 0.0, 40.0, 1.0] }];
    let parts = [0u8, 1u8];
    let mut scene = Scene::new(Camera { eye: [-200.0, 0.0, 30.0], ..Default::default() });
    scene.stand(0, &pose, [0.0, 0.0, 0.0], 0.0);
    scene.actors[0].lit = Lit { tint: [0.8, 0.8, 0.8], flat: 1.0, towards: [0.0; 3] };
    scene.actors[0].parts = parts.as_ptr();
    scene.actors[0].part = 1;
    scene.actors[0].pick_rgb = [224, 160, 58];
    let pic = paint(&Files { room: &room, models: &models, things: None, cast: vec![&file] }, &scene, false);
    assert!(pic.used.words <= pic.used.bound);
    let tinted = pic.drawn.iter().filter(|d| d.color[0][0] >= 220 && d.color[0][2] <= 62).count();
    assert_eq!(tinted, 2, "expected 1 pure-chosen + 1 mixed-batch chosen triangle tinted: {:?}", pic.drawn);
}

/// #153c: unlit actor batches (zero = 0x20, normal[3] = 1) ignore directional light and night/place tint.
#[test]
fn unlit_actor_batch_ignores_shade_and_night_tint() {
    let (room, models) = (room_of(&[], 1), empty_models());
    let skin = Skin {
        bones: vec![(None, [0.0, 0.0, 0.0])],
        points: vec![
            vec![(0, 1.0, [0.0, -20.0, -10.0])],
            vec![(0, 1.0, [0.0, -5.0, -10.0])],
            vec![(0, 1.0, [0.0, -12.0, 10.0])],
            vec![(0, 1.0, [0.0, 5.0, -10.0])],
            vec![(0, 1.0, [0.0, 20.0, -10.0])],
            vec![(0, 1.0, [0.0, 12.0, 10.0])],
        ],
        triangles: vec![
            (0, [0, 1, 2], [120, 120, 120]),
            (1, [3, 4, 5], [120, 120, 120]),
        ],
        textures: 2,
        normals: vec![[0, 0, 127]; 6],
    };
    let mut bytes = skin.write();
    let word = |b: &[u8], at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize;
    let batch_off = word(&bytes, 44);
    let norm_off = word(&bytes, 84);
    // Mark batch 1 as ACTOR_BATCH_UNLIT (0x20) and points 3..6 as unlit (normal[3] = 1).
    bytes[batch_off + 16 + 12..batch_off + 16 + 16].copy_from_slice(&0x20u32.to_le_bytes());
    for p in 3..6 {
        bytes[norm_off + p * 4 + 3] = 1;
    }
    let file = File::actor(&bytes);
    let pose = [Joint { turn: [0.0, 0.0, 0.0, 1.0], at: [0.0, 0.0, 0.0, 1.0] }];
    let mut scene = Scene::new(Camera { eye: [-200.0, 0.0, 0.0], ..Default::default() });
    scene.stand(0, &pose, [0.0, 0.0, 0.0], 0.0);
    // Dark night tint + weak flat light + light pointing opposite the normal (-z).
    scene.actors[0].lit = Lit { tint: [0.25, 0.25, 0.25], flat: 0.1, towards: [0.0, 0.0, -1.0] };
    let pic = paint(&Files { room: &room, models: &models, things: None, cast: vec![&file] }, &scene, false);
    assert_eq!(pic.drawn.len(), 2, "both lit and unlit batches must draw: {:?}", pic.drawn);
    let lit_tri = pic.drawn.iter().find(|d| d.texture == 8).expect("batch 0");
    let unlit_tri = pic.drawn.iter().find(|d| d.texture == 9).expect("batch 1");
    assert!(lit_tri.color[0][0] <= 5, "lit triangle must be darkened by shade*tint: {:?}", lit_tri.color);
    assert_eq!(&unlit_tri.color[0][..3], &[120, 120, 120], "unlit triangle must keep full brightness at night: {:?}", unlit_tri.color);
}

/// #153b: ACTOR_BATCH_HAIR (0x40) hides under ACTOR_GONE_HAIR (0x40) and draws otherwise.
#[test]
fn hair_batches_hide_with_hat_and_hats_combine_into_one_2kib_texture() {
    let (room, models) = (room_of(&[], 1), empty_models());
    let skin = Skin {
        bones: vec![(None, [0.0, 0.0, 0.0])],
        points: vec![
            vec![(0, 1.0, [0.0, -20.0, -10.0])],
            vec![(0, 1.0, [0.0, -5.0, -10.0])],
            vec![(0, 1.0, [0.0, -12.0, 10.0])],
            vec![(0, 1.0, [0.0, 5.0, -10.0])],
            vec![(0, 1.0, [0.0, 20.0, -10.0])],
            vec![(0, 1.0, [0.0, 12.0, 10.0])],
        ],
        triangles: vec![
            (0, [0, 1, 2], [120, 120, 120]),
            (1, [3, 4, 5], [120, 120, 120]),
        ],
        textures: 2,
        normals: vec![[0, 0, 127]; 6],
    };
    let mut bytes = skin.write();
    let word = |b: &[u8], at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize;
    let batch_off = word(&bytes, 44);
    // Mark batch 1 as head | ACTOR_BATCH_HAIR (2 | 0x40).
    bytes[batch_off + 16 + 12..batch_off + 16 + 16].copy_from_slice(&(2u32 | 0x40u32).to_le_bytes());
    let file = File::actor(&bytes);
    let pose = [Joint { turn: [0.0, 0.0, 0.0, 1.0], at: [0.0, 0.0, 0.0, 1.0] }];
    let mut scene = Scene::new(Camera { eye: [-200.0, 0.0, 0.0], ..Default::default() });
    scene.stand(0, &pose, [0.0, 0.0, 0.0], 0.0);
    let shown = paint(&Files { room: &room, models: &models, things: None, cast: vec![&file] }, &scene, false);
    assert_eq!(shown.drawn.len(), 2, "hair must draw when no hat hides it");
    scene.actors[0].gone_mask = 0x40;
    let hidden = paint(&Files { room: &room, models: &models, things: None, cast: vec![&file] }, &scene, false);
    assert_eq!(hidden.drawn.len(), 1, "hair batch must be skipped when ACTOR_GONE_HAIR is set");
    assert_eq!(hidden.drawn[0].texture, 8);

    // Combine two 32x32 1-part MODL v2 headgear files into one 2-part, 1-texture (32x32 = 2.00 KiB) MODL v2.
    let make_half = |bottom: bool| {
        let mut palette = vec![[0u8, 0, 0, 255]; 256];
        for i in 0..128usize {
            let slot = if bottom { 128 + i } else { i };
            palette[slot] = [
                if bottom { 255 - i as u8 } else { (i * 2) as u8 },
                (i.wrapping_mul(3) & 0xff) as u8,
                if bottom { 180 } else { 40 },
                255,
            ];
        }
        let mut indices = vec![0u8; 32 * 32];
        let (y0, y1, shift) = if bottom { (16usize, 32usize, 128u8) } else { (0usize, 16usize, 0u8) };
        for y in y0..y1 {
            for x in 0..32usize {
                indices[y * 32 + x] = shift + (((y - y0) * 8 + x) & 0x7f) as u8;
            }
        }
        let tex = room::Indexed { width: 32, height: 32, palette, indices, alpha: room::Alpha::Opaque };
        let y_v = if bottom { 0.75 } else { 0.25 };
        let tri = Mesh {
            texture: 0,
            points: vec![
                room::Point { position: [0.0, 0.0, 0.0], normal: [0.0, 0.0, 1.0], uv: [0.25, y_v], color: [1.0; 3] },
                room::Point { position: [4.0, 0.0, 0.0], normal: [0.0, 0.0, 1.0], uv: [0.5, y_v], color: [1.0; 3] },
                room::Point { position: [0.0, 4.0, 0.0], normal: [0.0, 0.0, 1.0], uv: [0.25, y_v + 0.1], color: [1.0; 3] },
            ],
            triangles: vec![[0, 1, 2]],
        };
        let bytes = room::model::write(&[tex], &[vec![tri]]);
        File::new(&bytes)
    };
    let hat = make_half(false);
    let face = make_half(true);
    let cap = (hat.1 + face.1 + 4096) as usize;
    let mut out = vec![Block([0; 16]); cap.div_ceil(16)];
    let written = unsafe { core_hats_combine(hat.at(), hat.1, face.at(), face.1, out.as_mut_ptr(), (out.len() * 16) as u32) };
    assert!(written > 0, "core_hats_combine must succeed");
    let check = message(unsafe { core_things_check(out.as_ptr(), written) });
    assert!(check.is_ok(), "combined MODL must pass things_check: {check:?}");
    let out_bytes: &[u8] = unsafe { std::slice::from_raw_parts(out.as_ptr().cast(), written as usize) };
    let (textures, parts) = room::model::read(out_bytes).expect("combined MODL must decode");
    assert_eq!(textures.len(), 1);
    assert_eq!((textures[0].width, textures[0].height), (32, 32));
    assert_eq!(parts.len(), 2);
    // Verify top/bottom palette halves (including CSM1 swizzled slots 8..15 vs 16..23) and pixel indices stay disjoint & exact.
    for i in 0..128usize {
        assert_eq!(textures[0].palette[i], [((i * 2) as u8), (i.wrapping_mul(3) & 0xff) as u8, 40, 255], "hat pal slot {i}");
        assert_eq!(textures[0].palette[128 + i], [(255 - i as u8), (i.wrapping_mul(3) & 0xff) as u8, 180, 255], "face pal slot {}", 128 + i);
    }
    for y in 0..16usize {
        for x in 0..32usize {
            assert_eq!(textures[0].indices[y * 32 + x], ((y * 8 + x) & 0x7f) as u8);
            assert_eq!(textures[0].indices[(16 + y) * 32 + x], 128 + ((y * 8 + x) & 0x7f) as u8);
        }
    }
}
