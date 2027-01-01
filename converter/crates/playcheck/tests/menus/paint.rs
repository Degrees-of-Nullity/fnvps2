//! The quads as a television would show them, for looking at.

use playcheck::menus::{Quads, PLAIN};

pub const WIDTH: usize = 512;
pub const HEIGHT: usize = 448;

fn dots(pixels: i32) -> i32 {
    (pixels * 4 + 2 + 5 * 65536) / 5 - 65536
}

/// 512 x 448 in RGB. `style` is the style file.
pub fn paint(q: &Quads, style: &[u8], behind: impl Fn(usize, usize) -> [f32; 3]) -> Vec<u8> {
    let u = |at: usize| u32::from_le_bytes(style[at..at + 4].try_into().unwrap()) as usize;
    let font = u(8);
    let (first, small) = (font + u(font + 24), u(16));
    let sheet = &style[font + u(font + 28)..][..512 * 256];
    // SAFETY: the engine points into the style, or at nothing.
    let picture = if q.picture.is_null() { &[][..] } else { unsafe { std::slice::from_raw_parts(q.picture, 3840) } };
    // The title's own pictures, if there are any.
    let title = u(48);
    // The GS keeps the colours 8 to 15 and 16 to 23 of every 32 the other way round.
    let gs = |i: usize| i & !0x18 | (i & 8) << 1 | (i & 16) >> 1;
    let mut out: Vec<[f32; 3]> = (0..WIDTH * HEIGHT).map(|i| behind(i % WIDTH, i / WIDTH)).collect();
    for q in &q.list[..q.count as usize] {
        let left = dots(q.x.into());
        let letter = q.width == 0 && q.height == 0;
        let (right, bottom) = if letter { (left + i32::from(q.across), i32::from(q.y) + i32::from(q.down)) } else { (dots(i32::from(q.x) + i32::from(q.width)).max(left + 1), i32::from(q.y) + i32::from(q.height)) };
        let c = q.color.to_le_bytes().map(f32::from);
        // What a texel gives: its colour, by which that of the quad is multiplied, and how much it covers.
        let texel = |x: usize, y: usize| -> [f32; 4] {
            let at = match q.texture {
                0 | 1 => {
                    let index = usize::from(sheet[y.min(255) * 512 + x.min(511)]);
                    (if q.texture == 0 { first } else { small }) + gs(index) * 4
                }
                3 | 4 if title == 0 => return [0.0; 4],
                3 | 4 => {
                    let half = |at: usize| usize::from(style[at]) | usize::from(style[at + 1]) << 8;
                    let t = title + usize::from(q.texture - 3) * 16;
                    let (wide, high, colors, texels) = (half(t), half(t + 2), half(t + 8) | half(t + 10) << 16, half(t + 12) | half(t + 14) << 16);
                    let c = colors + gs(usize::from(style[texels + y.min(high - 1) * wide + x.min(wide - 1)])) * 4;
                    return std::array::from_fn(|k| f32::from(style[c + k]) / 128.0);
                }
                _ => small + 1024 + usize::from(picture[y.min(95) * 40 + x.min(79) / 2] >> (x.min(79) % 2 * 4) & 15) * 4,
            };
            std::array::from_fn(|k| f32::from(style[at + k]) / 128.0)
        };
        for y in i32::from(q.y).max(0)..bottom.min(HEIGHT as i32) {
            for x in left.max(0)..right.min(WIDTH as i32) {
                let t = if q.texture == PLAIN {
                    [1.0; 4]
                } else {
                    let along = |v: i32, from: i32, to: i32, texel: u16, n: u16| f32::from(texel) + (((v - from) as f32 + 0.5) * f32::from(n) / (to - from) as f32 - 0.5).max(0.0);
                    let (s, t) = (along(x, left, right, q.u, q.across), along(y, q.y.into(), bottom, q.v, q.down));
                    let (i, j, a, b) = (s as usize, t as usize, s.fract(), t.fract());
                    let mix = |p: [f32; 4], q: [f32; 4], k: f32| -> [f32; 4] { std::array::from_fn(|i| p[i] + (q[i] - p[i]) * k) };
                    let row = |j: usize| if a > 0.0 { mix(texel(i, j), texel(i + 1, j), a) } else { texel(i, j) };
                    if b > 0.0 { mix(row(j), row(j + 1), b) } else { row(j) }
                };
                let alpha = c[3] / 128.0 * t[3];
                let p = &mut out[y as usize * WIDTH + x as usize];
                (0..3).for_each(|k| p[k] += (c[k] * t[k] - p[k]) * alpha);
            }
        }
    }
    out.iter().flatten().map(|v| v.round().clamp(0.0, 255.0) as u8).collect()
}

/// Of the picture, or of its middle half of each side, what differs by more than 34 of 255 from what is behind.
pub fn covered(q: &Quads, style: &[u8], middle: bool) -> f32 {
    let bare = Quads { count: 0, list: q.list, picture: std::ptr::null() };
    let (with, without) = (paint(q, style, room), paint(&bare, style, room));
    let inside = |i: usize| !middle || ((WIDTH / 4..WIDTH * 3 / 4).contains(&(i % WIDTH)) && (HEIGHT / 4..HEIGHT * 3 / 4).contains(&(i / WIDTH)));
    let all = (0..WIDTH * HEIGHT).filter(|&i| inside(i));
    all.clone().filter(|i| (0..3).any(|k| with[i * 3 + k].abs_diff(without[i * 3 + k]) > 34)).count() as f32 / all.count() as f32
}

/// Something like a room behind the menus: light above, dark below, a few shapes.
pub fn room(x: usize, y: usize) -> [f32; 3] {
    let wall = [150.0 - y as f32 * 0.15, 126.0 - y as f32 * 0.14, 104.0 - y as f32 * 0.12];
    let brick = if (y / 24 + (x + 20 * (y / 24 % 2)) / 40) % 2 == 0 { 0.94 } else { 1.0 };
    let door = if (190..300).contains(&x) && y > 110 { 0.45 } else { 1.0 };
    let floor = if y > 340 { 0.6 } else { 1.0 };
    wall.map(|v| v * brick * door * floor)
}

/// Written 640 wide, as the television stretches it.
pub fn write(path: &std::path::Path, picture: &[u8]) {
    let mut wide = Vec::with_capacity(640 * HEIGHT * 3);
    for y in 0..HEIGHT {
        for x in 0..640 {
            let at = (x as f32 + 0.5) * 0.8 - 0.5;
            let (a, part) = (at.max(0.0) as usize, at.max(0.0).fract());
            let b = (a + 1).min(WIDTH - 1);
            for k in 0..3 {
                let v = |i: usize| f32::from(picture[(y * WIDTH + i) * 3 + k]);
                wide.push((v(a) * (1.0 - part) + v(b) * part) as u8);
            }
        }
    }
    let mut e = png::Encoder::new(std::fs::File::create(path).unwrap(), 640, HEIGHT as u32);
    e.set_color(png::ColorType::Rgb);
    e.set_depth(png::BitDepth::Eight);
    e.write_header().unwrap().write_image_data(&wide).unwrap();
}
