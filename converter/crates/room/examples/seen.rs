//! Prints how many triangles are sent from the places of each room file, in the worst direction.
fn main() {
    for f in std::env::args().skip(1) {
        let start = std::time::Instant::now();
        let r = room::Room::read(&std::fs::read(&f).unwrap()).unwrap();
        let v = r.visible.clone().unwrap_or_else(|| room::visible::find(&r));
        let n = room::visible::loads(&r, &v);
        let at = |p: usize| n[(n.len() - 1) * p / 100];
        println!("{f}: {} triangles, {} places, {} sets, {} KiB; sent: median {}, 95% {}, 99% {}, most {} ({:.1} s)", r.triangles(), n.len(), v.sets.len(),
            v.sets.iter().map(|s| room::visible::squeeze(s).len()).sum::<usize>() / 1024, at(50), at(95), at(99), at(100), start.elapsed().as_secs_f32());
    }
}
