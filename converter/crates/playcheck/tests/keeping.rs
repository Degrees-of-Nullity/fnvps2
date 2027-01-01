//! What must hold for saves on memory cards (docs/invariants.md, 12.5 to 12.9 and 12.20 to 12.24): the engine's side against cards made of code, on which every
//! write can be cut off anywhere, and which can be pulled out or exchanged at any time.

use playcheck::keeping::{Do, Keeper, News, FAILED, NONE, NOTHING, OTHER, PAGE, RAW};
use playcheck::playing::{good, numbered};

const STORY: u32 = 77;
const STATE: u32 = 4096;
const MOST: u32 = 8192;
const ICON: [u8; 3000] = [9; 3000];
const ICON_SYS: [u8; 964] = [5; 964];

/// As the engine has it, so that these saves do not grow old when it rises.
fn version() -> u32 {
    let words = include_str!("../../../../runtime/play/save.h");
    words.split("SAVE_VERSION = ").nth(1).and_then(|w| w.split(';').next()?.parse().ok()).expect("SAVE_VERSION in save.h")
}
/// KiB that a folder with four files takes, itself and in the list above it: measured in PCSX2 (tools/saves.py).
const FOLDER: i32 = 4;

/// A good save with this number, and with other content for each.
fn save(serial: u32, bytes: usize) -> Vec<u8> {
    let mut s = vec![0; 128];
    s[..4].copy_from_slice(b"SAVE");
    for (at, v) in [(4, version()), (12, bytes as u32), (20, STORY), (24, STATE)] {
        s[at..at + 4].copy_from_slice(&u32::to_le_bytes(v));
    }
    s[64..64 + 9].copy_from_slice(b"Somebody ");
    s[64 + 9] = b'0' + (serial % 10) as u8;
    s[96..100].copy_from_slice(&u32::to_le_bytes(serial * 60));
    s[102] = serial as u8;
    s.extend((128..bytes).map(|i| (i as u32 * 7 + serial) as u8));
    numbered(&s, serial)
}
fn serial(save: &[u8]) -> Option<u32> {
    good(save, STORY, STATE).then(|| u32::from_le_bytes(save[16..20].try_into().unwrap()))
}

#[derive(Clone, Debug, PartialEq)]
struct Card {
    there: bool,
    formatted: bool,
    free: i32, // KiB
    folder: bool,
    files: [Option<Vec<u8>>; 4],
    unreadable: [bool; 4],
    /// While it is not formatted: what lies on it, page by page. All others are erased.
    pages: Vec<(u16, Vec<u8>)>,
    erased: u8,
    bad_page: Option<u16>,
    how: How,
}
#[derive(Clone, Copy, Debug, PartialEq)]
enum How {
    Works,
    Foreign,     // not for this console
    Protected,   // nothing can be written
    Unwilling,   // cannot be formatted
    Lying,       // says that it was, and is not
}
fn kib(bytes: usize) -> i32 {
    bytes.div_ceil(1024) as i32
}
/// How a write ends when the power goes: after so many bytes; what is behind them.
#[derive(Clone, Copy, Debug)]
enum Rest {
    Nothing,
    Old,
    Zeros,
}
impl Card {
    fn new() -> Card {
        Card { there: true, formatted: true, free: 8000, folder: false, files: Default::default(), unreadable: [false; 4], pages: vec![], erased: 0xff, bad_page: None, how: How::Works }
    }
    /// As it comes from the shop, or from PCSX2.
    fn raw() -> Card {
        Card { formatted: false, ..Card::new() }
    }
    fn with(saves: [Option<Vec<u8>>; 2]) -> Card {
        let [a, b] = saves;
        Card { folder: true, files: [a, b, Some(ICON.to_vec()), Some(ICON_SYS.to_vec())], ..Card::new() }
    }
    fn act(&mut self, what: Do) -> i32 {
        if !self.there {
            return if matches!(what, Do::Look) { NONE } else { FAILED };
        }
        if self.how == How::Foreign {
            return if matches!(what, Do::Look) { OTHER } else { FAILED };
        }
        if !self.formatted {
            return match what {
                Do::Look => RAW,
                Do::Still => 0,
                Do::Raw(which, to) => {
                    for (page, to) in which.iter().zip(to.chunks_mut(PAGE)) {
                        if self.bad_page == Some(*page) {
                            return FAILED;
                        }
                        to.fill(self.erased);
                        if let Some((_, there)) = self.pages.iter().find(|p| p.0 == *page) {
                            to.copy_from_slice(there);
                        }
                    }
                    0
                }
                Do::Format => {
                    assert!(self.empty(), "this one has something on it: {:?}", self.pages.iter().map(|p| p.0).collect::<Vec<_>>());
                    match self.how {
                        How::Works => *self = Card::new(),
                        How::Lying => {}
                        _ => return FAILED,
                    }
                    0
                }
                _ => FAILED,
            };
        }
        match what {
            Do::Raw(..) | Do::Format => panic!("nobody may do this to a card with files on it"),
            Do::Write(..) | Do::Folder if self.how == How::Protected => FAILED,
            Do::Look => self.free,
            Do::Still => 0,
            Do::Folder => {
                if !self.folder && self.free < FOLDER {
                    return FAILED;
                }
                self.free -= if self.folder { 0 } else { FOLDER };
                self.folder = true;
                0
            }
            Do::Read(f, _) if self.unreadable[f as usize] => FAILED,
            Do::Read(f, to) => match &self.files[f as usize] {
                Some(file) => {
                    let n = file.len().min(to.len());
                    to[..n].copy_from_slice(&file[..n]);
                    n as i32
                }
                None => NOTHING,
            },
            Do::Write(f, from) => {
                let f = f as usize;
                let before = self.files[f].as_ref().map_or(0, |o| kib(o.len()));
                let fits = (self.free + before) * 1024;
                if !self.folder || kib(from.len()) > self.free + before {
                    self.files[f] = Some(from[..fits.clamp(0, from.len() as i32) as usize].to_vec());
                    self.free = 0;
                    return FAILED;
                }
                self.free += before - kib(from.len());
                self.files[f] = Some(from.to_vec());
                self.unreadable[f] = false;
                from.len() as i32
            }
        }
    }
    /// Nothing but what formatting leaves, wherever it was cut off.
    fn empty(&self) -> bool {
        let clean = formatted();
        self.pages.iter().all(|p| clean.contains(p))
    }
    /// The power goes while this is done.
    fn cut(&mut self, what: Do, after: usize, rest: Rest) {
        if let Do::Write(f, from) = what {
            let old = self.files[f as usize].take().unwrap_or_default();
            let mut now = from[..after.min(from.len())].to_vec();
            match rest {
                Rest::Nothing => {}
                Rest::Old => now.extend(old.iter().skip(after)),
                Rest::Zeros => now.resize(from.len(), 0),
            }
            self.files[f as usize] = Some(now);
        }
    }
    fn newest(&self) -> Option<u32> {
        self.files[..2].iter().zip(self.unreadable).filter_map(|(f, bad)| f.as_ref().filter(|_| !bad).and_then(|f| serial(f))).max()
    }
}

