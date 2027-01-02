//! The disc of the game's opening: its story with every number filled in, its places, who and what can be there, and what they say.

use crate::aims;
use crate::args::Opening;
use crate::cache::{converter, describe, ground, Cache};
use crate::cells::id_of;
use crate::make::{game, megabytes, open_base, parallel, read_engine, Event, MOST_ROOM_BYTES};
use crate::land::{self, Outdoors};
use crate::progress::{time, Progress};
use crate::{cache, find, letters, output, system, terrain, titles};
use story::under;
use convert::things::{self, Kind};
use convert::{Options, Rooms, ROOM_TEXTURES};
use gamedata::story::{Made, Own, Scope};
use gamedata::{Game, Recording, Tales};
use playcheck::Aligned;
use rayon::prelude::*;
use room::{gsmem, Room};
use outdoors::pieces::{self, Pieces};
use roomtool::{disc, figures};
use speech::clip::{self, Clip};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::Instant;
use story::{Story, NO_BODY, NO_CLIP, NO_ROOM};

/// Graphics memory for a place with its cast: what is left beside the two pictures, the depth, the menus' letters and the engine's own
/// models (as `ROOM_TEXTURES` in `convert`, which leaves 400 KiB of it for the cast).
const GRAPHICS: usize = ROOM_TEXTURES + (400 << 10);
/// Least of that for things: with less for them people get smaller pictures.
const FOR_THINGS: usize = 90 << 10;
/// The sheets of a person, from talking distance down to crowds, and what of the graphics memory must be left for things.
const SHEETS: [([u32; 2], usize); 4] = [([256, 256], 250 << 10), ([256, 128], FOR_THINGS), ([128, 128], FOR_THINGS), ([128, 64], 0)];
/// Triangles of all people who stand in one place at the start.
const PEOPLE_TRIANGLES: usize = 9600;
/// Triangles outdoors for people whom the player talks to by name (`line.speaker`), fewer than the player's own, so packet RAM does not grow.
const TALKER_TRIANGLES: usize = 1000;
/// The same for a machine: with 1,000 the fingers of its hands hang in the air, in pieces.
const MACHINE_TRIANGLES: usize = 1200;
/// The sheet that its screen gets for itself: in a talk that is 130 dots wide on the television.
const MACHINE_SCREEN: [u32; 2] = [128, 128];
/// What a place may take of the console's memory with its cast and packets: 32 MiB without the system, the engine, the story and sounds.
/// The emulator has 28,350 KiB for it, by this count (2026-12-24); 190 of them are for an engine that grows.
const MEMORY: usize = 28_160 << 10;
/// `MAX_ACTORS` in runtime/core/cast.h: so many people are drawn at once.
const DRAWN: u32 = 12;
/// `MAX_BODIES` in runtime/ee/renderer.h.
const MOST_BODIES: usize = 40;
/// The player's own body, seen from behind and never from near by.
const MINE: actor::Options = actor::Options { triangles: actor::PLAYER_TRIANGLES, bones: 40, sheet: [256, 128], colors: gamedata::Grade::NONE.by, crouches: true, closed: true };
/// The arms before the player's own eyes, made for every body above. `None`: the weapon there is held by nobody, and all files are what they were
/// without. The numbers: `docs/hands.md`.
const HANDS: Option<actor::Options> = Some(actor::Options { triangles: 500, bones: 36, sheet: [128, 128], colors: gamedata::Grade::NONE.by, crouches: false, closed: false });
/// Units between the drawn ground outdoors and what carries, at 99 of 100 places where one can walk.
const MOST_OFF: f32 = 8.0;
const RATE: u32 = 22_050;
/// `PlacedType` in runtime/story/file.h.
const PLACED_OTHER: u8 = 0;
const PLACED_CONTAINER: u8 = 6;
const PLACED_ACTIVATOR: u8 = 7;
const PLACED_FURNITURE: u8 = 8;
/// `PlacedFlag` there.
const PLACED_SOLID: u16 = 32;
/// Outdoors there are many things of many kinds.
const FOR_THINGS_OUTDOORS: usize = 360 << 10;
/// The middle of the town.
const TOWN: (f32, f32) = (-71496.0, 2856.0);
const WORLD: &str = "WastelandNV";
/// The number of the land, which counts as one place: the world's.
const OUTDOORS: u32 = 0x000d_a726;

/// What a first run writes: what is kept for the next one, and the image. Both with a little to spare.
const KEPT_BYTES: u64 = 2100 << 20;
const IMAGE_BYTES: u64 = 1100 << 20;
pub(crate) const STEPS: usize = 8;

fn step(n: usize, what: &str) {
    println!("Step {n} of {STEPS}: {what}");
}

/// One room file on the disc or the land outdoors, and which places of the story it is.
struct Place {
    id: u32,
    cells: Vec<u32>,
}

/// What the opening has for the drawing of the views behind the title (docs/invariants.md, 50): its rooms by the number of their
/// file, which of them each place of its story is in, and its land.
struct Drawn<'a> {
    rooms: &'a [Room],
    rooms_of_places: titles::Rooms,
    land: &'a Outdoors,
}

impl roomtool::titles::Source for Drawn<'_> {
    fn room_of(&self, place: u32) -> Option<u16> {
        self.rooms_of_places.at(place)
    }

    fn room(&self, number: u16) -> Result<Room, String> {
        self.rooms.get(usize::from(number)).cloned().ok_or_else(|| format!("ROOM{number:02}.DAT is not on the disc"))
    }

    fn piece(&self, at: [f32; 2]) -> Result<Option<roomtool::titles::Piece>, String> {
        land::piece(&self.land.file, at)
    }
}

struct Cast {
    file: Vec<u8>,
    bodies: BTreeSet<u16>,
    graphics: usize,
    parts: usize,
    hung: Vec<aims::Hung>,
    /// Those of its people without the clothes that one can take from them.
    bare: Vec<under::Bare>,
}

pub(crate) fn land_cast_file(room_count: usize, data: &[u8]) -> iso::File {
    roomtool::disc::packed(&format!("CAST{room_count:02}.DAT"), data)
}

fn emblem_from_game(game: &gamedata::Game, details: bool) -> roomtool::loads::EmblemData {
    let fallback = |why: &str| {
        if details {
            println!("  loading emblem: {why}; using plain mark");
        }
        roomtool::loads::EmblemData::Plain(roomtool::loads::wheel_emblem())
    };
    match game.loading_emblem() {
        Ok(Some(em)) => {
            let mut textures: Vec<roomtool::loads::EmblemTex> = Vec::new();
            let mut pieces: Vec<roomtool::loads::EmblemPiece> = Vec::new();
            for p in em.pieces {
                let tex_idx = match textures.iter().position(|t| t.width == p.width && t.height == p.height && t.texels == p.texels) {
                    Some(i) => i,
                    None => {
                        if textures.len() >= roomtool::loads::MAX_EMBLEM_TEX {
                            return fallback("too many emblem textures");
                        }
                        textures.push(roomtool::loads::EmblemTex { width: p.width, height: p.height, texels: p.texels });
                        textures.len() - 1
                    }
                };
                if pieces.len() >= roomtool::loads::MAX_EMBLEM_PIECES {
                    break;
                }
                let mut angle = p.angle;
                while angle > std::f32::consts::PI { angle -= std::f32::consts::TAU; }
                while angle < -std::f32::consts::PI { angle += std::f32::consts::TAU; }
                let q = |v: f32| (v * 256.0).round().clamp(-32767.0, 32767.0) as i16;
                let uq = |v: f32| (v * 256.0).round().clamp(1.0, 65535.0) as u16;
                pieces.push(roomtool::loads::EmblemPiece {
                    tex: tex_idx as u8,
                    spin: p.spin.clamp(-8, 8) as i8,
                    angle_q: (angle / std::f32::consts::PI * 32768.0).round().clamp(-32767.0, 32767.0) as i16,
                    cx_q: q(p.cx),
                    cy_q: q(p.cy),
                    px_q: q(p.px),
                    py_q: q(p.py),
                    sw_q: uq(p.sw),
                    sh_q: uq(p.sh),
                });
            }
            let period_ms = (em.period_secs * 1000.0).round().clamp(100.0, 60000.0) as u16;
            if !textures.is_empty() && !pieces.is_empty() {
                return roomtool::loads::EmblemData::Layered(roomtool::loads::LayeredEmblem { period_ms, textures, pieces });
            }
            fallback("no usable emblem pieces")
        }
        Ok(None) => fallback("original model or textures missing"),
        Err(e) => fallback(&e.to_string()),
    }
}

