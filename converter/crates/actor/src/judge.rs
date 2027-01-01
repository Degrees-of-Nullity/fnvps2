//! Holds a finished file against the game's own model by what one sees from ahead, from behind and from both sides: is something of the
//! outline gone, and does something show that has a colour the game shows nowhere near. How far the surface has moved does not tell: where a
//! skirt is lost, the legs are near.

use crate::preview::{full, Loaded, Moment};
use crate::reduce::Body;
use crate::shape::at;
use crate::Actor;
use gamedata::Transform;
use room::Image;
use roomtool::preview::{Camera, HEIGHT, WIDTH};

/// From where: ahead, behind, left and right.
pub const SIDES: [f32; 4] = [0.0, std::f32::consts::PI, std::f32::consts::FRAC_PI_2, -std::f32::consts::FRAC_PI_2];
/// How high a figure is for this, in dots; an outline may be off by so many, and a colour may come from so far away.
const DOTS: f32 = 200.0;
const OFF: usize = 3;
const AROUND: usize = 4;
/// So much darker, lighter or otherwise coloured than all around there, of 255, is another colour. Where it is dark, less is.
const OTHER: f32 = 22.0;
const DARK: [f32; 2] = [8.0, 0.5];

/// Of the game's outline, in percent: what is gone, what is more, what has another colour, the largest spot of that, and how much is darker.
#[derive(Debug, Clone, Copy, Default)]
pub struct Verdict {
    pub gone: f32,
    pub more: f32,
    pub other: f32,
    pub spot: f32,
    pub dark: f32,
}

impl Verdict {
    /// Of the game's outline: what is not as it is there.
    pub fn wrong(&self) -> f32 {
        self.gone + self.other
    }

    /// The worst of each.
    pub fn worst(all: &[Verdict]) -> Verdict {
        all.iter().fold(Verdict::default(), |a, b| Verdict { gone: a.gone.max(b.gone), more: a.more.max(b.more), other: a.other.max(b.other), spot: a.spot.max(b.spot), dark: a.dark.max(b.dark) })
    }
}

impl std::fmt::Display for Verdict {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "gone {:.1} more {:.1} other {:.1} spot {:.1} dark {:.1}", self.gone, self.more, self.other, self.spot, self.dark)
    }
}

/// A picture, and where something is in it.
pub struct Seen {
    rgb: Vec<u8>,
    there: Vec<bool>,
}

impl Seen {
    /// `white`: the same with everything white.
    pub fn new(rgb: Vec<u8>, white: &[u8]) -> Seen {
        Seen { rgb, there: white.chunks(3).map(|c| c.iter().any(|v| *v > 0)).collect() }
    }
}

/// The most (or the least) within `r` dots.
fn spread(a: &[f32], r: usize, most: bool) -> Vec<f32> {
    let f = |x: f32, y: f32| if most { x.max(y) } else { x.min(y) };
    let line = |a: &[f32], step: usize, k: usize, i: usize, n: usize| (k.saturating_sub(r)..=(k + r).min(n - 1)).map(|j| a[i + j * step - k * step]).fold(a[i], f);
    let across: Vec<f32> = (0..a.len()).map(|i| line(a, 1, i % WIDTH, i, WIDTH)).collect();
    (0..a.len()).map(|i| line(&across, WIDTH, i / WIDTH, i, HEIGHT)).collect()
}

pub fn verdict(game: &Seen, ours: &Seen) -> Verdict {
    let all = game.there.iter().filter(|t| **t).count().max(1) as f32;
    let part = |n: usize| n as f32 / all * 100.0;
    let lacks = |a: &Seen, b: &Seen| {
        let near = spread(&b.there.iter().map(|t| f32::from(u8::from(*t))).collect::<Vec<_>>(), OFF, true);
        part(a.there.iter().zip(&near).filter(|(a, n)| **a && **n == 0.0).count())
    };
    // The mean of three by three dots, of those where something is.
    let soft = |p: &Seen, k: usize| -> Vec<f32> {
        (0..p.there.len()).map(|i| {
            let near = |c: usize, n: usize| c.saturating_sub(1)..=(c + 1).min(n - 1);
            let (sum, n) = near(i / WIDTH, HEIGHT).flat_map(|y| near(i % WIDTH, WIDTH).map(move |x| y * WIDTH + x)).filter(|&j| p.there[j]).fold((0.0, 0.0), |a, j| (a.0 + f32::from(p.rgb[3 * j + k]), a.1 + 1.0));
            sum / f32::max(n, 1.0)
        }).collect()
    };
    let mut wrong = vec![false; game.there.len()];
    let mut darker = vec![0; wrong.len()];
    for k in 0..3 {
        let (a, b) = (soft(game, k), soft(ours, k));
        let or = |nothing: f32| a.iter().zip(&game.there).map(|(v, t)| if *t { *v } else { nothing }).collect::<Vec<_>>();
        let (low, high) = (spread(&or(f32::MAX), AROUND, false), spread(&or(-1.0), AROUND, true));
        for i in (0..wrong.len()).filter(|&i| game.there[i] && ours.there[i]) {
            let less = b[i] < low[i] - OTHER.min(DARK[0] + low[i] * DARK[1]);
            darker[i] += usize::from(less);
            wrong[i] |= less || b[i] > high[i] + OTHER;
        }
    }
    let other = part(wrong.iter().filter(|w| **w).count());
    let (mut spot, mut left) = (0, wrong);
    for i in 0..left.len() {
        let (mut n, mut open) = (0, vec![i]);
        while let Some(j) = open.pop() {
            if j < left.len() && std::mem::take(&mut left[j]) {
                n += 1;
                open.extend([j.wrapping_sub(1), j + 1, j.wrapping_sub(WIDTH), j + WIDTH]);
            }
        }
        spot = spot.max(n);
    }
    Verdict { gone: lacks(game, ours), more: lacks(ours, game), other, spot: part(spot), dark: part(darker.iter().filter(|d| **d == 3).count()) }
}

