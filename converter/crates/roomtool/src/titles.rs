//! The pictures behind the title (`format/titles.md`): the file, the drawing and the palette.
use crate::style::gs_index;
use rayon::prelude::*;
use room::{Alpha, Collision, Indexed, Room};

pub const WIDE: usize = 512;
pub const HIGH: usize = 256;
pub const SECTOR: usize = 2048;
/// A picture is 65 sectors: its colours, its texels, and zeros.
pub const PICTURE_SECTORS: usize = 65;
pub const MOST: usize = 32;
/// Where the places of saves lie in sector 0; how many there are stands two bytes before, and zero after it.
pub const PLACES_AT: usize = 16 + 8 * MOST + 4;
/// The most places of saves that sector 0 holds: the rest of the sector, four bytes each.
pub const MOST_PLACES: usize = (SECTOR - PLACES_AT) / 4;
/// What the CRC of a picture covers: its 1,024 bytes of colours and its 131,072 of texels.
pub const CRC_BYTES: usize = 1024 + WIDE * HIGH;

/// One picture of 512 x 256 texels and its 256 colours: a texel says which.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub colors: [[u8; 3]; 256],
    pub texels: Vec<u8>,
}

/// The CRC-32 of a ZIP file, as `runtime/core/crc.h` counts it.
#[must_use]
pub fn crc32(bytes: &[u8]) -> u32 {
    const HALF: [u32; 16] = [0x00000000, 0x1db71064, 0x3b6e20c8, 0x26d930ac, 0x76dc4190, 0x6b6b51f4, 0x4db26158, 0x5005713c, 0xedb88320, 0xf00f9344, 0xd6d6a3e8, 0xcb61b38c,
        0x9b64c2b0, 0x86d3d2d4, 0xa00ae278, 0xbdbdf21c];
    let mut c = !0u32;
    for b in bytes {
        c ^= u32::from(*b);
        c = c >> 4 ^ HALF[(c & 15) as usize];
        c = c >> 4 ^ HALF[(c & 15) as usize];
    }
    !c
}

/// The file `TITLES.DAT` of these pictures, each of 512 x 256 texels: the first `chance` of them are for the title by chance. `places`: for each
/// place of a save, its number and its picture, by number, rising, none twice. What the console's check would refuse is refused here.
pub fn write(pictures: &[Picture], chance: usize, places: &[(u16, u8)]) -> Result<Vec<u8>, String> {
    if pictures.len() > MOST {
        return Err(format!("{} pictures for the title: a file holds at most {MOST}", pictures.len()));
    }
    if chance > pictures.len() {
        return Err(format!("{chance} pictures for the title by chance, and there are {}", pictures.len()));
    }
    for p in pictures {
        if p.texels.len() != WIDE * HIGH {
            return Err(format!("a picture of {} texels for the title: wanted {WIDE} x {HIGH}", p.texels.len()));
        }
    }
    if places.len() > MOST_PLACES {
        return Err(format!("{} places for the pictures of the title: sector 0 holds at most {MOST_PLACES}", places.len()));
    }
    for (n, &(number, picture)) in places.iter().enumerate() {
        if picture as usize >= pictures.len() || n > 0 && number <= places[n - 1].0 {
            return Err(format!("place {number} has picture {picture}, or the places do not rise: the file has {} pictures", pictures.len()));
        }
    }
    let mut file = vec![0u8; (1 + pictures.len() * PICTURE_SECTORS) * SECTOR];
    file[..4].copy_from_slice(b"TITL");
    for (at, value) in [(4, 2u32), (8, pictures.len() as u32), (12, chance as u32)] {
        file[at..at + 4].copy_from_slice(&value.to_le_bytes());
    }
    file[PLACES_AT - 4..PLACES_AT - 2].copy_from_slice(&(places.len() as u16).to_le_bytes());
    for (at, &(number, picture)) in places.iter().enumerate().map(|(n, p)| (PLACES_AT + 4 * n, p)) {
        file[at..at + 4].copy_from_slice(&[number.to_le_bytes(), [picture, 0]].concat());
    }
    for (n, p) in pictures.iter().enumerate() {
        let at = (1 + n * PICTURE_SECTORS) * SECTOR;
        // The colours as the palettes of the rooms lie on the disc.
        for (k, [r, g, b]) in p.colors.iter().enumerate() {
            file[at + 4 * gs_index(k)..at + 4 * gs_index(k) + 4].copy_from_slice(&[*r, *g, *b, 0x80]);
        }
        file[at + 1024..at + CRC_BYTES].copy_from_slice(&p.texels);
        file[16 + 8 * n..20 + 8 * n].copy_from_slice(&((at / SECTOR) as u32).to_le_bytes());
        let crc = crc32(&file[at..at + CRC_BYTES]).to_le_bytes();
        file[20 + 8 * n..24 + 8 * n].copy_from_slice(&crc);
    }
    Ok(file)
}

/// A place of the story that is outdoors has no room (`story::NO_ROOM`).
pub const NO_ROOM: u16 = 0xffff;

/// Where a view of the table is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Where {
    /// In the room of a place of the story, by the number the game knows it by: the eye is in the room's own units.
    Room(u32),
    /// Outdoors, in the land at the eye: the eye is in the units of the world.
    Land,
}

/// What a view is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    /// Behind the title, by chance.
    Chance,
    /// Only for saves made in its place.
    Place,
}

/// One view of the table (`fnvps2/src/titles.rs`): one line there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub at: Where,
    pub eye: [f32; 3],
    /// Radians, anticlockwise from +x; z is up.
    pub yaw: f32,
    pub pitch: f32,
    pub hour: f32,
    /// For messages, and for the names of its PNGs.
    pub name: &'static str,
    pub shown: Shown,
}

impl View {
    /// Where the view looks from, and at what hour.
    #[must_use]
    pub fn look(&self) -> Look {
        Look { eye: self.eye, yaw: self.yaw, pitch: self.pitch, hour: self.hour }
    }
}

/// A place as a save names it (`format/save.md`): its number, and where it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Saved {
    /// The number of the place as a save has it: its form in `STORY.DAT`.
    pub number: u16,
    /// The room of the disc it is in; `NO_ROOM` outdoors.
    pub room: u16,
    /// Outdoors: the middle of its square, in the units of the world.
    pub square: Option<[f32; 2]>,
}

/// What is on the disc, as the drawing needs it: what the opening has read, or a folder with the disc's files.
pub trait Source {
    /// The room a place of the story is in, by the number of its file; None when the place is not on the disc.
    fn room_of(&self, place: u32) -> Option<u16>;
    /// A room of the disc by the number of its file.
    fn room(&self, number: u16) -> Result<Room, String>;
    /// The piece of the land at a point of the world; None where the land has no piece.
    fn piece(&self, at: [f32; 2]) -> Result<Option<Piece>, String>;
}

/// A piece of the land, as a view outdoors needs it.
#[derive(Debug)]
pub struct Piece {
    /// Its square: views in one piece read it once.
    pub square: usize,
    /// What it draws, in units that begin at `origin`.
    pub room: Room,
    /// Where its units begin, in the units of the world. Its solids are in the units of the world, as in play.
    pub origin: [f32; 3],
}

