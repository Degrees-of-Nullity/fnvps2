//! Actor file, version 3: writing. Layout in `format/actor.md`.

use room::Indexed;

pub const BATCH_CORNERS: usize = 72;
/// What `runtime/core/skin.h` takes at most.
pub const MOST_BONES: usize = 40;
pub const MOST_POINTS: usize = 1000;
pub const MOST_TEXTURES: usize = 8;
/// `ActorBatch::zero` bit marking a self-lit/unlit batch (exempt from shade and night/place tint).
pub const BATCH_UNLIT: u32 = 0x20;
/// `ActorBatch::zero` bit marking a player hair batch hidden when wearing a hair-covering hat.
pub const BATCH_HAIR: u32 = 0x40;
/// Most in a colour: the engine multiplies it by up to 1.75 for the light at the place, which it brings itself.
pub const BRIGHTEST: f32 = 145.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bone {
    /// Comes earlier; `None`: the actor itself.
    pub parent: Option<usize>,
    /// 0 none, 1 the head, 2 where a weapon is held, 3 the neck.
    pub role: u32,
    /// Where ahead and up are for it when the body stands straight; 0: not known.
    pub faces: [[f32; 3]; 2],
    /// Its place in `gesture::BONES`, from 1; 0: no gesture turns it. Of arms before the own eyes only the hands have one.
    pub name: u8,
    pub at: [f32; 3],
}

/// Where a point hangs: a bone, how much of it, and its place in that bone.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hold {
    pub bone: usize,
    pub weight: f32,
    pub at: [f32; 3],
}

/// One hold, or two whose weights make 1.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    pub first: Hold,
    pub second: Option<Hold>,
    /// Where the skin faces, a unit vector in its `leading` bone.
    pub normal: [f32; 3],
    /// How far it goes, in the space of the head's bone, when the mouth is wide open and when the eyes are shut.
    pub shift: [[f32; 3]; 2],
    /// Drawn at full brightness regardless of directional shade (`normal[3] = 1`).
    pub unlit: bool,
}

impl Point {
    /// The bone that comes earlier of the two: the first of its run in the file.
    #[must_use]
    pub fn leading(&self) -> usize {
        self.second.map_or(self.first.bone, |s| s.bone.min(self.first.bone))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    pub point: usize,
    pub uv: [f32; 2],
    /// 128 leaves the texture as it is.
    pub color: [u8; 3],
}

#[derive(Debug, Clone, PartialEq)]
pub struct Animation {
    /// 0 idle, 1 walk, 2 run, 3 aim.
    pub role: u32,
    pub loops: bool,
    /// Poses a second.
    pub rate: f32,
    /// How far one round carries the actor: ahead and left.
    pub travel: [f32; 2],
    /// For each pose, each bone's turn (x y z w) and place in its parent.
    pub poses: Vec<Vec<([f32; 4], [f32; 3])>>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Actor {
    pub id: u32,
    pub height: f32,
    /// No point is ever farther from the feet.
    pub reach: f32,
    pub textures: Vec<Indexed>,
    pub bones: Vec<Bone>,
    pub points: Vec<Point>,
    /// Triangles of each texture.
    pub triangles: Vec<(usize, [Corner; 3])>,
    /// Packed `ActorBatch::zero` severing tags parallel to `triangles` (empty = all `0`, law 21.33).
    pub triangle_tags: Vec<u32>,
    pub animations: Vec<Animation>,
    /// For each bone its name in the game and those of all bones above it, from the root on, with a line end after each. Not in the file.
    pub hangs: Vec<String>,
}

/// What 1 means in the tables of the face, in units, and the most that fits there.
const FACE_UNIT: f32 = 1.0 / 4096.0;
pub const MOST_SHIFT: f32 = 7.9;

/// A bone whose place varies by less than this does not move.
const MOVES: f32 = 0.02;

fn gs_index(i: usize) -> usize {
    match i & 0x18 {
        0x08 => i + 8,
        0x10 => i - 8,
        _ => i,
    }
}

#[derive(Default)]
struct Writer(Vec<u8>);
impl Writer {
    fn word(&mut self, v: usize) {
        self.0.extend((v as u32).to_le_bytes());
    }
    fn real(&mut self, v: f32) {
        self.0.extend(v.to_le_bytes());
    }
    fn short(&mut self, v: f32) {
        self.0.extend((v.round() as i16).to_le_bytes());
    }
    /// Fills up to 16 bytes and says where the next table starts.
    fn table(&mut self) -> usize {
        self.0.resize(self.0.len().next_multiple_of(16), 0);
        self.0.len()
    }
    fn set(&mut self, at: usize, v: usize) {
        self.0[at..at + 4].copy_from_slice(&(v as u32).to_le_bytes());
    }
}

/// What `q`, x y z w, makes of `v`.
fn turned(q: [f32; 4], v: [f32; 3]) -> [f32; 3] {
    let cross = |a: [f32; 3], b: [f32; 3]| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
    let axis = [q[0], q[1], q[2]];
    let once = cross(axis, v).map(|c| c * 2.0);
    let twice = cross(axis, once);
    std::array::from_fn(|k| v[k] + q[3] * once[k] + twice[k])
}

impl Actor {
    /// What the skin keeps within in one pose, and a little more, since there are poses between those that are stored: the low corner, the high one.
    fn bounds(&self, pose: &[([f32; 4], [f32; 3])]) -> [i16; 6] {
        // A point goes from bone to bone down to the feet.
        let place = |h: &Hold| {
            let (mut v, mut bone) = (h.at, Some(h.bone));
            while let Some(b) = bone {
                let t = turned(pose[b].0, v);
                v = std::array::from_fn(|k| t[k] + pose[b].1[k]);
                bone = self.bones[b].parent;
            }
            v
        };
        let (mut low, mut high) = ([f32::MAX; 3], [f32::MIN; 3]);
        for p in &self.points {
            let a = place(&p.first);
            let v = p.second.as_ref().map_or(a, |s| {
                let (b, all) = (place(s), p.first.weight + s.weight);
                std::array::from_fn(|k| (a[k] * p.first.weight + b[k] * s.weight) / all)
            });
            (0..3).for_each(|k| (low[k], high[k]) = (low[k].min(v[k]), high[k].max(v[k])));
        }
        let [low, high] = [low.map(|v| (v - 0.05 * v.abs() - 2.0).floor() as i16), high.map(|v| (v + 0.05 * v.abs() + 2.0).ceil() as i16)];
        [low[0], low[1], low[2], high[0], high[1], high[2]]
    }

