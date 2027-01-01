//! What is said stays to be read while one answers, and the answers begin where one has not been: laws 9.30 to 9.32.
//! CIRCLE leaves a talk: law 39.4.

use super::*;

/// The letters of a picture as they lie in the sheet, in the order in which they were drawn.
fn letters_of(q: &Quads, style: &[u8]) -> Vec<(u16, u16, u16)> {
    let pieces = pieces(style);
    let part = |q1: &Quad| q1.texture == 0 && pieces.iter().any(|p| q1.u >= p[0] && q1.v >= p[1] && q1.u + q1.across <= p[0] + p[2] && q1.v + q1.down <= p[1] + p[3]);
    q.list[..q.count as usize].iter().filter(|q1| q1.texture < 2 && !part(q1)).map(|q1| (q1.texture, q1.u, q1.v)).collect()
}
/// The upper edge of what lies over the picture.
fn top_of(q: &Quads) -> i16 {
    q.list[..q.count as usize].iter().map(|q1| q1.y).min().unwrap()
}
fn talk<'a>(file: &'a Aligned, f: &Full, topic: story::Form) -> Game<'a> {
    let mut g = start(file, f);
    assert!(g.talk_to(f.potter, topic));
    g
}

/// 9.30: the last words that were seen of what was said are there, letter for letter, as long as the answers are; and the plate leaves the upper half free.
#[test]
fn the_last_words_stay_above_the_answers() {
    let f = full();
    let (file, (sheet, style)) = (Aligned::new(&f.bytes), font());
    let hud = Hud::default();
    for (topic, presses) in [(f.tales, false), (f.tales, true), (f.tale, true), (f.tale + 2, true), (0, false)] {
        let mut g = talk(&file, &f, topic);
        let (mut before, mut seen) = (vec![], 0);
        for i in 0..30 * 90 {
            let down = if presses && i % 15 == 14 && g.get(Of::Choosing) == 0 { CROSS } else { 0 };
            g.frame(down, down, [0.0; 2], FRAME);
            if g.page() != Page::Talk { break }
            let q = g.draw(&sheet, &hud);
            within(&q, &style, "talk");
            let now = letters_of(&q, &style);
            if g.get(Of::Choosing) == 0 {
                if g.get(Of::Speaking) == 1 { before = now }
                continue;
            }
            assert!(!before.is_empty() && now.windows(before.len()).any(|w| w == before), "{topic}: what was said last is gone");
            assert!(top_of(&q) > 448 / 2, "{topic}: {} is over the face", top_of(&q));
            g.press(DOWN);
            seen += 1;
            if seen == 20 { break }
        }
        assert!(seen > 1, "{topic}: no answers came");
    }
}

/// 9.30: whatever the cursor stands on is whole, however long, and one sees that there is more.
#[test]
fn the_list_of_answers_moves() {
    let f = full();
    let (file, (sheet, style)) = (Aligned::new(&f.bytes), font());
    let mut g = talk(&file, &f, f.tales);
    g.wait(3.0);
    let n = g.get(Of::Answers);
    assert!(n > 8);
    let mut pictures = std::collections::BTreeSet::new();
    for _ in 0..n {
        pictures.insert(letters_of(&g.draw(&sheet, &Hud::default()), &style));
        g.press(DOWN);
    }
    assert!(pictures.len() as i32 > n / 2, "the list stands still");
}

/// 9.48: in talks, the speaker's last line and the answers are told apart without colour alone (divider rule and indented answers).
#[test]
fn question_and_answers_are_told_apart() {
    let f = full();
    let (file, (sheet, style)) = (Aligned::new(&f.bytes), font());
    let mut g = talk(&file, &f, f.tales);
    g.wait(3.0);
    assert_eq!(g.get(Of::Choosing), 1);
    let q = g.draw(&sheet, &Hud::default());
    within(&q, &style, "talk separated");
    let list = &q.list[..q.count as usize];
    let plate_top = list.iter().find(|a| a.texture == PLAIN && a.width == 640 && a.height == 2).unwrap().y;
    let divider = list.iter().find(|a| a.texture == PLAIN && a.y > plate_top + 34 && a.width >= 500 && a.height >= 2 && a.height <= 4);
    assert!(divider.is_some(), "no divider rule between spoken line and answers");
    let div_y = divider.unwrap().y;
    let pieces = pieces(&style);
    let is_glyph = |a: &&Quad| a.texture < 2 && !pieces.iter().any(|p| a.u >= p[0] && a.v >= p[1] && a.u + a.across <= p[0] + p[2] && a.v + a.down <= p[1] + p[3]);
    let line_x = list.iter().filter(is_glyph).filter(|a| a.y >= plate_top + 30 && a.y < div_y).map(|a| a.x).min().unwrap();
    let answer_x = list.iter().filter(is_glyph).filter(|a| a.y > div_y).map(|a| a.x).min().unwrap();
    assert!(answer_x >= line_x + 10, "answers not indented past speaker line: line_x={line_x}, answer_x={answer_x}");
}

