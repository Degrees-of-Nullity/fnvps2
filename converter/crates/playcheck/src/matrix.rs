//! Pairwise combination matrix for player-facing settings (`ANSWERS.md #125`, M2 of `docs/test-design.md`).
//! Note: `playcheck pairs` in `watch.rs` already compares two games from saved moments, so this runner
//! is exposed as `playcheck matrix`.

use crate::playing::{Files, Input, Playing, CROSS, DOWN, L2};
use crate::watch::Watcher;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicUsize, Ordering};

/// The two sides of the opening battle.
const MAIN: [u32; 2] = [0x0010_4EAE, 0x0015_EC5B];
/// Optional lessons before meeting `MET`, and the goals that direct the player straight to town (matches `whole.rs`).
const LESSONS: [u32; 2] = [0x0010_A214, 0x0015_D912];
const TO_TOWN: [[u32; 2]; 2] = [[0x0010_A214, 70], [0x0015_D912, 40]];
const MET: u32 = 0x0010_4C6D;
const REST_PAGE: i32 = 20; // Page::REST
/// Upper step limit (~2.7 h at 60 fps, prevents hangs from running forever).
const MOST_STEPS: usize = 360_000;
const MIN_OUTDOOR_ERRAND: usize = 18;

fn errand_id(list: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(list[i * 12 + 4..][..4].try_into().unwrap())
}

fn record_watch(watcher: &mut Watcher, p: &Playing, dt: f32, now: f32, wrongs: &mut Vec<String>, notes: &mut Vec<String>) {
    for w in watcher.step(p, dt, now) {
        let idle = w.starts_with("D1 ") && !w.contains("control 3 ") && !w.contains("control 4 ") || w.starts_with("D11 ") && w.contains("reloading");
        if idle {
            continue;
        }
        // Known pre-existing `REPORT-rest.md` note: script re-shows goal 124 after done.
        if w.starts_with("D7 ") && w.contains("goal 124") {
            if notes.len() < 4 {
                notes.push(format!("{now:.0}s {w}"));
            }
        } else if wrongs.len() < 8 {
            wrongs.push(format!("{now:.0}s {w}"));
        }
    }
}

/// Factor domain sizes: level (5), fps (2), view (2), lock (2), hints (2), side (2), save_load (2), rest (2), day_night (2).
pub const SIZES: [usize; 9] = [5, 2, 2, 2, 2, 2, 2, 2, 2];
pub const NAMES: [&str; 9] = ["level", "fps", "view", "lock", "hints", "side", "save_load", "rest", "day_night"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Row {
    pub level: u8,
    pub fps: u16,
    pub behind: bool,
    pub lock: bool,
    pub hints: bool,
    pub raid: bool,
    pub save_load: bool,
    pub rest: bool,
    pub day_night: bool,
}

impl Row {
    #[must_use]
    pub fn from_vals(v: [usize; 9]) -> Row {
        Row {
            level: v[0] as u8,
            fps: if v[1] == 0 { 50 } else { 60 },
            behind: v[2] == 1,
            lock: v[3] == 1,
            hints: v[4] == 1,
            raid: v[5] == 1,
            save_load: v[6] == 1,
            rest: v[7] == 1,
            day_night: v[8] == 1,
        }
    }

    #[must_use]
    pub fn vals(self) -> [usize; 9] {
        [
            usize::from(self.level),
            usize::from(self.fps == 60),
            usize::from(self.behind),
            usize::from(self.lock),
            usize::from(self.hints),
            usize::from(self.raid),
            usize::from(self.save_load),
            usize::from(self.rest),
            usize::from(self.day_night),
        ]
    }
}

#[derive(Clone, Debug)]
pub struct Outcome {
    pub index: usize,
    pub row: Row,
    pub ended: bool,
    pub failed_goal: bool,
    pub errand: usize,
    pub total_errands: usize,
    pub steps: usize,
    pub deaths: u32,
    pub reloaded: bool,
    pub rested_hours: u32,
    pub digest: u32,
    pub wrongs: Vec<String>,
    pub notes: Vec<String>,
    pub err: Option<String>,
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        self.0
    }
    fn below(&mut self, n: usize) -> usize {
        ((self.next() >> 32) as usize) % n
    }
}

