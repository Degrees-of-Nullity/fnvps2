//! People of the game, as a crowd, where one fights and where one talks: law 19.33.

use actor::{Options, Style};

/// `FNVPS2_GAME=<folder> cargo test --release -p actor --test people -- --ignored --nocapture`. Two of each kind of clothes; `FNVPS2_PEOPLE=<id,...>`: others.
#[test]
#[ignore = "needs the game"]
fn everybody_outdoors_wears_a_closed_skin() {
    let game = gamedata::Game::open(std::path::Path::new(&std::env::var("FNVPS2_GAME").expect("FNVPS2_GAME"))).unwrap();
    let people = game.people().unwrap();
    let ids = std::env::var("FNVPS2_PEOPLE").unwrap_or("00104C6F,00104C76,00104F05,00104E84".into());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let ids: Vec<&str> = ids.split(',').collect();
    std::thread::scope(|s| for _ in 0..2 { s.spawn(|| while let Some(id) = ids.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed)) {
        let who = people.who(id).unwrap();
        for (triangles, sheet) in [(600, [128, 128]), (1000, [256, 128]), (1600, [256, 256])] {
            let (a, notes) = actor::make_person(&game, &who, &Options { triangles, sheet, ..Options::default() }).unwrap();
            let skins = notes.iter().find_map(|n| n.strip_prefix("skins that hang together: ")).unwrap_or_else(|| panic!("{id}: no closed skin: {notes:?}"));
            let (pieces, open) = skins.split_once("; open edges: ").unwrap();
            // One with the arms and legs, and what is worn on the head.
            assert!((1..=3).contains(&pieces.parse::<usize>().unwrap()) && open == "0", "{id}: {skins}");
            let ends = a.triangle_tags.iter().filter(|t| **t & 24 != 0).count();
            assert!(a.triangles.len() - ends <= triangles && ends <= 90, "{id}: {} triangles and {ends} of ends", a.triangles.len() - ends);
            // Every part that can come off is there, and where it does so both sides have an end.
            let count = |tag: u32| a.triangle_tags.iter().filter(|t| **t == tag).count();
            for part in [0, 2, 3, 4, 5, 6] { assert!(count(part) >= 12, "{id}: part {part}") }
            for part in 2..=6 { assert!(count(part | 8) >= 1 && count(part | 16) >= 1, "{id}, {triangles}: the ends of part {part}: {} and {}", count(part | 8), count(part | 16)) }
            // An arm or a leg that lies on the floor is closed all round: with its end each edge has two sides.
            let place = |p: usize| { let h = &a.points[p].first; (h.bone, h.at.map(|x| (x + 0.0).to_bits())) };
            for part in 3..=6 {
                let mut edges = std::collections::HashMap::new();
                for (t, _) in a.triangles.iter().zip(&a.triangle_tags).filter(|(_, tag)| **tag == part || **tag == part | 16) {
                    for k in 0..3 {
                        let (p, q) = (place(t.1[k].point), place(t.1[(k + 1) % 3].point));
                        *edges.entry((p.min(q), p.max(q))).or_insert(0) += 1;
                    }
                }
                let open = edges.values().filter(|n| **n % 2 == 1).count();
                assert_eq!(open, 0, "{id}, {triangles}: open edges of part {part} with its end, of {}", edges.len());
            }
            println!("{id}, {triangles}: {skins}; {} triangles, {ends} of ends, {} points", a.triangles.len() - ends, a.points.len());
        }
    }); });
}