/// 9.31: the cursor begins at the first answer that was not given yet. Who only ever presses CROSS gives each once and is out of the talk in the end.
#[test]
fn the_cursor_begins_where_one_has_not_been() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let mut g = talk(&file, &f, f.tales);
    let mut at = vec![];
    for _ in 0..8 {
        g.wait(3.0);
        assert_eq!(g.get(Of::Choosing), 1);
        at.push(g.get(Of::At));
        g.press(CROSS);
        for _ in 0..40 {
            if g.page() != Page::Talk || g.get(Of::Choosing) != 0 { break }
            g.press(CROSS);
        }
        if g.page() != Page::Talk || g.get(Of::Answers) < 14 {
            g = { // the same people, another talk
                for _ in 0..200 {
                    if g.page() != Page::Talk { break }
                    g.press(CROSS);
                }
                assert_eq!(g.page(), Page::None, "CROSS alone does not end it");
                g.wait(4.0);
                assert!(g.talk_to(f.potter, f.tales));
                g
            };
        }
    }
    assert_eq!(at[..3], [0, 1, 2], "the second is one that failed: it can be tried again, but the cursor goes on");
    assert!(at.windows(2).all(|a| a[1] > a[0]), "an answer again, though there are others: {at:?}");
}

/// 9.31: where every answer was given, the cursor begins at the one that ends the talk: CROSS alone leads out, also the second time.
#[test]
fn cross_alone_says_goodbye() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    let mut g = talk(&file, &f, f.tales + 18);
    for time in 0..3 {
        g.wait(0.5);
        assert_eq!(g.page(), Page::Talk);
        for _ in 0..30 {
            if g.page() != Page::Talk { break }
            g.press(CROSS);
        }
        assert_eq!(g.page(), Page::None, "time {time}: the same is asked for ever");
        g.wait(4.0);
        assert!(g.talk_to(f.potter, f.tales + 18));
    }
}

/// 39.4: CIRCLE leaves a talk by an answer that ends it and does nothing else: exactly as if it had been picked. Its words are
/// said, and when they are over the talk is over. "That one is for bowls.": the line has no answers of its own, so the story offers
/// its farewell, and CIRCLE takes that. "Well?": of its two answers the second ends the talk, and CIRCLE takes that one, and not the first.
#[test]
fn circle_leaves_a_talk_by_an_answer_that_only_ends() {
    let f = full();
    let (file, (sheet, style)) = (Aligned::new(&f.bytes), font());
    for (topic, last) in [(f.tale + 2, "tile."), (f.tales + 18, "then.")] {
        let mut g = talk(&file, &f, topic);
        till_answers(&mut g);
        assert_eq!((g.page(), g.get(Of::Choosing)), (Page::Talk, 1));
        g.press(CIRCLE);
        assert_eq!((g.page(), g.get(Of::Speaking)), (Page::Talk, 1), "what ends the talk is said");
        let words = shown(&mut g, &sheet, &style, "talk left");
        assert!(words.iter().any(|w| w.ends_with(last)), "its last words are on the plate: {words:?}");
        for _ in 0..40 {
            if g.page() != Page::Talk {
                break;
            }
            g.press(CROSS);
        }
        assert_eq!((g.page(), g.get(Of::Faults)), (Page::None, 0), "the talk is over");
    }
}

