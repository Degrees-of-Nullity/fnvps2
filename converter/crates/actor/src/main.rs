//! `fnvactor --game <dir> --actor <id> --out <file.actor> [--preview <picture.png>]`

use actor::preview::{sheet, Loaded, Moment};
use actor::{make, Actor, Options};
use gamedata::{Game, People};
use std::error::Error;
use std::path::{Path, PathBuf};

const USAGE: &str = "usage: fnvactor --game <dir> --actor <editor id or form id> --out <file.actor> [--preview <picture.png>] [--faces <picture.png>] [--triangles n] [--bones n] [--sheet 256x128] [--crouches] [--layers] [--hands]\n       with --look <race>:<0 man, 1 woman> in place of --actor: the player so, and how near each part is to the game's\n       with --hands: of --look only the arms before the own eyes, a picture for each way to hold a weapon\n       with --list <text>: people and creatures whose editor id contains it\n       with --files <text>: files of the game whose path contains it";

/// By role; from 10 on with a weapon out, by its kind.
const ROLES: [&str; 20] = ["idle", "walk", "run", "aim", "sit", "lie", "strike", "hit", "crouch", "creep", "fists", "a blade", "a long blade", "a pistol", "a rifle", "a repeater", "a heavy gun", "a launcher", "something to throw", "a mine"];

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let (mut game, mut who, mut out, mut picture, mut faces, mut list, mut files, mut options) = (None, vec![], None, None, None, None, None, Options::default());
    let (mut looks, mut hands) = (vec![], false);
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        let mut value = || it.next().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "--game" => game = Some(PathBuf::from(value()?)),
            "--actor" => who.push(value()?),
            "--out" => out = Some(PathBuf::from(value()?)),
            "--preview" => picture = Some(PathBuf::from(value()?)),
            "--faces" => faces = Some(PathBuf::from(value()?)),
            "--look" => looks.push(value()?),
            "--list" => list = Some(value()?),
            "--files" => files = Some(value()?),
            "--triangles" => options.triangles = value()?.parse()?,
            "--bones" => options.bones = value()?.parse()?,
            "--layers" => options.closed = false,
            "--crouches" => options.crouches = true,
            "--hands" => hands = true,
            "--sheet" => {
                let text = value()?;
                let (w, h) = text.split_once('x').ok_or(USAGE)?;
                options.sheet = [w.parse()?, h.parse()?];
            }
            _ => return Err(format!("unknown argument {a}\n{USAGE}").into()),
        }
    }
    let folder = game.ok_or(USAGE)?;
    for path in [&out, &picture, &faces].into_iter().flatten() {
        if inside(path, &folder)? {
            return Err("nothing is written into the game folder".into());
        }
    }
    let game = Game::open(&folder)?;
    let people = game.people()?;
    if let Some(text) = &list {
        people.list(text).iter().for_each(|(id, name, what)| println!("{id:08X} {what} {name}"));
    }
    if let Some(text) = &files {
        game.files(|p| p.contains(text.as_str())).iter().for_each(|f| println!("{f}"));
    }
    for look in &looks {
        let (race, woman) = look.split_once(':').ok_or(USAGE)?;
        let person = gamedata::story::player(&people, u32::from_str_radix(race, 16)?, woman == "1")?;
        let person = if hands { people.hands(&person) } else { person };
        println!("{look}");
        let (actor, notes, fits) = actor::measure(&game, &person, &options)?;
        fits.iter().for_each(|f| println!("  {f}"));
        let folder = out.as_ref().ok_or(USAGE)?;
        let name = look.replace(':', "-");
        let png = picture.as_ref().map(|p| p.join(format!("{name}.png")));
        write((actor, notes), &folder.join(format!("{name}.actor")), png.as_deref(), None, hands)?;
    }
    if who.is_empty() {
        return Ok(());
    }
    let out = out.ok_or(USAGE)?;
    // Several actors: `out` and the picture are folders.
    let many = who.len() > 1;
    for name in &who {
        let (path, picture, faces) = if many {
            let png = |p: &Option<PathBuf>| p.as_ref().map(|p| p.join(format!("{name}.png")));
            (out.join(format!("{name}.actor")), png(&picture), png(&faces))
        } else {
            (out.clone(), picture.clone(), faces.clone())
        };
        println!("{name}");
        match one(&people, name, &options, &path, picture.as_deref(), faces.as_deref()) {
            Ok(()) => {}
            Err(e) if many => println!("  failed: {e}"),
            Err(e) => return Err(e),
        }
    }
    Ok(())
}

fn one(people: &People, name: &str, options: &Options, out: &Path, picture: Option<&Path>, faces: Option<&Path>) -> Result<(), Box<dyn Error>> {
    write(make(people, name, options)?, out, picture, faces, false)
}

