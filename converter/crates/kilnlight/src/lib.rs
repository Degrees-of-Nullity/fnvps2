//! Kilnlight: a small game of the project's own about a pottery, made by code from the first tile to the last word. It is what the
//! engine is tried and shown with; nothing of any other game is in it.

pub mod aim;
pub mod clay;
pub mod rats;
pub mod tale;
pub mod yard;

/// The views behind the title (docs/invariants.md, 50). `TRIAL`, the four for trying, are at the places of Kilnlight, so that everything
/// can be tried here, and are what its disc has; the table itself lies with the converter, which reads it too.
#[path = "../../fnvps2/src/titles.rs"]
pub mod views;

use room::Room;
use roomtool::disc::{self, Disc, Video};
use roomtool::titles::{Piece, Source};
use std::error::Error;

/// What Kilnlight has for the drawing of the views behind the title: its rooms, and which of them each place of its story is in.
struct Drawn<'a>(&'a tale::Tale);

impl Source for Drawn<'_> {
    fn room_of(&self, place: u32) -> Option<u16> {
        views::rooms_of(&self.0.story).at(place)
    }

    /// The room as its file has it, with every corner where the console will have it: what `fnvps2 views` draws from that file.
    fn room(&self, number: u16) -> Result<Room, String> {
        let written = self.0.rooms.get(usize::from(number)).ok_or_else(|| format!("ROOM{number:02}.DAT is not on the disc"))?.write();
        Room::read(&written).map_err(|e| format!("ROOM{number:02}.DAT: {e}"))
    }

    /// Kilnlight has no land outdoors.
    fn piece(&self, _: [f32; 2]) -> Result<Option<Piece>, String> {
        Ok(None)
    }
}

/// The files beside the rooms: story, casts, sounds, the picture for saves, and the pictures behind the title.
#[must_use]
pub fn extra(t: &tale::Tale) -> Vec<iso::File> {
    let mut files = vec![iso::File { name: "STORY.DAT".into(), data: aim::table().behind(t.story.bytes()) }];
    files.extend(t.casts.iter().enumerate().map(|(i, data)| iso::File { name: format!("CAST{i:02}.DAT"), data: data.clone() }));
    files.extend(t.looks.iter().enumerate().map(|(i, data)| iso::File { name: format!("ME{i:02}.DAT"), data: data.clone() }));
    files.push(iso::File { name: "SOUNDS.DAT".into(), data: roomtool::sounds::build() });
    files.push(roomtool::icon::file());
    let things: Vec<(u32, u8)> = t.story.items.iter().map(|i| (t.story.forms[usize::from(i.form)].id, i.kind)).collect();
    files.push(iso::File { name: "STYLE.DAT".into(), data: roomtool::style::ours_with(&things).write().expect("our own style") });
    files.push(iso::File { name: "LOADS.DAT".into(), data: roomtool::loads::kilnlight().data });
    // For tests only (`runtime/play/bot.h`): nobody else asks for it.
    let errands = tale::ERRANDS.iter().flat_map(|e| [e.0.to_le_bytes(), e.1.to_le_bytes(), e.2.to_le_bytes()].concat()).collect();
    files.push(iso::File { name: "ERRANDS.DAT".into(), data: errands });
    // The pictures behind the title, of the views for trying. A view that cannot be drawn is one note on the screen.
    let (titles, notes) = roomtool::titles::file(views::TRIAL, &Drawn(t), &views::saved(&t.story), |_, _, _| ());
    notes.iter().for_each(|n| println!("Note: {n}"));
    files.push(iso::File { name: views::FILE.into(), data: titles });
    files
}

pub fn build(engine: Vec<u8>, video: Video) -> Result<Disc, Box<dyn Error>> {
    let t = tale::make();
    disc::build(engine, video, &t.rooms, extra(&t))
}
