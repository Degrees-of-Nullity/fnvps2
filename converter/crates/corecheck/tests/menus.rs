//! The laws of docs/invariants.md about menus: 1.8 (what is drawn) and 2.3 (how much). `PICTURE=out.png` keeps what
//! `a_page_of_text` draws.

mod scene;
use scene::*;
use std::ffi::c_char;

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Line {
    start: u32,
    length: u32,
}
extern "C" {
    fn law_style_check(s: *const Block, size: u32) -> *const c_char;
    fn law_style_picture(s: *const Block, of: u32) -> i32;
    fn law_font_check(f: *const Block, size: u32) -> *const c_char;
    fn law_text_width(f: *const Block, size: u32, text: *const u8, length: u32) -> i32;
    fn law_text_break(f: *const Block, size: u32, text: *const u8, width: i32, out: *mut Line, most: u32) -> u32;
    fn law_text_write(q: *mut Quads, f: *const Block, size: u32, texture: u16, x: i32, y: i32, text: *const u8, length: u32, color: u32) -> i32;
    fn law_quad_add(q: *mut Quads, quad: *const Quad) -> bool;
    fn law_dots(pixels: i32) -> i32;
    fn law_pixels(dots: i32) -> i32;
    fn law_quad_span(a: *const Quad, full_width: bool, left: *mut i32, right: *mut i32);
}

fn show(scene: &Scene) -> Picture {
    paint(&Files { room: &room_of(&[], 1), models: &empty_models(), things: None, cast: vec![] }, scene, false)
}
fn font() -> (File, Vec<u8>) {
    // The letters lie at the end of the style.
    let d = roomtool::style::ours().write().unwrap();
    let d = d[u32::from_le_bytes(d[8..12].try_into().unwrap()) as usize..].to_vec();
    let f = File::new(&d);
    message(unsafe { law_font_check(f.at(), f.1) }).unwrap();
    (f, d)
}

/// What should be drawn, from the description of Quad.
fn wanted(q: &Quad) -> Option<Flat> {
    let dot = |pixels: i32| (f64::from(pixels) * 0.8).round() as i32;
    let (x, y) = (i32::from(q.at[0]), i32::from(q.at[1]));
    let (across, down) = (i32::from(q.piece[0]), i32::from(q.piece[1]));
    let mut at = [dot(x), y, dot(x + i32::from(q.size[0])), y + i32::from(q.size[1])];
    if q.size == [0, 0] {
        at = [at[0], y, at[0] + across, y + down];
    } else if q.size[0] > 0 {
        at[2] = at[2].max(at[0] + 1);
    }
    if at[2] <= at[0] || at[3] <= at[1] || at[2] <= 0 || at[3] <= 0 || at[0] >= 512 || at[1] >= 448 {
        return None;
    }
    // The middle of the first dot shows the texel at half a dot from the piece's edge.
    let (du, dv) = (across * 8 / (at[2] - at[0]), down * 8 / (at[3] - at[1]));
    let (u, v) = (i32::from(q.texel[0]) * 16, i32::from(q.texel[1]) * 16);
    Some(Flat { at, texels: [u + du, v + dv, u + across * 16 + du, v + down * 16 + dv], color: q.color, texture: if q.texture == PLAIN { 0 } else { 1001 + u32::from(q.texture) } })
}

/// Every quad that is on the screen is drawn at its place, in the order of the list, with its own texture, and the texture
/// changes only between textured quads that differ.
#[test]
fn quads_are_drawn_in_order() {
    let mut r = Random(21);
    let (mut drawn, mut changes) = (0, 0);
    for round in 0..300 {
        let mut scene = Scene::new(Camera::default());
        let mut texture = 0;
        for _ in 0..r.below(400) {
            if r.below(8) == 0 {
                texture = r.below(3) as u16;
            }
            let i = |r: &mut Random, low: i32, high: i32| (low + r.below((high - low) as u32) as i32) as i16;
            let size = match r.below(3) {
                0 => [0, 0],
                1 => [i(&mut r, 0, 4), i(&mut r, 0, 4)],
                _ => [i(&mut r, 0, 700), i(&mut r, 0, 500)],
            };
            scene.quad(Quad {
                at: [i(&mut r, -60, 700), i(&mut r, -60, 500)],
                size,
                texel: [r.below(400) as u16, r.below(200) as u16],
                piece: [1 + r.below(100) as u16, 1 + r.below(50) as u16],
                color: r.next(),
                texture: if r.below(3) == 0 { PLAIN } else { texture },
            });
        }
        let p = show(&scene);
        let list = &scene.quads.list[..scene.quads.count as usize];
        let mut want: Vec<Flat> = list.iter().filter_map(wanted).collect();
        let mut got = p.flats.clone();
        // The texels of a plain one say nothing.
        for f in want.iter_mut().chain(&mut got) {
            if f.texture == 0 {
                f.texels = [0; 4];
            }
        }
        assert!(want == got, "round {round}: {:?}", want.iter().zip(&got).find(|(a, b)| a != b));
        assert_eq!((p.used.quads as usize, p.used.quads_lost), (want.len(), 0));
        let mut runs = want.iter().map(|f| f.texture).filter(|t| *t != 0).collect::<Vec<_>>();
        runs.dedup();
        let some = u32::from(!want.is_empty());
        assert_eq!(p.changes, (runs.len() as u32).max(some), "round {round}");
        drawn += want.len();
        changes += runs.len();
    }
    println!("{drawn} quads, {changes} changes of texture");
}

