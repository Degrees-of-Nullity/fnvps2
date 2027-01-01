//! Pure-Rust ISO/IEC 13818-2 (H.262 / MPEG-2) Main Profile @ Main Level 4:2:0 intra-only encoder.
//! Emits independent I-frames (each with sequence header + extension + picture header + coding
//! extension + 1 slice per macroblock row) for PS2 `libmpeg`/IPU hardware decoding.

/// Default MPEG-2 intra quantiser matrix in raster order (ISO/IEC 13818-2 Clause 6.3.11).
const INTRA_QM: [u8; 64] = [
    8, 16, 19, 22, 26, 27, 29, 34,
    16, 16, 22, 24, 27, 29, 34, 37,
    19, 22, 26, 27, 29, 34, 34, 38,
    22, 22, 26, 27, 29, 34, 37, 40,
    22, 26, 27, 29, 32, 35, 40, 48,
    26, 27, 29, 32, 35, 40, 48, 58,
    26, 27, 29, 34, 38, 46, 56, 69,
    27, 29, 35, 38, 46, 56, 69, 83,
];

/// Standard zig-zag scan order `scan[0]` (ISO/IEC 13818-2 Figure 7-2 / Table 7-1).
const ZIGZAG: [usize; 64] = [
    0, 1, 8, 16, 9, 2, 3, 10,
    17, 24, 32, 25, 18, 11, 4, 5,
    12, 19, 26, 33, 40, 48, 41, 34,
    27, 20, 13, 6, 7, 14, 21, 28,
    35, 42, 49, 56, 57, 50, 43, 36,
    29, 22, 15, 23, 30, 37, 44, 51,
    58, 59, 52, 45, 38, 31, 39, 46,
    53, 60, 61, 54, 47, 55, 62, 63,
];

/// Table B.12: variable length codes for luminance DC coefficient `dct_dc_size_luminance` (`0..=11`).
const DC_LUMA: [(u16, u8); 12] = [
    (0b100, 3),         // 0
    (0b00, 2),          // 1
    (0b01, 2),          // 2
    (0b101, 3),         // 3
    (0b110, 3),         // 4
    (0b1110, 4),        // 5
    (0b11110, 5),       // 6
    (0b111110, 6),      // 7
    (0b1111110, 7),     // 8
    (0b11111110, 8),    // 9
    (0b111111110, 9),   // 10
    (0b111111111, 9),   // 11
];

/// Table B.13: variable length codes for chrominance DC coefficient `dct_dc_size_chrominance` (`0..=11`).
const DC_CHROMA: [(u16, u8); 12] = [
    (0b00, 2),           // 0
    (0b01, 2),           // 1
    (0b10, 2),           // 2
    (0b110, 3),          // 3
    (0b1110, 4),         // 4
    (0b11110, 5),        // 5
    (0b111110, 6),       // 6
    (0b1111110, 7),      // 7
    (0b11111110, 8),     // 8
    (0b111111110, 9),    // 9
    (0b1111111110, 10),  // 10
    (0b1111111111, 10),  // 11
];

/// Table B.14 subset (code without sign bit, bit length) for intra/inter AC `(run, level)`.
/// Every other `(run, level)` uses the standard MPEG-2 fixed-length escape (`000001` + 6-bit run + 12-bit signed level).
fn ac_vlc(run: u8, abs_level: u16) -> Option<(u16, u8)> {
    Some(match (run, abs_level) {
        // 2-3 bits
        (0, 1) => (0b11, 2),
        (1, 1) => (0b011, 3),
        // 4 bits
        (0, 2) => (0b0100, 4),
        (2, 1) => (0b0101, 4),
        // 5 bits
        (0, 3) => (0b00101, 5),
        (3, 1) => (0b00111, 5),
        (4, 1) => (0b00110, 5),
        // 6 bits
        (1, 2) => (0b000110, 6),
        (5, 1) => (0b000111, 6),
        (6, 1) => (0b000101, 6),
        (7, 1) => (0b000100, 6),
        // 7 bits
        (0, 4) => (0b0000110, 7),
        (2, 2) => (0b0000100, 7),
        (8, 1) => (0b0000111, 7),
        (9, 1) => (0b0000101, 7),
        // 8 bits
        (0, 5) => (0b00100110, 8),
        (0, 6) => (0b00100001, 8),
        (1, 3) => (0b00100101, 8),
        (3, 2) => (0b00100100, 8),
        (10, 1) => (0b00100111, 8),
        (11, 1) => (0b00100011, 8),
        (12, 1) => (0b00100010, 8),
        (13, 1) => (0b00100000, 8),
        // 10 bits
        (0, 7) => (0b0000001010, 10),
        (1, 4) => (0b0000001100, 10),
        (2, 3) => (0b0000001011, 10),
        (4, 2) => (0b0000001111, 10),
        (5, 2) => (0b0000001001, 10),
        (14, 1) => (0b0000001110, 10),
        (15, 1) => (0b0000001101, 10),
        (16, 1) => (0b0000001000, 10),
        _ => return None,
    })
}

