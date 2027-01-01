//! Works out again what is seen in each room file, says how long it took and how it differs.
fn main() {
    for f in std::env::args().skip(1) {
        let r = room::Room::read(&std::fs::read(&f).unwrap()).unwrap();
        let start = std::time::Instant::now();
        let v = room::visible::find(&r);
        let took = start.elapsed().as_secs_f32();
        let old = r.visible.as_ref().unwrap();
        let (mut both, mut only_old, mut only_new) = (0, 0, 0);
        for (a, b) in old.places.iter().zip(&v.places) {
            if let (Some(a), Some(b)) = (old.sets.get(usize::from(*a)), v.sets.get(usize::from(*b))) {
                for (a, b) in a.iter().zip(b) {
                    both += (a & b).count_ones();
                    only_old += (a & !b).count_ones();
                    only_new += (b & !a).count_ones();
                }
            }
        }
        println!("{f}: {took:.1} s, both {both}, only before {only_old}, only now {only_new}");
    }
}
