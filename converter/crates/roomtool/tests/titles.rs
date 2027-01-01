//! The pictures behind the title (`format/titles.md`): their file, its places for saves, their drawing and its palette (docs/invariants.md, 50.1 to 50.3).
use room::{Alpha, Collision, Image, Indexed, Mesh, Point, Room};
use roomtool::titles::{self, Look, Picture, Piece, Saved, Shown, Source, View, Where};
use std::collections::HashSet;

/// The console's screen: 512 x 448 dots, 75 degrees across (`runtime/core/view.cpp`).
const FX: f32 = 256.0 / 0.76732699;
const FY: f32 = FX * (448.0 / 3.0) / (512.0 / 4.0);

const SECTOR: usize = 2048;
const PICTURE: usize = 65 * SECTOR;
const CRC_BYTES: usize = 132_096;

const WIDE: usize = 512;
const HIGH: usize = 256;

/// The texel (x, y) of the picture, or anywhere when it is not drawn.
fn texel(picture: &[[u8; 3]], x: usize, y: usize) -> [u8; 3] {
    picture.get(y * WIDE + x).copied().unwrap_or([255, 0, 255])
}

/// A white texture.
fn white() -> Indexed {
    Image::from_fn(8, 8, |_, _| [255; 4]).index(Alpha::Opaque)
}

/// A room of white-lit meshes that stop nobody.
fn room(textures: Vec<Indexed>, meshes: &[Mesh]) -> Room {
    Room::build([0.0; 3], 0.0, textures, meshes, Collision::build(&[]).expect("no solid"))
}

/// A quad of four corners, all of one colour of light.
fn quad(points: [[f32; 3]; 4]) -> Mesh {
    Mesh { texture: 0, points: points.map(|position| Point { position, normal: [0.0; 3], uv: [0.5; 2], color: [1.0; 3] }).to_vec(), triangles: vec![[0, 1, 2], [0, 2, 3]] }
}

/// A small white mark where the console's screen shows the point that is `r` to the right, `u` above and `z` ahead of the eye.
fn mark(r: f32, u: f32, z: f32, yaw: f32, pitch: f32) -> Mesh {
    let (sy, cy) = yaw.sin_cos();
    let (sp, cp) = pitch.sin_cos();
    let (right, up, ahead) = ([sy, -cy, 0.0], [-sp * cy, -sp * sy, cp], [cp * cy, cp * sy, sp]);
    let at: [f32; 3] = std::array::from_fn(|k| r * right[k] + u * up[k] + z * ahead[k]);
    quad([[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]].map(|[a, b]| std::array::from_fn(|k| at[k] + 1.5 * (a * right[k] + b * up[k]))))
}

/// Where the light of the picture is, on the whole: the column and the row of its middle.
fn middle(picture: &[[u8; 3]]) -> (f64, f64) {
    let (mut sum, mut columns, mut rows) = (0f64, 0f64, 0f64);
    for (at, c) in picture.iter().enumerate() {
        let light = f64::from(c[0]) / 255.0;
        sum += light;
        columns += light * (at % WIDE) as f64;
        rows += light * (at / WIDE) as f64;
    }
    (columns / sum, rows / sum)
}

/// 50.2: the same angle of view as in play on a screen of 4:3. A texel is one dot wide and 1.75 dots high: what the console shows in the
/// middle of a texel is in the middle of that texel, at the corners, in the middle, and with a yaw and a pitch.
#[test]
fn a_title_view_has_the_angle_of_play_on_its_texels() {
    for (yaw, pitch) in [(0.0, 0.0), (1.0, 0.25)] {
        for (x, y) in [(40, 20), (471, 20), (40, 235), (471, 235), (256, 128)] {
            // The middle of the texel is at these dots of the console's screen; 100 units ahead of the eye it is `r` to the right and `u` above.
            let (dot_x, dot_y) = (x as f32 + 0.5, 1.75 * y as f32 + 0.875);
            let (r, u) = (100.0 * (dot_x - 256.0) / FX, 100.0 * (224.0 - dot_y) / FY);
            let picture = titles::draw(&room(vec![white()], &[mark(r, u, 100.0, yaw, pitch)]), false, &Look { eye: [0.0; 3], yaw, pitch, hour: 12.0 });
            let (column, row) = middle(&picture);
            assert!((column - x as f64).abs() < 0.1 && (row - y as f64).abs() < 0.1, "yaw {yaw}, pitch {pitch}: the mark of texel {x}, {y} is at {column}, {row}");
        }
    }
}

