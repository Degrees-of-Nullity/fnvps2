//! Laws 35.1-35.7: outdoor haze in the console's part.
mod scene;

use room::{Alpha, Collision, Indexed, Mesh, Point, Room};
use scene::*;

extern "C" {
    fn haze_test_slope() -> f32;
    fn haze_test_base() -> f32;
    fn haze_test_near() -> f32;
    fn haze_test_far() -> f32;
    fn haze_test_shoot_max() -> f32;
    fn haze_test_fog(w: f32) -> f32;
    fn haze_test_color(hour: f32, out: *mut u8);
    fn haze_test_hash_tag(blend: bool) -> u32;
    fn haze_test_regs() -> u32;
}

fn color_of(hour: f32) -> [u8; 3] {
    let mut c = [0u8; 3];
    unsafe { haze_test_color(hour, c.as_mut_ptr()) };
    c
}

fn tex(width: u32, height: u32, alpha: Alpha) -> Indexed {
    Indexed { width, height, palette: vec![[128, 128, 128, 255]; 256], indices: vec![0; (width * height) as usize], alpha }
}

fn point(p: [f32; 3]) -> Point {
    Point { position: p, normal: [0.0, 0.0, 1.0], uv: [0.5, 0.5], color: [0.5; 3] }
}

fn far_mesh(texture: usize) -> Mesh {
    Mesh {
        texture,
        points: vec![point([9000.0, -200.0, -100.0]), point([10000.0, 200.0, -100.0]), point([9500.0, 0.0, 200.0])],
        triangles: vec![[0, 1, 2]],
    }
}

fn near_mesh(texture: usize) -> Mesh {
    Mesh {
        texture,
        points: vec![point([100.0, -20.0, -10.0]), point([140.0, 20.0, -10.0]), point([120.0, 0.0, 20.0])],
        triangles: vec![[0, 1, 2]],
    }
}

fn room_file(meshes: Vec<Mesh>, textures: Vec<Indexed>) -> File {
    let r = Room::build([0.0; 3], 0.0, textures, &meshes, Collision::build(&[]).unwrap()).write();
    File::room(&r)
}

fn model_file(meshes: Vec<Mesh>) -> File {
    let textures = vec![plain(); 6];
    let parts = (0..PARTS).map(|_| meshes.clone()).collect::<Vec<_>>();
    File::models(&room::model::write(&textures, &parts))
}

fn actor_file(skin: &skin::Skin) -> File {
    let bytes = skin.write();
    message(unsafe { core_actor_check(File::new(&bytes).at(), bytes.len() as u32) }).unwrap();
    File::actor(&bytes)
}

fn simple_skin() -> skin::Skin {
    skin::Skin {
        bones: vec![(None, [0.0; 3])],
        points: vec![vec![(0, 1.0, [0.0, 0.0, 0.0])], vec![(0, 1.0, [40.0, 0.0, 0.0])], vec![(0, 1.0, [0.0, 40.0, 0.0])]],
        triangles: vec![(0, [0, 1, 2], [80, 80, 80])],
        textures: 1,
        normals: vec![[0; 3]; 3],
    }
}

const POSE: [Joint; 1] = [Joint { turn: [0.0, 0.0, 0.0, 1.0], at: [0.0, 0.0, 0.0, 1.0] }];

fn haze_scene(cam: Camera) -> Scene {
    let mut s = Scene::new(cam);
    s.haze_active = true;
    s.haze_color = [11, 22, 33];
    s
}

fn camera_ahead() -> Camera {
    Camera { eye: [0.0; 3], yaw: 0.0, pitch: 0.0, roll: 0.0, closer: 0.0 }
}

fn fogcol_word(c: [u8; 3]) -> u32 {
    c[0] as u32 | (c[1] as u32) << 8 | (c[2] as u32) << 16
}

