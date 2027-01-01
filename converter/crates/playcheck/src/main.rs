//! Plays the files of a disc on the PC, as the console would, with the player of code (`runtime/play/bot.h`).

use playcheck::hearing::{self, Hearing};
use playcheck::playing::{one_save_each, read_errands, Files, Playing};
use playcheck::{fighters, levels, looks, matrix, signs, strays, traps, tries, trips, watch, whole, wild};
use std::error::Error;
use std::path::Path;

const USAGE: &str = "playcheck <folder with STORY.DAT, ROOMnn.DAT, CASTnn.DAT, LAND00.DAT and ERRANDS.DAT> [errands.txt] [seconds, 600] [pictures: 25/s] [end.state: what the story came to, for tools/playthrough.py] [game.trace: a digit for each picture, for tools/ends.py] [behind: seen from behind the player] [drawn: all pictures are put together, with the STYLE.DAT of the folder] [slow=45: pictures to read a piece of the land] [pauses/300: every 300 pictures the pause and the book are opened for a second] [saves/90: saved, and gone on with from there, every 90 pictures where one can, but for those spent waiting for a way or loading a weapon] [each/5: a game of its own for every 5th picture, saved only there: which of them end differently]
playcheck traps <folder> [room or all] [reach] [shift] [spots.txt]  from wherever the player can get to: do they come to a door again?
playcheck strays <folder> <errands.txt> [runs, 30] [away=60] [seed=1] [gentle] [aimed] [told]    from moments all along a list somebody walks, talks and presses by chance for so many seconds, and then the list goes on
playcheck wild <folder> <errands.txt> [runs, 30] [away=60] [seed=1] [mild] [uneven] [drawn] [told] [books] [fate=arm|arms|legs|head|dies|bursts|struck] [who=<form>]    the same with everything at once: every weapon, aimed fire, limbs, wear, saves, levels; mild: only enemies are hurt; uneven: pictures of 1/60 to 1/10 s
playcheck whole <folder> <errands.txt> [runs, 10] [seed=1] [level=2] [times=6] [away=60] [rests=0] [mild] [told]    whole games from the beginning, with the pad only, that stray from the list so often for so many seconds; mild: strikes only enemies; rests: waits once in so many seconds. Who died, what became of the tasks, and whether one side came to its end
playcheck trips <folder> [room] [details]    who gets where in each room, with the engine's own walking
playcheck hear <folder> [errands.txt] [seconds] [behind] [out.wav]    how loud it is, and what was to be heard when
playcheck tries <folder> <errands.txt> [n] [number of a thing] [details]    everything that one can touch, tried once from the moment after the n-th errand, else after the last
playcheck signs <folder>    the marks of the compass for every goal of every quest, from everywhere on the disc: law 9.23
playcheck signs <folder> <errands.txt>    which notes and marks there are while the list is played, and how long
playcheck looks <folder> <errands.txt> [number of a thing]    what is under the cross from places before each thing after the list was done: law 9.26
playcheck watch <folder> <errands.txt>... [30: only so many pictures a second, from the eyes]    each from the eyes and from behind, at 25, 30 and 50 pictures a second, with the laws of watch.h
playcheck fighters <folder> <errands.txt> [runs, 30] [trace [run]]    how people fight in the last fight of the list (docs/fighters.md): F1 to F8, from one moment on with other chance
playcheck levels <folder> <errands.txt> [runs, 60] [seed=1] [level=0]    the last fight of the list at each of the five levels of difficulty, or at this one, with other chance: law 24.7
playcheck pairs <folder> <errands.txt> [moments, 40]    two games from each moment that must come to the same
playcheck matrix <folder> [seed=20261228] [threads=2]    pairwise combinations of 9 factors (8 settings + side) across town and raid (#125)
playcheck errands <errands.txt> <out.dat>    a list as it lies on a disc; tools/errands.py puts it onto one
playcheck haze <folder>    law 35.6 on this disc's loaded story: its farthest firing weapon must see at most a quarter haze
Before the name of a list, aim: plays it with aimed fire (L2) in every fight";

fn main() -> Result<(), Box<dyn Error>> {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "errands") {
        let [_, list, out] = &args[..] else { return Err(USAGE.into()) };
        return Ok(std::fs::write(out, list_of(list)?)?);
    }
    if args.first().is_some_and(|a| a == "haze") {
        let files = files_of(Path::new(args.get(1).ok_or(USAGE)?), 0)?;
        let p = Playing::new(&files, &[], None);
        let reach = p.fire_reach();
        let amount = Playing::haze_fraction(reach);
        println!("farthest fire reach {reach:.0}: haze {amount:.4} of the way");
        if reach > 0.0 && amount > 0.25 + 1e-6 {
            return Err(format!("haze {amount} is over a quarter at firing reach {reach}").into());
        }
        return Ok(());
    }
    if args.first().is_some_and(|a| a == "hear") {
        return hear(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "fighters") {
        let files = files_of(Path::new(args.get(1).ok_or(USAGE)?), 45)?;
        return Ok(fighters::fighters(&files, &list_of(args.get(2).ok_or(USAGE)?)?, args.get(3).map_or(Ok(30), |n| n.parse())?, args.iter().position(|a| a == "trace").map(|i| args.get(i + 1).and_then(|n| n.parse().ok()).unwrap_or(0)))?);
    }
    if args.first().is_some_and(|a| a == "watch" || a == "pairs") {
        return watching(&args);
    }
    if args.first().is_some_and(|a| a == "matrix") {
        let folder = Path::new(args.get(1).ok_or(USAGE)?);
        let (mut seed, mut threads) = (20_261_228u64, 2usize);
        for a in args.get(2..).unwrap_or_default() {
            match a.split_once('=') {
                Some(("seed", n)) => seed = n.parse()?,
                Some(("threads", n)) => threads = n.parse::<usize>()?.clamp(1, 4),
                _ => return Err(USAGE.into()),
            }
        }
        let files = files_of(folder, 45)?;
        let (town, raid) = (list_of("tools/town.errands")?, list_of("tools/raid.errands")?);
        let (pairs, out) = matrix::run_all(&files, &town, &raid, seed, threads)?;
        println!("matrix seed={seed} rows={} pairs={pairs}", out.len());
        let mut faults = 0usize;
        for o in &out {
            let r = o.row;
            let status = if o.err.is_some() {
                "ERR"
            } else if o.ended {
                "DONE"
            } else if o.failed_goal {
                "GOAL_FAIL"
            } else {
                "STOP"
            };
            if o.err.is_some() || !o.wrongs.is_empty() || (!o.ended && !o.failed_goal) {
                faults += 1;
            }
            println!(
                "  #{:02} {status:9} lvl={} fps={} view={} lock={} hints={} side={} save={} rest={} day={} | {}/{} steps={} d={} r={} h={} digest={:08x} wrongs={}",
                o.index,
                r.level,
                r.fps,
                if r.behind { "behind" } else { "eyes" },
                u8::from(r.lock),
                u8::from(r.hints),
                if r.raid { "raid" } else { "town" },
                u8::from(r.save_load),
                u8::from(r.rest),
                u8::from(r.day_night),
                o.errand,
                o.total_errands,
                o.steps,
                o.deaths,
                u8::from(o.reloaded),
                o.rested_hours,
                o.digest,
                o.wrongs.len()
            );
            for n in &o.notes {
                println!("      NOTE: {n}");
            }
            for w in &o.wrongs {
                println!("      WRONG: {w}");
            }
            if let Some(e) = &o.err {
                println!("      ERR: {e}");
            }
        }
        for fps in [50u16, 60] {
            match matrix::check_digest_invariance(&files, &town, fps, usize::from(fps) * 420) {
                Ok(()) => println!("invariance {fps} fps (420 s): OK"),
                Err(e) => {
                    println!("invariance {fps} fps: FAIL {e}");
                    faults += 1;
                }
            }
        }
        println!("matrix summary: rows={} faults={faults}", out.len());
        if faults > 0 {
            std::process::exit(1);
        }
        return Ok(());
    }
    if args.first().is_some_and(|a| a == "traps") {
        let files = files_of(Path::new(args.get(1).ok_or(USAGE)?), 0)?;
        return Ok(trapped(&files, args.get(2).filter(|n| *n != "all").map(|n| n.parse()).transpose()?, args.get(3).map_or(Ok(20_000.0), |n| n.parse())?, args.get(4).map_or(Ok(0.0), |n| n.parse())?, args.get(5).map(Path::new))?);
    }
    if args.first().is_some_and(|a| a == "out") {
        let files = files_of(Path::new(args.get(1).ok_or(USAGE)?), 45)?;
        let at: Vec<f32> = args[3..].iter().map(|a| a.parse()).collect::<Result<_, _>>()?;
        for (way, to) in wild::out_of(&files, &list_of(args.get(2).ok_or(USAGE)?)?, [at[0], at[1], at[2]])? { println!("{way:3} {to:.0?} {:.0}", (to[0] - at[0]).hypot(to[1] - at[1])) }
        return Ok(());
    }
    if args.first().is_some_and(|a| a == "signs") {
        let files = files_of(Path::new(args.get(1).ok_or(USAGE)?), 45)?;
        return args.get(2).map_or_else(|| everywhere(&files), |list| told(&files, &list_of(list)?));
    }
    if args.first().is_some_and(|a| a == "looks") {
        let only = args.get(3).map(|a| u32::from_str_radix(a, 16)).transpose()?;
        let files = files_of(Path::new(args.get(1).ok_or(USAGE)?), 45)?;
        let ids = Playing::new(&files, &[], None);
        let l = looks::looks(&files, &list_of(args.get(2).ok_or(USAGE)?)?, |t| only.is_none_or(|o| o == ids.id(t.form)))?;
        looks::table(&l).iter().chain(&l.wrong).chain(l.unseen.iter().map(|u| &u.1)).for_each(|l| println!("{l}"));
        return Ok(());
    }
    if args.first().is_some_and(|a| a == "levels") {
        let files = files_of(Path::new(args.get(1).ok_or(USAGE)?), 45)?;
        let (mut runs, mut seed, mut only) = (60, 1, vec![0, 1, 2, 3, 4]);
        for a in args.get(3..).unwrap_or_default() {
            match a.split_once('=') {
                Some(("seed", n)) => seed = n.parse()?,
                Some(("level", n)) => only = vec![n.parse::<u8>().ok().filter(|n| *n < 5).ok_or(USAGE)?],
                _ => runs = a.parse()?,
            }
        }
        println!("| level | won | deaths of the player | health lost | rounds | aids | minutes |\n|---|---|---|---|---|---|---|");
        levels::levels(&files, &list_of(args.get(2).ok_or(USAGE)?)?, runs, seed, &only)?.iter().for_each(|(level, games)| println!("{}", levels::row(*level, games)));
        return Ok(());
    }
    if args.first().is_some_and(|a| a == "whole") {
        let (files, list) = (files_of(Path::new(args.get(1).ok_or(USAGE)?), 45)?, list_of(args.get(2).ok_or(USAGE)?)?);
        let (mut runs, mut seed, mut way) = (10, 1, whole::Way { level: 2, times: 6, seconds: 60.0, mild: false, told: false, rests: 0.0 });
        for a in &args[3..] {
            match a.split_once('=') {
                Some(("seed", n)) => seed = n.parse()?,
                Some(("level", n)) => way.level = n.parse::<u8>().ok().filter(|n| *n < 5).ok_or(USAGE)?,
                Some(("times", n)) => way.times = n.parse()?,
                Some(("away", n)) => way.seconds = n.parse()?,
                Some(("rests", n)) => way.rests = n.parse()?,
                None if a == "mild" => way.mild = true,
                None if a == "told" => way.told = true,
                None => runs = a.parse()?,
                _ => return Err(USAGE.into()),
            }
        }
        for r in whole::games(&files, &list, runs, seed, way) {
            println!("{} {} level {} seed {}: {}; {} deaths, {:.0} min, without {:?}", if r.done { "DONE" } else { "NO END" }, if way.mild { "mild" } else { "any" }, way.level, r.seed, r.end, r.deaths, r.minutes, r.failed);
            r.did.iter().for_each(|d| println!("    {d}"));
        }
        return Ok(());
    }
    if args.first().is_some_and(|a| a == "wild") {
        return wilds(&args[1..]);
    }
    if args.first().is_some_and(|a| a == "strays") {
        return straying(&args[1..]);
    }
    let tries = args.first().is_some_and(|a| a == "tries");
    let trips = args.first().is_some_and(|a| a == "trips");
    if trips || tries {
        args.remove(0);
    }
    let folder = Path::new(args.first().ok_or(USAGE)?);
    let mut trace = None;
    let mut slow = 45; // a second and a half, as in PCSX2
    let mut pauses = usize::MAX;
    let mut drawn = false;
    let (mut list, mut seconds, mut rate, mut state, mut behind, mut every, mut each) = (std::fs::read(folder.join("ERRANDS.DAT")).unwrap_or_default(), 600.0f32, 29.97f32, None, false, usize::MAX, 0);
    for a in args[1..].iter().filter(|_| !trips && !tries) {
        match (a.parse(), a.strip_suffix("/s").map(str::parse)) {
            (Ok(s), _) => seconds = s,
            (_, Some(Ok(r))) => rate = r,
            _ if a.starts_with("slow=") => slow = a[5..].parse()?,
            _ if a.ends_with(".state") => state = Some(a),
            _ if a.ends_with(".trace") => trace = Some(a),
            _ if a == "behind" => behind = true,
            _ if a == "drawn" => drawn = true,
            _ if a.starts_with("saves/") => every = a[6..].parse()?,
            _ if a.starts_with("pauses/") => pauses = a[7..].parse()?,
            _ if a.starts_with("each/") => each = a[5..].parse()?,
            _ => list = list_of(a)?,
        }
    }
    let files = files_of(folder, slow)?;
    if trips {
        walk(&files, args[1..].iter().find_map(|a| a.parse().ok()), args.iter().any(|a| a == "details"));
        return Ok(());
    }
    if tries {
        return try_all(&files, &args[1..]);
    }
    if each > 0 {
        std::process::exit(moments(&files, &list, 1.0 / rate, each));
    }
    // With what the menus look like on this disc, or without drawing: both must come to the same.
    let style = if drawn { Some(playcheck::Aligned::new(&std::fs::read(folder.join("STYLE.DAT"))?)) } else { None };
    let mut p = Playing::new(&files, &list, style.as_ref());
    p.lock_option(Some(false)); // 24.8: digest lists run with free aim
    if behind {
        p.from_behind();
    }
    let (count, picture) = (list.len() as i32 / 12, 1.0 / rate);
    let mut last = (-1, -1, -1, -1, -1);
    let mut stages: Vec<[u32; 3]> = vec![];
    let mut made = p.made();
    let mut offered = vec![];
    let (mut saves, mut since) = (vec![], 0);
    let mut signs = Signs::default();
    let mut aimed = [0; 2]; // pictures in which aimed shots leave, and those of them that are not seen from the eyes
    let (mut held, mut shown) = (false, [0; 2]); // hits that were shown: with the lens, and from beside them
    for i in 0..(seconds / picture) as usize {
        let s = p.step(None, picture)?;
        if playcheck::aimed::now(&p).state == playcheck::aimed::PLAYS {
            aimed[0] += 1;
            aimed[1] += i32::from((s.eye[0] - s.head[0]).hypot(s.eye[1] - s.head[1]) > 20.0);
            let n = playcheck::aimed::now(&p);
            shown[n.beside as usize] += i32::from(n.hit == 1 && !held);
            held = n.hit == 1;
        }
        if trace.is_some() {
            signs.picture((i as f32 * picture) as usize, s.errand, &format!("{s:?} {:?}", p.fight()), p.story_state());
        }
        let now = (s.errand, s.page, s.room, s.place, s.led);
        if now != last {
            last = now;
            println!("{:7.1} s: errand {}, page {}, room {}, place {:08x}, at {:.0} {:.0} {:.0}, {} people, {} missing{}", i as f32 * picture, s.errand, s.page, s.room, p.id(s.place), s.feet[0], s.feet[1], s.feet[2], s.people, s.missing, if s.led > 0 { format!(", eyes led by {}", s.led) } else { String::new() });
        }
        let quests = p.quests();
        for (q, _) in quests.iter().zip(stages.iter().chain(std::iter::repeat(&[0; 3]))).filter(|(q, before)| q[1..] != before[1..] && !(before[0] == 0 && q[1] == 0)) {
            println!("{:7.1} s:     quest {:08x}: stage {}, flags {}", i as f32 * picture, q[0], q[1], q[2]);
        }
        stages = quests;
        if s.page != last.1 || i % 30 == 0 {
            let now = p.made();
            if now != made {
                println!("{:7.1} s:     the player: attributes {:?}, skills {:?}, marked {:?}, perks {:08x?}, a name of {} letters", i as f32 * picture, now.attributes, now.skills, now.marks, now.perks, p.name_length());
                made = now;
            }
        }
        let now = p.offered();
        if now != offered && !now.is_empty() {
            println!("{:7.1} s:     offered: {}", i as f32 * picture, now.iter().map(|t| format!("{t:08x}")).collect::<Vec<_>>().join(" "));
        }
        offered = now;
        if s.failed != 0 || s.errand == count {
            break;
        }
        if i % pauses == pauses - 1 && s.page == 0 {
            for open in [watch::START, playcheck::playing::SELECT] {
                for k in 0..60 {
                    let pressed = if k == 0 { open } else if k == 30 { playcheck::playing::CIRCLE } else { 0 };
                    if (k == 0 && p.state().page == 0) || (1..31).contains(&k) || p.state().page == open_page(open) {
                        p.step(Some(&playcheck::playing::Input { held: pressed, pressed, ..Default::default() }), picture)?;
                    }
                }
            }
        }
        since += usize::from(s.waits == 0);
        // Going on from a save closes every page; nobody can save while one is open.
        if every > 0 && since >= every && s.page == 0 {
            since = 0;
            if let Some(save) = p.save(0) {
                p.take(&save, 0);
                saves.push(save.len());
            }
        }
    }
    if let Some(most) = saves.iter().max() {
        println!("saved and gone on from there {} times, {} to {most} bytes", saves.len(), saves.iter().min().unwrap());
    }
    let s = p.state();
    if p.load_shake_max() != (0, 0) {
        return Err(format!("motor left on before load (24.5): {:?}", p.load_shake_max()).into());
    }
    println!("{} of {count} errands{}, digest {:08x}, {} dead{}", s.errand, if s.failed != 0 { ", the next one FAILED" } else { "" }, p.digest(), p.dead(), match p.deaths() { 0 => String::new(), n => format!(", the player {n} times") });
    println!("level {} with {} points of experience", p.learned().0, p.learned().1);
    println!("{s:?}\n{:?}, {} blasts", p.fight(), p.blasts());
    let me = files.player();
    let worn: Vec<String> = (1..=u16::MAX).map(|f| (f, playcheck::aimed::condition(&p, me, f))).filter(|w| w.1 < 1.0).map(|w| format!("{} {:.0} %", w.0, w.1 * 100.0)).collect();
    if !worn.is_empty() {
        println!("worn: {}", worn.join(", "));
    }
    if let n @ playcheck::aimed::Now { rolls: 1.., .. } = playcheck::aimed::now(&p) {
        println!("aimed fire: {} shots, {} hit, {:.0} % was told; {} pictures of it, {} not from the eyes, hits shown with the lens and from beside {shown:?}; never left (gone, spent, shut, late, broken off): {:?}", n.rolls, n.hits, n.sum / n.rolls as f32, aimed[0], aimed[1], n.lost);
    }
    if let Some(path) = trace {
        std::fs::write(path, signs.text)?;
    }
    if let Some(path) = state {
        std::fs::write(path, p.whole_state())?;
    }
    std::process::exit(i32::from(s.errand != count));
}

/// A game in one hexadecimal digit for each picture, a line for each second with the errand that is done then. Every digit hangs on all that was before it, so
/// from the first picture that is another one on nearly all differ: tools/ends.py.
#[derive(Default)]
struct Signs {
    text: String,
    sum: u64,
    line: Option<(usize, i32)>,
}

impl Signs {
    fn picture(&mut self, second: usize, errand: i32, player: &str, story: &[u8]) {
        for part in [player.as_bytes(), story] {
            for c in part.chunks(8) {
                let mut word = [0; 8];
                word[..c.len()].copy_from_slice(c);
                self.sum = (self.sum ^ u64::from_le_bytes(word)).wrapping_mul(0x9e37_79b9_7f4a_7c15).rotate_left(29);
            }
        }
        if self.line != Some((second, errand)) {
            self.text += &format!("{}{second} {errand} ", if self.line.is_some() { "\n" } else { "" });
            self.line = Some((second, errand));
        }
        self.text += &format!("{:x}", self.sum >> 60);
    }
}

/// The page that a button opens, as `Page` in menu.h counts them.
fn open_page(button: u16) -> i32 {
    if button == watch::START { 2 } else { 3 }
}

/// A list as text, or as it lies on a disc; `aim:` before its name: with aimed fire in every fight.
fn list_of(path: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    if let Some(path) = path.strip_prefix("aim:") {
        return Ok([read_errands("aim 1")?, list_of(path)?].concat());
    }
    Ok(if path.ends_with(".DAT") { std::fs::read(path)? } else { read_errands(&std::fs::read_to_string(path)?)? })
}

fn watching(args: &[String]) -> Result<(), Box<dyn Error>> {
    let files = files_of(Path::new(args.get(1).ok_or(USAGE)?), 45)?;
    let lists = args[2..].iter().filter(|a| a.parse::<usize>().is_err()).map(|a| Ok((a, list_of(a)?))).collect::<Result<Vec<_>, Box<dyn Error>>>()?;
    if args[0] == "pairs" {
        let most = args.iter().find_map(|a| a.parse().ok()).unwrap_or(40);
        for (name, list) in &lists {
            println!("{name}");
            watch::pairs(&files, list, most)?.iter().for_each(|(what, (n, example))| println!("  {n:4} {what}; first {example}"));
        }
        return Ok(());
    }
    let only: Option<f32> = args.iter().find_map(|a| a.parse().ok()); // one rate, from the eyes
    let runs: Vec<_> = lists.iter().flat_map(|l| [25.0, 30.0, 50.0].map(|r| [false, true].map(|b| (l, r, b)))).flatten().filter(|(_, r, b)| only.is_none_or(|o| o == *r && !b)).collect();
    for ((list, rate, behind), said) in runs.iter().zip(watch::in_threads(runs.len(), |i| watch::watched(&files, &runs[i].0 .1, runs[i].1, runs[i].2))) {
        println!("{} {rate}/s{}", list.0, if *behind { " behind" } else { "" });
        said.iter().for_each(|l| println!("  {l}"));
    }
    Ok(())
}

fn files_of(folder: &Path, slow: i32) -> Result<Files, Box<dyn Error>> {
    let numbered = |what: &str| (0..).map_while(|i| std::fs::read(folder.join(format!("{what}{i:02}.DAT"))).ok()).collect::<Vec<_>>();
    let rooms = numbered("ROOM");
    let looks = numbered("ME");
    let casts: Vec<_> = (0..rooms.len()).map(|i| std::fs::read(folder.join(format!("CAST{i:02}.DAT"))).ok()).collect();
    let mut files = Files::new(&std::fs::read(folder.join("STORY.DAT"))?, &rooms, &casts, &looks)?;
    if let Ok(land) = std::fs::read(folder.join("LAND00.DAT")) {
        files = files.with_land(&land, std::fs::read(folder.join(format!("CAST{:02}.DAT", rooms.len()))).ok().as_deref())?;
        files.slow = slow;
    }
    if let Ok(speech) = std::fs::read(folder.join("SPEECH.DAT")) {
        let word = |at: usize| speech.get(at..at + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().unwrap()) as usize);
        // Behind the last clip.
        if let Some(acts) = speech.get(word(16 + word(8) * 4) * 2048..).filter(|a| !a.is_empty()) {
            files = files.with_acts(acts)?;
        }
    }
    Ok(files)
}