/// A list that asks for too much is cut short and counted, and nothing wild reaches the GS.
#[test]
fn too_many_quads_are_left_out() {
    let q = |texture| Quad { at: [10, 10], size: [5, 5], texel: [0; 2], piece: [8; 2], color: 0, texture };
    let mut scene = Scene::new(Camera::default());
    for i in 0..QUADS {
        scene.quad(q(i as u16 % 2));
    }
    assert!(!unsafe { law_quad_add(&mut scene.quads, &q(0)) } && scene.quads.count as usize == QUADS);
    let p = show(&scene).used;
    assert_eq!((p.quads as usize, p.quads_lost as usize), (QUAD_RUNS, QUADS - QUAD_RUNS));
    let mut r = Random(4);
    let mut lost = 0;
    for _ in 0..400 {
        let mut scene = Scene::new(Camera::default());
        for _ in 0..200 {
            let i = |r: &mut Random| (r.next() as i16) >> [0, 3, 6][r.below(3) as usize];
            scene.quad(Quad { at: [i(&mut r), i(&mut r)], size: [i(&mut r), i(&mut r)], texel: [i(&mut r) as u16 >> 7, i(&mut r) as u16 >> 5], piece: [i(&mut r) as u16 >> 7, i(&mut r) as u16], color: r.next(), texture: r.below(40) as u16 });
        }
        let p = show(&scene);
        lost += p.used.quads_lost;
        let known = |q: &&Quad| q.texture < 32 && q.texel[0] + q.piece[0] <= 512 && u32::from(q.texel[1]) + u32::from(q.piece[1]) <= 512;
        let near = |f: &Flat| f.at.iter().all(|v| v.abs() <= 1700);
        let want: Vec<Flat> = scene.quads.list[..200].iter().filter(known).filter_map(wanted).filter(near).collect();
        assert_eq!(p.flats, want);
    }
    println!("{lost} of 80000 wild ones on the screen were left out");
}

#[test]
fn dots_and_pixels() {
    for d in -40_000..40_000 {
        let p = unsafe { law_pixels(d) };
        assert!(unsafe { law_dots(p) } == d && (f64::from(p) - f64::from(d) * 1.25).abs() <= 0.5, "{d}");
    }
}

fn words(r: &mut Random) -> Vec<u8> {
    let mut t = vec![];
    for _ in 0..r.below(60) {
        match r.below(12) {
            0 => t.push(b'\n'),
            1 => t.extend(b"   "),
            2 => t.push(b'-'),
            3 => t.extend((0..20 + r.below(40)).map(|_| b'a' + r.below(26) as u8)),
            _ => {
                t.extend((0..1 + r.below(9)).map(|_| 33 + r.below(222) as u8));
                t.push(b' ');
            }
        }
    }
    t.push(0);
    t
}