/// For each place of a save that has a picture, its number and its picture (`format/titles.md`); `pictures` says of which view each
/// picture was drawn. A room has the first picture drawn in it; a square of land has the outdoor picture whose eye is nearest to the
/// middle of the square. By number, rising; where more than `MOST_PLACES` have a picture, those nearest to the eye of their picture stay.
pub fn places(source: &dyn Source, saved: &[Saved], views: &[View], pictures: &[usize]) -> Vec<(u16, u8)> {
    let rooms: Vec<Option<u16>> = pictures.iter().map(|&v| if let Where::Room(place) = views[v].at { source.room_of(place) } else { None }).collect();
    let mut had: Vec<(u16, u8, f32)> = Vec::new();
    for s in saved {
        if s.number == 0 {
            continue;
        }
        let found = if s.room != NO_ROOM {
            // As near as can be: the picture was drawn in this very room.
            rooms.iter().position(|room| *room == Some(s.room)).map(|n| (n as u8, 0.0))
        } else if let Some(square) = s.square {
            pictures.iter().enumerate().filter(|&(_, &v)| views[v].at == Where::Land).map(|(n, &v)| (n as u8, gap(views[v].eye, square))).min_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)))
        } else {
            None
        };
        if let Some((picture, far)) = found {
            had.push((s.number, picture, far));
        }
    }
    had.sort_by(|a, b| a.2.total_cmp(&b.2).then(a.1.cmp(&b.1)).then(a.0.cmp(&b.0)));
    had.truncate(MOST_PLACES);
    had.sort_by_key(|h| h.0);
    had.iter().map(|h| (h.0, h.1)).collect()
}

/// How far the eye of a view is from a point of the ground.
fn gap(eye: [f32; 3], at: [f32; 2]) -> f32 {
    ((eye[0] - at[0]).powi(2) + (eye[1] - at[1]).powi(2)).sqrt()
}

/// What came of a table of views.
pub struct Made {
    /// The pictures that could be drawn.
    pub pictures: Vec<Picture>,
    /// The view of the table each picture was drawn from.
    pub views: Vec<usize>,
    /// How many of the pictures, from the first, are for the title by chance.
    pub chance: usize,
    /// One for each view left out, with its name, in the order of the table.
    pub notes: Vec<String>,
}

/// Draws the views of a table that can be drawn, and tells `each` of every picture: its view, what it shows before the palette, and
/// the picture after it. Those for the title by chance come first, wherever they are in the table. A view that cannot be drawn is left
/// out with one note: its place is not on the disc, there is no piece of the land at its eye, the eye is inside a wall
/// (`in_a_wall`), under the ground (`under_the_ground`), or its picture is nearly all of one colour (`one_colour`). A reader or a
/// drawing that stops is one note too: nothing here keeps a disc from being made.
pub fn make(views: &[View], source: &dyn Source, mut each: impl FnMut(usize, &[[u8; 3]], &Picture)) -> Made {
    let mut made = Made { pictures: Vec::new(), views: Vec::new(), chance: 0, notes: Vec::new() };
    let mut left_out: Vec<(usize, String)> = Vec::new();
    // The last room of the disc and the last piece of the land that were read: a view reads again only when it is in another one.
    let (mut room, mut piece) = (None, None);
    let order = (0..views.len()).filter(|&n| views[n].shown == Shown::Chance).chain((0..views.len()).filter(|&n| views[n].shown == Shown::Place));
    for n in order {
        let drawn = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| draw_view(&views[n], source, &mut room, &mut piece)));
        match drawn {
            Ok(Ok((colors, picture))) => {
                made.chance += usize::from(views[n].shown == Shown::Chance);
                made.views.push(n);
                made.pictures.push(picture);
                each(n, &colors, &made.pictures[made.pictures.len() - 1]);
            }
            Ok(Err(note)) => left_out.push((n, note)),
            Err(panic) => left_out.push((n, format!("{}: its reader or its drawing stopped: {}", views[n].name, said(&panic)))),
        }
    }
    left_out.sort_by_key(|(n, _)| *n);
    made.notes = left_out.into_iter().map(|(_, note)| note).collect();
    made
}

/// The file of the pictures (`format/titles.md`) of a table of views: what `make` draws, with the places of saves. No view could be drawn,
/// or what was drawn cannot be written as the format says: a file without pictures, which the console takes. The notes are those of
/// `make`, and one more when the pictures are not in the file. Nothing here stops: a reader or a drawing that stops is one note too.
pub fn file(views: &[View], source: &dyn Source, saved: &[Saved], each: impl FnMut(usize, &[[u8; 3]], &Picture)) -> (Vec<u8>, Vec<String>) {
    let none = || write(&[], 0, &[]).expect("a file without pictures or places is written");
    let drawn = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let made = make(views, source, each);
        (made.pictures, made.chance, places(source, saved, views, &made.views), made.notes)
    }));
    let (pictures, chance, places, mut notes) = match drawn {
        Ok(drawn) => drawn,
        Err(panic) => return (none(), vec![format!("the pictures behind the title are left out: {}", said(&panic))]),
    };
    match write(&pictures, chance, &places) {
        Ok(file) => (file, notes),
        Err(why) => {
            notes.push(format!("the pictures behind the title are not in their file: {why}"));
            (none(), notes)
        }
    }
}

/// What a panic said, when it said something. What `catch_unwind` gives is a box. In it is what the panic was given: a `String` or a
/// `&'static str`, or the same in a box of its own (as this toolchain gives it). Boxes are opened here, whichever way it comes.
fn said(panic: &(dyn std::any::Any + Send)) -> String {
    let mut payload: &(dyn std::any::Any + Send) = panic;
    while let Some(inner) = payload.downcast_ref::<Box<dyn std::any::Any + Send>>() {
        payload = inner.as_ref();
    }
    if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else {
        "nothing was said".into()
    }
}

/// One view: what it shows before the palette and after it, or the note that says why it cannot be drawn. `room` and `piece` are the
/// last room of the disc and the last piece of the land that were read.
fn draw_view(view: &View, source: &dyn Source, room: &mut Option<(u16, Room)>, piece: &mut Option<Piece>) -> Result<(Vec<[u8; 3]>, Picture), String> {
    let note = |what: String| format!("{}: {what}", view.name);
    // What is drawn, and the eye in its units.
    let (drawn, eye) = match view.at {
        Where::Room(place) => {
            let Some(number) = source.room_of(place).filter(|number| *number != NO_ROOM) else { return Err(note(format!("place {place} is not on the disc"))) };
            if room.as_ref().is_none_or(|(n, _)| *n != number) {
                *room = Some((number, source.room(number).map_err(note)?));
            }
            (&room.as_ref().expect("read just now").1, view.eye)
        }
        Where::Land => {
            // Its solids are where the piece is in the world; what it draws is counted from where the piece begins.
            let Some(found) = source.piece([view.eye[0], view.eye[1]]).map_err(note)? else { return Err(note("the land has no piece where the eye is".into())) };
            if piece.as_ref().is_none_or(|held| held.square != found.square) {
                *piece = Some(found);
            }
            let held = piece.as_ref().expect("read just now");
            (&held.room, std::array::from_fn(|k| view.eye[k] - held.origin[k]))
        }
    };
    // The solids are in the units of the world, where the eye of a view outdoors is.
    let solids_at = if view.at == Where::Land { view.eye } else { eye };
    if in_a_wall(&drawn.collision, solids_at) {
        return Err(note("the eye is inside a wall".into()));
    }
    if under_the_ground(&drawn.collision, solids_at) {
        return Err(note("the eye is under the ground".into()));
    }
    let colors = draw(drawn, view.at == Where::Land, &Look { eye, ..view.look() });
    if one_colour(&colors) {
        return Err(note("the picture is nearly all of one colour".into()));
    }
    let picture = quantize(&colors);
    Ok((colors, picture))
}