/// How loud a stretch is, in decibels of full scale.
fn loud(of: &[[f32; 2]]) -> f32 {
    let sum: f64 = of.iter().map(|s| f64::from(s[0]).powi(2) + f64::from(s[1]).powi(2)).sum();
    10.0 * ((sum / of.len().max(1) as f64).max(1e-12)).log10() as f32
}

/// Plays a game and measures what is heard. One line for each second in which something happened.
fn hear(args: &[String]) -> Result<(), Box<dyn Error>> {
    let folder = Path::new(args.first().ok_or(USAGE)?);
    let files = files_of(folder, 45)?;
    let (mut list, mut seconds, mut behind, mut wav) = (std::fs::read(folder.join("ERRANDS.DAT")).unwrap_or_default(), 600.0f32, false, None);
    for a in &args[1..] {
        match a.parse() {
            Ok(s) => seconds = s,
            _ if a == "behind" => behind = true,
            _ if a.ends_with(".wav") => wav = Some(a),
            _ => list = read_errands(&std::fs::read_to_string(a)?)?,
        }
    }
    let mut ear = Hearing::new(&std::fs::read(folder.join("SOUNDS.DAT"))?, std::fs::read(folder.join("SPEECH.DAT")).unwrap_or_default())?;
    let mut p = Playing::new(&files, &list, None);
    p.lock_option(Some(false)); // 24.8: watch runs with free aim
    if behind {
        p.from_behind();
    }
    let picture = 1.0 / 29.97;
    let (mut second, mut all): ([Vec<[f32; 2]>; 4], Vec<[i16; 2]>) = Default::default();
    let mut kinds: std::collections::BTreeMap<&str, [u32; 3]> = Default::default();
    let (mut told, mut clipped, mut most, mut top, mut dropped) = (String::new(), 0, 0, 0.0f32, 0);
    let mut airs: std::collections::BTreeMap<i32, Vec<f32>> = Default::default();
    let mut tunes: std::collections::BTreeMap<(i32, i32), Vec<f32>> = Default::default();
    // Seconds of speech without what lies between the lines.
    let (mut while_speaking, mut talk): ([Vec<f32>; 4], [Vec<[f32; 2]>; 4]) = Default::default();
    for i in 0..(seconds / picture) as usize {
        let s = p.step(None, picture)?;
        let h = ear.step(&p, picture)?;
        for e in &h.events {
            let k = kinds.entry(hearing::cue(e.cue)).or_default();
            *k = [k[0] + 1, k[1] + e.known as u32, k[2] + e.began as u32];
            if !matches!(e.cue, 20..24 | 48..80) {
                told += &format!(" {} {:08X}{},", hearing::cue(e.cue), e.what, if e.known == 0 { " (no sound)".to_string() } else if e.far > 0.0 { format!(" at {:.0}", e.far) } else { String::new() });
            }
        }
        (most, dropped) = (most.max(h.voices), h.dropped);
        if h.speaks {
            talk.iter_mut().zip([&h.speech, &h.rest, &h.air, &h.music]).for_each(|(t, h)| t.extend(h));
        }
        for (((a, b), c), d) in h.speech.iter().zip(&h.rest).zip(&h.air).zip(&h.music) {
            let sum = [a[0] + b[0] + c[0] + d[0], a[1] + b[1] + c[1] + d[1]];
            clipped += u32::from(sum.iter().any(|v| v.abs() > 1.0));
            top = sum.iter().fold(top, |t, v| t.max(v.abs()));
            if wav.is_some() {
                all.push(sum.map(|v| (v * 32767.0).clamp(-32768.0, 32767.0) as i16));
            }
        }
        second[0].extend(h.speech);
        second[1].extend(h.rest);
        second[2].extend(h.air);
        second[3].extend(h.music);
        let end = s.failed != 0 || s.errand == list.len() as i32 / 12;
        if second[0].len() >= hearing::RATE || end {
            let of: [f32; 4] = std::array::from_fn(|i| loud(&second[i]));
            let said: [f32; 4] = std::array::from_fn(|i| loud(&talk[i]));
            let covered = talk[0].len() >= hearing::RATE && said[0] - said[1].max(said[2]).max(said[3]) < 9.0;
            airs.entry(s.room).or_default().push(of[2]);
            if of[3] > -90.0 {
                tunes.entry((s.room, h.tune)).or_default().push(of[3]);
            }
            if !told.is_empty() || covered {
                println!("{:6.0} s, room {:2}: speech {:4.0} dB, rest {:4.0} dB, loops {:4.0} dB, music {:4.0} dB{}:{}", i as f32 * picture, s.room, of[0].max(-99.0), of[1].max(-99.0), of[2].max(-99.0), of[3].max(-99.0), if covered { format!(", LESS THAN 9 APART: {:.0} beside {:.0}, {:.0}, {:.0}", said[0], said[1], said[2], said[3]) } else { String::new() }, told.trim_end_matches(','));
            }
            if talk[0].len() >= hearing::RATE {
                (0..4).for_each(|i| while_speaking[i].push(said[i]));
                talk = Default::default();
            }
            told = String::new();
            second = Default::default();
        }
        if end {
            break;
        }
    }
    println!("\n{:<20} {:>8} {:>12} {:>9}", "", "happened", "has a sound", "began");
    kinds.iter().for_each(|(k, n)| println!("{k:<20} {:>8} {:>12} {:>9}", n[0], n[1], n[2]));
    let middle = |v: &mut Vec<f32>, part: f32| { v.sort_by(f32::total_cmp); v.get((v.len() as f32 * part) as usize).copied().unwrap_or(-99.0) };
    let count = while_speaking[0].len();
    let above = while_speaking[0].iter().zip(&while_speaking[2]).filter(|(s, r)| *s - *r >= 9.0).count();
    let under = while_speaking[0].iter().zip(&while_speaking[3]).filter(|(s, r)| *s - *r >= 9.0).count();
    let less = while_speaking[0].iter().zip(&while_speaking[1]).filter(|(s, r)| *s - *r >= 9.0).count();
    println!("{most} voices at most, {dropped} sounds without one. Highest sample {top:.2} of full scale, {clipped} clipped.");
    println!("{count} seconds with speech: speech {:.0} dB, the rest {:.0} dB in the middle and {:.0} dB in the loudest tenth; speech 9 dB above it in {less}", middle(&mut while_speaking[0], 0.5), middle(&mut while_speaking[1], 0.5), middle(&mut while_speaking[1], 0.9));
    println!("loops in the same seconds: {:.0} dB in the middle, {:.0} dB in the loudest tenth; speech 9 dB above them in {above}", middle(&mut while_speaking[2], 0.5), middle(&mut while_speaking[2], 0.9));
    for (room, v) in &mut airs {
        println!("loops in room {room}: {:.0} dB in the middle, {:.0} in the quietest tenth, {:.0} in the loudest", middle(v, 0.5), middle(v, 0.1), middle(v, 0.9));
    }
    println!("music in the same seconds: {:.0} dB in the middle, {:.0} dB in the loudest tenth; speech 9 dB above it in {under}", middle(&mut while_speaking[3], 0.5), middle(&mut while_speaking[3], 0.9));
    for ((room, tune), v) in &mut tunes {
        println!("music in room {room}, tune {tune}: {} s, {:.0} dB in the middle, {:.0} in the loudest tenth", v.len(), middle(v, 0.5), middle(v, 0.9));
    }
    println!("digest {:08x}", p.digest());
    if let Some(path) = wav {
        let bytes = 4 * all.len() as u32;
        let mut out = [b"RIFF".as_slice(), &(36 + bytes).to_le_bytes(), b"WAVEfmt ", &16u32.to_le_bytes(), &[1, 0, 2, 0], &(hearing::RATE as u32).to_le_bytes(), &(4 * hearing::RATE as u32).to_le_bytes(), &[4, 0, 16, 0], b"data", &bytes.to_le_bytes()].concat();
        out.extend(all.iter().flatten().flat_map(|v| v.to_le_bytes()));
        std::fs::write(path, out)?;
    }
    Ok(())
}

