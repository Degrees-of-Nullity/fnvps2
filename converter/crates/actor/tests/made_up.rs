//! A tube with one joint, made here: reduced, written, and played by the engine's code.

use actor::file::{Actor, Animation, Bone, Corner, Hold, Point};
use actor::preview::{Loaded, Moment};
use actor::reduce::{Body, Group, Vertex};
use gamedata::Transform;
use room::{Alpha, Image};

const ROUND: usize = 24;
const RINGS: usize = 41;

fn along(x: f32) -> Transform {
    Transform { translation: [x, 0.0, 0.0], ..Transform::IDENTITY }
}

/// Both bones straight, and the second turned a quarter about y.
fn poses() -> Vec<Vec<Transform>> {
    let bent = Transform { translation: [20.0, 0.0, 0.0], rotation: [0.0, 0.0, 1.0, 0.0, 1.0, 0.0, -1.0, 0.0, 0.0], scale: 1.0 };
    vec![vec![Transform::IDENTITY, along(20.0)], vec![Transform::IDENTITY, bent]]
}

/// 40 long, 3 thick; the second bone takes over between 17 and 23. The picture is wrapped round
/// once, so there is a seam.
fn tube() -> Body {
    let mut b = Body::default();
    for ring in 0..RINGS {
        let x = ring as f32 * 40.0 / (RINGS - 1) as f32;
        let second = ((x - 17.0) / 6.0).clamp(0.0, 1.0);
        for i in 0..=ROUND {
            let a = (i % ROUND) as f32 / ROUND as f32 * std::f32::consts::TAU;
            let position = [x, 3.0 * a.cos(), 3.0 * a.sin()];
            let holds = [(0, 1.0 - second, position), (1, second, [x - 20.0, position[1], position[2]])].into_iter().filter(|h| h.1 > 0.0).collect();
            b.vertices.push(Vertex { position, normal: [0.0, a.cos(), a.sin()], uv: [i as f32 / ROUND as f32, x / 40.0], color: [1.0; 3], texture: 0, holds, group: Group::Rest, keep: false, shift: [[0.0; 3]; 2], other: None, drawn: position });
        }
    }
    let row = ROUND as u32 + 1;
    for ring in 0..RINGS as u32 - 1 {
        for i in 0..ROUND as u32 {
            let a = ring * row + i;
            b.triangles.extend([[a, a + row, a + 1], [a + 1, a + row, a + row + 1]]);
        }
    }
    b
}

#[test]
fn a_reduced_tube_keeps_its_seam_and_the_rings_at_its_joint() {
    let mut b = tube();
    assert_eq!(b.fold(&[None, Some(0)], &poses(), &[], 40), [0, 1]);
    b.two_bones();
    b.weld();
    b.simplify(200, &poses(), |v| v.position);
    assert!(b.triangles.len() <= 200 && b.triangles.len() > 100, "{}", b.triangles.len());
    let used: std::collections::BTreeSet<u32> = b.triangles.iter().flatten().copied().collect();
    let at_joint = used.iter().filter(|&&i| (14.0..26.0).contains(&b.vertices[i as usize].position[0])).count();
    assert!(at_joint * 3 > used.len(), "{at_joint} of {} points are at the joint, which is 3 tenths of the length", used.len());
    // No triangle runs back across the whole picture.
    for t in &b.triangles {
        let u = t.map(|i| b.vertices[i as usize].uv[0]);
        assert!(u.iter().fold(f32::MIN, |a, b| a.max(*b)) - u.iter().fold(f32::MAX, |a, b| a.min(*b)) < 0.6, "{u:?}");
    }
    for v in &b.vertices {
        assert!(v.holds.len() <= 2 && (v.holds.iter().map(|h| h.1).sum::<f32>() - 1.0).abs() < 1e-5);
    }
}

#[test]
fn a_bone_that_never_turns_is_given_up_and_nothing_moves() {
    let mut b = tube();
    let still = vec![poses().remove(0), poses().remove(0)];
    let before: Vec<_> = b.vertices.iter().map(|v| actor::shape::at(&v.holds, &still[0])).collect();
    assert_eq!(b.fold(&[None, Some(0)], &still, &[], 40), [0]);
    b.two_bones();
    for (v, p) in b.vertices.iter().zip(before) {
        assert_eq!(v.holds.len(), 1);
        let q = actor::shape::at(&v.holds, &still[0]);
        assert!((0..3).all(|k| (p[k] - q[k]).abs() < 1e-3));
    }
}

