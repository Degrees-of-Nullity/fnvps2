//! How far pictures of reduced rooms are from those of the full one, seen from the same places.
//!   compare <full.room> <reduced.room>...
//! Difference in CIELAB after both pictures were made four times smaller, so that what counts is what
//! one sees at a glance; 2 is barely visible, 10 at a glance. Prints mean, median, 90% and worst view.
use rayon::prelude::*;
use room::{visible, Room};
use roomtool::preview::{draw, Camera, WIDTH};

const SMALL: usize = 4;
const VIEWS: usize = 160;

fn lab(rgb: [f32; 3]) -> [f32; 3] {
    let c = rgb.map(|v| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) });
    let xyz = [
        (0.4124 * c[0] + 0.3576 * c[1] + 0.1805 * c[2]) / 0.9505,
        0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2],
        (0.0193 * c[0] + 0.1192 * c[1] + 0.9505 * c[2]) / 1.089,
    ];
    let f = xyz.map(|t| if t > 0.008856 { t.cbrt() } else { 7.787 * t + 16.0 / 116.0 });
    [116.0 * f[1] - 16.0, 500.0 * (f[0] - f[1]), 200.0 * (f[1] - f[2])]
}

fn small(picture: &[u8]) -> Vec<[f32; 3]> {
    let (width, height) = (WIDTH, picture.len() / 3 / WIDTH);
    let mut out = vec![];
    for y in (0..height / SMALL * SMALL).step_by(SMALL) {
        for x in (0..width / SMALL * SMALL).step_by(SMALL) {
            let mut sum = [0.0f32; 3];
            for (dy, dx) in (0..SMALL).flat_map(|a| (0..SMALL).map(move |b| (a, b))) {
                let at = ((y + dy) * width + x + dx) * 3;
                (0..3).for_each(|k| sum[k] += f32::from(picture[at + k]));
            }
            out.push(lab(sum.map(|v| v / (255.0 * (SMALL * SMALL) as f32))));
        }
    }
    out
}

fn main() {
    let files: Vec<String> = std::env::args().skip(1).collect();
    let read = |f: &String| Room::read(&std::fs::read(f).unwrap()).unwrap();
    let full = read(&files[0]);
    let points = visible::standing(&full);
    let views: Vec<Camera> = (0..VIEWS)
        .map(|i| {
            let p = points[i * 7919 % points.len()];
            Camera { eye: [p[0], p[1], p[2] + 114.0], yaw: i as f32 * 2.399_963, pitch: 0.0 }
        })
        .collect();
    let wanted: Vec<Vec<[f32; 3]>> = views.par_iter().map(|c| small(&draw(&full, c).0)).collect();
    println!("{} triangles in {}", full.triangles(), files[0]);
    for f in &files[1..] {
        let r = read(f);
        let mut far: Vec<f32> = views.par_iter().zip(&wanted).map(|(c, w)| {
            let got = small(&draw(&r, c).0);
            got.iter().zip(w).map(|(a, b)| (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>().sqrt()).sum::<f32>() / w.len() as f32
        }).collect();
        far.sort_by(f32::total_cmp);
        let at = |p: usize| far[(far.len() - 1) * p / 100];
        println!("{f}: {} triangles, difference: mean {:.2}, median {:.2}, 90% {:.2}, most {:.2}", r.triangles(), far.iter().sum::<f32>() / far.len() as f32, at(50), at(90), at(100));
    }
}