/// Who saves at that moment and goes on from there: do they come to the end of the one who does not? 1: somebody is stuck.
fn moments(files: &Files, list: &[u8], picture: f32, step: usize) -> i32 {
    let (without, ends) = one_save_each(files, list, picture, step, |_, _, _| ());
    let (same, stuck) = (ends.iter().filter(|e| (e.errand, e.digest) == (without.errand, without.digest)).count(), ends.iter().filter(|e| e.errand != without.errand).count());
    println!("without a save: {} of {} errands, digest {:08x}\n{} games with one: {same} the same, {} to another end, {stuck} stuck", without.errand, list.len() / 12, without.digest, ends.len(), ends.len() - same - stuck);
    for e in ends.iter().filter(|e| (e.errand, e.digest) != (without.errand, without.digest)).take(100) {
        println!("saved in picture {} ({:.1} s): {} errands, digest {:08x}", e.at, e.at as f32 * picture, e.errand, e.digest);
    }
    i32::from(stuck > 0)
}

/// The notes and the marks of a game, by numbers.
fn told(files: &Files, list: &[u8]) -> Result<(), Box<dyn Error>> {
    const PICTURE: f32 = 1.0 / 30.0;
    const KINDS: [&str; 14] = ["task", "next", "goal done", "task done", "task failed", "got", "lost", "message", "learned", "level", "paper", "locked", "more", "told"];
    let mut p = Playing::new(files, list, None);
    p.lock_option(Some(false)); // 24.8: strays runs with free aim
    let (mut last, mut since, mut marked) = (None, 0, (0, 0));
    for i in 0..60_000 {
        let s = p.step(None, PICTURE)?;
        let at = |i: usize| i as f32 * PICTURE;
        let (now, waiting, together) = p.note();
        if now != last {
            if let Some((kind, what, number)) = last {
                println!("{:7.1} s: for {:4.1} s {} {:08x} {number}", at(since), at(i - since), KINDS[kind as usize], p.id(what));
            }
            if now.is_some() && waiting > together { println!("{:7.1} s:     {together} of {waiting} notes are shown", at(i)); }
            (last, since) = (now, i);
        }
        let marks = (p.followed(), p.marks(None).len());
        if marks != marked {
            println!("{:7.1} s:     follows {:08x}, {} marks", at(i), p.id(i32::from(marks.0)), marks.1);
            marked = marks;
        }
        if s.failed != 0 || s.errand as usize == list.len() / 12 {
            println!("{:7.1} s: errand {} of {}", at(i), s.errand, list.len() / 12);
            break;
        }
    }
    Ok(())
}

