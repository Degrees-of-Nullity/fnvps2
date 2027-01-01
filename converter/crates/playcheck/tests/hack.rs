//! Terminal hacking minigame tests (laws 20.7, 20.8, 20.9).

use kilnlight::tale;
use playcheck::menus::button::{CIRCLE, CROSS, DOWN, LEFT, RIGHT};
use playcheck::menus::{Game, Hud, Of, Page, MOST_QUADS, PLAIN};
use playcheck::playing::{Files, Input, Playing};
use playcheck::Aligned;
use std::collections::BTreeSet;
use std::path::PathBuf;
use story::small::{id, small};
use story::{Kind, Placed};

const SCIENCE: i32 = 40;
const FLAG_OPEN: u16 = 16;
const FLAG_HACK_LOCKED: u16 = 32768;
const NOTE_LOCKED: i32 = 11;
const NOTE_TOLD: i32 = 14;
const TOLD_LOCKED_OUT: i32 = 24;
const PICTURE: f32 = 1.0 / 30.0;

fn style_aligned() -> (Aligned, Vec<u8>) {
    let t = tale::make();
    let things: Vec<(u32, u8)> = t.story.items.iter().map(|i| (t.story.forms[usize::from(i.form)].id, i.kind)).collect();
    let bytes = roomtool::style::ours_with(&things).write().unwrap();
    (Aligned::new(&bytes), bytes)
}

fn find_form_by_id(story_bytes: &[u8], target: u32) -> Option<u16> {
    let fo = u32::from_le_bytes(story_bytes[16 + 8 * 4..16 + 8 * 4 + 4].try_into().unwrap()) as usize;
    let fc = u32::from_le_bytes(story_bytes[16 + 8 * 4 + 4..16 + 8 * 4 + 8].try_into().unwrap()) as usize;
    for i in 1..fc {
        let fid = u32::from_le_bytes(story_bytes[fo + 8 * i..fo + 8 * i + 4].try_into().unwrap());
        if fid == target {
            return Some(i as u16);
        }
    }
    None
}

fn opening_or_synthetic_terminals() -> (Vec<u8>, Option<u16>) {
    if let Ok(dir) = std::env::var("FNVPS2_FILES") {
        let path = PathBuf::from(dir).join("STORY.DAT");
        if path.is_file() {
            let mut bytes = std::fs::read(path).unwrap();
            let story_len = u32::from_le_bytes(bytes[8..12].try_into().unwrap()) as usize;
            bytes.truncate(story_len);
            return (bytes, None);
        }
    }
    let mut g = small();
    let [ledger, hall] = [id::LEDGER, id::HALL].map(|i| g.f(i));
    let base = g.s.placed[g.s.forms[ledger as usize].index as usize];
    for (fid, lock) in [(0x0010_872F, 25u8), (0x0011_A30A, 25), (0x0016_AC92, 0)] {
        let f = g.s.define(fid, Kind::Placed, g.s.placed.len());
        let mut p = base;
        p.form = f;
        p.place = hall;
        p.lock = lock;
        p.key = 0;
        g.s.placed.push(p);
    }
    (g.s.bytes(), Some(hall))
}

fn synthetic_story(lock_a: u8, lock_b: u8, key_a: bool) -> (Vec<u8>, u16, u16, u16, u16, u16, u16) {
    let mut g = small();
    let [me, ledger, page, pin, hall] = [id::ME, id::LEDGER, id::PAGE, id::PIN, id::HALL].map(|i| g.f(i));
    let idx = g.s.forms[ledger as usize].index as usize;
    g.s.placed[idx].lock = lock_a;
    if key_a {
        g.s.placed[idx].key = pin;
    }
    let term_b = g.s.define(0x0011_A30A, Kind::Placed, g.s.placed.len());
    let mut b = g.s.placed[idx];
    b.form = term_b;
    b.lock = lock_b;
    b.key = 0;
    g.s.placed.push(b);
    let _ = Placed::default();
    (g.s.bytes(), me, ledger, term_b, page, pin, hall)
}

