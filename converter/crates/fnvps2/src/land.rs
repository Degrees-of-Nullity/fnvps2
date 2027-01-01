//! The land of the story in pieces, as `LAND00.DAT` (format/land.md). Every piece is kept by itself, so that a run cut short
//! goes on where it was.

use crate::cache::Cache;
use crate::progress::Progress;
use gamedata::{Day, Game};
use outdoors::game::World;
use outdoors::pieces::{Counts, Cut, Land, Rule, SECTOR};
use rayon::prelude::*;
use room::{gsmem, Room};
use std::collections::{BTreeSet, HashSet};
use std::ops::Range;

/// Graphics memory for a piece: what a cast of 32 bodies outdoors leaves of it, with something to spare for weapons in hands.
const TEXTURES: usize = 1536 << 10;
/// Triangles sent in the heaviest view from inside a square.
const BUDGET: u32 = 20_000;

pub struct Outdoors {
    pub file: Vec<u8>,
    pub cut: Cut,
    /// Square, and where its piece lies in the file.
    pub pieces: Vec<(usize, Range<usize>)>,
    /// The most graphics memory and triangles of any piece.
    pub graphics: usize,
    pub triangles: usize,
}

impl Outdoors {
    /// The piece that is drawn when somebody stands there.
    pub fn at(&self, at: [f32; 3]) -> Option<Range<usize>> {
        let square = self.cut.square([at[0], at[1]])?;
        self.pieces.iter().find(|p| p.0 == square).map(|p| p.1.clone())
    }
}

const LAND_HEADER: usize = 96;
const LAND_ENTRY: usize = 32;
const LAND_BAD: &str = "LAND00.DAT is not a file of land, version 3";

fn parse_land_header(head: &[u8], at: [f32; 2]) -> Result<Option<usize>, String> {
    let word = |k: usize| head.get(k..k + 4).map(|w| u32::from_le_bytes(w.try_into().expect("four bytes")) as usize).ok_or_else(|| LAND_BAD.to_string());
    let float = |k: usize| word(k).map(|w| f32::from_bits(w as u32));
    if head.get(..4) != Some(b"LAND") || word(4)? != 3 {
        return Err(LAND_BAD.to_string());
    }
    let (across, down, side) = (word(12)?, word(16)?, float(28)?);
    if !(side.is_finite() && side > 0.0) {
        return Err(LAND_BAD.to_string());
    }
    let total_entries = across.checked_mul(down).ok_or_else(|| LAND_BAD.to_string())?;
    let _ = total_entries.checked_mul(LAND_ENTRY).and_then(|b| b.checked_add(LAND_HEADER)).ok_or_else(|| LAND_BAD.to_string())?;
    let (ox, oy) = (float(20)?, float(24)?);
    if !(ox.is_finite() && oy.is_finite() && at[0].is_finite() && at[1].is_finite()) {
        return Ok(None);
    }
    let sx = (at[0] - ox) / side;
    let sy = (at[1] - oy) / side;
    if !(sx >= 0.0 && sy >= 0.0 && sx < across as f32 && sy < down as f32) {
        return Ok(None);
    }
    let (x, y) = (sx as usize, sy as usize);
    if x >= across || y >= down {
        return Ok(None);
    }
    let square = y.checked_mul(across).and_then(|v| v.checked_add(x)).ok_or_else(|| LAND_BAD.to_string())?;
    Ok(Some(square))
}

fn decode_land_entry(entry: &[u8]) -> Result<Option<(usize, usize, [f32; 3])>, String> {
    let word = |k: usize| entry.get(k..k + 4).map(|w| u32::from_le_bytes(w.try_into().expect("four bytes")) as usize).ok_or_else(|| LAND_BAD.to_string());
    let float = |k: usize| word(k).map(|w| f32::from_bits(w as u32));
    let first = word(0)?.checked_mul(roomtool::titles::SECTOR).ok_or_else(|| LAND_BAD.to_string())?;
    let (bytes, packed) = (word(4)?, word(20)?);
    if bytes == 0 {
        return Ok(None);
    }
    let len = if packed > 0 { packed } else { bytes };
    let origin = [float(8)?, float(12)?, float(16)?];
    Ok(Some((first, len, origin)))
}

