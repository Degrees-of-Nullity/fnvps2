//! The fourth row of the title, Options (49.1).

use super::*;

/// `Ask`.
const LEAVE_ASKED: i32 = 2;
/// `Choice`.
const NEW_GAME: i32 = 1;
const GO_ON: i32 = 2;
const LEAVE: i32 = 5;

/// The title, with no game to go on with: the mark is on New game.
fn title<'a>(file: &'a Aligned, f: &Full) -> Game<'a> {
    let mut g = start(file, f);
    g.open(Page::Title, 0);
    g.frame(0, 0, [0.0; 2], FRAME);
    g
}

/// What is written on the page that is shown, in the order in which it was written.
fn written(g: &Game, letters: &Aligned, style: &[u8]) -> Vec<String> {
    read(&g.draw(letters, &Hud::default()), style)
}

/// Of the page of the options: what is written to the right of a row's name, on its line, each writing for itself.
fn beside(g: &Game, letters: &Aligned, style: &[u8], row: &str) -> Vec<String> {
    let all = writings(&g.draw(letters, &Hud::default()), style);
    let Some(&(x, line, _)) = all.iter().find(|w| w.2 == row) else {
        panic!("{row:?} is not written: {:?}", all.iter().map(|w| &w.2).collect::<Vec<_>>())
    };
    all.iter().filter(|w| w.0 > x && w.1 == line).map(|w| w.2.clone()).collect()
}

/// One word beside a row.
fn said(word: &str) -> Vec<String> {
    vec![word.to_string()]
}

/// What the page says beside three rows: subtitles, view, turning speed.
fn said_three(words: [&str; 3]) -> [Vec<String>; 3] {
    words.map(said)
}

/// The four rows of the title are written one after the other, and nothing among them.
fn rows(words: &[String], what: &str) {
    let at = words.iter().position(|w| w == "New game").unwrap_or_else(|| panic!("{what}: {words:?}"));
    assert_eq!(words[at..at + 4].iter().map(String::as_str).collect::<Vec<_>>(), ["New game", "Continue", "Load", "Options"], "{what}");
}

