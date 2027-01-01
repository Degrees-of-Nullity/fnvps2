//! What of the window is Windows' own: its parts, what they answer to, and the program at work behind it.
//! All of it runs on one thread; the others only post to it. Nothing is held (`borrow`) while Windows may call back.

use super::{command, in_a_box, Heard};
use crate::args::{folder, PROJECT};
use crate::pc::{self, Busy, Pace, Pc};
use crate::{find, make, output, system};
use std::cell::{Cell, RefCell};
use std::io::{BufRead, BufReader, Read};
use std::os::windows::io::AsRawHandle;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::ptr::{null, null_mut};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Instant;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{CreateFontW, DeleteObject, GetSysColor, GetSysColorBrush, SetBkMode, SetTextColor, COLOR_GRAYTEXT, COLOR_WINDOW, HDC, HFONT, TRANSPARENT};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JobObjectExtendedLimitInformation, SetInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;
use windows_sys::Win32::UI::Controls::Dialogs::{GetOpenFileNameW, GetSaveFileNameW, OFN_FILEMUSTEXIST, OFN_HIDEREADONLY, OFN_NOCHANGEDIR, OFN_PATHMUSTEXIST, OPENFILENAMEW};
use windows_sys::Win32::UI::Controls::{InitCommonControlsEx, ICC_BAR_CLASSES, ICC_PROGRESS_CLASS, ICC_STANDARD_CLASSES, INITCOMMONCONTROLSEX, PBM_SETPOS, PBM_SETRANGE32, TBM_SETPOS, TBM_SETRANGE, TBS_NOTICKS};
use windows_sys::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, SetFocus};
use windows_sys::Win32::UI::Shell::ShellExecuteW;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// The mark in the ring of a choice; `Win32_UI_Controls` has it as a number of another kind.
const CHECKED: usize = 1;
/// Where the slide stands: the first of its messages, for which `Win32_UI_Controls` has no name.
const TBM_GETPOS: u32 = WM_USER;

/// A line that the program at work said; the end of its work; what came of looking at the game's folder.
const SAID: u32 = WM_APP + 1;
const ENDED: u32 = WM_APP + 2;
const LOOKED: u32 = WM_APP + 3;

const GAME: usize = 3;
const CHOOSE_GAME: usize = 4;
const GAME_SAYS: usize = 5;
const OUT: usize = 7;
const CHOOSE_OUT: usize = 8;
const OUT_SAYS: usize = 9;
const GENTLY: usize = 11;
const FAST: usize = 12;
const CHOSEN: usize = 13;
const SLIDE: usize = 14;
const SLIDE_SAYS: usize = 15;
const MAKE: usize = 16;
const SHOW: usize = 17;
const HOW: usize = 18;
const BAR: usize = 19;
const STEP: usize = 20;
const MORE: usize = 21;
const PC: usize = 22;
const FOOT: usize = 23;
/// The number of a part is its place in the list and this; 1 and 2 are Enter and Esc.
const FIRST: usize = 100;

const WIDE: i32 = 560;
const HIGH: i32 = 622;
const TEXT: u32 = 0x80; // SS_NOPREFIX: a name with & in it is shown as it is

const AT_FIRST: &str = "The first time takes one to two hours on a PC with ten cores or more, after that some minutes. The PC gets warm meanwhile, as with a game, and a processor that becomes too hot slows down by itself. You can stop at any time: the next time it goes on from there. It takes up to about 5.5 GB of memory.";
const STOPPED: &str = "What is ready is kept: the next time it goes on from there, also with another choice of how hard the PC may work.";

struct Part {
    class: &'static str,
    text: &'static str,
    style: u32,
    at: [i32; 4],
    /// 0 plain, 1 a heading, 2 the name.
    font: usize,
}

const fn text(text: &'static str, at: [i32; 4], font: usize) -> Part {
    Part { class: "STATIC", text, style: TEXT, at, font }
}

const fn line(at: [i32; 4]) -> Part {
    Part { class: "EDIT", text: "", style: WS_TABSTOP | WS_BORDER | ES_AUTOHSCROLL as u32, at, font: 0 }
}

const fn button(text: &'static str, style: i32, at: [i32; 4]) -> Part {
    Part { class: "BUTTON", text, style: WS_TABSTOP | style as u32, at, font: 0 }
}

