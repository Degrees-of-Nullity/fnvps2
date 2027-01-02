//! The menus' laws (docs/invariants.md, 9), on a story of our own. `pictures` writes every page into `build/menus`.

mod content;
mod making;
mod pages;
mod quick;
mod paint;
mod talking;
mod title;
mod truth;

use content::{crowded, full, with_a_counting_drug, with_a_drug, with_a_task, with_skilled_aids, with_a_use_for_bread, with_splints, with_weapons, Full};
use playcheck::menus::{button::*, Aim, AimPart, Game, Hud, Mark, Of, Page, Quad, Quads, MOST_QUADS, PAGES, PLAIN};
use playcheck::Aligned;
use story::small::id;
use std::collections::BTreeMap;
use std::ffi::CStr;

const FRAME: f32 = 1.0 / 30.0;

// CardNews (runtime/play/keeper.h) and Choice (menu.h), those that are used here.
const SAVING: i32 = 2;
const LOADING: i32 = 3;
const FORMATTING: i32 = 4;
const READY: i32 = 5;
const LISTED: i32 = 6;
const SAVED: i32 = 7;
const NO_CARD: i32 = 9;
const NOT_FORMATTED: i32 = 11;
const EMPTY: i32 = 12;
const FULL: i32 = 13;
const GONE: i32 = 16;
const SAVE: i32 = 3;
const LOAD: i32 = 4;
const SEE_CARD: i32 = 6;
const SEE_SAVES: i32 = 7;
const FORMAT: i32 = 8;
/// `Ask`: the page of the options lies over the page.
const OPTIONS: i32 = 1;

struct Random(u32);
impl Random {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    fn below(&mut self, n: u32) -> u32 {
        self.next() % n
    }
    fn one<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.below(of.len() as u32) as usize]
    }
}

/// Kilnlight's style, or that in the file `STYLE`. Aligned, and as bytes.
fn font() -> (Aligned, Vec<u8>) {
    let bytes = std::env::var("STYLE").map_or_else(|_| roomtool::style::ours_with(&full().things).write().unwrap(), |f| std::fs::read(f).unwrap());
    (Aligned::new(&bytes), bytes)
}

/// With a picture for each attribute and skill as well, as the game has them.
fn font_with_values() -> (Aligned, Vec<u8>) {
    let mut things = full().things;
    things.extend((0..64).map(|v| (0xfffe_0000 | v, 6)));
    let bytes = roomtool::style::ours_with(&things).write().unwrap();
    (Aligned::new(&bytes), bytes)
}

/// Where the style's pieces lie in the sheet: x, y, width, height, in the order of `StylePart`.
fn pieces(style: &[u8]) -> Vec<[u16; 4]> {
    let u = |at: usize| u32::from_le_bytes(style[at..at + 4].try_into().unwrap()) as usize;
    (u(24)..u(44)).step_by(8).map(|p| std::array::from_fn(|k| u16::from_le_bytes([style[p + 2 * k], style[p + 2 * k + 1]]))).collect()
}

/// What `within` found on every page so far, for the numbers of the law: the most quads.
static MOST: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

/// Every quad lies on the picture. What does not cover its whole width keeps 5% from the edges, and words 7.5%. Nothing is one line high. At most
/// 1,200 quads, from the menus' textures only, and a picture is drawn only if it is sent. No panel lies over letters that came before it.
fn within(q: &Quads, style: &[u8], what: &str) {
    MOST.fetch_max(q.count, std::sync::atomic::Ordering::Relaxed);
    assert!(q.count <= 1200, "{what}: {} quads", q.count);
    sound(q, style, what);
}
/// The same however many there are.
fn sound(q: &Quads, style: &[u8], what: &str) {
    assert!((q.count as usize) < MOST_QUADS, "{what}: the list is full");
    let pieces = pieces(style);
    let mut letters: Vec<[i32; 4]> = vec![];
    let shown: Vec<[i32; 4]> = q.list[..q.count as usize].iter().filter(|p| p.texture == 2).map(|p| [p.x, p.y, p.x + p.width, p.y + p.height].map(i32::from)).collect();
    for (i, q1) in q.list[..q.count as usize].iter().enumerate() {
        let natural = q1.width == 0 && q1.height == 0;
        let (w, h) = if natural { (i32::from(q1.across) * 5 / 4, i32::from(q1.down)) } else { (i32::from(q1.width), i32::from(q1.height)) };
        let (x, y) = (i32::from(q1.x), i32::from(q1.y));
        let what = || format!("{what}, quad {i}: {q1:?}");
        assert!(q1.texture == PLAIN || q1.texture < 5, "{}", what());
        assert!(q1.texture != 2 || !q.picture.is_null(), "a picture that is not sent. {}", what());
        assert!(h >= 2 && w >= 2, "thinner than two lines. {}", what());
        assert!(x >= 0 && y >= 0 && x + w <= 640 && y + h <= 448, "outside. {}", what());
        let inside = |p: &[u16; 4]| q1.u >= p[0] && q1.v >= p[1] && q1.u + q1.across <= p[0] + p[2] && q1.v + q1.down <= p[1] + p[3];
        let part = if q1.texture == 0 { pieces.iter().position(inside) } else { None };
        // The whole picture or a bar over all of its width, and the red at its edges.
        let edge = (x == 0 && w == 640) || (part.is_some_and(|p| p < 4) && h == 448);
        assert!(edge || (x >= 32 && y >= 22 && x + w <= 608 && y + h <= 426), "too near to the edge. {}", what());
        if q1.texture < 2 && part.is_none() {
            assert!(x >= 45 && y >= 32 && x + w <= 594 && y + h <= 416, "a word too near to the edge. {}", what());
            let (cx, cy) = (x + w / 2, y + h / 2);
            let before = &letters[..letters.len().saturating_sub(1)]; // the next letter of a word may come as near as it likes
            let under = before.iter().find(|l| l[0] < cx && l[2] > cx && l[1] < cy && l[3] > cy && w > 6);
            assert!(under.is_none(), "a word over another at {under:?}. {}", what());
            assert!(shown.iter().all(|p| p[0] >= cx || p[2] <= cx || p[1] >= cy || p[3] <= cy), "a word over the picture of a thing. {}", what());
            letters.push([x, y, x + w, y + h]);
        } else if q1.texture == PLAIN && q1.color >> 24 >= 0x30 && (w, h) != (640, 448) {
            // The place of a letter has two empty rows above and below it.
            let under = letters.iter().find(|l| l[0] < x + w && l[2] > x && l[1] + 2 < y + h && l[3] - 2 > y);
            assert!(under.is_none(), "over a letter at {under:?}. {}", what());
        }
    }
}

/// Each writing: where it begins, on what line, and what it says, in the order in which it was written.
fn writings(q: &Quads, style: &[u8]) -> Vec<(i32, i32, String)> {
    let u = |at: usize| u32::from_le_bytes(style[at..at + 4].try_into().unwrap()) as usize;
    let font = u(8);
    let mut glyphs = BTreeMap::new();
    for size in 0..u(font + 8) {
        let first = font + u(font + u(font + 12) + 16 * size + 8);
        for (c, g) in (32u8..=255).zip(style[first..].chunks(8)) {
            glyphs.entry((u16::from_le_bytes([g[0], g[1]]), g[2])).or_insert((c, i32::from(g[6] as i8)));
        }
    }
    let (mut all, mut end) = (Vec::<(i32, i32, String)>::new(), (0, 0));
    for q in q.list[..q.count as usize].iter().filter(|q| q.texture < 2) {
        let Some(&(c, top)) = glyphs.get(&(q.u, q.v as u8)) else { continue };
        let (x, line) = (i32::from(q.x), i32::from(q.y) - top);
        match all.last_mut().filter(|_| line == end.1 && (end.0 - 3..end.0 + 10).contains(&x)) {
            Some(word) => {
                if x > end.0 + 2 { word.2.push(' ') }
                word.2.push(char::from(c));
            }
            None => all.push((x, line, char::from(c).to_string())),
        }
        end = (x + i32::from(q.across) * 5 / 4, line);
    }
    all
}

/// What is written there, each writing for itself, in the order in which it was written.
fn read(q: &Quads, style: &[u8]) -> Vec<String> {
    writings(q, style).into_iter().map(|w| w.2).collect()
}

/// The page is left by what its hints say, from wherever it stands. False: it is still there.
fn leave(g: &mut Game) -> bool {
    let before = g.page();
    g.card(0); // while a card is read the page waits for it (9.9)
    g.frame(0, 0, [0.0; 2], FRAME); // one that has just come hears no button in its first frame
    // The story may want the same page again right after.
    let mut closed = false;
    let mut steps = |g: &mut Game, buttons: &[u16]| {
        for &b in buttons {
            if g.page() == before && !closed { g.ready() }
            if g.page() == before && !closed {
                for (held, pressed) in [(b, b), (0, 0)] {
                    g.frame(held, pressed, [0.0; 2], FRAME);
                    closed |= g.get(Of::Closed) > 0;
                }
            }
        }
    };
    match before {
        Page::None => return true,
        Page::Title => {
            if g.get(Of::Asks) == OPTIONS {
                steps(g, &[CIRCLE]); // the page of the options lies over it (49.1)
            }
            for _ in 0..g.get(Of::At) {
                steps(g, &[UP]);
            }
            steps(g, &[CROSS]);
        }
        Page::Pause => steps(g, &[START]),
        Page::Book | Page::Container | Page::Trade => steps(g, &[CIRCLE, CIRCLE]), // the first may answer a question
        Page::Learn | Page::Perks | Page::Recipes | Page::Lock | Page::Ending | Page::Hack | Page::Rest => steps(g, &[CIRCLE]),
        Page::Talk => unreachable!("a talk is left by its answers"),
        Page::Aim => unreachable!("aiming.cpp opens and closes it, not the menus: tests/aimed.rs"),
        Page::Box => {
            for _ in 0..60 {
                g.ready();
                let visit = g.get(Of::Visit);
                g.press(CROSS);
                if g.page() != before || g.get(Of::Visit) != visit {
                    return true;
                }
            }
        }
        Page::Name => {
            // Dismiss any start-over prompt first; if it has no letter, move up and write one.
            if g.get(Of::Asks) == 7 { steps(g, &[CIRCLE]) }
            steps(g, &[START, CROSS, START, CROSS, UP, CROSS, START, CROSS, UP, CROSS, START, CROSS, UP, CROSS, START, CROSS]);
        }
        Page::Looks | Page::Traits => {
            if g.get(Of::Asks) == 7 { steps(g, &[CIRCLE]) }
            steps(g, &[START, START, CROSS]); // the page may have asked already
        }
        Page::Attributes => {
            if g.get(Of::Asks) == 7 { steps(g, &[CIRCLE]) }
            for _ in 0..7 {
                for _ in 0..10 {
                    g.press(RIGHT);
                }
                g.press(DOWN);
            }
            steps(g, &[START, CROSS]);
        }
        Page::Skills => {
            if g.get(Of::Asks) == 7 { steps(g, &[CIRCLE]) }
            for i in 0..29 {
                steps(g, if i % 2 == 0 { &[START] } else { &[CROSS] });
                if g.get(Of::Asks) == ASKS { steps(g, &[CROSS]) }
                if i % 2 == 0 && i > 0 { steps(g, &[DOWN]) }
            }
        }
    }
    closed || g.page() != before
}

/// `Menus::ask` while a page that comes once asks whether to keep it.
const ASKS: i32 = 4;
/// START, and yes.
fn keep(g: &mut Game) {
    g.press(START);
    if g.get(Of::Asks) == ASKS { g.press(CROSS) }
}

/// What has been made must be a character.
fn valid(g: &Game, f: &Full) {
    let sum: f32 = (5..12).map(|v| g.value(f.me, v)).sum();
    assert!((5..12).all(|v| (1.0..=10.0).contains(&g.value(f.me, v))), "attributes");
    assert!(sum >= 35.0, "{sum}");
}

fn start<'a>(file: &'a Aligned, f: &Full) -> Game<'a> {
    let mut g = Game::new(file).unwrap();
    g.enter(f.hall);
    g.frame(0, 0, [0.0; 2], FRAME);
    g
}

#[test]
fn attributes_must_add_up() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let mut g = start(&file, &f);
    g.run(f.attributes);
    g.wait(0.1);
    assert_eq!(g.page(), Page::Attributes);
    g.press(START);
    assert_eq!((g.page(), g.get(Of::Menu)), (Page::Attributes, 1074), "five points are left");
    // Back: 5 to 10 takes them all; nothing more goes in, and nobody gets above 10.
    for _ in 0..8 {
        g.press(RIGHT);
    }
    g.press(DOWN);
    g.press(RIGHT);
    keep(&mut g);
    assert_eq!((g.page(), g.get(Of::Menu)), (Page::None, 0));
    assert_eq!((5..12).map(|v| g.value(f.me, v) as i32).collect::<Vec<_>>(), [10, 5, 5, 5, 5, 5, 5]);
    // Asked again with everything given: may be left at once, or changed.
    g.run(f.attributes);
    g.wait(0.1);
    for _ in 0..12 {
        g.press(LEFT);
    }
    for _ in 0..6 {
        g.press(DOWN);
        for _ in 0..12 {
            g.press(RIGHT);
        }
    }
    keep(&mut g);
    let now: Vec<_> = (5..12).map(|v| g.value(f.me, v) as i32).collect();
    assert_eq!((now[0], now.iter().sum::<i32>(), g.page()), (1, 40, Page::None));
}

#[test]
fn a_name_is_written_with_the_controller() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let mut g = start(&file, &f);
    g.run(f.name);
    g.wait(0.1);
    g.press(SQUARE); // the one that is offered
    g.press(START);
    assert_eq!(g.page(), Page::Name, "it has no letter");
    // To the K below A, then I; after the first letter they are small.
    g.press(DOWN);
    g.press(CROSS);
    g.press(UP);
    (0..8).for_each(|_| g.press(RIGHT));
    g.press(CROSS);
    // Space, twice: only one is kept; it goes at the end.
    g.press(UP);
    (0..KEYS_BACK).for_each(|_| g.press(LEFT));
    g.press(CROSS);
    g.press(CROSS);
    keep(&mut g);
    assert_eq!((g.page(), g.name()), (Page::None, b"Ki".to_vec()));
    // Again: what is there can be rubbed out, but not left empty.
    g.run(f.name);
    g.wait(0.1);
    g.press(SQUARE);
    g.press(SQUARE);
    g.press(SQUARE);
    g.press(START);
    assert_eq!((g.page(), g.name()), (Page::Name, b"Ki".to_vec()));
    assert!(leave(&mut g));
    assert_eq!(g.name().len(), 1);
}
/// From key 8 of 10 to key 3 of 4 when going down to the wide keys; from there to the first.
const KEYS_BACK: usize = 3;

#[test]
fn looks_skills_and_traits() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let mut g = start(&file, &f);
    g.run(f.looks);
    g.wait(0.1);
    g.press(RIGHT);
    g.press(DOWN);
    keep(&mut g);
    assert_eq!((g.get(Of::Female), g.get(Of::Race)), (1, f.races[2] as i32));
    g.run(f.skills);
    g.wait(0.1);
    g.press(CROSS);
    g.press(START);
    assert_eq!(g.page(), Page::Skills, "one of three");
    let plain = g.value(f.me, 35);
    for _ in 0..3 {
        g.press(DOWN);
        g.press(CROSS);
    }
    keep(&mut g);
    assert_eq!((g.page(), g.tags()), (Page::None, [32, 34, 35, 0]));
    assert_eq!(g.value(f.me, 35), plain + 15.0);
    g.run(f.traits_menu);
    g.wait(0.1);
    assert_eq!(g.get(Of::Listed), 4, "one is not for this player");
    for _ in 0..4 {
        g.press(CROSS);
        g.press(DOWN);
    }
    keep(&mut g);
    assert_eq!(f.traits.iter().map(|&t| g.perk(t)).collect::<Vec<_>>(), [true, true, false, false, false]);
    assert_eq!(g.value(f.me, 5), 6.0, "with its effect");
    // Taken away again, with the effect.
    g.run(f.traits_menu);
    g.wait(0.1);
    g.press(CROSS);
    keep(&mut g);
    assert_eq!((g.perk(f.traits[0]), g.value(f.me, 5)), (false, 5.0));
}

/// Attributes and skills are asked for under one number, traits and the name wait behind them.
#[test]
fn pages_that_wait_for_each_other_all_come() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let mut g = start(&file, &f);
    g.run(f.all_again);
    g.wait(0.1);
    let mut seen = vec![];
    while g.page() != Page::None {
        seen.push(g.page());
        assert!(leave(&mut g), "{seen:?}");
    }
    assert_eq!(seen, [Page::Attributes, Page::Skills, Page::Traits, Page::Name]);
    assert_eq!((5..12).map(|v| g.value(f.me, v) as i32).sum::<i32>(), 42);
    assert!(g.tags().iter().all(|&t| t > 0));
}

#[test]
fn a_talk_from_greeting_to_goodbye() {
    let f = full();
    let (file, (letters, _)) = (Aligned::new(&f.bytes), font());
    let mut g = start(&file, &f);
    assert!(g.talk_to(f.potter, f.tale));
    // The long tale is read in parts; CROSS goes to the next, and the last one leads on.
    let mut parts = vec![];
    for _ in 0..40 {
        g.frame(0, 0, [0.0; 2], FRAME);
        g.draw(&letters, &Hud::default());
        parts.push(g.get(Of::Part));
        if g.get(Of::Lines) == 1 {
            break;
        }
        g.press(CROSS);
    }
    parts.dedup();
    assert!(parts.len() > 3 && parts[..parts.len() - 1].windows(2).all(|p| p[1] == p[0] + 1) && parts.last() == Some(&0), "{parts:?}");
    // Left alone it goes through all of its parts by itself, too.
    let mut g = start(&file, &f);
    g.talk_to(f.potter, f.tale);
    let mut most = 0;
    for _ in 0..30 * 60 {
        g.frame(0, 0, [0.0; 2], FRAME);
        g.draw(&letters, &Hud::default());
        most = most.max(g.get(Of::Part));
    }
    assert_eq!(most + 2, parts.len() as i32);
    // Many answers: the last one can be reached from the first by going up.
    let mut g = start(&file, &f);
    g.talk_to(f.potter, f.tales);
    g.wait(3.0);
    assert_eq!((g.get(Of::Speaking), g.get(Of::Answers), g.get(Of::Choosing)), (0, 14, 1));
    g.press(UP);
    assert_eq!(g.get(Of::At), 13);
    g.frame(CROSS, CROSS, [0.0; 2], FRAME);
    assert_eq!((g.get(Of::Chosen), g.get(Of::Speaking)), (1, 1));
}

/// Who hammers on CROSS through the lines does not choose an answer with the press that ended the line, nor right after it.
#[test]
fn hurrying_does_not_choose() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let mut g = start(&file, &f);
    g.talk_to(f.potter, f.tales);
    let mut came = None;
    for i in 0..60 {
        let down = if i % 2 == 0 { CROSS } else { 0 };
        g.frame(down, down, [0.0; 2], FRAME);
        if g.get(Of::Choosing) != 0 && came.is_none() {
            came = Some(i);
        }
        if g.get(Of::Chosen) > 0 {
            assert!(i - came.unwrap() >= 9, "{came:?} {i}");
            return;
        }
    }
    panic!("never chosen");
}

#[test]
fn boxes_and_their_buttons() {
    let f = full();
    let (file, (letters, _)) = (Aligned::new(&f.bytes), font());
    let mut g = start(&file, &f);
    // Three at once, shown one after the other, each closed by one press of its own.
    for i in [2, 4, 8] {
        g.run(f.messages[i]);
    }
    g.wait(0.4);
    assert_eq!((g.page(), g.get(Of::Boxes)), (Page::Box, 3));
    g.press(CROSS);
    assert_eq!(g.get(Of::Boxes), 2);
    g.frame(CROSS, CROSS, [0.0; 2], FRAME);
    assert_eq!(g.get(Of::Boxes), 2, "too soon after it came");
    // The third button may not be pressed: the fourth has its own number all the same.
    g.wait(0.3);
    g.press(DOWN);
    g.press(DOWN);
    g.frame(CROSS, CROSS, [0.0; 2], FRAME);
    assert_eq!(g.get(Of::Pressed), 3);
    g.wait(0.4);
    assert_eq!(g.get(Of::Boxes), 1);
    g.press(CROSS);
    assert_eq!((g.page(), g.get(Of::Boxes)), (Page::None, 0));
    // A long text without buttons: CROSS reads on before it closes.
    g.run(f.messages[3]);
    let mut presses = 0;
    g.wait(0.4);
    while g.page() == Page::Box {
        g.draw(&letters, &Hud::default());
        g.press(CROSS);
        presses += 1;
    }
    assert!((2..6).contains(&presses), "{presses}");
}

/// The kiln of the small story asks, and hears the answer although the box closes by itself.
#[test]
fn the_script_hears_which_button() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let g0 = story::small::small();
    let mut g = start(&file, &f);
    g.set_stage(g0.f(story::small::id::QUEST), 10);
    g.give(f.me, f.items[0], 3);
    g.activate(g0.f(story::small::id::KILN), f.me);
    g.wait(0.4);
    assert_eq!(g.page(), Page::Box);
    g.press(CROSS);
    g.wait(0.2);
    assert_eq!((g.page(), g.count(f.me, f.items[0])), (Page::None, 0), "it took the coal");
}

#[test]
fn a_chest_gives_and_takes() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let mut g = start(&file, &f);
    let pins = g.count(f.me, f.pin);
    g.give(f.me, f.pin, -pins);
    g.wait(20.0);
    g.activate(f.locked, f.me);
    g.wait(0.1);
    assert_eq!((g.page(), g.get(Of::Notes)), (Page::None, 1), "locked, and nothing to pick it with");
    g.activate(f.chest, f.me);
    g.wait(0.1);
    assert_eq!((g.page(), g.get(Of::Theirs), g.get(Of::Listed)), (Page::Container, 14, 14));
    let all: Vec<i32> = f.items.iter().map(|&i| g.count(f.chest, i)).collect();
    let both = |g: &Game| f.items.iter().map(|&i| g.count(f.chest, i) + g.count(f.me, i)).collect::<Vec<_>>();
    g.press(CROSS);
    assert_eq!((g.get(Of::Moved), both(&g)), (0, all.clone()));
    assert_eq!(f.items.iter().map(|&i| g.count(f.me, i)).sum::<i32>(), 1);
    g.press(TRIANGLE);
    assert_eq!((g.get(Of::Theirs), both(&g)), (0, all.clone()));
    assert_eq!(f.items.iter().map(|&i| g.count(f.me, i)).collect::<Vec<_>>(), all);
    g.press(RIGHT);
    g.press(SQUARE);
    assert_eq!((g.get(Of::Theirs), both(&g)), (1, all));
    g.press(CIRCLE);
    assert_eq!(g.page(), Page::None);
}

/// 26.4 with a chest: the new ones go first, and what is worn is as worn in it.
#[test]
fn a_worn_thing_goes_into_a_chest_last() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let mut g = start(&file, &f);
    let sling = f.items[1];
    let have = f.items.iter().chain(&[f.pin]).map(|&i| (i, g.count(f.me, i))).collect::<Vec<_>>();
    have.into_iter().for_each(|(i, n)| _ = g.give(f.me, i, -n));
    g.give(f.me, sling, 2);
    g.wear_out(f.me, sling, 30.0);
    g.activate(f.chest, f.me);
    g.wait(0.1);
    g.press(RIGHT);
    let left = |g: &Game| [f.me, f.chest].map(|w| (g.condition(w, sling) * 10.0).round());
    assert_eq!(left(&g), [7.0, 10.0]);
    g.press(CROSS);
    assert_eq!((left(&g), g.count(f.me, sling)), ([7.0, 10.0], 1), "a new one");
    g.press(CROSS);
    assert_eq!((left(&g), g.count(f.me, sling)), ([10.0, 7.0], 0));
}

/// 13.13 out of a chest: once for each time that something is taken, and not when it is put back.
#[test]
fn what_is_taken_out_of_a_chest_hears_of_it() {
    use story::small::{call, id, n, script, small};
    let mut s = small().s;
    let [me, shelf, slip, glaze, hall] = [id::ME, id::SHELF, id::SLIP, id::GLAZE, id::HALL].map(|i| s.form(i));
    let thanks = s.place(&call(n(), Some(me), "AddItem", &[glaze.into(), 1]));
    let hears = script(&mut s, 0, 0, &[(story::Event::OnAdd, me, thanks)]);
    let instance = s.instance(hears, slip);
    let i = s.items.iter().position(|i| i.form == slip).unwrap();
    s.items[i].instance = instance;
    let file = Aligned::new(&s.bytes());
    let mut g = Game::new(&file).unwrap();
    g.enter(hall);
    g.wait(20.0);
    for (who, what) in [(shelf, s.form(id::SAND)), (me, s.form(id::PIN))] {
        g.give(who, what, -9);
    }
    g.activate(shelf, me);
    g.wait(0.1);
    assert_eq!(g.page(), Page::Container);
    let seen = [&[CROSS][..], &[SQUARE], &[RIGHT, SQUARE, SQUARE], &[LEFT, TRIANGLE]].map(|buttons| {
        buttons.iter().for_each(|&b| g.press(b));
        (g.count(me, slip), g.count(me, glaze) + g.count(shelf, glaze))
    });
    assert_eq!(seen, [(1, 1), (4, 2), (0, 2), (4, 3)], "one, the rest, back again, everything");
}

