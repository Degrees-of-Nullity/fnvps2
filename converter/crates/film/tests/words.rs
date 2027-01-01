//! Made-up sound for the opening's words (law 40.1): noise and tones as voices under louder music.

use film::words::{locate, Voice};

const RATE: u32 = 24_000;

fn white(seed: u32, len: usize, amp: f32) -> Vec<f32> {
    let mut s = seed.wrapping_mul(2654435761).wrapping_add(1);
    (0..len)
        .map(|_| {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            ((s >> 8) as f32 / 16_777_216.0 * 2.0 - 1.0) * amp
        })
        .collect()
}

fn voice(seed: u32, ms: u32) -> Voice {
    let len = (RATE * ms / 1000) as usize;
    let mut s = seed.wrapping_mul(2654435761).wrapping_add(1);
    let samples = (0..len)
        .map(|i| {
            s ^= s << 13;
            s ^= s >> 17;
            s ^= s << 5;
            let white = (s >> 8) as f32 / 16_777_216.0 * 2.0 - 1.0;
            // A slowly moving tone plus noise: speech-like and unlike white music.
            let buzz = (2.0 * std::f32::consts::PI * (420.0 + (seed % 7) as f32 * 37.0) * i as f32 / RATE as f32).sin() * 0.35;
            (white * 0.65 + buzz) * 0.35
        })
        .collect();
    Voice { rate: RATE, samples }
}

fn tone(freq: f32, ms: u32) -> Voice {
    let len = (RATE * ms / 1000) as usize;
    let samples = (0..len)
        .map(|i| (2.0 * std::f32::consts::PI * freq * i as f32 / RATE as f32).sin() * 0.35)
        .collect();
    Voice { rate: RATE, samples }
}

fn mix(film_seconds: u32, voices: &[(usize, &Voice)]) -> Vec<f32> {
    let n = (RATE * film_seconds) as usize;
    let mut film = vec![0.0f32; n];
    // Louder music, outside the 300–3400 Hz band so the band keeps the voices.
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        film[i] += 0.9 * (2.0 * std::f32::consts::PI * 140.0 * t).sin();
        film[i] += 0.5 * (2.0 * std::f32::consts::PI * 5_200.0 * t).sin();
    }
    // A little quiet noise in the band, too.
    let mut q = 0x1234_5678u32;
    for v in film.iter_mut() {
        q ^= q << 13; q ^= q >> 17; q ^= q << 5;
        *v += ((q >> 8) as f32 / 16_777_216.0 * 2.0 - 1.0) * 0.015;
    }
    for (k, &(at_ms, voice)) in voices.iter().enumerate() {
        let at = (RATE as usize * at_ms / 1000).min(n.saturating_sub(voice.samples.len()));
        let level = 0.35 + 0.03 * k as f32;
        for (i, &s) in voice.samples.iter().enumerate() {
            if at + i < n { film[at + i] += s * level / 0.35; }
        }
    }
    film
}

#[test]
fn words_found_by_likeness_are_ordered_and_sure() {
    let v0 = voice(11, 700);
    let v1 = voice(22, 620);
    let v2 = voice(33, 800);
    let v3 = voice(44, 560);
    let film = mix(9, &[(1100, &v0), (2700, &v1), (4300, &v2), (6400, &v3)]);
    let spans = locate(&film, RATE, &[v0.clone(), v1.clone(), v2.clone(), v3.clone()]).expect("all four voices are found");
    assert_eq!(spans.len(), 4);
    for (span, want_ms) in spans.iter().zip([1100u32, 2700, 4300, 6400]) {
        assert!((span.from_ms as i64 - want_ms as i64).abs() <= 8, "{span:?} want {want_ms}");
        assert!(span.to_ms > span.from_ms + 400);
        assert!(span.to_ms <= span.from_ms + 900);
    }
    for w in spans.windows(2) {
        assert!(w[0].to_ms <= w[1].from_ms, "ordered without overlap: {w:?}");
    }
    // A voice sampled at another rate is still found at the right place.
    let mut v0_16 = v0.clone();
    v0_16.rate = 16_000;
    // Resample linearly just for the test input.
    let src = &v0.samples;
    let n = src.len() * 16_000 / RATE as usize;
    let mut res = Vec::with_capacity(n);
    for i in 0..n {
        let pos = i as f64 * RATE as f64 / 16_000.0;
        let a = pos.floor() as usize;
        let f = (pos - a as f64) as f32;
        res.push(src[a.min(src.len() - 1)] * (1.0 - f) + src[(a + 1).min(src.len() - 1)] * f);
    }
    v0_16.samples = res;
    let film16 = mix(4, &[(1200, &v0)]);
    let spans = locate(&film16, RATE, &[v0_16]).expect("a resampled voice is found");
    assert!((spans[0].from_ms as i64 - 1200).abs() <= 12, "{spans:?}");
}

