//! Plain-shape Kilnlight tests for severed-limb triangle sorting, stumps, and caps (law 21.33).

use actor::file::{Actor, Animation, Bone, Corner, Hold, Point};
use actor::preview::Loaded;
use actor::reduce::{Body, Group, Vertex};
use gamedata::Transform;
use room::{Alpha, Image};

const PART_STUMP: u32 = 0;
const PART_HEAD: u32 = 2;
const PART_L_ARM: u32 = 3;
const PART_R_ARM: u32 = 4;
const TORSO_CAP: u32 = 1 << 3;
const PIECE_CAP: u32 = 1 << 4;

fn batch_zeros(bytes: &[u8]) -> Vec<u32> {
    let word = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap());
    let batches = word(12) as usize;
    let table = word(44) as usize;
    (0..batches).map(|i| word(table + i * 16 + 12)).collect()
}

fn plain_quad_actor(tags: &[u32]) -> Actor {
    let n = tags.len();
    let mut points = Vec::new();
    let mut triangles = Vec::new();
    for i in 0..n {
        let x0 = i as f32 * 4.0;
        let base = points.len();
        for (dx, dy) in [(0.0, 0.0), (2.0, 0.0), (0.0, 2.0)] {
            let at = [x0 + dx, dy, 0.0];
            points.push(Point { first: Hold { bone: 0, weight: 1.0, at }, second: None, normal: [0.0, 0.0, 1.0], shift: [[0.0; 3]; 2], unlit: false });
        }
        let c = |k: usize| Corner { point: base + k, uv: [0.1 * k as f32, 0.2], color: [128; 3] };
        triangles.push((0, [c(0), c(1), c(2)]));
    }
    Actor {
        id: 1,
        height: 10.0,
        reach: 100.0,
        textures: vec![Image::from_fn(8, 8, |_, _| [180, 120, 90, 255]).index(Alpha::Opaque)],
        bones: vec![Bone { parent: None, role: 0, faces: [[0.0; 3]; 2], name: 0, at: [0.0; 3] }],
        points,
        triangles,
        triangle_tags: tags.to_vec(),
        animations: vec![Animation { role: 0, loops: false, rate: 10.0, travel: [0.0; 2], poses: vec![vec![([0.0, 0.0, 0.0, 1.0], [0.0; 3])]] }],
        hangs: vec![],
    }
}

#[test]
fn batches_sort_by_part_keep_stump_and_separate_caps() {
    let tags = vec![
        PART_L_ARM,
        PART_STUMP,
        PART_R_ARM | TORSO_CAP,
        PART_L_ARM | PIECE_CAP,
        PART_HEAD,
        PART_STUMP,
        PART_R_ARM,
    ];
    let actor = plain_quad_actor(&tags);
    let bytes = actor.write().unwrap();
    // Header stays 96 B, version 3, ActorBatch stays 16 B.
    assert_eq!(&bytes[..4], b"ACTR");
    assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()), 3);
    let zeros = batch_zeros(&bytes);
    assert!(zeros.iter().all(|&z| (z & 7) <= 6 && (z & !0x3F) == 0), "bad batch tags: {zeros:?}");
    assert_eq!(
        zeros,
        vec![PART_STUMP, PART_HEAD, PART_L_ARM, PART_R_ARM, PART_R_ARM | TORSO_CAP, PART_L_ARM | PIECE_CAP],
        "expected separate sorted batches for stump, parts, torso cap, and piece cap"
    );
    assert!(Loaded::new(&actor, &bytes).is_ok());
}

