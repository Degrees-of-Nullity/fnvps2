//! `fnvps2 views <folder with the disc's files> <out folder>`: the views behind the title (`titles::VIEWS`), each drawn from the files
//! of a disc as they lie in a folder (`kilnlight files <folder>`, or `fnvps2 opening --files <folder>`), and written as a PNG before
//! and after the palette. For whoever writes the table.

use crate::land::piece_from_file;
use crate::titles::Rooms;
use crate::{output, system};
use room::Room;
use roomtool::titles::{self as pictures, Piece, Source, View};
use std::path::{Path, PathBuf};

/// The files of a disc in a folder, as the drawing reads them. A file that is packed as a whole (`format/packed.md`) is unpacked.
struct Folder {
    at: PathBuf,
    rooms: Rooms,
    /// Path to `LAND00.DAT` so each outdoor view reads only its own piece via `Seek + Read`.
    land_path: PathBuf,
}

/// A file as the engine reads it: unpacked when it is packed as a whole.
fn whole(bytes: Vec<u8>) -> Result<Vec<u8>, String> {
    if bytes.starts_with(b"PACK") { pack::unpack(&bytes).map_err(|e| format!("it cannot be unpacked: {e}")) } else { Ok(bytes) }
}

impl Folder {
    /// The story of the folder (`format/story.md`) says which room of the disc each place is in. It is read here by hand, for its two
    /// tables of forms and places only; the version is that of the format, and a story of another version is refused: the tests run
    /// the command on the story the converter writes, so a new version is found there.
    fn read(at: &Path, _views: &[View]) -> Result<Folder, String> {
        const BAD: &str = "STORY.DAT is not a story, version 18";
        let read = |name: &str| std::fs::read(at.join(name)).map_err(|e| format!("{name} is not in {}: {}", at.display(), system::plain_io_text(e.to_string())));
        let story = whole(read("STORY.DAT")?)?;
        let word = |k: usize| story.get(k..k + 4).map(|w| u32::from_le_bytes(w.try_into().expect("four bytes")) as usize).ok_or_else(|| BAD.to_string());
        let half = |k: usize| story.get(k..k + 2).map(|w| u16::from_le_bytes(w.try_into().expect("two bytes"))).ok_or_else(|| BAD.to_string());
        if story.get(..4) != Some(b"STRY") || word(4)? != 18 {
            return Err(BAD.to_string());
        }
        // Two tables of the story, in the order in which it writes them: its forms (8 bytes each, the number first) and its places
        // (12 bytes each: the form of the place first, the room on the disc at the eighth byte).
        let (forms, places) = (word(16 + 8 * 4)?, word(16 + 8 * 21)?);
        let rooms = (0..word(20 + 8 * 21)?).map(|i| Ok((word(forms + 8 * usize::from(half(places + 12 * i)?))? as u32, half(places + 12 * i + 8)?))).collect::<Result<Vec<_>, String>>()?;
        Ok(Folder { at: at.to_path_buf(), rooms: Rooms::of(rooms), land_path: at.join("LAND00.DAT") })
    }
}

impl Source for Folder {
    fn room_of(&self, place: u32) -> Option<u16> {
        self.rooms.at(place)
    }

    fn room(&self, number: u16) -> Result<Room, String> {
        let name = format!("ROOM{number:02}.DAT");
        let bytes = std::fs::read(self.at.join(&name)).map_err(|e| format!("{name} is not in {}: {}", self.at.display(), system::plain_io_text(e.to_string())))?;
        Room::read(&whole(bytes)?).map_err(|e| format!("{name}: {e}"))
    }

    fn piece(&self, at: [f32; 2]) -> Result<Option<Piece>, String> {
        piece_from_file(&self.land_path, at)
    }
}

