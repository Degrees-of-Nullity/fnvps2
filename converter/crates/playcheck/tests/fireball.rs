//! What is seen of a blast (docs/invariants.md, 11.48): only looked at, never too much of it for the console, and as large as it does harm.

const LASTS: f32 = 3.2;
const EACH: usize = 34;
const COVERS: f32 = 7.0;

extern "C" {
    #[allow(clippy::too_many_arguments)]
    fn playing_fireballs(which: u32, count: u32, damage: f32, age: f32, step: f32, at: *const f32, eye: *const f32, yaw: f32, pitch: f32, covers: *mut f32, out: *mut f32) -> u32;
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct Puff {
    at: [f32; 3],
    size: f32,
    color: [f32; 4],
    light: bool,
}
/// Looked at from so far in the north, a little above the ground.
fn seen(which: u32, count: u32, damage: f32, age: f32, step: f32, far: f32) -> (Vec<Puff>, f32) {
    let (at, eye) = ([500.0f32, -300.0, 40.0], [500.0f32, -300.0 - far, 150.0]);
    let (mut covers, mut out) = (0.0f32, vec![0.0f32; 400 * 10]);
    let _ = playcheck::playing::Input::default();
    let n = unsafe { playing_fireballs(which, count, damage, age, step, at.as_ptr(), eye.as_ptr(), std::f32::consts::FRAC_PI_2, 0.0, &mut covers, out.as_mut_ptr()) };
    assert!(n < 0x10000, "a blast that is only looked at changed something in the fight");
    let puffs = out.chunks(10).take(n as usize).map(|c| Puff { at: [c[0], c[1], c[2]], size: c[3], color: [c[4], c[5], c[6], c[7]], light: c[8] != 0.0 }).collect();
    (puffs, covers)
}
const PICTURE: f32 = 1.0 / 29.97;

#[test]
fn a_blast_never_asks_too_much_of_the_console() {
    let mut most = 0.0f32;
    for which in 0..40 {
        for far in [30.0, 90.0, 200.0, 500.0, 1500.0] {
            for k in 0..110 {
                let age = k as f32 * PICTURE;
                for count in 1..=4 {
                    let (puffs, covers) = seen(which, count, 125.0, age, PICTURE, far);
                    assert!(puffs.len() <= 2 * EACH, "{} pieces", puffs.len());
                    assert!(covers <= COVERS, "blast {which} from {far} at {age}: {covers} pictures");
                    assert!(puffs.iter().all(|p| p.at.iter().all(|v| v.is_finite()) && p.size > 0.0 && p.size < 500.0), "{puffs:?}");
                    most = most.max(covers);
                }
            }
        }
    }
    assert!(most > 3.0, "it was never looked at from near: {most}");
}

#[test]
fn a_blast_flashes_burns_smokes_and_is_gone() {
    for which in 0..40 {
        let at = |age| seen(which, 1, 75.0, age, PICTURE, 600.0).0;
        let bright = |age| at(age).iter().filter(|p| p.light && p.size > 30.0).map(|p| p.size * p.size * p.color[3]).sum::<f32>();
        let smoke = |age| at(age).iter().filter(|p| !p.light).count();
        assert!(bright(0.0) > 1.5 * bright(0.2), "nothing flashes in the first picture: {} and {}", bright(0.0), bright(0.2));
        assert!(at(0.2).iter().filter(|p| p.light && p.size > 30.0).count() >= 6, "no fire");
        assert_eq!(bright(1.0), 0.0, "it burns for more than a second");
        assert!(smoke(0.6) >= 8 && smoke(1.5) >= 4, "too little smoke: {} and {}", smoke(0.6), smoke(1.5));
        assert!(at(LASTS + 0.05).is_empty(), "something is left");
    }
}

#[test]
fn what_does_more_harm_is_larger() {
    let wide = |damage, age| seen(7, 1, damage, age, PICTURE, 2000.0).0.iter().map(|p| p.size).fold(0.0, f32::max);
    for age in [0.05, 0.3, 1.0, 1.8] {
        assert!(wide(75.0, age) < wide(100.0, age) && wide(100.0, age) < wide(125.0, age), "at {age}");
        assert!(wide(125.0, age) < wide(600.0, age) && wide(600.0, age) == wide(6000.0, age), "at {age}: there must be an end to it");
    }
}

#[test]
fn a_third_blast_takes_the_place_of_the_oldest() {
    // Where the middle of all is: each blast was half a second later than the one before it, and 100 farther along x.
    let middle = |count| {
        let all: Vec<f32> = seen(3, count, 75.0, 0.1, PICTURE, 2500.0).0.iter().filter(|p| p.size > 30.0).map(|p| p.at[0] - 500.0).collect();
        all.iter().sum::<f32>() / all.len() as f32
    };
    let (one, two, three) = (middle(1), middle(2), middle(3));
    assert!(one.abs() < 20.0 && (two - 50.0).abs() < 20.0 && (three - 150.0).abs() < 20.0, "{one} {two} {three}");
    assert!(seen(3, 3, 75.0, 0.1, PICTURE, 2500.0).0.len() <= 2 * EACH);
}

#[test]
fn the_same_blast_looks_the_same_however_the_time_is_cut() {
    for age in [0.1, 0.4, 1.1] {
        let (a, b) = (seen(5, 2, 75.0, age, PICTURE, 700.0).0, seen(5, 2, 75.0, age, PICTURE, 700.0).0);
        assert_eq!(a, b);
        let c = seen(5, 2, 75.0, age, PICTURE / 2.0, 700.0).0;
        assert_eq!(a.len(), c.len());
        assert!(a.iter().zip(&c).all(|(x, y)| (0..3).all(|k| (x.at[k] - y.at[k]).abs() < 0.5) && (x.size - y.size).abs() < 0.5));
    }
}