/// How near to the eye something solid must be on both sides of a line through it: under a player's radius (`PLAYER_RADIUS`, 18, in
/// `runtime/core/player.h`), so that wherever one can stand nothing is found.
const BESIDE: f32 = 16.0;
/// 1 over the square root of 2: as far on a diagonal.
const SLANT: f32 = std::f32::consts::FRAC_1_SQRT_2;

/// Whether the eye is inside a wall: something solid within `BESIDE` of it at both ends of one of four lines through it (level, across
/// and the two diagonals). Wherever a player can stand, nothing solid is within a radius of the eye, so this never comes there.
#[must_use]
pub fn in_a_wall(collision: &Collision, eye: [f32; 3]) -> bool {
    [[1.0, 0.0], [0.0, 1.0], [SLANT, SLANT], [SLANT, -SLANT]].iter().any(|&[x, y]| {
        let far = [eye[0] + BESIDE * x, eye[1] + BESIDE * y, eye[2]];
        let back = [2.0 * eye[0] - far[0], 2.0 * eye[1] - far[1], eye[2]];
        collision.between(eye, far) && collision.between(eye, back)
    })
}

/// Where the upright line through a point crosses a triangle, or None: at what height.
fn crossing(t: &[[f32; 3]; 3], at: [f32; 2]) -> Option<f32> {
    let (u, v) = ([t[1][0] - t[0][0], t[1][1] - t[0][1]], [t[2][0] - t[0][0], t[2][1] - t[0][1]]);
    let det = u[0] * v[1] - v[0] * u[1];
    if det.abs() < 1e-6 {
        return None; // on edge
    }
    let p = [at[0] - t[0][0], at[1] - t[0][1]];
    let (a, b) = ((p[0] * v[1] - v[0] * p[1]) / det, (u[0] * p[1] - p[0] * u[1]) / det);
    (a >= 0.0 && b >= 0.0 && a + b <= 1.0).then(|| t[0][2] + a * (t[1][2] - t[0][2]) + b * (t[2][2] - t[0][2]))
}

/// Whether the eye is under the ground: the lowest thing solid above it is a surface to stand on (the side it shows points up), and
/// there is none below it. In a room a roof is such a surface too, but a floor is under the eye there.
#[must_use]
pub fn under_the_ground(collision: &Collision, eye: [f32; 3]) -> bool {
    let cell = |v: f32, k: usize| (((v - collision.origin[k]) / collision.cell).max(0.0) as u32).min(collision.size[k] - 1);
    let column = (cell(eye[1], 1) * collision.size[0] + cell(eye[0], 0)) as usize;
    let (mut above, mut below) = (None, false);
    for &t in &collision.indices[collision.starts[column] as usize..collision.starts[column + 1] as usize] {
        let triangle = &collision.triangles[usize::from(t)];
        if let Some(z) = crossing(triangle, [eye[0], eye[1]]) {
            if z <= eye[2] {
                below = true;
            } else if above.is_none_or(|(low, _)| z < low) {
                above = Some((z, room::collision::normal(triangle).map_or(0.0, |n| n[2])));
            }
        }
    }
    above.is_some_and(|(_, up)| up > 0.0) && !below
}

/// The part of a picture, in 100, that lies in the band of 32 levels of red, green and blue that most of its texels are in.
fn one_band(colors: &[[u8; 3]]) -> u32 {
    let mut bands = [0u32; 512];
    for c in colors {
        bands[usize::from(c[0] >> 5) << 6 | usize::from(c[1] >> 5) << 3 | usize::from(c[2] >> 5)] += 1;
    }
    bands.iter().map(|n| 100 * *n).max().unwrap_or(0) / colors.len().max(1) as u32
}

/// Whether a picture is nearly all of one colour: in 98 of its 100 texels, red, green and blue each lie in one band of 32 levels.
#[must_use]
pub fn one_colour(colors: &[[u8; 3]]) -> bool {
    one_band(colors) >= 98
}

/// Where a view looks from, and at what hour.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub eye: [f32; 3],
    /// Radians, anticlockwise from +x; z is up.
    pub yaw: f32,
    pub pitch: f32,
    pub hour: f32,
}

/// One hour of the console's table (`runtime/core/daylight.cpp`): the land and the sky by it, the sky behind everything, and the glow over the horizon.
struct Key {
    hour: f32,
    land: [f32; 3],
    sky: [f32; 3],
    back: [u8; 3],
    band: [u8; 4],
}

const KEYS: [Key; 9] = [
    Key { hour: 0.0, land: [0.26, 0.31, 0.42], sky: [0.12, 0.15, 0.28], back: [22, 26, 46], band: [36, 48, 84, 34] },
    Key { hour: 5.5, land: [0.34, 0.34, 0.44], sky: [0.22, 0.21, 0.34], back: [44, 42, 68], band: [96, 72, 108, 36] },
    Key { hour: 6.5, land: [0.78, 0.66, 0.56], sky: [0.72, 0.58, 0.52], back: [188, 148, 132], band: [228, 152, 108, 44] },
    Key { hour: 8.0, land: [0.94, 0.92, 0.88], sky: [0.94, 0.94, 0.92], back: [224, 224, 198], band: [238, 220, 180, 14] },
    Key { hour: 12.0, land: [1.0, 1.0, 1.0], sky: [1.0, 1.0, 1.0], back: [245, 248, 210], band: [194, 212, 228, 10] },
    Key { hour: 15.5, land: [1.0, 1.0, 1.0], sky: [1.0, 1.0, 1.0], back: [255, 248, 178], band: [0, 0, 0, 0] },
    Key { hour: 18.0, land: [0.96, 0.91, 0.84], sky: [0.92, 0.86, 0.80], back: [246, 224, 168], band: [232, 176, 118, 20] },
    Key { hour: 19.5, land: [0.76, 0.56, 0.46], sky: [0.68, 0.46, 0.46], back: [196, 128, 104], band: [232, 124, 76, 48] },
    Key { hour: 22.0, land: [0.26, 0.31, 0.42], sky: [0.12, 0.15, 0.28], back: [22, 26, 46], band: [36, 48, 84, 34] },
];
/// 15:30 leaves everything as it is.
const AS_IS: f32 = 15.5;
/// The sky may be drawn twice as bright: its corners are 128 (`DAY_SKY_MAX`).
const SKY_MOST: f32 = 1.99;

/// Between `lo` and `hi`, as the console counts it.
fn within(v: f32, lo: f32, hi: f32) -> f32 {
    if v < lo {
        lo
    } else if v > hi {
        hi
    } else {
        v
    }
}

