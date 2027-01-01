//! What one sees of a flat part stays before the walls around it, however coarse they are. What lies on a wall is known (`room::rest`); a pane in a hole of
//! it lies on nothing, but a coarser wall has no hole there any more, or half of one: then the pane lies on that wall, and has it below it.

use super::*;

type V3 = [f32; 3];

/// As in `room::rest`: what is nearer than this before a place covers it, and nearer than this they are at the same height.
const REACH: f32 = 24.0;
const LEVEL: f32 = 0.01;
/// A wall has so many times the surface of its pane, and what has more triangles is no pane.
const LARGER: f32 = 3.0;
const PANE: usize = 64;
/// The shorter side of a painted window: what is smaller nobody sees from where the second level may begin, and what is larger is a wall.
const PAINTED: [f32; 2] = [WINDOW * FIRST / FOCAL, 256.0];
/// Without its picture: the place in it may be off by this part of its size. At all places but these it has to be right.
const MOVED: f32 = 0.12;
const SHOWN: f32 = 0.85;
/// Two places of a picture whose colours differ by no more than this look alike. A grey pane and brown bricks differ by 28.
const ALIKE: f32 = 12.0;
/// Letters have another colour than their wall by more than this, and dirt has not.
const MARK: f32 = 28.0;
/// Two surfaces of a wall that are nearer to each other than this are one, in a window.
const COVERS: f32 = 0.5;
/// And nearer to each other than this two surfaces are in the same place.
const SAME: f32 = 0.02;

pub(super) struct Front {
    up: V3,
    /// It lies on nothing: it is in a hole.
    hole: bool,
    /// How much room there is before it.
    clear: f32,
    /// Places of it that are seen, also at its edges.
    places: Vec<V3>,
    /// What may come to cover them, and how far before each of them it is in the game.
    by: Vec<(usize, Vec<f32>)>,
    /// How far behind each of them the first of these is in the game.
    behind: Vec<Option<f32>>,
}

/// How far before a place each surface of a wall is, with the number of the place.
pub(super) type Heights = Arc<Vec<(u32, f32)>>;

/// How a level has the parts of a model, and on how many surfaces more than in the game each of them lies.
pub(super) struct Held {
    pub meshes: Vec<Option<Arc<Mesh>>>,
    pub more: Vec<u8>,
    pub levels: Vec<Option<(i32, i32)>>,
    /// It is not there, for it would stand in the air before its wall.
    pub afloat: Vec<bool>,
}

impl std::ops::Deref for Held {
    type Target = [Option<Arc<Mesh>>];
    fn deref(&self) -> &Self::Target {
        &self.meshes
    }
}

fn less(a: V3, b: V3) -> V3 {
    std::array::from_fn(|i| a[i] - b[i])
}
fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
fn corners(m: &Mesh) -> impl Iterator<Item = [V3; 3]> + '_ {
    m.triangles.iter().map(|t| t.map(|i| m.points[i as usize].position))
}

/// How far before a place the surfaces are that face the same way; less than nothing: behind it.
fn before(m: &Mesh, place: V3, up: V3) -> impl Iterator<Item = f32> + '_ {
    corners(m).filter_map(move |t| {
        let n = cross(less(t[1], t[0]), less(t[2], t[0]));
        let along = dot(n, up);
        if along < 0.2 * dot(n, n).sqrt() || along <= 0.0 { return None }
        let far = dot(n, less(t[0], place)) / along;
        let q = std::array::from_fn(|i| place[i] + up[i] * far);
        (0..3).all(|i| dot(cross(less(t[(i + 1) % 3], t[i]), less(q, t[i])), n) >= 0.0).then_some(far)
    })
}

/// Places all over a mesh and close to its corners and edges.
fn places(m: &Mesh) -> Vec<V3> {
    const AT: [[f32; 2]; 13] = [[0.02, 0.02], [0.96, 0.02], [0.02, 0.96], [0.49, 0.02], [0.02, 0.49], [0.49, 0.49], [0.25, 0.02], [0.02, 0.25], [0.74, 0.02], [0.02, 0.74], [0.33, 0.33], [0.2, 0.6], [0.6, 0.2]];
    corners(m).flat_map(|t| AT.map(|[u, v]| std::array::from_fn(|i| t[0][i] + (t[1][i] - t[0][i]) * u + (t[2][i] - t[0][i]) * v))).collect()
}

impl Front {
    pub fn lies_on(&self, is: impl Fn(usize) -> bool) -> bool {
        self.by.iter().any(|b| is(b.0))
    }