/// The pages that formatting writes, the last one last: the lists of clusters, the list of folders, and then what says that the card is formatted.
fn formatted() -> Vec<(u16, Vec<u8>)> {
    let words = |f: &dyn Fn(usize) -> u32| (0..PAGE / 4).flat_map(|i| f(i).to_le_bytes()).collect::<Vec<u8>>();
    let mut pages = vec![(16, words(&|i| if i < 32 { 9 + i as u32 } else { u32::MAX }))];
    for page in 18..82u16 {
        let first = (page as usize - 18) * PAGE / 4;
        pages.push((page, words(&|i| if first + i == 0 || first + i > 8094 { u32::MAX } else { 0x7fff_ffff })));
    }
    pages.push((82, entry(".", 2)));
    pages.push((83, entry("..", 0)));
    let mut head = b"Sony PS2 Memory Card Format 1.2.0.0".to_vec();
    head.resize(PAGE, 0);
    pages.push((0, head));
    pages
}
fn entry(name: &str, length: u32) -> Vec<u8> {
    let mut e = vec![0; PAGE];
    e[..2].copy_from_slice(&0x8427u16.to_le_bytes());
    e[4..8].copy_from_slice(&length.to_le_bytes());
    e[64..64 + name.len()].copy_from_slice(name.as_bytes());
    e
}

fn keeper() -> Keeper {
    Keeper::new(STORY, STATE, MOST, &ICON, &ICON_SYS)
}
/// Goes on until nothing is to be done.
fn finish(k: &mut Keeper, cards: &mut [Card; 2]) -> News {
    for _ in 0..200 {
        if !k.step(|card, what| cards[card].act(what)) {
            assert!(!k.works());
            return k.news();
        }
    }
    panic!("it never ends");
}
fn load(cards: &mut [Card; 2]) -> Option<u32> {
    let mut k = keeper();
    k.load();
    let before = cards.clone();
    let news = finish(&mut k, cards);
    assert!(before == *cards, "loading changes nothing on a card");
    match news {
        News::Loaded => Some(serial(k.there(MOST as usize)).expect("a good save is there")),
        News::NoSave | News::Damaged | News::OtherVersion | News::NoCard | News::NotFormatted | News::Failed | News::Gone => None,
        other => panic!("{other:?}"),
    }
}
fn no_card() -> Card {
    Card { there: false, ..Card::new() }
}

/// What a card can hold in one of its places before somebody saves.
fn places() -> Vec<(Option<Vec<u8>>, bool)> {
    let torn: Vec<_> = save(9, 3000)[..1700].to_vec();
    let mut changed = save(9, 3000);
    changed[2000] ^= 4;
    let other_story = {
        let mut s = save(9, 3000);
        s[20] ^= 1;
        numbered(&s, 9)
    };
    let mut p = vec![(None, false)];
    p.extend([Some(save(3, 2500)), Some(save(4, 5000)), Some(save(1, 1500)), Some(vec![]), Some(torn), Some(changed), Some(other_story), Some(vec![0; 9000])].map(|f| (f, false)));
    p.push((Some(save(5, 2000)), true));
    p
}

/// 12.5: wherever the power goes while a game is saved, the last good save or the new one is there afterwards. 12.6: after "saved" it is the new one.
#[test]
fn a_good_save_survives_every_cut() {
    let (mut cuts, mut old_ones, mut new_ones, mut none) = (0, 0, 0, 0);
    for (a, a_bad) in places() {
        for (b, b_bad) in places() {
            for bare in [false, true] {
                let mut card = Card::with([a.clone(), b.clone()]);
                card.unreadable = [a_bad, b_bad, false, false];
                if bare {
                    card.files[3] = None; // the last save began on a new card and did not get far
                }
                let before = card.newest();
                let new = save(0, 3300);
                // How many things are done, without a cut?
                let mut cards = [card.clone(), no_card()];
                let mut k = keeper();
                k.save(&new);
                let mut steps = 0;
                while k.step(|c, what| cards[c].act(what)) {
                    steps += 1;
                }
                assert_eq!(k.news(), News::Saved, "{:?}", before);
                let number = before.map_or(1, |s| s + 1);
                assert_eq!(load(&mut cards), Some(number), "12.6");
                assert_eq!(cards[0].files[2..], Card::with([None, None]).files[2..], "the icon is whole");
                for at in 0..steps {
                    let mut wrote = false;
                    for after in [0, 1, 11, 63, 64, 65, 900, 1024, 2999, 3000, 3299, 3300] {
                        for rest in [Rest::Nothing, Rest::Old, Rest::Zeros] {
                            let mut cards = [card.clone(), no_card()];
                            let mut k = keeper();
                            k.save(&new);
                            for i in 0..=at {
                                k.step(|c, what| {
                                    if i < at {
                                        return cards[c].act(what);
                                    }
                                    wrote = matches!(what, Do::Write(..));
                                    cards[c].cut(what, after, rest);
                                    0
                                });
                            }
                            let there = load(&mut cards);
                            assert!(there == before || there == Some(number), "{before:?} was there, now {there:?}: cut in step {at} after {after} bytes, then {rest:?}");
                            cuts += 1;
                            old_ones += i32::from(there == before && before.is_some());
                            new_ones += i32::from(there == Some(number));
                            none += i32::from(there.is_none());
                            // And from there the next save works as ever.
                            let mut k = keeper();
                            k.save(&save(0, 2000));
                            assert_eq!(finish(&mut k, &mut cards), News::Saved);
                            assert_eq!(load(&mut cards), Some(there.map_or(1, |s| s + 1)));
                            assert_eq!(cards[0].files[2..], Card::with([None, None]).files[2..], "the icon is whole again");
                        }
                        if !wrote {
                            break;
                        }
                    }
                }
            }
        }
    }
    println!("{cuts} cuts: {old_ones} times the old save, {new_ones} times the new one, {none} times none, as before");
    assert!(cuts > 15_000 && old_ones > 5_000 && new_ones > 1_000 && none > 5_000);
}

