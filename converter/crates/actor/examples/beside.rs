//! `beside <game> <out folder> <triangles> <sheet w> <sheet h> <id>...` or `beside <game> <out folder> <folder of CAST files> [<how many> <from>]` (all of them as they are there): people as the game's models are, as they were made, and as one closed skin: from the front, the side
//! and behind, 100, 300 and 800 units away; and how unlike the game's each is (1 - SSIM of the brightness). The pictures show the game's art: they stay in build/.
use actor::preview::{full, Loaded, Moment};
use actor::Options;
use roomtool::preview::{Camera, HEIGHT, WIDTH};

fn light(p: &[u8]) -> Vec<f32> { p.chunks(3).map(|c| 0.299 * f32::from(c[0]) + 0.587 * f32::from(c[1]) + 0.114 * f32::from(c[2])).collect() }

/// Over all squares of 8 dots where one of the two has something.
fn unlike(a: &[u8], b: &[u8]) -> f32 {
    let (a, b) = (light(a), light(b));
    let (mut sum, mut n) = (0.0f64, 0.0);
    for (y, x) in (0..HEIGHT - 8).step_by(2).flat_map(|y| (0..WIDTH - 8).step_by(2).map(move |x| (y, x))) {
        let all = |v: &[f32]| -> Vec<f64> { (0..64).map(|i| f64::from(v[(y + i / 8) * WIDTH + x + i % 8])).collect() };
        let (p, q) = (all(&a), all(&b));
        if p.iter().chain(&q).all(|v| *v < 1.0) { continue }
        let mean = |v: &[f64]| v.iter().sum::<f64>() / 64.0;
        let (mp, mq) = (mean(&p), mean(&q));
        let var = |v: &[f64], m: f64| v.iter().map(|x| (x - m).powi(2)).sum::<f64>() / 63.0;
        let both = p.iter().zip(&q).map(|(x, y)| (x - mp) * (y - mq)).sum::<f64>() / 63.0;
        sum += (2.0 * mp * mq + 6.5) * (2.0 * both + 58.5) / ((mp * mp + mq * mq + 6.5) * (var(&p, mp) + var(&q, mq) + 58.5));
        n += 1.0;
    }
    1.0 - (sum / f64::max(n, 1.0)) as f32
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let game = gamedata::Game::open(std::path::Path::new(&a[0]))?;
    let people = game.people()?;
    // Who, triangles and sheet.
    let mut all: Vec<(String, gamedata::Person, usize, [u32; 2])> = vec![];
    if a[2].parse::<usize>().is_ok() {
        for id in &a[5..] { all.push((id.clone(), people.who(id)?, a[2].parse()?, [a[3].parse()?, a[4].parse()?])) }
    } else {
        let tales = game.tales()?;
        let made = tales.make(&gamedata::story::Scope::opening())?;
        let mut seen = std::collections::BTreeSet::new();
        for n in 0..12 {
            let Ok(d) = std::fs::read(format!("{}/CAST{n:02}.DAT", a[2])) else { continue };
            let word = |at: usize| u32::from_le_bytes(d[at..at + 4].try_into().unwrap()) as usize;
            for i in 0..word(12) {
                let (body, at) = (word(word(16) + 16 * i) & 0xffff, word(word(16) + 16 * i + 4));
                let sheet = word(at + word(at + 40));
                let triangles = word(at + 16) / 3;
                let triangles = if triangles < 700 { 600 } else if triangles < 1100 { 1000 } else { 1800 };
                if triangles > 1100 || !seen.insert((body, triangles, sheet)) { continue }
                let who = tales.person(&made.bodies[body])?;
                if who.is_creature() { continue }
                all.push((format!("{n:02}-{body:03}-{:08X}-{triangles}", made.bodies[body].base), who, triangles, [sheet as u32 & 0xffff, sheet as u32 >> 16]));
            }
        }
        if let (Some(n), Some(from)) = (a.get(3).and_then(|v| v.parse::<usize>().ok()), a.get(4).and_then(|v| v.parse::<usize>().ok())) { all = all.into_iter().skip(from).take(n).collect() }
        println!("{} people", all.len());
    }
    std::fs::create_dir_all(&a[1])?;
    // How large a square of the picture is shown, and how many times larger.
    let far = [(100.0f32, 448usize, 1usize), (300.0, 160, 3), (800.0, 64, 7), (26.0, 448, 1)];
    let threads: usize = std::env::var("JOBS").ok().and_then(|j| j.parse().ok()).unwrap_or(2);
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| for _ in 0..threads { s.spawn(|| loop {
        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let Some((id, who, triangles, sheet)) = all.get(i) else { return };
        let options = |closed| Options { triangles: *triangles, sheet: *sheet, closed, ..Options::default() };
        let mut out = format!("{id}");
        let mut pictures: Vec<Vec<Vec<u8>>> = vec![vec![]; 3];
        for closed in [false, true] {
            let start = std::time::Instant::now();
            let (actor, notes, m, art) = actor::beside(&game, who, &options(closed)).unwrap();
            let took = start.elapsed().as_secs_f32();
            if closed || std::env::var("NOTES").is_ok() { out += &notes.iter().filter(|n| n.contains("skin") || n.contains("not") || n.contains(" of") || n.contains("worst")).map(|n| format!("\n    {n}")).collect::<String>() }
            // `WITHOUT=<part>`: as after a hit that takes it off.
            let gone = std::env::var("WITHOUT").ok().and_then(|p| p.parse::<u32>().ok());
            let stays: Vec<bool> = actor.triangle_tags.iter().map(|t| gone != Some(t & 31)).collect();
            let mut actor = actor;
            let mut keep = stays.iter();
            actor.triangles.retain(|_| *keep.next().unwrap());
            actor.triangle_tags.retain(|t| gone != Some(t & 31));
            let file = match actor.write() { Ok(f) => f, Err(e) => { println!("{out}\n  {id}: {e}: {} triangles {notes:?}", actor.triangles.len()); return } };
            std::fs::write(format!("{}/{id}-{}.actor", a[1], u8::from(closed)), &file).unwrap();
            let l = Loaded::new(&actor, &file).unwrap();
            out += &format!("\n  {}: {} triangles, {} points, {} bytes, {took:.1} s; unlike", if closed { "now" } else { "before" }, actor.triangles.len(), actor.points.len(), file.len());
            for (away, ..) in far {
                for yaw in [0.0f32, 1.57, 3.14] {
                    // `BELOW=1`: up from the ground, to look at stumps.
                    let below = std::env::var("BELOW").is_ok() && away == 100.0;
                    let camera = if below { Camera { eye: [away * yaw.cos(), away * yaw.sin(), 4.0], yaw: yaw + std::f32::consts::PI, pitch: 0.55 } } else { Camera { eye: [away * yaw.cos(), away * yaw.sin(), if away < 50.0 { 116.0 } else if away < 200.0 { 78.0 } else { 65.0 }], yaw: yaw + std::f32::consts::PI, pitch: 0.0 } };
                    if !closed { pictures[0].push(full(&m.full, &art, &m.still, &m.bind, &camera)) }
                    let ours = l.alone(&Moment { animation: 0, seconds: 0.0, towards: None, face: [0.0; 2] }, &camera);
                    let n = pictures[usize::from(closed) + 1].len();
                    out += &format!(" {:.3}", unlike(&pictures[0][n], &ours));
                    pictures[usize::from(closed) + 1].push(ours);
                }
                out += " |";
            }
            if closed { let t = &actor.textures[0]; let rgb: Vec<u8> = t.indices.iter().flat_map(|i| t.palette[*i as usize][..3].to_vec()).collect(); std::fs::write(format!("{}/{id}-sheet.ppm", a[1]), [format!("P6\n{} {}\n255\n", t.width, t.height).into_bytes(), rgb].concat()).unwrap() }
        }
        println!("{out}");
        // Rows: the game's, before, now; for each distance the three views.
        let wide = |side: usize, times: usize| (side * times * 5 / 8, side * times);
        let w: usize = far.iter().map(|f| wide(f.1, f.2).0 * 3).sum();
        let h = far.iter().map(|f| f.1 * f.2).max().unwrap();
        let mut sheet = vec![40u8; w * h * 3 * 3];
        for (row, all) in pictures.iter().enumerate() {
            let mut left = 0;
            for (n, p) in all.iter().enumerate() {
                let (_, side, times) = far[n / 3];
                let (pw, ph) = wide(side, times);
                for (y, x) in (0..ph).flat_map(|y| (0..pw).map(move |x| (y, x))) {
                    let from = ((HEIGHT / 2 - side / 2 + y / times) * WIDTH + WIDTH / 2 - pw / times / 2 + x / times).min(WIDTH * HEIGHT - 1);
                    let to = ((row * h + y) * w + left + x) * 3;
                    sheet[to..to + 3].copy_from_slice(&p[from * 3..from * 3 + 3]);
                }
                left += pw;
            }
        }
        std::fs::write(format!("{}/{id}.ppm", a[1]), [format!("P6\n{w} {}\n255\n", h * 3).into_bytes(), sheet].concat()).unwrap();
    }); });
    Ok(())
}
