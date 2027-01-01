//! Every weapon of the table for aimed fire, in a real game: a list is played up to one errand, all who are near become enemies, and then the pad aims with each weapon
//! in turn. `weapons <folder> <errands> <number of the errand> [form number]`: for each what opened, left, hit and was left out. What never ends is an error.
use playcheck::aimed::{event, now, Event, Now, CHOOSES, OFF, PLAYS};
use playcheck::playing::{read_errands, Files, Input, Playing, CROSS, L2, R1, SQUARE};
use std::error::Error;
use std::path::Path;

const DT: f32 = 1.0 / 30.0;
const POINTS: i32 = 12;
const HEALTH: i32 = 16;
const ITEMS: usize = 19; // `story::ITEMS`

fn press(p: &mut Playing, pressed: u16) -> Result<Now, String> {
    p.set_value(HEALTH, 100_000.0);
    p.step(Some(&Input { pressed, held: pressed, ..Default::default() }), DT)?;
    Ok(now(p))
}
fn main() -> Result<(), Box<dyn Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let folder = Path::new(&a[0]);
    let numbered = |what: &str| (0..).map_while(|i| std::fs::read(folder.join(format!("{what}{i:02}.DAT"))).ok()).collect::<Vec<_>>();
    let (rooms, looks) = (numbered("ROOM"), numbered("ME"));
    let casts: Vec<_> = (0..rooms.len()).map(|i| std::fs::read(folder.join(format!("CAST{i:02}.DAT"))).ok()).collect();
    let story = std::fs::read(folder.join("STORY.DAT"))?;
    let files = Files::new(&story, &rooms, &casts, &looks)?;
    let (files, slow) = match std::fs::read(folder.join("LAND00.DAT")) {
        Ok(land) => (files.with_land(&land, std::fs::read(folder.join(format!("CAST{:02}.DAT", rooms.len()))).ok().as_deref())?, 45),
        Err(_) => (files, 0),
    };
    let mut files = files;
    files.slow = slow;
    let half = |at: usize| u16::from_le_bytes([story[at], story[at + 1]]);
    let word = |at: usize| u32::from_le_bytes(story[at..at + 4].try_into().unwrap());
    let items: Vec<usize> = (0..word(20 + 8 * ITEMS) as usize).map(|i| word(16 + 8 * ITEMS) as usize + 40 * i).collect();
    let rounds: Vec<u16> = items.iter().filter(|&&i| story[i + 12] == 4).map(|&i| half(i)).collect();
    let at = story.windows(4).rposition(|w| w == b"AIMD").ok_or("no table for aimed fire")?;
    let ids: Vec<u32> = (0..word(at + 12) as usize).map(|i| word(at + 112 + 16 * i)).collect();
    let (list, stop): (_, i32) = (read_errands(&std::fs::read_to_string(&a[1])?)?, a[2].parse()?);
    let one = a.get(3).map(|h| u32::from_str_radix(h, 16)).transpose()?;
    for id in ids.into_iter().filter(|&i| one.is_none_or(|o| o == i)) {
        let mut p = Playing::new(&files, &list, None);
        let mut pictures = 0;
        while p.step(None, DT)?.errand < stop {
            pictures += 1;
            if pictures > 60_000 {
                return Err("the errand never came".into());
            }
        }
        let form = (1..20_000).find(|&f| p.id(f) == id).ok_or("no such form")? as u16;
        rounds.iter().for_each(|&r| p.give(r, 200));
        p.give(form, 40);
        p.set_value(POINTS, 1_000.0);
        (32..46).for_each(|skill| p.set_value(skill, 75.0));
        event(&mut p, Event::Wear, form);
        let (mut opened, mut asked, mut told) = (0, 0, std::collections::BTreeMap::new());
        let first = now(&p);
        for round in 0..30 {
            for _ in 0..45 {
                press(&mut p, 0)?;
            }
            let me = p.state();
            let away = |f: [f32; 3]| (f[0] - me.feet[0]).hypot(f[1] - me.feet[1]);
            let mut near: Vec<_> = p.walkers().into_iter().filter(|w| w.5 < 0.1 && away(w.1) < 2500.0 && p.enemy(w.0).1 > 0.0).collect();
            near.sort_by(|a, b| away(a.1).total_cmp(&away(b.1)));
            near.iter().for_each(|w| p.enemies(w.0));
            let Some(foe) = near.first().map(|w| w.0) else { break };
            for _ in 0..60 {
                let (s, w) = (p.state(), p.walker(foe).map_or(me.feet, |w| w.0));
                let turn = (w[1] - s.feet[1]).atan2(w[0] - s.feet[0]) - s.yaw;
                p.step(Some(&Input { look: [(-turn.sin() * 2.0).clamp(-1.0, 1.0), ((-0.1 - s.pitch) * 2.0).clamp(-1.0, 1.0)], ..Default::default() }), DT)?;
            }
            let mut n = press(&mut p, L2)?;
            let mut waited = 0;
            while n.state != OFF && !(n.state == CHOOSES && n.looked == n.count) {
                n = press(&mut p, 0)?;
                waited += 1;
                if waited > 200 {
                    return Err(format!("{id:08x} never opens nor says why: {n:?}").into());
                }
            }
            if n.state == OFF {
                *told.entry(if n.told >> 8 == 14 { n.told & 255 } else { -1 }).or_insert(0) += 1;
                continue;
            }
            opened += 1;
            for i in 0..3 {
                n = press(&mut p, if (round + i) % 2 == 1 { SQUARE } else { R1 })?;
                n = if n.state == CHOOSES { press(&mut p, 0)? } else { n };
            }
            if n.queued == 0 {
                press(&mut p, L2)?;
                continue;
            }
            asked += n.queued;
            n = press(&mut p, CROSS)?;
            let mut waited = 0;
            while n.state == PLAYS {
                n = press(&mut p, 0)?;
                waited += 1;
                if waited > 1200 {
                    return Err(format!("{id:08x} plays without end: {n:?}").into());
                }
            }
        }
        let n = now(&p);
        println!("{id:08x} opened {opened:2} queued {asked:2} rolls {:3} hits {:3} told {:5.1} lost (gone, spent, shut, late, broken) {:?} refused {told:?} left {}", n.rolls - first.rolls, n.hits - first.hits, (n.sum - first.sum) / 100.0, n.lost, p.count(files.player(), form));
    }
    Ok(())
}