/// 49.1: Options is the fourth row of the title and opens the page of the pause over it. CIRCLE goes back to the title with the mark
/// on that row. A new game begins with exactly the options that the title showed; a game that goes on keeps them, and one that is
/// loaded has those of its save; a game left for the title keeps them there.
#[test]
fn options_are_at_the_title_and_a_new_game_begins_with_them() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let page = |g: &Game| written(g, &letters, &bytes);
    let mut g = title(&file, &f);
    // The rows go round: up from the first is the last.
    g.press(UP);
    g.press(CROSS);
    assert_eq!((g.page(), g.get(Of::Asks), g.get(Of::At)), (Page::Title, OPTIONS, 0), "the fourth row of the title opens the options over the title");
    assert_eq!(g.frame(0, 0, [0.0; 2], FRAME), (true, true), "the world stands still under it");

    // It is the page of the pause, word for word.
    let mut paused = start(&file, &f);
    paused.press(START);
    assert_eq!(paused.page(), Page::Pause);
    paused.press(DOWN);
    paused.press(CROSS);
    assert_eq!((paused.page(), paused.get(Of::Asks)), (Page::Pause, OPTIONS));
    let pause_page = page(&paused);
    assert_eq!(page(&g), pause_page, "over the title");
    let beside = |g: &Game, row: &str| beside(g, &letters, &bytes, row);
    assert_eq!(
        [beside(&paused, "Subtitles"), beside(&paused, "View"), beside(&paused, "Turning speed")],
        said_three(["yes", "first person", "5"])
    );

    // Who hurries: the button that opened the page, held on, changes nothing; then it hears as the pause's page does.
    let mut g = title(&file, &f);
    g.press(UP);
    g.frame(CROSS, CROSS, [0.0; 2], FRAME);
    assert_eq!((g.page(), g.get(Of::Asks), g.get(Of::At)), (Page::Title, OPTIONS, 0));
    for _ in 0..20 {
        g.frame(CROSS, 0, [0.0; 2], FRAME);
    }
    assert_eq!((g.get(Of::Asks), g.get(Of::Turning)), (OPTIONS, 5), "held from the title, it turns nothing");
    g.frame(0, 0, [0.0; 2], FRAME);
    g.ready();
    g.press(RIGHT);
    assert_eq!(g.get(Of::Turning), 6);

    // The same things are changed as over the pause: the words under the film, and the view.
    g.press(DOWN);
    g.press(DOWN);
    g.press(RIGHT);
    g.press(DOWN);
    g.press(CROSS);
    assert_eq!((g.get(Of::At), g.get(Of::Behind)), (3, 1), "the view follows the page");
    assert_eq!([beside(&g, "Subtitles"), beside(&g, "View"), beside(&g, "Turning speed")], said_three(["no", "from behind", "6"]), "written on the page over the title");
    assert!(g.intact());
    // Back: to the title, the mark on that row.
    g.press(CIRCLE);
    assert_eq!((g.page(), g.get(Of::Asks), g.get(Of::At), g.get(Of::Behind)), (Page::Title, 0, 3, 1));
    let back = page(&g);
    rows(&back, "back at the title");
    assert!(g.intact());

    // A new game begins with exactly the options that the title showed.
    (0..3).for_each(|_| g.press(UP));
    g.press(CROSS);
    assert_eq!((g.page(), g.choice()), (Page::None, NEW_GAME));
    assert_eq!((g.get(Of::Turning), g.get(Of::Behind)), (6, 1));
    g.press(START);
    g.press(DOWN);
    g.press(CROSS);
    assert_eq!((g.page(), g.get(Of::Asks)), (Page::Pause, OPTIONS));
    assert_eq!([beside(&g, "Subtitles"), beside(&g, "View"), beside(&g, "Turning speed")], said_three(["no", "from behind", "6"]), "the pause shows what the title showed");

    // START goes back to the title, as it leaves the pause: it chooses nothing and turns nothing there, though on the title it chooses.
    let mut g = title(&file, &f);
    g.press(UP);
    g.press(CROSS);
    g.press(START);
    assert_eq!((g.page(), g.get(Of::Asks), g.get(Of::At), g.get(Of::Turning)), (Page::Title, 0, 3, 5));

    // A game that goes on keeps what it had: the menus touch nothing.
    let mut g = title(&file, &f);
    g.press(UP);
    g.press(CROSS);
    g.press(RIGHT);
    g.press(CIRCLE);
    g.offers(true, false);
    (0..2).for_each(|_| g.press(DOWN)); // round to Continue
    g.press(CROSS);
    assert_eq!((g.page(), g.choice(), g.get(Of::Turning)), (Page::None, GO_ON, 6));

    // One that is loaded has those of its save: the title only says "load", and changes nothing itself.
    let mut g = title(&file, &f);
    g.press(UP);
    g.press(CROSS);
    g.press(RIGHT);
    g.press(CIRCLE);
    g.press(UP);
    g.press(CROSS);
    assert_eq!((g.page(), g.choice()), (Page::Title, SEE_SAVES));
    let saves = [[4, 0, 0, 5, 60, 1, i32::from(f.hall)], [4, 0, 1, 4, 50, 1, 0]];
    g.cards(LISTED, 0, 0, 0, &saves, c"Ansa");
    g.press(CROSS);
    assert_eq!((g.page(), g.choice(), g.get(Of::Turning)), (Page::Title, LOAD, 6), "the save's own come back when it is read (the_options_come_back)");

    // A game left for the title keeps its options there.
    let mut g = title(&file, &f);
    g.press(CROSS);
    assert_eq!((g.page(), g.choice()), (Page::None, NEW_GAME));
    g.press(START);
    g.press(DOWN);
    g.press(CROSS);
    assert_eq!((g.page(), g.get(Of::Asks)), (Page::Pause, OPTIONS));
    (0..10).for_each(|_| g.press(DOWN));
    g.press(CROSS); // day and night: off
    assert_eq!(beside(&g, "Day and night"), ["no"]);
    g.press(CIRCLE);
    assert_eq!((g.get(Of::Asks), g.get(Of::At)), (0, 1));
    (0..3).for_each(|_| g.press(DOWN));
    g.press(CROSS);
    assert_eq!(g.get(Of::Asks), LEAVE_ASKED);
    g.press(DOWN);
    g.press(CROSS);
    assert_eq!((g.page(), g.choice(), g.get(Of::At)), (Page::Title, LEAVE, 1)); // law 52.3: Pause -> Leave starts on Continue
    (0..2).for_each(|_| g.press(DOWN));
    g.press(CROSS);
    assert_eq!((g.page(), g.get(Of::Asks), g.get(Of::At)), (Page::Title, OPTIONS, 0));
    assert_eq!(beside(&g, "Day and night"), ["no"], "kept at the title");
    assert_eq!(page(&paused), pause_page, "and another game is as it was");
}