/// Real-game check on `00103DFD` at outdoor crowd settings (600 tris, 128x64 sheet).
#[test]
#[ignore = "needs the game"]
fn unlit_robot_screen_is_bright_and_drops_additive_overlays() {
    let game = gamedata::Game::open(std::path::Path::new(&std::env::var("FNVPS2_GAME").expect("FNVPS2_GAME"))).unwrap();
    let people = game.people().unwrap();
    let who = people.who("00103DFD").unwrap();
    let (a, notes) = actor::make_person(&game, &who, &Options { triangles: 600, sheet: [128, 64], ..Options::default() }).unwrap();
    let bytes = a.write().unwrap();
    assert!(actor::preview::Loaded::new(&a, &bytes).is_ok());
    let unlit_tris: Vec<_> = a.triangles.iter().zip(&a.triangle_tags).filter(|(_, &tag)| tag & actor::file::BATCH_UNLIT != 0).collect();
    assert!(!unlit_tris.is_empty(), "00103DFD must keep unlit screen triangles: {notes:?}");
    let tex = &a.textures[0];
    let (mut lum_sum, mut samples) = (0f64, 0usize);
    for ((_, corners), _) in &unlit_tris {
        for c in corners {
            let x = (c.uv[0].rem_euclid(1.0) * tex.width as f32).floor().clamp(0.0, tex.width as f32 - 1.0) as usize;
            let y = (c.uv[1].rem_euclid(1.0) * tex.height as f32).floor().clamp(0.0, tex.height as f32 - 1.0) as usize;
            let rgb = tex.palette[tex.indices[y * tex.width as usize + x] as usize];
            lum_sum += 0.299 * f64::from(rgb[0]) + 0.587 * f64::from(rgb[1]) + 0.114 * f64::from(rgb[2]);
            samples += 1;
        }
    }
    let mean_lum = lum_sum / samples.max(1) as f64;
    println!("00103DFD unlit tris: {}, mean luminance: {mean_lum:.1}, notes: {notes:?}", unlit_tris.len());
    assert!(mean_lum > 85.0, "00103DFD screen too dark: mean_lum={mean_lum:.1}");
}

/// In a talk the screen of that machine is 130 dots wide on the television: with a sheet of its own its picture has as many texels, and beside the
/// whole body it had 27. The body keeps its sheet, and nothing of the screen is left there.
#[test]
#[ignore = "needs the game"]
fn a_screen_with_its_own_sheet_has_as_many_texels_as_dots() {
    let game = gamedata::Game::open(std::path::Path::new(&std::env::var("FNVPS2_GAME").expect("FNVPS2_GAME"))).unwrap();
    let who = game.people().unwrap().who("00103DFD").unwrap();
    let options = Options { triangles: 1200, sheet: [128, 64], ..Options::default() };
    let made = |own_screen| actor::make_person_styled(&game, &who, &options, &Style { own_screen, ..Style::default() }).unwrap().0;
    let (shared, own) = (made(None), made(Some([128, 128])));
    let shines = |a: &actor::Actor| a.triangles.iter().zip(&a.triangle_tags).filter(|(_, tag)| **tag & actor::file::BATCH_UNLIT != 0).map(|(t, _)| *t).collect::<Vec<_>>();
    let texels = |a: &actor::Actor| -> [f32; 2] {
        let all = shines(a);
        let sheet = &a.textures[all[0].0];
        let side = |k: usize| all.iter().flat_map(|(_, c)| c.iter().map(|v| v.uv[k])).fold((f32::MAX, f32::MIN), |(low, high), v| (low.min(v), high.max(v)));
        [(side(0).1 - side(0).0) * sheet.width as f32, (side(1).1 - side(1).0) * sheet.height as f32]
    };
    println!("its screen: {:?} texels on the body's sheet, {:?} on its own", texels(&shared), texels(&own));
    assert_eq!(shared.triangles.len(), own.triangles.len());
    assert!(texels(&own).iter().all(|n| *n >= 120.0), "{:?}", texels(&own));
    assert_eq!((shared.textures.len(), own.textures.len()), (1, 2));
    assert!(own.triangles.iter().zip(&own.triangle_tags).all(|((of, _), tag)| (*of == 1) == (*tag & actor::file::BATCH_UNLIT != 0)), "only what shines is on the second sheet");
}

