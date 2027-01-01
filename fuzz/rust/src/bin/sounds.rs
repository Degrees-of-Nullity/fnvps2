#![no_main]
//! Packed recordings. The first byte says which reader.

libfuzzer_sys::fuzz_target!(init: fuzzed::start(), |data: &[u8]| {
    let Some((kind, file)) = data.split_first() else { return };
    fuzzed::whole(if kind % 2 == 0 { fuzzed::ogg::read(file).ok() } else { fuzzed::mp3::read(file).ok() });
});
