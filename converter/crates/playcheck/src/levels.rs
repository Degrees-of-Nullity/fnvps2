//! The five levels of difficulty, measured (docs/invariants.md, 24.7): the last fight of a list, again and again with other chance, at each of them.
//! The player of code only shoots; every second game is seen from behind.

use crate::fighters::Fight;
use crate::playing::Files;
use crate::watch::in_threads;

const DT: f32 = 1.0 / 30.0;
/// Seconds; who has not won by then has lost.
const LIMIT: f32 = 3600.0;
pub const NAMES: [&str; 5] = ["very easy", "easy", "normal", "hard", "very hard"];

#[derive(Clone, Copy, Debug, Default)]
pub struct Game {
    pub won: bool,
    pub seconds: f32,
    pub deaths: u32,
    pub health: f32,
    pub rounds: i32,
    pub aids: i32,
}

/// One table row for each level. `only`: of these levels.
///
/// # Errors
/// The list does not come to its last fight, or a room cannot be read.
pub fn levels(files: &Files, list: &[u8], runs: usize, first: usize, only: &[u8]) -> Result<Vec<(u8, Vec<Game>)>, String> {
    let fight = Fight::of(files, list)?;
    let all = in_threads(only.len() * runs, |i| -> Result<Game, String> {
        let (level, seed) = (only[i / runs], first + i % runs);
        let mut p = fight.begin(files, list, seed);
        p.lock_option(Some(false));
        p.level(Some(level));
        if seed % 2 == 1 {
            p.from_behind();
        }
        let mut out = Game::default();
        let (mut was, mut aids, mut begun) = (p.fight(), p.aids(), false);
        while out.seconds < LIMIT {
            let s = p.step(None, DT)?;
            let (now, left) = (p.fight(), p.aids());
            let errand = fight.at + s.errand as usize;
            out.won = errand > fight.last;
            if out.won || s.failed != 0 {
                break;
            }
            begun |= errand >= fight.first;
            if begun {
                out.seconds += DT;
                out.health += (was.health - now.health).max(0.0);
                out.rounds += (now.shots - was.shots).max(0);
                // Who comes back from death has what they had at that moment.
                out.aids += if p.deaths() == out.deaths { (aids - left).max(0) } else { 0 };
                out.deaths = p.deaths();
            }
            (was, aids) = (now, left);
        }
        Ok(out)
    });
    let all = all.into_iter().collect::<Result<Vec<_>, _>>()?;
    Ok(only.iter().copied().zip(all.chunks(runs).map(<[Game]>::to_vec)).collect())
}

/// A row of a table: all of the games at one level, in the middle.
#[must_use]
pub fn row(level: u8, games: &[Game]) -> String {
    let n = games.len() as f32;
    let middle = |of: &dyn Fn(&Game) -> f32| games.iter().map(of).sum::<f32>() / n;
    let died = games.iter().filter(|g| g.deaths > 0).count();
    let deaths: u32 = games.iter().map(|g| g.deaths).sum();
    format!("| {} | {} of {} | {deaths} in {died} games | {:.0} | {:.1} | {:.1} | {:.1} |", NAMES[usize::from(level)], games.iter().filter(|g| g.won).count(), games.len(), middle(&|g| g.health), middle(&|g| g.rounds as f32), middle(&|g| g.aids as f32), middle(&|g| g.seconds / 60.0))
}
