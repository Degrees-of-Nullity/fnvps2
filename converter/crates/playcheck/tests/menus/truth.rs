//! One word and one number for one thing, and nothing on the body sold by mistake: laws 9.35 to 9.38.

use super::*;

/// 9.35: money by its number, a weight that is there never as 0, and the rounds by name where a weapon takes a list of them.
#[test]
fn numbers_and_their_things_agree() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let g = start(&file, &f);
    let (one, many) = (g.says(0, 0, 1), g.says(0, 0, 18));
    assert!(one.starts_with("1 ") && many == format!("18 {}s", &one[2..]) && many == many.to_lowercase(), "{one:?}, {many:?}");
    assert_eq!(g.says(0, 0, 0), many.replace("18", "0"));
    assert_eq!(g.says(2, f.items[1], 0), "Clay balls");
    assert_eq!([1, 8, 9].map(|i| g.says(1, f.items[i], 0)), ["0.5", "none", "none"], "rounds weigh nothing in the usual way of playing");
}

/// 9.36: what the player wears or holds is asked about before it is sold; no keeps it and all that was chosen, yes sells it. The other one of two is not asked about.
#[test]
fn what_one_wears_is_asked_about() {
    let f = full();
    let (file, (letters, style)) = (Aligned::new(&f.bytes), font());
    for (item, has, asked) in [(f.items[1], 1, true), (f.items[3], 1, true), (f.items[3], 2, false), (f.items[5], 1, false)] {
        let mut g = start(&file, &f);
        g.give(f.me, item, has);
        g.press(SELECT);
        g.press(R1);
        if item != f.items[5] { g.press(CROSS) } // in hand, on the body
        g.press(CIRCLE);
        g.run(f.trade);
        g.wait(0.4);
        g.press(RIGHT);
        assert_eq!(g.page(), Page::Trade);
        let q = g.draw(&letters, &Hud::default());
        let marks = q.list[..q.count as usize].iter().filter(|a| a.texture == PLAIN && (a.width, a.height) == (7, 7)).count();
        assert_eq!(marks, usize::from(item != f.items[5]), "it is marked, and only it");
        g.press(CROSS);
        g.press(START);
        assert_eq!(g.get(Of::Asks) == ASKS, asked, "{item} {has}");
        if !asked {
            assert_eq!(g.count(f.me, item), has - 1);
            continue;
        }
        within(&g.draw(&letters, &Hud::default()), &style, "sell it?");
        (0..5).for_each(|_| g.press(START));
        assert_eq!(g.count(f.me, item), 1, "START alone sold it");
        g.press(CIRCLE);
        assert_eq!((g.page(), g.get(Of::Asks), g.count(f.me, item)), (Page::Trade, 0, 1));
        g.press(START);
        g.press(CROSS);
        assert_eq!((g.page(), g.count(f.me, item)), (Page::Trade, 0));
    }
}

/// 9.48: in trade, "worn" and "chosen for the trade" use different shapes, and choosing a worn item keeps its worn mark visible.
#[test]
fn worn_and_chosen_have_different_shapes_in_trade() {
    let f = full();
    let (file, (letters, style)) = (Aligned::new(&f.bytes), font());
    let mut g = start(&file, &f);
    let (worn, plain_item) = (f.items[3], f.items[5]);
    g.give(f.me, worn, 1);
    g.give(f.me, plain_item, 1);
    g.press(SELECT);
    g.press(R1);
    g.press(CROSS); // wear the apron
    g.press(CIRCLE);
    g.run(f.trade);
    g.wait(0.4);
    g.press(RIGHT);
    assert_eq!(g.page(), Page::Trade);
    let markers = |g: &Game| {
        let q = g.draw(&letters, &Hud::default());
        within(&q, &style, "trade marks");
        let list = &q.list[..q.count as usize];
        let worn_sq = list.iter().filter(|a| a.texture == PLAIN && a.x >= 322 && a.x < 350 && a.y >= 98 && a.y < 298 && (a.width, a.height) == (7, 7)).count();
        let chosen_shape = list.iter().filter(|a| a.texture == PLAIN && a.x >= 322 && a.x < 350 && a.y >= 98 && a.y < 298 && (a.width, a.height) != (7, 7) && a.width <= 6 && a.height <= 8).count();
        (worn_sq, chosen_shape)
    };
    assert_eq!(markers(&g).0, 1);
    assert_eq!(markers(&g).1, 0);
    g.press(CROSS); // choose the worn apron
    assert_eq!(markers(&g).0, 1, "choosing a worn item hid its worn square");
    let one = markers(&g).1;
    assert!(one > 0, "chosen item has no non-square mark");
    g.press(DOWN);
    g.press(CROSS); // choose the unworn bread too
    assert_eq!(markers(&g), (1, one * 2));
}

/// 9.37: a mark that is not set is seen to be empty, under the cursor too: its inside has another colour than its edge.
#[test]
fn an_empty_mark_looks_empty() {
    let f = full();
    let (file, (letters, _)) = (Aligned::new(&f.bytes), font());
    for code in [f.skills, f.traits_menu] {
        let mut g = start(&file, &f);
        g.run(code);
        g.wait(0.4);
        let light = |c: u32| (0..3).map(|k| (c >> (8 * k) & 255) as i32).sum::<i32>();
        let open = |g: &Game| {
            let q = g.draw(&letters, &Hud::default());
            let list = &q.list[..q.count as usize];
            let edges: Vec<&Quad> = list.iter().filter(|a| a.texture == PLAIN && (a.width, a.height) == (14, 12)).collect();
            // On the bar, which is light, what is light is empty.
            let hollow = |x: i32, on_bar: bool| if on_bar { x > 40 } else { x.abs() > 40 };
            let inner = |i: usize, e: &Quad| list.iter().any(|b| b.texture == PLAIN && (b.x, b.y, b.width) == (e.x + 3, e.y + 2, 8) && hollow(light(b.color) - light(e.color), i as i32 == g.get(Of::At)));
            (edges.len(), edges.iter().enumerate().filter(|(i, e)| inner(*i, e)).count())
        };
        let (all, empty) = open(&g);
        assert!(all > 1 && all == empty, "{all} marks, {empty} empty");
        g.press(CROSS);
        assert_eq!(open(&g), (all, empty - 1));
        g.press(DOWN);
        assert_eq!(open(&g), (all, empty - 1));
    }
}

/// 9.38: where the original's question promises what is not here, ours is asked in its place, and its answers stay. All others keep their own words.
#[test]
fn a_question_promises_only_what_is_here() {
    let f = full();
    let (file, (letters, style)) = (Aligned::new(&f.bytes), font());
    for (i, &code) in f.messages.iter().enumerate().filter(|m| ![0, 1, 9, 10].contains(&m.0)) {
        let mut g = start(&file, &f);
        g.run(code);
        g.wait(0.4);
        assert_eq!(g.page(), Page::Box, "{i}");
        let ours = g.says(3, 0, 0);
        assert_eq!(ours.contains("in this version"), i == 11, "{i}: {ours}");
        within(&g.draw(&letters, &Hud::default()), &style, "box");
    }
}
