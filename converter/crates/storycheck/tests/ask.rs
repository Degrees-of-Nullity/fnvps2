//! `ask` on the small story: what was judged is not told again, and what is planted is found.

use std::process::Command;
use story::small::{id, small, Small};
use story::*;

/// What it says of a story, and how it ends.
fn ask(s: &Story, name: &str, judged: Option<&str>) -> (String, i32) {
    let at = std::path::Path::new(env!("CARGO_TARGET_TMPDIR"));
    let (story, list) = (at.join(format!("{name}.story")), at.join(format!("{name}.txt")));
    std::fs::write(&story, s.bytes()).unwrap();
    let mut c = Command::new(env!("CARGO_BIN_EXE_ask"));
    c.arg(&story);
    if let Some(j) = judged {
        std::fs::write(&list, j).unwrap();
        c.arg(&list);
    }
    let out = c.output().unwrap();
    assert!(out.stderr.is_empty(), "{}", String::from_utf8_lossy(&out.stderr));
    (String::from_utf8(out.stdout).unwrap(), out.status.code().unwrap())
}
/// With rooms, and a gate between them: the locks and keys of its two sides, 0 for none.
fn story(locks: [u8; 2], keys: [u32; 2]) -> Story {
    let Small { mut s, .. } = small();
    for (i, p) in s.places.iter_mut().enumerate() { p.room = i as u16 }
    let [hall, yard] = [id::HALL, id::YARD].map(|i| s.known_form(i).unwrap());
    s.define(9003, Kind::Item, s.items.len());
    let lost = s.known_form(9003).unwrap();
    s.items.push(Item { form: lost, instance: NO_INSTANCE, ..Default::default() });
    for (i, (place, other)) in [(hall, yard), (yard, hall)].into_iter().enumerate() {
        let form = s.define(9001 + i as u32, Kind::Placed, s.placed.len());
        let key = s.known_form(keys[i]).unwrap_or(0);
        s.placed.push(Placed { form, place, other, kind: 4, flags: if locks[i] > 0 { 8 } else { 0 }, lock: locks[i], key, instance: NO_INSTANCE, count: 1, model: NO_BODY, size: 50.0, ..Default::default() });
    }
    s
}

#[test]
fn only_what_is_new_is_told() {
    let (all, code) = ask(&story([0, 0], [0, 0]), "plain", None);
    let judged: String = all.lines().filter(|l| l.ends_with(" | ?")).map(|l| l.replace('?', "game\n")).collect();
    assert_eq!(code, i32::from(!judged.is_empty()), "{all}");
    // Another cause is new, and so is one that has more alarms than were judged.
    let first = judged.lines().next().unwrap();
    let n = first.split(" | ").nth(1).unwrap();
    for other in [first.replacen(&format!(" {n} "), " 0 ", 1), first.replace(" | game", "x | game")] {
        let (said, code) = ask(&story([0, 0], [0, 0]), "other", Some(&judged.replace(first, &other)));
        assert!(code == 1 && said.contains(" 1 new"), "{said}");
    }
    let of = |locks, keys, name| ask(&story(locks, keys), name, Some(&judged));
    let notes = |said: &str, law: &str| said.lines().filter(|l| l.starts_with(&format!("{law} note"))).count();
    let (said, code) = of([0, 0], [0, 0], "again");
    // The small story has a chest of its own whose key nobody has.
    assert_eq!((code, notes(&said, "N1"), notes(&said, "N2")), (0, 0, 1), "{said}");
    // Two locks in one door that can be picked: a note for each side, no alarm.
    let (said, code) = of([25, 25], [0, 0], "two");
    assert_eq!((code, notes(&said, "N1"), notes(&said, "N2")), (0, 2, 1), "{said}");
    let (said, code) = of([25, 0], [0, 0], "one");
    assert_eq!((code, notes(&said, "N1")), (0, 0), "{said}");
    // A key that nobody has: a note while there is another way, an alarm when there is none.
    let (said, code) = of([25, 0], [9003, 0], "lost");
    assert_eq!((code, notes(&said, "N2")), (0, 2), "{said}");
    let (said, code) = of([255, 0], [9003, 0], "shut");
    assert!(code == 1 && said.contains("A4 | 1 | key 0000232B | ?"), "{said}");
}