/// Breaking a text loses nothing but spaces and line ends at the breaks, keeps to the width, and fills each line.
#[test]
fn lines_hold_the_text_and_keep_to_the_width() {
    let (f, _) = font();
    let mut r = Random(31);
    let (mut lines_seen, mut full) = (0, 0);
    for _ in 0..4000 {
        let t = words(&mut r);
        let (size, width) = (r.below(2), 1 + r.below(500) as i32);
        let mut lines = vec![Line::default(); 3000];
        let n = unsafe { law_text_break(f.at(), size, t.as_ptr(), width, lines.as_mut_ptr(), 3000) } as usize;
        lines.truncate(n);
        let mut few = [Line { start: 7, length: 7 }; 3];
        assert_eq!(unsafe { law_text_break(f.at(), size, t.as_ptr(), width, few.as_mut_ptr(), 2) } as usize, n);
        assert!(few[2] == Line { start: 7, length: 7 } && few[..n.min(2)] == lines[..n.min(2)], "writes only what there is room for");
        let wide = |a: usize, b: usize| unsafe { law_text_width(f.at(), size, t.as_ptr().add(a), (b - a) as u32) };
        let mut at = 0;
        for (i, l) in lines.iter().enumerate() {
            let (start, end) = (l.start as usize, (l.start + l.length) as usize);
            let between = &t[at..start];
            assert!(between.iter().all(|c| matches!(c, b' ' | b'\n')) && between.iter().filter(|c| **c == b'\n').count() <= 1, "lost {between:?}");
            assert!(wide(start, end) <= width || l.length == 1, "{l:?} is {} wide, not {width}", wide(start, end));
            assert!(!t[start..end].contains(&b'\n') && t[start..end].last() != Some(&b' '));
            // The next line begins with something that had no room here, unless this one was ended.
            if let Some(m) = lines.get(i + 1) {
                let next = m.start as usize;
                if !t[end..next].contains(&b'\n') {
                    let word = next + 1 + t[next + 1..].iter().position(|c| matches!(c, b' ' | b'\n' | b'-' | 0)).unwrap();
                    let word = if t[word] == b'-' { word + 1 } else { word };
                    assert!(wide(start, word) > width - 2, "{:?} would have fitted", &t[next..word]);
                    full += 1;
                }
            }
            at = end;
        }
        assert!(t[at..t.len() - 1].iter().all(|c| matches!(c, b' ' | b'\n')));
        lines_seen += n;
    }
    println!("{lines_seen} lines, {full} of them full");
    assert!(full > 10_000);
}

/// Letters stand where their glyphs say, dot for dot, and the pen ends where the width says.
#[test]
fn letters_are_sharp_and_in_their_places() {
    let (f, d) = font();
    let u = |at: usize| u32::from_le_bytes(d[at..at + 4].try_into().unwrap()) as usize;
    for size in 0..2 {
        let glyphs = u(u(12) + size * 16 + 8);
        let text: Vec<u8> = (32..=255).collect();
        for (n, text) in text.chunks(40).enumerate() {
            let mut scene = Scene::new(Camera::default());
            let end = unsafe { law_text_write(&mut scene.quads, f.at(), size as u32, 5, 20, 100, text.as_ptr(), text.len() as u32, 0x8010_2030) };
            let wide = unsafe { law_text_width(f.at(), size as u32, text.as_ptr(), text.len() as u32) };
            assert!((end - 20 - wide).abs() <= 1, "{end} {wide}");
            let mut pen = 16;
            let mut want = vec![];
            for c in text {
                let g = &d[glyphs + usize::from(c - 32) * 8..][..8];
                let (x, y, w, h) = (i32::from(g[0]) | i32::from(g[1]) << 8, i32::from(g[2]), i32::from(g[3]), i32::from(g[4]));
                let (left, top) = (pen + i32::from(g[5] as i8), 100 + i32::from(g[6] as i8));
                if w > 0 && left < 512 {
                    want.push(Flat { at: [left, top, left + w, top + h], texels: [x * 16 + 8, y * 16 + 8, (x + w) * 16 + 8, (y + h) * 16 + 8], color: 0x8010_2030, texture: 1006 });
                }
                pen += i32::from(g[7]);
            }
            assert_eq!(show(&scene).flats, want, "size {size}, part {n}");
        }
    }
}

