//! The same file in another order: relay <file.dat> <out.dat> <places along a side of a region> <coarse | many | quarters | share> <MiB for all, 0: no limit>.
//! With `same` in place of the order every unit stays where it is.
use shapesfile::check::{self, Bytes, Read};
use shapesfile::ground::COARSE;
use shapesfile::layout::{lay, spread, Order};
use shapesfile::reads::all_of_file;

const SECTOR: usize = 2048;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let [from, to, side, order, mib] = &a[..] else { return Err("relay <file.dat> <out.dat> <side> <order> <MiB>".into()) };
    let file = Bytes::read(std::path::Path::new(from))?;
    let (n, r) = (all_of_file(&file, true)?, Read::new(&file)?);
    let (side, most) = (side.parse()?, match mib.parse::<u64>()? { 0 => u64::MAX, m => m * 512 });
    // SHIFT=x,y: the squares begin so many places farther to the west and south.
    let mut n = n;
    if let Ok(v) = std::env::var("SHIFT") {
        let (x, y) = v.split_once(',').ok_or("SHIFT=x,y")?;
        let (x, y): (i32, i32) = (x.parse()?, y.parse()?);
        n.places.iter_mut().for_each(|p| p.0 = (p.0 .0 + x, p.0 .1 + y));
    }
    let mut order = match order.as_str() {
        "same" => n.order.clone(),
        "coarse" => lay(&n.items, &n.places, side, most),
        o => spread(&n.items, &n.places, side, match o { "many" => Order::Many, "quarters" => Order::Quarters, share => Order::Common(share.parse()?) }, most),
    };
    order.retain(|&u| !r.units[u as usize].made);

    let old = |at: usize| r.word(at) as usize;
    let bytes: &[u8] = file.as_ref();
    let (units_at, copies_at, models_at) = (old(68), old(76), old(84));
    let moved = (copies_at + order.len() * 8).next_multiple_of(16);
    // All that comes after the copies only moves; every place in it begins at a multiple of 16.
    let end = match old(164) { 0 => old(96) + 4 * old(48) * old(52), c => c + 16 + r.word(c + 8) as usize * r.word(c + 12) as usize * COARSE };
    let index = (moved + end - models_at).next_multiple_of(SECTOR);
    let mut w = bytes[..copies_at].to_vec();
    w.resize(moved, 0);
    w.extend(&bytes[models_at..end]);
    w.resize(index, 0);
    let mut set = |at: usize, v: usize| w[at..at + 4].copy_from_slice(&(v as u32).to_le_bytes());
    let mut copies: Vec<Vec<u32>> = vec![vec![]; r.units.len()];
    let mut next = (index / SECTOR) as u32;
    for &u in &order {
        copies[u as usize].push(next);
        next += n.items[u as usize].sectors;
    }
    set(8, index);
    set(72, order.len());
    for at in [84, 92, 96, 164] {
        if old(at) > 0 { set(at, old(at) - models_at + moved) }
    }
    let mut first = 0;
    for (u, c) in copies.iter().enumerate() {
        let at = units_at + 32 * u;
        if !r.units[u].made { set(at + 20, first) }
        set(at + 24, c.len());
        for (k, &s) in c.iter().enumerate() {
            set(copies_at + 8 * (first + k), s as usize);
            set(copies_at + 8 * (first + k) + 4, r.copies[r.units[u].first as usize].1 as usize);
        }
        first += c.len();
    }
    for &u in &order {
        let (at, long) = r.copies[r.units[u as usize].first as usize];
        w.extend(&bytes[at as usize * SECTOR..at as usize * SECTOR + long as usize]);
        w.resize(w.len().next_multiple_of(SECTOR), 0);
    }
    let new = std::path::Path::new(to);
    std::fs::write(new, &w)?;
    check::whole(&Bytes::read(new)?).map_err(|e| format!("the reader refuses it: {e}"))?;
    println!("{to}: {} copies, {:.1} MiB, index {} KiB; the reader takes all of it", order.len(), w.len() as f64 / 1048576.0, index / 1024);
    Ok(())
}
