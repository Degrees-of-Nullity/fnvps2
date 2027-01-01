//! The packer by itself: what it makes, by the format's own rules, and that it goes on making the same. The engine's unpacker is asked in `corecheck`.

use pack::{pack, pack_block, pack_land, plain_land, sequences, unpack, unpack_block, whole};

struct Random(u32);
impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        ((u64::from(self.0) * n as u64) >> 32) as usize
    }
    fn letters(&mut self, n: usize, kinds: usize) -> Vec<u8> {
        (0..n).map(|_| self.below(kinds) as u8).collect()
    }
}

/// Comes back, and keeps the format's rules for the end: the last 5 bytes are letters, no copy begins in the last 12.
fn lawful(data: &[u8]) -> Vec<u8> {
    let block = pack_block(data);
    assert_eq!(unpack_block(&block, data.len()).as_deref(), Ok(data));
    let mut at = 0;
    sequences(&block, |letters, copy| {
        at += letters.len();
        if let Some((length, distance)) = copy {
            assert!(length >= 4 && (1..=65_535).contains(&distance) && at + 12 < data.len() && at + length + 5 <= data.len(), "a copy of {length} at {at} of {}", data.len());
            at += length;
        }
        Ok(())
    }).unwrap();
    block
}

/// The fewest bytes that any block for these can have: every copy at every place is tried.
fn fewest(data: &[u8]) -> usize {
    let (n, more) = (data.len(), |n: usize| if n < 15 { 0 } else { (n - 15) / 255 + 1 });
    // From here on, when a sequence begins here.
    let mut least = vec![usize::MAX; n + 1];
    for start in (0..=n).rev() {
        least[start] = 1 + more(n - start) + n - start;
        for at in start..n.saturating_sub(12) {
            let longest = (0..at).map(|from| (at..n - 5).take_while(|&i| data[from + i - at] == data[i]).count()).max().unwrap_or(0);
            for length in 4..=longest {
                let bytes = 1 + more(at - start) + at - start + 2 + more(length - 4) + least[at + length];
                least[start] = least[start].min(bytes);
            }
        }
    }
    least[0]
}

#[test]
fn no_block_could_be_smaller() {
    let mut r = Random(1);
    for i in 0..600 {
        let n = if i < 40 { i } else { r.below(90) };
        let data = r.letters(n, [1, 2, 3, 5][i % 4]);
        assert_eq!(lawful(&data).len(), fewest(&data), "{data:?}");
    }
}

/// Lengths beyond 14 letters or 18 copied bytes take bytes of their own, each up to 255.
#[test]
fn every_length_can_be_said() {
    let noise = Random(6).letters(700, 256);
    for n in (0..40).chain(265..290).chain(520..545) {
        let letters = &noise[..n];
        let block = lawful(letters);
        assert_eq!(block.len(), 1 + n + if n < 15 { 0 } else { (n - 15) / 255 + 1 }, "{n} letters");
        let copied = [&noise[..n], &noise[..n], b"the end, 12.."].concat();
        let block = lawful(&copied);
        if n >= 4 {
            assert!(block.len() < 24 + n + n / 100, "{} bytes for {n} twice", block.len());
        }
        let row = [vec![7; n], vec![1, 2, 3, 4, 5]].concat();
        assert!(n < 9 || lawful(&row).len() < 14 + n / 255, "{n} times the same");
    }
}

#[test]
fn a_copy_comes_from_as_far_as_two_bytes_can_say() {
    let mut r = Random(2);
    for (far, copied) in [(65_534, true), (65_535, true), (65_536, false)] {
        let mut data = r.letters(far, 256);
        data.extend_from_within(..200);
        data.extend([0; 5]);
        assert_eq!(lawful(&data).len() < far + far / 255 + 100, copied, "{far}");
    }
}

/// Whatever is changed in the search, the disc becomes another. If that is wanted, these numbers are written anew; see that the bytes do not become more.
#[test]
fn it_makes_what_it_always_made() {
    let mut r = Random(3);
    let mut data = vec![];
    while data.len() < 150_000 {
        let n = 1 + [r.below(6), r.below(40), r.below(900)][r.below(3)];
        if data.is_empty() || r.below(3) == 0 {
            let kinds = [2, 20, 256][r.below(3)];
            data.extend(r.letters(n, kinds));
        } else {
            let far = [12, 3000, 65_535][r.below(3)];
            let distance = 1 + r.below(data.len().min(far));
            (0..n).for_each(|_| data.push(data[data.len() - distance]));
        }
    }
    let block = lawful(&data);
    let sum = block.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, &b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3));
    assert_eq!((data.len(), block.len(), sum), (150_070, 43_832, 15_643_398_495_714_928_798));
}

