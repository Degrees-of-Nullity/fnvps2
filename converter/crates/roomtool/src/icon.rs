//! What the console's own list of a memory card shows for our saves: ICON.DAT, with `icon.sys` at 0 and the figure, a glazed jar, at
//! [`FIGURE`]. The layout of both is that of ps2iconsys (its headers) and of `mcIcon` in ps2sdk's libmc.h.

use crate::pottery::{cloud, grain, shade};
use std::f32::consts::TAU;

/// Where the figure begins in ICON.DAT.
pub const FIGURE: usize = 1024;
const SYS_BYTES: usize = 964;
const SIDE: u32 = 128;
const SIDES: usize = 14;
/// Radius and height of the jar's outline, from the foot over the lip into it.
const OUTLINE: [(f32, f32); 12] = [(0.0, 0.0), (0.62, 0.0), (0.7, 0.12), (1.18, 0.95), (1.3, 1.65), (1.12, 2.35), (0.68, 2.85), (0.66, 3.05), (0.88, 3.3), (0.72, 3.32), (0.5, 2.7), (0.0, 2.55)];

const TITLE: [&str; 2] = ["Kilnlight", "Stories by the fire"];
const FILE: &str = "icon.icn";

#[must_use]
pub fn file() -> iso::File {
    let mut data = sys();
    data.resize(FIGURE, 0);
    data.extend(figure());
    crate::disc::packed("ICON.DAT", &data)
}

/// Letters twice as wide, as the console's list wants them: two bytes for each, of Shift-JIS.
fn wide(text: &str) -> Vec<u8> {
    let one = |c: u8| match c {
        b'0'..=b'9' => 0x824f + u16::from(c - b'0'),
        b'A'..=b'Z' => 0x8260 + u16::from(c - b'A'),
        b'a'..=b'z' => 0x8281 + u16::from(c - b'a'),
        _ => 0x8140, // a space
    };
    text.bytes().flat_map(|c| one(c).to_be_bytes()).collect()
}

fn sys() -> Vec<u8> {
    let (first, second) = (wide(TITLE[0]), wide(TITLE[1]));
    let mut d = b"PS2D".to_vec();
    d.extend(0u16.to_le_bytes());
    d.extend((first.len() as u16).to_le_bytes()); // where the second line begins
    d.extend(0u32.to_le_bytes());
    d.extend(0x60u32.to_le_bytes()); // how much of the console's background is covered
    for [r, g, b] in [[58u32, 30, 22], [70, 38, 26], [22, 14, 14], [30, 18, 16]] {
        d.extend([r, g, b, 0].iter().flat_map(|v| v.to_le_bytes()));
    }
    let floats = [[0.5f32, 0.6, 0.6], [-0.6, 0.1, 0.4], [0.0, -0.6, -0.3], [0.62, 0.5, 0.4], [0.2, 0.24, 0.34], [0.2, 0.1, 0.06], [0.34, 0.31, 0.32]];
    d.extend(floats.iter().flat_map(|&[x, y, z]| [x, y, z, 0.0]).flat_map(f32::to_le_bytes));
    let mut field = |bytes: &[u8], size: usize| {
        assert!(bytes.len() < size, "with a zero at the end");
        d.extend(bytes);
        d.resize(d.len() + size - bytes.len(), 0);
    };
    field(&[first, second].concat(), 68);
    (0..3).for_each(|_| field(FILE.as_bytes(), 64)); // listed, being copied, being deleted
    d.resize(SYS_BYTES, 0);
    d
}

/// Corners in the order of the triangles: place, direction of the surface, place in the picture. y goes up here.
fn corners() -> Vec<([f32; 3], [f32; 3], [f32; 2])> {
    let n = OUTLINE.len();
    // The outline's direction outwards at each point: between those of the two pieces that meet there.
    let across = |k: usize| {
        let (a, b) = (OUTLINE[k], OUTLINE[k + 1]);
        let (x, y) = (b.1 - a.1, a.0 - b.0);
        let l = x.hypot(y);
        (x / l, y / l)
    };
    let direction = |k: usize| {
        let (a, b) = (across(k.saturating_sub(1).min(n - 2)), across(k.min(n - 2)));
        let l = (a.0 + b.0).hypot(a.1 + b.1).max(1e-3);
        ((a.0 + b.0) / l, (a.1 + b.1) / l)
    };
    let corner = |k: usize, i: usize| {
        let (s, c) = (i as f32 / SIDES as f32 * TAU).sin_cos();
        let ((r, h), (out, up)) = (OUTLINE[k], direction(k));
        ([r * c, h, r * s], [out * c, up, out * s], [i as f32 / SIDES as f32, 1.0 - k as f32 / (n - 1) as f32])
    };
    let mut all = vec![];
    for k in 0..n - 1 {
        for i in 0..SIDES {
            let [a, b, c, d] = [corner(k, i), corner(k + 1, i), corner(k + 1, i + 1), corner(k, i + 1)];
            all.extend([[a, b, c], [a, c, d]].iter().filter(|t| t[0].0 != t[1].0 && t[1].0 != t[2].0 && t[0].0 != t[2].0).flatten());
        }
    }
    all
}