/// 39.4: CIRCLE never chooses an answer that acts, nor one that does not end the talk. Where there is no way out, because the
/// question has to be answered or every end does something, CIRCLE chooses nothing, and one line on the plate says so for a moment.
#[test]
fn circle_never_chooses_what_acts_and_says_so() {
    let f = full();
    let (file, (sheet, style)) = (Aligned::new(&f.bytes), font());
    let (me, coal) = (f.me, f.no_way_out.coal);
    // The question that has to be answered, and the talk whose only end gives a piece of coal.
    for (topic, acts) in [(f.no_way_out.asks, false), (f.no_way_out.deals, true)] {
        let mut g = talk(&file, &f, topic);
        till_answers(&mut g);
        assert_eq!((g.page(), g.get(Of::Choosing), g.get(Of::Answers)), (Page::Talk, 1, 2 - i32::from(acts)), "two hands, or one way that acts");
        let before = g.count(me, coal);
        for _ in 0..5 {
            // as often as they like
            g.press(CIRCLE);
            assert_eq!((g.page(), g.get(Of::Speaking), g.count(me, coal)), (Page::Talk, 0, before), "nothing is chosen, and nothing is done");
        }
        assert_eq!(g.get(Of::Refused), 1, "it is said why");
        let words = shown(&mut g, &sheet, &style, "no way out");
        assert!(words.iter().any(|w| w.contains("CIRCLE")), "one line says why: {words:?}");
        g.wait(3.2);
        assert_eq!((g.get(Of::Refused), g.page()), (0, Page::Talk), "and it goes by itself");
        assert!(!shown(&mut g, &sheet, &style, "no way out, later").iter().any(|w| w.contains("CIRCLE")), "the line is gone");
        // CROSS chooses what it stands on, as ever.
        g.press(CROSS);
        assert_eq!((g.page(), g.get(Of::Speaking)), (Page::Talk, 1));
        for _ in 0..40 {
            if g.page() != Page::Talk || g.get(Of::Choosing) == 1 {
                break;
            }
            g.press(CROSS);
        }
        assert_eq!(g.count(me, coal), before + i32::from(acts), "what acts, acts when it is picked");
        assert_eq!((g.page(), g.get(Of::Answers)), (if acts { Page::None } else { Page::Talk }, i32::from(!acts)), "{acts}: over, or back at the question");
    }
}

/// 39.4: while somebody speaks CIRCLE does what CROSS does: a page of the text further, and at its end the line is skipped. Two
/// games, of which one is pressed with CROSS and the other with CIRCLE, stay the same.
#[test]
fn circle_does_what_cross_does_while_somebody_speaks() {
    let f = full();
    let file = Aligned::new(&f.bytes);
    // A line of one page, one of many, and one after which the answers come.
    for topic in [f.tales + 20, f.tale, f.tales] {
        let (mut cross, mut circle) = (talk(&file, &f, topic), talk(&file, &f, topic));
        let mut presses = 0;
        while cross.get(Of::Speaking) == 1 && presses < 80 {
            assert!(cross.same(&circle), "{presses}: alike before the press");
            cross.press(CROSS);
            circle.press(CIRCLE);
            cross.frame(0, 0, [0.0; 2], FRAME);
            circle.frame(0, 0, [0.0; 2], FRAME);
            presses += 1;
        }
        assert!(cross.get(Of::Speaking) == 0 && (presses >= 2 || topic != f.tale), "{presses} presses, speaking {}", cross.get(Of::Speaking));
        assert!(cross.same(&circle), "what came of CIRCLE is what came of CROSS");
    }
}

/// 39.4: the row of keys on the page names CIRCLE only where it leaves the talk. While she speaks its sign stands by the sign of
/// CROSS, without a word; with the answers it says what it does.
#[test]
fn the_keys_name_circle_only_where_it_leaves() {
    const CIRCLE_SIGN: usize = CROSS_SIGN + 1;
    let f = full();
    let (file, (sheet, style)) = (Aligned::new(&f.bytes), font());
    // By the farewell that the story offers, by an answer of the talk's own; and the three talks without a way out. "Ask." has
    // answers of its own and none of them ends the talk: the story offers its farewell only after a line without any of its own.
    for (topic, leaves) in [(f.tale + 2, true), (f.tales + 18, true), (f.tales, false), (f.no_way_out.asks, false), (f.no_way_out.deals, false)] {
        let mut g = talk(&file, &f, topic);
        g.frame(0, 0, [0.0; 2], FRAME);
        assert_eq!(g.get(Of::Speaking), 1);
        let q = g.draw(&sheet, &Hud::default());
        within(&q, &style, "talk, speaking");
        let (signs, words) = (parts(&q, &style), read(&q, &style));
        assert_eq!((signs.iter().filter(|p| p.0 == CROSS_SIGN).count(), signs.iter().filter(|p| p.0 == CIRCLE_SIGN).count(), words.iter().any(|w| w == "Leave")), (1, usize::from(leaves), false), "{words:?}");
        till_answers(&mut g);
        let q = g.draw(&sheet, &Hud::default());
        within(&q, &style, "talk, answers");
        let (signs, words) = (parts(&q, &style), read(&q, &style));
        assert_eq!((signs.iter().filter(|p| p.0 == CROSS_SIGN).count(), signs.iter().filter(|p| p.0 == CIRCLE_SIGN).count(), words.iter().any(|w| w == "Leave")), (1, usize::from(leaves), leaves), "{words:?}");
    }
}

