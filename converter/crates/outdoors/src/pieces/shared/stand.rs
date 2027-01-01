//! Where somebody can be who looks. The places where people walk come from the game's own net for that, whose triangles are large: their middles lie
//! under the land here and there, or in a cliff. From there one sees what nobody ever sees, and a list would spend its triangles on it.

use super::*;
use crate::game::Item;

/// The player is this thick, and stops at what is solid between these heights over the floor (`runtime/core/player.h`).
const RADIUS: f32 = 18.0;
const STEP: f32 = 34.0;
const TALL: f32 = 124.0;
const EYE: f32 = 114.0;
/// The eye behind the player, over the floor.
const BEHIND: f32 = 185.0;

type Triangle = [[f32; 3]; 3];

/// Whether something solid is nearer to somebody on this floor than they are thick, at the heights where it stops them.
fn stops(t: &Triangle, floor: [f32; 3]) -> bool {
    let (low, high) = (floor[2] + STEP, floor[2] + TALL);
    if (0..2).any(|i| t.iter().all(|p| p[i] > floor[i] + RADIUS) || t.iter().all(|p| p[i] < floor[i] - RADIUS)) || t.iter().all(|p| p[2] < low) || t.iter().all(|p| p[2] > high) {
        return false;
    }
    // The part between these heights, from above.
    let mut part = t.to_vec();
    for (z, up) in [(low, 1.0), (high, -1.0)] {
        let over = |p: &[f32; 3]| (p[2] - z) * up;
        part = (0..part.len()).flat_map(|i| {
            let (a, b) = (part[i], part[(i + 1) % part.len()]);
            let (p, q) = (over(&a), over(&b));
            let cut = ((p < 0.0) != (q < 0.0)).then(|| std::array::from_fn(|k| a[k] + (b[k] - a[k]) * p / (p - q)));
            [(p >= 0.0).then_some(a), cut].into_iter().flatten().collect::<Vec<_>>()
        }).collect();
    }
    let edges = || (0..part.len()).map(|i| (part[i], part[(i + 1) % part.len()]));
    let side = |(a, b): ([f32; 3], [f32; 3])| (b[0] - a[0]) * (floor[1] - a[1]) - (b[1] - a[1]) * (floor[0] - a[0]);
    let flat = edges().all(|e| side(e).abs() < 1e-3);
    if !part.is_empty() && !flat && (edges().all(|e| side(e) >= 0.0) || edges().all(|e| side(e) <= 0.0)) {
        return true;
    }
    edges().any(|(a, b)| {
        let (u, v) = ([b[0] - a[0], b[1] - a[1]], [floor[0] - a[0], floor[1] - a[1]]);
        let along = ((u[0] * v[0] + u[1] * v[1]) / (u[0] * u[0] + u[1] * u[1]).max(1e-9)).clamp(0.0, 1.0);
        (v[0] - along * u[0]).hypot(v[1] - along * u[1]) < RADIUS
    })
}

/// How far a floor is over the land; where there is no land, far.
fn over(world: &World, f: &[f32; 3]) -> f32 {
    world.ground(f[0], f[1]).map_or(f32::MAX, |g| f[2] - g)
}