/// All parts from top to bottom, in points of a screen without enlargement.
const PARTS: [Part; 24] = [
    text(PROJECT, [20, 12, 520, 34], 2),
    text("Makes a disc image for the PlayStation 2 out of your own copy of Fallout: New Vegas for PC. The game's folder is only read, never changed.", [20, 48, 520, 36], 0),
    text("Your game", [20, 94, 520, 18], 1),
    line([20, 114, 410, 24]),
    button("Choose ...", BS_PUSHBUTTON, [440, 113, 100, 26]),
    text("", [20, 142, 520, 52], 0),
    text("Save the disc image as", [20, 198, 520, 18], 1),
    line([20, 218, 410, 24]),
    button("Choose ...", BS_PUSHBUTTON, [440, 217, 100, 26]),
    text("", [20, 246, 520, 18], 0),
    text("How hard may the PC work?", [20, 274, 520, 18], 1),
    Part { class: "BUTTON", text: "&Gently: half of the processor. Cooler and quieter, and you can use the PC meanwhile", style: WS_TABSTOP | WS_GROUP | BS_AUTORADIOBUTTON as u32, at: [20, 294, 520, 20], font: 0 },
    Part { class: "BUTTON", text: "&As fast as it can: warm and loud, and done sooner", style: BS_AUTORADIOBUTTON as u32, at: [20, 315, 520, 20], font: 0 },
    Part { class: "BUTTON", text: "&Let me choose:", style: BS_AUTORADIOBUTTON as u32, at: [20, 336, 120, 20], font: 0 },
    Part { class: "msctls_trackbar32", text: "", style: WS_TABSTOP | WS_GROUP | TBS_NOTICKS, at: [140, 334, 180, 26], font: 0 },
    text("", [330, 338, 210, 18], 0),
    Part { class: "BUTTON", text: "Make the disc", style: WS_TABSTOP | WS_GROUP | BS_DEFPUSHBUTTON as u32, at: [20, 372, 160, 32], font: 1 },
    button("Show the file", BS_PUSHBUTTON, [190, 372, 170, 32]),
    button("How to play it", BS_PUSHBUTTON, [370, 372, 170, 32]),
    Part { class: "msctls_progress32", text: "", style: 0, at: [20, 418, 520, 14], font: 0 },
    text("", [20, 438, 520, 18], 1),
    text(AT_FIRST, [20, 458, 520, 70], 0),
    text("", [20, 534, 520, 34], 0),
    text("", [20, 576, 520, 36], 0),
];

#[derive(Clone, Copy)]
struct Shown {
    window: HWND,
    parts: [HWND; PARTS.len()],
}

struct Run {
    child: Arc<Mutex<Child>>,
    begun: Instant,
    out: PathBuf,
    heard: Heard,
    /// The player stopped it: then its end is no fault.
    stopped: bool,
}

thread_local! {
    static SHOWN: Cell<Option<Shown>> = const { Cell::new(None) };
    static FONTS: Cell<[HFONT; 3]> = const { Cell::new([null_mut(); 3]) };
    static RUN: RefCell<Option<Run>> = const { RefCell::new(None) };
    /// The number of the last look at the game's folder; what an older one found is no longer asked for.
    static LOOKS: Cell<usize> = const { Cell::new(0) };
    /// How busy the processor was at the last look.
    static BUSY: Cell<Busy> = const { Cell::new(Busy { idle: 0, all: 0 }) };
    /// The image that is ready, for `Show the file`.
    static MADE: RefCell<PathBuf> = const { RefCell::new(PathBuf::new()) };
}

fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    use std::os::windows::ffi::OsStrExt;
    s.as_ref().encode_wide().chain([0]).collect()
}

impl Shown {
    fn say(&self, part: usize, text: &str) {
        if self.read(part) == text { return } // written anew, it would flicker
        let text = wide(text);
        // SAFETY: the text ends in 0.
        unsafe { SetWindowTextW(self.parts[part], text.as_ptr()) };
    }

    fn read(&self, part: usize) -> String {
        let mut text = vec![0u16; 4096];
        // SAFETY: the length is the buffer's.
        let n = unsafe { GetWindowTextW(self.parts[part], text.as_mut_ptr(), text.len() as i32) };
        String::from_utf16_lossy(&text[..n.max(0) as usize])
    }

