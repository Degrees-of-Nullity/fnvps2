//! The work: which rooms, converting them several at a time, and the disc image.

use crate::args::Make;
use crate::cache::{describe, converter, Cache};
use crate::cells::{self, Cell};
use crate::{find, output, system};
use convert::{Options, Rooms};
use gamedata::Game;
use room::Room;
use roomtool::disc::{build, Video};
use std::collections::HashMap;
use std::io::{IsTerminal, Write};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError};
use std::time::{Duration, Instant};

/// Memory a room takes while it is converted: about 0.3 GB for a large one, and room to spare.
const ROOM_MEMORY: u64 = 700 << 20;
/// A room uses about this many processor cores by itself.
const ROOM_CORES: usize = 4;
/// The same for one look of the player: less memory, and little of it is done side by side.
const LOOK_MEMORY: u64 = 400 << 20;
const LOOK_CORES: usize = 2;
/// What the land as one sees it takes besides what the program holds already (1.9 GiB), and for each thread that works on it. With 8 threads
/// the program held 4.6 GiB at the most.
const TERRAIN_MEMORY: [u64; 2] = [3 << 29, 200 << 20];
/// The console has 32 MiB for the engine and one room.
pub(crate) const MOST_ROOM_BYTES: usize = 20 << 20;

/// Memory a first run of the opening may take: an estimate for a warning, not a refusal.
pub(crate) const OPENING_MEMORY: u64 = 4 << 30;
/// Memory the small demo needs.
const DEMO_MEMORY: u64 = 128 << 20;

/// Says before the long work when free memory is less than the work may need.
/// An estimate is not a refusal: the work goes on with fewer jobs at once, and may become slow or stop.
pub(crate) fn check_memory(what: &str, needed: u64) -> Result<(), String> {
    let Some(available) = system::free_memory() else { return Ok(()) };
    if available >= needed {
        return Ok(());
    }
    let mb = |n: u64| n.div_ceil(1 << 20);
    if available == 0 {
        return Err(format!(
            "There is no free memory: the system says 0 MB are available, and {what} cannot work without memory.\nClose other programs that use memory, then start again. Nothing has been changed."
        ));
    }
    println!(
        "Note: free memory is low: {what} needs about {} MB of memory, and {} MB are available right now.\nfnvps2 goes on, taking fewer jobs at once; it may become slow or stop if memory runs out.\nClose other programs that use memory if you can.",
        mb(needed),
        mb(available)
    );
    Ok(())
}

pub struct Places {
    pub cells: Vec<Cell>,
    /// Interiors joined by doors, the largest group first.
    pub groups: Vec<Vec<u32>>,
}

/// Every interior and how doors join them. Takes a few seconds.
pub fn places(root: &Path) -> Result<Places, String> {
    let game = open(root)?;
    let groups = rooms(&game)?.groups();
    Ok(Places { cells: cells::read(&game)?, groups: groups.into_iter().map(|g| g.into_iter().map(|c| c.0).collect()).collect() })
}

pub(crate) fn open(root: &Path) -> Result<Game, String> {
    Game::open(root).map_err(|e| format!("The game in {} cannot be read: {e}.\nLet Steam or GOG Galaxy verify and repair it, then try again.", root.display()))
}

/// Without its add-ons: the story of the opening is told by the game alone.
pub(crate) fn open_base(root: &Path) -> Result<Game, String> {
    Game::open_base(root).map_err(|e| format!("The game in {} cannot be read: {e}.\nLet Steam or GOG Galaxy verify and repair it, then try again.", root.display()))
}

fn rooms(game: &Game) -> Result<Rooms<'_>, String> {
    Rooms::new(game).map_err(|e| format!("The game's rooms cannot be listed: {e}."))
}

/// The folder given, or the game that the shops' own records lead to.
pub fn game(given: Option<&Path>) -> Result<PathBuf, String> {
    if let Some(path) = given {
        return find::check(path);
    }
    let found = find::installed(&system::registry);
    let Some(first) = found.first() else {
        return Err("Fallout: New Vegas was not found through Steam, GOG or the game's own installer.\nIf you have it, name its folder (the one with FalloutNV.exe in it):\n  --game \"C:\\...\\Fallout New Vegas\"\nA copy set up by a mod manager or a mod list must be named this way too.".into());
    };
    if found.len() > 1 {
        println!("There are {} copies of the game; this one is used: {}\nTo use another one, name it with --game.", found.len(), first.display());
    }
    find::check(first)
}