pub fn make(o: &Opening) -> Result<(), String> {
    let start = Instant::now();
    let root = game(o.game.as_deref())?;
    let out = output::prepare(&o.out, Some(&root))?;
    let kept = crate::cache::place(o.cache.as_deref(), &out);
    for dir in [Some(&kept), o.files.as_ref()].into_iter().flatten() {
        find::outside_game(dir, Some(&root))?;
    }
    o.files.as_deref().map_or(Ok(()), output::files_may_go)?;
    let engine = read_engine(o.engine.as_deref())?;
    let errands = o.errands.as_ref().map(|p| {
        let text = std::fs::read_to_string(p).map_err(|e| format!("{} cannot be read: {e}.", p.display()))?;
        playcheck::playing::read_errands(&text)
    });
    let errands = errands.transpose()?;
    // For who makes this program: numbers of every place. Players see how far it is and what they can do something about.
    let numbers = o.details || errands.is_some() || o.files.is_some();
    println!("Game: {} (only read)", root.display());
    for r in find::remarks(&root) {
        println!("Note: {r}");
    }
    let d_all = describe(&root, &(), &converter());
    let d_ground = describe(&root, &(), &ground());
    let d_terrain = describe(&root, &(), &crate::cache::terrain());
    // `solid`: made without the story, rooms and the land in pieces; `seen`: the land as one sees it.
    let (_held, caches) = cache::open_held(&kept, &[&d_all, &d_ground, &d_terrain])?;
    let [cache, solid, seen]: [Cache; 3] = caches.try_into().map_err(|_| "could not open the three caches".to_string())?;
    let (ready, others) = Cache::sizes(&kept, &[&cache, &solid, &seen]);
    let old = if others < 50 << 20 { String::new() } else {
        format!("The folder {} also holds {:.0} MB from another version of this program or another copy of the game. They are not used now.\nIf you need the room, delete that folder: the next image then takes as long as the first one.", kept.display(), megabytes(others as usize))
    };
    let todo = if ready * 10 > KEPT_BYTES * 8 { 0 } else { KEPT_BYTES - ready };
    output::room_for(&[(kept.as_path(), todo), (out.parent().unwrap_or(&kept), IMAGE_BYTES)], &system::free_space).map_err(|e| format!("{e}\n{old}").trim_end().to_string())?;
    if !old.is_empty() { println!("Note: {old}") }
    let kept_in = kept.clone();
    let keep = |cache: &Cache, name: &str, make: &dyn Fn() -> Result<Vec<u8>, String>| -> Result<Vec<u8>, String> {
        if let Some(d) = cache.get_part(name) {
            return Ok(d);
        }
        cache.goes_on()?;
        let d = make()?;
        cache.keep_part(name, &d)?;
        Ok(d)
    };
    let kept = |name: &str, make: &dyn Fn() -> Result<Vec<u8>, String>| keep(&cache, name, make);

    step(1, "reading the game's story");
    let base = open_base(&root)?;
    let wrong = |what: &str| { let what = what.to_string(); move |e: Box<dyn std::error::Error>| format!("{what}: {e}.") };
    let tales = base.tales().map_err(wrong("The game's story cannot be read"))?;
    let mut made = tales.make(&Scope::opening()).map_err(wrong("The story does not fit"))?;
    in_the_way(&base, &mut made);
    letters::check(letters::of(&made.story.bytes()))?;
    let mut places: Vec<Place> = made.rooms.iter().map(|&id| Place { id, cells: vec![id] }).collect();
    let outside = Place { id: OUTDOORS, cells: made.land.clone() };
    if numbers { println!("Story: {} rooms and the land, {} looks of people, {} recordings, after {} s", places.len(), made.bodies.len(), made.clips.len(), start.elapsed().as_secs()) }

    if numbers && !made.report.mute.is_empty() {
        println!("Quests that people here talk of and that do nothing on this disc: {}", made.report.mute.join(" "));
    }

    // Rooms.
    let rooms = Rooms::new(&base).map_err(wrong("The game's rooms cannot be listed"))?;
    let there = base.places().map_err(wrong("The game's land cannot be listed"))?;
    let day = there.day(WORLD, [TOWN.0, TOWN.1], gamedata::HOUR).unwrap_or_default();
    let colors = |place: u32| if place == OUTDOORS { day.grade } else { there.grade(place) }.texture();
    let squares: BTreeMap<u32, (i32, i32)> = there.cells().iter().filter_map(|c| Some((c.id, c.grid?))).collect();
    let room = |p: &Place| -> Result<Vec<u8>, String> {
        let options = Options { without: in_place(&made.own, p), loose: in_place(&made.loose, p), as_placed: true, ..Options::default() };
        keep(&solid, &format!("room {:08X} {options:?}", p.id), &|| rooms.room(&id_of(p.id), &options).map(|(r, _)| r.write()).map_err(|e| e.to_string()))
    };
    let mut files: Vec<Option<Vec<u8>>> = vec![None; places.len()];
    let mut failed = vec![];
    step(2, "the houses and other places indoors");
    let progress = Progress::new("places", places.len());
    parallel(places.len(), o.jobs.unwrap_or_else(crate::make::room_jobs), &|i| room(&places[i]), |e| {
        if let Event::Done(i, took, r) = e {
            match r {
                Ok(d) if d.len() <= MOST_ROOM_BYTES => files[i] = Some(d),
                Ok(d) => failed.push(format!("{} needs {:.0} MB", id_of(places[i].id), megabytes(d.len()))),
                Err(e) => failed.push(format!("{}: {e}", id_of(places[i].id))),
            }
            progress.one();
            if numbers { println!("  room {} after {:.0} s", id_of(places[i].id), took.as_secs_f32()) }
        }
    });
    solid.goes_on()?;
    if !failed.is_empty() {
        return Err(format!("Not every place could be converted.\n{}", failed.join("\n")));
    }
    let files: Vec<Vec<u8>> = files.into_iter().flatten().collect();
    let grid: Vec<(i32, i32)> = made.land.iter().filter_map(|c| squares.get(c).copied()).collect();
    let end = |f: &dyn Fn(i32, i32) -> i32| Some((grid.iter().map(|g| g.0).reduce(f)?, grid.iter().map(|g| g.1).reduce(f)?));
    let area = end(&i32::min).zip(end(&i32::max)).ok_or("The story has no land.")?;
    step(3, "the land outdoors. The first time this takes the longest, half an hour or more");
    let land = land::make(&base, WORLD, area, ([TOWN.0, TOWN.1], 0.0), (&in_place(&made.own, &outside), &in_place(&made.loose, &outside)), &day, &solid)?;
    if numbers { println!("  the land in {} pieces after {} s", land.pieces.len(), start.elapsed().as_secs()) }
    step(4, "the land as one sees it. The first time ten to twenty minutes");
    let (gone, loose_there) = (in_place(&made.own, &outside), in_place(&made.loose, &outside));
    let terrain = crate::make::with_threads(|| terrain::make(&base, WORLD, area, [TOWN.0, TOWN.1], (&gone, &loose_there), &seen, &kept_in))??;
    let frame = terrain::frame(&land, &solid)?;
    if numbers { println!("  the land as one sees it: {} KiB, and {} KiB beside it, after {} s", terrain.len() / 1024, frame.len() / 1024, start.elapsed().as_secs()) }
    let read: Vec<Room> = files.iter().map(|f| Room::read(f)).collect::<Result<_, _>>()?;
    let lost = loose(&mut made, &places, &read, &land)?;
    if numbers { println!("Things in the picture of a place that can be taken out of it: {}, and {} that nobody finds there: {}", made.loose.len() - lost.len(), lost.len(), lost.iter().map(|id| id_of(*id)).collect::<Vec<_>>().join(" ")) }

    // Who and what comes with them, and the player.
    let expected_armors = reachable_armors(&made.story);
    let expected_headgear = reachable_headgear(&made.story);
    step(5, "people, things and clothes. The first time some twenty minutes");
    let looks = looks(&tales, &made.story, &expected_armors, &expected_headgear, &colors(OUTDOORS), o.jobs.unwrap_or_else(crate::make::look_jobs), o.details, &kept)?;
    check_looks_complete(&looks, &expected_armors)?;
    let mine = mine_graphics();
    let mut casts = vec![];
    let progress = Progress::new("places with their people", places.len() + 1);
    for (p, r) in places.iter().zip(&read) {
        let space = GRAPHICS.saturating_sub(graphics(r) + mine);
        casts.push(cast(&tales, &mut made, p, &colors(p.id), space, o.details, &kept)?);
        progress.one();
        if numbers { println!("  cast {} after {} s", id_of(p.id), start.elapsed().as_secs()) }
    }
    casts.push(crate::make::with_threads(|| cast(&tales, &mut made, &outside, &colors(OUTDOORS), GRAPHICS.saturating_sub(land.graphics + mine), o.details, &kept))??);
    places.push(outside);
    progress.one();
    if numbers { println!("  cast {} after {} s", id_of(OUTDOORS), start.elapsed().as_secs()) }

    // Where one can walk.
    let cells: Vec<BTreeSet<u32>> = places.iter().map(|p| p.cells.iter().copied().collect()).collect();
    let floors = base.places().map_err(wrong("The game's places cannot be read"))?.floors(&cells);
    for (cast, floor) in casts.iter_mut().zip(&floors) {
        cast.file = story::with_ways(std::mem::take(&mut cast.file), &ways(floor)?);
    }

    // Nobody stands deep in the drawn ground, or above it.
    let on = pieces::on_map(&floors[floors.len() - 1].points, floors[floors.len() - 1].triangles.iter().map(|t| t.corners));
    let (off, _) = pieces::standing(&Pieces::of(&land.file).map_err(|e| format!("The land cannot be read: {e}."))?, &on);
    if off > MOST_OFF {
        return Err(format!("At one place in a hundred outdoors the drawn ground is {off:.0} units away from what carries, or more."));
    }

    // The numbers of the rooms, and speech.
    for p in &mut made.story.places {
        let id = made.story.forms[p.form as usize].id;
        p.room = places.iter().position(|q| q.cells.contains(&id)).map_or(NO_ROOM, |i| i as u16);
    }
    step(6, "voices and sounds. Some minutes, each time");
    let (mut speech, acts) = say(&base, &mut made, &kept)?;
    // There is no room for one more name in the disc's list of files.
    speech.resize(speech.len().next_multiple_of(2048), 0);
    speech.extend(acts);
    if numbers { println!("  speech after {} s", start.elapsed().as_secs()) }

    let at: Vec<bank::Place> = places.iter().map(|p| bank::Place { cells: p.cells.clone(), outdoors: p.id == OUTDOORS }).collect();
    let sounds = bank::make(&tales, &made, &at, gamedata::HOUR)?;
    if numbers { println!("  sounds after {} s", start.elapsed().as_secs()) }
    sounds.notes.iter().filter(|_| o.details).for_each(|n| println!("  {n}"));

    let bare = under::file(&casts.iter().map(|c| c.bare.clone()).collect::<Vec<_>>())?;
    playcheck::under::check(&Aligned::new(&bare), &casts.iter().map(|c| Aligned::new(&c.file)).collect::<Vec<_>>()).map_err(|e| format!("The engine does not take the bodies without clothes: {e}."))?;
    if numbers { println!("  {} bodies without clothes, {} KiB, after {} s", casts.iter().map(|c| c.bare.len()).sum::<usize>(), bare.len() / 1024, start.elapsed().as_secs()) }

    let story = made.story.bytes();
    check(&made, &story, &places, &files, &read, (&land, &frame, &terrain), &casts, &looks, &sounds, numbers)?;
    // Behind the story: the disc's list of files is full.
    let hung = aims::in_order(&casts.iter().map(|c| &c.hung[..]).collect::<Vec<_>>());
    let (aim, notes) = aims::table(&tales, &made, &hung)?;
    let story = aim.behind(story);
    playcheck::aimed::check(&Aligned::new(&aim.bytes())).map_err(|e| format!("The engine does not take the table for aimed fire: {e}."))?;
    if numbers { println!("  aimed fire: {} weapons, {} bodies; {} notes", aim.weapons.len(), aim.bodies.len(), notes.len()) }
    notes.iter().filter(|_| o.details).for_each(|n| println!("  {n}"));
    let names: Vec<String> = places.iter().map(|p| if p.id == OUTDOORS { "outdoors".into() } else { tales.name(p.id) }).collect();
    let records = tales.game.records().map_err(wrong("The game's records cannot be read"))?;
    let (style, without) = crate::style::make(tales.game, &records, &made.story.forms.iter().map(|f| (f.id, f.kind)).collect::<Vec<_>>())?;
    if numbers { println!("  the look of the menus, {} KiB, after {} s; {} parts of it are not there", style.len().div_ceil(1024), start.elapsed().as_secs(), without.len()) }
    without.iter().filter(|_| o.details).for_each(|n| println!("  {n}"));
    // Loading pages (format/loads.md). The first folder of the disc holds 42 of 43 files.
    let disc_rooms: Vec<u32> = places.iter().filter(|p| p.id != OUTDOORS).map(|p| p.id).collect();
    let disc_grids = [(OUTDOORS, [area.0 .0, area.1 .0], [area.0 .1, area.1 .1])];
    let load_set = tales.game.loading_pages(&disc_rooms, &disc_grids, true).map_err(wrong("The loading pages cannot be read"))?;
    let small = &roomtool::font::letters(roomtool::font::OURS)?[0];
    let pic_index: BTreeMap<&str, usize> = load_set.pictures.iter().enumerate().map(|(i, p)| (p.path.as_str(), i)).collect();
    let images: Vec<roomtool::loads::PageImage> = load_set.pictures.iter().map(|p| roomtool::loads::PageImage { rgba: p.rgba.clone() }).collect();
    let lrecords: Vec<roomtool::loads::PageRecord> = load_set
        .pages
        .iter()
        .filter_map(|p| {
            let &image = pic_index.get(p.texture.as_str())?;
            let locations = p
                .locations
                .iter()
                .map(|&l| match l {
                    gamedata::story::LoadLocation::Direct(id) => roomtool::loads::Location::Direct(id),
                    gamedata::story::LoadLocation::Grid { world, x, y } => roomtool::loads::Location::Grid { world, x, y },
                })
                .collect();
            Some(roomtool::loads::PageRecord { form_id: p.form_id, image, text: p.text.clone(), locations })
        })
        .collect();
    let tip_box = roomtool::loads::TipBox::from_lsct(load_set.style.x, load_set.style.y, load_set.style.width, load_set.style.height, load_set.style.color, load_set.style.alignment, 0, small.line);
    let emblem = emblem_from_game(tales.game, o.details);
    let loads = roomtool::loads::write(&roomtool::loads::LoadsInput { box_style: tip_box, images, records: lrecords, emblem: Some(emblem) }, small)?;
    let loads_head = roomtool::loads::check_file(&loads.data, small)?;
    let ext_squares: Vec<(u32, i32, i32)> = grid.iter().map(|&(x, y)| (OUTDOORS, x, y)).collect();
    roomtool::loads::check_places(&loads_head, &disc_rooms, &ext_squares)?;
    if numbers { println!("  loading pages: {} kept ({} pictures), {} skipped ({} too wide), head {} B, {} KiB", loads.kept_records, loads.kept_pictures, load_set.skipped.len() + loads.too_wide.len(), loads.too_wide.len(), loads.head_bytes, loads.data.len().div_ceil(1024)) }
    // The pictures behind the title (docs/invariants.md, 50), of the views of the table: what each shows, and the places of saves.
    let drawn = Drawn { rooms: &read, rooms_of_places: titles::rooms_of(&made.story), land: &land };
    let (titles, notes) = roomtool::titles::file(titles::VIEWS, &drawn, &titles::saved(&made.story), |_, _, _| ());
    notes.iter().for_each(|n| println!("Note: {n}"));
    let wmap_bounds = land_bounds(&land.file);
    let mut extra = vec![
        roomtool::disc::packed("STORY.DAT", &story),
        roomtool::disc::packed("STYLE.DAT", &style),
        iso::File { name: "LOADS.DAT".into(), data: loads.data },
        iso::File { name: "SOUNDS.DAT".into(), data: sounds.file },
        iso::File { name: "SPEECH.DAT".into(), data: speech },
        crate::icon::file("FNVPS2", "The opening")?,
        // The console reads the cast of the land and then what is beside the land, and goes on in what one sees of it.
        land_cast_file(read.len(), &casts.pop().expect("the land's").file),
        iso::File { name: "LAND00.DAT".into(), data: frame },
        iso::File { name: terrain::FILE.into(), data: terrain },
        iso::File { name: under::FILE.into(), data: bare },
    ];
    if errands.is_none() {
        extra.push(output::read_me(&names));
    }
    extra.extend(looks.into_iter().enumerate().map(|(i, data)| iso::File { name: format!("ME{i:02}.DAT"), data }));
    let has_errands = errands.is_some();
    extra.extend(errands.map(|data| iso::File { name: "ERRANDS.DAT".into(), data }));
    if !has_errands { step(7, "the opening film. A minute or two") }
    attach_opening_film(&root, &mut extra, has_errands, numbers, &start, Some(&tales));
    // WMAP v1 attaches strictly AFTER FILM so map_sector >= last_tail_end (loads.cpp:163-171).
    attach_world_map(tales.game, &tales, &mut extra, wmap_bounds, o.details, numbers, &start);
    step(8, "the disc image");
    let casts: Vec<Vec<u8>> = casts.into_iter().map(|c| c.file).collect();
    let with_errands = extra.iter().any(|f| f.name == "ERRANDS.DAT");
    let (mut prepared, _, _) = disc::prepare_with_casts(o.video, &read, &casts, extra).map_err(|e| format!("The disc image cannot be made: {e}."))?;
    let hung = crate::hung::on_disc(&mut prepared).map_err(|e| format!("The rooms cannot be finished: {e}."))?;
    if numbers { println!("  {hung} pieces of the rooms hang on walls") }
    // The pictures go onto the disc when the console would still find the last files of its list with them; if not, one note says so.
    let (prepared, left_out) = titles::attach(prepared, titles, disc::BOOT);
    if let Some(note) = left_out {
        println!("Note: {note}");
    }
    let (out, size_mb, placed_for_files) = if o.inner_dvd {
        let (plan, placed) = iso::plan_ps2_disc(disc::VOLUME, disc::BOOT, engine, prepared, None).map_err(|e| format!("The disc image cannot be made: {e}."))?;
        let at = output::write_planned(&out, &plan, &placed)?;
        (at, megabytes(plan.total_bytes as usize), placed)
    } else {
        let (plan, mut placed) = iso::plan_ps2_disc(disc::VOLUME, disc::BOOT, engine, prepared, Some(iso::OUTER_DVD_BYTES)).map_err(|e| format!("The disc image cannot be made: {e}."))?;
        match output::write_sparse(&out, &plan, &placed)? {
            output::Written::Outer { total_bytes, at } => (at, megabytes(total_bytes as usize), placed),
            output::Written::InnerFallback { reason } => {
                println!("  note: {reason}; using the small inner-edge layout instead.");
                let rest = placed.split_off(2);
                let elf = placed.pop().expect("boot elf").data;
                drop(placed);
                let (inner_plan, inner_placed) = iso::plan_ps2_disc(disc::VOLUME, disc::BOOT, elf, rest, None).map_err(|e| format!("The disc image cannot be made: {e}."))?;
                let at = output::write_planned(&out, &inner_plan, &inner_placed)?;
                (at, megabytes(inner_plan.total_bytes as usize), inner_placed)
            }
        }
    };
    output::verify(&out, with_errands)?;
    if let Some(dir) = &o.files {
        let write = || -> std::io::Result<()> {
            std::fs::create_dir_all(dir)?;
            for f in placed_for_files.iter().filter(|f| f.name.ends_with(".DAT")) {
                let raw = if f.data.starts_with(b"PACK") { pack::unpack(&f.data).map_err(std::io::Error::other)? } else { f.data.clone() };
                std::fs::write(dir.join(&f.name), raw)?;
            }
            Ok(())
        };
        write().map_err(|e| format!("The files cannot be written to {}: {e}.", dir.display()))?;
    }
    println!("\nReady after {}: {} (shown as {:.0} MB)\nOpen it in PCSX2: READ ME.txt beside this program says how. The buttons are in HOW TO PLAY.txt there.\n\n{}", time(start.elapsed()), out.display(), size_mb, output::WARNING);
    println!("\nWhat was converted is kept in {}, so that the next image is made in minutes. It contains the game's data too. You can delete that folder.", kept_in.display());
    Ok(())
}

/// Appends a `FILM` v3 stream behind `LOADS.DAT` (preserving bytes `0..56` when `LOADS.DAT` already exists).
/// Writes offsets `56..72`: `film_sector`, `film_bytes`, `film_kind`, `film_reserved = 0`.
fn attach_film_bytes(extra: &mut Vec<iso::File>, film_bytes: Vec<u8>, kind: u32) {
    let idx = if let Some(i) = extra.iter().position(|f| f.name == "LOADS.DAT") {
        i
    } else {
        extra.push(iso::File { name: "LOADS.DAT".into(), data: vec![0u8; 80] });
        extra.len() - 1
    };
    let loads = &mut extra[idx].data;
    if loads.len() < 80 {
        loads.resize(80, 0);
    }
    let aligned = loads.len().next_multiple_of(2048);
    loads.resize(aligned, 0);
    let film_sector = (aligned / 2048) as u32;
    let film_len = film_bytes.len() as u32;
    loads[56..60].copy_from_slice(&film_sector.to_le_bytes());
    loads[60..64].copy_from_slice(&film_len.to_le_bytes());
    loads[64..68].copy_from_slice(&kind.to_le_bytes());
    loads[68..72].copy_from_slice(&0u32.to_le_bytes());
    loads.extend_from_slice(&film_bytes);
    if &loads[0..4] == b"LOAD" {
        let total_secs = loads.len().div_ceil(roomtool::loads::SECTOR) as u32;
        loads[12..16].copy_from_slice(&total_secs.to_le_bytes());
    }
}

/// Reads playable XY bounds from a `LAND00.DAT` header (`format/land.md`).
fn land_bounds(land_file: &[u8]) -> Option<([f32; 2], [f32; 2])> {
    if land_file.len() < 36 || &land_file[0..4] != b"LAND" {
        return None;
    }
    let across = u32::from_le_bytes(land_file[12..16].try_into().ok()?) as f32;
    let down = u32::from_le_bytes(land_file[16..20].try_into().ok()?) as f32;
    let low_x = f32::from_le_bytes(land_file[20..24].try_into().ok()?);
    let low_y = f32::from_le_bytes(land_file[24..28].try_into().ok()?);
    let side = f32::from_le_bytes(land_file[28..32].try_into().ok()?);
    if across <= 0.0 || down <= 0.0 || side <= 0.0 {
        return None;
    }
    Some(([low_x, low_y], [low_x + across * side, low_y + down * side]))
}

/// Builds and appends `WMAP` v1 behind `LOADS.DAT` strictly after `FILM` (laws 30.1-30.4).
/// Missing world map texture leaves `LOADS.DAT` at v1 cleanly with no error or panic.
fn attach_world_map(
    game: &gamedata::Game,
    tales: &gamedata::Tales,
    extra: &mut Vec<iso::File>,
    bounds: Option<([f32; 2], [f32; 2])>,
    details: bool,
    numbers: bool,
    start: &Instant,
) {
    let Some(idx) = extra.iter().position(|f| f.name == "LOADS.DAT") else { return };
    let Some((play_min, play_max)) = bounds else {
        if details {
            println!("  Note: world map skipped (LAND00.DAT bounds unavailable).");
        }
        return;
    };
    let map_data = match gamedata::story::wmap::world_map_for_opening(game, tales, OUTDOORS, play_min, play_max) {
        Ok(Some(m)) => m,
        Ok(None) => {
            if details {
                println!("  Note: world map texture missing; keeping LOADS.DAT v1 grid fallback.");
            }
            return;
        }
        Err(e) => {
            println!("  Note: world map skipped ({e}); keeping LOADS.DAT v1 grid fallback.");
            return;
        }
    };
    let (palette, pixels) = roomtool::wmap::quantize_4bit(&map_data.rgba, usize::from(map_data.width), usize::from(map_data.height));
    let markers: Vec<roomtool::wmap::MarkerInput> = map_data
        .markers
        .iter()
        .map(|m| roomtool::wmap::MarkerInput { id: m.id, x: m.x, y: m.y, name: m.name.clone(), kind: m.kind, flags: m.flags })
        .collect();
    let input = roomtool::wmap::WmapInput {
        world_form: map_data.world_form,
        min_x: map_data.min_x,
        min_y: map_data.min_y,
        max_x: map_data.max_x,
        max_y: map_data.max_y,
        width: map_data.width,
        height: map_data.height,
        palette,
        pixels,
        markers,
    };
    let bytes = match roomtool::wmap::write_wmap(&input) {
        Ok(b) => b,
        Err(e) => {
            println!("  Note: world map block rejected ({e}); keeping LOADS.DAT v1 grid fallback.");
            return;
        }
    };
    match roomtool::wmap::attach_wmap(&mut extra[idx].data, &bytes) {
        Ok(sec) => {
            if numbers {
                println!(
                    "  world map: {}x{}, {} markers, {} B at sector {sec}, after {} s",
                    map_data.width, map_data.height, map_data.markers.len(), bytes.len(), start.elapsed().as_secs()
                );
            }
        }
        Err(e) => println!("  Note: world map could not be attached ({e}); keeping LOADS.DAT v1 grid fallback."),
    }
}