    fn enable(&self, parts: &[usize], yes: bool) {
        // SAFETY: windows of this one, on its thread.
        parts.iter().for_each(|&p| unsafe { _ = EnableWindow(self.parts[p], yes.into()) });
    }

    fn show(&self, part: usize, yes: bool) {
        // SAFETY: as above.
        unsafe { ShowWindow(self.parts[part], if yes { SW_SHOW } else { SW_HIDE }) };
    }

    fn send(&self, part: usize, message: u32, w: usize, l: isize) -> isize {
        // SAFETY: only messages that take numbers are sent this way.
        unsafe { SendMessageW(self.parts[part], message, w, l) }
    }

    /// Asks or tells in a small window of its own, and gives back what was answered.
    fn box_of(&self, words: &str, kind: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
        in_box(self.window, words, kind)
    }

    fn yes(&self, question: &str) -> bool {
        self.box_of(question, MB_YESNO | MB_ICONQUESTION) == IDYES
    }
}

fn in_box(owner: HWND, words: &str, kind: MESSAGEBOX_STYLE) -> MESSAGEBOX_RESULT {
    let (words, title) = (wide(in_a_box(words)), wide(PROJECT));
    // SAFETY: both texts end in 0.
    unsafe { MessageBoxW(owner, words.as_ptr(), title.as_ptr(), kind) }
}

/// Shows the window until it is closed. The error is that there can be none, and then the questions take its place.
pub fn run() -> Result<(), String> {
    // Started out of the packed download, Windows unpacks the program alone. Said before anything else.
    if let Err(e) = make::read_engine(None) {
        in_box(null_mut(), &e, MB_OK | MB_ICONWARNING);
        return Ok(());
    }
    let (class, title) = (wide("fnvps2 window"), wide(PROJECT));
    // SAFETY: all texts end in 0 and outlive the calls; the sizes are those of the structures.
    unsafe {
        let instance = GetModuleHandleW(null());
        InitCommonControlsEx(&INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_PROGRESS_CLASS | ICC_BAR_CLASSES | ICC_STANDARD_CLASSES });
        let mut c: WNDCLASSEXW = std::mem::zeroed();
        c.lpfnWndProc = Some(answer);
        (c.cbSize, c.hInstance, c.lpszClassName) = (size_of::<WNDCLASSEXW>() as u32, instance, class.as_ptr());
        (c.hCursor, c.hIcon, c.hbrBackground) = (LoadCursorW(null_mut(), IDC_ARROW), LoadIconW(null_mut(), IDI_APPLICATION), GetSysColorBrush(COLOR_WINDOW));
        if RegisterClassExW(&c) == 0 { return Err("No window can be made.".into()) }
        let window = CreateWindowExW(0, class.as_ptr(), title.as_ptr(), WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN, CW_USEDEFAULT, CW_USEDEFAULT, WIDE, HIGH, null_mut(), null_mut(), instance, null());
        if window.is_null() { return Err("No window can be made.".into()) }
        let mut parts = [null_mut(); PARTS.len()];
        for (i, p) in PARTS.iter().enumerate() {
            let (class, text) = (wide(p.class), wide(p.text));
            parts[i] = CreateWindowExW(0, class.as_ptr(), text.as_ptr(), WS_CHILD | WS_VISIBLE | p.style, 0, 0, 0, 0, window, (FIRST + i) as HMENU, instance, null());
            if parts[i].is_null() {
                DestroyWindow(window);
                return Err("No window can be made.".into());
            }
        }
        let shown = Shown { window, parts };
        SHOWN.set(Some(shown));
        begin(&shown);
        place(&shown, GetDpiForWindow(window), None);
        ShowWindow(window, SW_SHOWNORMAL);
        SetForegroundWindow(window);
        SetFocus(parts[MAKE]);
        SetTimer(window, 1, 1000, None);
        let mut m: MSG = std::mem::zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            if IsDialogMessageW(window, &m) == 0 {
                TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        }
    }
    Ok(())
}

