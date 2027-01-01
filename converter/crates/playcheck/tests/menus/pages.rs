//! What a disc says before its opening film (law 48.3), drawn as the menus are: within the edge, on black, wrapped by the engine's own width of
//! letters; and for who presses nothing, by the clock (48.2). The pictures are in `build/menus/page.png` and `page_too_much.png`.

use super::*;
use playcheck::pages::Pages as Shown;

/// The three pages of the player's disc, as `fnvps2` writes them into its style (`fnvps2/src/style.rs`): tenths of a second, the large sentence
/// and the small one under it.
const OF_THE_DISC: [(u32, &str, &str); 3] = [
    (25, "Your journey is about to begin.", "First, a short film."),
    (50, "This is an unofficial fan version.", "Fallout: New Vegas belongs to Bethesda Softworks and was made by Obsidian Entertainment. They have no part in this."),
    (35, "Built with the help of NVForever,", "the open-source engine that showed us how the original works. Thank you."),
];
/// Where words are safe, from the one edge to the other.
const EDGE: [i32; 2] = [48, 592];

/// Our style with these pages, aligned and as bytes.
fn style_with(pages: &[(u32, &str, &str)]) -> (Aligned, Vec<u8>) {
    let pages = pages.iter().map(|&(tenths, large, small)| roomtool::style::Page { tenths, large: large.into(), small: small.into() }).collect();
    let bytes = roomtool::style::Style { pages, ..roomtool::style::ours() }.write().unwrap();
    (Aligned::new(&bytes), bytes)
}

/// Of each line that is written, in the order of writing: in the large letters or in the small ones, and what it says.
fn lines(q: &Quads, style: &[u8]) -> Vec<(bool, String)> {
    let u = |at: usize| u32::from_le_bytes(style[at..at + 4].try_into().unwrap()) as usize;
    let font = u(8);
    let mut glyphs = BTreeMap::new();
    for size in 0..u(font + 8) {
        let first = font + u(font + u(font + 12) + 16 * size + 8);
        for (c, g) in (32u8..=255).zip(style[first..].chunks(8)) {
            glyphs.entry((u16::from_le_bytes([g[0], g[1]]), g[2])).or_insert((c, size, i32::from(g[6] as i8)));
        }
    }
    let mut all: Vec<(usize, String)> = vec![];
    let mut end = (0, 0, 0); // of the letter before: the size of its letters, its line, and where it ended
    for q in q.list[..q.count as usize].iter().filter(|q| q.texture < 2) {
        let Some(&(c, size, top)) = glyphs.get(&(q.u, q.v as u8)) else { continue };
        let (x, line) = (i32::from(q.x), i32::from(q.y) - top);
        match all.last_mut().filter(|_| (end.0, end.1) == (size, line) && (end.2 - 3..end.2 + 10).contains(&x)) {
            Some(word) => {
                if x > end.2 + 2 { word.1.push(' ') }
                word.1.push(char::from(c));
            }
            None => all.push((size, char::from(c).to_string())),
        }
        end = (size, line, x + i32::from(q.across) * 5 / 4);
    }
    all.into_iter().map(|(size, text)| (size == 1, text)).collect()
}

/// Black over the whole picture, and it covers: the first thing drawn, so that nothing of what was there shows.
fn black_first(q: &Quads) {
    let first = q.list[0];
    assert!(
        matches!(first, Quad { x: 0, y: 0, width: 640, height: 448, texture: PLAIN, .. }) && first.color == 0x8000_0000,
        "the first quad is {first:?}"
    );
    assert!(q.list[1..q.count as usize].iter().all(|q| q.texture < 2), "letters only, after the black");
}

/// Where every letter lies: the least x, the greatest x where one ends, the least y, the greatest y where one ends.
fn span(q: &Quads) -> [i32; 4] {
    let letters = || q.list[..q.count as usize].iter().filter(|q| q.texture < 2);
    let of = |f: &dyn Fn(&Quad) -> i32| letters().map(f).min().unwrap();
    [of(&|q| i32::from(q.x)), of(&|q| i32::from(q.x) + i32::from(q.across) * 5 / 4), of(&|q| i32::from(q.y)), of(&|q| i32::from(q.y) + i32::from(q.down))]
}

