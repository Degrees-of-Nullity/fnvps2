//! What must hold for the fight (docs/invariants.md, 11), under whatever input.

use playcheck::fight::{blast_hurt, fall_hurts, Odds, cone_of, hurt_by, scatter, Attacker, Hit, Stance, Target};
use story::{Ammo, Settings, Weapon};

struct Random(u64);
impl Random {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    fn below(&mut self, n: u64) -> u64 {
        (self.next() >> 20) % n
    }
    fn part(&mut self) -> f32 {
        self.below(1 << 20) as f32 / (1 << 20) as f32
    }
    /// Usual numbers, and now and then one that no game has.
    fn any(&mut self, most: f32) -> f32 {
        match self.below(12) {
            0 => 0.0,
            1 => -most * self.part(),
            2 => most * 1000.0,
            _ => most * self.part(),
        }
    }
    fn yes(&mut self) -> i32 {
        self.below(2) as i32
    }
}

/// 21.22: three falls that NVForever measured in the game, and none that is not too deep.
#[test]
fn a_fall_costs_what_it_does_in_the_game() {
    let set = Settings::default().numbers();
    for (deep, health) in [(695.6, 46.7), (1495.4, 1858.6), (2995.3, 9419.6)] {
        let got = fall_hurts(&set, deep);
        assert!((got / health - 1.0f32).abs() < 0.01, "{got} instead of {health}");
    }
    for deep in [0.0, 61.6, 599.0, 600.0] {
        assert_eq!(fall_hurts(&set, deep).to_bits(), 0);
    }
}

#[test]
fn no_hit_gives_health_back() {
    let set = Settings::default().numbers();
    let mut r = Random(0x1234_5678_9abc);
    for _ in 0..200_000 {
        let w = Weapon {
            kind: r.below(12) as u8, flags: r.below(16) as u8, pellets: 1 + r.below(9) as u8, resist: r.below(77) as u16, critical: r.below(200) as u16,
            chance: r.any(3.0), ..Default::default()
        };
        let mut change = |most: f32| [r.any(3.0), r.any(most)];
        let a = Ammo { damage: change(20.0), threshold: change(20.0), resistance: change(50.0), spread: change(1.0), ..Default::default() };
        let hit = Hit { damage: r.any(300.0).max(0.0), condition: r.any(1.0), pellets: r.below(12) as i32, part: 2.0 * r.part(), head: r.yes(), odds: Odds { damage: [r.any(2.0), r.any(9.0)], critical: [r.any(2.0), r.any(9.0)], threshold: [r.any(2.0), r.any(9.0)], chance: r.any(9.0), cut: r.any(20.0) }, aimed: r.any(20.0), times: r.any(3.0) };
        let from = Attacker { skill: r.any(100.0), strength: r.any(10.0), luck: r.any(10.0), hands: r.any(100.0), arm: r.any(1.0), sneaks: r.yes(), creature: r.yes() };
        let to = Target { threshold: r.any(30.0), resistance: r.any(100.0), resist: r.any(100.0), safe: r.yes(), unaware: r.yes() };
        let hurt = hurt_by(&set, &w, Some(&a).filter(|_| r.yes() == 1), &hit, &from, &to, r.part());
        // Numbers out of all bounds stay numbers; what perks and a special blow multiply by comes on top.
        let most = 1e12 * hit.odds.damage[0].max(1.0) * hit.odds.critical[0].max(1.0) * hit.times.max(1.0);
        assert!(hurt.health >= 0.0 && hurt.health < most, "{hurt:?} from {w:?} {a:?} {hit:?} {from:?} {to:?}");
        assert!(to.safe == 0 || hurt.health == 0.0);
    }
}

#[test]
fn no_shot_leaves_its_cone() {
    let set = Settings::default().numbers();
    let mut r = Random(77);
    for _ in 0..100_000 {
        let w = Weapon { spread: r.any(3.0).max(0.0), strength: r.below(11) as u8, skill: r.below(101) as u8, ..Default::default() };
        let s = Stance { broken: 0.0, aims: r.yes(), moves: r.yes(), runs: r.yes(), sneaks: r.yes(), flies: r.yes(), skill: r.any(100.0), strength: r.any(10.0), odds: [r.any(2.0), r.any(2.0)] };
        let cone = cone_of(&set, &w, None, &s).min(1.5);
        assert!(cone >= 0.0);
        let (yaw, pitch) = (6.3 * r.part(), 3.14 * (r.part() - 0.5));
        let ahead = [yaw.cos() * pitch.cos(), yaw.sin() * pitch.cos(), pitch.sin()];
        let out = scatter(ahead, cone, r.part(), r.part());
        let (along, length) = ((0..3).map(|i| ahead[i] * out[i]).sum::<f32>(), out.iter().map(|x| x * x).sum::<f32>());
        assert!((length - 1.0).abs() < 1e-3 && along >= cone.cos() - 1e-3, "{along} {} {ahead:?} {out:?}", cone.cos());
    }
}

/// 21.39: POINT_THRESHOLD_ATK (58) subtracts positive `Odds::cut` from defender DT in both weapon hits and blasts, floored at zero.
#[test]
fn attacker_dt_perk_subtracts_threshold_to_zero() {
    let set = Settings::default().numbers();
    let w = Weapon { kind: 4, pellets: 1, chance: 0.0, ..Default::default() };
    let from = Attacker { skill: 100.0, strength: 5.0, luck: 5.0, hands: 0.0, arm: 1.0, sneaks: 0, creature: 0 };
    let to = Target { threshold: 12.0, resistance: 0.0, resist: 0.0, safe: 0, unaware: 0 };
    let hit = |cut: f32| Hit { damage: 40.0, condition: 1.0, pellets: 1, part: 1.0, head: 0, odds: Odds { cut, ..Default::default() }, aimed: 0.0, times: 1.0 };
    let base = hurt_by(&set, &w, None, &hit(0.0), &from, &to, 0.5).health;
    let pierced = hurt_by(&set, &w, None, &hit(10.0), &from, &to, 0.5).health;
    let zero_dt = hurt_by(&set, &w, None, &hit(0.0), &from, &Target { threshold: 0.0, ..to }, 0.5).health;
    let over = hurt_by(&set, &w, None, &hit(25.0), &from, &to, 0.5).health;
    let neg = hurt_by(&set, &w, None, &hit(-5.0), &from, &to, 0.5).health;
    assert!((pierced - base - 10.0).abs() < 1e-4, "base={base} pierced={pierced}");
    assert!((over - zero_dt).abs() < 1e-4, "over={over} zero_dt={zero_dt}");
    assert!((neg - base).abs() < 1e-4, "neg={neg} base={base}");
    let b0 = blast_hurt(&set, 40.0, 200.0, 0.0, &hit(0.0), 15.0, 0.0);
    let b10 = blast_hurt(&set, 40.0, 200.0, 0.0, &hit(10.0), 15.0, 0.0);
    let b30 = blast_hurt(&set, 40.0, 200.0, 0.0, &hit(30.0), 15.0, 0.0);
    let bneg = blast_hurt(&set, 40.0, 200.0, 0.0, &hit(-5.0), 15.0, 0.0);
    assert!((b0 - 25.0).abs() < 1e-4 && (b10 - 35.0).abs() < 1e-4 && (b30 - 40.0).abs() < 1e-4 && (bneg - 25.0).abs() < 1e-4, "{b0} {b10} {b30} {bneg}");
}