/// What stands in the window before anything was done.
fn begin(s: &Shown) {
    s.show(SHOW, false);
    s.show(HOW, false);
    s.say(FOOT, &output::UNOFFICIAL.replace('\n', " "));
    s.send(BAR, PBM_SETRANGE32, 0, 1000);
    s.send(GENTLY, BM_SETCHECK, CHECKED, 0);
    let there = Pc::now().threads;
    s.send(SLIDE, TBM_SETRANGE, 1, (there.min(0x7fff) << 16 | 1) as isize);
    s.send(SLIDE, TBM_SETPOS, 1, (there / 2).max(1) as isize);
    slid(s);
    BUSY.set(system::busy().unwrap_or_default());
    let game = find::installed(&system::registry).into_iter().next();
    s.say(OUT, &output::default_name(&format!("{PROJECT} opening"), game.as_deref()).display().to_string());
    match &game {
        Some(g) => {
            s.say(GAME, &g.display().to_string());
            look(s);
        }
        None => s.say(GAME_SAYS, "The game was not found by itself. Choose the file FalloutNV.exe in its folder. In Steam: right-click the game, Manage, Browse local files."),
    }
    room(s);
}

/// Says what the slide stands at; it moves only for who wants to choose.
fn slid(s: &Shown) {
    let there = Pc::now().threads;
    s.enable(&[SLIDE], s.send(CHOSEN, BM_GETCHECK, 0, 0) == CHECKED as isize && RUN.with_borrow(Option::is_none));
    s.say(SLIDE_SAYS, &pc::share(s.send(SLIDE, TBM_GETPOS, 0, 0).max(1) as usize, there));
}

/// How hard the PC may work, as it is chosen now.
fn pace(s: &Shown) -> Pace {
    let is = |part| s.send(part, BM_GETCHECK, 0, 0) == CHECKED as isize;
    if is(CHOSEN) { Pace::Threads(s.send(SLIDE, TBM_GETPOS, 0, 0).max(1) as usize) } else if is(FAST) { Pace::Fast } else { Pace::Gently }
}

/// Says how busy the PC is, and what of its memory the work takes.
fn weigh(s: &Shown) {
    let Some(now) = system::busy() else { return };
    let busy = now.since(BUSY.replace(now));
    let takes = RUN.with_borrow(|r| r.as_ref().and_then(|r| system::takes(&r.child.lock().unwrap_or_else(PoisonError::into_inner))));
    let warnings = if RUN.with_borrow(Option::is_none) { Pc::now().warnings() } else { vec![] };
    s.say(PC, &format!("{}\r\n{}", pc::now(busy, system::memory(), takes), warnings.first().map_or("", String::as_str)));
}

/// Gives every part its place and its letters for a screen with this many points an inch.
fn place(s: &Shown, dpi: u32, at: Option<&RECT>) {
    let big = |n: i32| (n * dpi as i32 + 48) / 96;
    let face = wide("Segoe UI");
    // SAFETY: the name ends in 0; the old letters are given back only when no part has them any more.
    unsafe {
        let font = |size: i32, weight: i32| CreateFontW(-big(size), 0, 0, 0, weight, 0, 0, 0, 1, 0, 0, 5, 0, face.as_ptr());
        let old = FONTS.replace([font(13, 400), font(13, 600), font(26, 600)]);
        for (p, h) in PARTS.iter().zip(s.parts) {
            SendMessageW(h, WM_SETFONT, FONTS.get()[p.font] as usize, 1);
            SetWindowPos(h, null_mut(), big(p.at[0]), big(p.at[1]), big(p.at[2]), big(p.at[3]), SWP_NOZORDER | SWP_NOACTIVATE);
        }
        old.iter().filter(|f| !f.is_null()).for_each(|f| _ = DeleteObject(*f));
        let mut r = RECT { left: 0, top: 0, right: big(WIDE), bottom: big(HIGH) };
        AdjustWindowRectExForDpi(&mut r, WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX, 0, 0, dpi);
        let (x, y, keep) = at.map_or((0, 0, SWP_NOMOVE), |r| (r.left, r.top, 0));
        SetWindowPos(s.window, null_mut(), x, y, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE | keep);
    }
}

unsafe extern "system" fn answer(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    // A fault here must not go through Windows' own code.
    std::panic::catch_unwind(|| answered(window, message, w, l)).unwrap_or(None).unwrap_or_else(|| unsafe { DefWindowProcW(window, message, w, l) })
}