/// MSB-first bit writer.
struct BitWriter {
    buf: Vec<u8>,
    acc: u64,
    bits: u32,
}

impl BitWriter {
    #[inline]
    fn put(&mut self, val: u32, n: u32) {
        debug_assert!(n <= 32);
        let mask = if n == 32 { u64::from(u32::MAX) } else { (1u64 << n) - 1 };
        self.acc = (self.acc << n) | (u64::from(val) & mask);
        self.bits += n;
        while self.bits >= 8 {
            self.bits -= 8;
            self.buf.push((self.acc >> self.bits) as u8);
        }
    }

    fn align_zero(&mut self) {
        if self.bits > 0 {
            let rem = 8 - self.bits;
            self.put(0, rem);
        }
    }

    fn start_code(&mut self, code: u8) {
        self.align_zero();
        self.buf.extend_from_slice(&[0, 0, 1, code]);
    }
}

/// Precomputed IEEE-754 `f32` literals for the 1D 8x8 forward DCT basis:
/// `DCT_COS[u][x] = c(u) / 2 * cos((2x + 1) * u * pi / 16)`.
/// Stored as exact bit patterns so output is byte-identical across platforms and math libraries.
const DCT_COS: [[f32; 8]; 8] = [
    [f32::from_bits(0x3eb504f3), f32::from_bits(0x3eb504f3), f32::from_bits(0x3eb504f3), f32::from_bits(0x3eb504f3), f32::from_bits(0x3eb504f3), f32::from_bits(0x3eb504f3), f32::from_bits(0x3eb504f3), f32::from_bits(0x3eb504f3)],
    [f32::from_bits(0x3efb14be), f32::from_bits(0x3ed4db31), f32::from_bits(0x3e8e39da), f32::from_bits(0x3dc7c5c2), f32::from_bits(0xbdc7c5c2), f32::from_bits(0xbe8e39da), f32::from_bits(0xbed4db31), f32::from_bits(0xbefb14be)],
    [f32::from_bits(0x3eec835e), f32::from_bits(0x3e43ef15), f32::from_bits(0xbe43ef15), f32::from_bits(0xbeec835e), f32::from_bits(0xbeec835e), f32::from_bits(0xbe43ef15), f32::from_bits(0x3e43ef15), f32::from_bits(0x3eec835e)],
    [f32::from_bits(0x3ed4db31), f32::from_bits(0xbdc7c5c2), f32::from_bits(0xbefb14be), f32::from_bits(0xbe8e39da), f32::from_bits(0x3e8e39da), f32::from_bits(0x3efb14be), f32::from_bits(0x3dc7c5c2), f32::from_bits(0xbed4db31)],
    [f32::from_bits(0x3eb504f3), f32::from_bits(0xbeb504f3), f32::from_bits(0xbeb504f3), f32::from_bits(0x3eb504f3), f32::from_bits(0x3eb504f3), f32::from_bits(0xbeb504f3), f32::from_bits(0xbeb504f3), f32::from_bits(0x3eb504f3)],
    [f32::from_bits(0x3e8e39da), f32::from_bits(0xbefb14be), f32::from_bits(0x3dc7c5c2), f32::from_bits(0x3ed4db31), f32::from_bits(0xbed4db31), f32::from_bits(0xbdc7c5c2), f32::from_bits(0x3efb14be), f32::from_bits(0xbe8e39da)],
    [f32::from_bits(0x3e43ef15), f32::from_bits(0xbeec835e), f32::from_bits(0x3eec835e), f32::from_bits(0xbe43ef15), f32::from_bits(0xbe43ef15), f32::from_bits(0x3eec835e), f32::from_bits(0xbeec835e), f32::from_bits(0x3e43ef15)],
    [f32::from_bits(0x3dc7c5c2), f32::from_bits(0xbe8e39da), f32::from_bits(0x3ed4db31), f32::from_bits(0xbefb14be), f32::from_bits(0x3efb14be), f32::from_bits(0xbed4db31), f32::from_bits(0x3e8e39da), f32::from_bits(0xbdc7c5c2)],
];

