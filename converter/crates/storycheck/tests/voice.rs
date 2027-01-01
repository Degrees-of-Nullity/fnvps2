//! A sentence with a recording is over when its recording has been heard, and not before (docs/invariants.md, 39.1 and 39.2; the
//! model is `proofs/tla/Line.tla`). The story is `story::small` with recordings, and the console is made of code: it begins a line so
//! many pictures after the story asked for it, and before each picture it tells how many seconds of it are still to be heard, as
//! `runtime/ee/game.cpp` has it.

use story::small::*;
use story::*;
use storycheck::{For, Order, Play, Step};

const FRAME: f32 = 1.0 / 60.0;
/// What the console says while it does not know how long its line is.
const WHOLE: f32 = 1.0e9;
const SPEAK: i32 = 1;
const HUSH: i32 = 2;
/// How long the recordings are, and how many pictures that is.
const SECONDS: f32 = 3.0;
const OWN: u32 = (SECONDS / FRAME).round() as u32;

/// The small story with a recording for everything that is said under one of the `topics`.
fn voiced(topics: &[u32], seconds: f32, clip: u32) -> Small {
    let mut g = small();
    let topics: Vec<Form> = topics.iter().map(|&t| g.f(t)).collect();
    let said: Vec<(u16, u8)> = g.s.lines.iter().filter(|l| topics.contains(&l.topic)).map(|l| (l.first_response, l.responses)).collect();
    assert!(!said.is_empty());
    for (first, n) in said {
        for r in &mut g.s.responses[first as usize..][..n as usize] {
            r.first_voice = g.s.voiced.len() as u16;
            r.voices = 1;
            g.s.voiced.push(Voiced { voice: 0, zero: 0, clip, seconds });
        }
    }
    Small { bytes: g.s.bytes(), s: g.s }
}

/// The console as far as the story can tell it. It has one voice. A line asked for in picture `now` begins `late` pictures later; a
/// `late` of u32::MAX is a disc that never brings it, so that its length is never known.
struct Console {
    late: u32,
    /// From which picture the line plays, and for how many.
    playing: Option<(u32, u32)>,
}
impl Console {
    /// What it tells before picture `now`: the seconds still to be heard. Nothing when no line is wanted.
    fn told(&mut self, now: u32) -> f32 {
        match self.playing {
            Some((from, long)) if now >= from => (from as i64 + long as i64 - now as i64) as f32 * FRAME,
            Some(_) => WHOLE,
            None => 0.0,
        }
    }
    /// What the story asked for in picture `now`.
    fn hears(&mut self, orders: &[Order], now: u32) {
        for o in orders {
            if o.what_to_do == SPEAK && o.clip != NO_CLIP {
                self.playing = Some((now.saturating_add(self.late), (o.seconds / FRAME).round() as u32));
            } else if o.what_to_do == HUSH {
                self.playing = None;
            }
        }
    }
}

fn told<'a>(p: &'a Play, what: &'a str) -> impl DoubleEndedIterator<Item = &'a Step> {
    p.steps().iter().filter(move |s| s.what == what)
}

/// One picture, as `runtime/ee/game.cpp` has it: what is still to be heard is told before the step, and what the story asks for in
/// the step is heard after it. `p.frame()` counts the pictures shown, so a step has the number of the picture it was told in, less
/// one: the first picture tells steps of frame 1.
fn picture(p: &mut Play, c: &mut Console) {
    let now = p.frame();
    p.voice(c.told(now));
    p.tick(FRAME);
    c.hears(&p.orders(), now);
}

/// Shows pictures until `until`.
fn show(p: &mut Play, c: &mut Console, until: u32) {
    while p.frame() < until {
        picture(p, c);
    }
}

/// Shows pictures until the story tells `what` once more. The frame of the first step so told.
///
/// A talk's sentence is asked for between two pictures, and its first picture is the next: by its own clock it is over in frame
/// `OWN`, and when its recording was heard to the end, which takes `late` pictures more, in frame `OWN + late + 1`. What a script
/// says runs inside a picture, and the same picture is the first of its sentence: by its own clock it is over in the ask's frame
/// `+ OWN - 1`, after its recording in the ask's frame `+ OWN + late`.
fn until_told(p: &mut Play, c: &mut Console, what: &str) -> u32 {
    let before = told(p, what).count();
    for _ in 0..2000 {
        if told(p, what).count() > before {
            return told(p, what).nth(before).unwrap().frame;
        }
        picture(p, c);
    }
    panic!("not told {what}: {:?}", p.steps().iter().rev().take(10).collect::<Vec<_>>());
}