/// 50.2: a texel is the mean of 4 x 7 points of the console's screen: an edge laid at 3 of the 7 rows, and at 1 of the 4 columns.
#[test]
fn a_title_texel_is_the_mean_of_4_by_7_samples() {
    // An edge along the row of texels 100, at its third point down: the four below are white.
    let top = 200.0 * (224.0 - (1.75 * 100.0 + 3.0 * 0.25)) / FY;
    let floor_wall = quad([[200.0, -160.0, -200.0], [200.0, 160.0, -200.0], [200.0, 160.0, top], [200.0, -160.0, top]]);
    let picture = titles::draw(&room(vec![white()], &[floor_wall]), false, &Look { eye: [0.0; 3], yaw: 0.0, pitch: 0.0, hour: 12.0 });
    assert_eq!(texel(&picture, 256, 99), [0; 3], "above the edge");
    for c in texel(&picture, 256, 100) {
        assert!(c.abs_diff((255.0f32 * 4.0 / 7.0).round() as u8) <= 1, "four of seven points: {c}");
    }
    assert_eq!(texel(&picture, 256, 101), [255; 3], "below the edge");

    // An edge along the column of texels 300, at its first point from the left: the three to the right are white.
    let side = 200.0 * (300.25 - 256.0) / FX;
    let side_wall = quad([[200.0, -160.0, -200.0], [200.0, -side, -200.0], [200.0, -side, 160.0], [200.0, -160.0, 160.0]]);
    let picture = titles::draw(&room(vec![white()], &[side_wall]), false, &Look { eye: [0.0; 3], yaw: 0.0, pitch: 0.0, hour: 12.0 });
    assert_eq!(texel(&picture, 299, 128), [0; 3], "left of the edge");
    for c in texel(&picture, 300, 128) {
        assert!(c.abs_diff((255.0f32 * 3.0 / 4.0).round() as u8) <= 1, "three of four points: {c}");
    }
    assert_eq!(texel(&picture, 301, 128), [255; 3], "right of the edge");
}

/// A picture whose first 128 rows are the sky that `sky` gives for a texel, over land of many colours: 512 of them.
fn over_land(sky: impl Fn(usize, usize) -> [u8; 3]) -> Vec<[u8; 3]> {
    const SKY: usize = 128;
    (0..WIDE * HIGH)
        .map(|at| {
            let (x, y) = (at % WIDE, at / WIDE);
            if y < SKY {
                sky(x, y)
            } else {
                let n = ((x as u32).wrapping_mul(73_856_093) ^ (y as u32).wrapping_mul(19_349_663) ^ 0x9e37_79b9).wrapping_mul(2_654_435_761);
                std::array::from_fn(|k| 16 + (n >> (k * 3 + 8)) as u8 % 8 * 32)
            }
        })
        .collect()
}

/// A sky that rises slowly and leans to one side, over land of many colours: far more than 256 between them.
fn sky_over_land() -> Vec<[u8; 3]> {
    over_land(|x, y| {
        // Blue above, paler toward the horizon, and a little other toward the right.
        let (rise, lean) = (y as f64 / 127.0, x as f64 / 511.0);
        std::array::from_fn(|k| [20.0, 40.0, 110.0][k] + [60.0, 70.0, 50.0][k] * rise + [10.0, 6.0, -8.0][k] * lean).map(|c| (c + 0.5) as u8)
    })
}

/// The palette's colour nearest to `a`, as the crow flies, and the first of those as far.
fn closest(palette: &[[u8; 3]], a: [u8; 3]) -> [u8; 3] {
    *palette.iter().min_by_key(|c| (0..3).map(|k| (i32::from(c[k]) - i32::from(a[k])).pow(2)).sum::<i32>()).unwrap()
}

/// How many squares of 8 x 8 texels of the sky, at every place, show on average more than one level from what was drawn, in a colour.
fn bands(shown: &[[u8; 3]], drawn: &[[u8; 3]], sky: usize) -> usize {
    const SIDE: usize = 8;
    let mut over = 0;
    for y in 0..sky - SIDE + 1 {
        for x in 0..WIDE - SIDE + 1 {
            for k in 0..3 {
                let error: i32 = (0..SIDE * SIDE).map(|i| i32::from(shown[(y + i / SIDE) * WIDE + x + i % SIDE][k]) - i32::from(drawn[(y + i / SIDE) * WIDE + x + i % SIDE][k])).sum();
                over += usize::from(error.abs() > i32::try_from(SIDE * SIDE).expect("64"));
            }
        }
    }
    over
}

/// 50.2: one palette of 256 for the whole picture, with a mild dithering and no bands. Mild: a texel shows a colour at most 4 levels in
/// red, green and blue from what was drawn, wherever the palette has one that near; where it has none, its nearest colour. No bands:
/// every square of 8 x 8 texels of the sky, at every place, is within one level of what was drawn on average, in each colour. The same
/// count finds bands when every texel shows only the palette's nearest colour.
#[test]
fn a_sky_in_a_title_view_has_no_bands() {
    const SKY: usize = 128;
    const STRAY: u8 = 4;
    let colors = sky_over_land();
    let count = |part: &[[u8; 3]]| part.iter().collect::<HashSet<_>>().len();
    assert_eq!(count(&colors[SKY * WIDE..]), 512, "the land has 512 colours");
    assert!(count(&colors[..SKY * WIDE]) > 2000, "the sky alone has more colours than a palette");
    let picture = titles::quantize(&colors);
    assert!(picture.texels.iter().all(|t| usize::from(*t) < 256));
    let shown: Vec<[u8; 3]> = picture.texels.iter().map(|t| picture.colors[usize::from(*t)]).collect();
    assert!(count(&shown) <= 256, "one palette");

    // Mild.
    for (at, (a, b)) in colors.iter().zip(&shown).enumerate() {
        if (0..3).all(|k| b[k].abs_diff(a[k]) <= STRAY) {
            continue;
        }
        assert_eq!(*b, closest(&picture.colors, *a), "texel {}, {}: {b:?} where {a:?} was drawn: further than {STRAY} levels from it, and not the palette's nearest", at % WIDE, at / WIDE);
    }

    // No bands.
    assert_eq!(bands(&shown, &colors, SKY), 0, "squares of 8 x 8 texels of the sky more than one level from what was drawn");
    let plain: Vec<[u8; 3]> = colors.iter().map(|a| closest(&picture.colors, *a)).collect();
    let plain = bands(&plain, &colors, SKY);
    assert!(plain > 100, "without the dithering the sky has {plain} squares that band: too few for the count to see bands");

    // A picture of one colour, or of 64, keeps its colours.
    let few = (0..WIDE * HIGH).map(|at| [(at / 40 % 8 * 30) as u8, (at % 8 * 30) as u8, 128]).collect();
    for few in [vec![[10, 200, 30]; WIDE * HIGH], few] {
        let picture = titles::quantize(&few);
        assert!(picture.texels.iter().zip(&few).all(|(t, a)| picture.colors[usize::from(*t)] == *a), "a picture of few colours keeps its colours");
    }
}