/// How high a triangle is at a point that it covers, seen from above.
fn height(t: &Triangle, x: f32, y: f32) -> Option<f32> {
    let [a, b, c] = *t;
    let area = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
    let v = ((x - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (y - a[1])) / area;
    let w = ((b[0] - a[0]) * (y - a[1]) - (x - a[0]) * (b[1] - a[1])) / area;
    (area.abs() > 1e-3 && v >= 0.0 && w >= 0.0 && v + w <= 1.0).then(|| a[2] + (b[2] - a[2]) * v + (c[2] - a[2]) * w)
}

/// Floors by the cell that they are in.
pub(super) type Floors = BTreeMap<Grid, Vec<[f32; 3]>>;

/// The floors of each cell on which somebody can stand: those of the walking maps, and in places without them nine spots, on the rocks that lie over them.
/// Then what the player climbs there: rocks and slopes so much higher than all these floors of a place that one looks from above the eye behind who
/// stands on those. Last all the first, also where something stops one. `solid`: what stops people of a model, in its own space. `rock`: whether a model is one.
pub(super) fn floors<'s>(world: &World, solid: impl Fn(usize) -> &'s [Triangle] + Sync, rock: impl Fn(usize) -> bool + Sync, there: impl Fn(&Item) -> bool + Sync) -> [Floors; 3] {
    let mut spots: BTreeMap<Grid, Vec<([f32; 3], bool)>> = world.cells.par_iter().map(|(&g, _)| (g, world.spots(g, 16))).collect();
    // Where a rock lies over the ground nobody is on the ground: who climbs is on top of it, and sees farther.
    let rocks: Vec<(Grid, usize, f32)> = world.cells.par_iter().flat_map_iter(|(_, c)| c.items.iter().filter(|i| rock(i.model) && there(i)).flat_map(|i| {
        let t: Vec<Triangle> = solid(i.model).iter().map(|t| t.map(|p| i.at.place(p))).collect();
        let Some((low, high)) = bounds(t.iter().flatten()) else { return vec![] };
        let (a, b) = (grid_of(low[0], low[1]), grid_of(high[0], high[1]));
        let under = (a.1..=b.1).flat_map(|y| (a.0..=b.0).map(move |x| (x, y))).flat_map(|g| spots.get(&g).into_iter().flatten().enumerate().map(move |(k, s)| (g, k, s.0)));
        under.filter(|(_, _, p)| (0..2).all(|i| p[i] >= low[i] && p[i] <= high[i])).filter_map(|(g, k, p)| Some((g, k, t.iter().filter_map(|t| height(t, p[0], p[1])).reduce(f32::max)?))).collect()
    })).collect();
    let mut up: HashMap<(Grid, usize), f32> = HashMap::new();
    rocks.into_iter().for_each(|(g, k, z)| { let e = up.entry((g, k)).or_insert(z); *e = e.max(z) });
    up.into_iter().for_each(|((g, k), z)| { let s = &mut spots.get_mut(&g).unwrap()[k].0; s[2] = s[2].max(z) });
    // Of the ground itself nine spots are enough, more than 100 units from the border of their place, so that nobody in the next one looks from there. The
    // top of a rock may be no wider than who stands on it.
    let ninth = |f: &[f32; 3]| f[..2].iter().map(|v| v.rem_euclid(PLACE)).all(|v| v != 0.0 && v % (PLACE / 4.0) == 0.0);
    let all: Floors = spots.iter().map(|(g, s)| (*g, world.cells[g].floors.iter().copied().chain(s.iter().filter(|s| !s.1 && ninth(&s.0)).map(|s| s.0)).collect())).collect();
    let climbed = spots.iter().map(|(g, s)| {
        let place = |p: &[f32; 3]| [p[0], p[1]].map(|v| (v / PLACE).floor() as i32);
        let mut floor: HashMap<[i32; 2], f32> = HashMap::new();
        all[g].iter().for_each(|f| { let e = floor.entry(place(f)).or_insert(f[2]); *e = e.max(f[2]) });
        (*g, s.iter().map(|s| s.0).filter(|s| (ninth(s) || over(world, s) > STEP) && floor.get(&place(s)).is_some_and(|f| s[2] > f + BEHIND - EYE)).collect())
    }).collect();
    [free(world, &solid, &there, &all), free(world, &solid, &there, &climbed), all]
}

/// Those of these floors on which nothing solid stops somebody.
fn free<'s>(world: &World, solid: &(impl Fn(usize) -> &'s [Triangle] + Sync), there: &(impl Fn(&Item) -> bool + Sync), all: &Floors) -> Floors {
    let own = |g: Grid| all.get(&g).into_iter().flat_map(move |c| c.iter().enumerate().map(move |(i, f)| ((g, i), f))).filter(|(_, f)| over(world, f) >= -EYE);
    // Those that all these triangles stop.
    let stopped = |t: &[Triangle]| -> Vec<(Grid, usize)> {
        let Some((low, high)) = bounds(t.iter().flatten()) else { return vec![] };
        let (a, b) = (grid_of(low[0] - RADIUS, low[1] - RADIUS), grid_of(high[0] + RADIUS, high[1] + RADIUS));
        let near = (a.1..=b.1).flat_map(|y| (a.0..=b.0).map(move |x| (x, y))).flat_map(own).filter(|(_, f)| (0..2).all(|i| f[i] > low[i] - RADIUS && f[i] < high[i] + RADIUS) && f[2] + TALL > low[2] && f[2] + STEP < high[2]);
        near.filter(|(_, f)| t.iter().any(|t| stops(t, **f))).map(|f| f.0).collect()
    };
    let bad: HashSet<(Grid, usize)> = world.cells.par_iter().flat_map_iter(|(_, c)| {
        let things = c.items.iter().filter(|i| there(i)).flat_map(|i| stopped(&solid(i.model).iter().map(|t| t.map(|p| i.at.place(p))).collect::<Vec<_>>()));
        // Unseen walls are made of few triangles far from each other.
        things.chain(c.walls.iter().flat_map(|t| stopped(&[*t]))).collect::<Vec<_>>()
    }).collect();
    world.cells.keys().map(|&g| (g, own(g).filter(|f| !bad.contains(&f.0)).map(|f| *f.1).collect())).collect()
}

