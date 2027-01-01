//! One mesh file: its drawn triangles and its collision, in the frame of the root node.
//! The root's own transform is left out, because a placed reference's transform replaces it.

use crate::texture;
use gamedata::{turn, Factor, Material, Triangle};
use room::Alpha;

/// The light that a surface has of its own.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Own {
    /// Drawn as it is, whatever light there is.
    pub unlit: bool,
    /// Added to what falls on it.
    pub shine: [f32; 3],
    /// So much more has to fall on it, because its picture is so much darker (`Model::amid`).
    pub gain: f32,
}

impl Own {
    pub const NONE: Own = Own { unlit: false, shine: [0.0; 3], gain: 1.0 };

    /// What its colours are multiplied by where so much light falls on it.
    pub fn light(&self, falls: [f32; 3]) -> [f32; 3] {
        if self.unlit { [1.0; 3] } else { std::array::from_fn(|i| (falls[i] + self.shine[i]) * self.gain) }
    }
}

#[derive(Clone)]
pub struct Part {
    pub texture: String,
    pub alpha: Alpha,
    /// The texture's alpha does not count: all of its colour is added.
    pub whole: bool,
    /// Blends as well as tests: a cutout, unless its picture is soft all over, as smoke is.
    pub blends: bool,
    pub own: Own,
    /// It has that only where this picture is bright.
    pub glow: Option<String>,
    /// And only as much as where it has it from.
    pub elsewhere: bool,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub uvs: Vec<[f32; 2]>,
    pub colors: Vec<[f32; 3]>,
    pub triangles: Vec<[u32; 3]>,
}

#[derive(Default)]
pub struct Model {
    pub parts: Vec<Part>,
    pub collision: Vec<Triangle>,
    pub skinned: usize,
    pub untextured: usize,
    /// Shapes that multiply what is behind them.
    pub darkening: usize,
    /// Shapes that only an animation makes visible.
    pub hidden: usize,
    /// Blended shapes whose corners fade, which the room does not show.
    pub fading: usize,
    /// Colour of the light in the file, for the lamps whose record has none.
    pub lamp: Option<[f32; 3]>,
}

pub fn read(file: &gamedata::Model) -> Model {
    let mut model = Model { collision: file.collision(), lamp: file.lamp, ..Default::default() };
    for s in &file.shapes {
        if s.skin.is_some() {
            model.skinned += 1;
            continue;
        }
        let (Some(texture), true) = (&s.material.texture, s.uvs.len() == s.positions.len()) else {
            model.untextured += 1;
            continue;
        };
        if s.material.faded == 1.0 && (s.material.blend.is_some() || s.material.test) {
            model.hidden += 1;
            continue;
        }
        let Some((alpha, whole)) = alpha_use(&s.material) else {
            model.darkening += 1;
            continue;
        };
        let (n, unlit) = (s.positions.len(), s.material.unlit);
        let positions: Vec<[f32; 3]> = s.positions.iter().map(|p| s.path.iter().fold(*p, |p, (_, t)| t.place(p))).collect();
        let normals = if s.normals.is_empty() {
            smooth_normals(&positions, &s.triangles)
        } else {
            s.normals.iter().map(|v| s.path.iter().fold(*v, |v, (_, t)| turn(&t.rotation, v))).collect()
        };
        let mut colors: Vec<[f32; 3]> = if s.colors.is_empty() { vec![[1.0; 3]; n] } else { s.colors.iter().map(|c| tint(*c, unlit)).collect() };
        if s.material.fades {
            if alpha == Alpha::Add {
                // Less alpha adds less light, so it can go into the colour.
                for (c, stored) in colors.iter_mut().zip(&s.colors) {
                    *c = c.map(|v| v * clean(stored[3]));
                }
            }
            model.fading += usize::from(alpha == Alpha::Blend && s.colors.iter().any(|c| clean(c[3]) < 0.95));
        }
        let (shine, most) = (s.material.shine, s.material.shine.iter().fold(0.0f32, |m, v| m.max(*v)));
        if unlit && most > 0.0 {
            // It cannot be brighter than its picture here, but it has the colour.
            colors.iter_mut().for_each(|c| *c = std::array::from_fn(|i| c[i] * shine[i] / most));
        }
        let own = Own { unlit, shine: if unlit { [0.0; 3] } else { shine }, ..Own::NONE };
        let glow = s.material.glow.clone().filter(|_| own.shine != [0.0; 3]);
        // What is mixed with what is behind it keeps its picture: a pane would be milk.
        let texture = match &s.material.mirror {
            Some(m) if matches!(alpha, Alpha::Opaque | Alpha::Cutout) => texture::mirroring(texture, m),
            _ => texture.clone(),
        };
        model.parts.push(Part { texture, alpha, whole, blends: s.material.blend.is_some(), own, glow, elsewhere: s.material.elsewhere, positions, normals, uvs: s.uvs.clone(), colors, triangles: s.triangles.clone() });
    }
    model
}

