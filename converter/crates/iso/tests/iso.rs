use iso::{image, ps2_disc, read, File};

const S: usize = 2048;
const ROOT: usize = 259;

fn file(name: &str, size: usize) -> File {
    File { name: name.into(), data: (0..size).map(|i| (i * 7 + size) as u8 | 1).collect() }
}

/// 100 files, not in sorted order, with sizes around the sector size.
fn hundred() -> Vec<File> {
    let sizes = [0, 1, 2047, 2048, 2049, 4096, 5000];
    (0..100).map(|i| file(&format!("FILE{:04}.BIN", i * 37 % 100), sizes[i % 7])).collect()
}

/// (name, extent, size) of each record, checked for sector borders.
fn records(image: &[u8]) -> Vec<(Vec<u8>, usize, usize)> {
    let le = |at: usize| u32::from_le_bytes(image[at..at + 4].try_into().unwrap()) as usize;
    let be = |at: usize| u32::from_be_bytes(image[at..at + 4].try_into().unwrap()) as usize;
    let end = ROOT * S + le(ROOT * S + 10);
    let (mut at, mut out) = (ROOT * S, Vec::new());
    while at < end {
        let length = image[at] as usize;
        if length == 0 {
            at = (at / S + 1) * S;
            continue;
        }
        assert_eq!(length % 2, 0);
        assert_eq!(at / S, (at + length - 1) / S);
        assert_eq!((le(at + 2), le(at + 10)), (be(at + 6), be(at + 14)));
        assert_eq!(image[at + 18..at + 25], [126, 1, 1, 0, 0, 0, 0]);
        assert_eq!(image[at + 28..at + 32], [1, 0, 0, 1]);
        let name = image[at + 33..at + 33 + image[at + 32] as usize].to_vec();
        out.push((name, le(at + 2), le(at + 10)));
        at += length;
    }
    out
}

#[test]
fn round_trip() {
    let three = vec![file("Z.TXT", 2049), file("EMPTY", 0), file("KILN_000.01", 2048)];
    for files in [vec![], vec![file("A.B", 0)], vec![file("A.B", 2047)], three, hundred()] {
        let image = image("TEST", &files).unwrap();
        assert_eq!(read(&image).unwrap(), files);
        assert_eq!(image.len() % (16 * S), 0);
        assert!(image.len() >= 1 << 20);
    }
    let large = vec![file("BIG.BIN", 3_000_000)];
    let image = image("TEST", &large).unwrap();
    assert_eq!(image.len(), (ROOT + 1 + 1465).next_multiple_of(16) * S);
    assert_eq!(read(&image).unwrap(), large);
}

#[test]
fn descriptor() {
    let image = image("KILN_DISC", &[file("A.B", 5)]).unwrap();
    assert!(image[..16 * S].iter().all(|&b| b == 0));
    let d = &image[16 * S..17 * S];
    assert_eq!(&d[..8], b"\x01CD001\x01\0");
    assert_eq!(&d[8..40], format!("{:32}", "PLAYSTATION").as_bytes());
    assert_eq!(&d[40..72], format!("{:32}", "KILN_DISC").as_bytes());
    assert_eq!(d[80..88], [0, 2, 0, 0, 0, 0, 2, 0]); // 512 sectors
    assert_eq!(d[120..132], [1, 0, 0, 1, 1, 0, 0, 1, 0, 8, 8, 0]);
    assert_eq!(d[132..140], [10, 0, 0, 0, 0, 0, 0, 10]);
    assert_eq!(d[140..156], [1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 1, 2, 0, 0, 0, 0]);
    assert_eq!(d[156..174], [34, 0, 3, 1, 0, 0, 0, 0, 1, 3, 0, 8, 0, 0, 0, 0, 8, 0]);
    assert_eq!(d[174..190], [126, 1, 1, 0, 0, 0, 0, 2, 0, 0, 1, 0, 0, 1, 1, 0]);
    assert_eq!(&d[813..830], b"2026010100000000\0");
    assert_eq!(d[881], 1);
    assert_eq!(&image[17 * S..17 * S + 8], b"\xffCD001\x01\0");
    assert_eq!(image[257 * S..257 * S + 10], [1, 0, 3, 1, 0, 0, 1, 0, 0, 0]);
    assert_eq!(image[258 * S..258 * S + 10], [1, 0, 0, 0, 1, 3, 0, 1, 0, 0]);
}