fn move_to(g: &mut Game, target: i32) {
    for _ in 0..30 {
        if g.get(Of::At) == target {
            return;
        }
        g.press(DOWN);
    }
    assert_eq!(g.get(Of::At), target, "could not reach cursor index {target}");
}

fn positional_likeness(a: &str, b: &str) -> i32 {
    a.chars().zip(b.chars()).filter(|(x, y)| x == y).count() as i32
}

/// 20.7: locked hackable terminals require Science >= lock_needs(lock) before opening Page::Hack;
/// unlocked and key-owned terminals bypass Page::Hack; Shut::KEY refuses; Story::activate (20.6) stays unchanged.
#[test]
fn locked_terminals_require_science_and_bypass_rules() {
    // 1. Opening terminals (from FNVPS2_FILES when set, else synthetic): 0010872F (lock 25), 0011A30A (lock 25), 0016AC92 (lock 0).
    let (bytes, hall) = opening_or_synthetic_terminals();
    let t1 = find_form_by_id(&bytes, 0x0010_872F).expect("0010872F missing");
    let t2 = find_form_by_id(&bytes, 0x0011_A30A).expect("0011A30A missing");
    let t3 = find_form_by_id(&bytes, 0x0016_AC92).expect("0016AC92 missing");
    let aligned = Aligned::new(&bytes);
    let mut g = Game::new(&aligned).unwrap();
    if let Some(h) = hall {
        g.enter(h);
    }
    let me = g.known(0);

    for term in [t1, t2] {
        let mut gt = Game::new(&aligned).unwrap();
        if let Some(h) = hall {
            gt.enter(h);
        }
        gt.set_value(SCIENCE, 24.0);
        assert!(!gt.activate_play(term, me), "Science 24 must not open Page::Hack");
        gt.frame(0, 0, [0.0; 2], PICTURE);
        assert_eq!(gt.page(), Page::None);
        assert_eq!(gt.get(Of::NoteKind), NOTE_LOCKED);
        assert_eq!(gt.get(Of::NoteWhat), i32::from(term));

        gt.set_value(SCIENCE, 25.0);
        assert!(gt.activate_play(term, me), "Science 25 must intercept into Page::Hack");
        gt.frame(0, 0, [0.0; 2], PICTURE);
        assert_eq!(gt.page(), Page::Hack);
        assert_eq!(gt.get(Of::HackAttempts), 4);
        assert_eq!(gt.get(Of::HackCount), 20, "Easy + Science 25 -> 20 words (NVForever)");
        gt.press(CIRCLE);
        assert_eq!(gt.page(), Page::None);
    }

    // Distinct FormIDs yield distinct deterministic puzzles.
    g.set_value(SCIENCE, 100.0);
    assert!(g.activate_play(t1, me));
    g.frame(0, 0, [0.0; 2], PICTURE);
    assert_eq!(g.get(Of::HackCount), 5, "Easy + Science 100 -> 5 words (NVForever)");
    let words_t1: Vec<String> = (0..5).map(|i| g.hack_word(i)).collect();
    g.press(CIRCLE);
    assert!(g.activate_play(t2, me));
    g.frame(0, 0, [0.0; 2], PICTURE);
    let words_t2: Vec<String> = (0..5).map(|i| g.hack_word(i)).collect();
    g.press(CIRCLE);
    assert_ne!(words_t1, words_t2, "different terminal FormIDs should seed different pools");

    // Unlocked terminal 0016AC92 (lock = 0) bypasses Page::Hack.
    g.set_value(SCIENCE, 0.0);
    assert!(!g.activate_play(t3, me), "unlocked terminal bypasses Page::Hack");
    g.frame(0, 0, [0.0; 2], PICTURE);
    assert_ne!(g.page(), Page::Hack);

    // 2. Key-owned terminal bypasses Page::Hack; lock 255 (Shut::KEY) refuses without opening Page::Hack.
    let (sb, me, term_key, term_255, page, pin, hall) = synthetic_story(25, 255, true);
    let sa = Aligned::new(&sb);
    let mut gs = Game::new(&sa).unwrap();
    gs.enter(hall);
    gs.set_value(SCIENCE, 100.0);
    let had_pins = gs.count(me, pin);
    if had_pins > 0 {
        gs.give(me, pin, -had_pins);
    }
    assert!(gs.activate_play(term_key, me), "without key it opens Page::Hack");
    gs.frame(0, 0, [0.0; 2], PICTURE);
    assert_eq!(gs.page(), Page::Hack);
    gs.press(CIRCLE);

    // With password key owned, even Science = 0 bypasses Page::Hack and opens lock = 25.
    gs.set_value(SCIENCE, 0.0);
    gs.give(me, pin, 1);
    assert!(!gs.activate_play(term_key, me), "with key and low Science it bypasses Page::Hack");
    gs.frame(0, 0, [0.0; 2], PICTURE);
    assert_eq!(gs.page(), Page::Box);
    assert_eq!(gs.get(Of::Boxes), 1);
    let _ = page;
    gs.press(DOWN);
    gs.press(CROSS);
    gs.frame(0, 0, [0.0; 2], PICTURE);
    if gs.page() == Page::Box {
        gs.press(CROSS);
        gs.frame(0, 0, [0.0; 2], PICTURE);
    }
    assert_eq!(gs.page(), Page::None);
    gs.set_value(SCIENCE, 100.0);

    // lock = 255 without key refuses with Shut::KEY; with key owned it opens even at Science = 0.
    assert!(!gs.activate_play(term_255, me), "lock 255 refuses with Shut::KEY");
    gs.frame(0, 0, [0.0; 2], PICTURE);
    assert_eq!(gs.page(), Page::None);
    assert_eq!(gs.get(Of::NoteKind), NOTE_LOCKED);
    assert_eq!(gs.get(Of::NoteWhat), i32::from(term_255));

    let (sb_k, me_k, term_255_key, _, _, pin_k, hall_k) = synthetic_story(255, 0, true);
    let sa_k = Aligned::new(&sb_k);
    let mut gk = Game::new(&sa_k).unwrap();
    gk.enter(hall_k);
    gk.set_value(SCIENCE, 0.0);
    gk.give(me_k, pin_k, 1);
    assert!(!gk.activate_play(term_255_key, me_k), "lock 255 with key and Science = 0 opens directly");
    gk.frame(0, 0, [0.0; 2], PICTURE);
    assert_eq!(gk.page(), Page::Box);
    gk.press(DOWN);
    gk.press(CROSS);
    gk.frame(0, 0, [0.0; 2], PICTURE);
    if gk.page() == Page::Box {
        gk.press(CROSS);
        gk.frame(0, 0, [0.0; 2], PICTURE);
    }
    assert_eq!(gk.page(), Page::None);
}

