//! The readers of recordings, without the rest of `speech`, which needs NVForever.

extern "C" {
    fn abort() -> !;
}

/// Called once, before the first input. A panic must end in C's `abort`: that of Rust stops a program on Windows so abruptly that libFuzzer cannot write down the input.
/// (And without a word from here the linker leaves `ends.c` out.)
pub fn start() {
    std::panic::set_hook(Box::new(|what| {
        eprintln!("{}", what.to_string().replace('\n', " "));
        // SAFETY: it does not come back.
        unsafe { abort() }
    }));
}

#[path = "../../../converter/crates/speech/src/mp3.rs"]
pub mod mp3;
#[path = "../../../converter/crates/speech/src/ogg.rs"]
pub mod ogg;
#[path = "../../../converter/crates/speech/src/wav.rs"]
pub mod wav;

pub mod sound {
    #[derive(Debug)]
    pub struct Sound {
        pub rate: u32,
        pub samples: Vec<f32>,
    }
}

/// A damaged recording is refused or read, never a crash.
pub fn whole(sound: Option<sound::Sound>) {
    let Some(s) = sound else { return };
    assert!(s.rate > 0, "BROKEN LAW: a rate of nothing");
    assert!(!s.samples.is_empty() && s.samples.iter().all(|v| v.is_finite()), "BROKEN LAW: no samples, or one that is no number");
}