struct DctTable {
    c: [[f32; 8]; 8],
}

impl DctTable {
    const fn new() -> Self {
        Self { c: DCT_COS }
    }

    #[inline]
    fn forward(&self, input: &[u8], stride: usize, out: &mut [f32; 64]) {
        let mut tmp = [0.0f32; 64];
        for y in 0..8 {
            let row = &input[y * stride..y * stride + 8];
            let r = [
                f32::from(row[0]), f32::from(row[1]), f32::from(row[2]), f32::from(row[3]),
                f32::from(row[4]), f32::from(row[5]), f32::from(row[6]), f32::from(row[7]),
            ];
            for u in 0..8 {
                let cu = &self.c[u];
                tmp[y * 8 + u] = r[0] * cu[0] + r[1] * cu[1] + r[2] * cu[2] + r[3] * cu[3]
                    + r[4] * cu[4] + r[5] * cu[5] + r[6] * cu[6] + r[7] * cu[7];
            }
        }
        for v in 0..8 {
            let cv = &self.c[v];
            for u in 0..8 {
                out[v * 8 + u] = tmp[u] * cv[0] + tmp[8 + u] * cv[1] + tmp[16 + u] * cv[2] + tmp[24 + u] * cv[3]
                    + tmp[32 + u] * cv[4] + tmp[40 + u] * cv[5] + tmp[48 + u] * cv[6] + tmp[56 + u] * cv[7];
            }
        }
    }
}

/// Planar 4:2:0 YCbCr frame (`width` and `height` multiples of 16).
#[derive(Clone, Debug)]
pub struct Yuv420 {
    pub width: usize,
    pub height: usize,
    pub y: Vec<u8>,
    pub cb: Vec<u8>,
    pub cr: Vec<u8>,
}

impl Yuv420 {
    #[must_use]
    pub fn from_rgba(rgba: &[u8], width: usize, height: usize) -> Self {
        assert!(width.is_multiple_of(16) && height.is_multiple_of(16));
        assert_eq!(rgba.len(), width * height * 4);
        let mut y = vec![0u8; width * height];
        let cw = width / 2;
        let ch = height / 2;
        let mut cb = vec![0u8; cw * ch];
        let mut cr = vec![0u8; cw * ch];
        // BT.601 studio-swing (Y in 16..=235, Cb/Cr in 16..=240) matching standard MPEG-2 players.
        for row in 0..height {
            for col in 0..width {
                let p = (row * width + col) * 4;
                let (r, g, b) = (i32::from(rgba[p]), i32::from(rgba[p + 1]), i32::from(rgba[p + 2]));
                let yy = ((66 * r + 129 * g + 25 * b + 128) >> 8) + 16;
                y[row * width + col] = yy.clamp(0, 255) as u8;
            }
        }
        for cy in 0..ch {
            for cx in 0..cw {
                let (mut r, mut g, mut b) = (0i32, 0i32, 0i32);
                for dy in 0..2 {
                    for dx in 0..2 {
                        let p = ((cy * 2 + dy) * width + (cx * 2 + dx)) * 4;
                        r += i32::from(rgba[p]);
                        g += i32::from(rgba[p + 1]);
                        b += i32::from(rgba[p + 2]);
                    }
                }
                r = (r + 2) >> 2;
                g = (g + 2) >> 2;
                b = (b + 2) >> 2;
                let u = ((-38 * r - 74 * g + 112 * b + 128) >> 8) + 128;
                let v = ((112 * r - 94 * g - 18 * b + 128) >> 8) + 128;
                cb[cy * cw + cx] = u.clamp(0, 255) as u8;
                cr[cy * cw + cx] = v.clamp(0, 255) as u8;
            }
        }
        Self { width, height, y, cb, cr }
    }
}

