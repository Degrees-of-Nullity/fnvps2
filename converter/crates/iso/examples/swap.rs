//! A disc with other files: `swap <in.iso> <folder> <kiln.elf> <out.iso>`. What lies in the folder under a name of the disc takes its place, the engine
//! too; the order, volume name, and inner/outer layout stay. An empty one takes the name off the disc, one that the disc has not comes last.
//! Reads entries via `Read + Seek` so a 4,000 MiB sparse outer-edge DVD is never loaded whole into memory.
use std::fs::File;
use std::io::{Seek, SeekFrom, Write};
use std::path::Path;

#[cfg(windows)]
fn set_sparse(file: &File) -> bool {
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

#[cfg(not(windows))]
fn set_sparse(_: &File) -> bool {
    false
}

fn write_plan(out: &Path, plan: &iso::DiscPlan, files: &[iso::File], sparse_fn: Option<impl FnOnce(&File) -> bool>) -> Result<bool, String> {
    let part = out.with_extension(format!("iso.{}.part", std::process::id()));
    let write = || -> std::io::Result<bool> {
        let mut f = File::create(&part)?;
        if let Some(mark) = sparse_fn {
            if !mark(&f) {
                drop(f);
                let _ = std::fs::remove_file(&part);
                return Ok(false);
            }
        }
        f.write_all(&plan.head)?;
        for (file, &off) in files.iter().zip(&plan.extents) {
            f.seek(SeekFrom::Start(off))?;
            f.write_all(&file.data)?;
        }
        f.set_len(plan.total_bytes)?;
        f.sync_all()?;
        drop(f);
        std::fs::rename(&part, out)?;
        Ok(true)
    };
    write().map_err(|e| {
        let _ = std::fs::remove_file(&part);
        e.to_string()
    })
}

fn swap_with(from: &Path, folder: &Path, engine: &Path, out: &Path, mark_sparse: impl FnOnce(&File) -> bool) -> Result<(usize, bool, Vec<String>), Box<dyn std::error::Error>> {
    let mut input = File::open(from)?;
    let (info, mut files) = iso::read_streaming(&mut input)?;
    drop(input);
    let mut swapped = Vec::new();
    for f in &mut files {
        let with = if f.data.starts_with(b"\x7fELF") { engine.to_path_buf() } else { folder.join(&f.name) };
        if let Ok(data) = std::fs::read(&with) {
            if data != f.data {
                swapped.push(f.name.clone());
            }
            f.data = data;
        }
    }
    let mut there: Vec<_> = std::fs::read_dir(folder)?.map(|e| e.map(|e| e.path())).collect::<Result<_, std::io::Error>>()?;
    there.sort();
    for path in there.iter().filter(|p| p.extension().is_some_and(|e| e == "DAT")) {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        if !files.iter().any(|f| f.name == name) {
            swapped.push(format!("{name} (new)"));
            files.push(iso::File { name, data: std::fs::read(path)? });
        }
    }
    files.retain(|f| !f.data.is_empty());
    let count = files.len();
    let one_sector_root = files.iter().any(|f| f.name == "SYSTEM.CNF");
    let target = info.outer.then(|| u64::from(info.total_sectors) * 2048);
    let (plan, placed) = iso::plan_image(&info.volume, files, target, one_sector_root)?;
    let used_outer = if info.outer {
        if write_plan(out, &plan, &placed, Some(mark_sparse))? {
            true
        } else {
            println!("note: this drive does not support sparse files; writing the small inner-edge layout instead.");
            let (inner_plan, inner_placed) = iso::plan_image(&info.volume, placed, None, one_sector_root)?;
            write_plan(out, &inner_plan, &inner_placed, None::<fn(&File) -> bool>)?;
            false
        }
    } else {
        write_plan(out, &plan, &placed, None::<fn(&File) -> bool>)?;
        false
    };
    Ok((count, used_outer, swapped))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [from, folder, engine, out] = &a[..] else { return Err("swap <in.iso> <folder> <kiln.elf> <out.iso>".into()) };
    let (count, outer, swapped) = swap_with(Path::new(from), Path::new(folder), Path::new(engine), Path::new(out), set_sparse)?;
    let layout = if outer { "outer" } else { "inner" };
    println!("{count} files ({layout}), other ones: {}", swapped.join(" "));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("fnvps2-iso-swap-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn swap_empty_folder_preserves_inner_and_outer_bytes() {
        let dir = temp_dir("same");
        let empty = dir.join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        let elf = b"\x7fELF\x02\x01\x01".to_vec();
        let elf_path = dir.join("kiln.elf");
        std::fs::write(&elf_path, &elf).unwrap();
        let rest = vec![
            iso::File { name: "DISC.DAT".into(), data: vec![1, 2, 3, 4] },
            iso::File { name: "ROOM00.DAT".into(), data: vec![0xAB; 5000] },
        ];
        // Inner disc round-trip.
        let inner_in = dir.join("inner_in.iso");
        let inner_out = dir.join("inner_out.iso");
        let inner_bytes = iso::ps2_disc("MYVOL", "KILN_000.01", elf.clone(), rest.clone()).unwrap();
        std::fs::write(&inner_in, &inner_bytes).unwrap();
        let (n, used_outer, swapped) = swap_with(&inner_in, &empty, &elf_path, &inner_out, set_sparse).unwrap();
        assert_eq!((n, used_outer, swapped.is_empty()), (4, false, true));
        assert_eq!(std::fs::read(&inner_out).unwrap(), inner_bytes);

        // Outer disc (4 MiB) round-trip + replace one file while keeping outer extents.
        let outer_in = dir.join("outer_in.iso");
        let outer_out = dir.join("outer_out.iso");
        let target = 4 * 1024 * 1024u64;
        let (plan, placed) = iso::plan_ps2_disc("MYVOL", "KILN_000.01", elf, rest, Some(target)).unwrap();
        assert!(write_plan(&outer_in, &plan, &placed, None::<fn(&File) -> bool>).unwrap());
        let outer_bytes = std::fs::read(&outer_in).unwrap();
        let (n, used_outer, swapped) = swap_with(&outer_in, &empty, &elf_path, &outer_out, |_| true).unwrap();
        assert_eq!((n, used_outer, swapped.is_empty()), (4, true, true));
        assert_eq!(std::fs::read(&outer_out).unwrap(), outer_bytes);

        let patch = dir.join("patch");
        std::fs::create_dir_all(&patch).unwrap();
        std::fs::write(patch.join("ROOM00.DAT"), vec![0xCD; 6000]).unwrap();
        let outer_patched = dir.join("outer_patched.iso");
        let (_, used_outer, swapped) = swap_with(&outer_in, &patch, &elf_path, &outer_patched, |_| true).unwrap();
        assert!(used_outer && swapped == vec!["ROOM00.DAT"]);
        let mut reader = File::open(&outer_patched).unwrap();
        let info = iso::inspect(&mut reader).unwrap();
        assert!(info.outer && info.volume == "MYVOL" && u64::from(info.total_sectors) * 2048 == target);
        let r0 = info.entries.iter().find(|e| e.name == "ROOM00.DAT").unwrap();
        assert_eq!(iso::read_entry(&mut reader, r0).unwrap(), vec![0xCD; 6000]);

        // Sparse-unsupported fallback writes compact inner layout without error.
        let fallback_out = dir.join("fallback.iso");
        let (_, used_outer, _) = swap_with(&outer_in, &empty, &elf_path, &fallback_out, |_| false).unwrap();
        assert!(!used_outer && std::fs::metadata(&fallback_out).unwrap().len() < target);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