/// A talk with the potter about `topic`. Her first sentence was asked for in picture 0.
fn talking(g: &Small, c: &mut Console, topic: u32) -> Play {
    let mut p = Play::new(&g.bytes).unwrap();
    p.enter(g.f(id::HALL));
    p.set_variable(g.var(id::QUEST, 1), 1.0); // she does not call the player
    assert!(p.talk_to(g.f(id::POTTER), g.f(topic)));
    c.hears(&p.orders(), 0);
    p
}

/// 39.1: a sentence with a recording is over when its recording has been heard. The disc brings the voice late, and the sentence
/// lasts by just as many pictures longer than its own time. Even a voice that begins at once is heard to its end.
#[test]
fn a_sentence_waits_for_its_recording() {
    let g = voiced(&[id::COLD], SECONDS, 7);
    for late in [0, 1, 6, 12, 20] {
        let mut c = Console { late, playing: None };
        let mut p = talking(&g, &mut c, id::COLD);
        show(&mut p, &mut c, OWN - 10);
        assert_eq!((p.speaking(), told(&p, "line_ended").count()), (1, 0));
        let ended = until_told(&mut p, &mut c, "line_ended");
        assert_eq!(ended, OWN + late + 1, "{late} pictures late");
        assert_eq!((told(&p, "line_cut").count(), p.speaking(), p.faults()), (0, 0, 0), "then the answers come; nothing was cut");
    }
}

/// 39.1: the same for what people say in passing. She calls, and her script hears of it when the call was heard.
#[test]
fn a_line_in_passing_waits_for_its_recording() {
    let g = voiced(&[id::CALL], SECONDS, 7);
    for late in [0, 12, 20] {
        let mut c = Console { late, playing: None };
        let mut p = Play::new(&g.bytes).unwrap();
        p.enter(g.f(id::HALL));
        let called = until_told(&mut p, &mut c, "line_started");
        assert!((29..=31).contains(&called) && p.talker() == 0, "after half a second, and not with the player: {called}");
        let over = until_told(&mut p, &mut c, "line_ended");
        assert_eq!(over, called + OWN + late, "{late} pictures late");
        picture(&mut p, &mut c);
        assert_eq!((p.variable(g.var(id::POTTER, 0)), told(&p, "line_cut").count(), p.faults()), (1.0, 0, 0), "her script heard the end");
    }
}

/// 39.2: nobody waits past two seconds. A disc whose answer never comes holds nobody up: the sentence is over two seconds after its
/// own time, by one picture at most.
#[test]
fn nobody_waits_past_two_seconds_for_a_disc() {
    let g = voiced(&[id::COLD], SECONDS, 7);
    // That the sentence does wait for a disc that comes.
    let mut c = Console { late: 12, playing: None };
    let mut p = talking(&g, &mut c, id::COLD);
    assert_eq!(until_told(&mut p, &mut c, "line_ended"), OWN + 13);
    // One that never answers.
    let mut c = Console { late: u32::MAX, playing: None };
    let mut p = talking(&g, &mut c, id::COLD);
    show(&mut p, &mut c, OWN + 110);
    assert_eq!((p.speaking(), told(&p, "line_ended").count()), (1, 0), "it waits");
    let ended = until_told(&mut p, &mut c, "line_ended");
    assert!((OWN + 119..=OWN + 121).contains(&ended), "over in picture {ended}");
    assert_eq!((p.talker(), p.speaking()), (g.f(id::POTTER), 0), "then the answers come, as after any line");
}