impl Model {
    /// As it is where what it has its own light from gives this much: what only adds light, and has none, is gone.
    pub fn lit(mut self, light: Option<[f32; 3]>) -> Model {
        let Some(light) = light else { return self };
        for p in self.parts.iter_mut().filter(|p| p.elsewhere) {
            let own = if p.own.unlit { &mut p.colors[..] } else { std::slice::from_mut(&mut p.own.shine) };
            own.iter_mut().for_each(|c| *c = std::array::from_fn(|i| c[i] * light[i]));
        }
        // Less than half a step of a colour as it is shown.
        self.parts.retain(|p| !(p.elsewhere && p.own.unlit && p.alpha == Alpha::Add) || p.colors.iter().flatten().any(|v| *v > 0.5 / 255.0));
        self
    }

    /// As it is where about so much light falls on it: what shines only in parts has that in its picture.
    pub fn amid(mut self, level: f32) -> Model {
        for p in &mut self.parts {
            if let Some(glow) = p.glow.take().filter(|_| p.own.shine != [0.0; 3]) {
                (p.texture, p.own.gain) = texture::glowing(&p.texture, &glow, p.own.shine, level);
                p.own.shine = [0.0; 3];
            }
        }
        self
    }
}

fn smooth_normals(positions: &[[f32; 3]], triangles: &[[u32; 3]]) -> Vec<[f32; 3]> {
    let mut sums = vec![[0.0f32; 3]; positions.len()];
    for t in triangles {
        let Some(n) = room::collision::normal(&t.map(|i| positions[i as usize])) else { continue };
        for &i in t {
            for k in 0..3 {
                sums[i as usize][k] += n[k];
            }
        }
    }
    sums.into_iter()
        .map(|n| {
            let len = n.iter().map(|v| v * v).sum::<f32>().sqrt();
            if len > 1e-6 { n.map(|v| v / len) } else { [0.0, 0.0, 1.0] }
        })
        .collect()
}

/// Some files hold vertex colours that are not numbers.
fn clean(v: f32) -> f32 {
    if v.is_finite() { v.clamp(0.0, 1.0) } else { 1.0 }
}

/// What a vertex colour multiplies the shown texture by. NVForever multiplies the linear texture
/// of lit shapes with it, and its interiors were compared with the game's that way; on unlit
/// shapes it is a shown value already.
fn tint(c: [f32; 4], unlit: bool) -> [f32; 3] {
    [c[0], c[1], c[2]].map(|v| if unlit { clean(v) } else { clean(v).powf(1.0 / 2.2) })
}

