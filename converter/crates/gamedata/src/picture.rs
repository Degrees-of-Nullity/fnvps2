//! Pictures as pixels.

use crate::Game;
use fnv_dds::{decode_blocks, to_rgba8, Dds, DdsHeader, HEADER_FETCH_LEN};

#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    /// Row by row from the top: red, green, blue, alpha.
    pub rgba: Vec<[u8; 4]>,
}

impl Game {
    /// The largest version stored in the file whose sides are at most `side`, or else its smallest.
    pub fn picture(&self, path: &str, side: u32) -> Result<Picture, String> {
        read(&self.bytes(path)?, side)
    }

    /// The average colour of all its sides, 0 to 1: what a mirror shows of these surroundings, on average over all ways to look.
    pub fn around(&self, path: &str) -> Result<[f32; 3], String> {
        around(&self.bytes(path)?)
    }

    /// Width and height of a picture, from the beginning of its file.
    pub fn picture_size(&self, path: &str) -> Option<(u32, u32)> {
        picture_size(&self.first_bytes(path, HEADER_FETCH_LEN).ok()?)
    }
}

/// Width and height of the picture in a file that is already read.
pub fn picture_size(data: &[u8]) -> Option<(u32, u32)> {
    DdsHeader::parse(data).ok().map(|h| (h.width, h.height))
}

fn around(data: &[u8]) -> Result<[f32; 3], String> {
    let dds = Dds::parse(data).map_err(|e| e.to_string())?;
    let faces = (0..dds.levels.len()).map(|f| face(&dds, f, 8)).collect::<Result<Vec<_>, _>>()?;
    let all = faces.iter().map(|f| f.rgba.len()).sum::<usize>().max(1) as f32;
    Ok(std::array::from_fn(|c| faces.iter().flat_map(|f| &f.rgba).map(|p| f32::from(p[c]) / 255.0).sum::<f32>() / all))
}

fn read(data: &[u8], side: u32) -> Result<Picture, String> {
    face(&Dds::parse(data).map_err(|e| e.to_string())?, 0, side)
}

fn face(dds: &Dds, face: usize, side: u32) -> Result<Picture, String> {
    let levels = dds.levels.get(face).ok_or("no picture")?;
    let size = |level: usize| dds.header.level_dims(level as u32);
    let level = (0..levels.len()).find(|&l| size(l).0.max(size(l).1) <= side).unwrap_or(levels.len().saturating_sub(1));
    let (width, height) = size(level);
    let bytes = levels.get(level).ok_or("no picture")?;
    let raw = decode_blocks(dds.format, width, height, bytes).or_else(|| to_rgba8(dds.format, bytes)).ok_or("unknown pixel format")?;
    let rgba = raw.as_chunks::<4>().0.to_vec();
    if rgba.len() < (width * height) as usize { Err("picture is cut short".into()) } else { Ok(Picture { width, height, rgba }) }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture without compression, `width` by `height`, with all its smaller versions; each is filled with its number.
    fn file(width: u32, height: u32) -> Vec<u8> {
        let levels = width.max(height).ilog2() + 1;
        let mut head = [0u32; 32];
        head[0] = u32::from_le_bytes(*b"DDS ");
        (head[1], head[2], head[3], head[4], head[7]) = (124, 0x2100F, height, width, levels);
        // 32 bits: blue, green, red, alpha.
        (head[19], head[20], head[22]) = (32, 0x41, 32);
        (head[23], head[24], head[25], head[26]) = (0xFF0000, 0xFF00, 0xFF, 0xFF000000);
        head[27] = 0x401008;
        let mut out: Vec<u8> = head.iter().flat_map(|v| v.to_le_bytes()).collect();
        for l in 0..levels {
            out.extend([0, 0, l as u8, 255].repeat(((width >> l).max(1) * (height >> l).max(1)) as usize));
        }
        out
    }

    #[test]
    fn the_largest_version_that_fits_is_taken() {
        let f = file(64, 16);
        for (side, size, level) in [(512, (64, 16), 0), (64, (64, 16), 0), (63, (32, 8), 1), (4, (4, 1), 4), (0, (1, 1), 6)] {
            let p = read(&f, side).unwrap();
            assert_eq!((p.width, p.height), size, "at most {side}");
            assert!(p.rgba.len() == (size.0 * size.1) as usize && p.rgba.iter().all(|p| *p == [level, 0, 0, 255]));
        }
        assert_eq!(picture_size(&f[..HEADER_FETCH_LEN]), Some((64, 16)));
    }

    #[test]
    fn what_is_no_picture_is_refused() {
        assert!(read(b"no", 64).is_err() && read(&file(64, 16)[..200], 64).is_err() && picture_size(b"no").is_none());
    }
}