/// 12.7: no card loses a good save when it is pulled out, or exchanged for another one with games of its own, before any step but a write that
/// follows at once on the look whether it is still there. 12.8: "saved" is only said when the save is on the card that is there.
#[test]
fn cards_come_and_go() {
    let (mut saved, mut failed, mut kept_from_harm) = (0, 0, 0);
    let new = save(0, 3300);
    let has_new = |card: &Card| card.files[..2].iter().flatten().any(|f| serial(f).is_some() && f[64..] == new[64..]);
    let later = [no_card(), Card::raw(), Card::new(), Card::with([Some(save(30, 1000)), Some(save(29, 1000))]), Card::with([Some(save(29, 1000)), Some(save(30, 1000))]), Card::with([Some(save(1, 6000)), None])];
    for (a, a_bad) in places() {
        for (b, b_bad) in places() {
            for (other, icon) in later.iter().flat_map(|c| [(c, true), (c, false)]) {
                for at in 0..20 {
                    let mut first = Card::with([a.clone(), b.clone()]);
                    first.unreadable = [a_bad, b_bad, false, false];
                    if !icon {
                        first.files[2..].fill(None);
                    }
                    let mut cards = [first.clone(), other.clone()];
                    let (mut inside, mut looked, mut still, mut i) = (0, 0, false, 0);
                    let mut k = keeper();
                    k.save(&new);
                    while k.step(|slot, what| {
                        if i >= at && !still {
                            inside = 1;
                        }
                        i += 1;
                        still = false;
                        match what {
                            _ if slot == 1 => if matches!(what, Do::Look) { NONE } else { FAILED },
                            Do::Still => {
                                still = looked == inside && cards[inside].there;
                                if still { 0 } else { FAILED }
                            }
                            _ => {
                                if matches!(what, Do::Look) {
                                    looked = inside;
                                }
                                cards[inside].act(what)
                            }
                        }
                    }) {}
                    let news = k.news();
                    assert!(cards[0].newest() >= first.newest(), "{first:?} lost its save when it was pulled out before step {at}");
                    assert!(cards[1].newest() >= other.newest(), "{other:?} lost its save when it came before step {at}");
                    assert_eq!(news == News::Saved, has_new(&cards[inside]), "{news:?} is said, step {at}");
                    kept_from_harm += i32::from(looked == 1 && at > 0);
                    match news {
                        News::Saved => saved += 1,
                        News::Failed | News::NoCard | News::Empty | News::Gone => failed += 1,
                        n => panic!("{n:?}"),
                    }
                }
            }
        }
    }
    println!("{saved} times saved, {failed} times not; {kept_from_harm} times the other card was looked at anew");
    assert!(saved > 1000 && failed > 1000 && kept_from_harm > 1000);
}

/// 12.7 for loading: what is loaded is the newest save of a card that was there, also when it is exchanged in between.
#[test]
fn cards_come_and_go_while_one_loads() {
    let (mut loaded, mut not) = (0, 0);
    let two = |a, b| Card::with([Some(save(a, 3000)), Some(save(b, 1000))]);
    for (first, other) in [(two(3, 2), two(29, 30)), (two(2, 3), two(30, 29)), (two(3, 2), no_card()), (two(29, 30), two(3, 2)), (two(4, 3), Card::new())] {
        let mut missed = 0;
        for at in 0..12 {
            let mut cards = [first.clone(), other.clone()];
            let (mut i, mut looked) = (0, 0);
            let mut k = keeper();
            k.load();
            while k.step(|slot, what| {
                i += 1;
                let inside = usize::from(i > at);
                match what {
                    _ if slot == 1 => if matches!(what, Do::Look) { NONE } else { FAILED },
                    Do::Still => if looked == inside && cards[inside].there { 0 } else { FAILED },
                    _ => {
                        if matches!(what, Do::Look) {
                            looked = inside;
                        }
                        cards[inside].act(what)
                    }
                }
            }) {}
            match k.news() {
                News::Loaded => {
                    let there = serial(k.there(MOST as usize));
                    assert!(there.is_some() && (there == first.newest() || there == other.newest()), "{there:?} was loaded, exchanged before step {at}: {:?} or {:?}", first.newest(), other.newest());
                    loaded += 1;
                }
                News::Failed | News::NoCard | News::NoSave | News::Damaged | News::Gone => missed += 1,
                n => panic!("{n:?}"),
            }
        }
        assert!(other.newest().is_none() || missed <= 1, "only when it is exchanged right before the reading: {missed} times, {:?} and {:?}", first.newest(), other.newest());
        not += missed;
    }
    println!("{loaded} times loaded, {not} times not");
    // Once for each pair the exchange comes between the last look and the reading; twice there is nothing on the other one.
    assert!(loaded > 40 && not > 5);
}

/// 12.8: a save that cannot be read today may be good tomorrow: a new one goes over it last. 12.9: the numbers go on from card to card, so that
/// the last save is the newest wherever it is.
#[test]
fn where_a_save_goes_and_which_number_it_gets() {
    let (nothing, bad) = ((None, false), (Some(vec![1; 500]), false));
    let (unread, good) = ((Some(save(5, 2000)), true), (Some(save(2, 2000)), false));
    for (a, b, place) in [(&nothing, &nothing, 0), (&bad, &nothing, 1), (&nothing, &bad, 0), (&unread, &nothing, 1), (&unread, &bad, 1), (&bad, &unread, 0), (&good, &unread, 1), (&unread, &good, 0), (&good, &bad, 1), (&bad, &good, 0)] {
        let mut card = Card::with([a.0.clone(), b.0.clone()]);
        card.unreadable = [a.1, b.1, false, false];
        let before = card.files.clone();
        let mut cards = [card, no_card()];
        let mut k = keeper();
        k.save(&save(0, 3300));
        assert_eq!(finish(&mut k, &mut cards), News::Saved);
        assert!(cards[0].files[1 - place] == before[1 - place] && cards[0].files[place] != before[place], "not at {place}: {before:?}");
    }
    let mut k = keeper();
    let mut cards = [Card::with([Some(save(6, 2000)), None]), no_card()];
    k.save(&save(0, 3300));
    assert_eq!(finish(&mut k, &mut cards), News::Saved);
    // That card goes, another one comes into the other slot.
    let [first, _] = std::mem::replace(&mut cards, [no_card(), Card::new()]);
    k.save(&save(0, 2100));
    assert_eq!(finish(&mut k, &mut cards), News::Saved);
    assert_eq!((first.newest(), cards[1].newest()), (Some(7), Some(8)));
    cards[0] = first;
    assert_eq!(load(&mut cards), Some(8), "the last one, not the one with the most saves");
}

/// A card that does not answer at once is asked again: three times.
#[test]
fn a_slow_card_is_asked_again() {
    for (misses, news) in [(0, News::Loaded), (2, News::Loaded), (3, News::Damaged)] {
        let mut cards = [Card::with([Some(save(3, 2500)), None]), no_card()];
        let mut left = misses;
        let mut k = keeper();
        k.load();
        while k.step(|c, what| {
            if matches!(what, Do::Read(..)) && left > 0 {
                left -= 1;
                return FAILED;
            }
            cards[c].act(what)
        }) {}
        assert_eq!(k.news(), news, "{misses} times without an answer");
    }
}

/// 12.6: a card is filled to its last KiB, and one that is too full stays as it was: also without an empty folder, which a console calls damaged.
#[test]
fn a_card_that_is_too_full_is_left_as_it_is() {
    let two = Card::with([Some(save(5, 2000)), Some(save(4, 2000))]);
    for (card, need) in [(Card::new(), FOLDER + kib(ICON.len()) + kib(ICON_SYS.len()) + kib(3300)), (two, kib(3300) - kib(2000))] {
        for free in 0..need + 3 {
            let card = Card { free, ..card.clone() };
            let mut cards = [card.clone(), no_card()];
            let mut k = keeper();
            k.save(&save(0, 3300));
            let news = finish(&mut k, &mut cards);
            assert_eq!(news, if free < need { News::Full } else { News::Saved }, "{free} KiB free, {need} needed");
            assert!(news == News::Saved || cards[0] == card, "{news:?} with {free} KiB free, but it has changed: {:?}", cards[0]);
        }
    }
}