fn build_land_piece(square: usize, whole: &[u8], packed: bool, origin: [f32; 3]) -> Result<roomtool::titles::Piece, String> {
    let data = if packed { pack::unpack(whole).map_err(|e| format!("LAND00.DAT, the piece of square {square}: {e}"))? } else { whole.to_vec() };
    let room = room::Room::read(&data).map_err(|e| format!("LAND00.DAT, the piece of square {square}: {e}"))?;
    Ok(roomtool::titles::Piece { square, room, origin })
}

/// The piece of the square of land that holds `at` (`format/land.md`), of a file of land read whole: each piece may be packed by itself.
/// `None` where the land was not cut, or where nobody can stand. Nothing is read but the one piece.
pub fn piece(land: &[u8], at: [f32; 2]) -> Result<Option<roomtool::titles::Piece>, String> {
    let Some(square) = parse_land_header(land, at)? else { return Ok(None) };
    let e = square.checked_mul(LAND_ENTRY).and_then(|v| v.checked_add(LAND_HEADER)).ok_or_else(|| LAND_BAD.to_string())?;
    let e_end = e.checked_add(LAND_ENTRY).ok_or_else(|| LAND_BAD.to_string())?;
    let entry = land.get(e..e_end).ok_or_else(|| LAND_BAD.to_string())?;
    let packed = u32::from_le_bytes(entry[20..24].try_into().expect("four bytes")) > 0;
    let Some((first, len, origin)) = decode_land_entry(entry)? else { return Ok(None) };
    let end = first.checked_add(len).ok_or_else(|| format!("LAND00.DAT: the piece of square {square} lies past the end of the file"))?;
    let whole = land.get(first..end).ok_or_else(|| format!("LAND00.DAT: the piece of square {square} lies past the end of the file"))?;
    build_land_piece(square, whole, packed, origin).map(Some)
}

/// Reads only the header, one square entry, and that single piece from `LAND00.DAT` on disk via `Seek + Read`,
/// avoiding loading the full ~470 MiB file into RAM (`#221`, law 50.2).
pub fn piece_from_file(path: &std::path::Path, at: [f32; 2]) -> Result<Option<roomtool::titles::Piece>, String> {
    use std::io::{Read, Seek, SeekFrom};
    let mut file = std::fs::File::open(path).map_err(|e| format!("LAND00.DAT is not in {}: {}", path.parent().unwrap_or(path).display(), crate::system::plain_io_text(e.to_string())))?;
    let file_len = file.seek(SeekFrom::End(0)).map_err(|e| format!("LAND00.DAT: {}", crate::system::io_words(&e)))?;
    let mut head = [0u8; LAND_HEADER];
    if file_len < LAND_HEADER as u64 {
        return Err(LAND_BAD.to_string());
    }
    file.seek(SeekFrom::Start(0)).map_err(|e| format!("LAND00.DAT: {}", crate::system::io_words(&e)))?;
    file.read_exact(&mut head).map_err(|e| format!("LAND00.DAT: {}", crate::system::io_words(&e)))?;
    let Some(square) = parse_land_header(&head, at)? else { return Ok(None) };
    let e = (square as u64).checked_mul(LAND_ENTRY as u64).and_then(|v| v.checked_add(LAND_HEADER as u64)).ok_or_else(|| LAND_BAD.to_string())?;
    let e_end = e.checked_add(LAND_ENTRY as u64).ok_or_else(|| LAND_BAD.to_string())?;
    if e_end > file_len {
        return Err(LAND_BAD.to_string());
    }
    let mut entry = [0u8; LAND_ENTRY];
    file.seek(SeekFrom::Start(e)).map_err(|e| format!("LAND00.DAT: {}", crate::system::io_words(&e)))?;
    file.read_exact(&mut entry).map_err(|e| format!("LAND00.DAT: {}", crate::system::io_words(&e)))?;
    let packed = u32::from_le_bytes(entry[20..24].try_into().expect("four bytes")) > 0;
    let Some((first, len, origin)) = decode_land_entry(&entry)? else { return Ok(None) };
    let end = (first as u64).checked_add(len as u64).ok_or_else(|| format!("LAND00.DAT: the piece of square {square} lies past the end of the file"))?;
    if end > file_len {
        return Err(format!("LAND00.DAT: the piece of square {square} lies past the end of the file"));
    }
    let mut whole = vec![0u8; len];
    file.seek(SeekFrom::Start(first as u64)).map_err(|e| format!("LAND00.DAT: {}", crate::system::io_words(&e)))?;
    file.read_exact(&mut whole).map_err(|e| format!("LAND00.DAT: {}", crate::system::io_words(&e)))?;
    build_land_piece(square, &whole, packed, origin).map(Some)
}