    /// How far `now`, which is what is left of the k-th in `by`, is before the places at most, but not farther than `most`: that is something else.
    fn over(&self, k: usize, now: &Mesh, most: f32) -> Option<f32> {
        self.places.iter().zip(&self.by[k].1).flat_map(|(p, open)| before(now, *p, self.up).filter(move |h| *h < (open / 2.0).min(most))).reduce(f32::max)
    }
}

/// What is found out once about the parts of a model.
pub(super) struct Known {
    pub fronts: Vec<Option<Front>>,
    /// The shorter side of each, as `sides` has it.
    pub wide: Vec<f32>,
    /// Its picture has clear places: a stain, or letters.
    pub stain: Vec<bool>,
    /// How large what is there of such a picture is, where it has another colour than the wall: letters.
    pub marks: Vec<f32>,
    /// The pictures of the walls on which windows are painted.
    pub small: HashMap<usize, law::Small>,
    pub skins: Vec<Option<Skin>>,
    pub heights: Mutex<HashMap<(usize, usize, (i32, i32)), Heights>>,
}

impl Known {
    pub fn new(s: &Source) -> Known {
        Known { fronts: fronts(s), wide: s.parts.par_iter().map(|p| if p.crown.is_some() { 0.0 } else { sides(&p.mesh, p.area)[1] }).collect(), stain: vec![false; s.parts.len()], marks: vec![0.0; s.parts.len()], small: HashMap::new(), skins: vec![], heights: Mutex::default() }
    }

    pub fn with(mut self, s: &Source, pictures: &Pictures) -> Known {
        self.small = s.parts.iter().filter_map(|p| Some(s.parts[copy_of(p)?].mesh.texture)).collect::<BTreeSet<_>>().into_iter().map(|n| (n, law::Small::new(&pictures.at(n)))).collect();
        self.stain = s.parts.iter().map(|p| p.crown.is_none() && pictures.at(p.mesh.texture).alpha != Alpha::Opaque).collect();
        self.marks = s.parts.par_iter().enumerate().map(|(n, p)| {
            let Some(front) = self.fronts[n].as_ref().filter(|_| self.stain[n]) else { return 0.0 };
            let Some((own, there)) = shown(&p.mesh, &pictures.at(p.mesh.texture)) else { return 0.0 };
            let walls: Vec<V3> = front.by.iter().map(|b| &s.parts[b.0].mesh).filter_map(|m| Some(shown(m, &pictures.at(m.texture))?.0)).collect();
            let wall: V3 = std::array::from_fn(|k| walls.iter().map(|w| w[k]).sum::<f32>() / walls.len().max(1) as f32);
            if walls.is_empty() || (0..3).all(|k| (own[k] - wall[k]).abs() < MARK) { 0.0 } else { there }
        }).collect();
        self.skins = (0..s.parts.len()).into_par_iter().map(|n| if s.rock && self.stain[n] && self.fronts[n].is_none() { skin(s, n, &self.stain) } else { None }).collect();
        self
    }
}

impl Known {
    /// Whether one could read it from so far away: letters on a wall, and what looks as large and as different as they do.
    pub fn reads(&self, n: usize, far: f32) -> bool {
        self.marks[n] * (FOCAL / far).powi(2) * law::CONSOLE > law::UNSEEN
    }
}

/// The colour of what is there of a mesh's picture, and how large that is.
fn shown(m: &Mesh, p: &trial::Shown) -> Option<(V3, f32)> {
    const FINE: usize = 24;
    let (mut sum, mut there, mut all, mut area) = ([0.0; 3], 0.0, 0.0, 0.0);
    for t in &m.triangles {
        let [a, b, c] = t.map(|i| m.points[i as usize]);
        let n = cross(less(b.position, a.position), less(c.position, a.position));
        let size = dot(n, n).sqrt() / 2.0;
        area += size;
        for (i, j) in (0..FINE).flat_map(|i| (0..FINE - i).map(move |j| (i, j))) {
            let [s, t] = [i, j].map(|v| (v as f32 + 0.33) / FINE as f32);
            let [x, y] = [(0, p.image.width), (1, p.image.height)].map(|(k, n)| (((a.uv[k] + s * (b.uv[k] - a.uv[k]) + t * (c.uv[k] - a.uv[k])).rem_euclid(1.0) * n as f32) as usize).min(n as usize - 1));
            let dot = p.image.rgba[y * p.image.width as usize + x];
            all += size;
            if p.alpha == Alpha::Opaque || dot[3] >= 128 {
                there += size;
                (0..3).for_each(|k| sum[k] += size * f32::from(dot[k]));
            }
        }
    }
    (there > 0.0).then(|| (sum.map(|v| v / there), area * there / all))
}