/// Deterministic intra-only MPEG-2 encoder with proportional per-frame rate control.
pub struct Mpeg2Encoder {
    width: usize,
    height: usize,
    bitrate: u32,
    fps_code: u8,
    target_bytes: usize,
    q_code: u8,
    dct: DctTable,
}

impl Mpeg2Encoder {
    /// Creates an encoder for `width x height` (multiples of 16, `<= 640x512`).
    #[must_use]
    pub fn new(width: usize, height: usize, fps_num: u32, bitrate: u32) -> Self {
        assert!(width > 0 && height > 0 && width.is_multiple_of(16) && height.is_multiple_of(16));
        let fps_code = match fps_num {
            24 => 2,
            25 => 3,
            30 => 5,
            _ => 5,
        };
        let target_bytes = (bitrate as usize / 8) / fps_num.max(1) as usize;
        Self { width, height, bitrate, fps_code, target_bytes: target_bytes.max(2048), q_code: 8, dct: DctTable::new() }
    }

    /// Encode one independent I-frame directly into `out`, reusing `out`'s allocation.
    pub fn encode_frame_into(&mut self, frame: &Yuv420, out: &mut Vec<u8>) {
        assert_eq!((frame.width, frame.height), (self.width, self.height));
        let start = out.len();
        self.encode_with_q_into(frame, self.q_code, out);
        let len = out.len() - start;
        // Guard against single-frame spikes exceeding 2.5x target so ring slot size stays bounded.
        if len > self.target_bytes * 5 / 2 && self.q_code < 31 {
            let bump = (self.q_code + 6).min(31);
            out.truncate(start);
            self.encode_with_q_into(frame, bump, out);
            self.q_code = bump;
        } else {
            // Smooth deterministic rate control toward target_bytes.
            let ratio = len as f32 / self.target_bytes as f32;
            let next_q = (f32::from(self.q_code) * ratio.clamp(0.75, 1.35)).round() as i32;
            self.q_code = next_q.clamp(1, 31) as u8;
        }
    }

