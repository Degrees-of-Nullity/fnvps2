//! Laws 17.1 to 17.4 of docs/invariants.md: one picture is made while the last one is drawn.

mod scene;
use scene::skin::Skin;
use scene::*;

/// What the last picture is drawn from does not change while the next one is made, whoever stands there and whatever they wear by then; and each
/// picture is as if it were the only one.
#[test]
fn a_picture_leaves_the_last_one_alone() {
    let models = empty_models();
    let (mut words, mut people) = (0, 0);
    for seed in 0..60 {
        let mut r = Random(seed * 7919 + 3);
        let first = camera(&mut r, [0.0; 3], 300.0);
        let room = room_of(&soup(&mut r, first.eye, 60, 900.0), 3);
        let skins: Vec<Skin> = [30, 90, 60].iter().zip([0, 30, 120]).map(|(&n, first)| Skin::random(&mut r, n, first)).collect();
        let files: Vec<File> = skins.iter().map(|s| File::actor(&s.write())).collect();
        let mut wears = [[0u32; ACTORS]; 8];
        let mut poses = vec![];
        let mut scenes: Vec<Scene> = (0..8).map(|_| Scene::new(camera(&mut r, [0.0; 3], 300.0))).collect();
        for (i, scene) in scenes.iter_mut().enumerate() {
            for who in 0..ACTORS {
                // Most wear what they wore; and who is not seen may have changed too.
                wears[i][who] = if i > 0 && r.below(4) > 0 { wears[i - 1][who] } else { r.below(3) };
                if r.below(3) == 0 {
                    continue;
                }
                poses.push(skins[wears[i][who] as usize].pose(&mut r));
                let feet = std::array::from_fn(|k| scene.camera.eye[k] + r.around(250.0));
                scene.stand(who as u32, poses.last().unwrap(), feet, r.around(3.0));
                people += 1;
            }
        }
        let files = Files { room: &room, models: &models, things: None, cast: files.iter().collect() };
        words += in_turn(&files, &scenes, &wears).unwrap_or_else(|e| panic!("seed {seed}: {e}")) as u64;
    }
    println!("{words} words of orders, {people} people");
    assert!(words > 3_500_000 && people > 3000);
}

const FIELDS: [u32; 2] = [16_683, 20_000]; // NTSC, PAL

fn pace(times: &[[u32; 2]], field: u32) -> (u32, u32, u32) {
    let (make, draw): (Vec<u32>, Vec<u32>) = times.iter().map(|t| (t[0], t[1])).unzip();
    let (mut ahead, mut delay) = (0, 0);
    let late = unsafe { law_pace(make.as_ptr(), draw.as_ptr(), make.len() as u32, field, &mut ahead, &mut delay) };
    (late, ahead, delay)
}

/// No picture is late as long as making one and drawing one each take less than 95% of its time, and both together do not grow by more than 5% of it from one
/// to the next. One after the other they would have been late for most of these.
#[test]
fn both_have_the_whole_time_of_a_picture() {
    let (mut most, mut all, mut would) = (0, 0, 0);
    for seed in 0..4000 {
        let mut r = Random(seed * 104_729 + 11);
        let field = FIELDS[seed as usize % 2];
        let whole = 2.0 * field as f32;
        let (mut both, mut part, mut goal) = (0.3f32, 0.5f32, 0.5);
        let times: Vec<[u32; 2]> = (0..600).map(|i| {
            if i % (20 + seed as usize % 80) == 0 {
                goal = r.unit() * 1.9;
            }
            both += (goal - both).clamp(-0.3, 0.049);
            part = (part + r.around(0.2)).clamp(0.0, 1.0);
            // Neither more than its 95%: what one cannot take the other has.
            let make = (both * part).clamp((both - 0.95).max(0.0), 0.95);
            [make, both - make].map(|v| (v * whole) as u32)
        }).collect();
        assert!(times.iter().flatten().all(|t| *t as f32 <= whole * 0.951));
        let (late, ahead, delay) = pace(&times, field);
        assert_eq!(late, 0, "seed {seed}");
        assert!(delay <= 4 * field, "seed {seed}: {delay} us from the button to the picture");
        would += times.iter().filter(|t| t[0] + t[1] > 2 * field).count();
        most += ahead;
        all += times.len();
    }
    println!("{most} of {all} made ahead, {would} would have been late");
    assert!(would > all / 4);
}

/// Where there is time enough nothing is made ahead: what one presses is seen in the next picture. And it is not done to and fro.
#[test]
fn nobody_waits_longer_than_needed() {
    for field in FIELDS {
        let whole = 2 * field;
        let light = vec![[whole / 2, whole / 4]; 300];
        assert_eq!(pace(&light, field), (0, 0, whole));
        // One heavy picture: it is late, and for two seconds the next ones are made ahead.
        let mut one = light.clone();
        one[100] = [whole / 2, whole * 6 / 10];
        let (late, ahead, _) = pace(&one, field);
        assert!(late == 1 && (55..=65).contains(&ahead), "{late} late, {ahead} ahead");
        // Heavy now and then: once ahead, it stays so, and one alone is late.
        let turns: Vec<[u32; 2]> = (0..600).map(|i| if i % 40 == 20 { [whole * 6 / 10, whole * 6 / 10] } else { light[0] }).collect();
        let (late, ahead, _) = pace(&turns, field);
        assert!(late == 1 && ahead > 550, "{late} late, {ahead} ahead");
    }
}

