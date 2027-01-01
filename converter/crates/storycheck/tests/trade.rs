//! Buying and selling by the rules alone (`runtime/story/trade.cpp`), on the small story: the potter sells what lies in a chest that nobody sees.

use story::small::*;
use story::*;
use storycheck::Play;

const BARTER: i32 = 32;
const DONE: i32 = 0;
const NOTHING: i32 = 1;
const POOR: i32 = 2;
const FULL: i32 = 3;

struct Dice(u32);
impl Dice {
    fn below(&mut self, n: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 % n
    }
}

/// The small story with a cloak that can be worn and a key that nobody buys, and the code with which she shows what she has.
struct Shop {
    g: Small,
    sells: Code,
    items: Vec<Form>,
    cloak: Form,
    key: Form,
}
fn shop() -> Shop {
    let mut g = small();
    let mut item = |id, kind, sold_as| {
        let form = g.s.define(id, Kind::Item, g.s.items.len());
        g.s.items.push(Item { form, value: 40, sold_as, kind, slots: 4, instance: NO_INSTANCE, ..Default::default() });
        form
    };
    let (cloak, key) = (item(900, 2, 2), item(901, 5, 0));
    let sells = g.s.place(&call(n(), Some(g.f(id::POTTER)), "ShowBarterMenu", &[0]));
    g.bytes = g.s.bytes();
    let items = g.s.items.iter().map(|i| i.form).collect();
    Shop { g, sells, items, cloak, key }
}
fn open(shop: &Shop) -> (Play, [Form; 5]) {
    let g = &shop.g;
    let mut p = Play::new(&g.bytes).unwrap();
    let [me, potter, stock, coal, hall] = [id::ME, id::POTTER, id::STOCK, id::COAL, id::HALL].map(|i| g.f(i));
    p.enter(hall);
    p.run(shop.sells, potter);
    assert_eq!(p.menu(), 1053);
    (p, [me, potter, stock, coal, hall])
}

