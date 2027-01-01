//! Laws 9.23 and 9.24: where the marks of the compass point, against ways that are found here again, the slow way, from what the story file says.

use crate::playing::{Playing, Raw};
use std::ffi::c_int;
use story::Form;

/// A door that leads to another place on the disc.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Door {
    pub form: i32,
    pub room: i32,
    pub behind: i32,
    /// Nobody has taken it away or destroyed it.
    pub usable: i32,
    /// The player cannot simply open it.
    pub locked: i32,
    pub at: [f32; 3],
    pub comes: [f32; 3],
    pub middle: [f32; 3],
}
#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Target {
    pub form: i32,
    pub room: i32,
    /// It is there, and the story asks for it now.
    pub holds: i32,
    pub kind: i32,
    pub at: [f32; 3],
}
extern "C" {
    fn signs_door(p: *const Raw, i: c_int, out: *mut Door) -> c_int;
    fn signs_spot(p: *const Raw, i: c_int, room: *mut c_int, at: *mut f32) -> c_int;
    fn signs_first(p: *const Raw, room: c_int, from: *const f32, to_room: c_int, to: *const f32, way: *mut f32) -> c_int;
    fn signs_flags(p: *mut Raw, f: Form, on: c_int, off: c_int);
    fn signs_goal(p: *mut Raw, quest: Form, i: c_int, chosen: c_int) -> c_int;
    fn signs_show(p: *mut Raw, quest: Form, number: c_int, state: c_int);
    fn signs_over(p: *mut Raw, quest: Form);
    fn signs_stop(p: *mut Raw, quest: Form);
    fn signs_state(p: *mut Raw, quest: Form, i: c_int, state: c_int);
    fn signs_target(p: *mut Raw, quest: Form, i: c_int, k: c_int, out: *mut Target) -> c_int;
    fn signs_marks(p: *mut Raw, room: c_int, feet: *const f32, out: *mut [f32; 2]) -> c_int;
    fn signs_followed(p: *const Raw) -> Form;
    fn signs_choose(p: *mut Raw, quest: Form);
    fn signs_keep(p: *mut Raw, quest: Form);
    fn signs_set_own(p: *mut Raw, placed: Form, which: c_int, val: f32);
    fn signs_form_of(p: *const Raw, id: u32) -> Form;
    fn signs_goal_index(p: *const Raw, quest: Form, number: c_int) -> c_int;
    fn signs_placed_target(p: *const Raw, placed: Form, out: *mut Target) -> c_int;
    fn signs_note(p: *const Raw, kind: *mut c_int, what: *mut c_int, number: *mut f32, together: *mut c_int) -> c_int;
}
/// Of a mark: the next thing to do, and what may be done besides.
pub const NEXT: i32 = 0;
pub const BESIDES: i32 = 3;
const NO_ROOM: i32 = 0xffff;

fn far(a: [f32; 3], b: [f32; 3]) -> f64 {
    (0..3).map(|k| (f64::from(a[k]) - f64::from(b[k])).powi(2)).sum::<f64>().sqrt()
}
fn price(d: &Door) -> f64 {
    if d.locked != 0 { 1e7 + 1e5 } else { 1e5 }
}

/// All ways between doors, by Floyd and Warshall.
pub struct Ways {
    pub doors: Vec<Door>,
    /// From before the first to before the second.
    way: Vec<Vec<f64>>,
}
impl Ways {
    #[must_use]
    pub fn of(p: &Playing) -> Ways {
        let mut doors = vec![];
        for i in 0.. {
            let mut d = Door::default();
            // SAFETY, here and below: `raw` is from playing_new and lives as long as `p`; what is written to has the shape that the shim knows.
            match unsafe { signs_door(p.raw, i, &mut d) } {
                0 => break,
                2 if d.usable != 0 => doors.push(d),
                _ => {}
            }
        }
        let n = doors.len();
        let mut way = vec![vec![f64::INFINITY; n]; n];
        for i in 0..n {
            for k in 0..n {
                if doors[i].behind == doors[k].room {
                    way[i][k] = price(&doors[i]) + far(doors[i].comes, doors[k].at);
                }
            }
            way[i][i] = 0.0;
        }
        for m in 0..n {
            for i in 0..n {
                for k in 0..n {
                    way[i][k] = way[i][k].min(way[i][m] + way[m][k]);
                }
            }
        }
        Ways { doors, way }
    }
    /// How far it is through each door of the room; without a way infinite.
    #[must_use]
    pub fn through(&self, room: i32, from: [f32; 3], to_room: i32, to: [f32; 3]) -> Vec<(Door, f64)> {
        let last = |k: usize| if self.doors[k].behind == to_room { price(&self.doors[k]) + far(self.doors[k].comes, to) } else { f64::INFINITY };
        let of = |i: usize| (0..self.doors.len()).map(|k| self.way[i][k] + last(k)).fold(f64::INFINITY, f64::min);
        (0..self.doors.len()).filter(|&i| self.doors[i].room == room).map(|i| (self.doors[i], far(from, self.doors[i].at) + of(i))).collect()
    }
    /// The doors through which it is nearest, and how far; none: it is here, or there is no way.
    #[must_use]
    pub fn best(&self, room: i32, from: [f32; 3], to_room: i32, to: [f32; 3]) -> (Vec<Door>, f64) {
        let all = self.through(room, from, to_room, to);
        let least = all.iter().map(|d| d.1).fold(f64::INFINITY, f64::min);
        if room == to_room && far(from, to) <= least || least.is_infinite() {
            return (vec![], if room == to_room { far(from, to) } else { f64::INFINITY });
        }
        // The engine counts with half as many digits.
        (all.into_iter().filter(|d| d.1 <= least * (1.0 + 1e-5) + 0.1).map(|d| d.0).collect(), least)
    }
}