/// 20.2, 20.3, 20.4: the lock opens only where it opens; a pin goes only when one breaks, and never below none; the page can be left at any time.
#[test]
fn a_lock_is_picked_or_not() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let mut r = Random(1717);
    let (mut opened, mut left, mut out) = (0, 0, 0);
    for round in 0..300 {
        let mut g = start(&file, &f);
        let had = 1 + r.below(4) as i32;
        let now = g.count(f.me, f.pin);
        g.give(f.me, f.pin, had - now);
        g.activate(f.locked, f.me);
        // The press that opened it is still held, and turns nothing.
        for _ in 0..60 {
            g.frame(CROSS, 0, [0.0; 2], FRAME);
        }
        assert_eq!((g.page(), g.get(Of::LockTurn), g.get(Of::LockPins)), (Page::Lock, 0, had));
        g.frame(0, 0, [0.0; 2], FRAME);
        let (knows, leaves) = (round % 3 == 0, r.below(150));
        let (mut broken, mut held, mut stick, mut since_break) = (0, 0, 0.0, false);
        for i in 0..2000 {
            if i == leaves && round % 3 == 1 {
                g.frame(CIRCLE, CIRCLE, [0.0; 2], FRAME);
                assert_eq!(g.page(), Page::None, "left with one press");
                left += 1;
                break;
            }
            if r.below(20) == 0 {
                (held, stick) = (if r.below(2) == 0 { CROSS } else { 0 }, r.below(21) as f32 / 10.0 - 1.0);
            }
            let off = g.get(Of::LockMiddle) - g.get(Of::LockPin);
            if knows {
                let near = off.abs() < g.get(Of::LockHalf) / 2;
                (held, stick) = if near { (CROSS, 0.0) } else { (0, if off > 0 { 0.4 } else { -0.4 }) };
            }
            let (health, phase, turn, notes) = (g.get(Of::LockHealth), g.get(Of::LockPhase), g.get(Of::LockTurn), g.get(Of::Notes));
            g.frame(held, 0, [stick, 0.0], FRAME);
            if g.page() != Page::Lock {
                break;
            }
            let (pins, broke) = (g.count(f.me, f.pin), phase == 0 && matches!(g.get(Of::LockPhase), 1 | 2));
            broken += i32::from(broke);
            assert!(!broke || g.get(Of::Notes) <= notes, "9.22, round {round}: a pin that breaks is not given away");
            since_break = held == CROSS && (since_break || broke);
            assert!(!since_break || phase != 0 || broke || g.get(Of::LockTurn) <= turn, "round {round}: the button that broke a pin is still held, and turns the next");
            assert!(!broke || (held == CROSS && health < 100 && turn < 9000), "round {round}: a new pin does not break at once");
            assert_eq!((pins, g.get(Of::LockPins)), (had - broken, had - broken), "round {round}: a pin for each break");
            assert!(pins >= 0);
            if g.get(Of::LockPhase) == 3 {
                assert!(off.abs() <= g.get(Of::LockHalf) + 1, "round {round}: it opened {off} beside the place");
            }
        }
        let (open, pins) = (g.get(Of::LockPhase) == 3, g.count(f.me, f.pin));
        g.wait(3.0);
        assert_eq!(g.page() == Page::Container, open, "round {round}: open, and then as if it had never been locked");
        assert!(!knows || (open && pins == had));
        opened += u32::from(open);
        out += u32::from(!open && pins == 0);
        g.press(CIRCLE);
        // What is open stays open; what is not asks for the next pin.
        g.activate(f.locked, f.me);
        g.wait(0.1);
        assert_eq!(g.page(), if open { Page::Container } else if pins > 0 { Page::Lock } else { Page::None });
        assert_eq!(g.get(Of::Faults), 0);
    }
    println!("{opened} opened, {left} left, {out} without a pin at the end");
    assert!(opened > 100 && left > 50 && out > 20);
}

#[test]
fn the_book_uses_wears_and_throws_away() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let mut g = start(&file, &f);
    let (sling, bread) = (f.items[1], f.items[5]);
    g.give(f.me, sling, 1);
    g.give(f.me, bread, 2);
    g.hurt(f.me, 50.0, f.potter);
    let health = g.value(f.me, 16);
    g.press(SELECT);
    assert_eq!(g.page(), Page::Book);
    g.press(R1);
    assert_eq!((g.get(Of::Tab), g.get(Of::Listed)), (1, 2));
    g.press(DOWN);
    g.press(CROSS);
    assert_eq!((g.count(f.me, bread), g.value(f.me, 16)), (1, health + 12.0));
    // Put down only after a second press; anything else keeps it.
    g.press(SQUARE);
    g.press(DOWN);
    assert_eq!((g.count(f.me, bread), g.get(Of::At)), (1, 1));
    g.press(SQUARE);
    g.press(SQUARE);
    assert_eq!((g.count(f.me, bread), g.get(Of::Listed), g.get(Of::At)), (0, 1, 0));
    g.press(CIRCLE);
    assert_eq!(g.page(), Page::None);
}

/// 21.21: the book and a chest say what one carries, and when it is too much.
#[test]
fn the_book_says_what_is_too_much() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let mut g = start(&file, &f);
    let page = |g: &Game| read(&g.draw(&letters, &Hud::default()), &bytes).join("|");
    let salt = f.items[13];
    let words = ["in all", "too much"];
    let says = |g: &Game| words.map(|w| page(g).contains(w));
    g.give(f.me, salt, 1);
    for (more, expected) in [(0, [true, false]), (5000, [false, true])] {
        g.give(f.me, salt, more);
        g.press(SELECT);
        while g.get(Of::Tab) != 1 {
            g.press(R1);
        }
        assert_eq!((g.get(Of::Tab), says(&g)), (1, expected), "{}", page(&g));
        g.press(CIRCLE);
        g.activate(f.chest, f.me);
        g.wait(0.1);
        assert_eq!((g.page(), says(&g)), (Page::Container, expected), "{}", page(&g));
        g.press(CIRCLE);
    }
}

/// 21.20: what a task needs is not put down, not put into a chest and not sold, neither one nor all; each time one sentence says so. It weighs nothing.
#[test]
fn what_a_task_needs_stays() {
    let f = with_a_task();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let mut g = start(&file, &f);
    let page = |g: &Game| read(&g.draw(&letters, &Hud::default()), &bytes).join("|");
    let (honey, salt) = (f.items[7], f.items[13]);
    let says = "It stays with you";
    g.give(f.me, honey, 3);
    g.quick().told = 3; // else the first time that the bag is open it says what R2 is for where the weight stands
    g.press(SELECT);
    g.press(R1);
    assert_eq!((g.get(Of::Tab), g.get(Of::Listed)), (1, 1));
    let words = page(&g);
    assert!(words.contains("Weight|none|") && words.contains("You carry 0 in all") && !words.contains(says), "{words}");
    for buttons in [[SQUARE, SQUARE], [SQUARE, TRIANGLE]] {
        buttons.iter().for_each(|&b| g.press(b));
        assert_eq!((g.count(f.me, honey), page(&g).contains(says)), (3, true), "{}", page(&g));
        g.wait(4.0);
        assert!(!page(&g).contains(says));
    }
    g.press(CIRCLE);
    // A chest gives it, and does not take it back.
    let inside = g.count(f.chest, honey);
    g.activate(f.chest, f.me);
    g.wait(0.1);
    assert_eq!(g.page(), Page::Container);
    g.press(RIGHT);
    for b in [CROSS, SQUARE] {
        g.press(b);
        assert_eq!((g.count(f.me, honey), g.count(f.chest, honey), page(&g).contains(says)), (3, inside, true));
        g.wait(4.0);
    }
    g.press(TRIANGLE);
    assert_eq!((g.count(f.me, honey), g.count(f.chest, honey), g.count(f.chest, salt)), (3 + inside, 0, 0));
    g.press(RIGHT);
    for _ in 0..40 {
        g.press(SQUARE); // everything back that goes
        g.press(DOWN);
    }
    assert_eq!((g.count(f.me, honey), g.count(f.chest, honey), g.count(f.me, salt)), (3 + inside, 0, 0));
    g.press(CIRCLE);
    // Nobody is offered it.
    g.run(f.trade);
    g.wait(0.1);
    assert_eq!(g.page(), Page::Trade);
    assert!(!page(&g).contains("Honey"), "{}", page(&g));
}

/// 21.20 on the player's disc, `FNVPS2_FILES`: every such thing, every way.
#[test]
fn what_a_task_needs_stays_on_the_disc() {
    let Some(folder) = std::env::var_os("FNVPS2_FILES").filter(|f| !f.is_empty()) else { return println!("skipped: FNVPS2_FILES is not set") };
    let mut b = std::fs::read(std::path::Path::new(&folder).join("STORY.DAT")).unwrap();
    b.truncate(u32::from_le_bytes(b[8..12].try_into().unwrap()) as usize); // a table for aimed fire may follow
    let word = |at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize;
    let half = |at: usize| u16::from_le_bytes([b[at], b[at + 1]]);
    // FORMS, ITEMS and PLACED of `story::Table`.
    let [forms, items, placed] = [4, 19, 22].map(|t| (word(16 + 8 * t), word(20 + 8 * t)));
    let form = |id: usize| (1..forms.1).find(|i| word(forms.0 + 8 * i) == id).unwrap() as u16;
    let needed: Vec<u16> = (0..items.1).map(|i| items.0 + 40 * i).filter(|at| half(at + 32) & story::NEEDED != 0).map(half).collect();
    let me = form(0x14);
    let chest = (0..placed.1).map(|i| placed.0 + 80 * i).find(|at| b[at + 10] == 6 && half(at + 8) & 8 == 0).unwrap();
    let file = Aligned::new(&b);
    let mut g = Game::new(&file).unwrap();
    g.enter(half(chest + 4));
    let chest = half(chest);
    println!("{} things, the chest {chest}", needed.len());
    assert!(!needed.is_empty(), "no thing on this disc is marked");
    for &f in &needed {
        g.wait(20.0);
        g.give(me, f, 2 - g.count(me, f));
        g.press(SELECT);
        while g.get(Of::Tab) != 1 {
            g.press(R1);
        }
        assert_eq!(g.page(), Page::Book);
        for _ in 0..40 {
            for b in [SQUARE, TRIANGLE, SQUARE, SQUARE, DOWN] {
                g.press(b);
            }
        }
        assert_eq!(g.count(me, f), 2, "the bag");
        g.press(CIRCLE);
        g.press(CIRCLE);
        g.activate(chest, me);
        g.wait(0.5);
        assert_eq!(g.page(), Page::Container);
        g.press(RIGHT);
        for _ in 0..40 {
            for b in [CROSS, SQUARE, DOWN] {
                g.press(b);
            }
        }
        assert_eq!((g.count(me, f), g.count(chest, f)), (2, 0), "the chest");
        g.press(CIRCLE);
        g.press(CIRCLE);
        assert_eq!(g.page(), Page::None);
        g.give(me, f, -2);
    }
}

/// 21.18: what a thing would do now and for how long, on its own page and at a chest; and on the page of who one is what works, how long still, and
/// what is higher or lower by it. 21.17: what would find no room cannot be taken.
#[test]
fn the_pages_say_what_works_and_for_how_long() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let mut g = start(&file, &f);
    let page = |g: &Game| read(&g.draw(&letters, &Hud::default()), &bytes).join("|");
    let (brandy, honey) = (f.items[6], f.items[7]);
    g.hurt(f.me, 90.0, f.potter);
    g.give(f.me, brandy, 40);
    g.press(SELECT);
    g.press(R1);
    let words = page(&g);
    for part in ["Heals|30|", "|Back|+2, 4 min|", "|Wits|-1, 90 s|"] {
        assert!(words.contains(part), "{part} in {words}");
    }
    assert!(!words.contains("no name"), "{words}");
    g.press(CROSS);
    g.press(CIRCLE);
    let told: Vec<String> = (0..31).map(|_| (page(&g), g.wait(1.0)).0).collect(); // 21.19: that one needs it now is said
    assert!(told.iter().any(|w| w.contains("You got|") && w.replace('|', " ").contains("Thinks of the brandy")), "{told:?}");
    g.press(SELECT);
    g.press(L1);
    let words = page(&g);
    for part in ["|Back|7|", "|Wits|4|", "|Luck|5|", "|Plum brandy|4 min|Thinks of the brandy"] {
        assert!(words.contains(part), "{part} in {words}");
    }
    assert_eq!((g.value(f.me, 5), g.value(f.me, 9)), (7.0, 4.0));
    // The widest row of an arrow is its lowest if it shows up. The first and the fifth of the attributes.
    let arrows = |g: &Game| g.draw(&letters, &Hud::default()).list.iter().filter(|q| q.texture == PLAIN && (q.width, q.height) == (16, 2)).map(|q| q.y).collect::<Vec<_>>();
    assert_eq!(arrows(&g), [74 + 8 + 6, 74 + 4 * 22 + 8]);
    g.press(CIRCLE);
    g.wait(150.0);
    g.press(SELECT);
    let words = page(&g);
    for part in ["|Back|7|", "|Wits|5|", "|Plum brandy|59 s"] {
        assert!(words.contains(part), "{part} in {words}");
    }
    g.press(CIRCLE);
    g.wait(60.0);
    g.press(SELECT);
    let words = page(&g);
    // 21.19: what one needs now stays.
    assert!(words.contains("|Back|5|") && words.contains("|Luck|4|") && words.contains("|Thinks of the brandy") && !words.contains("Plum brandy"), "{words}");
    assert_eq!(arrows(&g), [74 + 6 * 22 + 8]);
    g.press(CIRCLE);
    // At the chest, in one line.
    g.give(f.me, honey, 1);
    g.activate(f.chest, f.me);
    g.wait(0.1);
    let mut seen = String::new();
    for _ in 0..20 {
        let words = page(&g);
        if words.contains("Heals 18, 6 s") { seen = words }
        g.press(DOWN);
    }
    assert!(!seen.is_empty());
}

/// 21.5: something is said of every attribute and skill that one can choose, and of a trait when not all of it works.
#[test]
fn a_page_says_what_works() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let g = start(&file, &f);
    for v in (5..=11).chain(32..=45).filter(|v| *v != 33) {
        assert!(g.use_here(v, 0).ends_with('.') && !g.use_here(v, 0).contains("Here"), "{v}");
    }
    assert_eq!(g.use_here(0, f.traits[0]), "");
    assert!(g.use_here(0, f.traits[4]).contains("part"));
    assert!(g.use_here(0, f.nothing).contains("no effect"));
}

/// 9.47: a partial trait or perk names which part works in one plain English line.
#[test]
fn a_partial_trait_names_what_works() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let g = start(&file, &f);
    let line = g.use_here(0, f.traits[4]);
    assert!(line.contains("part") && line.contains("Wits") && line.len() <= 80 && line.ends_with('.'), "{line:?}");
}

/// 9.47: the journal page "You" names the player's chosen traits inside the safe area.
#[test]
fn the_you_page_names_chosen_traits() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let mut g = start(&file, &f);
    g.run(f.traits_menu);
    g.wait(0.1);
    g.press(CROSS);
    g.press(DOWN);
    g.press(CROSS);
    keep(&mut g);
    g.press(SELECT);
    let q = g.draw(&letters, &Hud::default());
    within(&q, &bytes, "book_me traits");
    let words = read(&q, &bytes).join("|");
    assert!(words.contains("Traits") && words.contains("Left-handed") && words.contains("Never cold"), "{words}");
}

/// 21.5: the skill that nobody uses is on neither page, though the file of this test names it.
#[test]
fn nobodys_skill_is_not_offered() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let mut g = start(&file, &f);
    g.award(210.0);
    g.wait(0.1);
    g.press(SELECT);
    g.press(TRIANGLE);
    assert_eq!((g.page(), g.get(Of::Listed)), (Page::Learn, 13));
    let mut g = start(&file, &f);
    g.run(f.skills);
    g.wait(0.1);
    assert_eq!((g.page(), g.get(Of::Listed)), (Page::Skills, 13));
}

#[test]
fn points_of_a_new_level_are_spent() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let mut g = start(&file, &f);
    g.award(210.0);
    g.wait(0.1);
    assert_eq!((g.get(Of::Level), g.get(Of::Points)), (2, 13));
    g.press(SELECT);
    g.press(TRIANGLE);
    assert_eq!(g.page(), Page::Learn);
    let before = g.value(f.me, 32);
    (0..20).for_each(|_| g.press(RIGHT));
    g.press(LEFT);
    g.press(CIRCLE);
    assert_eq!((g.page(), g.value(f.me, 32), g.get(Of::Points)), (Page::Book, before, 13), "later");
    g.press(TRIANGLE);
    (0..20).for_each(|_| g.press(RIGHT));
    g.press(LEFT);
    g.press(START);
    assert_eq!((g.page(), g.value(f.me, 32), g.get(Of::Points)), (Page::Perks, before + 12.0, 1), "and there is a perk to choose");
}

/// 21.7: what a perk adds to the attributes goes to one of them, none can be taken back for it, and the page for the skills after it asks
/// for as many as ever.
#[test]
fn an_attribute_grows_by_one() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let mut g = start(&file, &f);
    let all = |g: &Game| (5..12).map(|v| g.value(f.me, v) as i32).collect::<Vec<_>>();
    let before = all(&g);
    g.run(f.one_more);
    g.wait(0.1);
    assert_eq!((g.page(), g.get(Of::Menu), g.get(Of::Faults)), (Page::Attributes, 1074, 0));
    for button in [LEFT, LEFT, START] {
        g.press(button);
    }
    assert_eq!((g.page(), all(&g)), (Page::Attributes, before.clone()), "a point is left");
    for button in [DOWN, RIGHT, RIGHT, DOWN, RIGHT] {
        g.press(button);
    }
    keep(&mut g);
    let mut after = before;
    after[1] += 1;
    assert_eq!((g.page(), all(&g)), (Page::None, after.clone()));
    // What one page asked for is over with it: on the next one they can go down again.
    g.run(f.attributes);
    g.wait(0.1);
    for button in [LEFT, DOWN, DOWN].into_iter().chain([RIGHT; 5]) {
        g.press(button);
    }
    keep(&mut g);
    (after[0], after[2]) = (after[0] - 1, after[2] + 5);
    assert_eq!((g.page(), all(&g)), (Page::None, after));
    g.run(f.skills);
    g.wait(0.1);
    g.press(CROSS);
    g.press(START);
    assert_eq!(g.page(), Page::Skills, "one of three");
    // Asked for in the usual way, the points can be moved about again.
    let mut g = start(&file, &f);
    g.run(f.attributes);
    g.wait(0.1);
    for button in [LEFT, DOWN].into_iter().chain([RIGHT; 6]).chain([DOWN, RIGHT]) {
        g.press(button);
    }
    keep(&mut g);
    assert_eq!((g.page(), g.value(f.me, 5)), (Page::None, 4.0));
}

/// 21.7: a perk of a new level waits until one is chosen; one press alone takes none; each rank once, then no page is offered any more.
#[test]
fn a_perk_of_a_new_level_is_chosen() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let mut g = start(&file, &f);
    g.press(SELECT);
    g.press(TRIANGLE);
    assert_eq!(g.page(), Page::Book, "nothing to choose at level 1");
    g.press(CIRCLE);
    g.award(210.0);
    g.wait(0.1);
    assert_eq!((g.get(Of::Level), g.get(Of::Choices)), (2, 1));
    g.press(SELECT);
    g.press(TRIANGLE);
    g.press(START);
    assert_eq!((g.page(), g.get(Of::Listed), g.get(Of::Points)), (Page::Perks, 1, 13), "the points can wait, too");
    let quick = g.value(f.me, 10);
    g.press(START);
    assert_eq!(g.page(), Page::Perks, "none is chosen");
    g.press(CROSS);
    g.press(CIRCLE);
    assert_eq!((g.page(), g.get(Of::Choices), g.perk(f.learned[0])), (Page::Book, 1, false), "later");
    g.press(TRIANGLE);
    g.press(START);
    g.press(CROSS);
    assert!(!g.perk(f.learned[0]));
    g.press(START);
    assert_eq!((g.page(), g.get(Of::Choices), g.perk(f.learned[0]), g.value(f.me, 10)), (Page::Book, 0, true, quick + 1.0));
    g.press(TRIANGLE);
    g.press(START);
    assert_eq!(g.page(), Page::Book, "no other choice");
    // The next one is its second rank, in place of the first, and nothing is left for a third.
    for (level, more, page) in [(4, 2.0, Page::Perks), (6, 5.0, Page::Perks), (8, 5.0, Page::Book)] {
        while g.get(Of::Level) < level { g.award(200.0); }
        g.press(TRIANGLE);
        g.press(START);
        assert_eq!(g.page(), page, "level {level}");
        if page == Page::Perks {
            g.press(CROSS);
            g.press(START);
        }
        assert_eq!((g.page(), g.value(f.me, 10)), (Page::Book, quick + more), "level {level}");
    }
    assert_eq!(f.learned.iter().map(|&p| g.perk(p)).collect::<Vec<_>>(), [true, true, true]);
}

#[test]
fn title_and_pause() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let mut g = start(&file, &f);
    g.open(Page::Title, 0);
    assert_eq!(g.frame(0, 0, [0.0; 2], FRAME), (true, true));
    g.press(DOWN);
    g.press(CROSS);
    assert_eq!((g.page(), g.choice()), (Page::Title, 0), "there is no game to go on with");
    g.press(UP);
    g.press(CROSS);
    assert_eq!((g.page(), g.choice(), g.choice()), (Page::None, 1, 0));
    g.press(START);
    assert_eq!(g.page(), Page::Pause);
    g.press(DOWN);
    g.press(CROSS);
    (0..9).for_each(|_| g.press(RIGHT));
    assert_eq!(g.get(Of::Turning), 10);
    g.press(CIRCLE);
    // Leaving asks first.
    g.press(UP);
    g.press(UP);
    g.press(CROSS);
    g.press(CROSS);
    assert_eq!((g.page(), g.choice()), (Page::Pause, 0));
    g.press(CROSS);
    g.press(DOWN);
    g.press(CROSS);
    assert_eq!((g.page(), g.choice()), (Page::Title, 5));
}

/// 9.9: saving goes on behind the page, loading holds it; while a card is at work nothing else of the kind can be chosen, and what
/// came of it is said and goes away again.
#[test]
fn saving_and_loading() {
    const NOTHING: i32 = 0;
    let f = full();
    let (file, (letters, _)) = (Aligned::new(&f.bytes), font());
    let quads = |g: &Game| g.draw(&letters, &Hud::default()).count;
    let mut g = start(&file, &f);
    let row = |g: &mut Game, n: usize| {
        g.press(START);
        assert_eq!(g.page(), Page::Pause);
        (0..n).for_each(|_| g.press(DOWN));
        g.press(CROSS);
    };
    // Where it is not allowed, it is refused; where it is, the page stays.
    row(&mut g, 2);
    assert_eq!((g.page(), g.choice()), (Page::Pause, 0));
    g.offers(true, true);
    g.press(CROSS);
    assert_eq!((g.page(), g.choice()), (Page::Pause, SEE_CARD));
    for b in [START, CIRCLE, CROSS, DOWN, CROSS] {
        g.press(b);
        assert_eq!((g.page(), g.choice()), (Page::Pause, 0), "gone while it looks");
    }
    // 12.23: then it is shown what the save replaces, and only a new press agrees.
    g.cards(READY, 0, 1, 0, &[[4, 0, 0, 5, 60, 1, 0], [4, 0, 1, 4, 50, 1, 0]], c"Ansa");
    g.frame(CROSS, CROSS, [0.0; 2], FRAME);
    assert_eq!(g.choice(), 0, "nobody has seen it yet");
    g.press(CROSS);
    assert_eq!((g.page(), g.choice()), (Page::Pause, SAVE));
    // While it saves: neither save, load nor leave. But one can go on walking.
    g.card(NOTHING);
    let bare = quads(&g);
    g.card(SAVING);
    assert!(quads(&g) > bare, "nothing says that it saves");
    for row in 2..5 {
        g.press(CROSS); // "not possible now"
        let before = quads(&g);
        for _ in 0..2 {
            g.press(CROSS);
            assert_eq!((g.page(), g.choice(), quads(&g)), (Page::Pause, 0, before), "row {row} asks or does something");
        }
        g.press(DOWN);
    }
    g.press(START);
    assert_eq!(g.page(), Page::None);
    for _ in 0..40 {
        g.wait(0.5);
        quads(&g); // a note that nobody has drawn does not go
    }
    let without = {
        let mut c = g.copy();
        c.card(NOTHING);
        quads(&c)
    };
    assert!(quads(&g) > without, "it still saves, and nothing says so");
    g.card(SAVED);
    g.wait(5.5);
    assert!(quads(&g) > without, "saved, and nobody has seen it");
    g.wait(1.0);
    assert_eq!(quads(&g), without, "said for ever");
    // Loading asks first, as the game that is there is lost by it.
    let saves = [[4, 0, 0, 5, 60, 1, 0], [4, 1, 1, 4, 50, 1, 0]];
    row(&mut g, 3);
    assert_eq!((g.page(), g.choice()), (Page::Pause, SEE_SAVES));
    g.cards(LISTED, 0, 0, 0, &saves, c"Ansa");
    g.press(CIRCLE);
    g.press(CIRCLE);
    assert_eq!((g.page(), g.choice()), (Page::None, 0), "back, and back");
    // The one that is chosen: `Of::Pick` says which.
    for which in 0..3 {
        row(&mut g, 3);
        assert_eq!(g.choice(), SEE_SAVES);
        g.cards(LISTED, 0, 0, 0, &saves, c"Ansa");
        (0..which).for_each(|_| g.press(DOWN));
        g.press(CROSS);
        assert_eq!((g.page(), g.choice(), g.choice()), (Page::Pause, if which < 2 { LOAD } else { 0 }, 0));
        assert!(which == 2 || g.get(Of::Pick) == which);
        g.card(NOTHING);
        g.press(START);
    }
    row(&mut g, 3);
    g.choice();
    g.card(LOADING);
    for b in [START, CIRCLE, UP, CROSS, CROSS, START] {
        g.press(b);
        assert_eq!((g.page(), g.choice()), (Page::Pause, 0), "gone while it reads");
    }
    g.card(NO_CARD);
    g.press(START);
    assert_eq!(g.page(), Page::None);
    // From the title it asks nothing; whether there is something to load only the card knows.
    g.open(Page::Title, 0);
    g.wait(7.0); // the last word is gone
    g.press(DOWN);
    let bare = quads(&g);
    g.press(CROSS);
    assert_eq!((g.page(), g.choice()), (Page::Title, SEE_SAVES));
    assert_ne!(quads(&g), bare, "nothing says that it looks");
    g.cards(LISTED, 0, 0, 0, &saves, c"Ansa");
    g.press(CROSS);
    assert_eq!((g.page(), g.choice()), (Page::Title, LOAD));
    g.card(LOADING);
    for b in [UP, CROSS, UP, CROSS, START] {
        g.press(b);
        assert_eq!((g.page(), g.choice()), (Page::Title, 0), "gone while it reads");
    }
    g.card(NO_CARD);
    assert_ne!(quads(&g), bare, "nothing says why not");
    g.wait(30.0);
    assert_ne!(quads(&g), bare, "nor when one looks away for a while");
    g.press(CROSS);
    assert_eq!((g.page(), g.choice()), (Page::Title, SEE_SAVES), "again, with a card");
}

