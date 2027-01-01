//! Where the heads of `converter/crates/actor/src/heads` come from (docs/invariants.md, 55).
//!
//! All people of the game have the same fine head, 1,211 points and 2,294 triangles, each with a shaping of its own. So it is enough to say once
//! which of those points a small head keeps, how far they stand off the skin, and which triangles they make. `search` looks for that choice
//! over many people at once; the file that it writes has numbers of points and nothing of anybody's shape.

pub mod choose;
pub mod heads;
pub mod net;
pub mod obj;
pub mod search;

use heads::Heads;
use net::Net;
use search::Mesh;
use std::collections::BTreeSet;

/// The form that `actor::net::read` takes.
pub fn write(h: &Heads, net: &Net, m: &Mesh) -> String {
    let triangles: Vec<[u32; 3]> = h.triangles.iter().map(|t| t.map(|i| i as u32)).collect();
    let mut out = format!("# Written by headnet: numbers of points of the fine net, nothing of its shape.\nn {} {} {}\n", h.uvs.len(), h.triangles.len(), actor::net::mark(&h.uvs, &triangles));
    let half: BTreeSet<usize> = m.triangles.iter().flatten().flatten().copied().collect();
    for &p in &half {
        let l = (m.lift[net.place[p]] * 1000.0).round() as i32;
        if l != 0 { out += &format!("l {p} {l}\n") }
    }
    let used: BTreeSet<usize> = half.iter().flat_map(|&p| [p, net.image[p]]).collect();
    // All points of a place, not only those that are used: its normal is the sum of all.
    let places: BTreeSet<usize> = used.iter().map(|p| net.place[*p]).collect();
    for p in places { for q in (p + 1..h.uvs.len()).filter(|&q| net.place[q] == p) { out += &format!("c {p} {q}\n") } }
    for t in m.triangles.iter().flatten() { out += &format!("t {} {} {}\n", t[0], t[1], t[2]) }
    out
}