fn find_intro_bik(root: &std::path::Path) -> Option<std::path::PathBuf> {
    let direct = root.join("Data").join("Video").join("FNVIntro.bik");
    if direct.is_file() {
        return Some(direct);
    }
    for dir_name in ["Data", "data"] {
        let dir = root.join(dir_name);
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        for ent in entries.flatten() {
            if ent.file_name().to_string_lossy().eq_ignore_ascii_case("video") {
                let Ok(vids) = std::fs::read_dir(ent.path()) else { continue };
                for v in vids.flatten() {
                    if v.file_name().to_string_lossy().eq_ignore_ascii_case("fnvintro.bik") && v.path().is_file() {
                        return Some(v.path());
                    }
                }
            }
        }
    }
    None
}

/// Dialogue text as talks write it: one byte per character in Windows-1252, anything the disc's
/// font and story text cannot hold becomes `?`.
fn narration_letters(text: &str) -> Result<Vec<u8>, String> {
    if text.is_empty() { return Err("a line is empty".into()); }
    let bytes: Vec<u8> = text.chars().map(story::letter).collect();
    if bytes.len() > 255 {
        return Err(format!("a line has {} letters, more than 255", bytes.len()));
    }
    Ok(bytes)
}

/// Reads the topic, its lines, their text and voices, then finds each in the film's own sound.
fn narration_words(film_bytes: &[u8], tales: &gamedata::Tales) -> Result<Vec<film::container::FilmWord>, String> {
    let lines = tales.narration("VIntroNarration")?;
    if lines.is_empty() { return Err("topic VIntroNarration has no lines".into()); }
    if lines.len() > film::container::MAX_WORDS { return Err(format!("topic VIntroNarration has {} lines, more than {}", lines.len(), film::container::MAX_WORDS)); }
    let mut letters = Vec::with_capacity(lines.len());
    for (i, line) in lines.iter().enumerate() {
        let bytes = narration_letters(&line.text).map_err(|e| format!("line {}: {e}", i + 1))?;
        letters.push(bytes);
    }
    let film_voice = film::words::film_audio(film_bytes)?;
    let voices = tales.game.voices().map_err(|e| format!("the recordings cannot be read: {e}"))?;
    let mut spoken = Vec::with_capacity(lines.len());
    for (i, line) in lines.iter().enumerate() {
        let sound = speech::record::sound(&voices, line.recording).map_err(|e| format!("line {}: {e}", i + 1))?;
        spoken.push(film::words::Voice { rate: sound.rate, samples: sound.samples });
    }
    let spans = film::words::locate(&film_voice.samples, film_voice.rate, &spoken).map_err(|e| e.note)?;
    let mut words = Vec::with_capacity(lines.len());
    for ((span, text), i) in spans.into_iter().zip(letters).zip(0..) {
        if span.from_ms >= span.to_ms { return Err(format!("line {} has no time", i + 1)); }
        words.push(film::container::FilmWord { from_ms: span.from_ms, to_ms: span.to_ms, text });
    }
    Ok(words)
}

/// Converts `Data/Video/FNVIntro.bik` into `FILM` v3 behind `LOADS.DAT` unless `ERRANDS.DAT` is present (law 24.13).
/// Missing or unreadable film prints one line and leaves the disc without a film (law 24.12).
/// Words that cannot be read or found are left out with one note; the film still plays (laws 40.1, 40.2).
fn attach_opening_film(root: &std::path::Path, extra: &mut Vec<iso::File>, has_errands: bool, numbers: bool, start: &Instant, tales: Option<&gamedata::Tales>) {
    if has_errands {
        return;
    }
    let Some(bik) = find_intro_bik(root) else {
        println!("  Note: the game will begin without its opening film: Data/Video/FNVIntro.bik is missing. Steam and GOG can fetch it again (Verify).");
        return;
    };
    let mut cursor = std::io::Cursor::new(Vec::new());
    match film::bik::convert_bik(&bik, &mut cursor, film::container::FILM_KIND_MPEG2, None) {
        Ok(sum) => {
            let mut film_bytes = cursor.into_inner();
            let mut word_count = 0;
            match tales {
                Some(tales) => match narration_words(&film_bytes, tales) {
                    Ok(words) if !words.is_empty() => match film::container::insert_words(&mut film_bytes, &words) {
                        Ok(()) => word_count = words.len(),
                        Err(e) => println!("  Note: the opening film will have no words: {e}."),
                    },
                    Ok(_) => println!("  Note: the opening film will have no words: the narration has no lines."),
                    Err(e) => println!("  Note: the opening film will have no words: {e}."),
                },
                None => println!("  Note: the opening film will have no words: the game's story was not read."),
            }
            let film_size = film_bytes.len();
            attach_film_bytes(extra, film_bytes, sum.kind);
            if numbers {
                let words = if word_count > 0 { format!(", {word_count} lines of words") } else { String::new() };
                println!("  opening film ({} frames, {:.1} MB{words}) after {} s", sum.frames, megabytes(film_size), start.elapsed().as_secs())
            }
        }
        Err(e) => println!("  Note: the game will begin without its opening film: FNVIntro.bik cannot be read ({e}). Steam and GOG can fetch it again (Verify)."),
    }
}

/// Where the bones hang, for files that were made before there was a table for aimed fire: only the people of their casts are made again, and the
/// bones of each are taken where it comes out byte for byte the same. With them, what is to be said.
pub fn bones_of(game: &Path, files: &Path) -> Result<(Vec<aims::Hung>, Vec<String>), String> {
    let base = open_base(game)?;
    let text = |e: Box<dyn std::error::Error>| e.to_string();
    let tales = base.tales().map_err(text)?;
    let made = tales.make(&Scope::opening()).map_err(text)?;
    let mut places: Vec<Place> = made.rooms.iter().map(|&id| Place { id, cells: vec![id] }).collect();
    places.push(Place { id: OUTDOORS, cells: made.land.clone() });
    let there = base.places().map_err(text)?;
    let day = there.day(WORLD, [TOWN.0, TOWN.1], gamedata::HOUR).unwrap_or_default();
    let read = |name: &str| std::fs::read(files.join(name)).map_err(|e| format!("{name}: {e}"));
    let (mut hung, mut notes, mut alike, mut took) = (vec![], vec![], 0, std::time::Duration::ZERO);
    for (i, p) in places.iter().enumerate() {
        let cast = read(&format!("CAST{i:02}.DAT"))?;
        let word = |at: usize| u32::from_le_bytes(cast[at..at + 4].try_into().expect("four bytes"));
        let talkers = if p.id == OUTDOORS { outdoor_talkers(&made.story) } else { BTreeSet::new() };
        let triangles = triangles_of(&made.story, p, &talkers);
        let colors = if p.id == OUTDOORS { day.grade } else { there.grade(p.id) }.texture();
        let start = Instant::now();
        let bodies: Vec<(u16, Vec<u8>)> = (0..word(12)).map(|k| (word(16) + 16 * k) as usize).map(|at| (word(at) as u16, cast[word(at + 4) as usize..][..word(at + 8) as usize].to_vec())).collect();
        let again: Vec<(u16, bool, aims::Hung)> = bodies.par_iter().map(|(b, old)| {
            let look = made.bodies.get(*b as usize).ok_or(format!("{}: there is no body {b}", id_of(p.id)))?;
            let person = tales.person(look)?;
            let mut last = None;
            for (sheet, _) in SHEETS {
                let options = actor::Options { triangles: triangles(*b), sheet, colors, ..Default::default() };
                let (a, _) = actor::make_person(tales.game, &person, &options).map_err(text)?;
                let same = a.write()? == *old;
                last = Some((*b, same, (a.id, a.hangs)));
                if same { break }
            }
            last.ok_or_else(|| "no sheet".to_string())
        }).collect::<Result<_, String>>()?;
        took += start.elapsed();
        for (b, same, h) in again {
            if same { hung.push(h); alike += 1 } else { notes.push(format!("{}: body {b}, {:08X}, comes out differently", id_of(p.id), h.0)) }
        }
    }
    notes.push(format!("{alike} bodies made again byte for byte the same, in {:.0} s", took.as_secs_f32()));
    Ok((hung, notes))
}

/// The story of `files` with a new table behind it.
pub fn aims_of(game: &Path, files: &Path, hung: &[aims::Hung]) -> Result<(Vec<u8>, Vec<String>), String> {
    let base = open_base(game)?;
    let text = |e: Box<dyn std::error::Error>| e.to_string();
    let tales = base.tales().map_err(text)?;
    let made = tales.make(&Scope::opening()).map_err(text)?;
    let (aim, mut notes) = aims::table(&tales, &made, hung)?;
    playcheck::aimed::check(&Aligned::new(&aim.bytes()))?;
    notes.push(format!("{} weapons, {} bodies, {} bytes; {:?}", aim.weapons.len(), aim.bodies.len(), aim.bytes().len(), aim.rules));
    let mut story = std::fs::read(files.join("STORY.DAT")).map_err(|e| format!("STORY.DAT: {e}"))?;
    let own = u32::from_le_bytes(story.get(8..12).ok_or("STORY.DAT is damaged")?.try_into().expect("four bytes")) as usize;
    story.truncate(own);
    Ok((aim.behind(story), notes))
}

/// The story of `files`, made one version before this one, with what wears in it: a table more, and a setting more. Nothing else of it is changed.
pub fn wears_of(game: &Path, files: &Path) -> Result<(Vec<u8>, Vec<String>), String> {
    let base = open_base(game)?;
    let made = base.tales().and_then(|t| t.make(&Scope::opening())).map_err(|e| e.to_string())?.story;
    let old = std::fs::read(files.join("STORY.DAT")).map_err(|e| format!("STORY.DAT: {e}"))?;
    let word = |b: &[u8], at: usize| b.get(at..at + 4).map(|w| u32::from_le_bytes(w.try_into().expect("four bytes"))).ok_or("STORY.DAT is damaged");
    let new = made.bytes();
    let (own, first) = (word(&old, 8)? as usize, word(&old, 16)? as usize);
    let tables = (first - 16) / 8;
    let first_new = word(&new, 16)? as usize;
    if word(&old, 4)? + 1 != word(&new, 4)? || (first_new - 16) / 8 != tables + 1 {
        return Err("This story is not of the version before.".into());
    }
    // Where each table lies, and where the next one begins.
    let part = |b: &[u8], i: usize, last: usize| -> Result<(usize, usize, u32), String> {
        let end = if i + 1 == last { word(b, 8)? } else { word(b, 24 + 8 * i)? };
        Ok((word(b, 16 + 8 * i)? as usize, end as usize, word(b, 20 + 8 * i)?))
    };
    let mut out = new[..first_new].to_vec();
    const FORMS: usize = 4;
    const SETTINGS: usize = 33; // grow at their end
    let mut notes = vec![];
    for i in 0..=tables {
        let (from, to, count) = part(&new, i, tables + 1)?;
        let (bytes, n) = if i == tables {
            notes.push(format!("{count} things wear"));
            (&new[from..to], count)
        } else {
            let (a, b, had) = part(&old, i, tables)?;
            let settings = i == SETTINGS && had < count && new[from..].starts_with(&old[a..a + 4 * had as usize]);
            // What wears is named by its place among the forms. What else differs stays as it was.
            if i == FORMS && old[a..b] != new[from..to] {
                return Err("The forms of this story are others.".into());
            }
            if had != count && !settings {
                notes.push(format!("table {i} keeps its {had} rows, a new one has {count}"));
            }
            if settings { (&new[from..to], count) } else { (&old[a..b], had) }
        };
        let at = out.len() as u32;
        out[16 + 8 * i..20 + 8 * i].copy_from_slice(&at.to_le_bytes());
        out[20 + 8 * i..24 + 8 * i].copy_from_slice(&n.to_le_bytes());
        out.extend(bytes);
        out.resize(out.len().next_multiple_of(16), 0);
    }
    let size = out.len() as u32;
    out[8..12].copy_from_slice(&size.to_le_bytes());
    out.extend(&old[own..]); // the table for aimed fire
    Ok((out, notes))
}

fn in_place(things: &[Own], p: &Place) -> BTreeSet<u32> {
    things.iter().filter(|t| p.cells.contains(&t.place)).map(|t| t.id).collect()
}

/// The least and the most of points, along each way.
type Span = [[f32; 3]; 2];
fn span(points: impl Iterator<Item = [f32; 3]>) -> Option<Span> {
    points.fold(None, |s: Option<Span>, p| {
        let [low, high] = s.unwrap_or([p; 2]);
        Some([std::array::from_fn(|k| low[k].min(p[k])), std::array::from_fn(|k| high[k].max(p[k]))])
    })
}

/// Whether nobody walks through a thing, of whose sides only the box is known in the game: what stops one is as large as what is seen of it (a bush
/// has a trunk), and one could not step over it or past it without a thought. In units of the game, as it is placed.
fn stops_who_walks(seen: Option<Span>, solid: Option<Span>, scale: f32) -> bool {
    const LIKE: f32 = 4.0;
    const WIDE: f32 = 30.0;
    const HIGH: f32 = 40.0;
    let (Some(seen), Some(solid)) = (seen, solid) else { return false };
    let size: [f32; 3] = std::array::from_fn(|k| (seen[1][k] - seen[0][k]) * scale);
    (0..3).all(|k| (seen[0][k] - solid[0][k]).abs() <= LIKE && (seen[1][k] - solid[1][k]).abs() <= LIKE) && size[0].min(size[1]) >= WIDE && size[2] >= HIGH
}

/// What has a model of its own is no part of its room, nor of what is solid there: whether one can walk through it is said here (3.10). Doors
/// say it themselves, and what can be taken stops nobody.
fn in_the_way(base: &Game, made: &mut Made) {
    for t in &made.own {
        let p = &mut made.story.placed[t.index];
        if !matches!(p.kind, PLACED_OTHER | PLACED_CONTAINER | PLACED_ACTIVATOR | PLACED_FURNITURE) { continue }
        let Ok(m) = base.model(&t.model) else { continue };
        let seen = span(m.shapes.iter().flat_map(|s| s.positions.iter().map(|q| s.path.iter().fold(*q, |p, (_, t)| t.place(p)))));
        if p.turn[..2].iter().all(|t| t.abs() < 0.1) && stops_who_walks(seen, span(m.collision().into_iter().flatten()), t.scale) { p.flags |= PLACED_SOLID }
    }
}

/// Marks in the story what the pictures have triangles of: outdoors the piece of the square it lies in. Returns the others.
fn loose(made: &mut Made, places: &[Place], rooms: &[Room], land: &Outdoors) -> Result<Vec<u32>, String> {
    let there = |r: &Room| r.loose.iter().map(|l| l.id).collect::<BTreeSet<u32>>();
    let rooms: Vec<BTreeSet<u32>> = rooms.iter().map(there).collect();
    let mut pieces: BTreeMap<usize, BTreeSet<u32>> = BTreeMap::new();
    let mut lost = vec![];
    for t in &made.loose {
        let p = &mut made.story.placed[t.index];
        let shown = match places.iter().position(|q| q.cells.contains(&t.place)) {
            Some(i) => rooms[i].contains(&t.id),
            None => match land.at(p.middle) {
                Some(d) => {
                    if let std::collections::btree_map::Entry::Vacant(e) = pieces.entry(d.start) {
                        e.insert(there(&Room::read(&land.file[d.clone()])?));
                    }
                    pieces[&d.start].contains(&t.id)
                }
                None => false, // nobody can walk there
            },
        };
        if shown { p.flags |= story::LOOSE } else { lost.push(t.id) }
    }
    Ok(lost)
}

type Kept<'a> = dyn Fn(&str, &dyn Fn() -> Result<Vec<u8>, String>) -> Result<Vec<u8>, String> + Sync + 'a;