/// 39.5: from the first picture of a talk to its last, with no menu in between, every picture draws the talk plate
/// (sentence->sentence skipped and unskipped, sentence->answers, answer->sentence) so `talk_camera` never jumps from a missing plate.
/// Also checks that a fresh answer set highlights index 0 and re-breaks rows without reusing a stale cache.
#[test]
fn every_frame_of_a_talk_draws_its_plate_and_fresh_answers() {
    let f = full();
    let (file, (sheet, style)) = (Aligned::new(&f.bytes), font());
    let hud = Hud::default();
    let has_plate = |q: &Quads| -> Option<i16> {
        q.list[..q.count as usize]
            .iter()
            .find(|a| a.texture == PLAIN && a.x == 0 && a.y > 0 && a.width == 640 && a.height == 2)
            .map(|a| a.y)
    };
    let mut idle_gaps = 0usize;
    let mut saw_fresh_answers = false;
    let mut saw_fresh_sentence = false;
    let mut saw_answer_to_sentence = false;
    for (topic, skip_lines, pick_sequence) in [
        (f.tales, false, vec![1usize, 2, 0]),
        (f.tales, true, vec![1usize, 0]),
        (f.tale, false, vec![0usize]),
        (f.tale, true, vec![0usize]),
        (f.tale + 2, true, vec![0usize]),
        (0, false, vec![0usize]),
    ] {
        let mut g = talk(&file, &f, topic);
        g.frame(0, 0, [0.0; 2], FRAME);
        assert_eq!(g.page(), Page::Talk, "topic={topic}: talk did not open");
        let mut pick_at = 0usize;
        let mut prev_speaking = g.get(Of::Speaking);
        let mut prev_choosing = g.get(Of::Choosing);
        let mut prev_plate_y: Option<i16> = None;
        for frame in 0..30 * 120 {
            if g.page() != Page::Talk {
                break;
            }
            let speaking = g.get(Of::Speaking);
            let choosing = g.get(Of::Choosing);
            let answers = g.get(Of::Answers);
            let q = g.draw(&sheet, &hud);
            within(&q, &style, "talk plate every frame");
            let plate_y = has_plate(&q);
            if speaking == 0 && answers == 0 {
                idle_gaps += 1;
            } else {
                assert!(
                    plate_y.is_some(),
                    "topic={topic} skip={skip_lines} frame={frame}: missing talk plate (speaking={speaking}, choosing={choosing}, answers={answers}, prev_speaking={prev_speaking}, prev_choosing={prev_choosing}, prev_plate_y={prev_plate_y:?})"
                );
            }
            if let Some(py) = plate_y {
                assert!(py > 448 / 2 && py < 448, "topic={topic} frame={frame}: talk plate out of band ({py})");
            }
            if speaking == 0 && answers > 0 && choosing == 0 {
                saw_fresh_answers = true;
                // On the fresh transition frame, index 0 (first row) must be highlighted, never a stale cursor or missing selection.
                let words = read(&q, &style);
                if let Some(of_line) = words.iter().find(|w| w.contains(" of ")) {
                    assert!(of_line.starts_with("1 of "), "fresh answers must show 1 of N, got {of_line:?}");
                }
            }
            if speaking == 1 && prev_choosing == 1 {
                saw_answer_to_sentence = true;
            }
            if speaking == 1 && prev_speaking == 0 && frame > 0 {
                saw_fresh_sentence = true;
            }
            prev_speaking = speaking;
            prev_choosing = choosing;
            prev_plate_y = plate_y;

            let down = if speaking == 1 && skip_lines && frame % 3 == 1 {
                CROSS
            } else if choosing == 1 && answers > 0 {
                let want = pick_sequence.get(pick_at).copied().unwrap_or(0).min((answers - 1) as usize) as i32;
                let cur = g.get(Of::At);
                if cur < want {
                    DOWN
                } else if cur > want {
                    UP
                } else {
                    pick_at += 1;
                    CROSS
                }
            } else {
                0
            };
            g.frame(down, down, [0.0; 2], FRAME);
        }
    }
    assert_eq!(idle_gaps, 0, "unexpected speaking==0 && answers==0 frames inside talks");
    assert!(saw_fresh_answers && saw_fresh_sentence && saw_answer_to_sentence,
        "missing transitions: fresh_answers={saw_fresh_answers}, fresh_sentence={saw_fresh_sentence}, answer_to_sentence={saw_answer_to_sentence}");
}