/// What lies on something round, as sand on a rock: it faces every way and so has no front, but at each of its places something is close behind it.
/// Only of rocks. The crust along the foot of a house is one too, 11 wide, and laid anew it once hung down over the stones.
pub(super) struct Skin {
    /// A place, which way it faces there, and how far behind it the surface is.
    places: Vec<(V3, V3, f32)>,
    /// The parts on which it lies.
    by: Vec<usize>,
}

/// How far behind a skin the surface is at most, at three of four of so many places.
const UNDER: f32 = 24.0;
const PLACES: usize = 96;
/// So much of a skin may stand farther from what is under it than a stain may.
pub(super) const LOOSE: f32 = 0.12;
/// And no side of its triangles may become so many times longer.
const STRETCHED: f32 = 1.5;

fn skin(s: &Source, n: usize, stain: &[bool]) -> Option<Skin> {
    let m = &s.parts[n].mesh;
    let step = m.triangles.len().div_ceil(PLACES).max(1);
    let at: Vec<(V3, V3)> = corners(m).step_by(step).filter_map(|t| {
        let up = cross(less(t[1], t[0]), less(t[2], t[0]));
        let long = dot(up, up).sqrt();
        (long > 1e-3).then(|| (std::array::from_fn(|k| (t[0][k] + t[1][k] + t[2][k]) / 3.0), up.map(|v| v / long)))
    }).collect();
    let (low, high) = bounds(m.points.iter().map(|p| &p.position))?;
    let near: Vec<usize> = (0..s.parts.len()).filter(|&i| i != n && !stain[i] && s.parts[i].crown.is_none() && copy_of(&s.parts[i]).is_none())
        .filter(|&i| bounds(s.parts[i].mesh.points.iter().map(|p| &p.position)).is_some_and(|(l, h)| (0..3).all(|k| l[k] <= high[k] + UNDER && h[k] >= low[k] - UNDER))).collect();
    let mut by = BTreeSet::new();
    let places: Vec<(V3, V3, f32)> = at.iter().filter_map(|&(p, up)| {
        let (h, i) = near.iter().flat_map(|&i| before(&s.parts[i].mesh, p, up).map(move |h| (h, i))).filter(|h| h.0 < 1.0 && h.0 > -UNDER).max_by(|a, b| a.0.total_cmp(&b.0))?;
        by.insert(i);
        Some((p, up, -h))
    }).collect();
    (at.len() >= 4 && places.len() * 4 >= at.len() * 3).then(|| Skin { places, by: by.into_iter().collect() })
}

impl Skin {
    /// The skin as it lies on what is there now, `near.0` before it, looked for within `near.1`; nothing if too much of it still has nothing under it.
    pub fn laid(&self, own: &Mesh, near: (f32, f32), now: &[Option<Arc<Mesh>>]) -> Option<Mesh> {
        let walls: Vec<&Mesh> = self.by.iter().filter_map(|&i| now[i].as_deref()).collect();
        let close = |p: V3, up: V3| walls.iter().flat_map(|m| before(m, p, up)).filter(|h| h.abs() <= near.1).min_by(|a, b| a.abs().total_cmp(&b.abs()));
        let mut m = own.clone();
        for q in &mut m.points {
            let long = dot(q.normal, q.normal).sqrt();
            let Some((up, h)) = (long > 0.1).then(|| q.normal.map(|v| v / long)).and_then(|up| Some((up, close(q.position, up)?))) else { continue };
            q.position = std::array::from_fn(|k| q.position[k] + up[k] * (h + near.0));
        }
        // Laid here before one surface and there before another it would be drawn out like dough.
        let side = |m: &Mesh, a: u32, b: u32| { let d = less(m.points[a as usize].position, m.points[b as usize].position); dot(d, d).sqrt() };
        let drawn = m.triangles.iter().flat_map(|t| [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])]).any(|(a, b)| side(&m, a, b) > STRETCHED * side(own, a, b) + AFLOAT);
        (!drawn && self.off(&m, near.1, now) <= LOOSE).then_some(m)
    }

    /// How much of it is farther from what is under it than a stain may be, or has nothing there; of what is still there itself. Where the surface has come
    /// before it by no more than `reach` it is hidden, and nothing stands in the air.
    pub fn off(&self, own: &Mesh, reach: f32, now: &[Option<Arc<Mesh>>]) -> f32 {
        let (mut all, mut far) = (0, 0);
        for &(p, up, was) in &self.places {
            let Some(h) = before(own, p, up).min_by(|a, b| a.abs().total_cmp(&b.abs())) else { continue };
            all += 1;
            let under = self.by.iter().filter_map(|&i| now[i].as_deref()).flat_map(|m| before(m, p, up)).filter(|u| *u <= h + reach).reduce(f32::max);
            far += usize::from(under.is_none_or(|u| h - u - was > AFLOAT));
        }
        far as f32 / all.max(1) as f32
    }
}

