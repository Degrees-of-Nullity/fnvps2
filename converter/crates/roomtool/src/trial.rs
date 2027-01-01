//! TRIAL.DAT, for looking at people, things and text in the emulator and measuring them: who stands where in the first
//! room. Read by runtime/ee/trial.cpp. Not on a disc for players.

use crate::figures;

#[derive(Debug, PartialEq)]
pub enum Item {
    /// Path of an actor file, place, direction faced in radians, role of the animation.
    Person(String, [f32; 3], f32, u32),
    /// A part of the demo's models, standing for a thing that came with the room.
    Thing(u32, [f32; 3]),
}

/// `file.actor@x,y,z,degrees[,idle|walk|run|aim|sit|lie]` or `thing:part@x,y,z`.
impl std::str::FromStr for Item {
    type Err = String;
    fn from_str(s: &str) -> Result<Item, String> {
        let wrong = || format!("{s:?} is neither file.actor@x,y,z,degrees[,idle|walk|run|aim|sit|lie] nor thing:part@x,y,z");
        let (what, place) = s.rsplit_once('@').ok_or_else(wrong)?;
        let words: Vec<&str> = place.split(',').collect();
        let number = |i: usize| words.get(i).and_then(|w| w.parse::<f32>().ok()).ok_or_else(wrong);
        let at = [number(0)?, number(1)?, number(2)?];
        if let Some(part) = what.strip_prefix("thing:") {
            return Ok(Item::Thing(part.parse().map_err(|_| wrong())?, at));
        }
        let role = words.get(4).map_or(Some(0), |w| ["idle", "walk", "run", "aim", "sit", "lie", "strike", "hit"].iter().position(|r| r == w)).ok_or_else(wrong)?;
        Ok(Item::Person(what.into(), at, number(3)?.to_radians(), role as u32))
    }
}

/// `read` gives an actor file by its path. People with the same path share it.
pub fn build(items: &[Item], mut read: impl FnMut(&str) -> std::io::Result<Vec<u8>>) -> std::io::Result<Vec<u8>> {
    let people = items.iter().filter(|i| matches!(i, Item::Person(..))).count();
    let things = items.len() - people;
    let mut w = b"TRIA".to_vec();
    let mut data = 32 + people * 32 + things * 16;
    let mut files: Vec<(&str, usize, Vec<u8>)> = vec![];
    let mut add = |name, d: Vec<u8>, files: &mut Vec<(_, usize, Vec<u8>)>| {
        let at = data;
        data += d.len().next_multiple_of(16);
        files.push((name, at, d));
        at
    };
    let word = |w: &mut Vec<u8>, v: usize| w.extend((v as u32).to_le_bytes());
    let models = if things > 0 { figures::build() } else { vec![] };
    let size = models.len();
    let at = add("", models, &mut files);
    [people, things, at, size, 0, 0, 0].into_iter().for_each(|v| word(&mut w, v));
    for i in items {
        let Item::Person(path, feet, yaw, role) = i else { continue };
        let (at, size) = match files.iter().find(|f| f.0 == path) {
            Some(f) => (f.1, f.2.len()),
            None => {
                let d = read(path)?;
                let size = d.len();
                (add(path, d, &mut files), size)
            }
        };
        word(&mut w, at);
        word(&mut w, size);
        feet.iter().chain([yaw]).for_each(|v| w.extend(v.to_le_bytes()));
        word(&mut w, *role as usize);
        word(&mut w, 0);
    }
    for i in items {
        let Item::Thing(part, at) = i else { continue };
        at.iter().for_each(|v| w.extend(v.to_le_bytes()));
        word(&mut w, *part as usize);
    }
    for (_, at, d) in files {
        w.resize(at, 0);
        w.extend(d);
    }
    Ok(w)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn items_are_read_and_files_shared() {
        let items: Vec<Item> = ["C:/a@b/x.actor@1,2,-3,180,walk", "thing:2@4,5,6", "C:/a@b/x.actor@0,0,0,0", "y.actor@0,0,0,0,aim"].map(|s| s.parse().unwrap()).into();
        assert_eq!(items[0], Item::Person("C:/a@b/x.actor".into(), [1.0, 2.0, -3.0], std::f32::consts::PI, 1));
        for bad in ["", "x.actor", "x.actor@1,2,3", "x.actor@1,2,3,4,fly", "thing:a@1,2,3"] {
            assert!(bad.parse::<Item>().is_err(), "{bad}");
        }
        let d = build(&items, |p| Ok(vec![p.len() as u8; 20])).unwrap();
        let u = |at: usize| u32::from_le_bytes(d[at..at + 4].try_into().unwrap()) as usize;
        assert_eq!((u(4), u(8), u(32), u(36)), (3, 1, u(64), 20));
        assert_eq!((d[u(32)], d[u(96)], u(96) % 16), (14, 7, 0));
        assert_eq!(&d[u(12)..u(12) + 4], b"MODL");
        assert_eq!(u(128 + 12), 2);
    }
}
