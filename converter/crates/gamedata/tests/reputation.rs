//! 13.10 and 13.11: what people think of the player, and where the player is, against NVForever's.

use fnv_game::data::{GameData, RegionDef};
use fnv_game::functions::Ctx;
use fnv_game::{Game, GameConfig};
use fnv_script::vm::{ArgValue, Value};
use fnv_sim::{FormId, FormStore, RefTable, SimConfig, World};
use rand_chacha::rand_core::{RngCore, SeedableRng};
use std::path::Path;
use story::small::{id, small};
use story::*;
use storycheck::Play;

const WHO: u32 = 5000;

/// Random deeds, some with an axis or a size that there is not, on scales from 1 to 100; after each all that a script can ask.
#[test]
fn ten_thousand_deeds_count_as_nvforevers() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../third_party/NVForever/schemas");
    let none: &[fnv_esm::Plugin] = &[];
    let lo = fnv_esm::LoadOrder::new(none).unwrap();
    let schema = fnv_esm::schema::Schema::load_dir(root.join("fnv")).unwrap();
    let table = root.join("script/functions.json");
    let catalog = serde_json::from_str(&std::fs::read_to_string(&table).unwrap()).unwrap();
    let (forms, refs) = (FormStore::build(&lo, &schema), RefTable::build(&lo, &schema));
    let mut data = GameData::build(&lo, &schema, fnv_script::table::FunctionTable::load(&table).unwrap(), &catalog, &refs);
    let opcode = |data: &GameData, name: &str| (0x1000..0x2800).find(|o| data.table.get(*o).is_some_and(|f| f.name == name)).unwrap();
    let does = ["AddReputation", "RemoveReputation", "SetReputation"];
    let asks = ["GetReputation", "GetReputationThreshold"];

    let mut dice = rand_chacha::ChaCha8Rng::seed_from_u64(31);
    let mut below = |n: u32| (dice.next_u32() % n) as i32;
    let mut levels = std::collections::BTreeSet::new();
    for scale in [1u16, 10, 15, 30, 70, 100].repeat(4) {
        data.reputations.insert(FormId(WHO), f32::from(scale));
        let mut theirs = Game::new(&data, World::new(&forms, &refs, SimConfig::default()), GameConfig::default());
        let mut g = small();
        let who = g.s.define(WHO, Kind::Reputation, scale as usize);
        let answer = g.s.globals.len();
        g.s.globals.push(0.0);
        let ask: Vec<(usize, i32, Code)> = (0..2).flat_map(|f| (-1..5).map(move |a| (f, a))).map(|(f, a)| {
            let p = Piece::new().int(i32::from(who)).int(a).call(asks[f], 2, false).with(Op::SetGlobal, answer as i32);
            (f, a, g.s.place(&p))
        }).collect();
        // The last one shows whether the script went on.
        let deeds: Vec<(usize, i32, i32, Code)> = (0..500).map(|_| {
            let (f, axis) = ([0, 0, 1, 2][below(4) as usize], if below(12) == 0 { below(5) - 1 } else { below(2) });
            let size = if f == 2 { below(2 * u32::from(scale) + 6) - 3 } else { below(8) - 1 };
            let p = Piece::new().int(i32::from(who)).int(axis).int(size).call(does[f], 3, false).op(Op::Pop).int(1).with(Op::SetGlobal, answer as i32);
            (f, axis, size, g.s.place(&p))
        }).collect();
        let mut ours = Play::new(&g.s.bytes()).unwrap();
        let mut call = |name: &str, args: &[i32]| {
            let args: Vec<ArgValue> = std::iter::once(ArgValue::Value(Value::Ref(WHO))).chain(args.iter().map(|a| ArgValue::Int32(*a))).collect();
            let ctx = Ctx { unit: "a test".into(), opcode: opcode(&data, name), on: None, self_ref: None, action_ref: None, quest: None, inst: None, in_condition: false };
            match theirs.call_function(&ctx, &args) { Value::Num(x) => x as f32, Value::Ref(_) => panic!() }
        };
        for (f, axis, size, code) in deeds {
            call(does[f], &[axis, size]);
            ours.set_global(answer as u32, 0.0);
            ours.run(code.into(), 0);
            assert_eq!(ours.global(answer as u32), f32::from(u8::from((0..2).contains(&axis))), "{} {axis} {size}: goes on", does[f]);
            for (f, axis, code) in &ask {
                ours.run((*code).into(), 0);
                let (t, o) = (call(asks[*f], &[*axis]), ours.global(answer as u32));
                assert_eq!(t, o, "{} {axis} on a scale of {scale}", asks[*f]);
                levels.insert((*f == 1, *axis, o as i32 * *f as i32));
            }
        }
    }
    // Every answer of the table came: 0 and 1, 2 to 5 of the mixed, 1 to 6 of the good and the bad.
    assert!(levels.len() > 20, "{levels:?}");
}

/// Regions of any corners, and points in and about them, one in four exactly on a corner's height.
#[test]
fn ten_thousand_places_are_in_a_region_as_nvforevers() {
    let mut dice = rand_chacha::ChaCha8Rng::seed_from_u64(32);
    let mut below = |n: u32| dice.next_u32() % n;
    let (mut within, mut without) = (0, 0);
    for round in 0..100 {
        let mut g = small();
        let mut far = |n: u32| (below(n * 64) as f32 - n as f32 * 32.0) / 64.0;
        let areas: Vec<Vec<[f32; 2]>> = (0..1 + round % 3).map(|a| (0..3 + (round + a) % 6).map(|_| [far(150_000), far(150_000)]).collect()).collect();
        let def = RegionDef { world: None, areas: areas.clone(), weathers: None, map: None, border: false };
        let world = g.s.define(5001, Kind::World, 0);
        let yard = g.f(id::YARD);
        g.s.places[g.s.forms[yard as usize].index as usize].world = world;
        let r = g.s.region(5002, world, &areas);
        let other = g.s.define(5003, Kind::World, 0);
        let elsewhere = g.s.region(5004, other, &areas);
        let [inside, not] = [r, elsewhere].map(|r| g.s.place(&Piece::new().int(i32::from(r)).call("PlayerInRegion", 1, false)));
        let me = g.f(id::ME);
        let mut ours = Play::new(&g.s.bytes()).unwrap();
        for k in 0..100 {
            let corner = areas[0][k % areas[0].len()];
            let at = [far(200_000), if k % 4 == 0 { corner[1] } else { far(200_000) }];
            ours.enter(yard);
            ours.is_at(me, at[0], at[1], 0.0);
            let theirs = def.contains(at[0], at[1]);
            assert_eq!(ours.condition(inside.into(), me, 0), theirs, "{at:?} in {areas:?}");
            assert!(!ours.condition(not.into(), me, 0), "of another world");
            ours.enter(g.f(id::HALL));
            assert!(!ours.condition(inside.into(), me, 0), "indoors");
            if theirs { within += 1 } else { without += 1 }
        }
    }
    assert!(within > 1000 && without > 1000, "{within} {without}");
}