/// Over the film the picture is 640 dots across: each letter is as much wider as its place is farther (5/4), so the
/// right edge of one and the left edge of the next keep the gap that they have 512 across (#163 a).
#[test]
fn letters_640_across_keep_their_gaps() {
    let (f, _) = font();
    for size in 0..2 {
        let text = b"atomic fire, and the words of the film";
        let mut scene = Scene::new(Camera::default());
        unsafe { law_text_write(&mut scene.quads, f.at(), size, 5, 60, 400, text.as_ptr(), text.len() as u32, 0x8080_8080) };
        let n = scene.quads.count as usize;
        assert!(n > 20);
        let span = |q: &Quad, full: bool| {
            let (mut l, mut r) = (0, 0);
            unsafe { law_quad_span(q, full, &mut l, &mut r) };
            (l, r)
        };
        for i in 0..n {
            let q = &scene.quads.list[i];
            let (nl, nr) = span(q, false);
            let (fl, fr) = span(q, true);
            let (wl, wr) = unsafe { (law_pixels(nl), law_pixels(nr)) };
            assert!((fl - wl).abs() <= 1 && (fr - wr).abs() <= 1, "size {size}, letter {i}: 640 across {fl}..{fr}, wanted {wl}..{wr}");
            if i + 1 < n {
                let next = &scene.quads.list[i + 1];
                let gap_narrow = span(next, false).0 - nr;
                let gap_full = span(next, true).0 - fr;
                assert!((gap_full - unsafe { law_pixels(gap_narrow) }).abs() <= 1, "size {size}, after letter {i}: gap {gap_full}, wanted {}", unsafe { law_pixels(gap_narrow) });
            }
        }
    }
}

#[test]
fn damaged_fonts_are_refused_or_harmless() {
    let (_, good) = font();
    let mut r = Random(13);
    let mut accepted = 0;
    for n in (0..good.len()).step_by(997) {
        assert!(message(unsafe { law_font_check(File::new(&good[..n]).at(), n as u32) }).is_err());
    }
    // A letter past the right and past the lower edge of the texture.
    let glyph = 32 + 2 * 16 + 65 * 8;
    for edge in [[510u16.to_le_bytes()[0], 510u16.to_le_bytes()[1], good[glyph + 2]], [good[glyph], good[glyph + 1], 250]] {
        let mut d = good.clone();
        d[glyph..glyph + 3].copy_from_slice(&edge);
        assert!(message(unsafe { law_font_check(File::new(&d).at(), d.len() as u32) }).is_err());
    }
    for _ in 0..3000 {
        let mut d = good.clone();
        for _ in 0..1 + r.below(3) {
            let tables = if r.below(2) == 0 { 64 } else { 3700 };
            let at = r.below(tables) as usize;
            d[at] = r.next() as u8;
        }
        let f = File::new(&d);
        if message(unsafe { law_font_check(f.at(), f.1) }).is_err() {
            continue;
        }
        accepted += 1;
        let mut scene = Scene::new(Camera::default());
        let t = words(&mut r);
        let mut lines = [Line::default(); 40];
        let n = unsafe { law_text_break(f.at(), 1, t.as_ptr(), 300, lines.as_mut_ptr(), 40) };
        for (i, l) in lines[..n.min(40) as usize].iter().enumerate() {
            unsafe { law_text_write(&mut scene.quads, f.at(), 1, 0, 10, i as i32 * 20, t.as_ptr().add(l.start as usize), l.length, 0) };
        }
        let p = show(&scene);
        assert!(p.flats.iter().all(|f| f.texels[2] <= 512 * 16 + 8 && f.texels[3] <= 256 * 16 + 8), "a letter outside the texture");
    }
    println!("{accepted} of 3000 accepted");
    assert!(accepted > 500);
}