/// 49.1: the four rows lie within the edge, with the line that there is no game yet, under the list of saves, and under the page
/// of the options; with the pictures of the title and without them.
#[test]
fn the_title_with_four_rows_fits_within_the_edge() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let hall = i32::from(f.hall);
    let saves = [[4, 0, 1, 7, 2900, 2, hall], [4, 0, 0, 6, 1500, 1, hall], [4, 1, 0, 3, 7300, 4, 0], [3, 1, 0, 0, 0, 0, 0]];
    let name = c"WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW";
    let look = |g: &Game, what: &str| {
        let q = g.draw(&letters, &Hud::default());
        within(&q, &bytes, what);
        read(&q, &bytes)
    };
    for pictures in [false, true] {
        let with = |g: &mut Game| {
            if pictures {
                g.titled();
            }
        };
        for marked in 0..4 {
            let mut g = title(&file, &f);
            with(&mut g);
            (0..marked).for_each(|_| g.press(DOWN));
            rows(&look(&g, &format!("the title, mark on row {marked}, pictures {pictures}")), "the title");
        }
        // There is no game yet.
        let mut g = title(&file, &f);
        with(&mut g);
        g.press(DOWN);
        g.frame(CROSS, CROSS, [0.0; 2], FRAME);
        let words = look(&g, &format!("no game yet, pictures {pictures}"));
        rows(&words, "no game yet");
        // `read` measures a letter by its ink and takes the space after "no" for nothing.
        let no_game = |words: &[String]| words.iter().any(|w| w.replace("nogame", "no game") == "There is no game yet.");
        assert!(no_game(&words), "{words:?}");
        // The same line while the memory card says what it is doing, as random_presses found them one over the other.
        g.card(SAVING);
        let words = look(&g, &format!("no game yet and the card's word, pictures {pictures}"));
        assert!(no_game(&words), "{words:?}");
        assert!(words.iter().any(|w| w.starts_with("Saving.")), "{words:?}");

        // The list of saves stands in place of the rows, and what is said while it reads.
        let mut g = title(&file, &f);
        with(&mut g);
        g.press(UP);
        g.press(UP);
        g.press(CROSS);
        assert_eq!(g.choice(), SEE_SAVES);
        g.cards(LISTED, 0, 0, 0, &saves, name);
        let words = look(&g, &format!("the saves, pictures {pictures}"));
        assert!(words.iter().any(|w| w == "Which one?") && words.iter().any(|w| w == "Back"), "{words:?}");
        g.ready();
        g.press(CROSS);
        assert_eq!(g.choice(), LOAD);
        look(&g, &format!("while it reads, pictures {pictures}"));
        assert!(g.intact());

        // The page of the options over the title: every row marked, and back.
        let mut g = title(&file, &f);
        with(&mut g);
        g.press(UP);
        g.press(CROSS);
        assert_eq!((g.page(), g.get(Of::Asks)), (Page::Title, OPTIONS));
        for at in 0..12 {
            if at > 0 {
                g.press(DOWN);
            }
            assert_eq!(g.get(Of::At), at);
            look(&g, &format!("the options over the title, mark on row {at}, pictures {pictures}"));
        }
        // The memory card's word over that page: there is no room for it, so nothing of it is drawn over the rows.
        g.card(SAVING);
        let words = look(&g, &format!("the options over the title and the card's word, pictures {pictures}"));
        assert!(!words.iter().any(|w| w.starts_with("Saving.")), "{words:?}");
        g.press(CIRCLE);
        assert_eq!((g.page(), g.get(Of::Asks), g.get(Of::At)), (Page::Title, 0, 3));
        rows(&look(&g, &format!("back from the options, pictures {pictures}")), "back");
    }
    assert!(MOST.load(std::sync::atomic::Ordering::Relaxed) <= 1200);
}