/// None: Windows is to do what it always does.
fn answered(window: HWND, message: u32, w: WPARAM, l: LPARAM) -> Option<LRESULT> {
    let s = SHOWN.get()?;
    match message {
        WM_COMMAND => {
            let (id, what) = (w & 0xffff, (w >> 16) as u32);
            match (id.wrapping_sub(FIRST), what) {
                (GAME, EN_KILLFOCUS) => look(&s),
                (OUT, EN_KILLFOCUS) => room(&s),
                (_, BN_CLICKED) if id == IDOK as usize => if RUN.with_borrow(Option::is_none) { start(&s) },
                (CHOOSE_GAME, BN_CLICKED) => if let Some(file) = choose(&s, false) {
                    s.say(GAME, &file.parent().unwrap_or(&file).display().to_string());
                    look(&s);
                },
                (CHOOSE_OUT, BN_CLICKED) => if let Some(file) = choose(&s, true) {
                    s.say(OUT, &file.display().to_string());
                    room(&s);
                },
                (MAKE, BN_CLICKED) => if RUN.with_borrow(Option::is_none) { start(&s) } else if s.yes(&format!("Stop now?\n\n{STOPPED}")) { stop() },
                (SHOW, BN_CLICKED) => open("explorer.exe", &format!("/select,\"{}\"", MADE.with_borrow(|m| m.display().to_string()))),
                (GENTLY | FAST | CHOSEN, BN_CLICKED) => slid(&s),
                (HOW, BN_CLICKED) => if let Some(page) = how_to_play() { open(&page.display().to_string(), "") },
                _ => return None,
            }
            Some(0)
        }
        // SAFETY: what comes with these three is a box that the sender gave away, once.
        SAID => { said(&s, &unsafe { Box::from_raw(l as *mut String) }); Some(0) }
        ENDED => { ended(&s, w == 1, &unsafe { Box::from_raw(l as *mut String) }); Some(0) }
        LOOKED => {
            let found = unsafe { Box::from_raw(l as *mut Result<PathBuf, String>) };
            if w == LOOKS.get() {
                s.say(GAME_SAYS, &match *found { Ok(_) => "Found, and all there.".into(), Err(e) => in_a_box(&e) });
            }
            Some(0)
        }
        WM_TIMER => { tell(&s); weigh(&s); Some(0) }
        WM_HSCROLL => { slid(&s); Some(0) }
        WM_CTLCOLORSTATIC => {
            // SAFETY: the paper is the one that Windows gives with this message.
            unsafe {
                SetBkMode(w as HDC, TRANSPARENT as i32);
                if [FOOT, PC].iter().any(|p| l as HWND == s.parts[*p]) { SetTextColor(w as HDC, GetSysColor(COLOR_GRAYTEXT)); }
                Some(GetSysColorBrush(COLOR_WINDOW) as LRESULT)
            }
        }
        // SAFETY: the place that Windows proposes comes with the message.
        WM_DPICHANGED => { place(&s, (w & 0xffff) as u32, unsafe { (l as *const RECT).as_ref() }); Some(0) }
        WM_CLOSE => {
            let works = RUN.with_borrow(Option::is_some);
            if !works || s.yes(&format!("The disc is not finished. Close all the same?\n\n{STOPPED}")) {
                stop();
                // SAFETY: the window of this thread.
                unsafe { DestroyWindow(window) };
            }
            Some(0)
        }
        WM_DESTROY => { unsafe { PostQuitMessage(0) }; Some(0) }
        _ => None,
    }
}

/// Looks at the game's folder on another thread: a disk that sleeps takes seconds.
fn look(s: &Shown) {
    let given = s.read(GAME);
    LOOKS.set(LOOKS.get() + 1);
    if given.trim().is_empty() { return s.say(GAME_SAYS, "A folder is needed here: the one with FalloutNV.exe in it.") }
    let (window, number) = (s.window as usize, LOOKS.get());
    std::thread::spawn(move || post(window, LOOKED, number, find::check(&folder(&given))));
}

/// Gives something to the window's thread.
fn post<T>(window: usize, message: u32, w: usize, what: T) {
    let what = Box::into_raw(Box::new(what));
    // SAFETY: the window's thread takes the box; if there is no window any more, it is taken back here.
    unsafe { if PostMessageW(window as HWND, message, w, what as isize) == 0 { drop(Box::from_raw(what)) } }
}