/// Draws a panel with text as the GS would, and looks whether a later panel hides what is below it.
#[test]
fn a_page_of_text() {
    let (f, d) = font();
    let u = |at: usize| u32::from_le_bytes(d[at..at + 4].try_into().unwrap()) as usize;
    let texels = &d[u(28)..];
    let mut scene = Scene::new(Camera::default());
    let plain = |x: i16, y: i16, w: i16, h: i16, color: u32| Quad { at: [x, y], size: [w, h], color, texture: PLAIN, ..Default::default() };
    scene.quad(plain(0, 0, 640, 448, 0x8060_7080));
    scene.quad(plain(40, 24, 560, 412, 0x7014_1c20));
    let text = b"The third shelf is for bowls that have been fired once. Glaze them on the inside first, let them dry, and only then turn them over: a wet rim sticks to the board. \xabNot a word\xbb, said the potter; \x93clay remembers\x94 \x97 na\xefve, fa\xe7ade, 1234567890.\nIl1 O0 rn m vv w (a-b) [c] {d} 50% & 3/4 @ #9 \x80 5.00\0";
    let mut y = 30;
    for size in [1, 0] {
        let mut lines = [Line::default(); 40];
        let n = unsafe { law_text_break(f.at(), size, text.as_ptr(), 520, lines.as_mut_ptr(), 40) };
        for l in &lines[..n as usize] {
            unsafe { law_text_write(&mut scene.quads, f.at(), size, 0, 60, y, text.as_ptr().add(l.start as usize), l.length, 0x80be_dcec) };
            y += if size == 1 { 33 } else { 23 };
        }
        y += 12;
    }
    let draw = |scene: &Scene| {
        let mut picture = vec![[0.0f32; 3]; 512 * 448];
        for q in show(scene).flats {
            let [left, top, right, bottom] = q.at;
            let flat = q.color.to_le_bytes().map(f32::from);
            for (y, x) in (top.max(0)..bottom.min(448)).flat_map(|y| (left.max(0)..right.min(512)).map(move |x| (y, x))) {
                let (mut c, mut alpha) = (flat, flat[3] / 128.0);
                if q.texture != 0 {
                    let along = |a: i32, i: usize, low: i32, high: i32| (q.texels[i] + (q.texels[i + 2] - q.texels[i]) * (a - low) / (high - low)) / 16;
                    let index = usize::from(texels[(along(y, 1, top, bottom) * 512 + along(x, 0, left, right)) as usize]);
                    let index = index & !0x18 | (index & 8) << 1 | (index & 16) >> 1; // as the GS keeps them
                    let k = &d[u(24) + index * 4..][..4];
                    alpha *= f32::from(k[3]) / 128.0;
                    c = c.map(|v| v * f32::from(k[0]) / 128.0);
                }
                let p = &mut picture[(y * 512 + x) as usize];
                (0..3).for_each(|k| p[k] += (c[k] - p[k]) * alpha);
            }
        }
        picture
    };
    let page = draw(&scene);
    if let Ok(path) = std::env::var("PICTURE") {
        let bytes: Vec<u8> = page.iter().flatten().map(|v| *v as u8).collect();
        let name = std::path::Path::new(&path);
        std::fs::write(name, [b"P6 512 448 255\n".as_slice(), &bytes].concat()).unwrap();
    }
    scene.quad(plain(30, 20, 580, 420, 0x8001_0203));
    let hidden = draw(&scene);
    assert!((30..420).all(|y| (32..470).all(|x| hidden[y * 512 + x] == [3.0, 2.0, 1.0])));
    assert!(page.iter().filter(|p| p[0] > 200.0).count() > 3000, "there is text");
}