/// 39.2: CROSS skips at once. What was skipped is not waited for, and the next part of the sentence waits for its own recording.
#[test]
fn cross_skips_at_once_and_the_next_part_waits_too() {
    let g = voiced(&[id::GREET, id::COLD], SECONDS, 7);
    let mut c = Console { late: 12, playing: None };
    let mut p = talking(&g, &mut c, id::GREET);
    show(&mut p, &mut c, 10);
    p.skip();
    let now = p.frame();
    p.voice(c.told(now));
    p.tick(FRAME);
    let orders = p.orders();
    assert!(orders.iter().any(|o| o.what_to_do == SPEAK && o.number == 1.0 && o.clip == 7), "the second part is asked for at once: {orders:?}");
    c.hears(&orders, now);
    assert_eq!(until_told(&mut p, &mut c, "line_ended"), 10 + OWN + 12 + 1, "the second part is heard to its end");
    assert_eq!(p.speaking(), 0, "then the answers");
    // Skipped while it waits for its recording: over in the next picture, and the voice is stopped.
    let mut c = Console { late: 12, playing: None };
    let mut p = talking(&g, &mut c, id::COLD);
    show(&mut p, &mut c, OWN + 5);
    assert_eq!((p.speaking(), c.playing.is_some()), (1, true), "it waits for the voice");
    p.skip();
    picture(&mut p, &mut c);
    assert_eq!((told(&p, "line_ended").next().unwrap().frame, c.playing.is_some(), p.speaking()), (OWN + 6, false, 0));
}

/// 39.2: who dies while they speak is not waited for. Their sentence keeps its own clock.
#[test]
fn who_is_dead_is_not_waited_for() {
    let g = voiced(&[id::COLD], SECONDS, 7);
    // That the sentence does wait while she lives.
    let mut c = Console { late: 12, playing: None };
    let mut p = talking(&g, &mut c, id::COLD);
    assert_eq!(until_told(&mut p, &mut c, "line_ended"), OWN + 13);
    let mut c = Console { late: 12, playing: None };
    let mut p = talking(&g, &mut c, id::COLD);
    show(&mut p, &mut c, 30);
    p.kill(g.f(id::POTTER), 0);
    let ended = until_told(&mut p, &mut c, "line_ended");
    assert_eq!(ended, OWN, "over by its own clock");
    picture(&mut p, &mut c);
    assert_eq!((p.talker(), p.faults()), (0, 0), "and the talk with the dead is over");
}

/// 39.2: somebody else has to speak. There is one voice: the other's line takes it, and from that moment the first sentence keeps
/// its own clock, so that it is over in the next picture and the answers come. The console has one voice too: what ends in the
/// same picture stops the other's with it, as it does today; so that sentence keeps its own clock, and nobody hangs.
#[test]
fn another_speaker_takes_the_voice() {
    let mut g = voiced(&[id::COLD, id::CALL], SECONDS, 7);
    let cat = g.f(id::CAT);
    // The cat is there.
    g.s.placed[g.s.forms[cat as usize].index as usize].flags = 0;
    g.bytes = g.s.bytes();
    // That the sentence does wait when nobody else speaks.
    let mut c = Console { late: 12, playing: None };
    let mut p = talking(&g, &mut c, id::COLD);
    assert_eq!(until_told(&mut p, &mut c, "line_ended"), OWN + 13);
    let mut c = Console { late: 12, playing: None };
    let mut p = talking(&g, &mut c, id::COLD);
    show(&mut p, &mut c, OWN + 5);
    assert_eq!((p.speaking(), c.playing.is_some()), (1, true), "it waits for her voice");
    let (got, stopped) = p.call("Say", Some(cat), &[f32::from(g.f(id::CALL))], For { me: cat, other: 0, instance: NO_INSTANCE });
    assert_eq!((got, stopped), (0.0, false));
    const HERS: u32 = OWN + 6;
    assert_eq!(until_told(&mut p, &mut c, "line_ended"), HERS, "hers is over in the next picture");
    assert_eq!(told(&p, "line_started").last().unwrap().a, i32::from(cat));
    assert_eq!((told(&p, "line_cut").count(), p.speaking(), c.playing.is_some()), (0, 0, false), "ended, not cut; the answers came; her end stopped the cat's voice");
    // While the answers are shown the world stands still, the cat's line with it. The talk over, nothing is left to wait for: it keeps its own clock.
    const OVER: u32 = HERS + 100;
    show(&mut p, &mut c, OVER);
    assert_eq!((told(&p, "line_ended").count(), p.talker(), p.speaking()), (1, g.f(id::POTTER), 0), "the talk is where it was, with its answers");
    p.end_talk();
    assert_eq!(until_told(&mut p, &mut c, "line_ended"), OVER + OWN, "so the cat's sentence keeps its own clock");
    assert_eq!((told(&p, "line_cut").count(), p.talker(), p.faults()), (0, 0, 0));
}