/// 12.20: a card is formatted only after a yes, and "no" stands first; whoever hurries has not seen the question. It comes also when the pause is gone.
#[test]
fn nothing_is_formatted_without_a_yes() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let fresh = || {
        let mut g = start(&file, &f);
        g.offers(true, true);
        g
    };
    let asked = |g: &mut Game, walking: bool| {
        g.press(START);
        g.press(DOWN);
        g.press(DOWN);
        g.press(CROSS);
        assert_eq!(g.choice(), SEE_CARD);
        if walking { // it was found out only while it was saved, and the player is walking on
            g.card(SAVING);
            g.press(START);
            assert_eq!(g.page(), Page::None);
        }
        g.cards(EMPTY, 1, 0, 0, &[], c"");
        g.frame(0, 0, [0.0; 2], FRAME);
        assert_eq!(g.page(), Page::Pause);
    };
    for walking in [false, true] {
        let mut g = fresh();
        asked(&mut g, walking);
        for _ in 0..3 { // up and down again, each time a new press
            g.frame(DOWN, DOWN, [0.0; 2], FRAME);
            g.frame(CROSS, CROSS, [0.0; 2], FRAME);
            assert_eq!(g.choice(), 0, "too early");
        }
        let mut g = fresh();
        asked(&mut g, walking);
        g.ready();
        g.press(CROSS);
        assert_eq!((g.page(), g.choice()), (Page::Pause, 0), "no stands first");
        g.press(START);
        assert_eq!((g.page(), g.choice()), (Page::None, 0));
        // Whoever closes the pause over a question is not asked it later, when it is no longer true.
        let mut g = fresh();
        asked(&mut g, walking);
        g.ready();
        g.press(START);
        assert_eq!(g.page(), Page::None);
        g.press(START);
        g.press(DOWN);
        g.press(CROSS);
        assert_eq!((g.page(), g.choice()), (Page::Pause, 0));
        for other in [CIRCLE, START, SQUARE, TRIANGLE] {
            let mut g = fresh();
            asked(&mut g, walking);
            g.ready();
            g.press(DOWN);
            g.press(other);
            assert_eq!(g.choice(), 0);
        }
        let mut g = fresh();
        asked(&mut g, walking);
        g.ready();
        g.press(DOWN);
        g.press(CROSS);
        assert_eq!((g.page(), g.choice()), (Page::Pause, FORMAT));
        g.card(FORMATTING);
        for b in [START, CIRCLE, CROSS, UP, CROSS] {
            g.press(b);
            assert_eq!((g.page(), g.choice()), (Page::Pause, 0), "gone while it formats");
        }
        g.card(SAVING);
        g.press(START);
        assert_eq!(g.page(), Page::None, "one may walk on while it saves");
    }
}

/// 12.22 to 12.24, 9.4: whatever a card has or lacks, the page says it within its bounds, says something else for each, and can be left.
#[test]
fn every_page_of_the_cards() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let hall = i32::from(f.hall);
    let some = |n: usize| -> Vec<[i32; 7]> { [[4, 0, 0, 9, 90_000_000, 65535, hall], [4, 1, 1, 8, 59, 1, 0], [4, 0, 1, 7, 3600, 12, 60000], [3, 1, 0, 0, 0, 0, 0]][..n].to_vec() };
    let name = c"WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW";
    let mut different = std::collections::BTreeSet::new();
    for news in 1..20 {
        for (title, downs) in [(true, 0), (false, 2), (false, 3)] {
            for n in 0..=4 {
                if n > 2 && news != LISTED {
                    continue;
                }
                let mut g = start(&file, &f);
                g.offers(false, true);
                g.open(if title { Page::Title } else { Page::Pause }, 0);
                g.wait(0.5);
                if title {
                    // Round to Load: over it stands Options since 49.1.
                    g.press(UP);
                    g.press(UP);
                } else {
                    (0..downs).for_each(|_| g.press(DOWN));
                }
                g.press(CROSS);
                assert_eq!(g.choice(), if downs == 2 { SEE_CARD } else { SEE_SAVES });
                g.cards(news, 1, 1, 4_000_000, &some(n), name);
                g.ready();
                for look in 0..6 {
                    let q = g.draw(&letters, &Hud::default());
                    within(&q, &bytes, &format!("news {news}, title {title}, row {downs}, {n} saves"));
                    if n == 0 && look == 0 {
                        different.insert((news, downs, q.list[..q.count as usize].iter().map(|q| (q.u, q.v)).collect::<Vec<_>>()));
                    }
                    g.press(DOWN);
                }
                assert!(g.intact());
                if news > 4 {
                    if (news == READY && downs != 2) || (news == LISTED && downs == 2) { continue } // never told there
                    g.press(CIRCLE);
                    assert_eq!((g.choice(), g.get(Of::Asks)), (0, 0), "news {news}, title {title}, row {downs}");
                    assert!(leave(&mut g), "news {news}, title {title}, row {downs}");
                }
                // And in a corner, while one walks on.
                let mut g = start(&file, &f);
                g.wait(0.5);
                g.cards(news, 1, 1, 4_000_000, &some(n), name);
                g.frame(0, 0, [0.0; 2], FRAME);
                within(&g.draw(&letters, &Hud::default()), &bytes, &format!("news {news} while walking"));
            }
        }
    }
    for downs in [2, 3] {
        let of = |news| different.iter().filter(|d| d.0 == news && d.1 == downs).map(|d| &d.2).collect::<Vec<_>>();
        for (a, b) in [(9, 10), (10, 11), (11, 13), (13, 15), (15, 16), (16, 17), (17, 18), (18, 19), (15, 19), (9, 14)] {
            assert_ne!(of(a), of(b), "news {a} and {b} look alike");
        }
    }
}

/// 12.26: after death it is said that one has died, long enough to be read, whatever else there is to say.
#[test]
fn death_is_told() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    for (place, by_hand) in [(f.hall, true), (f.hall, false), (0, true), (0, false)] {
        let mut g = start(&file, &f);
        g.died(place, by_hand);
        f.items.iter().for_each(|&i| _ = g.give(f.me, i, 1));
        g.wait(0.1);
        let shown = |g: &Game| g.draw(&letters, &Hud::default()).count;
        let first = shown(&g);
        within(&g.draw(&letters, &Hud::default()), &bytes, "died");
        g.wait(5.5);
        assert_eq!(shown(&g), first, "six seconds, though others wait");
        g.wait(1.6);
        assert_ne!(shown(&g), first, "it goes, too");
    }
}

/// Several at once wait for each other; the same thing twice is one note.
#[test]
fn notes_wait_for_each_other() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let mut g = start(&file, &f);
    g.set_goal(f.tasks[1], 10, 1, true);
    g.give(f.me, f.items[3], 1);
    g.give(f.me, f.items[3], 4);
    g.run(f.messages[0]);
    g.wait(0.05);
    assert_eq!(g.get(Of::Notes), 3);
    g.set_goal(f.tasks[1], 10, 1, true);
    g.wait(0.05);
    assert_eq!(g.get(Of::Notes), 3, "shown already");
    let mut left = vec![];
    for _ in 0..30 * 20 {
        g.frame(0, 0, [0.0; 2], FRAME);
        left.push(g.get(Of::Notes));
    }
    left.dedup();
    assert_eq!(left, [3, 2, 1, 0]);
    // More than there are places for: the last one says so, and all go.
    f.items.iter().for_each(|&i| _ = g.give(f.me, i, 1));
    g.wait(0.05);
    assert_eq!(g.get(Of::Notes), 16);
    // They must not lag behind what happens: 2.5 s each would be 40.
    g.wait(20.0);
    assert_eq!(g.get(Of::Notes), 0);
}

/// 10.23: whoever gets nothing because no list has room for it is told so; what others do not get is not the player's to hear.
#[test]
fn the_player_is_told_that_nothing_more_fits() {
    const TOLD: i32 = 14;
    const FULL: i32 = 11;
    let f = crowded(400);
    let file = Aligned::new(&f.bytes);
    let mut g = start(&file, &f);
    let items = g.all(story::Kind::Item);
    let mut places = g.all(story::Kind::Placed).into_iter().filter(|p| *p != f.me).flat_map(|p| items.iter().map(move |&i| (p, i)));
    assert!(places.any(|(who, i)| g.count(who, i) == 0 && g.give(who, i, 1) == 0), "the list was never full");
    g.wait(0.05);
    assert_eq!(g.get(Of::Notes), 0);
    let fresh = items.iter().copied().find(|&i| g.count(f.me, i) == 0).unwrap();
    assert_eq!(g.give(f.me, fresh, 1), 0);
    g.wait(0.05);
    assert_eq!((g.get(Of::NoteKind), g.get(Of::NoteNumber)), (TOLD, FULL));
}

/// Which notes were shown one after the other until none was left: kind, what it is about, number, seconds.
fn notes_shown(g: &mut Game) -> Vec<(i32, i32, i32, f32)> {
    let mut all: Vec<(i32, i32, i32, f32)> = vec![];
    for _ in 0..30 * 90 {
        let now = (g.get(Of::NoteKind), g.get(Of::NoteWhat), g.get(Of::NoteNumber));
        match all.last_mut() {
            Some(l) if (l.0, l.1, l.2) == now => l.3 += FRAME,
            _ => all.push((now.0, now.1, now.2, FRAME)),
        }
        g.frame(0, 0, [0.0; 2], FRAME);
    }
    assert_eq!(g.get(Of::Notes), 0);
    all.pop();
    all
}

/// 9.27: what to do next comes before everything that waits, however much that is, and is there for 5 s; what was picked up is one note; after that what is told,
/// and nothing of the task is lost when there are too many.
#[test]
fn what_to_do_next_is_said_first() {
    const TASK: i32 = 0;
    const NEXT: i32 = 1;
    const GOT: i32 = 5;
    const MESSAGE: i32 = 7;
    let f = full();
    let file = Aligned::new(&f.bytes);
    for many in [0, 3, 40] {
        let mut g = start(&file, &f);
        f.items.iter().take(many).for_each(|&i| _ = g.give(f.me, i, 1));
        g.run(f.messages[1]);
        g.wait(0.5);
        g.set_goal(f.tasks[1], 10, 1, true);
        g.wait(0.05);
        let seen = notes_shown(&mut g);
        assert_eq!((seen[0].0, seen[0].1, seen[0].2), (TASK, i32::from(f.tasks[1]), 10), "{seen:?}");
        assert!((4.8..=5.5).contains(&seen[0].3), "{seen:?}");
        assert_eq!(seen[1].0, MESSAGE, "{seen:?}");
        assert_eq!(seen.iter().filter(|s| s.0 == GOT).count(), usize::from(many > 0), "one note for all: {seen:?}");
        assert!(seen.iter().map(|s| s.3).sum::<f32>() < 30.0, "{seen:?}");
    }
    // Several goals at once: only what must be done next, the last one of the file.
    let mut g = start(&file, &f);
    for n in [30, 10, 20] {
        g.set_goal(f.tasks[1], n, 1, true);
    }
    g.wait(0.05);
    g.set_goal(f.tasks[1], 20, 2, true);
    let seen = notes_shown(&mut g);
    let goals: Vec<_> = seen.iter().filter(|s| s.0 <= NEXT).map(|s| s.2).collect();
    assert_eq!(goals, [30], "{seen:?}");
    // What may be done besides does not push itself before what is told.
    g.run(f.messages[1]);
    g.wait(0.5);
    g.set_goal(f.tasks[1], 10, 1, false);
    g.set_goal(f.tasks[1], 10, 1, true);
    g.wait(0.05);
    let kinds: Vec<_> = notes_shown(&mut g).iter().map(|s| s.0).collect();
    assert_eq!(kinds, [MESSAGE, NEXT]);
}

/// 9.27: a hint that a script says again and again is not up all the time, and not lost for good.
#[test]
fn a_hint_rests_before_it_comes_again() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let mut g = start(&file, &f);
    let (mut up, mut times, mut was) = (0, 0, 0);
    for _ in 0..30 * 120 {
        g.run(f.messages[1]);
        g.frame(0, 0, [0.0; 2], FRAME);
        let now = g.get(Of::Notes);
        up += now;
        times += i32::from(now > was);
        was = now;
    }
    assert!(times == 2 && up < 30 * 40, "{times} times, {up} pictures");
}

/// 9.29: whoever wants to open the book before there is one is told.
#[test]
fn no_book_yet_is_said() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let mut g = start(&file, &f);
    g.hold_controls(2);
    g.press(SELECT);
    assert_eq!((g.page(), g.get(Of::NoteKind)), (Page::None, 14));
    g.press(SELECT);
    assert_eq!(g.get(Of::Notes), 1);
    g.hold_controls(0);
    g.press(SELECT);
    assert_eq!(g.page(), Page::Book);
}

/// A hint about something that this game does not have asks for a control that nobody knows: it does not come.
#[test]
fn no_hint_asks_for_what_is_not_there() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let mut g = start(&file, &f);
    g.run(f.messages[9]);
    g.run(f.messages[10]);
    g.wait(0.05);
    assert_eq!(g.get(Of::Notes), 0, "nor does one without words");
    g.run(f.messages[1]);
    g.wait(0.05);
    assert_eq!(g.get(Of::Notes), 1, "one with controls that are there does");
}

/// One that lasts stays as it began until it is taken off; the others go through their keys and are over.
#[test]
fn fades() {
    let f = full();
    let (file, (font, _)) = (Aligned::new(&f.bytes), font());
    let cover = |g: &Game| {
        let q = g.draw(&font, &Hud::default());
        q.list[..q.count as usize].iter().find(|q| (q.x, q.y, q.texture) == (0, 0, PLAIN) && q.width >= 512).map_or(0, |q| q.color >> 24)
    };
    let mut g = start(&file, &f);
    g.run(f.fades[1]);
    for seconds in [0.1, 0.5, 0.6, 5.0] {
        g.wait(seconds);
        assert_eq!(cover(&g), 64, "after {seconds} s more");
    }
    let mut g = start(&file, &f);
    g.run(f.fades[0]);
    g.wait(1.0);
    assert!(cover(&g) > 120);
    g.wait(1.2);
    assert_eq!(cover(&g), 0);
}

/// 9.49: long task names and wrapped goal lines are cut between words, never in the middle of a word.
#[test]
fn tasks_are_not_cut_in_the_middle_of_a_word() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let mut g = start(&file, &f);
    g.set_goal(f.tasks[1], 10, 1, true);
    g.frame(0, 0, [0.0; 2], FRAME);
    let q = g.draw(&letters, &Hud::default());
    within(&q, &bytes, "long task note");
    let lines = read(&q, &bytes);
    let full_head = "New task: The blue of the plum tree year";
    let head = lines.iter().find(|l| l.starts_with("New task")).expect("task heading");
    if let Some(cut) = head.strip_suffix('\u{85}') {
        assert!(!cut.ends_with(':') && !cut.ends_with(' '), "ugly cut: {head:?}");
        assert!(full_head.starts_with(cut) && full_head.as_bytes().get(cut.len()) == Some(&b' '), "mid-word cut: {head:?}");
    }
    let full_goal = "1 ask the lock keeper's daughter what she saw on the night when the barge went down, and whether anybody else was there";
    let body = lines.iter().find(|l| l.ends_with('\u{85}') && l.as_str() != head.as_str()).expect("truncated goal line");
    let cut = body.strip_suffix('\u{85}').unwrap();
    let at = full_goal.find(cut).unwrap_or_else(|| panic!("body line not in goal: {body:?}"));
    assert!(!cut.ends_with(' ') && full_goal.as_bytes().get(at + cut.len()) == Some(&b' '), "mid-word body cut: {body:?}");
    // Leading spaces before a single overlong word still keep a visible prefix before the ellipsis.
    let mut s = story::small::small().s;
    let msg = s.define(content::more::MESSAGES + 99, story::Kind::Message, s.messages.len());
    let (title, text) = (s.text("   WWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWWW"), s.text("Short."));
    s.messages.push(story::Message { form: msg, title, text, seconds: 4, ..Default::default() });
    let five = s.number(12.5);
    let show = s.place(&story::small::n().int(msg as i32).with(story::Op::Number, five).int(40).call("ShowMessage", 3, false).op(story::Op::Pop));
    story::small::script(&mut s, 0, 0, &[(story::Event::OnAlarm, 0, show)]);
    s.fits().unwrap();
    let small_file = Aligned::new(&s.bytes());
    let mut g = start(&small_file, &f);
    g.run(show);
    g.frame(0, 0, [0.0; 2], FRAME);
    let lines = read(&g.draw(&letters, &Hud::default()), &bytes);
    let head = lines.iter().find(|l| l.contains('W')).expect("overlong heading");
    assert!(head.ends_with('\u{85}') && head.chars().filter(|&c| c == 'W').count() >= 5, "collapsed to ellipsis only: {head:?}");
}

/// 9.49: one experience point is singular, any other count is plural.
#[test]
fn one_experience_point_is_singular() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let mut g = start(&file, &f);
    g.award(1.0);
    g.wait(0.1);
    let one = read(&g.draw(&letters, &Hud::default()), &bytes).join("|");
    assert!(one.contains("1 experience point") && !one.contains("1 experience points"), "{one}");
    let mut g = start(&file, &f);
    g.award(5.0);
    g.wait(0.1);
    let five = read(&g.draw(&letters, &Hud::default()), &bytes).join("|");
    assert!(five.contains("5 experience points"), "{five}");
}

/// 9.49: "Done" is not held behind hints or transient notes, is not repeated after "Next" breaks in, and is dropped when the task finishes.
#[test]
fn done_is_not_shown_late_after_next_or_messages() {
    const GOAL_DONE: i32 = 2;
    const TASK_DONE: i32 = 3;
    const MESSAGE: i32 = 7;
    let f = full();
    let file = Aligned::new(&f.bytes);
    // Goal done + next while a hint message waits: "Done" comes before the hint.
    let mut g = start(&file, &f);
    g.run(f.messages[1]);
    g.set_goal(f.tasks[1], 10, 1, true);
    g.wait(0.05);
    g.set_goal(f.tasks[1], 10, 2, true);
    g.set_goal(f.tasks[1], 20, 1, true);
    g.wait(0.05);
    let seen = notes_shown(&mut g);
    let done_at = seen.iter().position(|s| s.0 == GOAL_DONE && s.2 == 10).expect("goal done shown");
    let msg_at = seen.iter().position(|s| s.0 == MESSAGE).expect("message shown");
    assert!(done_at < msg_at, "goal done waited behind message: {seen:?}");
    // Goal done breaks in ahead of transient experience notes.
    let mut g = start(&file, &f);
    g.set_goal(f.tasks[1], 10, 1, true);
    g.wait(5.2);
    g.award(50.0);
    g.wait(0.2);
    assert_eq!(g.get(Of::NoteKind), 8, "learned should be shown first");
    g.set_goal(f.tasks[1], 10, 2, true);
    g.wait(0.05);
    assert_eq!(g.get(Of::NoteKind), GOAL_DONE, "goal done waited behind learned");
    // Goal done already shown past 1.5 s is not repeated after Next breaks in.
    let mut g = start(&file, &f);
    g.set_goal(f.tasks[1], 10, 1, true);
    g.wait(5.2);
    g.set_goal(f.tasks[1], 10, 2, true);
    g.wait(1.6);
    g.set_goal(f.tasks[1], 20, 1, true);
    g.wait(0.05);
    let seen = notes_shown(&mut g);
    assert_eq!(seen.iter().filter(|s| s.0 == GOAL_DONE && s.2 == 10).count(), 0, "goal done repeated: {seen:?}");
    // Finishing the task drops any waiting goal done for it.
    let mut g = start(&file, &f);
    g.set_goal(f.tasks[1], 10, 1, true);
    g.wait(5.2);
    g.set_goal(f.tasks[1], 10, 2, true);
    g.set_stage(f.tasks[1], 100);
    g.wait(0.05);
    let seen = notes_shown(&mut g);
    assert!(seen.iter().any(|s| s.0 == TASK_DONE) && !seen.iter().any(|s| s.0 == GOAL_DONE), "{seen:?}");
    // Full queue (MENU_NOTES == 16): dropping the superseded goal runs before overflow so no spurious NOTE_MORE (13) appears.
    const NOTE_MORE: i32 = 13;
    let mut g = start(&file, &f);
    assert!(f.items.len() >= 14, "need 14 items");
    g.run(f.messages[1]);
    g.wait(0.05);
    g.set_goal(f.tasks[1], 10, 1, true);
    for &item in &f.items[..14] {
        g.give(f.me, item, 1);
    }
    g.frame(0, 0, [0.0; 2], FRAME);
    assert_eq!(g.get(Of::Notes), 16, "queue should be full");
    g.set_goal(f.tasks[1], 10, 2, true);
    g.frame(0, 0, [0.0; 2], FRAME);
    let seen = notes_shown(&mut g);
    assert!(!seen.iter().any(|s| s.0 == NOTE_MORE), "spurious NOTE_MORE on full queue: {seen:?}");
    assert!(seen.iter().any(|s| s.0 == GOAL_DONE && s.2 == 10), "{seen:?}");
}

/// 9.27: a script gives something and then marks a goal as done in one moment: both are told (wait 1.5 s before dropping).
#[test]
fn kept_when_done() {
    const GOAL_DONE: i32 = 2;
    const GOT: i32 = 5;
    const LEARNED: i32 = 8;
    const PAPER: i32 = 10;
    let f = full();
    let file = Aligned::new(&f.bytes);
    let mut lost = vec![];
    for (kind, name) in [(GOT, "what one got"), (PAPER, "a paper"), (LEARNED, "experience")] {
        let mut g = start(&file, &f);
        g.set_goal(f.tasks[1], 10, 1, true);
        g.wait(8.0);
        assert_eq!(g.get(Of::Notes), 0);
        match kind {
            GOT => _ = g.give(f.me, f.items[3], 2),
            PAPER => g.run(f.notes[0]),
            _ => g.award(5.0),
        }
        g.set_goal(f.tasks[1], 10, 2, true);
        g.wait(0.05);
        let seen = notes_shown(&mut g);
        assert!(seen.iter().any(|s| s.0 == GOAL_DONE), "{name}: {seen:?}");
        if !seen.iter().any(|s| s.0 == kind) { lost.push(format!("{name}: {seen:?}")) }
    }
    assert!(lost.is_empty(), "never shown: {lost:#?}");
}

/// 9.27: note time stands still in a talk, so what one was given there is not dropped when a later line ends a goal.
#[test]
fn kept_in_a_talk() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let mut g = start(&file, &f);
    g.set_goal(f.tasks[1], 10, 1, true);
    g.wait(8.0);
    assert_eq!(g.get(Of::Notes), 0);
    assert!(g.talk_to(f.potter, f.tales));
    g.give(f.me, f.items[3], 2);
    g.wait(1.0);
    assert_eq!((g.page(), g.get(Of::Notes)), (Page::Talk, 1));
    g.set_goal(f.tasks[1], 10, 2, true);
    g.wait(0.1);
    assert_eq!((g.page(), g.get(Of::Notes)), (Page::Talk, 2), "what was given in the talk is gone before anybody could read it");
}

/// 9.27: experience, a goal done, experience in one moment sums both awards.
#[test]
fn sum_of_experience() {
    const LEARNED: i32 = 8;
    let f = full();
    let file = Aligned::new(&f.bytes);
    let mut g = start(&file, &f);
    g.set_goal(f.tasks[1], 10, 1, true);
    g.wait(8.0);
    assert_eq!(g.get(Of::Notes), 0);
    g.award(5.0);
    g.set_goal(f.tasks[1], 10, 2, true);
    g.award(3.0);
    g.wait(0.05);
    let seen = notes_shown(&mut g);
    let told: Vec<_> = seen.iter().filter(|s| s.0 == LEARNED).map(|s| s.2).collect();
    assert_eq!(told, [8], "{seen:?}");
}

