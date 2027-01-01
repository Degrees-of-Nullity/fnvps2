//! What people have built, and the large rocks, keep their finer level until the coarser one takes its place without being seen. The rings say how coarse
//! something may be, and that is not the same: a tower whose tank loses its edge keeps the law and still changes before one's eyes. Only where a place has
//! room for it: nothing else becomes coarser for that, and what is over its budget stays as it is.

use super::give::{Given, Listed, Named};
use super::law::{Court, Eye, Look, CONSOLE, SIDES};
use super::tight::Key;
use super::*;

/// What each triangle has to be worth for it, in dots of the picture: of what people have built, and of a rock.
const WORTH: [f32; 2] = [1.4, 6.0];
/// What is farther than this is merged.
const FAR: f32 = 2.0 * CELL;
/// Where there is not room for all of them the finer levels end nearer by, each time by a tenth: first those of the rocks, the farthest of which goes first,
/// and then those of what people have built.
const BACK: u8 = 12;
/// What comes after this adds to a list again: a place may become as heavy by it as this part of its budget.
const SPARE: f32 = 0.96;

/// What one sees when one level takes the place of the one before it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Change {
    /// Model, shape, and the coarser of the two levels.
    pub of: Key,
    /// Where its ring begins, and the dots that are others there, from the worst side.
    pub from: f32,
    pub dots: f32,
    /// From where on they are no more than asked for.
    pub calm: f32,
    /// Triangles of the finer one and of this.
    pub triangles: [u32; 2],
}

/// What came of it.
#[derive(Debug, Default, Clone, Copy)]
pub struct Said {
    /// Levels that stay longer than their ring, and places that draw some of them.
    pub levels: usize,
    pub places: usize,
    /// Places where not all of them stay as long as they should.
    pub nearer: usize,
    /// Shapes that are finer now, in all places.
    pub finer: usize,
}

impl Given<'_> {
    /// Of every level of what people have built and of the rocks that these lists draw, how much of the picture changes where it begins, and from where on that is at most
    /// `dots`.
    pub fn changes(&self, lists: &[Listed], dots: f32) -> Vec<Change> {
        let s = &self.s;
        let court = Court::new(&s.pictures, &self.day);
        let used: HashSet<Key> = lists.iter().flat_map(|l| &l.uses).filter(|u| u.level != CARDS && u.level > 0).filter_map(|u| Some((s.things[*self.place_of.get(&u.id)? as usize].model, u.shape, u.level))).collect();
        let stays = |m: &Model| m.of.is_some() && !m.carried && !m.plant && !m.road;
        // (A level that is drawn may take the place of one that no place draws.)
        let all: BTreeSet<Key> = used.into_iter().filter(|k| stays(&s.models[k.0 as usize])).flat_map(|k| (1..=k.2).map(move |l| (k.0, k.1, l))).collect();
        all.into_par_iter().filter_map(|(m, k, l)| {
            let shape = &s.models[m as usize].shapes[k as usize];
            let (fine, coarse) = (&shape.levels[l as usize - 1], &shape.levels[l as usize]);
            let moulds = [fine, coarse].map(|l| court.moulds(l));
            let at = |far: f32| (0..SIDES).map(|side| {
                let eye = Eye::new(&shape.low, &shape.high, side, far);
                let [a, b]: [Look; 2] = [0, 1].map(|i| court.look(&eye, &moulds[i]));
                law::exchanged(&a, &b) as f32 * CONSOLE
            }).fold(0.0, f32::max);
            // (Nothing that is smaller than that can change more.)
            let from = coarse.from.max(law::NEAREST);
            let first = if (length(shape.low, shape.high) * FOCAL / from).powi(2) < dots { 0.0 } else { at(from) };
            if first <= dots { return None }
            // Dots become fewer with the square of the distance at least, and what is small goes before that.
            let (mut low, mut high) = (from, (from * (first / dots).sqrt()).min(FAR));
            for _ in 0..3 {
                let half = (low * high).sqrt();
                if at(half) > dots { low = half } else { high = half }
            }
            Some(Change { of: (m, k, l), from, dots: first, calm: high, triangles: [fine, coarse].map(|l| l.corners.len() as u32 / 3) })
        }).collect()
    }

    /// Gives the lists that have room for it the finer levels of what changes so that one sees it. No look becomes heavier than `budget` by it.
    pub fn stay(&self, lists: &mut [Listed], budget: f32, dots: f32) -> Said {
        let worth = |c: &Change| WORTH[usize::from(self.s.models[c.of.0 as usize].rock)];
        let calm: HashMap<Key, f32> = self.changes(lists, dots).into_iter().filter(|c| c.dots >= worth(c) * c.triangles[0].saturating_sub(c.triangles[1]) as f32).map(|c| (c.of, c.calm)).collect();
        let each: Vec<Option<(bool, usize)>> = lists.par_iter_mut().map(|l| { let (new, nearer, finer) = self.s.stays(l, &|t| self.id_of(t), &calm, budget)?; *l = new; Some((nearer, finer)) }).collect();
        let each = each.iter().flatten();
        Said { levels: calm.len(), places: each.clone().count(), nearer: each.clone().filter(|e| e.0).count(), finer: each.map(|e| e.1).sum() }
    }
}