/// A part whose `leaves` are this and more is the copy of a window that is painted on the part of that number. (It has no crown, and then nobody counts
/// its leaves.)
const COPIES: usize = 1 << 40;

pub(super) fn copy_of(p: &Part) -> Option<usize> {
    p.leaves.checked_sub(COPIES)
}

/// Many a window is only painted: wall and window are one mesh with one picture, and when that has fewer corners the wall slides over the window. To keep
/// all edges of the picture costs twice the triangles of a house. So each such window is there once more by itself, and lies on its wall like a sign where
/// that shows something else. What may be one is all that has a place of its own in the picture: whether it is seen, its wall says (`shows`).
pub(super) fn copy_windows(s: &mut Source) {
    let found: Vec<Part> = s.parts.par_iter().enumerate().filter(|(_, p)| p.wall && p.crown.is_none()).flat_map_iter(|(n, p)| {
        painted(&p.mesh).into_iter().filter(|m| m.triangles.len() <= PANE && rest::facing(m).is_some()).filter_map(|mesh| {
            let (middle, radius, long) = extent(&mesh)?;
            Some(Part { wall: false, crown: None, leaves: COPIES + n, own: p.own, middle, radius, long, area: area(&mesh), gone: false, levels: Mutex::default(), mesh })
        }).collect::<Vec<_>>()
    }).collect();
    if found.is_empty() { return }
    s.parts.extend(found);
    let none = Mesh::default();
    s.rests = rest::rests(&s.parts.iter().map(|p| if p.crown.is_some() { &none } else { &p.mesh }).collect::<Vec<_>>());
}