fn all_pairs() -> BTreeSet<(usize, usize, usize, usize)> {
    let mut set = BTreeSet::new();
    for a in 0..SIZES.len() {
        for b in (a + 1)..SIZES.len() {
            for va in 0..SIZES[a] {
                for vb in 0..SIZES[b] {
                    set.insert((a, va, b, vb));
                }
            }
        }
    }
    set
}

fn covered_by(v: [usize; 9], missing: &BTreeSet<(usize, usize, usize, usize)>) -> usize {
    let mut n = 0;
    for a in 0..SIZES.len() {
        for b in (a + 1)..SIZES.len() {
            if missing.contains(&(a, v[a], b, v[b])) {
                n += 1;
            }
        }
    }
    n
}

/// Deterministic greedy pairwise covering array seeded by `seed`.
#[must_use]
pub fn generate(seed: u64) -> Vec<Row> {
    let mut rng = Rng(seed ^ 0xA5A5_5A5A_1234_5678);
    let mut missing = all_pairs();
    let mut rows = Vec::new();
    while !missing.is_empty() {
        let mut best = [0usize; 9];
        let mut best_gain = 0usize;
        let &(fa, va, fb, vb) = missing.iter().next().unwrap();
        for _ in 0..96 {
            let mut cand = [0usize; 9];
            for (i, &sz) in SIZES.iter().enumerate() {
                cand[i] = rng.below(sz);
            }
            cand[fa] = va;
            cand[fb] = vb;
            let gain = covered_by(cand, &missing);
            if gain > best_gain {
                best = cand;
                best_gain = gain;
            }
        }
        for a in 0..SIZES.len() {
            for b in (a + 1)..SIZES.len() {
                missing.remove(&(a, best[a], b, best[b]));
            }
        }
        rows.push(Row::from_vals(best));
    }
    rows
}

/// Verifies every pair of values from every pair of distinct factors appears at least once.
pub fn verify_all_pairs(rows: &[Row]) -> Result<usize, String> {
    let mut missing = all_pairs();
    let total = missing.len();
    for r in rows {
        let v = r.vals();
        for a in 0..SIZES.len() {
            for b in (a + 1)..SIZES.len() {
                missing.remove(&(a, v[a], b, v[b]));
            }
        }
    }
    if let Some(&(a, va, b, vb)) = missing.iter().next() {
        return Err(format!("missing {} pair(s), first: ({}={va}, {}={vb})", missing.len(), NAMES[a], NAMES[b]));
    }
    Ok(total)
}

fn apply_row(p: &mut Playing, row: Row) {
    p.level(Some(row.level));
    if row.behind {
        p.from_behind();
    }
    p.lock_option(Some(row.lock));
    p.hints_option(Some(row.hints));
    p.day_night(Some(row.day_night));
}

fn do_rest(p: &mut Playing, dt: f32, step: &mut usize, watcher: &mut Watcher, wrongs: &mut Vec<String>, notes: &mut Vec<String>) -> Result<u32, String> {
    let before = p.rest();
    let tap = |b: u16| Input { held: b, pressed: b, ..Default::default() };
    *step += 1;
    p.step(Some(&tap(DOWN)), dt)?;
    record_watch(watcher, p, dt, *step as f32 * dt, wrongs, notes);
    let wait_frames = (0.35 / dt).ceil() as usize;
    let mut seq = vec![0u16; wait_frames];
    seq.push(CROSS);
    seq.push(0);
    for button in seq {
        *step += 1;
        let s = p.step(Some(&if button == 0 { Input::default() } else { tap(button) }), dt)?;
        record_watch(watcher, p, dt, *step as f32 * dt, wrongs, notes);
        if s.page != REST_PAGE {
            return Ok(0);
        }
    }
    let limit = (14.0 / dt) as usize;
    for _ in 0..limit {
        *step += 1;
        let s = p.step(Some(&Input::default()), dt)?;
        record_watch(watcher, p, dt, *step as f32 * dt, wrongs, notes);
        if s.page != REST_PAGE {
            let hours = ((p.rest().days - before.days) * 24.0).round().max(0.0) as u32;
            return Ok(hours);
        }
    }
    Err(format!("rest did not finish: {:?}", p.rest()))
}