/// 50.2: the dithering is not laid down in the same way in each row of a sky. Without the little of its own that each texel has
/// (`rustle`), the rows of a sky that changes only from row to row are set down in a pattern that comes back every few rows: 16, 20 and
/// 35 of about 60 dithered rows are then like an earlier row of their colour, which bands the sky. Fewer than one in ten may be.
#[test]
fn a_sky_is_not_dithered_the_same_way_in_each_row() {
    const SKY: usize = 128;
    for step in [8, 16, 24] {
        // A sky of one colour for `step` rows, then one level other: it changes only from row to row.
        let colors = over_land(|_, y| {
            let n = u8::try_from(y / step).expect("at most 16");
            [60 + n, 120 + n, 200 - n / 2]
        });
        let picture = titles::quantize(&colors);
        let shown: Vec<[u8; 3]> = picture.texels.iter().map(|t| picture.colors[usize::from(*t)]).collect();
        let row = |y: usize| &shown[y * WIDE..(y + 1) * WIDE];
        let mut earlier: Vec<([u8; 3], &[[u8; 3]])> = vec![];
        let (mut rows, mut alike) = (0, 0);
        for y in 0..SKY {
            if row(y).iter().all(|t| t == &row(y)[0]) {
                continue; // One colour from end to end: nothing was dithered in this row.
            }
            rows += 1;
            let drawn = colors[y * WIDE];
            alike += usize::from(earlier.iter().filter(|(c, _)| *c == drawn).any(|(_, r)| *r == row(y)));
            earlier.push((drawn, row(y)));
        }
        assert!(rows > 60, "the sky that changes every {step} rows has {rows} rows that are dithered: too few to count");
        assert!(alike * 10 < rows, "the sky that changes every {step} rows: {alike} of {rows} dithered rows are like an earlier row of their colour");
    }
}

/// 50.2: the same bytes with 1, 2 and 3 threads, and with none chosen: a whole room with its palette and its file.
#[test]
fn title_views_are_the_same_bytes_with_any_threads() {
    let room = roomtool::pottery::build(9);
    let look = Look { eye: room::preview::eye(&room), yaw: room.yaw, pitch: 0.0, hour: 21.0 };
    let whole = |land| titles::write(&[titles::quantize(&titles::draw(&room, land, &look))], 1, &[]).expect("written");
    let (indoor, outdoor) = (whole(false), whole(true));
    assert!(indoor != outdoor, "the room changes with the light of the land");
    for threads in [1, 2, 3] {
        let pool = rayon::ThreadPoolBuilder::new().num_threads(threads).build().expect("a pool");
        assert_eq!(pool.install(|| whole(false)), indoor, "{threads} threads");
        assert_eq!(pool.install(|| whole(true)), outdoor, "{threads} threads");
    }
}

/// 50.2: the drawing calls no sine, cosine or power of the platform: what it draws is the same on every PC.
#[test]
fn title_drawing_uses_no_sine_or_power_of_the_platform() {
    let source = include_str!("../src/titles.rs");
    for word in [".sin(", ".cos(", "sin_cos(", ".tan(", "powf(", ".pow(", ".exp(", ".ln(", ".log2(", ".log10(", "atan", "asin", "acos", "hypot(", "cbrt(", "exp2", "mul_add", "to_radians(", "to_degrees("] {
        let code = source.lines().map(|l| l.split("//").next().unwrap_or("")).collect::<Vec<_>>().join("\n");
        assert!(!code.contains(word), "the drawing says `{word}`");
    }
}

/// A picture of 256 colours and a pattern of texels that depends on `seed`: every colour is used.
fn picture(seed: u8) -> Picture {
    let colors = std::array::from_fn(|i| [(i as u8) ^ seed, (i as u8).wrapping_mul(3).wrapping_add(seed), !(i as u8)]);
    let texels = (0..512 * 256).map(|at| ((at * 7 + at / 512 * 13 + usize::from(seed) * 29) % 256) as u8).collect();
    Picture { colors, texels }
}

