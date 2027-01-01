//! A recording of the game as a clip.

use crate::clip::{Clip, MOUTHS};
use crate::{ogg, sound::Sound};
use gamedata::{Recording, Voices};

pub fn sound(v: &Voices, l: Recording) -> Result<Sound, String> {
    v.ogg(l).ok_or("no file".to_string()).and_then(|o| ogg::read(&o).map_err(|e| e.to_string()))
}

/// At `rate` samples a second; with it how long it lasts, and whether its mouth is known or only guessed from how loud it is.
pub fn clip(v: &Voices, l: Recording, rate: u32) -> Result<(Clip, f64, bool), String> {
    let fail = |e: String| format!("line {:08X}, response {}, voice {:08X}: {e}", l.info, l.response, l.voice);
    let s = sound(v, l).map_err(fail)?;
    let lip = v.mouth(l, (s.seconds() * f64::from(MOUTHS)).ceil() as usize);
    let known = lip.is_some();
    let clip = Clip::pack(&s.at_rate(rate), &lip.unwrap_or_else(|| s.mouth())).map_err(fail)?;
    Ok((clip, s.seconds(), known))
}
