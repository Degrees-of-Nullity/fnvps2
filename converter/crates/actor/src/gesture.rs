//! What people do with their upper bodies while they talk: described in format/acts.md.

use crate::clip::{base, world, Clip};
use crate::maths::to_quat;
use gamedata::story::{Manners, MOODS, ROW};
use gamedata::{Game, Skeleton, Transform};

/// The bones that a movement turns, each after the one that carries it. An actor file numbers its bones by this list, from 1.
pub const BONES: [&str; 14] = [
    "Bip01 Spine", "Bip01 Spine1", "Bip01 Spine2", "Bip01 Neck", "Bip01 Neck1", "Bip01 Head", "Bip01 L Clavicle", "Bip01 L UpperArm", "Bip01 L Forearm", "Bip01 L Hand",
    "Bip01 R Clavicle", "Bip01 R UpperArm", "Bip01 R Forearm", "Bip01 R Hand",
];
/// What carries the first of them, and the hips beside them.
pub const BELOW: &str = "Bip01 NonAccum";
const HIPS: &str = "Bip01 Pelvis";
/// Everybody who is no animal moves on these bones.
const PEOPLE: &str = "meshes\\characters\\_male\\skeleton.nif";
const STANDS: &str = "meshes\\characters\\_male\\locomotion\\mtidle.kf";
/// Acts in which arms go up; skin must stay below the sleeves there too.
pub const WIDE: [&str; 2] = ["meshes\\characters\\_male\\idleanims\\handsupnoharm.kf", "meshes\\characters\\_male\\idleanims\\wildlyangryhalflengthc.kf"];
/// Poses a second.
const RATE: f32 = 8.0;
const HEADER: usize = 32;
/// Whose hips are lower than this part of where they are when one stands sits.
const SITS: f32 = 0.75;

pub struct Gesture {
    pub seconds: f32,
    /// Goes on until the line ends.
    pub loops: bool,
    pub sits: bool,
    /// For each pose the turn of each bone in the one that carries it, x y z w with w not below 0.
    pub poses: Vec<[[f32; 4]; BONES.len()]>,
}

/// The gesture that an animation makes of a body whose lower half is turned as in `stands`.
fn gesture(skeleton: &Skeleton, clip: &Clip, loops: bool, stands: &[Transform], below: usize, bones: &[usize]) -> Gesture {
    let base = base(1.0);
    let steps = (clip.length * RATE).round().max(1.0) as usize;
    let at = |i: usize| world(skeleton, &clip.locals(clip.length * i as f32 / steps as f32, &skeleton.locals), &base);
    let poses: Vec<[[f32; 4]; BONES.len()]> = (0..=steps).map(|i| {
        let w = at(i);
        std::array::from_fn(|k| {
            let above = if k == 0 { &stands[below] } else { &w[parent(skeleton, bones, bones[k])] };
            let q = to_quat(&above.inverse().after(&w[bones[k]]).rotation);
            if q[3] < 0.0 { q.map(|v| -v) } else { q }
        })
    }).collect();
    Gesture { seconds: clip.length, loops, sits: false, poses }
}
/// The bone of the list that carries this one, or the hips.
fn parent(skeleton: &Skeleton, bones: &[usize], bone: usize) -> usize {
    let mut p = skeleton.parents[bone];
    while let Some(q) = p.filter(|q| !bones.contains(q)) {
        p = skeleton.parents[q];
    }
    p.expect("the first one is not asked for")
}

/// The file, and what could not be had.
pub fn build(game: &Game, m: &Manners) -> Result<(Vec<u8>, Vec<String>), String> {
    let skeleton = game.skeleton(PEOPLE)?;
    let find = |n: &str| skeleton.find(n).ok_or_else(|| format!("no bone {n}"));
    let (hips, below, bones) = (find(HIPS)?, find(BELOW)?, BONES.iter().map(|n| find(n)).collect::<Result<Vec<_>, _>>()?);
    // Not the skeleton's own pose: its hips are turned otherwise than anybody's who stands.
    let idle = Clip::new(0, game.motion(STANDS)?, &skeleton);
    let stands = world(&skeleton, &idle.locals(0.0, &skeleton.locals), &base(1.0));
    let mut notes = vec![];
    let mut made: Vec<Option<Gesture>> = vec![];
    for a in &m.acts {
        made.push(match game.motion(&a.file) {
            Ok(motion) => {
                let clip = Clip::new(0, motion, &skeleton);
                // One who sits is turned below as this clip has them; one who stands, straight ahead.
                let first = world(&skeleton, &clip.locals(0.0, &skeleton.locals), &base(1.0));
                let sits = first[hips].translation[2] < SITS * stands[hips].translation[2];
                Some(Gesture { sits, ..gesture(&skeleton, &clip, a.times.is_none(), if sits { &first } else { &stands }, below, &bones) })
            }
            Err(e) => {
                notes.push(format!("{}: {e}", a.file));
                None
            }
        });
    }
    // Without gaps, and counted from 1.
    let mut numbers = vec![0u8; 256];
    made.iter().enumerate().filter(|g| g.1.is_some()).enumerate().for_each(|(to, (from, _))| numbers[from] = to as u8 + 1);
    let rows: Vec<[u8; ROW]> = m.rows.iter().map(|r| r.map(|n| numbers[n as usize])).collect();
    let lines: Vec<[u8; 2]> = m.lines.iter().map(|&(a, mood)| [a.map_or(0, |a| numbers[a as usize]), mood]).collect();
    Ok((write(&made.into_iter().flatten().collect::<Vec<_>>(), &rows, &lines), notes))
}

#[must_use]
pub fn write(all: &[Gesture], rows: &[[u8; ROW]], lines: &[[u8; 2]]) -> Vec<u8> {
    assert!(rows.len() == 3 * MOODS && all.len() < 255);
    let table = HEADER + rows.len() * ROW;
    let turns = table + all.len() * 16;
    let mut poses: Vec<u8> = vec![];
    let mut out = b"ACTS".to_vec();
    let sum: usize = all.iter().map(|g| g.poses.len()).sum();
    let end = turns + sum * BONES.len() * 6;
    [1, all.len(), lines.len(), BONES.len(), turns, end, 0].iter().for_each(|v| out.extend((*v as u32).to_le_bytes()));
    out.extend(rows.as_flattened());
    for g in all {
        out.extend(((poses.len() / (BONES.len() * 6)) as u32).to_le_bytes());
        out.extend((g.poses.len() as u16).to_le_bytes());
        out.extend([u8::from(g.loops), u8::from(g.sits)]);
        out.extend(((g.poses.len() - 1) as f32 / g.seconds.max(0.1)).to_le_bytes());
        out.extend([0; 4]);
        for q in g.poses.iter().flatten() {
            q[..3].iter().for_each(|v| poses.extend(((v * 32767.0).round() as i16).to_le_bytes()));
        }
    }
    out.extend(poses);
    out.extend(lines.as_flattened());
    out.resize(out.len().next_multiple_of(16), 0);
    out
}
