//! The pictures behind the title as the converter makes them (docs/invariants.md, 50.2 and 50.3): the command `fnvps2 views`, what the
//! views take, and the file on a disc whose list of files is full. The views for trying (`TRIAL`) are at the places of Kilnlight, so its
//! rooms are what is drawn here; the table itself (`VIEWS`) is the command's, whatever it holds.

#[path = "../src/testing.rs"]
#[allow(dead_code)]
mod testing;

use fnvps2::titles::{attach, TRIAL, VIEWS};
use room::Room;
use roomtool::disc;
use roomtool::titles::{self, Look, Shown, View, Where};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;
use testing::Folder;

/// The files of Kilnlight, as `kilnlight files <folder>` writes them.
fn kilnlight_files(at: &Path) -> kilnlight::tale::Tale {
    let t = kilnlight::tale::make();
    for (i, r) in t.rooms.iter().enumerate() {
        std::fs::write(at.join(format!("ROOM{i:02}.DAT")), r.write()).expect("the room is written");
    }
    for f in kilnlight::extra(&t) {
        std::fs::write(at.join(&f.name), &f.data).expect("the file is written");
    }
    t
}

/// A PNG of the command, texel by texel.
fn read_png(at: &Path) -> Vec<[u8; 3]> {
    let mut reader = png::Decoder::new(std::io::BufReader::new(std::fs::File::open(at).expect("the PNG is there"))).read_info().expect("a PNG");
    assert_eq!((reader.info().width, reader.info().height), (512, 256), "{}", at.display());
    let mut bytes = vec![0; reader.output_buffer_size().expect("the size of the picture")];
    let shown = reader.next_frame(&mut bytes).expect("the picture of the PNG");
    assert_eq!(shown.color_type, png::ColorType::Rgb);
    bytes.as_chunks::<3>().0.iter().map(|c| *c).collect()
}

fn sorted(mut names: Vec<String>) -> Vec<String> {
    names.sort();
    names
}

