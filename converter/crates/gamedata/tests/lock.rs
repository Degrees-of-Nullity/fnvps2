//! 20.5: picking a lock (`runtime/story/lock.cpp`) against NVForever's rules.

use fnv_game::lockpick::{Event, Level, Phase, Picking, Settings};
use rand_chacha::rand_core::{RngCore, SeedableRng};
use storycheck::Lock;

#[test]
fn ten_thousand_locks_are_as_nvforevers() {
    for level in 0..=255u8 {
        assert_eq!(Lock::needs(level), Level::of(level).required_skill(), "level {level}");
    }
    let mut dice = rand_chacha::ChaCha8Rng::seed_from_u64(17);
    let mut below = |n: u32| dice.next_u32() % n;
    let (mut opened, mut broken, mut empty, mut ties) = (0, 0, 0, 0);
    for round in 0..10_000 {
        let (level, skill, pins, spot) = (below(101) as u8, below(1010) as f32 / 10.0, 1 + below(3) as i32, below(1001) as f32 / 1000.0);
        let mut ours = Lock::new(level, skill, pins, spot);
        let mut theirs = Picking::new(Level::of(level), skill, pins, spot, Settings::default());
        // Half of the players know where it opens, and turn there; the others try at random.
        let (knows, mut goal, mut held) = (below(2) == 0, below(181) as f32, false);
        for step in 0..600 {
            if step % 30 == 0 {
                held = below(3) > 0;
                goal = if knows { theirs.sweet + below(9) as f32 - 4.0 } else { below(181) as f32 };
            }
            let dt = [0.02, 1.0 / 30.0, 0.04][below(3) as usize];
            let by = (goal - theirs.pin).clamp(-4.0, 4.0);
            theirs.set_pin(theirs.pin + by);
            let told = theirs.step(dt, held);
            let now = ours.step(by, dt, held);
            let near = |a: f32, b: f32| (a - b).abs() < 1e-3;
            let same = [theirs.sweet, theirs.half, theirs.pin, theirs.turn, theirs.health].iter().zip(now.at).all(|(a, b)| near(*a, b));
            let phase = match theirs.phase { Phase::Picking => 0, Phase::PinBroken { .. } => 1, Phase::OutOfPins => 2, _ => 3 };
            // Both round on their own. With the pin within a hair of where it begins to open, or the lock within a hair of its stop at the end of a step, they may part. That lock is left.
            let hair = |x: f32| x.abs() < 1e-4;
            if !(same && phase == now.phase) && near(theirs.turn, now.at[3]) && (hair((theirs.pin - theirs.sweet).abs() - theirs.half) || hair(theirs.turn - theirs.max_turn())) {
                ties += 1;
                break;
            }
            assert!(same && phase == now.phase && theirs.pins == now.pins, "round {round}, step {step}: {theirs:?}, ours {now:?}");
            let news = told.iter().map(|e| match e { Event::Turning => 0, Event::Stopped { .. } => 1, Event::PinBroke { .. } => 2, Event::NewPin => 3, Event::Opened => 4 }).max();
            assert_eq!(news.unwrap_or(0), now.news, "round {round}, step {step}");
            opened += u32::from(now.news == 4);
            broken += u32::from(now.news == 2);
            empty += u32::from(now.news == 2 && now.phase == 2);
        }
    }
    println!("{opened} opened, {broken} pins broken, {empty} times the last one, {ties} ties");
    assert!(ties <= 20, "{ties} of 10,000 locks: that is more than rounding");
    assert!(opened > 1000 && broken > 1000 && empty > 100);
}
