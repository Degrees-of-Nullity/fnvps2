//! What is in a file: how many of each kind, how large, and what the copies and the whole sectors cost.

use crate::check::{Bytes, Read};
use crate::{KINDS, SECTOR};
use std::collections::{BTreeSet, HashMap};
use std::fmt::Write;

fn mib(bytes: u64) -> f64 {
    bytes as f64 / 1_048_576.0
}

/// Half of all, one in twenty, and the most.
fn three(mut v: Vec<u64>) -> [u64; 3] {
    v.sort_unstable();
    let at = |p: usize| v.get((v.len().max(1) - 1) * p / 100).copied().unwrap_or(0);
    [at(50), at(95), at(100)]
}

pub fn show(file: &Bytes) -> Result<String, String> {
    let r = Read::new(file)?;
    let size = file.as_ref().len() as u64;
    let mut w = String::new();
    let mut say = |s: String| writeln!(w, "{s}").expect("into memory");
    let side = |at: usize| f32::from_bits(r.word(at));
    say(format!("{:.1} MiB; places of {} ({} x {} from {} {}), cells of {} ({} x {}), a store of {:.1} MiB, the unit buffer {} KiB", mib(size), side(12), r.word(32), r.word(36), r.word(24) as i32, r.word(28) as i32, side(16), r.word(48), r.word(52), mib(r.word(56).into()), r.word(60) / 1024));
    let (index, units, copies, models, blocks) = (u64::from(r.word(8)), r.units.len(), r.copies.len(), r.word(80), r.word(88));
    say(format!("index, always in memory: {} KiB: {units} units {} KiB, {copies} copies {} KiB, {models} models {} KiB, {blocks} blocks of places {} KiB, cells {} KiB; {} things", index / 1024, units * 32 / 1024, copies * 8 / 1024, models * 32 / 1024, blocks * 16 / 1024, r.word(48) * r.word(52) * 4 / 1024, r.word(100)));
    say(format!("{:<9} {:>8} {:>9} {:>10} {:>10} {:>8} {:>10}   the largest in memory", "", "units", "packed", "in memory", "once", "sectors", "all copies"));
    let mut sum = [0u64; 4];
    for (k, name) in KINDS.iter().enumerate() {
        let of: Vec<_> = r.units.iter().filter(|u| usize::from(u.kind) == k).collect();
        let Some(most) = of.iter().max_by_key(|u| u.memory()) else { continue };
        let disc = |u: &&&crate::check::Unit| if u.made { 0 } else { u64::from(r.copies[u.first as usize].1) };
        let whole = |u: &&&crate::check::Unit| disc(u).next_multiple_of(SECTOR as u64);
        let row = [of.iter().map(|u| u64::from(u.memory())).sum(), of.iter().map(|u| disc(&u)).sum(), of.iter().map(|u| whole(&u)).sum(), of.iter().map(|u| whole(&u) * u64::from(u.copies)).sum::<u64>()];
        sum.iter_mut().zip(row).for_each(|(s, v)| *s += v);
        let n = row.map(mib);
        say(format!("{name:<9} {:>8} {:>9} {:>10.2} {:>10.2} {:>8.2} {:>10.2}   {} (key {:x}, level {})", of.len(), of.iter().filter(|u| u.packed).count(), n[0], n[1], n[2], n[3], most.memory(), most.key, most.level));
    }
    let n = sum.map(mib);
    say(format!("{:<9} {units:>8} {:>9} {:>10.2} {:>10.2} {:>8.2} {:>10.2}", "together", r.units.iter().filter(|u| u.packed).count(), n[0], n[1], n[2], n[3]));
    say(format!("copies beyond the first take {:.2} MiB, the ends of sectors {:.2} MiB in all; a unit lies {:.2} times on the disc, at most {}", n[3] - n[2], n[3] - mib(r.units.iter().filter(|u| !u.made).map(|u| u64::from(r.copies[u.first as usize].1) * u64::from(u.copies)).sum()), copies as f64 / units.max(1) as f64, r.units.iter().map(|u| u.copies).max().unwrap_or(0)));

    let lists: Vec<u64> = r.units.iter().filter(|u| u.kind == 6).map(|u| u.ram.into()).collect();
    say(format!("all {} lists unpacked: {} bytes ({:.2} MiB), the largest {}", lists.len(), lists.iter().sum::<u64>(), mib(lists.iter().sum()), lists.iter().max().unwrap_or(&0)));
    let mut places = HashMap::new();
    for i in (0..units as u32).filter(|&i| r.units[i as usize].kind == 6) {
        let p = r.payload(i, 0)?;
        r.unit(i, &p)?;
        places.extend(Read::entries(&p).into_iter().map(|e| (e.square, e)));
    }
    let all = |of: &dyn Fn(&crate::check::Entry) -> u64| three(places.values().map(of).collect());
    let memory = |units: &mut dyn Iterator<Item = u32>| units.map(|u| u64::from(r.units[u as usize].memory())).sum::<u64>();
    let with = |e: &crate::check::Entry| e.units.iter().flat_map(|&u| [u, r.root(u)]).collect::<BTreeSet<_>>();
    let nine = |e: &crate::check::Entry| {
        let around = (-1..=1).flat_map(|y| (-1..=1).map(move |x| (e.square.0 + x, e.square.1 + y)));
        around.filter_map(|q| places.get(&q)).flat_map(with).collect::<BTreeSet<_>>()
    };
    say(format!("{} places with a list; of one: half have less than, one in twenty more than, the most", places.len()));
    for (name, v) in [("things or shapes to draw", all(&|e| e.count as u64)), ("units", all(&|e| e.units.len() as u64)), ("units with the coarsest of each", all(&|e| with(e).len() as u64)), ("the same of nine places", all(&|e| nine(e).len() as u64)), ("KiB in memory", all(&|e| memory(&mut e.units.iter().copied()) / 1024)), ("KiB with the coarsest of each", all(&|e| memory(&mut with(e).into_iter()) / 1024)), ("KiB of nine places", all(&|e| memory(&mut nine(e).into_iter()) / 1024))] {
        say(format!("  {name:<32} {:>7} {:>7} {:>7}", v[0], v[1], v[2]));
    }
    let patch = |u: u32| Some(&r.units[u as usize]).filter(|u| u.kind == 3).map(|u| (u.key >> 8) as u8);
    for (what, k) in [("near", crate::ground::NEAR), ("far", crate::ground::FAR)] {
        let named = all(&|e| e.units.iter().filter(|u| patch(**u) == Some(k)).count() as u64);
        let disc = three((0..units as u32).filter(|&u| patch(u) == Some(k)).map(|u| r.copies[r.units[u as usize].first as usize].1.into()).collect());
        say(format!("  {:<32} {:>7} {:>7} {:>7}   on the disc {} {} {} bytes", format!("cells of ground {what}"), named[0], named[1], named[2], disc[0], disc[1], disc[2]));
    }
    let made = all(&|e| e.units.iter().filter(|&&u| r.units[u as usize].made).count() as u64);
    say(format!("  {:<32} {:>7} {:>7} {:>7}", "patches of ground, to be made", made[0], made[1], made[2]));
    let tables = tables(&r, places.values())?;
    for (k, name) in ["cards to draw", "batches of the parts to draw", "batches of the ground"].iter().enumerate() {
        let v = three(tables.iter().map(|t| t[k]).collect());
        say(format!("  {name:<32} {:>7} {:>7} {:>7}", v[0], v[1], v[2]));
    }
    Ok(w)
}