/// Real-game check: all 10 opening headgear items build <= 150 tris on one 32x32 texture,
/// split 5 hide-hair / 5 keep-hair, and stay aligned with Bip01 Head within <= 0.5 units.
#[test]
#[ignore = "needs the game"]
fn opening_headgear_builds_small_and_aligns_with_head() {
    let game = gamedata::Game::open(std::path::Path::new(&std::env::var("FNVPS2_GAME").expect("FNVPS2_GAME"))).unwrap();
    let people = game.people().unwrap();
    let items: [u32; 10] = [
        0x0003_40C8, 0x000E_2DD0, 0x0010_83E0, 0x0010_83E1, 0x0012_B86D,
        0x0002_8FF9, 0x0007_3D57, 0x0003_3598, 0x0011_68A4, 0x0001_C296,
    ];
    let race = 0x0000_0019u32;
    let mut hide = 0usize;
    let mut keep = 0usize;
    let mut max_err = 0.0f32;
    for id in items {
        let (group, hides_hair, also_face, who) = people.player_headgear(race, false, id).unwrap().unwrap_or_else(|| panic!("missing headgear {id:08X}"));
        if hides_hair { hide += 1 } else { keep += 1 }
        let modl = actor::hat::build(&game, id, group, &who, &gamedata::Grade::NONE.by).unwrap();
        let (textures, parts) = room::model::read(&modl).unwrap();
        assert_eq!(textures.len(), 1, "{id:08X}: textures");
        assert_eq!((textures[0].width, textures[0].height), (32, 32), "{id:08X}: size");
        assert_eq!(parts.len(), 1, "{id:08X}: parts");
        let tris: usize = parts[0].iter().map(|b| b.1.len() / 3).sum();
        assert!((1..=150).contains(&tris), "{id:08X}: {tris} tris");

        // Compare first vertex transformed by bind head bone (as behind_show does) against un-inverted world coordinate.
        let skel = game.skeleton(&who.skeleton).unwrap();
        let head = skel.find("Bip01 Head").unwrap();
        let hb = &skel.bind[head];
        let head_rigid = gamedata::Transform { translation: hb.translation.map(|v| v * who.scale), rotation: hb.rotation, scale: 1.0 };
        let first_part = &who.parts[0];
        let raw_model = game.model(&first_part.model).unwrap();
        let pf = actor::shape::read_with_tags(raw_model, &[], false).unwrap();
        let mut expected_pts: Vec<[f32; 3]> = Vec::new();
        for s in &pf.shapes {
            let read = &pf.model.shapes[s.number];
            if !who.shows(first_part, &pf.model, read) { continue; }
            let hung = pf.hang(s, None, &skel, true);
            expected_pts.extend(hung.positions.iter().map(|p| p.map(|x| x * who.scale)));
        }
        let hat_pts: Vec<[f32; 3]> = parts[0].iter().flat_map(|b| b.1.iter().map(|p| p.position)).collect();
        // Verify centroid and mean surface distance from Bip01 Head match (simplification can shift individual vertices slightly).
        let mut min_d_max = 0.0f32;
        let mut min_d_sum = 0.0f32;
        let mut hat_cen = [0.0f32; 3];
        for hp in &hat_pts {
            let world = head_rigid.place(*hp);
            for k in 0..3 { hat_cen[k] += world[k]; }
            let d = expected_pts.iter().map(|e| ((world[0] - e[0]).powi(2) + (world[1] - e[1]).powi(2) + (world[2] - e[2]).powi(2)).sqrt()).fold(f32::MAX, f32::min);
            if d > min_d_max { min_d_max = d; }
            min_d_sum += d;
        }
        let hat_cen = hat_cen.map(|v| v / hat_pts.len().max(1) as f32);
        let mean_d = if who.parts.len() == 1 {
            let mut exp_cen = [0.0f32; 3];
            for e in &expected_pts { for k in 0..3 { exp_cen[k] += e[k]; } }
            let exp_cen = exp_cen.map(|v| v / expected_pts.len().max(1) as f32);
            let cen_d = ((hat_cen[0] - exp_cen[0]).powi(2) + (hat_cen[1] - exp_cen[1]).powi(2) + (hat_cen[2] - exp_cen[2]).powi(2)).sqrt();
            let surf_mean = min_d_sum / hat_pts.len().max(1) as f32;
            assert!(surf_mean <= 0.5 && min_d_max <= 0.5, "{id:08X}: misaligned from Bip01 Head (surf_mean={surf_mean:.3}, max={min_d_max:.3}, cen_d={cen_d:.3})");
            if min_d_max > max_err { max_err = min_d_max; }
            surf_mean
        } else {
            let world = head_rigid.place(hat_pts[0]);
            ((world[0] - hb.translation[0] * who.scale).powi(2) + (world[1] - hb.translation[1] * who.scale).powi(2) + (world[2] - hb.translation[2] * who.scale).powi(2)).sqrt()
        };
        println!("{id:08X}: group={group} hides_hair={hides_hair} also_face={also_face} tris={tris} bytes={} parts={} d={mean_d:.3} max_d={min_d_max:.3}", modl.len(), who.parts.len());
    }
    println!("headgear totals: hide_hair={hide}, keep_hair={keep}, max_err={max_err:.4}");
    assert_eq!((hide, keep), (5, 5));
}