fn write((actor, notes): (Actor, Vec<String>), out: &Path, picture: Option<&Path>, faces: Option<&Path>, hands: bool) -> Result<(), Box<dyn Error>> {
    notes.iter().for_each(|n| println!("  {n}"));
    let file = actor.write()?;
    let two = actor.points.iter().filter(|p| p.second.is_some()).count();
    println!("  {} triangles, {} points ({two} on two bones), {} bones, {} poses, {:.1} KiB", actor.triangles.len(), actor.points.len(), actor.bones.len(), actor.animations.iter().map(|a| a.poses.len()).sum::<usize>(), file.len() as f32 / 1024.0);
    println!("  {:.0} units high, reach {:.0}; {}", actor.height, actor.reach, actor.animations.iter().map(|a| format!("{}: {:.0} units a second", ROLES[a.role as usize], speed(a))).collect::<Vec<_>>().join(", "));
    let l = Loaded::new(&actor, &file)?;
    for (i, a) in actor.animations.iter().enumerate() {
        // Over all poses: the lowest point, and how far ahead of its feet the middle of it is.
        let (mut low, mut high, mut ahead) = (f32::MAX, f32::MIN, 0.0);
        for k in 0..a.poses.len() {
            let c = l.corners(&Moment { animation: i, seconds: k as f32 / a.rate, towards: None, face: [0.0; 2] });
            let lowest = c.iter().map(|p| p[2]).fold(f32::MAX, f32::min);
            (low, high) = (low.min(lowest), high.max(lowest));
            ahead += c.iter().map(|p| p[0]).sum::<f32>() / (c.len() * a.poses.len()) as f32;
        }
        println!("  {}: lowest point from {low:.1} to {high:.1}, middle {ahead:.1} ahead", ROLES[a.role as usize]);
    }
    for path in [Some(out), picture, faces].into_iter().flatten() {
        std::fs::create_dir_all(path.parent().unwrap_or(Path::new(".")))?;
    }
    std::fs::write(out, &file)?;
    if let Some(path) = picture {
        if hands { own_eyes(&actor, &l, path)? } else { draw(&actor, &l, path)? }
    }
    if let Some(path) = faces {
        let seen: Option<Vec<_>> = [[0.0; 2], [0.5, 0.0], [1.0, 0.0], [0.0, 1.0]].iter().flat_map(|f| [0.0f32, 0.6, 1.3].map(|yaw| l.face(yaw, 24.0, *f))).collect();
        save(sheet(&seen.ok_or("it has no head")?, 3), path)?;
    }
    Ok(())
}

fn speed(a: &actor::file::Animation) -> f32 {
    a.travel[0].hypot(a.travel[1]) * a.rate / a.poses.len() as f32
}

/// What the owner of the arms sees in each pose.
fn own_eyes(actor: &Actor, l: &Loaded, path: &Path) -> Result<(), Box<dyn Error>> {
    let at = |k: usize| Moment { animation: 0, seconds: k as f32, towards: None, face: [0.0; 2] };
    let eye = roomtool::preview::Camera { eye: [0.0; 3], yaw: 0.0, pitch: 0.0 };
    let pictures: Vec<Vec<u8>> = (0..actor.animations[0].poses.len()).map(|k| l.seen(&at(k), &eye)).collect();
    save(sheet(&pictures, 4), path)
}

/// A row for each animation, at four moments, and one of the front, the side, the face and a blend.
fn draw(actor: &Actor, l: &Loaded, path: &Path) -> Result<(), Box<dyn Error>> {
    let mut pictures = vec![];
    let still = |animation, seconds| Moment { animation, seconds, towards: None, face: [0.0; 2] };
    for (i, a) in actor.animations.iter().enumerate() {
        let length = a.poses.len() as f32 / a.rate;
        for k in 0..4 {
            pictures.push(l.draw(&still(i, length * (k as f32 + 0.1) / 4.0), 0.8, 1.0));
        }
    }
    pictures.push(l.draw(&still(0, 0.0), 0.0, 1.0));
    pictures.push(l.draw(&still(0, 0.0), std::f32::consts::PI * 0.5, 1.0));
    pictures.push(l.draw(&still(0, 0.0), std::f32::consts::PI, 1.0));
    pictures.push(l.draw(&still(0, 0.0), 0.5, if actor.bones.iter().any(|b| b.role == 1) { 5.0 } else { 1.8 }));
    let last = actor.animations.len() - 1;
    pictures.push(l.draw(&Moment { animation: 0, seconds: 0.0, towards: Some((last, 0.2, 0.5)), face: [0.0; 2] }, 0.8, 1.0));
    save(sheet(&pictures, 4), path)
}

fn save((rgb, width, height): (Vec<u8>, usize, usize), path: &Path) -> Result<(), Box<dyn Error>> {
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(std::fs::File::create(path)?), width as u32, height as u32);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.write_header()?.write_image_data(&rgb)?;
    Ok(())
}

/// Whether `path`, which need not exist yet, would be in `dir`, however the two are spelled.
fn inside(path: &Path, dir: &Path) -> std::io::Result<bool> {
    let full = std::path::absolute(path)?;
    let there = full.ancestors().find(|p| p.exists()).unwrap_or(&full);
    Ok(there.canonicalize()?.starts_with(dir.canonicalize()?))
}