/// 9.27: "Done" shown under 1.5 s comes again after a rank-0 press answer breaks in.
#[test]
fn done_after_a_press() {
    const GOAL_DONE: i32 = 2;
    let f = full();
    let file = Aligned::new(&f.bytes);
    let mut g = start(&file, &f);
    g.set_goal(f.tasks[1], 10, 1, true);
    g.wait(8.0);
    assert_eq!(g.get(Of::Notes), 0);
    g.set_goal(f.tasks[1], 10, 2, true);
    g.wait(1.0);
    assert_eq!(g.get(Of::NoteKind), GOAL_DONE);
    g.hold_controls(2);
    g.press(SELECT);
    assert_eq!(g.get(Of::NoteKind), 14, "no book yet");
    let seen = notes_shown(&mut g);
    assert!(seen.iter().any(|s| s.0 == GOAL_DONE), "{seen:?}");
}

/// 9.47: the fifth trait of the test story (23 letters) fits whole on the page "You".
#[test]
fn long_trait() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let mut g = start(&file, &f);
    g.run(f.traits_menu);
    g.wait(0.1);
    g.press(UP);
    g.press(CROSS);
    keep(&mut g);
    assert!(g.perk(f.traits[4]));
    g.press(SELECT);
    let words = read(&g.draw(&letters, &Hud::default()), &bytes);
    assert!(words.iter().any(|w| w == "Counts everything twice"), "{words:?}");
}

/// 9.3, 9.10: a direction held while CIRCLE opens the start-over question counts only when pressed anew.
#[test]
fn held_direction() {
    const ASK_RESET: i32 = 7;
    let f = full();
    let file = Aligned::new(&f.bytes);
    let mut g = start(&file, &f);
    g.run(f.skills);
    g.wait(0.5);
    g.press(CROSS);
    g.frame(DOWN, DOWN, [0.0; 2], FRAME);
    g.frame(DOWN | CIRCLE, CIRCLE, [0.0; 2], FRAME);
    assert_eq!(g.get(Of::Asks), ASK_RESET);
    let mut moved = false;
    for _ in 0..30 {
        g.frame(DOWN, 0, [0.0; 2], FRAME);
        moved |= g.get(Of::Pick) != 0;
    }
    assert!(!moved, "the held direction has gone on to \"Yes\"");
}

/// 9.46 at the file and not only at the function: no response, prompt or topic name holds a curly bracket.
#[test]
#[ignore = "needs a story file"]
fn no_note() {
    let s = std::fs::read(std::env::var("STORY").expect("STORY")).unwrap();
    let long = |at: usize| u32::from_le_bytes(s[at..at + 4].try_into().unwrap()) as usize;
    let short = |at: usize| usize::from(u16::from_le_bytes([s[at], s[at + 1]]));
    let table = |t: usize| (long(16 + 8 * t), long(20 + 8 * t));
    let (texts, letters) = (table(0).0, table(1).0);
    let braces = |t: usize| s[letters + long(texts + 4 * t)..].iter().take_while(|&&c| c != 0).any(|c| b"{}".contains(c));
    let mut found = vec![];
    for (what, t, each, field) in [("topic", 14, 16, 2), ("line", 15, 36, 10), ("response", 16, 8, 0)] {
        let (at, n) = table(t);
        assert!(n > 100, "{what}: {n}");
        found.extend((0..n).filter(|i| braces(short(at + each * i + field))).map(|i| format!("{what} {i}")));
    }
    assert!(found.is_empty(), "{} with curly brackets: {found:?}", found.len());
}

/// 9.50: no "Talk" label stands over somebody who is actively speaking in passing, it returns when the line ends, and CROSS still talks.
#[test]
fn no_talk_label_over_somebody_who_is_speaking() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let mut g = start(&file, &f);
    g.run(f.aloud[0]);
    g.frame(0, 0, [0.0; 2], FRAME);
    let talk = Hud { name: c"Ansa".as_ptr(), verb: c"Talk".as_ptr(), ..Default::default() };
    let q = g.draw(&letters, &talk);
    within(&q, &bytes, "speaking npc");
    assert_eq!(parts(&q, &bytes).iter().filter(|p| p.0 == CROSS_SIGN).count(), 0, "talk prompt shown while speaking");
    // When Reload appears in place of the hidden Talk label, passing speech stays below Reload (y >= 259).
    let reload = Hud { name: c"Ansa".as_ptr(), verb: c"Talk".as_ptr(), rounds: 0, spare: 10, ..Default::default() };
    let rq = g.draw(&letters, &reload);
    within(&rq, &bytes, "reload while speaking");
    assert!(read(&rq, &bytes).iter().any(|l| l.contains("Reload")), "reload prompt missing");
    // CROSS (talking) still works while she speaks.
    let mut talks = g.copy();
    assert!(talks.talk_to(f.potter, 0));
    // Once her line ends, the "Talk" label comes back in the picture.
    let mut returned = false;
    for _ in 0..30 * 90 {
        g.frame(0, 0, [0.0; 2], FRAME);
        if parts(&g.draw(&letters, &talk), &bytes).iter().filter(|p| p.0 == CROSS_SIGN).count() == 1 {
            returned = true;
            break;
        }
    }
    assert!(returned, "talk label did not return after line ended");
}

/// 9.50: neither speaker of passing speech overlaps the label band.
#[test]
fn passing_speech_does_not_overlap_label() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let mut g = start(&file, &f);
    let door = Hud { name: c"Door".as_ptr(), verb: c"Open".as_ptr(), ..Default::default() };
    let label_only: std::collections::BTreeSet<(i16, i16, u16, u16)> = {
        let q = g.draw(&letters, &door);
        q.list[..q.count as usize].iter().map(|a| (a.x, a.y, a.u, a.v)).collect()
    };
    g.run(f.aloud[0]);
    g.run(f.aloud[1]);
    g.frame(0, 0, [0.0; 2], FRAME);
    let q = g.draw(&letters, &door);
    within(&q, &bytes, "two speakers and door label");
    assert_eq!(parts(&q, &bytes).iter().filter(|p| p.0 == CROSS_SIGN).count(), 1, "door prompt hidden");
    let speech_top = q.list[..q.count as usize].iter()
        .filter(|a| a.texture == 0 && a.width == 0 && !label_only.contains(&(a.x, a.y, a.u, a.v)))
        .map(|a| a.y).min();
    assert!(speech_top.is_some_and(|y| y >= 282), "speech overlaps label band: {speech_top:?}");
}

/// 9.6: the name of what is looked at stands right below the cross, what somebody says in passing below it. What another one has been
/// saying is there, too, where there is room.
#[test]
fn the_label_and_what_is_said_in_passing() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let hud = Hud { name: c"The potter at the wheel".as_ptr(), verb: c"Talk".as_ptr(), ..Default::default() };
    for speakers in 0..=2 {
        let mut g = start(&file, &f);
        f.aloud[..speakers].iter().for_each(|&p| g.run(p));
        g.frame(0, 0, [0.0; 2], FRAME);
        let q = g.draw(&letters, &hud);
        within(&q, &bytes, &format!("{speakers} speak"));
        // The lines of words in the middle, from the cross down to health.
        let lines = |q: &Quads| {
            let parts = pieces(&bytes);
            let word = |q: &&Quad| q.texture == 0 && q.width == 0 && (200..350).contains(&q.y) && !parts.iter().any(|p| q.u >= p[0] && q.v >= p[1] && q.u < p[0] + p[2] && q.v < p[1] + p[3]);
            q.list[..q.count as usize].iter().filter(word).map(|q| (q.y - 212) / 23).collect::<std::collections::BTreeSet<_>>()
        };
        let with = lines(&q);
        assert!(with.first().is_some_and(|&y| (0..2).contains(&y)), "{speakers} speak: the label is at {with:?}");
        let q = g.draw(&letters, &Hud::default());
        within(&q, &bytes, &format!("{speakers} speak, nothing is looked at"));
        let alone = lines(&q);
        assert_eq!((alone.is_empty(), with.len() > 3), (speakers == 0, speakers > 0), "{alone:?} {with:?}");
    }
}

/// The pieces of the frame that a picture is made of, by their places in `StylePart`, and how strong each is drawn.
fn parts(q: &Quads, style: &[u8]) -> Vec<(usize, u32)> {
    let pieces = pieces(style);
    let part = |q: &Quad| pieces.iter().position(|p| q.texture == 0 && (q.u, q.v) == (p[0], p[1]) && q.across == p[2]).map(|p| (p, q.color >> 24));
    q.list[..q.count as usize].iter().filter_map(part).collect()
}
const CROSS_SIGN: usize = SQUARE_SIGN - 2;
const SQUARE_SIGN: usize = 8;
const TICK: usize = 11;

/// The sign of CROSS stands before the words when CROSS does something, and only then; the words are there both times.
#[test]
fn no_button_stands_before_a_reason() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let g = start(&file, &f);
    for useless in [false, true] {
        let q = g.draw(&letters, &Hud { name: c"Door".as_ptr(), verb: c"Will not open now".as_ptr(), useless, ..Default::default() });
        within(&q, &bytes, "a door");
        assert_eq!(parts(&q, &bytes).iter().filter(|p| p.0 == CROSS_SIGN).count(), usize::from(!useless));
        let below = q.list[..q.count as usize].iter().filter(|q| q.texture == 0 && (255..285).contains(&q.y)).count();
        assert!(below >= 14, "{below} letters");
    }
}

/// 9.18: how much of the picture is covered while one walks.
#[test]
fn walking_covers_little() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let mut hud = Hud { yaw: 1.2, rounds: 6, spare: 48, mark_count: 2, ..Default::default() };
    hud.marks[0] = Mark { yaw: 0.9, kind: 0 };
    hud.marks[1] = Mark { yaw: 1.9, kind: 1 };
    let mut g = start(&file, &f);
    g.hurt(f.me, 80.0, f.potter);
    g.set_goal(f.tasks[1], 10, 1, true);
    g.frame(0, 0, [0.0; 2], FRAME);
    let note = paint::covered(&g.draw(&letters, &hud), &bytes, false);
    let middle = paint::covered(&g.draw(&letters, &hud), &bytes, true);
    hud.name = c"The potter at the wheel".as_ptr();
    hud.verb = c"Talk".as_ptr();
    g.run(f.aloud[0]);
    g.frame(0, 0, [0.0; 2], FRAME);
    let all = paint::covered(&g.draw(&letters, &hud), &bytes, false);
    println!("a note, health, rounds: {:.1}%, of the middle half {:.1}%; with a label and somebody who speaks {:.1}%", note * 100.0, middle * 100.0, all * 100.0);
    assert!(note <= 0.10 && all <= 0.12 && middle <= 0.05, "{note} {all} {middle}");
}

/// 9.25: in every direction the next thing to do has one sign, the larger and brighter one: over its place while that lies on the strip, else at the end of
/// the side to turn to, with another look. What lies besides is small, and there only while it is on the strip. The strip fades to nothing at its ends.
#[test]
fn one_sign_on_the_compass_counts() {
    const NEXT: u8 = 0;
    const BESIDES: u8 = 3;
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let mut g = start(&file, &f);
    g.wait(0.05);
    let strip = pieces(&bytes)[12];
    let shown = |g: &Game, yaw: f32, marks: &[(f32, u8)]| {
        let mut hud = Hud { yaw, mark_count: marks.len() as i32, ..Default::default() };
        marks.iter().enumerate().for_each(|(i, m)| hud.marks[i] = Mark { yaw: m.0, kind: m.1 });
        let q = g.draw(&letters, &hud);
        within(&q, &bytes, "the compass");
        q.list[..q.count as usize].to_vec()
    };
    let bright = |q: &Quad| (0..3).map(|k| q.color >> (8 * k) & 255).sum::<u32>();
    // The middle and the size of what is drawn beyond the strip itself, without its dark edge; whether it is widest at the top.
    let sign = |with: &[Quad], without: &[Quad]| -> Option<(f32, i32, i32, u32, bool)> {
        let own: Vec<Quad> = with.iter().filter(|q| q.texture == PLAIN && bright(q) > 200 && !without.iter().any(|w| (w.x, w.y, w.color) == (q.x, q.y, q.color))).copied().collect();
        let (left, right) = (own.iter().map(|q| i32::from(q.x)).min()?, own.iter().map(|q| i32::from(q.x + q.width)).max()?);
        let (top, bottom) = (own.iter().map(|q| i32::from(q.y)).min()?, own.iter().map(|q| i32::from(q.y + q.height)).max()?);
        Some(((left + right) as f32 / 2.0, right - left, bottom - top, own.iter().map(bright).max()?, own.iter().any(|q| i32::from(q.width) == right - left)))
    };
    let (mut inside, mut outside) = (0, 0);
    for k in 0..1440 {
        let yaw = (k as f32 / 4.0 - 180.0).to_radians();
        let none = shown(&g, yaw, &[]);
        // The strip: one row of pieces without a gap, whole letters' height, faint at both ends and full in the middle, never by more than a quarter at once.
        let row: Vec<&Quad> = none.iter().filter(|q| q.texture == 0 && q.v == strip[1] && q.down == strip[3]).collect();
        let alpha: Vec<u32> = row.iter().map(|q| q.color >> 24).collect();
        assert!(alpha[0] <= 24 && alpha[alpha.len() - 1] <= 24 && alpha.iter().max() == Some(&128), "{alpha:?}");
        assert!(alpha.windows(2).all(|a| a[0].abs_diff(a[1]) <= 32), "{alpha:?}");
        for w in row.windows(2) {
            let next = f32::from(w[0].x) + f32::from(w[0].across) * 1.25;
            assert!((f32::from(w[1].x) - next).abs() <= 1.0, "a gap at {}", w[1].x);
            assert_eq!((w[0].u - strip[0] + w[0].across) % 512, (w[1].u - strip[0]) % 512, "a letter is torn");
        }
        // To the right is clockwise. 45 degrees to each side are on the strip, the last ones of it fading.
        let mark = 0.7f32;
        let aside = (yaw - mark + 9.0 * std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        let (middle, half) = (134.0, 80.0);
        let next = shown(&g, yaw, &[(mark, NEXT)]);
        let (x, wide, high, light, points_down) = sign(&next, &none).expect("the sign is always there");
        let besides = sign(&shown(&g, yaw, &[(mark, BESIDES)]), &none);
        if aside.abs() < 40f32.to_radians() {
            inside += 1;
            assert!((x - middle - aside * 256.0 / std::f32::consts::PI * 1.25).abs() <= 1.5 && points_down, "{aside}: at {x}");
            let (at, w, h, l, _) = besides.expect("a small one");
            assert!((at - x).abs() <= 2.0 && w * h * 5 < wide * high && l < light, "{w} x {h}, {l} beside {wide} x {high}, {light}");
        } else if aside.abs() > 45f32.to_radians() && aside.abs() < 179f32.to_radians() {
            outside += 1;
            assert!(!points_down && besides.is_none(), "{aside}");
            assert!((x - middle) * aside.signum() > half - 12.0, "{aside}: at {x}");
        }
        assert!(wide >= 12 && high >= 12);
    }
    assert!(inside > 300 && outside > 1000);
    // While a note about it is up, it flashes; else it does not.
    let colours = |g: &mut Game| {
        let mut all = std::collections::BTreeSet::new();
        for _ in 0..30 {
            g.wait(0.05);
            let (none, next) = (shown(g, 0.7, &[]), shown(g, 0.7, &[(0.7, NEXT)]));
            all.insert(sign(&next, &none).expect("it does not go away").3);
        }
        all.len()
    };
    assert_eq!(colours(&mut g), 1);
    g.set_goal(f.tasks[1], 10, 1, true);
    assert_eq!(colours(&mut g), 2);
}

/// 9.18: who is well does not see it for long, and does again as soon as it changes.
#[test]
fn health_that_is_full_goes_away() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let mut g = start(&file, &f);
    let ticks = |g: &Game| parts(&g.draw(&letters, &Hud::default()), &bytes).into_iter().filter(|p| p.0 == TICK).map(|p| p.1).collect::<Vec<_>>();
    assert_eq!(ticks(&g), [0x80; 26]);
    (0..45).for_each(|_| _ = (g.wait(0.05), ticks(&g)));
    assert_eq!(ticks(&g).len(), 26, "after 3 s");
    (0..26).for_each(|_| _ = (g.wait(0.05), ticks(&g)));
    assert!((1..0x70).contains(&ticks(&g)[0]), "on its way after 4.7 s, {:?}", ticks(&g));
    g.wait(2.0);
    assert!(ticks(&g).is_empty());
    g.hurt(f.me, 80.0, f.potter);
    let hurt = ticks(&g);
    assert!(hurt.len() < 26 && hurt[0] == 0x80, "{hurt:?}");
    g.wait(20.0);
    assert_eq!(ticks(&g), hurt, "who is hurt sees it always");
}

/// 24.17: a DOSE_COUNTS addiction-tracking entry does not hide the Up quick-aid sign once the drug's active effect is over.
#[test]
fn up_sign_returns_after_chem_ends_even_while_addiction_clock_ticks() {
    let other = with_a_counting_drug();
    let (file, (letters, bytes)) = (Aligned::new(&other.bytes), font());
    let mut h = start(&file, &other);
    let drug = other.items[6];
    h.give(other.me, drug, 2);
    h.quick().aid = drug;
    assert!(h.use_item(drug));
    let q = h.draw(&letters, &Hud { fights: true, ..Default::default() });
    within(&q, &bytes, "quick key after chem");
    assert!(!q.picture.is_null(), "DOSE_COUNTS entry must not hide the Up sign during fights");
}

/// 9.21: the sign of a quick key is there when the key would help, and only then.
#[test]
fn quick_keys_are_shown_when_they_help() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let mut g = start(&file, &f);
    let shown = |g: &Game, hud: &Hud| {
        let q = g.draw(&letters, hud);
        within(&q, &bytes, "quick keys");
        (!q.picture.is_null(), parts(&q, &bytes).iter().any(|p| p.0 == SQUARE_SIGN))
    };
    let cure = f.items[5]; // bread
    g.give(f.me, cure, 2);
    g.quick().aid = cure;
    assert_eq!(shown(&g, &Hud::default()), (false, false), "nobody is hurt");
    g.hurt(f.me, 20.0, f.potter);
    assert_eq!(shown(&g, &Hud::default()), (false, false), "a scratch");
    g.hurt(f.me, 100.0, f.potter);
    assert_eq!(shown(&g, &Hud::default()), (true, false));
    g.give(f.me, cure, -2);
    assert_eq!(shown(&g, &Hud::default()), (true, false), "none is left: dark, with 0");
    g.quick().aid = 0;
    assert_eq!(shown(&g, &Hud::default()), (false, false), "nothing is chosen, and nothing is offered instead");
    // What does not heal is shown to who fights, until it works. (Brandy without what heals.)
    let mut other = with_a_drug();
    let file = Aligned::new(&std::mem::take(&mut other.bytes));
    let mut h = start(&file, &other);
    let drug = other.items[6];
    h.give(other.me, drug, 2);
    h.quick().aid = drug;
    h.hurt(other.me, 100.0, other.potter);
    assert_eq!(shown(&h, &Hud::default()), (false, false), "nobody fights");
    assert_eq!(shown(&h, &Hud { fights: true, ..Default::default() }), (true, false));
    assert!(h.use_item(drug));
    assert_eq!(shown(&h, &Hud { fights: true, ..Default::default() }), (false, false), "it works now");
    // What mends limbs only is for a limb that is hurt, whether one fights or not.
    let splints = with_splints();
    let file = Aligned::new(&splints.bytes);
    let mut h = start(&file, &splints);
    let (me, salt) = (splints.me, splints.items[13]);
    h.give(me, salt, 1);
    h.quick().aid = salt;
    for fights in [false, true] { assert_eq!(shown(&h, &Hud { fights, ..Default::default() }).0, false, "all are whole"); }
    h.limb(me, 28, 60.0);
    for fights in [false, true] { assert_eq!(shown(&h, &Hud { fights, ..Default::default() }).0, true, "an arm is hurt"); }
    // As dark as with 0 is what a press would refuse: the last one of what a recipe takes.
    let count = |g: &mut Game| {
        let drawn = |g: &Game| { let q = g.draw(&letters, &Hud::default()); q.list[..q.count as usize].to_vec() };
        let (aid, with) = (g.quick().aid, drawn(g));
        g.quick().aid = 0;
        let without = drawn(g);
        g.quick().aid = aid;
        let new: Vec<_> = with.iter().filter(|a| a.texture == 0 && !without.iter().any(|b| (b.x, b.y, b.color) == (a.x, a.y, a.color))).map(|a| a.color).collect();
        *new.last().expect("the number")
    };
    let of_use = with_a_use_for_bread();
    let file = Aligned::new(&of_use.bytes);
    let mut h = start(&file, &of_use);
    let (me, bread) = (of_use.me, of_use.items[5]);
    h.give(me, bread, 9 - h.count(me, bread));
    h.quick().aid = bread;
    h.hurt(me, 100.0, of_use.potter);
    let bright = count(&mut h);
    h.give(me, bread, -8);
    let of_one = count(&mut h);
    h.give(me, bread, -1);
    assert!(of_one != bright && of_one == count(&mut h), "one that is kept is as dark as none");
    for (rounds, spare, wanted) in [(3, 9, false), (0, 9, true), (0, 0, false), (-1, -1, false)] {
        assert_eq!(shown(&g, &Hud { rounds, spare, ..Default::default() }).1, wanted, "{rounds} and {spare}");
    }
    // LEFT takes a weapon in the hand: its sign is a key, and there is no other.
    let color = u32::from_le_bytes(bytes[20..24].try_into().unwrap()) as usize + 19 * 4;
    let key = u32::from_le_bytes(bytes[color..color + 4].try_into().unwrap());
    let keys = |g: &Game| {
        let q = g.draw(&letters, &Hud { rounds: -1, spare: -1, ..Default::default() });
        q.list[..q.count as usize].iter().any(|a| a.texture == PLAIN && a.color == key)
    };
    assert!(!keys(&g), "there is no weapon");
    g.give(f.me, f.items[1], 1); // a sling
    assert!(keys(&g));
}

/// The page at the bench: a glaze is mixed from three things, what cannot be made says so and costs nothing, and the page is left. 9.3: the press that
/// opened it makes nothing.
#[test]
fn a_glaze_is_mixed_at_the_bench() {
    let f = full();
    let small = story::small::small();
    let file = Aligned::new(&f.bytes);
    let (letters, bytes) = font();
    let mut g = start(&file, &f);
    let [reed, slip, sand, glaze, blue] = [id::REED, id::SLIP, id::SAND, id::GLAZE, id::BLUE].map(|i| small.f(i));
    let has = |g: &Game| [reed, slip, sand, glaze, blue].map(|i| g.count(f.me, i));
    [(reed, 2), (slip, 3), (sand, 3)].iter().for_each(|&(i, n)| _ = g.give(f.me, i, n));
    g.activate(small.f(id::BENCH), f.me);
    g.frame(CROSS, CROSS, [0.0; 2], FRAME);
    assert_eq!((g.page(), g.get(Of::Listed), has(&g)), (Page::Recipes, 2, [2, 3, 3, 0, 0]));
    g.wait(0.1);
    g.press(CROSS);
    assert_eq!(has(&g), [2, 3, 3, 0, 0], "the blue one asks for more skill");
    within(&g.draw(&letters, &Hud::default()), &bytes, "refused");
    g.press(DOWN);
    g.wait(5.0);
    let look = |g: &Game| {
        let q = g.draw(&letters, &Hud::default());
        q.list[..q.count as usize].iter().map(|q| (q.x, q.y, q.width, q.u, q.v, q.color)).collect::<Vec<_>>()
    };
    g.press(CROSS);
    assert_eq!((has(&g), g.get(Of::At)), ([1, 1, 2, 2, 0], 1));
    let made = look(&g);
    g.press(CROSS);
    assert_eq!(has(&g), [1, 1, 2, 2, 0], "too little slip");
    assert_ne!(look(&g), made, "it says that something is missing");
    g.press(CIRCLE);
    assert_eq!((g.page(), g.get(Of::Menu)), (Page::None, 0));
    g.activate(small.f(id::BENCH), f.me);
    g.wait(5.0);
    g.press(DOWN);
    assert_eq!(look(&g), made, "what can be made no more was shown so at once");
}

/// Each place shows its own recipes, also after another one.
#[test]
fn every_bench_has_its_own_recipes() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let mut g = start(&file, &f);
    let mut listed = [0; 2];
    for (n, &code) in listed.iter_mut().zip(&f.recipes) {
        g.run(code);
        g.wait(0.1);
        *n = g.get(Of::Listed);
        g.press(CIRCLE);
        assert_eq!(g.page(), Page::None);
    }
    assert!(listed[0] != listed[1] && listed[0] > 1, "{listed:?}");
}