/// Law 9.23 on a player's disc: from where each thing stands, and from each corner of a net of 1,000 units over the land.
fn everywhere(files: &Files) -> Result<(), Box<dyn Error>> {
    let mut p = Playing::new(files, &[], None);
    let mut spots = signs::spots(&p);
    let outdoors = files.rooms() as i32 - 1;
    let [low, high] = [f32::min, f32::max].map(|f| spots.iter().filter(|s| s.0 == outdoors).fold(None, |a: Option<[f32; 3]>, s| Some(a.map_or(s.1, |a| std::array::from_fn(|k| f(a[k], s.1[k]))))).unwrap_or_default());
    let mut at = low;
    while at[1] < high[1] {
        spots.push((outdoors, at));
        at[0] += 1000.0;
        if at[0] > high[0] {
            at = [low[0], at[1] + 1000.0, low[2]];
        }
    }
    let quests: Vec<_> = (1..=u16::MAX).take_while(|&f| p.id(f.into()) != 0 || f < 16).filter(|&f| p.quests().iter().any(|q| q[0] == p.id(f.into()))).collect();
    let [mut marks, mut looks, goals] = signs::everywhere(&mut p, &quests, &spots)?;
    // Law 9.43: check 0010A214 goal 10 against its 7 placed ON_HIT_WITH objects directly (no duplicate bytecode parser).
    let ways = signs::Ways::of(&p);
    let [hm, hl] = signs::check_hit_goal(&mut p, &ways, 0x0010_A214, 10, 0x0016_8A92, &[0x0010_A202, 0x0010_A203, 0x0010_A204, 0x0010_A205, 0x0010_A207, 0x0010_A208, 0x0010_A209], &spots)?;
    marks += hm;
    looks += hl;
    println!("{goals} goals of {} quests, looked at from {} places: {looks} looks, {marks} marks ({hm} hit-goal), all of them right", quests.len(), spots.len());
    Ok(())
}

