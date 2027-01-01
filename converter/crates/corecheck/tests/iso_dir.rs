//! Law 52.1 (`#184.1`): Checked two-sector ISO9660 PVD root and single-sector directory scan.

use corecheck as _;
use std::ffi::{c_char, CString};

const SECTOR: usize = 2048;

extern "C" {
    fn core_iso_pvd_root(sector16: *const u8, bytes: u32, root_lba: *mut u32, root_size: *mut u32) -> bool;
    fn core_iso_dir_find(sector: *const u8, sector_bytes: u32, name: *const c_char, lba: *mut u32, size: *mut u32) -> bool;
}

fn pvd_root(sector16: &[u8]) -> Option<(u32, u32)> {
    let (mut lba, mut size) = (0u32, 0u32);
    unsafe { core_iso_pvd_root(sector16.as_ptr(), sector16.len() as u32, &mut lba, &mut size) }.then_some((lba, size))
}

fn dir_find(sector: &[u8], name: &str) -> Option<(u32, u32)> {
    let cname = CString::new(name).unwrap();
    let (mut lba, mut size) = (0u32, 0u32);
    unsafe { core_iso_dir_find(sector.as_ptr(), sector.len() as u32, cname.as_ptr(), &mut lba, &mut size) }.then_some((lba, size))
}

fn make_two_sector_iso() -> (Vec<u8>, iso::DiscInfo) {
    // 41 FILE00..40 + SYSTEM.CNF + KILN_000.01 fills sector 0; TITLES.DAT + ZLAST.DAT spill into sector 1.
    let mut rest: Vec<iso::File> = (0..41).map(|i| iso::File { name: format!("FILE{i:02}.DAT"), data: vec![i as u8; 10 + i] }).collect();
    for name in ["TITLES.DAT", "ZLAST.DAT"] {
        rest.push(iso::File { name: name.into(), data: vec![0x5a; 333] });
    }
    let (plan, files) = iso::plan_ps2_disc("TWOTEST", "KILN_000.01", b"\x7fELF".to_vec(), rest, None).expect("2-sector PS2 ISO");
    let mut img = vec![0u8; plan.total_bytes as usize];
    img[..plan.head.len()].copy_from_slice(&plan.head);
    for (file, &off) in files.iter().zip(&plan.extents) {
        let start = off as usize;
        img[start..start + file.data.len()].copy_from_slice(&file.data);
    }
    let info = iso::inspect(&mut std::io::Cursor::new(&img)).expect("inspect 2-sector ISO");
    assert_eq!(info.root_size, 2 * SECTOR as u32);
    (img, info)
}

#[test]
fn iso_dir_reads_two_sector_root_and_rejects_corruption() {
    let (img, info) = make_two_sector_iso();
    let pvd = &img[16 * SECTOR..17 * SECTOR];

    let (root_lba, root_size) = pvd_root(pvd).expect("valid 2-sector PVD");
    assert_eq!((root_lba, root_size), (info.root_sector, 2 * SECTOR as u32));

    let sec0 = &img[root_lba as usize * SECTOR..(root_lba as usize + 1) * SECTOR];
    let sec1 = &img[(root_lba as usize + 1) * SECTOR..(root_lba as usize + 2) * SECTOR];

    // Sector 0 hit.
    let entry_sys = info.entries.iter().find(|e| e.name == "SYSTEM.CNF").unwrap();
    assert_eq!(dir_find(sec0, "SYSTEM.CNF"), Some((entry_sys.extent_sector, entry_sys.size)));
    let entry_boot = info.entries.iter().find(|e| e.name == "KILN_000.01").unwrap();
    assert_eq!(dir_find(sec0, "KILN_000.01"), Some((entry_boot.extent_sector, entry_boot.size)));
    assert_eq!(dir_find(sec0, "TITLES.DAT"), None);

    // Sector 1 hits including last file.
    let entry_titles = info.entries.iter().find(|e| e.name == "TITLES.DAT").unwrap();
    assert_eq!(dir_find(sec1, "TITLES.DAT"), Some((entry_titles.extent_sector, entry_titles.size)));
    let entry_last = info.entries.iter().find(|e| e.name == "ZLAST.DAT").unwrap();
    assert_eq!(dir_find(sec1, "ZLAST.DAT"), Some((entry_last.extent_sector, entry_last.size)));
    assert_eq!(dir_find(sec1, "MISSING.DAT"), None);

    // Truncated PVD or invalid magic/block size/root size/LE!=BE rejected.
    assert_eq!(pvd_root(&pvd[..SECTOR - 1]), None);
    let mut bad = pvd.to_vec();
    bad[0] = 2;
    assert_eq!(pvd_root(&bad), None);
    let mut bad = pvd.to_vec();
    bad[128] ^= 1;
    assert_eq!(pvd_root(&bad), None);
    let mut bad = pvd.to_vec();
    bad[166..170].copy_from_slice(&(3 * SECTOR as u32).to_le_bytes());
    bad[170..174].copy_from_slice(&(3 * SECTOR as u32).to_be_bytes());
    assert_eq!(pvd_root(&bad), None);
    let mut bad = pvd.to_vec();
    bad[166..170].copy_from_slice(&3000u32.to_le_bytes());
    bad[170..174].copy_from_slice(&3000u32.to_be_bytes());
    assert_eq!(pvd_root(&bad), None);
    let mut bad = pvd.to_vec();
    bad[158] ^= 1;
    assert_eq!(pvd_root(&bad), None);
    let mut bad = pvd.to_vec();
    bad[166] ^= 1;
    assert_eq!(pvd_root(&bad), None);

    // 1-sector PVD is still accepted by iso_pvd_root.
    let mut pvd1 = pvd.to_vec();
    pvd1[166..170].copy_from_slice(&(SECTOR as u32).to_le_bytes());
    pvd1[170..174].copy_from_slice(&(SECTOR as u32).to_be_bytes());
    assert_eq!(pvd_root(&pvd1), Some((info.root_sector, SECTOR as u32)));

    // Lying record length (< 34, past sector end, name past record).
    let mut bad = sec1.to_vec();
    bad[0] = 33;
    assert_eq!(dir_find(&bad, "TITLES.DAT"), None);
    let mut bad = sec1.to_vec();
    bad[0] = 0;
    assert_eq!(dir_find(&bad, "TITLES.DAT"), None);
    let mut bad = sec1.to_vec();
    bad[32] = bad[0]; // 33 + name_len > len
    assert_eq!(dir_find(&bad, "TITLES.DAT"), None);
    assert_eq!(dir_find(&sec1[..10], "TITLES.DAT"), None);

    // LE != BE mismatch on LBA and size rejected.
    let mut bad = sec1.to_vec();
    bad[2] ^= 1;
    assert_eq!(dir_find(&bad, "TITLES.DAT"), None);
    let mut bad = sec1.to_vec();
    bad[10] ^= 1;
    assert_eq!(dir_find(&bad, "TITLES.DAT"), None);

    // Directory flag (2) and multi-extent flag (0x80) skipped.
    let mut bad = sec1.to_vec();
    bad[25] |= 2;
    assert_eq!(dir_find(&bad, "TITLES.DAT"), None);
    let mut bad = sec1.to_vec();
    bad[25] |= 0x80;
    assert_eq!(dir_find(&bad, "TITLES.DAT"), None);
}
