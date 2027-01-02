//! What joins the engine's parts (`runtime/play`), driven from Rust.

pub mod aimed;
pub mod challenges;
pub mod console;
pub mod fight;
pub mod fighters;
pub mod hearing;
pub mod keeping;
pub mod levels;
pub mod matrix;
pub mod menus;
pub mod pages;
pub mod playing;
pub mod looks;
pub mod sever;
pub mod signs;
pub mod strays;
pub mod traps;
pub mod tries;
pub mod trips;
pub mod under;
pub mod watch;
pub mod weapon_parts;
pub mod whole;
pub mod wild;

use std::ffi::{c_char, c_int, c_void, CStr};

extern "C" {
    fn cast_check(file: *const c_void, size: u32) -> *const c_char;
    fn cast_body(file: *const c_void, body: c_int) -> c_int;
    fn room_wrong(file: *const c_void, size: u32) -> *const c_char;
    fn land_wrong(file: *const c_void, size: u32) -> *const c_char;
    fn room_memory(land: *const c_void, room: *const c_void, cast: *const c_void, own: *const c_void, people: u32, mine: *const c_void, mine_size: u32) -> u32;
    fn terrain_memory(shapes: *const std::ffi::c_void) -> u32;
    fn room_squares(room: *const c_void, count: *mut c_int, place: *mut f32, height: *mut f32, links: *mut u8);
    fn texture_memory(width: u32, height: u32) -> u32;
}

/// Files must lie on 16 bytes, as in the console's memory.
#[repr(C, align(16))]
#[derive(Clone, Copy)]
struct Line([u8; 16]);

pub struct Aligned {
    lines: Vec<Line>,
    size: usize,
}

impl Aligned {
    #[must_use]
    pub fn new(bytes: &[u8]) -> Aligned {
        let mut lines = vec![Line([0; 16]); bytes.len().div_ceil(16)];
        for (l, b) in lines.iter_mut().zip(bytes.chunks(16)) {
            l.0[..b.len()].copy_from_slice(b);
        }
        Aligned { lines, size: bytes.len() }
    }
    fn at(&self) -> *const c_void {
        self.lines.as_ptr().cast()
    }
    /// As they are now: the engine may have written there.
    fn bytes(&self) -> &[u8] {
        // SAFETY: the lines lie side by side and hold at least so many.
        unsafe { std::slice::from_raw_parts(self.lines.as_ptr().cast(), self.size) }
    }
}

/// What is wrong with a cast file (format/cast.md), if anything.
pub fn check_cast(file: &Aligned) -> Result<(), String> {
    // SAFETY: the engine is told the file's true size.
    said(unsafe { cast_check(file.at(), file.size as u32) })
}

/// What is wrong with a room file, if anything.
pub fn check_room(file: &Aligned) -> Result<(), String> {
    // SAFETY: as above.
    said(unsafe { room_wrong(file.at(), file.size as u32) })
}

/// What is wrong with a file of land (format/land.md) or any of its pieces, if anything.
pub fn check_land(file: &Aligned) -> Result<(), String> {
    // SAFETY: as above.
    said(unsafe { land_wrong(file.at(), file.size as u32) })
}

/// Bytes that the console sets aside for a room and its cast besides the files themselves: packets and two chains. `own`: the engine's own
/// models; `people`: how many are drawn at once; `mine`: the player's entry of `MEnn.DAT`: the body, and the arms if it has them. All files must have passed their checks.
#[must_use]
pub fn memory(room: &Aligned, cast: &Aligned, own: &Aligned, people: u32, mine: Option<&Aligned>) -> u32 {
    // SAFETY: the files are right.
    unsafe { room_memory(std::ptr::null(), room.at(), cast.at(), own.at(), people, mine.map_or(std::ptr::null(), Aligned::at), mine.map_or(0, |m| m.size as u32)) }
}

/// The same outdoors; here the two pieces that lie in memory are counted too.
#[must_use]
pub fn memory_outdoors(land: &Aligned, cast: &Aligned, own: &Aligned, people: u32, mine: Option<&Aligned>) -> u32 {
    // SAFETY: the files are right.
    unsafe { room_memory(land.at(), std::ptr::null(), cast.at(), own.at(), people, mine.map_or(std::ptr::null(), Aligned::at), mine.map_or(0, |m| m.size as u32)) }
}

/// Bytes that the land as it is drawn takes beside that (`TERRAIN.DAT`, which must have passed its check).
#[must_use]
pub fn memory_terrain(file: &Aligned) -> u32 {
    // SAFETY: the file is right.
    unsafe { terrain_memory(file.at()) }
}

/// Bytes of graphics memory that the engine gives to a texture with its palette.
#[must_use]
pub fn texture(width: u32, height: u32) -> usize {
    // SAFETY: numbers only.
    unsafe { texture_memory(width, height) as usize }
}

/// The floor of a room as the engine's own walking finds it from where the room begins: for rooms of our own, which nobody drew a map for.
/// One floor only, and no larger than 4,096 squares (`runtime/core/nav.h`).
#[must_use]
pub fn squares(room: &Aligned) -> ways::Squares {
    const MOST: usize = 4096;
    let (mut count, mut place) = ([0; 2], [0.0; 3]);
    let (mut height, mut links) = (vec![0.0; MOST], vec![0; MOST]);
    // SAFETY: the room is right, and there is space for NAV_CELLS squares.
    unsafe { room_squares(room.at(), count.as_mut_ptr(), place.as_mut_ptr(), height.as_mut_ptr(), links.as_mut_ptr()) };
    let [across, down] = count.map(|c| c as usize);
    links.truncate(across * down);
    let height = height[..across * down].iter().map(|h| Some(*h).filter(|h| *h > -1e30)).collect();
    ways::Squares { origin: [place[0], place[1]], side: place[2], across, height, links }
}

fn said(wrong: *const c_char) -> Result<(), String> {
    if wrong.is_null() {
        return Ok(());
    }
    // SAFETY: a text of the engine's own.
    Err(unsafe { CStr::from_ptr(wrong) }.to_string_lossy().into_owned())
}

/// Where the body's actor file lies in a cast file that is right, if it is there.
#[must_use]
pub fn body_in_cast(file: &Aligned, body: u16) -> Option<usize> {
    // SAFETY: as above.
    usize::try_from(unsafe { cast_body(file.at(), body.into()) }).ok()
}