/// Plays the list up to the moment, and tries everything from there.
fn try_all(files: &Files, args: &[String]) -> Result<(), Box<dyn Error>> {
    let list = read_errands(&std::fs::read_to_string(args.first().ok_or(USAGE)?)?)?;
    let count = list.len() / 12;
    let after = args[1..].iter().find_map(|a| a.parse().ok().filter(|n| *n <= count)).unwrap_or(count);
    let only = args[1..].iter().find(|a| a.len() == 8).and_then(|a| u32::from_str_radix(a, 16).ok());
    let mut p = Playing::new(files, &list[..after * 12], None);
    p.lock_option(Some(false));
    let mut moment = None;
    for _ in 0..60_000 {
        let s = p.step(None, 1.0 / 30.0)?;
        if s.failed != 0 {
            return Err(format!("errand {} was not done", s.errand).into());
        }
        moment = if s.errand as usize == after { p.save(0) } else { None };
        if moment.is_some() {
            break;
        }
    }
    let all = tries::all(files, &moment.ok_or("no moment to save in")?, only)?;
    println!("After {after} errands: {} things.\n{}", all.len(), tries::HEAD);
    tries::table(&all).iter().for_each(|l| println!("{l}"));
    let people = || all.iter().filter(|t| t.answers > 0);
    println!("{} people offer {} answers, all chosen in {} talks.", people().count(), people().map(|t| t.answers).sum::<usize>(), people().map(|t| t.talks).sum::<usize>());
    if args.iter().any(|a| a == "details") {
        for t in &all {
            println!("{:08X} room {:2} {}: {}{}{}{} {:?} {:?}", t.thing.id, t.thing.room, t.kind, if t.does { "" } else { "NOT: " }, t.what, if t.hangs { ", HANGS" } else { "" }, if t.faults + t.lost > 0 { format!(", {} faults, {} lost", t.faults, t.lost) } else { String::new() }, t.lacks, t.told);
        }
    }
    Ok(())
}

