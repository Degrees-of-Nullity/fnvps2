//! The pages a disc shows before its opening film (`runtime/core/pages.h`): their steps, and their drawing as the menus' quads.

use crate::menus::{Quads, MOST_QUADS};
use crate::Aligned;
use std::ffi::c_void;

/// Room for the engine's `Pages`.
#[repr(C, align(16))]
struct Steps([u8; 128]);

extern "C" {
    fn page_start(p: *mut Steps, style: *const c_void);
    fn page_step(p: *mut Steps, down: bool, seconds: f32) -> bool;
    fn page_on(p: *const Steps) -> bool;
    fn page_at(p: *const Steps) -> u32;
    fn page_light(p: *const Steps) -> f32;
    fn page_draw(p: *const Steps, style: *const c_void, q: *mut Quads);
}

/// The pages of a style, being shown one after another.
pub struct Pages<'a> {
    steps: Steps,
    style: &'a Aligned,
}

impl<'a> Pages<'a> {
    pub fn new(style: &'a Aligned) -> Pages<'a> {
        let mut steps = Steps([0; 128]);
        // SAFETY: the style is as long as it lives, and the engine writes no more than the room there is.
        unsafe { page_start(&mut steps, style.at()) };
        Pages { steps, style }
    }
    /// Whether a page is on.
    #[must_use]
    pub fn on(&self) -> bool {
        // SAFETY: made by the engine.
        unsafe { page_on(&self.steps) }
    }
    /// One step of the clock. `down`: CROSS or START is down. Whether a page is still on.
    pub fn step(&mut self, down: bool, seconds: f32) -> bool {
        // SAFETY: made by the engine.
        unsafe { page_step(&mut self.steps, down, seconds) }
    }
    /// How many pages have gone: the number of the page that is on.
    #[must_use]
    pub fn at(&self) -> usize {
        // SAFETY: made by the engine.
        (unsafe { page_at(&self.steps) }) as usize
    }
    /// How much of the page's light is there, 0 to 1.
    #[must_use]
    pub fn light(&self) -> f32 {
        // SAFETY: made by the engine.
        unsafe { page_light(&self.steps) }
    }
    /// The page as the engine draws it: black over the whole picture, and its words.
    #[must_use]
    pub fn draw(&self) -> Box<Quads> {
        let mut q = Box::new(Quads { count: 0, list: [crate::menus::Quad::default(); MOST_QUADS], picture: std::ptr::null() });
        // SAFETY: the style is as long as it lives.
        unsafe { page_draw(&self.steps, self.style.at(), &mut *q) };
        q
    }
}