/// 12.9: the player hears what is wrong, a card that serves is found in either slot, and what is loaded is the newest of both cards.
#[test]
fn the_right_card_and_the_right_word() {
    let good = |n| Some(save(n, 3000));
    let (none, raw, new) = (no_card(), Card::raw(), Card::new());
    let foreign = Card { how: How::Foreign, ..Card::new() };
    let full = Card { free: 2, ..Card::new() };
    let damaged = Card::with([Some(vec![1; 500]), None]);
    let dead = Card { unreadable: [true; 4], ..Card::with([good(3), good(4)]) };
    // Whole, but of an engine whose state was laid out in another way (21.17).
    let mut earlier = save(9, 3000);
    earlier[4..8].copy_from_slice(&(version() - 1).to_le_bytes());
    let earlier = Card::with([Some(numbered(&earlier, 9)), None]);
    for (cards, saving, loading) in [
        ([none.clone(), none.clone()], News::NoCard, News::NoCard),
        ([raw.clone(), none.clone()], News::Empty, News::NotFormatted),
        ([none.clone(), raw.clone()], News::Empty, News::NotFormatted),
        ([none.clone(), foreign.clone()], News::OtherCard, News::OtherCard),
        ([foreign.clone(), raw.clone()], News::Empty, News::NotFormatted),
        ([foreign, new.clone()], News::Saved, News::NoSave),
        ([full.clone(), none.clone()], News::Full, News::NoSave),
        ([full.clone(), raw.clone()], News::Empty, News::NoSave),
        ([full.clone(), new.clone()], News::Saved, News::NoSave),
        ([none.clone(), new.clone()], News::Saved, News::NoSave),
        ([damaged.clone(), none.clone()], News::Saved, News::Damaged),
        ([damaged.clone(), new.clone()], News::Saved, News::Damaged),
        ([damaged, Card::with([good(2), None])], News::Saved, News::Loaded),
        ([dead, none.clone()], News::Saved, News::Damaged),
        ([earlier.clone(), none.clone()], News::Saved, News::OtherVersion),
        ([earlier, Card::with([good(2), None])], News::Saved, News::Loaded),
        ([new, Card::with([good(8), good(7)])], News::Saved, News::Loaded),
        ([Card::with([good(4), good(3)]), Card::with([good(8), good(9)])], News::Saved, News::Loaded),
        ([Card::with([good(14), good(3)]), Card::with([good(8), good(9)])], News::Saved, News::Loaded),
    ] {
        let newest = cards.iter().filter_map(Card::newest).max();
        let mut k = keeper();
        k.load();
        assert_eq!(finish(&mut k, &mut cards.clone()), loading, "{cards:?}");
        assert_eq!(if loading == News::Loaded { serial(k.there(MOST as usize)) } else { None }, newest);
        // The next save is the newest of all, and goes to the card that the game came from.
        let mut after = cards.clone();
        k.save(&save(0, 3300));
        assert_eq!(finish(&mut k, &mut after), saving, "{cards:?}");
        if saving == News::Saved {
            assert_eq!(load(&mut after), Some(newest.unwrap_or(0) + 1));
            let from = cards.iter().position(|c| newest.is_some() && c.newest() == newest);
            assert!(from.is_none_or(|c| after[c].newest() == Some(newest.unwrap() + 1)));
        } else {
            assert_eq!(after.map(|c| c.newest()), cards.map(|c| c.newest()));
        }
    }
}

/// 12.20: only a card on which nothing was found is offered for formatting, and looking changes nothing. What formatting leaves when it is cut off is nothing.
#[test]
fn only_an_empty_card_is_offered() {
    let asks = |card: &Card| {
        let mut cards = [card.clone(), no_card()];
        let mut k = keeper();
        k.show(&save(0, 3300));
        let news = finish(&mut k, &mut cards);
        assert!(cards[0] == *card, "it was changed by looking");
        news
    };
    let clean = formatted();
    for erased in [0xff, 0] {
        for n in 0..=clean.len() {
            assert_eq!(asks(&Card { erased, pages: clean[..n].to_vec(), ..Card::raw() }), News::Empty, "{n} pages were written, erased is {erased:#x}");
            // In whatever order the driver writes them.
            let others = clean.iter().enumerate().filter(|(i, _)| (i * 7 + n) % 3 > 0).map(|(_, p)| p.clone()).collect();
            assert_eq!(asks(&Card { erased, pages: others, ..Card::raw() }), News::Empty);
        }
    }
    // Each of these alone is something: files whose list is lost, a list without the files, a head that nobody knows, and what cannot be read.
    let chain = |page: u16, at: usize| {
        let mut p = clean.iter().find(|p| p.0 == page).unwrap().clone();
        p.1[at..at + 4].copy_from_slice(&0x8000_0007u32.to_le_bytes());
        p
    };
    let data = |page: u16| (page, (0..PAGE).map(|i| (i * 5) as u8).collect::<Vec<_>>());
    let mut one = vec![0xff; PAGE];
    one[511] = 0xfe;
    for something in [chain(18, 4), chain(19, 508), chain(81, 0), (82, entry(".", 3)), (82, entry("A", 2)), (83, entry("A", 0)), data(0), data(16), data(84), data(85), data(91), data(128), data(16240), (84, one), (84, vec![7; PAGE])] {
        let what = something.0;
        for before in [vec![], clean.clone()] {
            let mut pages = before;
            pages.retain(|p| p.0 != what);
            pages.push(something.clone());
            let card = Card { pages, ..Card::raw() };
            assert_eq!(asks(&card), News::NotFormatted, "page {what} has something");
            let mut cards = [card.clone(), no_card()];
            let mut k = keeper();
            k.save(&save(0, 3300));
            finish(&mut k, &mut cards);
            k.format();
            assert!(!k.works() && cards[0] == card, "nobody has offered it");
        }
        assert_eq!(asks(&Card { bad_page: Some(what), ..Card::raw() }), News::NotFormatted, "page {what} cannot be read");
    }
    // Of two, the empty one is offered.
    let mut k = keeper();
    k.show(&save(0, 3300));
    assert_eq!(finish(&mut k, &mut [Card { pages: vec![data(84)], ..Card::raw() }, Card::raw()]), News::Empty);
    assert_eq!(k.sees().card, 1);
}