fn straying(args: &[String]) -> Result<(), Box<dyn Error>> {
    let files = files_of(Path::new(args.first().ok_or(USAGE)?), 45)?;
    let list = list_of(args.get(1).ok_or(USAGE)?)?;
    let (mut way, mut runs, mut first) = (strays::Way { seconds: 60.0, gentle: false, aims: false, told: false }, 30, 1);
    for a in &args[2..] {
        match a.split_once('=') {
            Some(("away", n)) => way.seconds = n.parse()?,
            Some(("seed", n)) => first = n.parse()?,
            None if a == "gentle" => way.gentle = true,
            None if a == "aimed" => way.aims = true,
            None if a == "told" => way.told = true,
            None => runs = a.parse()?,
            _ => return Err(USAGE.into()),
        }
    }
    let all = strays::strays(&files, &list, if way.told { 1 } else { runs }, first, way)?;
    let mut ends = std::collections::BTreeMap::<String, Vec<u64>>::new();
    let mut pages = [0u32; 32];
    println!("seed from  end");
    for s in &all {
        println!("{:>4} {:>4}  {:?}{}", s.seed, s.from, s.end, match s.deaths { 0 => String::new(), n => format!(", {n} deaths") } + &if s.skipped.is_empty() { String::new() } else { format!(", without {:?}", s.skipped) });
        s.laws.iter().for_each(|l| println!("           {l}"));
        ends.entry(format!("{:?}", s.end)).or_default().push(s.seed);
        pages.iter_mut().zip(&s.pages).for_each(|(a, n)| *a += n);
    }
    ends.iter().for_each(|(end, seeds)| println!("{:>4} {end}: seeds {:?}", seeds.len(), &seeds[..seeds.len().min(12)]));
    println!("pictures in each page: {pages:?}");
    std::process::exit(i32::from(all.iter().any(|s| !s.laws.is_empty() || matches!(s.end, strays::End::Stuck(_) | strays::End::Broken(_)))));
}