fn figure() -> Vec<u8> {
    let corners = corners();
    let fixed = |v: f32| ((v * 4096.0).round() as i16).to_le_bytes();
    let mut d = vec![];
    // One shape; the picture is not packed.
    d.extend([0x0001_0000u32, 1, 7, 1.0f32.to_bits(), corners.len() as u32].iter().flat_map(|v| v.to_le_bytes()));
    for (at, n, uv) in &corners {
        // The console's y goes down.
        d.extend([at[0], -at[1], -at[2], 0.0, n[0], -n[1], -n[2], 0.0, uv[0], uv[1]].iter().flat_map(|&v| fixed(v)));
        d.extend([0x80; 4]);
    }
    // It stands still: one shape, held from the first moment on.
    d.extend([1u32, 1, 1.0f32.to_bits(), 0, 1, 0, 1, 0.0f32.to_bits(), 1.0f32.to_bits()].iter().flat_map(|v| v.to_le_bytes()));
    for y in 0..SIDE {
        for x in 0..SIDE {
            let [r, g, b, _] = picture(x, y).map(|v| u16::from(v >> 3));
            d.extend((r | g << 5 | b << 10).to_le_bytes());
        }
    }
    d
}

/// Bare clay below, glaze that has run down over it above; the last rows are inside.
fn picture(x: u32, y: u32) -> [u8; 4] {
    let a = x as f32 / SIDE as f32 * TAU;
    let edge = 82.0 + 9.0 * (a * 3.0).sin() + 5.0 * (a * 7.0 + 1.0).sin();
    let v = y as f32;
    let rings = 0.9 + 0.06 * (v * TAU / 7.0).sin() + 0.05 * grain(x, y, 71);
    if v < 14.0 {
        shade([84.0, 52.0, 40.0], rings)
    } else if v > edge {
        shade([204.0, 128.0, 84.0], rings)
    } else {
        shade([62.0, 138.0, 134.0], if v > edge - 2.5 { 1.3 } else { 0.78 + 0.4 * cloud(x, y, 16, SIDE, 72) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_jar_is_whole() {
        let file = pack::unpack(&file().data).unwrap();
        let (sys, figure) = (&file[..SYS_BYTES], &file[FIGURE..]);
        assert_eq!((&sys[..4], sys.len()), (&b"PS2D"[..], 964));
        assert_eq!(&sys[0xc0..0xc4], [0x82, 0x6a, 0x82, 0x89], "Ki");
        assert_eq!((usize::from(sys[6]), &sys[0xc0 + 18..0xc0 + 20]), (18, &[0x82, 0x72][..]), "the second line begins with an S");
        assert!([0x104, 0x144, 0x184].iter().all(|&at| sys[at..].starts_with(b"icon.icn\0")));
        let word = |at: usize| u32::from_le_bytes(figure[at..at + 4].try_into().unwrap());
        let count = word(16) as usize;
        assert_eq!((word(0), word(4), count % 3), (0x10000, 1, 0));
        assert_eq!(figure.len(), 20 + count * 24 + 36 + 128 * 128 * 2);
        // Every triangle is seen from outside, as its corners say; nothing is larger than a list of icons shows.
        for t in corners().chunks(3) {
            let [a, b, c] = [t[0], t[1], t[2]];
            let (u, v): ([f32; 3], [f32; 3]) = (std::array::from_fn(|i| b.0[i] - a.0[i]), std::array::from_fn(|i| c.0[i] - a.0[i]));
            let n = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
            for q in t {
                assert!((q.1.iter().map(|v| v * v).sum::<f32>() - 1.0).abs() < 1e-3);
                assert!((0..3).map(|i| n[i] * q.1[i]).sum::<f32>() > 0.0, "{t:?}");
                assert!(q.0.iter().all(|v| v.abs() < 3.5));
            }
        }
    }
}
