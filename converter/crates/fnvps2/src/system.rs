//! What is asked of Windows. Elsewhere the answer is "not known".

use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hive {
    User,
    Machine,
}

#[cfg(windows)]
mod os {
    use super::*;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    use windows_sys::Win32::System::Console::{AllocConsole, FreeConsole, GetConsoleProcessList, GetStdHandle, STD_OUTPUT_HANDLE};
    use windows_sys::Win32::Foundation::FILETIME;
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SetThreadExecutionState, ES_CONTINUOUS, ES_SYSTEM_REQUIRED};
    use windows_sys::Win32::System::ProcessStatus::{K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows_sys::Win32::System::Threading::GetSystemTimes;
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ};
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
        s.as_ref().encode_wide().chain([0]).collect()
    }

    pub fn registry(hive: Hive, key: &str, value: &str) -> Option<String> {
        let hive = if hive == Hive::User { HKEY_CURRENT_USER } else { HKEY_LOCAL_MACHINE };
        let (key, value, mut text) = (wide(key), wide(value), vec![0u16; 1024]);
        let mut size = (text.len() * 2) as u32;
        // SAFETY: the names end in 0 and `size` is the size of `text` in bytes.
        let result = unsafe { RegGetValueW(hive, key.as_ptr(), value.as_ptr(), RRF_RT_REG_SZ, std::ptr::null_mut(), text.as_mut_ptr().cast(), &mut size) };
        text.truncate((size as usize / 2).saturating_sub(1)); // the size counts the 0
        (result == 0 && !text.is_empty()).then(|| String::from_utf16_lossy(&text))
    }

    pub fn memory() -> Option<(u64, u64)> {
        // SAFETY: all zeros is a valid value, and the length is set as the call asks.
        unsafe {
            let mut m: MEMORYSTATUSEX = std::mem::zeroed();
            m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
            (GlobalMemoryStatusEx(&mut m) != 0).then_some((m.ullAvailPhys, m.ullTotalPhys))
        }
    }

    pub fn on_battery() -> bool {
        // SAFETY: all zeros is a valid value. 0: no power from outside; 1: some; 255: nobody knows.
        unsafe {
            let mut p = std::mem::zeroed();
            GetSystemPowerStatus(&mut p) != 0 && p.ACLineStatus == 0
        }
    }

    pub fn busy() -> Option<crate::pc::Busy> {
        let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        let mut t = [zero; 3];
        let [idle, kernel, user] = &mut t;
        // SAFETY: three places for three times.
        let there = unsafe { GetSystemTimes(idle, kernel, user) } != 0;
        let n = |t: FILETIME| u64::from(t.dwHighDateTime) << 32 | u64::from(t.dwLowDateTime);
        there.then(|| crate::pc::Busy { idle: n(t[0]), all: n(t[1]) + n(t[2]) }) // the time of the kernel has the idle one in it
    }

    pub fn takes(program: &std::process::Child) -> Option<u64> {
        use std::os::windows::io::AsRawHandle;
        // SAFETY: all zeros is a valid value and the size is that of the structure; the handle lives as long as `program`.
        unsafe {
            let mut m: PROCESS_MEMORY_COUNTERS = std::mem::zeroed();
            (K32GetProcessMemoryInfo(program.as_raw_handle().cast(), &mut m, size_of::<PROCESS_MEMORY_COUNTERS>() as u32) != 0).then_some(m.WorkingSetSize as u64)
        }
    }

    pub fn free_space(dir: &Path) -> Option<u64> {
        let (dir, mut free) = (wide(dir), 0);
        // SAFETY: the name ends in 0; the numbers not wanted may be null.
        (unsafe { GetDiskFreeSpaceExW(dir.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) } != 0).then_some(free)
    }

    /// Whether anybody has it open, whatever they let others do with it. A virus scanner may, for a moment.
    pub fn in_use(file: &Path) -> bool {
        use std::os::windows::fs::OpenOptionsExt;
        const SHARING_VIOLATION: i32 = 32;
        let open = || std::fs::File::options().read(true).share_mode(0).open(file).is_err_and(|e| e.raw_os_error() == Some(SHARING_VIOLATION));
        (0..5).all(|i| {
            if i > 0 { std::thread::sleep(std::time::Duration::from_millis(200)) }
            open()
        })
    }

    /// How many programs share the console that this one has; 0 without one.
    fn sharing() -> u32 {
        let mut ids = [0u32; 2];
        // SAFETY: the length is the array's.
        unsafe { GetConsoleProcessList(ids.as_mut_ptr(), 2) }
    }

    pub fn own_window() -> bool {
        sharing() == 1
    }

    pub fn double_clicked() -> bool {
        use std::io::IsTerminal;
        match sharing() {
            0 => unheard(),
            n => n == 1 && std::io::stdout().is_terminal(),
        }
    }

    /// Nobody hears what is printed: no console, no file and no pipe.
    fn unheard() -> bool {
        // SAFETY: only asks.
        unsafe { GetStdHandle(STD_OUTPUT_HANDLE) }.is_null()
    }

    pub fn no_console() {
        // SAFETY: only gives the console back.
        unsafe { FreeConsole() };
    }

    pub fn some_console() {
        // SAFETY: only asks for a console; with one already it is refused, and that is well.
        if sharing() == 0 && unheard() { unsafe { AllocConsole() }; }
    }

    pub fn stay_awake() {
        // SAFETY: only numbers. It holds as long as this thread lives.
        unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED) };
    }

    pub fn set_sparse(file: &std::fs::File) -> bool {
        use std::os::windows::io::AsRawHandle;
        const FSCTL_SET_SPARSE: u32 = 0x0009_00C4;
        unsafe extern "system" {
            fn DeviceIoControl(
                device: *mut core::ffi::c_void,
                code: u32,
                in_buf: *const core::ffi::c_void,
                in_len: u32,
                out_buf: *mut core::ffi::c_void,
                out_len: u32,
                returned: *mut u32,
                overlapped: *mut core::ffi::c_void,
            ) -> i32;
        }
        let mut returned = 0u32;
        // SAFETY: valid file handle, null buffers for zero-argument FSCTL_SET_SPARSE, valid out u32.
        unsafe { DeviceIoControl(file.as_raw_handle().cast(), FSCTL_SET_SPARSE, std::ptr::null(), 0, std::ptr::null_mut(), 0, &mut returned, std::ptr::null_mut()) != 0 }
    }
}

