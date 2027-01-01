//! Making a character, however one presses: laws 9.10 to 9.13.

use super::*;

const LATE: f32 = 0.35;
/// The five that come once, and what opens them.
fn five(f: &Full) -> [(Page, story::Code); 5] {
    [(Page::Name, f.name), (Page::Looks, f.looks), (Page::Attributes, f.attributes), (Page::Skills, f.skills), (Page::Traits, f.traits_menu)]
}
fn opened<'a>(file: &'a Aligned, f: &Full, code: story::Code) -> Game<'a> {
    let mut g = start(file, f);
    g.run(code);
    g.frame(0, 0, [0.0; 2], FRAME);
    g
}
/// What the story holds of the player.
fn player(g: &Game, f: &Full) -> (Vec<u8>, i32, i32, Vec<i32>, [i32; 4], Vec<bool>) {
    (g.name(), g.get(Of::Female), g.get(Of::Race), (5..12).chain(32..46).map(|v| g.value(f.me, v) as i32).collect(), g.tags(), f.traits.iter().map(|&t| g.perk(t)).collect())
}
/// As much as the page wants, by its own means: something that can be kept.
fn enough(g: &mut Game) {
    match g.page() {
        Page::Name => {
            for _ in 0..4 {
                g.press(UP);
                g.press(CROSS);
            }
        }
        Page::Attributes => {
            for _ in 0..7 {
                (0..10).for_each(|_| g.press(RIGHT));
                g.press(DOWN);
            }
        }
        Page::Skills => {
            for _ in 0..14 {
                g.press(CROSS);
                if g.get(Of::Refused) > 0 { return }
                g.press(DOWN);
            }
        }
        _ => {}
    }
}

/// 9.10 on every page there is: CROSS and START do nothing in its first 0.3 seconds, nor ever while they have not been up since it came.
#[test]
fn a_hurried_press_does_nothing_to_the_page_that_comes() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    type Opens<'a> = Box<dyn Fn(&mut Game) + 'a>;
    let run = |code| -> Opens { Box::new(move |g: &mut Game| g.run(code)) };
    let mut all: Vec<(Page, Opens)> = five(&f).into_iter().map(|(p, c)| (p, run(c))).collect();
    let own = [Page::Title, Page::Pause, Page::Book, Page::Container, Page::Learn, Page::Perks, Page::Aim];
    all.extend(own.map(|p| (p, Box::new(move |g: &mut Game| g.open(p, f.chest)) as Opens)));
    all.push((Page::Talk, Box::new(|g: &mut Game| assert!(g.talk_to(f.potter, f.tale)))));
    all.push((Page::Box, run(f.messages[4])));
    all.push((Page::Recipes, run(f.recipes[0])));
    all.push((Page::Trade, run(f.trade)));
    all.push((Page::Lock, Box::new(|g: &mut Game| g.activate(f.locked, f.me))));
    all.push((Page::Ending, Box::new(|g: &mut Game| g.open(Page::Ending, 0))));
    all.push((Page::Hack, Box::new(|g: &mut Game| g.open(Page::Hack, f.ledger))));
    all.push((Page::Rest, Box::new(|g: &mut Game| g.open(Page::Rest, 0))));
    assert_eq!(all.len() + 1, PAGES.len(), "a page is missing here");
    for (page, open) in &all {
        for button in [CROSS, START] {
            let mut g = start(&file, &f);
            g.give(f.me, f.pin, 3);
            g.award(300.0);
            g.wait(12.0);
            open(&mut g);
            for _ in 0..12 {
                g.frame(0, 0, [0.0; 2], FRAME);
                if g.page() == *page { break }
            }
            assert_eq!(g.page(), *page);
            let same = |a: &Game, b: &Game, how: &str| assert!(a.same(b), "{page:?} hears {button} {how}");
            // Eight frames: it goes down in every second one.
            let (mut a, mut b) = (g.copy(), g.copy());
            for i in 0..8 {
                let down = if i % 2 == 0 { button } else { 0 };
                a.frame(down, down, [0.0; 2], FRAME);
                b.frame(0, 0, [0.0; 2], FRAME);
                same(&a, &b, "at once");
            }
            // It came with the button down, and the pad says for a moment that it went down again.
            let (mut a, mut b) = (g.copy(), g.copy());
            for i in 0..30 {
                if *page == Page::Lock { break } // it hears what is held, and has its own rule (20.4)
                a.frame(button, if i == 20 { button } else { 0 }, [0.0; 2], FRAME);
                b.frame(0, 0, [0.0; 2], FRAME);
                same(&a, &b, "that was never up");
            }
        }
    }
}

