//! Of which thing each piece of the merged files is. The files say nothing about it, but their pieces lie where those of the distant forms of the
//! things (`_lod.nif`) lie.

use super::*;
use crate::cost;

/// Which cell each piece of the merged files belongs to: that of the smallest thing whose distant form has room for it.
pub(super) struct Whose {
    /// Number, cell, and the box of the distant form, a little wider.
    things: Vec<(u32, Grid, [f32; 3], [f32; 3])>,
    /// Which boxes reach into a cell.
    cells: HashMap<Grid, Vec<usize>>,
}

struct Piece {
    middle: [f32; 3],
    low: [f32; 3],
    high: [f32; 3],
    area: f32,
}

fn pieces(m: &model::Model) -> Vec<Piece> {
    let one = |p: &Mesh| { let (low, high) = bounds(p.points.iter().map(|q| &q.position))?; Some(Piece { middle: extent(p)?.0, low, high, area: area(p) }) };
    m.parts.iter().flat_map(|p| cost::meshes(&model::Model { parts: vec![p.clone()], ..Default::default() })).flat_map(|(_, m)| m.weld().pieces()).filter_map(|p| one(&p)).collect()
}

const WIDER: f32 = 16.0;

impl Whose {
    pub(super) fn new(game: &Game, world: &World) -> Whose {
        let far: Vec<Option<Vec<[f32; 3]>>> = world.models.par_iter().map(|p| Some(model::read(&game.model(&format!("{}_lod.nif", p.strip_suffix(".nif")?)).ok()?).parts.into_iter().flat_map(|p| p.positions).collect())).collect();
        let mut out = Whose { things: vec![], cells: HashMap::new() };
        for i in world.cells.values().flat_map(|c| &c.items) {
            let Some((low, high)) = far[i.model].as_ref().and_then(|of| bounds(of.iter().map(|p| i.at.place(*p)).collect::<Vec<_>>().iter())) else { continue };
            let (low, high) = (low.map(|v| v - WIDER), high.map(|v| v + WIDER));
            let (a, b) = (grid_of(low[0], low[1]), grid_of(high[0], high[1]));
            for g in (a.0..=b.0).flat_map(|x| (a.1..=b.1).map(move |y| (x, y))) { out.cells.entry(g).or_default().push(out.things.len()) }
            out.things.push((i.id, grid_of(i.at.translation[0], i.at.translation[1]), low, high));
        }
        out
    }

