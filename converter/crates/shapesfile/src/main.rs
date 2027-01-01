//! `shapesfile`: writes, checks and shows `SHAPES.DAT`.

use outdoors::game::{grid_of, Grid, World, CELL};
use outdoors::pieces::shared::give::Given;
use outdoors::pieces::shared::PLACE;
use shapesfile::area::{self, feet, squares, How, Sizes, AROUND};
use shapesfile::book::{key, region, Book};
use shapesfile::check::{self, Bytes};
use shapesfile::gather::Maker;
use shapesfile::layout::Order;
use shapesfile::show;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::path::{Path, PathBuf};
use std::time::Instant;

const USAGE: &str = "usage: shapesfile [options] <command>
  write <book> <file.dat> <x,y> <within>
            the places whose middle is so near to x,y. <book>: a folder that keeps what each place draws; what it has not yet is found out, which takes
            a third of a second a place and processor
  write <book> <file.dat>
            the places of --area in one file
  write <book> <folder>
            the whole map (or --area) in parts, a file for each region of 32 x 32 places: one index cannot hold it. Parts that are there stay
  check <file.dat> ...
            what the console's own reader says of all of it
  show <file.dat>
            counts, sizes, the largest of each kind, what copies and whole sectors cost
options:
  --game <dir>       the install, only read
  --eyes 5           from how many eyes a place is seen at most
  --budget 19100     triangles in the heaviest look
  --side 64          places along a side of a region with its own copies; 0: all once
  --order quarters   how they lie in a region: coarse: the coarsest first; many: by how many places need them; quarters: what several quarters of the
                     region need first; 0.5: what half of the places need first, then as somebody comes to it
  --not-tight        keeps the groups of the shapes as they are
  --between 29000    what the places on both sides of one have, it has too, up to so many triangles in a look; 0: not
  --copies MiB       what all copies together may take
  --without file     numbers of placed things to leave out, hexadecimal, one a line
  --loose file       the same of those that can be taken, first in each line: close by they are always listed
  --start x,y        where the file begins, and whose weather it has; without it the middle
  --places file      also writes where one can stand in each place of the file: x y z, one a line
  --world, --area    as `outdoors` has them";

/// Where one can walk in the main worldspace: the limits of its map.
const MAP: (Grid, Grid) = ((-35, -25), (25, 35));

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

struct Options {
    game: Option<PathBuf>,
    world: String,
    area: (Grid, Grid),
    how: How,
    without: BTreeSet<u32>,
    loose: BTreeSet<u32>,
    start: Option<[f32; 2]>,
    places: Option<PathBuf>,
}

fn run() -> Result<(), Box<dyn Error>> {
    let mut o = Options { game: None, world: "WastelandNV".into(), area: MAP, how: How::default(), without: BTreeSet::new(), loose: BTreeSet::new(), start: None, places: None };
    let mut rest = vec![];
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        let mut value = || it.next().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "--game" => o.game = Some(value()?.into()),
            "--world" => o.world = value()?,
            "--area" => {
                let v = value()?.split(',').map(str::parse).collect::<Result<Vec<i32>, _>>()?;
                let [a, b, c, d] = v[..] else { return Err(USAGE.into()) };
                o.area = ((a, b), (c, d));
            }
            "--start" => {
                let v = value()?;
                let (x, y) = v.split_once(',').ok_or(USAGE)?;
                o.start = Some([x.parse()?, y.parse()?]);
            }
            "--places" => o.places = Some(value()?.into()),
            "--eyes" => o.how.eyes = value()?.parse()?,
            "--budget" => o.how.budget = value()?.parse()?,
            "--side" => o.how.side = value()?.parse()?,
            "--copies" => o.how.most = value()?.parse::<u64>()? << 20,
            "--order" => o.how.order = match value()?.as_str() {
                "coarse" => None,
                "many" => Some(Order::Many),
                "quarters" => Some(Order::Quarters),
                share => Some(Order::Common(share.parse()?)),
            },
            "--not-tight" => o.how.tight = false,
            "--between" => o.how.between = value()?.parse().map_err(|_| "--between wants a number")?,
            "--loose" => o.loose = std::fs::read_to_string(value()?)?.lines().filter_map(|l| l.split_whitespace().next()).map(|n| u32::from_str_radix(n, 16)).collect::<Result<_, _>>()?,
            "--without" => o.without = std::fs::read_to_string(value()?)?.split_whitespace().map(|n| u32::from_str_radix(n, 16)).collect::<Result<_, _>>()?,
            _ => rest.push(a),
        }
    }
    match rest.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["write", book, file, near, within] => {
            let (x, y) = near.split_once(',').ok_or(USAGE)?;
            write_near(&o, Path::new(book), Path::new(file), [x.parse()?, y.parse()?], within.parse()?)
        }
        ["write", book, file] if file.to_ascii_lowercase().ends_with(".dat") => write_area(&o, Path::new(book), Path::new(file)),
        ["write", book, folder] => write_all(&o, Path::new(book), Path::new(folder)),
        ["check", ref files @ ..] if !files.is_empty() => {
            for f in files {
                let begun = Instant::now();
                check::whole(&Bytes::read(Path::new(f))?).map_err(|e| format!("{f}: {e}"))?;
                println!("{f}: the reader takes all of it ({:.1} s)", begun.elapsed().as_secs_f32());
            }
            Ok(())
        }
        ["show", file] => {
            print!("{}", show::show(&Bytes::read(Path::new(file))?)?);
            Ok(())
        }
        _ => Err(USAGE.into()),
    }
}

