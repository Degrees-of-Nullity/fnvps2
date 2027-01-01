//! Writes SOUNDS.DAT and every sound as a WAV to listen to: cargo run --release --example sounds -- <folder>

#[path = "../src/sounds.rs"]
mod sounds;

fn main() -> std::io::Result<()> {
    let folder = std::path::PathBuf::from(std::env::args().nth(1).expect("a folder to write to"));
    std::fs::create_dir_all(&folder)?;
    let file = sounds::build();
    println!("SOUNDS.DAT: {} bytes", file.len());
    std::fs::write(folder.join("SOUNDS.DAT"), file)?;
    for (name, s) in sounds::NAMES.iter().zip(sounds::all()) {
        let data: Vec<u8> = s.samples.iter().flat_map(|v| ((v * 32767.0) as i16).to_le_bytes()).collect();
        let mut wav = b"RIFF".to_vec();
        wav.extend((36 + data.len() as u32).to_le_bytes());
        wav.extend(b"WAVEfmt ");
        wav.extend([16_u32, 1 | 1 << 16, s.rate, s.rate * 2, 2 | 16 << 16].iter().flat_map(|v| v.to_le_bytes()));
        wav.extend(b"data");
        wav.extend((data.len() as u32).to_le_bytes());
        wav.extend(data);
        std::fs::write(folder.join(format!("{name}.wav")), wav)?;
        println!("{name}: {:.2} s", s.samples.len() as f32 / s.rate as f32);
    }
    Ok(())
}
