//! One tool from the player's own game to a PS2 disc image. See `fnvps2 --help`.

pub mod aims;
pub mod args;
pub mod cache;
pub mod cells;
pub mod find;
pub mod guide;
pub mod hung;
pub mod icon;
pub mod land;
pub mod terrain;
pub mod letters;
pub mod make;
pub mod opening;
pub mod output;
pub mod pc;
pub mod progress;
pub mod style;
pub mod system;
pub mod titles;
#[cfg(test)]
mod testing;
pub mod views;
pub mod window;
#[cfg(test)]
#[allow(dead_code)]
#[path = "../../gamedata/sources.rs"]
mod sources;

use args::Command;

/// What the faults inside the program said of themselves, the first ones, each once.
static WORDS: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

/// Keeps what a fault says of itself for the player's report instead of showing it: the line of the source, without the folders of whoever
/// built the program, and the words.
pub fn keep_words(fault: &std::panic::PanicHookInfo) {
    let said = fault.payload().downcast_ref::<&str>().copied().or_else(|| fault.payload().downcast_ref::<String>().map(String::as_str)).unwrap_or("no words");
    let at = fault.location().map_or_else(String::new, |l| format!("{}:{}: ", l.file().rsplit(['/', '\\']).next().unwrap_or_default(), l.line()));
    let words = format!("{at}{}", said.lines().next().unwrap_or_default().chars().take(200).collect::<String>());
    let mut kept = WORDS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if kept.len() < 3 && !kept.contains(&words) { kept.push(words) }
}

/// Does what `args` say. The error is for the player to read.
pub fn run(args: &[String]) -> Result<(), String> {
    guarded(|| run_named(args))
}

/// Does `work`; a fault inside it becomes an error that says what the player can do, and where it was.
pub fn guarded(work: impl FnOnce() -> Result<(), String>) -> Result<(), String> {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(work));
    match result {
        Ok(r) => r.map_err(system::plain_io_text),
        Err(_) => Err("Something went wrong inside fnvps2 while it was working. The game's folder was not changed. Nothing is finished unless the image says that it is ready.\nPlease try again, and if it happens again tell us what you did (Issues on the page where you got it).".to_string() + &for_the_report()),
    }
}

fn for_the_report() -> String {
    let kept = WORDS.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if kept.is_empty() { String::new() } else { format!("\nPlease copy this into it: {}", kept.join("; ")) }
}

fn run_named(args: &[String]) -> Result<(), String> {
    match args::parse(args)? {
        Command::Guide => {
            // Started out of the packed download, Windows unpacks the program alone. Said before any question.
            make::read_engine(None)?;
            let guided = guide::Guide {
                input: &mut std::io::stdin().lock(),
                out: &mut std::io::stdout(),
                games: find::installed(&system::registry),
                places: &make::places,
            }
            .run()?;
            act(&guided)
        }
        other => act(&other),
    }
}

fn act(command: &Command) -> Result<(), String> {
    match command {
        Command::Demo { out, video, engine } => make::demo(out, *video, engine.as_deref()),
        Command::List { game, text } => make::list(game.as_deref(), text),
        Command::Make(m) => make::make(m),
        Command::Views { files, out } => views::run(titles::VIEWS, files, out).map(|_| ()),
        Command::Opening(o) => {
            if let Some(given) = o.game.as_deref() {
                find::check(given)?;
            }
            make::check_memory("The opening", make::OPENING_MEMORY)?;
            let pc = pc::Pc::now();
            println!("The work takes {}; --threads <n> sets another number.", pc::share(o.threads.map_or(pc.threads, |n| n.min(pc.threads)), pc.threads));
            // What there is to say of the memory `check_memory` has said.
            if pc.on_battery { pc.warnings().first().iter().for_each(|w| println!("Note: {w}")) }
            if let Some(most) = o.threads { make::limit(most) }
            system::stay_awake();
            let mut o = o.clone();
            if let Some(requested) = o.jobs {
                o.jobs = Some(make::cap_jobs(requested, system::free_memory()));
            }
            opening::make(&o)
        }
        Command::Version => {
            println!("fnvps2 {} (converter {})", env!("CARGO_PKG_VERSION"), cache::converter());
            Ok(())
        }
        Command::Help | Command::Guide => {
            println!("{}", args::USAGE);
            Ok(())
        }
    }
}
