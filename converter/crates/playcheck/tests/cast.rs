//! Cast files: what is in them is found, and a damaged one is refused before anything reads outside of it.

use playcheck::{body_in_cast, check_cast, memory, texture, Aligned};
use room::{gsmem, Collision, Mesh, Room};
use story::cast;

/// The smallest actor there is: one triangle on one bone that stands still.
fn actor() -> Vec<u8> {
    let mut f = vec![0u8; 96];
    let mut table = |bytes: Vec<u8>| -> u32 {
        f.resize(f.len().next_multiple_of(16), 0);
        let at = f.len() as u32;
        f.extend(bytes);
        at
    };
    let words = |w: &[u32]| w.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
    let floats = |w: &[f32]| w.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>();
    let (palette, index) = (table(vec![0x80; 1024]), table(vec![0; 64]));
    let texture = table([words(&[8 | 8 << 16]), words(&[0, palette, index])].concat());
    let batch = table(words(&[0, 0, 3, 0]));
    let corner = table([floats(&[0.0, 0.0]), vec![100, 100, 100, 128]].concat().repeat(3));
    let points = table([0u16, 1, 2].iter().flat_map(|v| v.to_le_bytes()).collect());
    let weight = table(floats(&[0.0, 0.0, 0.0, 1.0, 0.0, 5.0, 0.0, 1.0, 0.0, 0.0, 9.0, 1.0]));
    let run = table(vec![0, 255, 3, 0]);
    let normal = table([127, 0, 0, 0].repeat(3));
    let bone = table([words(&[u32::MAX, 0]), vec![0; 24]].concat());
    let turn = table([0i16, 0, 0, 32767].iter().flat_map(|v| v.to_le_bytes()).collect());
    let animation = table([words(&[0, 1, 1]), floats(&[15.0, 0.0, 0.0, 1.0]), words(&[0, turn, turn, turn, 0])].concat());
    f[..4].copy_from_slice(b"ACTR");
    let head = [words(&[3, 1, 1, 3, 3, 3, 1, 1, 1, texture, batch, corner, points, weight, run, bone, animation]), floats(&[10.0, 9.0]), words(&[7, normal])].concat();
    f[4..4 + head.len()].copy_from_slice(&head);
    f
}

#[test]
fn everybody_in_it_is_found() {
    let (a, models) = (actor(), roomtool::figures::build());
    let file = cast(&[(3, &a), (900, &a)], Some(&models));
    let cast_file = Aligned::new(&file);
    check_cast(&cast_file).unwrap();
    let at = |b| body_in_cast(&cast_file, b);
    assert_eq!((at(3).map(|p| &file[p..p + 4]), at(4)), (Some(&b"ACTR"[..]), None));
    assert!(at(900).unwrap() > at(3).unwrap());
    check_cast(&Aligned::new(&cast(&[], None))).unwrap();
}

#[test]
fn a_damaged_one_is_refused() {
    let a = actor();
    let file = cast(&[(1, &a), (2, &a)], Some(&roomtool::figures::build()));
    for size in (0..file.len()).step_by(61) {
        assert!(check_cast(&Aligned::new(&file[..size])).is_err(), "cut to {size} bytes");
    }
    // Every bit of the header, the table and the first actor's header.
    let (mut refused, mut kept) = (0, 0);
    for bit in 0..8 * (64 + 96) {
        let mut f = file.clone();
        f[bit / 8] ^= 1 << (bit % 8);
        let f = Aligned::new(&f);
        match check_cast(&f) {
            Ok(()) => {
                kept += 1;
                assert!(body_in_cast(&f, 2).is_none_or(|at| at + a.len() <= file.len()));
            }
            Err(_) => refused += 1,
        }
    }
    assert!(refused > 800 && kept > 100, "{refused} refused, {kept} taken");
}

/// The renderer writes into the models, so a body that was found good must not lie in them.
#[test]
fn a_body_in_the_models_is_refused() {
    let a = actor();
    let mut models = roomtool::figures::build();
    models.resize(models.len().next_multiple_of(16), 0);
    let inside = models.len() as u32;
    models.extend(&a);
    let mut file = cast(&[(1, &a)], Some(&models));
    check_cast(&Aligned::new(&file)).unwrap();
    let u = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().unwrap());
    let (body, at) = (u(16) as usize, u(20) + inside);
    file[body + 4..body + 8].copy_from_slice(&at.to_le_bytes());
    assert_eq!(check_cast(&Aligned::new(&file)).unwrap_err().to_string(), "a cast file with bodies outside");
}

/// Law 2.4: what the engine gives a texture is what the converter counts, and no block of it lies outside.
#[test]
fn textures_do_not_reach_into_each_other() {
    // The order of the blocks in a page of 8-bit texels, 16 x 16 each, as the manual draws it.
    const PAGE: [[usize; 8]; 4] = [[0, 1, 4, 5, 16, 17, 20, 21], [2, 3, 6, 7, 18, 19, 22, 23], [8, 9, 12, 13, 24, 25, 28, 29], [10, 11, 14, 15, 26, 27, 30, 31]];
    for (w, h) in (3..9).flat_map(|w| (3..9).map(move |h| (1usize << w, 1usize << h))) {
        let given = texture(w as u32, h as u32);
        assert_eq!(given, gsmem::texture(w as u32, h as u32), "{w} x {h}");
        for (x, y) in (0..h).step_by(8).flat_map(|y| (0..w).step_by(8).map(move |x| (x, y))) {
            let block = (y / 64 * (w / 128).max(1) + x / 128) * 32 + PAGE[y % 64 / 16][x % 128 / 16];
            assert!((block + 1) * 256 <= given - 1024, "{w} x {h}: the texel {x}, {y} lies in the palette");
        }
    }
}

#[test]
fn everybody_drawn_takes_memory() {
    let (a, models) = (actor(), roomtool::figures::build());
    let own = Aligned::new(&models);
    let room = Aligned::new(&Room::build([0.0; 3], 0.0, vec![], &[] as &[Mesh], Collision::build(&[]).unwrap()).write());
    let with = |bodies: &[(u16, &[u8])], things: Option<&[u8]>, people| memory(&room, &Aligned::new(&cast(bodies, things)), &own, people, None);
    let empty = with(&[], None, 12);
    assert!(empty > 0 && with(&[], None, 0) == empty);
    assert!(with(&[], Some(&models), 12) > empty);
    let (one, two) = (with(&[(1, &a)], None, 1), with(&[(1, &a), (2, &a)], None, 2));
    assert!(empty < one && one < two && two < with(&[(1, &a), (2, &a)], None, 12));
}