/// 12.21: after a yes the card is formatted and the save is on it. Cut off at any moment, the card is offered again and serves then; no save is lost.
#[test]
fn a_new_card_is_formatted_and_saved_to() {
    let begins = |cards: &mut [Card; 2]| {
        let mut k = keeper();
        k.show(&save(0, 3300));
        assert_eq!(finish(&mut k, cards), News::Empty);
        k.format();
        k
    };
    let serves = |cards: &mut [Card; 2]| {
        let mut k = begins(cards);
        assert_eq!((finish(&mut k, cards), load(cards)), (News::Saved, Some(1)));
        assert_eq!(cards[0].files[2..], Card::with([None, None]).files[2..], "the icon is whole");
    };
    serves(&mut [Card::raw(), no_card()]);
    serves(&mut [Card::raw(), Card::raw()]);
    let clean = formatted();
    let (mut formats, mut again) = (0, 0);
    for at in 0..60 {
        for written in 0..=clean.len() {
            let mut cards = [Card::raw(), no_card()];
            let mut k = begins(&mut cards);
            let (mut i, mut format) = (0, false);
            while i <= at && k.step(|c, what| {
                i += 1;
                if i <= at {
                    return cards[c].act(what);
                }
                // The power goes here.
                if matches!(what, Do::Format) {
                    format = true;
                    cards[c].pages = clean[..written].to_vec();
                    cards[c].formatted = written == clean.len();
                } else {
                    cards[c].cut(what, 700, Rest::Nothing);
                }
                0
            }) {}
            formats += i32::from(format);
            if cards[0].formatted {
                let mut k = keeper();
                k.save(&save(0, 3300));
                assert_eq!(finish(&mut k, &mut cards), News::Saved);
            } else {
                again += 1;
                serves(&mut cards);
            }
            if !format {
                break;
            }
        }
    }
    println!("cut {formats} times while it was formatted, {again} times offered again");
    assert!(formats > 60 && again > 60);
}

/// 12.20, 12.21: the card for which the player said yes is exchanged before any step: no other one is formatted that has something on it, and "saved" is still true.
#[test]
fn nobody_formats_another_card() {
    let full = Card::with([Some(save(30, 1000)), Some(save(29, 1000))]);
    let strange = Card { pages: vec![(84, vec![7; PAGE])], ..Card::raw() };
    let (mut news, mut kept) = (std::collections::BTreeMap::new(), 0);
    for other in [full, strange, no_card(), Card::raw(), Card { how: How::Foreign, ..Card::new() }] {
        for at in 0..60 {
            let mut cards = [Card::raw(), other.clone()];
            let mut k = keeper();
            k.show(&save(0, 3300));
            assert_eq!(finish(&mut k, &mut [cards[0].clone(), no_card()]), News::Empty);
            k.format();
            let (mut inside, mut looked, mut still, mut i) = (0, 0, false, 0);
            while k.step(|slot, what| {
                // As in cards_come_and_go: not between that look and what follows at once.
                if i >= at && !still {
                    inside = 1;
                }
                i += 1;
                still = false;
                match what {
                    _ if slot == 1 => if matches!(what, Do::Look) { NONE } else { FAILED },
                    Do::Still => {
                        still = looked == inside && cards[inside].there;
                        if still { 0 } else { FAILED }
                    }
                    Do::Raw(..) if cards[inside].formatted => FAILED,
                    _ => {
                        if matches!(what, Do::Look) {
                            looked = inside;
                        }
                        cards[inside].act(what) // which knows what may be formatted
                    }
                }
            }) {}
            assert!(cards[1].newest() >= other.newest(), "{other:?} lost its save, exchanged before step {at}");
            assert!(other.empty() || cards[1] == other, "it had something on it");
            assert_eq!(k.news() == News::Saved, cards[inside].newest().is_some() && cards[inside] != other, "step {at}: {:?}", k.news());
            kept += i32::from(inside == 1 && cards[1] == other);
            *news.entry(k.news()).or_insert(0) += 1;
        }
    }
    println!("{news:?}, {kept} times the other card stayed as it was");
    assert!(news[&News::Saved] > 60 && news[&News::Gone] > 5 && news[&News::Ready] > 5 && news[&News::NotFormatted] > 5 && kept > 60);
}

/// 12.22: what is wrong is said as it is: how much room is missing, that the card was taken out, that it cannot be written or formatted.
#[test]
fn what_is_wrong_with_a_card_is_said() {
    let new = save(0, 3300);
    let need = FOLDER + kib(ICON.len()) + kib(ICON_SYS.len()) + kib(new.len());
    for free in [0, need - 1] {
        let mut k = keeper();
        k.show(&new);
        assert_eq!(finish(&mut k, &mut [Card { free, ..Card::new() }, no_card()]), News::Full);
        assert_eq!(k.sees().need, need, "KiB, with {free} free");
    }
    let mut k = keeper();
    k.show(&new);
    let less = Card { free: 0, ..Card::with([Some(save(3, 2000)), Some(save(4, 2000))]) };
    assert_eq!(finish(&mut k, &mut [Card { free: 0, ..Card::new() }, less]), News::Full);
    assert_eq!(k.sees().need, kib(3300) - kib(2000), "the card that lacks less");
    // Protected, with a save and without one.
    for card in [Card::new(), Card::with([Some(save(3, 2000)), None])] {
        let mut cards = [Card { how: How::Protected, ..card }, no_card()];
        let before = cards.clone();
        let mut k = keeper();
        k.save(&new);
        assert_eq!(finish(&mut k, &mut cards), News::Failed);
        assert!(cards == before);
    }
    for how in [How::Unwilling, How::Lying] {
        let mut cards = [Card { how, ..Card::raw() }, no_card()];
        let mut k = keeper();
        k.save(&new);
        assert_eq!(finish(&mut k, &mut cards), News::Empty);
        k.format();
        assert_eq!(finish(&mut k, &mut cards), News::NoFormat, "{how:?}");
    }
    // Taken out before any step: that is said, or that there is none; never "saved".
    for card in [Card::new(), Card::raw(), Card::with([Some(save(3, 2000)), Some(save(4, 2000))])] {
        let (mut gone, mut all) = (0, vec![]);
        for at in 0..60 {
            let mut cards = [card.clone(), no_card()];
            let mut k = keeper();
            k.save(&new);
            if card == Card::raw() {
                finish(&mut k, &mut cards);
                k.format();
            }
            let mut i = 0;
            while k.step(|c, what| {
                i += 1;
                cards[c].there &= c == 1 || i <= at;
                cards[c].act(what)
            }) {}
            gone += i32::from(k.news() == News::Gone);
            all.push(k.news());
            let there = i <= at;
            assert!(if there { k.news() == News::Saved } else { [News::Gone, News::NoCard, News::NotFormatted].contains(&k.news()) }, "step {at} of {i}: {:?}", k.news());
        }
        assert!(gone > 1, "{gone}: {all:?}");
    }
}