/// 9.10 when a talk is hurried into the page: whatever CROSS and START did before it came, it stands as if nobody had touched anything.
#[test]
fn answers_and_the_next_page_wait_too() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    // Attributes, skills, traits and name come one after the other; each closed by the last press of the one before.
    let mut g = opened(&file, &f, f.all_again);
    let mut seen = 0;
    while g.page() != Page::None {
        g.wait(LATE);
        enough(&mut g);
        let before = (g.page(), g.get(Of::Visit));
        keep(&mut g);
        assert_ne!((g.page(), g.get(Of::Visit)), before, "it was not kept");
        let (mut a, mut b) = (g.copy(), g.copy());
        for i in 0..7 {
            let down = [CROSS, START, 0][i % 3];
            a.frame(down, down, [0.0; 2], FRAME);
            b.frame(0, 0, [0.0; 2], FRAME);
        }
        assert!(a.same(&b), "{before:?} hands on to {:?}", g.page());
        seen += 1;
    }
    assert_eq!(seen, 4);
}

/// 9.11: START alone keeps nothing and closes nothing, however often it is pressed; CIRCLE goes back to the same choice, CROSS keeps it.
#[test]
fn start_asks_before_it_keeps() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    for (page, code) in five(&f) {
        let mut g = opened(&file, &f, code);
        g.wait(LATE);
        enough(&mut g);
        let before = player(&g, &f);
        for _ in 0..30 {
            g.press(START);
            assert_eq!((g.page(), g.get(Of::Closed)), (page, 0), "START alone was enough");
            g.wait(0.1);
        }
        assert_eq!(player(&g, &f), before, "{page:?} has written something");
        assert_eq!(g.get(Of::Asks), ASKS, "{page:?} does not ask");
        g.wait(LATE);
        g.press(CIRCLE);
        assert_eq!((g.page(), g.get(Of::Asks)), (page, 0));
        g.wait(LATE);
        keep(&mut g);
        assert_eq!(g.page(), Page::None, "{page:?}: CIRCLE at the question has lost the choice");
    }
}