/// Writes a page's picture into `build/menus`.
fn shot(q: &Quads, bytes: &[u8], name: &str) {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../build/menus");
    std::fs::create_dir_all(&dir).unwrap();
    paint::write(&dir.join(format!("{name}.png")), &paint::paint(q, bytes, paint::room));
}

/// How the engine breaks a sentence in the width between the edges, counted by the tool's copy of the engine's breaking.
fn rows(letters: &roomtool::style::Letters, text: &str) -> u32 {
    roomtool::loads::wrap_lines(letters, text.as_bytes(), (EDGE[1] - EDGE[0]) as u16)
}

#[test]
fn a_page_is_drawn_within_the_edge_on_black() {
    let (letters, bytes) = style_with(&OF_THE_DISC);
    // As a page comes there is nothing to see but the black.
    let mut shown = Shown::new(&letters);
    let dark = shown.draw();
    black_first(&dark);
    within(&dark, &bytes, "a page as it comes");
    assert_eq!(dark.count, 1, "no letter without light");
    // Every page at its full light, in the middle of the picture: its large sentence in one or two lines and its small one in at most four, all
    // of their words, and nothing outside the safe edge.
    let mut whole: Vec<(Vec<String>, Vec<String>)> = vec![];
    while shown.on() {
        shown.step(false, 0.05);
        if shown.light() < 1.0 - 1e-6 {
            continue;
        }
        let q = shown.draw();
        black_first(&q);
        within(&q, &bytes, "a page");
        let found = lines(&q, &bytes);
        let of = |large: bool| found.iter().filter(|(l, _)| *l == large).map(|(_, text)| text.clone()).collect::<Vec<_>>();
        let (above, below) = (of(true), of(false));
        let said = found.iter().map(|(_, text)| text.as_str()).collect::<Vec<_>>().join(" / ");
        assert!(!above.is_empty() && above.len() <= 2, "the large sentence in {} lines: {said}", above.len());
        assert!(below.len() <= 4, "the small sentence in {} lines: {said}", below.len());
        let [left, right, top, bottom] = span(&q);
        assert!(left >= EDGE[0] - 3 && right <= EDGE[1] + 3, "from {left} to {right}: {said}");
        assert!(top >= 150 && bottom <= 300, "from {top} to {bottom}: in the middle of the picture, {said}");
        println!("page {}: {said}", shown.at());
        if shown.at() == whole.len() {
            whole.push((above, below));
            if shown.at() == 1 {
                shot(&q, &bytes, "page");
            }
        }
    }
    assert_eq!(whole.len(), 3, "three pages, each seen at its full light");
    for (&(tenths, large, small), (above, below)) in OF_THE_DISC.iter().zip(&whole) {
        assert_eq!((above.join("").replace(' ', ""), below.join("").replace(' ', "")), (large.replace(' ', ""), small.replace(' ', "")), "{tenths} tenths");
    }
    // What does not fit is cut to what fits, two lines of large letters and four of small, a word that is longer than a line among them; and it
    // stays where it was, within the edge.
    let ours = roomtool::style::ours();
    let too_much = format!("{}{}", "Your journey is about to begin, and it is a long one that goes on and on. ".repeat(3), "x".repeat(90));
    let and_more = format!("{}{}", "the open-source engine that showed us how the original works. Thank you. ".repeat(7), "y".repeat(100));
    assert!(rows(&ours.letters[1], &too_much) > 2 && rows(&ours.letters[0], &and_more) > 5, "these do not fit, and need more than is drawn");
    let (letters, bytes) = style_with(&[(25, &too_much, &and_more)]);
    let mut shown = Shown::new(&letters);
    shown.step(false, 0.5);
    let q = shown.draw();
    black_first(&q);
    within(&q, &bytes, "a page that says too much");
    let said = lines(&q, &bytes);
    let count = |large: bool| said.iter().filter(|(l, _)| *l == large).count();
    assert_eq!((count(true), count(false)), (2, 4), "{}", said.iter().map(|(_, t)| t.as_str()).collect::<Vec<_>>().join(" / "));
    let [left, right, top, bottom] = span(&q);
    assert!(left >= EDGE[0] - 3 && right <= EDGE[1] + 3 && top >= 100 && bottom <= 350, "{left} to {right}, {top} to {bottom}");
    shot(&q, &bytes, "page_too_much");
    // A page with one sentence only, and the black under a half-lit page: the letters then have half the cover of the style's colours.
    let (letters, bytes) = style_with(&[(25, "First.", "")]);
    let mut shown = Shown::new(&letters);
    shown.step(false, 0.15);
    assert!((shown.light() - 0.5).abs() < 0.01, "the light is {}", shown.light());
    let q = shown.draw();
    black_first(&q);
    within(&q, &bytes, "a page half lit");
    let said = lines(&q, &bytes);
    assert_eq!(said.len(), 1, "one line, and no small sentence");
    assert!(q.list[1..q.count as usize].iter().all(|q| q.color >> 24 == 0x40), "half the cover: {:?}", q.list[1..q.count as usize].iter().map(|q| q.color >> 24).collect::<Vec<_>>());
    // With no page on nothing is drawn.
    while shown.step(false, 0.5) {}
    assert_eq!(shown.draw().count, 0);
}