#[test]
fn haze_colour_follows_the_hour_without_a_jump() {
    // The colour is the horizon table's colour, continuous around the clock and at 15:30.
    let mut prev = color_of(0.0);
    for i in 1..=24 * 1000 {
        let hour = i as f32 * 0.001;
        let cur = color_of(hour % 24.0);
        for c in 0..3 {
            let diff = (i32::from(cur[c]) - i32::from(prev[c])).abs();
            assert!(diff <= 2, "haze colour jumps {diff} at {hour}: {prev:?} -> {cur:?}");
        }
        prev = cur;
    }
    assert_eq!(color_of(15.5), [190, 179, 149], "at 15:30 the sky has no tint and no glow: the low sky as it is");
    let before = color_of(15.49);
    let after = color_of(15.51);
    for c in 0..3 {
        assert!((i32::from(before[c]) - i32::from(after[c])).abs() <= 2);
    }
    // The chain writes that colour to FOGCOL, once per piece and not from the piece's own data.
    let room = room_file(vec![far_mesh(0)], vec![plain()]);
    let models = empty_models();
    let files = Files { room: &room, models: &models, things: None, cast: vec![] };
    let mut scene = haze_scene(camera_ahead());
    scene.haze_color = [17, 34, 51];
    let p = paint(&files, &scene, false);
    assert!(p.used.fogcol_count >= 1);
    assert_eq!(p.used.fogcol[0], fogcol_word([17, 34, 51]));
    // The constants the VU receives are the formula and tag constants, not a rounding of them.
    let near = 2048.0f32;
    let far = 16384.0f32;
    assert_eq!(unsafe { haze_test_near() }, near);
    assert_eq!(unsafe { haze_test_far() }, far);
    assert_eq!(p.used.haze_q4w, (-255.0f32 / (far - near)).to_bits());
    assert_eq!(p.used.haze_q5w, (255.0f32 * far / (far - near)).to_bits());
    assert_eq!(p.used.haze_q6, [255.0f32.to_bits(), 0, 16.0f32.to_bits(), 0]);
    assert_eq!(&p.used.haze_tag[..4], &[0, 0x301d_c000, 0x412, 0]);
    assert_eq!(&p.used.haze_tag[4..], &[0, 0x303d_c000, 0x412, 0]);
    assert_eq!(unsafe { haze_test_hash_tag(false) }, 0x301d_c000);
    assert_eq!(unsafe { haze_test_hash_tag(true) }, 0x303d_c000);
    assert_eq!(unsafe { haze_test_regs() }, 0x412);
}

#[test]
fn haze_stays_under_a_quarter_where_fire_reaches() {
    // How far anybody sees outdoors with the game's settings: only who sees fires. The loaded story's own farthest fire
    // is checked through playcheck in haze_stays_under_a_quarter_at_the_loaded_storys_farthest_fire.
    let near = unsafe { haze_test_near() };
    let far = unsafe { haze_test_far() };
    let reach = unsafe { haze_test_shoot_max() };
    assert!(near > 0.0 && far > near && reach > near);
    let quarter_at = near + (far - near) * 0.25;
    assert!(reach <= quarter_at, "somebody may fire from {reach}, quarter haze at {quarter_at}");
    let fog = unsafe { haze_test_fog(reach) };
    let amount = 1.0 - fog / 255.0;
    assert!(amount >= 0.0 && amount <= 0.25, "haze at firing distance {amount}");
    // Constants match the formula at both ends and the middle.
    let slope = unsafe { haze_test_slope() };
    let base = unsafe { haze_test_base() };
    for w in [near, (near + far) * 0.5, far] {
        let got = (base + slope * w) / 255.0;
        let want = (far - w) / (far - near);
        assert!((got - want).abs() < 1e-4, "{w}: {got} vs {want}");
    }
}

#[test]
fn haze_switch_off_keeps_every_chain_word() {
    let room = room_file(vec![far_mesh(0)], vec![plain()]);
    let models = empty_models();
    let files = Files { room: &room, models: &models, things: None, cast: vec![] };
    let mut scene = Scene::new(camera_ahead());
    scene.haze_active = false;
    let p = paint(&files, &scene, false);
    assert_eq!(p.used.haze_programs, [0; 5]);
    assert_eq!((p.used.fogcol_count, p.used.fogcol[0]), (1, 0xffffff), "the only fog of a room is the white of law 1.19");
    assert_eq!(p.used.haze_splits, 0);
    assert_eq!(p.used.haze_constants, 0);
    // Same scene with haze on is different (and uses the haze path); off stays the old words.
    let mut on = scene.clone();
    on.haze_active = true;
    on.haze_color = [1, 2, 3];
    let q = paint(&files, &on, false);
    assert!(q.used.words > 0);
    assert_ne!(q.used.haze_programs, [0; 5]);
    // An indoors room with haze requested off is also the untouched chain.
    let mut indoor = scene.clone();
    indoor.haze_active = false;
    indoor.day_active = false;
    let r = paint(&files, &indoor, false);
    assert_eq!(r.used, p.used);
}

