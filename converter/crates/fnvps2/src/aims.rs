//! The table for aimed fire (format/aim.md): the parts of everybody on the disc, and which bones belong to them.

use gamedata::Tales;
use std::collections::BTreeMap;
use story::aim::{Body, File, Part, NO_PART, PARTS};

/// A body in a cast: the number of whom it was made from, and for each of its bones where it hangs (`actor::Actor::hangs`).
pub type Hung = (u32, Vec<String>);

/// An actor file with that behind it, as it is kept between two runs: the names of the bones are in no finished file.
pub(crate) fn with_bones(mut file: Vec<u8>, bones: &[String]) -> Vec<u8> {
    let size = file.len() as u32;
    bones.iter().for_each(|b| file.extend(format!("{b}\n").as_bytes()));
    file.extend(size.to_le_bytes());
    file
}
pub(crate) fn without_bones(mut kept: Vec<u8>) -> Result<(Vec<u8>, Hung), String> {
    let wrong = || "a body that was kept is damaged".to_string();
    let end = kept.len().checked_sub(4).ok_or_else(wrong)?;
    let size = u32::from_le_bytes(kept[end..].try_into().expect("four bytes")) as usize;
    let text = kept.get(size..end).ok_or_else(wrong)?;
    let bones = String::from_utf8_lossy(text).split_terminator("\n\n").map(|b| format!("{b}\n")).collect();
    let id = kept.get(80..84).ok_or_else(wrong)?.try_into().expect("four bytes");
    kept.truncate(size);
    Ok((kept, (u32::from_le_bytes(id), bones)))
}

/// For each bone the part whose own bone is nearest above it, or is it; what hangs under none belongs to the trunk, which is `trunk`.
fn parts_of(bones: &[String], nodes: &[(usize, String)], trunk: Option<usize>) -> Vec<u8> {
    bones.iter().map(|way| {
        let at = way.lines().rev().find_map(|bone| nodes.iter().find(|n| n.1.eq_ignore_ascii_case(bone)));
        at.map(|n| n.0).or(trunk).map_or(NO_PART, |p| p as u8)
    }).collect()
}

/// A body with those of its parts that have a bone left, and the names of the others: small bones are given up when a body is made.
fn body(id: u32, bones: &[String], targets: &[(Part, Vec<String>)]) -> (Option<Body>, Vec<String>) {
    let nodes: Vec<(usize, String)> = targets.iter().enumerate().flat_map(|(i, t)| t.1.iter().map(move |n| (i, n.clone()))).collect();
    let trunk = targets.iter().position(|t| t.0.limb == story::aim::TRUNK);
    let of = parts_of(bones, &nodes, trunk);
    let kept: Vec<usize> = (0..targets.len()).filter(|p| of.contains(&(*p as u8))).collect();
    let lost = (0..targets.len()).filter(|p| !kept.contains(p)).map(|p| targets[p].0.name.clone()).collect();
    if kept.is_empty() || kept.len() > PARTS {
        return (None, lost);
    }
    let new = |p: &u8| kept.iter().position(|k| *k == usize::from(*p)).map_or(NO_PART, |n| n as u8);
    (Some(Body { id, parts: kept.iter().map(|&p| targets[p].0.clone()).collect(), of: of.iter().map(new).collect() }), lost)
}

/// The bodies of all casts, in the order in which `table` looks at them. The table has one row for a number, and somebody may have another body in
/// another cast, whose bones stand in another order: the row is then right for the first of them only. The outdoors is the last cast, and there the
/// fights are: it comes first.
pub(crate) fn in_order(casts: &[&[Hung]]) -> Vec<Hung> { casts.iter().rev().flat_map(|c| c.iter().cloned()).collect() }

/// The table for a story with these weapons and these people, and what is to be said about it.
pub fn table(tales: &Tales, made: &gamedata::story::Made, hung: &[Hung]) -> Result<(File, Vec<String>), String> {
    let (rules, limbs, weapons) = tales.aims(made.story.weapons.iter().map(|w| made.story.forms[w.item as usize].id));
    let (mut bodies, mut notes): (BTreeMap<u32, Body>, Vec<String>) = Default::default();
    for look in &made.bodies {
        let who = tales.person(look)?;
        let targets = tales.targets(&who);
        for (id, bones) in hung.iter().filter(|h| h.0 == who.id) {
            let (Some(b), lost) = body(*id, bones, &targets) else {
                notes.push(format!("{id:08X} has no part that could be aimed at, of {}", targets.len()));
                continue;
            };
            if let Some(other) = bodies.get(id) {
                if *other != b { notes.push(format!("{id:08X} has bodies with different bones: {} and {}", other.of.len(), b.of.len())) }
                continue;
            }
            if !lost.is_empty() { notes.push(format!("{id:08X}: no bone is left for {} of its {} parts, of {} bones", lost.len(), targets.len(), bones.len())) }
            bodies.insert(*id, b);
        }
    }
    Ok((File { rules, limbs, behind: true, weapons, bodies: bodies.into_values().collect() }, notes))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(name: &str, limb: u8) -> Part {
        Part { name: name.into(), base: 50, size: 1.0, limb, hurts: 1.0, share: 25, sever_flags: 0, explode_pct: 0 }
    }

    #[test]
    fn a_bone_belongs_to_the_part_that_it_hangs_under() {
        let trunk = story::aim::TRUNK;
        let targets = [(part("head", 25), vec!["Neck".to_string()]), (part("body", trunk), vec!["Spine".into()]), (part("legs", 29), vec!["L1".into(), "L2".into()]), (part("tail", 30), vec!["Tail".into()])];
        let ways = ["Root\n", "Root\nSpine\n", "Root\nSpine\nneck\nHead\n", "Root\nHip\n", "Root\nHip\nL2\nFoot\n", "Root\nSpine\nArm\n"].map(String::from);
        let (b, lost) = body(7, &ways, &targets);
        let b = b.unwrap();
        // The tail has lost its bone: it is no part any more, and those behind it would move up.
        assert_eq!((b.of, lost), (vec![1, 1, 0, 1, 2, 1], vec!["tail".to_string()]));
        assert_eq!(b.parts.iter().map(|p| &p.name[..]).collect::<Vec<_>>(), ["head", "body", "legs"]);
        assert!(body(7, &ways, &[]).0.is_none());
    }

    /// The outdoors is the last of all casts, and there the fights are.
    #[test]
    fn who_is_outdoors_has_the_row() {
        let (indoors, outdoors) = ((7, vec!["Head\n".to_string(), "Leg\n".into()]), (7, vec!["Leg\n".to_string(), "Head\n".into()]));
        let other = (8, vec!["Head\n".to_string()]);
        let all = in_order(&[&[indoors.clone(), other.clone()], &[], std::slice::from_ref(&outdoors)]);
        assert_eq!(all.iter().find(|h| h.0 == 7), Some(&outdoors));
        assert_eq!(all.len(), 3);
        assert!(all.contains(&other) && all.contains(&indoors));
    }

    #[test]
    fn what_is_kept_comes_back() {
        let mut file = vec![9u8; 200];
        file[80..84].copy_from_slice(&0x1234u32.to_le_bytes());
        let bones = ["a\nb c\n".to_string(), "a\n".into()];
        assert_eq!(without_bones(with_bones(file.clone(), &bones)), Ok((file, (0x1234, bones.to_vec()))));
        assert!(without_bones(vec![1, 2, 3]).is_err() && without_bones(vec![255; 90]).is_err());
    }
}