/// The ways file of a place. Maps of neighbouring squares of land meet within a unit or two.
fn ways(f: &gamedata::Floor) -> Result<Vec<u8>, String> {
    let tiles = f.triangles.iter().map(|t| ways::Tile { corners: t.corners, beside: t.beside }).collect();
    let mut map = ways::Map { points: f.points.clone(), tiles };
    map.mend(2.0);
    map.bytes()
}

/// Graphics memory for the player's own body, arms, and headgear (one shared `32x32` 8-bit texture), everywhere.
fn mine_graphics() -> usize {
    std::iter::once(MINE.sheet)
        .chain(HANDS.map(|h| h.sheet))
        .chain(std::iter::once([actor::hat::HAT_TEX_SIZE, actor::hat::HAT_TEX_SIZE]))
        .map(|s| gsmem::texture(s[0], s[1]))
        .sum()
}

fn graphics(r: &Room) -> usize {
    r.textures.iter().map(|t| gsmem::texture(t.width, t.height)).sum()
}

/// The player as each race that can be chosen, a man and then a woman: `MEnn.DAT`, counted by `play_look` in runtime/play.
/// Packed as a `WARD` v1 container holding bare underwear (`0`) and every reachable body armour so the console reads only the worn outfit,
/// with an optional `HATS` v1 trailer holding every reachable headgear item (`MODL` v2).
fn looks(tales: &Tales, s: &Story, armors: &[u32], headgear: &[u32], colors: &[[f32; 3]; 3], jobs: usize, details: bool, kept: &Kept) -> Result<Vec<Vec<u8>>, String> {
    let races: Vec<u32> = s.forms.iter().filter(|f| f.kind == story::Kind::Race as u8 && f.flags & 1 != 0).map(|f| f.id).collect();
    let all: Vec<(u32, bool)> = races.iter().flat_map(|&r| [(r, false), (r, true)]).collect();
    if details { println!("  the player in {} looks x {} outfits (bare + {} body armours) + {} headgear", all.len(), 1 + armors.len(), armors.len(), headgear.len()) }
    build_looks(tales, &all, armors, headgear, colors, jobs, details, kept)
}

fn build_looks(tales: &Tales, all: &[(u32, bool)], armors: &[u32], headgear: &[u32], colors: &[[f32; 3]; 3], jobs: usize, details: bool, kept: &Kept) -> Result<Vec<Vec<u8>>, String> {
    let mine = actor::Options { colors: *colors, ..MINE };
    let hands = HANDS.map(|h| actor::Options { colors: *colors, ..h });
    let outfits: Vec<u32> = std::iter::once(0u32).chain(armors.iter().copied()).collect();
    let tasks: Vec<(usize, u32, bool, u32)> = all.iter().enumerate().flat_map(|(li, &(race, female))| outfits.iter().map(move |&armor| (li, race, female, armor))).collect();
    let mut built: Vec<Option<Result<(u32, Vec<u8>), String>>> = vec![None; tasks.len()];
    let mut failed: Option<String> = None;
    let progress = Progress::new("clothes on you", tasks.len());
    parallel(
        tasks.len(),
        jobs.max(1),
        &|ti| {
            let &(_, race, female, armor) = &tasks[ti];
            let person = if armor == 0 { tales.player(race, female)? } else { tales.player_wearing(race, female, armor)? };
            let make = |person: &gamedata::Person, options: &actor::Options| {
                let (a, notes) = actor::make_person(tales.game, person, options).map_err(|e| format!("the player as {race:08X} wearing {armor:08X}: {e}"))?;
                if details {
                    println!("    {race:08X} {armor:08X}: {}", notes.join("; "));
                }
                a.write()
            };
            let body = kept(&format!("player {mine:?} {}", person.look()), &|| make(&person, &mine))?;
            let Some(options) = &hands else { return Ok((armor, body)) };
            let arms = tales.hands(&person);
            let own = kept(&format!("hands {options:?} {}", arms.look()), &|| make(&arms, options))?;
            Ok((armor, actor::ward::with_hands(&body, &own)))
        },
        |e| {
            if let Event::Done(ti, _, r) = e {
                if let Err(ref err) = r {
                    failed.get_or_insert_with(|| err.clone());
                }
                built[ti] = Some(r);
                progress.one();
            }
        },
    );
    if let Some(err) = failed {
        return Err(err);
    }
    let mut by_look: Vec<Vec<(u32, Vec<u8>)>> = vec![Vec::with_capacity(outfits.len()); all.len()];
    for (ti, item) in built.into_iter().enumerate() {
        let (li, _, _, _) = tasks[ti];
        by_look[li].push(item.expect("parallel finished every task")?);
    }
    let people = if headgear.is_empty() { None } else { Some(tales.game.people().map_err(|e| e.to_string())?) };
    by_look
        .into_iter()
        .enumerate()
        .map(|(li, entries)| {
            let refs: Vec<(u32, &[u8])> = entries.iter().map(|(id, d)| (*id, d.as_slice())).collect();
            let ward = actor::ward::pack(&refs)?;
            let Some(ref people) = people else { return Ok(ward) };
            let (race, female) = all[li];
            let mut built_hats: Vec<(u32, u8, u8, Vec<u8>)> = Vec::new();
            for &id in headgear {
                let Some((group, hides_hair, also_face, person)) = people.player_headgear(race, female, id)? else { continue };
                let modl = kept(&format!("hat {id:08X} g{group} {} {colors:?}", person.look()), &|| actor::hat::build(tales.game, id, group, &person, colors))?;
                let flags = (u8::from(hides_hair) * actor::ward::HAT_HIDES_HAIR) | (u8::from(also_face) * actor::ward::HAT_ALSO_FACE);
                built_hats.push((id, group, flags, modl));
            }
            let hat_refs: Vec<(u32, u8, u8, &[u8])> = built_hats.iter().map(|(id, g, f, d)| (*id, *g, *f, d.as_slice())).collect();
            actor::ward::append_hats(ward, &hat_refs)
        })
        .collect()
}

/// The cast file of a place, and the numbers of its things in the story.
fn cast(tales: &Tales, made: &mut Made, place: &Place, colors: &[[f32; 3]; 3], space: usize, details: bool, kept: &Kept) -> Result<Cast, String> {
    let bodies: BTreeSet<u16> = place.cells.iter().flat_map(|c| made.comes.range((*c, 0)..=(*c, u16::MAX))).map(|c| c.1).collect();
    let talkers = if place.id == OUTDOORS { outdoor_talkers(&made.story) } else { BTreeSet::new() };
    if details && place.id == OUTDOORS {
        println!("  outdoor talker bodies at {TALKER_TRIANGLES} tris, machines at {MACHINE_TRIANGLES}: {}", bodies.iter().filter(|b| talkers.contains(b)).count());
    }
    let cost = |s: &[u32; 2]| gsmem::texture(s[0], s[1]) * bodies.len();
    // Outdoors there are many things of many kinds.
    let sheet = SHEETS.iter().find(|(s, things)| cost(s) + if place.id == OUTDOORS { FOR_THINGS_OUTDOORS } else { *things } <= space).unwrap_or(&SHEETS[3]).0;
    // The same model in the same size is one part.
    let mut kinds: BTreeMap<(String, u32), Vec<usize>> = BTreeMap::new();
    for t in made.own.iter().filter(|t| place.cells.contains(&t.place)) {
        if t.pictures.is_empty() { kinds.entry((t.model.clone(), t.scale.to_bits())).or_default().push(t.index); }
    }
    // What changes its picture has a part for each, one after the other.
    let changing: Vec<&Own> = made.own.iter().filter(|t| place.cells.contains(&t.place) && !t.pictures.is_empty()).collect();
    // Every weapon can be in somebody's hand anywhere, and the bag can lie anywhere, so these are the first parts of every cast.
    let mut arms: Vec<(String, u32)> = made.arms.iter().map(|a| (a.model.clone(), 1f32.to_bits())).chain(made.sack.iter().map(|s| (s.0.clone(), s.1.to_bits()))).collect();
    arms.sort();
    arms.dedup();
    let list: Vec<(String, u32)> = arms.iter().cloned().chain(kinds.keys().filter(|k| !arms.contains(k)).cloned()).collect();
    // In a room one stands before what is used and not taken: a machine, a card, a terminal.
    let used = |i: usize| place.id != OUTDOORS && matches!(made.story.placed[i].kind, PLACED_OTHER | PLACED_ACTIVATOR);
    let arm = |key: &(String, u32)| made.arms.iter().find(|a| a.model == key.0 && key.1 == 1f32.to_bits());
    let list: Vec<Kind> = list.iter().map(|key| Kind {
        model: key.0.clone(),
        scale: f32::from_bits(key.1),
        picture: None,
        near: kinds.get(key).is_some_and(|all| all.iter().any(|i| used(*i))),
        unseen: arm(key).map(|a| a.unseen.clone()).unwrap_or_default(),
        worn: arm(key).and_then(|a| a.worn.clone()),
    })
        .chain(changing.iter().flat_map(|t| std::iter::once(None).chain(t.pictures.iter().cloned().map(Some)).map(|picture| Kind { model: t.model.clone(), scale: t.scale, picture, near: used(t.index), ..Default::default() })))
        .collect();
    let people = cost(&sheet);
    let left = space.saturating_sub(people);
    // The models file, behind the part of each kind.
    let packed = kept(&format!("things {left} {} {list:?} {colors:?}", arms.len()), &|| {
        let t = things::build(tales.game, &list, arms.len(), left, colors);
        if details {
            t.notes.iter().for_each(|n| println!("    {n}"));
        }
        Ok([t.parts.iter().flat_map(|p| p.unwrap_or(NO_BODY).to_le_bytes()).collect(), (t.texture_bytes as u32).to_le_bytes().to_vec(), t.file].concat())
    })?;
    let (parts, rest) = packed.split_at(2 * list.len());
    let (textures, models) = rest.split_at(4);
    let mut shown = 0;
    let mut behind = list.len() - changing.iter().map(|t| 1 + t.pictures.len()).sum::<usize>();
    let part_of = |k: usize| u16::from_le_bytes([parts[2 * k], parts[2 * k + 1]]);
    let turns: Vec<(usize, u16, bool)> = changing.iter().map(|t| {
        let (first, all) = (part_of(behind), 1 + t.pictures.len());
        let whole = first != NO_BODY && (0..all).all(|k| part_of(behind + k) == first + k as u16);
        behind += all;
        (t.index, first, whole)
    }).collect();
    for (kind, part) in list.iter().zip(parts.as_chunks::<2>().0).filter(|k| k.0.picture.is_none()) {
        let part = u16::from_le_bytes(*part);
        for a in made.arms.iter().filter(|a| kind.scale == 1.0 && a.model == kind.model && part != NO_BODY) {
            made.story.weapons[a.weapon].part = part;
        }
        if made.sack.as_ref().is_some_and(|s| *s == (kind.model.clone(), kind.scale)) { made.story.settings.sack = part }
        let Some(of) = kinds.get(&(kind.model.clone(), kind.scale.to_bits())) else { continue };
        shown += usize::from(part != NO_BODY);
        of.iter().for_each(|&i| made.story.placed[i].model = part);
    }
    for (i, first, whole) in turns {
        if !whole { return Err(format!("{:08X} changes its picture, and one of them cannot be shown", made.own.iter().find(|t| t.index == i).map_or(0, |t| t.id))) }
        shown += 1;
        made.story.placed[i].model = first;
    }
    let mut graphics = people + u32::from_le_bytes(textures.try_into().expect("four bytes")) as usize;
    let screen = gsmem::texture(MACHINE_SCREEN[0], MACHINE_SCREEN[1]);
    let screens: BTreeSet<u16> = speaking_machines(&made.story, &talkers).into_iter().filter(|b| bodies.contains(b)).take(space.saturating_sub(graphics) / screen).collect();
    graphics += screens.len() * screen;
    // Outdoors, spend spare graphics memory (and <= 320 KiB of cast memory) upgrading named talkers and nearby humans off 128x64.
    let mut sheets: BTreeMap<u16, [u32; 2]> = bodies.iter().map(|b| (*b, sheet)).collect();
    let mut spare = if place.id == OUTDOORS { space.saturating_sub(graphics) } else { 0 };
    if place.id == OUTDOORS && sheet == SHEETS[3].0 {
        const MAX_EXTRA_CAST: usize = 320 << 10;
        let far = |body: u16| standing(&made.story, &place.cells).filter(|q| q.1 == body).map(|q| (q.2[0] - TOWN.0).hypot(q.2[1] - TOWN.1)).fold(f32::MAX, f32::min);
        let line_counts = {
            let mut counts: BTreeMap<u16, usize> = BTreeMap::new();
            for l in &made.story.lines {
                if let Some(p) = made.story.persons.iter().find(|p| p.form == l.speaker && p.flags & 4 == 0 && p.body != NO_BODY) {
                    *counts.entry(p.body).or_default() += 1;
                }
            }
            counts
        };
        let mut humans: Vec<u16> = bodies.iter().copied().filter(|&b| made.story.persons.iter().any(|p| p.body == b && p.flags & 4 == 0)).collect();
        humans.sort_by(|&a, &b| {
            let ta = talkers.contains(&a);
            let tb = talkers.contains(&b);
            tb.cmp(&ta)
                .then_with(|| if ta { line_counts.get(&b).copied().unwrap_or(0).cmp(&line_counts.get(&a).copied().unwrap_or(0)) } else { std::cmp::Ordering::Equal })
                .then_with(|| far(a).total_cmp(&far(b)))
                .then_with(|| a.cmp(&b))
        });
        let mid = SHEETS[2].0; // [128, 128]
        let big = SHEETS[1].0; // [256, 128]
        let step_mid = gsmem::texture(mid[0], mid[1]).saturating_sub(gsmem::texture(sheet[0], sheet[1]));
        let step_big = gsmem::texture(big[0], big[1]).saturating_sub(gsmem::texture(mid[0], mid[1]));
        let reserve = 2 * step_big; // reserve room to promote the top 2 talkers to 256x128
        let mut added = 0usize;
        for &b in &humans {
            if spare < step_mid + reserve || added + step_mid > MAX_EXTRA_CAST {
                break;
            }
            spare -= step_mid;
            added += step_mid;
            graphics += step_mid;
            sheets.insert(b, mid);
        }
        let top: Vec<u16> = humans.iter().copied().filter(|b| talkers.contains(b) && sheets[b] == mid).collect();
        for b in top {
            if spare < step_big || added + step_big > MAX_EXTRA_CAST {
                break;
            }
            spare -= step_big;
            added += step_big;
            graphics += step_big;
            sheets.insert(b, big);
        }
        if details {
            let n_big = sheets.values().filter(|&&s| s == big).count();
            let n_mid = sheets.values().filter(|&&s| s == mid).count();
            println!("  screens with a sheet of their own: {}", screens.len());
            println!("  outdoor sheet promotion: {n_big} at 256x128, {n_mid} at 128x128 (+{} KiB, {} KiB graphics spare)", added / 1024, spare / 1024);
        }
    }
    let mut room_spare = if place.id != OUTDOORS { space.saturating_sub(graphics) } else { 0 };
    let upgraded: BTreeSet<u16> = if place.id != OUTDOORS && sheet == SHEETS[0].0 {
        let line_counts = {
            let mut counts: BTreeMap<u16, usize> = BTreeMap::new();
            for l in &made.story.lines {
                if let Some(p) = made.story.persons.iter().find(|p| p.form == l.speaker && p.flags & 4 == 0 && p.body != NO_BODY) {
                    *counts.entry(p.body).or_default() += 1;
                }
            }
            counts
        };
        let is_human = |b: u16| made.story.persons.iter().any(|p| p.body == b && p.flags & 4 == 0);
        let is_standing = |b: u16| standing(&made.story, &place.cells).any(|q| q.1 == b);
        let picked = room_face_upgrades(place.id, &bodies, sheet, room_spare, &is_human, &is_standing, &line_counts);
        let added = picked.len() * gsmem::texture(sheet[0], sheet[1]);
        graphics += added;
        room_spare = room_spare.saturating_sub(added);
        if details && !picked.is_empty() {
            println!("  room face upgrade (#205): {} bodies at 256x256 head + 256x256 body (+{} KiB, {} KiB graphics spare)", picked.len(), added / 1024, room_spare / 1024);
        }
        picked
    } else {
        BTreeSet::new()
    };
    let _ = (spare, room_spare, graphics);
    let triangles = triangles_of(&made.story, place, &talkers);
    let actors: Vec<(u16, (Vec<u8>, aims::Hung))> = bodies
        .par_iter()
        .map(|&b| {
            let options = actor::Options { triangles: triangles(b), sheet: sheets[&b], colors: *colors, ..Default::default() };
            let look = made.bodies[b as usize];
            let person = tales.person(&look)?;
            let is_upgraded = upgraded.contains(&b);
            let style = if is_upgraded {
                actor::Style { split_sheet: Some((sheet, sheet)), baked_light: true, shared_head: true, ..Default::default() }
            } else {
                actor::Style { own_screen: screens.contains(&b).then_some(MACHINE_SCREEN), ..Default::default() }
            };
            let cache_key = if is_upgraded || style.own_screen.is_some() {
                format!("actor {options:?} {style:?} {}", person.look())
            } else {
                format!("actor {options:?} {}", person.look())
            };
            let make = || {
                let (a, notes) = actor::make_person_styled(tales.game, &person, &options, &style).map_err(|e| format!("somebody of {:08X}: {e}", look.base))?;
                if details {
                    println!("    {:08X}: {}", look.base, notes.join("; "));
                }
                Ok(aims::with_bones(a.write()?, &a.hangs))
            };
            Ok((b, aims::without_bones(kept(&cache_key, &make)?)?))
        })
        .collect::<Result<_, String>>()?;

    // The same people without what one can take from them, on the bones of their own bodies.
    let bare = actors
        .par_iter()
        .map(|(b, (_, (_, hangs)))| {
            let look = made.bodies[usize::from(*b)];
            let has = carried(&made.story, *b);
            let mut all = vec![];
            for (gone, person) in tales.stripped(&look)? {
                let without = gone.map(|id| made.story.known_form(id).filter(|f| has.contains(f)).unwrap_or(0));
                if without.iter().zip(gone).any(|(f, id)| *f == 0 && id != 0) {
                    continue; // nobody can take that
                }
                // In a room that has large pictures theirs are half as large: they lie there, and what is left of graphics memory is little.
                let sheet = sheets[b];
                let split = upgraded.contains(b).then_some(([sheet[0], sheet[1] / 2], [sheet[0], sheet[1] / 2]));
                let sheet = if split.is_none() && place.id != OUTDOORS { [sheet[0].min(256), sheet[1].min(128)] } else { sheet };
                let options = actor::Options { triangles: triangles(*b), sheet, colors: *colors, ..Default::default() };
                let style = actor::Style { split_sheet: split, baked_light: split.is_some(), shared_head: split.is_some(), hangs: hangs.clone(), own_screen: screens.contains(b).then_some(MACHINE_SCREEN) };
                let file = kept(&format!("actor {options:?} {style:?} {}", person.look()), &|| {
                    let (a, notes) = actor::make_person_styled(tales.game, &person, &options, &style).map_err(|e| format!("somebody of {:08X} without {gone:08X?}: {e}", look.base))?;
                    if details {
                        println!("    {:08X} without {gone:08X?}: {}", look.base, notes.join("; "));
                    }
                    a.write()
                })?;
                all.push(under::Bare { body: *b, without, file });
            }
            Ok(all)
        })
        .collect::<Result<Vec<Vec<under::Bare>>, String>>()?
        .concat();

    let files: Vec<(u16, &[u8])> = actors.iter().map(|(b, f)| (*b, &f.0[..])).collect();
    let file = story::cast(&files, Some(models).filter(|m| !m.is_empty()));
    Ok(Cast { file, bodies, graphics, parts: shown, hung: actors.into_iter().map(|a| a.1 .1).collect(), bare })
}

