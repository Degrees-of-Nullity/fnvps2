//! The twenty places of what is worn (`runtime/story`), on the small story: docs/invariants.md, laws 16.7 to 16.9.
//!
//! The rule is written down here once, on the twenty bits (`put_on`), and whatever the engine is asked is compared with it.

use story::small::*;
use story::*;
use storycheck::{check, off_with_head, For, Play};

const DONE: i32 = 0;
/// The three places that were added to the body at the end: one bit each, together `PLACE_ADDED`.
const ADDED: [u32; 3] = [1 << 17, 1 << 18, 1 << 19];

struct Dice(u32);
impl Dice {
    fn below(&mut self, n: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 % n
    }
}
fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-4
}

/// Adds a thing to wear that covers `slots` (0: no place at all), protects by `armour` for half a second, and is sold as `sold_as` (0: nobody buys it).
fn add(g: &mut Small, id: u32, slots: u32, armour: u16, sold_as: u16) -> Form {
    let form = g.s.define(id, Kind::Item, g.s.items.len());
    g.s.items.push(Item { form, kind: 2, slots, armour, seconds: 0.5, value: 40, sold_as, instance: NO_INSTANCE, ..Default::default() });
    form
}

/// The small story, and in its file a thing to wear for each single place of the body (`one`: armour ten and the number of its place), a second one
/// (`two`: five less), one without any place (`none`), a coat with a hood (`hood`: head and upper body) and a coat with a hat on it (`both`).
struct Kit {
    g: Small,
    one: Vec<Form>,
    two: Vec<Form>,
    none: Form,
    hood: Form,
    both: Form,
}
fn kit() -> Kit {
    let mut g = small();
    assert_eq!(PLACE_ADDED, ADDED.iter().sum::<u32>(), "the last three places");
    let one: Vec<Form> = (0..20).map(|place| add(&mut g, 1000 + place, 1 << place, 10 + place as u16, 0)).collect();
    let two = (0..20).map(|place| add(&mut g, 1100 + place, 1 << place, 5 + place as u16, 0)).collect();
    let none = add(&mut g, 1200, 0, 200, 0);
    let hood = add(&mut g, 1300, PLACE_HEAD | PLACE_UPPER_BODY, 60, 0);
    let both = add(&mut g, 1301, PLACE_HAT | PLACE_UPPER_BODY, 60, 0);
    // The potter's list: a coat and a hat.
    let at = usize::from(g.s.forms[g.f(id::POTTER_KIND) as usize].index);
    (g.s.persons[at].first_item, g.s.persons[at].items) = g.s.pairs(&[(one[2], 1), (one[10], 1)]);
    g.bytes = g.s.bytes();
    Kit { g, one, two, none, hood, both }
}

// --- the rule ---

/// The rule on the twenty bits. `new` is put on over `worn`: exactly what shares a place with it goes off, whatever was worn before, and nothing else.
fn put_on(worn: &mut [bool], places: &[u32], new: usize) {
    for k in 0..worn.len() {
        if worn[k] && places[k] & places[new] != 0 {
            worn[k] = false;
        }
    }
    worn[new] = true;
}

/// Whether nothing that is worn shares a place with anything else that is worn.
fn apart(worn: &[bool], places: &[u32]) -> bool {
    worn.iter().enumerate().all(|(k, &w)| !w || worn.iter().enumerate().all(|(j, &other)| j == k || !other || places[j] & places[k] == 0))
}

/// The engine says of each thing what the rule says, and what is worn is apart.
fn same(p: &Play, me: Form, all: &[Form], worn: &[bool], places: &[u32], what: &str) {
    assert!(apart(worn, places), "{what}: two things worn at one place");
    for (k, &f) in all.iter().enumerate() {
        assert_eq!(p.worn(me, f), worn[k], "{what}: thing {k}");
    }
}

/// Every order of `0..n`, once each.
fn orders(n: usize) -> Vec<Vec<usize>> {
    let mut all = vec![(0..n).collect::<Vec<usize>>()];
    let (mut c, mut i) = (vec![0; n], 0);
    while i < n {
        if c[i] < i {
            let next = all.last().unwrap().clone();
            all.push(next);
            all.last_mut().unwrap().swap(i, if i % 2 == 0 { 0 } else { c[i] });
            c[i] += 1;
            i = 0;
        } else {
            c[i] = 0;
            i += 1;
        }
    }
    all
}