fn names(at: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(at).expect("the folder is there").map(|e| e.expect("a file").file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

fn run(args: &[&str]) -> (bool, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_fnvps2")).args(args).output().expect("fnvps2 runs");
    (out.status.success(), format!("{}{}", String::from_utf8_lossy(&out.stdout), String::from_utf8_lossy(&out.stderr)))
}

/// The room of a view for trying in Kilnlight's tale, by its own story: the place of the view is a form of a place, and the row
/// of that place says the room.
fn number_in(tale: &kilnlight::tale::Tale, view: &titles::View) -> usize {
    let Where::Room(place) = view.at else { panic!("the views for trying are in rooms") };
    let form = tale.story.forms.iter().position(|f| f.id == place).expect("the place is in the story");
    usize::from(tale.story.places.iter().find(|p| p.form as usize == form).expect("a row of a place").room)
}

fn room_of(files: &Path, tale: &kilnlight::tale::Tale, view: &titles::View) -> Room {
    let file = files.join(format!("ROOM{:02}.DAT", number_in(tale, view)));
    Room::read(&std::fs::read(&file).expect("the room's file is there")).expect("the room of the file is read")
}

/// The names of the PNGs of the views at `places` in a table: two for each, before and after the palette.
fn pngs(table: &[View], places: impl IntoIterator<Item = usize>) -> Vec<String> {
    places.into_iter().flat_map(|n| [format!("{n}_{}.before.png", table[n].name), format!("{n}_{}.after.png", table[n].name)]).collect()
}

/// How far two pictures are apart: nothing, or the first texel at which they differ and its colours there.
fn apart(a: &[[u8; 3]], b: &[[u8; 3]]) -> String {
    assert_eq!(a.len(), b.len());
    let mut different = 0;
    for (k, (x, y)) in a.iter().zip(b).enumerate() {
        if x != y {
            different += 1;
            if different == 1 {
                return format!("texel {k} of {}: {x:?} and {y:?}", a.len());
            }
        }
    }
    if different == 0 { String::new() } else { format!("{different} of {} texels", a.len()) }
}

/// Whether the two PNGs of the view at `n` in a table are in `out`, and are what the drawing gives of `room` from `look`, in the light
/// of the land or of the room: before the palette, and after it.
fn same_as_drawn(out: &Path, table: &[View], n: usize, land: bool, look: &Look, room: &Room) {
    let before = titles::draw(room, land, look);
    let png = |when: &str| read_png(&out.join(format!("{n}_{}.{when}.png", table[n].name)));
    assert_eq!(apart(&png("before"), &before), "", "{} before the palette", table[n].name);
    assert_eq!(apart(&png("after"), &titles::quantize(&before).shown()), "", "{} after the palette", table[n].name);
}

/// 50.2: `fnvps2 views <folder with the disc's files> <out folder>` writes every view of the table (`VIEWS`) as a PNG of 512 x 256
/// before the palette, which is what the drawing shows of its room from the eye of the view at its hour, and after the palette, which is
/// the picture with its texels in the colours of its palette. A view that cannot be drawn from the folder is one note, which begins with
/// its name; the others are still written, and nothing else is.
#[test]
fn views_command_writes_every_view_before_and_after_the_palette() {
    let (files, out) = (Folder::new("views-in"), Folder::new("views-out"));
    let tale = kilnlight_files(&files.path(""));
    let (good, said) = run(&["views", &files.path("").display().to_string(), &out.path("").display().to_string()]);
    assert!(good, "{said}");
    let notes: Vec<&str> = said.lines().filter(|l| l.starts_with("Note: ")).map(|l| &l[6..]).collect();
    let mut drawn: Vec<usize> = vec![];
    for (n, view) in VIEWS.iter().enumerate() {
        let said_of: Vec<&str> = notes.iter().copied().filter(|note| note.starts_with(&format!("{}:", view.name))).collect();
        assert!(said_of.len() <= 1, "{said}");
        if said_of.is_empty() {
            drawn.push(n);
        }
    }
    assert_eq!(notes.len(), VIEWS.len() - drawn.len(), "one note for each view left out, and no other: {said}");
    assert_eq!(names(&out.path("")), sorted(pngs(VIEWS, drawn.iter().copied())), "every view that can be drawn, before and after the palette, and nothing else");
    for &n in &drawn {
        same_as_drawn(&out.path(""), VIEWS, n, false, &VIEWS[n].look(), &room_of(&files.path(""), &tale, &VIEWS[n]));
    }
}

/// 50.2: the four views for trying are all drawn from the files of Kilnlight, with no note: each is what the drawing gives of its room
/// as its file has it, before and after the palette. Without the file of a room, each view there is one note that begins with its name
/// and says the file, and the others are still written; what was drawn before is not left in the folder.
#[test]
fn the_views_for_trying_are_all_drawn_from_the_files_of_kilnlight() {
    let (files, out) = (Folder::new("trying-in"), Folder::new("trying-out"));
    let tale = kilnlight_files(&files.path(""));
    let run = || fnvps2::views::run(TRIAL, &files.path(""), &out.path("")).expect("the views are drawn");
    assert_eq!(run(), (TRIAL.len(), vec![]), "every view for trying is drawn, with no note");
    assert_eq!(names(&out.path("")), sorted(pngs(TRIAL, 0..TRIAL.len())));
    for n in 0..TRIAL.len() {
        same_as_drawn(&out.path(""), TRIAL, n, false, &TRIAL[n].look(), &room_of(&files.path(""), &tale, &TRIAL[n]));
    }

    // Without the file of the yard: each view there is one note that begins with its name, and the hall's are written.
    std::fs::remove_file(files.path("ROOM01.DAT")).expect("the yard is taken away");
    let yard: Vec<&str> = TRIAL.iter().filter(|v| number_in(&tale, v) == 1).map(|v| v.name).collect();
    let (_, notes) = run();
    assert!(!yard.is_empty() && notes.len() == yard.len(), "{notes:?}");
    for (note, name) in notes.iter().zip(&yard) {
        assert!(note.starts_with(name) && note.contains("ROOM01.DAT"), "{note}");
    }
    let hall: Vec<usize> = (0..TRIAL.len()).filter(|&n| number_in(&tale, &TRIAL[n]) != 1).collect();
    assert_eq!(names(&out.path("")), sorted(pngs(TRIAL, hall)), "what was drawn before is not left in the folder");
}

/// 50.3: a view outdoors needs the land. In a folder without `LAND00.DAT`, as Kilnlight's, it is one note that begins with its name,
/// and the views that can be drawn from the folder are drawn all the same.
#[test]
fn a_view_outdoors_is_one_note_in_a_folder_without_the_land() {
    let (files, out) = (Folder::new("no-land-in"), Folder::new("no-land-out"));
    kilnlight_files(&files.path(""));
    let mut table = TRIAL.to_vec();
    table.push(View { at: Where::Land, eye: [0.0; 3], yaw: 0.0, pitch: 0.0, hour: 12.0, name: "hill", shown: Shown::Chance });
    let (written, notes) = fnvps2::views::run(&table, &files.path(""), &out.path("")).expect("the views are drawn");
    assert_eq!((written, notes.len()), (TRIAL.len(), 1), "{notes:?}");
    assert!(notes[0].starts_with("hill: ") && notes[0].contains("LAND00.DAT"), "{}", notes[0]);
    assert_eq!(names(&out.path("")), sorted(pngs(&table, 0..TRIAL.len())));
}

/// 50.2, 50.3: a view outdoors is drawn from the file of land as a disc has it, with every piece packed or with none: the piece of the
/// square where its eye is, the eye counted from where the piece begins, is what `titles::draw` gives in the light of the land, before
/// the palette and after it. Where the land has no piece the view is one note, and where the file is not one of land it is one note that
/// says so.
#[test]
fn a_view_outdoors_is_drawn_from_the_file_of_land_in_the_folder() {
    let (files, out) = (Folder::new("land-in"), Folder::new("land-out"));
    kilnlight_files(&files.path(""));
    let room = |n: u32| Room::read(&roomtool::pottery::build(n).write()).expect("the room as its file has it");
    let rooms = [room(9), room(10), room(11)];
    // Square 1 of the land is the first with a piece. The eye is where `room::preview` puts it in the piece, which the file says begins at `land_origin`.
    let in_the_piece = room::preview::eye(&rooms[0]);
    let view = View { at: Where::Land, eye: std::array::from_fn(|k| in_the_piece[k] + testing::land_origin(1)[k]), yaw: rooms[0].yaw, pitch: 0.0, hour: 12.0, name: "square", shown: Shown::Chance };
    let (plain, packed) = testing::land_file(&rooms);
    for land in [&plain, &packed] {
        std::fs::write(files.path("LAND00.DAT"), land).expect("the land is written");
        assert_eq!(fnvps2::views::run(std::slice::from_ref(&view), &files.path(""), &out.path("")).expect("the views are drawn"), (1, vec![]));
        assert_eq!(names(&out.path("")), sorted(pngs(std::slice::from_ref(&view), 0..1)));
        same_as_drawn(&out.path(""), std::slice::from_ref(&view), 0, true, &Look { eye: in_the_piece, ..view.look() }, &rooms[0]);
    }

    // Square 0, at the corner of the land, is where nobody can stand: the land has no piece there.
    let nowhere = View { eye: [3.0 * 4096.0 + 100.0, -2.0 * 4096.0 + 100.0, 114.0], ..view };
    let run = |view: &View| fnvps2::views::run(std::slice::from_ref(view), &files.path(""), &out.path("")).expect("the views are drawn").1;
    assert_eq!(run(&nowhere), ["square: the land has no piece where the eye is"]);
    assert_eq!(names(&out.path("")), Vec::<String>::new(), "what was drawn before is not left in the folder");
    std::fs::write(files.path("LAND00.DAT"), b"not the land").expect("the land is written");
    let notes = run(&view);
    assert!(notes.len() == 1 && notes[0].starts_with("square: ") && notes[0].contains("version 3"), "{notes:?}");
}

/// 50.2: all views together take under 20 s and 300 MB. The command runs in a process of its own, where nothing else takes time or
/// memory; the time is taken around it, and the memory is the most the process ever had (`VmHWM`, Linux). A build with checks on
/// every step is slower than the program that players have: its time is said, and not judged.
/// Measured on the files of Kilnlight: the four views for trying. With `FNVPS2_FILES=<a folder made with fnvps2 opening --files>`,
/// the table itself on the files of that disc, which is what the law is about once the real views are written.
#[test]
fn title_views_take_under_20_seconds_and_300_megabytes() {
    const ALONE: &str = "FNVPS2_VIEWS_ALONE";
    if let Some(files) = std::env::var_os(ALONE) {
        let (table, files) = match std::env::var_os("FNVPS2_FILES") {
            Some(real) => (VIEWS, PathBuf::from(real)),
            None => (TRIAL, PathBuf::from(files)),
        };
        let out = Folder::new("views-alone-out");
        let started = Instant::now();
        let (written, notes) = fnvps2::views::run(table, &files, &out.path("")).expect("the views are drawn");
        assert!(written > 0 && written == table.len() && notes.is_empty(), "drew {written}/{} views with notes: {notes:?}", table.len());
        let most = std::fs::read_to_string("/proc/self/status").ok().and_then(|s| s.lines().find(|l| l.starts_with("VmHWM:")).and_then(|l| l.split_whitespace().nth(1).and_then(|kb| kb.parse::<u64>().ok()))).unwrap_or(0);
        println!("TITLES {:.3} s, {most} KiB", started.elapsed().as_secs_f64());
        return;
    }
    let files = Folder::new("views-alone");
    kilnlight_files(&files.path(""));
    let again = Command::new(std::env::current_exe().expect("this test's program")).args(["--exact", "title_views_take_under_20_seconds_and_300_megabytes", "--nocapture"]).env(ALONE, files.path("")).output().expect("the test runs again, alone");
    let said = format!("{}{}", String::from_utf8_lossy(&again.stdout), String::from_utf8_lossy(&again.stderr));
    assert!(again.status.success(), "{said}");
    let line = said.lines().find(|l| l.starts_with("TITLES ")).unwrap_or_else(|| panic!("{said}"));
    println!("{line}");
    let numbers: Vec<f64> = line.split(|c: char| c.is_ascii_whitespace() || c == ',').filter(|w| !w.is_empty()).skip(1).step_by(2).map(|w| w.parse().unwrap_or_else(|_| panic!("{line}"))).collect();
    let [seconds, most] = numbers[..] else { panic!("{line}") };
    if most > 0.0 {
        assert!(most < 300.0 * 1024.0, "{line}: under 300 MB");
    }
    if !cfg!(debug_assertions) {
        assert!(seconds < 20.0, "{line}: under 20 s");
    }
}

/// 50.3: it never keeps a disc from being made. With the two-sector root limit (`iso::plan_ps2_disc`, law 52.1), the opening disc fits
/// `TITLES.DAT` in sector 1; once a disc list exceeds two root sectors (or pushes `SYSTEM.CNF`/boot out of sector 0), `attach` leaves
/// `TITLES.DAT` out with one note and the disc is still made without it. For every length from 0 to 110 files, `attach` and
/// `iso::plan_ps2_disc` agree on whether there is room.
#[test]
fn a_full_disc_leaves_out_the_titles_and_is_made() {
    let tale = kilnlight::tale::make();
    let titles = kilnlight::extra(&tale).into_iter().find(|f| f.name == "TITLES.DAT").map(|f| f.data).expect("Kilnlight has the file");
    assert!(titles.starts_with(b"TITL") && titles.len() > 2048, "pictures, and not one empty sector");
    let elf = || b"\x7fELF".to_vec();
    let disc_of = |files: Vec<iso::File>| iso::ps2_disc(disc::VOLUME, disc::BOOT, elf(), files);

    // Find the exact boundary where `full` fits in 2 root sectors by itself, while `full + TITLES.DAT` exceeds 2 root sectors.
    let full: Vec<iso::File> = (80..105usize)
        .map(|n| (0..n).map(|i| iso::File { name: format!("Z{i:02}.DAT"), data: vec![7; 32] }).collect::<Vec<_>>())
        .find(|list| {
            let mut with_t = list.clone();
            with_t.push(iso::File { name: "TITLES.DAT".into(), data: titles.clone() });
            disc_of(list.clone()).is_ok() && disc_of(with_t).is_err()
        })
        .expect("boundary exists where TITLES.DAT overflows 2 root sectors");
    let (with, note) = attach(full.clone(), titles.clone(), disc::BOOT);
    let note = note.unwrap_or_else(|| panic!("no room for TITLES.DAT among {} files", full.len()));
    assert!(note.contains("TITLES.DAT") && note.contains("left out"), "{note}");
    assert!(with.iter().all(|f| f.name != "TITLES.DAT"));
    let made = disc_of(with).expect("the disc is made without TITLES.DAT");
    assert!(disc::read(&made).expect("the disc is read").iter().all(|f| f.name != "TITLES.DAT"));
    let mut by_hand = full;
    by_hand.push(iso::File { name: "TITLES.DAT".into(), data: titles.clone() });
    assert!(disc_of(by_hand).unwrap_err().contains("too many"), "with the file the root exceeds 2 sectors");

    // 14 rooms + casts + 11 beside files still fit under the 2-sector root limit when SYSTEM.CNF and boot stay in sector 0.
    let rooms: Vec<Room> = (0..14).map(|n| roomtool::pottery::build(n + 1).rounded()).collect();
    let casts: Vec<Vec<u8>> = vec![vec![1, 2, 3]; rooms.len()];
    let beside = |n: usize| {
        let files = ["STORY.DAT", "STYLE.DAT", "LOADS.DAT", "SOUNDS.DAT", "SPEECH.DAT", "LAND00.DAT", &format!("CAST{n:02}.DAT"), "README.TXT", "ME00.DAT", "ME01.DAT", "ERRANDS.DAT"];
        files.map(|name| iso::File { name: name.into(), data: vec![7; 3000] })
    };
    let fourteen = disc::prepare_with_casts(disc::Video::Auto, &rooms, &casts, beside(rooms.len()).to_vec()).expect("the files of the disc").0;
    let (with, note) = attach(fourteen, titles.clone(), disc::BOOT);
    assert_eq!(note, None, "14 rooms fit under the 2-sector root limit");
    let files = disc::read(&disc_of(with).expect("the disc is made")).expect("the disc is read");
    assert_eq!(files.iter().find(|f| f.name == "TITLES.DAT").map(|f| f.data.as_slice()), Some(titles.as_slice()), "on the disc as it was written");

    // Agreement between `attach` and `iso::plan_ps2_disc` across every length from 0 to 110 files (both tail-spilling and boot-spilling names).
    let (mut kept, mut left) = (0, 0);
    for n in 0..=110usize {
        let list: Vec<iso::File> = (0..n).map(|i| iso::File { name: format!("{}{i:02}.DAT", if i % 3 == 0 { "ZCAST" } else { "F" }), data: vec![] }).collect();
        let (with, note) = attach(list.clone(), titles.clone(), disc::BOOT);
        let mut by_hand = list;
        by_hand.push(iso::File { name: "TITLES.DAT".into(), data: titles.clone() });
        let taken = iso::plan_ps2_disc(disc::VOLUME, disc::BOOT, elf(), by_hand, None).is_ok();
        assert_eq!(note.is_none(), taken, "{n} files");
        if note.is_none() {
            let files = disc::read(&disc_of(with).expect("made with the file")).expect("read");
            assert_eq!(files.iter().find(|f| f.name == "TITLES.DAT").map(|f| f.data.as_slice()), Some(titles.as_slice()), "{n} files");
            kept += 1;
        } else {
            left += 1;
        }
    }
    assert!(kept > 40 && left > 20, "{kept} lists have room and {left} have none");

    // Opening-shaped disc (11 rooms + 8 looks = 42 files): with the 2-sector root limit, TITLES.DAT fits cleanly in sector 1!
    let opening = |rooms: usize, looks: usize| {
        let mut names: Vec<String> = ["DISC.DAT", "MODELS.DAT", "STORY.DAT", "STYLE.DAT", "LOADS.DAT", "SOUNDS.DAT", "SPEECH.DAT", "ICON.SYS", "LAND00.DAT", "README.TXT"].map(String::from).to_vec();
        names.extend((0..rooms).flat_map(|n| [format!("ROOM{n:02}.DAT"), format!("CAST{n:02}.DAT")]));
        names.push(format!("CAST{rooms:02}.DAT"));
        names.extend((0..looks).map(|i| format!("ME{i:02}.DAT")));
        names.into_iter().map(|name| iso::File { name, data: vec![] }).collect::<Vec<_>>()
    };
    let (with, note) = attach(opening(11, 8), titles.clone(), disc::BOOT);
    assert_eq!(note, None, "opening disc fits TITLES.DAT in root sector 1");
    assert!(disc_of(with).is_ok(), "opening disc with TITLES.DAT builds cleanly");
}

/// Point 2 (#221): on-disc outdoor save (`world != 0`, `room = land_number`) gets the nearest
/// outdoor view in `TITLES.DAT`, while off-disc outdoor place (`world != 0`, `room == NO_ROOM`) is excluded.
#[test]
fn outdoor_on_disc_save_gets_outdoor_picture_and_off_disc_is_skipped() {
    use story::{Kind, NO_ROOM};
    let mut s = story::Story::default();
    let f_in = s.define(0x0010_3DF9, Kind::Place, 0);
    s.places.push(story::Place { form: f_in, world: 0, x: 0, y: 0, room: 0, ..Default::default() });
    let f_out_on = s.define(0x0010_706E, Kind::Place, 1);
    // Street before the saloon: cell (-18, 0) lies inside opening land pseudo-room 11.
    s.places.push(story::Place { form: f_out_on, world: 9, x: -18, y: 0, room: 11, ..Default::default() });
    let f_out_off = s.define(0x0099_0001, Kind::Place, 2);
    s.places.push(story::Place { form: f_out_off, world: 9, x: -18, y: 0, room: NO_ROOM, ..Default::default() });

    let saved = fnvps2::titles::saved(&s);
    assert_eq!(saved.len(), 2, "off-disc outdoor place must be excluded: {saved:?}");
    assert_eq!(saved[1].room, NO_ROOM, "on-disc outdoor place must map by world square, not land pseudo-room");
    assert!(saved[1].square.is_some());
    assert!(fnvps2::titles::rooms_of(&s).at(0x0010_706E).is_none(), "rooms_of must exclude outdoor pseudo-room");
}

/// Point 8 (#221): when writing a PNG fails (e.g. target file path is an existing directory),
/// `views::run` leaves existing PNGs intact and reports the failing path.
#[test]
fn views_write_failure_keeps_old_pngs_and_reports_path() {
    let (files, out) = (Folder::new("views-fail-in"), Folder::new("views-fail-out"));
    kilnlight_files(&files.path(""));
    let first = &TRIAL[0];
    let keep = out.path(&format!("0_{}.before.png", first.name));
    std::fs::create_dir_all(out.path("")).expect("out dir");
    std::fs::write(&keep, b"OLD_PNG").expect("sentinel");
    // Blocking directory at `0_kiln.after.png` forces atomic rename/write failure.
    let blocker = out.path(&format!("0_{}.after.png", first.name));
    std::fs::create_dir_all(&blocker).expect("blocker dir");
    let err = fnvps2::views::run(std::slice::from_ref(first), &files.path(""), &out.path("")).unwrap_err();
    assert!(err.contains(&format!("0_{}.after.png", first.name)), "error must name failing path: {err}");
    assert_eq!(std::fs::read(&keep).expect("kept"), b"OLD_PNG", "old PNG must not be deleted on write failure");
}
