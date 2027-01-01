//! Packs files for the disc (`format/packed.md`).

mod block;
mod land;
pub use land::{pack_land, plain_land};
pub use block::{pack as pack_block, sequences, unpack as unpack_block};

const HEAD: usize = 16;

/// The packed file, or None when it would not be smaller by a twentieth: then it is better left alone.
#[must_use]
pub fn pack(data: &[u8]) -> Option<Vec<u8>> {
    let file = whole(data);
    (!data.is_empty() && file.len() * 20 <= data.len() * 19).then_some(file)
}

/// The packed file, whether it is smaller or not.
#[must_use]
pub fn whole(data: &[u8]) -> Vec<u8> {
    let block = pack_block(data);
    let packed = HEAD + block.len();
    let room = (data.len() + (block.len() >> 8) + 32).max(packed).next_multiple_of(64);
    let mut out = b"PACK".to_vec();
    [data.len(), room, packed].iter().for_each(|&n| out.extend((n as u32).to_le_bytes()));
    out.extend(block);
    out
}

/// What a packed file was.
pub fn unpack(file: &[u8]) -> Result<Vec<u8>, &'static str> {
    if file.len() < HEAD || file[..4] != *b"PACK" {
        return Err("not a packed file");
    }
    unpack_block(&file[HEAD..], u32::from_le_bytes(file[4..8].try_into().unwrap()) as usize)
}
