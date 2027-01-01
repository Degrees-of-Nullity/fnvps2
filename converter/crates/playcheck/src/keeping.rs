//! Saves on memory cards (`runtime/play/keeper.h`): the engine's side, for a card made of code.

use crate::Aligned;
use std::ffi::c_void;

#[repr(C)]
struct Raw {
    _private: [u8; 0],
}
#[repr(C)]
struct Asks {
    what: i32,
    card: i32,
    file: i32,
    bytes: u32,
    at: *mut c_void,
    pages: [u16; PAGES],
}
/// A place for a save, as the player is shown it. `what`: 0 nothing, 1 damaged, 2 not to be read, 3 of another version, 4 good.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Found {
    pub what: i32,
    pub card: i32,
    pub slot: i32,
    pub serial: u32,
    pub seconds: u32,
    pub level: i32,
    pub name: [u8; 32],
}
/// `CardView`
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Sees {
    pub card: i32,
    pub slot: i32,
    pub count: i32,
    pub need: i32,
    pub found: [Found; 4],
}
impl Sees {
    pub fn all(&self) -> &[Found] {
        &self.found[..self.count as usize]
    }
}
extern "C" {
    fn kept_new(story: u32, state: u32, most: u32, icon: *const c_void, icon_bytes: u32, icon_sys: *const c_void, icon_sys_bytes: u32) -> *mut Raw;
    fn kept_free(k: *mut Raw);
    fn kept_save(k: *mut Raw, save: *mut c_void, bytes: u32, shows: bool);
    fn kept_pick(k: *mut Raw, which: i32);
    fn kept_list(k: *mut Raw);
    fn kept_agree(k: *mut Raw);
    fn kept_format(k: *mut Raw);
    fn kept_sees(k: *const Raw, s: *mut Sees);
    fn kept_load(k: *mut Raw);
    fn kept_next(k: *mut Raw, a: *mut Asks) -> bool;
    fn kept_told(k: *mut Raw, result: i32);
    fn kept_news(k: *const Raw) -> i32;
    fn kept_works(k: *const Raw) -> bool;
    fn kept_room(k: *const Raw) -> *const c_void;
}

pub const NONE: i32 = -1;
pub const RAW: i32 = -2;
pub const NOTHING: i32 = -3;
pub const FAILED: i32 = -4;
pub const OTHER: i32 = -5;
/// Pages of a card that are read at a time, and their size.
pub const PAGES: usize = 8;
pub const PAGE: usize = 512;

/// `CardNews`
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum News {
    Nothing, Looking, Saving, Loading, Formatting, Ready, Listed, Saved, Loaded, NoCard, OtherCard, NotFormatted, Empty, Full, NoSave, Failed, Gone, NoFormat, Damaged, OtherVersion,
}
pub const NEWS: [News; 20] = [
    News::Nothing, News::Looking, News::Saving, News::Loading, News::Formatting, News::Ready, News::Listed, News::Saved, News::Loaded, News::NoCard, News::OtherCard,
    News::NotFormatted, News::Empty, News::Full, News::NoSave, News::Failed, News::Gone, News::NoFormat, News::Damaged, News::OtherVersion,
];

/// What the engine wants of a card. Files: 0 and 1 the saves, 2 the icon, 3 what says that it is whole.
#[derive(Debug, PartialEq)]
pub enum Do<'a> {
    Look,
    Still,
    Folder,
    /// Its answer goes into the room for as many bytes.
    Read(i32, &'a mut [u8]),
    Write(i32, &'a [u8]),
    /// These pages, as they are, one behind the other.
    Raw([u16; PAGES], &'a mut [u8]),
    Format,
}

/// One run of the console: it has looked at no card yet.
pub struct Keeper {
    raw: *mut Raw,
    save: Option<Aligned>,
    _icon: [Aligned; 2],
}
impl Drop for Keeper {
    fn drop(&mut self) {
        unsafe { kept_free(self.raw) }
    }
}
// All calls below: `raw` is from kept_new, and the files live as long as `self`.
impl Keeper {
    pub fn new(story: u32, state: u32, most: u32, icon: &[u8], icon_sys: &[u8]) -> Keeper {
        let files = [Aligned::new(icon), Aligned::new(icon_sys)];
        let raw = unsafe { kept_new(story, state, most, files[0].at(), icon.len() as u32, files[1].at(), icon_sys.len() as u32) };
        Keeper { raw, save: None, _icon: files }
    }
    pub fn save(&mut self, save: &[u8]) {
        let a = self.save.insert(Aligned::new(save));
        unsafe { kept_save(self.raw, a.at().cast_mut(), save.len() as u32, false) }
    }
    /// The same, but the player is shown first what is replaced.
    pub fn show(&mut self, save: &[u8]) {
        let a = self.save.insert(Aligned::new(save));
        unsafe { kept_save(self.raw, a.at().cast_mut(), save.len() as u32, true) }
    }
    pub fn agree(&mut self) {
        unsafe { kept_agree(self.raw) }
    }
    pub fn format(&mut self) {
        unsafe { kept_format(self.raw) }
    }
    pub fn list(&mut self) {
        unsafe { kept_list(self.raw) }
    }
    pub fn pick(&mut self, which: usize) {
        unsafe { kept_pick(self.raw, which as i32) }
    }
    pub fn sees(&self) -> Sees {
        let mut s = Sees::default();
        unsafe { kept_sees(self.raw, &mut s) };
        s
    }
    pub fn load(&mut self) {
        unsafe { kept_load(self.raw) }
    }
    /// Does one thing on a card: `card` gets its number and what is wanted, and says how it went. False: there is nothing to do.
    pub fn step(&mut self, mut card: impl FnMut(usize, Do) -> i32) -> bool {
        let mut a = Asks { what: 0, card: 0, file: 0, bytes: 0, at: std::ptr::null_mut(), pages: [0; PAGES] };
        if !unsafe { kept_next(self.raw, &mut a) } {
            return false;
        }
        // SAFETY: the engine says how large its memory is.
        let r = card(a.card as usize, match a.what {
            0 => Do::Look,
            1 => Do::Still,
            2 => Do::Folder,
            3 => Do::Read(a.file, unsafe { std::slice::from_raw_parts_mut(a.at.cast(), a.bytes as usize) }),
            5 => Do::Raw(a.pages, unsafe { std::slice::from_raw_parts_mut(a.at.cast(), PAGES * PAGE) }),
            6 => Do::Format,
            _ => Do::Write(a.file, unsafe { std::slice::from_raw_parts(a.at.cast(), a.bytes as usize) }),
        });
        unsafe { kept_told(self.raw, r) };
        true
    }
    pub fn news(&self) -> News {
        NEWS[unsafe { kept_news(self.raw) } as usize]
    }
    pub fn works(&self) -> bool {
        unsafe { kept_works(self.raw) }
    }
    /// What was read last; after `Loaded` it begins with the save.
    pub fn there(&self, bytes: usize) -> &[u8] {
        unsafe { std::slice::from_raw_parts(kept_room(self.raw).cast(), bytes) }
    }
}
