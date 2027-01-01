//! Cast files (format/cast.md): who and what can be in a room besides the room itself.

/// The cast file with a ways file (format/ways.md) added.
#[must_use]
pub fn with_ways(mut cast: Vec<u8>, ways: &[u8]) -> Vec<u8> {
    cast.resize(cast.len().next_multiple_of(16), 0);
    let at = cast.len() as u32;
    cast.extend(ways);
    let bytes = cast.len() as u32;
    cast[8..12].copy_from_slice(&bytes.to_le_bytes());
    cast[28..32].copy_from_slice(&at.to_le_bytes());
    cast
}

/// `bodies`: each body's number and its actor file; `models`: a models file for the things, or nothing.
#[must_use]
pub fn cast(bodies: &[(u16, &[u8])], models: Option<&[u8]>) -> Vec<u8> {
    let mut out = vec![0u8; 32 + 16 * bodies.len()];
    let add = |out: &mut Vec<u8>, file: &[u8]| -> [u32; 2] {
        let at = out.len();
        out.extend(file);
        out.resize(out.len().next_multiple_of(16), 0);
        [at as u32, file.len() as u32]
    };
    let put = |out: &mut Vec<u8>, at: usize, words: &[u32]| {
        for (i, w) in words.iter().enumerate() {
            out[at + 4 * i..at + 4 * i + 4].copy_from_slice(&w.to_le_bytes());
        }
    };
    for (i, (body, file)) in bodies.iter().enumerate() {
        let [at, size] = add(&mut out, file);
        put(&mut out, 32 + 16 * i, &[u32::from(*body), at, size]);
    }
    let [at, size] = models.map_or([0, 0], |m| add(&mut out, m));
    let bytes = out.len() as u32;
    out[..4].copy_from_slice(b"CAST");
    put(&mut out, 4, &[1, bytes, bodies.len() as u32, 32, at, size]);
    out
}