/// What all of those with a body have on them at the start, as story forms: what one of them never had cannot be lost.
fn carried(s: &Story, body: u16) -> BTreeSet<story::Form> {
    let of = |p: &story::Person| s.links[usize::from(p.first_item)..].iter().step_by(2).take(usize::from(p.items)).copied().collect::<BTreeSet<_>>();
    s.persons.iter().filter(|p| p.body == body).map(of).reduce(|a, b| &a & &b).unwrap_or_default()
}

/// Extra GS VRAM kept free in rooms so `SHEET_MAP` (max 256x128, 33 KiB) always fits when the map tab opens.
const MAP_RESERVE: usize = 33 << 10;

/// Chooses human room bodies to upgrade from one `256x256` sheet to split `256x256` head + `256x256` body
/// with baked bump/AO and shared head. Outdoors (`CAST11`) and rooms below `256x256` stay untouched.
fn room_face_upgrades(
    place_id: u32,
    bodies: &BTreeSet<u16>,
    sheet: [u32; 2],
    mut spare: usize,
    is_human: &dyn Fn(u16) -> bool,
    is_standing: &dyn Fn(u16) -> bool,
    line_counts: &BTreeMap<u16, usize>,
) -> BTreeSet<u16> {
    let mut out = BTreeSet::new();
    if place_id == OUTDOORS || sheet != SHEETS[0].0 {
        return out;
    }
    let step = gsmem::texture(sheet[0], sheet[1]);
    let mut humans: Vec<u16> = bodies.iter().copied().filter(|&b| is_human(b)).collect();
    humans.sort_by(|&a, &b| {
        is_standing(b)
            .cmp(&is_standing(a))
            .then_with(|| line_counts.get(&b).copied().unwrap_or(0).cmp(&line_counts.get(&a).copied().unwrap_or(0)))
            .then_with(|| a.cmp(&b))
    });
    for b in humans {
        if spare < step + MAP_RESERVE {
            break;
        }
        spare -= step;
        out.insert(b);
    }
    out
}

/// How many triangles each body gets in that place.
fn triangles_of(s: &Story, place: &Place, talkers: &BTreeSet<u16>) -> impl Fn(u16) -> usize {
    let each = (PEOPLE_TRIANGLES / standing(s, &place.cells).count().max(1)).clamp(600, 1800);
    let least = least_triangles(s, talkers);
    move |body| each.max(least.get(&body).copied().unwrap_or(0))
}

/// So many triangles at least for each of those who talk.
fn least_triangles(s: &Story, talkers: &BTreeSet<u16>) -> BTreeMap<u16, usize> {
    let machines = speaking_machines(s, talkers);
    talkers.iter().map(|&b| (b, if machines.contains(&b) { MACHINE_TRIANGLES } else { TALKER_TRIANGLES })).collect()
}

/// Those of them who are no people.
fn speaking_machines(s: &Story, talkers: &BTreeSet<u16>) -> BTreeSet<u16> {
    talkers.iter().copied().filter(|b| s.persons.iter().any(|p| p.body == *b && p.flags & 4 != 0)).collect()
}

/// The speech file. What cannot be packed is only read, and the others keep numbers without gaps.
fn say(game: &gamedata::Game, made: &mut Made, kept: &Kept) -> Result<(Vec<u8>, Vec<u8>), String> {
    let all: &[Recording] = &made.clips;
    // The file, behind a byte for each recording: whether it is there.
    let packed = kept(&format!("speech {RATE} {all:?}"), &|| {
        let voices = game.voices().map_err(|e| format!("The recordings cannot be read: {e}."))?;
        let clips: Vec<Option<Clip>> = all.par_iter().map(|&l| speech::record::clip(&voices, l, RATE).ok().map(|c| c.0)).collect();
        let there: Vec<u8> = clips.iter().map(|c| u8::from(c.is_some())).collect();
        Ok([there, clip::build(&clips.into_iter().flatten().collect::<Vec<_>>())].concat())
    })?;
    let (there, file) = packed.split_at(all.len());
    let numbers = without_gaps(there);
    for v in made.story.voiced.iter_mut().filter(|v| v.clip != NO_CLIP) {
        v.clip = numbers[v.clip as usize];
    }
    let spoken: Vec<Recording> = all.iter().zip(there).filter(|t| *t.1 == 1).map(|t| *t.0).collect();
    let acts = kept(&format!("acts {spoken:?}"), &|| {
        let tales = game.tales().map_err(|e| format!("The game's story cannot be read: {e}."))?;
        Ok(actor::gesture::build(game, &tales.manners(&spoken))?.0)
    })?;
    Ok((file.to_vec(), acts))
}

/// The number of each that is there (1) among those that are.
fn without_gaps(there: &[u8]) -> Vec<u32> {
    let mut next = 0;
    there.iter().map(|&t| if t == 1 { next += 1; next - 1 } else { NO_CLIP }).collect()
}

/// Who stands in one of `cells` at the start, except the player: form number, body, place.
fn standing<'a>(s: &'a Story, cells: &'a [u32]) -> impl Iterator<Item = (u32, u16, [f32; 3])> + 'a {
    let here = s.placed.iter().filter(|q| q.kind == 1 && q.form != s.known.player && cells.contains(&s.forms[q.place as usize].id));
    here.map(|q| (s.forms[q.form as usize].id, s.persons[s.forms[q.base as usize].index as usize].body, q.at))
}

/// Whether there is something to stand on where the game puts somebody: a little above, or not far below.
fn floor(room: &Room, at: [f32; 3]) -> bool {
    room.collision.triangles.iter().any(|t| {
        let [a, b, c] = *t;
        let side = |p: [f32; 3], q: [f32; 3]| (q[0] - p[0]) * (at[1] - p[1]) - (q[1] - p[1]) * (at[0] - p[0]);
        let (u, v, w) = (side(b, c), side(c, a), side(a, b));
        let sum = u + v + w;
        if sum == 0.0 || [u, v, w].iter().any(|s| s * sum < 0.0) {
            return false;
        }
        let z = (a[2] * u + b[2] * v + c[2] * w) / sum;
        (-60.0..=200.0).contains(&(at[2] - z))
    })
}