/// A style with some pictures: refused when it is damaged, or harmless.
#[test]
fn damaged_styles_are_refused() {
    use roomtool::style::{ours, Cover, Picture};
    let mut style = ours();
    let numbers = [7u32, 0x0010_0000, 0xfffe_0005, 0xff00_0001];
    style.pictures = numbers.iter().zip([9.0, 20.0, 9.0, 12.0]).map(|(&of, high)| Picture::of(of, &Cover::drawn(40, 30, |x, y| x > 10.0 && (y < 12.0 || x < 2.0 * high))).unwrap()).collect();
    let plain = |w, h| room::Image::from_fn(w, h, |x, y| [x as u8, y as u8, 9, 255]);
    style.title = Some([plain(256, 64), plain(256, 64)]);
    assert!(style.write().is_err(), "a picture of another size");
    style.title = Some([plain(512, 256), plain(256, 64)]);
    let good = style.write().unwrap();
    let u = |d: &[u8], at: usize| u32::from_le_bytes(d[at..at + 4].try_into().unwrap()) as usize;
    let check = |d: &[u8]| message(unsafe { law_style_check(File::new(d).at(), d.len() as u32) });
    check(&good).unwrap();
    let says = |at: usize, v: u32| {
        let mut d = good.clone();
        d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        check(&d).unwrap_err()
    };
    assert_eq!((says(0, 0), says(4, 2)), ("style: not a version 1 file".into(), "style: not a version 1 file".into()));
    // A smaller sheet, 16 into the letters, that all letters fit into: they are nothing.
    let letters = u(&good, 8);
    for size in [256 << 16 | 256u32, 128 << 16 | 512] {
        let mut d = good.clone();
        d[letters + 32 + 2 * 16..][..2 * 1792].fill(0);
        check(&d).unwrap();
        d[letters + 16..][..4].copy_from_slice(&size.to_le_bytes());
        assert_eq!(check(&d).unwrap_err(), "style: a sheet of another size");
    }
    let f = File::new(&good);
    let mut sorted = numbers;
    sorted.sort_unstable();
    for (i, of) in sorted.into_iter().enumerate() {
        assert_eq!(unsafe { law_style_picture(f.at(), of) }, [0, 1, 2, 0][i]);
        assert_eq!(unsafe { law_style_picture(f.at(), of + 1) }, -1);
    }
    for n in (0..good.len()).step_by(499) {
        assert!(check(&good[..n]).is_err(), "cut at {n}");
    }
    // Every table once past the end, one place off, and behind the sheet; a colour, a piece and a picture that cannot be.
    let wrong = |at: usize, v: u32| {
        let mut d = good.clone();
        d[at..at + 4].copy_from_slice(&v.to_le_bytes());
        assert!(check(&d).is_err(), "{at}: {v}");
    };
    for at in [8, 16, 20, 24, 28, 36] {
        let sheet = u(&good, 8) + 32 + 2 * 16 + 2 * 1792;
        [good.len() as u32 & !15, u32::MAX & !15, u(&good, at) as u32 + 1, (sheet + 8192).next_multiple_of(16) as u32].iter().for_each(|&v| wrong(at, v));
    }
    // The title: 48 in the header; there two of width, height, kind, palette, texels.
    let title = u(&good, 48);
    [(0, 0x0100_0100), (0, 0x0200_0200), (8, 8), (12, u32::MAX & !15), (12, u(&good, title + 12) as u32 + 1), (12, u(&good, 8) as u32), (16, 0x0100_0200), (24, 8), (28, u(&good, 8) as u32)].iter().for_each(|&(k, v)| wrong(title + k, v));
    [title as u32 + 1, good.len() as u32 & !3, u32::MAX & !3].iter().for_each(|&v| wrong(48, v));
    // The names, and one of them without an end.
    [good.len() as u32, u32::MAX, u(&good, 8) as u32 + 9000].iter().for_each(|&v| wrong(44, v));
    wrong(u(&good, 44) + 60, 0x6161_6161);
    [12, 32, 40].iter().for_each(|&at| wrong(at, 0x7fff_ffff));
    wrong(u(&good, 20), 0x8100_0000);
    [(0, 0x0000_0200), (0, 0x0100_0000), (4, 0), (4, 8 << 16), (4, 8)].iter().for_each(|&(k, v)| wrong(u(&good, 24) + k, v));
    [(0, 0xffff_ffff), (4, 0), (4, 9), (4, 9 << 16), (8, 0xffff), (12, 7)].iter().for_each(|&(k, v)| wrong(u(&good, 28) + k, v));
    // Whatever lies in the sheet is gone once the sheet is in the graphics memory: every table once there, whole and in its place.
    let sheet = letters + u(&good, letters + 24);
    let behind = |at: usize, from: usize, bytes: usize| {
        let mut d = good.clone();
        d.copy_within(u(&good, at) + from..u(&good, at) + from + bytes, sheet);
        d[at..at + 4].copy_from_slice(&((sheet - from) as u32).to_le_bytes());
        check(&d).unwrap_err()
    };
    for (at, bytes) in [(16, 1088), (20, 64), (24, 64), (28, 48), (36, 7680), (44, 128)] {
        assert_eq!(behind(at, 0, bytes), "style: the sheet is not last", "table {at}");
    }
    assert_eq!(behind(48, 0, 32), "style: the title is missing");
    for k in [8, 12, 24, 28] {
        assert_eq!(behind(title + k, 0, 1024), "style: the sheet is not last", "title {k}");
    }
    // The sizes and their letters count from the letters.
    assert_eq!(behind(letters + 12, letters, 32), "style: the sheet is not last");
    assert_eq!(behind(u(&good, letters + 12) + letters + 8, letters, 1792), "style: the sheet is not last");
    wrong(letters, 0);
    style.title = None;
    check(&style.write().unwrap()).unwrap();
}

/// The picture of a thing goes to its page before anything is drawn, and nothing goes when there is none. `show` fails if not.
#[test]
fn the_picture_of_a_thing_is_sent_first() {
    let texels = vec![Block([0x5a; 16]); 80 * 96 / 32];
    let mut scene = Scene::new(Camera::default());
    let whole = Quad { at: [100, 50], size: [160, 120], texel: [0, 0], piece: [80, 96], color: 0x8020_3040, texture: 2 };
    for quads in 0..3 {
        scene.quads.picture = texels.as_ptr().cast();
        assert_eq!(show(&scene).flats.len(), quads);
        scene.quads.picture = std::ptr::null();
        assert_eq!(show(&scene).flats.len(), quads);
        scene.quad(whole);
    }
}