/// 9.12: CIRCLE says "start over" and loses nothing by itself; when nothing changed it does not ask; after Yes the page is as it was when it came;
/// No and CIRCLE at the question leave every choice as it is.
#[test]
fn circle_puts_back_what_was_there() {
    const ASK_RESET: i32 = 7;
    let f = full();
    let (file, (letters, style)) = (Aligned::new(&f.bytes), font());
    let mut r = Random(77);
    for (page, code) in five(&f) {
        // Somebody who has chosen before.
        let mut first = opened(&file, &f, code);
        first.wait(LATE);
        enough(&mut first);
        keep(&mut first);
        assert_eq!(first.page(), Page::None, "{page:?}");
        let before = player(&first, &f);
        // Unchanged page: CIRCLE does not ask and changes nothing; label says "start over".
        {
            let mut clean = first.copy();
            clean.wait(LATE);
            clean.run(code);
            clean.wait(LATE);
            let words = read(&clean.draw(&letters, &Hud::default()), &style).join("|");
            assert!(words.contains("start over") && !words.contains("undo"), "{page:?}: {words}");
            clean.press(CIRCLE);
            assert_eq!((clean.page(), clean.get(Of::Asks)), (page, 0), "{page:?}: asked when nothing changed");
            keep(&mut clean);
            assert_eq!(player(&clean, &f), before, "{page:?}");
        }
        for round in 0..200 {
            let mut g = first.copy();
            g.wait(LATE);
            g.run(code);
            g.wait(LATE);
            for _ in 0..r.below(12) {
                g.press(r.one(&[CROSS, UP, DOWN, LEFT, RIGHT, SQUARE, TRIANGLE]));
                if g.get(Of::Asks) != 0 { g.press(CIRCLE) } // by the key for it
            }
            let mut edited = g.copy();
            keep(&mut edited);
            let edited_player = player(&edited, &f);
            // If `keep` refused (e.g. unspent points, fewer than 3 skills, empty name), the draft definitely changed.
            let edited_ready = edited.page() == Page::None;
            let changed = !edited_ready || edited_player != before;
            let raw_cursor = if page == Page::Name { g.draw(&letters, &Hud::default()).list.iter().find(|a| a.texture == PLAIN && a.width == 3 && a.height == 26).map(|a| a.x) } else { None };
            // CIRCLE alone never loses anything.
            g.press(CIRCLE);
            assert_eq!(g.page(), page, "{page:?} round {round}: it is closed");
            if !changed {
                if g.get(Of::Asks) != 0 {
                    // On Name, trailing spaces are trimmed by `keep` yet move the cursor right.
                    let mut clean_box = first.copy();
                    clean_box.wait(LATE);
                    clean_box.run(code);
                    clean_box.wait(LATE);
                    let clean_cursor = clean_box.draw(&letters, &Hud::default()).list.iter().find(|a| a.texture == PLAIN && a.width == 3 && a.height == 26).map(|a| a.x);
                    assert!(page == Page::Name && raw_cursor > clean_cursor, "{page:?} round {round}: asked when nothing changed: cursor {raw_cursor:?} vs {clean_cursor:?}");
                    assert_eq!(g.get(Of::Asks), ASK_RESET, "{page:?} round {round}");
                    g.press(DOWN);
                    g.press(CROSS);
                    keep(&mut g);
                    assert_eq!(player(&g, &f), before, "{page:?} round {round}");
                    continue;
                }
                keep(&mut g);
                assert_eq!(player(&g, &f), before, "{page:?} round {round}");
                continue;
            }
            assert_eq!(g.get(Of::Asks), ASK_RESET, "{page:?} round {round}: did not ask before starting over");
            // With "No" (default CROSS): every choice stays as it is.
            let mut no = g.copy();
            no.press(CROSS);
            assert_eq!((no.page(), no.get(Of::Asks)), (page, 0), "{page:?} round {round}: No did not return");
            keep(&mut no);
            assert_eq!((no.page() == Page::None, player(&no, &f)), (edited_ready, edited_player.clone()), "{page:?} round {round}: No lost changes");
            // With CIRCLE at the question: every choice stays as it is.
            let mut back = g.copy();
            back.press(CIRCLE);
            assert_eq!((back.page(), back.get(Of::Asks)), (page, 0), "{page:?} round {round}: CIRCLE did not return");
            keep(&mut back);
            assert_eq!((back.page() == Page::None, player(&back, &f)), (edited_ready, edited_player), "{page:?} round {round}: CIRCLE lost changes");
            // With "Yes" (DOWN, CROSS): the page is back as it was when it came.
            g.press(DOWN);
            g.press(CROSS);
            assert_eq!((g.page(), g.get(Of::Asks)), (page, 0), "{page:?} round {round}: Yes did not return");
            keep(&mut g);
            assert_eq!(g.page(), Page::None, "{page:?} round {round}");
            assert_eq!(player(&g, &f), before, "{page:?} round {round}: Yes did not reset");
        }
    }
}