/// The page of the seller, opened by what she says: one buys and sells there by the buttons alone, all at once, and goes back to the talk. 16.1 to 16.4 from
/// the page, 9.3: the press that opened it buys nothing.
#[test]
fn one_buys_and_sells_on_her_page() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let (letters, bytes) = font();
    let small = story::small::small();
    let [coal, stock] = [id::COAL, id::STOCK].map(|i| small.f(i));
    let mut g = start(&file, &f);
    let all = |g: &Game| f.items.iter().map(|&i| [f.me, stock, f.potter].map(|who| g.count(who, i)).iter().sum::<i32>()).collect::<Vec<_>>();
    let own = |g: &Game| f.items.iter().map(|&i| g.count(f.me, i)).collect::<Vec<_>>();
    let look = |g: &Game| {
        let q = g.draw(&letters, &Hud::default());
        within(&q, &bytes, "trade");
        q.list[..q.count as usize].iter().map(|q| (q.x, q.y, q.width, q.u, q.v, q.color)).collect::<Vec<_>>()
    };
    let hat = f.items[4];
    g.give(f.me, hat, 2);
    assert!(g.talk_to(f.potter, small.f(id::PRICE)));
    for _ in 0..600 {
        if g.page() == Page::Trade {
            break;
        }
        g.frame(CROSS, CROSS, [0.0; 2], FRAME);
    }
    assert_eq!((g.page(), g.get(Of::Menu)), (Page::Trade, 1053));
    let before = (all(&g), own(&g));
    (0..30).for_each(|_| _ = g.frame(CROSS, 0, [0.0; 2], FRAME));
    g.press(START);
    assert_eq!((all(&g), own(&g)), before, "nothing is chosen");
    let nothing = look(&g);
    // Without money nothing is bought, and it says so.
    g.press(CROSS);
    g.press(START);
    assert_eq!((all(&g), own(&g)), before);
    assert_ne!(look(&g), nothing);
    g.press(TRIANGLE);
    // Both hats go; then what she paid for them buys something.
    g.press(RIGHT);
    let theirs = g.get(Of::Theirs) as usize;
    assert!(theirs > 10 && g.get(Of::Listed) as usize == theirs + 1);
    g.press(SQUARE);
    g.press(SQUARE);
    (0..5).for_each(|_| g.press(CROSS)); // more than there are
    g.press(START);
    assert_eq!(g.count(f.me, hat), 0);
    let money = g.count(f.me, coal);
    assert!(money > 0 && all(&g) == before.0);
    g.press(LEFT);
    let kinds = |g: &Game| f.items.iter().filter(|&&i| i != coal && g.count(f.me, i) > 0).count();
    for _ in 0..theirs {
        g.press(CROSS);
        g.press(START);
        if kinds(&g) > 0 {
            break;
        }
        g.press(TRIANGLE);
        g.press(DOWN);
    }
    assert_eq!((kinds(&g), all(&g)), (1, before.0.clone()));
    assert!((0..=money).contains(&g.count(f.me, coal)));
    // Chosen and not agreed to: nothing happens.
    let had = own(&g);
    g.press(SQUARE);
    g.press(CIRCLE);
    assert_eq!((g.get(Of::Menu), own(&g), all(&g)), (0, had, before.0));
    assert_ne!(g.page(), Page::Trade);
}

/// More kinds than the list has room for: what the player has can always be seen, and nothing gets lost.
#[test]
fn a_seller_with_too_much() {
    let f = crowded(700);
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let mut g = start(&file, &f);
    f.items[..300].iter().for_each(|&i| _ = g.give(f.me, i, 1));
    g.run(f.trade);
    g.wait(0.1);
    assert_eq!((g.page(), g.get(Of::Theirs), g.get(Of::Listed)), (Page::Trade, 256, 512));
    within(&g.draw(&letters, &Hud::default()), &bytes, "trade");
    for side in [RIGHT, LEFT] {
        g.press(side);
        for _ in 0..300 {
            g.press(DOWN);
            g.press(SQUARE);
        }
        g.press(START);
        assert!(g.intact());
        within(&g.draw(&letters, &Hud::default()), &bytes, "trade");
    }
    assert!(leave(&mut g));
}

/// Opens something of the story or of the player's, at random.
fn something(g: &mut Game, f: &Full, r: &mut Random) {
    match r.below(24) {
        0 => g.run(f.name),
        1 => g.run(f.looks),
        2 => g.run(if r.below(3) == 0 { f.one_more } else { f.attributes }),
        3 => g.run(f.skills),
        4 => g.run(f.traits_menu),
        5 => g.run(f.all_again),
        6 | 7 => g.run(r.one(&f.messages)),
        8 => _ = g.talk_to(f.potter, r.one(&[0, f.tales, f.tale])),
        9 => g.activate(r.one(&[f.chest, f.locked]), f.me),
        10 => g.run(r.one(&f.fades)),
        11 => g.run(r.one(&f.notes)),
        12 => _ = if r.below(2) == 0 { g.give(f.me, f.pin, 1 + r.below(3) as i32) } else { g.give(f.me, r.one(&f.items), 1 + r.below(3) as i32) },
        13 => g.set_goal(r.one(&f.tasks[1..]), 10 * (1 + r.below(9) as i32), 1 + r.below(2) as i32, true),
        14 => g.award(r.below(200) as f32),
        15 => _ = g.hurt(f.me, r.below(20) as f32, f.potter),
        16 => g.open(r.one(&[Page::Title, Page::Pause, Page::Book, Page::Container, Page::Learn, Page::Perks, Page::Ending, Page::Rest]), f.chest),
        17 => _ = g.set_stage(r.one(&f.tasks), 100),
        18 => g.run(r.one(&f.aloud)),
        19 | 20 => g.run(r.one(&f.recipes)),
        21 => g.run(f.trade),
        22 => {
            g.give(f.me, f.pin, 1);
            g.activate(f.locked, f.me);
        }
        _ => _ = g.give(f.me, r.one(&f.items), -1),
    }
}
/// 28.5: who sleeps sees nothing but the page, who waits sees the room; both see until when.
#[test]
fn the_page_of_sleeping_and_waiting() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    for sleeps in [false, true] {
        let mut g = start(&file, &f);
        g.rests(sleeps);
        g.ready();
        g.ready();
        assert_eq!(g.page(), Page::Rest);
        let dark = |g: &Game| {
            let q = g.draw(&letters, &Hud::default());
            within(&q, &bytes, "resting");
            (q.list[..q.count as usize].iter().any(|q| (q.width, q.height, q.texture) == (640, 448, PLAIN) && q.color >> 24 >= 0x80), read(&q, &bytes))
        };
        let (covers, words) = dark(&g);
        assert!(!covers);
        assert!(words.iter().any(|w| w.contains(if sleeps { "8 hours, until " } else { "1 hour, until " })), "{words:?}");
        g.press(RIGHT);
        g.press(R1);
        let (_, words) = dark(&g);
        assert!(words.iter().any(|w| w.contains(if sleeps { "15 hours, until " } else { "8 hours, until " })), "{words:?}");
        g.press(CROSS);
        let (covers, words) = dark(&g);
        assert_eq!(covers, sleeps);
        assert!(words.iter().any(|w| w.contains(if sleeps { "You sleep" } else { "You wait" })), "{words:?}");
        g.press(CIRCLE);
        assert_ne!(g.page(), Page::Rest);
    }
}

/// 9.1 to 9.4: whatever is pressed, every page can be left, what comes out is valid, no press counts on two pages, and
/// nothing is drawn or written where it does not belong.
#[test]
fn random_presses() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let buttons = [CROSS, CROSS, CROSS, CIRCLE, SQUARE, TRIANGLE, UP, DOWN, DOWN, LEFT, RIGHT, RIGHT, L1, R1, L2, R2, START, SELECT];
    let mut most: BTreeMap<Page, (u32, u32)> = BTreeMap::new(); // frames and quads
    let (mut frames, mut changes, mut left) = (0, 0, 0);
    for seed in 1..=8u32 {
        let mut r = Random(seed * 7919);
        let mut g = start(&file, &f);
        let (mut held, mut total) = (0u16, 0);
        for i in 0..20_000 {
            frames += 1;
            let mut pressed = 0;
            if r.below(3) == 0 {
                held = if r.below(4) == 0 { 0 } else { r.one(&buttons) };
                pressed = held;
            }
            let stick = if r.below(40) == 0 { [r.below(3) as f32 - 1.0, r.below(3) as f32 - 1.0] } else { [0.0; 2] };
            if r.below(12) == 0 {
                something(&mut g, &f, &mut r);
            } else if i % 250 == 125 && (g.page() == Page::None || g.page() != Page::Talk && r.below(4) == 0) {
                // Not only when no page is there: that is one picture of a thousand here, and with other chances the terminal was never seen.
                leave(&mut g);
                g.set_value(40, 25.0);
                g.open(Page::Hack, f.ledger);
            }
            if r.below(60) == 0 {
                g.card(r.below(20) as i32);
            }
            if r.below(50) == 0 && g.page() != Page::Talk {
                let menu = g.get(Of::Menu);
                leave(&mut g); // or it would stand for ever where only a sum of seven leads on
                total += i32::from(menu == 1074 && g.get(Of::Menu) != 1074);
            }
            let (before, menu) = (g.page(), g.get(Of::Menu));
            let (busy, _) = g.frame(held, pressed, stick, FRAME);
            let now = g.page();
            assert!(busy || (before == Page::None && now == Page::None), "seed {seed}, frame {i}: walks behind {before:?}, {now:?}");
            // One press, one effect: at most one page of the story is closed or one answer given.
            assert!(g.get(Of::Closed) + g.get(Of::Chosen) <= 1, "seed {seed}, frame {i}: {before:?} to {now:?}");
            if now != before {
                changes += 1;
                // The page that has come has got nothing of this frame, and gets nothing of what is still held: as if nobody touched anything.
                let (mut a, mut b) = (g.copy(), g.copy());
                for _ in 0..8 {
                    a.frame(held, 0, stick, FRAME);
                    b.frame(0, 0, [0.0; 2], FRAME);
                }
                assert!(a.same(&b), "seed {seed}, frame {i}: {before:?} hands {held} on to {now:?}");
            }
            // Only a finished page leaves something behind, and that is valid.
            if menu == 1074 && g.get(Of::Menu) != 1074 {
                let sum: f32 = (5..12).map(|v| g.value(f.me, v)).sum();
                assert!(sum >= 40.0, "seed {seed}, frame {i}: {sum} points");
                total += 1;
            }
            if menu == 1048 && g.get(Of::Menu) != 1048 {
                let mut tags = g.tags().to_vec();
                tags.retain(|&t| t != 0);
                let n = tags.len();
                tags.sort_unstable();
                tags.dedup();
                assert!(n >= 3 && tags.len() == n && tags.iter().all(|t| (32..46).contains(t)), "{tags:?}");
            }
            if menu == 1051 && g.get(Of::Menu) != 1051 {
                let name = g.name();
                assert!(name.iter().any(|&c| c > b' ') && name.len() <= 20 && name.last() != Some(&b' ') && name[0] != b' ', "{name:?}");
            }
            assert!(f.traits.iter().filter(|&&t| g.perk(t)).count() <= 2);
            valid(&g, &f);
            if i % 4 == 0 {
                let mut hud = Hud { yaw: r.below(628) as f32 / 100.0, hurt: r.below(2) as f32, rounds: 3, spare: 20, known: r.below(5) as i32, mark_count: 1, ..Default::default() };
                if r.below(2) == 0 {
                    (hud.name, hud.verb) = (c"Something with a name".as_ptr(), c"Use".as_ptr());
                }
                let q = g.draw(&letters, &hud);
                within(&q, &bytes, &format!("seed {seed}, frame {i}, {now:?}"));
                let e = most.entry(now).or_default();
                *e = (e.0 + 1, e.1.max(q.count));
            }
            if i % 37 == 0 {
                let mut c = g.copy();
                let page = c.page();
                if page == Page::Talk {
                    // A talk has an end for who chooses at random, too; here only: its answers can be given.
                    (0..200).for_each(|_| c.press(CROSS));
                    assert!(c.page() != Page::Talk || c.get(Of::Speaking) < 2);
                } else {
                    assert!(leave(&mut c), "seed {seed}, frame {i}: {page:?} cannot be left");
                    left += 1;
                }
                assert!(c.intact());
            }
        }
        assert!(g.intact() && total > 3, "seed {seed}: {total} characters");
    }
    println!("{frames} frames, {changes} changes of page, left {left} times; drawn, most quads: {most:?}");
    let unseen: Vec<_> = PAGES.iter().filter(|p| **p != Page::Aim && !most.contains_key(p)).collect();
    assert!(unseen.is_empty(), "not every page was seen: {unseen:?}");
}

/// What the page of aimed fire shows of an enemy with these parts: name, percent, shots.
fn aim(who: &'static CStr, points: [f32; 3], left: i32, at: u8, of: &[(&'static CStr, u8, u8)]) -> Aim {
    let mut a = Aim { points: points[0], all: points[1], reserved: points[2], name: who.as_ptr(), health: 0.6, at, left, can_go: points[2] > 0.0, does: if of.is_empty() { std::ptr::null() } else { c"Breaks: drops the weapon".as_ptr() }, parts: of.len() as u8, ..Default::default() };
    of.iter().enumerate().for_each(|(i, &(name, chance, queued))| a.part[i] = AimPart { name: name.as_ptr(), chance, queued, whole: chance.wrapping_mul(37) % 101 });
    a
}

/// 21.27 and 21.28: the book's page of the limbs says how each one is, what it does, and which medicine there is; that is used on one, which gets all of it, or
/// on all of them. Without the table for aimed fire there is no such page.
#[test]
fn the_page_of_the_limbs_heals() {
    let f = with_splints();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let mut g = start(&file, &f);
    let said = |g: &Game| {
        let q = g.draw(&letters, &Hud::default());
        within(&q, &bytes, "limbs");
        read(&q, &bytes)
    };
    let has = |words: &[String], w: &str| words.iter().any(|s| s == w);
    g.press(SELECT);
    assert!(!has(&said(&g), "Limbs"));
    for _ in 0..4 { g.press(R1); }
    assert_eq!(g.get(Of::Tab), 0, "four pages");
    g.press(SELECT);
    let (bread, salt) = (f.items[5], f.items[13]);
    g.give(f.me, bread, 40 - g.count(f.me, bread));
    g.give(f.me, salt, 1 - g.count(f.me, salt));
    g.hurt(f.me, 50.0, 0);
    for (limb, points) in [(25, 30.0), (28, 100.0), (29, 5.0)] { g.limb(f.me, limb, points); }
    let health = g.value(f.me, 16);
    g.press(SELECT);
    g.press(L1);
    let words = said(&g);
    println!("{words:?}");
    for w in ["Limbs", "Head", "Body", "Left arm", "Right arm", "Left leg", "Right leg", "70", "95", "100", "broken", "When it is broken:", "Bread", "Salt", "39", "heal it", "heal all"] {
        assert!(has(&words, w) || w == "39", "{w} is missing in {words:?}");
    }
    g.press(CROSS);
    assert_eq!((g.value(f.me, 25), g.value(f.me, 28), g.value(f.me, 16)), (82.0, 0.0, health + 12.0), "one limb gets all of it, the others nothing");
    for _ in 0..3 { g.press(DOWN); }
    assert!(has(&said(&g), "Broken now:"));
    g.press(CROSS);
    assert_eq!((g.value(f.me, 25), g.value(f.me, 28), g.count(f.me, bread)), (82.0, 12.0, 38));
    assert!(!has(&said(&g), "Broken now:"));
    g.press(SQUARE);
    assert_eq!((25..=30).map(|v| g.value(f.me, v)).collect::<Vec<_>>(), [100.0; 6]);
    assert_eq!((g.count(f.me, salt), g.count(f.me, bread)), (0, 38), "the one that mends all of them");
    g.press(CROSS);
    g.press(SQUARE);
    assert_eq!(g.count(f.me, bread), 38, "nothing is used on what is whole");
    assert!(has(&said(&g), "nothing"));
}

/// 26.3 in the bag: what is worn shows how much is left of it, TRIANGLE mends it with another one of its kind, and without one there is no such button.
#[test]
fn a_worn_weapon_is_mended_in_the_bag() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let mut g = start(&file, &f);
    let sling = f.items[1];
    let have: Vec<_> = g.all(story::Kind::Item).into_iter().map(|i| (i, g.count(f.me, i))).filter(|h| h.1 > 0).collect();
    have.into_iter().for_each(|(i, n)| _ = g.give(f.me, i, -n));
    g.give(f.me, sling, 1);
    g.wear_out(f.me, sling, 30.2);
    let said = |g: &Game| {
        let q = g.draw(&letters, &Hud::default());
        within(&q, &bytes, "bag");
        read(&q, &bytes)
    };
    let has = |words: &[String], w: &str| words.iter().any(|s| s == w);
    g.press(SELECT);
    g.press(R1);
    let words = said(&g);
    println!("{words:?}");
    assert!(has(&words, "Condition") && has(&words, "70 %") && !has(&words, "mend"));
    g.press(TRIANGLE);
    assert!((g.condition(f.me, sling) - 0.698).abs() < 1e-4);
    g.give(f.me, sling, 1);
    assert!(has(&said(&g), "mend") && has(&said(&g), "close"), "all six fit: {:?}", said(&g));
    g.press(TRIANGLE);
    assert_eq!((g.condition(f.me, sling), g.count(f.me, sling)), (1.0, 1));
    let words = said(&g);
    assert!(has(&words, "100 %") && !has(&words, "mend"));
    // Hardly worn is not new, and nearly broken not broken.
    g.wear_out(f.me, sling, 0.1);
    assert!(has(&said(&g), "99 %"));
    g.wear_out(f.me, sling, 99.8);
    assert!(has(&said(&g), "1 %"));
    g.wear_out(f.me, sling, 1.0);
    assert!(has(&said(&g), "0 %"));
}

/// 27.3 in the bag: it asks first and says how long it lies there; one or all, and nothing in the air.
#[test]
fn the_bag_says_what_is_put_down() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let mut g = start(&file, &f);
    let sling = f.items[1];
    let have: Vec<_> = g.all(story::Kind::Item).into_iter().map(|i| (i, g.count(f.me, i))).filter(|h| h.1 > 0).collect();
    have.into_iter().for_each(|(i, n)| _ = g.give(f.me, i, -n));
    g.give(f.me, sling, 4);
    let says = |g: &Game, w: &str| {
        let q = g.draw(&letters, &Hud::default());
        within(&q, &bytes, "bag");
        read(&q, &bytes).join(" ").contains(w)
    };
    let (asks, long) = ("Put it down here?", "Ten minutes after you leave, it is gone. A chest keeps it.");
    g.press(SELECT);
    g.press(R1);
    assert!(says(&g, "put down") && !says(&g, asks));
    g.press(SQUARE);
    assert!(says(&g, asks) && says(&g, long));
    g.press(CIRCLE);
    assert_eq!((says(&g, asks), g.count(f.me, sling), g.laid()), (false, 4, 0));
    for (button, left) in [(SQUARE, 3), (TRIANGLE, 0)] {
        g.press(SQUARE);
        g.press(button);
        assert_eq!((g.count(f.me, sling), g.laid()), (left, 1), "on one pile");
    }
    g.give(f.me, sling, 1);
    g.wait(0.1);
    g.stands(false);
    g.press(SQUARE);
    assert!(says(&g, "Not in the air.") && !says(&g, asks));
    g.press(SQUARE);
    assert_eq!((g.count(f.me, sling), g.laid()), (1, 1));
}

/// 9.4 on the page of aimed fire: whatever numbers and names come, all of it stands in the picture and no word on another.
#[test]
fn the_page_of_aimed_fire_holds_whatever_comes() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let mut g = start(&file, &f);
    g.open(Page::Aim, 0);
    g.wait(1.0);
    assert_eq!(g.page(), Page::Aim);
    let names = [c"head", c"right forearm", c"a part with a name far too long for its row", c"", c"W"];
    let mut r = Random(4711);
    for i in 0..3000 {
        let of: Vec<_> = (0..r.below(9)).map(|_| (r.one(&names), r.below(101) as u8, r.below(17) as u8)).collect();
        let all = r.below(200) as f32;
        let who = r.one(&[c"Lizard", c"Somebody whose name is far longer than any plate could ever hold it, and longer", c""]);
        let sheet = aim(who, [r.below(200) as f32, all, r.below(200) as f32], r.below(1000) as i32, r.below(of.len().max(1) as u32) as u8, &of);
        let sheet = Aim { health: r.below(101) as f32 / 100.0, name: if r.below(9) == 0 { std::ptr::null() } else { sheet.name }, kind: r.below(3) as u8, special: [r.below(3) as f32 * 1.25, r.below(90) as f32], fells: r.below(2) == 0, burst: [r.below(4) as f32 * 2.5, r.below(3) as f32 * 9.6], near: r.below(2) == 0, ..sheet };
        let hud = Hud { rounds: 3, spare: r.below(2000) as i32, aim: sheet, ..Default::default() };
        within(&g.draw(&letters, &hud), &bytes, &format!("sheet {i}"));
    }
    // Every part is named with its chance; what cannot be hit says so.
    let hud = Hud { rounds: 6, spare: 20, aim: aim(c"Lizard", [60.0, 80.0, 17.0], 5, 1, &[(c"head", 34, 1), (c"body", 95, 0), (c"tail", 0, 0)]), ..Default::default() };
    let said = read(&g.draw(&letters, &hud), &bytes);
    println!("{said:?}");
    for word in ["Lizard", "head", "34 %", "body", "95 %", "tail", "hidden", "queue a shot", "go", "Breaks: drops the weapon"] {
        assert!(said.iter().any(|w| w == word), "{word} is missing in {said:?}");
    }
    // The special blow says what it does and costs, and SQUARE queues it; without one there is not a word of it.
    let club = Hud { aim: Aim { kind: 1, special: [1.25, 38.0], fells: true, ..hud.aim }, ..hud };
    let blow = read(&g.draw(&letters, &club), &bytes);
    for word in ["125 % harm, 38 AP, staggers", "queue a blow", "special", "go"] {
        // The space after a comma is too narrow for `read` to see it always.
        assert!(blow.iter().any(|w| w.replace(' ', "") == word.replace(' ', "")), "{word} is missing in {blow:?}");
    }
    assert!(!said.iter().any(|w| w.to_lowercase().contains("special")));
    // 45.1: what is thrown and bursts says when and how far, and in the colour of a warning that the player is in it.
    let squeezed = |words: &[String]| words.iter().map(|w| w.replace(' ', "")).collect::<Vec<_>>().join("|");
    assert!(!squeezed(&said).contains("goesoffafter") && !squeezed(&said).contains("youareinit"));
    let bomb = Hud { aim: Aim { kind: 2, burst: [5.0, 10.7], ..hud.aim }, ..hud };
    let far = squeezed(&read(&g.draw(&letters, &bomb), &bytes));
    assert!(far.contains("goesoffafter5s,reaches11m") && !far.contains("youareinit"), "{far}");
    let near = Hud { aim: Aim { near: true, burst: [0.0, 4.3], ..bomb.aim }, ..bomb };
    let q = g.draw(&letters, &near);
    within(&q, &bytes, "near");
    let near = squeezed(&read(&q, &bytes));
    assert!(near.contains("reaches4m") && near.contains("youareinit") && !near.contains("goesoffafter"), "{near}");
    // Two parts never read alike: a beast's legs have two words, and only the second tells them apart. As many shots as there may be take nothing from them.
    let legs = [c"Right foreleg", c"Right hind leg", c"Left foreleg", c"Left hind leg"];
    for queued in [0, 3, 8] {
        let hud = Hud { rounds: 6, spare: 20, aim: aim(c"Lizard", [60.0, 80.0, 17.0], 5, 1, &legs.map(|l| (l, 100, queued))), ..Default::default() };
        let q = g.draw(&letters, &hud);
        within(&q, &bytes, "legs");
        let said = read(&q, &bytes);
        for l in legs.map(|l| l.to_str().unwrap()) {
            assert!(said.iter().any(|w| w == l), "{l} is cut with {queued} shots: {said:?}");
        }
    }
    // With an empty weapon SQUARE does nothing here: the world's call to reload is not for this page, nor are its other words.
    let empty = Hud { rounds: 0, aim: aim(c"Lizard", [60.0, 80.0, 0.0], 0, 1, &[(c"head", 34, 0), (c"body", 95, 0)]), ..hud };
    let page = read(&g.draw(&letters, &empty), &bytes);
    assert!(!page.iter().any(|w| w == "Reload"), "the world calls into the page: {page:?}");
    // The name and the bar of whom the player has just hit (24.2), a hint for the fight (24.9) and what is under the cross are for who walks, not for this page.
    let more = Hud { hit_name: c"Target".as_ptr(), hit_health: 0.5, hit_tag: 3, fight_hint: 1, ..hud };
    assert_eq!(read(&g.draw(&letters, &more), &bytes), said);
}

/// 45.1: the blast line (fuse and reach, warning and "you are in it") fits the aimed-fire page in every case.
#[test]
fn aimed_blast_line_fits_its_page() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let mut g = start(&file, &f);
    g.open(Page::Aim, 0);
    g.wait(1.0);
    let names = [c"head", c"body", c"a part with a name far too long for its row", c""];
    let mut r = Random(7741);
    for i in 0..1500 {
        let parts: Vec<_> = (0..r.below(9)).map(|_| (r.one(&names), r.below(101) as u8, r.below(17) as u8)).collect();
        let fuse = [0.0, 0.25, 1.8, 5.0, 12.5, 60.0][r.below(6) as usize];
        let radius = [1.0, 35.0, 70.0, 260.0, 770.0, 1400.0, 9000.0, 65535.0][r.below(8) as usize];
        let warn = r.below(2) == 0;
        let sheet = Aim {
            burst: [fuse, radius / 70.0],
            near: warn,
            does: if r.below(2) == 0 { c"Breaks: drops the weapon".as_ptr() } else { std::ptr::null() },
            ..aim(c"Somebody whose name is far longer than any plate could ever hold it", [r.below(200) as f32, 100.0, r.below(200) as f32], r.below(10) as i32, 0, &parts)
        };
        let hud = Hud { rounds: 3, spare: 20, aim: sheet, ..Default::default() };
        let q = g.draw(&letters, &hud);
        within(&q, &bytes, &format!("blast sheet {i}"));
        let said = read(&q, &bytes).join(" ");
        assert!(said.contains("reaches"), "{i}: {said}");
        if fuse > 0.0 {
            assert!(said.contains("goes off after"), "{i}: {said}");
        }
        if warn {
            assert!(said.contains("you are in it"), "{i}: {said}");
        } else {
            assert!(!said.contains("you are in it"), "{i}: {said}");
        }
    }
    // The words the order gives as an example, and no fuse: only the reach.
    let hud = Hud { rounds: 3, spare: 20, aim: Aim { burst: [5.0, 770.0 / 70.0], near: true, ..aim(c"Lizard", [60.0, 80.0, 0.0], 5, 0, &[(c"head", 34, 0), (c"body", 95, 0)]) }, ..Default::default() };
    let said = read(&g.draw(&letters, &hud), &bytes).join(" ");
    for w in ["goes off after 5 s", "reaches 11 m", "you are in it"] {
        assert!(said.contains(w), "{w} is missing in {said:?}");
    }
    let hud = Hud { aim: Aim { burst: [0.0, 140.0 / 70.0], near: false, ..hud.aim }, ..hud };
    let said = read(&g.draw(&letters, &hud), &bytes).join(" ");
    assert!(said.contains("reaches 2 m") && !said.contains("goes off after") && !said.contains("you are in it"), "{said:?}");
}

