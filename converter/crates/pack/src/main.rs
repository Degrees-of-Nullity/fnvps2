//! What the files of a folder become when they are packed, and what the EE has to do to get them back (docs/packing.md).

mod cache;
use cache::Cache;
use std::collections::BTreeMap;

const USAGE: &str = "fnvpack <folder> [bytes of a block: whole files]   what its files become
fnvpack back <from> <to>                     what a packed file was; any other is copied
fnvpack file <from> <to> [most bytes]        packs one file (format/packed.md), or its beginning
fnvpack land <from> <to>                     packs each piece of a file of land by itself (format/land.md)";

fn main() -> std::io::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "file") {
        let mut data = std::fs::read(&args[1])?;
        data.truncate(args.get(3).map_or(usize::MAX, |n| n.parse().expect(USAGE)));
        return std::fs::write(&args[2], pack::pack(&data).expect("this file does not get smaller"));
    }
    if args.first().is_some_and(|a| a == "land") {
        return std::fs::write(&args[2], pack::pack_land(&std::fs::read(&args[1])?, pack::whole).expect("a damaged file"));
    }
    if args.first().is_some_and(|a| a == "back") {
        let data = std::fs::read(&args[1])?;
        return std::fs::write(&args[2], if data.starts_with(b"PACK") { pack::unpack(&data).expect("a damaged file") } else { data });
    }
    let block: usize = args.get(1).map_or(1 << 28, |n| n.parse().expect(USAGE));
    let mut files: Vec<_> = std::fs::read_dir(args.first().expect(USAGE))?.map(|f| f.map(|f| f.path())).collect::<Result<_, _>>()?;
    files.sort();
    let mut kinds: BTreeMap<String, [u64; 8]> = BTreeMap::new();
    for path in files.iter().filter(|p| p.is_file()) {
        let data = std::fs::read(path)?;
        let k = kinds.entry(path.file_name().unwrap().to_string_lossy().trim_end_matches(".DAT").trim_end_matches(char::is_numeric).to_string()).or_default();
        // As in the engine: the file at the end of the memory, unpacked to its beginning.
        let (mut cache, mut from) = (Cache::default(), 1 << 28);
        for (i, raw) in data.chunks(block).enumerate() {
            let packed = pack::pack_block(raw);
            assert!(pack::unpack_block(&packed, raw.len()).as_deref() == Ok(raw), "{path:?}");
            k[0] += raw.len() as u64;
            k[1] += packed.len().min(raw.len()) as u64;
            let mut to = i * block;
            pack::sequences(&packed, |letters, copy| {
                let n = letters.len();
                k[2] += 1;
                k[3] += n as u64;
                k[4] += if n >= 64 { n as u64 } else { 0 };
                cache.touch(from, 1 + n, false);
                cache.touch(to, n, true);
                (from, to) = (from + 1 + n, to + n);
                if let Some((length, distance)) = copy {
                    k[5] += if length >= 64 && distance >= 48 { length as u64 } else { 0 };
                    cache.touch(from, 2, false);
                    cache.touch(to - distance, length, false);
                    cache.touch(to, length, true);
                    (from, to) = (from + 2, to + length);
                }
                Ok(())
            }).unwrap();
        }
        k[6] += cache.count[0] + cache.count[1];
        k[7] += cache.count[2];
    }
    println!("{:<8} {:>9} {:>7} {:>10} {:>9} {:>9} {:>11} {:>12} {:>12}", "", "KiB", "left", "bytes in a", "letters", "in runs", "misses in a", "their cycles", "written back");
    println!("{:<8} {:>9} {:>7} {:>10} {:>9} {:>9} {:>11} {:>12} {:>12}", "", "", "", "sequence", "", "of 64+", "KiB", "for a byte", "in a KiB");
    for (name, k) in kinds {
        let part = |n: u64, of: u64| format!("{:.1}%", 100.0 * n as f64 / of.max(1) as f64);
        let kib = k[0] as f64 / 1024.0;
        println!("{name:<8} {kib:>9.0} {:>7} {:>10.1} {:>9} {:>9} {:>11.1} {:>12.2} {:>12.1}", part(k[1], k[0]), k[0] as f64 / k[2] as f64, part(k[3], k[0]), part(k[4] + k[5], k[0]), k[6] as f64 / kib, 40.0 * k[6] as f64 / k[0] as f64, k[7] as f64 / kib);
    }
    Ok(())
}