/// 16.1 to 16.4: whatever is asked for, a trade is done as a whole or not at all. Of no thing and of no coin there is more or less than before, nobody
/// has less than nothing, and it is done when, and only when, everything is there, can be sold, is paid for and has room.
#[test]
fn nothing_is_made_or_lost_by_trading() {
    let shop = shop();
    let (mut p, [me, potter, stock, coal, _]) = open(&shop);
    let items = &shop.items;
    let mut dice = Dice(41);
    let mut results = [0; 4];
    let mut short = 0;
    for round in 0..20_000 {
        for who in [me, stock] {
            for &i in items {
                let to = if dice.below(60) == 0 { 0xffff - dice.below(4) as i32 } else { dice.below(9) as i32 };
                let to = if i == coal { dice.below(120) as i32 } else { to };
                p.give(who, i, to - p.count(who, i));
            }
        }
        p.give(potter, coal, dice.below(20) as i32 - p.count(potter, coal));
        p.set_value(me, BARTER, dice.below(101) as f32);
        p.discount(dice.below(5) as i32 * 10 - 20);
        let some = |dice: &mut Dice, most: u32| {
            let (from, kinds) = (dice.below(items.len() as u32) as usize, dice.below(most) as usize);
            let each = |k: usize| (items[(from + k) % items.len()], dice.below(5) as u16);
            (0..kinds).map(each).collect::<Vec<_>>()
        };
        let (buys, sells) = (some(&mut dice, 4), some(&mut dice, 5));
        let all = |p: &Play| [me, stock, potter].map(|who| items.iter().map(|&i| p.count(who, i)).collect::<Vec<_>>());
        let before = all(&p);
        let purse = p.money_of(potter);
        assert_eq!(purse, p.count(potter, coal) + p.count(stock, coal));
        let sum = |of: &[(Form, u16)], buys| of.iter().map(|&(i, n)| f64::from(p.price(i, buys)) * f64::from(n)).sum::<f64>();
        let worth = (sum(&sells, 0) - sum(&buys, 1)).round() as i32;
        p.orders();
        let (result, balance) = p.trade(&buys, &sells);
        assert!(p.orders().len() < 6, "{round}");
        let after = all(&p);
        let what = format!("round {round}: {buys:?} for {sells:?}, {result}");
        assert_eq!(balance, worth, "{what}");
        for i in 0..items.len() {
            assert_eq!(before.iter().map(|b| b[i]).sum::<i32>(), after.iter().map(|b| b[i]).sum::<i32>(), "{what}: thing {i}");
        }
        assert!(after.iter().flatten().all(|n| (0..=0xffff).contains(n)), "{what}");
        let pays = balance.min(purse);
        let count = |of: &[(Form, u16)], i: Form| of.iter().filter(|b| b.0 == i).map(|b| i32::from(b.1)).sum::<i32>();
        let there = |of: &[(Form, u16)], who: usize| of.iter().filter(|b| b.1 > 0).all(|&(i, n)| before[who][items.iter().position(|&k| k == i).unwrap()] >= n.into());
        let sold = |i: Form| i != coal && i != shop.key;
        let hers = |i: Form| sold(i) && i != shop.cloak && i != shop.g.f(id::REED);
        let fair = buys.iter().all(|b| b.1 == 0 || hers(b.0)) && sells.iter().all(|b| b.1 == 0 || sold(b.0)) && there(&buys, 1) && there(&sells, 0);
        let some = buys.iter().chain(&sells).any(|b| b.1 > 0);
        let room = |who: usize, comes: &[(Form, u16)]| items.iter().enumerate().all(|(k, &i)| count(comes, i) == 0 || before[who][k] + count(comes, i) <= 0xffff);
        let expected = if -balance > before[0][items.iter().position(|&i| i == coal).unwrap()] { POOR } else if !fair || !some { NOTHING } else if !room(0, &buys) || !room(1, &sells) { FULL } else { DONE };
        // With both faults at once either may be named.
        assert!(result == expected || (result != DONE && expected != DONE), "{what}, not {expected}");
        if result == DONE {
            for (k, &i) in items.iter().enumerate().filter(|(_, &i)| i != coal) {
                assert_eq!(after[0][k] - before[0][k], count(&buys, i) - count(&sells, i), "{what}");
                assert_eq!(after[2][k], before[2][k], "{what}: her own things stay hers");
            }
            assert_eq!(p.count(me, coal) - before[0][items.iter().position(|&i| i == coal).unwrap()], pays, "{what}");
            short += i32::from(balance > purse);
        } else {
            assert_eq!(before, after, "{what}");
        }
        results[result as usize] += 1;
    }
    println!("done {}, nothing {}, too poor {}, no room {}; {short} for less than it was worth", results[0], results[1], results[2], results[3]);
    assert!(results[0] > 2000 && results[1] > 2000 && results[2] > 500 && results[3] > 20 && short > 50, "{results:?} {short}");
    assert_eq!(p.faults(), 0);
}

/// A trade is only with the one whose menu is open, and nothing is counted twice.
#[test]
fn only_with_the_seller_who_shows_it() {
    let shop = shop();
    let (mut p, [me, _, stock, coal, _]) = open(&shop);
    let tile = shop.g.f(id::TILE);
    p.give(me, coal, 1000);
    assert_eq!(p.trade(&[(tile, 3), (tile, 3)], &[]).0, NOTHING, "she has five");
    assert_eq!(p.trade(&[(tile, 6)], &[]).0, NOTHING);
    assert_eq!(p.trade(&[(tile, 5)], &[]).0, DONE);
    assert_eq!((p.count(me, tile), p.count(stock, tile)), (5, 0));
    p.close_menu();
    assert_eq!(p.trade(&[], &[(tile, 1)]).0, NOTHING, "the menu is closed");
    assert_eq!(p.count(me, tile), 5);
}