/// Says how much room there is where the image goes.
fn room(s: &Shown) {
    let out = folder(&s.read(OUT));
    let free = out.ancestors().skip(1).find(|d| d.is_dir()).and_then(system::free_space);
    s.say(OUT_SAYS, &free.map_or(String::new(), |f| format!("It needs about 4 GB of room; {} GB are free there.", f >> 30)));
}

/// Asks for a file: the game's program, or the image to write.
fn choose(s: &Shown, save: bool) -> Option<PathBuf> {
    let mut name = vec![0u16; 4096];
    let (filter, title, ending) = if save { ("Disc image\0*.iso\0", "Save the disc image as", "iso") } else { ("The game\0FalloutNV.exe\0", "Choose FalloutNV.exe in the folder of your game", "exe") };
    let (filter, title, ending) = (wide(filter), wide(title), wide(ending));
    let at = folder(&s.read(if save { OUT } else { GAME }));
    let dir = wide(if save { at.parent().unwrap_or(&at) } else { &at });
    if save {
        let file = wide(at.file_name().unwrap_or_default());
        name[..file.len().min(4000)].copy_from_slice(&file[..file.len().min(4000)]);
    }
    // SAFETY: all texts end in 0 and live as long as the call; the length is the buffer's.
    let chosen = unsafe {
        let mut o: OPENFILENAMEW = std::mem::zeroed();
        (o.lStructSize, o.hwndOwner, o.lpstrFilter, o.lpstrTitle, o.lpstrDefExt) = (size_of::<OPENFILENAMEW>() as u32, s.window, filter.as_ptr(), title.as_ptr(), ending.as_ptr());
        (o.lpstrFile, o.nMaxFile, o.lpstrInitialDir) = (name.as_mut_ptr(), name.len() as u32, dir.as_ptr());
        o.Flags = OFN_HIDEREADONLY | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST | if save { 0 } else { OFN_FILEMUSTEXIST };
        if save { GetSaveFileNameW(&mut o) } else { GetOpenFileNameW(&mut o) }
    };
    let n = name.iter().position(|c| *c == 0)?;
    use std::os::windows::ffi::OsStringExt;
    (chosen != 0 && n > 0).then(|| std::ffi::OsString::from_wide(&name[..n]).into())
}

fn how_to_play() -> Option<PathBuf> {
    std::env::current_exe().ok().map(|e| e.with_file_name("HOW TO PLAY.txt")).filter(|p| p.is_file())
}

fn open(what: &str, with: &str) {
    let (what, with) = (wide(what), wide(with));
    // SAFETY: the texts end in 0.
    unsafe { ShellExecuteW(null_mut(), null(), what.as_ptr(), with.as_ptr(), null(), SW_SHOWNORMAL) };
}

/// The parts that wait while the program is at work.
const RESTING: [usize; 7] = [GAME, CHOOSE_GAME, OUT, CHOOSE_OUT, GENTLY, FAST, CHOSEN];

fn start(s: &Shown) {
    let checked = find::check(&folder(&s.read(GAME))).and_then(|g| Ok((output::prepare(&folder(&s.read(OUT)), Some(&g))?, g)));
    let (out, game) = match checked {
        Ok(both) => both,
        Err(e) => {
            s.box_of(&e, MB_OK | MB_ICONWARNING);
            return;
        }
    };
    if out.exists() && !s.yes(&format!("There is an older disc image with this name:\n{}\n\nReplace it?", out.display())) { return }
    let pc = Pc::now();
    let warnings = pc.warnings();
    if !warnings.is_empty() && !s.yes(&format!("{}\n\nBegin all the same?", warnings.join("\n"))) { return }
    let threads = pace(s).threads(pc.threads);
    let child = std::env::current_exe().and_then(|me| {
        Command::new(me).args(command(&game, &out, threads)).creation_flags(CREATE_NO_WINDOW).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn()
    });
    let mut child = match child {
        Ok(c) => c,
        Err(e) => {
            s.box_of(&format!("The work cannot begin: {}.\nA virus scanner may hold the program back. Try again, or start it once more.", system::io_words(&e)), MB_OK | MB_ICONWARNING);
            return;
        }
    };
    ends_with_us(&child);
    let (said, told) = (child.stdout.take(), child.stderr.take());
    let child = Arc::new(Mutex::new(child));
    let (window, theirs) = (s.window as usize, Arc::clone(&child));
    std::thread::spawn(move || {
        let words = std::thread::spawn(move || {
            let mut all: Vec<u8> = vec![];
            told.map(|mut t| t.read_to_end(&mut all));
            String::from_utf8_lossy(&all).into_owned()
        });
        for line in said.into_iter().flat_map(|o| BufReader::new(o).split(b'\n')).map_while(Result::ok) {
            post(window, SAID, 0, String::from_utf8_lossy(&line).trim_end().to_string());
        }
        let words = words.join().unwrap_or_default();
        let good = theirs.lock().unwrap_or_else(PoisonError::into_inner).wait().is_ok_and(|e| e.success());
        post(window, ENDED, good.into(), words);
    });
    RUN.set(Some(Run { child, begun: Instant::now(), out, heard: Heard::default(), stopped: false }));
    s.enable(&RESTING, false);
    slid(s);
    s.show(SHOW, false);
    s.show(HOW, false);
    s.say(MAKE, "Stop");
    tell(s);
}