fn middle(q: (i32, i32)) -> [f32; 2] {
    [q.0, q.1].map(|v| (v as f32 + 0.5) * PLACE)
}

/// Reads the world around these cells, and does something with it.
fn with<T>(o: &Options, (low, high): (Grid, Grid), near: [f32; 2], work: impl FnOnce(&World, &Given, &Maker) -> Result<T, Box<dyn Error>>) -> Result<T, Box<dyn Error>> {
    let begun = Instant::now();
    let install = o.game.as_ref().ok_or("--game says where the install is")?;
    let game = gamedata::Game::open_base(install)?;
    let places = game.places()?;
    let world = World::read(&places, &o.world, (low.0 - AROUND, low.1 - AROUND), (high.0 + AROUND, high.1 + AROUND))?;
    let day = places.day(&o.world, near, gamedata::HOUR).unwrap_or_default();
    eprintln!("{:.0} s: the world is read", begun.elapsed().as_secs_f32());
    let given = Given::kept(&places, &world, &day, (&o.without.iter().copied().collect(), &o.loose.iter().copied().collect()), (low, high), false, &|_, _| ());
    given.says().iter().for_each(|l| eprintln!("{l}"));
    eprintln!("{:.0} s: {} models, {} pictures; {} merged tiles lie where another one is", begun.elapsed().as_secs_f32(), given.models(), given.pictures(), given.lost_tiles());
    work(&world, &given, &Maker::new(&given, &world, &day))
}

/// Writes one file, and says what was found.
fn one(o: &Options, maker: &Maker, book: &Book, squares: &[(i32, i32)], start: [f32; 3], file: &Path) -> Result<(), Box<dyn Error>> {
    let mut s = Sizes::default();
    area::one(maker, book, squares, start, file, &o.how, &mut s, &|_, _| ())?;
    say(o, file, &s)
}

fn say(o: &Options, file: &Path, s: &Sizes) -> Result<(), Box<dyn Error>> {
    s.notes.iter().for_each(|l| eprintln!("{l}"));
    if let Some(p) = &o.places {
        std::fs::write(p, s.feet.iter().map(|f| format!("{:.1} {:.1} {:.1}\n", f[0], f[1], f[2])).collect::<String>())?;
    }
    println!("{}: {} places, the heaviest look {} triangles; {} bytes, of them {} of index, {} units, {} copies; the reader takes all of it", file.display(), s.places, s.heaviest, s.bytes, s.index, s.units, s.copies);
    Ok(())
}

fn write_near(o: &Options, dir: &Path, file: &Path, near: [f32; 2], within: f32) -> Result<(), Box<dyn Error>> {
    let area = (grid_of(near[0] - within, near[1] - within), grid_of(near[0] + within, near[1] + within));
    let book = Book { dir: dir.into(), eyes: o.how.eyes, budget: o.how.budget, key: key(&o.without, &o.loose) };
    with(o, area, near, |world, _, maker| {
        let of: Vec<_> = squares(world, area).into_iter().filter(|q| { let m = middle(*q); (m[0] - near[0]).hypot(m[1] - near[1]) < within }).collect();
        one(o, maker, &book, &of, feet(world, near)?, file)
    })
}

fn write_area(o: &Options, dir: &Path, file: &Path) -> Result<(), Box<dyn Error>> {
    let game = gamedata::Game::open_base(o.game.as_ref().ok_or("--game says where the install is")?)?;
    let last = std::sync::atomic::AtomicUsize::new(0);
    let far = |done: usize, of: usize| if last.fetch_max(done * 20 / of, std::sync::atomic::Ordering::Relaxed) < done * 20 / of { eprintln!("{} %", done * 100 / of) };
    let asked = area::Asked { world: &o.world, area: o.area, start: centre(o), without: &o.without, loose: &o.loose, how: o.how };
    say(o, file, &area::write(&game, &asked, dir, file, &far)?)
}

fn centre(o: &Options) -> [f32; 2] {
    o.start.unwrap_or([o.area.0 .0 + o.area.1 .0, o.area.0 .1 + o.area.1 .1].map(|v| (v + 1) as f32 * CELL / 2.0))
}

fn write_all(o: &Options, dir: &Path, folder: &Path) -> Result<(), Box<dyn Error>> {
    std::fs::create_dir_all(folder)?;
    let book = Book { dir: dir.into(), eyes: o.how.eyes, budget: o.how.budget, key: key(&o.without, &o.loose) };
    with(o, o.area, centre(o), |world, _, maker| {
        let mut failed = 0;
        let mut regions: BTreeMap<(i32, i32), Vec<(i32, i32)>> = BTreeMap::new();
        for q in squares(world, o.area) {
            regions.entry(region(q)).or_default().push(q);
        }
        for (r, of) in regions {
            let file = folder.join(format!("SHAPES_{}_{}.DAT", r.0, r.1));
            if file.exists() {
                continue;
            }
            // One that cannot be written keeps nobody from the others.
            if let Err(e) = feet(world, middle(of[0])).map_err(Into::into).and_then(|start| one(o, maker, &book, &of, start, &file)) {
                println!("{}: NOT WRITTEN: {e}", file.display());
                failed += 1;
            }
        }
        if failed > 0 { Err(format!("{failed} parts are not written").into()) } else { Ok(()) }
    })
}
