//! The laws of docs/invariants.md about what a disc says before its opening film: 48.1, the words in the style file, checked before use, and what
//! the tool writes read as the engine reads it; and 48.2, the steps of the pages, by the clock, with a button that counts after a second.

use corecheck as _; // brings the engine's code along
use roomtool::style::Page;
use std::ffi::{c_char, CStr};

#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct Block([u8; 16]);
/// A file in aligned memory: where it lies and how long it is.
struct File(Vec<Block>, usize);

impl File {
    fn new(d: &[u8]) -> File {
        let mut v = vec![Block([0; 16]); d.len() / 16 + 1];
        d.chunks(16).zip(&mut v).for_each(|(b, l)| l.0[..b.len()].copy_from_slice(b));
        File(v, d.len())
    }
    fn at(&self) -> *const Block {
        self.0.as_ptr()
    }
}
fn message(m: *const c_char) -> Option<String> {
    (!m.is_null()).then(|| unsafe { CStr::from_ptr(m) }.to_string_lossy().into_owned())
}
/// Room enough for the engine's `Pages`.
#[repr(C, align(16))]
struct Steps([u8; 128]);

extern "C" {
    fn law_style_check(s: *const Block, size: u32) -> *const c_char;
    fn law_style_check_kept(file: *const u8, kept: u32, size: u32) -> *const c_char;
    fn law_style_page(s: *const Block, which: u32, part: u32, tenths: *mut u32) -> *const c_char;
    fn law_pages_start(p: *mut Steps, s: *const Block);
    fn law_pages_step(p: *mut Steps, down: bool, seconds: f32) -> bool;
    fn law_pages_on(p: *const Steps) -> bool;
    fn law_pages_at(p: *const Steps) -> u32;
    fn law_pages_light(p: *const Steps) -> f32;
    fn law_style_title_is_null(s: *const Block) -> bool;
    fn law_style_aim_name(s: *const Block) -> *const c_char;
}

struct Random(u32);
impl Random {
    fn below(&mut self, n: u32) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0 % n
    }
}

/// The three pages of the player's disc: tenths of a second, the large sentence and the small one, as `fnvps2` writes them.
const OF_THE_DISC: [(u32, &str, &str); 3] = [
    (25, "Your journey is about to begin.", "First, a short film."),
    (50, "This is an unofficial fan version.", "Fallout: New Vegas belongs to Bethesda Softworks and was made by Obsidian Entertainment. They have no part in this."),
    (35, "Built with the help of NVForever,", "the open-source engine that showed us how the original works. Thank you."),
];

/// Our style with these pages.
fn style(pages: &[(u32, &str, &str)]) -> Vec<u8> {
    let pages = pages.iter().map(|&(tenths, large, small)| Page { tenths, large: large.into(), small: small.into() }).collect();
    roomtool::style::Style { pages, ..roomtool::style::ours() }.write().unwrap()
}
/// What the engine finds wrong with a style, if anything.
fn check(d: &[u8]) -> Option<String> {
    let f = File::new(d);
    message(unsafe { law_style_check(f.at(), f.1 as u32) })
}
/// A whole file: the engine finds nothing wrong with it.
fn whole(d: &[u8]) {
    assert!(check(d).is_none(), "{}", check(d).unwrap_or_default());
}

