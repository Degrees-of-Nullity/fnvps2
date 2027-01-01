//! What is thrown flies in our engine (`runtime/play/blast.cpp`) as in NVForever's `Projectile`, in rooms with walls to bounce off.

use fnv_combat::data::ProjectileStats;
use fnv_combat::projectile::{ActorId, CombatWorld, ProjEvent, Projectile, WorldHit};
use fnv_combat::tuning::CombatTuning;
use kilnlight::rats::more::BOMB;
use kilnlight::tale;
use playcheck::playing::{Files, Playing};
use playcheck::Aligned;
use room::{Collision, Room};
use story::{throw, Throw};

const FALLS: f32 = 686.7;

type V = [f32; 3];
fn random(seed: &mut u64) -> f32 {
    *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
    (*seed >> 40) as f32 / 16777216.0
}
fn plus(a: V, b: V, k: f32) -> V {
    std::array::from_fn(|i| a[i] + b[i] * k)
}
fn dot(a: V, b: V) -> f32 {
    (0..3).map(|i| a[i] * b[i]).sum()
}
fn cross(a: V, b: V) -> V {
    std::array::from_fn(|i| a[(i + 1) % 3] * b[(i + 2) % 3] - a[(i + 2) % 3] * b[(i + 1) % 3])
}
fn apart(a: V, b: V) -> f32 {
    dot(plus(a, b, -1.0), plus(a, b, -1.0)).sqrt()
}
fn some_way(r: &mut u64) -> V {
    let (a, z) = (random(r) * 6.2832, random(r) * 2.0 - 1.0);
    let n = (1.0 - z * z).sqrt();
    [a.cos() * n, a.sin() * n, z]
}
fn out(p: V, middle: V, (c, s): (f32, f32)) -> V {
    plus(middle, [c * p[0] - s * p[1], s * p[0] + c * p[1], p[2]], 1.0)
}
fn walls_of(middle: V, turn: (f32, f32), half: V) -> Vec<[V; 3]> {
    let at = |i: usize| out(std::array::from_fn(|k| if i >> k & 1 == 1 { half[k] } else { -half[k] }), middle, turn);
    [[0, 1, 3, 2], [4, 5, 7, 6], [0, 1, 5, 4], [2, 3, 7, 6], [0, 2, 6, 4], [1, 3, 7, 5]].iter().flat_map(|&[a, b, c, d]| [[at(a), at(b), at(c)], [at(a), at(c), at(d)]]).collect()
}

/// The room of `solid` for NVForever.
struct World(Vec<[V; 3]>);
impl CombatWorld for World {
    fn ray(&self, from: V, to: V, _: &[ActorId]) -> Option<WorldHit> {
        let d = plus(to, from, -1.0);
        let mut best: Option<(f32, V)> = None;
        for [a, b, c] in &self.0 {
            let (u, v, w) = (plus(*b, *a, -1.0), plus(*c, *a, -1.0), plus(from, *a, -1.0));
            let n = cross(u, v);
            let below = dot(d, n);
            if below.abs() < 1e-9 {
                continue;
            }
            let t = -dot(w, n) / below;
            let p = plus(w, d, t);
            let (s, q) = (dot(cross(p, v), n) / dot(n, n), dot(cross(u, p), n) / dot(n, n));
            if (0.0..=1.0).contains(&t) && s >= 0.0 && q >= 0.0 && s + q <= 1.0 && best.is_none_or(|b| t < b.0) {
                let k = if below > 0.0 { -1.0 } else { 1.0 } / dot(n, n).sqrt();
                best = Some((t, n.map(|x| x * k)));
            }
        }
        best.map(|(t, normal)| WorldHit { point: plus(from, d, t), normal, distance: dot(d, d).sqrt() * t, actor: None, part: None, object: None, small_transparent: false, material: None })
    }
    fn actors_near(&self, _: V, _: f32) -> Vec<(ActorId, V)> {
        vec![]
    }
}

/// 11.27
#[test]
fn it_flies_as_nvforever_has_it() {
    let sets = [(throw::ROLLS, 0, 1.8), (throw::WAITS, 100, 1.0), (throw::BURSTS, 0, 0.0)].map(|(way, near, fuse)| {
        let mut t = tale::make();
        let bomb = t.story.known_form(BOMB).unwrap();
        let thrown = t.story.throws.iter_mut().find(|t| t.item == bomb).unwrap();
        *thrown = Throw { way, near, fuse, ..*thrown };
        let rooms: Vec<_> = t.rooms.iter().map(Room::write).collect();
        let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
        (*t.story.throws.iter().find(|t| t.item == bomb).unwrap(), Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap())
    });
    let mut games: Vec<_> = sets.iter().map(|s| (s.0, s.1.player(), Playing::new(&s.1, &[], None))).collect();
    let (mut worst, mut off, mut steps) = (0.0f32, 0, 0);
    for seed in 0..600u64 {
        let mut r = seed * 6151 + 9;
        let half = [300.0 + 300.0 * random(&mut r), 300.0 + 300.0 * random(&mut r), 200.0];
        let a = random(&mut r) * 6.2832;
        let solid = Collision::build(&walls_of([5000.0, 5000.0, 300.0], (a.cos(), a.sin()), half)).unwrap();
        let world = World(solid.triangles.clone());
        let file = Aligned::new(&Room::build([5000.0, 5000.0, 300.0], 0.0, vec![], &[], solid).write());
        let which = seed as usize % 3;
        let (t, me, p) = &mut games[which];
        let mut flags = vec!["Explosion".to_string()];
        if which < 2 {
            flags.push("Alt. Trigger".into());
        }
        let stats = ProjectileStats { kind: Some("Lobber".into()), flags, gravity: t.falls, speed: 100.0 + 1400.0 * random(&mut r), alt_trigger_timer: t.fuse, alt_trigger_proximity: t.near.into(), bouncy_mult: 1.0, ..Default::default() };
        let (from, dir) = ([5000.0, 5000.0, 300.0 + 100.0 * random(&mut r)], some_way(&mut r));
        assert!(p.throw(t.item, *me, from, dir, stats.speed));
        let mut theirs = Projectile::spawn(&stats, Some(fnv_sim::FormId(1)), from, dir, None, FALLS, &CombatTuning::default());
        let mut far = 0.0f32;
        for _ in 0..240 {
            let done = theirs.step(&world, 1.0 / 60.0).iter().any(|e| matches!(e, ProjEvent::Explode { .. } | ProjEvent::Settled { .. }));
            p.fly(Some(&file), 1.0 / 60.0);
            let ours = p.flying();
            if done || ours.is_empty() || ours[0].1[6] == 2.0 {
                break;
            }
            far = far.max(apart(theirs.pos, [ours[0].1[0], ours[0].1[1], ours[0].1[2]]));
            steps += 1;
        }
        // On an edge one of two walls is hit first, and which is rounding.
        off += i32::from(far > 2.0);
        worst = worst.max(if far > 2.0 { 0.0 } else { far });
        p.forget();
    }
    println!("{steps} steps beside NVForever's, {worst} units apart at most, but for {off} of 600 throws");
    assert!(steps > 20_000 && off < 12);
}
