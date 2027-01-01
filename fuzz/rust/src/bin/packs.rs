#![no_main]
//! Packed files and disc images: any bytes may be refused, never a crash; what was packed comes back as it was. The first byte says which.

libfuzzer_sys::fuzz_target!(init: fuzzed::start(), |data: &[u8]| {
    let Some((kind, rest)) = data.split_first() else { return };
    match kind % 4 {
        0 if rest.len() >= 2 => {
            let size = usize::from(u16::from_le_bytes([rest[0], rest[1]]));
            if let Ok(out) = pack::unpack_block(&rest[2..], size) {
                assert_eq!(out.len(), size, "BROKEN LAW: another size than asked for");
            }
        }
        1 => _ = pack::unpack(&[b"PACK", rest].concat()),
        2 => _ = disc(rest),
        _ => assert!(pack::unpack(&pack::whole(rest)).as_deref() == Ok(rest), "BROKEN LAW: not what was packed"),
    }
});

/// The directory of a disc image, and what lies behind it, are these bytes. What comes before them is right: tests damage that byte by byte.
fn disc(rest: &[u8]) -> bool {
    let mut image = vec![0; 17 * 2048];
    let size = rest.len().min(2 * 2048) as u32;
    image[16 * 2048..16 * 2048 + 7].copy_from_slice(b"\x01CD001\x01");
    image[16 * 2048 + 128..16 * 2048 + 132].copy_from_slice(&[0, 8, 8, 0]);
    for (at, n) in [(158, 17u32), (166, size)] {
        image[16 * 2048 + at..16 * 2048 + at + 8].copy_from_slice(&[n.to_le_bytes(), n.to_be_bytes()].concat());
    }
    image.extend(rest);
    let read = iso::read(&image);
    assert!(read.iter().flatten().map(|f| f.data.len()).sum::<usize>() <= image.len(), "BROKEN LAW: files larger than the disc");
    read.is_ok()
}