/// Over all twenty single things worn: `things` are put on one after the other, then what is worn of them is taken off, each after the last. After
/// every step the engine says of everything what the rule says. What is worn of the single things from the call before stays on.
fn over(p: &mut Play, me: Form, one: &[Form], things: &[Form], places: &[u32], what: &str) {
    let all = [one, things].concat();
    let places = (0..20).map(|place| 1 << place).chain(places.iter().copied()).collect::<Vec<_>>();
    let mut worn = vec![false; all.len()];
    for &f in one {
        if p.count(me, f) == 0 {
            assert_eq!(p.give(me, f, 1), 1, "{what}: a thing for each single place");
        }
    }
    for &f in things {
        assert_eq!(p.give(me, f, 1), 1, "{what}");
    }
    // All twenty places are covered first: what the call before left off is put on again, and each takes no other's place.
    for k in 0..one.len() {
        if !p.worn(me, one[k]) {
            p.use_item(one[k]);
            put_on(&mut worn, &places, k);
        }
        worn[k] = true;
    }
    same(p, me, &all, &worn, &places, &format!("{what}, all twenty places covered"));
    for new in 0..things.len() {
        p.use_item(all[one.len() + new]);
        put_on(&mut worn, &places, one.len() + new);
        same(p, me, &all, &worn, &places, &format!("{what}, thing {new} put on"));
    }
    for new in (0..things.len()).rev() {
        if worn[one.len() + new] {
            p.use_item(all[one.len() + new]);
            worn[one.len() + new] = false;
            same(p, me, &all, &worn, &places, &format!("{what}, thing {new} taken off"));
        }
    }
    for &f in things {
        assert_eq!(p.give(me, f, -1), -1, "{what}");
    }
    p.orders();
}

/// 16.7, 16.8: a coat, a hat, glasses, another hat, another coat and a coat with a hat on it are put on in every one of the 720 orders, with gloves,
/// a necklace and a mask worn from the start. After each step exactly what shares a place with the last thing is off and nothing else is changed,
/// and what is worn never shares a place.
#[test]
fn a_hat_and_a_coat_are_worn_together_in_every_order() {
    let k = kit();
    let all = [k.one[3], k.one[8], k.one[14], k.one[2], k.one[10], k.one[11], k.two[10], k.two[2], k.both];
    let places = [PLACE_LEFT_HAND, PLACE_NECKLACE, PLACE_MASK, PLACE_UPPER_BODY, PLACE_HAT, PLACE_GLASSES, PLACE_HAT, PLACE_UPPER_BODY, PLACE_HAT | PLACE_UPPER_BODY];
    let mut p = Play::new(&k.g.bytes).unwrap();
    let me = k.g.f(id::ME);
    let orders = orders(6);
    assert_eq!(orders.len(), 720);
    let mut ends = std::collections::BTreeSet::new();
    for order in &orders {
        let mut worn = [false; 9];
        let what = format!("{order:?}");
        for &f in &all {
            assert_eq!(p.give(me, f, 1), 1);
        }
        for new in 0..3 {
            p.use_item(all[new]);
            put_on(&mut worn, &places, new);
        }
        same(&p, me, &all, &worn, &places, &what);
        for &last in order {
            p.use_item(all[3 + last]);
            put_on(&mut worn, &places, 3 + last);
            same(&p, me, &all, &worn, &places, &format!("{what}, then {last}"));
        }
        ends.insert(worn);
        for &last in order.iter().rev() {
            if worn[3 + last] {
                p.use_item(all[3 + last]);
                worn[3 + last] = false;
                same(&p, me, &all, &worn, &places, &format!("{what}, {last} taken off"));
            }
        }
        for &f in &all {
            assert_eq!(p.give(me, f, -1), -1);
        }
        p.orders();
    }
    assert!(ends.len() >= 8, "{} ways to end; the orders must differ in what they leave on", ends.len());
    assert_eq!(p.faults(), 0);
}

