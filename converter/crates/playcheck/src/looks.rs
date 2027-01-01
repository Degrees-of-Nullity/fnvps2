//! Law 9.26: what is under the cross. From places where one can stand before each thing of a disc, what the engine names is held against the boxes of
//! things, whose distance from the look is found here by walking along it in small steps.

use crate::playing::{Files, Input, Playing, Raw};
use std::collections::BTreeMap;
use std::ffi::{c_char, c_int, CStr};
use story::Form;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default)]
pub struct Thing {
    pub form: i32,
    pub kind: i32,
    pub room: i32,
    seen: i32,
    pub middle: [f32; 3],
    pub axis: [[f32; 3]; 3],
    pub half: [f32; 3],
}
extern "C" {
    fn looks_box(p: *const Raw, i: c_int, out: *mut Thing) -> c_int;
    fn looks_ready(p: *const Raw, room: c_int) -> c_int;
    fn looks_stand(p: *const Raw, feet: *mut f32, head: *mut f32, way: *mut f32);
    fn looks_at(p: *mut Raw, yaw: f32, pitch: f32) -> Form;
    fn looks_fights(p: *mut Raw, who: Form, on: c_int);
    fn looks_free(p: *const Raw, from: *const f32, to: *const f32, spare: f32) -> c_int;
    fn looks_word(p: *mut Raw, f: Form) -> *const c_char;
    fn looks_useless(p: *const Raw, f: Form) -> i32;
    fn tries_go(p: *mut Raw, f: Form) -> c_int;
    fn tries_spot(p: *mut Raw, f: Form, n: c_int) -> c_int;
}
/// How far one reaches, from the head to what is touched.
const REACH: f32 = 180.0;

fn dot(a: [f32; 3], b: [f32; 3]) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
impl Thing {
    /// The point of its box that is nearest to `p`, and how far that is.
    #[must_use]
    pub fn nearest(&self, p: [f32; 3]) -> ([f32; 3], f32) {
        let to = std::array::from_fn(|k| p[k] - self.middle[k]);
        let own: [f32; 3] = std::array::from_fn(|k| dot(to, self.axis[k]).clamp(-self.half[k], self.half[k]));
        let at: [f32; 3] = std::array::from_fn(|k| self.middle[k] + (0..3).map(|a| own[a] * self.axis[a][k]).sum::<f32>());
        let d = std::array::from_fn(|k| p[k] - at[k]);
        (at, dot(d, d).sqrt())
    }
    /// How far a look passes it within reach, and where it comes nearest first. At most 0.5 too much.
    #[must_use]
    pub fn beside(&self, eye: [f32; 3], ahead: [f32; 3]) -> ([f32; 3], f32) {
        let at = |k: usize| self.nearest(std::array::from_fn(|i| eye[i] + ahead[i] * k as f32 * 0.5));
        (0..=360).map(at).fold(([0.0; 3], f32::INFINITY), |a, b| if b.1 < a.1 - 1e-3 { b } else { a })
    }
}

impl Playing<'_> {
    /// What can be touched as the story stands.
    #[must_use]
    pub fn touchable(&self) -> Vec<Thing> {
        let mut all = vec![];
        for i in 0.. {
            let mut t = Thing::default();
            // SAFETY, here and below: `raw` is from playing_new and lives as long as `p`; what is written to has the shape that the shim knows.
            match unsafe { looks_box(self.raw, i, &mut t) } {
                0 => break,
                2 => all.push(t),
                _ => {}
            }
        }
        all
    }
    /// What is under the cross for who looks there. The game stands still.
    pub fn named(&mut self, yaw: f32, pitch: f32) -> i32 {
        i32::from(unsafe { looks_at(self.raw, yaw, pitch) })
    }
    /// The second line of its label.
    pub fn word_for(&mut self, f: Form) -> String {
        unsafe { CStr::from_ptr(looks_word(self.raw, f)) }.to_string_lossy().into_owned()
    }
    /// Whether CROSS does nothing with it, so that no button stands before the words.
    #[must_use]
    pub fn useless(&self, f: Form) -> bool {
        unsafe { looks_useless(self.raw, f) != 0 }
    }
    /// Whether somebody has the player for an enemy.
    pub fn fights_me(&mut self, who: Form, on: bool) {
        unsafe { looks_fights(self.raw, who, on.into()) }
    }
    #[must_use]
    pub fn free(&self, from: [f32; 3], to: [f32; 3], spare: f32) -> bool {
        unsafe { looks_free(self.raw, from.as_ptr(), to.as_ptr(), spare) != 0 }
    }
    /// The head, and yaw and pitch.
    #[must_use]
    pub fn looks_from(&self) -> ([f32; 3], [f32; 2]) {
        let (mut feet, mut head, mut way) = ([0.0; 3], [0.0; 3], [0.0; 2]);
        unsafe { looks_stand(self.raw, feet.as_mut_ptr(), head.as_mut_ptr(), way.as_mut_ptr()) };
        (head, way)
    }
    /// Before the thing, looking at its middle: the n-th place around it. None: there are no more; false: not at this one.
    pub fn stand_before(&mut self, f: Form, n: i32) -> Option<bool> {
        match unsafe { tries_spot(self.raw, f, n) } { -1 => None, n => Some(n != 0) }
    }
}