/// 20.8: 4 attempts, exact positional likeness, bracket dud/allowance pairs cost 0 attempts,
/// CIRCLE exits cleanly and resets attempts without lockout, and all 5 pools have unique fixed-length words.
#[test]
fn hack_likeness_brackets_and_circle_reset() {
    // Verify all 4 reachable locked difficulty word pools (lock_class 1..=4 -> lengths 6, 9, 11, 13; all unique ASCII uppercase).
    for (lock, expected_len, expected_cnt) in [(25u8, 6usize, 20i32), (50, 9, 20), (75, 11, 20), (100, 13, 12)] {
        let (sb, me, term, _, _, _, hall) = synthetic_story(lock, 0, false);
        let sa = Aligned::new(&sb);
        let mut g = Game::new(&sa).unwrap();
        g.enter(hall);
        g.set_value(SCIENCE, f32::from(lock));
        assert!(g.activate_play(term, me));
        g.frame(0, 0, [0.0; 2], PICTURE);
        let cnt = g.get(Of::HackCount);
        assert_eq!(cnt, expected_cnt, "lock {lock} word count");
        let mut seen = BTreeSet::new();
        for i in 0..cnt {
            let w = g.hack_word(i);
            assert_eq!(w.len(), expected_len, "lock {lock} word {i}: {w}");
            assert!(w.bytes().all(|b| b.is_ascii_uppercase()), "non-uppercase word: {w}");
            assert!(seen.insert(w), "duplicate word in lock {lock}");
        }
        g.press(CIRCLE);
    }

    // Wrong guesses check positional likeness; bracket pairs remove dud or restore tries without spending an attempt.
    let (sb, me, term, _, _, _, hall) = synthetic_story(25, 0, false);
    let sa = Aligned::new(&sb);
    let mut g = Game::new(&sa).unwrap();
    g.enter(hall);
    g.set_value(SCIENCE, 25.0);
    assert!(g.activate_play(term, me));
    g.frame(0, 0, [0.0; 2], PICTURE);
    let cnt = g.get(Of::HackCount);
    let secret = g.get(Of::HackSecret);
    let secret_word = g.hack_word(secret);
    let brackets = g.get(Of::HackBrackets);
    assert!((2..=3).contains(&brackets));

    // Spend 3 wrong guesses, verifying likeness each time.
    let wrongs: Vec<i32> = (0..cnt).filter(|&i| i != secret).collect();
    for (step, &w) in wrongs[..3].iter().enumerate() {
        move_to(&mut g, w);
        g.press(CROSS);
        assert_eq!(g.get(Of::HackPhase), 0, "still guessing after {} misses", step + 1);
        assert_eq!(g.get(Of::HackAttempts), 4 - (step as i32 + 1));
        assert_eq!(g.get(Of::HackHistCount), step as i32 + 1);
        assert_eq!(g.get(Of::HackLastLike), positional_likeness(&g.hack_word(w), &secret_word));
    }

    // Test column navigation (LEFT/RIGHT) on 20-word Easy layout.
    move_to(&mut g, 2);
    g.press(RIGHT);
    assert_eq!(g.get(Of::At), 12);
    g.press(LEFT);
    assert_eq!(g.get(Of::At), 2);

    // Activate each bracket helper pair and confirm 0 attempt cost and valid effect (dud removed or restored).
    let mut saw_dud = false;
    for b in 0..brackets {
        let before_attempts = g.get(Of::HackAttempts);
        let before_removed = g.get(Of::HackRemoved) as u32;
        move_to(&mut g, cnt + b);
        g.press(CROSS);
        assert_ne!(g.get(Of::HackUsed) & (1 << b), 0);
        let status = g.get(Of::HackStatus);
        if status == 2 {
            let after_removed = g.get(Of::HackRemoved) as u32;
            assert_eq!((after_removed & !before_removed).count_ones(), 1, "one dud removed");
            assert_eq!(after_removed & (1u32 << secret), 0, "secret must never be removed");
            assert_eq!(g.get(Of::HackAttempts), before_attempts, "dud removal costs 0 attempts");
            saw_dud = true;
        } else if status == 3 {
            assert_eq!(g.get(Of::HackAttempts), 4, "tries restored to 4");
        } else {
            panic!("unexpected bracket status {status}");
        }
        // Pressing a used bracket again changes nothing.
        let (a_now, r_now) = (g.get(Of::HackAttempts), g.get(Of::HackRemoved));
        g.press(CROSS);
        assert_eq!((g.get(Of::HackAttempts), g.get(Of::HackRemoved)), (a_now, r_now));
    }
    if saw_dud {
        let removed = g.get(Of::HackRemoved) as u32;
        let idx = (0..cnt).find(|&i| (removed & (1u32 << i)) != 0).unwrap();
        let before_attempts = g.get(Of::HackAttempts);
        move_to(&mut g, idx);
        g.press(CROSS);
        assert_eq!(g.get(Of::HackAttempts), before_attempts, "removed dud must cost 0 attempts");
    }

    // CIRCLE exits cleanly without lockout and resets attempts on re-entry.
    g.press(CIRCLE);
    assert_eq!(g.page(), Page::None);
    assert_eq!(g.flags(term) & (FLAG_OPEN | FLAG_HACK_LOCKED), 0);
    assert!(g.activate_play(term, me));
    g.frame(0, 0, [0.0; 2], PICTURE);
    assert_eq!(g.get(Of::HackAttempts), 4);
    assert_eq!(g.get(Of::HackRemoved), 0);
    assert_eq!(g.get(Of::HackUsed), 0);
    assert_eq!(g.get(Of::HackHistCount), 0);
    assert!(g.intact());
}