/// Should this program end in whatever way, the one at work ends too and does not go on unseen.
fn ends_with_us(child: &Child) {
    // SAFETY: the structure is all zeros but for what is set, and its size is given. The job is never closed: Windows does it at our end.
    unsafe {
        let job = CreateJobObjectW(null(), null());
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(job, JobObjectExtendedLimitInformation, (&raw const limits).cast(), size_of_val(&limits) as u32);
        AssignProcessToJobObject(job, child.as_raw_handle().cast());
    }
}

fn stop() {
    RUN.with_borrow_mut(|r| if let Some(r) = r {
        r.stopped = true;
        let _ = r.child.lock().unwrap_or_else(PoisonError::into_inner).kill();
    });
}

fn said(s: &Shown, line: &str) {
    RUN.with_borrow_mut(|r| if let Some(r) = r { r.heard.line(line) });
    tell(s);
}

/// Shows how far it is, once a second and with each news.
fn tell(s: &Shown) {
    let Some((h, took)) = RUN.with_borrow(|r| r.as_ref().map(|r| (r.heard.clone(), r.begun.elapsed()))) else { return };
    s.send(BAR, PBM_SETPOS, h.far() as usize, 0);
    s.say(STEP, &h.step());
    let news = if h.more().is_empty() { String::new() } else { format!("{}.\r\n", h.more()) };
    s.say(MORE, &format!("{news}Time so far: {}", pc::clock(took)));
}

fn ended(s: &Shown, good: bool, words: &str) {
    let Some(r) = RUN.take() else { return };
    s.enable(&RESTING, true);
    slid(s);
    s.say(MAKE, "Make the disc");
    let good = good && r.heard.ready;
    s.send(BAR, PBM_SETPOS, if good { 1000 } else { 0 }, 0);
    if good {
        s.say(STEP, &format!("Your disc is ready, after {}", pc::clock(r.begun.elapsed())));
        let made = r.heard.made.map_or_else(|| r.out.clone(), PathBuf::from);
        let other = if made == r.out { String::new() } else { format!("What had this name stayed as it was; the disc is called {}. ", made.file_name().unwrap_or_default().to_string_lossy()) };
        s.say(MORE, &format!("{other}In PCSX2: System, Start File, and choose it. It is made of your own copy of the game: do not share it."));
        MADE.set(made);
        s.show(SHOW, true);
        s.show(HOW, how_to_play().is_some());
        // SAFETY: a structure of the size that it names; the window is ours.
        unsafe { FlashWindowEx(&FLASHWINFO { cbSize: size_of::<FLASHWINFO>() as u32, hwnd: s.window, dwFlags: FLASHW_ALL | FLASHW_TIMERNOFG, uCount: 3, dwTimeout: 0 }) };
    } else {
        s.say(STEP, if r.stopped { "Stopped" } else { "It did not work" });
        s.say(MORE, STOPPED);
        if !r.stopped {
            let words = if words.trim().is_empty() { "The program ended without a word. Please try again. If it happens again, tell us (Issues on the page where you got it)." } else { words };
            s.box_of(words, MB_OK | MB_ICONWARNING);
        }
    }
    room(s);
}