/// The CRC-32 of a ZIP file, bit by bit, as the format names it: written here on its own.
fn crc32(bytes: &[u8]) -> u32 {
    let mut c = !0u32;
    for b in bytes {
        c ^= u32::from(*b);
        for _ in 0..8 {
            c = if c & 1 == 1 { c >> 1 ^ 0xedb8_8320 } else { c >> 1 };
        }
    }
    !c
}

/// The order in which the GS reads a palette of 256 (`format/room.md`): in every 32 colours, the two middle groups of 8 are the other way round.
fn csm1(i: usize) -> usize {
    i & !0x18 | (i & 8) << 1 | (i & 16) >> 1
}

fn u32at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(bytes[at..at + 4].try_into().expect("four bytes"))
}

fn u16at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes(bytes[at..at + 2].try_into().expect("two bytes"))
}

/// 50.1: sector 0 as version 2 has it, every picture at `1 + 65 n` sectors, 65 sectors long; the colours in the order of the rooms' palettes with
/// A = 0x80; the CRC-32 of the first 132,096 bytes; zero everywhere else. No picture: one sector. A 33rd picture is refused, and so is everything
/// else that the console's check would refuse.
#[test]
fn titles_file_is_laid_out_as_the_format_says() {
    let none = titles::write(&[], 0, &[]).expect("a file without pictures");
    assert_eq!(none.len(), SECTOR, "a file without pictures is one sector");
    assert_eq!(&none[..16], b"TITL\x02\0\0\0\0\0\0\0\0\0\0\0");
    assert!(none[16..].iter().all(|b| *b == 0));

    let pictures: Vec<Picture> = [3, 200, 61].map(picture).to_vec();
    // Two of the three are for the title by chance; the places 5 and 300 have the pictures 1 and 0.
    let file = titles::write(&pictures, 2, &[(5, 1), (300, 0)]).expect("a file with three pictures");
    assert_eq!(file.len(), (1 + 3 * 65) * SECTOR);
    assert_eq!(&file[..4], b"TITL", "the name");
    assert_eq!(u32at(&file, 4), 2, "version 2");
    assert_eq!(u32at(&file, 8), 3, "how many pictures");
    assert_eq!(u32at(&file, 12), 2, "how many of them are for the title by chance");
    for (n, p) in pictures.iter().enumerate() {
        let at = (1 + 65 * n) * SECTOR;
        assert_eq!(u32at(&file, 16 + 8 * n) as usize, at / SECTOR, "picture {n} begins at sector {}", at / SECTOR);
        assert_eq!(u32at(&file, 20 + 8 * n), crc32(&file[at..at + CRC_BYTES]), "the CRC of picture {n}");
        for k in 0..256 {
            assert_eq!(file[at + 4 * k..at + 4 * k + 4], [p.colors[csm1(k)][0], p.colors[csm1(k)][1], p.colors[csm1(k)][2], 0x80], "colour {k} of picture {n}");
        }
        assert_eq!(file[at + 1024..at + CRC_BYTES], p.texels[..], "the texels of picture {n}");
        assert!(file[at + CRC_BYTES..at + PICTURE].iter().all(|b| *b == 0), "zeros to the end of picture {n}");
    }
    assert!(file[16 + 8 * 3..272].iter().all(|b| *b == 0), "room for 32 pictures, and zero behind the third");
    assert_eq!(u16at(&file, 272), 2, "how many places");
    assert_eq!(u16at(&file, 274), 0, "zero");
    assert_eq!(&file[276..284], &[5, 0, 1, 0, 44, 1, 0, 0][..], "the places 5 and 300 (0x012c), by number, rising, each with its picture and zero");
    assert!(file[284..SECTOR].iter().all(|b| *b == 0), "the rest of sector 0");

    // 32 pictures and 443 places: the last ends where the sector ends.
    let all: Vec<Picture> = (0..32).map(picture).collect();
    let every: Vec<(u16, u8)> = (0..443).map(|i| (i as u16 + 1, (i % 32) as u8)).collect();
    let file = titles::write(&all, 32, &every).expect("32 pictures and 443 places");
    assert_eq!(file.len(), (1 + 32 * 65) * SECTOR, "nothing follows the last picture");
    assert_eq!(u32at(&file, 16 + 8 * 31) as usize, 1 + 65 * 31);
    assert_eq!(&file[276 + 4 * 442..SECTOR], &[443u16.to_le_bytes(), [(442 % 32) as u8, 0]].concat(), "the last place ends the sector");
    // One place more does not fit; nor does a 33rd picture, more by chance than there are pictures, a place whose picture is not there, a place
    // twice, and places that do not rise.
    let mut more = every.clone();
    more.push((1000, 0));
    assert!(titles::write(&all, 32, &more).is_err(), "444 places");
    let mut thirty_three = all.clone();
    thirty_three.push(picture(99));
    assert!(titles::write(&thirty_three, 0, &[]).is_err(), "a 33rd picture is refused");
    assert!(titles::write(&all, 33, &[]).is_err(), "more by chance than there are pictures");
    assert!(titles::write(&pictures, 2, &[(5, 3)]).is_err(), "a place whose picture is not there");
    assert!(titles::write(&pictures, 2, &[(5, 0), (5, 1)]).is_err(), "a place twice");
    assert!(titles::write(&pictures, 2, &[(300, 0), (5, 1)]).is_err(), "places that do not rise");
    assert_eq!(titles::write(&all, 32, &every).expect("again"), file, "the same file again");

    // A picture of another size is refused.
    let mut torn = picture(5);
    torn.texels.push(0);
    assert!(titles::write(&[torn], 0, &[]).is_err());
}