/// What is worn is taken off when the last of it is sold, and stays on when another one is left.
#[test]
fn what_is_worn_is_taken_off_first() {
    let shop = shop();
    let (mut p, [me, _, stock, ..]) = open(&shop);
    p.give(me, shop.cloak, 2);
    p.use_item(shop.cloak);
    let worn = |p: &Play| p.worn(me, shop.cloak);
    assert!(worn(&p));
    assert_eq!(p.trade(&[], &[(shop.cloak, 1)]).0, DONE);
    assert!(worn(&p), "one is left");
    p.orders();
    assert_eq!(p.trade(&[], &[(shop.cloak, 1)]).0, DONE);
    assert!(p.orders().iter().any(|o| (o.who, o.what) == (me.into(), shop.cloak.into())), "it was taken off, which scripts may wait for");
    assert_eq!((worn(&p), p.count(me, shop.cloak), p.count(stock, shop.cloak)), (false, 0, 2));
}

/// Dear for who knows nothing of it, cheaper with every point; and never does it pay to buy a thing and sell it again.
#[test]
fn prices_follow_the_skill() {
    let shop = shop();
    let (mut p, [me, ..]) = open(&shop);
    for &i in &shop.items {
        let mut last = (f32::MAX, 0.0);
        for skill in 0..=100 {
            p.set_value(me, BARTER, skill as f32);
            let (buys, sells) = (p.price(i, 1), p.price(i, 0));
            assert!(buys <= last.0 && sells >= last.1 && sells <= buys, "{skill}: {buys} {sells}");
            last = (buys, sells);
        }
    }
    let glaze = shop.g.f(id::GLAZE);
    p.set_value(me, BARTER, 0.0);
    assert_eq!((p.price(glaze, 1), p.price(glaze, 0)), (19.0, 5.0));
    assert_eq!(p.price(shop.g.f(id::SAND), 0), 0.5, "below one in tenths");
}

/// 16.5: her chest is as in the beginning after the third and the seventh day, and only then; a chest that does not refill stays as it was left.
#[test]
fn the_chest_is_filled_again_twice_a_week() {
    let mut shop = shop();
    shop.g.s.globals[2] = 86_400.0; // a day in a second
    shop.g.bytes = shop.g.s.bytes();
    let (mut p, [me, potter, stock, coal, _]) = open(&shop);
    let [tile, slip, shelf] = [id::TILE, id::SLIP, id::SHELF].map(|i| shop.g.f(i));
    p.close_menu();
    let mut filled = vec![];
    p.give(shelf, slip, -4);
    p.give(potter, coal, 9);
    for tenth in 1..=160 {
        p.give(stock, tile, -p.count(stock, tile));
        p.give(stock, slip, 1);
        for _ in 0..6 {
            p.tick(1.0 / 60.0);
        }
        if p.count(stock, tile) > 0 {
            assert_eq!((p.count(stock, tile), p.count(stock, slip), p.count(stock, coal)), (5, 0, 60));
            filled.push(tenth / 10);
        }
    }
    assert_eq!(filled, [3, 7, 10, 14]);
    assert_eq!((p.count(shelf, slip), p.count(potter, coal), p.count(me, tile)), (0, 9, 0));
}

/// 16.5 again: a chest of goods that does not say so is never filled again.
#[test]
fn a_chest_that_does_not_refill_stays_empty() {
    let mut shop = shop();
    let kind = shop.g.f(id::STOCK_KIND);
    let i = shop.g.s.forms[kind as usize].index as usize;
    shop.g.s.things[i].flags = 0;
    shop.g.s.globals[2] = 86_400.0;
    shop.g.bytes = shop.g.s.bytes();
    let (mut p, [_, _, stock, ..]) = open(&shop);
    let tile = shop.g.f(id::TILE);
    p.close_menu();
    p.give(stock, tile, -p.count(stock, tile));
    for _ in 0..960 {
        p.tick(1.0 / 60.0);
        assert_eq!(p.count(stock, tile), 0);
    }
}

