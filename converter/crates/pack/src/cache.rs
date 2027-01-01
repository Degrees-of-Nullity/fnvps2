//! The EE's data cache, as far as a count of misses needs it: 8 KiB, two ways, lines of 64 bytes; of two lines the one goes that came first.

#[derive(Default)]
pub struct Cache {
    line: Vec<[usize; 2]>,
    older: Vec<bool>,
    dirty: Vec<[bool; 2]>,
    /// Lines fetched to be read, to be written, and written back.
    pub count: [u64; 3],
}

impl Cache {
    pub fn touch(&mut self, from: usize, bytes: usize, write: bool) {
        if self.line.is_empty() {
            (self.line, self.older, self.dirty) = (vec![[usize::MAX; 2]; 64], vec![false; 64], vec![[false; 2]; 64]);
        }
        for l in from / 64..(from + bytes).div_ceil(64) {
            let set = l % 64;
            let way = self.line[set].iter().position(|&x| x == l).unwrap_or_else(|| {
                let way = usize::from(self.older[set]);
                self.older[set] ^= true;
                self.count[2] += u64::from(self.dirty[set][way]);
                self.count[usize::from(write)] += 1;
                (self.line[set][way], self.dirty[set][way]) = (l, false);
                way
            });
            self.dirty[set][way] |= write;
        }
    }
}
