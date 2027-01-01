//! Choices that have many conditions, against the same rule written in another way: whom the lock takes, and what comes off a body.

use playcheck::playing::{LockSlotRaw, LockTable};
use playcheck::sever::{self, *};

struct Dice(u32);
impl Dice {
    fn below(&mut self, n: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) % n
    }
}

/// 24.6: L1 takes the one nearest to the middle, of two the nearer one; the stick takes the next one on that side. Never the dead, a friend, who is too far or unseen.
#[test]
fn the_lock_takes_the_first_by_its_rule() {
    const HELD: u32 = 1 | 2 | 8 | 64;
    let mut d = Dice(77);
    let (mut taken, mut nobody, mut ties, mut switched, mut stayed) = (0, 0, 0, 0, 0);
    for _ in 0..20_000 {
        // Few values, so that many are alike.
        let slots: Vec<LockSlotRaw> = (0..d.below(6)).map(|i| LockSlotRaw {
            who: if d.below(8) == 0 { 0 } else { 10 + i as u16 }, alive: d.below(6) != 0, enemy: d.below(6) != 0, in_reach: d.below(6) != 0, seen: d.below(6) != 0, in_cone: d.below(4) != 0,
            angle: d.below(3) as f32 * 0.1, dist2: 100.0 + d.below(3) as f32, side: d.below(7) as f32 - 3.0,
        }).collect();
        let good: Vec<&LockSlotRaw> = slots.iter().filter(|s| s.who != 0 && s.alive && s.enemy && s.in_reach && s.seen).collect();
        let mut l = LockTable::new();
        l.update(0.1, HELD, 0.0, &slots);
        let mut ahead: Vec<_> = good.iter().filter(|s| s.in_cone).collect();
        ahead.sort_by(|a, b| a.angle.total_cmp(&b.angle).then(a.dist2.total_cmp(&b.dist2))); // the first of those that are alike stays the first
        let who = ahead.first().map_or(0, |s| s.who);
        assert_eq!(l.state().0, i32::from(who), "{slots:?}");
        let Some(first) = ahead.first() else { nobody += 1; continue };
        taken += 1;
        ties += usize::from(ahead.len() > 1 && ahead[1].angle == first.angle);
        let right = d.below(2) == 0;
        let mut beside: Vec<_> = good.iter().filter(|s| if right { s.side > first.side } else { s.side < first.side }).collect();
        beside.sort_by(|a, b| (a.side - first.side).abs().total_cmp(&(b.side - first.side).abs()));
        let next = beside.first().map_or(who, |s| s.who);
        assert_eq!(l.update(0.1, HELD, if right { 0.9 } else { -0.9 }, &slots), next != who);
        assert_eq!(l.state().0, i32::from(next), "{} from {first:?} of {slots:?}", if right { "right" } else { "left" });
        if next == who { stayed += 1 } else { switched += 1 }
    }
    println!("{taken} taken, {ties} of them the nearer one of two, {nobody} times nobody; {switched} switched, {stayed} stayed");
    assert!(taken > 5000 && ties > 1000 && nobody > 1000 && switched > 1000 && stayed > 1000);
}

/// 25: all the kinds of hit on all the kinds of part. What cannot come off does not, what cannot burst does not, a weapon that only cuts never bursts and the other way
/// round; and more of a reason never makes it less likely.
#[test]
fn what_comes_off_keeps_to_what_the_part_can() {
    let (mut cuts, mut bursts) = (0, 0);
    for part in 0..6 {
        for hit in [ON_HIT_NORMAL, ON_HIT_DISMEMBER, ON_HIT_EXPLODE, ON_HIT_NEITHER] {
            for blow in 0..16u8 {
                for can in 0..8u8 {
                    for percent in [0u8, 10, 50, 90, 100] {
                        let (burst, cut) = sever::chances(part, hit, blow, can, percent);
                        let what = format!("part {part}, hit {hit}, blow {blow}, can {can}, {percent} %: {burst} and {cut}");
                        let (severable, explodable, bloody) = (can & SEVER_PART_SEVERABLE != 0, can & SEVER_PART_EXPLODABLE != 0, blow & SEVER_BLOW_BLOODY_MESS != 0);
                        assert!(burst >= 0.0 && cut >= 0.0 && burst + cut <= 100.0, "{what}");
                        assert!(severable || cut == 0.0, "{what}");
                        assert!(explodable || burst == 0.0, "{what}");
                        assert!(hit != ON_HIT_DISMEMBER || !severable || burst == 0.0, "{what}");
                        assert!(hit != ON_HIT_EXPLODE || !explodable || cut == 0.0, "{what}");
                        assert!(hit != ON_HIT_EXPLODE || bloody || cut == 0.0, "{what}");
                        assert!(hit != ON_HIT_NEITHER || bloody || burst + cut == 0.0, "{what}");
                        // A part that cannot be cut off bursts by its own number only when it is the trunk of who has nothing else.
                        let alone = part == SEVER_TORSO && blow & SEVER_BLOW_SOLE_PART != 0 && can & SEVER_PART_ABSOLUTE != 0;
                        assert!(severable || bloody || alone || burst == 0.0, "{what}");
                        if bloody && (severable || explodable) { assert!(burst + cut > 0.0, "{what}") }
                        for more in [SEVER_BLOW_BLOODY_MESS, SEVER_BLOW_CRIPPLED, SEVER_BLOW_CORPSE] {
                            let (b, c) = sever::chances(part, hit, blow | more, can, percent);
                            assert!(b + c >= burst + cut, "{what}; with {more}: {b} and {c}");
                        }
                        for (roll, way) in [(0.0, burst), (0.999, 0.0)] {
                            let got = sever::decide(part, hit, blow, can, percent, roll);
                            if roll == 0.0 {
                                let wanted = if way > 0.0 { SeverOutcome::Burst } else if cut > 0.0 { SeverOutcome::Cut } else { SeverOutcome::None };
                                assert_eq!(got, wanted, "{what}");
                            } else if burst + cut < 99.0 { assert_eq!(got, SeverOutcome::None, "{what}") }
                        }
                        cuts += usize::from(cut > 0.0);
                        bursts += usize::from(burst > 0.0);
                    }
                }
            }
        }
    }
    println!("{cuts} that cut, {bursts} that burst");
    assert!(cuts > 1000 && bursts > 1000);
}