/// Also whether all of the colour is added, whatever its alpha. `None` for blending that multiplies
/// by a colour, which a room file cannot say.
fn alpha_use(m: &Material) -> Option<(Alpha, bool)> {
    match m.blend {
        Some(b) if b.behind == Factor::One && b.source != Factor::Color => Some((Alpha::Add, b.source == Factor::One)),
        Some(b) if b.source == Factor::Color || b.behind == Factor::Color => None,
        _ if m.test => Some((Alpha::Cutout, false)),
        Some(_) => Some((Alpha::Blend, false)),
        None => Some((Alpha::Opaque, false)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gamedata::{Blend, Shape};
    use room::Image;

    #[test]
    fn blending_says_how_to_draw() {
        use Factor::{Alpha as Part, Color, One};
        let draw = |blend: Option<(Factor, Factor)>, test| alpha_use(&Material { blend: blend.map(|(source, behind)| Blend { source, behind }), test, ..Default::default() });
        assert_eq!(draw(None, false), Some((Alpha::Opaque, false)));
        assert_eq!(draw(None, true), Some((Alpha::Cutout, false)));
        assert_eq!(draw(Some((Part, Part)), true), Some((Alpha::Cutout, false)));
        assert_eq!(draw(Some((Part, Part)), false), Some((Alpha::Blend, false)));
        assert_eq!(draw(Some((Part, One)), false), Some((Alpha::Add, false)));
        assert_eq!(draw(Some((One, One)), true), Some((Alpha::Add, true)));
        assert_eq!(draw(Some((Part, Color)), true), None);
        assert_eq!(draw(Some((Color, One)), false), None);
    }

    #[test]
    fn what_has_its_light_from_elsewhere_is_dark_when_that_is() {
        let shape = |name: &str, unlit, elsewhere, adds: bool| Shape {
            material: Material { texture: Some(name.into()), unlit, elsewhere, blend: adds.then_some(Blend { source: Factor::Alpha, behind: Factor::One }), ..Default::default() },
            positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            uvs: vec![[0.0; 2]; 3],
            colors: vec![[0.5, 1.0, 1.0, 1.0]; 3],
            triangles: vec![[0, 1, 2]],
            ..Default::default()
        };
        // A glow around a lamp, its bulb, its shade, which only has light on it, and a sign that shines by itself.
        let mut file = gamedata::Model::default();
        file.shapes = vec![shape("glow", true, true, true), shape("bulb", true, true, false), shape("shade", false, true, false), shape("sign", true, false, true)];
        let parts = |light| read(&file).lit(light).parts.into_iter().map(|p| (p.texture, p.colors[2])).collect::<Vec<_>>();
        let (plain, shade) = ([0.5, 1.0, 1.0], tint([0.5, 1.0, 1.0, 1.0], false));
        let all = |glow, bulb| [("glow", glow), ("bulb", bulb), ("shade", shade), ("sign", plain)].map(|(n, c)| (n.to_string(), c));
        assert_eq!(parts(None), all(plain, plain));
        assert_eq!(parts(Some([1.0, 0.5, 0.25])), all([0.5, 0.5, 0.25], [0.5, 0.5, 0.25]));
        assert_eq!(parts(Some([0.0; 3])), all([0.0; 3], [0.0; 3])[1..]);
    }

    #[test]
    fn what_shines_does_so_in_the_dark() {
        let shape = |name: &str, shine, glow: Option<&str>, elsewhere, unlit| Shape {
            material: Material { texture: Some(name.into()), shine, glow: glow.map(String::from), elsewhere, unlit, ..Default::default() },
            positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            uvs: vec![[0.0; 2]; 3],
            triangles: vec![[0, 1, 2]],
            ..Default::default()
        };
        let warm = [0.5, 0.25, 0.0];
        let mut file = gamedata::Model::default();
        file.shapes = vec![shape("wall", [0.0; 3], None, false, false), shape("bulb", warm, None, false, false), shape("street lamp", warm, None, true, false)];
        file.shapes.extend([shape("sign", warm, Some("tubes"), false, false), shape("orange beam", [2.0, 1.0, 0.0], None, false, true)]);
        // What each is multiplied by where 0.125 falls on it.
        let lights = |m: Model| m.parts.iter().map(|p| { let l = p.own.light([0.125; 3]); std::array::from_fn(|i| l[i] * p.colors[0][i]) }).collect::<Vec<[f32; 3]>>();
        let (dark, lit) = ([0.125; 3], [0.625, 0.375, 0.125]);
        assert_eq!(lights(read(&file))[..3], [dark, lit, lit]);
        assert_eq!(lights(read(&file).lit(Some([0.0; 3])))[..3], [dark, lit, dark]);
        assert_eq!(lights(read(&file))[4], [1.0, 0.5, 0.0], "a colour without its strength");
        // The sign's picture is darker, and the light on it as much stronger: what is not a tube looks as before.
        let sign = &read(&file).amid(0.125).parts[3];
        assert_eq!(sign.texture, texture::glowing("sign", "tubes", warm, 0.125).0);
        let grey = Image::from_fn(8, 8, |_, _| [100, 100, 100, 255]);
        let tubes = Image::from_fn(16, 16, |x, _| if x < 8 { [255; 4] } else { [0, 0, 0, 255] });
        let seen = texture::with_glow(grey, &tubes, warm, 0.125);
        let shown = |x: usize| std::array::from_fn::<f32, 3, _>(|i| f32::from(seen.rgba[x][i]) / 100.0 * sign.own.light([0.125; 3])[i]);
        assert!((0..3).all(|i| (shown(7)[i] - dark[i]).abs() < 0.01), "{:?}", shown(7));
        assert!((0..3).all(|i| (shown(0)[i] - lit[i].min(0.375)).abs() < 0.01), "{:?}", shown(0));
    }

    #[test]
    fn what_is_mixed_reflects_nothing() {
        let mirror = gamedata::Mirror { around: "sky".into(), mask: "spots".into(), alpha: true, scale: 0.5 };
        let shape = |blend| Shape {
            material: Material { texture: Some("steel".into()), blend, mirror: Some(mirror.clone()), ..Default::default() },
            positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            uvs: vec![[0.0; 2]; 3],
            triangles: vec![[0, 1, 2]],
            ..Default::default()
        };
        let mut file = gamedata::Model::default();
        file.shapes = vec![shape(None), shape(Some(Blend { source: Factor::Alpha, behind: Factor::Alpha }))];
        let names: Vec<String> = read(&file).parts.into_iter().map(|p| p.texture).collect();
        assert_eq!(names, ["steel>sky>spots>1>0.500", "steel"]);
        assert_eq!(texture::file(&texture::glowing(&names[0], "tubes", [1.0; 3], 0.5).0), "steel");
    }

    #[test]
    fn what_an_animation_makes_visible_is_not_there() {
        let shape = |name: &str, faded, blend: Option<(Factor, Factor)>, test| Shape {
            material: Material { texture: Some(name.into()), faded, blend: blend.map(|(source, behind)| Blend { source, behind }), test, ..Default::default() },
            positions: vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            uvs: vec![[0.0; 2]; 3],
            triangles: vec![[0, 1, 2]],
            ..Default::default()
        };
        let (mixed, added) = (Some((Factor::Alpha, Factor::Alpha)), Some((Factor::Alpha, Factor::One)));
        let mut file = gamedata::Model::default();
        file.shapes = vec![shape("dust", 1.0, mixed, false), shape("flash", 1.0, added, false), shape("leaf", 1.0, None, true)];
        // That number says nothing about what is neither mixed nor tested, and half of something is there.
        file.shapes.extend([shape("wall", 1.0, None, false), shape("glass", 0.5, mixed, false), shape("grass", 0.0, None, true)]);
        let m = read(&file);
        assert_eq!((m.parts.iter().map(|p| p.texture.as_str()).collect::<Vec<_>>(), m.hidden), (vec!["wall", "glass", "grass"], 3));
    }

    #[test]
    fn vertex_colours_are_cleaned() {
        assert_eq!(tint([f32::NAN, -3.0, 2.0, 0.0], false), [1.0, 0.0, 1.0]);
        assert_eq!(tint([0.5, 0.5, 0.5, 0.0], true), [0.5; 3]);
        assert!((tint([0.5, 0.5, 0.5, 0.0], false)[0] - 0.73).abs() < 0.01);
    }

    #[test]
    fn missing_normals_are_made() {
        let n = smooth_normals(&[[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]], &[[0, 1, 2]]);
        assert_eq!(n, [[0.0, 0.0, 1.0]; 3]);
    }
}