impl Playing<'_> {
    /// The engine's first door from one place to another, and how far it takes the way to be.
    #[must_use]
    pub fn first_door(&self, room: i32, from: [f32; 3], to_room: i32, to: [f32; 3]) -> (i32, f32) {
        let mut way = 0.0;
        let door = unsafe { signs_first(self.raw, room, from.as_ptr(), to_room, to.as_ptr(), &mut way) };
        (door, way)
    }
    /// Flags of something placed (`PlacedState`), on and off.
    pub fn flags(&mut self, f: Form, on: i32, off: i32) {
        unsafe { signs_flags(self.raw, f, on, off) }
    }
    /// Only this quest runs and is followed, with one thing to do: the goal at this place. False: it has none there.
    pub fn only_goal(&mut self, quest: Form, i: i32) -> bool {
        unsafe { signs_goal(self.raw, quest, i, 1) != 0 }
    }
    /// The quest runs too, with this goal, and nobody has chosen it.
    pub fn also_goal(&mut self, quest: Form, i: i32) -> bool {
        unsafe { signs_goal(self.raw, quest, i, 0) != 0 }
    }
    /// A goal by its number, as a script shows it (1) or says that it is done (2). The next step hears of it.
    pub fn show_goal(&mut self, quest: Form, number: i32, state: i32) {
        unsafe { signs_show(self.raw, quest, number, state) }
    }
    pub fn quest_over(&mut self, quest: Form) {
        unsafe { signs_over(self.raw, quest) }
    }
    /// Clears `RUNNING` without marking the quest completed or failed, as `StopQuest` does.
    pub fn stop_quest(&mut self, quest: Form) {
        unsafe { signs_stop(self.raw, quest) }
    }
    /// A goal by its place: 1 shown, 3 done.
    pub fn goal_state(&mut self, quest: Form, i: i32, state: i32) {
        unsafe { signs_state(self.raw, quest, i, state) }
    }
    pub fn targets(&mut self, quest: Form, i: i32) -> Vec<Target> {
        (0..).map_while(|k| { let mut t = Target::default(); (unsafe { signs_target(self.raw, quest, i, k, &mut t) } != 0).then_some(t) }).collect()
    }
    /// Direction and kind of every mark for somebody who stands there; without a place: where the player is.
    pub fn marks(&mut self, from: Option<(i32, [f32; 3])>) -> Vec<(f32, i32)> {
        let mut out = [[0.0; 2]; 12];
        let (room, feet) = from.unwrap_or((-1, [0.0; 3]));
        let n = unsafe { signs_marks(self.raw, room, feet.as_ptr(), out.as_mut_ptr()) };
        out[..n as usize].iter().map(|m| (m[0], m[1] as i32)).collect()
    }
    /// The task that is followed; 0: none.
    #[must_use]
    pub fn followed(&self) -> Form {
        unsafe { signs_followed(self.raw) }
    }
    /// The note that is shown, as its kind, what it is about and its number; how many wait with it, and how many of them are shown together.
    #[must_use]
    pub fn note(&self) -> (Option<(i32, i32, f32)>, i32, i32) {
        let (mut kind, mut what, mut number, mut together) = (0, 0, 0.0, 0);
        let n = unsafe { signs_note(self.raw, &mut kind, &mut what, &mut number, &mut together) };
        ((n > 0).then_some((kind, what, number)), n, together)
    }
    pub fn follow(&mut self, quest: Form) {
        unsafe { signs_choose(self.raw, quest) }
    }
    /// Follows `quest` only if the current active quest is no longer open, as `play::follow` does when a script starts a quest.
    pub fn follow_if_none(&mut self, quest: Form) {
        unsafe { signs_keep(self.raw, quest) }
    }
    /// Sets script variable `which` of a placed thing's instance.
    pub fn set_own(&mut self, placed: Form, which: i32, val: f32) {
        unsafe { signs_set_own(self.raw, placed, which, val) }
    }
    /// Finds the form handle for a game form ID, or 0 if absent.
    #[must_use]
    pub fn form_of(&self, id: u32) -> Form {
        unsafe { signs_form_of(self.raw, id) }
    }
    /// Index of goal `number` in `quest`, or `None` if absent.
    #[must_use]
    pub fn goal_index(&self, quest: Form, number: i32) -> Option<i32> {
        let i = unsafe { signs_goal_index(self.raw, quest, number) };
        (i >= 0).then_some(i)
    }
    /// Target metadata for a placed object by form handle (independent of `hits_goal`).
    #[must_use]
    pub fn placed_target(&self, placed: Form) -> Option<Target> {
        let mut t = Target::default();
        (unsafe { signs_placed_target(self.raw, placed, &mut t) } != 0).then_some(t)
    }
}