/// The number behind the name of the function takes so many hundredths off what is bought, and puts them on what is sold.
#[test]
fn the_script_says_the_discount() {
    let mut shop = shop();
    let glaze = shop.g.f(id::GLAZE);
    let price = |shop: &Shop| {
        let (p, _) = open(shop);
        (p.price(glaze, 1), p.price(glaze, 0))
    };
    let plain = price(&shop);
    shop.sells = shop.g.s.place(&call(n(), Some(shop.g.f(id::POTTER)), "ShowBarterMenu", &[50]));
    shop.g.bytes = shop.g.s.bytes();
    let cheap = price(&shop);
    assert!((cheap.0 - plain.0 * 0.5).abs() <= 1.0 && (cheap.1 - plain.1 * 1.5).abs() <= 1.0, "{plain:?} {cheap:?}");
}

/// 12.3 for trading: a game saved with the menu open, after a trade, goes on with the same goods, purses and prices.
#[test]
fn a_save_knows_the_trade() {
    let shop = shop();
    let (mut p, [me, potter, stock, coal, _]) = open(&shop);
    let tile = shop.g.f(id::TILE);
    p.give(me, coal, 100);
    p.discount(10);
    assert_eq!(p.trade(&[(tile, 2)], &[]).0, DONE);
    let saved = p.save();
    let mut again = Play::new(&shop.g.bytes).unwrap();
    again.load(&saved).unwrap();
    let all = |p: &Play| (p.count(me, tile), p.count(stock, tile), p.count(me, coal), p.money_of(potter), p.price(tile, 1), p.menu());
    assert_eq!(all(&p), all(&again));
    assert_eq!(again.trade(&[(tile, 3)], &[]), p.trade(&[(tile, 3)], &[]));
    assert_eq!(all(&p), all(&again));
}

/// 26.4 in a trade: of three of a kind the new ones are sold first, and the used one is as worn with the seller, and when it is bought back.
#[test]
fn a_worn_thing_is_sold_last_and_stays_worn() {
    let mut shop = shop();
    shop.g.s.wears.push(Wear { item: shop.g.f(id::TILE), health: 100, covers: COVERS_BODY, costs: [1.0, 0.0], ..Default::default() });
    shop.g.bytes = shop.g.s.bytes();
    let (mut p, [me, potter, stock, coal, _]) = open(&shop);
    let (tile, has) = (shop.g.f(id::TILE), p.count(stock, shop.g.f(id::TILE)) as u16);
    p.give(me, tile, 3 - p.count(me, tile));
    p.give(me, coal, 30_000);
    p.give(potter, coal, 1000);
    p.wear_out(me, tile, 70.0);
    let left = |p: &Play| (p.condition_of(me, tile), p.condition_of(stock, tile));
    assert_eq!(p.trade(&[], &[(tile, 2)]).0, DONE);
    assert!((left(&p).0 - 0.3).abs() < 1e-4 && left(&p).1 == 1.0, "{:?}", left(&p));
    assert_eq!(p.trade(&[], &[(tile, 1)]).0, DONE);
    assert!((left(&p).1 - 0.3).abs() < 1e-4 && left(&p).0 == 1.0, "{:?}", left(&p));
    assert_eq!(p.trade(&[(tile, has + 2)], &[]).0, DONE);
    assert!((left(&p).1 - 0.3).abs() < 1e-4 && left(&p).0 == 1.0, "{:?}", left(&p));
    assert_eq!(p.trade(&[(tile, 1)], &[]).0, DONE);
    assert!((left(&p).0 - 0.3).abs() < 1e-4 && left(&p).1 == 1.0, "{:?}", left(&p));
}