#[test]
fn simplify_and_weld_preserve_part_tags_and_stump_boundary() {
    let mut b = Body::default();
    let add_grid = |b: &mut Body, x0: f32, rows: u32, cols: u32, tag: u32, group: Group| {
        let first = b.vertices.len() as u32;
        for r in 0..=rows {
            for c in 0..=cols {
                let x = x0 + c as f32 * 2.0;
                let y = r as f32 * 2.0;
                let p = [x, y, ((x + y) * 0.2).sin()];
                b.vertices.push(Vertex { position: p, drawn: p, normal: [0.0, 0.0, 1.0], uv: [c as f32 / cols as f32, r as f32 / rows as f32], color: [1.0; 3], texture: 0, holds: vec![(0, 1.0, p)], group, keep: false, shift: [[0.0; 3]; 2], other: None });
            }
        }
        let w = cols + 1;
        for r in 0..rows {
            for c in 0..cols {
                let a = first + r * w + c;
                b.triangles.extend([[a, a + 1, a + w], [a + 1, a + w + 1, a + w]]);
                b.tri_tags.extend([tag, tag]);
            }
        }
    };
    // Stump (BP_TORSOSECTION_LEFTARM = part 0) joined at x = 8 to L_ARM (part 3), plus torso cap and piece cap.
    add_grid(&mut b, 0.0, 4, 4, PART_STUMP, Group::Rest);
    add_grid(&mut b, 8.0, 4, 4, PART_L_ARM, Group::Rest);
    add_grid(&mut b, 8.0, 2, 2, PART_L_ARM | TORSO_CAP, Group::Cap);
    add_grid(&mut b, 8.0, 2, 2, PART_L_ARM | PIECE_CAP, Group::Cap);

    let pose = vec![Transform::IDENTITY];
    b.two_bones();
    b.weld();
    assert_eq!(b.triangles.len(), b.tri_tags.len());
    b.simplify(40, &[pose], |v| v.position);
    assert_eq!(b.triangles.len(), b.tri_tags.len());

    let count = |tag: u32| b.tri_tags.iter().filter(|&&t| t == tag).count();
    assert!(count(PART_STUMP) > 0, "stump must remain in part 0");
    assert!(count(PART_L_ARM) > 0, "arm triangles must remain in part 3");
    assert_eq!(count(PART_L_ARM | TORSO_CAP), 8, "torso cap triangles must stay untouched");
    assert_eq!(count(PART_L_ARM | PIECE_CAP), 8, "piece cap triangles must stay untouched");

    // Seam vertices at x = 8 shared by stump and arm must remain present on both sides.
    let seam_of = |tag: u32| -> std::collections::BTreeSet<[u32; 3]> {
        b.triangles
            .iter()
            .zip(&b.tri_tags)
            .filter(|(_, &t)| t == tag)
            .flat_map(|(tri, _)| tri.iter().copied())
            .map(|i| b.vertices[i as usize].position)
            .filter(|p| (p[0] - 8.0).abs() < 1e-3)
            .map(|p| p.map(|v| (v + 0.0).to_bits()))
            .collect()
    };
    let s0 = seam_of(PART_STUMP);
    let s3 = seam_of(PART_L_ARM);
    assert!(!s0.is_empty() && s0 == s3, "seam mismatch between stump {s0:?} and arm {s3:?}");
}

