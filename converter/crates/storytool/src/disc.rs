//! What a story file knows only after a whole conversion, taken from one that was made so.

use std::collections::HashMap;
use story::*;

/// A table of a file that has passed the engine's check, by its place in `story::Table`.
fn table<T: Plain>(f: &[u8], t: usize) -> Vec<T> {
    table_of(f, t, std::mem::size_of::<T>())
}
/// The same when its entries were shorter, `size` bytes: what came later is 0.
fn table_of<T: Plain>(f: &[u8], t: usize, size: usize) -> Vec<T> {
    let word = |at: usize| u32::from_le_bytes(f[at..at + 4].try_into().expect("four bytes")) as usize;
    let (at, n, whole) = (word(16 + 8 * t), word(20 + 8 * t), std::mem::size_of::<T>());
    let read = |c: &[u8]| {
        let mut all = c.to_vec();
        all.resize(whole, 0);
        // SAFETY: `Plain` types are numbers without gaps, so any bytes are one; there are as many.
        unsafe { std::ptr::read_unaligned(all.as_ptr().cast()) }
    };
    f[at..at + n * size].chunks(size).map(read).collect()
}

/// Everything goes by the forms' own numbers. What the old file did not have is not on that disc: it has no model, body or recording.
pub fn numbers(new: &mut Story, old: &[u8]) {
    let forms: Vec<FormEntry> = table(old, 4);
    let id = |f: Form| forms[f as usize].id;
    let ids: Vec<u32> = new.forms.iter().map(|f| f.id).collect();
    let mine = |f: Form| ids[f as usize];
    let (persons, placed, responses): (Vec<Person>, Vec<Placed>, Vec<Response>) = (table(old, 18), table(old, 22), table(old, 16));

    let rooms: HashMap<u32, u16> = table::<Place>(old, 21).iter().map(|p| (id(p.form), p.room)).collect();
    new.places.iter_mut().for_each(|p| p.room = rooms.get(&mine(p.form)).copied().unwrap_or(NO_ROOM));
    let parts: HashMap<u32, u16> = table_of::<Weapon>(old, 38, if old[4] < 15 { 32 } else { 36 }).iter().map(|w| (id(w.item), w.part)).collect();
    new.weapons.iter_mut().for_each(|w| w.part = parts.get(&mine(w.item)).copied().unwrap_or(NO_BODY));

    let things: HashMap<u32, &Placed> = placed.iter().map(|p| (id(p.form), p)).collect();
    new.persons.iter_mut().for_each(|p| p.body = NO_BODY);
    for p in &mut new.placed {
        let Some(was) = things.get(&mine(p.form)) else { continue };
        p.model = was.model;
        p.flags |= was.flags & LOOSE;
        let (now, then) = (new.forms[p.base as usize], forms[was.base as usize]);
        if now.kind == Kind::Person as u8 && then.kind == now.kind {
            new.persons[now.index as usize].body = persons[then.index as usize].body;
        }
    }

    let voiced: Vec<Voiced> = table(old, 17);
    let mut clips = HashMap::new();
    for l in table::<Line>(old, 15) {
        for i in 0..u16::from(l.responses) {
            let r = responses[(l.first_response + i) as usize];
            clips.extend(voiced[r.first_voice as usize..(r.first_voice + r.voices) as usize].iter().map(|v| ((id(l.form), i, id(v.voice)), v.clip)));
        }
    }
    for l in &new.lines {
        for i in 0..u16::from(l.responses) {
            let r = new.responses[(l.first_response + i) as usize];
            for v in &mut new.voiced[r.first_voice as usize..(r.first_voice + r.voices) as usize] {
                v.clip = clips.get(&(mine(l.form), i, mine(v.voice))).copied().unwrap_or(NO_CLIP);
            }
        }
    }
}
