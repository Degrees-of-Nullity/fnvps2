//! The bodies of those whose clothes were taken, `UNDER.DAT`, as the engine reads and chooses them (`runtime/play/under.h`).

use crate::playing::Playing;
use crate::Aligned;
use std::ffi::{c_char, c_int, c_void, CStr};
use story::Form;

extern "C" {
    fn under_ffi_check(file: *const c_void, size: u32, casts: *const *const c_void, count: u32, wrong: *mut u32) -> *const c_char;
    fn under_ffi_open(file: *const c_void, size: u32) -> *mut c_void;
    fn under_ffi_close(w: *mut c_void);
    fn under_ffi_dress(w: *mut c_void, p: *const c_void, fit: u32) -> u32;
    fn under_ffi_left(w: *mut c_void);
    fn under_ffi_turn(w: *mut c_void, p: *const c_void) -> c_int;
    fn under_ffi_drawn(w: *const c_void, p: *const c_void, who: Form) -> c_int;
    fn under_ffi_of(w: *const c_void, p: *const c_void, who: Form) -> c_int;
    fn under_ffi_wants(w: *const c_void, p: *const c_void, out: *mut u16) -> u32;
    fn under_ffi_arrive(p: *mut c_void);
    fn under_ffi_give(p: *mut c_void, who: Form, item: Form, n: c_int);
}

/// Whether the engine takes the file beside the casts of the same disc: every body stands on the bones of the one it is drawn instead of.
pub fn check(file: &Aligned, casts: &[Aligned]) -> Result<(), String> {
    let at: Vec<*const c_void> = casts.iter().map(Aligned::at).collect();
    let mut which = 0;
    // SAFETY: the file and the casts are whole, and their sizes are told.
    let wrong = unsafe { under_ffi_check(file.at(), file.bytes().len() as u32, at.as_ptr(), at.len() as u32, &mut which) };
    if wrong.is_null() {
        return Ok(());
    }
    // SAFETY: a text of the engine's own.
    Err(format!("{}, entry {}", unsafe { CStr::from_ptr(wrong) }.to_string_lossy(), which as i32))
}

impl Playing<'_> {
    /// The place that somebody travels to is entered, and no picture of it was made yet: then the console reads the bodies.
    pub fn enter(&mut self) {
        // SAFETY: as below.
        unsafe { under_ffi_arrive(self.raw().cast_mut()) }
    }
    /// Somebody comes by a thing (`n` > 0) or loses it, as a menu gives and takes.
    pub fn hand(&mut self, who: Form, item: Form, n: i32) {
        // SAFETY: the game is there, and nobody else has it.
        unsafe { under_ffi_give(self.raw().cast_mut(), who, item, n) }
    }
}

/// What the console holds of the file while one plays.
pub struct Wardrobe<'a> {
    raw: *mut c_void,
    _file: &'a Aligned,
}
impl<'a> Wardrobe<'a> {
    #[must_use]
    pub fn new(file: &'a Aligned) -> Option<Wardrobe<'a>> {
        // SAFETY: the file stays as long as this.
        let raw = unsafe { under_ffi_open(file.at(), file.bytes().len() as u32) };
        (!raw.is_null()).then_some(Wardrobe { raw, _file: file })
    }
    /// A place is entered, be it the same one from a save.
    pub fn left(&mut self) {
        // SAFETY: it is there.
        unsafe { under_ffi_left(self.raw) }
    }
    /// Reads what is needed, of which only `fit` have room; how many were asked for.
    pub fn dress(&mut self, p: &Playing, fit: u32) -> u32 {
        // SAFETY: both are there.
        unsafe { under_ffi_dress(self.raw, p.raw(), fit) }
    }
    /// Once for each picture: whether something has to be read.
    pub fn turn(&mut self, p: &Playing) -> bool {
        // SAFETY: as above.
        unsafe { under_ffi_turn(self.raw, p.raw()) != 0 }
    }
    /// The entry that somebody is drawn from. `None`: their own body.
    #[must_use]
    pub fn drawn(&self, p: &Playing, who: Form) -> Option<usize> {
        // SAFETY: as above.
        usize::try_from(unsafe { under_ffi_drawn(self.raw, p.raw(), who) }).ok()
    }
    /// The entry that belongs to what somebody lacks.
    #[must_use]
    pub fn of(&self, p: &Playing, who: Form) -> Option<usize> {
        // SAFETY: as above.
        usize::try_from(unsafe { under_ffi_of(self.raw, p.raw(), who) }).ok()
    }
    /// The entries currently requested by `under_wants`, in priority order.
    #[must_use]
    pub fn wants(&self, p: &Playing) -> Vec<u16> {
        let mut out = [0u16; 6];
        // SAFETY: both are there, and `out` holds UNDER_AT_ONCE (6) entries.
        let n = unsafe { under_ffi_wants(self.raw, p.raw(), out.as_mut_ptr()) } as usize;
        out[..n].to_vec()
    }
}
impl Drop for Wardrobe<'_> {
    fn drop(&mut self) {
        // SAFETY: made by `under_ffi_open`, and nobody has it any more.
        unsafe { under_ffi_close(self.raw) }
    }
}