/// 20.9: 4 wrong guesses permanently set HACK_LOCKED (0x8000) and refuse re-entry;
/// password sets OPEN (16), awards PICKED XP, opens terminal Message immediately;
/// both states persist across save/load, and save_can is false mid-hack.
#[test]
fn hack_lockout_and_save_persistence() {
    // 1. Lockout & success on opening terminals (FNVPS2_FILES when set, else synthetic).
    let (bytes, hall) = opening_or_synthetic_terminals();
    let t1 = find_form_by_id(&bytes, 0x0010_872F).unwrap();
    let t2 = find_form_by_id(&bytes, 0x0011_A30A).unwrap();
    let aligned = Aligned::new(&bytes);
    let mut g = Game::new(&aligned).unwrap();
    if let Some(h) = hall {
        g.enter(h);
    }
    let me = g.known(0);
    g.set_value(SCIENCE, 25.0);

    // 4 wrong guesses lock out 0010872F permanently.
    assert!(g.activate_play(t1, me));
    g.frame(0, 0, [0.0; 2], PICTURE);
    let secret = g.get(Of::HackSecret);
    let wrongs: Vec<i32> = (0..g.get(Of::HackCount)).filter(|&i| i != secret).take(4).collect();
    for &w in &wrongs {
        move_to(&mut g, w);
        g.press(CROSS);
    }
    assert_eq!(g.get(Of::HackPhase), 2, "LOCKED_OUT");
    assert_eq!(g.get(Of::HackAttempts), 0);
    assert_ne!(g.flags(t1) & FLAG_HACK_LOCKED, 0);
    g.wait(1.3);
    assert_eq!(g.page(), Page::None);
    assert_eq!(g.get(Of::Boxes), 0, "lockout must not open terminal message");

    // Re-activating refuses with TOLD_LOCKED_OUT.
    assert!(g.activate_play(t1, me));
    g.frame(0, 0, [0.0; 2], PICTURE);
    assert_eq!(g.page(), Page::None);
    assert_eq!(g.get(Of::NoteKind), NOTE_TOLD);
    assert_eq!(g.get(Of::NoteNumber), TOLD_LOCKED_OUT);

    // Correct password on 0011A30A sets OPEN, awards 30 XP (Easy = PICKED[1]), opens Message immediately.
    let exp_before = g.experience();
    assert!(g.activate_play(t2, me));
    g.frame(0, 0, [0.0; 2], PICTURE);
    let s2 = g.get(Of::HackSecret);
    move_to(&mut g, s2);
    g.press(CROSS);
    assert_eq!(g.get(Of::HackPhase), 1, "OPENED");
    assert_ne!(g.flags(t2) & FLAG_OPEN, 0);
    assert_eq!(g.experience(), exp_before + 30.0, "Easy terminal grants 30 XP");
    g.wait(1.3);
    assert_eq!(g.page(), Page::Box, "terminal Message opens immediately after hack");
    g.press(CROSS);
    g.frame(0, 0, [0.0; 2], PICTURE);

    // Subsequent activation bypasses Page::Hack completely, even after Science drops below lock_needs.
    g.set_value(SCIENCE, 0.0);
    assert!(!g.activate_play(t2, me));
    g.frame(0, 0, [0.0; 2], PICTURE);
    assert_eq!(g.page(), Page::Box);
    assert_eq!(g.experience(), exp_before + 30.0, "XP is awarded once");
    g.press(CROSS);
    g.frame(0, 0, [0.0; 2], PICTURE);
    g.set_value(SCIENCE, 100.0);

    // 2. Playing save/load persistence + look.cpp verb/useless + save_can blocked mid-hack.
    let mut t = tale::make();
    let sci_text = t.story.text("Science");
    t.story.values.push(story::ValueEntry { value: SCIENCE as u16, name: sci_text, short_name: sci_text, text: sci_text });
    let msg_form = t.story.define(0x001F_0001, Kind::Message, t.story.messages.len());
    t.story.messages.push(story::Message { form: msg_form, ..Default::default() });
    let hall = t.story.places[0].form;
    let ta = t.story.define(0x0010_872F, Kind::Placed, t.story.placed.len());
    t.story.placed.push(Placed { form: ta, place: hall, kind: 7, other: msg_form, lock: 25, model: story::NO_BODY, ..Default::default() });
    let tb = t.story.define(0x0011_A30A, Kind::Placed, t.story.placed.len());
    t.story.placed.push(Placed { form: tb, place: hall, kind: 7, other: msg_form, lock: 25, model: story::NO_BODY, ..Default::default() });
    let sb = t.story.bytes();
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    let files = Files::new(&sb, &rooms, &casts, &t.looks).unwrap();
    let mut p = Playing::new(&files, &[], None);
    for _ in 0..30 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    p.set_value(SCIENCE, 24.0);
    let (_, v_low, u_low) = p.term_probe(ta);
    assert_eq!(v_low, "Locked: easy, needs 25 Science");
    assert!(!u_low);

    p.set_value(SCIENCE, 25.0);
    let (_, v_hack, u_hack) = p.term_probe(ta);
    assert_eq!(v_hack, "Hack: easy");
    assert!(!u_hack);

    // Mid-hack blocks saving (law 12.11 / 20.9); first confirm saving IS allowed outside Page::Hack.
    let mut calmed = false;
    for _ in 0..300 {
        if p.save_can() {
            calmed = true;
            break;
        }
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    if !calmed {
        // Dismiss any opening message box in kilnlight.
        for _ in 0..4 {
            p.step(Some(&Input { held: CROSS, pressed: CROSS, ..Default::default() }), PICTURE).unwrap();
            p.step(Some(&Input::default()), PICTURE).unwrap();
            for _ in 0..20 {
                p.step(Some(&Input::default()), PICTURE).unwrap();
            }
            if p.save_can() {
                calmed = true;
                break;
            }
        }
    }
    assert!(calmed, "test room should reach a saveable state outside Page::Hack");
    p.open_page(Page::Hack, ta);
    p.step(Some(&Input::default()), PICTURE).unwrap();
    assert!(!p.save_can(), "saving must be blocked while Page::Hack is open");
    p.step(Some(&Input { held: CIRCLE, pressed: CIRCLE, ..Default::default() }), PICTURE).unwrap();
    p.step(Some(&Input::default()), PICTURE).unwrap();
    assert!(p.save_can(), "saving must resume after leaving Page::Hack");

    // Persist ta=HACK_LOCKED, tb=OPEN across save/take.
    p.set_flags(ta, FLAG_HACK_LOCKED);
    p.set_flags(tb, FLAG_OPEN);
    let (_, v_out, u_out) = p.term_probe(ta);
    assert_eq!(v_out, "Locked out");
    assert!(u_out, "locked-out terminal must not show CROSS icon");
    let (_, v_open, u_open) = p.term_probe(tb);
    assert_eq!(v_open, "Use");
    assert!(!u_open);

    let crc = 0x1234_5678u32;
    let saved = p.save(crc).expect("save should succeed outside Page::Hack");
    let mut p2 = Playing::new(&files, &[], None);
    for _ in 0..10 {
        p2.step(Some(&Input::default()), PICTURE).unwrap();
    }
    p2.take(&saved, crc);
    let (fa, v_out2, u_out2) = p2.term_probe(ta);
    let (fb, v_open2, u_open2) = p2.term_probe(tb);
    assert_ne!(fa & FLAG_HACK_LOCKED, 0);
    assert_eq!((v_out2.as_str(), u_out2), ("Locked out", true));
    assert_ne!(fb & FLAG_OPEN, 0);
    assert_eq!((v_open2.as_str(), u_open2), ("Use", false));
    assert!(p2.activate_term(ta), "locked-out terminal still refuses after reload");
    assert!(!p2.activate_term(tb), "hacked terminal still bypasses Page::Hack after reload");
}

/// Visual/layout bounds check (laws 9.16, 9.19) across Easy (6-letter), Hard (11-letter), and Very Hard (13-letter).
#[test]
fn hack_page_stays_within_layout_bounds() {
    let (style, style_bytes) = style_aligned();
    let u = |at: usize| u32::from_le_bytes(style_bytes[at..at + 4].try_into().unwrap()) as usize;
    let pieces: Vec<[u16; 4]> = (u(24)..u(44))
        .step_by(8)
        .map(|p| std::array::from_fn(|k| u16::from_le_bytes([style_bytes[p + 2 * k], style_bytes[p + 2 * k + 1]])))
        .collect();
    for lock in [25u8, 50, 75, 100] {
        let (sb, me, term, _, _, _, hall) = synthetic_story(lock, 0, false);
        let sa = Aligned::new(&sb);
        let mut g = Game::new(&sa).unwrap();
        g.enter(hall);
        g.set_value(SCIENCE, f32::from(lock));
        assert!(g.activate_play(term, me));
        g.frame(0, 0, [0.0; 2], PICTURE);
        // Guess 1 wrong word so History panel also renders.
        let wrong = (0..g.get(Of::HackCount)).find(|&i| i != g.get(Of::HackSecret)).unwrap();
        move_to(&mut g, wrong);
        g.press(CROSS);
        let q = g.draw(&style, &Hud::default());
        assert!(q.count <= 1200 && (q.count as usize) < MOST_QUADS, "lock {lock}: {} quads", q.count);
        let mut letters: Vec<[i32; 4]> = vec![];
        for (i, q1) in q.list[..q.count as usize].iter().enumerate() {
            let natural = q1.width == 0 && q1.height == 0;
            let (w, h) = if natural { (i32::from(q1.across) * 5 / 4, i32::from(q1.down)) } else { (i32::from(q1.width), i32::from(q1.height)) };
            let (x, y) = (i32::from(q1.x), i32::from(q1.y));
            assert!(h >= 2 && w >= 2, "lock {lock} q{i} thin: {q1:?}");
            assert!(x >= 0 && y >= 0 && x + w <= 640 && y + h <= 448, "lock {lock} q{i} outside: {q1:?}");
            let inside = |p: &[u16; 4]| q1.u >= p[0] && q1.v >= p[1] && q1.u + q1.across <= p[0] + p[2] && q1.v + q1.down <= p[1] + p[3];
            let part = if q1.texture == 0 { pieces.iter().position(inside) } else { None };
            if q1.texture < 2 && part.is_none() {
                assert!(x >= 45 && y >= 32 && x + w <= 594 && y + h <= 416, "lock {lock} q{i} word margin: {q1:?}");
                let (cx, cy) = (x + w / 2, y + h / 2);
                let before = &letters[..letters.len().saturating_sub(1)];
                assert!(before.iter().all(|l| !(l[0] < cx && l[2] > cx && l[1] < cy && l[3] > cy && w > 6)), "lock {lock} q{i} overlaps word");
                letters.push([x, y, x + w, y + h]);
            } else if q1.texture == PLAIN && q1.color >> 24 >= 0x30 && (w, h) != (640, 448) {
                assert!(letters.iter().all(|l| !(l[0] < x + w && l[2] > x && l[1] + 2 < y + h && l[3] - 2 > y)), "lock {lock} q{i} panel over word");
            }
        }
    }
}