/// A disc for the places of saves: two rooms of the disc, the places 7 and 9; nothing else is on it.
struct TwoRooms;

impl Source for TwoRooms {
    fn room_of(&self, place: u32) -> Option<u16> {
        match place {
            7 => Some(0),
            9 => Some(1),
            _ => None,
        }
    }
    fn room(&self, number: u16) -> Result<Room, String> {
        Err(format!("ROOM{number:02}.DAT is not in this disc"))
    }
    fn piece(&self, at: [f32; 2]) -> Result<Option<Piece>, String> {
        Err(format!("no land at {at:?}"))
    }
}

fn view(at: Where, eye: [f32; 3], name: &'static str, shown: Shown) -> View {
    View { at, eye, yaw: 0.0, pitch: 0.0, hour: 12.0, name, shown }
}

/// 50.1: a room has the first picture drawn in it; a square of land has the outdoor picture whose eye is nearest to its middle. The places
/// are by number, rising; a place without a picture is not there; where more than 443 have one, those nearest to the eye of their
/// picture stay. The file takes what comes of it.
#[test]
fn a_save_finds_the_picture_of_its_place() {
    const NO_ROOM: u16 = 0xffff;
    let views = [
        view(Where::Room(7), [0.0, 0.0, 114.0], "hall", Shown::Chance),
        view(Where::Room(7), [100.0, 0.0, 114.0], "hall again", Shown::Place),
        // Left out before this: not among the pictures.
        view(Where::Room(9), [0.0, 0.0, 114.0], "yard", Shown::Place),
        view(Where::Land, [1000.0, 1000.0, 200.0], "hill", Shown::Place),
        view(Where::Land, [5000.0, 5000.0, 200.0], "far", Shown::Place),
        view(Where::Land, [2048.0 * 550.0, 0.0, 200.0], "over", Shown::Place),
    ];
    // The pictures 0 to 3, and the view each was drawn from.
    let pictures = [0, 1, 3, 4];
    let saved = |number: u16, room: u16, square: Option<[f32; 2]>| Saved { number, room, square };
    let all = [
        saved(9, 1, None),                               // the yard: no picture was drawn in it
        saved(4, 0, None),                               // the hall: the first of the two drawn there
        saved(2, NO_ROOM, Some([960.0, 980.0])),         // the hill is nearer than the far
        saved(31, NO_ROOM, None),                        // neither a room nor a square
        saved(30, NO_ROOM, Some([4000.0, 4100.0])),      // the far is nearer
    ];
    let had = titles::places(&TwoRooms, &all, &views, &pictures);
    assert_eq!(had, [(2, 2), (4, 0), (30, 3)], "by number, rising, and only where there is a picture");

    // 501 squares in a row, the middle of each at its number times 2,048, and one picture outdoors with its eye over the square 550:
    // the 221 squares on each side of it stay.
    let squares: Vec<Saved> = (300..=800).map(|n| saved(n, NO_ROOM, Some([2048.0 * n as f32, 0.0]))).collect();
    let had = titles::places(&TwoRooms, &squares, &[views[5]], &[0]);
    let numbers: Vec<u16> = had.iter().map(|p| p.0).collect();
    assert_eq!((had.len(), had[0], had[442]), (443, (329, 0), (771, 0)), "the nearest 443, rising");
    assert_eq!(numbers, (329..=771).collect::<Vec<_>>());
    // Of two outdoor pictures a square has the one whose eye is nearer, whichever comes first.
    let two = [views[3], views[4]];
    let near = [saved(2, NO_ROOM, Some([4096.0, 4096.0])), saved(1, NO_ROOM, Some([0.0, 0.0]))];
    assert_eq!(titles::places(&TwoRooms, &near, &two, &[0, 1]), [(1, 0), (2, 1)]);
    assert_eq!(titles::places(&TwoRooms, &near, &[views[4], views[3]], &[1, 0]), [(1, 0), (2, 1)], "by the view each was drawn from, not by the order of the table");

    // What comes of the first table goes into the file, and the file says it back.
    let pictures_of: Vec<Picture> = pictures.iter().map(|&v| picture(v as u8)).collect();
    let file = titles::write(&pictures_of, 1, &titles::places(&TwoRooms, &all, &views, &pictures)).expect("written");
    assert_eq!(u16at(&file, 272), 3, "how many places");
    assert_eq!(&file[276..288], &[2, 0, 2, 0, 4, 0, 0, 0, 30, 0, 3, 0][..]);
}

/// A texture of one colour.
fn flat(color: [u8; 3]) -> Indexed {
    Image::from_fn(8, 8, |_, _| [color[0], color[1], color[2], 255]).index(Alpha::Opaque)
}

/// A panel with a texture of its own.
fn panel(texture: usize, points: [[f32; 3]; 4]) -> Mesh {
    Mesh { texture, points: points.map(|position| Point { position, normal: [0.0; 3], uv: [0.5; 2], color: [1.0; 3] }).to_vec(), triangles: vec![[0, 1, 2], [0, 2, 3]] }
}

