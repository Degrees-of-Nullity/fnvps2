//! Sums over cells, windows of cells and places to look from.

use crate::cost::{measure, texture_bytes, Cost, Costs, ERRORS};
use crate::game::{Grid, World, CELL};
use crate::land::{ground, Ground, STEPS};
use crate::trial::{build, Options, Outcome};
use crate::view::{FOCAL, Load, Rule, Scene, TURNS};
use convert::model;
use gamedata::Places;
use rayon::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::Write as _;
use std::path::Path;

/// Bytes of a triangle: as room files hold them, and packed in strips (16 bytes a point, 1.5 points a triangle).
const BAKED: u64 = 72;
const PACKED: u64 = 24;
/// Positions in `ERRORS` of the levels kept of a model: 2, 8 and 32 units.
const KEPT: [usize; 3] = [2, 4, 6];

fn percentile(sorted: &[u64], p: usize) -> u64 {
    sorted.get(sorted.len().saturating_sub(1) * p / 100).copied().unwrap_or(0)
}

/// Median, 95% and worst, with where the worst is.
fn line(name: &str, values: &[(Grid, u64)]) {
    let mut v: Vec<u64> = values.iter().map(|v| v.1).collect();
    v.sort_unstable();
    let worst = values.iter().max_by_key(|v| v.1).map_or((0, 0), |v| v.0);
    println!("  {name:<38} {:>9} {:>9} {:>9}  at {},{}", percentile(&v, 50), percentile(&v, 95), percentile(&v, 100), worst.0, worst.1);
}

fn grounds(world: &World) -> BTreeMap<Grid, Ground> {
    world.cells.par_iter().filter_map(|(g, c)| Some((*g, ground(c.land.as_ref()?)?))).collect::<Vec<_>>().into_iter().collect()
}

#[derive(Default)]
struct Sum {
    objects: u64,
    triangles: u64,
    at8: u64,
    at32: u64,
    collision: u64,
    solid: u64,
    models: BTreeSet<usize>,
    /// Triangles and packed bytes of the different models.
    unique: u64,
    kept: u64,
    /// Triangles of the cells as seen from 1.5 and from 5 cells away.
    middle: u64,
    distant: u64,
    pictures: usize,
    pictures128: u64,
    pictures64: u64,
    grounds: usize,
}

fn sum(world: &World, costs: &Costs, cells: &[Grid], known: &Sum) -> Sum {
    let mut s = Sum::default();
    let mut grounds = BTreeSet::new();
    for c in cells.iter().filter_map(|g| world.cells.get(g)) {
        for i in &c.items {
            let Some(m) = &costs.models[i.model] else { continue };
            s.objects += 1;
            s.triangles += u64::from(m.triangles[0]);
            s.at8 += u64::from(m.triangles[4]);
            s.at32 += u64::from(m.triangles[6]);
            s.collision += u64::from(m.collision);
            s.solid += u64::from(m.solid);
            s.middle += from_afar(m, i.at.scale, 1.5);
            s.distant += from_afar(m, i.at.scale, 5.0);
            s.models.insert(i.model);
        }
        grounds.extend(c.land.iter().flat_map(|l| l.layers.iter().map(|l| world.grounds[&l.texture].as_str())));
    }
    let files = |m: &BTreeSet<usize>| -> BTreeSet<&str> { m.iter().filter_map(|&m| costs.models[m].as_ref()).flat_map(|m| m.textures.iter().map(String::as_str)).collect() };
    let before = files(&known.models);
    for &m in s.models.difference(&known.models) {
        let Some(m) = &costs.models[m] else { continue };
        s.unique += u64::from(m.triangles[0]);
        s.kept += KEPT.iter().map(|&k| u64::from(m.triangles[k])).sum::<u64>() * PACKED;
    }
    s.grounds = grounds.len();
    let mut pictures = files(&s.models);
    pictures.extend(grounds);
    for size in pictures.difference(&before).filter_map(|p| costs.sizes.get(*p)) {
        s.pictures += 1;
        s.pictures128 += texture_bytes(*size, 128);
        s.pictures64 += texture_bytes(*size, 64);
    }
    s
}