/// `a` to `b`, the part `t` of the way.
fn part(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// `a` to `b`, rounded, and at most `most`.
fn shade(a: u8, b: u8, t: f32, most: u8) -> u8 {
    within(part(f32::from(a), f32::from(b), t) + 0.5, 0.0, f32::from(most)) as u8
}

/// The hour on the clock, 0 to 24; outside the clock it is 15:30.
fn on_clock(hour: f32) -> f32 {
    // Not a number, or without end: the console says the same of them (`!(hour - hour == 0.0f)`).
    if !hour.is_finite() {
        return AS_IS;
    }
    let h = hour % 24.0;
    let h = if h < 0.0 { h + 24.0 } else { h };
    if h >= 24.0 { 0.0 } else { h }
}

/// The two hours of the table that `h` lies between, and how far it is from the first to the second.
fn stretch(h: f32) -> (usize, usize, f32) {
    let (mut first, mut second) = (KEYS.len() - 1, 0);
    let mut span = 24.0 - KEYS[first].hour + KEYS[second].hour;
    let mut off = if h >= KEYS[first].hour { h - KEYS[first].hour } else { h + (24.0 - KEYS[first].hour) };
    for i in 0..KEYS.len() - 1 {
        if h >= KEYS[i].hour && h <= KEYS[i + 1].hour {
            (first, second) = (i, i + 1);
            (span, off) = (KEYS[second].hour - KEYS[first].hour, h - KEYS[first].hour);
            break;
        }
    }
    (first, second, if span > 0.0 { within(off / span, 0.0, 1.0) } else { 0.0 })
}

/// The light of an hour as the console has it (`runtime/core/daylight.cpp`, `haze.h` and `play.cpp`), to the bit.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// The light of the day is on: on the land at every hour but 15:30. Indoors it never is.
    pub day: bool,
    /// The land is drawn in it; 1 leaves all as it is.
    pub land: [f32; 3],
    /// The sky of the land is drawn in it.
    pub sky: [f32; 3],
    /// Behind everything: the sky of the hour on the land, and otherwise the room's own colour.
    pub clear: [u8; 3],
    /// The glow over the horizon and how much of it shows, 0 to 128.
    pub band: [u8; 4],
    /// What far things fade into: nothing indoors.
    pub haze: Option<[u8; 3]>,
}

/// The light of `hour` on the land, or in a room whose colour behind everything is `background`; as with day and night on.
pub fn light(hour: f32, land: bool, background: [u8; 3]) -> Light {
    let h = on_clock(hour);
    let (first, second, t) = stretch(h);
    let (a, b) = (&KEYS[first], &KEYS[second]);
    let mut out = Light { day: land && (h - AS_IS).abs() >= 1e-4, land: [1.0; 3], sky: [1.0; 3], clear: background, band: [0; 4], haze: None };
    if out.day {
        for c in 0..3 {
            out.land[c] = within(part(a.land[c], b.land[c], t), 0.0, 1.0);
            out.sky[c] = within(part(a.sky[c], b.sky[c], t), 0.0, SKY_MOST);
            out.clear[c] = shade(a.back[c], b.back[c], t, 255);
            out.band[c] = shade(a.band[c], b.band[c], t, 255);
        }
        out.band[3] = shade(a.band[3], b.band[3], t, 128);
    }
    if land {
        // The low sky in the tint of the hour, with the glow over it.
        let glow = f32::from(out.band[3]) / 128.0 * GLOW_LOW;
        out.haze = Some(std::array::from_fn(|c| within(part(f32::from(LOW_SKY[c]) * out.sky[c], f32::from(out.band[c]), glow) + 0.5, 0.0, 255.0) as u8));
    }
    out
}

/// The console's screen: 512 x 448 dots, 75 degrees across (`runtime/core/view.cpp`); Dots for one unit at the distance of one.
const FX: f64 = (256.0f32 / SLANT_OF_VIEW) as f64;
const FY: f64 = (256.0f32 / SLANT_OF_VIEW * (448.0f32 / 3.0f32) / (512.0f32 / 4.0f32)) as f64;
/// The console's `0.76732699f` there, which is this number as a `f32`.
const SLANT_OF_VIEW: f32 = 0.767_327;
/// Nothing nearer than this is drawn (`VIEW_NEAR`).
const NEAR: f64 = 6.0;
/// Depth as the console counts it: 12 x 2046.875 over the distance, cut to sixteenths (`chain.cpp`). What is blended or added
/// counts `LIFT` nearer, and so lies over the solid thing at its own distance.
const DEPTH: f64 = 12.0 * 65500.0 / 32.0;
const LIFT: f64 = 6.0 / 16.0;
/// A texel is one dot wide and 1.75 dots high, over the 4:3 screen: the mean of 4 x 7 points of the canvas.
const ACROSS: usize = 4;
const DOWN: usize = 7;
const COLUMNS: usize = WIDE * ACROSS;
const LINES: usize = HIGH * DOWN;
/// The haze of the land (`runtime/core/haze.h`): the fog byte at a corner is the base and the slope of its distance. 255 leaves a colour as it is; under 128 it fades.
const HAZE_NEAR: f32 = 2048.0;
const HAZE_FAR: f32 = 16_384.0;
const HAZE_SLOPE: f32 = -255.0 / (HAZE_FAR - HAZE_NEAR);
const HAZE_BASE: f32 = 255.0 * HAZE_FAR / (HAZE_FAR - HAZE_NEAR);
/// The sky just above the land without a tint, and how much of the glow is left there (`DAY_LOW_SKY`, `DAY_GLOW_LOW`).
const LOW_SKY: [u8; 3] = [190, 179, 149];
const GLOW_LOW: f32 = 0.75;
/// The glow over the horizon lies this far around the eye (`DAY_BAND_FAR`).
const GLOW_FAR: f64 = 88_000.0;
/// A sky is a texture of 256 x 128 over a batch this long in one direction (`DAY_SKY_MIN_SPAN`); At most four.
const SKY_SPAN: f32 = 22_500.0;
const MOST_SKY: usize = 4;

/// What a triangle is drawn as: solid, with or without holes; blended; added; the glow over the horizon.
const SOLID: u8 = 0;
const GLASS: u8 = 1;
const ADDED: u8 = 2;
const GLOW: u8 = 3;

/// A corner of a triangle on the canvas.
#[derive(Clone, Copy)]
struct Corner {
    /// In points of the canvas, and 1 over how far ahead of the eye it is.
    at: [f64; 2],
    inv: f64,
    /// Larger is nearer: what the console tests.
    depth: f64,
    /// In texels of the texture.
    uv: [f64; 2],
    /// The light of the corner on its texel, 0 to 255.
    color: [f64; 3],
    /// The haze at the corner, 0 to 255.
    fog: f64,
    /// How much of the corner shows, 0 to 128.
    alpha: f64,
}

impl Corner {
    /// A corner `place` in the view: right, up and ahead of the eye. None within `NEAR` of the eye.
    fn new(place: [f64; 3], lift: f64) -> Option<Corner> {
        if place[2] < NEAR {
            return None;
        }
        let inv = 1.0 / place[2];
        Some(Corner {
            at: [COLUMNS as f64 / 2.0 + place[0] * inv * (ACROSS as f64 * FX), LINES as f64 / 2.0 - place[1] * inv * (ACROSS as f64 * FY)],
            inv,
            depth: ((DEPTH * inv + lift) * 16.0).floor() / 16.0,
            uv: [0.0; 2],
            color: [0.0; 3],
            fog: 255.0,
            alpha: 128.0,
        })
    }
}

