#![no_main]
//! WAV files, by themselves: beside the packed ones they got so few turns that a planted fault stayed unseen.

libfuzzer_sys::fuzz_target!(init: fuzzed::start(), |data: &[u8]| {
    fuzzed::whole(fuzzed::wav::read(data).ok());
});