/// The cells of `area` in the world `name`, without the things that the story draws by itself. `loose`: what can be taken out of the picture.
pub fn make(game: &Game, name: &str, area: ((i32, i32), (i32, i32)), start: ([f32; 2], f32), (without, loose): (&BTreeSet<u32>, &BTreeSet<u32>), day: &Day, cache: &Cache) -> Result<Outdoors, String> {
    let mut rule = Rule { texture_bytes: TEXTURES, ..Rule::new(BUDGET) };
    rule.see.day = day.clone();
    let cut = Cut { low: area.0, high: area.1, shift: [0.0; 2], side: outdoors::game::PIECE, start, only: 0 };
    let from = format!("land {name} {rule:?} {cut:?} {without:?} {loose:?}");
    let reach = rule.reach;
    let part = |i: u32| format!("{from} square {i}");
    let kept = cache.get_part(&from).and_then(|d| plan_of(&d));
    let there = |order: &[u32]| -> Vec<Option<Vec<u8>>> { order.par_iter().map(|&i| cache.get_part(&part(i)).filter(|d| d.len() > ORIGIN)).collect() };
    let mut made = kept.as_ref().map_or(vec![], |(order, _)| there(order));
    let (order, feet) = match kept.filter(|_| made.iter().all(Option::is_some)) {
        Some(k) => k,
        None => {
            let wrong = |e: Box<dyn std::error::Error>| format!("The land: {e}.");
            println!("  reading the land; the first piece is ready after some minutes");
            let places = game.places().map_err(|e| wrong(e.into()))?;
            let more = rule.see.ground as i32 + 1;
            let (low, high) = area;
            let world = World::read_without(&places, name, (low.0 - more, low.1 - more), (high.0 + more, high.1 + more), without).map_err(wrong)?;
            let land = Land::new(&places, &world, low, high, rule, HashSet::new(), loose.clone());
            let (order, feet) = cut.plan(&land).map_err(wrong)?;
            let order: Vec<u32> = order.iter().map(|&i| i as u32).collect();
            made = there(&order);
            cache.keep_part(&from, &plan_bytes(&order, feet))?;
            let missing = made.iter().filter(|m| m.is_none()).count();
            if missing < made.len() {
                println!("  {} of {} pieces of the land are ready from before", made.len() - missing, made.len());
            }
            let progress = Progress::new("pieces of the land", missing);
            made.par_iter_mut().zip(&order).filter(|m| m.0.is_none()).try_for_each(|(m, &i)| -> Result<(), String> {
                let p = land.piece(&cut.spot(i as usize)).map_err(|e| format!("The land, square {i}: {e}."))?;
                let d = [p.origin.map(f32::to_le_bytes).concat(), p.room.write()].concat();
                cache.keep_part(&part(i), &d)?;
                *m = Some(d);
                progress.one();
                Ok(())
            })?;
            (order, feet)
        }
    };
    let made: Vec<Vec<u8>> = made.into_iter().flatten().collect();
    // What the index says of them. They are read for that; one at a time for each thread, they are large.
    let known: Vec<(Counts, usize, usize)> = made
        .par_iter()
        .map(|d| {
            let r = Room::read(&d[ORIGIN..])?;
            Ok((Counts::of(&r, d.len() - ORIGIN), r.textures.iter().map(|t| gsmem::texture(t.width, t.height)).sum(), r.triangles()))
        })
        .collect::<Result<_, String>>()?;
    let mut index = cut.index(reach, feet, outdoors::trial::on_people(day));
    let mut out = Outdoors { file: vec![0; index.next as usize * SECTOR], cut: cut.clone(), pieces: vec![], graphics: 0, triangles: 0 };
    out.file.reserve_exact(made.iter().map(|d| d.len() + SECTOR).sum());
    for ((d, i), (counts, graphics, triangles)) in made.into_iter().zip(&order).zip(known) {
        let (origin, room) = d.split_at(ORIGIN);
        let origin = std::array::from_fn(|k| f32::from_le_bytes(origin[k * 4..][..4].try_into().expect("four bytes")));
        index.add(*i as usize, &counts, origin);
        let start = out.file.len();
        out.file.extend(room);
        out.pieces.push((*i as usize, start..out.file.len()));
        out.file.resize(out.file.len().next_multiple_of(SECTOR), 0);
        out.graphics = out.graphics.max(graphics);
        out.triangles = out.triangles.max(triangles);
    }
    let head = index.write();
    out.file[..head.len()].copy_from_slice(&head);
    Ok(out)
}