#[derive(Clone, Copy)]
struct Triangle {
    c: [Corner; 3],
    kind: u8,
    texture: u32,
    /// The first point of the canvas it may cover, and one past the last.
    from: [usize; 2],
    to: [usize; 2],
}

/// The triangles laid on the canvas, and for each row of texels those that reach it, in the order they are drawn.
struct Canvas {
    triangles: Vec<Triangle>,
    rows: Vec<Vec<u32>>,
}

impl Canvas {
    fn lay(&mut self, c: [Corner; 3], kind: u8, texture: u32) {
        let low = |k: usize| c.iter().map(|c| c.at[k]).fold(f64::INFINITY, f64::min);
        let high = |k: usize| c.iter().map(|c| c.at[k]).fold(f64::NEG_INFINITY, f64::max);
        let from = [low(0).floor().max(0.0) as usize, low(1).floor().max(0.0) as usize];
        let to = [(high(0).ceil().max(0.0) as usize).min(COLUMNS), (high(1).ceil().max(0.0) as usize).min(LINES)];
        if from[0] >= to[0] || from[1] >= to[1] {
            return;
        }
        let index = self.triangles.len() as u32;
        for row in from[1] / DOWN..=(to[1] - 1) / DOWN {
            self.rows[row].push(index);
        }
        self.triangles.push(Triangle { c, kind, texture, from, to });
    }
}

/// Where a view looks from: what is right, up and ahead of its eye.
struct Lens {
    eye: [f64; 3],
    right: [f64; 3],
    up: [f64; 3],
    ahead: [f64; 3],
}

impl Lens {
    /// A place of the room in the view: right, up and ahead of the eye.
    fn see(&self, p: [f64; 3]) -> [f64; 3] {
        let d = std::array::from_fn::<f64, 3, _>(|k| p[k] - self.eye[k]);
        let dot = |b: [f64; 3]| d[0] * b[0] + d[1] * b[1] + d[2] * b[2];
        [dot(self.right), dot(self.up), dot(self.ahead)]
    }
}

/// A corner of the room in the view, before it is put on the canvas.
#[derive(Clone, Copy)]
struct Seen {
    /// Right, up and ahead of the eye.
    place: [f64; 3],
    uv: [f64; 2],
    color: [f64; 3],
    fog: f64,
}

impl Seen {
    /// The part `k` of the way from this one to `other`.
    fn toward(self, other: Seen, k: f64) -> Seen {
        let line = |a: [f64; 3], b: [f64; 3]| std::array::from_fn::<f64, 3, _>(|i| a[i] + (b[i] - a[i]) * k);
        Seen { place: line(self.place, other.place), color: line(self.color, other.color), uv: std::array::from_fn(|i| self.uv[i] + (other.uv[i] - self.uv[i]) * k), fog: self.fog + (other.fog - self.fog) * k }
    }
}

/// The textures that are the sky of a piece of the land (`day_find_sky`), among the solid batches; the rest is `u32::MAX`.
fn sky_of(room: &Room) -> [u32; MOST_SKY] {
    let mut sky = [u32::MAX; MOST_SKY];
    let mut count = 0;
    for b in &room.batches[..room.opaque as usize] {
        let t = &room.textures[b.texture as usize];
        let long = (0..3).any(|k| b.max[k] - b.min[k] >= SKY_SPAN);
        if t.width == 256 && t.height == 128 && t.alpha == Alpha::Opaque && long && !sky[..count].contains(&b.texture) && count < MOST_SKY {
            sky[count] = b.texture;
            count += 1;
        }
    }
    sky
}

/// Lays the triangles of the room's batches `which` on the canvas as the console draws them (`room_batches` of `chain.cpp`): each
/// corner in the tint of its batch, and with the haze of its distance where the land fades. Only the sky, or all but it, when `only_sky` says.
fn lay_batches(canvas: &mut Canvas, room: &Room, lens: &Lens, light: &Light, sky: &[u32; MOST_SKY], which: std::ops::Range<usize>, only_sky: Option<bool>) {
    for b in &room.batches[which] {
        let texture = &room.textures[b.texture as usize];
        let is_sky = sky.contains(&b.texture);
        if only_sky.is_some_and(|only| only != is_sky) {
            continue;
        }
        let tint = match (light.day, is_sky) {
            (true, true) => light.sky,
            (true, false) => light.land,
            (false, _) => [1.0; 3],
        };
        // What is blended or added is `LIFT` nearer than it is.
        let (kind, lift) = match texture.alpha {
            Alpha::Blend => (GLASS, LIFT),
            Alpha::Add => (ADDED, LIFT),
            _ => (SOLID, 0.0),
        };
        let seen = |v: &room::Vertex| {
            let place = lens.see(v.position.map(f64::from));
            // The console's tint: the corner's colour times it, cut to a whole number (`world.vsm`). The haze never takes the sky.
            let color = std::array::from_fn::<f64, 3, _>(|k| f64::from((f32::from(v.color[k]) * tint[k]) as u8));
            let fog = if light.haze.is_some() && !is_sky { f64::from(within(HAZE_BASE + HAZE_SLOPE * place[2] as f32, 0.0, 255.0) as u8) } else { 255.0 };
            Seen { place, uv: v.uv.map(f64::from), color, fog }
        };
        for t in room.vertices[b.first as usize..][..b.count as usize].as_chunks::<3>().0 {
            // Cut where the view begins, and a fan from what is left of the first corner.
            let mut poly: Vec<Seen> = Vec::with_capacity(4);
            for i in 0..3 {
                let (a, c) = (seen(&t[i]), seen(&t[(i + 1) % 3]));
                if a.place[2] >= NEAR {
                    poly.push(a);
                }
                if (a.place[2] >= NEAR) != (c.place[2] >= NEAR) {
                    let mut cut = a.toward(c, (NEAR - a.place[2]) / (c.place[2] - a.place[2]));
                    cut.place[2] = NEAR;
                    poly.push(cut);
                }
            }
            for i in 2..poly.len() {
                let fan = [poly[0], poly[i - 1], poly[i]];
                let triangle: [Corner; 3] = std::array::from_fn(|i| {
                    let s = fan[i];
                    Corner { uv: s.uv, color: s.color, fog: s.fog, ..Corner::new(s.place, lift).expect("cut where the view begins") }
                });
                canvas.lay(triangle, kind, b.texture);
            }
        }
    }
}

/// Lays the glow over the horizon (`horizon_band` of `chain.cpp`): a ring of 12 sides around the eye, 88,000 away, from 6 degrees
/// below to 18 above; its colour over everything solid that is farther, fading out upward.
fn lay_glow(canvas: &mut Canvas, lens: &Lens, light: &Light) {
    const TURN: f64 = core::f64::consts::PI * 2.0;
    const DEGREE: f64 = core::f64::consts::PI / 180.0;
    let (top, foot) = (sine_cosine(18.0 * DEGREE), sine_cosine(-6.0 * DEGREE));
    let corner = |side: f64, high: bool| -> Option<Corner> {
        let (s, c) = sine_cosine(TURN * side / 12.0);
        let (e, r) = if high { top } else { foot };
        let place = lens.see(std::array::from_fn(|k| lens.eye[k] + [c * r, s * r, e][k] * GLOW_FAR));
        Some(Corner {
            color: std::array::from_fn(|k| f64::from(light.band[k])),
            alpha: if high { 0.0 } else { f64::from(light.band[3]) },
            ..Corner::new(place, 0.0)?
        })
    };
    for side in 0..12 {
        if let [Some(b0), Some(b1), Some(t0), Some(t1)] = [corner(f64::from(side), false), corner(f64::from(side + 1), false), corner(f64::from(side), true), corner(f64::from(side + 1), true)] {
            canvas.lay([b0, b1, t1], GLOW, u32::MAX);
            canvas.lay([b0, t1, t0], GLOW, u32::MAX);
        }
    }
}