/// Whether a wall still shows a window where it was: at nearly all places of it that one sees in the game (`whole`) the foremost surface has the same colour,
/// or without its picture `small` the same place in that. What counts is at most `reach` before or behind it, and before it not half as far as what is there in the game too. (The nearest one
/// would not do: many a house has two surfaces almost in one place, and the window itself may still be there when the other one has slid over it.)
pub(super) fn shows(wall: &Mesh, whole: &Mesh, window: &Mesh, reach: f32, small: Option<&law::Small>) -> bool {
    let (Some(up), Some((low, high))) = (rest::facing(window), bounds(window.points.iter().map(|p| &p.position))) else { return true };
    let uv = window.points.iter().fold([[f32::MAX; 2], [f32::MIN; 2]], |b, p| [std::array::from_fn(|k| b[0][k].min(p.uv[k])), std::array::from_fn(|k| b[1][k].max(p.uv[k]))]);
    let may = [0, 1].map(|k| (uv[1][k] - uv[0][k]) * MOVED);
    // Only what is beside the window, seen along the way it faces, can be before or behind it.
    let beside = |wall: &Mesh, reach: f32| -> Vec<[Point; 3]> {
        wall.triangles.iter().map(|t| t.map(|i| wall.points[i as usize]))
            .filter(|q| (0..3).all(|k| { let r = reach * up[k].abs() + 1.0; q.iter().any(|p| p.position[k] >= low[k] - r) && q.iter().any(|p| p.position[k] <= high[k] + r) })).collect()
    };
    let (whole, wall) = (beside(whole, 2.0 * reach), beside(wall, reach));
    let same = |now: [f32; 2], was: [f32; 2]| match small {
        Some(p) => (0..2).all(|k| (now[k] - was[k]).abs() <= may[k]) || match [now, was].map(|uv| p.at(uv, 2)) {
            [Some(a), Some(b)] => (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f32>() <= 3.0 * ALIKE * ALIKE,
            [a, b] => a.is_none() == b.is_none(),
        },
        None => (0..2).all(|k| (now[k] - was[k]).abs() <= may[k]),
    };
    let surfaces = |of: &[[Point; 3]], place: V3| -> Vec<(f32, [f32; 2])> {
        of.iter().filter_map(|q| {
            let p = q.map(|p| p.position);
            let n = cross(less(p[1], p[0]), less(p[2], p[0]));
            let along = dot(n, up);
            if along < 0.2 * dot(n, n).sqrt() || along <= 0.0 { return None }
            let far = dot(n, less(p[0], place)) / along;
            let x: V3 = std::array::from_fn(|i| place[i] + up[i] * far);
            let w = [0, 1, 2].map(|i| dot(cross(less(p[(i + 2) % 3], p[(i + 1) % 3]), less(x, p[(i + 1) % 3])), n) / dot(n, n));
            w.iter().all(|w| *w >= -1e-4).then(|| (far, std::array::from_fn(|k| (0..3).map(|i| w[i] * q[i].uv[k]).sum())))
        }).collect()
    };
    // Whether the first of these shows that place of the picture; of two in the same place it is enough if one does.
    let foremost = |of: &[(f32, [f32; 2])], from: f32, to: f32, uv: [f32; 2]| {
        let within = || of.iter().filter(|s| s.0 >= from && s.0 < to);
        let first = within().map(|s| s.0).fold(f32::MIN, f32::max);
        within().any(|s| s.0 >= first - SAME && same(s.1, uv))
    };
    let (mut all, mut there) = (0, 0);
    for t in &window.triangles {
        let q = t.map(|i| window.points[i as usize]);
        for [u, v] in (0..6).flat_map(|i| (0..6 - i).map(move |j| [(i as f32 + 1.0 / 3.0) / 6.0, (j as f32 + 1.0 / 3.0) / 6.0])) {
            let place = std::array::from_fn(|k| q[0].position[k] + (q[1].position[k] - q[0].position[k]) * u + (q[2].position[k] - q[0].position[k]) * v);
            let uv: [f32; 2] = std::array::from_fn(|k| q[0].uv[k] + (q[1].uv[k] - q[0].uv[k]) * u + (q[2].uv[k] - q[0].uv[k]) * v);
            // As close behind something nobody sees it, and be it by a hair.
            let its = surfaces(&whole, place);
            let room = its.iter().map(|s| s.0).filter(|h| *h >= COVERS).fold(f32::MAX, f32::min);
            if room < REACH || !foremost(&its, -COVERS, COVERS, uv) { continue }
            all += 1;
            there += usize::from(foremost(&surfaces(&wall, place), -reach, reach.min(room / 2.0), uv));
        }
    }
    there as f32 >= SHOWN * all as f32
}

/// The same for a level of the wall, once for all makes that have it.
pub(super) fn shows_at(s: &Source, known: &Known, window: usize, wall: usize, key: (i32, i32)) -> bool {
    let at = (window, usize::MAX, key);
    if let Some(v) = s.over.lock().unwrap().get(&at) { return v.is_some() }
    let v = shows(&s.parts[wall].level(key), &s.parts[wall].mesh, &s.parts[window].mesh, 2.0 * 2f32.powf(key.0 as f32 / 2.0) + SKIN, known.small.get(&s.parts[wall].mesh.texture));
    s.over.lock().unwrap().insert(at, v.then_some(0.0));
    v
}

/// The shorter side of the largest of these parts that a level does not have, or of a window that its wall does not show. Nobody misses a stain that has no
/// wall there.
pub(super) fn gone(s: &Source, about: &Known, parts: &[usize], now: &Held) -> f32 {
    parts.iter().filter(|&&n| now[n].is_none() && !(now.afloat[n] && about.stain[n])).filter(|&&n| copy_of(&s.parts[n]).is_none_or(|w| now.levels[w].is_none_or(|key| !shows_at(s, about, n, w, key)))).map(|&n| about.wide[n]).fold(0.0, f32::max)
}

/// Those of these triangles that face as the largest of them does. A pane often hangs together with the narrow sides of the hole in which it is, and with
/// them it would face no way at all.
fn ahead(m: &Mesh, triangles: Vec<[u32; 3]>) -> Vec<[u32; 3]> {
    let up = |t: &[u32; 3]| { let p = t.map(|i| m.points[i as usize].position); cross(less(p[1], p[0]), less(p[2], p[0])) };
    let long = |n: V3| dot(n, n).sqrt();
    let Some(most) = triangles.iter().map(up).max_by(|a, b| long(*a).total_cmp(&long(*b))) else { return triangles };
    triangles.into_iter().filter(|t| { let n = up(t); dot(n, most) >= 0.9 * long(n) * long(most) }).collect()
}

/// The pieces of a wall that hang together in space and in the picture, if they are as large as a window.
fn painted(m: &Mesh) -> Vec<Mesh> {
    let key = |i: u32| { let p = &m.points[i as usize]; [p.position[0], p.position[1], p.position[2], p.uv[0], p.uv[1]].map(|v| (v + 0.0).to_bits()) };
    fn root(above: &mut [usize], mut i: usize) -> usize {
        while above[i] != i { (above[i], i) = (above[above[i]], above[i]) }
        i
    }
    let mut above: Vec<usize> = (0..m.triangles.len()).collect();
    let mut first: HashMap<[u32; 5], usize> = HashMap::new();
    for (n, t) in m.triangles.iter().enumerate() {
        for i in t {
            let o = *first.entry(key(*i)).or_insert(n);
            let (a, b) = (root(&mut above, n), root(&mut above, o));
            above[a.max(b)] = a.min(b);
        }
    }
    let mut of: BTreeMap<usize, Vec<[u32; 3]>> = BTreeMap::new();
    for n in 0..m.triangles.len() { of.entry(root(&mut above, n)).or_default().push(m.triangles[n]) }
    of.into_values().map(|triangles| ahead(m, triangles)).map(|triangles| {
        let points: Vec<Point> = triangles.iter().flatten().map(|&i| m.points[i as usize]).collect();
        Mesh { texture: m.texture, triangles: (0..triangles.len() as u32).map(|i| [3 * i, 3 * i + 1, 3 * i + 2]).collect(), points }
    }).filter(|one| (PAINTED[0]..=PAINTED[1]).contains(&sides(one, area(one))[1])).collect()
}

/// Of all parts that are flat and lie on something, or have a wall around them.
pub(super) fn fronts(s: &Source) -> Vec<Option<Front>> {
    let boxes: Vec<_> = s.parts.iter().map(|p| bounds(p.mesh.points.iter().map(|q| &q.position)).filter(|_| p.crown.is_none())).collect();
    s.parts.par_iter().enumerate().map(|(i, p)| {
        let (low, high) = boxes[i].filter(|_| s.rests[i].is_some() || p.mesh.triangles.len() <= PANE)?;
        let up = rest::facing(&p.mesh)?;
        // `inside`: it is in the box of the other one.
        let around = |j: usize, inside: bool| boxes[j].is_some_and(|(l, h)| (0..3).all(|k| if inside { l[k] <= low[k] + REACH && high[k] <= h[k] + REACH } else { l[k] <= high[k] + REACH && low[k] <= h[k] + REACH }));
        let by: Vec<usize> = match &s.rests[i] {
            Some(r) => r.by.iter().map(|b| b.0).collect(),
            None => (0..s.parts.len()).filter(|&j| j != i && s.parts[j].area > LARGER * p.area && around(j, true)).collect(),
        };
        if by.is_empty() { return None }
        let near: Vec<usize> = (0..s.parts.len()).filter(|&j| j != i && around(j, false)).collect();
        let (mut seen, mut open, mut clear, mut behind) = (vec![], vec![vec![]; by.len()], f32::MAX, vec![]);
        for place in places(&p.mesh).into_iter().step_by(p.mesh.triangles.len().div_ceil(PANE)) {
            let first = |j: usize| before(&s.parts[j].mesh, place, up).filter(|h| *h >= LEVEL).fold(f32::MAX, f32::min);
            let room = near.iter().map(|&j| first(j)).fold(f32::MAX, f32::min);
            if room < REACH { continue }
            clear = clear.min(room);
            seen.push(place);
            behind.push(by.iter().flat_map(|&j| before(&s.parts[j].mesh, place, up)).filter(|h| *h < LEVEL).reduce(f32::max).map(|h| -h));
            open.iter_mut().zip(&by).for_each(|(o, &j)| o.push(first(j)));
        }
        (!seen.is_empty()).then(|| Front { up, hole: s.rests[i].is_none(), clear, places: seen, by: by.into_iter().zip(open).collect(), behind })
    }).collect()
}

/// How far each part comes forward, and which way: `gap` before what is under it or around it as this level has it. A wall is no farther before a pane than
/// `most`. And on how many surfaces more it lies then.
pub(super) fn forward(s: &Source, fronts: &[Option<Front>], (gap, most): (f32, f32), levels: &[Option<(i32, i32)>]) -> (Vec<Option<(V3, f32)>>, Vec<u8>) {
    // The same wall is asked for many times.
    let known = |i: usize, k: usize, of: usize, what: &dyn Fn(&Mesh) -> Option<f32>| -> Option<f32> {
        let key = (i, k, levels[of]?);
        if let Some(&v) = s.over.lock().unwrap().get(&key) { return v }
        let v = what(&s.parts[of].level(key.2));
        *s.over.lock().unwrap().entry(key).or_insert(v)
    };
    let edge = |i: usize, k: usize| {
        let f = fronts[i].as_ref()?;
        known(i, (k + 1) << 16 | (most as usize).min(0xffff), f.by[k].0, &|m| f.over(k, m, most))
    };
    let mut out = rest::forward(&s.rests, |i| if levels[i].is_some() && s.rests[i].is_some() { gap } else { 0.0 }, |i, k| {
        let r = s.rests[i].as_ref()?;
        known(i, k, r.by[k].0, &|m| r.over(k, m)).filter(|h| *h < most).into_iter().chain(edge(i, k)).reduce(f32::max)
    });
    let mut more = vec![0; out.len()];
    // The largest first: a small pane may be in one that comes forward itself.
    let mut holes: Vec<usize> = (0..fronts.len()).filter(|&i| levels[i].is_some() && fronts[i].as_ref().is_some_and(|f| f.hole)).collect();
    holes.sort_by(|&a, &b| s.parts[b].area.total_cmp(&s.parts[a].area).then(a.cmp(&b)));
    for &i in &holes {
        let f = fronts[i].as_ref().expect("filtered");
        let gap = gap.min(f.clear / 2.0);
        for (k, wall) in f.by.iter().map(|b| b.0).enumerate() {
            let Some(way) = edge(i, k).map(|h| h + out[wall] + gap).filter(|w| *w > 0.0) else { continue };
            let on = more[wall] + 1;
            (out[i], more[i]) = (out[i].max(way), more[i].max(on));
        }
    }
    // And what lies on such a pane goes with it.
    for i in 0..out.len() {
        let Some(r) = s.rests[i].as_ref().filter(|_| levels[i].is_some()) else { continue };
        for (k, b) in r.by.iter().enumerate() {
            if more[b.0] == 0 || fronts[b.0].as_ref().is_none_or(|f| !f.hole) { continue }
            let Some(h) = known(i, k, b.0, &|m| r.over(k, m)).filter(|h| *h < most) else { continue };
            let (way, on) = (h + out[b.0] + gap, more[b.0]);
            (out[i], more[i]) = (out[i].max(way), more[i].max(on));
        }
    }
    let ways = out.into_iter().enumerate().map(|(i, by)| {
        let up = s.rests[i].as_ref().map(|r| r.up).or(fronts[i].as_ref().map(|f| f.up))?;
        (by > 0.0).then_some((up, by))
    }).collect();
    (ways, more)
}

/// How much farther from its wall each part stands than in the game, at three of four of its places. `ways`: how far each has come forward.
pub(super) fn off(s: &Source, known: &Known, ways: &[Option<(V3, f32)>], levels: &[Option<(i32, i32)>]) -> Vec<f32> {
    let way = |i: usize| ways[i].map_or(0.0, |w| w.1);
    let heights = |i: usize, k: usize, f: &Front| -> Option<Heights> {
        let of = f.by[k].0;
        let key = (i, k, levels[of]?);
        if let Some(h) = known.heights.lock().unwrap().get(&key) { return Some(h.clone()) }
        let wall = s.parts[of].level(key.2);
        let made: Heights = Arc::new(f.places.iter().enumerate().flat_map(|(n, p)| before(&wall, *p, f.up).map(move |h| (n as u32, h))).collect());
        Some(known.heights.lock().unwrap().entry(key).or_insert(made).clone())
    };
    known.fronts.iter().enumerate().map(|(i, f)| {
        let Some(f) = f.as_ref().filter(|_| levels[i].is_some()) else { return 0.0 };
        let own = way(i);
        let mut under: Vec<Option<f32>> = vec![None; f.places.len()];
        for k in 0..f.by.len() {
            let Some(h) = heights(i, k, f) else { continue };
            let more = way(f.by[k].0);
            for &(n, h) in h.iter().filter(|h| h.1 + more < own + 1.0) {
                let u = &mut under[n as usize];
                *u = Some(u.map_or(h + more, |u| u.max(h + more)));
            }
        }
        let mut off: Vec<f32> = under.iter().zip(&f.behind).map(|(now, was)| match (now, was) {
            (Some(h), Some(was)) => own - h - was,
            // In a hole: before what closes it now, or where it always was.
            (Some(h), None) => (own - h).min(own),
            (None, None) => own,
            (None, Some(_)) => f32::MAX,
        }).collect();
        off.sort_by(f32::total_cmp);
        off[(off.len() * 3 / 4).min(off.len() - 1)]
    }).collect()
}

/// A part laid on its walls as they are now, `gap` before them: each of its corners comes as far forward as the wall is there, and all of it as far as
/// is needed where the wall is higher between them. With it, how much farther from them it is than in the game, as `off` says it.
/// `now`: the mesh of a wall and how far it has come forward itself.
pub(super) fn laid(f: &Front, own: &Mesh, (gap, most): (f32, f32), now: &dyn Fn(usize) -> Option<(Arc<Mesh>, f32)>) -> Option<(Mesh, f32)> {
    let walls: Vec<(Arc<Mesh>, f32, usize)> = f.by.iter().enumerate().filter_map(|(k, b)| now(b.0).map(|(m, way)| (m, way, k))).collect();
    let height = |p: V3, room: &dyn Fn(usize) -> f32| walls.iter().flat_map(|(m, way, k)| {
        let room = room(*k).min(most);
        before(m, p, f.up).filter(move |h| *h < room).map(move |h| h + way)
    }).reduce(f32::max);
    let least: Vec<f32> = f.by.iter().map(|b| b.1.iter().copied().fold(f32::MAX, f32::min) / 2.0).collect();
    let (low, high) = bounds(own.points.iter().map(|p| &p.position))?;
    let mut m = own.clone();
    // Not at the very edge: the wall may end there. A corner that has none under it comes as far as the farthest of the others.
    let at: Vec<Option<f32>> = m.points.iter().map(|q| height(std::array::from_fn(|k| q.position[k] + ((low[k] + high[k]) / 2.0 - q.position[k]) * 0.02), &|k| least[k])).collect();
    let most = at.iter().flatten().copied().reduce(f32::max)?;
    for (q, h) in m.points.iter_mut().zip(at) {
        q.position = std::array::from_fn(|k| q.position[k] + f.up[k] * h.unwrap_or(most));
    }
    let both: Vec<(Option<f32>, Option<f32>)> = f.places.iter().enumerate().map(|(n, p)| (before(&m, *p, f.up).reduce(f32::max), height(*p, &|k| f.by[k].1[n] / 2.0))).collect();
    let more = both.iter().filter_map(|b| Some(b.1? - b.0?)).reduce(f32::max)? + gap;
    m.points.iter_mut().for_each(|q| q.position = std::array::from_fn(|k| q.position[k] + f.up[k] * more));
    let mut off: Vec<f32> = both.iter().zip(&f.behind).filter_map(|((own, under), was)| Some(match (under, was) {
        (Some(h), was) => (*own)? + more - h - was.unwrap_or(0.0),
        (None, None) => (*own)?.abs() + more,
        (None, Some(_)) => f32::MAX,
    })).collect();
    off.sort_by(f32::total_cmp);
    let far = *off.get((off.len() * 3 / 4).min(off.len().checked_sub(1)?))?;
    Some((m, far))
}

/// How much farther from its walls each part of a level stands than in the game, by the finished meshes alone.
#[cfg(test)]
pub(super) fn stands(known: &Known, now: &Held) -> Vec<Option<f32>> {
    known.fronts.iter().enumerate().map(|(i, f)| {
        let (f, own) = (f.as_ref()?, now[i].as_ref()?);
        let mut off: Vec<f32> = f.places.iter().zip(&f.behind).filter_map(|(p, was)| {
            let own = before(own, *p, f.up).reduce(f32::max)?;
            let under = f.by.iter().filter_map(|b| now[b.0].as_ref()).flat_map(|m| before(m, *p, f.up)).filter(|h| *h < own + 1.0).reduce(f32::max);
            Some(match (under, was) { (Some(h), was) => own - h - was.unwrap_or(0.0), (None, None) => own.abs(), _ => f32::MAX })
        }).collect();
        off.sort_by(f32::total_cmp);
        off.get(off.len() * 3 / 4).copied()
    }).collect()
}

/// What share of the places of each part that one sees in the game is behind a wall of the same level. Nothing for a part that has no wall or is not there.
#[cfg(test)]
pub(super) fn covered(fronts: &[Option<Front>], now: &[Option<Arc<Mesh>>], most: f32) -> Vec<Option<f32>> {
    fronts.iter().enumerate().map(|(i, f)| {
        let (f, own) = (f.as_ref()?, now[i].as_ref()?);
        let (mut all, mut hidden) = (0, 0);
        for (n, p) in f.places.iter().enumerate() {
            let Some(way) = before(own, *p, f.up).reduce(f32::max) else { continue };
            all += 1;
            hidden += usize::from(f.by.iter().any(|(j, open)| now[*j].as_ref().is_some_and(|m| before(m, *p, f.up).any(|h| h > way - LEVEL && h < (open[n] / 2.0).min(most)))));
        }
        Some(hidden as f32 / all.max(1) as f32)
    }).collect()
}