pub fn list(given: Option<&Path>, text: &str) -> Result<(), String> {
    let root = game(given)?;
    let p = places(&root)?;
    let cell: HashMap<u32, &Cell> = p.cells.iter().map(|c| (c.id, c)).collect();
    if text.is_empty() {
        for g in p.groups.iter().filter(|g| g.len() > 1) {
            println!("{} ({} rooms)", group_name(&cell, g), g.len());
            for c in g.iter().filter_map(|id| cell.get(id)) {
                println!("    {}  {}", cells::id_of(c.id), cells::full(c));
            }
        }
        println!("\nThese are the places with several rooms. For any other: fnvps2 list <part of its name>");
        println!("To make a disc image: fnvps2 make --start <name or number> my.iso");
        return Ok(());
    }
    let found = cells::search(&p.cells, text);
    if found.is_empty() {
        return Err(format!("No interior has {text:?} in its name."));
    }
    for c in &found {
        let joined = p.groups.iter().find(|g| g.contains(&c.id)).map_or(0, |g| g.len() - 1);
        let joined = if joined > 0 { format!(", joined to {joined} more") } else { String::new() };
        println!("{}  {}{joined}", cells::id_of(c.id), cells::full(c));
    }
    println!("\n{} found.", found.len());
    Ok(())
}

pub fn group_name(cell: &HashMap<u32, &Cell>, group: &[u32]) -> String {
    cells::group_name(&group.iter().filter_map(|id| cell.get(id)).map(|c| c.label()).collect::<Vec<_>>())
}

pub fn demo(out: &Path, video: Video, engine: Option<&Path>) -> Result<(), String> {
    let engine = read_engine(engine)?;
    let out = output::prepare(out, None)?;
    check_memory("The demo", DEMO_MEMORY)?;
    let disc = build(engine, video, &[], vec![sounds(), output::read_me(&[])]).map_err(|e| format!("The disc image cannot be made: {e}."))?;
    let out = output::write(&out, &disc.image)?;
    output::verify(&out, false)?;
    println!("Ready: {} ({:.1} MB)\n\n{}\n\n{}", out.display(), megabytes(disc.image.len()), output::NO_WARNING, output::controls(true));
    Ok(())
}