/// What a disc says before its film is in its style file as `format/style.md` says, and nothing else passes: the table is where the header says and
/// nowhere else, each page has a time from one second to a minute, and its words are there, whole, readable, and before the sheet.
#[test]
fn style_pages_are_checked_before_use() {
    use roomtool::style::Style;
    let word = "Built with the help of NVForever,";
    // None, one and four pages make whole files: the least time, the most, and a page with only a large sentence.
    for pages in [vec![], vec![OF_THE_DISC[0]], vec![(10, word, ""), OF_THE_DISC[1], (600, "A", "B"), OF_THE_DISC[2]]] {
        whole(&style(&pages));
    }
    // What the tool refuses to write cannot be made at all: five pages, a time outside the file's, a page without words, letters that are not of the file.
    let page = |tenths: u32, large: &str, small: &str| Page { tenths, large: large.into(), small: small.into() };
    let written = |pages: Vec<Page>| Style { pages, ..roomtool::style::ours() }.write().is_ok();
    assert!(!written((0..5).map(|_| page(25, word, "")).collect()));
    for tenths in [0, 9, 601] {
        assert!(!written(vec![page(tenths, word, "")]), "{tenths}");
    }
    assert!(!written(vec![page(25, "", "")]) && !written(vec![page(25, "A\tB", "")]) && !written(vec![page(25, word, "\u{e9}")]));

    let d = style(&OF_THE_DISC);
    whole(&d);
    let u = |at: usize| u32::from_le_bytes(d[at..at + 4].try_into().unwrap());
    let (table, letters) = (u(52) as usize, u(8) as usize);
    // Everything but the sheet stays in memory once the sheet is in the graphics memory: the pages are there before it.
    let kept = letters + u(letters + 24) as usize;
    assert!(kept < d.len() && table + 3 * 12 <= letters);
    for i in 0..3 {
        assert!(u(table + 12 * i + 4) < kept as u32 && u(table + 12 * i + 8) < kept as u32, "the words of page {i} before the sheet");
    }
    let wrong = |at: usize, v: u32| {
        let mut d = d.clone();
        d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        let found = check(&d);
        assert!(found.is_some(), "{at}: {v} was taken");
        found.unwrap()
    };
    const MISSING: &str = "style: the pages are missing";
    // An offset without a count, a count without an offset, more than four, and a table that is not on 4, past the end, or behind the sheet.
    for (at, v) in [(52, 0), (56, 0), (56, 5), (56, u32::MAX), (52, table as u32 + 1), (52, table as u32 + 2), (52, table as u32 + 3), (52, d.len() as u32 & !3), (52, u32::MAX & !3), (52, kept as u32 & !3)] {
        assert_eq!(wrong(at, v), MISSING, "{at}: {v}");
    }
    // Fewer pages than the table has is still whole: the third is not read.
    let mut two = d.clone();
    two[56..60].copy_from_slice(&2u32.to_le_bytes());
    whole(&two);
    let f = File::new(&two);
    assert!(unsafe { law_style_page(f.at(), 2, 0, &mut 0) }.is_null(), "no third page");
    // The time of each page: from one second to a minute.
    for i in 0..3 {
        for tenths in [10u32, 600] {
            let mut d = d.clone();
            d[table + 12 * i..table + 12 * i + 4].copy_from_slice(&tenths.to_le_bytes());
            whole(&d);
        }
        for tenths in [0u32, 9, 601, u32::MAX] {
            assert_eq!(wrong(table + 12 * i, tenths), "style: a page without a time", "page {i}: {tenths}");
        }
    }
    // Where the words are said to lie: in nothing, behind the sheet, outside the file, or in the table, whose bytes are not letters.
    const NOT_THERE: &str = "style: the words of a page are missing";
    for part in [4usize, 8] {
        for v in [u32::MAX & !3, kept as u32, kept as u32 + 4096, d.len() as u32, d.len() as u32 + 4] {
            assert_eq!(wrong(table + 12 + part, v), NOT_THERE, "part {part}: {v}");
        }
        assert!(check(&with_word(d.clone(), table + 12 + part, 0)).is_some());
        assert!(check(&with_word(d.clone(), table + 12 + part, table as u32)).is_some());
        // #218.4: printable bytes before the end of the page table (names or a page's tenths byte) must also be refused.
        let name_off = u(44);
        assert_eq!(wrong(table + 12 + part, name_off), NOT_THERE, "part {part}: name_offset");
        let mut two = style(&[(25, "First page", "Sub"), (50, "Second page", "Sub")]);
        let t2 = u32::from_le_bytes(two[52..56].try_into().unwrap()) as usize;
        two[t2 + part..t2 + part + 4].copy_from_slice(&((t2 + 12) as u32).to_le_bytes()); // points at 50 ('2')
        assert_eq!(check(&two).unwrap(), NOT_THERE, "part {part}: printable page table entry");
    }
    // Words that are not of the file: under a space, DEL, and anything above 126; and a large sentence that is empty.
    const UNREADABLE: &str = "style: words that cannot be read";
    let large = u(table + 4) as usize;
    for byte in [0x1fu8, 0x7f, 0x80, 0xff] {
        let mut d = d.clone();
        d[large + 5] = byte;
        assert_eq!(check(&d).unwrap(), UNREADABLE, "byte {byte}");
    }
    let small = u(table + 8) as usize;
    let mut d = d.clone();
    d[small] = 0x7f;
    assert_eq!(check(&d).unwrap(), UNREADABLE, "in the small sentence");
    // The small sentence may be empty; the large one may not.
    let mut d = d.clone();
    d[small] = 0;
    whole(&d);
    let mut d = d.clone();
    d[large] = 0;
    assert_eq!(check(&d).unwrap(), "style: a page without words");
    // What the console keeps once the sheet is in its graphics memory is the first `kept` bytes, and nothing behind them is anybody's. The
    // check reads nothing there: over a copy of those bytes, laid so that the byte behind them cannot be read, a whole file is whole still.
    // Were anything behind them read, the test would die by a fault.
    let kept_check = |d: &[u8]| message(unsafe { law_style_check_kept(d.as_ptr(), kept as u32, d.len() as u32) });
    let disc = style(&OF_THE_DISC);
    let found = kept_check(&disc);
    assert!(found.is_none(), "over what is kept alone the check says {found:?}");
    // A sentence whose letters go on to the end of what is kept: the search for its end stops there, and does not read on behind the sheet,
    // where letters and a 0 are laid for it to find. It has no end the engine takes, and is refused.
    let mut beyond = with_word(disc.clone(), table + 4, kept as u32 - 1);
    beyond[kept - 1] = b'x';
    beyond[kept..kept + 2].copy_from_slice(&[b'y', 0]);
    assert_eq!(check(&beyond).unwrap(), UNREADABLE);
    assert_eq!(kept_check(&beyond).as_deref(), Some(UNREADABLE));
    // A sentence without an end before the letters.
    let mut d = d.clone();
    d[table + 36..letters].fill(b'x');
    assert_eq!(check(&d).unwrap(), UNREADABLE);
    // And cut anywhere.
    for n in (0..d.len()).step_by(499) {
        assert!(check(&d[..n]).is_some(), "cut at {n}");
    }
}

