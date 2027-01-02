//! PC visual check for the room face upgrade: renders 5 room actors (before | after | after mouth-open+blink | orig)
//! through the REAL C++ `core_actor_*` path (`preview::Loaded::alone()`).

use actor::preview::{full, Loaded, Moment};
use actor::reduce::Group;
use actor::shape::at;
use actor::{beside_styled, make_person_styled, Options, Style};
use gamedata::{Game, Grade};
use roomtool::preview::{Camera, HEIGHT, WIDTH};
use std::fs::File;
use std::io::BufWriter;
use std::path::Path;

const CASES: [(&str, usize); 5] = [
    ("00104C0C", 1620),
    ("00104C67", 1618),
    ("00104E84", 1618),
    ("00104C7F", 1619),
    ("00153157", 989),
];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let game = Game::open(Path::new(&args[0]))?;
    let out_png = Path::new(&args[1]);
    let people = game.people()?;
    let style = Style { split_sheet: Some(([256, 256], [256, 256])), baked_light: true, shared_head: true, ..Style::default() };

    let cw = 240usize;
    let ch = 260usize;
    let cols = 4; // before | after | after(open+blink) | orig
    let mut canvas = vec![24u8; cols * cw * CASES.len() * ch * 3];
    let blit = |dst: &mut [u8], col: usize, row: usize, src: &[u8]| {
        let cx = (WIDTH - cw) / 2;
        let cy = (HEIGHT - ch) / 2;
        for y in 0..ch {
            let s0 = ((cy + y) * WIDTH + cx) * 3;
            let d0 = ((row * ch + y) * cols * cw + col * cw) * 3;
            dst[d0..d0 + cw * 3].copy_from_slice(&src[s0..s0 + cw * 3]);
        }
    };

    for (row, &(id, tris)) in CASES.iter().enumerate() {
        let who = people.who(id)?;
        let opts = Options { triangles: tris, sheet: [256, 256], colors: Grade::NONE.by, ..Options::default() };
        let (a_old, _, m0, art0) = beside_styled(&game, &who, &opts, &Style::default())?;
        let (a_new, _) = make_person_styled(&game, &who, &opts, &style)?;
        let f_old = a_old.write()?;
        let f_new = a_new.write()?;
        let l_old = Loaded::new(&a_old, &f_old)?;
        let l_new = Loaded::new(&a_new, &f_new)?;
        let eye_z: Vec<f32> = m0.full.vertices.iter().filter(|v| v.group == Group::Eye).map(|v| at(&v.holds, &m0.still)[2]).collect();
        let head_z = if !eye_z.is_empty() { eye_z.iter().sum::<f32>() / eye_z.len() as f32 - 2.0 } else { 114.0 };
        let cam = Camera { eye: [28.0, 0.0, head_z], yaw: std::f32::consts::PI, pitch: 0.0 };
        let still_m = Moment { animation: 0, seconds: 0.0, towards: None, face: [0.0, 0.0] };
        let talk_m = Moment { animation: 0, seconds: 0.0, towards: None, face: [1.0, 1.0] };
        blit(&mut canvas, 0, row, &l_old.alone(&still_m, &cam));
        blit(&mut canvas, 1, row, &l_new.alone(&still_m, &cam));
        blit(&mut canvas, 2, row, &l_new.alone(&talk_m, &cam));
        blit(&mut canvas, 3, row, &full(&m0.full, &art0, &m0.still, &m0.bind, &cam));
        println!("{id}: old={}B ({}T {}P) -> new={}B ({}T {}P tex={})", f_old.len(), a_old.triangles.len(), a_old.points.len(), f_new.len(), a_new.triangles.len(), a_new.points.len(), a_new.textures.len());
    }

    let file = File::create(out_png)?;
    let mut enc = png::Encoder::new(BufWriter::new(file), (cols * cw) as u32, (CASES.len() * ch) as u32);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()?.write_image_data(&canvas)?;
    Ok(())
}