/// 9.12: when a script pre-assigns four tag skills in reverse order and `m.total < 4`, an untouched SKILLS page does not ask "start over".
#[test]
fn unchanged_skills_with_reversed_script_tags_does_not_ask() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let mut g = opened(&file, &f, f.tags_rev);
    g.wait(LATE);
    assert_eq!(g.page(), Page::Skills);
    g.press(CIRCLE);
    assert_eq!((g.page(), g.get(Of::Asks)), (Page::Skills, 0), "asked on untouched reversed script tags");
    assert_eq!(g.tags(), [45, 44, 43, 42]);
    // Move to the last row (skill 45, which is pre-selected) and toggle it off.
    g.press(UP);
    g.press(CROSS);
    g.press(CIRCLE);
    assert_eq!(g.get(Of::Asks), 7, "did not ask after toggling a skill");
}

/// 9.13: what a page does not do it says, with the next step, for three seconds.
#[test]
fn a_refusal_says_the_next_step() {
    let f = full();
    let (file, (letters, style)) = (Aligned::new(&f.bytes), font_with_values());
    let hears = |code, presses: &[(u16, usize)], says: &str| {
        let mut g = opened(&file, &f, code);
        g.award(300.0);
        g.wait(LATE);
        for &(b, times) in presses {
            (0..times).for_each(|_| g.press(b));
        }
        let quads = within_all(&g, &letters, &style, says);
        assert_eq!(g.why(), says, "after {presses:?}");
        g.wait(2.5);
        assert_eq!(g.why(), says, "it is gone too soon");
        g.wait(0.6);
        assert_eq!(g.why(), "", "it stays");
        assert!(quads > 0);
    };
    let page_of_learned = f.learned[0];
    assert!(page_of_learned > 0);
    hears(f.name, &[(SQUARE, 30), (START, 1)], "Enter a name first.");
    hears(f.name, &[(CROSS, 30)], "There is no more room. SQUARE deletes a letter.");
    hears(f.name, &[(SQUARE, 30), (DOWN, 5), (CROSS, 1)], "A space can only follow a letter.");
    hears(f.attributes, &[(START, 1)], "You still have 5 points to spend.");
    hears(f.attributes, &[(RIGHT, 6)], "10 is the maximum. Raise another one.");
    hears(f.attributes, &[(LEFT, 5)], "1 is the minimum. Lower another one.");
    hears(f.attributes, &[(RIGHT, 5), (DOWN, 1), (RIGHT, 1)], "No points left. Lower another one first.");
    hears(f.one_more, &[(LEFT, 1)], "You can add your new point, but not move the old ones.");
    hears(f.skills, &[(START, 1)], "Choose 3 with CROSS.");
    hears(f.skills, &[(CROSS, 1), (START, 1)], "Choose 2 more with CROSS.");
    hears(f.skills, &[(CROSS, 1), (DOWN, 1), (CROSS, 1), (DOWN, 1), (CROSS, 1), (DOWN, 1), (CROSS, 1)], "You have chosen 3. To change one, press CROSS on it first.");
    hears(f.traits_menu, &[(CROSS, 1), (DOWN, 1), (CROSS, 1), (DOWN, 1), (CROSS, 1)], "You have chosen 2. To change one, press CROSS on it first.");
    let mut g = start(&file, &f);
    g.award(300.0);
    g.open(Page::Perks, 0);
    g.wait(LATE);
    g.press(START);
    assert_eq!((g.page(), g.why().as_str()), (Page::Perks, "Choose one with CROSS, or press CIRCLE to decide later."));
}
/// Draws the page and looks at its places; how many quads.
fn within_all(g: &Game, letters: &Aligned, style: &[u8], what: &str) -> u32 {
    let q = g.draw(letters, &Hud::default());
    within(&q, style, what);
    q.count
}

/// The name's page offers one, which can be kept as it is, goes whole with one press, and does not come where there is a name.
#[test]
fn a_name_is_offered() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let mut g = opened(&file, &f, f.name);
    g.wait(LATE);
    keep(&mut g);
    assert_eq!((g.page(), g.name()), (Page::None, content::OFFERED.as_bytes().to_vec()));
    let mut g = opened(&file, &f, f.name);
    g.wait(LATE);
    g.press(SQUARE);
    g.press(CROSS);
    keep(&mut g);
    assert_eq!(g.name(), b"A");
    g.wait(LATE);
    g.run(f.name);
    g.wait(LATE);
    keep(&mut g);
    assert_eq!(g.name(), b"A");
}