/// 39.2: without a recording everything is timed as before, to the picture. What the console tells changes nothing when the sentence
/// asked for no recording: in a story without voices, and where a length is written down but there is no clip. The same number holds
/// a sentence that has one.
#[test]
fn a_number_without_a_recording_changes_nothing() {
    const TOLD: f32 = 1.0; // it would hold every sentence, if anybody listened to it
    let stories = [small(), voiced(&[id::GREET, id::BYE, id::WORK, id::COLD, id::CALL], 2.5, NO_CLIP)];
    for g in &stories {
        let run = |tell: bool| {
            let f = |id| g.f(id);
            let (me, potter) = (f(id::ME), f(id::POTTER));
            let mut p = Play::new(&g.bytes).unwrap();
            let mut along = vec![];
            let mut go = |p: &mut Play, seconds: f32, note: &str| {
                for _ in 0..(seconds / FRAME).round() as u32 {
                    if tell {
                        p.voice(TOLD);
                    }
                    p.tick(FRAME);
                }
                along.push(format!("{note}: {:?} {:?} {}", p.speaking(), p.answers(), p.talker()));
            };
            p.enter(f(id::HALL));
            go(&mut p, 4.0, "her call");
            p.activate(potter, me);
            go(&mut p, 12.0, "the greeting");
            p.choose(1);
            go(&mut p, 4.0, "the answer");
            p.choose(0);
            go(&mut p, 4.0, "the way out");
            p.talk_to(potter, f(id::WORK));
            go(&mut p, 5.0, "the work");
            (p.save(), p.steps().to_vec(), along, p.stage(f(id::QUEST)), p.faults())
        };
        let (quiet, number) = (run(false), run(true));
        assert_eq!(quiet, number, "{}", if g.s.voiced.is_empty() { "without voices" } else { "lengths without clips" });
    }
    let g = voiced(&[id::COLD], SECONDS, 7);
    let mut p = talking(&g, &mut Console { late: u32::MAX, playing: None }, id::COLD);
    let mut ended = None;
    for _ in 0..2000 {
        p.voice(TOLD);
        p.tick(FRAME);
        p.orders();
        if let Some(s) = told(&p, "line_ended").next() {
            ended = Some(s.frame);
            break;
        }
    }
    assert!((OWN + 119..=OWN + 121).contains(&ended.expect("it ends")), "held for two seconds: {ended:?}");
}

/// 39.2: without a voice all is timed as before, to the picture, CROSS included. A sentence skipped with CROSS costs the next part of
/// the line the picture's time, as it always did: the story takes that time first, as ever, and gives it back only while a recording
/// is still to be heard. The same talk twice, once listened to and once skipped after ten pictures. No console tells anything.
#[test]
fn a_skipped_sentence_costs_the_next_one_a_picture_as_before() {
    let g = small();
    let run = |skip_at: Option<u32>| {
        let mut p = talking(&g, &mut Console { late: u32::MAX, playing: None }, id::GREET);
        let (mut asked, mut over) = (0, 0);
        for _ in 0..2000 {
            if skip_at == Some(p.frame()) {
                p.skip();
            }
            p.tick(FRAME);
            if p.orders().iter().any(|o| o.what_to_do == SPEAK && o.number == 1.0) {
                asked = p.frame();
            }
            if told(&p, "line_ended").next().is_some() {
                over = p.frame();
                break;
            }
        }
        (asked, over)
    };
    let (heard, heard_over) = run(None);
    let (skipped, skipped_over) = run(Some(10));
    assert_eq!((skipped, skipped < heard), (11, true), "CROSS in picture 10: the second part is asked for in the next picture, long before the first is over");
    assert_eq!(heard_over - heard, skipped_over - skipped + 1, "how many pictures the second part took: asked in picture {heard}, over in {heard_over}; asked in {skipped}, over in {skipped_over}");
}