/// A whole save as another version of the engine writes it: its number, the bytes of its state, or both are others.
fn of_another(serial: u32, version_more: i32, state: u32) -> Vec<u8> {
    let mut s = save(serial, 2000);
    s[4..8].copy_from_slice(&version().wrapping_add_signed(version_more).to_le_bytes());
    s[24..28].copy_from_slice(&state.to_le_bytes());
    numbered(&s, serial)
}
/// 12.30: a save of another version is called that, not damaged, and it is the last one but the good ones to be replaced.
#[test]
fn a_save_of_another_version_is_named() {
    for other in [of_another(7, 1, STATE), of_another(7, -1, STATE), of_another(7, 0, STATE + 64), of_another(7, 1, STATE + 64)] {
        assert_eq!(serial(&other), None);
        let mut torn = other.clone();
        torn[1000] ^= 1;
        for (saves, said) in [([Some(other.clone()), None], News::OtherVersion), ([Some(vec![1; 900]), Some(other.clone())], News::OtherVersion), ([Some(torn), None], News::Damaged)] {
            for list in [false, true] {
                let mut cards = [no_card(), Card::with(saves.clone())];
                let before = cards.clone();
                let mut k = keeper();
                if list { k.list() } else { k.load() }
                assert_eq!(finish(&mut k, &mut cards), said);
                assert!(cards == before);
            }
        }
        // A good one beside it is loaded as ever.
        assert_eq!(load(&mut [Card::with([Some(other.clone()), Some(save(3, 2000))]), no_card()]), Some(3));
        // What is replaced, and that the page says what it is.
        for (saves, slot) in [([Some(other.clone()), None], 1), ([Some(other.clone()), Some(vec![1; 900])], 1), ([Some(vec![1; 900]), Some(other.clone())], 0), ([Some(save(3, 2000)), Some(other.clone())], 1)] {
            let mut cards = [Card::with(saves.clone()), no_card()];
            let mut k = keeper();
            k.show(&save(0, 3300));
            assert_eq!(finish(&mut k, &mut cards), News::Ready);
            let sees = k.sees();
            assert_eq!(sees.slot, slot);
            let there = saves.iter().position(|s| s.as_ref() == Some(&other)).unwrap() as i32;
            assert_eq!(sees.all().iter().find(|f| f.slot == there).unwrap().what, 3, "of another version");
        }
    }
}

/// 12.31: of two saves of another version the older one goes first, as the page says.
#[test]
fn of_two_saves_of_another_version_the_older_goes_first() {
    for (serials, older) in [([7, 8], 0), ([8, 7], 1)] {
        let mut cards = [Card::with(serials.map(|n| Some(of_another(n, 1, STATE)))), no_card()];
        let mut k = keeper();
        k.show(&save(0, 3300));
        assert_eq!(finish(&mut k, &mut cards), News::Ready);
        assert_eq!(k.sees().slot, older, "{serials:?}");
        k.agree();
        assert_eq!(finish(&mut k, &mut cards), News::Saved);
        assert_eq!((load(&mut cards), cards[0].files[1 - older as usize].clone()), (Some(1), Some(of_another(8, 1, STATE))), "{serials:?}: the newer one is there");
    }
}

/// `format/save.md` says which release wrote which number: so a later one can say to whom a save belongs.
#[test]
fn the_release_and_its_saves_are_written_down() {
    let words = include_str!("../../../../format/save.md");
    let row = format!("| {} | {} |", version(), env!("CARGO_PKG_VERSION"));
    assert!(words.contains(&row), "no row {row}");
}

/// 12.23: nothing is written before the player has seen what a save replaces, and nothing else is replaced than that.
#[test]
fn only_what_was_shown_is_replaced() {
    for (a, a_bad) in places() {
        for (b, b_bad) in places() {
            let mut card = Card::with([a.clone(), b.clone()]);
            card.unreadable = [a_bad, b_bad, false, false];
            let mut cards = [card.clone(), no_card()];
            let mut k = keeper();
            k.agree();
            assert!(!k.works(), "nothing was shown yet");
            k.show(&save(0, 3300));
            assert_eq!(finish(&mut k, &mut cards), News::Ready);
            assert!(cards[0] == card, "nothing is written yet");
            let sees = k.sees();
            assert_eq!(sees.count as usize, [&a, &b].iter().filter(|f| f.is_some()).count());
            for f in sees.all() {
                let there = card.files[f.slot as usize].as_ref().unwrap();
                assert_eq!(f.what == 4, !card.unreadable[f.slot as usize] && serial(there).is_some());
                if f.what == 4 {
                    assert_eq!((Some(f.serial), f.seconds, f.level), (serial(there), f.serial * 60, f.serial as i32));
                    assert_eq!(&f.name[..10], format!("Somebody {}", f.serial % 10).as_bytes());
                }
            }
            assert!(sees.all().windows(2).all(|w| (w[0].what, w[0].serial) >= (w[1].what, w[1].serial)), "the newest first: {sees:?}");
            k.agree();
            assert_eq!(finish(&mut k, &mut cards), News::Saved);
            for slot in 0..2 {
                assert_eq!(cards[0].files[slot] != card.files[slot], slot as i32 == sees.slot);
            }
            // Another card, or another save, came while the player looked: it is shown first.
            let mut cards = [card.clone(), no_card()];
            let mut k = keeper();
            k.show(&save(0, 3300));
            finish(&mut k, &mut cards);
            let other = Card::with([Some(save(40, 700)), Some(save(41, 700))]);
            cards[0] = other.clone();
            k.agree();
            assert_eq!(finish(&mut k, &mut cards), News::Ready);
            assert!(cards[0] == other && k.sees().slot == 0 && k.sees().all()[0].serial == 41);
            k.agree();
            assert_eq!(finish(&mut k, &mut cards), News::Saved);
            assert_eq!(cards[0].newest(), Some(42));
        }
    }
}

/// 12.24: every good save of both cards is listed, the newest first, and the one that is chosen is loaded: or, when the card is another one by now, none.
#[test]
fn the_save_that_was_chosen_is_loaded() {
    let some = |n: u32| Some(save(n, 1000 + 100 * n as usize));
    for cards in [[Card::with([some(4), some(3)]), Card::with([some(8), some(2)])], [Card::with([Some(vec![1; 90]), some(3)]), no_card()], [Card::raw(), Card::with([some(5), None])]] {
        let mut all: Vec<_> = cards.iter().filter(|c| c.there).flat_map(|c| c.files[..2].iter().flatten().filter_map(|f| serial(f))).collect();
        all.sort_unstable_by(|a, b| b.cmp(a));
        for which in 0..all.len() {
            let mut k = keeper();
            k.pick(which);
            assert!(!k.works(), "nothing was listed yet");
            let mut now = cards.clone();
            k.list();
            assert_eq!(finish(&mut k, &mut now), News::Listed);
            let sees = k.sees();
            assert_eq!(sees.all().iter().map(|f| f.serial).collect::<Vec<_>>(), all);
            k.pick(all.len());
            assert!(!k.works(), "there are not so many");
            let mut exchanged = keeper();
            exchanged.list();
            finish(&mut exchanged, &mut now);
            k.pick(which);
            assert_eq!(finish(&mut k, &mut now), News::Loaded);
            assert_eq!(serial(k.there(MOST as usize)), Some(all[which]));
            assert!(now == cards);
            // The next save goes to the card that it came from, and is the newest there. A save on another card may have a higher number.
            let from = sees.all()[which].card as usize;
            k.save(&save(0, 900));
            assert_eq!(finish(&mut k, &mut now), News::Saved);
            assert!(now[1 - from] == cards[1 - from] && now[from].newest() > cards[from].newest());
            // Another card is in that slot.
            let mut now = cards.clone();
            now[from] = Card::with([some(20), None]);
            exchanged.pick(which);
            let mut first = true;
            while exchanged.step(|c, what| match what {
                Do::Still if std::mem::take(&mut first) => FAILED,
                what => now[c].act(what),
            }) {}
            assert_eq!((exchanged.news(), exchanged.sees().all()[0].serial), (News::Listed, 20));
        }
    }
    let mut k = keeper();
    for (cards, news) in [([Card::new(), Card::raw()], News::NoSave), ([no_card(), Card::raw()], News::NotFormatted), ([Card::with([Some(vec![1; 90]), None]), no_card()], News::Damaged)] {
        k.list();
        assert_eq!(finish(&mut k, &mut cards.clone()), news);
    }
}