fn triangles(points: [[f32; 3]; 4]) -> [[[f32; 3]; 3]; 2] {
    [[points[0], points[1], points[2]], [points[0], points[2], points[3]]]
}

fn solids(meshes: &[Mesh]) -> Collision {
    let triangles: Vec<[[f32; 3]; 3]> = meshes.iter().flat_map(|m| m.triangles.iter().map(|t| t.map(|i| m.points[i as usize].position))).collect();
    Collision::build(&triangles).expect("solids")
}

/// A hall: a red floor, green walls in two planes 20 apart, a blue roof, and a yellow corner that stands out from a wall.
fn hall() -> Room {
    let textures = [[200, 40, 40], [40, 200, 40], [40, 40, 200], [200, 200, 40]].map(flat).to_vec();
    let (lo, hi) = (-430.0, 430.0);
    let side = |a: f32| [[a, lo, 0.0], [a, hi, 0.0], [a, hi, 336.0], [a, lo, 336.0]];
    let across = |b: f32| [[lo, b, 0.0], [hi, b, 0.0], [hi, b, 336.0], [lo, b, 336.0]];
    let meshes = vec![
        panel(0, [[lo, lo, 0.0], [hi, lo, 0.0], [hi, hi, 0.0], [lo, hi, 0.0]]),
        panel(2, [[lo, lo, 336.0], [hi, lo, 336.0], [hi, hi, 336.0], [lo, hi, 336.0]]),
        panel(1, side(410.0)),
        panel(1, side(-410.0)),
        panel(1, side(430.0)),
        panel(1, side(-430.0)),
        panel(1, across(410.0)),
        panel(1, across(-410.0)),
        panel(1, across(430.0)),
        panel(1, across(-430.0)),
        panel(3, [[300.0, -100.0, 0.0], [300.0, 100.0, 0.0], [300.0, 100.0, 300.0], [300.0, -100.0, 300.0]]),
        panel(3, [[200.0, 10.0, 0.0], [300.0, 10.0, 0.0], [300.0, 10.0, 300.0], [200.0, 10.0, 300.0]]),
    ];
    Room::build([-360.0, -40.0, 0.0], 0.0, textures, &meshes, solids(&meshes))
}

/// A piece of the land: a green ground with a red hill, drawn from the corner of its square and solid where it is in the world.
fn hill() -> Room {
    let textures = [[40, 200, 40], [200, 40, 40]].map(flat).to_vec();
    let shift = |p: [f32; 3]| [p[0] + 4096.0, p[1] + 4096.0, p[2]];
    let ground = [[0.0, 0.0, 0.0], [2048.0, 0.0, 0.0], [2048.0, 2048.0, 0.0], [0.0, 2048.0, 0.0]];
    let rise = [[1300.0, 700.0, 0.0], [1300.0, 1300.0, 0.0], [1300.0, 1300.0, 300.0], [1300.0, 700.0, 300.0]];
    let solid: Vec<[[f32; 3]; 3]> = [ground, rise].into_iter().flat_map(triangles).map(|t| t.map(shift)).collect();
    Room::build([0.0; 3], 0.0, textures, &[panel(0, ground), panel(1, rise)], Collision::build(&solid).expect("solids"))
}

/// A disc made in memory: rooms by the number of their file, which room each place of the story is in, and pieces of the land.
#[derive(Clone)]
struct SmallDisc {
    places: Vec<(u32, u16)>,
    rooms: Vec<Room>,
    /// Around a point of the world: the square of a piece, its room, and the corner its own units begin at.
    pieces: Vec<([f32; 2], usize, Room, [f32; 3])>,
    /// The room whose file makes the reader stop, as one that is not a room might.
    broken: Option<u16>,
}

impl Source for SmallDisc {
    fn room_of(&self, place: u32) -> Option<u16> {
        self.places.iter().find(|p| p.0 == place).map(|p| p.1)
    }
    fn room(&self, number: u16) -> Result<Room, String> {
        assert!(self.broken != Some(number), "ROOM{number:02}.DAT: a corner names a texture that is not there");
        self.rooms.get(usize::from(number)).cloned().ok_or_else(|| format!("ROOM{number:02}.DAT is not on the disc"))
    }
    fn piece(&self, at: [f32; 2]) -> Result<Option<Piece>, String> {
        let near = |p: &[f32; 2]| (p[0] - at[0]).abs() < 1024.0 && (p[1] - at[1]).abs() < 1024.0;
        Ok(self.pieces.iter().find(|p| near(&p.0)).map(|p| Piece { square: p.1, room: p.2.clone(), origin: p.3 }))
    }
}

