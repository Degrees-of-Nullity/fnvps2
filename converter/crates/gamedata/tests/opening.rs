//! What the player's own game must bring along for the opening; only on request:
//! FNVPS2_GAME=<folder> cargo test --release -p gamedata --test opening -- --ignored

use gamedata::story::Scope;
use story::*;

fn made() -> Story {
    let game = std::env::var("FNVPS2_GAME").expect("set FNVPS2_GAME");
    gamedata::Game::open_base(std::path::Path::new(&game)).unwrap().tales().unwrap().make(&Scope::opening()).unwrap().story
}

#[test]
#[ignore = "needs the game"]
fn the_story_brings_what_it_needs() {
    let s = made();
    let placed = |id: u32| s.placed[s.forms[s.known_form(id).unwrap() as usize].index as usize];
    let quest = |id: u32| s.known_form(id).map(|f| s.quests[s.forms[f as usize].index as usize]);
    // 13.8: a way of eleven points, and what is done at the last.
    let (mut at, mut points) = (placed(0x0016ADC6), 1);
    while at.link != 0 {
        at = s.placed[s.forms[at.link as usize].index as usize];
        points += 1;
    }
    assert_eq!((points, s.forms[at.form as usize].id), (11, 0x00154154));
    let script = s.scripts[s.instances[at.instance as usize].script as usize];
    assert_eq!(s.blocks[script.first_block as usize].event, Event::OnPackageDone as u16);
    // 28.5: two beds of the doctor's.
    let id = |f: Form| s.forms[f as usize].id;
    let mut beds: Vec<(u32, u32)> = s.placed.iter().filter(|p| p.kind == 8 && p.key != 0).map(|p| (id(p.form), id(p.key))).collect();
    beds.sort_unstable();
    println!("{beds:x?} of {}", s.placed.iter().filter(|p| (p.kind, p.count) == (8, 2)).count());
    assert!(beds.starts_with(&[(0x00103E3A, 0x00104C0C), (0x00103E5B, 0x00104C0C)]), "{beds:x?}");
    // 21.6: a trait whose quest switches on what belongs to it.
    assert!(quest(0x000ED567).is_some_and(|q| q.flags & 1 != 0 && q.instance != NO_INSTANCE), "the trait has no quest");
    // 13.10 and 13.11: how much fame there is to have in the town, and the region that is the town.
    let form = |id: u32| s.forms[s.known_form(id).unwrap() as usize];
    assert_eq!((form(0x00104C22).kind, form(0x00104C22).index), (Kind::Reputation as u8, 15));
    let town = form(0x0015FF5E);
    assert_eq!((town.kind, &s.links[town.index as usize + 1..][..2]), (Kind::Region as u8, &[1, 6][..]));
    // 13.9: traps can be seen, and reach as far as they are seen; how hard they are is said by a quest.
    for id in [0x0015834C, 0x0015834D, 0x00165495] {
        let p = placed(id);
        assert!(p.kind == 3 && p.size > 5.0 && p.half.iter().all(|h| *h > 3.0), "{p:?}");
    }
    let hard = quest(0x0002012B).unwrap();
    assert!(s.stages[hard.first_stage as usize].result != 0, "every trap is easy");
    // 21.20: what a task needs is marked; nobody shoots with it, and one recipe of the game itself takes twenty of one.
    let mut needed: Vec<u32> = s.items.iter().filter(|i| i.sold_as & NEEDED != 0).map(|i| s.forms[i.form as usize].id).collect();
    needed.sort_unstable();
    assert_eq!(needed, [0x00103B1C, 0x00115F04, 0x0011A208, 0x00123054, 0x0015DB3A, 0x0015EF9C, 0x0015F8C3]);
    let is = |f: u16| s.items.iter().any(|i| i.form == f && i.sold_as & NEEDED != 0);
    let takes: Vec<u32> = s.recipes.iter().filter(|r| (0..r.takes).any(|k| is(s.links[r.first as usize + 2 * k as usize]))).map(|r| s.forms[r.form as usize].id).collect();
    assert_eq!((takes, s.items.iter().any(|i| is(i.ammo))), (vec![0x00146C7B], false));
}