pub fn make(m: &Make) -> Result<(), String> {
    let start = Instant::now();
    let root = game(m.game.as_deref())?;
    let out = output::prepare(&m.out, Some(&root))?;
    let kept = crate::cache::place(m.cache.as_deref(), &out);
    find::outside_game(&kept, Some(&root))?;
    let engine = read_engine(m.engine.as_deref())?;
    println!("Game: {} (only read)", root.display());
    for r in find::remarks(&root) {
        println!("Note: {r}");
    }
    let game = open(&root)?;
    let all = cells::read(&game)?;
    let first = cells::choose(&all, &m.start)?;
    let from = rooms(&game)?;
    let ids = from.connected(&cells::id_of(first.id), m.rooms).map_err(|e| format!("The rooms joined to {} cannot be found: {e}.", first.label()))?;
    let name = |id: u32| all.iter().find(|c| c.id == id).map_or_else(|| cells::id_of(id), |c| c.label().to_string());
    println!("Rooms ({}): {}", ids.len(), ids.iter().map(|id| name(*id)).collect::<Vec<_>>().join(", "));

    let options = Options::default();
    let made_dir = std::fs::create_dir_all(&kept);
    let _held = if made_dir.is_ok() { crate::cache::hold(&kept)? } else { None };
    let cache = made_dir.and_then(|()| Cache::open(&kept, &describe(&root, &options, &converter())));
    if let Err(e) = &cache {
        println!("Note: converted rooms cannot be kept for next time in {}: {}.\nThe image can still be made, but a second run starts from the beginning.", kept.display(), system::io_words(e));
    }
    let cache = cache.ok();
    let mut rooms: Vec<Option<Room>> = ids.iter().map(|id| cache.as_ref()?.get(*id)).collect();
    let todo: Vec<usize> = (0..ids.len()).filter(|i| rooms[*i].is_none()).collect();
    if todo.len() < ids.len() {
        println!("{} of them are ready from an earlier run.", ids.len() - todo.len());
    }
    let available = system::free_memory();
    if !todo.is_empty() {
        let jobs = cap_jobs(m.jobs.unwrap_or_else(|| jobs(cores(), available)), available).min(todo.len()).max(1);
        check_memory(&format!("Converting the rooms ({jobs} at a time)"), ROOM_MEMORY.saturating_mul(jobs as u64))?;
        output::room_for(&[(kept.as_path(), todo.len() as u64 * MOST_ROOM_BYTES as u64), (out.parent().unwrap_or(&kept), (16 + 20 * todo.len() as u64) << 20)], &system::free_space)?;
        println!("Converting {}, {jobs} at a time. A large room can take minutes. You can stop with Ctrl+C;\nwhat is ready is kept.", count(todo.len(), "room"));
        let work = |i: usize| {
            let (room, notes) = from.room(&cells::id_of(ids[todo[i]]), &options).map_err(|e| e.to_string())?;
            let size = room.write().len();
            if size > MOST_ROOM_BYTES {
                return Err(format!("it needs {:.0} MB, more than the console has", megabytes(size)));
            }
            // A full disk is reported when the image is written.
            let _ = cache.as_ref().map(|c| c.put(&room));
            Ok((room, notes))
        };
        // Panics of the converter are caught and told in words.
        let hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let mut ready = 0;
        let live = std::io::stdout().is_terminal();
        let mut last_told: Option<Duration> = None;
        parallel(todo.len(), jobs, &work, |e| match e {
            Event::Tick(now) => {
                let text = crate::progress::line("rooms", ready, todo.len(), now);
                if live {
                    print!("\r{text:<78}");
                    let _ = std::io::stdout().flush();
                } else if last_told.is_none_or(|t| now.saturating_sub(t) >= Duration::from_secs(5)) {
                    last_told = Some(now);
                    println!("{text}");
                }
            }
            Event::Done(i, took, result) => {
                ready += 1;
                let line = if live { "\r" } else { "" };
                let what = name(ids[todo[i]]);
                match result {
                    Ok((room, notes)) => {
                        println!("{line}  [{ready}/{}] {what}: {} triangles, {:.0} s", todo.len(), room.triangles(), took.as_secs_f32());
                        for n in notes.iter().filter(|_| m.details) {
                            println!("        {n}");
                        }
                        rooms[todo[i]] = Some(room);
                    }
                    Err(e) => println!("{line}  [{ready}/{}] {what}: LEFT OUT, it could not be converted ({e})", todo.len()),
                }
            }
        });
        std::panic::set_hook(hook);
    }

    let left_out: Vec<String> = ids.iter().zip(&rooms).filter(|r| r.1.is_none()).map(|r| name(*r.0)).collect();
    if left_out.len() == ids.len() {
        return Err("None of the rooms could be converted, so there is no disc image. Try another place.".into());
    }
    if rooms[0].is_none() {
        println!("Note: the room to start in was left out, so the disc starts in another one.");
    }
    let rooms: Vec<Room> = rooms.into_iter().flatten().collect();
    let names: Vec<String> = rooms.iter().map(|r| name(r.id)).collect();
    let disc = build(engine, m.video, &rooms, vec![sounds(), output::read_me(&names)]).map_err(|e| format!("The disc image cannot be made: {e}."))?;
    let out = output::write(&out, &disc.image)?;
    output::verify(&out, false)?;
    println!("\nReady: {} ({}, {:.1} MB) after {} s", out.display(), count(rooms.len(), "room"), megabytes(disc.image.len()), start.elapsed().as_secs());
    if disc.doors > 0 { println!("{} of {} between interiors can be used on this disc.", disc.joined, count(disc.doors, "door")) }
    if !left_out.is_empty() {
        println!("Left out: {}", left_out.join(", "));
    }
    println!("\n{}\n\n{}", output::WARNING, output::controls(false));
    if cache.is_some() {
        println!("\nConverted rooms are kept in {}. They contain the game's data too. You can delete that folder.", kept.display());
    }
    Ok(())
}

fn count(n: usize, what: &str) -> String {
    format!("{n} {what}{}", if n == 1 { "" } else { "s" })
}

pub(crate) fn megabytes(n: usize) -> f32 {
    n as f32 / (1 << 20) as f32
}

fn memory_jobs(memory: Option<u64>) -> usize {
    memory.map_or(usize::MAX, |m| ((m / 4 * 3 / ROOM_MEMORY) as usize).max(1))
}