/// 9.1 and 9.2 against odd presses: 40 of them by chance on every page, 600 times each; then there is still a way on, by what the page says, and what comes out is a character.
#[test]
fn forty_odd_presses_make_no_odd_character() {
    let f = full();
    let (file, (letters, style)) = (Aligned::new(&f.bytes), font());
    let mut r = Random(20_261_224);
    let buttons = [CROSS, CROSS, CROSS, START, START, CIRCLE, SQUARE, TRIANGLE, UP, UP, DOWN, DOWN, DOWN, LEFT, LEFT, RIGHT, RIGHT, RIGHT, L1, R1, L2, R2, SELECT];
    let (mut kept, mut refused) = (0, BTreeMap::<String, u32>::new());
    for (page, code) in five(&f).into_iter().chain([(Page::Attributes, f.all_again)]) {
        for round in 0..600 {
            let mut g = opened(&file, &f, code);
            let what = format!("{page:?}, round {round}");
            let begins = player(&g, &f);
            for _ in 0..40 {
                let (b, long, off) = (r.one(&buttons), 1 + r.below(12), r.below(8));
                g.frame(b, b, [0.0; 2], FRAME);
                (1..long).for_each(|_| _ = g.frame(b, 0, [0.0; 2], FRAME));
                (0..off).for_each(|_| _ = g.frame(0, 0, [0.0; 2], FRAME));
                if g.get(Of::Refused) > 0 {
                    assert!(!g.why().is_empty(), "{what}: no, and not why");
                    *refused.entry(g.why()).or_default() += 1;
                }
                if r.below(20) == 0 { within_all(&g, &letters, &style, &what); }
            }
            if g.page() == page && code != f.all_again { assert_eq!(player(&g, &f), begins, "{what}: something is written before it is kept"); }
            // The way on, by the words on the page.
            for _ in 0..10 {
                if g.page() == Page::None { break }
                assert!(leave(&mut g), "{what}: {:?} cannot be left", g.page());
            }
            assert_eq!((g.page(), g.get(Of::Menu)), (Page::None, 0), "{what}");
            rules(&g, &f, code, &what);
            assert!(g.intact());
            kept += 1;
        }
    }
    println!("{kept} characters; refused: {refused:#?}");
    assert!(refused.len() >= 12, "hardly anything was refused");
}
/// Whoever has gone through this page is a character.
fn rules(g: &Game, f: &Full, code: story::Code, what: &str) {
    let special: Vec<f32> = (5..12).map(|v| g.value(f.me, v)).collect();
    let traits = f.traits.iter().filter(|&&t| g.perk(t)).count();
    assert!(special.iter().all(|v| (1.0..=10.0).contains(v)) && traits <= 2 && !g.perk(f.traits[3]), "{what}: {special:?}, {traits} traits");
    if code == f.attributes { assert_eq!(special.iter().sum::<f32>(), 40.0, "{what}") }
    let name = g.name();
    if code == f.name || code == f.all_again {
        assert!((1..=20).contains(&name.len()) && name.iter().any(|&c| c > b' ') && name[0] != b' ' && name.last() != Some(&b' '), "{what}: {name:?}");
    }
    if code == f.skills || code == f.all_again {
        let mut tags: Vec<i32> = g.tags().into_iter().filter(|&t| t > 0).collect();
        let n = tags.len();
        tags.sort_unstable();
        tags.dedup();
        assert!(n == if code == f.skills { 3 } else { 4 } && tags.len() == n && tags.iter().all(|t| (32..46).contains(t) && *t != 33), "{what}: {tags:?}");
    }
    if code == f.looks { assert!(f.races.contains(&(g.get(Of::Race) as story::Form)), "{what}") }
}
