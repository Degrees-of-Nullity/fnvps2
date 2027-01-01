//! What each place draws takes long to find out (a third of a second a place on one processor), so it is kept: a folder with a file for each region of
//! 32 x 32 places. The book of `outdoors shared map` cannot stand for it: it has the sizes of the units and their numbers, not which things a place
//! draws, how fine, and which parts.

use outdoors::pieces::shared::give::{Given, Listed, Named};
use outdoors::pieces::shared::PLACE;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};

/// Places along a side of a region, for the files of a book as for the copies on the disc.
pub const REGION: i32 = 32;

pub struct Book {
    pub dir: PathBuf,
    /// From how many eyes a place is seen, and for how many triangles in the heaviest look.
    pub eyes: u32,
    pub budget: f32,
    /// What it is a book of (`key`).
    pub key: u32,
}

/// A number for what is left out of the land and what can be taken from it: a book made with others is not this one.
#[must_use]
pub fn key(without: &BTreeSet<u32>, loose: &BTreeSet<u32>) -> u32 {
    let all = without.iter().chain(&[u32::MAX]).chain(loose).flat_map(|n| n.to_le_bytes());
    all.fold(0x811c_9dc5, |k, b| (k ^ u32::from(b)).wrapping_mul(0x0100_0193))
}

type Known = BTreeMap<(i32, i32), Option<Listed>>;

#[must_use]
pub fn region((x, y): (i32, i32)) -> (i32, i32) {
    (x.div_euclid(REGION), y.div_euclid(REGION))
}

impl Book {
    fn head(&self) -> Vec<u8> {
        let mut w = b"BOOK".to_vec();
        w.extend([self.key & !0xff | 3, self.eyes, self.budget.to_bits(), PLACE.to_bits()].iter().flat_map(|v: &u32| v.to_le_bytes()));
        w
    }

    /// What a file of the book says: nothing when there is none, and nothing when it is damaged, so that it is found out again. The PC can go off while
    /// the disk still writes; then a file can have its name already and not yet its bytes. A whole file of another book is refused: it may still be wanted.
    fn kept<T: Default>(&self, file: &Path, read: impl Fn(&[u8], &[u8]) -> Result<T, String>, say: &(dyn Fn(String) + Sync)) -> Result<T, String> {
        if !file.exists() { return Ok(T::default()) }
        let (d, head) = (std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?, self.head());
        read(&d, &head).or_else(|e| {
            if d.len() >= head.len() && d.starts_with(&head[..4]) && !d.starts_with(&head) { return Err(format!("{}: {e}", file.display())) }
            say(format!("{} is damaged ({e}) and is made again", file.display()));
            Ok(T::default())
        })
    }