/// 16.7, 16.8: all 20 × 20 pairs of single places, and 20,000 pairs of random sets of places, each over all twenty single things worn before. After
/// every putting on and taking off the engine says of each thing what the rule says on the bits, and what is worn never shares a place.
#[test]
fn all_pairs_of_places_and_random_sets_follow_the_rule() {
    // Every ordered pair of single places: a thing at the one, then a thing at the other.
    let k = kit();
    let me = k.g.f(id::ME);
    let single = |place: u32| 1u32 << place;
    let mut p = Play::new(&k.g.bytes).unwrap();
    for a in 0..20u32 {
        for b in 0..20u32 {
            // The same place twice is one thing put on once.
            let (things, places): (Vec<Form>, Vec<u32>) = if a == b { (vec![k.two[a as usize]], vec![single(a)]) } else { (vec![k.two[a as usize], k.two[b as usize]], vec![single(a), single(b)]) };
            over(&mut p, me, &k.one, &things, &places, &format!("place {a}, then place {b}"));
        }
    }
    // Random sets: a hundred stories of four hundred things, two for each of two hundred pairs.
    let mut dice = Dice(2812);
    let (mut pairs, mut sharing) = (0, 0);
    for story in 0..100 {
        let mut g = small();
        let one = (0..20).map(|place| add(&mut g, 1000 + place, single(place), 10 + place as u16, 0)).collect::<Vec<_>>();
        let (mut things, mut places) = (vec![], vec![]);
        for i in 0..400 {
            let set = if dice.below(16) == 0 { 0 } else { (0..dice.below(20)).fold(0, |set, _| set | single(dice.below(20))) };
            things.push(add(&mut g, 2000 + i, set, 1 + dice.below(100) as u16, 0));
            places.push(set);
        }
        g.bytes = g.s.bytes();
        let me = g.f(id::ME);
        let mut p = Play::new(&g.bytes).unwrap();
        for pair in 0..200 {
            let (things, places) = (&things[2 * pair..2 * pair + 2], &places[2 * pair..2 * pair + 2]);
            over(&mut p, me, &one, things, places, &format!("story {story}, pair {pair}"));
            sharing += usize::from(places[0] & places[1] != 0);
            pairs += 1;
        }
        assert_eq!(p.faults(), 0, "story {story}");
    }
    assert_eq!(pairs, 20_000);
    assert!(sharing > 2000 && pairs - sharing > 2000, "{sharing} pairs share a place, {} do not", pairs - sharing);
}

/// Whether `who` is protected by so much: the threshold by `threshold` and the resistance by half of `things`, over what is worn without them.
fn sees(p: &Play, who: Form, bare: [f32; 2], threshold: f32, things: usize, what: &str, wrong: &mut Vec<String>) {
    let [got, resistance] = p.protection(who);
    if !near(got - bare[0], threshold) || !near(resistance - bare[1], 0.5 * things as f32) {
        wrong.push(format!("{what}: {} and {} against {threshold} and {}", got - bare[0], resistance - bare[1], 0.5 * things as f32));
    }
}

/// What protection is with all these things worn, or what is wrong with it. Called from a thread of its own.
fn counts() -> Result<(), String> {
    let k = kit();
    let mut p = Play::new(&k.g.bytes)?;
    let (me, potter) = (k.g.f(id::ME), k.g.f(id::POTTER));
    // With nothing worn: the player from this story, who wears nothing, and the potter from the story where her list is empty.
    let bare = p.protection(me);
    let her_bare = Play::new(&small().bytes)?.protection(potter);
    let mut wrong = vec![];
    // All twenty places, each with its own thing: each is counted (ten and the number of its place, over twenty places: 39).
    for &f in &k.one {
        p.give(me, f, 1);
        p.use_item(f);
    }
    sees(&p, me, bare, 39.0, 20, "all twenty places", &mut wrong);
    for &f in &k.one {
        p.give(me, f, -1);
    }
    // A hat beside a coat: both are counted. A thing without a place is worn beside them and protects nothing.
    let (coat, hat) = (k.one[2], k.one[10]);
    for &f in &[coat, hat, k.none] {
        p.give(me, f, 1);
        p.use_item(f);
    }
    sees(&p, me, bare, 3.2, 2, "a hat beside a coat, and a thing without a place", &mut wrong);
    if !(p.worn(me, coat) && p.worn(me, hat) && p.worn(me, k.none)) {
        wrong.push("a thing without a place took something off".to_string());
    }
    // Another hat, worse: it takes the first one's place and is counted instead.
    p.give(me, k.two[10], 1);
    p.use_item(k.two[10]);
    sees(&p, me, bare, 2.7, 2, "another hat", &mut wrong);
    // The potter: a hat and a coat in her list, each counted once, before the list is her own and after.
    sees(&p, potter, her_bare, 3.2, 2, "the potter's hat beside her coat", &mut wrong);
    p.give(potter, k.g.f(id::COAL), 1);
    sees(&p, potter, her_bare, 3.2, 2, "the potter's hat beside her coat, once her list is her own", &mut wrong);
    if !(p.worn(potter, coat) && p.worn(potter, hat)) {
        wrong.push("the potter does not wear her hat and her coat".to_string());
    }
    if wrong.is_empty() {
        Ok(())
    } else {
        Err(wrong.join("; "))
    }
}

