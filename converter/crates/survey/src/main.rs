//! `survey --game <install dir> [--out <dir>] [--dlc] [--whole | --acts | --rules VCG,VMS16,@GS]`
//!
//! Reads the game's files and writes per-cell costs. It never writes to the game folder. The
//! reports name the game's records and files, so they stay on this machine (the folder `reports`
//! is ignored by git).

mod acts;
mod budget;
mod model;
mod whole;

use gamedata::{Game, Places, Thing};
use model::ModelCost;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::error::Error;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

struct Args {
    game: PathBuf,
    out: PathBuf,
    dlc: bool,
    /// Speech, music and records instead of the places; or the rules of some quests and cells.
    whole: bool,
    /// What people do while they talk in the opening.
    acts: bool,
    parts: Vec<String>,
}

fn args() -> Result<Args, String> {
    let (mut game, mut out, mut dlc, mut whole, mut acts, mut parts) = (None, PathBuf::from("reports"), false, false, false, vec![]);
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        let mut value = || it.next().ok_or(format!("{a} needs a value"));
        match a.as_str() {
            "--game" => game = Some(PathBuf::from(value()?)),
            "--out" => out = PathBuf::from(value()?),
            "--dlc" => dlc = true,
            "--whole" => whole = true,
            "--acts" => acts = true,
            "--rules" => parts = value()?.split(',').map(str::to_string).collect(),
            _ => return Err(format!("unknown argument {a}")),
        }
    }
    Ok(Args { game: game.ok_or("usage: survey --game <install dir> [--out <dir>] [--dlc] [--whole | --acts | --rules <names>]")?, out, dlc, whole, acts, parts })
}

#[derive(Default)]
struct CellCost {
    form_id: u32,
    edid: String,
    interior: bool,
    place: String,
    objects: u64,
    actors: u64,
    doors: u64,
    lights: u64,
    /// Model path and how often it is placed.
    models: BTreeMap<String, u64>,
}

struct Row<'a> {
    cell: &'a CellCost,
    triangles: u64,
    unique_triangles: u64,
    textures: usize,
    source_texture_bytes: u64,
    ps2_texture_bytes: u64,
    missing: usize,
    fits: bool,
}

fn main() {
    if let Err(e) = run() {
        eprintln!("error: {e}");
        std::process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn Error>> {
    let args = args()?;
    // Refuse to write inside the install, however the two paths are spelled.
    std::fs::create_dir_all(&args.out)?;
    if args.out.canonicalize()?.starts_with(args.game.canonicalize()?) {
        return Err("--out must be outside the game folder".into());
    }

    let game = if args.dlc { Game::open(&args.game)? } else { Game::open_base(&args.game)? };
    eprintln!("plugins: {}", game.plugins().join(", "));
    for line in game.skipped() {
        eprintln!("archive skipped: {line}");
    }

    if args.acts {
        return acts::run(&game);
    }
    if args.whole || !args.parts.is_empty() {
        return whole::run(&game, &args.parts);
    }

    let cells = read_cells(&game.places()?);
    let paths: BTreeSet<&str> = cells.iter().flat_map(|c| c.models.keys().map(String::as_str)).collect();
    eprintln!("{} cells, {} different models", cells.len(), paths.len());

    let measured: Vec<(&str, Result<ModelCost, String>)> = paths
        .into_par_iter()
        .map(|p| {
            let cost = match p {
                _ if !game.exists(p) => Err("not in the archives".to_string()),
                _ if p.ends_with(".spt") => Err("SpeedTree model, not measured".to_string()),
                _ => game.model(p).map(|m| ModelCost::new(&m)),
            };
            (p, cost)
        })
        .collect();
    let mut models: HashMap<&str, ModelCost> = HashMap::new();
    let mut problems = String::from("path,problem\n");
    for (p, cost) in measured {
        match cost {
            Ok(c) => {
                models.insert(p, c);
            }
            Err(e) => writeln!(problems, "{},{}", csv(p), csv(&e))?,
        }
    }

    let texture_paths: BTreeSet<&str> = models.values().flat_map(|m| m.textures.iter().map(String::as_str)).collect();
    // (bytes as shipped, bytes after conversion)
    let textures: HashMap<&str, (u64, u64)> = texture_paths
        .par_iter()
        .filter_map(|&p| {
            let bytes = game.bytes(p).ok()?;
            let (width, height) = gamedata::picture_size(&bytes)?;
            Some((p, (bytes.len() as u64, budget::texture_bytes(width, height))))
        })
        .collect();
    for p in texture_paths.iter().filter(|p| !textures.contains_key(*p)) {
        writeln!(problems, "{},texture missing or unreadable", csv(p))?;
    }

    let mut rows: Vec<Row> = cells.iter().map(|c| cost(c, &models, &textures)).collect();
    rows.sort_by_key(|r| (!r.cell.interior, r.triangles, r.cell.form_id));
    write_reports(&args.out, &rows, &problems)?;
    summarize(&rows, &models, &textures, problems.lines().count() - 1);
    println!("\nreports written to {}", args.out.display());
    Ok(())
}

fn read_cells(places: &Places) -> Vec<CellCost> {
    let bases: std::sync::Mutex<HashMap<u32, Option<Thing>>> = Default::default();
    places
        .cells()
        .into_par_iter()
        .map(|cell| {
            let mut c = CellCost {
                form_id: cell.id,
                edid: cell.editor_name.unwrap_or_default(),
                interior: cell.interior,
                place: match cell.grid {
                    Some((x, y)) if !cell.interior => format!("{} {x} {y}", cell.world.unwrap_or_default()),
                    _ => cell.name.unwrap_or_default(),
                },
                ..Default::default()
            };
            for p in places.placed(cell.id).iter().filter(|p| !p.off) {
                if &p.kind != b"REFR" {
                    c.actors += u64::from(matches!(&p.kind, b"ACHR" | b"ACRE"));
                    continue;
                }
                let Some(base) = p.base.filter(|_| p.drawn) else { continue };
                let known = bases.lock().unwrap().get(&base).cloned();
                let found = known.unwrap_or_else(|| {
                    let b = places.thing(base);
                    bases.lock().unwrap().insert(base, b.clone());
                    b
                });
                let Some(thing) = found else { continue };
                c.doors += u64::from(&thing.kind == b"DOOR");
                c.lights += u64::from(&thing.kind == b"LIGH");
                if let Some(model) = thing.model {
                    c.objects += 1;
                    *c.models.entry(model).or_default() += 1;
                }
            }
            c
        })
        .collect()
}

fn cost<'a>(cell: &'a CellCost, models: &HashMap<&str, ModelCost>, textures: &HashMap<&str, (u64, u64)>) -> Row<'a> {
    let (mut triangles, mut unique_triangles, mut missing) = (0, 0, 0);
    let mut used = BTreeSet::new();
    for (path, count) in &cell.models {
        match models.get(path.as_str()) {
            Some(m) => {
                triangles += m.triangles * count;
                unique_triangles += m.triangles;
                used.extend(m.textures.iter().map(String::as_str));
            }
            None => missing += 1,
        }
    }
    let sizes = used.iter().filter_map(|t| textures.get(t));
    let (source, ps2) = sizes.fold((0, 0), |a, s| (a.0 + s.0, a.1 + s.1));
    Row {
        cell,
        triangles,
        unique_triangles,
        textures: used.len(),
        source_texture_bytes: source,
        ps2_texture_bytes: ps2,
        missing,
        fits: missing == 0 && budget::fits(triangles, unique_triangles, ps2),
    }
}