fn run_row(files: &Files, town: &[u8], raid: &[u8], index: usize, row: Row) -> Outcome {
    let list = if row.raid { raid } else { town };
    let total = list.len() / 12;
    let main = (0..total).find(|&i| errand_id(list, i) == MET).unwrap_or(0);
    let dt = 1.0 / f32::from(row.fps);
    let mut p = Playing::new(files, list, None);
    apply_row(&mut p, row);
    let mut watcher = Watcher::default();
    let mut offset = 0usize;
    let mut reloaded = false;
    let mut rested_hours = 0u32;
    let mut wrongs = Vec::new();
    let mut notes = Vec::new();
    let mut err = None;
    let mut step = 0usize;
    let mut kept: (usize, Vec<u8>) = (0, Vec::new());
    let mut fails: BTreeMap<usize, u32> = BTreeMap::new();
    let mut prev_deaths = 0u32;
    let mut total_deaths = 0u32;
    let mut died_mark = 0u32;
    let mut retries = 0usize;
    let mut level = row.level;
    let goal = MAIN[usize::from(row.raid)];

    while step < MOST_STEPS {
        step += 1;
        let now = step as f32 * dt;
        let s = match p.step(None, dt) {
            Ok(s) => s,
            Err(e) => {
                err = Some(e);
                break;
            }
        };
        record_watch(&mut watcher, &p, dt, now, &mut wrongs, &mut notes);
        let here = offset + s.errand as usize;
        let deaths = p.deaths();
        total_deaths += deaths.saturating_sub(prev_deaths);
        prev_deaths = deaths;
        if step % (usize::from(row.fps) * 30) == 0 && s.page == 0 && (kept.1.is_empty() || here > kept.0) {
            if let Some(save) = p.save(0) {
                kept = (here, save);
            }
        }
        if row.rest && rested_hours == 0 && here >= total / 3 && here < total && s.page == 0 && p.rest().refused[0] == 0 {
            match do_rest(&mut p, dt, &mut step, &mut watcher, &mut wrongs, &mut notes) {
                Ok(h) => rested_hours = h,
                Err(e) => {
                    err = Some(e);
                    break;
                }
            }
        }
        if row.save_load && !reloaded && here >= total / 2 && here < total && s.page == 0 {
            if let Some(save) = p.save(0) {
                let mut q = Playing::new(files, &list[here * 12..], None);
                q.take(&save, 0);
                if q.lock_option(None) != row.lock {
                    wrongs.push(format!("reload lost lock={} at errand {here}", row.lock));
                }
                if q.hints_option(None) != row.hints {
                    wrongs.push(format!("reload lost hints={} at errand {here}", row.hints));
                }
                if q.day_night(None) != row.day_night {
                    wrongs.push(format!("reload lost day_night={} at errand {here}", row.day_night));
                }
                if q.level(None) != i32::from(level) {
                    wrongs.push(format!("reload lost level={level} at errand {here}"));
                }
                p = q;
                watcher = Watcher::default();
                offset = here;
                prev_deaths = 0;
                died_mark = total_deaths;
                reloaded = true;
            }
        }
        let slain = total_deaths > died_mark + 12;
        if s.failed != 0 || slain {
            if total_deaths > 12 && level > 0 {
                notes.push(format!("turned down level {level}->0 after {total_deaths} deaths at errand {here}"));
                level = 0;
            }
            let lesson_failed = p.quests().iter().any(|q| LESSONS.contains(&q[0]) && q[2] & 4 != 0);
            let town_goal = p.goals().into_iter().find(|g| TO_TOWN.contains(&[g[0], g[1]]) && g[2] == 1);
            let (to, save) = if !slain && here < main && (lesson_failed || town_goal.is_some()) {
                (main, p.save(0).or_else(|| (!kept.1.is_empty()).then(|| kept.1.clone())))
            } else if !slain {
                let times = *fails.entry(here).and_modify(|n| *n += 1).or_insert(1);
                let back = here.saturating_sub((1usize << times.min(5)) / 2);
                match p.save(0) {
                    Some(live) => (back, Some(live)),
                    None if !kept.1.is_empty() => (back.min(kept.0), Some(kept.1.clone())),
                    None => (back, None),
                }
            } else {
                (kept.0, (!kept.1.is_empty()).then(|| kept.1.clone()))
            };
            if s.failed != 0 && notes.len() < 8 {
                let qs: Vec<_> = p.quests().iter().filter(|q| q[0] == 0x0010_A214 || q[0] == 0x0015_D912 || MAIN.contains(&q[0])).map(|q| format!("{:x}:{}({})", q[0], q[1], q[2])).collect();
                let tg = town_goal.map_or_else(|| "none".into(), |g| format!("{:x}:{}", g[0], g[1]));
                notes.push(format!("failed={} at errand {here} retry={retries} kept={} to={to} town_goal={tg} qs={qs:?}", s.failed, kept.0));
            }
            if let Some(save) = save {
                if retries < 12 {
                    retries += 1;
                    let mut q = Playing::new(files, &list[to * 12..], None);
                    q.take(&save, 0);
                    q.level(Some(level));
                    p = q;
                    watcher = Watcher::default();
                    offset = to;
                    prev_deaths = 0;
                    died_mark = total_deaths;
                    continue;
                }
            }
            break;
        }
        if here >= total {
            break;
        }
    }
    let ended = p.quests().iter().any(|q| MAIN.contains(&q[0]) && q[2] & 6 == 2);
    let failed_goal = p.quests().iter().any(|q| q[0] == goal && q[2] & 4 != 0);
    let errand = offset + p.state().errand as usize;
    if step >= MOST_STEPS {
        err = Some("step limit reached (stuck)".into());
    }
    if row.save_load && !reloaded {
        wrongs.push("save_load requested but no calm reload moment occurred".into());
    }
    if row.rest && rested_hours == 0 {
        notes.push("rest requested but no calm rest completed".into());
    }
    Outcome {
        index,
        row,
        ended,
        failed_goal,
        errand,
        total_errands: total,
        steps: step,
        deaths: total_deaths,
        reloaded,
        rested_hours,
        digest: p.digest(),
        wrongs,
        notes,
        err,
    }
}

