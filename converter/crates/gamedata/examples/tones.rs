//! `tones <game> [folder for pictures] [hexadecimal numbers]`: what a face's own colours come to, beside the picture of them that the game
//! brings for each of its people. Without numbers: all people, and only sums.
use gamedata::{Game, Picture, Role};

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let game = Game::open(std::path::Path::new(&args[0])).map_err(|e| e.to_string())?;
    let people = game.people().map_err(|e| e.to_string())?;
    let all = args.len() < 3;
    let ids: Vec<u32> = if all {
        let made = game.files(|p| p.contains("facemods\\falloutnv.esm") && p.ends_with("_0.dds"));
        made.iter().filter_map(|p| u32::from_str_radix(p.rsplit('\\').next()?.strip_suffix("_0.dds")?, 16).ok()).collect()
    } else {
        args[2..].iter().filter_map(|a| u32::from_str_radix(a, 16).ok()).collect()
    };
    let (mut far, mut turned, mut none) = (vec![], vec![], 0);
    for id in ids {
        let path = format!("textures\\characters\\facemods\\falloutnv.esm\\{id:08x}_0.dds");
        let (Ok(theirs), Ok(who)) = (game.picture(&path, 4096), people.who(&format!("{id:08x}"))) else { none += 1; continue };
        let Some(head) = who.parts.iter().find(|p| p.role == Role::Head) else { none += 1; continue };
        let (w, h) = (theirs.width, theirs.height);
        let mut ours = Picture { width: w, height: h, rgba: vec![[128, 128, 128, 255]; (w * h) as usize], ..theirs.clone() };
        game.tint(&who, &format!("{}.egt", head.model.trim_end_matches(".nif")), &mut ours);
        // Theirs = a + b * ours, channel by channel, and how far theirs are from twice the way from the middle.
        let n = f64::from(w * h);
        let mut line = String::new();
        let mut worst: f64 = 0.0;
        for k in 0..3 {
            let (x, y): (Vec<f64>, Vec<f64>) = ours.rgba.iter().zip(&theirs.rgba).map(|(o, t)| (f64::from(o[k]) - 128.0, f64::from(t[k]) - 128.0)).unzip();
            let (mx, my) = (x.iter().sum::<f64>() / n, y.iter().sum::<f64>() / n);
            let (mut xx, mut xy, mut yy) = (1e-9, 0.0, 1e-9);
            x.iter().zip(&y).for_each(|(a, b)| { xx += (a - mx).powi(2); xy += (a - mx) * (b - my); yy += (b - my).powi(2) });
            line += &format!("  ours {mx:6.1}+-{:4.1} theirs {my:6.1}+-{:4.1} slope {:5.2} alike {:5.2}", (xx / n).sqrt(), (yy / n).sqrt(), xy / xx, xy / (xx * yy).sqrt());
            worst = worst.max((mx - 2.0 * my).abs());
            turned.push(xy / (xx * yy).sqrt());
        }
        far.push(worst);
        if all && worst > 8.0 { println!("{id:08X} {worst:.1}{line}"); }
        if !all {
            println!("{id:08X} {w}x{h}{line}");
            // The skin itself, bare and with these colours.
            let said = format!("{head:?}");
            let named = said.split('"').find(|s| s.ends_with(".dds")).map(|s| s.replace("\\\\", "\\")).unwrap_or_default();
            println!("  skin {named}");
            let bare = game.picture(&named, 512).unwrap_or(theirs.clone());
            let mut skin = bare.clone();
            game.tint(&who, &format!("{}.egt", head.model.trim_end_matches(".nif")), &mut skin);
            for (name, p) in [("ours", &ours), ("theirs", &theirs), ("bare", &bare), ("skin", &skin)] {
                std::fs::write(format!("{}/{id:08x}-{name}.rgba", args[1]), p.rgba.as_flattened()).map_err(|e| e.to_string())?;
            }
        }
    }
    far.sort_by(f64::total_cmp);
    turned.sort_by(f64::total_cmp);
    let at = |v: &[f64], q: f64| v[((v.len() - 1) as f64 * q) as usize];
    if !far.is_empty() {
        println!("{} faces, {none} left out; ours is from twice theirs, median {:.1}, nine of ten {:.1}, most {:.1}; alike, median {:.2}, nine of ten above {:.2}", far.len(), at(&far, 0.5), at(&far, 0.9), at(&far, 1.0), at(&turned, 0.5), at(&turned, 0.1));
    }
    Ok(())
}
