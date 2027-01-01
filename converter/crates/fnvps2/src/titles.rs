//! The views behind the title (`format/titles.md`, docs/invariants.md, 50): the table, and how its file goes onto a disc.
//!
//! **A view is one line in `VIEWS`.** The real ones are written there when their places are chosen. Until then it holds `TRIAL`: four for
//! trying, at places of Kilnlight (`story::small::id`), whose disc has them, so that everything can be tried here without the game.
//! `fnvps2 views` shows what each gives before a disc is made.

use roomtool::disc;
use roomtool::titles::{Saved, Shown, View, Where};
use std::f32::consts::{FRAC_PI_2, PI};
use story::small::id;
use story::{Story, NO_ROOM};

/// The name of the file of the pictures on a disc.
pub const FILE: &str = "TITLES.DAT";

/// The views behind the title, in the order in which they are shown. `at`: a place of the story, by the number the game knows it by, or
/// the land. `eye`: where the eyes of the player are, 114 above the feet, in the units of the room or of the world. `yaw`: radians,
/// anticlockwise from +x. `pitch`: radians, up at most 0.22. `hour` of the day, 0 to 24. `name`: in messages and in the names of the
/// PNGs of `fnvps2 views`. `shown`: by chance at the title, or only to a save that was made where it looks.
/// Opening hour matches `gamedata::HOUR` (15.5).
pub const VIEWS: &[View] = &[
    // 8 outdoor views shown by chance at the title (`title-views.md`, eye_z = feet_z + 114.0).
    View { at: Where::Land, eye: [-73163.0, 1312.0, 8805.0], yaw: 0.0, pitch: 0.02, hour: 15.5, name: "hill", shown: Shown::Chance },
    View { at: Where::Land, eye: [-69628.0, 3093.0, 8473.0], yaw: 0.0, pitch: 0.02, hour: 15.5, name: "street", shown: Shown::Chance },
    View { at: Where::Land, eye: [-69628.0, 3093.0, 8473.0], yaw: 1.047, pitch: 0.02, hour: 15.5, name: "porch", shown: Shown::Chance },
    View { at: Where::Land, eye: [-69059.0, -3.0, 8278.0], yaw: 1.047, pitch: 0.02, hour: 15.5, name: "tanks", shown: Shown::Chance },
    View { at: Where::Land, eye: [-69059.0, -3.0, 8278.0], yaw: PI, pitch: 0.02, hour: 15.5, name: "wind_pump", shown: Shown::Chance },
    View { at: Where::Land, eye: [-68847.0, -4103.0, 8220.0], yaw: 2.094, pitch: 0.02, hour: 15.5, name: "houses", shown: Shown::Chance },
    View { at: Where::Land, eye: [-67756.0, -11699.0, 7738.0], yaw: 4.189, pitch: 0.02, hour: 15.5, name: "spring", shown: Shown::Chance },
    View { at: Where::Land, eye: [-65817.0, -13955.0, 7584.0], yaw: 5.236, pitch: 0.02, hour: 15.5, name: "open_land", shown: Shown::Chance },
    // 4 indoor views shown by chance at the title: ROOM04, ROOM06, ROOM09, ROOM05.
    View { at: Where::Room(0x0010_57F1), eye: [-13.77, 598.76, 658.53], yaw: PI, pitch: 0.0, hour: 15.5, name: "room04", shown: Shown::Chance },
    View { at: Where::Room(0x0010_6185), eye: [132.97, -821.70, 3570.00], yaw: FRAC_PI_2, pitch: 0.0, hour: 15.5, name: "room06", shown: Shown::Chance },
    View { at: Where::Room(0x0010_AAFC), eye: [-2.25, 587.05, 657.16], yaw: PI, pitch: 0.0, hour: 15.5, name: "room09", shown: Shown::Chance },
    View { at: Where::Room(0x0010_5CF7), eye: [274.36, -640.94, 2418.00], yaw: 3.13079, pitch: 0.0, hour: 15.5, name: "room05", shown: Shown::Chance },
    // 7 remaining opening rooms for save previews only: ROOM00, ROOM01, ROOM02, ROOM03, ROOM07, ROOM08, ROOM10.
    View { at: Where::Room(0x0010_3DF9), eye: [2353.82, 1601.91, 7474.00], yaw: PI, pitch: 0.0, hour: 15.5, name: "room00", shown: Shown::Place },
    View { at: Where::Room(0x0010_55E1), eye: [880.00, -632.00, 2442.00], yaw: 0.95, pitch: 0.0, hour: 15.5, name: "room01", shown: Shown::Place },
    View { at: Where::Room(0x0010_5619), eye: [630.40, -246.43, 2418.00], yaw: 4.71238, pitch: 0.0, hour: 15.5, name: "room02", shown: Shown::Place },
    View { at: Where::Room(0x0010_5659), eye: [636.76, -112.39, 2419.00], yaw: 4.20, pitch: 0.0, hour: 15.5, name: "room03", shown: Shown::Place },
    View { at: Where::Room(0x0010_8F39), eye: [724.00, -480.00, 3442.00], yaw: 3.70, pitch: 0.0, hour: 15.5, name: "room07", shown: Shown::Place },
    View { at: Where::Room(0x0010_9038), eye: [511.38, -5950.79, 7666.00], yaw: FRAC_PI_2, pitch: 0.0, hour: 15.5, name: "room08", shown: Shown::Place },
    View { at: Where::Room(0x0015_3159), eye: [384.00, 7056.00, 498.10], yaw: FRAC_PI_2, pitch: 0.0, hour: 15.5, name: "room10", shown: Shown::Place },
];