/// 9.5: a text is broken into lines when it comes, not again while it stands.
#[test]
fn lines_are_broken_once() {
    let f = full();
    let (file, (letters, _)) = (Aligned::new(&f.bytes), font());
    let hud = Hud::default();
    let mut checked = 0;
    let mut stands = |g: &mut Game, what: &str| {
        g.frame(0, 0, [0.0; 2], FRAME);
        g.draw(&letters, &hud);
        let before = (g.page(), g.get(Of::Breaks));
        for _ in 0..20 {
            g.frame(0, 0, [0.0; 2], FRAME);
            g.draw(&letters, &hud);
        }
        assert_eq!((g.page(), g.get(Of::Breaks)), before, "{what}");
        checked += 1;
    };
    for (i, code) in [f.name, f.looks, f.attributes, f.skills, f.traits_menu].into_iter().chain(f.messages.iter().copied()).chain(f.recipes).chain([f.trade]).enumerate() {
        let mut g = start(&file, &f);
        g.run(code);
        g.wait(if [5, 6, 14, 15].contains(&i) { 2.6 } else { 0.1 }); // notes: until what somebody calls meanwhile is over
        stands(&mut g, &format!("page {i}"));
    }
    let mut g = start(&file, &f);
    g.set_goal(f.tasks[1], 10, 1, true);
    g.press(SELECT);
    for _ in 0..4 {
        stands(&mut g, "book");
        g.press(R1);
    }
    let mut g = start(&file, &f);
    g.talk_to(f.potter, f.tale);
    stands(&mut g, "talk");
    let mut g = start(&file, &f);
    g.talk_to(f.potter, f.tales);
    g.wait(3.0);
    stands(&mut g, "answers");
    println!("{checked} pages");
}

/// 9.4: texts that are far too long, with the narrowest letters: cut with a sign, never more quads than there may be.
#[test]
fn whatever_the_texts_are() {
    let f = full();
    let (letters, bytes) = font();
    // Where the ellipsis lies in the font's picture, in both sizes.
    let u = |at: usize| u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
    let font = u(8);
    let signs: Vec<_> = (0..2).map(|size| font + u(font + u(font + 12) + size * 16 + 8) + (0x85 - 32) * 8).map(|g| (u16::from_le_bytes([bytes[g], bytes[g + 1]]), u16::from(bytes[g + 2]))).collect();
    let mut most = 0;
    let small = font + u(font + u(font + 12) + 8);
    let narrow = (33..=255u8).filter(|c| bytes[small + (usize::from(*c) - 32) * 8 + 3] > 0).min_by_key(|c| bytes[small + (usize::from(*c) - 32) * 8 + 7]).unwrap();
    // Our narrowest letter takes 4 dots, which no page can fill the list with; one of 2 can.
    let mut squeezed = bytes.clone();
    squeezed[small + (usize::from(narrow) - 32) * 8 + 7] = 2;
    let squeezed = Aligned::new(&squeezed);
    for (letters, letter) in [(&squeezed, narrow), (&letters, narrow)].into_iter().chain([b'i', b'.', b'W', b' ', b'\n', 0xff, 1, b'%', b'&'].map(|c| (&letters, c))) {
        // All letters of the story: every text is as long as before or, with the ends gone, runs on into the next ones.
        for run_on in [false, true] {
            let mut told = f.bytes.clone();
            let u = |b: &[u8], at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize;
            let (from, count) = (u(&told, 24), u(&told, 28));
            for t in &mut told[from..from + count - 1] {
                if run_on || *t != 0 {
                    *t = letter;
                }
            }
            let file = Aligned::new(&told);
            let mut g = start(&file, &f);
            f.items.iter().for_each(|&i| _ = g.give(f.me, i, 1));
            f.notes.iter().for_each(|&n| g.run(n));
            (1..10).for_each(|i| g.set_goal(f.tasks[1], 10 * i, 1, true));
            g.award(300.0);
            let hud = Hud::default();
            let mut look = |g: &mut Game| {
                g.frame(0, 0, [0.0; 2], FRAME);
                let q = g.draw(letters, &hud);
                sound(&q, &bytes, &format!("{letter} {run_on} {:?}", g.page()));
                most = most.max(q.count);
                // Texts without an end: that they are cut must be seen.
                if run_on && (letter == b'i' || letter == narrow) && !matches!(g.page(), Page::None | Page::Title | Page::Pause | Page::Name) {
                    assert!(q.list[..q.count as usize].iter().any(|q| signs.contains(&(q.u, q.v))), "{:?} is cut without a sign", g.page());
                }
            };
            look(&mut g);
            g.press(SELECT);
            for _ in 0..4 {
                look(&mut g);
                g.press(R1);
            }
            g.press(TRIANGLE);
            look(&mut g);
            for (page, of) in [(Page::Container, f.chest), (Page::Title, 0), (Page::Pause, 0)] {
                g.open(page, of);
                look(&mut g);
            }
            g.open(Page::None, 0);
            for code in [f.name, f.looks, f.attributes, f.skills, f.traits_menu, f.recipes[0], f.recipes[1], f.trade].into_iter().chain(f.messages.iter().copied()) {
                let mut g = start(&file, &f);
                g.run(code);
                g.wait(0.1);
                (0..3).for_each(|_| look(&mut g));
            }
            for topic in [f.tale, f.tales] {
                let mut g = start(&file, &f);
                g.talk_to(f.potter, topic);
                look(&mut g);
                (0..40).for_each(|_| g.press(CROSS));
                look(&mut g);
            }
        }
    }
    println!("at most {most} quads");
}

/// More kinds of things and more notes than the menus' list holds: nothing is written beside it, nothing gets lost, all can be reached.
#[test]
fn more_than_a_list_holds() {
    let f = crowded(700);
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let mut g = start(&file, &f);
    let both = |g: &Game| f.items.iter().map(|&i| g.count(f.chest, i) + g.count(f.me, i)).collect::<Vec<_>>();
    let all = both(&g);
    g.activate(f.chest, f.me);
    g.wait(0.1);
    assert_eq!((g.page(), g.get(Of::Theirs)), (Page::Container, 256));
    for _ in 0..3 {
        g.press(TRIANGLE);
        assert!(g.intact() && both(&g) == all);
        within(&g.draw(&letters, &Hud::default()), &bytes, "chest");
    }
    assert_eq!((g.get(Of::Theirs), g.get(Of::Listed)), (0, 512));
    g.press(CIRCLE);
    f.notes.iter().for_each(|&n| g.run(n));
    g.press(SELECT);
    for _ in 0..4 {
        assert!(g.intact() && g.get(Of::Listed) <= 512);
        within(&g.draw(&letters, &Hud::default()), &bytes, "book");
        g.press(R1);
    }
    assert!(leave(&mut g));
}

/// A damaged story that the engine takes anyway does no harm in the menus either.
#[test]
fn damaged_stories_do_no_harm() {
    let f = full();
    let (letters, _) = font();
    let mut r = Random(5);
    let (mut played, mut refused) = (0, 0);
    let codes: Vec<_> = [f.name, f.looks, f.attributes, f.skills, f.traits_menu, f.all_again, f.recipes[0], f.recipes[1], f.trade].into_iter().chain(f.messages.iter().copied()).chain(f.fades.iter().copied()).chain(f.notes.iter().copied()).collect();
    for _ in 0..3000 {
        let mut b = f.bytes.clone();
        for _ in 0..1 + r.below(4) {
            let at = r.below(b.len() as u32) as usize;
            b[at] = r.next() as u8;
        }
        let file = Aligned::new(&b);
        let Ok(mut g) = Game::new(&file) else {
            refused += 1;
            continue;
        };
        played += 1;
        g.enter(f.hall);
        for _ in 0..12 {
            match r.below(6) {
                0 => _ = g.talk_to(f.potter, r.one(&[0, f.tales, f.tale])),
                1 => g.open(r.one(&[Page::Pause, Page::Book, Page::Container, Page::Learn, Page::Perks]), f.chest),
                2 => f.items.iter().for_each(|&i| _ = g.give(f.me, i, 1)),
                _ => _ = g.run_if_there(r.one(&codes)),
            }
            for _ in 0..12 {
                g.press(r.one(&[CROSS, CROSS, START, DOWN, RIGHT, R1, R2, SQUARE, TRIANGLE]));
                assert!(g.draw(&letters, &Hud::default()).count as usize <= MOST_QUADS);
            }
        }
        assert!(g.intact());
    }
    println!("{refused} refused, {played} played");
    assert!(played > 500);
}

/// Every page as a picture, for the eyes: build/menus/*.png.
#[test]
fn pictures() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../build/menus");
    std::fs::create_dir_all(&dir).unwrap();
    let plain = Hud::default();
    let shot = |g: &Game, name: &str, hud: &Hud| {
        let q = g.draw(&letters, hud);
        within(&q, &bytes, name);
        let picture = paint::paint(&q, &bytes, paint::room);
        paint::write(&dir.join(format!("{name}.png")), &picture);
        println!("{name}: {} quads", q.count);
        let bare = paint::paint(&Quads { count: 0, list: q.list, picture: std::ptr::null() }, &bytes, paint::room);
        assert!(picture.iter().zip(&bare).filter(|(a, b)| a != b).count() > 2000, "{name} is empty");
    };
    let fresh = || {
        let mut g = start(&file, &f);
        g.rename("Runa");
        g
    };
    let page = |code, name: &str, presses: &[u16]| {
        let mut g = fresh();
        g.run(code);
        g.wait(0.3);
        for &b in presses {
            g.draw(&letters, &plain);
            g.press(b);
        }
        shot(&g, name, &plain);
    };
    page(f.name, "name", &[DOWN, RIGHT, RIGHT, CROSS]);
    page(f.name, "name_refused", &[SQUARE, SQUARE, SQUARE, SQUARE, START]);
    page(f.looks, "looks", &[DOWN]);
    page(f.attributes, "attributes", &[DOWN, DOWN, DOWN, DOWN, RIGHT, RIGHT, START]);
    page(f.skills, "skills", &[CROSS, DOWN, DOWN, CROSS]);
    page(f.skills, "skills_refused", &[CROSS, DOWN, CROSS, DOWN, CROSS, DOWN, DOWN, DOWN, CROSS]);
    page(f.skills, "skills_kept", &[CROSS, DOWN, CROSS, DOWN, CROSS, START]);
    page(f.traits_menu, "traits", &[DOWN, CROSS]);
    page(f.recipes[1], "recipes", &[DOWN, DOWN, DOWN]);
    page(f.trade, "trade_poor", &[DOWN, DOWN, SQUARE, UP, CROSS, START]);
    // The bag with its places (24.16, 24.17): opened the first time, with three given and one refused; and the sign beside the health.
    let armed = with_weapons();
    let armed_file = Aligned::new(&armed.bytes);
    let mut g = start(&armed_file, &armed);
    (0..17).for_each(|i| _ = g.give(armed.me, armed.items[i], 1 + i32::from((5..8).contains(&i)) * 3));
    g.press(SELECT);
    g.press(R1);
    let to = |g: &mut Game, i: usize| (0..40).for_each(|_| if g.selected() != armed.items[i] { g.press(DOWN) });
    to(&mut g, 11);
    shot(&g, "bag_places_first", &plain);
    [11, 12, 5].into_iter().for_each(|i| { to(&mut g, i); g.press(R2) });
    shot(&g, "bag_places_some", &plain);
    [13, 14, 15, 16].into_iter().for_each(|i| { to(&mut g, i); g.press(R2) });
    shot(&g, "bag_places_full", &plain);
    let mut g = start(&armed_file, &armed);
    g.give(armed.me, armed.items[5], 4);
    g.quick().aid = armed.items[5];
    g.hurt(armed.me, 60.0, armed.potter);
    g.frame(0, 0, [0.0; 2], FRAME);
    shot(&g, "up_sign", &Hud { rounds: 6, spare: 42, ..Default::default() });
    let mut g = fresh();
    f.items.iter().zip([7, 1, 2, 1, 3, 4, 1]).for_each(|(&i, n)| _ = g.give(f.me, i, n));
    g.run(f.trade);
    g.wait(0.3);
    [DOWN, CROSS, RIGHT, DOWN, DOWN, SQUARE].iter().for_each(|&b| g.press(b));
    shot(&g, "trade", &plain);
    for (name, held, frames) in [("lock", 0, 40), ("lock_holds", CROSS, 25), ("lock_broken", CROSS, 60)] {
        let mut g = fresh();
        g.give(f.me, f.pin, 4);
        g.activate(f.locked, f.me);
        g.wait(0.3);
        // Away from where it opens.
        let to = if g.get(Of::LockMiddle) > 9000 { -1.0 } else { 1.0 };
        (0..12).for_each(|_| _ = g.frame(0, 0, [to, 0.0], FRAME));
        (0..frames).for_each(|_| _ = g.frame(held, 0, [0.0; 2], FRAME));
        shot(&g, name, &plain);
    }
    let mut g = fresh();
    g.open(Page::Aim, 0);
    g.wait(0.5);
    let person = [(c"head", 34, 0), (c"body", 95, 2), (c"left arm", 61, 0), (c"right arm", 58, 1), (c"left leg", 0, 0), (c"right leg", 72, 0)];
    let still: Vec<_> = person.iter().map(|&(n, c, _)| (n, c, 0)).collect();
    shot(&g, "aim", &Hud { rounds: 6, spare: 42, aim: aim(c"Highwayman", [75.0, 75.0, 0.0], 6, 0, &still), ..Default::default() });
    shot(&g, "aim_queue", &Hud { rounds: 6, spare: 42, aim: aim(c"Highwayman", [75.0, 80.0, 51.0], 3, 1, &person), ..Default::default() });
    shot(&g, "aim_blow", &Hud { rounds: -1, aim: Aim { kind: 1, special: [1.25, 38.0], fells: true, ..aim(c"Highwayman", [75.0, 80.0, 25.0], 15, 1, &person) }, ..Default::default() });
    shot(&g, "aim_spent", &Hud { rounds: 1, spare: 0, aim: aim(c"Lizard", [11.0, 75.0, 0.0], 1, 1, &[(c"head", 12, 0), (c"body", 55, 0), (c"tail", 0, 0)]), ..Default::default() });
    page(f.messages[2], "box_plain", &[]);
    page(f.messages[3], "box_long", &[R2]);
    page(f.messages[4], "box_many", &[DOWN]);
    page(f.messages[6], "box_long_buttons", &[]);
    page(f.messages[7], "box_strange", &[]);

    let mut g = fresh();
    g.talk_to(f.potter, f.tale);
    g.frame(0, 0, [0.0; 2], FRAME);
    shot(&g, "talk", &plain);
    let mut g = fresh();
    g.talk_to(f.potter, f.tales);
    g.wait(3.0);
    shot(&g, "talk_answers", &plain);
    (0..3).for_each(|_| g.press(DOWN));
    shot(&g, "talk_answers_long", &plain);
    let mut g = fresh();
    g.talk_to(f.potter, 0);
    g.wait(9.0);
    shot(&g, "talk_two_answers", &plain);
    // 39.4: the key of CIRCLE where it leaves the talk, while she speaks and with the answers; and where it cannot.
    let mut g = fresh();
    g.talk_to(f.potter, f.tale + 2);
    g.frame(0, 0, [0.0; 2], FRAME);
    shot(&g, "talk_leave", &plain);
    let to_answers = |g: &mut Game| {
        for _ in 0..30 * 60 {
            if g.get(Of::Choosing) == 1 {
                break;
            }
            if g.get(Of::Speaking) == 1 {
                g.press(CROSS);
            } else {
                g.frame(0, 0, [0.0; 2], FRAME);
            }
        }
        assert_eq!(g.get(Of::Choosing), 1, "the answers came");
    };
    let mut g = fresh();
    g.talk_to(f.potter, f.tales + 18);
    to_answers(&mut g);
    shot(&g, "talk_answers_leave", &plain);
    let mut g = fresh();
    g.talk_to(f.potter, f.no_way_out.asks);
    to_answers(&mut g);
    g.press(CIRCLE);
    shot(&g, "talk_no_way_out", &plain);

    let mut g = fresh();
    g.give(f.me, f.items[0], 12);
    for (i, &item) in f.items.iter().enumerate() {
        g.give(f.me, item, 1 + (i as i32 * 5) % 4);
    }
    f.notes.iter().for_each(|&n| g.run(n));
    (1..8).for_each(|i| g.set_goal(f.tasks[1], 10 * i, 1, true));
    g.set_goal(f.tasks[1], 10, 2, true);
    g.set_goal(f.tasks[2], 10, 1, true);
    g.set_goal(f.tasks[3], 10, 1, true);
    g.set_stage(f.tasks[3], 100);
    g.award(230.0);
    g.hurt(f.me, 60.0, f.potter);
    g.press(SELECT);
    shot(&g, "book_me", &plain);
    g.press(TRIANGLE);
    (0..4).for_each(|_| g.press(RIGHT));
    shot(&g, "learn", &plain);
    g.press(CIRCLE);
    g.press(R1);
    g.press(CROSS);
    shot(&g, "book_bag", &plain);
    (0..5).for_each(|_| g.press(DOWN));
    g.press(SQUARE);
    shot(&g, "book_bag_asks", &plain);
    g.press(CIRCLE);
    g.press(R1);
    shot(&g, "book_tasks", &plain);
    g.press(R1);
    shot(&g, "book_notes", &plain);
    for (limb, points) in [(25, 35.0), (28, 80.0), (29, 100.0)] { g.limb(f.me, limb, points); }
    g.press(R1);
    (0..4).for_each(|_| g.press(DOWN));
    shot(&g, "book_limbs", &plain);
    g.press(CIRCLE);
    g.activate(f.chest, f.me);
    g.wait(0.1);
    g.press(DOWN);
    shot(&g, "container", &plain);

    let mut g = fresh();
    g.open(Page::Title, 0);
    g.wait(0.1);
    shot(&g, "title", &plain);
    g.titled();
    shot(&g, "title_picture", &plain);
    // 49.1: the options over the title, and the line under the four rows.
    g.press(UP);
    g.press(CROSS);
    shot(&g, "title_options_picture", &plain);
    let mut g = fresh();
    g.open(Page::Title, 0);
    g.wait(0.1);
    g.press(UP);
    g.press(CROSS);
    shot(&g, "title_options", &plain);
    g.press(CIRCLE);
    (0..2).for_each(|_| g.press(DOWN)); // from Options round to Continue
    g.frame(CROSS, CROSS, [0.0; 2], FRAME);
    shot(&g, "title_no_game", &plain);
    let mut g = fresh();
    g.press(START);
    shot(&g, "pause", &plain);
    g.press(DOWN);
    g.press(CROSS);
    shot(&g, "options", &plain);
    g.press(CIRCLE);
    (0..3).for_each(|_| g.press(DOWN));
    g.press(CROSS);
    shot(&g, "leave", &plain);
    let mut g = fresh();
    g.offers(true, true);
    g.press(START);
    g.press(DOWN);
    g.press(DOWN);
    g.card(SAVING);
    shot(&g, "saving", &plain);
    let mut g = fresh();
    g.press(START);
    (0..3).for_each(|_| g.press(DOWN));
    g.press(CROSS);
    let hall = i32::from(f.hall);
    let saves = [[4, 0, 1, 7, 2900, 2, hall], [4, 0, 0, 6, 1500, 1, hall], [4, 1, 0, 3, 7300, 4, 0]];
    g.cards(LISTED, 0, 0, 0, &saves, c"Ansa");
    g.press(DOWN);
    shot(&g, "load", &plain);
    let mut g = fresh();
    g.offers(true, true);
    g.press(START);
    (0..2).for_each(|_| g.press(DOWN));
    g.press(CROSS);
    shot(&g, "save-looking", &plain);
    for (news, name) in [(READY, "save"), (EMPTY, "save-format"), (FULL, "save-full"), (NOT_FORMATTED, "save-strange"), (GONE, "save-gone")] {
        let mut g = g.copy();
        g.cards(news, 0, 0, 58, if news == READY { &saves[..2] } else { &[] }, c"Ansa");
        g.ready();
        shot(&g, name, &plain);
    }
    let mut g = fresh();
    g.card(GONE);
    shot(&g, "save-gone-walking", &plain);
    let mut g = fresh();
    g.died(f.hall, false);
    g.wait(0.7);
    shot(&g, "died", &plain);

    let mut hud = Hud { name: c"Ansa".as_ptr(), verb: c"talk to".as_ptr(), yaw: 1.2, rounds: 6, spare: 48, mark_count: 3, ..Default::default() };
    hud.marks[0] = Mark { yaw: 0.9, kind: 0 };
    hud.marks[1] = Mark { yaw: 1.9, kind: 1 };
    hud.marks[2] = Mark { yaw: 0.4, kind: 2 };
    let mut g = fresh();
    g.set_goal(f.tasks[1], 10, 1, true);
    g.hurt(f.me, 80.0, f.potter);
    g.wait(0.7);
    shot(&g, "walking", &hud);
    g.give(f.me, f.items[1], 1);
    g.press(SELECT); // the bag: takes the weapon
    g.press(R1);
    g.press(CROSS);
    g.press(SELECT);
    g.wear_out(f.me, f.items[1], 60.0);
    g.wait(0.7);
    shot(&g, "walking_worn", &hud);
    let mut g = fresh();
    g.run(f.messages[1]);
    g.run(f.fades[1]);
    g.wait(1.5);
    shot(&g, "walking_note_faded", &Hud { hurt: 1.0, ..hud });
}

/// The same with a story file from outside, for the eyes and for what its texts do to the pages:
/// `STORY=some.story cargo test --release -p playcheck --test menus -- --ignored`. Its pictures stay in `build/menus/outside`.
#[test]
#[ignore = "needs a story file"]
fn a_story_from_outside() {
    let file = Aligned::new(&std::fs::read(std::env::var("STORY").expect("STORY")).unwrap());
    let (letters, bytes) = font();
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../build/menus/outside");
    std::fs::create_dir_all(&dir).unwrap();
    let mut most = (0, String::new());
    let mut shot = |g: &Game, name: &str| {
        let q = g.draw(&letters, &Hud::default());
        within(&q, &bytes, name);
        if q.count > most.0 {
            most = (q.count, name.into());
        }
        paint::write(&dir.join(format!("{name}.png")), &paint::paint(&q, &bytes, paint::room));
    };
    let fresh = || {
        let mut g = Game::new(&file).unwrap();
        g.enter(g.known(12));
        g.wait(0.1);
        g
    };
    let g = fresh();
    let me = g.known(0);
    for (menu, points, name) in [(1051, 0, "name"), (1036, 0, "looks"), (1074, 40, "attributes"), (1048, 3, "skills"), (1084, 0, "traits")] {
        let mut g = fresh();
        g.ask(menu, points);
        g.wait(0.1);
        for i in 0..3 {
            shot(&g, &format!("{name}{i}"));
            g.press(DOWN);
            g.press(CROSS);
        }
        assert!(leave(&mut g), "{name}");
    }
    for m in g.all(story::Kind::Message) {
        let mut g = fresh();
        g.message(m);
        g.wait(0.3);
        shot(&g, &format!("message{m}"));
        assert!(leave(&mut g), "message {m}");
    }
    let mut g = fresh();
    g.all(story::Kind::Item).into_iter().for_each(|i| _ = g.give(me, i, 2));
    g.all(story::Kind::Quest).into_iter().for_each(|q| g.show_goals(q));
    g.press(SELECT);
    for tab in ["me", "bag", "tasks", "notes"] {
        (0..3).for_each(|i| {
            shot(&g, &format!("book_{tab}{i}"));
            g.press(DOWN);
        });
        g.press(R1);
    }
    g.all(story::Kind::Item).into_iter().for_each(|i| g.wear_out(me, i, 30.0));
    g.press(R1); // the last page has led to the first; to the bag
    for i in 0..40 {
        if g.draw(&letters, &Hud::default()).count > 0 && read(&g.draw(&letters, &Hud::default()), &bytes).iter().any(|w| w == "mend") { break }
        assert!(i < 39);
        g.press(DOWN);
    }
    shot(&g, "book_worn");
    g.press(SELECT);
    let mut talks = 0;
    for p in g.all(story::Kind::Placed) {
        let mut g = fresh();
        if !g.talk_to(p, 0) || g.get(Of::Talker) == 0 {
            continue;
        }
        g.frame(0, 0, [0.0; 2], FRAME);
        talks += 1;
        for i in 0..200 {
            let q = g.draw(&letters, &Hud::default());
            within(&q, &bytes, "talk");
            if talks < 12 && (i == 0 || (g.get(Of::Choosing) != 0 && i < 40)) {
                shot(&g, &format!("talk{talks}_{i}"));
            }
            g.press(CROSS);
            g.wait(0.2);
            if g.page() != Page::Talk {
                break;
            }
        }
    }
    println!("{talks} people to talk to; at most {} quads: {}", most.0, most.1);
}

