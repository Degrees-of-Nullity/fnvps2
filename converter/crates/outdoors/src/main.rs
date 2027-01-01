//! `outdoors --game <dir> --out <dir> <command>`: measures the outdoor world against a PS2, or
//! converts one trial cell. It only reads the install; what it writes describes the game's data and
//! stays on this PC (`build/` is ignored by git).

use outdoors::game::{self, Grid, World};
use outdoors::{against, pieces, report, trial};
use std::collections::HashSet;
use std::error::Error;
use std::path::{Path, PathBuf};

const USAGE: &str = "usage: outdoors --game <dir> --out <dir> [--world WastelandNV] [--area x0,y0,x1,y1] <command>
  worlds    the worldspaces and their numbers of cells
  cells     costs of cells and of 3 x 3 and 5 x 5 of them; writes cells.csv
  views     what is sent from the middle of every cell under several rules; writes views.csv
  buried    how much of the objects lies under the ground
  place <x> <y>  what is sent from one place in each of 8 ways to look
  strips <x> <y>  vertices sent for a triangle if the models around a place were strips
  heavy     the models that keep the most triangles
  sample <n>  converts n places and says how far they are from the original
  land <x> <y> <degrees> <file.dat>
            the cells of --area in squares, each a room, with a start: LANDnn.DAT (format/land.md); writes land.csv.
            --side 2048, --shift 0,0 (of the squares' corners), --textures KiB of graphics memory, --budget 20000 triangles in the heaviest view, --only n (squares nearest to the start),
            --without file: numbers of placed things to leave out, hexadecimal, one a line
  look <file.dat> <out.png> <x,y,degrees,pitch> ...
            pictures from places in the land, each from the piece that one is in there; or in a single room
  against <file.dat> <out.png> <x,y> ...
            how much the pieces look like the game: four looks from each place, drawn from its piece and from the models as they are
  borders <file.dat> <out.png>
            looks from places on every border with the pieces of both sides, and says how many dots change in the moment
            of the exchange, and how far away they are; the picture has the worst views; writes borders.csv
  fades <file.dat> <out.png> [chosen.dat]
            the same for somebody who walks over the borders, picture by picture, as the engine fades from one piece to the next
  things <out.png> <within> <x,y,x,y> ...
            which whole things are there on one side only at the borders so near to these ways; makes their pieces itself, for the land
            of --area; the ten worst as pictures, all in things.csv
  loads <file.dat> <x,y> ...
            triangles that the engine sends of the land alone: on walks over the borders, all over it, and around these places
  sights <file.dat> [every n-th piece] [places by chance, 200]
            what the tables of what can be seen from where save of the triangles, and how many dots they get wrong
  feet <file.dat>
            how far the drawn ground is above or below what carries, at places of the walking maps
  shared map <file.book> [every n-th place]
            design C of docs/map.md over all of --area: bytes on the disc and in memory, things in a look, for --budget triangles
  shared walk <file.book> <how many> <squares a side of a region, ...> <MiB, ...> [soon|lift|both,most|way] ...
            walks over the game's walking maps with a store of that size and a slow drive; 0 squares: everything lies on the disc once, -1: twice;
            what is read next, and whether every long seek costs the most
  shared town <file.dat> <out.png> <x,y> ...
            its lists for these places against the game, like `against`, with as many triangles as the pieces send there; with --budget at most so many
  shared press <old.dat> <new.dat> <x,y> <within>
            its lists for the squares so near to a place as a file of land that the engine can draw already, with what is solid from the old one;
            with --budget and --textures; `fnvpack land` packs it
  trial <x> <y> <degrees> <budget> <file.room>
            one place as a room to look at with `roomtool preview`";

/// Where one can walk in the main worldspace: the limits of its map.
const MAP: (Grid, Grid) = ((-35, -25), (25, 35));

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let (mut game, mut out, mut world, mut area, mut rest) = (None, None, String::from("WastelandNV"), MAP, vec![]);
    let (mut side, mut shift, mut budget, mut textures, mut only, mut without) = (2048.0f32, [0.0f32; 2], 20_000u32, convert::ROOM_TEXTURES >> 10, 0usize, HashSet::new());
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        let mut value = || it.next().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "--game" => game = Some(PathBuf::from(value()?)),
            "--out" => out = Some(PathBuf::from(value()?)),
            "--world" => world = value()?,
            "--area" => {
                let v = value()?.split(',').map(str::parse).collect::<Result<Vec<i32>, _>>()?;
                let [a, b, c, d] = v[..] else { return Err(USAGE.into()) };
                area = ((a, b), (c, d));
            }
            "--side" => side = value()?.parse()?,
            "--shift" => {
                let v = value()?.split(',').map(str::parse).collect::<Result<Vec<f32>, _>>()?;
                shift = v.try_into().map_err(|_| USAGE)?;
            }
            "--textures" => textures = value()?.parse()?,
            "--budget" => budget = value()?.parse()?,
            "--only" => only = value()?.parse()?,
            "--without" => without = std::fs::read_to_string(value()?)?.split_whitespace().map(|n| u32::from_str_radix(n, 16)).collect::<Result<_, _>>()?,
            _ => rest.push(a),
        }
    }
    let (Some(install), Some(out)) = (game, out) else { return Err(USAGE.into()) };
    std::fs::create_dir_all(&out)?;
    if out.canonicalize()?.starts_with(install.canonicalize()?) {
        return Err("--out must be outside the game folder".into());
    }
    let start = std::time::Instant::now();
    let game = gamedata::Game::open(&install)?;
    let places = game.places()?;
    let all = &places;
    let day = |at: [f32; 2]| places.day(&world, at, gamedata::HOUR).unwrap_or_default();
    match rest.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["worlds"] => {
            let mut worlds: Vec<(String, usize)> = places.worlds().into_iter().map(|w| (w.name, w.squares.len())).filter(|w| w.1 > 0).collect();
            worlds.sort_by_key(|w| std::cmp::Reverse(w.1));
            worlds.iter().for_each(|(n, c)| println!("{c:>6} {n}"));
        }
        ["cells"] => report::cells(&places, &world, area, &out)?,
        ["buried"] => report::buried(&places, &world, area)?,
        ["place", x, y] => report::place(&places, &world, x.parse()?, y.parse()?)?,
        ["strips", x, y] => report::strips(&places, &world, x.parse()?, y.parse()?)?,
        ["heavy"] => report::heavy(&places, &world, area)?,
        ["views"] => report::views(&places, &world, area, &out)?,
        ["sample", n] => report::sample(&places, &world, area, n.parse()?)?,
        ["land", x, y, turn, file] => {
            let mut rule = pieces::Rule { texture_bytes: textures << 10, ..pieces::Rule::new(budget) };
            rule.see.day = day([x.parse()?, y.parse()?]);
            let more = rule.see.ground as i32 + 1;
            let world = World::read(&places, &world, (area.0 .0 - more, area.0 .1 - more), (area.1 .0 + more, area.1 .1 + more))?;
            let land = pieces::Land::new(&places, &world, area.0, area.1, rule, without, Default::default());
            eprintln!("{:.1} s to read", start.elapsed().as_secs_f32());
            let cut = pieces::Cut { low: area.0, high: area.1, shift, side, start: ([x.parse()?, y.parse()?], turn.parse::<f32>()?.to_radians()), only };
            let lines = std::sync::Mutex::new(vec![String::from("x,y,seconds,kib,triangles,batches,pixels,sent,sent_batches,textures,gs_kib,solids")]);
            pieces::write(&land, &cut, &out.join(file), |l| lines.lock().unwrap().push(l))?;
            std::fs::write(out.join("land.csv"), lines.into_inner()?.join("\n"))?;
        }
        ["things", picture, within, ref ways @ ..] => {
            let ways = ways.iter().map(|w| { let v = w.split(',').map(str::parse).collect::<Result<Vec<f32>, _>>()?; let [a, b, c, d] = v[..] else { return Err(USAGE.into()) }; Ok([[a, b], [c, d]]) }).collect::<Result<Vec<_>, Box<dyn Error>>>()?;
            let from = ways.first().ok_or(USAGE)?[0];
            let mut rule = pieces::Rule { texture_bytes: textures << 10, ..pieces::Rule::new(budget) };
            rule.see.day = day(from);
            let more = rule.see.ground as i32 + 1;
            let world = World::read(&places, &world, (area.0 .0 - more, area.0 .1 - more), (area.1 .0 + more, area.1 .1 + more))?;
            let land = pieces::Land::new(&places, &world, area.0, area.1, rule, without, Default::default());
            eprintln!("{:.1} s to read", start.elapsed().as_secs_f32());
            let cut = pieces::Cut { low: area.0, high: area.1, shift, side, start: (from, 0.0), only };
            outdoors::appear::things(&land, &cut, &ways, within.parse()?, &out.join("spent.csv"), &out.join("things.csv"), Path::new(picture))?;
        }
        ["look", file, picture, ref places @ ..] => {
            // Or a single room, to compare with.
            let whole = room::Room::read(&std::fs::read(file)?).ok().map(|r| (r, [0.0; 3]));
            let land = if whole.is_none() { Some(pieces::Pieces::read(Path::new(file))?) } else { None };
            let mut all = vec![];
            for p in places {
                let v = p.split(',').map(str::parse).collect::<Result<Vec<f32>, _>>()?;
                let [x, y, turn, pitch] = v[..] else { return Err(USAGE.into()) };
                let piece = whole.as_ref().or_else(|| land.as_ref()?.at(x, y)).ok_or("no piece there")?;
                all.push(pieces::look(piece, [x, y, pieces::floor(piece, x, y).ok_or("no floor there")? + 114.0], turn.to_radians(), pitch.to_radians()));
            }
            pieces::save(Path::new(picture), &all, 3)?;
        }
        ["against", file, picture, ref places @ ..] => {
            let at = places.iter().map(|p| p.split_once(',').and_then(|(x, y)| Some([x.parse().ok()?, y.parse().ok()?])).ok_or(USAGE)).collect::<Result<Vec<[f32; 2]>, _>>()?;
            let grids: Vec<_> = at.iter().map(|p| game::grid_of(p[0], p[1])).collect();
            let more = trial::Options::default().ground as i32 + 1;
            let end = |f: fn(i32, i32) -> i32, by: i32| Some((grids.iter().map(|g| g.0).reduce(f)? + by, grids.iter().map(|g| g.1).reduce(f)? + by));
            let (low, high) = end(i32::min, -more).zip(end(i32::max, more)).ok_or(USAGE)?;
            let read = World::read(all, &world, low, high)?;
            against::against(&game, &read, &day(at[0]), &pieces::Pieces::read(Path::new(file))?, &at, Path::new(picture), Path::new(picture).parent())?;
        }
        ["borders", file, picture] => pieces::borders(&pieces::Pieces::read(Path::new(file))?, Path::new(picture), &out.join("borders.csv"))?,
        ["fades", file, picture, ref chosen @ ..] => {
            let chosen = chosen.first().map(|f| pieces::Pieces::read(Path::new(f))).transpose()?;
            pieces::fades(&pieces::Pieces::read(Path::new(file))?, Path::new(picture), chosen.as_ref())?;
        }
        ["loads", file, ref places @ ..] => {
            let places = places.iter().map(|p| p.split_once(',').and_then(|(x, y)| Some([x.parse().ok()?, y.parse().ok()?])).ok_or(USAGE)).collect::<Result<Vec<_>, _>>()?;
            pieces::loads(&pieces::Pieces::read(Path::new(file))?, &places);
        }
        ["sights", file, ref numbers @ ..] => {
            let number = |i: usize, or: usize| numbers.get(i).map_or(Ok(or), |v| v.parse());
            let read = World::read(&places, &world, area.0, area.1)?;
            let floor = places.floors(&[read.cells.values().map(|c| c.id).collect()]).remove(0);
            let known = pieces::on_map(&floor.points, floor.triangles.iter().map(|t| t.corners));
            outdoors::sight::report(&pieces::Pieces::read(Path::new(file))?, &known, number(0, 1)?.max(1), number(1, 200)?);
        }
        ["feet", file] => {
            let read = World::read(&places, &world, area.0, area.1)?;
            let floor = places.floors(&[read.cells.values().map(|c| c.id).collect()]).remove(0);
            let at = pieces::on_map(&floor.points, floor.triangles.iter().map(|t| t.corners));
            let (_, off) = pieces::standing(&pieces::Pieces::read(Path::new(file))?, &at);
            off.iter().for_each(|(d, p)| println!("  {d:.0} at {:.0} {:.0} {:.0}", p[0], p[1], p[2]));
        }
        ["shared", "map", file, ref each @ ..] => pieces::shared::map(&places, &world, area, budget as f32, each.first().map_or(Ok(1), |n| n.parse())?, Path::new(file))?,
        ["shared", "walk", file, count, sides, rooms, ref ways @ ..] => {
            let sides = sides.split(',').map(str::parse).collect::<Result<Vec<_>, _>>()?;
            let rooms = rooms.split(',').map(str::parse).collect::<Result<Vec<_>, _>>()?;
            let ways = ways.iter().map(|w| outdoors::walk::way(w)).collect::<Option<Vec<_>>>().ok_or(USAGE)?;
            outdoors::walk::walks(&places, &world, area, Path::new(file), count.parse()?, &sides, &rooms, &if ways.is_empty() { outdoors::walk::way("soon,most").into_iter().collect() } else { ways })?;
        }
        ["shared", "frame", old, new] => std::fs::write(out.join(new), pieces::shared::frame(&std::fs::read(old)?)?)?,
        ["shared", "press", old, new, near, within] => {
            let near = near.split_once(',').ok_or(USAGE)?;
            let (near, within): ([f32; 2], f32) = ([near.0.parse()?, near.1.parse()?], within.parse()?);
            let more = trial::Options::default().ground as i32 + 1;
            let [low, high] = [-1.0, 1.0].map(|s| game::grid_of(near[0] + s * within, near[1] + s * within));
            let read = World::read(all, &world, (low.0 - more, low.1 - more), (high.0 + more, high.1 + more))?;
            pieces::shared::press(all, &read, &day(near), &without, Path::new(old), near, within, budget as f32, textures << 10, &out.join(new))?;
        }
        ["shared", "town", file, picture, ref places @ ..] => {
            let at = places.iter().map(|p| p.split_once(',').and_then(|(x, y)| Some([x.parse().ok()?, y.parse().ok()?])).ok_or(USAGE)).collect::<Result<Vec<[f32; 2]>, _>>()?;
            let grids: Vec<_> = at.iter().map(|p| game::grid_of(p[0], p[1])).collect();
            let more = trial::Options::default().ground as i32 + 1;
            let end = |f: fn(i32, i32) -> i32, by: i32| Some((grids.iter().map(|g| g.0).reduce(f)? + by, grids.iter().map(|g| g.1).reduce(f)? + by));
            let (low, high) = end(i32::min, -more).zip(end(i32::max, more)).ok_or(USAGE)?;
            let read = World::read(all, &world, low, high)?;
            pieces::shared::town(all, &read, &day(at[0]), &without, &pieces::Pieces::read(Path::new(file))?, &at, if budget == 20_000 { 0.0 } else { budget as f32 }, Path::new(picture))?;
        }
        ["trial", x, y, turn, budget, file] => {
            let (x, y): (f32, f32) = (x.parse()?, y.parse()?);
            let o = trial::Options { budget: budget.parse()?, day: day([x, y]), ..Default::default() };
            let (g, reach) = (game::grid_of(x, y), o.ground as i32 + 1);
            let world = World::read(&places, &world, (g.0 - reach, g.1 - reach), (g.0 + reach, g.1 + reach))?;
            let (room, outcome) = trial::build(&game, &world, (x, y), turn.parse::<f32>()?.to_radians(), &o)?;
            outcome.notes.iter().for_each(|n| println!("{n}"));
            std::fs::write(out.join(file), room.write())?;
        }
        _ => return Err(USAGE.into()),
    }
    eprintln!("{:.1} s", start.elapsed().as_secs_f32());
    Ok(())
}