/// 1.19: a colour is cut to 5 bits, which takes 4 of 255 from it, and half of it where it is dark.
#[test]
fn what_is_solid_in_a_room_keeps_its_light() {
    let glass = Indexed { palette: vec![[128, 128, 128, 90]; 256], ..tex(8, 8, Alpha::Blend) };
    let room = room_file(vec![near_mesh(0), far_mesh(0), near_mesh(1)], vec![plain(), glass]);
    let models = model_file(vec![near_mesh(0)]);
    let files = Files { room: &room, models: &models, things: None, cast: vec![] };
    // What is in the hand comes after the glass, and is solid again.
    let mut scene = Scene::new(camera_ahead());
    scene.has_held = true;
    scene.held = Placed { part: 0, frame: Frame { axis: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], at: [0.0; 3] }, tint: [1.0; 3] };
    let p = paint(&files, &scene, false).used;
    assert!(p.solid >= 2 && p.lifted == p.solid, "{} of {} solid batches keep their light", p.lifted, p.solid);

    // What the GS makes of it: fog, then the table, then 5 bits.
    let shown = |v: i32, white: i32| (-4..4).map(|d| (((v * white + 255 * (256 - white)) >> 8) + d).clamp(0, 255) & 0xf8).sum::<i32>() as f32 / 8.0;
    let (mut with, mut without) = (0.0f32, 0.0f32);
    for v in 4..=240 {
        with = with.max((shown(v, p.white as i32) - v as f32).abs());
        without = without.max((shown(v, 256) - v as f32).abs());
    }
    assert!(with <= 4.0 && without >= 4.0, "off by {with} at most, and by {without} without");
    let dark = (4..=64).map(|v| shown(v, p.white as i32) - v as f32).sum::<f32>() / 61.0;
    assert!(dark.abs() < 0.6, "what is dark is off by {dark} on the average");

    // Outdoors the fog is the haze, and where there is no world nothing is mixed with it.
    let out = paint(&files, &haze_scene(camera_ahead()), false).used;
    assert_eq!((out.lifted, out.fogcol[0]), (0, fogcol_word([11, 22, 33])));
}