fn csv(s: &str) -> String {
    if s.contains([',', '"', '\n']) {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

fn write_reports(out: &Path, rows: &[Row], problems: &str) -> Result<(), Box<dyn Error>> {
    let mut t = String::from(
        "form_id,edid,place,interior,objects,actors,doors,lights,models,triangles,unique_triangles,textures,source_texture_bytes,ps2_texture_bytes,unmeasured_models,fits\n",
    );
    for r in rows {
        let c = r.cell;
        writeln!(
            t,
            "{:08X},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}",
            c.form_id, csv(&c.edid), csv(&c.place), c.interior, c.objects, c.actors, c.doors, c.lights, c.models.len(),
            r.triangles, r.unique_triangles, r.textures, r.source_texture_bytes, r.ps2_texture_bytes, r.missing, r.fits
        )?;
    }
    std::fs::write(out.join("cells.csv"), t)?;
    std::fs::write(out.join("problems.csv"), problems)?;
    Ok(())
}

fn percentile(sorted: &[u64], p: usize) -> u64 {
    sorted.get((sorted.len().saturating_sub(1)) * p / 100).copied().unwrap_or(0)
}

fn summarize(rows: &[Row], models: &HashMap<&str, ModelCost>, textures: &HashMap<&str, (u64, u64)>, problems: usize) {
    println!("models measured: {}, textures: {}, problems: {problems}", models.len(), textures.len());
    for (label, interior) in [("interiors", true), ("exterior cells", false)] {
        let set: Vec<&Row> = rows.iter().filter(|r| r.cell.interior == interior && r.cell.objects > 0).collect();
        println!("\n{label} with objects: {} (fit the budget: {})", set.len(), set.iter().filter(|r| r.fits).count());
        let line = |name: &str, f: &dyn Fn(&Row) -> u64| {
            let mut v: Vec<u64> = set.iter().map(|r| f(r)).collect();
            v.sort_unstable();
            println!("  {name:<22} p10 {:>9}  p50 {:>9}  p90 {:>9}  max {:>9}", percentile(&v, 10), percentile(&v, 50), percentile(&v, 90), percentile(&v, 100));
        };
        line("triangles", &|r| r.triangles);
        line("unique triangles", &|r| r.unique_triangles);
        line("objects", &|r| r.cell.objects);
        line("textures", &|r| r.textures as u64);
        line("textures shipped KiB", &|r| r.source_texture_bytes / 1024);
        line("textures PS2 KiB", &|r| r.ps2_texture_bytes / 1024);
    }
    println!("\nfirst-room candidates (interior, fits, has a door, 40+ objects):");
    for r in rows.iter().filter(|r| r.cell.interior && r.fits && r.cell.doors > 0 && r.cell.objects >= 40).take(20) {
        println!(
            "  {:08X} {:<34} {:>4} objects {:>6} tris {:>3} textures {:>5} KiB",
            r.cell.form_id, r.cell.edid, r.cell.objects, r.triangles, r.textures, r.ps2_texture_bytes / 1024
        );
    }
}