    /// Encode one independent I-frame (includes sequence header, sequence extension, picture header,
    /// picture coding extension, and one slice per macroblock row).
    pub fn encode_frame(&mut self, frame: &Yuv420) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.target_bytes * 2);
        self.encode_frame_into(frame, &mut out);
        out
    }

    /// Append standard MPEG-2 sequence end code (`00 00 01 B7`).
    pub fn sequence_end(out: &mut Vec<u8>) {
        out.extend_from_slice(&[0, 0, 1, 0xb7]);
    }

    fn encode_with_q_into(&self, frame: &Yuv420, q_code: u8, out: &mut Vec<u8>) {
        let mut bw = BitWriter { buf: std::mem::take(out), acc: 0, bits: 0 };
        self.write_sequence_headers(&mut bw);
        self.write_picture_headers(&mut bw);
        let mb_w = self.width / 16;
        let mb_h = self.height / 16;
        let cw = self.width / 2;
        let mut coeffs = [0.0f32; 64];
        for mb_y in 0..mb_h {
            bw.start_code((mb_y + 1) as u8);
            bw.put(u32::from(q_code), 5); // quantiser_scale_code (1..=31)
            bw.put(0, 1);                 // extra_bit_slice
            let mut dc_pred = [128i32; 3]; // intra_dc_precision = 0 -> reset to 128
            for mb_x in 0..mb_w {
                bw.put(1, 1); // macroblock_address_increment = 1
                bw.put(1, 1); // macroblock_type = intra (no quant change)
                // 4 luma blocks: top-left, top-right, bottom-left, bottom-right.
                for by in 0..2 {
                    for bx in 0..2 {
                        let off = (mb_y * 16 + by * 8) * self.width + (mb_x * 16 + bx * 8);
                        self.dct.forward(&frame.y[off..], self.width, &mut coeffs);
                        encode_block(&mut bw, &coeffs, q_code, 0, &mut dc_pred[0]);
                    }
                }
                let coff = (mb_y * 8) * cw + (mb_x * 8);
                self.dct.forward(&frame.cb[coff..], cw, &mut coeffs);
                encode_block(&mut bw, &coeffs, q_code, 1, &mut dc_pred[1]);
                self.dct.forward(&frame.cr[coff..], cw, &mut coeffs);
                encode_block(&mut bw, &coeffs, q_code, 2, &mut dc_pred[2]);
            }
            bw.align_zero();
        }
        *out = bw.buf;
    }

    fn write_sequence_headers(&self, bw: &mut BitWriter) {
        bw.start_code(0xb3); // sequence_header_code
        bw.put(self.width as u32 & 0xfff, 12);
        bw.put(self.height as u32 & 0xfff, 12);
        bw.put(3, 4); // aspect_ratio_information: 16:9
        bw.put(u32::from(self.fps_code), 4);
        bw.put((self.bitrate / 400).clamp(1, 0x3ffff), 18);
        bw.put(1, 1);   // marker_bit
        bw.put(112, 10); // vbv_buffer_size_value (standard MP@ML)
        bw.put(0, 1);   // constrained_parameters_flag
        bw.put(0, 1);   // load_intra_quantiser_matrix
        bw.put(0, 1);   // load_non_intra_quantiser_matrix

        bw.start_code(0xb5); // sequence_extension
        bw.put(1, 4);    // extension_start_code_identifier = 1
        bw.put(0x48, 8); // Main Profile @ Main Level
        bw.put(1, 1);    // progressive_sequence
        bw.put(1, 2);    // chroma_format = 4:2:0
        bw.put(0, 2);    // horizontal_size_extension
        bw.put(0, 2);    // vertical_size_extension
        bw.put(0, 12);   // bit_rate_extension
        bw.put(1, 1);    // marker_bit
        bw.put(0, 8);    // vbv_buffer_size_extension
        bw.put(1, 1);    // low_delay
        bw.put(0, 2);    // frame_rate_extension_n
        bw.put(0, 5);    // frame_rate_extension_d
    }

    fn write_picture_headers(&self, bw: &mut BitWriter) {
        bw.start_code(0x00); // picture_start_code
        bw.put(0, 10);     // temporal_reference
        bw.put(1, 3);      // picture_coding_type = I
        bw.put(0xffff, 16); // vbv_delay
        bw.put(0, 1);      // extra_bit_picture

        bw.start_code(0xb5); // picture_coding_extension
        bw.put(8, 4);  // extension_start_code_identifier = 8
        bw.put(15, 4); // f_code[0][0]
        bw.put(15, 4); // f_code[0][1]
        bw.put(15, 4); // f_code[1][0]
        bw.put(15, 4); // f_code[1][1]
        bw.put(0, 2);  // intra_dc_precision = 0 (8-bit DC, mult = 8)
        bw.put(3, 2);  // picture_structure = frame picture
        bw.put(0, 1);  // top_field_first
        bw.put(1, 1);  // frame_pred_frame_dct
        bw.put(0, 1);  // concealment_motion_vectors
        bw.put(0, 1);  // q_scale_type = linear (quantiser_scale = q_code * 2)
        bw.put(0, 1);  // intra_vlc_format = Table B.14
        bw.put(0, 1);  // alternate_scan = standard zig-zag
        bw.put(0, 1);  // repeat_first_field
        bw.put(1, 1);  // chroma_420_type
        bw.put(1, 1);  // progressive_frame
        bw.put(0, 1);  // composite_display_flag
    }
}