/// Triangles of an object in a pack that is never seen from nearer than `cells`: nothing below 12
/// pixels, a card below 48 (a plant: 160), the rest wrong by at most 8 pixels.
fn from_afar(m: &Cost, scale: f32, cells: f32) -> u64 {
    let far = cells * CELL;
    let size = 2.0 * m.radius * scale * FOCAL / far;
    let level = ERRORS.iter().rposition(|e| *e <= 8.0 * far / FOCAL / scale.max(0.01)).unwrap_or(0);
    match size {
        s if s < 12.0 => 0,
        s if s < if m.plant { 160.0 } else { 48.0 } => u64::from(m.coarse[level].min(2)),
        _ => u64::from(m.coarse[level]),
    }
}

/// How many triangles of the objects lie wholly under the ground, where nobody sees them.
pub fn buried(places: &Places, name: &str, (low, high): (Grid, Grid)) -> Result<(), Box<dyn Error>> {
    let world = World::read(places, name, low, high)?;
    let models: Vec<Option<model::Model>> = world.models.par_iter().map(|p| places.game.model(p).ok().map(|m| model::read(&m))).collect();
    let cells: Vec<(Grid, u64, u64)> = world
        .cells
        .par_iter()
        .map(|(g, c)| {
            let (mut all, mut under) = (0, 0);
            for i in &c.items {
                for p in models[i.model].iter().flat_map(|m| &m.parts) {
                    let low: Vec<bool> = p.positions.iter().map(|&q| i.at.place(q)).map(|q| world.ground(q[0], q[1]).is_some_and(|h| q[2] < h - 2.0)).collect();
                    all += p.triangles.len() as u64;
                    under += p.triangles.iter().filter(|t| t.iter().all(|&i| low[i as usize])).count() as u64;
                }
            }
            (*g, all, under)
        })
        .collect();
    println!("{} % of all triangles are under the ground", cells.iter().map(|c| c.2).sum::<u64>() * 100 / cells.iter().map(|c| c.1).sum::<u64>().max(1));
    line("per cent of a cell's triangles", &cells.iter().filter(|c| c.1 > 0).map(|c| (c.0, c.2 * 100 / c.1)).collect::<Vec<_>>());
    Ok(())
}

fn window(c: Grid, half: i32) -> Vec<Grid> {
    (c.1 - half..=c.1 + half).flat_map(|y| (c.0 - half..=c.0 + half).map(move |x| (x, y))).collect()
}