/// Pure invariance check (`#125.3`): toggling `hints` (`24.9`), `day_night` (`34.1`), or `view` (`23.9`) must never change `play_digest`.
pub fn check_digest_invariance(files: &Files, list: &[u8], fps: u16, frames: usize) -> Result<(), String> {
    let dt = 1.0 / f32::from(fps);
    let run = |hints: bool, day: bool| -> Result<(u32, usize, Option<(usize, Vec<u8>)>), String> {
        let mut p = Playing::new(files, list, None);
        p.hints_option(Some(hints));
        p.day_night(Some(day));
        let mut max_errand = 0usize;
        let mut snap = None;
        for _ in 0..frames {
            let s = p.step(None, dt)?;
            let at = s.errand as usize;
            max_errand = max_errand.max(at);
            if snap.is_none() && at >= MIN_OUTDOOR_ERRAND && s.page == 0 {
                if let Some(save) = p.save(0) {
                    snap = Some((at, save));
                }
            }
            if at >= list.len() / 12 || s.failed != 0 {
                break;
            }
        }
        if snap.is_none() && p.state().page == 0 {
            if let Some(save) = p.save(0) {
                snap = Some((p.state().errand as usize, save));
            }
        }
        Ok((p.digest(), max_errand, snap))
    };
    let (base, reached, snap) = run(false, false)?;
    if reached < MIN_OUTDOOR_ERRAND {
        return Err(format!("invariance run at {fps} fps only reached errand {reached} (< {MIN_OUTDOOR_ERRAND})"));
    }
    let (with_hints, _, _) = run(true, false)?;
    let (with_day, _, _) = run(false, true)?;
    let (snap_at, save) = snap.ok_or_else(|| format!("no calm save captured for view invariance at {fps} fps"))?;
    let view_run = |behind: bool| -> Result<u32, String> {
        let mut q = Playing::new(files, &list[snap_at * 12..], None);
        q.take(&save, 0);
        if behind {
            q.from_behind();
        }
        for i in 0..300 {
            let b = if i % 60 == 0 { L2 } else { 0 };
            let input = Input { walk: [0.0, 0.5], look: [0.15, 0.0], held: b, pressed: b };
            q.step(Some(&input), dt)?;
        }
        Ok(q.digest())
    };
    let eyes = view_run(false)?;
    let behind = view_run(true)?;
    verify_digests(base, with_hints, with_day, eyes, behind, fps)
}