#[test]
fn locked_head_budget_is_not_double_counted_across_parts() {
    let mut b = Body::default();
    let add_grid = |b: &mut Body, x0: f32, rows: u32, cols: u32, tag: u32, group: Group, keep: bool| {
        let first = b.vertices.len() as u32;
        for r in 0..=rows {
            for c in 0..=cols {
                let x = x0 + c as f32 * 2.0;
                let y = r as f32 * 2.0;
                let p = [x, y, ((x + y) * 0.25).sin()];
                b.vertices.push(Vertex { position: p, drawn: p, normal: [0.0, 0.0, 1.0], uv: [c as f32 / cols as f32, r as f32 / rows as f32], color: [1.0; 3], texture: 0, holds: vec![(0, 1.0, p)], group, keep, shift: [[0.0; 3]; 2], other: None });
            }
        }
        let w = cols + 1;
        for r in 0..rows {
            for c in 0..cols {
                let a = first + r * w + c;
                b.triangles.extend([[a, a + 1, a + w], [a + 1, a + w + 1, a + w]]);
                b.tri_tags.extend([tag, tag]);
            }
        }
    };
    // 50 locked head triangles + 200 unlocked torso/limb triangles, budget = 100.
    add_grid(&mut b, 0.0, 5, 5, PART_HEAD, Group::Face, true);
    add_grid(&mut b, 20.0, 10, 5, PART_STUMP, Group::Rest, false);
    add_grid(&mut b, 30.0, 10, 5, PART_L_ARM, Group::Rest, false);
    b.simplify(100, &[vec![Transform::IDENTITY]], |v| v.position);
    assert_eq!(b.tri_tags.iter().filter(|&&t| t == PART_HEAD).count(), 50);
    assert!(b.triangles.len() <= 105, "expected <= 105 total triangles without double-counting locked head, got {}", b.triangles.len());
}

#[test]
fn simplify_does_not_prune_sever_limbs_before_permissive() {
    let mut b = Body::default();
    // Emit 6 unshared corners per cell with scrambled UVs (as in prune_never_drops_locked_components)
    // so Pass 1 (SimplifyOptions::None) stalls completely and must enter Pass 2 (Permissive vs Prune).
    let mut uv_n = 0u32;
    let mut add_scrambled = |x0: f32, y0: f32, rows: u32, cols: u32, step: f32, amp: f32, tag: u32, group: Group, keep: bool| {
        for r in 0..rows {
            for c in 0..cols {
                for (dx, dy) in [(0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 0.0), (1.0, 1.0), (0.0, 1.0)] {
                    let px = x0 + (c as f32 + dx) * step;
                    let py = y0 + (r as f32 + dy) * step;
                    let z = (px * 0.35 + py * 0.45).sin() * amp;
                    let uv = [(uv_n as f32 * 0.37).fract(), (uv_n as f32 * 0.71).fract()];
                    uv_n += 1;
                    b.vertices.push(Vertex { position: [px, py, z], drawn: [px, py, z], normal: [0.0, 0.0, 1.0], uv, color: [1.0; 3], texture: 0, holds: vec![(0, 1.0, [px, py, z])], group, keep, shift: [[0.0; 3]; 2], other: None });
                }
                let f = (b.vertices.len() - 6) as u32;
                b.triangles.extend([[f, f + 1, f + 2], [f + 3, f + 4, f + 5]]);
                b.tri_tags.extend([tag, tag]);
            }
        }
    };
    // 200 locked head + 200 torso/stump + 4x50 disconnected limbs = 600 tris, budget = 440.
    add_scrambled(0.0, 0.0, 10, 10, 2.0, 0.8, PART_HEAD, Group::Face, true);
    add_scrambled(40.0, 0.0, 10, 10, 3.0, 0.8, PART_STUMP, Group::Rest, false);
    add_scrambled(90.0, 0.0, 5, 5, 3.0, 0.8, PART_L_ARM, Group::Rest, false);
    add_scrambled(120.0, 0.0, 5, 5, 3.0, 0.8, PART_R_ARM, Group::Rest, false);
    add_scrambled(150.0, 0.0, 5, 5, 3.0, 0.8, 5, Group::Rest, false);
    add_scrambled(180.0, 0.0, 5, 5, 3.0, 0.8, 6, Group::Rest, false);
    b.simplify(440, &[vec![Transform::IDENTITY]], |v| v.position);
    let count = |tag: u32| b.tri_tags.iter().filter(|&&t| t == tag).count();
    let counts = [0u32, 2, 3, 4, 5, 6].map(|t| (t, count(t)));
    assert_eq!(count(PART_HEAD), 200, "locked head changed: {counts:?}");
    assert!(count(PART_STUMP) >= 80, "torso/stump pruned too far: {counts:?}");
    for limb in [PART_L_ARM, PART_R_ARM, 5u32, 6u32] {
        assert!(count(limb) >= 18, "limb tag {limb} pruned away: {counts:?}");
    }
    assert!(b.triangles.len() <= 445, "exceeded budget: {} ({counts:?})", b.triangles.len());
}

