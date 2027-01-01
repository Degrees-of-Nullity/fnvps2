//! What orders on the disc cost: orders <file.dat or .book> <places one of which is tried> <MiB, 0 for all copies> ...
use shapesfile::check::Bytes;
use shapesfile::layout::{lay, spread, Order};
use shapesfile::reads::{cost, of_book, of_file, Needs};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let n: Needs = if a[0].ends_with(".book") { of_book(&std::fs::read(&a[0])?).ok_or("a book that ends too soon")? } else { of_file(&Bytes::read(std::path::Path::new(&a[0]))?)? };
    let every: usize = a[1].parse()?;
    let once: u64 = n.items.iter().map(|i| u64::from(i.sectors)).sum();
    println!("{} units, {} places, everything once {:.1} MiB; one place of {every} tried", n.items.len(), n.places.len(), once as f64 / 512.0);
    println!("{:<34}{:>8}{:>9} | from nothing: reads, sectors read, wanted (half, 95 of 100, most) | the same for a step", "", "MiB", "copies");
    let show = |name: String, order: &[u32]| {
        let c = cost(&n.items, &n.places, order, every);
        let all: u64 = order.iter().map(|&u| u64::from(n.items[u as usize].sectors)).sum();
        let v = |v: [u32; 3]| format!("{:>5}{:>5}{:>5}", v[0], v[1], v[2]);
        println!("{name:<34}{:>8.1}{:>9} | {}  |{}  |{} | {}  |{}  |{}", all as f64 / 512.0, order.len(), v(c[0][0]), v(c[0][1]), v(c[0][2]), v(c[1][0]), v(c[1][1]), v(c[1][2]));
    };
    if !n.order.is_empty() {
        show("as it is".into(), &n.order);
    }
    for mib in &a[2..] {
        let most = match mib.parse::<u64>()? { 0 => u64::MAX, m => m * 512 };
        for side in [128, 64, 32, 16, 8, 4] {
            if most != u64::MAX || side >= 16 || n.places.len() < 10_000 {
                show(format!("{side:>2}, {mib} MiB, coarse first"), &lay(&n.items, &n.places, side, most));
                for (name, o) in [("half of all", Order::Common(0.5)), ("three quarters", Order::Common(0.75)), ("by how many", Order::Many), ("quarters", Order::Quarters)] {
                    show(format!("{side:>2}, {mib} MiB, {name}"), &spread(&n.items, &n.places, side, o, most));
                }
            }
        }
    }
    Ok(())
}