/// Sine and cosine of its own, in numbers of `f64` and sums of their own: the same on every PC.
fn sine_cosine(x: f64) -> (f64, f64) {
    /// A quarter turn, in two halves: the second is what the first leaves out.
    const QUARTER: f64 = std::f64::consts::FRAC_PI_2;
    const LEFT: f64 = 6.123233995736766e-17;
    /// 1 / 1!, 1 / 3!, ... 1 / 17!, and 1 / 2!, 1 / 4!, ... 1 / 16!.
    const ODD: [f64; 9] = [1.0, 1.0 / 6.0, 1.0 / 120.0, 1.0 / 5040.0, 1.0 / 362880.0, 1.0 / 39916800.0, 1.0 / 6227020800.0, 1.0 / 1307674368000.0, 1.0 / 355687428096000.0];
    const EVEN: [f64; 8] = [1.0 / 2.0, 1.0 / 24.0, 1.0 / 720.0, 1.0 / 40320.0, 1.0 / 3628800.0, 1.0 / 479001600.0, 1.0 / 87178291200.0, 1.0 / 20922789888000.0];
    // The turn is taken from `x`; a quarter of it, `r`, is all that is summed.
    let quarter = (x / QUARTER).round();
    let r = (x - quarter * QUARTER) - quarter * LEFT;
    let (z, mut sine, mut cosine) = (r * r, 0.0, 0.0);
    for f in ODD.iter().rev() {
        sine = f - z * sine;
    }
    for f in EVEN.iter().rev() {
        cosine = f - z * cosine;
    }
    let (sine, cosine) = (r * sine, 1.0 - z * cosine);
    match quarter as i64 & 3 {
        1 => (cosine, -sine),
        2 => (-sine, -cosine),
        3 => (-cosine, sine),
        _ => (sine, cosine),
    }
}

/// The four texels around a place, mixed as the GS takes them (`room::preview`).
fn mixed(texture: &Indexed, u: f64, v: f64) -> [f64; 4] {
    let (w, h) = (texture.width as usize, texture.height as usize);
    let (x, y) = ((u - u.floor()) * w as f64 - 0.5, (v - v.floor()) * h as f64 - 0.5);
    let (i, j) = (x.floor(), y.floor());
    let (a, b) = (x - i, y - j);
    let at = |di: i64, dj: i64| texture.palette[usize::from(texture.indices[((j as i64 + dj).rem_euclid(h as i64) * w as i64 + (i as i64 + di).rem_euclid(w as i64)) as usize])];
    std::array::from_fn(|k| {
        let four = [(at(0, 0), (1.0 - a) * (1.0 - b)), (at(1, 0), a * (1.0 - b)), (at(0, 1), (1.0 - a) * b), (at(1, 1), a * b)];
        four.iter().map(|(c, part)| f64::from(c[k]) * part).sum()
    })
}

/// A point this close to the side of a triangle is in it, so that none falls between two that share the side.
const INSIDE: f64 = 1e-9;

/// The points of one row of texels while it is drawn.
struct Points {
    color: Vec<[f64; 3]>,
    depth: Vec<f64>,
}

/// What a canvas is painted with: the textures of the room, and what far things fade into.
struct Paint<'a> {
    textures: &'a [Indexed],
    clear: [f64; 3],
    haze: [f64; 3],
}

impl Paint<'_> {
    /// A row of texels: its 7 lines of points, each drawn in turn from the triangles that reach it.
    fn line(&self, row: usize, canvas: &Canvas) -> Vec<[u8; 3]> {
        let mut points = Points { color: vec![self.clear; DOWN * COLUMNS], depth: vec![0.0; DOWN * COLUMNS] };
        for &t in &canvas.rows[row] {
            self.cover(&canvas.triangles[t as usize], row, &mut points);
        }
        (0..WIDE)
            .map(|x| {
                std::array::from_fn(|k| {
                    let sum: f64 = (0..DOWN).map(|j| (0..ACROSS).map(|i| points.color[j * COLUMNS + x * ACROSS + i][k]).sum::<f64>()).sum();
                    ((sum + 14.0) / (DOWN * ACROSS) as f64) as u8
                })
            })
            .collect()
    }

    /// Draws a triangle over the lines of a row of texels that it reaches.
    fn cover(&self, t: &Triangle, row: usize, points: &mut Points) {
        let corners = &t.c;
        let whole = (corners[1].at[0] - corners[0].at[0]) * (corners[2].at[1] - corners[0].at[1]) - (corners[1].at[1] - corners[0].at[1]) * (corners[2].at[0] - corners[0].at[0]);
        if whole.abs() < 1e-9 {
            return;
        }
        // For each side, what a point is against it in parts of the whole triangle, as `x`, `y` and a constant: the part of the
        // corner across it. The first is the step for one point to the right.
        let side = |i: usize| {
            let (p, q) = (corners[i], corners[(i + 1) % 3]);
            let (along, down) = (q.at[0] - p.at[0], q.at[1] - p.at[1]);
            [-down / whole, along / whole, -(along * p.at[1] - down * p.at[0]) / whole]
        };
        let sides = std::array::from_fn::<[f64; 3], 3, _>(side);
        for y in (row * DOWN).max(t.from[1])..((row + 1) * DOWN).min(t.to[1]) {
            let py = y as f64 + 0.5;
            let px = t.from[0] as f64 + 0.5;
            let mut e = sides.map(|[kx, ky, k0]| kx * px + ky * py + k0);
            for column in t.from[0]..t.to[0] {
                if e.iter().all(|e| *e >= -INSIDE) {
                    self.put(t, [e[1], e[2], e[0]], (y - row * DOWN) * COLUMNS + column, points);
                }
                for (e, side) in e.iter_mut().zip(&sides) {
                    *e += side[0];
                }
            }
        }
    }

    /// One point of a triangle: `w` is how much of each of its corners is there.
    fn put(&self, t: &Triangle, w: [f64; 3], at: usize, points: &mut Points) {
        let c = &t.c;
        let depth = w[0] * c[0].depth + w[1] * c[1].depth + w[2] * c[2].depth;
        // Nearer or as near as what is there wins (`chain.cpp`).
        if depth < points.depth[at] {
            return;
        }
        // Straight over the canvas, as the GS interpolates a corner's values.
        let straight = |of: &dyn Fn(&Corner) -> f64| w[0] * of(&c[0]) + w[1] * of(&c[1]) + w[2] * of(&c[2]);
        let (color, alpha) = if t.kind == GLOW {
            (std::array::from_fn(|k| straight(&|c: &Corner| c.color[k])), straight(&|c: &Corner| c.alpha))
        } else {
            // Texels as they are at the distance of the point, which is not straight over the canvas.
            let share: [f64; 3] = std::array::from_fn(|i| w[i] * c[i].inv);
            let over = 1.0 / (share[0] + share[1] + share[2]);
            let uv = std::array::from_fn::<f64, 2, _>(|k| over * (share[0] * c[0].uv[k] + share[1] * c[1].uv[k] + share[2] * c[2].uv[k]));
            let texture = &self.textures[t.texture as usize];
            let texel = mixed(texture, uv[0], uv[1]);
            // A hole in a texture is not drawn (`TEST_WORLD`), and neither is what shows nothing (`TEST_BLEND`).
            if (t.kind == SOLID && texture.alpha == Alpha::Cutout && texel[3] < 128.0) || texel[3] == 0.0 {
                return;
            }
            // The texel in the light of the corner.
            (std::array::from_fn(|k| (texel[k] * straight(&|c| c.color[k]) / 128.0).min(255.0)), texel[3])
        };
        // The haze: under 128 the colour fades into the haze, into black for what is added.
        let fog = straight(&|c| c.fog);
        let color = if fog < 128.0 {
            let into = if t.kind == ADDED { [0.0; 3] } else { self.haze };
            std::array::from_fn(|k| (color[k] * fog + into[k] * (128.0 - fog)) / 128.0)
        } else {
            color
        };
        // Horizon GLOW alpha is on 0..=128 (`daylight.cpp`); indexed Blend/Add palette alpha is
        // already restored to 0..=255 by `Room::read` (matching `room/src/preview.rs`).
        let alpha_scale = if t.kind == GLOW { 128.0 } else { 255.0 };
        let behind = &mut points.color[at];
        match t.kind {
            SOLID => {
                *behind = color;
                points.depth[at] = depth;
            }
            ADDED => {
                for k in 0..3 {
                    behind[k] = (behind[k] + color[k] * alpha / alpha_scale).min(255.0);
                }
            }
            _ => {
                for k in 0..3 {
                    behind[k] += (color[k] - behind[k]) * alpha / alpha_scale;
                }
            }
        }
    }
}