#[cfg(unix)]
mod os {
    use super::*;
    use std::os::unix::ffi::OsStrExt;

    #[repr(C)]
    struct StatVfs {
        f_bsize: u64,
        f_frsize: u64,
        f_blocks: u64,
        f_bfree: u64,
        f_bavail: u64,
        f_files: u64,
        f_ffree: u64,
        f_favail: u64,
        f_fsid: u64,
        f_flag: u64,
        f_namemax: u64,
        f_spare: [i32; 6],
    }

    unsafe extern "C" {
        fn statvfs(path: *const std::ffi::c_char, buf: *mut StatVfs) -> std::ffi::c_int;
    }

    pub fn registry(_: Hive, _: &str, _: &str) -> Option<String> {
        None
    }

    fn kb(line: &str, key: &str) -> Option<u64> {
        let rest = line.strip_prefix(key)?.trim();
        let number = rest.split_whitespace().next()?.parse::<u64>().ok()?;
        Some(number.saturating_mul(1024))
    }

    pub fn memory() -> Option<(u64, u64)> {
        let meminfo = std::fs::read_to_string("/proc/meminfo").ok()?;
        let there = meminfo.lines().find_map(|l| kb(l, "MemTotal:"))?;
        let available = meminfo.lines().find_map(|l| kb(l, "MemAvailable:"))?;
        let limit = std::fs::read_to_string("/proc/self/limits").ok().and_then(|t| {
            let line = t.lines().find(|l| l.starts_with("Max address space"))?;
            let soft = line["Max address space".len()..].split_whitespace().next()?;
            let bytes = soft.parse::<u64>().ok()?;
            (bytes < (1u64 << 60)).then_some(bytes)
        });
        let limited = limit.map(|limit| {
            let used = std::fs::read_to_string("/proc/self/status")
                .ok()
                .and_then(|t| t.lines().find_map(|l| kb(l, "VmSize:")))
                .unwrap_or(0);
            limit.saturating_sub(used)
        });
        Some((limited.map_or(available, |l| l.min(available)), there))
    }

