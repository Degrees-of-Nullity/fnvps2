//! From the game to a file for an area, in one call.

use crate::book::{key, Book};
use crate::check::{self, Bytes};
use crate::gather::Maker;
use crate::layout::Order;
use outdoors::game::{grid_of, Grid, World};
use outdoors::pieces::shared::law;
use outdoors::pieces::shared::give::{Given, Listed};
use outdoors::pieces::shared::PLACE;
use std::collections::BTreeSet;
use std::io::Write;
use std::path::Path;
use std::time::Instant;

/// Cells around a place in which something that it draws can stand.
pub const AROUND: i32 = 11;

/// What is asked for.
pub struct Asked<'a> {
    pub world: &'a str,
    /// The cells with the places, the first and the last.
    pub area: (Grid, Grid),
    /// Where the file begins, and whose weather it has.
    pub start: [f32; 2],
    /// Numbers of placed things that are not in the land.
    pub without: &'a BTreeSet<u32>,
    /// Numbers of those that can be taken: close by they are always listed, whether one of the eyes sees them or not.
    pub loose: &'a BTreeSet<u32>,
    pub how: How,
}

/// What is settled.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct How {
    /// From how many eyes a place is seen at most, and how many triangles the heaviest look may send.
    pub eyes: u32,
    pub budget: f32,
    /// Places along a side of a region with its own copies, how they lie in it (none: the coarsest first), and what all copies may take.
    pub side: i32,
    pub order: Option<Order>,
    pub most: u64,
    /// Groups by where their triangles are seen.
    pub tight: bool,
    /// What the places on both sides of one have, it has too, as long as its heaviest look has at most so many triangles; 0: not at all.
    pub between: u32,
    /// What people have built, and the large rocks, keep their finer level until the coarser one changes no more dots of the picture than this; 0: as the rings say.
    pub unseen: f32,
}

impl Default for How {
    fn default() -> How {
        How { eyes: 5, budget: 19_100.0, side: 64, order: Some(Order::Quarters), most: u64::MAX, tight: true, between: 29_000, unseen: law::UNSEEN }
    }
}

/// What was written.
#[derive(Debug, Clone, Default)]
pub struct Sizes {
    pub bytes: u64,
    /// Bytes that are always in memory, and what they are for.
    pub index: usize,
    pub units: usize,
    pub copies: usize,
    pub places: usize,
    /// Triangles in the heaviest look of all places.
    pub heaviest: u32,
    /// Where one can stand in each place.
    pub feet: Vec<[f32; 3]>,
    /// What was found on the way, for a log.
    pub notes: Vec<String>,
}

/// How far it is, of this.
const ALL: usize = 1000;

/// Writes the places of an area into one file and has the console's reader look at it. `book`: a folder that keeps what each place draws; what it has
/// not yet is found out, so a call that was stopped goes on where it was. `progress`: how much is done, of how much; it only goes up.
///
/// # Errors
/// Says what is wrong with the game, the book or the area. Then there is no file, or still the one that was there.
pub fn write(game: &gamedata::Game, asked: &Asked, book: &Path, file: &Path, progress: &(dyn Fn(usize, usize) + Sync)) -> Result<Sizes, String> {
    let begun = Instant::now();
    let error = |e: Box<dyn std::error::Error>| e.to_string();
    let ((low, high), how) = (asked.area, &asked.how);
    progress(0, ALL);
    let places = game.places().map_err(error)?;
    let world = World::read(&places, asked.world, (low.0 - AROUND, low.1 - AROUND), (high.0 + AROUND, high.1 + AROUND)).map_err(error)?;
    let day = places.day(asked.world, asked.start, gamedata::HOUR).unwrap_or_default();
    progress(ALL / 50, ALL);
    // Making the models takes nearly all of the time to here.
    let made = |n: usize, of: usize| progress(ALL / 50 + ALL * 68 / 100 * n / of.max(1), ALL);
    let given = Given::kept(&places, &world, &day, (&asked.without.iter().copied().collect(), &asked.loose.iter().copied().collect()), asked.area, false, &made);
    progress(ALL * 7 / 10, ALL);
    let mut s = Sizes { notes: given.says(), ..Sizes::default() };
    s.notes.push(format!("{:.0} s: {} models, {} pictures; {} merged tiles lie where another one is", begun.elapsed().as_secs_f32(), given.models(), given.pictures(), given.lost_tiles()));
    let maker = Maker::new(&given, &world, &day);
    let of: Vec<_> = squares(&world, asked.area).into_iter().collect();
    let book = Book { dir: book.into(), eyes: how.eyes, budget: how.budget, key: key(asked.without, asked.loose) };
    one(&maker, &book, &of, feet(&world, asked.start)?, file, how, &mut s, progress)?;
    s.notes.push(format!("{:.0} s", begun.elapsed().as_secs_f32()));
    progress(ALL, ALL);
    Ok(s)
}