#[test]
fn haze_is_on_ground_things_and_not_on_sky_or_hands_or_added_colour() {
    // Far land geometry takes haze, through XYZF2 packets split for the new program.
    let room = room_file(vec![far_mesh(0)], vec![plain()]);
    let models = empty_models();
    let files = Files { room: &room, models: &models, things: None, cast: vec![] };
    let scene = haze_scene(camera_ahead());
    let p = paint(&files, &scene, false);
    assert!(p.used.haze_programs[3] + p.used.haze_programs[4] > 0, "far room batch hazes");
    assert!(p.used.haze_splits > 0 && p.used.haze_constants > 0);
    assert!(p.used.fogcol_count >= 1 && p.used.fogcol[0] == fogcol_word(scene.haze_color));

    // Near geometry keeps the old program.
    let near_room = room_file(vec![near_mesh(0)], vec![plain()]);
    let nf = Files { room: &near_room, models: &models, things: None, cast: vec![] };
    let np = paint(&nf, &scene, false);
    assert_eq!(np.used.haze_programs, [0; 5]);
    assert_eq!(np.used.haze_splits, 0);
    assert!(np.used.words <= np.used.bound);
    // A blended room batch uses the blended tag setup.
    let blend_room = room_file(vec![far_mesh(0)], vec![tex(64, 64, Alpha::Blend)]);
    let bf2 = Files { room: &blend_room, models: &models, things: None, cast: vec![] };
    let mut bs2 = haze_scene(camera_ahead());
    bs2.seen = std::ptr::null();
    let bp2 = paint(&bf2, &bs2, false);
    // The only batch is a blend one: either old (none) or the blended packed loop.
    assert!(bp2.used.haze_programs[4] > 0 || bp2.used.haze_programs[3] > 0);
    assert_eq!(bp2.used.haze_programs[4] > 0, true, "blended room batch uses blended haze: {:?}", bp2.used.haze_programs);

    // Models (things that stand/lie about, doors) use the haze too.
    let shape: Vec<Tri> = vec![[[0.0, 0.0, 0.0], [80.0, 0.0, 0.0], [0.0, 80.0, 0.0]]];
    let model = model_file(painted(&shape, 1, 0));
    let empty_room = room_file(vec![], vec![plain()]);
    let mf = Files { room: &empty_room, models: &model, things: None, cast: vec![] };
    let mut ms = haze_scene(camera_ahead());
    ms.place(0, Frame { axis: [[0.0, 0.0, 0.0], [0.0, 0.0, 0.0], [0.0, 0.0, 0.0]], at: [9000.0, 0.0, 0.0] });
    // proper identity axes with offset ahead
    ms.placed[0].frame = Frame { axis: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], at: [9000.0, 0.0, 0.0] };
    let mp = paint(&mf, &ms, false);
    assert!(mp.used.haze_programs[3] + mp.used.haze_programs[4] > 0, "model part hazes");

    // Sky dome gets no haze even when a far sky batch is visible.
    let sky = Mesh {
        texture: 0,
        points: vec![point([50000.0, -45000.0, -5000.0]), point([50000.0, 45000.0, -5000.0]), point([50000.0, 0.0, 40000.0])],
        triangles: vec![[0, 1, 2]],
    };
    let sky_room = room_file(vec![sky], vec![tex(256, 128, Alpha::Opaque)]);
    let sf = Files { room: &sky_room, models: &models, things: None, cast: vec![] };
    let sp = paint(&sf, &scene, false);
    assert_eq!(sp.used.haze_programs, [0; 5], "sky has no haze");

    // Horizon band has no haze either.
    let band_room = room_file(vec![], vec![plain()]);
    let bf = Files { room: &band_room, models: &models, things: None, cast: vec![] };
    let mut bs = haze_scene(camera_ahead());
    bs.day_active = true;
    bs.day_land = [1.0; 3];
    bs.day_sky = [1.0; 3];
    bs.day_bg = [1, 2, 3];
    bs.day_band = [40, 50, 60, 30];
    let bp = paint(&bf, &bs, false);
    assert_eq!(bp.used.haze_programs, [0; 5], "horizon band has no haze");

    // An actor and a severed part get people haze.
    let skin = simple_skin();
    let af = actor_file(&skin);
    let cf = Files { room: &empty_room, models: &models, things: None, cast: vec![&af] };
    let mut asn = haze_scene(camera_ahead());
    asn.stand(0, &POSE, [9000.0, 0.0, 0.0], 0.0);
    let ap = paint(&cf, &asn, false);
    assert!(ap.used.haze_programs[2] > 0, "actor hazes: {:?}", ap.used.haze_programs);
    let mut bytes = skin.write();
    let boff = u32::from_le_bytes(bytes[44..48].try_into().unwrap()) as usize;
    bytes[boff + 12..boff + 16].copy_from_slice(&1u32.to_le_bytes());
    let sev_actor = File::actor(&bytes);
    let csf = Files { room: &empty_room, models: &models, things: None, cast: vec![&sev_actor] };
    let mut sv = haze_scene(camera_ahead());
    sv.has_sever = true;
    sv.sever = ActorSever { who: 0, part: 1, pad: [0; 3], pose: POSE.as_ptr(), feet: [9000.0, 0.0, 0.0], yaw: 0.0, lit: EVEN };
    let svp = paint(&csf, &sv, false);
    assert!(svp.used.haze_programs[2] > 0, "severed part hazes: {:?}", svp.used.haze_programs);

    // Shadows and smoke/shots (sprites), over and added, take haze; additive writes FOGCOL black.
    let mut sh = haze_scene(camera_ahead());
    sh.shadow_count = 1;
    sh.shadows[0] = Shadow { at: [9000.0, 0.0, 0.0], radius: 20.0, normal: [1.0, 0.0, 0.0], alpha: 60, pad: [0; 3] };
    let shp = paint(&files, &sh, false);
    assert!(shp.used.haze_programs[1] > 0, "shadow hazes: {:?}", shp.used.haze_programs);
    let mut sm = haze_scene(camera_ahead());
    sm.sprite_count = 1;
    sm.sprites[0] = Sprite { at: [9000.0, 0.0, 0.0], size: 20.0, turn: 0.0, texture: 0, color: [128; 4], add: false };
    let smp = paint(&files, &sm, false);
    assert!(smp.used.haze_programs[1] > 0, "shot/smoke hazes");
    let mut add = haze_scene(camera_ahead());
    add.sprite_count = 1;
    add.sprites[0] = Sprite { at: [9000.0, 0.0, 0.0], size: 20.0, turn: 0.0, texture: 0, color: [128; 4], add: true };
    let addp = paint(&files, &add, false);
    assert!(addp.used.haze_programs[1] > 0, "added sprite still hazes");
    assert!(addp.used.fogcol[..addp.used.fogcol_count.min(4) as usize].contains(&0), "additive FOGCOL is black: {:?}", &addp.used.fogcol[..addp.used.fogcol_count.min(4) as usize]);

    // The player's held weapon and hands keep the old program even when far from the eye.
    let mut held = haze_scene(camera_ahead());
    held.has_held = true;
    held.held = Placed { part: 0, frame: Frame { axis: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], at: [9000.0, 0.0, 0.0] }, tint: [1.0; 3] };
    let hp = paint(&mf, &held, false);
    assert_eq!(hp.used.haze_programs, [0; 5], "held weapon has no haze");
    let far_skin = skin::Skin {
        bones: vec![(None, [9000.0, 0.0, 0.0])],
        points: vec![vec![(0, 1.0, [0.0, 0.0, 0.0])], vec![(0, 1.0, [40.0, 0.0, 0.0])], vec![(0, 1.0, [0.0, 40.0, 0.0])]],
        triangles: vec![(0, [0, 1, 2], [80, 80, 80])],
        textures: 1,
        normals: vec![[0; 3]; 3],
    };
    let hf = actor_file(&far_skin);
    let hcf = Files { room: &empty_room, models: &models, things: None, cast: vec![&hf] };
    let far_pose = [Joint { turn: [0.0, 0.0, 0.0, 1.0], at: [9000.0, 0.0, 0.0, 1.0] }];
    let mut hands = haze_scene(camera_ahead());
    hands.has_hands = true;
    hands.hands = Actor { who: 0, pose: far_pose.as_ptr(), feet: [0.0; 3], yaw: 0.0, lit: EVEN, open: 0.0, shut: 0.0, parts: std::ptr::null(), part: 0, gone_mask: 0, pick_rgb: [0; 3] };
    hands.hands_at = Bone::HERE;
    let handp = paint(&hcf, &hands, false);
    assert_eq!(handp.used.haze_programs, [0; 5], "hands have no haze");
}