/// Runs a test's body in a thread of its own and waits a minute for it. With eight bits `protection` went round for ever as soon as anything was
/// worn above the seventh place: that must fail the one test, not end all of them.
fn guarded(body: impl FnOnce() + Send + 'static) {
    let (said, hear) = std::sync::mpsc::channel::<Result<(), String>>();
    std::thread::spawn(move || {
        let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(body));
        let told = caught.map_err(|why| why.downcast_ref::<String>().cloned().or_else(|| why.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default());
        let _ = said.send(told);
    });
    match hear.recv_timeout(std::time::Duration::from_secs(60)) {
        Ok(Ok(())) => {}
        Ok(Err(why)) => panic!("{why}"),
        Err(_) => panic!("the engine went round for ever: a minute was waited for this test"),
    }
}

/// 16.9: protection counts each thing that is worn once: all twenty, a hat beside a coat, for the player and for anybody else.
#[test]
fn protection_counts_each_thing_worn_once() {
    guarded(|| counts().unwrap());
}

/// 16.8, 16.9: who is not the player is dressed from their list by the same rule, before the list is their own and after: one thing at each place,
/// the best first, and each thing that is worn is counted. What is taken from them puts nothing on.
#[test]
fn who_is_not_the_player_wears_one_thing_at_each_place() {
    guarded(|| {
        let mut k = kit();
        // Her list, in this order: a hat (20), a coat (30), glasses (5), a better hat (50), a coat with a hood (60) and a thing without a place.
        let hat = add(&mut k.g, 1400, PLACE_HAT, 20, 0);
        let coat = add(&mut k.g, 1401, PLACE_UPPER_BODY, 30, 0);
        let glasses = add(&mut k.g, 1402, PLACE_GLASSES, 5, 0);
        let better = add(&mut k.g, 1403, PLACE_HAT, 50, 0);
        let all = [hat, coat, glasses, better, k.hood, k.none];
        // Worn: the hood, the better hat, the glasses, and what has no place. The hat and the coat give way to what is better at their place.
        let worn = [false, false, true, true, true, true];
        let potter = k.g.f(id::POTTER);
        let at = usize::from(k.g.s.forms[k.g.f(id::POTTER_KIND) as usize].index);
        (k.g.s.persons[at].first_item, k.g.s.persons[at].items) = k.g.s.pairs(&all.map(|f| (f, 1)));
        k.g.bytes = k.g.s.bytes();
        let mut p = Play::new(&k.g.bytes).unwrap();
        let her_bare = Play::new(&small().bytes).unwrap().protection(potter);
        let on = For { me: potter, other: potter, instance: NO_INSTANCE };
        let asks = |p: &mut Play, f: Form| p.call("GetEquipped", Some(potter), &[f32::from(f)], on).0;
        // The hood covers the head and the body, and is the best; the better hat has a place of its own; so do the glasses.
        for &f in &all {
            assert_eq!(asks(&mut p, f), 1.0, "all that she carries is hers");
        }
        let [got, resistance] = p.protection(potter);
        assert!(near(got - her_bare[0], 11.5) && near(resistance - her_bare[1], 1.5), "before: {} and {}", got - her_bare[0], resistance - her_bare[1]);
        // One piece of coal changes hands: the list is hers now, and says of each thing whether it is worn, as the rule does.
        assert_eq!(p.give(potter, k.g.f(id::COAL), 1), 1);
        for (i, &f) in all.iter().enumerate() {
            assert_eq!(p.worn(potter, f), worn[i], "thing {i} is worn or not");
            assert_eq!(asks(&mut p, f), f32::from(worn[i] as u8), "asked of thing {i}");
        }
        let [got, resistance] = p.protection(potter);
        assert!(near(got - her_bare[0], 11.5) && near(resistance - her_bare[1], 1.5), "after: {} and {}", got - her_bare[0], resistance - her_bare[1]);
        let counted: f32 = all.iter().zip(worn).filter(|&(_, w)| w).map(|(&f, _)| k.g.s.items.iter().find(|i| i.form == f).unwrap()).filter(|i| i.slots != 0).map(|i| f32::from(i.armour) / 10.0).sum();
        assert_eq!(counted, 11.5, "each thing that is worn and has a place is counted once");
        // What the player takes from her puts nothing on.
        let me = k.g.f(id::ME);
        p.call("RemoveAllItems", Some(potter), &[f32::from(me)], on);
        for &f in &all {
            assert_eq!((p.count(me, f), p.worn(me, f)), (1, false), "taken from her");
        }
        assert_eq!(p.faults(), 0);
    });
}

