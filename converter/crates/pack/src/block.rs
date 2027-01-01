//! One LZ4 block, as small as the search finds it. All places that a copy can start from cost the same, so only the longest copy at
//! each byte matters; which of all these make the smallest block is then calculated from the end.

const SHORTEST: usize = 4;
/// The format wants the last 5 bytes as they are, and no copy that begins in the last 12.
const LAST: usize = 5;
const NO_COPY: usize = 12;
/// So many earlier places are looked at for every byte.
const TRIES: usize = 256;
/// A copy as long as this is taken whole.
const LONG: usize = 256;
const HASH: usize = 1 << 15;

/// The length and distance of the longest copy at each byte; 0: none.
fn longest(data: &[u8]) -> Vec<(u32, u16)> {
    let mut found = vec![(0, 0); data.len()];
    let (mut newest, mut before) = (vec![usize::MAX; HASH], vec![usize::MAX; data.len()]);
    let end = data.len().saturating_sub(LAST);
    let length = |a: usize, b: usize| (b..end).take_while(|&i| data[a + i - b] == data[i]).count();
    for at in 0..data.len().saturating_sub(NO_COPY) {
        let key = (u32::from_le_bytes(data[at..at + 4].try_into().unwrap()).wrapping_mul(2_654_435_761) >> 17) as usize;
        let mut best = (0, 0);
        // The copy of the byte before is as good here, but for one byte.
        if at > 0 && found[at - 1].0 as usize > SHORTEST {
            let (l, d): (u32, u16) = found[at - 1];
            best = (if l as usize > LONG { l as usize - 1 } else { length(at - d as usize, at) }, d as usize);
        }
        let mut from = newest[key];
        for _ in 0..TRIES {
            if from == usize::MAX || at - from > 0xffff || best.0 > LONG || at + best.0 >= end {
                break;
            }
            if data[from + best.0] == data[at + best.0] {
                let l = length(from, at);
                if l > best.0 {
                    best = (l, at - from);
                }
            }
            from = before[from];
        }
        before[at] = newest[key];
        newest[key] = at;
        if best.0 >= SHORTEST {
            found[at] = (best.0 as u32, best.1 as u16);
        }
    }
    found
}

/// Bytes that say a length beyond the 15 of its half byte.
fn more(n: usize) -> usize {
    if n < 15 { 0 } else { (n - 15) / 255 + 1 }
}

#[must_use]
pub fn pack(data: &[u8]) -> Vec<u8> {
    let n = data.len();
    let found = longest(data);
    // From the end: the fewest bytes from here on, when a letter or a copy begins here. A letter's price depends on how many follow it.
    let (mut price, mut letters, mut take) = (vec![0usize; n + 1], vec![0usize; n + 1], vec![0usize; n + 1]);
    for at in (0..n).rev() {
        letters[at] = if take[at + 1] == 0 { letters[at + 1] + 1 } else { 1 };
        price[at] = price[at + 1] + 1 + more(letters[at]) - more(letters[at] - 1);
        let most = found[at].0 as usize;
        for l in if most > LONG { most..most + 1 } else { SHORTEST..most + 1 } {
            let p = 3 + more(l - SHORTEST) + price[at + l];
            if p <= price[at] {
                (price[at], take[at]) = (p, l);
            }
        }
    }
    let mut out = Vec::with_capacity(price[0] + 16);
    let say = |out: &mut Vec<u8>, literals: &[u8], copy: Option<(usize, usize)>| {
        let extra = |out: &mut Vec<u8>, n: usize| {
            if n >= 15 {
                out.extend(std::iter::repeat_n(255, (n - 15) / 255));
                out.push(((n - 15) % 255) as u8);
            }
        };
        let l = copy.map_or(0, |c| c.0 - SHORTEST);
        out.push((literals.len().min(15) << 4 | l.min(15)) as u8);
        extra(out, literals.len());
        out.extend(literals);
        if let Some((_, distance)) = copy {
            out.extend((distance as u16).to_le_bytes());
            extra(out, l);
        }
    };
    let (mut at, mut start) = (0, 0);
    while at < n {
        if take[at] == 0 {
            at += 1;
            continue;
        }
        say(&mut out, &data[start..at], Some((take[at], found[at].1 as usize)));
        at += take[at];
        start = at;
    }
    say(&mut out, &data[start..], None);
    out
}

/// The bytes of a block that makes exactly `size`; slow and simple, what the engine's is measured against.
pub fn unpack(block: &[u8], size: usize) -> Result<Vec<u8>, &'static str> {
    let mut out = Vec::with_capacity(size);
    sequences(block, |literals, copy| {
        out.extend(literals);
        if let Some((length, distance)) = copy {
            if distance == 0 || distance > out.len() {
                return Err("a copy from before the start");
            }
            if out.len() + length > size {
                return Err("more than was said");
            }
            for _ in 0..length {
                out.push(out[out.len() - distance]);
            }
        }
        if out.len() > size { Err("more than was said") } else { Ok(()) }
    })?;
    if out.len() == size { Ok(out) } else { Err("less than was said") }
}

/// Tells each sequence of a block: its letters, then length and distance of its copy, which the last one has not.
pub fn sequences(block: &[u8], mut tell: impl FnMut(&[u8], Option<(usize, usize)>) -> Result<(), &'static str>) -> Result<(), &'static str> {
    const SHORT: &str = "the block ends too early";
    let mut at = 0;
    let more = |at: &mut usize, n: usize| -> Result<usize, &'static str> {
        let mut n = n;
        while n >= 15 {
            let b = *block.get(*at).ok_or(SHORT)?;
            *at += 1;
            n += b as usize;
            if b != 255 {
                break;
            }
        }
        Ok(n)
    };
    loop {
        let token = *block.get(at).ok_or(SHORT)? as usize;
        at += 1;
        let n = more(&mut at, token >> 4)?;
        let literals = block.get(at..at + n).ok_or(SHORT)?;
        at += n;
        if at == block.len() {
            return tell(literals, None);
        }
        let distance = u16::from_le_bytes(block.get(at..at + 2).ok_or(SHORT)?.try_into().unwrap()) as usize;
        at += 2;
        let length = more(&mut at, token & 15)? + SHORTEST;
        tell(literals, Some((length, distance)))?;
    }
}