fn verify_digests(base: u32, with_hints: u32, with_day: u32, eyes: u32, behind: u32, fps: u16) -> Result<(), String> {
    if with_hints != base {
        return Err(format!("hints changed digest at {fps} fps: {base:08x} vs {with_hints:08x}"));
    }
    if with_day != base {
        return Err(format!("day_night changed digest at {fps} fps: {base:08x} vs {with_day:08x}"));
    }
    if eyes != behind {
        return Err(format!("view (from_behind) changed digest at {fps} fps: {eyes:08x} vs {behind:08x}"));
    }
    Ok(())
}

/// Runs the full pairwise table using up to `threads` worker threads, returning outcomes and total pair count.
pub fn run_all(files: &Files, town: &[u8], raid: &[u8], seed: u64, threads: usize) -> Result<(usize, Vec<Outcome>), String> {
    let rows = generate(seed);
    let pairs = verify_all_pairs(&rows)?;
    let next = AtomicUsize::new(0);
    let workers = threads.clamp(1, rows.len());
    let mut out: Vec<Outcome> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                s.spawn(|| {
                    let mut local = Vec::new();
                    loop {
                        let i = next.fetch_add(1, Ordering::Relaxed);
                        if i >= rows.len() {
                            break;
                        }
                        local.push(run_row(files, town, raid, i, rows[i]));
                    }
                    local
                })
            })
            .collect();
        handles.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    out.sort_by_key(|o| o.index);
    Ok((pairs, out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairwise_table_covers_every_factor_pair_in_at_least_ten_rows() {
        let rows = generate(20_261_228);
        assert!(rows.len() >= 10, "5x2 pair requires >= 10 rows, got {}", rows.len());
        let pairs = verify_all_pairs(&rows).unwrap();
        // 8 pairs with level (5*2=10 each = 80) + C(8,2)=28 binary pairs (4 each = 112) = 192.
        assert_eq!(pairs, 192);
        let again = generate(20_261_228);
        assert_eq!(rows, again, "generator must be deterministic");
    }

    #[test]
    fn missing_pair_is_rejected() {
        let mut rows = generate(20_261_228);
        rows.pop();
        let err = verify_all_pairs(&rows);
        assert!(err.is_err(), "dropping a row should leave uncovered pairs");
    }

    #[test]
    fn digest_check_catches_mismatch() {
        assert!(verify_digests(0x1111, 0x1111, 0x1111, 0x2222, 0x2222, 60).is_ok());
        assert!(verify_digests(0x1111, 0x2222, 0x1111, 0x2222, 0x2222, 60).is_err());
        assert!(verify_digests(0x1111, 0x1111, 0x3333, 0x2222, 0x2222, 50).is_err());
        assert!(verify_digests(0x1111, 0x1111, 0x1111, 0x2222, 0x4444, 50).is_err());
    }
}