#[test]
fn a_written_actor_is_accepted_and_stands_where_it_should() {
    let mut b = tube();
    b.two_bones();
    b.weld();
    let hold = |h: &(usize, f32, [f32; 3])| Hold { bone: h.0, weight: h.1, at: h.2 };
    b.simplify(300, &poses(), |v| v.position);
    let straight = vec![([0.0, 0.0, 0.0, 1.0], [0.0; 3]), ([0.0, 0.0, 0.0, 1.0], [20.0, 0.0, 0.0])];
    let half = std::f32::consts::FRAC_1_SQRT_2;
    let bent = vec![straight[0], ([0.0, half, 0.0, half], [20.0, 0.0, 0.0])];
    let a = Actor {
        id: 7,
        bones: vec![Bone { parent: None, role: 0, name: 0, faces: [[0.0; 3]; 2], at: [0.0; 3] }, Bone { parent: Some(0), role: 0, name: 0, faces: [[0.0; 3]; 2], at: [20.0, 0.0, 0.0] }],
        // In both orders: the file has the bone that comes earlier first.
        points: b.vertices.iter().enumerate().map(|(i, v)| match &v.holds[..] {
            [a, b] if i % 2 == 1 => Point { first: hold(b), second: Some(hold(a)), normal: v.normal, shift: v.shift, unlit: false },
            h => Point { first: hold(&h[0]), second: h.get(1).map(hold), normal: v.normal, shift: v.shift, unlit: false },
        }).collect(),
        triangles: b.triangles.iter().map(|t| (0, t.map(|i| Corner { point: i as usize, uv: b.vertices[i as usize].uv, color: [128; 3] }))).collect(),
        triangle_tags: vec![],
        hangs: vec![],
        textures: vec![Image::from_fn(8, 8, |x, y| [x as u8 * 20, y as u8 * 20, 0, 255]).index(Alpha::Opaque)],
        animations: vec![Animation { role: 0, loops: false, rate: 15.0, travel: [0.0; 2], poses: vec![straight, bent] }],
        reach: 45.0,
        height: 3.0,
    };
    assert!(a.points.iter().any(|p| p.second.is_some_and(|s| s.bone < p.first.bone)) && a.points.iter().all(|p| p.second.is_none() || p.leading() == 0));
    let l = Loaded::new(&a, &a.write().unwrap()).unwrap();
    for (seconds, pose) in [(0.0, 0), (1.0, 1)] {
        let corners = l.corners(&Moment { animation: 0, seconds, towards: None, face: [0.0; 2] });
        assert_eq!(corners.len(), b.triangles.len() * 3);
        for (p, i) in corners.iter().zip(b.triangles.as_flattened()) {
            let q = actor::shape::at(&b.vertices[*i as usize].holds, &poses()[pose]);
            assert!((0..3).all(|k| (p[k] - q[k]).abs() < 0.02), "{p:?} {q:?}");
        }
    }
}

/// A sleeve over the first half of a bare arm: under it the skin goes, but not where one can look in, and not where the sleeve leaves
/// it in some pose.
#[test]
fn skin_under_a_sleeve_is_left_out() {
    let (mut arm, sleeve) = (tube(), tube());
    let first = arm.vertices.len() as u32;
    let bare = arm.triangles.len();
    let on = |i: u32| sleeve.vertices[i as usize].position[0] <= 16.0;
    arm.triangles.extend(sleeve.triangles.iter().filter(|t| t.iter().all(|&i| on(i))).map(|t| t.map(|i| i + first)));
    arm.vertices.extend(sleeve.vertices.iter().map(|v| {
        let wide = |p: [f32; 3]| [p[0], p[1] * 1.5, p[2] * 1.5];
        Vertex { position: wide(v.position), holds: v.holds.iter().map(|h| (h.0, h.1, wide(h.2))).collect(), texture: 1, ..v.clone() }
    }));
    let undress = |b: &mut Body, poses: &[Vec<Transform>]| actor::cover::undress(b, poses, |v| v.texture == 0, |v| v.texture == 1, |v, _| v.normal);
    let mut b = arm.clone();
    let (skin, gone) = undress(&mut b, &poses()[..1]);
    assert_eq!((skin, b.triangles.len()), (bare, arm.triangles.len() - gone));
    let left: Vec<f32> = b.triangles.iter().flatten().map(|&i| &b.vertices[i as usize]).filter(|v| v.texture == 0).map(|v| v.position[0]).collect();
    let nearest = left.iter().copied().fold(99.0, f32::min);
    assert!((14.0..=15.0).contains(&nearest), "{nearest}");
    assert_eq!(b.triangles.iter().filter(|t| b.vertices[t[0] as usize].texture == 1).count(), arm.triangles.len() - bare, "cloth stays");
    // The sleeve slides off in the second pose.
    let mut off = arm.clone();
    off.vertices.iter_mut().filter(|v| v.texture == 1).for_each(|v| v.holds = vec![(1, 1.0, [v.position[0] - 20.0, v.position[1], v.position[2]])]);
    let slid = vec![Transform::IDENTITY, along(120.0)];
    assert_eq!(undress(&mut off.clone(), &[slid.clone(), poses()[0].clone()]).1, 0);
    assert_eq!(undress(&mut off, &[poses()[0].clone(), slid]).1, 0);
}