    pub fn on_battery() -> bool {
        false
    }

    pub fn busy() -> Option<crate::pc::Busy> {
        None
    }

    pub fn takes(_: &std::process::Child) -> Option<u64> {
        None
    }

    pub fn free_space(dir: &Path) -> Option<u64> {
        let path = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
        // SAFETY: the path ends in 0 and the buffer is a valid StatVfs of the platform's layout.
        let mut s: StatVfs = unsafe { std::mem::zeroed() };
        let result = unsafe { statvfs(path.as_ptr(), &mut s) };
        if result != 0 {
            return None;
        }
        let unit = if s.f_frsize > 0 { s.f_frsize } else { s.f_bsize };
        s.f_bavail.checked_mul(unit)
    }

    pub fn in_use(file: &Path) -> bool {
        let Ok(f) = std::fs::File::options().read(true).write(true).open(file).or_else(|_| std::fs::File::open(file)) else {
            return false;
        };
        matches!(f.try_lock(), Err(std::fs::TryLockError::WouldBlock))
    }

    pub fn own_window() -> bool {
        false
    }

    pub fn double_clicked() -> bool {
        false
    }

    pub fn no_console() {}
    pub fn some_console() {}
    pub fn stay_awake() {}

    /// Elsewhere a hole takes no room without being asked for.
    pub fn set_sparse(_: &std::fs::File) -> bool {
        true
    }
}

/// A text in the registry; it is only read.
pub fn registry(hive: Hive, key: &str, value: &str) -> Option<String> {
    os::registry(hive, key, value)
}

/// Bytes of memory that are free now.
pub fn free_memory() -> Option<u64> {
    memory().map(|m| m.0)
}

/// Bytes of memory that are free now, and all there are.
pub fn memory() -> Option<(u64, u64)> {
    os::memory()
}

/// Whether the PC has no power from outside.
pub fn on_battery() -> bool {
    os::on_battery()
}

/// How long the processor has worked and rested since the PC was started.
pub fn busy() -> Option<crate::pc::Busy> {
    os::busy()
}

/// Bytes of memory that a program takes now.
pub fn takes(program: &std::process::Child) -> Option<u64> {
    os::takes(program)
}

/// Bytes that this user may still write to the drive of `dir`, a folder that exists.
pub fn free_space(dir: &Path) -> Option<u64> {
    os::free_space(dir)
}

/// Removes system error codes and phrases from a message that came from a place this crate does not control.
pub fn plain_io_text(mut text: String) -> String {
    if !text.contains("os error") && !text.contains("Os {") {
        return text;
    }
    let mut changed = false;
    let known = [
        ("No such file or directory (os error 2)", "the file or folder is not there"),
        ("Permission denied (os error 13)", "you are not allowed to read or write it"),
        ("Operation not permitted (os error 1)", "you are not allowed to read or write it"),
        ("Is a directory (os error 21)", "it is a folder, not a file"),
        ("Not a directory (os error 20)", "it is a file, not a folder"),
        ("No space left on device (os error 28)", "there is no room left on the disk"),
        ("Read-only file system (os error 30)", "the place is read-only"),
        ("File exists (os error 17)", "a file or folder with that name is already there"),
        ("Invalid argument (os error 22)", "the name is not valid for this system"),
        ("Input/output error (os error 5)", "the disk refused the operation"),
    ];
    for (from, to) in known {
        if text.contains(from) {
            text = text.replace(from, to);
            changed = true;
        }
    }
    for open in ["(os error ", "Os {"] {
        if !text.contains(open) {
            continue;
        }
        let close = if open == "Os {" { '}' } else { ')' };
        let mut out = String::with_capacity(text.len());
        let mut rest = text.as_str();
        while let Some(i) = rest.find(open) {
            out.push_str(&rest[..i]);
            let tail = &rest[i..];
            if let Some(end) = tail.find(close) {
                out.push_str("the system refused the operation");
                rest = &tail[end + close.len_utf8()..];
                changed = true;
            } else {
                out.push_str(tail);
                rest = "";
                break;
            }
        }
        out.push_str(rest);
        text = out;
    }
    if changed && !text.contains("try again") && !text.contains("Choose another") && !text.contains("Check") {
        text.push_str("\nCheck the path and that you are allowed to read or write it, then try again.");
    }
    text
}