/// 16.7 by script: `EquipItem` and `UnequipItem` do what the page does, and `GetEquipped` says of each thing whether it is worn.
#[test]
fn scripts_that_put_on_or_ask_keep_to_the_rule() {
    let k = kit();
    let mut p = Play::new(&k.g.bytes).unwrap();
    let me = k.g.f(id::ME);
    let on = For { me, other: me, instance: NO_INSTANCE };
    let all = [k.one[2], k.one[10], k.two[10], k.both, k.hood];
    let places = [PLACE_UPPER_BODY, PLACE_HAT, PLACE_HAT, PLACE_HAT | PLACE_UPPER_BODY, PLACE_HEAD | PLACE_UPPER_BODY];
    let mut worn = [false; 5];
    let asks = |p: &mut Play, name: &str, f: Form| p.call(name, Some(me), &[f32::from(f)], on).0;
    for &f in &all {
        assert_eq!(p.call("AddItem", Some(me), &[f32::from(f), 1.0], on).0, 0.0);
    }
    for new in [0, 1, 4, 3, 2, 1] {
        assert_eq!(asks(&mut p, "EquipItem", all[new]), 0.0);
        put_on(&mut worn, &places, new);
        same(&p, me, &all, &worn, &places, &format!("after EquipItem {new}"));
        for (i, &f) in all.iter().enumerate() {
            assert_eq!(asks(&mut p, "GetEquipped", f), f32::from(worn[i] as u8), "asked of thing {i}");
        }
    }
    for off in [4, 0, 2, 2] {
        assert_eq!(asks(&mut p, "UnequipItem", all[off]), 0.0);
        worn[off] = false;
        same(&p, me, &all, &worn, &places, &format!("after UnequipItem {off}"));
    }
    assert_eq!(p.faults(), 0);
}

/// 16.7 by trade: what is sold is taken off first and nothing else is; what is bought is not put on.
#[test]
fn a_worn_hat_is_sold_and_the_coat_stays_on() {
    let mut g = small();
    let (hat, coat, better) = (add(&mut g, 900, PLACE_HAT, 20, 2), add(&mut g, 901, PLACE_UPPER_BODY, 30, 2), add(&mut g, 902, PLACE_HAT, 50, 2));
    let (potter, kind) = (g.f(id::POTTER), g.f(id::POTTER_KIND));
    g.s.persons[usize::from(g.s.forms[kind as usize].index)].deals_in |= 2; // clothes
    let sells = g.s.place(&call(n(), Some(potter), "ShowBarterMenu", &[0]));
    g.bytes = g.s.bytes();
    let mut p = Play::new(&g.bytes).unwrap();
    let [me, stock, coal, hall] = [id::ME, id::STOCK, id::COAL, id::HALL].map(|i| g.f(i));
    p.enter(hall);
    p.run(sells, potter);
    assert_eq!(p.menu(), 1053);
    p.give(me, coal, 1000);
    p.give(stock, coal, 500);
    p.give(stock, better, 1);
    let worn = |p: &Play, who: Form| [hat, coat, better].map(|f| p.worn(who, f));
    for &f in &[hat, coat] {
        assert_eq!(p.give(me, f, 1), 1);
        p.use_item(f);
    }
    assert_eq!(worn(&p, me), [true, true, false]);
    // Bought: nothing is put on.
    assert_eq!(p.trade(&[(better, 1)], &[]).0, DONE);
    assert_eq!((worn(&p, me), p.count(stock, better)), ([true, true, false], 0));
    // The better hat on: the first hat comes off, the coat stays.
    p.use_item(better);
    assert_eq!(worn(&p, me), [false, true, true]);
    // Sold: what is not worn goes as it is; what is worn is taken off first, and all else stays on.
    assert_eq!(p.trade(&[], &[(hat, 1)]).0, DONE);
    assert_eq!((worn(&p, me), p.count(me, hat)), ([false, true, true], 0));
    assert_eq!(p.trade(&[], &[(coat, 1)]).0, DONE);
    assert_eq!((worn(&p, me), p.count(me, coat)), ([false, false, true], 0));
    assert_eq!(p.trade(&[], &[(better, 1)]).0, DONE);
    assert_eq!((worn(&p, me), p.count(me, better)), ([false, false, false], 0));
    assert_eq!(p.faults(), 0);
}