pub fn cells(places: &Places, name: &str, (low, high): (Grid, Grid), out: &Path) -> Result<(), Box<dyn Error>> {
    let world = World::read(places, name, (low.0 - 3, low.1 - 3), (high.0 + 3, high.1 + 3))?;
    let costs = measure(places.game, &world);
    let grounds = grounds(&world);
    let map: Vec<Grid> = world.cells.keys().copied().filter(|g| (low.0..=high.0).contains(&g.0) && (low.1..=high.1).contains(&g.1)).collect();
    println!("{}: {} cells, {} models ({} unreadable or empty), {} pictures", world.name, map.len(), world.models.len(), costs.failed, costs.sizes.len());
    let bytes: u64 = costs.models.iter().flatten().map(|m| KEPT.iter().map(|&k| u64::from(m.triangles[k])).sum::<u64>() * PACKED).sum();
    println!("all models at three levels {} KiB, all pictures at 128 {} KiB", bytes / 1024, costs.sizes.values().map(|&s| texture_bytes(s, 128)).sum::<u64>() / 1024);

    let mut csv = String::from("x,y,objects,actors,lamps,triangles,triangles_err8,triangles_err32,collision,collision_err8,models,model_triangles,textures,tex128,tex64,ground_textures,ground_layers\n");
    for (n, half) in [(1, 0), (3, 1), (5, 2)] {
        let sums: Vec<(Grid, Sum)> = map.par_iter().map(|&g| (g, sum(&world, &costs, &window(g, half), &Sum::default()))).collect();
        println!("\n{n} x {n} cells{:<29} {:>9} {:>9} {:>9}", "", "median", "95%", "worst");
        let show = |name: &str, f: &dyn Fn(&Sum) -> u64| line(name, &sums.iter().map(|(g, s)| (*g, f(s))).collect::<Vec<_>>());
        show("objects", &|s| s.objects);
        show("triangles", &|s| s.triangles);
        show("triangles, error 8 units", &|s| s.at8);
        show("triangles, error 32 units", &|s| s.at32);
        show("seen from 1.5 cells: triangles", &|s| s.middle);
        show("seen from 5 cells: triangles", &|s| s.distant);
        show("different models", &|s| s.models.len() as u64);
        show("triangles of the different models", &|s| s.unique);
        show("models at 3 levels, packed, KiB", &|s| s.kept / 1024);
        show("objects baked at error 2 to 8, KiB", &|s| s.at8 * BAKED / 1024);
        show("textures", &|s| s.pictures as u64);
        show("textures at 128, KiB", &|s| s.pictures128 / 1024);
        show("textures at 64, KiB", &|s| s.pictures64 / 1024);
        show("collision triangles", &|s| s.collision);
        show("collision triangles, error 8", &|s| s.solid);
        show("ground textures", &|s| s.grounds as u64);
        show("times a model is used, in tenths", &|s| s.objects * 10 / (s.models.len() as u64).max(1));
        if n == 1 {
            for (g, s) in &sums {
                let c = &world.cells[g];
                writeln!(csv, "{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{},{}", g.0, g.1, s.objects, c.actors, c.lamps, s.triangles, s.at8, s.at32, s.collision, s.solid, s.models.len(), s.unique, s.pictures, s.pictures128, s.pictures64, s.grounds, grounds.get(g).map_or(0, |g| g.layers))?;
            }
            line("actors", &map.iter().map(|g| (*g, world.cells[g].actors as u64)).collect::<Vec<_>>());
        } else {
            // One step east: what the new column brings.
            let steps: Vec<(Grid, Sum)> = map
                .par_iter()
                .zip(&sums)
                .map(|(&g, (_, old))| (g, sum(&world, &costs, &(g.1 - half..=g.1 + half).map(|y| (g.0 + half + 1, y)).collect::<Vec<_>>(), old)))
                .collect();
            println!(" one cell further east, {n} new cells:");
            let show = |name: &str, f: &dyn Fn(&Sum) -> u64| line(name, &steps.iter().map(|(g, s)| (*g, f(s))).collect::<Vec<_>>());
            show("objects", &|s| s.objects);
            show("new models at 3 levels, KiB", &|s| s.kept / 1024);
            show("new textures at 128, KiB", &|s| s.pictures128 / 1024);
            show("all of it baked at error 8, KiB", &|s| s.at8 * BAKED / 1024);
        }
    }
    std::fs::write(out.join("cells.csv"), csv)?;

    println!("\nground: largest error of a coarser grid, units{:>12} {:>9} {:>9}", "median", "95%", "worst");
    for (i, s) in STEPS.iter().enumerate().skip(1) {
        let v: Vec<(Grid, u64)> = map
            .iter()
            .filter_map(|g| Some((*g, grounds.get(g)?)))
            .flat_map(|(g, c)| if i < 4 { c.patches.iter().map(|p| (g, p[i] as u64)).collect() } else { vec![(g, c.whole[i - 4] as u64)] })
            .collect();
        line(&format!("points every {} units", s * 128), &v);
    }
    line("most textures in a quadrant", &map.iter().filter_map(|g| Some((*g, grounds.get(g)?.layers as u64))).collect::<Vec<_>>());
    let mixed = grounds.values().fold([0u64; 4], |a, g| std::array::from_fn(|i| a[i] + u64::from(g.mixed[i])));
    println!("  squares showing 1, 2, 3, more textures: {:?} %", mixed.map(|m| m * 100 / mixed.iter().sum::<u64>().max(1)));

    let mut uses = vec![0u64; world.models.len()];
    let mut kinds: BTreeMap<String, (u64, u64)> = BTreeMap::new();
    for i in map.iter().flat_map(|g| &world.cells[g].items) {
        uses[i.model] += 1;
        let k = kinds.entry(String::from_utf8_lossy(&i.kind).into()).or_default();
        k.0 += 1;
        k.1 += costs.models[i.model].as_ref().map_or(0, |m| u64::from(m.triangles[0]));
    }
    let total: u64 = kinds.values().map(|k| k.1).sum();
    println!("\nkind: objects, share of the triangles");
    kinds.iter().for_each(|(k, v)| println!("  {k} {:>7} {:>3} %", v.0, v.1 * 100 / total.max(1)));
    let weight = |m: usize| uses[m] * costs.models[m].as_ref().map_or(0, |c| u64::from(c.triangles[0]));
    let mut order: Vec<usize> = (0..uses.len()).filter(|&m| uses[m] > 0).collect();
    order.sort_by_key(|&m| std::cmp::Reverse(uses[m]));
    let placed: u64 = uses.iter().sum();
    for n in [10, 50, 100, 300, 1000] {
        let of = |f: &dyn Fn(usize) -> u64| order.iter().take(n).map(|&m| f(m)).sum::<u64>();
        println!("  the {n} most used models: {} % of objects, {} % of triangles", of(&|m| uses[m]) * 100 / placed.max(1), of(&weight) * 100 / total.max(1));
    }
    println!("  used once: {} of {} models", order.iter().filter(|&&m| uses[m] == 1).count(), order.len());
    let lods: Vec<(u64, u64)> = order.iter().filter_map(|&m| costs.models[m].as_ref()).filter_map(|c| Some((u64::from(c.own_lod?), u64::from(c.triangles[0])))).collect();
    let mut own: Vec<u64> = lods.iter().map(|l| l.0).collect();
    own.sort_unstable();
    println!("  {} models have the game's own distant version: median {}, 95% {} triangles", lods.len(), percentile(&own, 50), percentile(&own, 95));
    Ok(())
}