#[test]
fn a_block_by_hand() {
    // Two letters and a copy of 4 + 1 from 2 before; then 15 + 0 letters.
    let block = [&[0x21, 7, 8, 2, 0, 0xf0, 0][..], &[9; 15]].concat();
    let all = [&[7, 8, 7, 8, 7, 8, 7][..], &[9; 15]].concat();
    assert_eq!(unpack_block(&block, 22), Ok(all));
    assert_eq!(unpack_block(&block, 21), Err("more than was said"));
    assert_eq!(unpack_block(&block, 23), Err("less than was said"));
    // A copy that is said to take 15 + 255 + 1 + 4.
    let long = [&[0x1f, 5, 1, 0, 255, 1, 0x50][..], &[1, 2, 3, 4, 5]].concat();
    assert_eq!(unpack_block(&long, 281), Ok([vec![5; 276], vec![1, 2, 3, 4, 5]].concat()));
    assert_eq!(unpack_block(&[0], 0), Ok(vec![]));
    for (bad, why) in [
        (&[][..], "the block ends too early"),
        (&[0x20, 7], "the block ends too early"),
        (&[0xf0], "the block ends too early"),
        (&[0x10, 7, 1], "the block ends too early"),
        (&[0x1f, 7, 1, 0], "the block ends too early"),
        (&[0x10, 7, 1, 0], "the block ends too early"),
        (&[0x10, 7, 0, 0, 0], "a copy from before the start"),
        (&[0x10, 7, 2, 0, 0], "a copy from before the start"),
        (&[0x1f, 7, 1, 0, 200, 0], "more than was said"),
        (&[0x60, 1, 2, 3, 4, 5, 6], "more than was said"),
    ] {
        assert_eq!(unpack_block(bad, 5), Err(why), "{bad:?}");
    }
}

fn word(d: &[u8], at: usize) -> usize {
    u32::from_le_bytes(d[at..at + 4].try_into().unwrap()) as usize
}

/// format/packed.md: the head, and that a file is only packed if that saves a twentieth.
#[test]
fn a_whole_file() {
    let mut r = Random(4);
    let (mut yes, mut no, mut exact) = (0, 0, 0);
    for i in 0..500 {
        // The last hundred shrink by a byte each time, and one of them saves exactly a twentieth.
        let n = [i, 300 + r.below(200), 40_000, 400][(i > 200) as usize + (i > 390) as usize + (i >= 400) as usize];
        let mut data = r.letters(n, 256);
        let same = if i < 400 { r.below(n / 8 + 1) } else { i - 400 };
        data[..same].fill(0);
        let file = whole(&data);
        let block = pack_block(&data);
        assert_eq!((&file[..4], word(&file, 4), word(&file, 12), &file[16..]), (&b"PACK"[..], n, file.len(), &block[..]));
        let room = word(&file, 8);
        let least = (n + block.len() / 256 + 32).max(file.len());
        assert!(room % 64 == 0 && (least..least + 64).contains(&room), "{room} for {n}");
        assert_eq!(unpack(&file).as_ref(), Ok(&data));
        let worth = n > 0 && file.len() as f64 <= n as f64 * 0.95;
        assert_eq!(pack(&data).is_some(), worth, "{} of {n}", file.len());
        if worth { yes += 1 } else { no += 1 }
        exact += u32::from(n > 0 && file.len() * 20 == n * 19);
    }
    assert!(yes > 50 && no > 50 && exact > 0, "{yes} {no} {exact}");
    assert!(pack(&[]).is_none());
    assert!(unpack(&whole(b"x")[..15]).is_err() && unpack(b"PACK").is_err() && unpack(&[b"KCAP", &whole(b"x")[4..]].concat()).is_err());
    assert_eq!(unpack(&whole(b"")), Ok(vec![]));
    assert_eq!(unpack(&whole(b"x")[..16]), Err("the block ends too early"), "a head is all of it");
}

const SECTOR: usize = 2048;