fn encode_block(bw: &mut BitWriter, coeffs: &[f32; 64], q_code: u8, comp: usize, dc_pred: &mut i32) {
    // DC coefficient (intra_dc_precision = 0 => intra_dc_mult = 8).
    let q_dc = (coeffs[0] / 8.0).round().clamp(0.0, 255.0) as i32;
    let diff = q_dc - *dc_pred;
    *dc_pred = q_dc;
    let abs_diff = diff.unsigned_abs();
    let size = if abs_diff == 0 { 0 } else { (32 - abs_diff.leading_zeros()) as usize }.min(11);
    let table = if comp == 0 { &DC_LUMA } else { &DC_CHROMA };
    let (vlc, bits) = table[size];
    bw.put(u32::from(vlc), u32::from(bits));
    if size > 0 {
        let mag = if diff > 0 { diff as u32 } else { (diff + ((1 << size) - 1)) as u32 };
        bw.put(mag, size as u32);
    }

    // AC coefficients in zig-zag order.
    let q = f32::from(q_code);
    let mut run = 0u8;
    for &idx in &ZIGZAG[1..] {
        let scaled = coeffs[idx] * 8.0 / (f32::from(INTRA_QM[idx]) * q);
        let level = scaled.round().clamp(-2047.0, 2047.0) as i32;
        if level == 0 {
            run += 1;
            continue;
        }
        let abs_lvl = level.unsigned_abs() as u16;
        let sign = u32::from(level < 0);
        if let Some((code, len)) = ac_vlc(run, abs_lvl) {
            bw.put((u32::from(code) << 1) | sign, u32::from(len) + 1);
        } else {
            // Fixed-length escape: 000001 (6) + run (6) + signed 12-bit level (Table B.16).
            bw.put(0b000001, 6);
            bw.put(u32::from(run), 6);
            bw.put((level as u32) & 0xfff, 12);
        }
        run = 0;
    }
    bw.put(0b10, 2); // End of Block (Table B.14)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dct_table_literals_match_cosine_basis() {
        for (u, row) in DCT_COS.iter().enumerate() {
            let cu = if u == 0 { std::f64::consts::FRAC_1_SQRT_2 } else { 1.0 };
            for (x, &cell) in row.iter().enumerate() {
                let angle = (2 * x + 1) as f64 * u as f64 * std::f64::consts::PI / 16.0;
                let expected = (0.5 * cu * angle.cos()) as f32;
                assert!((cell - expected).abs() <= 1e-6, "u={u} x={x}: {cell} vs {expected}");
            }
        }
        // Rows must be orthonormal (dot(u, v) = delta_uv).
        for (u, ru) in DCT_COS.iter().enumerate() {
            for (v, rv) in DCT_COS.iter().enumerate() {
                let dot: f64 = ru.iter().zip(rv).map(|(&a, &b)| f64::from(a) * f64::from(b)).sum();
                let want = if u == v { 1.0 } else { 0.0 };
                assert!((dot - want).abs() < 1e-6, "dot({u},{v}) = {dot}");
            }
        }
    }

    #[test]
    fn encodes_deterministic_intra_stream_with_sequence_headers() {
        let (w, h) = (640, 336);
        let mut rgba = vec![0u8; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let p = (y * w + x) * 4;
                rgba[p] = ((x * 255) / w) as u8;
                rgba[p + 1] = ((y * 255) / h) as u8;
                rgba[p + 2] = (((x ^ y) * 3) & 255) as u8;
                rgba[p + 3] = 255;
            }
        }
        let yuv = Yuv420::from_rgba(&rgba, w, h);
        let mut e1 = Mpeg2Encoder::new(w, h, 30, 4_000_000);
        let mut e2 = Mpeg2Encoder::new(w, h, 30, 4_000_000);
        let f1 = e1.encode_frame(&yuv);
        let f2 = e2.encode_frame(&yuv);
        assert_eq!(f1, f2, "MPEG-2 encoder must be deterministic");
        assert_eq!(&f1[0..4], &[0, 0, 1, 0xb3], "must start with sequence header");
        assert!(f1.len() > 2000 && f1.len() < 40_000, "unexpected size {}", f1.len());
    }
}
