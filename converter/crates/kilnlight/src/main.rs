//! Makes the disc of Kilnlight, or its files one by one, to look at.

use actor::preview::{sheet, Loaded, Moment};
use std::error::Error;

const USAGE: &str = "kilnlight <out.iso> <engine.elf> [auto|ntsc|pal]\nkilnlight files <folder>";

fn main() -> Result<(), Box<dyn Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (out, engine, video) = match &args[..] {
        [what, folder] if what == "files" => {
            let t = kilnlight::tale::make();
            let write = |name: String, data: Vec<u8>| std::fs::write(std::path::Path::new(folder).join(name), data);
            for (i, r) in t.rooms.iter().enumerate() {
                write(format!("ROOM{i:02}.DAT"), r.write())?;
            }
            for f in kilnlight::extra(&t) {
                write(f.name, f.data)?;
            }
            for (name, a) in [("ansa", kilnlight::clay::person(&kilnlight::clay::ANSA)), ("helper", kilnlight::clay::person(&kilnlight::clay::HELPER)), ("cat", kilnlight::clay::cat())] {
                let file = a.write()?;
                let l = Loaded::new(&a, &file)?;
                // A row for each movement, then the front, the back, the side and the face.
                let moment = |animation: usize, part: f32| Moment { animation, face: [0.0; 2], seconds: a.animations[animation].poses.len() as f32 / a.animations[animation].rate * part, towards: None };
                let mut pictures: Vec<Vec<u8>> = (0..a.animations.len()).flat_map(|i| (0..4).map(move |k| (i, k as f32 / 4.0))).map(|(i, part)| l.draw(&moment(i, part), 0.8, 1.0)).collect();
                pictures.extend([(0.0, 1.0), (3.1, 1.0), (1.57, 1.0), (0.4, 4.0)].map(|(yaw, near)| l.draw(&moment(0, 0.0), yaw, near)));
                let (rgb, width, height) = sheet(&pictures, 4);
                let mut png = png::Encoder::new(std::fs::File::create(std::path::Path::new(folder).join(format!("{name}.png")))?, width as u32, height as u32);
                png.set_color(png::ColorType::Rgb);
                png.write_header()?.write_image_data(&rgb)?;
                write(format!("{name}.actor"), file)?;
            }
            return Ok(());
        }
        [out, engine] => (out, engine, "auto"),
        [out, engine, video] => (out, engine, video.as_str()),
        _ => return Err(USAGE.into()),
    };
    let disc = kilnlight::build(std::fs::read(engine)?, video.parse()?)?;
    std::fs::write(out, &disc.image)?;
    println!("{out}: {} KiB", disc.image.len() / 1024);
    Ok(())
}