/// 26.2 with the twenty places: a hit on the head wears the hat and one on the body the coat, and both are counted all the time.
#[test]
fn a_hit_wears_the_hat_and_the_coat_keeps_counting() {
    guarded(|| {
        let mut k = kit();
        let (coat, hat) = (k.one[2], k.one[10]);
        k.g.s.wears.push(Wear { item: coat, health: 200, covers: COVERS_BODY, costs: [1.0, 0.0], ..Default::default() });
        k.g.s.wears.push(Wear { item: hat, health: 100, covers: COVERS_HEAD, costs: [1.0, 0.0], ..Default::default() });
        k.g.bytes = k.g.s.bytes();
        let mut p = Play::new(&k.g.bytes).unwrap();
        let me = k.g.f(id::ME);
        let bare = p.protection(me);
        for &f in &[coat, hat] {
            p.give(me, f, 1);
            p.use_item(f);
        }
        let [threshold, _] = p.protection(me);
        assert!(near(threshold - bare[0], 3.2), "the hat and the coat both");
        // 26.2: a hit of 10 through armour that stops 3.2 wears by 0.35 of 3.2: the hundredth of the hat, and of a coat that takes two hundred.
        let stops = threshold - bare[0];
        p.armour_struck(me, 10.0, stops, COVERS_HEAD.into());
        assert!((near(p.condition_of(me, hat), 0.9888) && p.condition_of(me, coat) == 1.0), "a hit on the head wears the hat: {} and {}", p.condition_of(me, hat), p.condition_of(me, coat));
        p.armour_struck(me, 10.0, stops, COVERS_BODY.into());
        assert!((near(p.condition_of(me, coat), 0.9944) && near(p.condition_of(me, hat), 0.9888)), "a hit on the body wears the coat: {} and {}", p.condition_of(me, hat), p.condition_of(me, coat));
        assert!(near(p.protection(me)[0] - bare[0], 3.2), "both still protect as before");
        assert!(p.worn(me, coat) && p.worn(me, hat));
    });
}

/// 26.2 with the twenty places: twenty things that cover the body are worn at once, one at each place, and a hit wears each of them by a twentieth.
#[test]
fn a_hit_wears_all_twenty_things_that_cover() {
    guarded(|| {
        let mut k = kit();
        for &f in &k.one {
            k.g.s.wears.push(Wear { item: f, health: 100, covers: COVERS_BODY, costs: [1.0, 0.0], ..Default::default() });
        }
        k.g.bytes = k.g.s.bytes();
        let mut p = Play::new(&k.g.bytes).unwrap();
        let me = k.g.f(id::ME);
        for &f in &k.one {
            assert_eq!(p.give(me, f, 1), 1);
            p.use_item(f);
        }
        assert!(k.one.iter().all(|&f| p.worn(me, f)), "twenty things at twenty places");
        assert_eq!(p.armour_struck(me, 10.0, 100.0, COVERS_BODY.into()), 0);
        for &f in &k.one {
            assert!(near(p.condition_of(me, f), 1.0 - 0.35 * 10.0 / 20.0 / 100.0), "each loses a twentieth of the hit: {}", p.condition_of(me, f));
        }
    });
}