impl Shared<'_> {
    /// The list of a place with them, whether some of them end nearer by than they should, and how many shapes are finer. Nothing where there are none, or no room.
    /// `id`: the number that the lists have for a thing.
    fn stays(&self, l: &Listed, id: &dyn Fn(u32) -> u32, calm: &HashMap<Key, f32>, budget: f32) -> Option<(Listed, bool, usize)> {
        let most = SPARE * budget;
        if l.heavy[0] as f32 > most { return None }
        let spot = spot_of(l.square);
        let mut may = self.may(&spot);
        let seen: HashSet<(u32, u8)> = l.uses.iter().map(|u| (u.id, u.shape)).collect();
        let named: Vec<bool> = may.iter().map(|m| seen.contains(&(id(m.thing), m.shape))).collect();
        // `backs`: how many tenths nearer by the finer levels end, of rocks and of what is built.
        let level = |m: &May, named: bool, backs: [u8; 2]| {
            let back = PULL.powi(backs[usize::from(!self.models[m.model as usize].rock)].into());
            let mut level = self.level_of(m, l.pull);
            while named && level != CARDS && level > 0 && calm.get(&(m.model, m.shape, level)).is_some_and(|c| m.near / m.scale < c * back) { level -= 1 }
            level
        };
        let finer = |may: &[May], backs: [u8; 2]| may.iter().zip(&named).filter(|(m, n)| level(m, **n, backs) < self.level_of(m, l.pull)).count();
        if finer(&may, [0; 2]) == 0 { return None }
        let (eyes, ways) = (self.eyes(&spot, 5), ways());
        let ground = self.patches(&spot, GROUND_PIXELS);
        // The first of these with which the place has room for it.
        let all: Vec<[u8; 2]> = (0..=BACK).map(|b| [b, 0]).chain((1..=BACK).map(|b| [BACK, b])).collect();
        let (mut best, mut low, mut high, mut at) = (None, 0, all.len(), 0);
        while low < high {
            let levels: Vec<u8> = may.iter().zip(&named).map(|(m, n)| level(m, *n, all[at])).collect();
            may.iter_mut().zip(levels).for_each(|(m, l)| m.level = l);
            self.follow(&mut may);
            let scene = self.scene(&may, &ground, &eyes, &ways);
            let heavy = scene.sums.iter().max().copied().unwrap_or_default();
            if heavy[0] as f32 <= most {
                let uses = may.iter().zip(&scene.masks).filter(|m| *m.1 != 0).map(|(m, &mask)| Named { id: id(m.thing), shape: m.shape, level: m.level, mask }).collect();
                let ground = ground.iter().zip(&scene.masks[may.len()..]).filter(|g| *g.1 != 0).map(|g| (g.0 .0, g.0 .1, g.0 .2 as u8)).collect();
                best = Some((Listed { square: l.square, heavy, pixels: l.pixels, pull: l.pull, uses, ground }, at > 0, finer(&may, all[at])));
                high = at;
            } else {
                low = at + 1;
            }
            at = (low + high) / 2;
        }
        best.filter(|b| b.2 > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pieces::shared::tests::{block, pictures, source};

    /// A house and a rock with a fine and a coarse level each, so far behind the place.
    fn town<'a>(world: &'a World, house: f32, rock: f32) -> Shared<'a> {
        let p = pictures();
        let level = |side: f32, from: f32, n: usize| {
            // As many triangles as are asked for, in blocks beside and on each other, so that one sees something of each.
            let across = ((n / 12) as f32).sqrt().ceil() as usize;
            let wide = side / across as f32;
            let meshes: Vec<Coat> = (0..n / 12).map(|k| (Arc::new(source(vec![{ let [x, z] = [k % across, k / across].map(|v| v as f32 * wide); block([x, 0.0, z], [x + wide, side, z + wide]) }], &p).parts[0].mesh.clone()), model::Own::NONE, true, 0)).collect();
            Level { from, least: from * 0.5, ..super::level(&meshes, 1.0).unwrap() }
        };
        let model = |i: u32, side: f32, rock: bool| Model {
            low: [0.0; 3], high: [side; 3], rock, of: Some(i), ..Model::none()
        };
        let shape = |side: f32| Shape { levels: vec![level(side, 0.0, 1200), level(side, 1536.0, 240)], parts: vec![0], wall: 0, low: [0.0; 3], high: [side; 3] };
        let models = vec![Model { shapes: vec![shape(600.0)], ..model(0, 600.0, false) }, Model { shapes: vec![shape(300.0)], ..model(1, 300.0, true) }];
        let thing = |m: usize, id: u32, at: [f32; 3]| { let at = Transform { translation: at, ..Transform::IDENTITY }; let (low, high) = box_at(&at, models[m].low, models[m].high); Thing { model: m as u32, id, at, low, high, on: None, within: false } };
        let things = vec![thing(0, 7, [700.0, 512.0 + house, 0.0]), thing(1, 8, [-400.0, 512.0 + rock, 0.0])];
        Shared { world, models, things, cells: HashMap::from([((0, 0), 0..2)]), tiles: HashMap::new(), grounds: BTreeMap::new(), dims: HashMap::new(), pictures: p, sizes: vec![Sizes::default(); 3], ground_pictures: HashMap::new(), tight: RwLock::default(), floors: BTreeMap::from([((0, 0), vec![[1024.0, 384.0, 0.0]])]), climbed: BTreeMap::new(), any: BTreeMap::new(), loose: HashSet::new() }
    }

    /// What the lists of a place draw before and after, each with its heaviest look.
    type Seen = (Vec<(u32, u8)>, Option<Vec<(u32, u8)>>, u32, u32);

    fn look(house: f32, rock: f32, budget: f32, calm: &[(Key, f32)]) -> Seen {
        let world = World { name: String::new(), cells: BTreeMap::new(), models: vec!["house.nif".into(), "rock.nif".into()], lit: vec![], trees: HashMap::new(), grounds: HashMap::new() };
        let spot = Spot { low: [512.0, 0.0], high: [1024.0, 512.0] };
        let s = town(&world, house, rock);
        let id = |t: u32| s.things[t as usize].id;
        let list = s.list(&spot, &s.eyes(&spot, 5), 19_100.0, None).0;
        let uses = list.uses.iter().map(|u| Named { id: id(u.thing), shape: u.shape, level: u.level, mask: u.mask }).collect();
        let before = Listed { square: (1, 0), heavy: list.heavy, pixels: 0.0, pull: 0, uses, ground: vec![] };
        let after = s.stays(&before, &id, &calm.iter().copied().collect(), budget).map(|l| l.0);
        let levels = |l: &Listed| l.uses.iter().map(|u| (u.id, u.level)).collect::<Vec<_>>();
        (levels(&before), after.as_ref().map(levels), before.heavy[0], after.map_or(0, |l| l.heavy[0]))
    }

    const HOUSE: (Key, f32) = ((0, 0, 1), 3000.0);
    const ROCK: (Key, f32) = ((1, 0, 1), 3000.0);

    /// Law 57.21.
    #[test]
    fn a_house_keeps_its_finer_level_where_there_is_room() {
        let (house, rock, both) = ([HOUSE], [ROCK], [HOUSE, ROCK]);
        let of = |house: f32, budget: f32, calm: &[(Key, f32)]| look(house, 1200.0, budget, calm);
        let (before, after, was, is) = of(2000.0, 19_100.0, &house);
        assert_eq!((before, after), (vec![(7, 1), (8, 0)], Some(vec![(7, 0), (8, 0)])), "there is room for it");
        assert!(was < is, "the test shows nothing: {was} {is}");
        assert_eq!(of(2000.0, (is as f32 - 1.0) / SPARE, &house).1, None, "there is none");
        assert_eq!(of(2000.0, 100.0, &house).1, None, "what is over its budget stays as it is");
        assert_eq!(look(4000.0, 2000.0, 19_100.0, &rock).1, Some(vec![(7, 1), (8, 0)]), "a rock that one would see change stays as well");
        let of_both = |budget: f32| look(2000.0, 2000.0, budget, &both);
        assert_eq!(of_both(19_100.0).1, Some(vec![(7, 0), (8, 0)]), "there is room for both");
        assert_eq!(of_both((of_both(19_100.0).3 as f32 - 1.0) / SPARE).1, Some(vec![(7, 0), (8, 1)]), "where there is not, the rock goes first");
        assert_eq!(of(3100.0, 19_100.0, &house).1, None, "from there the coarser one comes unseen");
        assert_eq!(of(2000.0, 19_100.0, &[]).1, None, "and nothing changes where nothing would be seen");
    }
}