/// The same style with a four-byte word of the header or of the table changed.
fn with_word(mut d: Vec<u8>, at: usize, v: u32) -> Vec<u8> {
    d[at..at + 4].copy_from_slice(&v.to_le_bytes());
    d
}

/// What the tool writes the engine reads as it was written: Kilnlight's disc says nothing, and the player's three pages come back word for word,
/// with the pictures of the title before them.
#[test]
fn pages_are_written_as_the_engine_reads_them() {
    use roomtool::style::Style;
    // Kilnlight's disc: no page is on, and no step takes time.
    let none = roomtool::style::ours().write().unwrap();
    whole(&none);
    assert_eq!(&none[52..64], &[0; 12], "no offset, no count, zero");
    let f = File::new(&none);
    let mut p = Steps([0; 128]);
    unsafe { law_pages_start(&mut p, f.at()) };
    assert!(!unsafe { law_pages_on(&p) } && !unsafe { law_pages_step(&mut p, false, 1.0) });
    assert_eq!(unsafe { law_pages_light(&p) }, 0.0);
    // What the engine reads of a style: each page's time and its two sentences.
    let read = |d: &[u8]| -> Vec<(u32, String, String)> {
        let f = File::new(d);
        let word = |which: u32, part: u32, tenths: &mut u32| unsafe {
            let w = law_style_page(f.at(), which, part, tenths);
            (!w.is_null()).then(|| CStr::from_ptr(w).to_string_lossy().into_owned())
        };
        (0..8).filter_map(|which| {
            let mut tenths = 0;
            let large = word(which, 0, &mut tenths)?;
            Some((tenths, large, word(which, 1, &mut tenths).unwrap()))
        }).collect()
    };
    assert!(read(&none).is_empty());
    let plain = |w, h| room::Image::from_fn(w, h, |x, y| [x as u8, y as u8, 9, 255]);
    let page = |(tenths, large, small): (u32, &str, &str)| Page { tenths, large: large.into(), small: small.into() };
    let disc = Style { title: Some([plain(512, 256), plain(256, 64)]), pages: OF_THE_DISC.iter().map(|&p| page(p)).collect(), ..roomtool::style::ours() }.write().unwrap();
    whole(&disc);
    assert_eq!(read(&disc), OF_THE_DISC.iter().map(|&(t, l, s)| (t, l.into(), s.into())).collect::<Vec<_>>());
    let u = |at: usize| u32::from_le_bytes(disc[at..at + 4].try_into().unwrap()) as usize;
    // Right behind the title's pictures (their table, and 149,504 bytes of texels with their palettes), before the letters.
    let half = |at: usize| u16::from_le_bytes(disc[at..at + 2].try_into().unwrap()) as usize;
    let title = u(48);
    let behind = (0..2).map(|k| u(title + 16 * k + 12) + half(title + 16 * k) * half(title + 16 * k + 2)).max().unwrap();
    assert!(behind - title >= 32 + 149_504, "the title's data is {behind} after its table");
    assert_eq!(u(52), behind);
    assert!(u(52) + 3 * 12 < u(8) && u(8) % 16 == 0, "the letters come after the pages, on 16");
    // Four is the most, and an empty small sentence is read as one.
    let four = Style { pages: [OF_THE_DISC[0], (10, "A", ""), (600, "B", "C c"), OF_THE_DISC[2]].iter().map(|&p| page(p)).collect(), ..roomtool::style::ours() }.write().unwrap();
    whole(&four);
    let read = read(&four);
    assert_eq!(read.iter().map(|p| p.0).collect::<Vec<_>>(), [25, 10, 600, 35]);
    assert_eq!((read[1].1.as_str(), read[1].2.as_str()), ("A", ""));
}

