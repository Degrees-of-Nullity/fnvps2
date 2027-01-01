//! How much the pieces of the land look like the land as the game has it: the same looks drawn from a piece and from the models
//! with all their triangles, and compared. Not measured on a console; it tells one way to reduce from another.

use crate::game::World;
use crate::pieces::{self, Pieces};
use crate::trial::{self, Options};
use convert::ROOM_TEXTURES;
use gamedata::{Day, Game};
use rayon::prelude::*;
use room::Room;
use room::preview::{Lens, HEIGHT, WIDTH};
use std::error::Error;
use std::f32::consts::TAU;
use std::path::Path;

/// Four looks around from a place, a little down as one looks at the way.
const WAYS: usize = 4;
const PITCH: f32 = -0.05;

struct Look {
    pictures: [Vec<u8>; 2],
    /// 1 - likeness, dot by dot and with 4 x 4 dots as one, and the mean difference of a colour, 0 to 255.
    fine: f32,
    coarse: f32,
    colour: f32,
}

/// Brightness of a picture with `n` x `n` dots as one.
pub fn bright(p: &[u8], n: usize) -> (usize, Vec<f32>) {
    let dot = |x: usize, y: usize| p[(y * WIDTH + x) * 3..][..3].iter().zip([0.299, 0.587, 0.114]).map(|(v, w)| f32::from(*v) * w).sum::<f32>();
    let one = |i: usize| (0..n * n).map(|k| dot(i % (WIDTH / n) * n + k % n, i / (WIDTH / n) * n + k / n)).sum::<f32>() / (n * n) as f32;
    (WIDTH / n, (0..(WIDTH / n) * (HEIGHT / n)).map(one).collect())
}

/// The structural similarity of Wang and others, over squares of 8 dots: 1 for the same picture. Squares in which both have
/// nothing but `nothing` do not count.
pub fn likeness((wide, a): &(usize, Vec<f32>), (_, b): &(usize, Vec<f32>), nothing: f32) -> f32 {
    const SIDE: usize = 8;
    const C: [f32; 2] = [6.5025, 58.5225];
    let high = a.len() / wide;
    let squares = (0..=high - SIDE).step_by(SIDE / 2).flat_map(|y| (0..=wide - SIDE).step_by(SIDE / 2).map(move |x| (x, y)));
    let all: Vec<f32> = squares
        .filter(|&(x, y)| (0..SIDE * SIDE).map(|k| (y + k / SIDE) * wide + x + k % SIDE).any(|i| (a[i] - nothing).abs() > 0.01 || (b[i] - nothing).abs() > 0.01))
        .map(|(x, y)| {
            let sum = |f: &dyn Fn(f32, f32) -> f32| (0..SIDE * SIDE).map(|k| (y + k / SIDE) * wide + x + k % SIDE).map(|i| f(a[i], b[i])).sum::<f32>() / (SIDE * SIDE) as f32;
            let (ma, mb) = (sum(&|a, _| a), sum(&|_, b| b));
            let (va, vb, both) = (sum(&|a, _| (a - ma).powi(2)), sum(&|_, b| (b - mb).powi(2)), sum(&|a, b| (a - ma) * (b - mb)));
            (2.0 * ma * mb + C[0]) * (2.0 * both + C[1]) / ((ma * ma + mb * mb + C[0]) * (va + vb + C[1]))
        })
        .collect();
    if all.is_empty() { 1.0 } else { all.iter().sum::<f32>() / all.len() as f32 }
}

/// The sky lies around the middle of the land, and in the game around who looks: so its clouds are never in the same place.
pub fn without_sky(mut room: Room) -> Room {
    room.batches.retain(|b| (0..3).all(|i| b.max[i] - b.min[i] < crate::sky::FAR / 4.0));
    room
}

