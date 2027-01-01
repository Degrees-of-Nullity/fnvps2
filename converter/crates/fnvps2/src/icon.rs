//! What the console's own list of a memory card calls the saves of the game. The figure is that of the demo; `roomtool::icon` has the layout.

/// In `icon.sys`: where the second line of the title begins, and the title itself.
const BREAK: usize = 6;
const TITLE: std::ops::Range<usize> = 192..192 + 68;

/// `ICON.DAT` with these two lines instead of the demo's: letters, digits and spaces, 33 of them together at the most.
pub fn file(first: &str, second: &str) -> Result<iso::File, String> {
    let mut data = pack::unpack(&roomtool::icon::file().data).map_err(|e| format!("The icon of the saves: {e}."))?;
    let title = [wide(first), wide(second)].concat();
    let place = data.get_mut(TITLE).filter(|p| title.len() < p.len()).ok_or("The title of the saves is too long.")?;
    place.fill(0);
    place[..title.len()].copy_from_slice(&title);
    data[BREAK..BREAK + 2].copy_from_slice(&(wide(first).len() as u16).to_le_bytes());
    Ok(roomtool::disc::packed("ICON.DAT", &data))
}

/// Twice as wide, in Shift-JIS, as the console's list wants them.
fn wide(text: &str) -> Vec<u8> {
    let one = |c: u8| match c {
        b'0'..=b'9' => 0x824f + u16::from(c - b'0'),
        b'A'..=b'Z' => 0x8260 + u16::from(c - b'A'),
        b'a'..=b'z' => 0x8281 + u16::from(c - b'a'),
        _ => 0x8140, // a space
    };
    text.bytes().flat_map(|c| one(c).to_be_bytes()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_saves_of_the_game_have_their_own_name() {
        let open = |f: &iso::File| pack::unpack(&f.data).unwrap();
        let demo = open(&roomtool::icon::file());
        assert_eq!(open(&file("Kilnlight", "Stories by the fire").unwrap()), demo, "the same places as there");
        let ours = open(&file("FNVPS2", "The opening").unwrap());
        assert_eq!(&ours[TITLE][..34], [wide("FNVPS2"), wide("The opening")].concat());
        assert!(ours[TITLE][34..].iter().all(|b| *b == 0) && ours[BREAK..BREAK + 2] == [12, 0]);
        assert!((0..demo.len()).filter(|&i| ours[i] != demo[i]).all(|i| TITLE.contains(&i) || i == BREAK));
        assert!(file("A title that is much too long", "for the list").is_err());
    }
}