#[test]
fn directory() {
    let files = hundred();
    let image = image("TEST", &files).unwrap();
    let all = records(&image);
    assert_eq!(all[0], (vec![0], ROOT, 3 * S));
    assert_eq!(all[1], (vec![1], ROOT, 3 * S));
    assert_eq!(all.len(), 102);
    assert!(all.windows(2).all(|p| p[0].0 < p[1].0));
    let mut next = ROOT + 3;
    for file in &files {
        let name = format!("{};1", file.name).into_bytes();
        let (_, extent, size) = *all.iter().find(|r| r.0 == name).unwrap();
        assert_eq!((extent, size), (next, file.data.len()));
        assert_eq!(image[extent * S..extent * S + size], file.data);
        next += size.div_ceil(S).max(1);
    }

    let names = ["A_.B", "A0.B", "A.B", "A.1", "A"].map(|n| file(n, 1));
    let all = records(&iso::image("TEST", &names).unwrap());
    let sorted: Vec<_> = all[2..].iter().map(|r| String::from_utf8_lossy(&r.0)).collect();
    assert_eq!(sorted, ["A.;1", "A.1;1", "A.B;1", "A0.B;1", "A_.B;1"]);
}

#[test]
fn reproducible() {
    assert!(image("TEST", &hundred()) == image("TEST", &hundred()));
}

#[test]
fn disc() {
    let elf = b"\x7fELF code".to_vec();
    let image = ps2_disc("KILN", "KILN_000.01", elf.clone(), vec![file("ROOM.BIN", 9)]).unwrap();
    let files = read(&image).unwrap();
    let config = b"BOOT2 = cdrom0:\\KILN_000.01;1\r\nVER = 1.00\r\nVMODE = NTSC\r\n";
    assert_eq!(files[0], File { name: "SYSTEM.CNF".into(), data: config.to_vec() });
    assert_eq!(files[1], File { name: "KILN_000.01".into(), data: elf.clone() });
    assert_eq!(files[2], file("ROOM.BIN", 9));

    // All files must be in the one sector of the directory that the console reads.
    let many = |n: usize| ps2_disc("KILN", "KILN_000.01", elf.clone(), (0..n).map(|i| file(&format!("ROOM{i:02}.DAT"), 1)).collect());
    assert!(many(41).is_ok() && many(42).is_err());

    assert!(ps2_disc("KILN", "KILN_000.01", b"MZ".to_vec(), vec![]).is_err());
    assert!(ps2_disc("KILN", "KILN", elf.clone(), vec![]).is_err());
    assert!(ps2_disc("KILN", "KILN_000.01", elf, vec![file("SYSTEM.CNF", 1)]).is_err());
}

#[test]
fn errors() {
    for name in [
        "", ".", "A.", ".B", "a.b", "A B.C", "A.B.C", "A-B.C", "A.B;1", "D/A.B", "\u{c4}.B",
        "NINECHARS.B", "NINECHARS", "A.LONG",
    ] {
        assert!(image("TEST", &[file(name, 1)]).is_err(), "{name:?}");
    }
    assert!(image("TEST", &[file("A.B", 1), file("C.D", 1), file("A.B", 2)]).is_err());
    for volume in ["", "test", "A B", "A.B", &"A".repeat(33)] {
        assert!(image(volume, &[]).is_err(), "{volume:?}");
    }
    assert!(image(&"A".repeat(32), &[]).is_ok());
}

#[test]
fn damaged() {
    let files = vec![file("A.B", 3000), file("EMPTY", 0), file("KILN_000.01", 10)];
    let mut image = image("TEST", &files).unwrap();
    // The last file ends in the fifth sector of the directory and what follows it.
    for length in 0..(ROOT + 5) * S {
        assert!(read(&image[..length]).is_err() || length >= (ROOT + 4) * S + 10);
    }
    for at in (16 * S..17 * S).chain(ROOT * S..(ROOT + 1) * S) {
        let old = image[at];
        for new in 0..=255 {
            image[at] = new;
            let _ = read(&image);
        }
        image[at] = old;
    }
    // Several damaged bytes at once, in the root record and the directory.
    let mut random = 1u32;
    for _ in 0..50_000 {
        let mut copy = image[..(ROOT + 5) * S].to_vec();
        for _ in 0..4 {
            random = random.wrapping_mul(1664525).wrapping_add(1013904223);
            let at = (random >> 16) as usize % 240;
            let at = if at < 34 { 16 * S + 156 + at } else { ROOT * S + at - 34 };
            copy[at] = (random >> 8) as u8;
        }
        let _ = read(&copy);
    }
    assert_eq!(read(&image).unwrap(), files);
}

/// The records of these 42 files and the two before them fill one sector to its last byte.
#[test]
fn a_directory_may_fill_its_sector() {
    let names = ["A", "B.C", "C", "ABCDE.F"].map(String::from).into_iter().chain((0..38).map(|i| format!("FILE00{i:02}.BIN")));
    let files: Vec<_> = names.map(|n| file(&n, 1)).collect();
    let mut image = image("TEST", &files).unwrap();
    let last = (ROOT + 1) * S - 48;
    assert_eq!((image[last], &image[last + 33..last + 45]), (48, &b"FILE0037.BIN"[..]));
    assert_eq!(records(&image)[0].2, S);
    assert_eq!(read(&image).unwrap(), files);
    image[last] = 50;
    assert!(read(&image).is_err(), "a record that goes on in the next sector");
}