/// What a view shows, 512 x 256 and before its palette: the room as the console draws it in play, with the light, the haze, the sky
/// and the glow of `hour` on the land (`land`), and with none of them in a room. No people, no hand, no letters.
///
/// Each texel is the mean of 4 x 7 points of the console's screen, so that the picture has the angle of play on a screen of 4:3.
/// All is in `f64` and sums of its own: the same to the byte on every PC and with any number of threads, as each row of texels is
/// drawn on its own, from the triangles in the order the console draws them.
pub fn draw(room: &Room, land: bool, look: &Look) -> Vec<[u8; 3]> {
    let light = light(look.hour, land, room.background);
    let (sy, cy) = sine_cosine(f64::from(look.yaw));
    let (sp, cp) = sine_cosine(f64::from(look.pitch));
    let lens = Lens { eye: look.eye.map(f64::from), right: [sy, -cy, 0.0], up: [-cy * sp, -sy * sp, cp], ahead: [cy * cp, sy * cp, sp] };
    let (sky, opaque) = (sky_of(room), room.opaque as usize);
    let mut canvas = Canvas { triangles: vec![], rows: vec![vec![]; HIGH] };
    // The order of `chain.cpp`: what is solid, the land first and the sky after it in its own light; the glow over the horizon;
    // what is blended; what is added.
    let land_pass = (light.day && sky[0] != u32::MAX).then_some(false);
    lay_batches(&mut canvas, room, &lens, &light, &sky, 0..opaque, land_pass);
    if land_pass.is_some() {
        lay_batches(&mut canvas, room, &lens, &light, &sky, 0..opaque, Some(true));
    }
    if light.day && light.band[3] > 0 {
        lay_glow(&mut canvas, &lens, &light);
    }
    lay_batches(&mut canvas, room, &lens, &light, &sky, opaque..room.batches.len(), None);

    let paint = Paint { textures: &room.textures, clear: light.clear.map(f64::from), haze: light.haze.unwrap_or([0; 3]).map(f64::from) };
    (0..HIGH).into_par_iter().flat_map(|row| paint.line(row, &canvas)).collect()
}

impl Picture {
    /// What the picture shows: each texel in the colour of its palette.
    pub fn shown(&self) -> Vec<[u8; 3]> {
        self.texels.iter().map(|t| self.colors[usize::from(*t)]).collect()
    }
}

/// A PNG file of a picture, to look at.
pub fn png(colors: &[[u8; 3]], width: u32, height: u32) -> Result<Vec<u8>, String> {
    let mut file = vec![];
    let mut encoder = png::Encoder::new(&mut file, width, height);
    encoder.set_color(png::ColorType::Rgb);
    encoder.write_header().and_then(|mut writer| writer.write_image_data(colors.as_flattened())).map_err(|e| format!("a PNG of {width} x {height}: {e}"))?;
    Ok(file)
}

/// A texel is never set down further than this from what was drawn, in red, green and blue: where the palette is coarse the dithering
/// stays mild, and shows the nearest colour rather than a pattern.
const MOST_STRAY: i32 = 4;

/// The most that a picture's smooth colours take of the 256 colours of its palette; the rest go to its other colours.
const MOST_SMOOTH: usize = 192;

/// A texel is in a smooth part of a picture (a sky, a haze, water, a wall in the shade) when its colour is less than this from the
/// colour of the texel to its left and of the one above it, in red, green and blue.
const SMOOTH: u8 = 8;

/// Each colour of a picture with how many of its texels have it in a smooth part (`true`) or elsewhere (`false`), in order of colour.
fn counted(colors: &[[u8; 3]]) -> Vec<([u8; 3], bool, u32)> {
    let smooth = |at: usize| {
        let left = (!at.is_multiple_of(WIDE)).then(|| at - 1);
        [left, at.checked_sub(WIDE)].into_iter().flatten().all(|o| (0..3).all(|k| colors[o][k].abs_diff(colors[at][k]) < SMOOTH))
    };
    let mut parts: Vec<([u8; 3], bool)> = colors.iter().enumerate().map(|(at, c)| (*c, smooth(at))).collect();
    parts.sort_unstable();
    let mut counted: Vec<([u8; 3], bool, u32)> = Vec::new();
    for part in parts {
        match counted.last_mut() {
            Some(last) if last.0 == part.0 && last.1 == part.1 => last.2 += 1,
            _ => counted.push((part.0, part.1, 1)),
        }
    }
    counted
}

/// The square of the distance between two colours, as the crow flies.
fn square(a: [i64; 3], b: [i64; 3]) -> i64 {
    (0..3).map(|k| (a[k] - b[k]) * (a[k] - b[k])).sum()
}

/// Colours of the picture that stand by its smooth colours: first the one with the most texels, then always the smooth colour that
/// is furthest from those taken, until every smooth colour is within 2 as the crow flies of one taken, or `most` are taken. A smooth
/// colour that is taken is shown as it is; the others have colours of the palette on both sides of them, to dither between.
fn covering(smooth: &[([u8; 3], u32)], most: usize) -> Vec<[u8; 3]> {
    // Every smooth colour is brought this close, as the crow flies, to a colour taken.
    const REACH: i64 = 2;
    let Some(first) = smooth.iter().enumerate().max_by_key(|&(_, c)| c.1).map(|(i, _)| i) else { return vec![] };
    let mut taken = vec![smooth[first].0];
    let mut gap: Vec<i64> = smooth.iter().map(|c| square(c.0.map(i64::from), taken[0].map(i64::from))).collect();
    while taken.len() < most {
        let Some(pick) = (0..smooth.len()).max_by_key(|&i| gap[i]) else { break };
        if gap[pick] < REACH * REACH {
            break;
        }
        taken.push(smooth[pick].0);
        let last = taken[taken.len() - 1].map(i64::from);
        for (g, c) in gap.iter_mut().zip(smooth) {
            *g = (*g).min(square(c.0.map(i64::from), last));
        }
    }
    taken
}