/// Errors on the screen tried, in pixels.
const PIXELS: [f32; 13] = [1.0, 1.5, 2.0, 3.0, 4.0, 6.0, 8.0, 12.0, 16.0, 24.0, 32.0, 48.0, 64.0];

pub fn views(places: &Places, name: &str, (low, high): (Grid, Grid), out: &Path) -> Result<(), Box<dyn Error>> {
    const REACH: i32 = 16;
    let world = World::read(places, name, (low.0 - REACH, low.1 - REACH), (high.0 + REACH, high.1 + REACH))?;
    let costs = measure(places.game, &world);
    let grounds = grounds(&world);
    // Two places a cell where one can walk, far enough down the list to lie apart.
    let map: Vec<(Grid, [f32; 3])> = world
        .cells
        .iter()
        .filter(|(g, c)| (low.0..=high.0).contains(&g.0) && (low.1..=high.1).contains(&g.1) && !c.floors.is_empty())
        .flat_map(|(g, c)| [1, 3].map(|k| (*g, c.floors[c.floors.len() * k / 4])))
        .collect();
    println!("{} places in {} cells of {} that one can walk in; for each the heaviest of {TURNS} ways to look", map.len(), map.len() / 2, world.name);
    let rule = |least, card, plant, objects, ground, coarse| Rule { least, card, plant, objects, ground, coarse };
    let mut csv = String::from("x,y,rule,budget,pixels\n");
    for (n, r) in [
        rule(12.0, 0.0, 0.0, 2.0, 4.0, false),
        rule(12.0, 0.0, 0.0, 2.0, 4.0, true),
        rule(12.0, 48.0, 160.0, 2.0, 4.0, true),
        rule(12.0, 48.0, 160.0, 4.0, 10.0, true),
        rule(12.0, 48.0, 160.0, 10.0, 16.0, true),
        rule(16.0, 64.0, 240.0, 10.0, 16.0, true),
    ].into_iter().enumerate() {
        let loads: Vec<(Grid, Vec<[Load; TURNS]>, (u32, u32), (u32, u32))> = map
            .par_iter()
            .map(|&(g, p)| {
                let s = Scene::new(&world, &costs, &grounds, p, r);
                (g, PIXELS.iter().map(|&p| s.loads(p)).collect(), s.textures(128), s.textures(64))
            })
            .collect();
        println!("\n{n}: {r:?}\n{:<40} {:>9} {:>9} {:>9}", "", "median", "95%", "worst");
        line("textures of meshes, 128, 4 bits, KiB", &loads.iter().map(|l| (l.0, u64::from(l.2 .0))).collect::<Vec<_>>());
        line("the same at 64", &loads.iter().map(|l| (l.0, u64::from(l.3 .0))).collect::<Vec<_>>());
        line("pictures for cards, KiB", &loads.iter().map(|l| (l.0, u64::from(l.2 .1))).collect::<Vec<_>>());
        for i in [4, 6, 8] {
            println!(" wrong by {} pixels:", PIXELS[i]);
            let show = |name: &str, f: &dyn Fn(&Load) -> u32| line(name, &loads.iter().map(|l| (l.0, u64::from(l.1[i].iter().map(f).max().unwrap_or(0)))).collect::<Vec<_>>());
            show("triangles together", &|l| l.all());
            show("objects as meshes", &|l| l.objects);
            show("their triangles", &|l| l.triangles);
            for (k, n) in ["  up to 1/4 cell", "  1/4 to 1/2 cell", "  1/2 to 1 cell", "  1 to 2 cells", "  further"].iter().enumerate() {
                show(n, &|l| l.rings[k]);
            }
            show("cards", &|l| l.cards);
            show("triangles of the ground", &|l| l.ground);
        }
        for most in [12_000, 16_000, 20_000] {
            let need: Vec<(Grid, u64)> = loads
                .iter()
                .map(|l| (l.0, PIXELS.iter().zip(&l.1).find(|(_, v)| v.iter().all(|v| v.all() <= most)).map_or(999.0, |p| *p.0)))
                .map(|(g, p)| {
                    let _ = writeln!(csv, "{},{},{n},{most},{p}", g.0, g.1);
                    (g, (p * 10.0) as u64)
                })
                .collect();
            line(&format!("tenths of a pixel to stay below {most}"), &need);
            let within = |p: u64| need.iter().filter(|n| n.1 <= p).count() * 100 / need.len().max(1);
            println!("    places within 4, 8, 16 and 32 pixels: {} {} {} {} %", within(40), within(80), within(160), within(320));
        }
    }
    std::fs::write(out.join("views.csv"), csv)?;
    Ok(())
}