fn wilds(args: &[String]) -> Result<(), Box<dyn Error>> {
    let folder = Path::new(args.first().ok_or(USAGE)?);
    let files = files_of(folder, 45)?;
    let list = list_of(args.get(1).ok_or(USAGE)?)?;
    let (mut way, mut runs, mut first, mut books, mut drawn) = (wild::Way { seconds: 60.0, mild: false, told: false, fate: 0, who: 0, uneven: false }, 30, 1, false, false);
    for a in &args[2..] {
        match a.split_once('=') {
            Some(("away", n)) => way.seconds = n.parse()?,
            Some(("seed", n)) => first = n.parse()?,
            Some(("who", n)) => way.who = u32::from_str_radix(n, 16)?,
            Some(("fate", n)) => way.fate = wild::FATES.iter().position(|f| *f == n).ok_or(USAGE)?,
            None if a == "mild" => way.mild = true,
            None if a == "uneven" => way.uneven = true,
            None if a == "drawn" => drawn = true,
            None if a == "told" => way.told = true,
            None if a == "books" => books = true,
            None => runs = a.parse()?,
            _ => return Err(USAGE.into()),
        }
    }
    let style = if drawn { Some(playcheck::Aligned::new(&std::fs::read(folder.join("STYLE.DAT"))?)) } else { None };
    let all = wild::all(&files, &list, if way.told { 1 } else { runs }, first, way, style.as_ref())?;
    let mut sum = std::collections::BTreeMap::<String, (usize, String)>::new();
    let mut most = [0; 12];
    for r in &all {
        println!("{:>4} {:>4}  {}, {} deaths, {} saves, {} loads{}", r.seed, r.from, r.end, r.deaths, r.saves, r.loads, if r.failed.is_empty() { String::new() } else { format!(", without {:?}", r.failed) });
        r.wrong.iter().for_each(|w| println!("           {w}"));
        if way.told || !r.failed.is_empty() { r.did.iter().for_each(|d| println!("             {d}")) }
        for (k, (n, example)) in &r.books { sum.entry(k.clone()).or_insert((0, example.clone())).0 += n }
        most.iter_mut().zip(r.most).for_each(|(a, b)| *a = b.max(*a));
    }
    if books { sum.iter().for_each(|(k, (n, e))| println!("{n:>6} {k}: {e}")) }
    println!("most in the lists: {:?}", wild::LISTS.iter().zip(most).collect::<Vec<_>>());
    std::process::exit(i32::from(all.iter().any(|r| !r.wrong.is_empty())));
}

