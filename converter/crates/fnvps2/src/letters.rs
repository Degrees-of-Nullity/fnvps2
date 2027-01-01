//! Which alphabet the story's words are written in. The files do not say, and only the letters of Western Europe can be drawn.

/// Codes of Windows-1252 that no western word has behind a letter, and that are common letters of Polish in Windows-1250.
const POLISH: [u8; 7] = [0xb3, 0xb9, 0xbf, 0xa3, 0xa5, 0xaf, 0x9f];

/// All words of a story file: its second table.
#[must_use]
pub fn of(story: &[u8]) -> &[u8] {
    let word = |at: usize| story.get(at..at + 4).map_or(0, |b| u32::from_le_bytes(b.try_into().expect("four bytes")) as usize);
    let (from, count) = (word(24), word(28));
    story.get(from..from.saturating_add(count)).unwrap_or_default()
}

/// What to say to the player if these words, a byte for each letter and a 0 behind each text, would come out as nonsense.
pub fn check(words: &[u8]) -> Result<(), String> {
    let plain = words.iter().filter(|b| b.is_ascii_alphabetic()).count();
    let high = words.iter().filter(|b| **b >= 0x80).count();
    let marks = words.windows(2).filter(|w| w[0].is_ascii_alphabetic() && POLISH.contains(&w[1])).count();
    // Cyrillic is nearly all high letters, Chinese too; French has about one in thirty.
    let what = if high * 2 > plain + high && high > 100 {
        "with another alphabet, such as Russian or Chinese"
    } else if marks > 30 && marks * 4 > high {
        "of Central Europe, such as Polish"
    } else {
        return Ok(());
    };
    Err(format!(
        "This copy of the game is in a language {what}. This version has only the letters of Western Europe, so nobody could read a word.\n\
         Use the game in English, French, German, Italian or Spanish. In Steam: right-click the game, Properties, Language.\n\
         Words that came with a translation made by players have to be taken out of the Data folder again."
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words often enough that they count.
    fn many(words: &[u8]) -> Vec<u8> {
        [words, b"\0"].concat().repeat(60)
    }

    #[test]
    fn the_words_of_a_story_are_found() {
        let mut s = story::Story::new();
        s.text("kiln");
        s.text("salt");
        assert_eq!(of(&s.bytes()), b"\0kiln\0salt\0");
        assert_eq!(of(b"STRY"), b"");
    }

    #[test]
    fn only_western_letters_can_be_drawn() {
        let good: [&[u8]; 4] = [b"The kiln is hot.", b"Der t\xf6nerne Kr\xfcg ist hei\xdf.", b"\xbfD\xf3nde est\xe1 el horno? 5 \xa3", b"Le four est br\xfbl\xe9 \x9c \xe0 No\xebl"];
        for w in good { assert_eq!(check(&many(w)), Ok(()), "{w:?}") }
        // "The kiln is hot" in Russian (Windows-1251), and Polish words (Windows-1250).
        assert!(check(&many(b"\xcf\xe5\xf7\xfc \xe3\xee\xf0\xff\xf7\xe0\xff")).unwrap_err().contains("Russian"));
        assert!(check(&many(b"pi\xeakny z\xb3oty piec, gor\xb9cy \xbfar")).unwrap_err().contains("Polish"));
        assert_eq!(check(b"\xcf\xe5\xf7\xfc"), Ok(()), "one word is not a language");
        assert_eq!(check(b""), Ok(()));
    }
}