/// 50.3: what cannot be drawn is left out, with one note that names the view: a place that is not on the disc, a room whose file is not
/// there, no piece of the land, an eye inside a wall (between two walls 20 apart, and in a corner: at both ends of a line through it), an
/// eye under the ground, a picture that is nearly all of one colour, and a reader that stops. The rest is drawn, each once: those for the
/// title by chance come first, wherever they are in the table. With no view left, nothing is drawn.
#[test]
fn views_that_cannot_be_drawn_are_left_out_with_one_note() {
    let disc = SmallDisc { places: vec![(4, 0), (8, 3), (11, 4)], rooms: vec![hall()], pieces: vec![([5000.0, 5000.0], 5, hill(), [4096.0, 4096.0, 0.0])], broken: Some(4) };
    let views = [
        view(Where::Land, [50_000.0, 0.0, 200.0], "no land", Shown::Place),
        view(Where::Land, [5000.0, 5000.0, 100.0], "hill", Shown::Place),
        view(Where::Land, [5000.0, 5000.0, -50.0], "under the hill", Shown::Place),
        view(Where::Room(4), [420.0, 0.0, 114.0], "in the wall", Shown::Chance),
        view(Where::Room(4), [290.0, 0.0, 114.0], "in the corner", Shown::Chance),
        view(Where::Room(4), [-360.0, -40.0, -100.0], "under the floor", Shown::Chance),
        view(Where::Room(4), [395.0, 0.0, 114.0], "blank wall", Shown::Chance),
        view(Where::Room(99), [0.0, 0.0, 114.0], "nowhere", Shown::Chance),
        view(Where::Room(8), [0.0, 0.0, 114.0], "gone", Shown::Chance),
        view(Where::Room(11), [0.0, 0.0, 114.0], "broken", Shown::Chance),
        view(Where::Room(4), [-360.0, -40.0, 114.0], "hall", Shown::Chance),
    ];
    let mut drawn = vec![];
    let made = titles::make(&views, &disc, |n, before, after| drawn.push((n, before.len(), after.texels.len(), after.colors.len())));
    assert_eq!((made.pictures.len(), made.views.as_slice(), made.chance), (2, [10, 1].as_slice(), 1), "the hall, by chance, comes first wherever it is in the table; then the hill");
    assert_eq!(drawn, [(10, WIDE * HIGH, WIDE * HIGH, 256), (1, WIDE * HIGH, WIDE * HIGH, 256)], "each picture, before and after the palette");
    assert_eq!(
        made.notes,
        [
            "no land: the land has no piece where the eye is",
            "under the hill: the eye is under the ground",
            "in the wall: the eye is inside a wall",
            "in the corner: the eye is inside a wall",
            "under the floor: the eye is under the ground",
            "blank wall: the picture is nearly all of one colour",
            "nowhere: place 99 is not on the disc",
            "gone: ROOM03.DAT is not on the disc",
            "broken: its reader or its drawing stopped: ROOM04.DAT: a corner names a texture that is not there",
        ],
        "one note for each, in the order of the table"
    );
    let had = titles::places(&disc, &[Saved { number: 4, room: 0, square: None }], &views, &made.views);
    assert_eq!(had, [(4, 0)], "the hall is room 0 on the disc");
    assert_eq!(titles::write(&made.pictures, made.chance, &had).expect("written").len(), (1 + 2 * 65) * SECTOR);

    // With no view left, nothing is drawn, and the file has no picture.
    let bad: Vec<View> = views.iter().filter(|v| !matches!(v.name, "hall" | "hill")).copied().collect();
    let made = titles::make(&bad, &disc, |_, _, _| panic!("nothing is drawn"));
    assert!(made.pictures.is_empty() && made.chance == 0, "no picture");
    assert_eq!(made.notes.len(), 9, "one note for each of the nine");
    assert_eq!(titles::write(&made.pictures, 0, &[]).expect("written").len(), SECTOR);
}

/// A disc whose reader of places stops the second time it is asked which room a place is in: the first time is while a view is drawn,
/// the second while the places of saves are looked for.
#[derive(Default)]
struct StopsTheSecondTime {
    asked: std::cell::Cell<u32>,
}

impl Source for StopsTheSecondTime {
    fn room_of(&self, place: u32) -> Option<u16> {
        if self.asked.replace(self.asked.get() + 1) > 0 {
            panic!("ROOM{place:02}.DAT: a corner names a texture that is not there");
        }
        Some(0)
    }
    fn room(&self, number: u16) -> Result<Room, String> {
        Ok(match number {
            0 => hall(),
            _ => panic!("ROOM{number:02}.DAT is not on the disc"),
        })
    }
    fn piece(&self, _: [f32; 2]) -> Result<Option<Piece>, String> {
        Ok(None)
    }
}

