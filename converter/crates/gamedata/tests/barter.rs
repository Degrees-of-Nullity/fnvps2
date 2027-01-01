//! 16.6: our prices (`runtime/story/trade.cpp`) against NVForever's.

use rand_chacha::rand_core::{RngCore, SeedableRng};
use story::small::{id, small};
use story::*;
use storycheck::Play;

#[allow(dead_code)]
#[path = "../../../../third_party/NVForever/engine/nvf-play/src/menu/barter.rs"]
mod theirs;

/// Prices of single things and what whole trades come to, at any skill and discount, with the game's own four numbers and with others.
#[test]
fn ten_thousand_prices_are_as_nvforevers() {
    let mut dice = rand_chacha::ChaCha8Rng::seed_from_u64(15);
    let mut below = |n: u32| dice.next_u32() % n;
    let (mut tenths, mut none, mut trades) = (0, 0, 0);
    for round in 0..50 {
        let mut p = theirs::Prices::default();
        if round % 2 == 1 {
            (p.buy_base, p.buy_mult) = (1.0 + below(100) as f32 / 50.0, -(below(100) as f32) / 100.0);
            (p.sell_base, p.sell_mult) = (below(100) as f32 / 100.0, below(100) as f32 / 100.0);
        }
        let mut g = small();
        g.s.settings.trade = [p.buy_base, p.buy_mult, p.sell_base, p.sell_mult];
        let values: Vec<i32> = (0..60).map(|i| match i % 4 { 0 => below(4), 1 => below(60), 2 => below(1000), _ => below(30_000) } as i32).collect();
        let items: Vec<Form> = values.iter().enumerate().map(|(i, &value)| {
            let form = g.s.define(2000 + i as u32, Kind::Item, g.s.items.len());
            g.s.items.push(Item { form, value: value as _, sold_as: 1, instance: NO_INSTANCE, ..Default::default() });
            form
        }).collect();
        let me = g.f(id::ME);
        let mut ours = Play::new(&g.s.bytes()).unwrap();
        ours.enter(g.f(id::HALL));
        for _ in 0..200 {
            // Values of a person are whole or not; 0 to 100.
            let (skill, discount) = (if below(4) == 0 { below(1001) as f32 / 10.0 } else { below(101) as f32 }, below(5) as i32 * 10 - 10);
            ours.set_value(me, 32, skill);
            ours.discount(discount);
            let mut some = || (0..1 + below(6)).map(|_| (below(60) as usize, 1 + below(20) as i32)).collect::<Vec<_>>();
            let (buys, sells) = (some(), some());
            let (skill, mut lists) = (ours.value(me, 32), vec![]);
            for (list, player_buys) in [(&sells, false), (&buys, true)] {
                let rate = if player_buys { p.buying(skill, discount) } else { p.selling(skill, discount) };
                let theirs: Vec<(f32, i32)> = list.iter().map(|&(i, n)| (p.value_at(values[i], None) * rate, n)).collect();
                for (&(i, _), t) in list.iter().zip(&theirs) {
                    let (t, o) = (theirs::round_price(t.0), ours.price(items[i], player_buys.into()));
                    assert_eq!(t, o, "value {}, skill {skill}, discount {discount}, buys: {player_buys}, {p:?}", values[i]);
                    tenths += u32::from(t > 0.0 && t < 1.0);
                    none += u32::from(t == 0.0);
                }
                lists.push(theirs);
            }
            let all = |of: &[(usize, i32)]| of.iter().map(|&(i, n)| (items[i], n as u16)).collect::<Vec<_>>();
            let (_, ours) = ours.trade(&all(&buys), &all(&sells));
            assert_eq!(theirs::balance(lists[0].iter().copied(), lists[1].iter().copied()), i64::from(ours));
            trades += 1;
        }
    }
    println!("{trades} trades, {tenths} prices in tenths, {none} worth nothing");
    assert!(trades == 10_000 && tenths > 500 && none > 500);
}