/// A file of land of 3 x 2 squares, of which these have a piece. Its index begins at 96 with 32 bytes for each; what follows it, up to `index`, belongs to others.
fn land(pieces: &[(usize, Vec<u8>)], memory: usize) -> Vec<u8> {
    let index = 96 + 6 * 32;
    let mut out = vec![0; index];
    out[..4].copy_from_slice(b"LAND");
    let put = |out: &mut Vec<u8>, at: usize, v: usize| out[at..at + 4].copy_from_slice(&(v as u32).to_le_bytes());
    [(8, SECTOR), (12, 3), (16, 2), (72, memory)].iter().for_each(|&(at, v)| put(&mut out, at, v));
    out.resize(SECTOR, 0xee);
    for (square, piece) in pieces {
        let (e, at) = (96 + 32 * square, out.len());
        put(&mut out, e, at / SECTOR);
        put(&mut out, e + 4, piece.len());
        out.extend(piece);
        out.resize(out.len().next_multiple_of(SECTOR), 0);
    }
    out
}

/// format/land.md: each piece packed by itself, and the index told where it lies, how long it is, and the memory that any of them needs.
#[test]
fn a_land_is_packed_piece_by_piece_and_comes_back() {
    let mut r = Random(5);
    let pieces = vec![(0, vec![3; 9000]), (2, r.letters(6100, 256)), (5, r.letters(5000, 3))];
    let plain = land(&pieces, 8192);
    let packed = pack_land(&plain, whole).unwrap();
    assert!(packed.len() < plain.len() && packed.len() % SECTOR == 0);
    let mut memory = 8192;
    let mut next = SECTOR;
    for (square, piece) in &pieces {
        let e = 96 + 32 * square;
        let (at, size, bytes, room) = (word(&packed, e) * SECTOR, word(&packed, e + 4), word(&packed, e + 20), word(&packed, e + 24));
        assert_eq!((at, size), (next, piece.len()));
        let file = &packed[at..at + bytes];
        assert_eq!((unpack(file).as_ref(), room), (Ok(piece), word(file, 8)));
        // It is read in whole sectors, so far behind the beginning that it ends no earlier than its room.
        memory = memory.max((room - bytes).next_multiple_of(64) + bytes).next_multiple_of(SECTOR);
        next = (at + bytes).next_multiple_of(SECTOR);
    }
    assert_eq!((next, word(&packed, 72)), (packed.len(), memory));
    assert_eq!(memory, 5 * SECTOR, "the first piece needs more than was said");
    // What the index says of the squares without a piece, and what lies behind it, is as it was.
    assert_eq!((&packed[..72], &packed[128..160], &packed[288..SECTOR]), (&plain[..72], &plain[128..160], &plain[288..SECTOR]));
    // Packed again it stays; plain again it is what it was, but for the memory.
    assert!(pack_land(&packed, |_| panic!("it is packed already")).unwrap() == packed);
    let back = plain_land(&packed).unwrap();
    assert_eq!(word(&back, 72), memory);
    assert!([&back[..72], &back[76..]] == [&plain[..72], &plain[76..]]);
    assert!(plain_land(&plain).unwrap().len() == plain.len());
}

#[test]
fn a_damaged_land_is_refused() {
    let good = land(&[(5, vec![1; 3000])], 4096);
    assert!(pack_land(&good, whole).is_ok());
    // Exactly as many squares as fit before the index ends.
    let changed = |at: usize, v: u32| {
        let mut l = good.clone();
        l[at..at + 4].copy_from_slice(&v.to_le_bytes());
        pack_land(&l, whole).is_ok()
    };
    assert!(changed(8, 288) && !changed(8, 287), "the index ends within its squares");
    assert!(!changed(0, 0) && !changed(8, good.len() as u32 + 1) && !changed(12, 1000));
    assert!(!changed(96 + 5 * 32, 3) && !changed(96 + 5 * 32 + 4, 4097), "a piece outside of the file");
    assert!(changed(96 + 5 * 32 + 4, 4096));
    assert!((0..96).all(|n| pack_land(&good[..n], whole).is_err()));
    let empty = [&good[..12], &[0; 84]].concat();
    let mut small = empty.clone();
    small[8..12].copy_from_slice(&96u32.to_le_bytes());
    assert_eq!(pack_land(&small, whole).unwrap().len(), 96, "a land without squares");
}