/// FNVPS2_GAME=<folder> FNVPS2_CASTS=<dir> cargo test --release -p actor --test sever opening_casts -- --ignored --nocapture
#[test]
#[ignore = "needs the game and baseline CAST files"]
fn opening_casts_have_parts_caps_and_fit_three_percent() {
    use gamedata::Game;
    use std::collections::BTreeMap;
    use std::path::Path;

    let game = Game::open(Path::new(&std::env::var("FNVPS2_GAME").expect("FNVPS2_GAME"))).unwrap();
    let casts_dir = std::env::var("FNVPS2_CASTS").expect("FNVPS2_CASTS");
    let out_dir = Path::new("../../../build/sever_cast_test");
    std::fs::create_dir_all(out_dir).unwrap();
    let people = game.people().unwrap();
    let tales = game.tales().unwrap();
    let made = tales.make(&gamedata::story::Scope::opening()).unwrap();

    let mut body_by_id: BTreeMap<u32, _> = BTreeMap::new();
    for look in &made.bodies {
        body_by_id.entry(look.base).or_insert(*look);
    }

    let u32_at = |d: &[u8], at: usize| u32::from_le_bytes(d[at..at + 4].try_into().unwrap());
    let mut cache: BTreeMap<(u32, u32, u32, u32), Vec<u8>> = BTreeMap::new();
    let mut total_old = 0usize;
    let mut total_new = 0usize;
    let mut with_caps = 0usize;
    let mut checked = 0usize;

    for n in 0..12usize {
        let path = Path::new(&casts_dir).join(format!("CAST{n:02}.DAT"));
        let data = std::fs::read(&path).unwrap();
        let old_len = data.len();
        let bodies = u32_at(&data, 12) as usize;
        let table = u32_at(&data, 16) as usize;
        let mut new_actors_total = 0usize;
        let mut old_actors_total = 0usize;
        let mut cast_entries: Vec<(u16, Vec<u8>)> = Vec::with_capacity(bodies);

        for i in 0..bodies {
            let body_no = u32_at(&data, table + i * 16) as u16;
            let off = u32_at(&data, table + i * 16 + 4) as usize;
            let sz = u32_at(&data, table + i * 16 + 8) as usize;
            let old = &data[off..off + sz];
            let form_id = u32_at(old, 80);
            let old_tris = (u32_at(old, 16) / 3).clamp(600, 1800);
            // Outdoors the order was a round number, and caps and closed skins have some more.
            let old_tris = if old_tris < 1100 { old_tris / 100 * 100 } else { old_tris };
            let tex_off = u32_at(old, 40) as usize;
            let wh = u32_at(old, tex_off);
            let (sw, sh) = (wh & 0xFFFF, wh >> 16);
            old_actors_total += sz;

            let key = (form_id, sw, sh, old_tris);
            let bytes = if let Some(b) = cache.get(&key) {
                b.clone()
            } else {
                let look = body_by_id.get(&form_id);
                let person = match look {
                    Some(l) => tales.person(l).or_else(|_| people.who(&format!("{form_id:08X}"))),
                    None => people.who(&format!("{form_id:08X}")),
                };
                let person = person.unwrap_or_else(|e| panic!("form {form_id:08X} in CAST{n:02}: {e}"));
                let opts = actor::Options { triangles: old_tris as usize, sheet: [sw, sh], ..Default::default() };
                let (a, _) = actor::make_person(&game, &person, &opts).unwrap();
                let b = a.write().unwrap();
                assert!(Loaded::new(&a, &b).is_ok(), "CAST{n:02} body {form_id:08X} failed core_actor_check");
                let zeros = batch_zeros(&b);
                assert!(zeros.iter().all(|&z| (z & 7) <= 6 && (z & !0x3F) == 0), "bad batch tags for {form_id:08X}: {zeros:?}");
                let has_tc = zeros.iter().any(|&z| z & TORSO_CAP != 0);
                let has_pc = zeros.iter().any(|&z| z & PIECE_CAP != 0);
                let parts: u32 = zeros.iter().fold(0, |acc, &z| if (z & 7) > 0 { acc | (1 << (z & 7)) } else { acc });
                if matches!(form_id, 0x0010_4C6F | 0x0010_4C71 | 0x0010_4C76 | 0x0010_4DF1) {
                    let b_count = u32_at(&b, 12) as usize;
                    let b_off = u32_at(&b, 44) as usize;
                    let mut tag_tris = [0usize; 7];
                    for bi in 0..b_count {
                        let c = u32_at(&b, b_off + bi * 16 + 8) as usize;
                        let z = u32_at(&b, b_off + bi * 16 + 12);
                        if z & (TORSO_CAP | PIECE_CAP) == 0 {
                            tag_tris[(z & 7) as usize] += c / 3;
                        }
                    }
                    println!("    tag_tris {form_id:08X}: {tag_tris:?}");
                    assert!(tag_tris[0] >= 90, "CAST{n:02} body {form_id:08X} lost torso tris: {tag_tris:?}");
                    for limb in [5usize, 6] {
                        assert!(tag_tris[limb] >= 30, "CAST{n:02} body {form_id:08X} lost leg {limb} tris: {tag_tris:?}");
                    }
                    assert!(tag_tris[3] + tag_tris[4] >= 24, "CAST{n:02} body {form_id:08X} lost arm tris: {tag_tris:?}");
                }
                if has_tc || has_pc {
                    with_caps += 1;
                }
                checked += 1;
                let pts = u32_at(&b, 20);
                let tris = u32_at(&b, 16) / 3;
                println!("  actor {form_id:08X} {sw}x{sh}: {sz} -> {} B ({:+.1}%), pts={pts}, tris={tris}, parts={parts:#x}, tc={has_tc}, pc={has_pc}, batches={}", b.len(), (b.len() as f64 - sz as f64) * 100.0 / sz as f64, zeros.len());
                cache.insert(key, b.clone());
                b
            };
            new_actors_total += bytes.len();
            cast_entries.push((body_no, bytes));
        }
        let models_off = u32_at(&data, 20) as usize;
        let models_sz = u32_at(&data, 24) as usize;
        let ways_off = u32_at(&data, 28) as usize;
        let models = (models_sz > 0).then(|| &data[models_off..models_off + models_sz]);
        let mut rebuilt = story::cast(&cast_entries.iter().map(|(id, b)| (*id, b.as_slice())).collect::<Vec<_>>(), models);
        if ways_off > 0 {
            rebuilt = story::with_ways(rebuilt, &data[ways_off..]);
        }
        std::fs::write(out_dir.join(format!("CAST{n:02}.DAT")), &rebuilt).unwrap();
        let new_len = rebuilt.len();
        let pct = (new_len as f64 - old_len as f64) * 100.0 / old_len as f64;
        println!("CAST{n:02}.DAT: {old_len} -> {new_len} B ({pct:+.2}%), actors {old_actors_total} -> {new_actors_total} B");
        total_old += old_len;
        total_new += new_len;
    }
    let total_pct = (total_new as f64 - total_old as f64) * 100.0 / total_old as f64;
    println!("TOTAL CAST00..CAST11: {total_old} -> {total_new} B ({total_pct:+.2}%), unique actors={checked}, with_caps={with_caps}");
    assert!(total_pct <= 3.0, "CAST total grew {total_pct:+.2}% (bar <= +3.0%)");
}