/// From `yaw` (0: from ahead), so that what is at `places` is `DOTS` high.
pub fn camera(places: &[[f32; 3]], yaw: f32) -> Camera {
    let b = [0, 1, 2].map(|k| places.iter().fold((f32::MAX, f32::MIN), |a, v| (a.0.min(v[k]), a.1.max(v[k]))));
    let (m, large) = (b.map(|b| (b.0 + b.1) / 2.0), b.map(|b| b.1 - b.0));
    // Animals are longer than they are high. 75 degrees across a frame of 4 to 3.
    let tall = large[2].max(large[1] * 0.85).max(large[0] * 0.5);
    let away = tall / DOTS * WIDTH as f32 / 2.0 / 37.5f32.to_radians().tan() * (HEIGHT as f32 / 3.0) / (WIDTH as f32 / 4.0);
    Camera { eye: [m[0] + away * yaw.cos(), m[1] + away * yaw.sin(), m[2]], yaw: yaw + std::f32::consts::PI, pitch: 0.0 }
}

/// What one sees of a model of the game in a pose.
pub fn game(body: &Body, pictures: &[Image], pose: &[Transform], bind: &[Transform], camera: &Camera) -> Seen {
    let mut white = body.clone();
    white.vertices.iter_mut().for_each(|v| v.color = [1.0; 3]);
    let blank: Vec<Image> = pictures.iter().map(|p| Image { rgba: p.rgba.iter().map(|c| [255, 255, 255, c[3]]).collect(), ..p.clone() }).collect();
    Seen::new(full(body, pictures, pose, bind, camera), &full(&white, &blank, pose, bind, camera))
}

/// The game's own model at rest, from the four sides.
pub struct Judge {
    sides: Vec<(Camera, Seen)>,
}

impl Judge {
    /// `pose`: where its bones are; `bind`: where they are while nothing moves.
    pub fn new(body: &Body, pictures: &[Image], pose: &[Transform], bind: &[Transform]) -> Judge {
        let places: Vec<[f32; 3]> = body.vertices.iter().map(|v| at(&v.holds, pose)).collect();
        let side = |yaw: f32| { let c = camera(&places, yaw); let seen = game(body, pictures, pose, bind, &c); (c, seen) };
        Judge { sides: SIDES.iter().map(|yaw| side(*yaw)).collect() }
    }

    /// What is wrong with a finished file from each of the sides.
    pub fn of(&self, actor: &Actor, file: &[u8]) -> Result<Vec<Verdict>, String> {
        let mut white = actor.clone();
        white.textures.iter_mut().for_each(|t| t.palette.iter_mut().for_each(|c| *c = [255, 255, 255, c[3]]));
        white.triangles.iter_mut().flat_map(|t| &mut t.1).for_each(|c| c.color = [255; 3]);
        let (ours, white) = (Loaded::new(actor, file)?, Loaded::new(&white, file)?);
        let rest = Moment { animation: 0, seconds: 0.0, towards: None, face: [0.0; 2] };
        Ok(self.sides.iter().map(|(c, theirs)| verdict(theirs, &Seen::new(ours.alone(&rest, c), &white.alone(&rest, c)))).collect())
    }

    /// The same for a model before it is a file.
    pub fn of_body(&self, body: &Body, pictures: &[Image], pose: &[Transform], bind: &[Transform]) -> Vec<Verdict> {
        self.sides.iter().map(|(c, theirs)| verdict(theirs, &game(body, pictures, pose, bind, c))).collect()
    }
}