    /// The lists of these places, those where nobody can stand left out. What the book has not yet is found out and kept.
    pub fn lists(&self, given: &Given, squares: &[(i32, i32)], say: &(dyn Fn(String) + Sync)) -> Result<Vec<Listed>, String> {
        std::fs::create_dir_all(&self.dir).map_err(|e| e.to_string())?;
        let mut regions: BTreeMap<(i32, i32), Vec<(i32, i32)>> = BTreeMap::new();
        squares.iter().for_each(|q| regions.entry(region(*q)).or_default().push(*q));
        let mut out = vec![];
        let of = |r: &(i32, i32), what: &str| self.dir.join(format!("{}_{}.{what}", r.0, r.1));
        // First how often the rings of each place have to come nearer for itself. Then a place has no more than one less than those beside it: so what
        // changes is alike for places beside each other, and none is over its budget for that.
        let mut pulls: BTreeMap<(i32, i32), u8> = BTreeMap::new();
        let mut fresh: BTreeMap<(i32, i32), Option<Listed>> = BTreeMap::new();
        for (r, squares) in &regions {
            let file = of(r, "pulls");
            let mut known: BTreeMap<(i32, i32), u8> = self.kept(&file, pulls_of, say)?;
            let missing: Vec<_> = squares.iter().copied().filter(|q| !known.contains_key(q)).collect();
            if !missing.is_empty() {
                let begun = std::time::Instant::now();
                fresh.par_extend(missing.par_iter().map(|&q| (q, given.list(q, self.eyes as usize, self.budget, None))));
                known.extend(missing.iter().map(|q| (*q, fresh[q].as_ref().map_or(0, |l| l.pull))));
                let bytes = known.iter().flat_map(|(q, p)| [q.0.to_le_bytes(), q.1.to_le_bytes(), u32::from(*p).to_le_bytes()].concat());
                keep(&file, &self.head().into_iter().chain(bytes).collect::<Vec<_>>())?;
                say(format!("region {} {}: how much {} places are over their budget, in {:.0} s", r.0, r.1, missing.len(), begun.elapsed().as_secs_f32()));
            }
            pulls.extend(known);
        }
        let own = pulls.values().filter(|p| **p > 0).count();
        smooth(&mut pulls);
        say(format!("{own} places of {} are over their budget with the rings where they are, {} have them nearer with those beside them; the most {} times", pulls.len(), pulls.values().filter(|p| **p > 0).count(), pulls.values().max().unwrap_or(&0)));
        for (r, squares) in regions {
            let file = of(&r, "places");
            let mut known = self.kept(&file, read, say)?;
            let missing: Vec<_> = squares.iter().copied().filter(|q| known.get(q).is_none_or(|l| l.as_ref().is_some_and(|l| l.pull != pulls[q]))).collect();
            if !missing.is_empty() {
                let begun = std::time::Instant::now();
                let of = |q: (i32, i32)| (q, fresh.get(&q).filter(|l| l.as_ref().is_none_or(|l| l.pull == pulls[&q])).cloned().unwrap_or_else(|| given.list(q, self.eyes as usize, self.budget, Some(pulls[&q]))));
                known.par_extend(missing.par_iter().map(|&q| of(q)));
                keep(&file, &write(&known, self.head()))?;
                say(format!("region {} {}: {} places in {:.0} s", r.0, r.1, missing.len(), begun.elapsed().as_secs_f32()));
            }
            out.extend(squares.iter().filter_map(|q| known.remove(q)?));
        }
        Ok(out)
    }
}

/// Never half a file, whenever this is stopped: it gets its name when all of it is on the disk.
fn keep(file: &Path, bytes: &[u8]) -> Result<(), String> {
    let new = file.with_extension("new");
    let write = || {
        let mut f = std::fs::File::create(&new)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&new, file)
    };
    write().map_err(|e| format!("{}: {e}", file.display()))
}

/// Each at least one less than the most of the eight beside it.
fn smooth(pulls: &mut BTreeMap<(i32, i32), u8>) {
    let mut of: Vec<Vec<(i32, i32)>> = vec![vec![]; 256];
    pulls.iter().for_each(|(q, p)| of[usize::from(*p)].push(*q));
    for p in (1..256).rev() {
        for q in std::mem::take(&mut of[p]).into_iter().filter(|q| usize::from(pulls[q]) == p).collect::<Vec<_>>() {
            for n in (-1..=1).flat_map(|y| (-1..=1).map(move |x| (q.0 + x, q.1 + y))) {
                if let Some(v) = pulls.get_mut(&n).filter(|v| usize::from(**v) + 1 < p) {
                    *v = p as u8 - 1;
                    of[p - 1].push(n);
                }
            }
        }
    }
}

fn pulls_of(d: &[u8], head: &[u8]) -> Result<BTreeMap<(i32, i32), u8>, String> {
    let left = d.strip_prefix(head).ok_or("made for other eyes, triangles or things, or by another version")?;
    let (all, rest) = left.as_chunks::<12>();
    if !rest.is_empty() { return Err("it ends too soon".into()) }
    let word = |c: &[u8; 12], k: usize| u32::from_le_bytes(std::array::from_fn(|i| c[4 * k + i]));
    all.iter().map(|c| Ok(((word(c, 0) as i32, word(c, 1) as i32), u8::try_from(word(c, 2)).map_err(|e| e.to_string())?))).collect()
}

fn write(known: &Known, mut w: Vec<u8>) -> Vec<u8> {
    w.extend((known.len() as u32).to_le_bytes());
    for (q, l) in known {
        w.extend([q.0, q.1].iter().flat_map(|v| v.to_le_bytes()));
        let Some(l) = l else { w.extend([0; 4]); continue };
        w.extend((1 + u32::from(l.pull)).to_le_bytes());
        w.extend(l.heavy.iter().chain(&[l.pixels.to_bits(), l.uses.len() as u32, l.ground.len() as u32]).flat_map(|v| v.to_le_bytes()));
        for u in &l.uses {
            w.extend(u.id.to_le_bytes());
            w.extend([u.shape, u.level]);
            w.extend(u.mask.to_le_bytes());
        }
        for (g, patch, step) in &l.ground {
            w.extend([g.0, g.1].iter().flat_map(|v| (*v as i16).to_le_bytes()));
            w.extend([*patch, *step]);
        }
    }
    w
}

