//! The land as it is drawn, `TERRAIN.DAT` (format/shapes.md): every shape once, and for each place a list of what is seen from there. Of the
//! land in pieces (`land.rs`) only a frame stays beside it: what carries and stops, the doors, the light on people and the sky.

use crate::cache::{hash, Cache};
use crate::land::Outdoors;
use crate::progress::Progress;
use gamedata::Game;
use shapesfile::area::{Asked, How};
use std::collections::BTreeSet;
use std::path::Path;

/// Behind `SYSTEM.CNF` by its first letter: that one has to stand in the first sector of the disc's list of files, and the list is full.
pub const FILE: &str = "TERRAIN.DAT";

/// The land of these cells as it is drawn, `without` what the story draws by itself; `loose`: what can be taken, which is always drawn from
/// near by. `kept`: the folder of the cache; the work that is ready
/// waits there in a folder of its own, so that a run cut short goes on where it was, and goes away with the last of it.
pub fn make(game: &Game, world: &str, area: ((i32, i32), (i32, i32)), start: [f32; 2], (without, loose): (&BTreeSet<u32>, &BTreeSet<u32>), cache: &Cache, kept: &Path) -> Result<Vec<u8>, String> {
    let how = How::default();
    let name = format!("the land as it is drawn {world} {area:?} {start:?} {how:?} {without:?} {loose:?}");
    if let Some(d) = cache.get_part(&name) {
        return Ok(d);
    }
    let folder = kept.join(format!("terrain-{:016x}", hash(name.as_bytes()) ^ cache.key()));
    std::fs::create_dir_all(&folder).map_err(|e| crate::output::trouble(&e, &folder, 0))?;
    let file = folder.join(FILE);
    let shown = std::sync::Mutex::new((None::<Progress>, 0));
    let tell = |done: usize, of: usize| {
        let mut s = shown.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        if s.0.is_none() { s.0 = Some(Progress::new("parts of the land as one sees it", of)) }
        while s.1 < done {
            s.0.iter().for_each(Progress::one);
            s.1 += 1;
        }
    };
    shapesfile::area::write(game, &Asked { world, area, start, without, loose, how }, &folder, &file, &tell).map_err(|e| format!("The land as it is drawn cannot be made: {e}."))?;
    let d = std::fs::read(&file).map_err(|e| crate::output::trouble(&e, &file, 0))?;
    cache.keep_part(&name, &d)?;
    let _ = std::fs::remove_dir_all(&folder); // made above, and by its name nobody else's
    Ok(d)
}

/// What of the land in pieces goes onto the disc beside it, packed.
pub fn frame(land: &Outdoors, cache: &Cache) -> Result<Vec<u8>, String> {
    let file = outdoors::pieces::shared::frame(&land.file).map_err(|e| format!("The land cannot be read: {e}."))?;
    Ok(pack::pack_land(&file, |d| {
        let name = format!("packed {:016x}", hash(d));
        cache.get_part(&name).unwrap_or_else(|| {
            let p = pack::whole(d);
            let _ = cache.put_part(&name, &p);
            p
        })
    })?)
}

#[cfg(test)]
mod tests {
    use super::FILE;
    use crate::testing;
    use playcheck::Aligned;
    use room::{Batch, Collision, Mesh, Room};