/// Not even a part of a trade is done when the list of all belongings has no room for what would be new in it.
#[test]
fn a_full_list_refuses_the_whole_trade() {
    let mut shop = shop();
    let many: Vec<_> = (0..1100)
        .map(|i| {
            let form = shop.g.s.define(2000 + i, Kind::Item, shop.g.s.items.len());
            shop.g.s.items.push(Item { form, instance: NO_INSTANCE, ..Default::default() });
            form
        })
        .collect();
    shop.g.bytes = shop.g.s.bytes();
    let (mut p, [me, _, stock, coal, _]) = open(&shop);
    let [tile, slip, blue, cat] = [id::TILE, id::SLIP, id::BLUE, id::CAT].map(|i| shop.g.f(i));
    p.give(me, coal, 1000 - p.count(me, coal));
    p.give(stock, slip, 3 - p.count(stock, slip));
    for i in [tile, slip, blue] {
        p.give(me, i, -p.count(me, i));
    }
    let full = many.iter().position(|&i| { p.give(cat, i, 1); p.count(cat, i) == 0 }).expect("it is never full");
    assert!(full > 900, "{full}");
    p.give(cat, many[0], -1);
    let all = |p: &Play| [tile, slip, blue, coal].map(|i| (p.count(me, i), p.count(stock, i)));
    let before = all(&p);
    p.orders(); // or the list of orders is full too, which counts as a fault
    let faults = p.faults();
    assert_eq!(p.trade(&[(tile, 2), (slip, 1)], &[]).0, FULL, "one place, two new things");
    assert_eq!(all(&p), before);
    assert_eq!(p.trade(&[(tile, 2)], &[]).0, DONE);
    assert_eq!((p.count(me, tile), p.faults()), (2, faults));
}

/// Who sells out of the own pockets keeps on what is worn.
#[test]
fn who_has_no_chest_keeps_what_they_wear() {
    let mut shop = shop();
    let [potter, kind, cat, slip] = [id::POTTER, id::POTTER_KIND, id::CAT, id::SLIP].map(|i| shop.g.f(i));
    let s = &mut shop.g.s;
    let (at, person) = (s.forms[potter as usize].index as usize, s.forms[kind as usize].index as usize);
    s.placed[at].other = 0;
    s.persons[person].deals_in |= 2; // cloaks
    let puts_on = s.place(&call(n(), Some(potter), "EquipItem", &[i32::from(shop.cloak)]));
    shop.g.bytes = s.bytes();
    let (mut p, [me, _, _, coal, _]) = open(&shop);
    p.give(me, coal, 1000);
    p.give(potter, shop.cloak, 1);
    p.give(potter, slip, 1);
    p.run(puts_on, cat);
    assert!(p.worn(potter, shop.cloak));
    assert_eq!(p.trade(&[(shop.cloak, 1)], &[]).0, NOTHING);
    assert_eq!(p.trade(&[(slip, 1)], &[]).0, DONE);
    assert_eq!((p.count(potter, shop.cloak), p.count(me, slip)), (1, 1));
}

/// 21.40: POINT_LIGHT_ITEM (55) halves weights <= 2.0 in the player's carried load only, leaving heavier items and others unchanged.
#[test]
fn light_items_perk_halves_light_weight_in_carried() {
    let mut g = small();
    let mut add_item = |id: u32, weight: f32| {
        let form = g.s.define(id, Kind::Item, g.s.items.len());
        g.s.items.push(Item { form, weight, value: 10, sold_as: 1, instance: NO_INSTANCE, ..Default::default() });
        form
    };
    let (edge, heavy, light) = (add_item(920, 2.0), add_item(921, 2.01), add_item(922, 0.5));
    let perk = g.s.define(982, Kind::Perk, g.s.perks.len());
    g.s.perks.push(Perk { form: perk, ..Default::default() });
    g.s.odds.push(Odd { perk, point: 55, doing: 1, number: 1.0, ..Default::default() });
    let (me, shelf) = (g.f(id::ME), g.f(id::SHELF));
    let mut p = Play::new(&g.s.bytes()).unwrap();
    p.give(me, edge, 3);
    p.give(me, heavy, 2);
    p.give(me, light, 4);
    p.give(shelf, edge, 2); // also materializes shelf's 4 slip (0.5) + 3 sand (0.5) = 3.5
    let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
    assert!(near(p.carried(me), 12.02) && near(p.carried(shelf), 7.5), "me={} shelf={}", p.carried(me), p.carried(shelf));
    p.set_perk(perk, 1);
    assert!(near(p.carried(me), 8.02), "got {}", p.carried(me));
    assert!(near(p.carried(shelf), 7.5), "non-player unaffected: {}", p.carried(shelf));
    p.set_perk(perk, 0);
    assert!(near(p.carried(me), 12.02));
}