/// 51.1 (#180.3, #181.5): Pressing Load, a save inside ASK_LOAD, or Continue during background
/// title listing or while `pic_busy` is set never drops the press and never leaks LISTED.
#[test]
fn title_press_during_listing_never_dropped() {
    const CHOICE_NOTHING: i32 = 0;
    const CHOICE_GO_ON: i32 = 2;
    const CHOICE_LOAD: i32 = 4;
    const CHOICE_SEE_SAVES: i32 = 7;
    const ASK_NOTHING: i32 = 0;
    const ASK_LOAD: i32 = 3;
    const NEWS_LISTED: i32 = News::Listed as i32;

    let t = kilnlight::tale::make();
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    let files = playcheck::playing::Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap();

    let seed_two = || {
        let mut p = playcheck::playing::Playing::new(&files, &[], None);
        for _ in 0..90 {
            p.step(Some(&playcheck::playing::Input::default()), 1.0 / 30.0).unwrap();
        }
        p.title_saves_step(6, 0, 0, false); // SEE_CARD
        while p.keeper_works() {
            p.title_saves_step(CHOICE_NOTHING, 0, 0, false);
        }
        p.title_saves_step(CHOICE_NOTHING, 0, 0, false);
        assert_eq!(p.menu_card(), News::Ready as i32);
        p.title_saves_step(3, 0, 0, false); // SAVE
        while p.keeper_works() {
            p.title_saves_step(CHOICE_NOTHING, 0, 0, false);
        }
        p.title_saves_step(CHOICE_NOTHING, 0, 0, false);
        assert_eq!(p.title_last_serial(), 1);
        p.step(Some(&playcheck::playing::Input::default()), 1.0 / 30.0).unwrap();
        p.title_saves_step(6, 0, 0, false); // SEE_CARD
        while p.keeper_works() {
            p.title_saves_step(CHOICE_NOTHING, 0, 0, false);
        }
        p.title_saves_step(CHOICE_NOTHING, 0, 0, false);
        p.title_saves_step(3, 0, 0, false); // SAVE
        while p.keeper_works() {
            p.title_saves_step(CHOICE_NOTHING, 0, 0, false);
        }
        p.title_saves_step(CHOICE_NOTHING, 0, 0, false);
        assert_eq!(p.title_last_serial(), 2);
        p.title();
        p.set_menu_card(0);
        p
    };

    // (i) Background listing: press Load (SEE_SAVES) at EVERY single step.
    let mut probe_steps = 0;
    {
        let mut p = seed_two();
        p.title_list_start();
        while p.keeper_works() {
            p.title_saves_step(CHOICE_NOTHING, 0, ASK_NOTHING, true);
            probe_steps += 1;
        }
    }
    assert!(probe_steps >= 2);
    for at in 0..probe_steps {
        let mut p = seed_two();
        p.title_list_start();
        let mut i = 0;
        let mut pressed = false;
        while p.keeper_works() {
            let (ch, ask) = if i == at {
                pressed = true;
                (CHOICE_SEE_SAVES, ASK_LOAD)
            } else {
                (CHOICE_NOTHING, if pressed { ASK_LOAD } else { ASK_NOTHING })
            };
            p.title_saves_step(ch, 0, ask, true);
            i += 1;
        }
        assert!(pressed);
        for _ in 0..32 {
            p.title_saves_step(CHOICE_NOTHING, 0, ASK_LOAD, false);
            if p.menu_card() == NEWS_LISTED {
                break;
            }
        }
        assert_eq!(p.menu_card(), NEWS_LISTED, "press Load at listing step {at} must reach LISTED");
        assert_eq!(p.menu_listed(), 2);
    }

    // (ii) pic_busy=true with keeper idle: press Load (SEE_SAVES) is retained and reaches LISTED.
    {
        let mut p = seed_two();
        p.title_saves_step(CHOICE_SEE_SAVES, 0, ASK_LOAD, true);
        p.title_saves_step(CHOICE_NOTHING, 0, ASK_LOAD, true);
        for _ in 0..32 {
            p.title_saves_step(CHOICE_NOTHING, 0, ASK_LOAD, false);
            if p.menu_card() == NEWS_LISTED {
                break;
            }
        }
        assert_eq!(p.menu_card(), NEWS_LISTED, "press Load while pic_busy must reach LISTED");
        assert_eq!(p.menu_listed(), 2);
    }

    // (iii) pic_busy=true inside ASK_LOAD: press CROSS on save 0 AND save 1 (LOAD) loads the save.
    for pick in [0, 1] {
        let mut p = seed_two();
        p.title_saves_step(CHOICE_SEE_SAVES, 0, ASK_LOAD, false);
        for _ in 0..32 {
            p.title_saves_step(CHOICE_NOTHING, 0, ASK_LOAD, false);
            if p.menu_card() == NEWS_LISTED {
                break;
            }
        }
        assert_eq!(p.menu_card(), NEWS_LISTED);
        let mut loaded = p.title_saves_step(CHOICE_LOAD, pick, ASK_LOAD, true);
        for _ in 0..32 {
            loaded |= p.title_saves_step(CHOICE_NOTHING, pick, ASK_LOAD, false);
            if loaded {
                break;
            }
        }
        assert!(loaded, "LOAD pick={pick} pressed while pic_busy must load the save");
    }

    // (iv) Continue (GO_ON) during background listing leaves cleanly without leaking LISTED.
    let mut p = seed_two();
    p.title_list_start();
    p.title_saves_step(CHOICE_GO_ON, 0, ASK_NOTHING, true);
    while p.keeper_works() {
        p.title_saves_step(CHOICE_NOTHING, 0, ASK_NOTHING, true);
    }
    p.title_prefetch_finish(true);
    p.title_saves_step(CHOICE_NOTHING, 0, ASK_NOTHING, false);
    assert_ne!(p.menu_card(), NEWS_LISTED, "aborted hover prefetch must not leak LISTED");
}