/// What went wrong, in words for a player; never a bare system error code.
pub fn io_words(e: &std::io::Error) -> String {
    use std::io::ErrorKind::*;
    match e.kind() {
        NotFound => "the file or folder is not there".into(),
        PermissionDenied => "you are not allowed to read or write it".into(),
        AlreadyExists => "a file or folder with that name is already there".into(),
        ReadOnlyFilesystem => "the place is read-only".into(),
        StorageFull | QuotaExceeded => "there is no room left on the disk".into(),
        InvalidInput | InvalidFilename => "the name is not valid for this system".into(),
        IsADirectory => "it is a folder, not a file".into(),
        NotADirectory => "it is a file, not a folder".into(),
        UnexpectedEof => "the file ends too soon".into(),
        _ => "the system refused the operation".into(),
    }
}

/// Whether another program has this file open. A file that is not there is not in use.
#[must_use]
pub fn in_use(file: &Path) -> bool {
    os::in_use(file)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use crate::testing::Folder;

    #[test]
    fn a_file_being_written_is_in_use() {
        let f = Folder::new("locked");
        let path = f.path("a.iso.123.part");
        std::fs::write(&path, b"x").unwrap();
        let held = std::fs::File::options().read(true).write(true).open(&path).unwrap();
        held.try_lock().unwrap();
        assert!(in_use(&path), "a locked part file must be in use");
        drop(held);
        assert!(!in_use(&path), "an unlocked file is not in use");
        assert!(!in_use(&f.path("not there")), "a missing file is not in use");
    }

    #[test]
    fn free_space_and_memory_are_known_by_the_system() {
        let f = Folder::new("system-space");
        let space = free_space(&f.path("")).expect("free space must be known on this system");
        assert!(space > 0, "{space}");
        let memory = free_memory().expect("free memory must be known on this system");
        assert!(memory > 0, "{memory}");
        let e = crate::output::room_for(&[(&f.path(""), space.saturating_add(100 << 20))], &free_space).unwrap_err();
        assert!(e.contains("will be written") && e.contains("are free") && e.contains("MB"), "{e}");
    }
}

/// Whether the console window closes with this program, as after a double click.
pub fn own_window() -> bool {
    os::own_window()
}

/// Whether the program was started by itself, with nobody to read what it prints: by a double click, not from a terminal or by another program.
pub fn double_clicked() -> bool {
    os::double_clicked()
}

/// Gives back the console that Windows opened for this program: the window has no use for it.
pub fn no_console() {
    os::no_console();
}

/// A console where there is none and nobody else hears what is printed: started from a shortcut with a command, say.
pub fn some_console() {
    os::some_console();
}

/// The computer does not go to sleep by itself as long as this thread lives. The lid and the button still do it.
pub fn stay_awake() {
    os::stay_awake();
}

/// Marks a newly created file sparse (NTFS) so an outer-edge DVD hole uses no disk space.
pub fn set_sparse(file: &std::fs::File) -> bool {
    os::set_sparse(file)
}