    pub(super) fn thing(&self, low: &[f32; 3], high: &[f32; 3]) -> Option<usize> {
        let size = |t: usize| (0..3).map(|k| self.things[t].3[k] - self.things[t].2[k]).product::<f32>();
        self.cells.get(&grid_of((low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0))?.iter().copied().filter(|&t| (0..3).all(|k| self.things[t].2[k] <= low[k] && high[k] <= self.things[t].3[k])).min_by(|&a, &b| size(a).total_cmp(&size(b)))
    }
}

/// The tile of a piece with this box and middle from the merged file at `of`: the cell of its thing, so that a thing is there as itself or in the tile of
/// its cell and never twice or not at all. Where no thing fits it is the cell that it is in, or the nearest of its file: two files may not share a tile.
pub(super) fn tile(whose: &Whose, of: Grid, low: &[f32; 3], high: &[f32; 3], middle: &[f32; 3]) -> Grid {
    let g = whose.thing(low, high).map_or_else(|| grid_of(middle[0], middle[1]), |t| whose.things[t].1);
    (g.0.clamp(of.0, of.0 + 3), g.1.clamp(of.1, of.1 + 3))
}

/// How many things have pieces in merged tiles that are not those of their cells. `own`: the tiles as they are; else by the middle of each piece.
pub fn count(game: &Game, world: &World, own: bool) -> String {
    let whose = &Whose::new(game, world);
    let (low, high) = (world.cells.keys().fold((i32::MAX, i32::MAX), |l, g| (l.0.min(g.0), l.1.min(g.1))), world.cells.keys().fold((i32::MIN, i32::MIN), |h, g| (h.0.max(g.0), h.1.max(g.1))));
    let all = Spot { low: [low.0 as f32 * CELL, low.1 as f32 * CELL], high: [high.0 as f32 * CELL, high.1 as f32 * CELL] };
    // Of each piece: its thing, its tile by its middle, its tile as it is, and its surface.
    let found: Vec<(Option<usize>, Grid, Grid, f32)> = trial::block_files(world, &all, 4.0).par_iter().filter_map(|f| Some((trial::block_of(f)?, pieces(&model::read(&game.model(f).ok()?))))).flat_map_iter(|(of, p)| {
        p.into_iter().map(move |p| { let g = grid_of(p.middle[0], p.middle[1]); (g, if own { tile(whose, of, &p.low, &p.high, &p.middle) } else { (g.0.clamp(of.0, of.0 + 3), g.1.clamp(of.1, of.1 + 3)) }, p) }).collect::<Vec<_>>()
    }).filter(|(g, _, _)| world.cells.contains_key(g)).map(|(g, tile, p)| (whose.thing(&p.low, &p.high), g, tile, p.area)).collect();
    let sum = |v: &mut dyn Iterator<Item = &(Option<usize>, Grid, Grid, f32)>| { let v: Vec<_> = v.collect(); (v.len(), v.iter().map(|p| f64::from(p.3)).sum::<f64>()) };
    let (n, whole) = sum(&mut found.iter());
    let mut things: HashMap<usize, Vec<(bool, bool, f32)>> = HashMap::new();
    for (t, g, tile, area) in &found { if let Some(t) = t { let home = whose.things[*t].1; things.entry(*t).or_default().push((*tile != home, tile != g, *area)) } }
    let share = |p: (usize, f64)| format!("{} ({:.1} % of the surface)", p.0, 100.0 * p.1 / whole);
    let away = |t: &&Vec<(bool, bool, f32)>| t.iter().any(|p| p.0);
    let most = |t: &&Vec<(bool, bool, f32)>| t.iter().filter(|p| p.0).map(|p| p.2).sum::<f32>() > 0.5 * t.iter().map(|p| p.2).sum::<f32>();
    format!("merged pieces: {n}; with a thing: {}; taken into the tile at the edge of their file: {}, of these in the cell of their thing afterwards {}, not {}\nin a tile that is not the cell of their thing: {}\nthings with a distant form: {}, of them in the merged files {}; with a piece in another tile than their cell {}, with more than half of their surface there {}, with all of it {}; through the edge of a file {}",
        share(sum(&mut found.iter().filter(|p| p.0.is_some()))), share(sum(&mut found.iter().filter(|p| p.1 != p.2))),
        share(sum(&mut found.iter().filter(|p| p.1 != p.2 && p.0.is_some_and(|t| whose.things[t].1 == p.2)))), share(sum(&mut found.iter().filter(|p| p.1 != p.2 && p.0.is_some_and(|t| whose.things[t].1 != p.2)))),
        share(sum(&mut found.iter().filter(|p| p.0.is_some_and(|t| whose.things[t].1 != p.2)))),
        whose.things.len(), things.len(), things.values().filter(away).count(), things.values().filter(most).count(), things.values().filter(|t| t.iter().all(|p| p.0)).count(),
        things.values().filter(|t| t.iter().any(|p| p.0 && p.1)).count())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_is_in_the_tile_of_the_cell_of_its_thing() {
        // A house in the cell (0, 0) that reaches into (1, 0), a hut under its roof, and a rock beyond the edge of the file.
        let things = vec![(1, (0, 0), [3000.0, 500.0, 0.0], [5500.0, 1500.0, 900.0]), (2, (1, 0), [4900.0, 900.0, 0.0], [5100.0, 1100.0, 300.0]), (3, (4, 1), [16_000.0, 5000.0, 0.0], [17_000.0, 6000.0, 500.0])];
        let cells = HashMap::from([((0, 0), vec![0]), ((1, 0), vec![0, 1]), ((3, 1), vec![2]), ((4, 1), vec![2])]);
        let whose = Whose { things, cells };
        let at = |low: [f32; 3], high: [f32; 3]| tile(&whose, (0, 0), &low, &high, &std::array::from_fn(|k| (low[k] + high[k]) / 2.0));
        assert_eq!(at([4200.0, 600.0, 100.0], [5400.0, 1400.0, 800.0]), (0, 0), "the part of the house that stands in the next cell");
        assert_eq!(at([4950.0, 950.0, 0.0], [5050.0, 1050.0, 200.0]), (1, 0), "the hut is smaller than the house");
        assert_eq!(at([4200.0, 600.0, 100.0], [5400.0, 1400.0, 2000.0]), (1, 0), "nothing has room for it: where its middle is");
        assert_eq!(at([16_100.0, 5100.0, 0.0], [16_300.0, 5900.0, 400.0]), (3, 1), "two files may not have one tile");
    }
}