/// 50.3: the file of a table as a disc gets it (`titles::file`). With a view left out, the file has the picture that was drawn and the
/// place of the save that is in its room, and the notes say what was left out. With no view left, it is one sector without a picture,
/// and all the notes. Nothing here stops: two places of saves of one number, which the format refuses, give a file without pictures and
/// one note more, and a reader that stops while the places of saves are looked for gives a file without pictures and one note that says
/// what it said. Each file without pictures is the one the console takes.
#[test]
fn a_table_always_gives_a_file_and_never_stops() {
    let disc = SmallDisc { places: vec![(4, 0), (8, 3)], rooms: vec![hall()], pieces: vec![], broken: None };
    let views = [view(Where::Room(4), [-360.0, -40.0, 114.0], "hall", Shown::Chance), view(Where::Room(8), [0.0, 0.0, 114.0], "gone", Shown::Chance)];
    // The place 7 is in a room where no picture was drawn, and the room of the place 6 has no file on the disc.
    let saved = [Saved { number: 4, room: 0, square: None }, Saved { number: 6, room: 3, square: None }, Saved { number: 7, room: 9, square: None }];
    let none = titles::write(&[], 0, &[]).expect("a file without pictures");
    let (bytes, notes) = titles::file(&views, &disc, &saved, |n, before, after| assert_eq!((before.len(), after.texels.len()), (WIDE * HIGH, WIDE * HIGH), "what view {n} shows"));
    assert_eq!(notes, ["gone: ROOM03.DAT is not on the disc"]);
    assert_eq!((bytes.len(), u16at(&bytes, 272), &bytes[276..280]), ((1 + 65) * SECTOR, 1, &[4, 0, 0, 0][..]), "the picture of the hall, and the place 4 with it");

    let (bytes, notes) = titles::file(&views[1..], &disc, &saved, |_, _, _| panic!("nothing is drawn"));
    assert_eq!(bytes, none, "no view left: no picture");
    assert_eq!(notes, ["gone: ROOM03.DAT is not on the disc"], "and the note");

    let (bytes, notes) = titles::file(&views, &disc, &[saved[0], saved[0]], |_, _, _| ());
    assert_eq!(notes.len(), 2, "{notes:?}");
    assert!(notes[1].starts_with("the pictures behind the title are not in their file: place 4 has picture 0"), "{}", notes[1]);
    assert_eq!(bytes, none, "not one picture that its place cannot name");

    let (bytes, notes) = titles::file(&views, &StopsTheSecondTime::default(), &saved, |_, _, _| ());
    assert_eq!(notes, ["the pictures behind the title are left out: ROOM04.DAT: a corner names a texture that is not there"]);
    assert_eq!(bytes, none);
}

/// Point 3 (#221): `Room::read` restores indexed alpha to `0..=255`, so Blend and Add must divide
/// alpha by `255.0` (not `128.0`) while keeping horizon `GLOW` on `0..=128`.
#[test]
fn blend_and_add_divide_palette_alpha_by_255() {
    let make_scene = |alpha_kind: Alpha, rgba: [u8; 4]| {
        let tex = [Image::from_fn(8, 8, |_, _| rgba).index(alpha_kind)];
        let back_tex = Image::from_fn(8, 8, |_, _| [20, 40, 60, 255]).index(Alpha::Opaque);
        let back = panel(1, [[200.0, -400.0, -400.0], [200.0, 400.0, -400.0], [200.0, 400.0, 400.0], [200.0, -400.0, 400.0]]);
        let front = panel(0, [[100.0, -400.0, -400.0], [100.0, 400.0, -400.0], [100.0, 400.0, 400.0], [100.0, -400.0, 400.0]]);
        let mut r = Room::build([0.0; 3], 0.0, vec![tex[0].clone(), back_tex], &[back, front], Collision::build(&[]).expect("nothing solid"));
        r.background = [0, 0, 0];
        Room::read(&r.write()).expect("round-trip")
    };
    let look = Look { eye: [0.0; 3], yaw: 0.0, pitch: 0.0, hour: 15.5 };
    // Blend [200, 0, 0, 128] over black background -> ~[100, 0, 0] (NOT [200, 0, 0]!).
    let blend_room = {
        let tex = Image::from_fn(8, 8, |_, _| [200, 0, 0, 128]).index(Alpha::Blend);
        let front = panel(0, [[100.0, -400.0, -400.0], [100.0, 400.0, -400.0], [100.0, 400.0, 400.0], [100.0, -400.0, 400.0]]);
        let mut r = Room::build([0.0; 3], 0.0, vec![tex], &[front], Collision::build(&[]).expect("nothing solid"));
        r.background = [0, 0, 0];
        Room::read(&r.write()).expect("round-trip")
    };
    let bp = titles::draw(&blend_room, false, &look)[128 * WIDE + 256];
    assert!((95..=105).contains(&bp[0]) && bp[1] == 0 && bp[2] == 0, "blend over black gave {bp:?}, expected ~[100, 0, 0]");

    // Add [200, 0, 0, 128] over [20, 40, 60] -> ~[120, 40, 60] (NOT [220, 40, 60]!).
    let add_room = make_scene(Alpha::Add, [200, 0, 0, 128]);
    let ap = titles::draw(&add_room, false, &look)[128 * WIDE + 256];
    assert!((115..=125).contains(&ap[0]) && (38..=42).contains(&ap[1]) && (58..=62).contains(&ap[2]), "add over [20,40,60] gave {ap:?}, expected ~[120, 40, 60]");
}

/// Point 4 (#221): `places()` skips `Saved { number: 0, .. }` so the writer never emits place 0.
#[test]
fn places_skips_zero_place_number() {
    let disc = SmallDisc { places: vec![(4, 0)], rooms: vec![hall()], pieces: vec![], broken: None };
    let views = [view(Where::Room(4), [-360.0, -40.0, 114.0], "hall", Shown::Chance)];
    let saved = [Saved { number: 0, room: 0, square: None }, Saved { number: 4, room: 0, square: None }];
    let out = titles::places(&disc, &saved, &views, &[0]);
    assert_eq!(out, [(4, 0)], "place 0 must be skipped");
}
