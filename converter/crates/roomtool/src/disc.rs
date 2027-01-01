//! The files of a disc image: the engine, `DISC.DAT`, `MODELS.DAT`, `STYLE.DAT`, the rooms and whatever else is given.

use crate::{figures, pottery, style};
use room::Room;
use std::error::Error;

/// The volume name. It also tells our images from others.
pub const VOLUME: &str = "KILNLIGHT";
pub const BOOT: &str = "KILN_000.01";
/// As many as the console finds in a directory, beside the other files.
pub const MOST_ROOMS: usize = 36;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Video {
    /// As the console's region says.
    Auto = 0,
    Ntsc = 1,
    Pal = 2,
}

impl std::str::FromStr for Video {
    type Err = String;
    fn from_str(s: &str) -> Result<Video, String> {
        match s {
            "auto" => Ok(Video::Auto),
            "ntsc" => Ok(Video::Ntsc),
            "pal" => Ok(Video::Pal),
            _ => Err(format!("{s:?} is not a video mode: auto, ntsc or pal")),
        }
    }
}

pub struct Disc {
    pub image: Vec<u8>,
    pub doors: usize,
    /// Doors that lead to a room on this disc.
    pub joined: usize,
}

/// The engine finds the rooms as ROOM00.DAT and so on, in the order given, and their numbers in
/// DISC.DAT. Without rooms: the Kilnlight demo, with its fight. `extra` files come last; without a
/// style among them the disc gets our own.
pub fn build(engine: Vec<u8>, video: Video, rooms: &[Room], extra: Vec<iso::File>) -> Result<Disc, Box<dyn Error>> {
    with_casts(engine, video, rooms, &[], extra)
}

/// Prepares the root files for a disc with cast files without yet assembling the ISO byte vector.
pub fn prepare_with_casts(video: Video, rooms: &[Room], casts: &[Vec<u8>], extra: Vec<iso::File>) -> Result<(Vec<iso::File>, usize, usize), Box<dyn Error>> {
    if rooms.len() > MOST_ROOMS {
        return Err(format!("at most {MOST_ROOMS} rooms fit").into());
    }
    let mut ids: Vec<u32> = rooms.iter().map(|r| r.id).collect();
    let mut data: Vec<Vec<u8>> = rooms.iter().map(Room::write).collect();
    let fighters = if data.is_empty() { 4 } else { 0 };
    if data.is_empty() {
        data.push(pottery::build(9).write());
        ids.push(0);
    }
    let doors = rooms.iter().flat_map(|r| &r.doors);
    let joined = doors.clone().filter(|d| ids.contains(&d.target)).count();
    let index = [u32::from_le_bytes(*b"DISC"), 3, video as u32, data.len() as u32, fighters].iter().chain(&ids).flat_map(|v| v.to_le_bytes()).collect();
    let mut places = vec![];
    for (i, data) in data.into_iter().enumerate() {
        places.push((format!("ROOM{i:02}.DAT"), data));
        places.extend(casts.get(i).map(|c| (format!("CAST{i:02}.DAT"), c.clone())));
    }
    let mut files = vec![iso::File { name: "DISC.DAT".into(), data: index }, iso::File { name: "MODELS.DAT".into(), data: figures::build() }];
    if extra.iter().all(|f| f.name != "STYLE.DAT") {
        files.push(packed("STYLE.DAT", &style::ours().write()?));
    }
    // Packing takes most of the time; two at once, so that the PC stays free for something else.
    let half = places.len().div_ceil(2).max(1);
    files.extend(std::thread::scope(|s| {
        let parts: Vec<_> = places.chunks(half).map(|c| s.spawn(move || c.iter().map(|(name, data)| packed(name, data)).collect::<Vec<_>>())).collect();
        parts.into_iter().flat_map(|p| p.join().unwrap()).collect::<Vec<_>>()
    }));
    files.extend(extra);
    Ok((files, doors.count(), joined))
}

/// The same with cast files (format/cast.md), one for each room, each behind its room: the console reads both in one go.
pub fn with_casts(engine: Vec<u8>, video: Video, rooms: &[Room], casts: &[Vec<u8>], extra: Vec<iso::File>) -> Result<Disc, Box<dyn Error>> {
    let (files, doors, joined) = prepare_with_casts(video, rooms, casts, extra)?;
    Ok(Disc { image: iso::ps2_disc(VOLUME, BOOT, engine, files)?, doors, joined })
}

/// A file as it goes onto the disc: packed (format/packed.md) if that makes it smaller. Only for what the engine reads whole.
#[must_use]
pub fn packed(name: &str, data: &[u8]) -> iso::File {
    iso::File { name: name.into(), data: pack::pack(data).unwrap_or_else(|| data.to_vec()) }
}

/// The files of an image as they were before they were packed.
pub fn read(image: &[u8]) -> Result<Vec<iso::File>, String> {
    let mut files = iso::read(image)?;
    for f in files.iter_mut().filter(|f| f.data.starts_with(b"PACK")) {
        f.data = pack::unpack(&f.data).map_err(|e| format!("{}: {e}", f.name))?;
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_demo_and_what_is_added() {
        let extra = vec![iso::File { name: "SOUNDS.DAT".into(), data: vec![1, 2, 3] }];
        let disc = build(b"\x7fELF".to_vec(), Video::Pal, &[], extra.clone()).unwrap();
        let files = read(&disc.image).unwrap();
        let names: Vec<&str> = files.iter().map(|f| f.name.as_str()).collect();
        assert_eq!(names, ["SYSTEM.CNF", BOOT, "DISC.DAT", "MODELS.DAT", "STYLE.DAT", "ROOM00.DAT", "SOUNDS.DAT"]);
        let index: Vec<u32> = files[2].data.chunks(4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).collect();
        assert_eq!(index, [u32::from_le_bytes(*b"DISC"), 3, 2, 1, 4, 0]);
        assert!(Room::read(&files[5].data).is_ok());
        assert_eq!(files[6], extra[0]);
        assert_eq!((disc.doors, disc.joined), (0, 0));
    }

    #[test]
    fn rooms_keep_their_numbers_and_order() {
        let mut a = pottery::build(1).rounded();
        a.id = 0xd7504;
        let mut b = a.clone();
        b.id = 0xd7506;
        let door = |target| room::Door { at: [0.0; 3], target, arrival: [0.0; 3], yaw: 0.0 };
        a.doors = vec![door(b.id), door(0x99)];
        let disc = build(b"\x7fELF".to_vec(), Video::Auto, &[a.clone(), b.clone()], vec![]).unwrap();
        let files = read(&disc.image).unwrap();
        let index: Vec<u32> = files[2].data.chunks(4).map(|b| u32::from_le_bytes(b.try_into().unwrap())).collect();
        assert_eq!(index[1..], [3, 0, 2, 0, a.id, b.id]);
        assert_eq!((Room::read(&files[5].data).unwrap(), Room::read(&files[6].data).unwrap()), (a.clone(), b));
        assert_eq!((disc.doors, disc.joined), (2, 1));
        let files = read(&with_casts(b"\x7fELF".to_vec(), Video::Auto, &[a.clone(), a.clone()], &[vec![1], vec![2]], vec![]).unwrap().image).unwrap();
        assert_eq!(files[5..].iter().map(|f| (f.name.as_str(), f.data.len() == 1)).collect::<Vec<_>>(), [("ROOM00.DAT", false), ("CAST00.DAT", true), ("ROOM01.DAT", false), ("CAST01.DAT", true)]);
        assert!(build(b"\x7fELF".to_vec(), Video::Auto, &vec![a; 51], vec![]).is_err());
    }
}