#[test]
fn turns_make_sizes_npc_slots_to_cast_when_mine_is_last() {
    let models = empty_models();
    let mut r = Random(42);
    let room = room_of(&soup(&mut r, [0.0; 3], 12, 500.0), 1);
    let npc = Skin::random(&mut r, 30, 0);
    let mine = Skin::random(&mut r, 120, 60);
    let npc_file = File::actor(&npc.write());
    let mine_file = File::actor(&mine.write());
    let files = Files { room: &room, models: &models, things: None, cast: vec![&npc_file, &mine_file] };
    let (without_total, without_npc, without_last) = turns_mine_last_bytes(&files, false);
    let (with_total, with_npc, with_last) = turns_mine_last_bytes(&files, true);
    assert!(without_npc == without_last && without_total > 0);
    assert!(with_npc < with_last, "NPC slot ({with_npc}) must be smaller than player slot ({with_last})");
    assert_eq!(with_last, without_last);
    let packet_saved = 2 * (ACTORS as u32 - 1) * (with_last - with_npc);
    assert!(with_total + packet_saved < without_total, "expected saving more than {packet_saved} B");
    let chain_saved = without_total - (with_total + packet_saved);
    assert_eq!(chain_saved % (2 * (ACTORS as u32 - 1)), 0, "chain saving {chain_saved} B must divide across 2*(ACTORS-1) slots");
}

/// A piece that flies has its corners where its owner would have them: nothing of the one is in the other's place, and both are whole.
#[test]
fn a_piece_and_its_owner_are_as_if_each_were_alone() {
    const PART: u8 = 2;
    let (models, mut flown) = (empty_models(), 0);
    for seed in 0..40 {
        let mut r = Random(seed * 7919 + 11);
        let eye = Camera { eye: [-600.0, 0.0, 0.0], yaw: 0.0, pitch: 0.0, roll: 0.0, closer: 0.0 };
        let room = room_of(&soup(&mut r, eye.eye, 20, 900.0), 1);
        let skin = Skin::random(&mut r, 400, 0);
        let mut bytes = skin.write();
        let number = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        let (batches, table) = (number(12), number(44));
        let of: Vec<u32> = (0..batches).map(|i| [0, 2, 2 | 8, 2 | 16, 2 | 64][(i + seed as usize) % 5]).collect();
        let corners: Vec<u32> = (0..batches).map(|i| number(table + i * 16 + 8) as u32).collect();
        for (i, part) in of.iter().enumerate() {
            bytes[table + i * 16 + 12..table + i * 16 + 16].copy_from_slice(&part.to_le_bytes());
        }
        let file = File::actor(&bytes);
        let files = Files { room: &room, models: &models, things: None, cast: vec![&file] };
        let (stands, flies) = (skin.pose(&mut r), skin.pose(&mut r));
        let mut owner = Scene::new(eye);
        owner.stand(0, &stands, r.point(200.0), 0.3);
        owner.actors[0].gone_mask = 1 << (PART - 1);
        let mut piece = Scene::new(eye);
        piece.has_sever = true;
        piece.sever = ActorSever { who: 0, part: PART, pad: [0; 3], pose: flies.as_ptr(), feet: r.point(200.0), yaw: 1.1, lit: EVEN };
        let mut both = owner.clone();
        both.has_sever = true;
        both.sever = piece.sever;
        let drawn = |scene: &Scene| {
            let p = paint(&files, scene, false);
            let none = paint(&files, &Scene::new(eye), false);
            assert!(p.used.words <= p.used.bound);
            (p.drawn[none.drawn.len()..].to_vec(), p.used.triangles - none.used.triangles)
        };
        let (one, other, all) = (drawn(&owner), drawn(&piece), drawn(&both));
        assert_eq!(all.0, [one.0, other.0].concat(), "seed {seed}");
        if other.1 > 0 {
            let whole: u32 = of.iter().zip(&corners).filter(|(&p, _)| p & 7 == 2 && p & 8 == 0).map(|(_, n)| n / 3).sum();
            assert_eq!(other.1, whole, "seed {seed}: a piece is not whole");
            flown += 1;
        }
    }
    assert!(flown > 20, "{flown}");
}

#[test]
fn turns_make_handles_empty_cast_single_slot_smaller_player_and_oom() {
    let models = empty_models();
    let mut r = Random(42);
    let room = room_of(&soup(&mut r, [0.0; 3], 12, 500.0), 1);
    let npc = Skin::random(&mut r, 30, 0);
    let mine = Skin::random(&mut r, 120, 60);
    let npc_file = File::actor(&npc.write());
    let mine_file = File::actor(&mine.write());
    let one = Files { room: &room, models: &models, things: None, cast: vec![&npc_file] };
    let two = Files { room: &room, models: &models, things: None, cast: vec![&npc_file, &mine_file] };
    let rev = Files { room: &room, models: &models, things: None, cast: vec![&mine_file, &npc_file] };
    let empty = Files { room: &room, models: &models, things: None, cast: vec![] };

    assert!(turns_make_edge(&one, 2, 1, -1));    // count <= mine_last
    assert!(turns_make_edge(&two, 1, 1, -1));    // actors <= 1
    assert!(turns_make_edge(&rev, 2, 1, -1));    // player smaller than NPC
    assert!(turns_make_edge(&empty, 2, 0, -1));  // empty cast (cast_count == 0)
    assert!(!turns_make_edge(&one, 2, 0, 0));    // OOM on packet
    assert!(!turns_make_edge(&one, 2, 0, 4));    // OOM on chain
}