fn read(d: &[u8], head: &[u8]) -> Result<Known, String> {
    let mut left = d.strip_prefix(head).ok_or("made for other eyes, triangles or things, or by another version")?;
    fn take<const N: usize>(left: &mut &[u8]) -> Result<[u8; N], String> {
        let (a, b) = left.split_first_chunk::<N>().ok_or("it ends too soon")?;
        *left = b;
        Ok(*a)
    }
    let word = |left: &mut &[u8]| take(left).map(u32::from_le_bytes);
    let half = |left: &mut &[u8]| take(left).map(i16::from_le_bytes);
    let mut out = Known::new();
    for _ in 0..word(&mut left)? {
        let square = (word(&mut left)? as i32, word(&mut left)? as i32);
        let pull = word(&mut left)?;
        if pull == 0 {
            out.insert(square, None);
            continue;
        }
        let mut l = Listed { square, pull: u8::try_from(pull - 1).map_err(|e| e.to_string())?, ..Default::default() };
        for h in &mut l.heavy { *h = word(&mut left)? }
        l.pixels = f32::from_bits(word(&mut left)?);
        let (uses, ground) = (word(&mut left)?, word(&mut left)?);
        for _ in 0..uses {
            let (id, [shape, level]) = (word(&mut left)?, take(&mut left)?);
            l.uses.push(Named { id, shape, level, mask: u64::from_le_bytes(take(&mut left)?) });
        }
        for _ in 0..ground {
            let (x, y, [patch, step]) = (half(&mut left)?, half(&mut left)?, take(&mut left)?);
            l.ground.push(((x.into(), y.into()), patch, step));
        }
        out.insert(square, Some(l));
    }
    if left.is_empty() { Ok(out) } else { Err("it goes on after its end".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_beside_each_other_have_their_rings_alike() {
        let mut p: BTreeMap<(i32, i32), u8> = (0..20).flat_map(|y| (0..20).map(move |x| ((x, y), 0))).collect();
        p.insert((3, 4), 7);
        p.insert((12, 12), 2);
        p.remove(&(4, 4)); // nobody can stand there
        let before = p.clone();
        smooth(&mut p);
        assert!(p.iter().all(|(q, v)| *v >= before[q]));
        assert_eq!((p[&(3, 4)], p[&(3, 7)], p[&(12, 13)], p[&(19, 19)]), (7, 4, 1, 0));
        for (q, v) in &p {
            assert!((-1..=1).flat_map(|y| (-1..=1).map(move |x| (q.0 + x, q.1 + y))).filter_map(|n| p.get(&n)).all(|n| n.abs_diff(*v) <= 1), "{q:?}");
        }
    }

    #[test]
    fn a_book_says_what_was_written_and_nothing_when_it_is_cut() {
        let l = Listed { square: (-3, 70), heavy: [1, 2, 3, 4, 5], pixels: 1.5, pull: 3, uses: vec![Named { id: 7, shape: 1, level: 255, mask: u64::MAX }, Named { id: 0xfe00_1002, shape: 0, level: 3, mask: 5 }], ground: vec![((-20, 9), 16, 32), ((0, -1), 3, 1)] };
        let known = Known::from([((-3, 70), Some(l)), ((4, 5), None)]);
        let of = |eyes, key| Book { dir: PathBuf::new(), eyes, budget: 19_100.0, key }.head();
        let book = |eyes| of(eyes, 0x1234_5600);
        let bytes = write(&known, book(5));
        assert_eq!(read(&bytes, &book(5)).unwrap(), known);
        assert!(read(&bytes, &book(40)).is_err());
        assert!(read(&bytes, &of(5, 0x1234_5700)).is_err());
        let set = |n: &[u32]| n.iter().copied().collect::<BTreeSet<u32>>();
        assert!(key(&set(&[1, 2]), &set(&[])) != key(&set(&[1]), &set(&[2])) && key(&set(&[1]), &set(&[2])) == key(&set(&[1]), &set(&[2])));
        assert!((0..bytes.len()).all(|n| read(&bytes[..n], &book(5)).is_err()));
        assert!(read(&[&bytes[..], &[0]].concat(), &book(5)).is_err());
    }
}