#[test]
fn haze_fits_the_chain_bound() {
    // A worst-ish outdoor scene: many room batches, parts, things, actors and sprites, all hazed.
    let mut r = Random(77);
    let tris: Vec<Tri> = (0..24 * 40).map(|_| {
        let x = 9000.0 + r.unit() * 500.0;
        [[x, r.around(500.0), r.around(500.0)], [x + 100.0, r.around(500.0), r.around(500.0)], [x + 50.0, r.around(500.0), r.around(500.0)]]
    }).collect();
    let room = File::room(&Room::build([0.0; 3], 0.0, vec![plain(), plain()], &painted(&tris, 2, 0), Collision::build(&[]).unwrap()).write());
    let shape: Vec<Tri> = (0..24 * 12).map(|_| {
        let x = 9000.0 + r.unit() * 500.0;
        [[x, r.around(300.0), r.around(300.0)], [x + 100.0, r.around(300.0), r.around(300.0)], [x + 50.0, r.around(300.0), r.around(300.0)]]
    }).collect();
    let model = File::models(&room::model::write(&vec![plain(); 6], &vec![painted(&shape, 2, 0); PARTS]));
    let thing = File::models(&room::model::write(&vec![plain(); 6], &vec![painted(&shape[..24 * 3], 2, 0); PARTS]));
    let skin = skin::Skin::random(&mut r, 24, 0);
    let af = actor_file(&skin);
    let pose = skin.pose(&mut r);
    let mut scene = haze_scene(camera_ahead());
    for i in 0..PLACED {
        scene.place((i % PARTS) as i32, Frame { axis: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], at: [9000.0 + i as f32 * 5.0, 0.0, 0.0] });
    }
    for i in 0..THINGS {
        scene.things[i] = Placed { part: (i % PARTS) as i32, frame: Frame { axis: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], at: [9000.0 + i as f32 * 5.0, 0.0, 0.0] }, tint: [1.0; 3] };
    }
    scene.thing_count = THINGS as u32;
    for i in 0..ACTORS {
        scene.actors[i] = Actor { who: i as u32, pose: pose.as_ptr(), feet: [9000.0 + i as f32 * 20.0, 0.0, 0.0], yaw: 0.0, lit: EVEN, open: 0.0, shut: 0.0, parts: std::ptr::null(), part: 0, gone_mask: 0, pick_rgb: [0; 3] };
    }
    scene.actor_count = ACTORS as u32;
    for i in 0..SPRITES {
        scene.sprites[i] = Sprite { at: [9000.0, r.around(100.0), r.around(100.0)], size: 10.0, turn: 0.0, texture: 1, color: [128; 4], add: i % 2 == 0 };
    }
    scene.sprite_count = SPRITES as u32;
    scene.shadow_count = ACTORS as u32;
    for i in 0..ACTORS {
        scene.shadows[i] = Shadow { at: [9000.0, 0.0, -20.0], radius: 10.0, normal: [0.0, 0.0, 1.0], alpha: 52, pad: [0; 3] };
    }
    let files = Files { room: &room, models: &model, things: Some(&thing), cast: vec![&af; ACTORS] };
    let p = paint(&files, &scene, false);
    assert!(p.used.words <= p.used.bound, "{} words > {}", p.used.words, p.used.bound);
}