/// What one place sends in each way to look, objects drawn from shared models.
pub fn place(places: &Places, name: &str, x: f32, y: f32) -> Result<(), Box<dyn Error>> {
    const REACH: i32 = 5;
    let g = crate::game::grid_of(x, y);
    let world = World::read(places, name, (g.0 - REACH, g.1 - REACH), (g.0 + REACH, g.1 + REACH))?;
    let costs = measure(places.game, &world);
    let grounds = grounds(&world);
    let feet = [x, y, world.ground(x, y).ok_or("no ground there")?];
    for objects in [1.0, 1.5, 2.0] {
        let s = Scene::new(&world, &costs, &grounds, feet, Rule { least: 12.0, card: 48.0, plant: 160.0, objects, ground: 4.0, coarse: true });
        for p in [4.0, 8.0, 12.0, 16.0] {
            println!("objects to {objects} cells, wrong by {p} pixels: looking {TURNS} ways");
            for l in s.loads(p) {
                println!("  {:>4} objects {:>5} batches {:>6} triangles, {:>4} cards, ground {:>5}, together {:>6}", l.objects, l.batches, l.triangles, l.cards, l.ground, l.all());
            }
        }
    }
    Ok(())
}

/// Vertices of one buffer of VU1 when batches are strips (docs/vu1.md).
const STRIP_BATCH: usize = 84;

