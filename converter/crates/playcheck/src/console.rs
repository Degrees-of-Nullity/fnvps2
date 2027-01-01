//! The console's own lines of the pages (`runtime/ee/game.cpp`), compiled as they stand over fakes of the console: the build takes them
//! from the file and writes them into the mould `src/console_pages.cpp`. The renderer and the disc are faked there, and the clock goes
//! while a picture is made and until it is seen; the pad is the console's own reading. So this is not the console's compiling, nor its
//! headers, nor its pictures: it says where the time is counted, and what was asked for in each picture.

use crate::Aligned;
use std::ffi::{c_char, c_int, c_void, CStr};

/// The clock of the console: as many millions of cycles in a second (`EE_MHZ` of `runtime/ee/system.h`), as the lines count it.
const MHZ: f32 = 294.0;

/// One picture the lines asked for.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Picture {
    /// The clock of the console, in cycles, when it was asked for.
    pub at: u32,
    /// How many quads lie over it: one is the black alone, without a word.
    pub quads: u32,
    /// How much the letters cover: 0x80 is the page at its whole light.
    pub cover: u8,
}

/// What came of the lines.
#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    /// Their pictures, in order.
    pub pictures: Vec<Picture>,
    /// The clock, in cycles, when the loop of the game went on from them: to the film or to the game.
    pub went_on: u32,
    /// What they left of the time of a step: `dt` of the loop, for the step after them.
    pub step: f32,
    /// Whether they still ask for the pages when they are done. They must not: the loop comes round to them again.
    pub still_wanted: bool,
    pub fell_through: u32,
}

#[repr(C)]
struct Held {
    from: u32,
    buttons: u16,
}
#[repr(C)]
struct Outcome {
    pictures: u32,
    went_on: u32,
    step: f32,
    wanted: c_int,
    wrong: *const c_char,
    fell_through: u32,
}

extern "C" {
    fn playing_console_pages(style: *const c_void, wanted: c_int, held: *const Held, count: u32, late: c_int, pal: c_int) -> Outcome;
    fn playing_console_picture(which: u32, out: *mut Picture);
}

/// The clock of the console after `seconds`.
#[must_use]
pub fn cycles(seconds: f32) -> u32 {
    (seconds * MHZ * 1.0e6) as u32
}

/// What `seconds` the clock of the console says.
#[must_use]
pub fn seconds(cycles: u32) -> f32 {
    cycles as f32 / (MHZ * 1.0e6)
}

/// How long a picture is seen: 30 a second, 25 on PAL.
#[must_use]
pub fn picture(pal: bool) -> f32 {
    if pal { 0.04 } else { 1.0 / 30.0 }
}

/// The lines, with `wanted` as they find their flag, twice round the loop of the game, over a style. From each `(from, buttons)` in `held`
/// on, the pad holds `buttons` (`BUTTON_*`) as `cycles` counts; before the first it holds nothing. With `late`, every ninth picture is made
/// so slowly that one start of a picture is missed. On `pal` a picture takes two fields of a PAL console. The pad is one for all tests: who
/// calls this holds `playing::the_pad::alone` until done.
///
/// # Panics
///
/// If the fakes found the lines wrong: they asked for more pictures than four pages of a minute take, so they count the time where it does
/// not go; or they left a picture of the menus in the scene.
pub fn show(style: &Aligned, wanted: bool, held: &[(u32, u16)], late: bool, pal: bool) -> Shown {
    let held: Vec<Held> = held.iter().map(|&(from, buttons)| Held { from, buttons }).collect();
    // SAFETY: the style is as long as it lives, and the script as long as the call.
    let run = unsafe { playing_console_pages(style.at(), c_int::from(wanted), held.as_ptr(), held.len() as u32, c_int::from(late), c_int::from(pal)) };
    if !run.wrong.is_null() {
        // SAFETY: the mould wrote a string that ends.
        panic!("{}", unsafe { CStr::from_ptr(run.wrong) }.to_string_lossy());
    }
    const MOST: u32 = 1200; // as in the mould
    let pictures = (0..run.pictures.min(MOST))
        .map(|which| {
            let mut out = Picture { at: 0, quads: 0, cover: 0 };
            // SAFETY: the mould keeps so many.
            unsafe { playing_console_picture(which, &mut out) };
            out
        })
        .collect();
    Shown { pictures, went_on: run.went_on, step: run.step, still_wanted: run.wanted != 0, fell_through: run.fell_through }
}