/// 24.1: red hurt edge is strongest on the side the blow came from, rotates with yaw, and is equal on all four edges without a source.
#[test]
fn hurt_edge_follows_the_direction_of_the_blow() {
    let f = full();
    let (file, (letters, _bytes)) = (Aligned::new(&f.bytes), font());
    let g = start(&file, &f);
    let alphas = |hud: &Hud| -> [u32; 4] {
        let q = g.draw(&letters, hud);
        let list = &q.list[..q.count as usize];
        // [left, right, top, bottom]
        let find = |pred: &dyn Fn(&Quad) -> bool| list.iter().find(|x| pred(x)).expect("hurt edge").color >> 24;
        [
            find(&|x| x.x == 0 && x.y == 0 && x.height == 448),
            find(&|x| x.x == 568 && x.y == 0 && x.height == 448),
            find(&|x| x.x == 0 && x.y == 0 && x.width == 640),
            find(&|x| x.x == 0 && x.y == 394 && x.width == 640),
        ]
    };
    let even = alphas(&Hud { hurt: 1.0, hurt_has_dir: false, ..Default::default() });
    assert_eq!(even, [100, 100, 100, 100]);
    let front = alphas(&Hud { hurt: 1.0, yaw: 0.0, hurt_dir: [1.0, 0.0], hurt_has_dir: true, ..Default::default() });
    assert_eq!(front, [20, 20, 100, 20], "front=top");
    let back = alphas(&Hud { hurt: 1.0, yaw: 0.0, hurt_dir: [-1.0, 0.0], hurt_has_dir: true, ..Default::default() });
    assert_eq!(back, [20, 20, 20, 100], "back=bottom");
    let left = alphas(&Hud { hurt: 1.0, yaw: 0.0, hurt_dir: [0.0, 1.0], hurt_has_dir: true, ..Default::default() });
    assert_eq!(left, [100, 20, 20, 20], "facing +x, +y is left");
    let right = alphas(&Hud { hurt: 1.0, yaw: 0.0, hurt_dir: [0.0, -1.0], hurt_has_dir: true, ..Default::default() });
    assert_eq!(right, [20, 100, 20, 20], "facing +x, -y is right");
    // Turning left by 90 degrees (+PI/2 to face +y) moves the +x blow to the right edge.
    let turned = alphas(&Hud { hurt: 1.0, yaw: std::f32::consts::FRAC_PI_2, hurt_dir: [1.0, 0.0], hurt_has_dir: true, ..Default::default() });
    assert_eq!(turned, [20, 100, 20, 20], "turned left, +x blow is on the right");
}

/// 24.2: hit target name and health bar appear at LABEL, yield to what CROSS can do, and empty when dead.
#[test]
fn hit_bar_yields_to_cross_prompt_and_empties_when_dead() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let g = start(&file, &f);
    let label_y = 448 / 2 + 11; // LABEL
    let bar_y = label_y + 23 + 4; // LABEL + TEXT_ROW + 4
    let bar_width = |hud: &Hud| -> Option<i16> {
        let q = g.draw(&letters, hud);
        // The health fill is the narrower plain quad drawn on top of the 160-wide LINE background at bar_y.
        q.list[..q.count as usize]
            .iter()
            .filter(|x| x.texture == PLAIN && x.y == bar_y as i16 && x.height == 8)
            .nth(1)
            .map(|x| x.width)
    };
    let alive = Hud { hit_name: c"Target".as_ptr(), hit_health: 0.5, hit_dead: false, ..Default::default() };
    let q = g.draw(&letters, &alive);
    within(&q, &bytes, "hit_bar_alive");
    assert_eq!(bar_width(&alive), Some(80), "half-health bar fills 80 of 160 px");

    let dead = Hud { hit_name: c"Target".as_ptr(), hit_health: 0.5, hit_dead: true, ..Default::default() };
    assert_eq!(bar_width(&dead), None, "dead target bar is empty");

    let prompt = Hud { name: c"Door".as_ptr(), verb: c"Open".as_ptr(), ..alive };
    assert_eq!(bar_width(&prompt), None, "CROSS prompt takes priority over hit bar");
}

/// 24.3: broken limb (`<Limb> broken` on HURT), `Critical` / `Sneak` (on CLAY) render as dark-text filled boxes
/// on their own centered row under the bar, side by side (limb first) when both apply, fade in the last 0.3 s,
/// keep name/bar/HP+DT from jumping, make Hint 3 yield, stay inside safe bounds, and never use MENU_NOTES.
#[test]
fn hit_tags_show_boxes_under_bar_named_limb_fade_and_yield() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let g = start(&file, &f);
    let label_y = (448 / 2 + 11) as i16; // 235
    let bar_y = label_y + 23 + 4;        // 262
    let line_y = label_y + 23 + 16;      // 274 (HP/DT row, or tag row when no anatomy)
    let limb_leg = 29u8; // story::LIMB_FIRST (25) + 4 = Left leg
    let limb_arm = 28u8; // story::LIMB_FIRST (25) + 3 = Right arm
    let boxes_at = |q: &Quads, min_y: i16| -> Vec<Quad> {
        q.list[..q.count as usize]
            .iter()
            .copied()
            .filter(|x| x.texture == PLAIN && x.y >= min_y && x.height == 21 && x.width >= 20)
            .collect()
    };
    let bar_rects = |q: &Quads| -> Vec<(i16, i16, i16, i16)> {
        q.list[..q.count as usize]
            .iter()
            .filter(|x| x.texture == PLAIN && x.y == bar_y && x.height == 8)
            .map(|x| (x.x, x.y, x.width, x.height))
            .collect()
    };
    let text_at = |q: &Quads, min_y: i16, max_y: i16| -> String {
        let sub = Quads {
            picture: std::ptr::null(),
            count: q.list[..q.count as usize].iter().filter(|x| x.texture != PLAIN && x.y >= min_y && x.y < max_y).count() as u32,
            list: {
                let mut list = [Quad::default(); MOST_QUADS];
                let mut n = 0;
                for &x in &q.list[..q.count as usize] {
                    if x.texture != PLAIN && x.y >= min_y && x.y < max_y {
                        list[n] = x;
                        n += 1;
                    }
                }
                list
            },
        };
        read(&sub, &bytes).join(" ")
    };

    let base_hud = Hud { hit_name: c"Target".as_ptr(), hit_health: 0.75, ..Default::default() };
    let q_base = g.draw(&letters, &base_hud);
    assert!(boxes_at(&q_base, line_y).is_empty(), "no tag box when hit_tag == 0");

    // Critical (tag 1) on CLAY under bar.
    let q_crit = g.draw(&letters, &Hud { hit_tag: 1, ..base_hud });
    within(&q_crit, &bytes, "hit_tag_crit");
    assert_eq!(g.get(Of::Notes), 0, "hit tags must not use MENU_NOTES");
    let b_crit = boxes_at(&q_crit, line_y);
    assert_eq!(b_crit.len(), 1, "expected 1 box for Critical: {b_crit:?}");
    assert_eq!(b_crit[0].color & 0x00ff_ffff, 0x004c_7cdc, "Critical uses CLAY background");
    assert!(text_at(&q_crit, line_y, line_y + 23).contains("Critical"), "text: {}", text_at(&q_crit, line_y, line_y + 23));
    // Letters inside tag box use SHEET_FLAT (texture 1) dark ink.
    assert!(q_crit.list[..q_crit.count as usize].iter().any(|x| x.texture == 1 && x.y >= line_y && x.y < line_y + 23 && (x.color & 0x00ff_ffff) == 0x0012_1622));

    // Sneak (tag 2) on CLAY under bar.
    let q_sneak = g.draw(&letters, &Hud { hit_tag: 2, ..base_hud });
    assert_eq!(boxes_at(&q_sneak, line_y).len(), 1);
    assert!(text_at(&q_sneak, line_y, line_y + 23).contains("Sneak"));

    // Critical + Sneak (tag 3) on CLAY under bar.
    let q_cs = g.draw(&letters, &Hud { hit_tag: 3, ..base_hud });
    assert_eq!(boxes_at(&q_cs, line_y).len(), 1);
    assert!(text_at(&q_cs, line_y, line_y + 23).contains("Critical, Sneak"));

    // Named broken limb (tag 4, Left leg) on HURT under bar.
    let q_limb = g.draw(&letters, &Hud { hit_tag: 4, hit_limb: limb_leg, ..base_hud });
    within(&q_limb, &bytes, "hit_tag_limb");
    let b_limb = boxes_at(&q_limb, line_y);
    assert_eq!(b_limb.len(), 1, "expected 1 box for broken limb: {b_limb:?}");
    assert_eq!(b_limb[0].color & 0x00ff_ffff, 0x0060_80ff, "broken limb uses HURT background");
    assert!(text_at(&q_limb, line_y, line_y + 23).contains("Left leg broken"), "got: {}", text_at(&q_limb, line_y, line_y + 23));

    // Broken limb + Critical at once: two boxes side by side, limb first.
    let q_both = g.draw(&letters, &Hud { hit_tag: 5, hit_limb: limb_arm, ..base_hud });
    within(&q_both, &bytes, "hit_tag_both");
    let b_both = boxes_at(&q_both, line_y);
    assert_eq!(b_both.len(), 2, "expected 2 boxes side by side: {b_both:?}");
    assert!(b_both[0].x + b_both[0].width <= b_both[1].x, "limb box must be left of critical box: {b_both:?}");
    assert_eq!(b_both[0].color & 0x00ff_ffff, 0x0060_80ff, "first box is HURT");
    assert_eq!(b_both[1].color & 0x00ff_ffff, 0x004c_7cdc, "second box is CLAY");
    let t_both = text_at(&q_both, line_y, line_y + 23);
    assert!(t_both.contains("Right arm broken") && t_both.contains("Critical"), "got: {t_both}");

    // Linear fade in the last 0.3 s.
    let alpha_of = |fade: u8| -> u32 {
        let q = g.draw(&letters, &Hud { hit_tag: 4, hit_limb: limb_leg, hit_tag_fade: fade, ..base_hud });
        boxes_at(&q, line_y)[0].color >> 24
    };
    assert_eq!(alpha_of(0), 0x80, "opaque before final 0.3 s");
    assert!((0x3c..=0x44).contains(&alpha_of(128)), "half faded at fade=128: {}", alpha_of(128));
    assert!((0x08..=0x14).contains(&alpha_of(230)), "nearly faded at fade=230: {}", alpha_of(230));

    // Name, bar, and HP/DT never jump when the tag box appears/disappears.
    assert_eq!(bar_rects(&q_base), bar_rects(&q_both));
    assert_eq!(text_at(&q_base, label_y, label_y + 23), text_at(&q_both, label_y, label_y + 23), "name never moves or gets crowded");
    let anat = Hud { hit_anatomy: true, hit_hp: 125.0, hit_dt: 15.0, ..base_hud };
    let q_a0 = g.draw(&letters, &anat);
    let q_a1 = g.draw(&letters, &Hud { hit_tag: 7, hit_limb: limb_arm, hit_name: c"Very Long Enemy Name Here".as_ptr(), ..anat });
    within(&q_a1, &bytes, "hit_tag_anat_max");
    assert_eq!(text_at(&q_a0, line_y, line_y + 23), text_at(&q_a1, line_y, line_y + 23), "HP/DT row never jumps");
    let b_max = boxes_at(&q_a1, line_y + 23);
    assert_eq!(b_max.len(), 2, "tag boxes sit below HP/DT row: {b_max:?}");
    for b in &b_max {
        assert!(b.x >= 48 && b.x + b.width <= 592, "box out of horizontal safe bounds: {b:?}");
        assert!(b.y >= 235 && b.y + b.height <= 329, "box overlaps cross or lower/AP bars: {b:?}");
    }

    // Hint 3 yields while a tag box is shown (even while locked, with or without HP/DT).
    let q_h3_clear = g.draw(&letters, &Hud { locked: true, fight_hint: 3, ..base_hud });
    let q_h3_tag = g.draw(&letters, &Hud { locked: true, fight_hint: 3, hit_tag: 4, hit_limb: limb_leg, ..base_hud });
    let q_h3_tag_anat = g.draw(&letters, &Hud { locked: true, fight_hint: 3, hit_tag: 4, hit_limb: limb_leg, ..anat });
    let hint_text = text_at(&q_h3_clear, label_y + 47, 354);
    assert!(hint_text.contains("flick"), "Hint 3 shows without tag box: {hint_text}");
    assert!(!text_at(&q_h3_tag, line_y, 354).contains("flick"), "Hint 3 yields to tag box");
    assert!(!text_at(&q_h3_tag_anat, line_y, 354).contains("flick"), "Hint 3 yields to tag box with anatomy");
}

/// 24.3: a blast breaking multiple limbs renders all of them in one HURT box under the
/// bar without truncating (`Body, left leg, right leg broken`), stays within safe bounds even
/// beside `Critical, Sneak`, fades in the last 0.3 s, and never moves the bar or HP/DT row.
#[test]
fn blast_limbs_fit_in_one_box_under_bar() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let g = start(&file, &f);
    let label_y = (448 / 2 + 11) as i16; // 235
    let line_y = label_y + 23 + 16;      // 274
    let blast_mask = 0x80u8 | (1u8 << 1) | (1u8 << 4) | (1u8 << 5); // Body, left leg, right leg
    let all_mask = 0x80u8 | 0x3fu8; // Head, body, left arm, right arm, left leg, right leg
    let text_at = |q: &Quads, min_y: i16, max_y: i16| -> String {
        let sub = Quads {
            picture: std::ptr::null(),
            count: q.list[..q.count as usize].iter().filter(|x| x.texture != PLAIN && x.y >= min_y && x.y < max_y).count() as u32,
            list: {
                let mut list = [Quad::default(); MOST_QUADS];
                let mut n = 0;
                for &x in &q.list[..q.count as usize] {
                    if x.texture != PLAIN && x.y >= min_y && x.y < max_y {
                        list[n] = x;
                        n += 1;
                    }
                }
                list
            },
        };
        read(&sub, &bytes).join(" ")
    };
    let boxes_at = |q: &Quads, y: i16| -> Vec<Quad> {
        let mut v: Vec<Quad> = q.list[..q.count as usize]
            .iter()
            .copied()
            .filter(|x| x.texture == PLAIN && x.y >= y && x.y <= y + 4 && x.height == 21 && x.width >= 20)
            .collect();
        v.sort_by_key(|b| b.x);
        v
    };

    let base_hud = Hud { hit_name: c"Target".as_ptr(), hit_health: 0.75, ..Default::default() };
    let q_blast = g.draw(&letters, &Hud { hit_tag: 4, hit_limb: blast_mask, ..base_hud });
    within(&q_blast, &bytes, "hit_tag_blast");
    let b = boxes_at(&q_blast, line_y);
    assert_eq!(b.len(), 1, "expected 1 HURT box for blast limbs: {b:?}");
    assert_eq!(b[0].color & 0x00ff_ffff, 0x0060_80ff, "blast box uses HURT background");
    assert!(b[0].x >= 48 && b[0].x + b[0].width <= 592, "blast box out of safe bounds: {b:?}");
    let got = text_at(&q_blast, line_y, line_y + 23);
    assert!(got.contains("Body, left leg, right leg broken"), "expected full blast text, got: {got}");

    let q_both = g.draw(&letters, &Hud { hit_tag: 7, hit_limb: blast_mask, ..base_hud });
    within(&q_both, &bytes, "hit_tag_blast_cs");
    let bb = boxes_at(&q_both, line_y);
    assert_eq!(bb.len(), 2, "expected blast + Critical, Sneak boxes: {bb:?}");
    assert!(bb[0].x >= 48 && bb[1].x + bb[1].width <= 592, "boxes out of safe bounds: {bb:?}");
    assert!(bb[0].x + bb[0].width <= bb[1].x, "blast box must sit left of Critical, Sneak: {bb:?}");

    // Even all 6 limbs must not truncate at 32 bytes.
    let q_all = g.draw(&letters, &Hud { hit_tag: 4, hit_limb: all_mask, ..base_hud });
    let got_all = text_at(&q_all, line_y, line_y + 23);
    assert!(got_all.contains("broken"), "6-limb string must not truncate before 'broken': {got_all}");

    // Fade dims the blast box linearly.
    let q_fade = g.draw(&letters, &Hud { hit_tag: 4, hit_limb: blast_mask, hit_tag_fade: 128, ..base_hud });
    let a_half = boxes_at(&q_fade, line_y)[0].color >> 24;
    assert!((0x3c..=0x44).contains(&a_half), "expected half alpha at fade=128, got {a_half}");
}

/// 24.9: dedicated in-fight hint line renders at LABEL and yields to notes, CROSS prompt, 24.2 hit bar, Reload, and away.
#[test]
fn fight_hint_renders_at_label_and_yields_to_bar_cross_reload_notes() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let mut g = start(&file, &f);
    let label_y = (448 / 2 + 11) as i16;
    let label_glyphs = |g: &Game, hud: &Hud| -> usize {
        let q = g.draw(&letters, hud);
        within(&q, &bytes, "fight_hint");
        q.list[..q.count as usize].iter().filter(|x| x.y >= label_y && x.y < label_y + 23).count()
    };
    let none = label_glyphs(&g, &Hud::default());
    let shown = label_glyphs(&g, &Hud { fight_hint: 1, ..Default::default() });
    assert!((1..=6).all(|h| label_glyphs(&g, &Hud { fight_hint: h, ..Default::default() }) > none));
    assert_eq!(label_glyphs(&g, &Hud { fight_hint: 7, ..Default::default() }), none);
    assert!(shown > none, "Hint 1 draws key pill and text at LABEL: {shown} vs {none}");
    let door_only = label_glyphs(&g, &Hud { name: c"Door".as_ptr(), verb: c"Open".as_ptr(), ..Default::default() });
    assert_eq!(label_glyphs(&g, &Hud { fight_hint: 1, name: c"Door".as_ptr(), verb: c"Open".as_ptr(), ..Default::default() }), door_only, "CROSS prompt takes LABEL");
    // Ensure yielding against hit bar, Reload, and away: compare against same HUD without fight_hint.
    let bar_only = label_glyphs(&g, &Hud { hit_name: c"Target".as_ptr(), hit_health: 0.5, ..Default::default() });
    assert_eq!(label_glyphs(&g, &Hud { fight_hint: 1, hit_name: c"Target".as_ptr(), hit_health: 0.5, ..Default::default() }), bar_only);
    let reload_only = label_glyphs(&g, &Hud { rounds: 0, spare: 5, ..Default::default() });
    assert_eq!(label_glyphs(&g, &Hud { fight_hint: 1, rounds: 0, spare: 5, ..Default::default() }), reload_only);
    assert_eq!(label_glyphs(&g, &Hud { fight_hint: 1, away: true, ..Default::default() }), 0);
    // Story note (MENU_NOTES > 0) suppresses fight hint.
    for msg in g.all(story::Kind::Message) {
        g.message(msg);
        g.wait(0.2);
        if g.get(Of::Notes) > 0 { break; }
    }
    assert!(g.get(Of::Notes) > 0, "expected a corner story note to test suppression");
    let note_only = label_glyphs(&g, &Hud::default());
    assert_eq!(label_glyphs(&g, &Hud { fight_hint: 1, ..Default::default() }), note_only, "story note suppresses fight hint");
}

/// 24.6: locked target draws tight brackets around crosshair, keeps target bar at LABEL, yields to CROSS, and puts Hint 3 below the bar.
#[test]
fn lock_hud_draws_brackets_and_yields_to_cross() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let g = start(&file, &f);
    let plain_count = |hud: &Hud| -> usize {
        let q = g.draw(&letters, hud);
        within(&q, &bytes, "lock_hud");
        q.list[..q.count as usize].iter().filter(|x| x.texture == PLAIN).count()
    };
    let unlocked = plain_count(&Hud::default());
    let locked = plain_count(&Hud { locked: true, hit_name: c"Target".as_ptr(), hit_health: 0.75, ..Default::default() });
    assert!(locked >= unlocked + 8, "locked crosshair draws 8 bracket rects plus bar: {locked} vs {unlocked}");
    // Hint 3 while locked draws below the 24.2 bar (not hidden by hit_name).
    let with_h3 = g.draw(&letters, &Hud { locked: true, hit_name: c"Target".as_ptr(), hit_health: 0.75, fight_hint: 3, ..Default::default() });
    let below_y = (448 / 2 + 11 + 2 * 23 + 1 + 2) as i16;
    assert!(with_h3.list[..with_h3.count as usize].iter().any(|x| x.y >= below_y && x.y < below_y + 23), "Hint 3 renders below locked bar");
    // CROSS prompt still takes LABEL priority.
    let label_y = (448 / 2 + 11) as i16;
    let bar_y = label_y + 23 + 4;
    let q_cross = g.draw(&letters, &Hud { locked: true, hit_name: c"Target".as_ptr(), hit_health: 0.5, name: c"Door".as_ptr(), verb: c"Open".as_ptr(), ..Default::default() });
    assert!(!q_cross.list[..q_cross.count as usize].iter().any(|x| x.texture == PLAIN && x.y == bar_y && x.height == 8), "CROSS yields bar even while locked");
}

/// 21.41: POINT_SEE_HEALTH draws "HP:<h> DT:<dt>" under the enemy hit bar and shifts hint 3 below without overlap.
#[test]
fn see_enemy_health_draws_hp_and_dt_under_bar() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let g = start(&file, &f);
    let label_y = (448 / 2 + 11) as i16;
    let anat_y = label_y + 23 + 16;
    let plain_hud = Hud { hit_name: c"Target".as_ptr(), hit_health: 0.5, ..Default::default() };
    let anat_hud = Hud { hit_anatomy: true, hit_hp: 125.4, hit_dt: 15.0, ..plain_hud };
    let q0 = g.draw(&letters, &plain_hud);
    let q1 = g.draw(&letters, &anat_hud);
    within(&q1, &bytes, "hit_anatomy");
    let under = |q: &Quads| q.list[..q.count as usize].iter().filter(|x| x.texture != PLAIN && x.y >= anat_y && x.y < anat_y + 23).count();
    assert_eq!(under(&q0), 0, "hidden without perk");
    assert!(under(&q1) >= 8, "HP/DT glyphs shown under bar: {}", under(&q1));
    let shifted_y = label_y + 2 * 23 + 1 + 2 + 23;
    let q_h3 = g.draw(&letters, &Hud { locked: true, fight_hint: 3, ..anat_hud });
    assert!(q_h3.list[..q_h3.count as usize].iter().any(|x| x.y >= shifted_y && x.y < shifted_y + 23), "Hint 3 clears anatomy line");
}

/// 21.42: unsupported perks state plainly (<= 80 chars, ending in '.') what does not work in this version.
#[test]
fn unsupported_perk_pages_state_honestly() {
    let mut s = story::small::small().s;
    let add = |s: &mut story::Story, id: u32, points: &[u8], asked: u16| {
        let form = s.define(id, story::Kind::Perk, s.perks.len());
        s.perks.push(story::Perk { form, asked, ..Default::default() });
        for &point in points {
            s.odds.push(story::Odd { perk: form, point, doing: 3, number: 1.0, ..Default::default() });
        }
        form
    };
    let rad = add(&mut s, 0x00044ca9, &[44], 0);
    let book = add(&mut s, 0x00031de1, &[11], 1);
    let casing = add(&mut s, 0x0016581b, &[57], 1);
    let empty_q = add(&mut s, 0x00165180, &[], 0);
    let unused_g1 = add(&mut s, 0x00031de3, &[], 0);
    let unused_g2 = add(&mut s, 0x00031daa, &[], 0);
    let bytes = s.bytes();
    let file = Aligned::new(&bytes);
    let g = Game::new(&file).unwrap();
    for (perk, word) in [(rad, "Radiation"), (book, "skill books"), (casing, "spent casings"), (empty_q, "no effect"), (unused_g1, "no effect"), (unused_g2, "no effect")] {
        let line = g.use_here(0, perk);
        assert!(line.contains(word) && line.len() <= 80 && line.ends_with('.'), "{perk}: {line:?}");
    }
}