/// `at`: places in the land. `kept`: a folder where the game's pictures of a place are, or go, so that they need not be drawn each time. The picture has for each look the game's on the left, at its best, and the piece's on the right, as the console shows it.
pub fn against(game: &Game, world: &World, day: &Day, land: &Pieces, at: &[[f32; 2]], picture: &Path, kept: Option<&Path>) -> Result<(), Box<dyn Error>> {
    let whole = Options { budget: u32::MAX, texture_side: 256, texture_bytes: 16 * ROOM_TEXTURES, day: day.clone(), ..Default::default() };
    let one = |&[x, y]: &[f32; 2]| -> Result<Vec<Look>, String> {
        let piece = land.at(x, y).ok_or("no piece there")?;
        let eye = [x, y, pieces::floor(piece, x, y).ok_or("no floor there")? + 114.0];
        let file = kept.map(|k| k.join(format!("{x}_{y}_{:.0}.look", eye[2])));
        let (background, known) = match file.as_ref().and_then(|f| std::fs::read(f).ok()).filter(|d| d.len() == 3 + WAYS * WIDTH * HEIGHT * 3) {
            Some(d) => ([d[0], d[1], d[2]], d[3..].chunks(WIDTH * HEIGHT * 3).map(<[u8]>::to_vec).collect::<Vec<_>>()),
            None => {
                let there = (without_sky(trial::build(game, world, (x, y), 0.0, &whole).map_err(|e| e.to_string())?.0), [0.0; 3]);
                let looks: Vec<Vec<u8>> = (0..WAYS).into_par_iter().map(|k| pieces::look_through(&there, eye, TAU * k as f32 / WAYS as f32, PITCH, Lens::Best(4))).collect();
                if let Some(f) = &file { std::fs::write(f, [&there.0.background[..], &looks.concat()].concat()).map_err(|e| e.to_string())? }
                (there.0.background, looks)
            }
        };
        let piece = &(without_sky(piece.0.clone()), piece.1);
        let nothing = [1, 4].map(|n| bright(&background.repeat(WIDTH * HEIGHT), n).1[0]);
        let looks: Vec<Look> = (0..WAYS)
            .into_par_iter()
            .map(|k| {
                let pictures = [known[k].clone(), pieces::look_through(piece, eye, TAU * k as f32 / WAYS as f32, PITCH, Lens::Console)];
                let [fine, coarse] = [(1, nothing[0]), (4, nothing[1])].map(|(n, sky)| 1.0 - likeness(&bright(&pictures[0], n), &bright(&pictures[1], n), sky));
                let colour = pictures[0].iter().zip(&pictures[1]).map(|(a, b)| f32::from(a.abs_diff(*b))).sum::<f32>() / pictures[0].len() as f32;
                Look { pictures, fine, coarse, colour }
            })
            .collect();
        Ok(looks)
    };
    let mut all: Vec<Look> = vec![];
    for (looks, [x, y]) in at.par_iter().map(one).collect::<Result<Vec<_>, String>>()?.into_iter().zip(at) {
        println!("{x:8.0} {y:8.0}: {}", looks.iter().map(|l| format!("{:.3} {:.3} {:4.1}", l.fine, l.coarse, l.colour)).collect::<Vec<_>>().join("   "));
        all.extend(looks);
    }
    let mean = |f: fn(&Look) -> f32| all.iter().map(f).sum::<f32>() / all.len().max(1) as f32;
    println!("{} looks: unlike the game's by {:.4} dot by dot, {:.4} in the large, colours by {:.2} of 255", all.len(), mean(|l| l.fine), mean(|l| l.coarse), mean(|l| l.colour));
    pieces::save(picture, &all.into_iter().flat_map(|l| l.pictures).collect::<Vec<_>>(), 4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_is_most_like_itself() {
        let made = |f: &dyn Fn(usize, usize) -> u8| -> Vec<u8> { (0..WIDTH * HEIGHT).flat_map(|i| [f(i % WIDTH, i / WIDTH); 3]).collect() };
        let boards = made(&|x, _| if x / 6 % 2 == 0 { 60 } else { 140 });
        let across = made(&|_, y| if y / 6 % 2 == 0 { 60 } else { 140 });
        let darker = made(&|x, _| if x / 6 % 2 == 0 { 50 } else { 120 });
        let like = |p: &[u8]| likeness(&bright(&boards, 1), &bright(p, 1), 0.0);
        assert!((like(&boards) - 1.0).abs() < 1e-4);
        assert!(like(&darker) > 0.9 && like(&across) < 0.2, "{} {}", like(&darker), like(&across));
        assert_eq!(bright(&boards, 4).1.len(), WIDTH * HEIGHT / 16);
        // Of a picture that is half sky only the other half counts.
        let half = |p: &[u8]| (0..p.len()).map(|i| if i < p.len() / 2 { 200 } else { p[i] }).collect::<Vec<u8>>();
        let (a, b) = (half(&boards), half(&across));
        let [all, land] = [0.0, bright(&a, 1).1[0]].map(|sky| likeness(&bright(&a, 1), &bright(&b, 1), sky));
        assert!(all > 0.5 && land < 0.2, "{all} {land}");
    }
}