#[test]
fn haze_split_cap_never_overflows_chain_words_on_oversized_scene() {
    // > 1,700 far packed batches across room (60), placed models (48 * 30 = 1,440), and things (64 * 6 = 384).
    let mut r = Random(99);
    let mut make_tris = |n: usize| -> Vec<Tri> {
        (0..n).map(|_| {
            let x = 9000.0 + r.unit() * 500.0;
            [[x, r.around(500.0), r.around(500.0)], [x + 100.0, r.around(500.0), r.around(500.0)], [x + 50.0, r.around(500.0), r.around(500.0)]]
        }).collect()
    };
    let room_tris = make_tris(24 * 60);
    let model_tris = make_tris(24 * 30);
    let thing_tris = make_tris(24 * 6);
    let room = File::room(&Room::build([0.0; 3], 0.0, vec![plain(), plain()], &painted(&room_tris, 2, 0), Collision::build(&[]).unwrap()).write());
    let model = File::models(&room::model::write(&vec![plain(); 6], &vec![painted(&model_tris, 2, 0); PARTS]));
    let thing = File::models(&room::model::write(&vec![plain(); 6], &vec![painted(&thing_tris, 2, 0); PARTS]));
    let mut scene = haze_scene(camera_ahead());
    for i in 0..PLACED {
        scene.place((i % PARTS) as i32, Frame { axis: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], at: [9000.0 + i as f32 * 5.0, 0.0, 0.0] });
    }
    for i in 0..THINGS {
        scene.things[i] = Placed { part: (i % PARTS) as i32, frame: Frame { axis: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], at: [9000.0 + i as f32 * 5.0, 0.0, 0.0] }, tint: [1.0; 3] };
    }
    scene.thing_count = THINGS as u32;
    let files = Files { room: &room, models: &model, things: Some(&thing), cast: vec![] };
    let p = paint(&files, &scene, false);
    assert!(p.used.words <= p.used.bound, "{} words > {}", p.used.words, p.used.bound);
    let packed_haze = p.used.haze_programs[3] + p.used.haze_programs[4];
    assert_eq!(packed_haze, 1536, "expected haze split cap of 1536, got {packed_haze}");
}