/// The engine's own checks of every file, whether everything has its place, and a table of numbers. What cannot be played is an error.
/// The last place and cast are the land's.
fn check(made: &Made, story: &[u8], places: &[Place], files: &[Vec<u8>], rooms: &[Room], (land, beside, terrain): (&Outdoors, &[u8], &[u8]), casts: &[Cast], looks: &[Vec<u8>], sounds: &bank::Bank, numbers: bool) -> Result<(), String> {
    storycheck::check(story).map_err(|e| format!("The engine does not take the story: {e}."))?;
    playcheck::hearing::check(&sounds.file).map_err(|e| format!("The engine does not take the sounds: {e}."))?;
    let own = Aligned::new(&figures::build());
    let expected_armors = reachable_armors(&made.story);
    check_looks_complete(looks, &expected_armors)?;
    let entries: Vec<&[u8]> = looks.iter().map(|l| actor::ward::largest_entry(l)).collect::<Result<_, _>>()?;
    let largest = entries.iter().copied().max_by_key(|l| l.len());
    let mine = largest.map(Aligned::new);
    let hat_bytes = looks
        .iter()
        .filter_map(|l| actor::ward::read_hats(l).ok())
        .map(|hs| {
            let mut sz: Vec<usize> = hs.iter().map(|h| (h.bytes as usize).next_multiple_of(actor::ward::SECTOR)).collect();
            sz.sort_unstable();
            sz.iter().rev().take(2).sum::<usize>()
        })
        .max()
        .unwrap_or(0);
    let mine_bytes = largest.map_or(0, |l| l.len().next_multiple_of(actor::ward::SECTOR)) + if hat_bytes > 0 { 2 * hat_bytes + 4096 } else { 0 };
    let mine_graphics = mine_graphics();
    let s = &made.story;
    let mut wrong = vec![];
    if numbers {
        println!("\n  n  number    triangles  bodies  parts  graphics, KiB          memory, KiB");
        println!("                                         room  cast   left   room   cast  packets   left");
        println!("                                         (of the land: as one sees it, and two of the largest pieces beside it)");
    }
    let (frame, terrain) = (Aligned::new(beside), Aligned::new(terrain));
    for (i, (p, c)) in places.iter().zip(casts).enumerate() {
        let cast = Aligned::new(&c.file);
        let room = files.get(i).map(|f| Aligned::new(f));
        let good = room.as_ref().map_or_else(|| playcheck::check_land(&frame), playcheck::check_room).and_then(|()| playcheck::check_cast(&cast));
        if let Err(e) = good {
            wrong.push(format!("{}: {e}", id_of(p.id)));
            continue;
        }
        let (graphics, triangles, size, packets) = match room.as_ref().zip(rooms.get(i)) {
            Some((file, r)) => (graphics(r), r.triangles(), files[i].len(), playcheck::memory(file, &cast, &own, DRAWN, mine.as_ref()) as usize),
            None => {
                let two = 2 * u32::from_le_bytes(beside[72..76].try_into().expect("four bytes")) as usize;
                (land.graphics, land.triangles, two + playcheck::memory_terrain(&terrain) as usize, playcheck::memory_outdoors(&frame, &cast, &own, DRAWN, mine.as_ref()) as usize - two)
            }
        };
        let memory = size + c.file.len() + mine_bytes + packets + sounds.stays[i];
        let k = |n: usize| n.div_ceil(1024);
        if numbers { println!(
            "{i:>3}  {:08X}  {:>9}  {:>6}  {:>5}  {:>5} {:>5}  {:>5}  {:>5}  {:>5}  {:>7}  {:>5}",
            p.id, triangles, c.bodies.len(), c.parts, k(graphics), k(c.graphics), k(GRAPHICS.saturating_sub(graphics + c.graphics + mine_graphics)),
            k(size), k(c.file.len()), k(packets), k(MEMORY.saturating_sub(memory))
        ) }
        if graphics + c.graphics + mine_graphics > GRAPHICS {
            wrong.push(format!("{} needs {} KiB of graphics memory, there are {}", id_of(p.id), k(graphics + c.graphics + mine_graphics), k(GRAPHICS)));
        }
        if c.bodies.len() > MOST_BODIES {
            wrong.push(format!("{} has {} bodies in its cast, the engine takes {MOST_BODIES}", id_of(p.id), c.bodies.len()));
        }
        if memory > MEMORY {
            wrong.push(format!("{} needs {} KiB of memory, there are {}", id_of(p.id), k(memory), k(MEMORY)));
        }
        let bare = standing(s, &p.cells).filter(|q| playcheck::body_in_cast(&cast, q.1).is_none());
        wrong.extend(bare.map(|q| format!("{:08X} stands in {} without a body", q.0, id_of(p.id))));
    }
    // Who stands there at the start, and where one comes out of a door.
    let mut floors: Vec<String> = vec![];
    for (i, p) in places.iter().enumerate() {
        let here = |f: u16| f != 0 && p.cells.contains(&s.forms[f as usize].id);
        let stand: Vec<[f32; 3]> = standing(s, &p.cells).map(|q| q.2).collect();
        let arrive: Vec<[f32; 3]> = s.placed.iter().filter(|q| q.kind == 4 && here(q.other)).map(|q| q.half).collect();
        let mut pieces: BTreeMap<usize, Option<Room>> = BTreeMap::new();
        let mut air = |of: &[[f32; 3]]| {
            let stands = |at: &[f32; 3]| match rooms.get(i) {
                Some(r) => floor(r, *at),
                None => land.at(*at).is_some_and(|d| pieces.entry(d.start).or_insert_with(|| Room::read(&land.file[d]).ok()).as_ref().is_some_and(|r| floor(r, *at))),
            };
            of.iter().map(stands).filter(|s| !s).count()
        };
        let (people, ways) = (air(&stand), air(&arrive));
        if people + ways > 0 {
            floors.push(format!("{}: {people} of {} people and {ways} of {} ways in", id_of(p.id), stand.len(), arrive.len()));
        }
    }
    let room_of = |f: u16| if f == 0 { NO_ROOM } else { s.places[s.forms[f as usize].index as usize].room };
    let ways: Vec<bool> = s.placed.iter().filter(|q| q.kind == 4 && q.other != 0 && room_of(q.place) != NO_ROOM).map(|q| room_of(q.other) != NO_ROOM).collect();
    let unseen = made.own.iter().filter(|t| s.placed[t.index].model == NO_BODY).count();
    let silent = s.voiced.iter().filter(|v| v.clip == NO_CLIP).count();
    if numbers {
        println!("\nDoors: {} of {} lead to a place on this disc.", ways.iter().filter(|w| **w).count(), ways.len());
        println!("Things with a model of their own: {}, {unseen} of them with nothing to show. Recordings: {}, {silent} missing.", made.own.len(), s.voiced.len());
        println!("Without a floor under them: {}.", if floors.is_empty() { "none".into() } else { floors.join("; ") });
    }
    if wrong.is_empty() { Ok(()) } else { Err(format!("The disc would not work:\n{}", wrong.join("\n"))) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use room::{Alpha, Collision, Mesh};
    use story::{Kind, Person, Placed};

    #[test]
    fn clips_have_no_gaps() {
        assert_eq!(without_gaps(&[1, 0, 1, 1]), [0, NO_CLIP, 1, 2]);
    }

    #[test]
    fn a_floor_is_near_the_feet() {
        let square = [[0.0, 0.0, 10.0], [100.0, 0.0, 10.0], [0.0, 100.0, 10.0]];
        let room = Room::build([0.0; 3], 0.0, vec![], &[] as &[Mesh], Collision::build(&[square]).unwrap());
        let at = |x: f32, z: f32| floor(&room, [x, 20.0, z]);
        assert_eq!([at(20.0, 12.0), at(20.0, 0.0), at(20.0, 400.0), at(20.0, -100.0), at(90.0, 12.0)], [true, true, false, false, false]);
    }

    /// 27.6: what is put down can be seen: the bag is there, stands on the floor, is small, and takes little from the others of a cast.
    /// The machine that every player uses first: its letters lie behind a pane, and one reads them from a step away.
    /// `FNVPS2_ROOM`: the room as it is on a disc, else it is made; `FNVPS2_CAST`: where its cast is written, to look at.
    #[test]
    #[ignore = "needs the player's own game install"]
    fn the_machine_of_the_first_room_can_be_read() {
        let base = open_base(std::path::Path::new(&std::env::var("FNVPS2_GAME").expect("set FNVPS2_GAME"))).unwrap();
        let tales = base.tales().unwrap();
        let mut made = tales.make(&Scope::opening()).unwrap();
        let place = Place { id: made.rooms[0], cells: vec![made.rooms[0]] };
        let room = std::env::var("FNVPS2_ROOM").map_or_else(|_| {
            let options = Options { without: in_place(&made.own, &place), loose: in_place(&made.loose, &place), as_placed: true, ..Options::default() };
            Rooms::new(&base).unwrap().room(&id_of(place.id), &options).unwrap().0.write()
        }, |f| std::fs::read(f).unwrap());
        let room = Room::read(&room).unwrap();
        let colors = base.places().unwrap().grade(place.id).texture();
        let space = GRAPHICS - graphics(&room) - gsmem::texture(MINE.sheet[0], MINE.sheet[1]);
        let made_now = cast(&tales, &mut made, &place, &colors, space, true, &|_, make| make()).unwrap();
        println!("graphics memory: {} of {space} for the cast; the file {} bytes", made_now.graphics, made_now.file.len());
        assert!(made_now.graphics <= space);
        for t in made.own.iter().filter(|t| t.place == place.id && matches!(made.story.placed[t.index].kind, PLACED_OTHER | PLACED_ACTIVATOR)) {
            println!("one stands before {:08X}, part {}", t.id, made.story.placed[t.index].model);
        }
        if let Ok(f) = std::env::var("FNVPS2_CAST") { std::fs::write(f, &made_now.file).unwrap() }
        let at = made_now.file.windows(8).position(|w| w == b"MODL\x02\0\0\0").unwrap();
        let (textures, parts) = room::model::read(&made_now.file[at..]).unwrap();
        let machine = made.own.iter().find(|t| t.id == 0x0010_4C13).expect("the machine");
        let part = &parts[made.story.placed[machine.index].model as usize];
        let clear = part.iter().position(|b| textures[b.0].alpha == Alpha::Blend).expect("a pane");
        assert!(clear > 0 && part[clear..].iter().all(|b| textures[b.0].alpha == Alpha::Blend));
        let solid: BTreeSet<usize> = part[..clear].iter().map(|b| b.0).collect();
        assert!(solid.iter().all(|&t| textures[t].width == 256), "{solid:?}");
        assert!(part[..clear].iter().map(|b| b.1.len() / 3).sum::<usize>() > 3000);
    }

    #[test]
    #[ignore = "needs the player's own game install"]
    fn the_bag_can_be_seen() {
        let base = open_base(std::path::Path::new(&std::env::var("FNVPS2_GAME").expect("set FNVPS2_GAME"))).unwrap();
        let tales = base.tales().unwrap();
        let made = tales.make(&Scope::opening()).unwrap();
        let (model, scale) = made.sack.clone().expect("a bag");
        let read = convert::model::read(&tales.game.model(&model).unwrap());
        let points = || read.parts.iter().flat_map(|p| p.positions.iter().map(|q| q.map(|v| v * scale)));
        let (low, high): ([f32; 3], [f32; 3]) = (std::array::from_fn(|a| points().map(|q| q[a]).fold(f32::MAX, f32::min)), std::array::from_fn(|a| points().map(|q| q[a]).fold(f32::MIN, f32::max)));
        println!("the bag: from {low:?} to {high:?}");
        assert!(low[2].abs() < 1.0 && (15.0..45.0).contains(&high[2]) && (0..2).all(|a| high[a] - low[a] < 45.0));
        let mut list: Vec<things::Kind> = made.arms.iter().map(|a| a.model.clone()).collect::<BTreeSet<_>>().into_iter().map(|model| things::Kind { model, scale: 1.0, ..Default::default() }).collect();
        let without = things::build(tales.game, &list, list.len(), 1 << 20, &[[0.0; 3], [1.0; 3], [1.0; 3]]);
        list.push(things::Kind { model, scale, ..Default::default() });
        let with = things::build(tales.game, &list, list.len(), 1 << 20, &[[0.0; 3], [1.0; 3], [1.0; 3]]);
        let size = |t: &things::Things| (t.triangles, t.texture_bytes, t.file.len());
        println!("{} models of weapons: triangles, pictures, bytes {:?}; with the bag {:?}", list.len() - 1, size(&without), size(&with));
        assert_eq!(with.parts.last(), Some(&Some(list.len() as u16 - 1)));
        assert!(with.triangles > without.triangles && with.triangles < without.triangles + 400 && with.file.len() < without.file.len() + (32 << 10));
    }

    /// One weapon floated a metre before the hand, one lay across it. Whatever is held touches the place where it is held: the bone that weapons hang
    /// on, or the hand itself for what is worn.
    #[test]
    #[ignore = "needs the player's own game install"]
    fn every_weapon_is_in_the_hand() {
        let base = open_base(std::path::Path::new(&std::env::var("FNVPS2_GAME").expect("set FNVPS2_GAME"))).unwrap();
        let tales = base.tales().unwrap();
        let made = tales.make(&Scope::opening()).unwrap();
        let list: Vec<things::Kind> = made.arms.iter().map(|a| things::Kind { model: a.model.clone(), scale: 1.0, unseen: a.unseen.clone(), worn: a.worn.clone(), ..Default::default() }).collect();
        let t = things::build(tales.game, &list, list.len(), 1 << 20, &gamedata::Grade::NONE.by);
        let (_, parts) = room::model::read(&t.file).unwrap();
        // From the origin to the nearest and the farthest point of a surface; a long handle has corners at its ends only.
        let far = |part: usize| parts[part].iter().flat_map(|b| b.1.chunks(3)).flat_map(|t| {
            let at: Vec<[f32; 3]> = t.iter().map(|v| v.position).collect();
            (0..=32).flat_map(|a| (0..=32 - a).map(move |b| [a, b, 32 - a - b].map(|w| w as f32 / 32.0))).map(move |w| (0..3).map(|k| (0..3).map(|c| at[c][k] * w[c]).sum::<f32>().powi(2)).sum::<f32>().sqrt())
        }).fold([f32::MAX, 0.0f32], |[l, h], d| [l.min(d), h.max(d)]);
        let worn: Vec<&[u8]> = t.file[40..64].chunks(4).filter(|w| w[1] > 0).collect();
        assert_eq!(worn.len(), made.arms.iter().filter(|a| a.worn.is_some()).count());
        let mut wrong = vec![];
        for (i, a) in made.arms.iter().enumerate() {
            let id = made.story.forms[usize::from(made.story.weapons[a.weapon].item)].id;
            let held: Vec<usize> = worn.iter().find(|w| usize::from(w[0]) == i).map_or(vec![i], |w| vec![w[1].into(), w[2].into()]);
            for part in held {
                let [near, far] = far(part);
                println!("{id:08X}: {near:.1} to {far:.1} from where it is held, {} triangles", parts[part].iter().map(|b| b.1.len() / 3).sum::<usize>());
                if part == 0 && i > 0 || near > 8.0 || a.worn.is_some() && far > 25.0 { wrong.push(format!("{id:08X}")); }
            }
        }
        assert!(wrong.is_empty(), "not in the hand: {wrong:?}");
    }

    #[test]
    #[ignore = "needs the player's own game install"]
    fn all_146_loading_tips_keep_safe_margin() {
        let folder = std::env::var("FNVPS2_GAME").expect("set FNVPS2_GAME");
        let base = open_base(std::path::Path::new(&folder)).unwrap();
        let disc_rooms = [0x0010_3DF9, 0x0010_55E1, 0x0010_5619, 0x0010_5659, 0x0010_57F1, 0x0010_5CF7, 0x0010_6185, 0x0010_8F39, 0x0010_9038, 0x0010_AAFC, 0x0015_3159];
        let disc_grids = [(OUTDOORS, [-21, -15], [-5, 2]), (OUTDOORS, [-16, -15], [3, 3])];
        let load_set = base.loading_pages(&disc_rooms, &disc_grids, true).unwrap();
        let small = &roomtool::font::letters(roomtool::font::OURS).unwrap()[0];
        let pic_index: BTreeMap<&str, usize> = load_set.pictures.iter().enumerate().map(|(i, p)| (p.path.as_str(), i)).collect();
        let images: Vec<roomtool::loads::PageImage> = load_set.pictures.iter().map(|p| roomtool::loads::PageImage { rgba: p.rgba.clone() }).collect();
        let lrecords: Vec<roomtool::loads::PageRecord> = load_set
            .pages
            .iter()
            .filter_map(|p| {
                let &image = pic_index.get(p.texture.as_str())?;
                Some(roomtool::loads::PageRecord { form_id: p.form_id, image, text: p.text.clone(), locations: vec![] })
            })
            .collect();
        let tip_box = roomtool::loads::TipBox::from_lsct(load_set.style.x, load_set.style.y, load_set.style.width, load_set.style.height, load_set.style.color, load_set.style.alignment, 0, small.line);
        let loads = roomtool::loads::write(&roomtool::loads::LoadsInput { box_style: tip_box, images, records: lrecords, emblem: None }, small).unwrap();
        assert_eq!(loads.kept_records, 146);
        let pad = 16i32; // LOADS_TIP_PAD / menu INSIDE
        let (safe_l, safe_r, safe_t, safe_b) = (38i32, 602i32, 28i32, 418i32);
        let bx0 = i32::from(tip_box.x) - pad;
        let bx1 = i32::from(tip_box.x + tip_box.w) + pad;
        let by0 = i32::from(tip_box.y) - pad;
        let by1 = i32::from(tip_box.y) + i32::from(tip_box.max_lines) * (small.line as i32) + pad;
        assert!(bx0 >= safe_l && bx1 <= safe_r && by0 >= safe_t && by1 <= safe_b, "band ({bx0},{by0})-({bx1},{by1}) outside safe screen box");
        let head = roomtool::loads::check_file(&loads.data, small).unwrap();
        assert_eq!(head.recs.len(), 146);
        // Check every one of the 146 kept tip entries fits within the padded band with >= 16 px UI margin on all sides.
        for rec in &head.recs {
            let p = &head.pics[usize::from(rec.pic)];
            let blk = &loads.data[p.sector as usize * 2048..p.sector as usize * 2048 + p.bytes as usize];
            let tips_off = u32::from_le_bytes(blk[12..16].try_into().unwrap()) as usize;
            let ent = &blk[32 + usize::from(rec.tip) * 12..][..12];
            let rel = u32::from_le_bytes(ent[4..8].try_into().unwrap()) as usize;
            let tlen = u16::from_le_bytes(ent[8..10].try_into().unwrap()) as usize;
            let lines = u16::from_le_bytes(ent[10..12].try_into().unwrap()) as i32;
            assert!(lines >= 1 && lines <= i32::from(tip_box.max_lines));
            assert!(tips_off + rel + tlen < blk.len());
            let tip_y1 = i32::from(tip_box.y) + lines * (small.line as i32);
            assert!(i32::from(tip_box.x) - bx0 >= pad && bx1 - i32::from(tip_box.x + tip_box.w) >= pad);
            assert!(i32::from(tip_box.y) - by0 >= pad && by1 - tip_y1 >= pad);
        }
    }

    #[test]
    fn who_stands_there_is_found_but_not_the_player() {
        let mut s = Story::new();
        let place = s.define(0x10, Kind::Place, 0);
        let other = s.define(0x11, Kind::Place, 1);
        let potter = s.define(0x20, Kind::Person, 0);
        s.persons.push(Person { body: 7, ..Default::default() });
        for (i, (id, place)) in [(0x30, place), (0x31, other), (0x14, place)].into_iter().enumerate() {
            let form = s.define(id, Kind::Placed, i);
            s.placed.push(Placed { form, base: potter, place, kind: 1, at: [id as f32; 3], ..Default::default() });
            s.known.player = form;
        }
        assert_eq!(standing(&s, &[0x10]).collect::<Vec<_>>(), [(0x30, 7, [48.0; 3])]);
        assert_eq!(standing(&s, &[0x10, 0x11]).count(), 2);
    }

    #[test]
    fn reachable_body_armour_is_packed_into_player_me() {
        let mut s = Story::new();
        let mut add_item = |id: u32, kind: u8, body: u16| {
            let form = s.define(id, Kind::Item, s.items.len());
            s.items.push(story::Item { form, kind, body, ..Default::default() });
            form
        };
        let in_world = add_item(0x0003_4124, 2, 1);
        let in_chest = add_item(0x0001_CBDB, 2, 1);
        let on_npc = add_item(0x0001_BA00, 2, 2);
        let in_script = add_item(0x0010_4184, 2, 1);
        let in_list = add_item(0x0002_0423, 2, 1);
        let in_nested_list = add_item(0x000A_472F, 2, 1);
        let in_recipe_out = add_item(0x000E_F1CB, 2, 1);
        let in_recipe_in = add_item(0x000E_F1CC, 2, 1);
        let _unused = add_item(0x0009_9999, 2, 1);
        let _helmet = add_item(0x0008_8888, 2, 0);
        let _not_armour = add_item(0x0007_7777, 1, 1);

        let world_ref = s.define(0x100, Kind::Placed, 0);
        s.placed.push(Placed { form: world_ref, base: in_world, ..Default::default() });
        let (first_chest, _) = s.links([in_chest, 1]);
        s.things.push(story::Thing { first_item: first_chest, items: 1, ..Default::default() });
        let (first_npc, _) = s.links([on_npc, 1]);
        s.persons.push(Person { first_item: first_npc, items: 1, ..Default::default() });
        s.place(&story::Piece::new().int(i32::from(in_script)));
        s.place(&story::Piece::new().int(i32::from(_helmet)).int(i32::from(_not_armour)));

        let outer_list = s.define(0x200, Kind::List, s.lists.len());
        let (l_first, l_count) = s.links([in_list]);
        s.lists.push(story::ListEntry { first: l_first, count: l_count as u16 });
        let inner_list = s.define(0x201, Kind::List, s.lists.len());
        // Include a self-cycle to verify the seen guard terminates.
        let (n_first, n_count) = s.links([in_nested_list, outer_list, inner_list]);
        s.lists.push(story::ListEntry { first: n_first, count: n_count as u16 });
        let (r_first, _) = s.links([in_recipe_in, 1, in_recipe_out, 1]);
        s.recipes.push(story::Recipe { form: 0, name: 0, category: 0, subcategory: 0, first: r_first, takes: 1, gives: 1, skill: 0, level: 0, condition: 0 });

        assert_eq!(
            reachable_armors(&s),
            vec![0x0001_BA00, 0x0001_CBDB, 0x0002_0423, 0x0003_4124, 0x000A_472F, 0x000E_F1CB, 0x0010_4184]
        );
    }

    #[test]
    fn check_looks_complete_refuses_missing_armour_or_bad_entry() {
        let make_actr = |corners: u32, height: f32| {
            let mut v = vec![0u8; 128];
            v[..4].copy_from_slice(b"ACTR");
            v[16..20].copy_from_slice(&corners.to_le_bytes());
            v[76..80].copy_from_slice(&height.to_le_bytes());
            v
        };
        let arms = make_actr(30, 0.0);
        let with = |body: Vec<u8>| if HANDS.is_some() { actor::ward::with_hands(&body, &arms) } else { body };
        let (bare, suit_a, nan_suit) = (with(make_actr(100, 126.0)), with(make_actr(100, 127.0)), with(make_actr(100, f32::NAN)));
        if HANDS.is_some() {
            let handless = actor::ward::pack(&[(0, &make_actr(100, 126.0))]).unwrap();
            assert!(check_looks_complete(&[handless], &[]).unwrap_err().contains("arms"));
        }
        let packed = actor::ward::pack(&[(0, &bare), (0x0010_4184, &suit_a)]).unwrap();
        assert!(check_looks_complete(std::slice::from_ref(&packed), &[0x0010_4184]).is_ok());
        assert!(check_looks_complete(std::slice::from_ref(&packed), &[0x0010_4184, 0x0002_0423]).is_err());
        assert!(check_looks_complete(std::slice::from_ref(&bare), &[0x0010_4184]).is_err());
        let with_nan = actor::ward::pack(&[(0, &bare), (0x0010_4184, &nan_suit)]).unwrap();
        assert!(check_looks_complete(std::slice::from_ref(&with_nan), &[0x0010_4184]).is_err());
        let both = check_looks_complete(&[with_nan, bare], &[0x0010_4184]).unwrap_err();
        assert!(both.contains("ME00.DAT") && both.contains("ME01.DAT"), "expected all broken looks reported, got:\n{both}");
    }

    #[test]
    #[ignore = "needs the game"]
    fn two_looks_come_out_the_same_with_one_job_or_six() {
        let root = std::path::PathBuf::from(std::env::var("FNVPS2_GAME").expect("FNVPS2_GAME"));
        let base = open_base(&root).unwrap();
        let tales = base.tales().unwrap();
        let two = [(0x0000_0019, false), (0x0000_0019, true)];
        let armors = [0x000E_E47B, 0x0010_4184, 0x000A_472F, 0x0002_0423];
        let uncached = |_: &str, make: &dyn Fn() -> Result<Vec<u8>, String>| make();
        let one = build_looks(&tales, &two, &armors, &[], &gamedata::Grade::NONE.by, 1, false, &uncached).unwrap();
        let six = build_looks(&tales, &two, &armors, &[], &gamedata::Grade::NONE.by, 6, false, &uncached).unwrap();
        assert_eq!(one, six);
        check_looks_complete(&six, &armors).unwrap();
    }

    #[test]
    #[ignore = "needs the game and cache"]
    fn measure_changed_outfits_and_people_against_cache() {
        let root = std::path::PathBuf::from(std::env::var("FNVPS2_GAME").expect("FNVPS2_GAME"));
        let cache_dir = std::path::PathBuf::from(std::env::var("FNVPS2_CACHE").expect("FNVPS2_CACHE"));
        let old_key = std::env::var("FNVPS2_OLD_KEY").unwrap_or_else(|_| "525ac0f98aad4bee".into());
        let cache = Cache::open(&cache_dir, &describe(&root, &(), &converter())).unwrap();
        let solid = Cache::open(&cache_dir, &describe(&root, &(), &ground())).unwrap();
        let base = open_base(&root).unwrap();
        let tales = base.tales().unwrap();
        let mut made = tales.make(&Scope::opening()).unwrap();
        let places: Vec<Place> = made.rooms.iter().map(|&id| Place { id, cells: vec![id] }).collect();
        let outside = Place { id: OUTDOORS, cells: made.land.clone() };
        let rooms = Rooms::new(&base).unwrap();
        let there = base.places().unwrap();
        let day = there.day(WORLD, [TOWN.0, TOWN.1], gamedata::HOUR).unwrap_or_default();
        let colors = |place: u32| if place == OUTDOORS { day.grade } else { there.grade(place) }.texture();
        let squares: BTreeMap<u32, (i32, i32)> = there.cells().iter().filter_map(|c| Some((c.id, c.grid?))).collect();
        let keep_in = |c: &Cache, name: &str, make: &dyn Fn() -> Result<Vec<u8>, String>| -> Result<Vec<u8>, String> {
            if let Some(d) = c.get_part(name) {
                return Ok(d);
            }
            let d = make()?;
            let _ = c.put_part(name, &d);
            Ok(d)
        };
        let files: Vec<Vec<u8>> = places
            .iter()
            .map(|p| {
                let options = Options { without: in_place(&made.own, p), loose: in_place(&made.loose, p), as_placed: true, ..Options::default() };
                keep_in(&solid, &format!("room {:08X} {options:?}", p.id), &|| rooms.room(&id_of(p.id), &options).map(|(r, _)| r.write()).map_err(|e| e.to_string()))
            })
            .collect::<Result<_, _>>()
            .unwrap();
        let grid: Vec<(i32, i32)> = made.land.iter().filter_map(|c| squares.get(c).copied()).collect();
        let end = |f: &dyn Fn(i32, i32) -> i32| Some((grid.iter().map(|g| g.0).reduce(f)?, grid.iter().map(|g| g.1).reduce(f)?));
        let area = end(&i32::min).zip(end(&i32::max)).unwrap();
        let land = land::make(&base, WORLD, area, ([TOWN.0, TOWN.1], 0.0), (&in_place(&made.own, &outside), &in_place(&made.loose, &outside)), &day, &solid).unwrap();
        let read: Vec<Room> = files.iter().map(|f| Room::read(f)).collect::<Result<_, _>>().unwrap();
        let _ = loose(&mut made, &places, &read, &land).unwrap();

        let in_outdoors = std::sync::atomic::AtomicBool::new(false);
        let seen = std::sync::Mutex::new(BTreeMap::<u64, (&'static str, bool, bool, u32, f32, u32, f32)>::new());
        let actr_stats = |b: &[u8]| (u32::from_le_bytes(b[16..20].try_into().unwrap()) / 3, f32::from_le_bytes(b[76..80].try_into().unwrap()));
        let recording = |name: &str, make: &dyn Fn() -> Result<Vec<u8>, String>| -> Result<Vec<u8>, String> {
            let data = keep_in(&cache, name, make)?;
            let kind = if name.starts_with("player ") { Some("player") } else if name.starts_with("actor ") { Some("actor") } else { None };
            if let Some(kind) = kind {
                let h = crate::cache::hash(name.as_bytes());
                let old_path = cache_dir.join(format!("{h:016x}-{old_key}.part"));
                let old_bytes = std::fs::read(&old_path).map_err(|e| format!("missing baseline cache {}: {e}", old_path.display()))?;
                let old_body = &old_bytes[24..];
                let changed = old_body != data.as_slice();
                let (ot, oh) = actr_stats(old_body);
                let (nt, nh) = actr_stats(&data);
                let outdoors = in_outdoors.load(std::sync::atomic::Ordering::Relaxed);
                seen.lock().unwrap().entry(h).or_insert((kind, outdoors, changed, ot, oh, nt, nh));
            }
            Ok(data)
        };
        let expected_armors = reachable_armors(&made.story);
        let races: Vec<u32> = made.story.forms.iter().filter(|f| f.kind == story::Kind::Race as u8 && f.flags & 1 != 0).map(|f| f.id).collect();
        let mine_opts = actor::Options { colors: colors(OUTDOORS), ..MINE };
        let mut outfit_labels = BTreeMap::<u64, String>::new();
        for &race in &races {
            for female in [false, true] {
                for armor in std::iter::once(0u32).chain(expected_armors.iter().copied()) {
                    let person = if armor == 0 { tales.player(race, female).unwrap() } else { tales.player_wearing(race, female, armor).unwrap() };
                    let h = crate::cache::hash(format!("player {mine_opts:?} {}", person.look()).as_bytes());
                    outfit_labels.entry(h).or_insert_with(|| format!("{race:08X} {} {armor:08X}", if female { "woman" } else { "man" }));
                }
            }
        }
        let built_looks = looks(&tales, &made.story, &expected_armors, &[], &colors(OUTDOORS), 6, false, &recording).unwrap();
        check_looks_complete(&built_looks, &expected_armors).unwrap();
        let mine = mine_graphics();
        for (p, r) in places.iter().zip(&read) {
            let _ = cast(&tales, &mut made, p, &colors(p.id), GRAPHICS.saturating_sub(graphics(r) + mine), false, &recording).unwrap();
        }
        in_outdoors.store(true, std::sync::atomic::Ordering::Relaxed);
        let _ = cast(&tales, &mut made, &outside, &colors(OUTDOORS), GRAPHICS.saturating_sub(land.graphics + mine), false, &recording).unwrap();

        let map = seen.into_inner().unwrap();
        let outfits: Vec<_> = map.iter().filter(|(_, v)| v.0 == "player").collect();
        let people: Vec<_> = map.iter().filter(|(_, v)| v.0 == "actor").collect();
        let out_people: Vec<_> = people.iter().filter(|(_, v)| v.1).collect();
        let changed_outfits: Vec<_> = outfits.iter().filter(|(_, v)| v.2).collect();
        let changed_people: Vec<_> = people.iter().filter(|(_, v)| v.2).collect();
        let changed_out_people: Vec<_> = out_people.iter().filter(|(_, v)| v.2).collect();
        println!("OUTFITS_CHANGED: {} of {}", changed_outfits.len(), outfits.len());
        for (h, (_, _, _, ot, oh, nt, nh)) in &changed_outfits {
            let label = outfit_labels.get(*h).map_or("?", String::as_str);
            println!("  outfit {h:016x} ({label}): {ot} tris h={oh:.1} -> {nt} tris h={nh:.1}");
        }
        println!("PEOPLE_CHANGED: {} of {} (outdoors_town: {} of {})", changed_people.len(), people.len(), changed_out_people.len(), out_people.len());
        for (h, (_, out, _, ot, oh, nt, nh)) in &changed_people {
            println!("  person {h:016x} outdoors={out}: {ot} tris h={oh:.1} -> {nt} tris h={nh:.1}");
        }
        assert_eq!(changed_people.len(), 0, "expected 0 town/opening people changed");
        assert_eq!(changed_outfits.len(), 6, "expected exactly 6 outfits changed");
    }

    #[test]
    fn outdoor_talkers_picks_everybody_who_speaks_by_name() {
        let mut s = Story::new();
        let human_talker = s.define(0x10, Kind::Person, 0);
        s.persons.push(Person { form: human_talker, body: 3, flags: 0, ..Default::default() });
        let quiet_human = s.define(0x11, Kind::Person, 1);
        s.persons.push(Person { form: quiet_human, body: 4, flags: 0, ..Default::default() });
        let creature_talker = s.define(0x12, Kind::Person, 2);
        s.persons.push(Person { form: creature_talker, body: 5, flags: 4, ..Default::default() });
        let missing_body = s.define(0x13, Kind::Person, 3);
        s.persons.push(Person { form: missing_body, body: NO_BODY, flags: 0, ..Default::default() });
        s.lines.push(story::Line { speaker: human_talker, ..Default::default() });
        s.lines.push(story::Line { speaker: creature_talker, ..Default::default() });
        s.lines.push(story::Line { speaker: missing_body, ..Default::default() });
        s.lines.push(story::Line { speaker: 0, ..Default::default() });
        assert_eq!(outdoor_talkers(&s), BTreeSet::from([3, 5]), "a machine with a name and lines is looked at from near, like a person");
        assert_eq!(least_triangles(&s, &outdoor_talkers(&s)), BTreeMap::from([(3, 1000), (5, 1200)]));
        assert_eq!(speaking_machines(&s, &outdoor_talkers(&s)), BTreeSet::from([5]), "only a machine has a screen");
    }
}

/// Body indices of all, people or machines, who have dialogue lines naming them as speaker (`line.speaker`).
fn outdoor_talkers(s: &Story) -> BTreeSet<u16> {
    let speakers: BTreeSet<u16> = s.lines.iter().filter(|l| l.speaker != 0 && s.forms.get(l.speaker as usize).is_some_and(|f| f.kind == story::Kind::Person as u8)).map(|l| l.speaker).collect();
    s.persons.iter().filter(|p| p.body != NO_BODY && speakers.contains(&p.form)).map(|p| p.body).collect()
}

/// Verifies every `MEnn.DAT` is a `WARD` v1 container holding bare (`0`) and every obtainable armour, each whole and >= 120 units tall.
/// Accumulates and reports every broken file/entry rather than stopping at the first.
fn check_looks_complete(looks: &[Vec<u8>], expected_armors: &[u32]) -> Result<(), String> {
    let mut bad = Vec::new();
    for (i, l) in looks.iter().enumerate() {
        if !actor::ward::is_ward(l) {
            bad.push(format!("ME{i:02}.DAT is not a WARD v1 container"));
            continue;
        }
        let table = match actor::ward::read_table(l) {
            Ok(t) => t,
            Err(e) => {
                bad.push(format!("ME{i:02}.DAT table unreadable: {e}"));
                continue;
            }
        };
        let ids: BTreeSet<u32> = table.iter().map(|e| e.id).collect();
        if !ids.contains(&0) {
            bad.push(format!("ME{i:02}.DAT is missing bare entry 0"));
        }
        for &armor in expected_armors {
            if !ids.contains(&armor) {
                bad.push(format!("ME{i:02}.DAT is missing obtainable armour {armor:08X}"));
            }
        }
        for e in table {
            let actr = match actor::ward::pick(l, e.id) {
                Ok(a) => a,
                Err(err) => {
                    bad.push(format!("ME{i:02}.DAT entry {:08X} unreadable: {err}", e.id));
                    continue;
                }
            };
            let (actr, arms) = actor::ward::hands(actr);
            if HANDS.is_some() && arms.is_none() {
                bad.push(format!("ME{i:02}.DAT entry {:08X} has no arms before the own eyes", e.id));
            }
            let corners = u32::from_le_bytes(actr[16..20].try_into().unwrap());
            let height = f32::from_le_bytes(actr[76..80].try_into().unwrap());
            if corners == 0 || !(height >= 120.0) {
                bad.push(format!("ME{i:02}.DAT entry {:08X} is incomplete ({corners} corners, height {height:.1})", e.id));
            }
        }
        match actor::ward::read_hats(l) {
            Ok(hats) => {
                for h in hats {
                    let start = h.sector as usize * actor::ward::SECTOR;
                    let slice = &l[start..start + h.bytes as usize];
                    match room::model::read(slice) {
                        Ok((textures, parts)) => {
                            let tris: usize = parts.iter().flat_map(|p| p.iter()).map(|b| b.1.len() / 3).sum();
                            let ok_tex = textures.len() == 1 && textures[0].width == actor::hat::HAT_TEX_SIZE && textures[0].height == actor::hat::HAT_TEX_SIZE;
                            if !ok_tex || parts.len() != 1 || tris == 0 || tris > actor::hat::MAX_HAT_TRIS {
                                bad.push(format!("ME{i:02}.DAT headgear {:08X} invalid ({} tex, {} parts, {tris} tris)", h.id, textures.len(), parts.len()));
                            }
                        }
                        Err(e) => bad.push(format!("ME{i:02}.DAT headgear {:08X} unreadable: {e}", h.id)),
                    }
                }
            }
            Err(e) => bad.push(format!("ME{i:02}.DAT HATS trailer unreadable: {e}")),
        }
    }
    if bad.is_empty() { Ok(()) } else { Err(bad.join("\n")) }
}

fn take_armor_form(s: &Story, form: u16, body_armors: &BTreeMap<u16, u32>, found: &mut BTreeSet<u32>, seen_lists: &mut BTreeSet<u16>) {
    if let Some(&id) = body_armors.get(&form) {
        found.insert(id);
        return;
    }
    let Some(f) = s.forms.get(form as usize) else { return };
    if f.kind != story::Kind::List as u8 || !seen_lists.insert(form) {
        return;
    }
    if let Some(list) = s.lists.get(f.index as usize) {
        let start = usize::from(list.first);
        let end = start.saturating_add(usize::from(list.count)).min(s.links.len());
        for &entry in &s.links[start..end] {
            take_armor_form(s, entry, body_armors, found, seen_lists);
        }
    }
}

/// Body armour form IDs (`kind == 2 && body > 0`) obtainable in `s`.
fn reachable_armors(s: &Story) -> Vec<u32> {
    reachable_wearables(s, |it| it.kind == 2 && it.body > 0)
}

/// Headgear form IDs (`kind == 2 && body == 0`) obtainable in `s`.
fn reachable_headgear(s: &Story) -> Vec<u32> {
    reachable_wearables(s, |it| it.kind == 2 && it.body == 0)
}

/// Wearable form IDs matching `keep` obtainable in `s` via placed items, chests, NPC inventories, lists (recursive), recipe outputs, or script literals.
fn reachable_wearables(s: &Story, keep: impl Fn(&story::Item) -> bool) -> Vec<u32> {
    let body_armors: BTreeMap<u16, u32> = s.items.iter().filter(|it| keep(it)).map(|it| (it.form, s.forms[it.form as usize].id)).collect();
    let mut found = BTreeSet::new();
    let mut seen_lists = BTreeSet::new();
    for p in &s.placed {
        take_armor_form(s, p.base, &body_armors, &mut found, &mut seen_lists);
    }
    for t in &s.things {
        let start = usize::from(t.first_item);
        for k in 0..usize::from(t.items) {
            if let Some(&form) = s.links.get(start + 2 * k) {
                take_armor_form(s, form, &body_armors, &mut found, &mut seen_lists);
            }
        }
    }
    for p in &s.persons {
        let start = usize::from(p.first_item);
        for k in 0..usize::from(p.items) {
            if let Some(&form) = s.links.get(start + 2 * k) {
                take_armor_form(s, form, &body_armors, &mut found, &mut seen_lists);
            }
        }
    }
    for list in &s.lists {
        let start = usize::from(list.first);
        let end = start.saturating_add(usize::from(list.count)).min(s.links.len());
        for &form in &s.links[start..end] {
            take_armor_form(s, form, &body_armors, &mut found, &mut seen_lists);
        }
    }
    for r in &s.recipes {
        let start = usize::from(r.first);
        for k in usize::from(r.takes)..usize::from(r.takes).saturating_add(usize::from(r.gives)) {
            if let Some(&form) = s.links.get(start + 2 * k) {
                take_armor_form(s, form, &body_armors, &mut found, &mut seen_lists);
            }
        }
    }
    for &w in &s.code {
        if (w & 0xff) == story::Op::Int as u32 {
            let v = (w as i32) >> 8;
            if v > 0 && v < i32::from(u16::MAX) {
                take_armor_form(s, v as u16, &body_armors, &mut found, &mut seen_lists);
            }
        }
    }
    found.into_iter().collect()
}

#[cfg(test)]
mod film_tests {
    use super::*;

    #[test]
    fn attach_film_bytes_preserves_existing_loads_and_sets_head_fields() {
        let mut extra = Vec::new();
        let payload = vec![0xab; 4096];
        attach_film_bytes(&mut extra, payload.clone(), 1);
        assert_eq!(extra.len(), 1);
        assert_eq!(extra[0].name, "LOADS.DAT");
        let d = &extra[0].data;
        assert_eq!(d.len(), 2048 + 4096);
        assert_eq!(u32::from_le_bytes(d[56..60].try_into().unwrap()), 1);
        assert_eq!(u32::from_le_bytes(d[60..64].try_into().unwrap()), 4096);
        assert_eq!(u32::from_le_bytes(d[64..68].try_into().unwrap()), 1);
        assert_eq!(u32::from_le_bytes(d[68..72].try_into().unwrap()), 0);
        assert_eq!(&d[2048..], &payload[..]);

        // Existing LOADS.DAT (e.g. from S-load): bytes 0..12, 16..56 and 80..2500 stay untouched; 12..16 updates file_sectors.
        let mut existing = vec![0x5a; 2500];
        existing[0..4].copy_from_slice(b"LOAD");
        let mut extra2 = vec![iso::File { name: "LOADS.DAT".into(), data: existing.clone() }];
        attach_film_bytes(&mut extra2, vec![0xcd; 2048], 2);
        let d2 = &extra2[0].data;
        assert_eq!(d2.len(), 4096 + 2048);
        assert_eq!(&d2[0..12], &existing[0..12]);
        assert_eq!(u32::from_le_bytes(d2[12..16].try_into().unwrap()), 3);
        assert_eq!(&d2[16..56], &existing[16..56]);
        assert_eq!(&d2[80..2500], &existing[80..2500]);
        assert_eq!(u32::from_le_bytes(d2[56..60].try_into().unwrap()), 2);
        assert_eq!(u32::from_le_bytes(d2[60..64].try_into().unwrap()), 2048);
        assert_eq!(u32::from_le_bytes(d2[64..68].try_into().unwrap()), 2);
        assert_eq!(u32::from_le_bytes(d2[68..72].try_into().unwrap()), 0);
    }

    #[test]
    fn attach_opening_film_skips_for_errands_or_missing_file() {
        let mut extra = Vec::new();
        let start = Instant::now();
        let missing = std::env::temp_dir().join("fnvps2_no_such_game_dir");
        attach_opening_film(&missing, &mut extra, true, true, &start, None);
        assert!(extra.is_empty());
        attach_opening_film(&missing, &mut extra, false, true, &start, None);
        assert!(extra.is_empty());
    }

    #[test]
    fn attach_film_bytes_updates_file_sectors_and_allows_wmap_after_film() {
        let mut extra = vec![iso::File { name: "LOADS.DAT".into(), data: roomtool::loads::kilnlight().data }];
        attach_film_bytes(&mut extra, vec![0xab; 4096], 1);
        let head = roomtool::loads::check_head(&extra[0].data).expect("attach_film_bytes must keep file_sectors valid");
        let wm = roomtool::wmap::write_wmap(&roomtool::wmap::WmapInput {
            world_form: OUTDOORS,
            min_x: -100_000.0,
            min_y: -30_000.0,
            max_x: 0.0,
            max_y: 20_000.0,
            width: 0,
            height: 0,
            palette: vec![],
            pixels: vec![],
            markers: vec![],
        })
        .unwrap();
        let map_sec = roomtool::wmap::attach_wmap(&mut extra[0].data, &wm).expect("WMAP must attach cleanly after FILM");
        assert!(map_sec >= head.film_sector + head.film_bytes.div_ceil(roomtool::loads::SECTOR as u32));
        let head2 = roomtool::loads::check_head(&extra[0].data).unwrap();
        assert_eq!((head2.map_sector, head2.map_bytes), (map_sec, wm.len() as u32));
    }

    #[test]
    #[ignore = "needs FNVPS2_GAME"]
    fn preview_and_determinism_wmap_from_game_full() {
        let folder = std::env::var("FNVPS2_GAME").expect("set FNVPS2_GAME");
        let out_png = std::env::var("WMAP_PREVIEW_PNG").unwrap_or_else(|_| "build/wmap_preview.png".into());
        let game = gamedata::Game::open(Path::new(&folder)).unwrap();
        let tales = game.tales().unwrap();
        let (play_min, play_max) = ([-86_016.0f32, -20_480.0], [-57_344.0, 16_384.0]);

        let build = || {
            let m = gamedata::story::wmap::world_map_for_opening(&game, &tales, OUTDOORS, play_min, play_max).unwrap().expect("world map present");
            let (pal, pix) = roomtool::wmap::quantize_4bit(&m.rgba, usize::from(m.width), usize::from(m.height));
            let markers: Vec<roomtool::wmap::MarkerInput> = m
                .markers
                .iter()
                .map(|mk| roomtool::wmap::MarkerInput { id: mk.id, x: mk.x, y: mk.y, name: mk.name.clone(), kind: mk.kind, flags: mk.flags })
                .collect();
            let bytes = roomtool::wmap::write_wmap(&roomtool::wmap::WmapInput {
                world_form: m.world_form,
                min_x: m.min_x,
                min_y: m.min_y,
                max_x: m.max_x,
                max_y: m.max_y,
                width: m.width,
                height: m.height,
                palette: pal.clone(),
                pixels: pix.clone(),
                markers,
            })
            .unwrap();
            (m, pal, pix, bytes)
        };

        let (m, pal, pix, b1) = build();
        let (_, _, _, b2) = build();
        assert_eq!(b1, b2, "WMAP bytes must be deterministic across two runs");
        assert!(b1.len() <= roomtool::wmap::MAX_BYTES);

        let mut extra = vec![iso::File { name: "LOADS.DAT".into(), data: roomtool::loads::kilnlight().data }];
        attach_film_bytes(&mut extra, vec![0xab; 4096], 1);
        let map_sec = roomtool::wmap::attach_wmap(&mut extra[0].data, &b1).unwrap();
        let head = roomtool::loads::check_head(&extra[0].data).unwrap();
        assert_eq!((head.map_sector, head.map_bytes), (map_sec, b1.len() as u32));

        let (lmin, lmax, lsum) = m.rgba.iter().fold((255u32, 0u32, 0u64), |(mn, mx, s), p| {
            let l = (u32::from(p[0]) * 77 + u32::from(p[1]) * 150 + u32::from(p[2]) * 29) >> 8;
            (mn.min(l), mx.max(l), s + u64::from(l))
        });
        println!(
            "WMAP: {}x{}, {} B, sec={map_sec}, bounds=({:.0},{:.0})..({:.0},{:.0}), markers={}, luma=({lmin}..{lmax}, mean={:.1})",
            m.width, m.height, b1.len(), m.min_x, m.min_y, m.max_x, m.max_y, m.markers.len(),
            lsum as f64 / m.rgba.len() as f64
        );
        for mk in &m.markers {
            println!("  marker {:08X}: ({:.0}, {:.0}) kind={} flags={}", mk.id, mk.x, mk.y, mk.kind, mk.flags);
        }

        // Write 512x256 preview PNG directly from the quantized 4-bit palette + pixels.
        let (pw, ph) = (512usize, 256usize);
        let mut rgb = vec![0u8; pw * ph * 3];
        for y in 0..ph {
            for x in 0..pw {
                let (sx, sy) = (x / 2, y / 2);
                let i = sy * usize::from(m.width) + sx;
                let byte = pix[i >> 1];
                let idx = usize::from(if i & 1 == 0 { byte & 15 } else { byte >> 4 });
                let c = pal[idx];
                let o = (y * pw + x) * 3;
                rgb[o..o + 3].copy_from_slice(&c[..3]);
            }
        }
        let proj = |wx: f32, wy: f32| -> (i32, i32) {
            let u = ((wx - m.min_x) / (m.max_x - m.min_x)).clamp(0.0, 1.0);
            let v = ((m.max_y - wy) / (m.max_y - m.min_y)).clamp(0.0, 1.0);
            ((u * (pw - 1) as f32).round() as i32, (v * (ph - 1) as f32).round() as i32)
        };
        let put = |buf: &mut [u8], x: i32, y: i32, col: [u8; 3]| {
            if x >= 0 && y >= 0 && (x as usize) < pw && (y as usize) < ph {
                let o = (y as usize * pw + x as usize) * 3;
                buf[o..o + 3].copy_from_slice(&col);
            }
        };
        // Outline playable LAND00.DAT bounds in yellow.
        let (lx0, ly0) = proj(play_min[0], play_max[1]);
        let (lx1, ly1) = proj(play_max[0], play_min[1]);
        for x in lx0..=lx1 {
            put(&mut rgb, x, ly0, [255, 220, 40]);
            put(&mut rgb, x, ly1, [255, 220, 40]);
        }
        for y in ly0..=ly1 {
            put(&mut rgb, lx0, y, [255, 220, 40]);
            put(&mut rgb, lx1, y, [255, 220, 40]);
        }
        // Plot markers in cyan/white squares.
        for mk in &m.markers {
            let (mx, my) = proj(mk.x, mk.y);
            let col = if mk.flags & 1 != 0 { [80, 240, 220] } else { [220, 100, 100] };
            for dy in -3..=3 {
                for dx in -3..=3 {
                    put(&mut rgb, mx + dx, my + dy, col);
                }
            }
        }
        if let Some(parent) = Path::new(&out_png).parent() {
            std::fs::create_dir_all(parent).unwrap();
        }
        let file = std::fs::File::create(&out_png).unwrap();
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), pw as u32, ph as u32);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(&rgb).unwrap();
    }

    #[test]
    fn narration_letters_match_talks_and_refuse_empty_or_long_lines() {
        // Talks encode as Windows-1252; a character outside it becomes a question mark.
        assert_eq!(narration_letters("Un caf\u{e9} \u{2014} \u{6f22}").unwrap(), b"Un caf\xe9 \x97 ?");
        assert!(narration_letters("").is_err());
        assert!(narration_letters(&"a".repeat(255)).is_ok());
        assert!(narration_letters(&"a".repeat(256)).is_err());
    }

    #[test]
    fn image_bytes_covers_measured_opening_disc() {
        // What the disc of 29 December took on NTFS, the largest so far; that of 31 December takes 699,662,336 B (docs/release.md).
        const MEASURED_NTFS_BYTES: u64 = 1_035_468_800;
        assert!(IMAGE_BYTES >= MEASURED_NTFS_BYTES, "IMAGE_BYTES {IMAGE_BYTES} < measured {MEASURED_NTFS_BYTES}");
    }

    #[test]
    fn room_face_upgrades_respects_vram_and_prioritizes_standing_talkers() {
        let two = BTreeSet::from([6u16, 7u16]);
        let mut lines = BTreeMap::new();
        lines.insert(6u16, 10usize);
        lines.insert(7u16, 100usize);
        // Body 6 stands inside ROOM00, body 7 only visits -> body 6 must be upgraded first when only 1 fits (106 KiB spare, 33 KiB map reserve).
        let got = room_face_upgrades(0x0010_0001, &two, [256, 256], 106 << 10, &|_| true, &|b| b == 6, &lines);
        assert_eq!(got, BTreeSet::from([6u16]), "standing body in room must be upgraded first within VRAM budget");

        // Too little spare (65 KiB + 33 KiB reserve = 98 KiB required) -> none upgraded.
        let tight = room_face_upgrades(0x0010_0001, &two, [256, 256], 97 << 10, &|_| true, &|_| true, &lines);
        assert!(tight.is_empty(), "must leave MAP_RESERVE free");

        // Large spare fits both human bodies.
        let both = room_face_upgrades(0x0010_0001, &two, [256, 256], 500 << 10, &|_| true, &|_| true, &lines);
        assert_eq!(both, two);

        // Creatures are never upgraded.
        let no_cr = room_face_upgrades(0x0010_0001, &two, [256, 256], 500 << 10, &|b| b == 6, &|_| true, &lines);
        assert_eq!(no_cr, BTreeSet::from([6u16]));

        // Crowd rooms (< 256x256, e.g. ROOM06 128x128) and OUTDOORS (CAST11) are never touched.
        assert!(room_face_upgrades(0x0010_0001, &two, [128, 128], 500 << 10, &|_| true, &|_| true, &lines).is_empty());
        assert!(room_face_upgrades(OUTDOORS, &two, [256, 256], 500 << 10, &|_| true, &|_| true, &lines).is_empty());
    }

    /// 3.10: only what is a wall all the way up, as large as it is seen, and no small thing.
    #[test]
    fn a_thing_stops_who_walks_when_it_is_as_solid_as_it_looks() {
        let of = |low: [f32; 3], high: [f32; 3]| Some([low, high]);
        let machine = of([-40.0, -16.0, 0.0], [40.0, 18.0, 161.0]);
        assert!(stops_who_walks(machine, machine, 1.0));
        assert!(stops_who_walks(of([-70.0, -70.0, -34.0], [70.0, 70.0, 34.0]), of([-68.0, -68.0, -34.0], [67.0, 70.0, 34.0]), 1.0), "a rock");
        assert!(!stops_who_walks(machine, None, 1.0), "nothing of it is solid");
        assert!(!stops_who_walks(None, machine, 1.0));
        assert!(!stops_who_walks(machine, machine, 0.3), "as small as a toy");
        assert!(!stops_who_walks(of([-55.0, -64.0, 0.0], [55.0, 77.0, 116.0]), of([-18.0, -5.0, 0.0], [-3.0, 11.0, 99.0]), 1.0), "a bush with a trunk");
        assert!(!stops_who_walks(of([-40.0, -30.0, 0.0], [40.0, 30.0, 20.0]), of([-40.0, -30.0, 0.0], [40.0, 30.0, 20.0]), 1.0), "one steps over it");
        assert!(!stops_who_walks(of([-5.0, -50.0, 0.0], [5.0, 50.0, 90.0]), of([-5.0, -50.0, 0.0], [5.0, 50.0, 90.0]), 1.0), "a pane");
    }

    /// The same with the game: the machine that every player uses first, and which things else.
    #[test]
    #[ignore = "needs the player's own game install"]
    fn the_things_of_the_opening_that_stop_who_walks() {
        let base = open_base(std::path::Path::new(&std::env::var("FNVPS2_GAME").expect("set FNVPS2_GAME"))).unwrap();
        let mut made = base.tales().unwrap().make(&Scope::opening()).unwrap();
        let solid = |m: &Made| m.own.iter().filter(|t| m.story.placed[t.index].flags & PLACED_SOLID != 0).map(|t| t.id).collect::<BTreeSet<u32>>();
        assert!(solid(&made).is_empty());
        in_the_way(&base, &mut made);
        println!("{:08X?}", solid(&made));
        assert!(solid(&made).contains(&0x0010_4C13), "the machine");
        assert!(solid(&made).len() <= 8, "{:08X?}", solid(&made));
        assert!(made.own.iter().all(|t| made.story.placed[t.index].flags & PLACED_SOLID == 0 || made.story.placed[t.index].kind != 5));
    }
}