#[test]
fn records_that_say_what_cannot_be() {
    let good = image("TEST", &[file("A.B", 1), file("C.D", 1)]).unwrap();
    let at = [ROOT * S + 68, ROOT * S + 68 + 38];
    let both = |n: usize| [(n as u32).to_le_bytes(), (n as u32).to_be_bytes()].concat();
    let changed = |changes: &[(usize, &[u8])]| {
        let mut image = good.clone();
        changes.iter().for_each(|(at, bytes)| image[*at..at + bytes.len()].copy_from_slice(bytes));
        read(&image).map(|files| files.iter().map(|f| f.data.len()).collect::<Vec<_>>())
    };
    assert_eq!(changed(&[]), Ok(vec![1, 1]));
    assert!(changed(&[(at[1], &[33]), (at[1] + 32, &[0])]).is_err(), "shorter than any");
    assert!(changed(&[(at[1] + 32, &[6])]).is_err(), "a name longer than its record");
    // One file may be all of the image. Two that lie over each other could be more than any memory.
    let whole = [both(0), both(good.len())].concat();
    assert_eq!(changed(&[(at[0] + 2, &whole), (at[1] + 10, &both(0))]), Ok(vec![good.len(), 0]));
    assert!(changed(&[(at[0] + 2, &whole)]).is_err());
    assert!(changed(&[(at[0] + 2, &whole), (at[1] + 2, &whole)]).is_err());
    assert!(changed(&[(at[0] + 10, &both(good.len()))]).is_err(), "it ends behind the image");
}

fn looked_at(image: &[u8]) -> Result<iso::DiscInfo, String> {
    iso::inspect(&mut std::io::Cursor::new(image))
}

/// Whether the files lie at the outer edge is told from where the first one begins: right behind the directory, however long that is, or later.
#[test]
fn inner_and_outer_discs_are_told_apart() {
    let few = vec![file("A.B", 1), file("C.D", 3000)];
    for files in [&few, &hundred()] {
        let info = looked_at(&image("TEST", files).unwrap()).unwrap();
        assert!(!info.outer && info.entries.len() == files.len() && info.root_sector as usize == ROOT);
        assert_eq!(info.entries[0].extent_sector, info.root_sector + info.root_size / S as u32);
    }
    let (plan, files) = iso::plan_image("TEST", few, Some(1 << 21), true).unwrap();
    let mut outer = vec![0; plan.total_bytes as usize];
    outer[..plan.head.len()].copy_from_slice(&plan.head);
    for (f, at) in files.iter().zip(&plan.extents) { outer[*at as usize..][..f.data.len()].copy_from_slice(&f.data) }
    let info = looked_at(&outer).unwrap();
    assert!(info.outer && info.total_sectors as usize * S == outer.len());
    assert_eq!(read(&outer).unwrap(), files);
    assert!(!looked_at(&image("TEST", &[]).unwrap()).unwrap().outer, "there is no file");
    // One sector further is already not the inner edge.
    let mut moved = image("TEST", &[file("A.B", 1)]).unwrap();
    let next = [(ROOT as u32 + 2).to_le_bytes(), (ROOT as u32 + 2).to_be_bytes()].concat();
    moved[ROOT * S + 68 + 2..][..8].copy_from_slice(&next);
    assert!(looked_at(&moved).unwrap().outer);
}

/// Looking alone, without reading a file, already says that something lies outside; an image may end with its directory.
#[test]
fn what_lies_outside_is_said_without_reading_it() {
    let empty = image("TEST", &[]).unwrap();
    assert!(looked_at(&empty[..(ROOT + 1) * S]).is_ok());
    for (length, sector) in [((ROOT + 1) * S - 1, ROOT), (17 * S - 1, 16), (0, 16)] {
        assert_eq!(looked_at(&empty[..length]).unwrap_err(), format!("sector {sector} with 2048 bytes is outside the image"));
    }
    let one = image("TEST", &[file("A.B", 5)]).unwrap();
    assert!(looked_at(&one[..(ROOT + 1) * S + 5]).is_ok());
    assert_eq!(looked_at(&one[..(ROOT + 1) * S + 4]).unwrap_err(), "sector 260 with 5 bytes is outside the image");
}

/// A file system that knows no file of 4 GiB can hold the outer disc, and the emulator takes it for a DVD.
#[test]
fn the_outer_disc_has_a_size_that_everything_takes() {
    assert_eq!(iso::OUTER_DVD_BYTES, 4_194_304_000);
}