/// Shows the pages in steps of one picture, `field`; with `slow`, every ninth picture or so takes two. `down` tells whether CROSS or START is down
/// during the step that begins at that time. When each page ended, counted from the start, and whether each was once fully light.
fn shown(d: &[u8], field: f32, slow: bool, down: impl Fn(f32) -> bool) -> (Vec<f32>, Vec<bool>) {
    let f = File::new(d);
    let (mut r, mut p, mut t) = (Random(19), Steps([0; 128]), 0.0);
    let (mut ended, mut full) = (vec![], vec![]);
    unsafe { law_pages_start(&mut p, f.at()) };
    assert!(unsafe { law_pages_on(&p) }, "a page is on at the start");
    loop {
        let seconds = if slow && r.below(9) == 0 { 2.0 * field } else { field };
        let on = unsafe { law_pages_step(&mut p, down(t), seconds) };
        t += seconds;
        if !on {
            ended.push(t);
            break;
        }
        let at = unsafe { law_pages_at(&p) } as usize;
        while full.len() <= at {
            full.push(false);
        }
        full[at] |= unsafe { law_pages_light(&p) } >= 1.0 - 1e-6;
        if at == ended.len() + 1 {
            ended.push(t);
        }
    }
    (ended, full)
}

/// Each page stands its own time, by the clock and not by pictures, at every rate they come; CROSS or START goes on to the next once it has stood a
/// second, and a button held from before counts for nothing.
#[test]
fn pages_go_by_the_clock_and_a_button_after_a_second() {
    const END: [f32; 3] = [2.5, 7.5, 11.0]; // where the disc's three pages end by their own times
    let d = style(&OF_THE_DISC);
    for field in [1.0 / 30.0, 1.0 / 50.0, 1.0 / 59.94] {
        let (ended, full) = shown(&d, field, true, |_| false);
        assert_eq!((ended.len(), full.len()), (3, 3));
        for (i, &t) in ended.iter().enumerate() {
            assert!(t > END[i] - 1e-4 && t <= END[i] + 2.0 * field + 1e-4, "{} pictures a second: page {i} ended at {t}", 1.0 / field);
        }
        assert!(full.iter().all(|&f| f), "each page was fully light once");
    }
    // The clock holds through steps that are not pictures: in steps of 0.3 s the first page ends one step late, at 2.7 s; the 0.2 s by which
    // it ran past its time is taken from the second, which ends on its own time, at 7.5 s; the third ends at 11.1 s, a tenth past its time, for
    // no page follows.
    let (ended, _) = shown(&d, 0.3, false, |_| false);
    for (t, want) in ended.iter().zip([2.7, 7.5, 11.1]) {
        assert!((t - want).abs() < 1e-4, "in steps of 0.3 s a page ended at {t} and not at {want}");
    }
    // The light of a page: nothing as it comes, half after 0.15 s, whole after a third; half again 0.15 s before it goes, a thirtieth 0.01 s
    // before, and nothing with it.
    let f = File::new(&d);
    let mut p = Steps([0; 128]);
    unsafe { law_pages_start(&mut p, f.at()) };
    let light = |p: &Steps| unsafe { law_pages_light(p) };
    assert_eq!(light(&p), 0.0);
    let mut t = 0.0;
    for (seconds, want) in [(0.15, 0.5), (0.15, 1.0), (1.9, 1.0), (0.15, 0.5), (0.14, 1.0 / 30.0)] {
        assert!(unsafe { law_pages_step(&mut p, false, seconds) });
        t += seconds;
        assert!((light(&p) - want).abs() < 0.01, "{t}: the light is {}", light(&p));
        assert_eq!(unsafe { law_pages_at(&p) }, 0);
    }
    assert!(unsafe { law_pages_step(&mut p, false, 0.02) }, "the next page is on");
    assert_eq!((unsafe { law_pages_at(&p) }, light(&p)), (1, 0.0), "it begins dark");

    // A button, in pictures of a sixtieth.
    let field = 1.0 / 60.0;
    let nearly = |t: f32, end: f32| t > end - 1e-4 && t <= end + 2.0 * field + 1e-4;
    let by_the_clock = |what: &str, ended: &[f32]| {
        assert_eq!(ended.len(), 3, "{what}");
        for (i, &t) in ended.iter().enumerate() {
            assert!(nearly(t, END[i]), "{what}: page {i} ended at {t} and not at {}", END[i]);
        }
    };
    // Held from the title and never let go: it counts for nothing, on any page.
    by_the_clock("held from the title", &shown(&d, field, false, |_| true).0);
    // A tap before the page has stood a second.
    for tap in [0.0f32, 0.5, 15.0 / 16.0, 59.0 / 60.0] {
        by_the_clock(&format!("a tap at {tap}"), &shown(&d, field, false, |t| (t - tap).abs() < field / 4.0).0);
    }
    // Pressed once it has stood a second, or a little before and held: the page goes from its first second, and is gone a third of a second later;
    // those after it by their own times. Pressed later: it goes from the press.
    for pressed in [0.8f32, 1.0, 1.5] {
        let ended = shown(&d, field, false, |t| t >= pressed - 1e-4).0;
        let goes = pressed.max(1.0) + 0.3;
        for (i, &t) in ended.iter().enumerate() {
            assert!(nearly(t, [goes, goes + 5.0, goes + 8.5][i]), "pressed at {pressed}: page {i} ended at {t}");
        }
    }
    // Held into the second page, let go, and pressed half a second into it: that page goes from its first second, and the last follows by its time.
    let ended = shown(&d, field, false, |t| t < 2.0 - 1e-4 || t >= 3.0 - 1e-4).0;
    for (i, &t) in ended.iter().enumerate() {
        assert!(nearly(t, [2.5, 3.8, 7.3][i]), "held, let go at 2 s, pressed at 3 s: page {i} ended at {t}");
    }
    // The same on the last page, which is then the end of it.
    let ended = shown(&d, field, false, |t| t >= 8.5 - 1e-4).0;
    for (i, &t) in ended.iter().enumerate() {
        assert!(nearly(t, [2.5, 7.5, 8.8][i]), "pressed on the last page: page {i} ended at {t}");
    }
    // In the last third of a page's time a button leaves its end where it is.
    by_the_clock("pressed at 2.4 s", &shown(&d, field, false, |t| t >= 2.4 - 1e-4).0);

    // A long step: the page whose time passed in it is gone, and the next begins dark with its whole time.
    unsafe { law_pages_start(&mut p, f.at()) };
    assert!(unsafe { law_pages_step(&mut p, true, 5.0) });
    assert_eq!((unsafe { law_pages_at(&p) }, light(&p)), (1, 0.0));
    for _ in 0..9 {
        assert!(unsafe { law_pages_step(&mut p, true, 0.1) } && unsafe { law_pages_at(&p) } == 1, "held from the page before: it counts for nothing");
    }
    assert!(unsafe { law_pages_step(&mut p, false, 0.1) }, "let go at its first second: it stands");
    assert_eq!(unsafe { law_pages_at(&p) }, 1);
    for _ in 0..2 {
        assert!(unsafe { law_pages_step(&mut p, true, 0.1) } && unsafe { law_pages_at(&p) } == 1, "pressed at its first second: it goes out, in a third of a second");
    }
    assert!(unsafe { law_pages_step(&mut p, true, 0.1) });
    assert_eq!(unsafe { law_pages_at(&p) }, 2, "gone a third of a second after it was pressed");
    assert!(!unsafe { law_pages_step(&mut p, false, 3.5) }, "the last page by its time");
    assert!(!unsafe { law_pages_on(&p) } && !unsafe { law_pages_step(&mut p, true, 0.0) }, "and nothing more");
    assert_eq!((unsafe { law_pages_at(&p) }, light(&p)), (3, 0.0));

    // #218.3: natural transition while button is up, then press & hold on the very first step of the next page must end it early (~3.8-3.9 s).
    let d2 = style(&[(25, "One", ""), (25, "Two", "")]);
    let f2 = File::new(&d2);
    unsafe { law_pages_start(&mut p, f2.at()) };
    let mut t = 0.0f32;
    let mut pressed = false;
    while unsafe { law_pages_on(&p) } {
        if unsafe { law_pages_at(&p) } == 1 {
            pressed = true;
        }
        unsafe { law_pages_step(&mut p, pressed, 0.1) };
        t += 0.1;
    }
    assert!(t < 4.1, "button pressed right after natural transition must skip page 1 early, got {t} s");

    // Step far beyond an hour clamps microseconds cleanly without overflow (pages.cpp:5).
    unsafe { law_pages_start(&mut p, f2.at()) };
    assert!(unsafe { law_pages_step(&mut p, false, 4000.0) });
    assert_eq!(unsafe { law_pages_at(&p) }, 1);
}