#[test]
fn haze_near_geometry_rem_cases_and_daylight_branches() {
    let models = empty_models();
    let empty_room = room_file(vec![], vec![plain()]);
    let skin = simple_skin();
    let af = actor_file(&skin);

    // Near actor, near sprite, near shadow, and near straddling triangle: all stay unhazed.
    let near_cut = Mesh {
        texture: 0,
        points: vec![point([4.0, -20.0, -10.0]), point([40.0, 20.0, -10.0]), point([30.0, 0.0, 20.0])],
        triangles: vec![[0, 1, 2]],
    };
    let near_room = room_file(vec![near_cut.clone()], vec![plain()]);
    let nf = Files { room: &near_room, models: &models, things: None, cast: vec![&af] };
    let mut ns = haze_scene(camera_ahead());
    ns.stand(0, &POSE, [120.0, 0.0, 0.0], 0.0);
    ns.shadow_count = 1;
    ns.shadows[0] = Shadow { at: [120.0, 0.0, -20.0], radius: 10.0, normal: [0.0, 0.0, 1.0], alpha: 52, pad: [0; 3] };
    ns.sprite_count = 1;
    ns.sprites[0] = Sprite { at: [120.0, 0.0, 0.0], size: 10.0, turn: 0.0, texture: 0, color: [128; 4], add: false };
    let np = paint(&nf, &ns, false);
    assert_eq!(np.used.haze_programs, [0; 5], "near geometry stays unhazed: {:?}", np.used.haze_programs);
    assert!(np.used.words <= np.used.bound);

    // Far room meshes covering all emit_batch packet tag remainders (1, 2, 3, 4 triangles).
    let rem_meshes: Vec<Mesh> = (0..4usize).map(|i| {
        let tris = i + 1;
        let pts = (0..tris).flat_map(|t| {
            let y = -150.0 + t as f32 * 80.0;
            [point([9000.0, y, -50.0]), point([9200.0, y + 40.0, -50.0]), point([9100.0, y + 20.0, 50.0])]
        }).collect();
        let idx = (0..tris as u32).map(|t| [t * 3, t * 3 + 1, t * 3 + 2]).collect();
        Mesh { texture: i, points: pts, triangles: idx }
    }).collect();
    let rem_room = room_file(rem_meshes, vec![plain(), plain(), plain(), plain()]);
    let rf = Files { room: &rem_room, models: &models, things: None, cast: vec![] };
    let rp = paint(&rf, &haze_scene(camera_ahead()), false);
    assert_eq!(rp.used.haze_programs[3], 4, "all 4 remainder batches haze: {:?}", rp.used.haze_programs);
    assert!(rp.used.words <= rp.used.bound);

    // Combined day_active + haze_active: sky dome (clipped + far), clipped land, blended/additive room,
    // blended things panes, shadows, and over + additive sprites.
    let sky = Mesh {
        texture: 0,
        points: vec![
            point([50000.0, -45000.0, -5000.0]), point([50000.0, 45000.0, -5000.0]), point([50000.0, 0.0, 40000.0]),
            point([4.0, -50000.0, -5000.0]), point([50000.0, 45000.0, -5000.0]), point([50000.0, 0.0, 40000.0]),
        ],
        triangles: vec![[0, 1, 2], [3, 4, 5]],
    };
    let land_cut = Mesh { texture: 1, ..near_cut };
    let blend_far = far_mesh(2);
    let add_far = far_mesh(3);
    let day_room = room_file(
        vec![sky, land_cut, blend_far, add_far],
        vec![tex(256, 128, Alpha::Opaque), plain(), tex(16, 16, Alpha::Blend), tex(16, 16, Alpha::Add)],
    );
    let pane = tex(16, 16, Alpha::Blend);
    let thing_file = File::things(&room::model::write(
        &[plain(), plain(), pane.clone(), pane],
        &vec![vec![far_mesh(0), far_mesh(2)]; PARTS],
    ));
    let df = Files { room: &day_room, models: &models, things: Some(&thing_file), cast: vec![] };
    let mut ds = haze_scene(camera_ahead());
    ds.day_active = true;
    ds.day_land = [0.9; 3];
    ds.day_sky = [1.0; 3];
    ds.day_bg = [10, 20, 30];
    ds.day_band = [40, 50, 60, 30];
    ds.haze_color = [40, 50, 60];
    ds.thing_count = 1;
    ds.things[0] = Placed { part: 0, frame: Frame { axis: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]], at: [0.0; 3] }, tint: [1.0; 3] };
    ds.shadow_count = 1;
    ds.shadows[0] = Shadow { at: [9000.0, 0.0, -20.0], radius: 10.0, normal: [0.0, 0.0, 1.0], alpha: 52, pad: [0; 3] };
    ds.sprite_count = 2;
    ds.sprites[0] = Sprite { at: [9000.0, -40.0, 0.0], size: 10.0, turn: 0.0, texture: 0, color: [128; 4], add: false };
    ds.sprites[1] = Sprite { at: [9000.0, 40.0, 0.0], size: 10.0, turn: 0.0, texture: 0, color: [128; 4], add: true };
    let dp = paint(&df, &ds, false);
    assert!(dp.used.words <= dp.used.bound, "{} > {}", dp.used.words, dp.used.bound);
    assert!(dp.used.fogcol_count >= 3, "expected >= 3 FOGCOL writes, got {}", dp.used.fogcol_count);

    // Unused empty room sanity check keeps helper binding alive.
    let _ = empty_room;
}