fn jobs(cores: usize, memory: Option<u64>) -> usize {
    some_jobs(cores, memory, ROOM_CORES, ROOM_MEMORY)
}

/// As many as the processor and three quarters of the free memory hold, if each takes `each` cores and `takes` bytes; never none.
fn some_jobs(cores: usize, memory: Option<u64>, each: usize, takes: u64) -> usize {
    (cores / each).min(memory.map_or(2, |m| (m / 4 * 3 / takes) as usize)).max(1)
}

/// The most threads that `limit` allows; 0 before it was asked.
static MOST: AtomicUsize = AtomicUsize::new(0);

/// From now on no more than about `most` threads work at the same time, whatever they do. To be asked before any work begins.
pub(crate) fn limit(most: usize) {
    MOST.store(most, Ordering::Relaxed);
    // Whatever takes no pool of its own takes this one. It is refused only where it stands already, and then it stays as it is.
    let _ = rayon::ThreadPoolBuilder::new().num_threads(allowed(threads_here(), most)).build_global();
}

fn threads_here() -> usize {
    std::thread::available_parallelism().map_or(4, usize::from)
}

fn allowed(there: usize, most: usize) -> usize {
    if most == 0 { there } else { there.min(most) }
}

fn cores() -> usize {
    allowed(threads_here(), MOST.load(Ordering::Relaxed))
}

/// How many rooms at the same time, when nobody has said.
pub(crate) fn room_jobs() -> usize {
    jobs(cores(), system::free_memory())
}

/// How many looks of the player at the same time, when nobody has said.
pub(crate) fn look_jobs() -> usize {
    some_jobs(cores(), system::free_memory(), LOOK_CORES, LOOK_MEMORY)
}

/// How many threads may work on the land as one sees it: with less memory fewer, so that it becomes slow and does not stop.
fn terrain_threads(cores: usize, memory: Option<u64>) -> usize {
    memory.map_or(cores, |m| cores.min((m.saturating_sub(TERRAIN_MEMORY[0]) / TERRAIN_MEMORY[1]) as usize)).max(2)
}

/// Does `work` with as many threads as memory allows.
pub(crate) fn with_threads<T: Send>(work: impl FnOnce() -> T + Send) -> Result<T, String> {
    let threads = terrain_threads(cores(), system::free_memory());
    let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build().map_err(|e| format!("The work cannot be shared out: {e}."))?;
    Ok(pool.install(work))
}

/// Keeps a requested number of jobs within what memory may hold, but never below one.
pub(crate) fn cap_jobs(asked: usize, memory: Option<u64>) -> usize {
    asked.min(memory_jobs(memory)).max(1)
}

pub(crate) enum Event<T> {
    /// About once a second: the time since the start.
    Tick(Duration),
    /// Which one, how long it took, and what came of it.
    Done(usize, Duration, Result<T, String>),
}