#[must_use]
pub fn ahead(yaw: f32, pitch: f32) -> [f32; 3] {
    [yaw.cos() * pitch.cos(), yaw.sin() * pitch.cos(), pitch.sin()]
}

/// What was found for one kind of thing.
#[derive(Clone, Copy, Debug, Default)]
pub struct Count {
    pub things: usize,
    /// Those before which one can stand; of them named by a look at their middle, and with a level look.
    pub before: usize,
    pub middle: usize,
    pub level: usize,
    /// The same by places.
    pub places: usize,
    pub places_middle: usize,
    pub places_level: usize,
}
#[derive(Clone, Debug, Default)]
pub struct Looks {
    pub kinds: BTreeMap<i32, Count>,
    /// Looks by chance, those that named something, and of these: what is more than 20 units beside the look, or 80 for what is only below it; what is behind a wall.
    pub looks: usize,
    pub named: usize,
    pub beside: usize,
    pub walled: usize,
    /// The look goes through the box of something, nothing is in the way, and nothing is named.
    pub missed: usize,
    pub wrong: Vec<String>,
    /// Things that no look at their middle names, with what was named instead.
    pub unseen: Vec<(i32, String)>,
}

/// From up to eight places before each thing, after the list of errands was done.
pub fn looks(files: &Files, list: &[u8], only: impl Fn(&Thing) -> bool) -> Result<Looks, String> {
    let mut out = Looks::default();
    let mut p = Playing::new(files, list, None);
    let mut seed = 0x9e37_79b9_u32;
    let mut chance = |wide: f32| {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        (seed as f32 / u32::MAX as f32 - 0.5) * wide
    };
    let idle = Input::default();
    p.step(Some(&idle), 1.0 / 30.0)?;
    while p.state().errand < list.len() as i32 / 12 {
        if p.step(None, 1.0 / 30.0)?.failed != 0 {
            return Err("an errand was not done".into());
        }
    }
    let mut all = p.touchable();
    all.sort_by_key(|t| t.room);
    for t in all.iter().filter(|t| only(t)) {
        let form = t.form as Form;
        if unsafe { tries_go(p.raw, form) } == 0 {
            continue;
        }
        for _ in 0..200 {
            p.step(Some(&idle), 1.0 / 30.0)?;
            if unsafe { looks_ready(p.raw, t.room) } != 0 {
                break;
            }
        }
        p.step(Some(&idle), 1.0 / 30.0)?;
        // As it stands now: scripts may have moved something.
        let here: Vec<Thing> = p.touchable().into_iter().filter(|o| o.room == t.room).collect();
        let Some(t) = here.iter().find(|o| o.form == t.form) else { continue };
        let c = out.kinds.entry(t.kind).or_default();
        c.things += 1;
        let (mut stood, mut middle, mut level) = (0, false, false);
        for n in 0.. {
            match p.stand_before(form, n) {
                None => break,
                Some(false) => continue,
                Some(true) => stood += 1,
            }
            let (head, [yaw, pitch]) = p.looks_from();
            let (at_it, over_it) = (p.named(yaw, pitch) == t.form, p.named(yaw, 0.0) == t.form);
            if !at_it && !middle && out.unseen.len() < 2000 {
                let other = p.named(yaw, pitch);
                let at = t.beside(head, ahead(yaw, pitch)).0;
                let behind = (0..40).find(|&k| p.free(head, at, k as f32)).unwrap_or(40);
                out.unseen.push((t.form, format!("{:08x} kind {} looked at from {head:.0?}: {:08x}, the wall is {behind} before it, size {:.0}", p.id(t.form), t.kind, p.id(other), t.half.iter().map(|v| v * v).sum::<f32>().sqrt())));
            }
            (middle, level) = (middle | at_it, level | over_it);
            c.places += 1;
            c.places_middle += usize::from(at_it);
            c.places_level += usize::from(over_it);
            for _ in 0..6 {
                let (yaw, pitch) = (yaw + chance(2.0), (pitch * 0.5 + chance(1.2)).clamp(-1.4, 1.4));
                let (f, way) = (p.named(yaw, pitch), ahead(yaw, pitch));
                let head = p.looks_from().0; // the eyes lie before the neck
                out.looks += 1;
                if let Some(o) = here.iter().find(|o| o.form == f) {
                    let (at, off) = o.beside(head, way);
                    let below = o.middle[2] < head[2] + way[2] * 60.0;
                    out.named += 1;
                    out.beside += usize::from(off > if below { 81.0 } else { 20.0 });
                    let wall = !p.free(head, at, 8.0) && !p.free(head, o.nearest(head).0, 8.0) && !p.free(head, o.middle, 8.0);
                    out.walled += usize::from(wall);
                    if (wall || off > 81.0) && out.wrong.len() < 40 {
                        out.wrong.push(format!("{:08x} kind {} is {off:.0} beside the look{}, from {head:.0?} yaw {yaw:.2} pitch {pitch:.2} in {}", p.id(o.form), o.kind, if wall { ", behind a wall" } else { "" }, t.room));
                    }
                } else if f == 0 {
                    let through = here.iter().find(|o| { let (at, off) = o.beside(head, way); off < 0.3 && (0..3).map(|k| (at[k] - head[k]).powi(2)).sum::<f32>().sqrt() < REACH - 2.0 && p.free(head, at, 3.0) });
                    if let Some(o) = through {
                        out.missed += 1;
                        if out.wrong.len() < 40 {
                            out.wrong.push(format!("{:08x} kind {} is under the cross and is not named, from {head:.0?} yaw {yaw:.2} pitch {pitch:.2} in {}", p.id(o.form), o.kind, t.room));
                        }
                    }
                }
            }
            if stood == 8 {
                break;
            }
        }
        c.before += usize::from(stood > 0);
        c.middle += usize::from(middle);
        if middle {
            out.unseen.retain(|u| u.0 != t.form);
        }
        c.level += usize::from(level);
    }
    Ok(out)
}

/// The numbers, a line each.
#[must_use]
pub fn table(l: &Looks) -> Vec<String> {
    let name = |k: &i32| ["", "", "", "", "doors", "items", "chests", "devices", "seats"].get(*k as usize).copied().unwrap_or("?");
    let mut out = vec!["| Kind | There | One can stand before | Named: at the middle | with a level look | Places | at the middle | level |\n|---|---|---|---|---|---|---|---|".to_string()];
    out.extend(l.kinds.iter().map(|(k, c)| format!("| {} | {} | {} | {} | {} | {} | {} | {} |", name(k), c.things, c.before, c.middle, c.level, c.places, c.places_middle, c.places_level)));
    let sum = |f: fn(&Count) -> usize| l.kinds.values().map(f).sum::<usize>();
    out.push(format!("| all | {} | {} | {} | {} | {} | {} | {} |", sum(|c| c.things), sum(|c| c.before), sum(|c| c.middle), sum(|c| c.level), sum(|c| c.places), sum(|c| c.places_middle), sum(|c| c.places_level)));
    out.push(format!("{} looks by chance named {}; {} of these are far beside the cross, {} behind a wall; {} times nothing was named with something under the cross", l.looks, l.named, l.beside, l.walled, l.missed));
    out
}