/// 39.5 (#246.1): when a talk line ends with a trade page (`speaking == 2 || speaking == 3`),
/// `draw_talk` keeps the last words drawn with their plate and without keys so `talk_camera`
/// never jumps; returning from trade back to talk also keeps every frame plated.
#[test]
fn talk_to_trade_and_back_keeps_plate_without_keys() {
    let (f, topic) = content::with_trade_talk();
    let (file, (sheet, style)) = (Aligned::new(&f.bytes), font());
    let hud = Hud::default();
    let has_plate = |q: &Quads| -> Option<i16> {
        q.list[..q.count as usize]
            .iter()
            .find(|a| a.texture == PLAIN && a.x == 0 && a.y > 0 && a.width == 640 && a.height == 2)
            .map(|a| a.y)
    };
    let button_count = |q: &Quads| -> usize {
        let pcs = pieces(&style);
        q.list[..q.count as usize]
            .iter()
            .filter(|q1| q1.texture == 0 && pcs.iter().any(|p| q1.u >= p[0] && q1.v >= p[1] && q1.u + q1.across <= p[0] + p[2] && q1.v + q1.down <= p[1] + p[3]))
            .count()
    };
    let mut g = talk(&file, &f, topic);
    g.frame(0, 0, [0.0; 2], FRAME);
    assert_eq!(g.page(), Page::Talk);
    let mut saw_pending_trade = false;
    let mut last_line_words: Vec<String> = vec![];
    for frame in 0..30 * 20 {
        let page = g.page();
        let speaking = g.get(Of::Speaking);
        let q = g.draw(&sheet, &hud);
        within(&q, &style, "talk->trade");
        if page == Page::Trade {
            break;
        }
        assert_eq!(page, Page::Talk, "frame {frame}: unexpected page {page:?}");
        assert!(
            has_plate(&q).is_some(),
            "frame {frame}: missing talk plate while speaking={speaking}"
        );
        if speaking == 1 {
            last_line_words = read(&q, &style);
            g.frame(CROSS, CROSS, [0.0; 2], FRAME);
        } else if speaking == 2 || speaking == 3 {
            saw_pending_trade = true;
            let words = read(&q, &style);
            assert!(!last_line_words.is_empty() && !words.is_empty(), "frame {frame}: lost last words while speaking={speaking}");
            assert_eq!(button_count(&q), 0, "frame {frame}: keys must be hidden while speaking={speaking}");
            g.frame(0, 0, [0.0; 2], FRAME);
        } else {
            g.frame(0, 0, [0.0; 2], FRAME);
        }
    }
    assert_eq!(g.page(), Page::Trade, "talk never opened trade");
    assert!(saw_pending_trade, "never observed speaking==2 or 3 frame before trade");

    // Close trade back to talk and verify no plate-less frames occur.
    g.press(CIRCLE);
    let mut returned_to_talk = false;
    for frame in 0..30 * 10 {
        let page = g.page();
        if page == Page::Talk {
            returned_to_talk = true;
            let speaking = g.get(Of::Speaking);
            let answers = g.get(Of::Answers);
            let q = g.draw(&sheet, &hud);
            within(&q, &style, "trade->talk");
            if speaking != 0 || answers != 0 {
                assert!(has_plate(&q).is_some(), "return frame {frame}: missing talk plate (speaking={speaking}, answers={answers})");
            }
            if g.get(Of::Choosing) == 1 {
                break;
            }
        }
        g.frame(0, 0, [0.0; 2], FRAME);
    }
    assert!(returned_to_talk, "closing trade never returned to talk");
}

/// Pictures until the answers are shown: the line is skipped, page by page, as a player would.
fn till_answers(g: &mut Game) {
    for _ in 0..900 {
        if g.get(Of::Choosing) == 1 {
            return;
        }
        if g.get(Of::Speaking) == 1 {
            g.press(CROSS);
        } else {
            g.frame(0, 0, [0.0; 2], FRAME);
        }
    }
    panic!("the answers never came: page {:?} speaking {}", g.page(), g.get(Of::Speaking));
}

/// The words of the talk's plate a picture later, so that it shows what the story did.
fn shown(g: &mut Game, sheet: &Aligned, style: &[u8], what: &str) -> Vec<String> {
    g.frame(0, 0, [0.0; 2], FRAME);
    let q = g.draw(sheet, &Hud::default());
    within(&q, style, what);
    read(&q, style)
}