/// A picture's other colours cut down to `most`, as `room::image` cuts the colours of a texture: the box with the most texels is cut
/// where half of its texels are, along the colour in which it is widest; what a box gives is the mean of its colours, its texels counted.
fn cut(other: Vec<([u8; 3], u32)>, most: usize) -> Vec<[u8; 3]> {
    let widest = |b: &[([u8; 3], u32)]| (0..3).map(|c| { let v = b.iter().map(|x| x.0[c]); (v.clone().max().unwrap_or(0) - v.min().unwrap_or(0), c) }).max().unwrap_or((0, 0));
    let mut boxes: Vec<Vec<([u8; 3], u32)>> = if other.is_empty() { vec![] } else { vec![other] };
    while boxes.len() < most {
        let pick = (0..boxes.len()).filter(|&i| boxes[i].len() > 1).max_by_key(|&i| boxes[i].iter().map(|c| u64::from(c.1)).sum::<u64>());
        let Some(pick) = pick else {
            break;
        };
        let mut b = boxes.swap_remove(pick);
        let c = widest(&b).1;
        b.sort_unstable_by_key(|x| x.0[c]);
        let half = b.iter().map(|x| u64::from(x.1)).sum::<u64>() / 2;
        let mut seen = 0;
        let at = b.iter().position(|x| { seen += u64::from(x.1); seen > half }).unwrap_or(0).clamp(1, b.len() - 1);
        boxes.push(b.split_off(at));
        boxes.push(b);
    }
    boxes.iter().map(|b| { let n: u64 = b.iter().map(|c| u64::from(c.1)).sum(); std::array::from_fn(|i| ((b.iter().map(|c| u64::from(c.0[i]) * u64::from(c.1)).sum::<u64>() + n / 2) / n) as u8) }).collect()
}

/// A little of its own for each texel, in sixteenths of a level: the same on every PC, and other than its neighbours'. It is in the
/// choice of the colour only. Without it, a sky that changes little from one row to the next is dithered the same way in each, which
/// bands it.
fn rustle(x: usize, y: usize) -> [i32; 3] {
    let mut h = (x as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (y as u64).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    h = (h ^ h >> 31).wrapping_mul(0x94d0_49bb_1331_11eb);
    h ^= h >> 29;
    std::array::from_fn(|k| ((h >> (21 * k)) % 33) as i32 - 16)
}

/// The colour of the palette that is nearest to `aim`, as the crow flies and the first of those as far, among those less than
/// `MOST_STRAY` from `drawn` in every colour; none when the palette has none that near.
fn nearest(palette: &[[i32; 3]], drawn: [i32; 3], aim: [i32; 3]) -> Option<usize> {
    let (mut best, mut gap) = (None, i32::MAX);
    for (p, c) in palette.iter().enumerate() {
        if (0..3).any(|k| (c[k] - drawn[k]).abs() > 16 * MOST_STRAY) {
            continue;
        }
        let far: i32 = (0..3).map(|k| (c[k] - aim[k]) * (c[k] - aim[k])).sum();
        if far < gap {
            (best, gap) = (Some(p), far);
        }
    }
    best
}

/// `t` sixteenths of a level, rounded to levels; the half away from zero.
fn levels(t: i32) -> i32 {
    if t >= 0 { (t + 8) / 16 } else { -((8 - t) / 16) }
}

/// One palette of 256 for a whole picture, and its texels. The palette holds first colours for the smooth parts of the picture
/// (`covering`), so that they do not band for want of a colour, then the other colours (`cut`). The texels of a smooth part are set
/// down with error diffusion: what a texel shows too much of is given on to four of its neighbours, 7, 3, 5 and 1 of 16, and each
/// takes the colour near it that leaves the least; a little of its own is in the choice. So a sky, a haze or water has, on average in
/// every small square of it, the colour that was drawn, and no texel is set down further than `MOST_STRAY` from what was drawn. Where
/// the palette is coarse, a texel shows its nearest colour as it is.
pub fn quantize(colors: &[[u8; 3]]) -> Picture {
    let (mut smooth, mut other) = (Vec::new(), Vec::new());
    for (c, s, n) in counted(colors) {
        if s { smooth.push((c, n)) } else { other.push((c, n)) }
    }
    let mut palette = covering(&smooth, MOST_SMOOTH);
    palette.extend(cut(other, 256 - palette.len()));
    let sixteenths: Vec<[i32; 3]> = palette.iter().map(|c| c.map(|v| 16 * i32::from(v))).collect();

    let mut texels = vec![0u8; WIDE * HIGH];
    // What the texels before it showed too much of, in sixteenths of a level, that is given to a texel: the rest of its row, then the
    // row below as it is drawn.
    let mut waiting: Vec<[i32; 3]> = vec![[0; 3]; WIDE + 2];
    for y in 0..HIGH {
        let mut below: Vec<[i32; 3]> = vec![[0; 3]; WIDE + 2];
        let mut from_left = [0; 3];
        for x in 0..WIDE {
            let at = y * WIDE + x;
            let drawn: [i32; 3] = colors[at].map(|v| 16 * i32::from(v));
            // Never more than `MOST_STRAY` of what was shown too much is given on: a colour that has none of the palette on one side
            // of it makes no debt for what follows it.
            let held: [i32; 3] = std::array::from_fn(|k| (from_left[k] + waiting[x + 1][k]).clamp(-16 * MOST_STRAY, 16 * MOST_STRAY));
            let noise = rustle(x, y);
            let aim: [i32; 3] = std::array::from_fn(|k| drawn[k] - held[k] + noise[k]);
            let over = match nearest(&sixteenths, drawn, aim) {
                Some(best) => {
                    texels[at] = best as u8;
                    std::array::from_fn(|k| held[k] + sixteenths[best][k] - drawn[k])
                }
                // The palette is coarse here: its nearest colour, and nothing given on.
                None => {
                    texels[at] = (0..sixteenths.len()).min_by_key(|&p| square(sixteenths[p].map(i64::from), drawn.map(i64::from))).unwrap_or(0) as u8;
                    [0; 3]
                }
            };
            // Given on: 7 of 16 to the right, 3 to the left below, 5 below, and the last (1) to the right below.
            for k in 0..3 {
                let (a, b, c) = (levels(over[k] * 7), levels(over[k] * 3), levels(over[k] * 5));
                from_left[k] = a;
                below[x][k] += b;
                below[x + 1][k] += c;
                below[x + 2][k] += over[k] - a - b - c;
            }
        }
        waiting = below;
    }

    let mut table = [[0; 3]; 256];
    for (c, p) in table.iter_mut().zip(&palette) {
        *c = *p;
    }
    Picture { colors: table, texels }
}