#[test]
fn missing_or_silent_voices_leave_no_words() {
    let v0 = voice(51, 700);
    let v1 = voice(52, 650);
    let film = mix(6, &[(1500, &v0)]);
    // One voice is not in the film at all.
    let err = locate(&film, RATE, &[v0.clone(), v1.clone()]).unwrap_err().to_string();
    assert!(err.contains("line 2") && err.contains("likeness"), "{err}");
    // Silence in the film, and silence in a voice.
    assert!(locate(&vec![0.0; RATE as usize * 4], RATE, std::slice::from_ref(&v0)).is_err());
    let silent = Voice { rate: RATE, samples: vec![0.0; 8000] };
    assert!(locate(&film, RATE, &[v0.clone(), silent]).is_err());
}

#[test]
fn two_alike_voices_are_refused_as_unsure() {
    let v = voice(61, 700);
    let film = mix(6, &[(1200, &v), (3600, &v)]);
    let err = locate(&film, RATE, &[v.clone(), v.clone()]).unwrap_err().to_string();
    assert!(err.contains("not twice") || err.contains("likeness"), "{err}");
}

#[test]
fn noise_and_tones_as_voices_under_louder_music_are_found() {
    let n = voice(81, 500);
    let t = tone(900.0, 400);
    let film = mix(5, &[(900, &n), (3000, &t)]);
    let spans = locate(&film, RATE, &[n, t]).expect("a noise voice and a tone are found under music");
    assert_eq!(spans.len(), 2);
    assert!((spans[0].from_ms as i64 - 900).abs() <= 10, "{:?}", spans[0]);
    assert!((spans[1].from_ms as i64 - 3000).abs() <= 10, "{:?}", spans[1]);
    assert!(spans[0].to_ms <= spans[1].from_ms);
}

#[test]
fn a_film_of_290_seconds_is_found_under_budget() {
    use std::time::{Duration, Instant};
    let n = RATE as usize * 290;
    let voices: Vec<Voice> = (0..16u32)
        .map(|k| Voice { rate: RATE, samples: white(200 + k, RATE as usize * 4, 0.35) })
        .collect();
    let mut film = vec![0.0f32; n];
    for (i, v) in film.iter_mut().enumerate() {
        let t = i as f32 / RATE as f32;
        *v += 0.9 * (2.0 * std::f32::consts::PI * 140.0 * t).sin() + 0.5 * (2.0 * std::f32::consts::PI * 5_200.0 * t).sin();
    }
    let mut q = 0x1234_5678u32;
    for v in film.iter_mut() {
        q ^= q << 13; q ^= q >> 17; q ^= q << 5;
        *v += ((q >> 8) as f32 / 16_777_216.0 * 2.0 - 1.0) * 0.015;
    }
    for (k, v) in voices.iter().enumerate() {
        let at = RATE as usize * (5000 + k * 17_000) / 1000;
        for (i, &s) in v.samples.iter().enumerate() {
            if at + i < n { film[at + i] += s; }
        }
    }
    let started = Instant::now();
    let spans = locate(&film, RATE, &voices).expect("sixteen voices in a 290 s film");
    let elapsed = started.elapsed();
    assert_eq!(spans.len(), 16);
    for (k, span) in spans.iter().enumerate() {
        let want = 5000 + k as u32 * 17_000;
        assert!((span.from_ms as i64 - want as i64).abs() <= 10, "line {} at {:?}, want {want}", k + 1, span);
    }
    if !cfg!(debug_assertions) {
        // It took 25 s on a PC with sixteen threads that were all busy. Trying every place one by one takes 10^13 products, which is far more.
        assert!(elapsed < Duration::from_secs(120), "locating took {elapsed:?}");
    }
    if let Ok(status) = std::fs::read_to_string("/proc/self/status") {
        if let Some(kb) = status.lines().find(|l| l.starts_with("VmHWM:")).and_then(|l| l.split_whitespace().nth(1)).and_then(|v| v.parse::<u64>().ok()) {
            assert!(kb < 200 * 1024, "peak memory was {kb} KiB");
        }
    }
}

#[test]
fn a_voice_out_of_order_is_refused() {
    let a = voice(71, 700);
    let b = voice(72, 700);
    // A is later than B, but handed over in the order A then B.
    let film = mix(7, &[(4200, &a), (1100, &b)]);
    let err = locate(&film, RATE, &[a, b]).unwrap_err().to_string();
    assert!(err.contains("out of order"), "{err}");
}