/// Law 9.23 for one goal, seen from one place: every mark leads to one of its targets or to a door that is on the shortest way to one, exactly
/// one of them is the next thing to do, and there is none when nothing can be reached. How many marks there are.
pub fn right(p: &mut Playing, ways: &Ways, quest: Form, i: i32, room: i32, from: [f32; 3]) -> Result<usize, String> {
    let targets: Vec<Target> = p.targets(quest, i).into_iter().filter(|t| t.holds != 0 && t.room != NO_ROOM).collect();
    let marks = p.marks(Some((room, from)));
    let toward = |at: [f32; 3]| (at[1] - from[1]).atan2(at[0] - from[0]);
    let mut legal: Vec<(f32, f64)> = vec![];
    for t in &targets {
        let (doors, far) = ways.best(room, from, t.room, t.at);
        if far.is_finite() {
            if doors.is_empty() {
                legal.push((toward(t.at), far));
            }
            legal.extend(doors.iter().map(|d| (toward(d.middle), far)));
        }
    }
    let least = legal.iter().map(|l| l.1).fold(f64::INFINITY, f64::min);
    let same = |a: f32, b: f32| ((a - b + 9.424_778).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI).abs() < 1e-3;
    for (yaw, kind) in &marks {
        if !legal.iter().any(|l| same(l.0, *yaw) && (*kind != NEXT || l.1 <= least * (1.0 + 1e-5) + 0.1)) {
            return Err(format!("from {room} {from:.0?} a mark of kind {kind} at {yaw} of {marks:?}, right would be {legal:?} for {targets:?}"));
        }
    }
    let next = marks.iter().filter(|m| m.1 == NEXT).count();
    if next != usize::from(!legal.is_empty()) || legal.is_empty() != marks.is_empty() {
        return Err(format!("from {room} {from:.0?} {marks:?}, right would be {legal:?} for {targets:?}"));
    }
    Ok(marks.len())
}

/// Who goes through the door that is marked is nearer to the goal, in the ways found here.
pub fn nearer(p: &Playing, ways: &Ways, room: i32, from: [f32; 3], t: &Target) -> Result<(), String> {
    let (form, _) = p.first_door(room, from, t.room, t.at);
    let (_, before) = ways.best(room, from, t.room, t.at);
    let Some(d) = ways.doors.iter().find(|d| d.form == form) else {
        return if room == t.room || before.is_infinite() { Ok(()) } else { Err(format!("no door from {room} {from:.0?} to {t:?}")) };
    };
    let (_, after) = ways.best(d.behind, d.comes, t.room, t.at);
    if d.room == room && after < before { Ok(()) } else { Err(format!("{:08x} leads away: {after} after {before}", p.id(form))) }
}

/// All goals of the quests from every place where something stands, on the whole disc, one after the other. Marks, places, goals.
pub fn everywhere(p: &mut Playing, quests: &[Form], spots: &[(i32, [f32; 3])]) -> Result<[usize; 3], String> {
    let mut n = [0; 3];
    let ways = Ways::of(p);
    for &q in quests {
        for i in 0.. {
            if !p.only_goal(q, i) {
                break;
            }
            n[2] += 1;
            let targets = p.targets(q, i);
            for (room, at) in spots {
                n[0] += right(p, &ways, q, i, *room, *at).map_err(|e| format!("quest {:08x}, goal {i}: {e}", p.id(q.into())))?;
                n[1] += 1;
                for t in targets.iter().filter(|t| t.holds != 0 && t.room != NO_ROOM) {
                    nearer(p, &ways, *room, *at, t)?;
                }
            }
            // Law 9.42: a quest stopped by StopQuest (flags = 0) with a displayed undone goal stays followed even while another quest runs.
            if let Some(&other) = quests.iter().find(|&&o| o != q) {
                p.also_goal(other, 0);
            }
            p.stop_quest(q);
            if p.followed() != q {
                return Err(format!("quest {:08x}, goal {i}: stopped while open, followed {:08x} instead", p.id(q.into()), p.id(p.followed().into())));
            }
            if let Some(&(room, at)) = spots.first() {
                right(p, &ways, q, i, room, at).map_err(|e| format!("quest {:08x}, goal {i} (stopped): {e}", p.id(q.into())))?;
            }
        }
    }
    Ok(n)
}