/// Laws 52.2 and 52.3 (`#184.2`): pressing Continue while background listing is in flight
/// loads the newest good save (even if slot 0 is damaged or of another version), and forwards
/// exact Load errors for no card, unformatted card, empty card, damaged save, and other version.
#[test]
fn title_continue_loads_newest_good_and_queues_during_listing() {
    const CHOICE_NOTHING: i32 = 0;
    const CHOICE_GO_ON: i32 = 2;
    const ASK_LOAD: i32 = 3;

    let t = kilnlight::tale::make();
    let story_bytes = t.story.bytes();
    let crc32_of = |data: &[u8]| -> u32 {
        let mut crc = !0u32;
        for &b in data {
            crc ^= u32::from(b);
            for _ in 0..8 {
                crc = (crc >> 1) ^ (0xedb8_8320 & (0u32.wrapping_sub(crc & 1)));
            }
        }
        !crc
    };
    let story_crc = crc32_of(&story_bytes);
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    let files = playcheck::playing::Files::new(&story_bytes, &rooms, &casts, &t.looks).unwrap();

    let run_save = |p: &mut playcheck::playing::Playing| {
        p.title_saves_step(6, 0, 0, false); // SEE_CARD
        while p.keeper_works() {
            p.title_saves_step(CHOICE_NOTHING, 0, 0, false);
        }
        p.title_saves_step(CHOICE_NOTHING, 0, 0, false);
        assert_eq!(p.menu_card(), News::Ready as i32);
        p.title_saves_step(3, 0, 0, false); // SAVE
        while p.keeper_works() {
            p.title_saves_step(CHOICE_NOTHING, 0, 0, false);
        }
        p.title_saves_step(CHOICE_NOTHING, 0, 0, false);
    };

    let make_good_save = |serial: u32, steps: usize| -> Vec<u8> {
        let mut p = playcheck::playing::Playing::new(&files, &[], None);
        for _ in 0..steps {
            p.step(Some(&playcheck::playing::Input::default()), 1.0 / 30.0).unwrap();
        }
        let s = p.save(story_crc).expect("save made");
        playcheck::playing::numbered(&s, serial)
    };
    let good_old = make_good_save(1, 90);
    let good_new = make_good_save(2, 120);
    let mut damaged = good_new.clone();
    let dlen = damaged.len();
    damaged[dlen - 1] ^= 0xff;
    let mut other_ver = good_new.clone();
    let bad_ver = 999u32.to_le_bytes();
    other_ver[4..8].copy_from_slice(&bad_ver);
    let sum = crc32_of(&other_ver[12..]).to_le_bytes();
    other_ver[8..12].copy_from_slice(&sum);

    // (a) Good card (slot 0 damaged, slot 1 good): queued Continue pressed at EVERY listing step loads slot 1!
    let seed_mixed = |slot0: Option<Vec<u8>>, slot1: Option<Vec<u8>>| {
        let mut p = playcheck::playing::Playing::new(&files, &[], None);
        for _ in 0..30 {
            p.step(Some(&playcheck::playing::Input::default()), 1.0 / 30.0).unwrap();
        }
        let card: [Option<Vec<u8>>; 4] = [slot0, slot1, None, None];
        p.insert(&card);
        p.title();
        p.set_menu_card(0);
        p
    };

    for mixed_bad in [damaged.clone(), other_ver.clone()] {
        let mut probe_steps = 0;
        {
            let mut p = seed_mixed(Some(mixed_bad.clone()), Some(good_old.clone()));
            p.title_list_start();
            while p.keeper_works() {
                p.title_saves_step(CHOICE_NOTHING, 0, 0, false);
                probe_steps += 1;
            }
        }
        assert!(probe_steps >= 2);
        for at in 0..probe_steps {
            let mut p = seed_mixed(Some(mixed_bad.clone()), Some(good_old.clone()));
            p.title_list_start();
            let mut loaded = false;
            for i in 0..probe_steps {
                let ch = if i == at { CHOICE_GO_ON } else { CHOICE_NOTHING };
                loaded |= p.title_saves_step(ch, 0, ASK_LOAD, false);
                if loaded {
                    break;
                }
            }
            for _ in 0..32 {
                if loaded {
                    break;
                }
                loaded |= p.title_saves_step(CHOICE_NOTHING, 0, ASK_LOAD, false);
            }
            assert!(loaded, "queued Continue at listing step {at} must load good save beside damaged/other-version slot");
            assert_eq!(p.title_last_serial(), 1);
        }
    }

    // (b) Error cards: queued Continue shows the exact Load error news.
    let error_cases: [(&str, Option<[Option<Vec<u8>>; 4]>, bool, News); 5] = [
        ("no_card", None, false, News::NoCard),
        ("unformatted", None, true, News::NotFormatted),
        ("no_save", Some([None, None, Some(vec![0u8; 4]), None]), false, News::NoSave),
        ("damaged", Some([Some(damaged.clone()), None, None, None]), false, News::Damaged),
        ("other_version", Some([Some(other_ver.clone()), None, None, None]), false, News::OtherVersion),
    ];
    for (label, card, raw, want) in error_cases {
        let mut p = playcheck::playing::Playing::new(&files, &[], None);
        for _ in 0..30 {
            p.step(Some(&playcheck::playing::Input::default()), 1.0 / 30.0).unwrap();
        }
        if raw {
            p.new_card();
        } else if let Some(c) = card {
            p.insert(&c);
        } else {
            p.clear_card(0);
            p.clear_card(1);
        }
        p.title();
        p.set_menu_card(0);
        p.title_list_start();
        let mut loaded = p.title_saves_step(CHOICE_GO_ON, 0, ASK_LOAD, false);
        for _ in 0..32 {
            loaded |= p.title_saves_step(CHOICE_NOTHING, 0, ASK_LOAD, false);
            if p.menu_card() == want as i32 {
                break;
            }
        }
        assert!(!loaded, "{label}: must not load");
        assert_eq!(p.menu_card(), want as i32, "{label}: expected {want:?}");
    }

    // (c) Direct seed check: real save_make + keeper_save produces a card Continue loads cleanly.
    let mut p = playcheck::playing::Playing::new(&files, &[], None);
    for _ in 0..90 {
        p.step(Some(&playcheck::playing::Input::default()), 1.0 / 30.0).unwrap();
    }
    run_save(&mut p);
    p.title();
    p.set_menu_card(0);
    p.title_list_start();
    let mut loaded = p.title_saves_step(CHOICE_GO_ON, 0, ASK_LOAD, false);
    for _ in 0..32 {
        if loaded {
            break;
        }
        loaded |= p.title_saves_step(CHOICE_NOTHING, 0, ASK_LOAD, false);
    }
    assert!(loaded, "queued Continue loads a saved game made by keeper_save");
}