/// Triangles, vertices sent when joined to strips in batches, and strips. Points are shared where all of `key` agrees.
fn stripped(m: &room::Mesh, key: &dyn Fn(&room::Point) -> Vec<u32>) -> [u64; 3] {
    let mut known = std::collections::HashMap::new();
    let map: Vec<u32> = m.points.iter().map(|p| { let n = known.len() as u32; *known.entry(key(p)).or_insert(n) }).collect();
    let list: Vec<u32> = m.triangles.iter().map(|t| t.map(|i| map[i as usize])).filter(|t| t[0] != t[1] && t[1] != t[2] && t[2] != t[0]).flatten().collect();
    if list.is_empty() {
        return [0; 3];
    }
    let strip = meshopt::stripify(&meshopt::optimize_vertex_cache_strip(&list, known.len()), known.len(), u32::MAX).unwrap_or_default();
    let (mut sent, mut room, mut strips) = (0, STRIP_BATCH, 0);
    for s in strip.split(|&i| i == u32::MAX) {
        strips += 1;
        let mut left = s.len();
        while left > 2 {
            // Fewer than a few triangles at the end of a batch are not worth beginning a strip for.
            if room < left.min(6) { room = STRIP_BATCH }
            let n = left.min(room);
            sent += n;
            room -= n;
            left -= n;
            left += if left > 0 { 2 } else { 0 }; // the next part begins with the last two again
        }
    }
    [list.len() as u64 / 3, sent as u64, strips]
}

/// Whether strips would pay: vertices sent for a triangle, for the models around one place as often as they stand there.
pub fn strips(places: &Places, name: &str, x: f32, y: f32) -> Result<(), Box<dyn Error>> {
    let g = crate::game::grid_of(x, y);
    let world = World::read(places, name, (g.0 - 1, g.1 - 1), (g.0 + 1, g.1 + 1))?;
    let mut uses = vec![0u64; world.models.len()];
    world.cells.values().flat_map(|c| &c.items).for_each(|i| uses[i.model] += 1);
    let bits = |v: &[f32]| v.iter().map(|v| (v + 0.0).to_bits()).collect::<Vec<_>>();
    let near = |v: &[f32], k: f32| v.iter().map(|v| (v * k).round() as i32 as u32).collect::<Vec<_>>();
    type Key<'a> = (&'a str, Box<dyn Fn(&room::Point) -> Vec<u32> + Sync + 'a>);
    let keys: [Key; 5] = [
        ("position only", Box::new(|p| bits(&p.position))),
        ("position, picture", Box::new(|p| [bits(&p.position), near(&p.uv, 256.0)].concat())),
        ("and colour in steps of 1/32", Box::new(|p| [bits(&p.position), near(&p.uv, 256.0), near(&p.color, 32.0)].concat())),
        ("and normal in steps of 1/8", Box::new(|p| [bits(&p.position), near(&p.uv, 256.0), near(&p.color, 32.0), near(&p.normal, 8.0)].concat())),
        ("everything as in the file", Box::new(|p| [bits(&p.position), bits(&p.uv), bits(&p.color), bits(&p.normal)].concat())),
    ];
    for error in KEPT.map(|k| ERRORS[k]) {
        let sums: Vec<[u64; 3]> = keys
            .iter()
            .map(|(_, key)| {
                world.models.par_iter().enumerate().filter(|(m, _)| uses[*m] > 0).filter_map(|(m, p)| {
                    let model = model::read(&places.game.model(p).ok()?);
                    let mut sum = [0; 3];
                    for (_, mesh) in crate::cost::meshes(&model) {
                        // All that is left of one picture's pieces lies together, as it would in the pack.
                        let mut all = room::Mesh::default();
                        for piece in mesh.weld().pieces() {
                            let r = piece.simplify_piece(error, &[]);
                            let first = all.points.len() as u32;
                            all.triangles.extend(r.triangles.iter().map(|t| t.map(|i| i + first)));
                            all.points.extend(r.points);
                        }
                        let s = stripped(&all, key);
                        (0..3).for_each(|i| sum[i] += s[i] * uses[m]);
                    }
                    Some(sum)
                }).reduce(|| [0; 3], |a, b| std::array::from_fn(|i| a[i] + b[i]))
            })
            .collect();
        println!("error {error} units");
        for ((n, _), [t, v, s]) in keys.iter().zip(sums) {
            println!("  {n:<30} {t:>8} triangles, {:.2} vertices sent for each, {:.1} triangles a strip", v as f64 / t.max(1) as f64, t as f64 / s.max(1) as f64);
        }
    }
    Ok(())
}

