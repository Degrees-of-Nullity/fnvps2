//! What the visible sets leave out, weighed by how much of the picture it covers: looks from points
//! between the samples. Prints a line for each room file.
use rayon::prelude::*;

fn main() {
    for f in std::env::args().skip(1) {
        let r = room::Room::read(&std::fs::read(&f).unwrap()).unwrap();
        let v = r.visible.clone().unwrap();
        let (mut shares, mut rng) = (vec![], 7u32);
        let mut unit = || { rng ^= rng << 13; rng ^= rng >> 17; rng ^= rng << 5; (rng >> 8) as f32 / 16_777_216.0 };
        let floors: Vec<[f32; 3]> = r.collision.triangles.iter().filter(|t| room::collision::normal(t).is_some_and(|n| n[2].abs() > 0.7)).map(|t| {
            let (a, b) = (unit(), unit());
            let (a, b) = if a + b > 1.0 { (1.0 - a, 1.0 - b) } else { (a, b) };
            std::array::from_fn(|i| t[0][i] + (t[1][i] - t[0][i]) * a + (t[2][i] - t[0][i]) * b)
        }).filter(|p| v.at(*p).is_some()).collect();
        let few: Vec<[f32; 3]> = floors.iter().step_by((floors.len() / 300).max(1)).copied().collect();
        few.par_iter().map(|p| {
            let set = v.at(*p).unwrap();
            let w = room::visible::weigh(&r, [p[0], p[1], p[2] + 114.0]);
            let all: u32 = w.iter().sum();
            let gone: u32 = w.iter().enumerate().filter(|(b, _)| set[b / 8] >> (b % 8) & 1 == 0).map(|(_, n)| n).sum();
            f64::from(gone) / f64::from(all.max(1))
        }).collect_into_vec(&mut shares);
        // The worst looks: where, how far the nearest sample is, and what is right above the feet.
        let mut order: Vec<usize> = (0..few.len()).collect();
        order.sort_by(|a, b| shares[*b].total_cmp(&shares[*a]));
        for &i in order.iter().take(6).filter(|i| shares[**i] > 0.01) {
            let p = few[i];
            let above = r.collision.triangles.iter().filter_map(|t| {
                let n = room::collision::normal(t).filter(|n| n[2].abs() > 0.1)?;
                let side = |a: usize| { let (a, b) = (t[a], t[(a + 1) % 3]); (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]) };
                let s = [side(0), side(1), side(2)];
                (s.iter().all(|v| *v >= 0.0) || s.iter().all(|v| *v <= 0.0)).then(|| t[0][2] - (n[0] * (p[0] - t[0][0]) + n[1] * (p[1] - t[0][1])) / n[2] - p[2])
            }).filter(|h| *h > 1.0).fold(f32::MAX, f32::min);
            println!("    {:.1}% at {p:?}, next surface above {above:.0}", shares[i] * 100.0);
        }
        shares.sort_by(f64::total_cmp);
        let at = |p: usize| shares[(shares.len() - 1) * p / 100] * 100.0;
        println!("{f}: {} looks, part of the picture left out: mean {:.4}%, 90% {:.4}%, 99% {:.4}%, most {:.4}%", shares.len(), shares.iter().sum::<f64>() / shares.len() as f64 * 100.0, at(90), at(99), at(100));
    }
}