/// Before the room of a kept piece: what its places are counted from.
const ORIGIN: usize = 12;

fn plan_bytes(order: &[u32], feet: [f32; 3]) -> Vec<u8> {
    feet.iter().map(|v| v.to_bits()).chain(order.iter().copied()).flat_map(u32::to_le_bytes).collect()
}

fn plan_of(d: &[u8]) -> Option<(Vec<u32>, [f32; 3])> {
    let words: Vec<u32> = d.as_chunks::<4>().0.iter().map(|b| u32::from_le_bytes(*b)).collect();
    let (feet, order) = words.split_at_checked(3)?;
    Some((order.to_vec(), std::array::from_fn(|i| f32::from_bits(feet[i]))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing;
    use room::{Collision, Mesh};

    #[test]
    fn a_plan_comes_back() {
        assert_eq!(plan_of(&plan_bytes(&[5, 0, 7], [1.5, -2.0, 0.0])), Some((vec![5, 0, 7], [1.5, -2.0, 0.0])));
        assert_eq!(plan_of(&[1, 2]), None);
    }

    /// The squares of the land that have a piece in `testing::land_file`.
    const CUT: [usize; 3] = [1, 8, 23];

    /// A file of land (`testing::land_file`) with a piece in the squares `CUT` only, each of an empty room whose spawn tells its square; the
    /// units of each piece begin in the middle of its square.
    fn land_file() -> (Vec<u8>, Vec<u8>) {
        let rooms: [Room; 3] = std::array::from_fn(|k| {
            let square = CUT[k];
            Room::build([square as f32, 7.0, 0.0], 0.0, vec![], &[] as &[Mesh], Collision::build(&[]).expect("nothing solid"))
        });
        testing::land_file(&rooms)
    }

    /// 50.2: the piece of the square of land that holds a place is read from the file by itself, packed or not, with the origin of its
    /// picture; where nobody can stand, and outside the land, there is none. A file that is not one of land, version 3, and a piece that
    /// lies past the end of the file are said; the other pieces are read all the same.
    #[test]
    fn a_piece_of_land_is_read_by_its_place_packed_or_not() {
        let (plain, packed) = land_file();
        let word = |d: &[u8], at: usize| u32::from_le_bytes(d[at..at + 4].try_into().expect("four bytes")) as usize;
        let entry = |square: usize| 96 + 32 * square;
        let (across, down) = (word(&packed, 12), word(&packed, 16));
        assert_eq!((across, down, outdoors::game::CELL), (6, 4, 4096.0), "3 x 2 cells, each four squares of 2,048");
        assert!(CUT.iter().all(|&s| word(&packed, entry(s) + 20) > 0), "every piece is packed");
        assert!((0..across * down).filter(|s| !CUT.contains(s)).all(|s| word(&plain, entry(s) + 4) == 0), "no piece where nobody can stand");
        let low = [3.0 * outdoors::game::CELL as f32, -2.0 * outdoors::game::CELL as f32];
        let middle = |x: usize, y: usize| [low[0] + (x as f32 + 0.5) * 2048.0, low[1] + (y as f32 + 0.5) * 2048.0];
        for land in [&plain, &packed] {
            for square in CUT {
                let middle = middle(square % across, square / across);
                let piece = piece(land, middle).expect("a file of land").expect("a piece where somebody can stand");
                assert_eq!((piece.square, piece.origin), (square, [middle[0], middle[1], 0.0]), "the piece of the square where the place is, with the origin of its picture");
                assert_eq!(piece.room.spawn, [square as f32, 7.0, 0.0], "the room of that square's piece");
            }
            // The squares without a piece, and outside the land: about, beside and beyond it.
            for at in [middle(0, 0), middle(5, 0), middle(0, 3), [0.0; 2], [low[0] - 1.0, low[1] + 1.0], [low[0] + 1.0, low[1] - 1.0], [low[0] + across as f32 * 2048.0, low[1] + 1.0], [low[0] + 1.0, low[1] + down as f32 * 2048.0]] {
                assert!(piece(land, at).expect("a file of land").is_none(), "no piece at {at:?}");
            }
        }
        assert!(piece(&plain[..95], middle(1, 0)).unwrap_err().contains("version 3"));
        for at in [0, 4] {
            let mut other = plain.clone();
            other[at..at + 4].copy_from_slice(&2u32.to_le_bytes());
            assert!(piece(&other, middle(1, 0)).is_err(), "not `LAND`, or not version 3");
        }
        // The last piece cut away: it is said, and the others are read all the same.
        let short = &packed[..word(&packed, entry(CUT[2])) * SECTOR];
        assert!(piece(short, middle(5, 3)).unwrap_err().contains("square 23 lies past the end of the file"));
        assert_eq!(piece(short, middle(2, 1)).expect("a file of land").expect("a piece").square, 8);
    }

    #[test]
    fn land_header_and_entry_overflows_are_refused() {
        let mut hdr = vec![0u8; LAND_HEADER + LAND_ENTRY];
        hdr[..4].copy_from_slice(b"LAND");
        hdr[4..8].copy_from_slice(&3u32.to_le_bytes());
        let tmp = std::env::temp_dir().join(format!("fnvps2_land_ovf_{}.dat", std::process::id()));
        let check_both = |bytes: &[u8], at: [f32; 2]| {
            assert!(piece(bytes, at).is_err(), "piece() must refuse malformed/overflowing header at {at:?}");
            std::fs::write(&tmp, bytes).expect("temp file");
            let res = piece_from_file(&tmp, at);
            let _ = std::fs::remove_file(&tmp);
            assert!(res.is_err(), "piece_from_file() must refuse malformed/overflowing header at {at:?}");
        };

        // across = down = u32::MAX, side = 2048.0, at = [0.0, 1e9]
        hdr[12..16].copy_from_slice(&u32::MAX.to_le_bytes());
        hdr[16..20].copy_from_slice(&u32::MAX.to_le_bytes());
        hdr[28..32].copy_from_slice(&2048.0f32.to_le_bytes());
        check_both(&hdr, [0.0, 1e9]);

        // side = 0.0 and negative/NaN side
        hdr[12..16].copy_from_slice(&1u32.to_le_bytes());
        hdr[16..20].copy_from_slice(&1u32.to_le_bytes());
        for bad_side in [0.0f32, -2048.0, f32::NAN, f32::INFINITY] {
            hdr[28..32].copy_from_slice(&bad_side.to_le_bytes());
            check_both(&hdr, [10.0, 10.0]);
        }

        // Overflowing first sector (u32::MAX * 2048)
        hdr[28..32].copy_from_slice(&2048.0f32.to_le_bytes());
        hdr[LAND_HEADER..LAND_HEADER + 4].copy_from_slice(&u32::MAX.to_le_bytes());
        hdr[LAND_HEADER + 4..LAND_HEADER + 8].copy_from_slice(&16u32.to_le_bytes());
        check_both(&hdr, [10.0, 10.0]);
    }
}