/// The models that keep the most triangles after reduction, with how often they stand on the map.
pub fn heavy(places: &Places, name: &str, (low, high): (Grid, Grid)) -> Result<(), Box<dyn Error>> {
    let world = World::read(places, name, low, high)?;
    let costs = measure(places.game, &world);
    let mut uses = vec![0u64; world.models.len()];
    world.cells.values().flat_map(|c| &c.items).for_each(|i| uses[i.model] += 1);
    let weight = |m: usize, level: usize| uses[m] * costs.models[m].as_ref().map_or(0, |c| u64::from(c.triangles[level]));
    let total: u64 = (0..uses.len()).map(|m| weight(m, 6)).sum();
    let mut order: Vec<usize> = (0..uses.len()).collect();
    order.sort_by_key(|&m| std::cmp::Reverse(weight(m, 6)));
    println!("share of what is left at an error of 32 units; times placed, triangles at 0, 8, 32 and 128 units, radius");
    for &m in order.iter().take(40) {
        let Some(c) = &costs.models[m] else { continue };
        println!("  {:>5.1} % {:>5} {:>6} {:>6} {:>6} {:>6} {:>6.0}  {}", weight(m, 6) as f64 * 100.0 / total as f64, uses[m], c.triangles[0], c.triangles[4], c.triangles[6], c.triangles[8], c.radius, world.models[m]);
    }
    Ok(())
}

/// Converts `n` places spread over the map so that no way to look sends more than a fixed number of
/// triangles, and says how wrong the pictures are then.
pub fn sample(places: &Places, name: &str, (low, high): (Grid, Grid), n: usize) -> Result<(), Box<dyn Error>> {
    const REACH: i32 = 11;
    let world = World::read(places, name, (low.0 - REACH, low.1 - REACH), (high.0 + REACH, high.1 + REACH))?;
    let cells: Vec<(Grid, [f32; 3])> = world.cells.iter().filter(|(g, c)| (low.0..=high.0).contains(&g.0) && (low.1..=high.1).contains(&g.1) && !c.floors.is_empty()).map(|(g, c)| (*g, c.floors[c.floors.len() / 2])).collect();
    let spots: Vec<_> = (0..n).filter_map(|i| cells.get((i * 2 + 1) * cells.len() / (n * 2).max(1)).copied()).collect();
    for most in [12_000u32, 16_000] {
        let done: Vec<(Grid, Outcome)> = spots
            .par_iter()
            .filter_map(|&(g, p)| Some((g, build(places.game, &world, (p[0], p[1]), 0.0, &Options { budget: most, ..Default::default() }).ok()?.1)))
            .collect();
        println!("\n{} places, at most {most} triangles sent whichever way{:<2} {:>9} {:>9} {:>9}", done.len(), "", "median", "95%", "worst");
        line("wrong by, tenths of a pixel ", &done.iter().map(|d| (d.0, (d.1.pixels * 10.0) as u64)).collect::<Vec<_>>());
        line("triangles sent, in whole batches", &done.iter().map(|d| (d.0, u64::from(d.1.sent.0))).collect::<Vec<_>>());
        line("batches", &done.iter().map(|d| (d.0, d.1.sent.1 as u64)).collect::<Vec<_>>());
        line("textures on the GS, KiB", &done.iter().map(|d| (d.0, d.1.textures as u64 / 1024)).collect::<Vec<_>>());
        for p in [4.0, 8.0, 16.0, 32.0] {
            print!("  within {p} pixels: {} %", done.iter().filter(|d| d.1.pixels <= p).count() * 100 / done.len().max(1));
        }
        println!();
    }
    Ok(())
}
