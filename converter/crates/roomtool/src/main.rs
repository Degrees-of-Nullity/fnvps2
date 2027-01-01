//! Makes and previews PS2 room files. `roomtool` alone lists the commands.

use roomtool::{disc, pottery, preview, trial};

use room::Room;
use std::error::Error;
use std::path::Path;

const USAGE: &str = "usage:
  roomtool test-room <out.room> [detail, 8 by default]
  roomtool disc <out.iso> <engine.elf> <auto|ntsc|pal> [file.room ...] [land.dat] [file.shapes] [speech.dat]
  roomtool swap <old.iso> <out.iso> [BOOT=engine.elf] [NAME.DAT=file ...] [NAME.DAT= ...]
      without rooms: the Kilnlight demo, with its fight; with rooms: only to walk around
  roomtool trial <out.iso> <engine.elf> <file.room> <who and where ...>
      a disc for tests, with people, things and a page of text in the room; each is
      file.actor@x,y,z,degrees[,idle|walk|run|aim|sit|lie] or thing:part@x,y,z
  roomtool info <file.room>
  roomtool preview <file.room> <out.png> [turn in degrees] [pitch in degrees]";

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let a: Vec<&str> = a.iter().map(String::as_str).collect();
    if let Err(e) = run(&a) {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn run(args: &[&str]) -> Result<(), Box<dyn Error>> {
    match args {
        ["test-room", out] => save(Path::new(out), &pottery::build(8)),
        ["test-room", out, detail] => save(Path::new(out), &pottery::build(detail.parse()?)),
        ["disc", out, engine, video, rooms @ ..] => disc(out, engine, video, rooms, vec![]),
        ["swap", old, out, files @ ..] => swap(old, out, files),
        ["trial", out, engine, room, items @ ..] => {
            let items = items.iter().map(|i| i.parse()).collect::<Result<Vec<trial::Item>, _>>()?;
            disc(out, engine, "auto", &[room], vec![iso::File { name: "TRIAL.DAT".into(), data: trial::build(&items, |p| std::fs::read(p))? }])
        }
        ["info", file] => {
            info(&load(file)?);
            Ok(())
        }
        ["preview", file, out, rest @ ..] if rest.len() <= 2 => {
            let angle = |i: usize| rest.get(i).map_or(Ok(0.0), |v| v.parse::<f32>()).map(f32::to_radians);
            let room = load(file)?;
            let cam = preview::Camera { eye: preview::eye(&room), yaw: room.yaw + angle(0)?, pitch: angle(1)? };
            let (rgb, drawn) = preview::draw(&room, &cam);
            let mut e = png::Encoder::new(std::fs::File::create(out)?, preview::WIDTH as u32, preview::HEIGHT as u32);
            e.set_color(png::ColorType::Rgb);
            e.write_header()?.write_image_data(&rgb)?;
            println!("{drawn} of {} triangles on screen", room.triangles());
            Ok(())
        }
        _ => Err(USAGE.into()),
    }
}

/// A file of the land in pieces (format/land.md).
fn is_land(file: &str) -> bool {
    let mut start = [0; 4];
    std::fs::File::open(file).is_ok_and(|mut f| std::io::Read::read_exact(&mut f, &mut start).is_ok()) && start == *b"LAND"
}

fn disc(out: &str, engine: &str, video: &str, rooms: &[&str], more: Vec<iso::File>) -> Result<(), Box<dyn Error>> {
    let video = video.parse().map_err(|_| USAGE)?;
    let mut extra = vec![iso::File { name: "SOUNDS.DAT".into(), data: roomtool::sounds::build() }];
    let (lands, rooms): (Vec<&str>, Vec<&str>) = rooms.iter().partition(|f| is_land(f));
    for (i, land) in lands.iter().enumerate() {
        extra.push(iso::File { name: format!("LAND{i:02}.DAT"), data: std::fs::read(land)? });
    }
    // The shapes of the new land (format/shapes.md).
    let (shapes, rooms): (Vec<&str>, Vec<&str>) = rooms.iter().partition(|f| f.ends_with(".shapes"));
    for file in shapes {
        extra.push(iso::File { name: "TERRAIN.DAT".into(), data: std::fs::read(file)? });
    }
    let rooms = match &rooms[..] {
        [rooms @ .., speech] if speech.ends_with(".dat") => {
            extra.push(iso::File { name: "SPEECH.DAT".into(), data: std::fs::read(speech)? });
            rooms
        }
        rooms => rooms,
    };
    let rooms = rooms.iter().map(|r| load(r)).collect::<Result<Vec<_>, _>>()?;
    extra.extend(more);
    let disc = disc::build(std::fs::read(engine)?, video, &rooms, extra)?;
    println!("{} doors, {} of them lead to rooms on this disc", disc.doors, disc.joined);
    std::fs::write(out, &disc.image)?;
    println!("{out}: {} KiB", disc.image.len() / 1024);
    Ok(())
}

/// A disc again with other files: `NAME=path` puts one in or in the place of the old one, `BOOT=path` another engine, `NAME=` leaves one out.
fn swap(old: &str, out: &str, files: &[&str]) -> Result<(), Box<dyn Error>> {
    let (_, mut all) = iso::read_streaming(&mut std::fs::File::open(old)?)?;
    for f in files {
        let (name, path) = f.split_once('=').ok_or(USAGE)?;
        let name = if name == "BOOT" { disc::BOOT } else { name };
        let at = all.iter().position(|f| f.name == name);
        match (path, at) {
            ("", Some(i)) => drop(all.remove(i)),
            ("", None) => return Err(format!("{old} has no {name}").into()),
            (_, Some(i)) => all[i].data = std::fs::read(path)?,
            (_, None) => all.push(iso::File { name: name.into(), data: std::fs::read(path)? }),
        }
    }
    all.retain(|f| f.name != "SYSTEM.CNF"); // made anew
    let boot = all.iter().position(|f| f.name == disc::BOOT).ok_or("no engine on this disc")?;
    let engine = all.remove(boot).data;
    std::fs::write(out, iso::ps2_disc(disc::VOLUME, disc::BOOT, engine, all)?)?;
    Ok(())
}

fn load(path: &str) -> Result<Room, Box<dyn Error>> {
    Ok(Room::read(&std::fs::read(path)?)?)
}

fn save(path: &Path, room: &Room) -> Result<(), Box<dyn Error>> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::write(path, room.write())?;
    info(room);
    Ok(())
}

fn info(r: &Room) {
    println!(
        "{} triangles, {} batches, {} textures ({} KiB on the GS), file {} KiB",
        r.triangles(), r.batches.len(), r.textures.len(), r.texture_bytes() / 1024, r.write().len() / 1024
    );
}
