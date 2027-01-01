//! One errand of a list from close by: `near <folder> <list> <errand> <who, hexadecimal> [seconds, 1]`. Where the player is, where they
//! are to go to, and who stands within 200 units, every so many seconds. When the errand fails, or after `out <seconds>` in it: how far one gets from
//! there by hand in 16 directions within three seconds, walking and jumping. `RATE` in the environment is the pictures a second (30), `BEHIND`
//! the view: so a run of `tools/chance.py` can be looked at; `LAST` another errand than the one to look on to, also after a death.
use playcheck::playing::{read_errands, Files, Input, Playing, TRIANGLE};
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut a: Vec<String> = std::env::args().skip(1).collect();
    let out = a.iter().position(|w| w == "out").map(|i| a.split_off(i)[1].parse::<f32>()).transpose()?;
    let folder = Path::new(&a[0]);
    let numbered = |what: &str| (0..).map_while(|i| std::fs::read(folder.join(format!("{what}{i:02}.DAT"))).ok()).collect::<Vec<_>>();
    let rooms = numbered("ROOM");
    let casts: Vec<_> = (0..rooms.len()).map(|i| std::fs::read(folder.join(format!("CAST{i:02}.DAT"))).ok()).collect();
    let mut files = Files::new(&std::fs::read(folder.join("STORY.DAT"))?, &rooms, &casts, &numbered("ME"))?;
    files = files.with_land(&std::fs::read(folder.join("LAND00.DAT"))?, std::fs::read(folder.join(format!("CAST{:02}.DAT", rooms.len()))).ok().as_deref())?;
    files.slow = 45;
    let list = read_errands(&std::fs::read_to_string(&a[1])?)?;
    let rate = std::env::var("RATE").map_or(Ok(30.0), |r| r.parse::<f32>())?;
    let (errand, who, each) = (a[2].parse::<i32>()?, u32::from_str_radix(&a[3], 16)?, a.get(4).map_or(Ok(1.0), |s| s.parse::<f32>())?);
    let mut p = Playing::new(&files, &list, None);
    if std::env::var("BEHIND").is_ok() {
        p.from_behind();
    }
    let forms: Vec<i32> = (1..20000).filter(|&f| p.id(f) != 0).collect();
    let target = *forms.iter().find(|&&f| p.id(f) == who).ok_or("nobody has this number")?;
    let last = std::env::var("LAST").map_or(Ok(errand), |n| n.parse::<i32>())?;
    let (mut time, mut next, mut since) = (0.0f32, 0.0f32, None);
    loop {
        let s = p.step(None, 1.0 / rate)?;
        time += 1.0 / rate;
        if s.errand > last || s.failed != 0 || time > 4000.0 {
            println!("{time:7.1} s: errand {}, failed {}", s.errand, s.failed);
            return Ok(());
        }
        if s.errand < errand && p.deaths() == 0 || time < next {
            continue;
        }
        next = time + each;
        if out.is_some_and(|o| time - *since.get_or_insert(time) >= o) {
            return Ok(by_hand(&files, &p));
        }
        let at = p.place(target as _);
        let near: Vec<String> = forms.iter().filter_map(|&f| Some((f, p.walker(f as _)?))).filter(|(_, w)| (0..2).map(|k| (w.0[k] - s.feet[k]).powi(2)).sum::<f32>() < 200.0 * 200.0)
            .map(|(f, w)| format!("{:08x} at {:.0} {:.0} ({})", p.id(f), w.0[0], w.0[1], w.2)).collect();
        let (f, all) = (p.fight(), forms.iter().filter(|&&f| p.enemy(f as _).0 != 0).map(|&f| format!("{:08x}>{:08x} {:.0}", p.id(f), p.id(p.enemy(f as _).0), p.enemy(f as _).1)).collect::<Vec<_>>());
        println!("          health {:.0} of {:.0}, {} shots, {} hits, taken {}, deaths {}; {}", f.health, f.most, f.shots, f.hits, f.borne, p.deaths(), all.join(", "));
        println!("{time:7.1} s: {:.0} {:.0} {:.0} yaw {:.2} page {}, to {:.0} {:.0} {:.0} in {:08x}; near: {}", s.feet[0], s.feet[1], s.feet[2], s.yaw, s.page, at[0], at[1], at[2], p.id(p.square(target as _) as i32), near.join(", "));
    }
}

fn by_hand(files: &Files, p: &Playing) {
    let Some(save) = p.save(1) else { return println!("cannot be saved now") };
    for jumps in [false, true] {
        for i in 0..16 {
            let mut q = Playing::new(files, &[], None);
            q.take(&save, 1);
            for _ in 0..60 {
                let _ = q.step(Some(&Input::default()), 1.0 / 30.0);
            }
            let from = q.state().feet;
            let way = i as f32 * std::f32::consts::TAU / 16.0;
            for k in 0..90 {
                let pressed = if jumps && k % 30 == 0 { TRIANGLE } else { 0 };
                let _ = q.step(Some(&Input { walk: [way.sin(), way.cos()], pressed, held: pressed, ..Default::default() }), 1.0 / 30.0);
            }
            let s = q.state();
            let far = (0..2).map(|k| (s.feet[k] - from[k]).powi(2)).sum::<f32>().sqrt();
            println!("{} {i:2}: {far:5.0} from {:.0} {:.0} {:.0} to {:.0} {:.0} {:.0}", if jumps { "jumps" } else { "walks" }, from[0], from[1], from[2], s.feet[0], s.feet[1], s.feet[2]);
        }
    }
}