/// 24.10: crouch detection sign renders four distinct states (Hidden, Detected, Caution, Danger) with warning colour on Caution/Danger, outside MENU_NOTES, and yields to Hints off, away, quiet, Talk, Aim, and menus.
#[test]
fn sneak_sign_renders_four_states_and_yields_to_hints_pages_away_quiet() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let mut g = start(&file, &f);
    let band = |g: &Game, hud: &Hud| -> Vec<(i16, u32)> {
        let q = g.draw(&letters, hud);
        within(&q, &bytes, "sneak_sign");
        assert_eq!(g.get(Of::Notes), 0, "sneak sign must not use MENU_NOTES");
        // MIDDLE + 20 = 340 (width 150 -> 265..415), AROUND + 6 = 360 (glyph row 354..383).
        q.list[..q.count as usize]
            .iter()
            .filter(|x| x.texture != PLAIN && x.x >= 265 && x.x < 415 && x.y >= 354 && x.y < 383)
            .map(|x| (x.x, x.color))
            .collect()
    };
    let none = band(&g, &Hud::default());
    assert!(none.is_empty(), "sneak=0 draws nothing in the sneak band: {none:?}");

    let states: Vec<Vec<(i16, u32)>> = (1..=4).map(|s| band(&g, &Hud { sneak: s, ..Default::default() })).collect();
    for (i, st) in states.iter().enumerate() {
        assert!(!st.is_empty(), "state {} must draw glyphs", i + 1);
    }
    // All four words must differ in glyph layout (Hidden / Detected / Caution / Danger).
    for i in 0..4 {
        for j in (i + 1)..4 {
            assert_ne!(states[i], states[j], "states {} and {} must be distinguishable without colour", i + 1, j + 1);
        }
    }
    // Caution (3) and Danger (4) share the warning colour; Hidden (1) and Detected (2) differ from warning colour.
    let c = |idx: usize| states[idx][0].1;
    assert_eq!(c(2), c(3), "Caution and Danger share warning colour");
    assert_ne!(c(0), c(3), "Hidden is calm, not warning colour");
    assert_ne!(c(1), c(3), "Detected is main HUD colour, not warning colour");

    // Yield to away, quiet (VATS playback), Talk, Aim, Pause, Book.
    assert!(band(&g, &Hud { sneak: 4, away: true, ..Default::default() }).is_empty(), "away hides sneak sign");
    g.set_quiet(true);
    assert!(band(&g, &Hud { sneak: 4, ..Default::default() }).is_empty(), "quiet (VATS shots) hides sneak sign");
    g.set_quiet(false);
    for page in [Page::Pause, Page::Book, Page::Talk, Page::Aim] {
        g.set_page(page);
        assert!(band(&g, &Hud { sneak: 4, ..Default::default() }).is_empty(), "{page:?} hides sneak sign");
    }
    g.set_page(Page::None);

    // Toggle Options -> Hints (row 7) to off: suppresses sneak sign even when Hud::sneak == 4.
    g.open(Page::Pause, 0);
    g.ready();
    let tap = |g: &mut Game, b: u16| {
        g.frame(b, b, [0.0; 2], FRAME);
        g.frame(0, 0, [0.0; 2], FRAME);
    };
    tap(&mut g, DOWN); // Options
    tap(&mut g, CROSS);
    g.ready();
    for _ in 0..7 {
        tap(&mut g, DOWN); // Hints row
    }
    tap(&mut g, CROSS); // toggle off
    tap(&mut g, CIRCLE);
    tap(&mut g, CIRCLE);
    assert_eq!(g.page(), Page::None);
    assert!(band(&g, &Hud { sneak: 4, ..Default::default() }).is_empty(), "Hints off suppresses sneak sign");
}

/// 37.3: the short line that says whether it is running or walking is drawn where the sign of sneaking is, and under it when both
/// are there, no letter over another; it yields to pages, away, quiet and Hints off, as that one does.
#[test]
fn the_short_line_of_walking_is_drawn_as_the_sign_of_sneaking() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let mut g = start(&file, &f);
    // The gap between health and rounds, under the middle of the picture (MIDDLE + 20 = 340, AROUND + 6 = 360): where the sign of sneaking
    // stands, and a line under it.
    // Each letter as its four edges, as `sound` takes a letter's own size. The tops of letters of one line differ by a few lines (an `l` stands
    // over an `n`), so lines are told by the first letter of a word: a capital, flat at the top.
    let band = |g: &Game, hud: &Hud| -> Vec<[i32; 4]> {
        let q = g.draw(&letters, hud);
        within(&q, &bytes, "walks_sign");
        assert_eq!(g.get(Of::Notes), 0, "the line must not use MENU_NOTES");
        q.list[..q.count as usize]
            .iter()
            .filter(|x| x.texture != PLAIN && x.x >= 265 && x.x < 415 && x.y >= 350 && x.y < 392)
            .map(|x| [i32::from(x.x), i32::from(x.y), i32::from(x.x) + i32::from(x.across) * 5 / 4, i32::from(x.y) + i32::from(x.down)])
            .collect()
    };
    // What is written under the middle of the picture: the sign of sneaking, and the line.
    let words = |g: &Game, hud: &Hud| -> Vec<String> {
        read(&g.draw(&letters, hud), &bytes).into_iter().filter(|w| ["Hidden", "Detected", "Caution", "Danger", "Walking", "Running"].contains(&w.as_str())).collect()
    };
    assert!(band(&g, &Hud::default()).is_empty(), "walks = 0: nothing is drawn there");
    let (walking, running) = (band(&g, &Hud { walks: 1, ..Default::default() }), band(&g, &Hud { walks: 2, ..Default::default() }));
    assert_eq!(words(&g, &Hud { walks: 1, ..Default::default() }), ["Walking"], "walking: the line says so");
    assert_eq!(words(&g, &Hud { walks: 2, ..Default::default() }), ["Running"], "running again: the line says so");
    assert_eq!((walking.len(), running.len()), (7, 7), "seven letters each: {walking:?} {running:?}");
    // The same place as the sign of sneaking when that one is not there.
    let sneaking = band(&g, &Hud { sneak: 1, ..Default::default() });
    assert!(!sneaking.is_empty() && walking[0][1] == sneaking[0][1] && running[0][1] == sneaking[0][1], "where the sign of sneaking stands: {sneaking:?} {walking:?} {running:?}");
    // Both: the sign above, the line under it, and no letter over another.
    let both = band(&g, &Hud { sneak: 1, walks: 1, ..Default::default() });
    assert_eq!(both.len(), sneaking.len() + walking.len(), "both are drawn: {both:?}");
    assert_eq!(words(&g, &Hud { sneak: 1, walks: 1, ..Default::default() }), ["Hidden", "Walking"], "the sign, and the line under it");
    let (sign, line) = (&both[..sneaking.len()], &both[sneaking.len()..]);
    assert!(sign == sneaking && line.iter().map(|l| l[1]).min().unwrap() > sign.iter().map(|l| l[1]).max().unwrap(), "under it: {both:?}");
    for (i, a) in both.iter().enumerate() {
        for b in both.get(i + 2..).unwrap_or(&[]) {
            // The next letter of a word may come as near as it likes (its box meets the one before by a line), as in `sound`.
            let over = a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3];
            assert!(!over, "a letter over another: {a:?} {b:?}");
        }
    }
    // It yields as the sign of sneaking does.
    assert!(band(&g, &Hud { walks: 1, away: true, ..Default::default() }).is_empty(), "away hides the line");
    assert!(band(&g, &Hud { walks: 2, away: true, ..Default::default() }).is_empty(), "away hides the line");
    g.set_quiet(true);
    assert!(band(&g, &Hud { walks: 1, ..Default::default() }).is_empty(), "quiet hides the line");
    g.set_quiet(false);
    for page in [Page::Pause, Page::Book, Page::Talk, Page::Aim] {
        g.set_page(page);
        assert!(band(&g, &Hud { walks: 1, ..Default::default() }).is_empty(), "{page:?} hides the line");
    }
    g.set_page(Page::None);
    g.set_hints(false);
    assert!(band(&g, &Hud { walks: 1, ..Default::default() }).is_empty(), "Hints off hides the line");
    g.set_hints(true);
    assert_eq!(band(&g, &Hud { walks: 1, ..Default::default() }).len(), 7, "Hints on again: the line is back");
}

/// 37.2, 37.3: who is told of the buttons is told of the cross under L1 and of R3. The hint of L1 names the d-pad, and it is still
/// whole on the picture; a page of the story that lists its buttons ends with two lines of ours, its own lines as they were. A message
/// that names a few buttons in passing is the story's own alone.
#[test]
fn the_hint_of_l1_and_a_page_of_buttons_tell_of_the_cross_and_of_r3() {
    let f = full();
    let (file, (letters, bytes)) = (Aligned::new(&f.bytes), font());
    let g = start(&file, &f);
    // The six hints, as they are written.
    let hints: Vec<String> = (1..=6)
        .map(|row| {
            let q = g.draw(&letters, &Hud { fight_hint: row, ..Default::default() });
            within(&q, &bytes, "hint");
            read(&q, &bytes).join(" | ")
        })
        .collect();
    assert!(hints[1].contains("L1") && hints[1].contains("d-pad") && hints[1].contains("aim"), "the hint of L1 tells of the cross: {}", hints[1]);
    assert!(!hints[1].contains('\u{85}'), "and is not cut: {}", hints[1]);
    // A page of the buttons of the story: one line for each button, as a game may list them. The words are ours.
    let mut s = story::small::small().s;
    let page = s.define(content::more::MESSAGES + 98, story::Kind::Message, s.messages.len());
    let list = "&sUActnForward; ahead\r\n&sUActnBack; back\r\n&sUActnSldleft; left\r\n&sUActnSldright; right\r\n&sUActnJump; jump\r\n&sUActnCrouch; crouch\r\n&sUActnUse; use\r\n&sUActnActivate; take\r\n&sUActnMenumode; book";
    let (title, text, done) = (s.text("The buttons"), s.text(list), s.text("Done"));
    let first_button = s.buttons.len() as u16;
    s.buttons.push(story::Button { text: done, ..Default::default() });
    s.messages.push(story::Message { form: page, title, text, first_button, buttons: 1, r#box: true.into(), ..Default::default() });
    let five = s.number(12.5);
    let show = s.place(&story::small::n().int(page as i32).with(story::Op::Number, five).int(40).call("ShowMessage", 3, false).op(story::Op::Pop));
    story::small::script(&mut s, 0, 0, &[(story::Event::OnAlarm, 0, show)]);
    s.fits().unwrap();
    let small_file = Aligned::new(&s.bytes());
    let mut g = start(&small_file, &f);
    g.run(show);
    g.frame(0, 0, [0.0; 2], FRAME);
    assert_eq!(g.page(), Page::Box, "the page is up");
    // The text turns with R2 where it is longer than the box: the last lines come with the last page of it.
    let mut lines = Vec::new();
    for _ in 0..12 {
        lines.extend(read(&g.draw(&letters, &Hud::default()), &bytes));
        g.frame(R2, R2, [0.0; 2], FRAME);
        g.frame(0, 0, [0.0; 2], FRAME);
    }
    let said = lines.join(" | ");
    for own in ["the left stick", "TRIANGLE", "L3", "R1", "CROSS", "SELECT"] {
        assert!(said.contains(own), "the page of the buttons still says {own}: {said}");
    }
    assert!(lines.iter().any(|l| l.contains("R3") && l.contains("walk")), "the page tells of R3: {said}");
    assert!(lines.iter().any(|l| l.contains("L1") && l.contains("d-pad")), "the page tells of the cross under L1: {said}");
    // A message that names a few buttons in passing: the story's own, and nothing of ours.
    let mut g = start(&file, &f);
    g.run(f.messages[1]);
    g.frame(0, 0, [0.0; 2], FRAME);
    let said = read(&g.draw(&letters, &Hud::default()), &bytes).join(" | ");
    assert!(said.contains("CROSS") && said.contains("SELECT") && !said.contains("R3") && !said.contains("d-pad"), "a few buttons in passing: {said}");
}

/// Hint 4 and the controls page use `style.aim_name` when present (read from the player's copy),
/// and fall back to today's wording unchanged when absent (Kilnlight / older STYLE.DAT).
#[test]
fn aim_name_appears_in_hint_and_controls_page_and_falls_back() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    // Without aim_name (Kilnlight): exact existing wording.
    let (plain_style, plain_bytes) = font();
    let g_plain = start(&file, &f);
    let q_plain = g_plain.draw(&plain_style, &Hud { fight_hint: 4, ..Default::default() });
    let h_plain = read(&q_plain, &plain_bytes).join(" | ");
    assert!(h_plain.contains("L2") && h_plain.contains("time stops: choose where to shoot"), "fallback hint 4: {h_plain}");

    // With synthetic aim_name "SLOW" (never an original game name): hint 4 and controls page include it.
    let mut custom = roomtool::style::ours_with(&f.things);
    custom.aim_name = "SLOW".into();
    let named_bytes = custom.write().unwrap();
    let named_style = Aligned::new(&named_bytes);
    let q_named = g_plain.draw(&named_style, &Hud { fight_hint: 4, ..Default::default() });
    within(&q_named, &named_bytes, "hint4_aim_name");
    let h_named = read(&q_named, &named_bytes).join(" | ");
    assert!(h_named.contains("L2") && h_named.replace(' ', "").contains("SLOW:timestops,choosewheretoshoot"), "named hint 4: {h_named}");

    // Controls page with >= 8 controls appends L2 + aim_name line; without aim_name omits it.
    let mut s = story::small::small().s;
    let page = s.define(content::more::MESSAGES + 97, story::Kind::Message, s.messages.len());
    let list = "&sUActnForward; ahead\r\n&sUActnBack; back\r\n&sUActnSldleft; left\r\n&sUActnSldright; right\r\n&sUActnJump; jump\r\n&sUActnCrouch; crouch\r\n&sUActnUse; use\r\n&sUActnActivate; take\r\n&sUActnMenumode; book";
    let (title, text, done) = (s.text("The buttons"), s.text(list), s.text("Done"));
    let first_button = s.buttons.len() as u16;
    s.buttons.push(story::Button { text: done, ..Default::default() });
    s.messages.push(story::Message { form: page, title, text, first_button, buttons: 1, r#box: true.into(), ..Default::default() });
    let five = s.number(12.5);
    let show = s.place(&story::small::n().int(page as i32).with(story::Op::Number, five).int(40).call("ShowMessage", 3, false).op(story::Op::Pop));
    story::small::script(&mut s, 0, 0, &[(story::Event::OnAlarm, 0, show)]);
    s.fits().unwrap();
    let sf = Aligned::new(&s.bytes());
    let collect = |st: &Aligned, b: &[u8]| {
        let mut g = start(&sf, &f);
        g.run(show);
        g.frame(0, 0, [0.0; 2], FRAME);
        let mut lines = Vec::new();
        for _ in 0..12 {
            lines.extend(read(&g.draw(st, &Hud::default()), b));
            g.frame(R2, R2, [0.0; 2], FRAME);
            g.frame(0, 0, [0.0; 2], FRAME);
        }
        lines.join(" | ")
    };
    let page_plain = collect(&plain_style, &plain_bytes);
    let page_named = collect(&named_style, &named_bytes);
    assert!(!page_plain.contains("SLOW"), "plain controls page must not invent a name: {page_plain}");
    let page_compact = page_named.replace([' ', '|'], "");
    assert!(page_compact.contains("L2:SLOW,timestops,choosewheretoshoot."), "named controls page: {page_named}");
}

/// Law 47.1: `Menus::title_logo` draws `SHEET_LOGO` independently of `Menus::titled` (`SHEET_TITLE`),
/// and `title_u`/`title_v`/`title_alpha` control the extent and alpha of `SHEET_TITLE`.
#[test]
fn title_logo_draws_independently_of_titled() {
    let f = full();
    let (file, (style, bytes)) = (Aligned::new(&f.bytes), font());
    let hud = Hud::default();
    let draw_title_quads = |titled: bool, logo: bool, u: u16, v: u16, alpha: u8| {
        let mut g = start(&file, &f);
        g.open(Page::Title, 0);
        g.wait(0.1);
        g.set_title_bg(titled, u, v, alpha);
        g.set_title_logo(logo);
        let q = g.draw(&style, &hud);
        within(&q, &bytes, "title_logo_draws_independently_of_titled");
        assert!(g.intact());
        let bg: Vec<Quad> = q.list[..q.count as usize].iter().copied().filter(|x| x.texture == 3).collect();
        let lg: Vec<Quad> = q.list[..q.count as usize].iter().copied().filter(|x| x.texture == 4).collect();
        (bg, lg)
    };

    // Room fallback: neither sheet.
    let (bg, lg) = draw_title_quads(false, false, 0, 0, 0);
    assert!(bg.is_empty() && lg.is_empty());

    // Logo only (room fallback with name picture).
    let (bg, lg) = draw_title_quads(false, true, 0, 0, 0);
    assert!(bg.is_empty(), "SHEET_TITLE must not be drawn when titled is false");
    assert_eq!(lg.len(), 1, "SHEET_LOGO must be drawn when title_logo is true");
    assert_eq!((lg[0].across, lg[0].down), (256, 64));

    // Background only with default extent/alpha.
    let (bg, lg) = draw_title_quads(true, false, 0, 0, 0);
    assert_eq!(bg.len(), 1);
    assert_eq!((bg[0].across, bg[0].down, bg[0].color), (512, 256, 0x8080_8080));
    assert!(lg.is_empty(), "SHEET_LOGO must not be drawn when title_logo is false");

    // Background with custom extent (256x256 save picture) and fade alpha (0x40), plus logo.
    let (bg, lg) = draw_title_quads(true, true, 256, 256, 0x40);
    assert_eq!(bg.len(), 1);
    assert_eq!((bg[0].across, bg[0].down, bg[0].color), (256, 256, 0x4080_8080));
    assert_eq!(lg.len(), 1);

    // Alpha > 0x80 clamps to opaque 0x80.
    let (bg, _) = draw_title_quads(true, false, 0, 0, 0xff);
    assert_eq!(bg[0].color, 0x8080_8080);
}

/// Laws 52.2 and 52.3: cold boot Continue brightness, cursor placement,
/// pad-touch guard, Pause -> Leave cursor, queued press during listing, and card_from restore.
#[test]
fn title_continue_with_save_and_cursor() {
    let f = full();
    let (file, (style, bytes)) = (Aligned::new(&f.bytes), font());
    let hud = Hud::default();

    // 1. Cold boot with good save at index 1 (index 0 damaged/other-version): Continue bright,
    //    cursor moves to Continue (1), pressing Continue loads index 1.
    let mut g = start(&file, &f);
    g.open(Page::Title, 0);
    g.wait(0.1);
    assert_eq!(g.get(Of::At), 0, "no waiting game and no save yet -> New game");
    let faint_q = g.draw(&style, &hud);
    within(&faint_q, &bytes, "title_continue_faint");
    g.title_saves(true, 1);
    assert_eq!(g.get(Of::TitleHasSave), 1);
    assert_eq!(g.get(Of::TitleSavePick), 1);
    assert_eq!(g.get(Of::At), 1, "background list moved cursor to Continue");
    let bright_q = g.draw(&style, &hud);
    within(&bright_q, &bytes, "title_continue_bright");
    // The "Continue" letters must differ in colour (FAINT -> CREAM) once title_has_save is true.
    let cont_colors = |q: &Quads| -> Vec<u32> {
        q.list[..q.count as usize].iter().filter(|x| x.texture < 2 && x.y >= 184 && x.y < 218).map(|x| x.color).collect()
    };
    assert_ne!(cont_colors(&faint_q), cont_colors(&bright_q), "Continue must turn bright when a good save is found");

    g.press(CROSS);
    assert_eq!(g.choice(), LOAD, "Continue without waiting game emits Choice::LOAD");
    assert_eq!(g.get(Of::Pick), 1, "Continue loads newest good save index");
    assert_eq!(g.get(Of::Asks), 3, "ASK_LOAD opened");
    assert_eq!(g.get(Of::CardFrom), 1, "opened from Continue");
    assert_eq!(g.get(Of::CardNews), LOADING);
    // Error path returns cursor to Continue (card_from == 1), not Load (2).
    g.card(NO_CARD);
    g.press(CIRCLE);
    assert_eq!(g.get(Of::Asks), 0);
    assert_eq!(g.get(Of::At), 1, "closing ASK_LOAD opened from Continue returns cursor to Continue");

    // 2. Load row sets card_from == 2 and returns to Load (2).
    g.press(DOWN);
    assert_eq!(g.get(Of::At), 2);
    g.press(CROSS);
    assert_eq!(g.choice(), SEE_SAVES);
    assert_eq!(g.get(Of::CardFrom), 2);
    g.card(NO_CARD);
    g.press(CIRCLE);
    assert_eq!(g.get(Of::At), 2, "closing ASK_LOAD opened from Load returns cursor to Load");

    // 3. Pad touched before listing finishes -> cursor stays where player put it.
    let mut g = start(&file, &f);
    g.open(Page::Title, 0);
    g.wait(0.1);
    g.press(DOWN);
    g.press(DOWN);
    assert_eq!(g.get(Of::At), 2);
    g.title_saves(true, 0);
    assert_eq!(g.get(Of::At), 2, "cursor must not jump once player touched the pad");

    // 4. Continue pressed while listing is still in flight queues ASK_LOAD + LOOKING + Choice::GO_ON.
    let mut g = start(&file, &f);
    g.open(Page::Title, 0);
    g.wait(0.1);
    g.title_listing(true);
    g.press(DOWN);
    assert_eq!(g.get(Of::At), 1);
    g.press(CROSS);
    assert_eq!(g.choice(), 2, "queued Continue emits Choice::GO_ON");
    assert_eq!(g.get(Of::Asks), 3, "ASK_LOAD opened");
    assert_eq!(g.get(Of::CardFrom), 1);
    assert_eq!(g.get(Of::CardNews), 1, "CardNews::LOOKING");

    // 5. No save found -> Continue stays faint and cursor stays on New game.
    let mut g = start(&file, &f);
    g.open(Page::Title, 0);
    g.wait(0.1);
    g.title_saves(false, 0);
    assert_eq!(g.get(Of::At), 0);
    g.press(DOWN);
    g.press(CROSS);
    assert_eq!((g.page(), g.choice(), g.get(Of::Asks)), (Page::Title, 0, 0));

    // 6. Pause -> Leave sets can_go_on = true before opening Title so cursor starts on Continue immediately.
    let mut g = start(&file, &f);
    g.press(START);
    assert_eq!(g.page(), Page::Pause);
    g.press(UP);
    g.press(CROSS);
    g.press(DOWN);
    g.press(CROSS);
    assert_eq!((g.page(), g.choice()), (Page::Title, 5));
    assert_eq!(g.get(Of::At), 1, "Pause -> Leave must open Title with cursor on Continue");
    g.press(CROSS);
    assert_eq!(g.choice(), 2, "Continue resumes waiting game");
}

/// 24.9: beside the health bar when hurt, the cure shortcut draws a key cap reading "Up"
/// (not the menus' double-arrow `BUTTON_UP`) without colliding with the left plate, item icon,
/// count, right plate, or bottom edge at both normal and widened small-text metrics.
#[test]
fn health_cure_key_says_up_without_overlap_at_both_sizes() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let (_normal_aligned, normal_bytes) = font_with_values();
    let mut wide_bytes = normal_bytes.clone();
    let font_off = u32::from_le_bytes(wide_bytes[8..12].try_into().unwrap()) as usize;
    assert_eq!(&wide_bytes[font_off..font_off + 4], b"FONT");
    let size_off = font_off + u32::from_le_bytes(wide_bytes[font_off + 12..font_off + 16].try_into().unwrap()) as usize;
    let glyph_off = font_off + u32::from_le_bytes(wide_bytes[size_off + 8..size_off + 12].try_into().unwrap()) as usize;
    for i in 0..224usize {
        let a = &mut wide_bytes[glyph_off + i * 8 + 7];
        *a = ((u16::from(*a) * 3) / 2).min(255) as u8;
    }

    for (label, bytes) in [("normal", normal_bytes), ("wide", wide_bytes)] {
        let letters = Aligned::new(&bytes);
        let mut g = start(&file, &f);
        g.give(f.me, f.items[5], 12);
        g.quick().aid = f.items[5];
        g.hurt(f.me, 80.0, f.potter);
        let hud = Hud { rounds: 6, spare: 12, ..Default::default() };
        let q = g.draw(&letters, &hud);
        within(&q, &bytes, label);

        let texts = writings(&q, &bytes);
        let up = texts.iter().find(|w| w.2.replace(' ', "") == "Up").unwrap_or_else(|| panic!("{label}: missing 'Up' cure key in {texts:?}"));
        let count = texts.iter().find(|w| w.2.replace(' ', "") == "12" && w.1 >= 380).unwrap_or_else(|| panic!("{label}: missing cure count '12' in {texts:?}"));

        // Key cap sits right of the left plate (x >= 270), icon sits right of key cap, count sits right of icon,
        // and all stay clear of the right rounds plate (WORDS_RIGHT - 162 = 430) and bottom edge (< 424).
        let cap = q.list[..q.count as usize]
            .iter()
            .find(|qd| qd.texture == 0xffff && qd.x >= 270 && i32::from(qd.x) < up.0 && qd.y >= 390 && qd.height == 17)
            .unwrap_or_else(|| panic!("{label}: missing key cap quad for 'Up'"));
        let icon = q.list[..q.count as usize]
            .iter()
            .find(|qd| qd.x >= cap.x + cap.width && i32::from(qd.x) < count.0 && qd.y >= 385 && qd.y <= 395 && qd.width >= 24 && qd.height >= 24);
        assert!(cap.x >= 270, "{label}: key cap overlaps left plate: {cap:?}");
        assert!(cap.y + 21 <= 420, "{label}: key cap touches bottom edge: {cap:?}");
        if let Some(ic) = icon {
            assert!(ic.x >= cap.x + cap.width, "{label}: icon overlaps key cap: {ic:?} vs {cap:?}");
            assert!(count.0 >= i32::from(ic.x + ic.width), "{label}: count overlaps icon: {count:?} vs {ic:?}");
        } else {
            assert!(count.0 >= i32::from(cap.x + cap.width), "{label}: count overlaps key cap: {count:?} vs {cap:?}");
        }
        assert!(count.0 < 430, "{label}: count reaches right plate: {count:?}");
    }
}

/// The quick key reckons the health of an aid by itself, to be quick; it takes what it would take with `Story::heals`. With `STORY` a real file's
/// aids too: `STORY=<folder>/STORY.DAT`.
#[test]
fn cure_takes_what_the_storys_own_reckoning_says() {
    for f in [full(), with_skilled_aids()] {
        let file = Aligned::new(&f.bytes);
        let (differ, picked) = start(&file, &f).cure_differs(1, 20_000);
        assert!(differ == 0 && picked > 2_000, "{differ} of 20000 bags differ, {picked} had something to take");
    }
    if let Ok(path) = std::env::var("STORY") {
        let file = Aligned::new(&{ let d = std::fs::read(path).unwrap(); d[..u32::from_le_bytes(d[8..12].try_into().unwrap()) as usize].to_vec() }); // without what follows the story
        let (differ, picked) = Game::new(&file).unwrap().cure_differs(2, 200_000);
        println!("the file: {differ} of 200000 bags differ, {picked} had something to take");
        assert!(differ == 0 && picked > 20_000);
    }
}