    /// 57.13: of a piece the frame keeps all but what is drawn, and of that the sky; and the console's own reader takes it packed.
    #[test]
    fn a_frame_has_all_of_a_piece_but_what_is_drawn() {
        let kept = |r: &Room| Room::read(&r.write()).expect("a room");
        let near = kept(&roomtool::pottery::build(1).rounded());
        let mut far = near.clone();
        far.vertices[far.batches[0].first as usize].position[0] += 60_000.0;
        let far = kept(&far);
        let bare = Room::build([5.0, 7.0, 0.0], 0.5, vec![], &[] as &[Mesh], Collision::build(&[]).expect("nothing solid"));
        let (plain, _) = testing::land_file(&[near.clone(), far.clone(), bare.clone()]);
        let framed = outdoors::pieces::shared::frame(&plain).expect("a land");
        assert_eq!(outdoors::pieces::shared::frame(&framed).expect("a land"), framed, "a frame of a frame is the same");
        let middle = |square: usize| { let o = testing::land_origin(square); [o[0], o[1]] };
        for (square, was) in [(1, &near), (8, &far), (23, &bare)] {
            let is = crate::land::piece(&framed, middle(square)).expect("a land").expect("the piece is there").room;
            let sky: Vec<&Batch> = was.batches[..was.opaque as usize].iter().filter(|b| (0..3).any(|i| b.max[i] - b.min[i] > 50_000.0)).collect();
            assert_eq!(is.batches.len(), sky.len(), "square {square}: only the sky is drawn");
            assert_eq!(is.vertices.len(), sky.iter().map(|b| b.count as usize).sum::<usize>());
            let rest = |r: &Room| Room { batches: vec![], vertices: vec![], textures: vec![], loose: vec![], visible: None, opaque: 0, ..r.clone() };
            assert_eq!(rest(&is), rest(was), "square {square}: all the rest as it was");
        }
        assert!(near.batches.len() > 1 && near.opaque > 0);
    }

    /// The first disc with this land was never made: the count of its memory took a packed piece for a room and read far beyond the file.
    #[test]
    fn the_memory_of_a_land_is_counted_from_its_index() {
        let near = roomtool::pottery::build(1).rounded();
        let file = testing::land_file(&[near.clone(), near.clone(), near]).0;
        let index = u32::from_le_bytes(file[8..12].try_into().expect("four bytes")) as usize;
        let mut blind = file.clone();
        // Taken for a room it has four thousand million batches, none of them opaque (the word at 52), far away.
        blind[index..].chunks_exact_mut(4).enumerate().for_each(|(k, w)| w.fill(if (index / 4 + k) % 16 == 13 { 0 } else { 0xff }));
        let (cast, own) = (Aligned::new(&story::cast(&[], None)), Aligned::new(&roomtool::figures::build()));
        let count = |f: &[u8]| playcheck::memory_outdoors(&Aligned::new(f), &cast, &own, 12, None);
        assert_eq!(count(&blind), count(&file));
    }

    /// 57.13: with the land as it is drawn the opening's disc has 45 files, and what starts it still stands in the first sector of the list:
    /// under a name that comes before `SYSTEM.CNF` it would not.
    #[test]
    fn the_disc_of_the_opening_still_starts_with_one_more_file() {
        let numbered = |name: &str, n: usize| (0..n).map(|i| format!("{name}{i:02}.DAT")).collect::<Vec<_>>();
        let plan = |file: &str, last: &str| {
            let single = ["DISC.DAT", "ICON.DAT", "LAND00.DAT", "LOADS.DAT", "MODELS.DAT", "SOUNDS.DAT", "SPEECH.DAT", "STORY.DAT", "STYLE.DAT", "TITLES.DAT", last, file];
            let names = single.into_iter().map(String::from).chain(numbered("CAST", 12)).chain(numbered("ME", 8)).chain(numbered("ROOM", 11));
            let files: Vec<iso::File> = names.map(|name| iso::File { name, data: vec![1] }).collect();
            assert_eq!(files.len(), 43);
            iso::plan_ps2_disc(roomtool::disc::VOLUME, roomtool::disc::BOOT, b"\x7fELF".to_vec(), files, None).map(|_| ())
        };
        for last in [crate::output::NAME, "ERRANDS.DAT"] {
            assert_eq!(plan(FILE, last), Ok(()), "{last}");
            assert!(plan("SHAPES.DAT", last).unwrap_err().contains("SYSTEM.CNF does not fit"), "{last}");
        }
    }
}