/// The places of these cells where somebody can stand.
pub fn squares(world: &World, (low, high): (Grid, Grid)) -> BTreeSet<(i32, i32)> {
    let inside = world.cells.keys().filter(|g| (low.0..=high.0).contains(&g.0) && (low.1..=high.1).contains(&g.1));
    inside.flat_map(|&g| world.stands(g)).map(|f| ((f[0] / PLACE).floor() as i32, (f[1] / PLACE).floor() as i32)).collect()
}

/// Where somebody can stand that is nearest to a point.
pub fn feet(world: &World, near: [f32; 2]) -> Result<[f32; 3], String> {
    let off = |f: &[f32; 3]| (f[0] - near[0]).hypot(f[1] - near[1]);
    world.cells.get(&grid_of(near[0], near[1])).and_then(|c| c.floors.iter().min_by(|a, b| off(a).total_cmp(&off(b)))).copied().ok_or("nobody can stand at the start".into())
}

/// Which places are over the budget by it: heavier with something than without.
fn too_heavy(without: &[u32], with: &[u32], budget: f32) -> Vec<usize> {
    without.iter().zip(with).enumerate().filter(|(_, (a, b))| **b as f32 > budget && b > a).map(|(i, _)| i).collect()
}

/// Writes one file with these places.
#[allow(clippy::too_many_arguments)]
pub fn one(maker: &Maker, book: &Book, squares: &[(i32, i32)], start: [f32; 3], file: &Path, how: &How, s: &mut Sizes, progress: &(dyn Fn(usize, usize) + Sync)) -> Result<(), String> {
    let error = |e: std::io::Error| format!("{}: {e}", file.display());
    let given = maker.given;
    given.loosen();
    let said = std::sync::Mutex::new(vec![]);
    let mut lists = book.lists(given, squares, &|l| said.lock().unwrap().push(l))?;
    s.notes.append(&mut said.into_inner().unwrap());
    progress(ALL * 9 / 10, ALL);
    if how.unseen > 0.0 {
        let plain = lists.clone();
        let c = given.stay(&mut lists, how.budget, how.unseen);
        // What comes now adds to the lists again, to some a fifth. Who would be over the budget by it, and heavier than without, stays as it was.
        let after = |lists: &[Listed]| {
            let mut lists = lists.to_vec();
            if how.tight { given.tighten(&mut lists); }
            if how.tight && how.between > 0 { given.between(&mut lists, how.between); }
            lists.iter().map(|l| l.heavy[0]).collect::<Vec<u32>>()
        };
        let (without, with) = (after(&plain), after(&lists));
        given.loosen();
        let back = too_heavy(&without, &with, how.budget);
        back.iter().for_each(|&i| lists[i] = plain[i].clone());
        s.notes.push(format!("{c:?}; {} places stay as they were", back.len()));
    }
    let (all, lost, different, worst) = given.floating(&lists);
    s.notes.push(format!("in the air: {all} parts in all places; {lost} of them stand on something in the whole model, {different} different ones; the highest:"));
    s.notes.extend(worst.iter().take(200).map(|w| format!("  {:.0} over the ground, thing {:08x}, {}, in {} places", w.0, w.1, w.2, w.3)));
    if how.tight {
        let t = given.tighten(&mut lists);
        let each = |n: u64| n as f32 / lists.len().max(1) as f32;
        let mean = |n: [[u64; 2]; 2]| n.map(|n| format!("{:.0} triangles in {:.0} batches", each(n[0]), each(n[1]))).join(" -> ");
        s.notes.push(format!("new groups for {} levels; a place draws of things {}, of merged ones {}", t.levels, mean(t.drawn), mean(t.far)));
        s.notes.push(format!("of merged things under the land, by level: cut {:?}, kept because the ground is drawn lower somewhere {:?}, kept because one sees them through a gap between two patches {:?}", t.cut.map(|c| c[0]), t.cut.map(|c| c[1]), t.cut.map(|c| c[2])));
        s.notes.push(format!("patches of the ground of a place: {:.0} -> {:.0}; {} levels had groups that no place draws, {} KiB", each(t.ground[0]), each(t.ground[1]), t.idle.0, t.idle.1 / 1024));
    }
    if how.tight && how.between > 0 {
        let b = given.between(&mut lists, how.between);
        let what = |n: [usize; 4]| format!("{} things or shapes, {} coarser in between, {} without some of their parts, {} patches of the ground", n[0], n[1], n[2], n[3]);
        s.notes.push(format!("gone and back on the way through a place: {} -> {}; put in: {}; {} did not fit", what(b.back[0]), what(b.back[1]), what(b.done), b.left));
        s.notes.push(format!("the heaviest look of half of the places, 95 of 100 and the most: {:?} -> {:?}; the largest that went and came back:", b.heavy[0], b.heavy[1]));
        s.notes.extend(b.worst.iter().take(60).map(|w| format!("  {:.0} dots, thing {:08x}, {}, {} in {:?}", w.0, w.1, w.2, w.3, w.4)));
    }
    s.notes.push(format!("{} places did not name the ground under them", given.underfoot(&mut lists)));
    let [all, free] = given.floors();
    s.notes.push(format!("{free} of {all} floors are free; {} places have none, {} none for their list to look from", lists.iter().filter(|l| !given.feet(l.square).is_some_and(|f| f.1)).count(), lists.iter().filter(|l| given.nowhere(l.square)).count()));
    s.heaviest = lists.iter().map(|l| l.heavy[0]).max().unwrap_or(0);
    s.places = lists.len();
    s.feet = lists.iter().map(|l| Ok(given.feet(l.square).ok_or("a place where nobody can stand")?.0)).collect::<Result<_, String>>()?;
    let (f, notes) = maker.file(&lists, (start, 0.0), (how.side, how.order, how.most))?;
    progress(ALL * 19 / 20, ALL);
    let new = file.with_extension("new");
    let mut out = std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(&new).map_err(error)?);
    let written = f.write(&mut out).map_err(|e| e.to_string())?;
    out.flush().map_err(error)?;
    drop(out);
    check::whole(&Bytes::read(&new).map_err(|e| e.to_string())?).map_err(|e| format!("{}: the reader refuses it: {e}", new.display()))?;
    std::fs::rename(&new, file).map_err(error)?;
    s.notes.push(format!("{notes:?}"));
    (s.bytes, s.index, s.units, s.copies) = (written.bytes, written.index, written.units, written.copies);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use outdoors::game::Cell;

    /// Law 57.21: of four places the first was over its budget and becomes heavier, the third comes over it. The others may have what they were given.
    #[test]
    fn who_ends_too_heavy_stays_as_it_was() {
        assert_eq!(too_heavy(&[20_000, 20_000, 15_000, 15_000], &[20_100, 19_900, 19_200, 18_000], 19_100.0), [0, 2]);
    }

    /// Law 57.19. The game's own people walk only at one spot here. A piece of the ground is on the disc where that is in it or near it, and the player
    /// climbs all over it.
    #[test]
    fn every_place_of_a_piece_of_the_ground_is_drawn() {
        let land = || Some(gamedata::Land { heights: Some(vec![100.0; gamedata::SIDE * gamedata::SIDE]), ..Default::default() });
        let cell = |floors: Vec<[f32; 3]>| Cell { land: land(), floors, ..Default::default() };
        let cells = [((0, 0), cell(vec![[1800.0, 900.0, 100.0]])), ((1, 0), cell(vec![])), ((0, -1), cell(vec![]))].into();
        let world = World { name: String::new(), cells, models: vec![], lit: vec![], trees: Default::default(), grounds: Default::default() };
        let all = squares(&world, ((0, -1), (1, 0)));
        let want: BTreeSet<(i32, i32)> = (0..4).flat_map(|y| (0..8).map(move |x| (x, y))).collect();
        assert_eq!(all, want, "its own piece and the one beside it, 248 units away; the next ones are 900 and more away");
        assert_eq!(squares(&world, ((1, -1), (1, 0))).len(), 0, "only what is asked for");
    }
}