/// Runs `work` for 0..n on `jobs` threads. A panic counts as an error of that one.
pub(crate) fn parallel<T: Send>(n: usize, jobs: usize, work: &(impl Fn(usize) -> Result<T, String> + Sync), mut tell: impl FnMut(Event<T>)) {
    let (next, start) = (AtomicUsize::new(0), Instant::now());
    let (send, receive) = channel();
    std::thread::scope(|s| {
        for _ in 0..jobs {
            let (send, next) = (send.clone(), &next);
            s.spawn(move || loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= n {
                    return;
                }
                let begun = Instant::now();
                let result = catch_unwind(AssertUnwindSafe(|| work(i))).unwrap_or_else(|p| {
                    let said = p.downcast_ref::<String>().map(String::as_str).or(p.downcast_ref::<&str>().copied());
                    Err(format!("a fault in the converter: {}", said.unwrap_or("unknown")))
                });
                let _ = send.send((i, begun.elapsed(), result));
            });
        }
        drop(send);
        loop {
            match receive.recv_timeout(Duration::from_secs(1)) {
                Ok((i, took, result)) => tell(Event::Done(i, took, result)),
                Err(RecvTimeoutError::Timeout) => tell(Event::Tick(start.elapsed())),
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    });
}

/// The engine as named, beside this program, or where the project builds it.
pub(crate) fn read_engine(given: Option<&Path>) -> Result<Vec<u8>, String> {
    let file = match given {
        Some(f) => f.to_path_buf(),
        None => {
            let exe = std::env::current_exe().unwrap_or_default();
            let near = exe.parent().map(|d| d.join("kiln.elf"));
            let here = std::env::current_dir().unwrap_or_default();
            let built = exe.ancestors().chain(here.ancestors()).map(|d| d.join("build/runtime/kiln.elf"));
            near.into_iter().chain(built).find(|f| f.is_file()).ok_or("The engine, kiln.elf, is missing. It belongs in the same folder as fnvps2.exe: unpack all files of the download together.\nIf it is somewhere else, name it with --engine.")?
        }
    };
    let engine = std::fs::read(&file).map_err(|e| format!("The engine {} cannot be read: {}.\nCheck that the file is there and that you are allowed to read it, or name the engine with --engine.", file.display(), system::io_words(&e)))?;
    if !engine.starts_with(b"\x7fELF") {
        return Err(format!("{} is not the engine: it is not an ELF file.", file.display()));
    }
    Ok(engine)
}

/// The engine's own sounds, made by code.
pub(crate) fn sounds() -> iso::File {
    iso::File { name: "SOUNDS.DAT".into(), data: roomtool::sounds::build() }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_missing_engine_file_is_explained_plainly() {
        let f = crate::testing::Folder::new("engine-missing");
        let p = f.path("no-such-engine.elf");
        let e = read_engine(Some(&p)).unwrap_err();
        assert!(!e.contains("os error") && e.contains("no-such-engine.elf") && e.contains("Check"), "{e}");
    }

    #[test]
    fn memory_and_cores_limit_the_jobs() {
        assert_eq!(jobs(16, Some(32 << 30)), 4);
        assert_eq!(jobs(16, Some(2 << 30)), 2);
        assert_eq!(jobs(16, Some(100 << 20)), 1);
        assert_eq!(jobs(2, Some(32 << 30)), 1);
        assert_eq!(jobs(16, None), 2);
        // A look of the player takes less of both than a room.
        assert_eq!(some_jobs(16, Some(32 << 30), LOOK_CORES, LOOK_MEMORY), 8);
        assert_eq!(some_jobs(16, Some(2 << 30), LOOK_CORES, LOOK_MEMORY), 3);
        assert_eq!(some_jobs(1, Some(100 << 20), LOOK_CORES, LOOK_MEMORY), 1);
        // The land takes the whole processor only where there is memory for it.
        assert_eq!(terrain_threads(16, Some(32 << 30)), 16);
        assert_eq!(terrain_threads(16, None), 16);
        assert_eq!([(16, 0), (16, 8), (4, 8), (16, 1)].map(|(there, most)| allowed(there, most)), [16, 8, 4, 1]);
        assert_eq!(terrain_threads(16, Some(5 << 29)), 5);
        assert_eq!(terrain_threads(16, Some(1 << 30)), 2);
    }

    #[test]
    fn results_are_kept_by_their_place_whatever_the_threads() {
        let work = |i: usize| {
            if i % 2 == 0 {
                std::thread::sleep(Duration::from_millis(1));
            }
            Ok::<_, String>(i * 10)
        };
        let expected: Vec<Option<Result<usize, String>>> = (0..25).map(|i| Some(Ok(i * 10))).collect();
        for jobs in [1, 2, 4] {
            let mut got: Vec<Option<Result<usize, String>>> = vec![None; 25];
            parallel(25, jobs, &work, |e| {
                if let Event::Done(i, _, r) = e {
                    got[i] = Some(r);
                }
            });
            assert_eq!(got, expected, "with {jobs} at a time");
        }
    }

    #[test]
    fn one_that_fails_does_not_stop_the_rest() {
        let hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(|_| {}));
        let work = |i: usize| match i {
            2 => Err("no floor".to_string()),
            3 => panic!("index {i}"),
            _ => Ok(i * 10),
        };
        let mut got = vec![None; 6];
        parallel(6, 3, &work, |e| {
            if let Event::Done(i, _, r) = e {
                got[i] = Some(r);
            }
        });
        std::panic::set_hook(hook);
        let got: Vec<_> = got.into_iter().flatten().collect();
        assert_eq!(got[..3], [Ok(0), Ok(10), Err("no floor".into())]);
        assert_eq!(got[3], Err("a fault in the converter: index 3".into()));
        assert_eq!(got[4..], [Ok(40), Ok(50)]);
    }
}