#[test]
fn style_aim_name_is_checked_before_use() {
    use roomtool::style::Style;
    let plain = |w, h| room::Image::from_fn(w, h, |x, y| [x as u8, y as u8, 9, 255]);
    let base = roomtool::style::ours().write().unwrap();
    let f_base = File::new(&base);
    assert!(unsafe { law_style_title_is_null(f_base.at()) });
    assert_eq!(message(unsafe { law_style_aim_name(f_base.at()) }).as_deref(), Some(""));

    let with_title = Style { title: Some([plain(512, 256), plain(256, 64)]), ..roomtool::style::ours() }.write().unwrap();
    assert!(!unsafe { law_style_title_is_null(File::new(&with_title).at()) });

    let u = |d: &[u8], at: usize| u32::from_le_bytes(d[at..at + 4].try_into().unwrap()) as usize;
    let letters = u(&base, 8);
    let kept = letters + u(&base, letters + 24);
    let name_off = u(&base, 44);
    let slot = name_off + 16; // inside name[0]'s zero-padded tail, well before kept

    // Valid short ASCII aim name.
    let mut good = with_word(base.clone(), 60, slot as u32);
    good[slot..slot + 4].copy_from_slice(b"AIM\0");
    whole(&good);
    assert_eq!(message(unsafe { law_style_aim_name(File::new(&good).at()) }).as_deref(), Some("AIM"));

    // Offset at/past kept -> missing.
    for at in [kept as u32, kept as u32 + 4] {
        assert_eq!(check(&with_word(base.clone(), 60, at)).as_deref(), Some("style: the aim name is missing"));
    }
    // Empty, too long (>= 12), non-printable (< 32 / >= 127), and unterminated at kept -> unreadable.
    const BAD: &str = "style: an aim name that cannot be read";
    assert_eq!(check(&with_word(base.clone(), 60, slot as u32)).as_deref(), Some(BAD)); // empty ""
    for bytes in [&b"ABCDEFGHIJKL\0"[..], &b"A\x1fB\0"[..], &b"A\x7fB\0"[..]] {
        let mut d = with_word(base.clone(), 60, slot as u32);
        d[slot..slot + bytes.len()].copy_from_slice(bytes);
        assert_eq!(check(&d).as_deref(), Some(BAD));
    }
    let mut at_end = with_word(base.clone(), 60, (kept - 2) as u32);
    at_end[kept - 2..kept].copy_from_slice(b"xy");
    assert_eq!(check(&at_end).as_deref(), Some(BAD));
}