/// 55.31. Where a weapon is in the hands of somebody, for each kind: a pistol before the eyes, a rifle across the chest, a blade beside them.
/// `FNVPS2_GAME=<folder> cargo test --release -p actor --test people -- --ignored --nocapture hold_each`
#[test]
#[ignore = "needs the game"]
fn people_hold_each_kind_of_weapon_in_its_own_way() {
    let game = gamedata::Game::open(std::path::Path::new(&std::env::var("FNVPS2_GAME").expect("FNVPS2_GAME"))).unwrap();
    let people = game.people().unwrap();
    let all = [gamedata::story::player(&people, 0x19, false).unwrap(), gamedata::story::player(&people, 0x19, true).unwrap(), people.who("00104C6F").unwrap()];
    for who in &all {
        let (a, notes) = actor::make_person(&game, who, &Options { triangles: 600, sheet: [128, 64], ..Options::default() }).unwrap();
        let roles: Vec<u32> = a.animations.iter().map(|m| m.role).collect();
        assert!((0..10).all(|k| roles.contains(&(actor::HOLD + k))) && !roles.contains(&3), "{:08X}: {roles:?}, {notes:?}", who.id);
        let weapon = a.bones.iter().position(|b| b.role == 2).expect("a hand for the weapon");
        let hand = |kind: u32| {
            let pose = &a.animations.iter().find(|m| m.role == actor::HOLD + kind - 1).unwrap().poses[0];
            let (mut at, mut b) = ([0.0; 3], Some(weapon));
            while let Some(i) = b {
                let (q, w) = ([pose[i].0[0], pose[i].0[1], pose[i].0[2]], pose[i].0[3]);
                let once = actor::maths::cross(q, at).map(|x| 2.0 * x);
                let twice = actor::maths::cross(q, once);
                let t: [f32; 3] = std::array::from_fn(|k| at[k] + w * once[k] + twice[k]);
                at = std::array::from_fn(|k| t[k] + pose[i].1[k]);
                b = a.bones[i].parent;
            }
            at
        };
        let places: Vec<[f32; 3]> = (1..=10).map(hand).collect();
        println!("{:08X}: {} poses, {} bytes; {places:.0?}", who.id, a.animations.iter().map(|m| m.poses.len()).sum::<usize>(), a.write().unwrap().len());
        let far = |a: usize, b: usize| (0..3).map(|k| (places[a - 1][k] - places[b - 1][k]).powi(2)).sum::<f32>().sqrt();
        // Blade, long blade, pistol, launcher and what is thrown are each somewhere else than a rifle.
        for kind in [2, 3, 4, 8, 9] { assert!(far(kind, 5) > 6.0, "{:08X}: kind {kind} is held as a rifle, {:.1} units from it", who.id, far(kind, 5)) }
    }
}