/// `spots`: where to write everywhere that the player came to: x y z and the room, one a line.
fn trapped(files: &Files, only: Option<usize>, reach: f32, shift: f32, spots: Option<&Path>) -> std::io::Result<()> {
    let mut all = String::new();
    println!("room doors  cells doubtful traps falls  edge");
    for room in (0..files.rooms()).filter(|r| only.is_none_or(|o| o == *r)) {
        let f = traps::traps(files, room, reach, shift, 2);
        println!("{room:>4} {:>5} {:>6} {:>8} {:>5} {:>5} {:>5}", f.doors, f.cells, f.doubtful, f.traps.len(), f.falls.len(), f.edge);
        println!("     the deepest fall is {:.0}, from {:.0?}; from {} cells one can fall deeper than 600 with a jump", f.deepest.0, f.deepest.1, f.hurt);
        for t in &f.traps { println!("     no way back from {:.0?}, {} cells; one gets there from {:.0?}", t.at, t.cells, t.from) }
        for at in f.falls.iter().take(20) { println!("     falls out of the world near {at:.0?}") }
        for [x, y, z] in &f.spots { all += &format!("{x:.1} {y:.1} {z:.1} {room}\n") }
    }
    spots.map_or(Ok(()), |to| std::fs::write(to, all))
}

fn walk(files: &Files, only: Option<usize>, details: bool) {
    println!("{}", trips::HEAD);
    for room in (0..files.rooms()).filter(|r| only.is_none_or(|o| o == *r)) {
        let t = trips::tour(files, room, 6000, 400.0, 4);
        println!("{room:>4} {}", trips::line(&t));
        for (a, b, trip) in t.trips.iter().filter(|t| details && t.2.how != 0) {
            let (a, b) = (&t.starts[*a], &t.goals[*b]);
            println!("     {:08X} {:.0?} to {:08X} {:.0?}: {} at {:.0?} after {:.0} s", a.id, a.at, b.id, b.at, ["", "stuck", "late", "no floor", "no way"][trip.how as usize], trip.end, trip.seconds);
        }
    }
}