/// Checks a targetless `ON_HIT`/`ON_HIT_WITH` goal against an explicit external list of placed IDs (never calling a duplicate parser).
/// Returns `[marks_checked, looks_checked]` across `spots`, plus verifies marks drop as objects are marked hit (`var 0 = 1`).
pub fn check_hit_goal(p: &mut Playing, ways: &Ways, quest_id: u32, goal_number: i32, enable_id: u32, expected_ids: &[u32], spots: &[(i32, [f32; 3])]) -> Result<[usize; 2], String> {
    let quest = p.form_of(quest_id);
    let enable = p.form_of(enable_id);
    let Some(goal_i) = (quest != 0).then(|| p.goal_index(quest, goal_number)).flatten() else {
        return Ok([0, 0]);
    };
    let expected: Vec<Form> = expected_ids.iter().map(|&id| p.form_of(id)).collect();
    if enable == 0 || expected.contains(&0) {
        return Err(format!("missing enable/target form for {quest_id:08x} goal {goal_number}"));
    }
    let check_marks = |p: &mut Playing, from: (i32, [f32; 3]), targets: &[Target]| -> Result<usize, String> {
        let marks = p.marks(Some(from));
        let toward = |at: [f32; 3]| (at[1] - from.1[1]).atan2(at[0] - from.1[0]);
        let mut legal: Vec<(f32, f64)> = vec![];
        let mut distinct: Vec<i32> = vec![];
        for t in targets {
            let (doors, far) = ways.best(from.0, from.1, t.room, t.at);
            if far.is_finite() {
                if doors.is_empty() {
                    legal.push((toward(t.at), far));
                    if !distinct.contains(&t.form) { distinct.push(t.form); }
                }
                for d in &doors {
                    legal.push((toward(d.middle), far));
                    if !distinct.contains(&d.form) { distinct.push(d.form); }
                }
            }
        }
        let least = legal.iter().map(|l| l.1).fold(f64::INFINITY, f64::min);
        let same = |a: f32, b: f32| ((a - b + 9.424_778).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI).abs() < 1e-3;
        for (yaw, kind) in &marks {
            if !legal.iter().any(|l| same(l.0, *yaw) && (*kind != NEXT || l.1 <= least * (1.0 + 1e-5) + 0.1)) {
                return Err(format!("from {} {:.0?} mark ({yaw}, {kind}) not in {legal:?}", from.0, from.1));
            }
        }
        let next = marks.iter().filter(|m| m.1 == NEXT).count();
        if next != usize::from(!legal.is_empty()) || marks.len() > distinct.len().min(12) || (legal.is_empty() != marks.is_empty()) || (marks.len() < targets.len().min(12) && distinct.len() == targets.len()) {
            return Err(format!("from {} {:.0?} got {} marks ({next} next), distinct {} (targets {})", from.0, from.1, marks.len(), distinct.len(), targets.len()));
        }
        Ok(marks.len())
    };
    p.only_goal(quest, goal_i);
    p.flags(enable, 0, 1);
    let mut n = [0; 2];
    let all_targets: Vec<Target> = expected.iter().filter_map(|&f| p.placed_target(f)).filter(|t| t.holds != 0 && t.room != NO_ROOM).collect();
    if all_targets.len() != expected.len() {
        return Err(format!("expected {} visible targets, got {}", expected.len(), all_targets.len()));
    }
    for &spot in spots {
        n[0] += check_marks(p, spot, &all_targets)?;
        n[1] += 1;
    }
    if let Some(&spot) = spots.first() {
        let mut active = all_targets;
        for hit in 0..expected.len().min(2) {
            p.set_own(expected[hit], 0, 1.0);
            active.remove(0);
            n[0] += check_marks(p, spot, &active)?;
            n[1] += 1;
        }
        for &f in &expected {
            p.set_own(f, 0, 0.0);
        }
    }
    p.flags(enable, 1, 0);
    Ok(n)
}

/// Where everything stands that the story knows, with the number of its room.
#[must_use]
pub fn spots(p: &Playing) -> Vec<(i32, [f32; 3])> {
    (0..).map_while(|i| { let (mut room, mut at) = (0, [0.0; 3]); (unsafe { signs_spot(p.raw, i, &mut room, at.as_mut_ptr()) } != 0).then_some((room, at)) }).filter(|s| s.0 != NO_ROOM).collect()
}