/// Of floors on none of which somebody can stand: the highest one over the land, or the one that is least below it.
pub(super) fn least_bad(world: &World, all: &[[f32; 3]]) -> Option<[f32; 3]> {
    let up = all.iter().filter(|f| over(world, f) >= 0.0).max_by(|a, b| a[2].total_cmp(&b[2]));
    up.or_else(|| all.iter().max_by(|a, b| over(world, a).total_cmp(&over(world, b)))).copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::Cell;

    #[test]
    fn a_wall_stops_whom_it_would_touch() {
        let wall = |x: f32, low: f32, high: f32| [[x, -500.0, low], [x, 500.0, low], [x, 0.0, high]];
        let on = [0.0; 3];
        assert!(stops(&wall(17.0, -100.0, 1000.0), on) && stops(&wall(-17.0, -100.0, 1000.0), on));
        assert!(!stops(&wall(19.0, -100.0, 1000.0), on));
        assert!(!stops(&wall(10.0, -100.0, 33.0), on), "one steps over it");
        assert!(!stops(&wall(10.0, 125.0, 300.0), on), "it is over the head");
        assert!(stops(&wall(10.0, 30.0, 300.0), on));
        // It leans: near at the feet, too far away where it is as high as a step.
        let leans = [[10.0, -500.0, 0.0], [10.0, 500.0, 0.0], [210.0, 0.0, 400.0]];
        assert!(!stops(&leans, on) && stops(&leans, [10.0, 0.0, 0.0]));
        // A roof that somebody is in the middle of, and a corner of it.
        let roof = |z: f32| [[-300.0, -300.0, z], [300.0, -300.0, z], [0.0, 300.0, z]];
        assert!(stops(&roof(100.0), on) && !stops(&roof(130.0), on) && !stops(&roof(20.0), on));
        assert!(stops(&roof(100.0), [0.0, 317.0, 0.0]) && !stops(&roof(100.0), [0.0, 319.0, 0.0]));
        assert!(!stops(&roof(100.0), [200.0, 200.0, 0.0]), "beside its side, but within its box");
    }

    #[test]
    fn nobody_looks_out_of_the_land_or_a_wall() {
        let land = gamedata::Land { heights: Some(vec![100.0; SIDE * SIDE]), ..Default::default() };
        let floors = vec![[500.0, 500.0, 100.0], [600.0, 500.0, 0.0], [700.0, 500.0, -20.0], [900.0, 500.0, 100.0], [900.0, 700.0, 300.0]];
        // The second one stands where the walking maps have no floor.
        let item = |id: u32, x: f32, y: f32| Item { id, model: 0, at: Transform { translation: [x, y, 100.0], ..Transform::IDENTITY }, kind: *b"STAT" };
        let world = World { name: String::new(), cells: BTreeMap::from([((0, 0), Cell { land: Some(land), floors: floors.clone(), items: vec![item(7, 905.0, 500.0), item(8, 1157.0, 256.0)], ..Default::default() })]), models: vec!["wall".into()], lit: vec![None], trees: HashMap::new(), grounds: HashMap::new() };
        let wall = [[[0.0, -100.0, 0.0], [0.0, 100.0, 0.0], [0.0, 0.0, 400.0]]];
        // Of the walking maps, and beside them on the ground: nine spots in each of the thirteen places of this piece of the land without a floor.
        let stand = |without: u32| super::floors(&world, |_| &wall, |_| false, |i| i.id != without)[0][&(0, 0)].iter().copied().partition::<Vec<_>, _>(|f| floors.contains(f));
        let (maps, beside) = stand(0);
        assert_eq!(maps, [floors[0], floors[1], floors[4]], "the eye over the second one is over the land");
        assert_eq!(beside.len(), 13 * 9 - 1, "the wall stops one of them");
        assert!(!beside.contains(&[1152.0, 256.0, 100.0]) && beside.contains(&[1152.0, 384.0, 100.0]));
        let place = |f: &[f32; 3]| [f[0], f[1]].map(|v| (v / 512.0) as i32);
        assert!(beside.iter().all(|b| b[2] == 100.0 && place(b).iter().all(|&v| v < 4) && floors.iter().all(|f| place(f) != place(b))), "only where no floor is, and not in the next piece");
        assert!(beside.iter().flat_map(|b| [b[0], b[1]]).all(|v| (100.0..412.0).contains(&(v % 512.0))), "nobody in the next place looks from there");
        assert_eq!([stand(7), stand(8)].map(|(maps, beside)| (maps.len(), beside.len())), [(4, 13 * 9 - 1), (3, 13 * 9)], "what is left out stops nobody");
        assert_eq!(least_bad(&world, &floors), Some(floors[4]));
        assert_eq!(least_bad(&world, &floors[1..3]), Some(floors[1]));
        assert_eq!(least_bad(&world, &[]), None);
    }

    /// Law 57.19. A rock 300 high from 750 to 1700, a low one left of it, two ridges between them, and a step in the ground at 2944; the walking maps have a
    /// floor beside the high rock and one below the step.
    #[test]
    fn who_climbs_looks_from_the_top_of_the_rock() {
        let land = gamedata::Land { heights: Some((0..SIDE * SIDE).map(|i| if i / SIDE < 23 { 100.0 } else { 300.0 }).collect()), ..Default::default() };
        let item = |id: u32, model: usize, x: f32| Item { id, model, at: Transform { translation: [x, 0.0, 100.0], ..Transform::IDENTITY }, kind: *b"STAT" };
        let (floor, below) = ([600.0, 600.0, 100.0], [600.0, 2700.0, 100.0]);
        let cell = Cell { land: Some(land), floors: vec![floor, below], items: vec![item(1, 0, 750.0), item(2, 1, 0.0), item(3, 2, 526.0), item(4, 2, 496.0)], ..Default::default() };
        let world = World { name: String::new(), cells: BTreeMap::from([((0, 0), cell)]), models: vec!["high".into(), "low".into(), "ridge".into()], lit: vec![None; 3], trees: HashMap::new(), grounds: HashMap::new() };
        let top = |wide: f32, z: f32| { let c = [[0.0, 0.0, z], [wide, 0.0, z], [wide, 1700.0, z], [0.0, 1700.0, z]]; [[c[0], c[1], c[2]], [c[0], c[2], c[3]]] };
        let tops = [top(950.0, 300.0), top(500.0, 80.0), top(36.0, 500.0)];
        let stand = |rocks: bool, without: u32| { let [a, b, _] = super::floors(&world, |m| &tops[m][..], |_| rocks, |i| i.id != without); (a[&(0, 0)].clone(), b[&(0, 0)].clone()) };
        let at = |of: &[[f32; 3]], x: f32, y: f32| of.iter().find(|f| f[..2] == [x, y]).map(|f| f[2]);
        let (floors, climbed) = stand(true, 0);
        assert_eq!([(1152.0, 1152.0), (1664.0, 1664.0), (1792.0, 1152.0), (128.0, 1152.0), (1152.0, 1792.0)].map(|(x, y)| at(&floors, x, y)), [400.0, 400.0, 100.0, 180.0, 100.0].map(Some), "on top of both rocks, and on the ground beside them");
        assert!(floors.contains(&floor) && floors.contains(&below) && at(&floors, 768.0, 768.0).is_none(), "where the walking maps have a floor nothing is added to those");
        let high = |of: &[[f32; 3]]| [400.0, 300.0].map(|z| of.iter().filter(|c| c[2] == z).count()).into_iter().chain([of.len()]).collect::<Vec<_>>();
        assert_eq!(high(&climbed), [8 * 16, 3, 8 * 16 + 3 + 2 * 54], "there it is what is high enough: {climbed:?}");
        assert_eq!([544.0, 512.0].map(|x| climbed.iter().filter(|c| c[0] == x && c[2] == 600.0).count()), [54, 54], "also ridges no wider than the player, one in a place and one on its border: {climbed:?}");
        assert!(climbed.iter().all(|c| c[..2].iter().all(|v| *v < 1024.0) || c[2] != 400.0), "the nine spots of the others are as high: {climbed:?}");
        assert!(high(&stand(false, 0).1) == [0, 3, 3] && at(&stand(false, 0).0, 1152.0, 1152.0) == Some(100.0), "nobody climbs on houses");
        assert!(high(&stand(true, 1).1) == [0, 3, 3 + 2 * 54] && at(&stand(true, 1).0, 1152.0, 1152.0) == Some(100.0), "a rock that is not there");
    }
}