/// What the tables of a console have to hold for each place: cards, batches of the parts that are drawn, and batches of its ground.
fn tables<'e>(r: &Read, places: impl Iterator<Item = &'e crate::check::Entry>) -> Result<Vec<[u64; 3]>, String> {
    let real = |at: usize| f64::from(f32::from_bits(r.word(at)));
    let word = |p: &Bytes, at: usize| u32::from_le_bytes(p.as_ref()[at..at + 4].try_into().expect("four bytes"));
    let mut models: HashMap<u32, HashMap<u32, u32>> = HashMap::new();
    // Of a shape the batches of each of its parts, of ground all of them.
    let mut batches: HashMap<u32, Vec<u32>> = HashMap::new();
    let mut out = vec![];
    for e in places {
        let [x, y] = [e.square.0, e.square.1].map(|v| (f64::from(v) * real(12) / real(16)).floor() as i32);
        let cell = r.word((r.word(96) as i32 + 4 * ((y - r.word(44) as i32) * r.word(48) as i32 + x - r.word(40) as i32)) as usize);
        if !models.contains_key(&cell) && e.count > 0 {
            let p = r.payload(cell, 0)?;
            models.insert(cell, (0..word(&p, 12) as usize).map(|i| (word(&p, 24 + 32 * i), word(&p, 28 + 32 * i))).collect());
        }
        let mut of = [0; 3];
        for (thing, shape, level, mask) in e.drawn().ok_or(format!("the uses of the place {:?} do not end where they should", e.square))? {
            if level == 15 {
                of[0] += 1;
                continue;
            }
            let model = models[&cell].get(&thing).ok_or(format!("the place {:?} draws {thing:08x}, which is not in its cell", e.square))?;
            let at = r.find(0, model << 8 | u32::from(shape), level).ok_or("a use of a shape that is not there")?;
            if let std::collections::hash_map::Entry::Vacant(new) = batches.entry(at) {
                let p = r.payload(at, 0)?;
                new.insert((0..word(&p, 8) as usize).map(|g| word(&p, 36 + 32 * g)).collect());
            }
            of[1] += batches[&at].iter().enumerate().filter(|b| mask >> b.0 & 1 == 1).map(|b| u64::from(*b.1)).sum::<u64>();
        }
        for &at in e.units.iter().filter(|&&u| r.units[u as usize].made) {
            if let std::collections::hash_map::Entry::Vacant(new) = batches.entry(at) {
                new.insert(vec![word(&r.payload(at, 0)?, 16)]);
            }
            of[2] += u64::from(batches[&at][0]);
        }
        out.push(of);
    }
    Ok(out)
}