/// 16.8: with a head come off what is worn on the head, the hair, the headband, the hat, the glasses, the nose ring, the earrings, the mask or the mouth, and nothing
/// of the other eleven places; and nothing that covers the upper body too. The engine's rule on all 20 × 20 pairs of places and 20,000 random sets.
#[test]
fn with_a_head_come_off_the_places_on_it_and_only_those() {
    const ON_IT: [u32; 9] = [PLACE_HEAD, PLACE_HAIR, PLACE_HEADBAND, PLACE_HAT, PLACE_GLASSES, PLACE_NOSE_RING, PLACE_EARRINGS, PLACE_MASK, PLACE_MOUTH];
    let rule = |places: u32| ON_IT.iter().any(|&p| places & p != 0) && places & PLACE_UPPER_BODY == 0;
    let singles: Vec<u32> = (0..20).map(|p| 1u32 << p).filter(|&places| off_with_head(places)).collect();
    assert_eq!(singles, ON_IT, "the nine places that are on a head, and no other");
    for a in 0..20u32 {
        for b in 0..20u32 {
            let places = (1 << a) | (1 << b);
            assert_eq!(off_with_head(places), rule(places), "places {a} and {b}");
        }
    }
    let mut dice = Dice(2812);
    let (mut heads, mut bodies) = (0, 0);
    let on_it = ON_IT.iter().fold(0, |s, &p| s | p);
    for _ in 0..20_000 {
        let places = (0..dice.below(8)).fold(0, |set, _| set | 1 << dice.below(20));
        assert_eq!(off_with_head(places), rule(places), "{places:#x}");
        heads += usize::from(off_with_head(places));
        bodies += usize::from(places & on_it != 0 && places & PLACE_UPPER_BODY != 0);
    }
    assert!(heads > 2000 && bodies > 2000, "{heads} come off with a head, {bodies} cover the upper body too and stay");
}

/// A save keeps for each thing whether it is worn, and never the places: once it is read the same is worn and the rule holds as before.
#[test]
fn a_save_keeps_what_is_worn_and_never_the_places() {
    guarded(|| {
        let k = kit();
        let mut p = Play::new(&k.g.bytes).unwrap();
        let me = k.g.f(id::ME);
        let bare = p.protection(me);
        let (coat, hat, glasses, better) = (k.one[2], k.one[10], k.one[11], k.two[10]);
        for &f in &[coat, hat, glasses] {
            p.give(me, f, 1);
        }
        let all = [coat, hat, glasses, better];
        let places = [PLACE_UPPER_BODY, PLACE_HAT, PLACE_GLASSES, PLACE_HAT];
        let mut worn = [true, true, false, false];
        for &f in &all[..2] {
            p.use_item(f);
        }
        assert!(near(p.protection(me)[0] - bare[0], 3.2));
        let saved = p.save();
        // The game goes on otherwise: all off, glasses on.
        for &f in &all[..2] {
            p.use_item(f);
        }
        p.use_item(glasses);
        assert_eq!(all.map(|f| p.worn(me, f)), [false, false, true, false]);
        // Read again: the hat and the coat are worn as they were, and the rule holds from there.
        assert_eq!(p.load(&saved), Ok(()));
        same(&p, me, &all, &worn, &places, "after the save was read");
        assert!(near(p.protection(me)[0] - bare[0], 3.2));
        p.give(me, better, 1);
        p.use_item(better);
        put_on(&mut worn, &places, 3);
        p.use_item(glasses);
        put_on(&mut worn, &places, 2);
        same(&p, me, &all, &worn, &places, "going on from the save");
        assert!(near(p.protection(me)[0] - bare[0], 1.2 + 1.5 + 2.1), "the coat, the other hat and the glasses");
    });
}

/// The file: the check refuses a place that is not there, and a file of version 17, as of any other version, is refused.
#[test]
fn a_file_with_a_place_that_is_not_there_is_refused() {
    let mut k = kit();
    assert_eq!(check(&k.g.bytes), Ok(()));
    let hat = k.g.s.items.iter().position(|i| i.form == k.one[10]).unwrap();
    for place in 0..20 {
        k.g.s.items[hat].slots = 1 << place;
        assert_eq!(check(&k.g.s.bytes()), Ok(()), "place {place}");
    }
    for bad in [1 << 20, 1 << 31, u32::MAX, !(EVERY_PLACE), (1 << 10) | (1 << 19) | (1 << 20)] {
        k.g.s.items[hat].slots = bad;
        assert!(check(&k.g.s.bytes()).unwrap_err().contains("a place on the body that is not there"), "{bad:#x}");
    }
    k.g.s.items[hat].slots = PLACE_HAT;
    let bytes = k.g.s.bytes();
    assert_eq!(Play::new(&bytes).map(|_| ()), Ok(()));
    for version in [0u32, 17, 19, u32::MAX] {
        let mut other = bytes.clone();
        other[4..8].copy_from_slice(&version.to_le_bytes());
        assert!(Play::new(&other).map(|_| ()).unwrap_err().contains("another version"), "version {version}");
    }
}
