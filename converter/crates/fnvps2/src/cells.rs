//! The game's interiors by name.

use gamedata::Game;
use std::collections::BTreeMap;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cell {
    pub id: u32,
    /// What the player sees in the game, if anything.
    pub name: String,
    /// The makers' own name.
    pub editor: String,
}

impl Cell {
    pub fn label(&self) -> &str {
        if self.name.is_empty() { &self.editor } else { &self.name }
    }
}

/// All interiors, in the order of their ids.
pub fn read(game: &Game) -> Result<Vec<Cell>, String> {
    let mut cells = BTreeMap::new();
    let records = game.records().map_err(|e| format!("The game's files do not fit together: {e}."))?;
    records.visit(|r, _| {
        if &r.kind != b"CELL" {
            return;
        }
        let (mut cell, mut interior) = (Cell { id: r.id, name: String::new(), editor: String::new() }, false);
        let _ = r.fields(|kind, data| match kind {
            b"EDID" => cell.editor = text(data),
            b"FULL" => cell.name = text(data),
            b"DATA" => interior = data.first().is_some_and(|b| b & 1 != 0),
            _ => {}
        });
        // The last plugin with a cell decides.
        cells.remove(&r.id);
        if interior && !(cell.name.is_empty() && cell.editor.is_empty()) {
            cells.insert(r.id, cell);
        }
    });
    Ok(cells.into_values().collect())
}

/// Windows-1252, near enough: only the letters above 0xA0 are the same in Unicode.
fn text(d: &[u8]) -> String {
    let end = d.iter().position(|b| *b == 0).unwrap_or(d.len());
    d[..end].iter().map(|&b| if b == 0x92 { '\'' } else { char::from(b) }).filter(|c| !c.is_control()).collect::<String>().trim().to_string()
}

/// Lower case letters and digits, so that "Vault 22 - Entrance" is found by "vault 22 entrance".
fn plain(s: &str) -> String {
    let words: String = s.chars().filter(|c| *c != '\'').map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect();
    words.split_whitespace().collect::<Vec<_>>().join(" ").to_lowercase()
}

pub fn search<'a>(cells: &'a [Cell], text: &str) -> Vec<&'a Cell> {
    let text = plain(text);
    let words: Vec<&str> = text.split(' ').collect();
    let mut found: Vec<&Cell> = cells.iter().filter(|c| {
        let all = plain(&format!("{} {}", c.name, c.editor));
        words.iter().all(|w| all.contains(w))
    }).collect();
    found.sort_by_key(|c| (c.name.is_empty(), plain(c.label()), c.id));
    found
}

/// The one interior meant by an id, a full name or a part of one.
pub fn choose<'a>(cells: &'a [Cell], text: &str) -> Result<&'a Cell, String> {
    let text = text.trim();
    let hex = text.strip_prefix("0x").or(text.strip_prefix("0X")).unwrap_or(text);
    let id = Some(hex).filter(|h| (5..=8).contains(&h.len())).and_then(|h| u32::from_str_radix(h, 16).ok());
    if let Some(cell) = id.and_then(|id| cells.iter().find(|c| c.id == id)) {
        return Ok(cell);
    }
    if let Some(cell) = cells.iter().find(|c| !c.editor.is_empty() && c.editor.eq_ignore_ascii_case(text)) {
        return Ok(cell);
    }
    if plain(text).is_empty() {
        return Err("No place was named.".into());
    }
    let mut found = search(cells, text);
    let same: Vec<&Cell> = found.iter().filter(|c| plain(&c.name) == plain(text)).copied().collect();
    if !same.is_empty() {
        found = same;
    }
    match found[..] {
        [cell] => Ok(cell),
        [] => Err(format!("No interior is called {text:?}. Look for names with: fnvps2 list <part of a name>")),
        _ => {
            let mut lines: Vec<String> = found.iter().take(15).map(|c| format!("  {}  {}", id_of(c.id), full(c))).collect();
            if found.len() > 15 {
                lines.push(format!("  ... and {} more", found.len() - 15));
            }
            Err(format!("Several interiors fit {text:?}. Give the number of one of them:\n{}", lines.join("\n")))
        }
    }
}

pub fn id_of(id: u32) -> String {
    format!("{id:08X}")
}

/// The name, and the makers' one, since several places can have the same name.
pub fn full(c: &Cell) -> String {
    match (c.name.is_empty(), c.editor.is_empty()) {
        (true, _) => format!("({})", c.editor),
        (_, true) => c.name.clone(),
        _ => format!("{} ({})", c.name, c.editor),
    }
}

/// A name for a group: the words that most of its rooms' names start with, or else the first name.
pub fn group_name(names: &[&str]) -> String {
    let first = |n: usize, s: &str| -> Option<String> {
        let words: Vec<&str> = s.split(' ').collect();
        (words.len() >= n).then(|| words[..n].join(" "))
    };
    for n in (1..=8).rev() {
        let mut count: BTreeMap<String, usize> = BTreeMap::new();
        for s in names.iter().filter_map(|s| first(n, s)) {
            *count.entry(s).or_default() += 1;
        }
        let best = count.into_iter().max_by_key(|c| c.1).filter(|c| c.1 * 2 > names.len());
        if let Some((name, _)) = best {
            let name = name.trim_end_matches([' ', '-', ',', ':']);
            if name.len() >= 4 && !["The", "Vault"].contains(&name) {
                return name.to_string();
            }
        }
    }
    names.iter().find(|n| !n.is_empty()).map_or("Unnamed", |v| v).to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cells() -> Vec<Cell> {
        let cell = |id, name: &str, editor: &str| Cell { id, name: name.into(), editor: editor.into() };
        vec![
            cell(0x1001, "Clay Hall", "ClayHall01"),
            cell(0x1002, "Clay Hall - Kiln's Room", "ClayHall02"),
            cell(0x1003, "Mill", "MillA"),
            cell(0x1004, "Mill", "MillB"),
            cell(0x1005, "", "TestRoom"),
        ]
    }

    #[test]
    fn a_place_is_chosen_by_number_or_name() {
        let c = cells();
        let id = |t: &str| choose(&c, t).map(|c| c.id);
        assert_eq!(id("00001002"), Ok(0x1002));
        assert_eq!(id("0x00001002"), Ok(0x1002));
        assert_eq!(id("millb"), Ok(0x1004));
        assert_eq!(id("clay hall"), Ok(0x1001), "the whole name wins");
        assert_eq!(id("KILNS room"), Ok(0x1002));
        assert_eq!(id("testroom"), Ok(0x1005));
        let several = id("mill").unwrap_err();
        assert!(several.contains("00001003") && several.contains("MillB"), "{several}");
        assert!(id("castle").unwrap_err().contains("No interior"));
        assert!(id(" - ").is_err());
    }

    #[test]
    fn groups_get_a_name() {
        assert_eq!(group_name(&["Clay Hall - Kiln", "Clay Hall - Yard", "Closet"]), "Clay Hall");
        assert_eq!(group_name(&["Vault 1 - A", "Vault 1 - B"]), "Vault 1");
        assert_eq!(group_name(&["The Mill", "The Shop"]), "The Mill");
        assert_eq!(group_name(&["", ""]), "Unnamed");
    }

    #[test]
    fn old_letters() {
        assert_eq!(text(b"Caf\xe9\0junk"), "Café");
    }
}