/// Four views for trying, at places of Kilnlight: the table of its disc, and what the tests draw.
pub const TRIAL: &[View] = &[
    View { at: Where::Room(id::HALL), eye: [-360.0, -40.0, 114.0], yaw: 0.0, pitch: 0.03, hour: 12.0, name: "kiln", shown: Shown::Chance },
    View { at: Where::Room(id::HALL), eye: [-200.0, 0.0, 114.0], yaw: 0.05, pitch: 0.04, hour: 6.5, name: "shelves", shown: Shown::Chance },
    View { at: Where::Room(id::YARD), eye: [-150.0, -200.0, 114.0], yaw: 0.2, pitch: 0.08, hour: 6.5, name: "well", shown: Shown::Chance },
    View { at: Where::Room(id::YARD), eye: [200.0, -230.0, 114.0], yaw: 2.4, pitch: 0.08, hour: 18.0, name: "gate", shown: Shown::Place },
];
/// Which room each place of a story is in, by the number the game knows the place by. A place that is outdoors, or whose room is not
/// found, has none.
#[derive(Default)]
pub struct Rooms(Vec<(u32, u16)>);

impl Rooms {
    /// Of the places of a story: the number of each on-disc indoor room (excluding outdoor pseudo-room and `NO_ROOM`).
    pub fn of(places: impl IntoIterator<Item = (u32, u16)>) -> Rooms {
        Rooms(places.into_iter().filter(|(_, room)| *room != NO_ROOM).collect())
    }

    pub fn at(&self, place: u32) -> Option<u16> {
        self.0.iter().find(|p| p.0 == place).map(|p| p.1)
    }
}

/// Of the on-disc indoor places of a story as the opening fills them in (`world == 0 && room != NO_ROOM`).
pub fn rooms_of(story: &Story) -> Rooms {
    Rooms::of(story.places.iter().filter(|p| p.world == 0 && p.room != NO_ROOM).map(|p| (story.forms[p.form as usize].id, p.room)))
}

/// A place outdoors is a square of the world of this many units, as the console counts it (`SQUARE` in `runtime/play/play.cpp`). The
/// pieces of the land are smaller: a place outdoors has up to four of them.
pub const SQUARE: f32 = 4096.0;

/// The on-disc places of a story as saves name them (`format/save.md`): off-disc places (`room == NO_ROOM`) are skipped;
/// on-disc outdoor places (`world != 0`) map by the middle of their world square instead of the land pseudo-room.
pub fn saved(story: &Story) -> Vec<Saved> {
    story
        .places
        .iter()
        .filter(|p| p.room != NO_ROOM)
        .map(|p| {
            if p.world != 0 {
                Saved {
                    number: p.form,
                    room: NO_ROOM,
                    square: Some(std::array::from_fn(|k| (f32::from([p.x, p.y][k]) + 0.5) * SQUARE)),
                }
            } else {
                Saved { number: p.form, room: p.room, square: None }
            }
        })
        .collect()
}

/// Puts the file of the pictures at the end of a disc's list of files. The disc allows up to two root sectors when `SYSTEM.CNF` and the
/// boot file stay in sector 0 (`iso::plan_ps2_disc`, law 52.1); when the root list is full, the pictures are left out with one note and
/// the disc is made all the same.
pub fn attach(files: Vec<iso::File>, titles: Vec<u8>, boot: &str) -> (Vec<iso::File>, Option<String>) {
    // The length of the list depends on the names alone, so no data is copied to measure it.
    let named = |name: &str| iso::File { name: name.into(), data: Vec::new() };
    let list: Vec<iso::File> = files.iter().map(|f| named(&f.name)).chain([named(FILE)]).collect();
    match iso::plan_ps2_disc(disc::VOLUME, boot, b"\x7fELF".to_vec(), list, None) {
        Err(why) if why.contains("too many") => (files, Some(format!("{FILE} is left out: the list of files of the disc is full."))),
        // Anything else that is wrong with a name is said by the one who plans the disc.
        _ => {
            let mut files = files;
            files.push(iso::File { name: FILE.into(), data: titles });
            (files, None)
        }
    }
}
