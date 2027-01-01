//! Writes the files that fuzz/ begins from: Kilnlight's, and small made-up ones for what Kilnlight does not have (land, speech, acts, the
//! game's own kind of sounds, music). `seeds <folder>`

use actor::gesture::{self, Gesture};
use kilnlight::tale;

#[allow(dead_code)]
#[path = "../../speech/src/adpcm.rs"]
mod adpcm;
#[allow(dead_code)]
#[path = "../../speech/src/babble.rs"]
mod babble;
#[allow(dead_code)]
#[path = "../../speech/src/clip.rs"]
mod clip;
#[allow(dead_code)]
#[path = "../../speech/src/sound.rs"]
mod sound;
#[path = "../tests/squares/mod.rs"]
mod squares;

const SECTOR: usize = 2048;

fn words(out: &mut Vec<u8>, v: &[u32]) {
    v.iter().for_each(|v| out.extend(v.to_le_bytes()));
}
fn halves(out: &mut Vec<u8>, v: &[u16]) {
    v.iter().for_each(|v| out.extend(v.to_le_bytes()));
}

fn acts() -> Vec<u8> {
    let acts: Vec<Gesture> = (0..6)
        .map(|i| {
            let steps = 12 + i * 4;
            let poses = (0..=steps).map(|k| std::array::from_fn(|n| { let a = 0.3 * ((k + n) as f32 * 0.4).sin(); [a, 0.0, 0.0, (1.0 - a * a).sqrt()] })).collect();
            Gesture { seconds: steps as f32 / 8.0, loops: i == 4, sits: i == 2, poses }
        })
        .collect();
    gesture::write(&acts, &[std::array::from_fn(|i| [1, 2, 4, 1, 2, 4, 1, 5][i % 8]); 21], &[[6, 0]; 40])
}

/// Two tones, a loop and a third that varies; everywhere and one room with a map and two sources; two spots of music (format/sounds.md).
fn bank() -> Vec<u8> {
    let mut out = b"SNDS".to_vec();
    words(&mut out, &[2, 3, 6, 1, 1]);
    halves(&mut out, &[2, 2]);
    words(&mut out, &[2]);
    for (flags, pitch) in [(0u8, 0x1000u16), (4, 0x1000), (2, 0x0c00)] {
        halves(&mut out, &[100, 2000]);
        out.extend([255, 128, 51, 13, 0, 16, flags, 0]);
        halves(&mut out, &[0x4000, pitch]);
    }
    for (form, cue, chance, tone, after) in [(0u32, 24u8, 100u8, 0u16, 0u16), (0, 48, 100, 2, 0), (5, 1, 100, 0, 0), (5, 2, 50, 2, 200), (5, 17, 100, 3, 0), (7, 6, 100, 0, 0)] {
        words(&mut out, &[form]);
        out.extend([cue, chance]);
        halves(&mut out, &[tone, after, 0]);
    }
    // Everywhere: one sector of recordings' heads, 128 bytes of data. The room: the same with a map and what is heard by itself.
    let mut map = vec![];
    [0.0f32, 0.0, 0.0, -256.0, -256.0].iter().for_each(|v| map.extend(v.to_le_bytes()));
    words(&mut map, &[2, 4, 4, 3, 64.0f32.to_bits(), 0, 0, 1 << 4 | 5, 1 << 22 | 2]);
    map.extend([0x21; 8]);
    words(&mut out, &[1, 1, 2, 0, 128, 0, 0, 0]);
    words(&mut out, &[3, 1, 2, map.len() as u32, 128, 2, 0, 0]);
    for (reach, place) in [(0.0f32, 0u16), (300.0, 0)] {
        [0.0, 0.0, 0.0, reach, 0.6, 0.3].iter().for_each(|v: &f32| out.extend(v.to_le_bytes()));
        halves(&mut out, &[place, 0, 1, 0, 1, 1]);
    }
    for (tunes, fights) in [([0u16, 1, 0xffff], 0u8), ([1, 0xffff, 0], 1)] {
        halves(&mut out, &tunes);
        out.extend([10, fights]);
    }
    words(&mut out, &[1, 2, 3, 2]);
    out.resize(SECTOR, 0);
    let part = |tones: [u32; 2], more: &[u8]| {
        let (mut head, mut data) = (vec![], vec![0u8; 128]);
        for (i, tone) in tones.into_iter().enumerate() {
            words(&mut head, &[tone, 11025, 64 * i as u32, 64]);
            (0..4).for_each(|b| data[64 * i + 16 * b + 1] = u8::from(b == 3) | if tone == 1 { 2 | u8::from(b == 0) << 2 } else { 0 });
        }
        head.extend(more);
        head.resize(SECTOR, 0);
        data.resize(SECTOR, 0);
        [head, data].concat()
    };
    let mut own = map;
    for (tone, chance, flags) in [(1u16, 0u8, 1u8), (2, 30, 2)] {
        [40.0f32, 20.0, 60.0].iter().for_each(|v| own.extend(v.to_le_bytes()));
        halves(&mut own, &[tone]);
        own.extend([chance, flags]);
        words(&mut own, &[0]);
    }
    out.extend(part([0, 2], &[]));
    out.extend(part([1, 2], &own));
    out
}

fn main() {
    let folder = std::path::PathBuf::from(std::env::args().nth(1).expect("seeds <folder>"));
    std::fs::create_dir_all(&folder).unwrap();
    let write = |name: &str, data: Vec<u8>| std::fs::write(folder.join(name), data).unwrap();
    let mut t = tale::make();
    t.rooms.iter().enumerate().for_each(|(i, r)| write(&format!("ROOM{i:02}.DAT"), r.write()));
    write("LAND.DAT", squares::land(&t.rooms[1], true));
    kilnlight::extra(&t).into_iter().for_each(|f| write(&f.name, f.data));
    write("AIMED.DAT", [t.story.bytes(), kilnlight::aim::table().bytes()].concat());
    // Acts are only seen where lines have recordings; this is the same tale with such.
    t.story.voiced = (0..t.story.responses.len()).map(|i| story::Voiced { voice: 0, zero: 0, clip: i as u32, seconds: 2.0 }).collect();
    t.story.responses.iter_mut().enumerate().for_each(|(i, r)| (r.first_voice, r.voices) = (i as u16, 1));
    write("VOICED.DAT", t.story.bytes());
    write("ACTS.DAT", acts());
    write("STYLE.DAT", roomtool::style::ours().write().unwrap());
    write("MODELS.DAT", roomtool::figures::build());
    write("BANK.DAT", bank());
    let clips: Vec<_> = (1..4).map(|i| { let s = babble::line(i as f32, i).at_rate(16000); clip::Clip::pack(&s, &s.mouth()).unwrap() }).collect();
    write("SPEECH.DAT", clip::build(&clips));
}