    pub fn write(&self) -> Result<Vec<u8>, String> {
        for (what, n, most) in [("bones", self.bones.len(), MOST_BONES), ("points", self.points.len(), MOST_POINTS), ("textures", self.textures.len(), MOST_TEXTURES)] {
            if n > most {
                return Err(format!("{n} {what}, {most} at most"));
            }
        }
        // Points on the same bones next to each other.
        let bones = |p: &Point| {
            (p.second.map_or(usize::MAX, |s| s.bone.max(p.first.bone)), p.leading())
        };
        let mut order: Vec<usize> = (0..self.points.len()).collect();
        order.sort_by_key(|&i| (bones(&self.points[i]), i));
        let mut place = vec![0; order.len()];
        order.iter().enumerate().for_each(|(to, &from)| place[from] = to);
        if !self.triangle_tags.is_empty() && self.triangle_tags.len() != self.triangles.len() {
            return Err(format!("{} triangle tags for {} triangles", self.triangle_tags.len(), self.triangles.len()));
        }
        let tag_of = |i: usize| self.triangle_tags.get(i).copied().unwrap_or(0);
        for i in 0..self.triangles.len() {
            let tag = tag_of(i);
            if (tag & 7) > 6 || (tag & !0x7F) != 0 {
                return Err(format!("bad triangle part tag {tag:#x}"));
            }
        }
        let mut tri_order: Vec<usize> = (0..self.triangles.len()).collect();
        tri_order.sort_by_key(|&i| (self.triangles[i].0, tag_of(i)));
        let triangles: Vec<(&(usize, [Corner; 3]), u32)> = tri_order.iter().map(|&i| (&self.triangles[i], tag_of(i))).collect();

        let mut w = Writer(vec![0; 96]);
        w.0[..4].copy_from_slice(b"ACTR");
        let mut set = vec![(4, 3), (8, self.textures.len()), (16, triangles.len() * 3), (20, self.points.len()), (32, self.bones.len()), (36, self.animations.len())];
        set.extend([(72, self.reach.to_bits() as usize), (76, self.height.to_bits() as usize), (80, self.id as usize)]);

        set.push((40, w.table()));
        let pictures = w.0.len();
        w.0.resize(pictures + self.textures.len() * 16, 0);

        set.push((44, w.table()));
        let (mut batches, mut first) = (0, 0);
        for group in triangles.chunk_by(|a, b| a.0 .0 == b.0 .0 && a.1 == b.1) {
            for batch in group.chunks(BATCH_CORNERS / 3) {
                [group[0].0 .0, first, batch.len() * 3, group[0].1 as usize].into_iter().for_each(|v| w.word(v));
                first += batch.len() * 3;
                batches += 1;
            }
        }
        set.push((12, batches));

        let corners = || triangles.iter().flat_map(|t| &t.0 .1);
        set.push((48, w.table()));
        for c in corners() {
            c.uv.iter().for_each(|v| w.real(*v));
            w.0.extend(c.color.map(|c| c.min(BRIGHTEST as u8)));
            w.0.push(128);
        }
        set.push((52, w.table()));
        corners().for_each(|c| w.0.extend((place[c.point] as u16).to_le_bytes()));

        set.push((56, w.table()));
        let mut holds = 0;
        for p in order.iter().map(|&i| &self.points[i]) {
            let mut both = vec![p.first];
            both.extend(p.second);
            // The order of the run: the bone that comes earlier first.
            both.sort_by_key(|h| h.bone);
            let sum: f32 = both.iter().map(|h| h.weight).sum();
            for h in both {
                let weight = h.weight / sum;
                h.at.iter().for_each(|v| w.real(v * weight));
                w.real(weight);
                holds += 1;
            }
        }
        set.push((24, holds));

        set.push((60, w.table()));
        let mut runs = 0;
        for run in order.chunk_by(|&a, &b| bones(&self.points[a]) == bones(&self.points[b])) {
            let (a, b) = bones(&self.points[run[0]]);
            w.0.extend(if a == usize::MAX { [b as u8, 255] } else { [b as u8, a as u8] });
            w.0.extend((run.len() as u16).to_le_bytes());
            runs += 1;
        }
        set.push((28, runs));

        set.push((84, w.table()));
        for &i in &order {
            w.0.extend(self.points[i].normal.map(|v| (v * 127.0).round() as i8 as u8));
            w.0.push(u8::from(self.points[i].unlit));
        }

        // What moves in the face: first with the mouth, then with the eyes.
        let far = |s: [f32; 3]| s.map(|v| (v / FACE_UNIT).round());
        let faces: [Vec<(usize, [f32; 3])>; 2] = std::array::from_fn(|k| order.iter().enumerate().map(|(to, &from)| (to, far(self.points[from].shift[k]))).filter(|(_, s)| *s != [0.0; 3]).collect());
        set.extend([(88, w.table()), (92, faces[0].len() | faces[1].len() << 16)]);
        for (point, s) in faces.iter().flatten() {
            if s.iter().any(|v| v.abs() > MOST_SHIFT / FACE_UNIT) {
                return Err("a point of the face goes too far".into());
            }
            w.short(*point as f32);
            s.iter().for_each(|v| w.short(*v));
        }

        set.push((64, w.table()));
        for (i, b) in self.bones.iter().enumerate() {
            w.word(b.parent.unwrap_or(u32::MAX as usize));
            w.word(b.role as usize);
            b.at.iter().for_each(|v| w.real(*v));
            let far = |h: &Hold| if h.bone == i { h.at.iter().map(|v| v * v).sum::<f32>().sqrt() } else { 0.0 };
            w.real(self.points.iter().flat_map(|p| std::iter::once(&p.first).chain(&p.second)).map(far).fold(0.0, f32::max));
            for (f, name) in b.faces.iter().zip([b.name, 0]) {
                w.0.extend(f.map(|v| (v * 127.0).round() as i8 as u8));
                w.0.push(name);
            }
        }

        set.push((68, w.table()));
        let table = w.0.len();
        w.0.resize(table + self.animations.len() * 48, 0);
        for (i, a) in self.animations.iter().enumerate() {
            let movers: Vec<usize> = (0..self.bones.len()).filter(|&b| a.poses.iter().any(|p| (0..3).any(|k| (p[b].1[k] - self.bones[b].at[k]).abs() > MOVES))).collect();
            let most = a.poses.iter().flat_map(|p| movers.iter().flat_map(|&b| p[b].1)).fold(0.0f32, |m, v| m.max(v.abs()));
            let unit = (most / 32767.0).max(1e-6);
            let turns = w.table();
            for (q, _) in a.poses.iter().flatten() {
                q.iter().for_each(|v| w.short(v * 32767.0));
            }
            let moves = w.table();
            for p in &a.poses {
                movers.iter().flat_map(|&b| p[b].1).for_each(|v| w.short(v / unit));
            }
            let list = w.table();
            w.0.extend(movers.iter().map(|&b| b as u8));
            let boxes = w.table();
            a.poses.iter().flat_map(|p| self.bounds(p)).for_each(|v| w.0.extend(v.to_le_bytes()));
            let bits = |v: f32| v.to_bits() as usize;
            let words = [a.role as usize, a.poses.len(), a.loops.into(), bits(a.rate), bits(a.travel[0]), bits(a.travel[1]), bits(unit), movers.len(), turns, moves, list, boxes];
            for (k, v) in words.into_iter().enumerate() {
                set.push((table + i * 48 + k * 4, v));
            }
        }

        for (i, t) in self.textures.iter().enumerate() {
            let at = w.table();
            for (k, v) in [(t.width | t.height << 16) as usize, t.alpha as usize, at, at + 1024].into_iter().enumerate() {
                set.push((pictures + i * 16 + k * 4, v));
            }
            for i in 0..256 {
                let [r, g, b, a] = t.palette[gs_index(i)];
                w.0.extend([r, g, b, a.div_ceil(2)]);
            }
            w.0.extend(&t.indices);
        }
        w.table();
        set.into_iter().for_each(|(at, v)| w.set(at, v));
        Ok(w.0)
    }
}