/// The console's file of the game, as it stands.
fn game() -> String {
    std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../runtime/ee/game.cpp")).unwrap()
}

/// 48.2, the console's own lines: as they stand in `runtime/ee/game.cpp`, not in a copy (the build writes them into `src/console_pages.cpp`),
/// over fakes of the console with its own reading of the pad, whose clock goes while a picture is made and until it is seen. Each page stands
/// its own time at 30 pictures a second and at 25, with pictures that come late; a button held from the title counts for nothing, and one
/// pressed after a second ends its page a third of a second later; a disc without pages asks for no picture and for no time; and the lines
/// are asked for by New game alone, with a film on the disc and without one, and come before the film.
#[test]
fn the_console_shows_the_pages_by_its_clock_after_new_game_only() {
    use playcheck::console;
    const CROSS: u16 = 1; // as runtime/play/input.h
    const START: u16 = 16384;
    let _alone = playcheck::playing::the_pad::alone(); // the pad is one for all tests
    let (letters, _) = style_with(&OF_THE_DISC);
    // What a showing must be: the pages gone when the clock says (`ends`: where each ends), at the latest `slack` pictures after it, for an
    // end is seen at the next picture and a press at the next too; each seen at its whole light, the first picture black alone, and the lines
    // no longer asking when they are done. Says how many pictures were asked for.
    let right = |what: &str, shown: &console::Shown, ends: [f32; 3], pal: bool, slack: f32| {
        let one = console::picture(pal);
        let at = |p: &console::Picture| console::seconds(p.at);
        let t = console::seconds(shown.went_on);
        assert!(t > ends[2] - 0.01 && t <= ends[2] + slack * one + 0.01, "{what}: the pages went on at {t} s, and not near {} s", ends[2]);
        assert!(!shown.still_wanted, "{what}: the lines still ask for the pages");
        assert!(matches!(shown.pictures.first(), Some(p) if p.quads == 1 && p.cover == 0), "{what}: the first picture is {:?}", shown.pictures.first());
        let mut from = 0.0;
        for (i, &end) in ends.iter().enumerate() {
            let whole = shown.pictures.iter().filter(|p| at(p) > from + 0.31 && at(p) < end - 0.31 && p.quads > 1 && p.cover == 0x80).count();
            assert!(whole > 0, "{what}: page {i} was never seen at its whole light");
            from = end;
        }
        assert!(shown.pictures.iter().all(|p| at(p) < t), "{what}: a picture was asked for at {:?} s, and the loop went on at {t} s", shown.pictures.last());
        shown.pictures.len()
    };
    // By the clock, whoever presses nothing: at both rates, with pictures that come late and without.
    for pal in [false, true] {
        let one = console::picture(pal);
        for late in [false, true] {
            let shown = console::show(&letters, true, &[], late, pal);
            let pictures = right(&format!("{}{}", if pal { "PAL" } else { "NTSC" }, if late { ", late" } else { "" }), &shown, [2.5, 7.5, 11.0], pal, 2.0);
            if !late {
                assert!((pictures as f32 - 11.0 / one).abs() <= 3.0, "{pictures} pictures for 11 s of {one} s");
            }
        }
    }
    // A button held from the title and never let go counts for nothing; nor does a tap in the first second of a page.
    for button in [CROSS, START] {
        let shown = console::show(&letters, true, &[(0, button)], false, false);
        right("held from the title", &shown, [2.5, 7.5, 11.0], false, 2.0);
        let shown = console::show(&letters, true, &[(0, button), (console::cycles(0.5), 0), (console::cycles(0.6), button), (console::cycles(0.7), 0)], false, false);
        right("let go, and a tap at 0.6 s", &shown, [2.5, 7.5, 11.0], false, 2.0);
    }
    // Pressed once the page has stood a second: it goes out from there, and those after it keep their own times.
    for (pressed, ends) in [(1.0f32, [1.3f32, 6.3, 9.8]), (8.5, [2.5, 7.5, 8.8])] {
        let shown = console::show(&letters, true, &[(console::cycles(pressed), CROSS)], false, false);
        right(&format!("pressed at {pressed} s"), &shown, ends, false, 3.0);
    }
    // A disc without pages: nothing is asked for, and no time goes. Nor when nobody chose New game.
    let (plain, _) = font();
    for (disc, wanted, what) in [(&plain, true, "a disc without pages"), (&letters, false, "Continue or Load")] {
        let shown = console::show(disc, wanted, &[(0, CROSS)], false, false);
        assert!(shown.pictures.is_empty() && shown.went_on == 0 && !shown.still_wanted, "{what}: {:?}", shown);
        assert_eq!(shown.fell_through, 1, "{what}: must fall through to frame body / film without `continue;` (#218.2)");
    }
    // #218.1: with pages too, turn 0 must fall straight through to `if (want_film)` without bouncing back through `game.travels`/`play_step`.
    let with_pages = console::show(&letters, true, &[], false, false);
    assert_eq!(with_pages.fell_through, 1, "pages block must fall straight through to `if (want_film)` (#218.1)");
    // Where the lines stand: New game alone asks for the pages, in `chosen`, and they come after the choice and before the film.
    let game = game();
    assert_eq!(game.matches("want_pages = true").count(), 1, "New game alone asks for the pages");
    let new_game = game.split_once("void chosen(Choice c) {").unwrap().1.split_once("case Choice::NEW_GAME:").unwrap().1;
    assert!(new_game.split_once("case Choice::").unwrap().0.contains("want_pages = true;"), "it is New game that asks for them");
    // With a film on the disc and without one. The asking is the arm's own: within no braces of the arm, and not under an `if`, where
    // the film's would keep the pages from a disc that has no film.
    let asked = new_game.split_once("case Choice::").unwrap().0;
    let (till, _) = asked.split_once("want_pages = true;").unwrap();
    assert!(
        till.matches('{').count() == 1 && !till.rsplit_once('\n').unwrap().1.contains("if"),
        "the pages are asked for with a film and without: not within the film's `if`\n{asked}"
    );
    let (before, pages) = game.split_once("const char *game_run(").unwrap().1.split_once("if (want_pages) {").unwrap();
    assert!(pages.contains("if (want_film) {"), "the film comes after the pages");
    assert!(before.contains("const Choice choice = menus_choice(game.menus);") && before.contains("chosen(choice);"), "the pages come after the choice");
}

#[test]
fn who_presses_nothing_gets_through_the_pages_by_the_clock() {
    // A disc with pages: who presses nothing, as the bot does once it has chosen New game on the title, sees each of them once at its full light,
    // and the last is gone when its time is over: eleven seconds after, give or take a picture.
    let (letters, _) = style_with(&OF_THE_DISC);
    let mut shown = Shown::new(&letters);
    let (mut t, mut full) = (0.0, [false; 3]);
    while shown.on() {
        shown.step(false, FRAME);
        t += FRAME;
        if shown.on() {
            full[shown.at()] |= shown.light() >= 1.0 - 1e-6;
        }
    }
    assert!((t - 11.0).abs() <= 2.0 * FRAME, "the pages took {t} s");
    assert!(full.iter().all(|&f| f), "each page at its full light: {full:?}");
    assert_eq!(shown.at(), 3);
    // Kilnlight's disc has none: nothing is shown, and nothing takes time.
    let (plain, _) = font();
    let mut none = Shown::new(&plain);
    assert!(!none.on() && !none.step(true, FRAME) && none.light() == 0.0 && none.at() == 0);
    assert_eq!(none.draw().count, 0, "nothing is drawn");
}