/// Draws the views of `views` from the files of a disc in `files`, and writes what each gives into `out`: `{n}_{name}.before.png`,
/// what the drawing shows before the palette, and `{n}_{name}.after.png`, the picture in the colours of its palette. `n` is the place
/// of the view in the table. New PNGs are written to temporary files and renamed into place only after all succeed, so existing PNGs
/// are never deleted on failure (`#221`). A view that cannot be drawn is one note on the screen (`Note: …`); the others are written
/// all the same. Says how many views are in `out`, and the notes.
pub fn run(views: &[View], files: &Path, out: &Path) -> Result<(usize, Vec<String>), String> {
    let folder = Folder::read(files, views)?;
    std::fs::create_dir_all(out).map_err(|e| output::trouble(&e, out, 0))?;
    let pid = std::process::id();
    let mut temps: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut wrong: Option<String> = None;
    let made = pictures::make(views, &folder, |n, before, picture| {
        if wrong.is_some() {
            return;
        }
        let mut stage = |when: &str, colors: &[[u8; 3]]| -> Result<(), String> {
            let final_path = out.join(format!("{n}_{}.{when}.png", views[n].name));
            if final_path.is_dir() {
                return Err(format!("{}: {}", final_path.display(), output::trouble(&std::io::Error::from(std::io::ErrorKind::IsADirectory), out, 0)));
            }
            let tmp_path = out.join(format!("{n}_{}.{when}.{pid}.part", views[n].name));
            let png = pictures::png(colors, pictures::WIDE as u32, pictures::HIGH as u32)?;
            if let Err(e) = std::fs::write(&tmp_path, &png) {
                let _ = std::fs::remove_file(&tmp_path);
                return Err(format!("{}: {}", final_path.display(), output::trouble(&e, out, png.len())));
            }
            temps.push((tmp_path, final_path));
            Ok(())
        };
        wrong = stage("before", before).and_then(|()| stage("after", &picture.shown())).err();
    });
    if let Some(err) = wrong {
        for (tmp, _) in &temps {
            let _ = std::fs::remove_file(tmp);
        }
        return Err(err);
    }
    for (idx, (tmp, final_path)) in temps.iter().enumerate() {
        if let Err(e) = std::fs::rename(tmp, final_path) {
            for (rem, _) in &temps[idx..] {
                let _ = std::fs::remove_file(rem);
            }
            return Err(format!("{}: {}", final_path.display(), output::trouble(&e, out, 0)));
        }
    }
    for (n, view) in views.iter().enumerate() {
        if !made.views.contains(&n) {
            for when in ["before", "after"] {
                let _ = std::fs::remove_file(out.join(format!("{n}_{}.{when}.png", view.name)));
            }
        }
    }
    made.notes.iter().for_each(|note| println!("Note: {note}"));
    println!("{} of {} views are in {}", made.pictures.len(), views.len(), out.display());
    Ok((made.pictures.len(), made.notes))
}

#[cfg(test)]
mod tests {
    use crate::titles;
    use roomtool::titles::Saved;
    use story::{Kind, NO_ROOM};

    /// 50.1: a save names a place by its form in the story and the room it is in, and a place outdoors by the middle of its square of the
    /// world. 50.2: a view finds its room by the number the game knows its place by. The places: a room; three squares of a world, among
    /// them the last ones the story can name; and a place without a world and without a room.
    #[test]
    fn saves_and_views_find_their_place_in_a_story() {
        let mut story = story::Story::default();
        // On-disc indoor (room 2, world 0), on-disc outdoor (room 3 = land pseudo-room, world 9),
        // off-disc outdoor (room NO_ROOM, world 9), and off-disc orphan (room NO_ROOM, world 0).
        for (id, world, x, y, room) in [(0x0102u32, 0, 0, 0, 2u16), (0x0201, 9, -18, 0, 3u16), (0x0202, 9, -128, 127, NO_ROOM), (0x0203, 0, 5, 5, NO_ROOM)] {
            let form = story.define(id, Kind::Place, story.places.len());
            story.places.push(story::Place { form, world, x, y, room, ..Default::default() });
        }
        let middle = |x: f32, y: f32| Some([(x + 0.5) * titles::SQUARE, (y + 0.5) * titles::SQUARE]);
        assert_eq!(titles::saved(&story), [
            Saved { number: 0, room: 2, square: None },
            Saved { number: 1, room: NO_ROOM, square: middle(-18.0, 0.0) },
        ]);
        let rooms = titles::rooms_of(&story);
        assert_eq!((rooms.at(0x0102), rooms.at(0x0201), rooms.at(0x0202), rooms.at(0x0203), rooms.at(7)), (Some(2), None, None, None, None));
    }
}
