//! Puts an actor together: what is worn, how it moves, and what of that the console gets.

use crate::clip::{base, world, Clip, RATE};
use crate::cover;
use crate::face::{self, Surface};
use crate::file::{Actor, Animation, Bone, Corner, Hold, Point, BRIGHTEST, MOST_POINTS};
use crate::fit::{self, Fit, Models};
use crate::glasses;
use crate::net;
use crate::gesture;
use crate::judge::{Judge, Verdict};
use crate::lining;
use crate::maths::{cross, dot, length, sub, to_quat, V3};
use crate::reduce::{to_triangle, Body, Group, Vertex};
use crate::shape::{self, at, PartFile};
use crate::wrap::{self, Paint};
use gamedata::{turn, Game, Grade, Part, People, Person, Picture, Role, Skeleton, Transform};
use room::sheet::{self, Piece, Spot};
use room::{Alpha, Image};
use std::collections::HashMap;
use std::error::Error;

#[derive(Debug, Clone)]
pub struct Options {
    pub triangles: usize,
    pub bones: usize,
    /// Sides of the one texture that all its pictures share.
    pub sheet: [u32; 2],
    /// What the place where one stands does to textures (`gamedata::Grade`).
    pub colors: [[f32; 3]; 3],
    /// Can crouch: only the player does.
    pub crouches: bool,
    /// One closed skin with the clothes painted on it (`wrap`), for people who are seen from some steps away.
    pub closed: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options { triangles: 1200, bones: 40, sheet: [256, 128], colors: Grade::NONE.by, crouches: false, closed: true }
    }
}

/// Optional per-room visual upgrades keeping `<= 1,000` points and `ACTOR_TEXTURES <= 8`.
#[derive(Debug, Clone, Default)]
pub struct Style {
    /// Split textures into `(head_sheet, body_sheet)` (`Face|Eye|Mouth|Hair` on slot 0, rest on slot 1).
    pub split_sheet: Option<([u32; 2], [u32; 2])>,
    /// Baked `_n.dds` bump relief (head + body) and gentle geometric AO (`0.42`, floor `0.60`).
    pub baked_light: bool,
    /// Shared symmetric feature-locked head topology within `MOST_POINTS`.
    pub shared_head: bool,
    /// The bones it stands on, each as in [`Actor::hangs`], so that it takes every pose of the body they are from. Empty: those that cost least.
    pub hangs: Vec<String>,
    /// What shines by itself gets a sheet of its own, of these sides: a picture on a screen is looked at, and beside a whole body it is a few texels.
    pub own_screen: Option<[u32; 2]>,
}

/// How much larger than it is a head counts when triangles are given up: it is looked at.
const HEAD_DETAIL: f32 = 2.5;
/// The part of all triangles that the skin of a head gets, both eyes, and the hair that stands off the head.
const SHARES: [(Group, f32); 4] = [(Group::Mouth, 0.03), (Group::Face, 0.35), (Group::Eye, 0.02), (Group::Hair, 0.15)];
/// Triangles more for a face that moves.
const MOVING: usize = 70;
/// With a net a closed skin gives up so many triangles more: the net's points are less often shared, and so no file becomes larger than it was.
const FEWER: usize = 12;
/// The same for one of a crowd: the skin that its net leaves can keep a bone more that moves, and that costs more than the net saves.
const FEWER_FAR: usize = 20;
/// How many times larger than it is an eye counts when the picture is shared out.
const EYE: f32 = 6.0;
const HEAD: &str = "Bip01 Head";
pub(crate) const NECK: &str = "Bip01 Neck1";
const WEAPON: &str = "Weapon";
const CAMERA: &str = "Camera1st";

/// A picture, and what is done to it.
#[derive(Debug, Clone, PartialEq)]
struct Use {
    path: String,
    cutout: bool,
    /// Hair's own colour.
    dye: Option<[u8; 3]>,
    /// The file that says how skin differs from person to person.
    complexion: Option<String>,
    /// Made here in place of all that.
    made: Option<Image>,
    /// How much more or less than its surface it counts when the texels are shared out.
    share: f32,
    /// Made here of what is worn on a head: what it counts more than its surface, a chest counts less.
    worn: bool,
    unlit: bool,
    shine: [f32; 3],
    glow: Option<String>,
}

impl Use {
    /// 512 is more than enough to add a face's colours to, and quick.
    fn image(&self, game: &Game, who: &Person) -> Result<Image, String> {
        if let Some(made) = &self.made {
            return Ok(made.clone());
        }
        let mut picture = game.picture(&self.path, 512)?;
        if let Some(complexion) = &self.complexion {
            game.tint(who, complexion, &mut picture);
        }
        let Picture { width, height, rgba } = picture;
        let mut image = Image { width, height, rgba };
        if let Some(dye) = self.dye {
            for p in &mut image.rgba {
                for k in 0..3 {
                    p[k] = (u32::from(p[k]) * 2 * u32::from(dye[k]) / 255).min(255) as u8;
                }
            }
        }
        let glow = self.glow.as_deref().and_then(|p| game.picture(p, 512).ok()).map(|Picture { width, height, rgba }| Image { width, height, rgba });
        apply_self_light(&mut image, self.unlit, self.shine, glow.as_ref());
        if !self.cutout {
            // Its alpha means something else, such as how much it shines.
            image.rgba.iter_mut().for_each(|p| p[3] = 255);
        }
        Ok(image)
    }
}

/// The same of the player, whom one sees whole and from everywhere, and whose mouth and lids never move.
const SHARES_WHOLE: [(Group, f32); 4] = [(Group::Mouth, 0.02), (Group::Face, 0.29), (Group::Eye, 0.02), (Group::Hair, 0.09)];
/// Triangles of the player's own body: as many for arms, legs and trunk as 1,200 were, and a face that is one of the drawn nets.
pub const PLAYER_TRIANGLES: usize = 1400;
/// How many times larger than it is a thing counts there when triangles are shared out by surface, and limbs when they are given up.
/// Found by trying about 35 sets on all eight looks: `format/actor.md`.
const THING: f32 = 2.5;
/// Disconnected outfit/hand parts covering more than this share (times `THING`) are kept as `Group::Rest`
/// so locking them cannot exceed the actor's triangle budget and prune away the head or the whole body.
const MOST_THING_WEIGHT: f32 = 0.85;

fn unmark_full_suit(body: &mut Body) {
    if body.share_of_things() * THING > MOST_THING_WEIGHT {
        body.vertices.iter_mut().filter(|v| v.group == Group::Thing).for_each(|v| v.group = Group::Rest);
    }
}
const LEG: f32 = 1.05;
const FOOT: f32 = 2.1;
const HAND: f32 = 0.7;

struct Dressed {
    file: PartFile,
    part: Part,
}

pub fn make(people: &People, name: &str, options: &Options) -> Result<(Actor, Vec<String>), Box<dyn Error>> {
    make_person(people.game, &people.who(name)?, options)
}

pub fn make_person(game: &Game, who: &Person, options: &Options) -> Result<(Actor, Vec<String>), Box<dyn Error>> {
    make_person_styled(game, who, options, &Style::default())
}

pub fn make_person_styled(game: &Game, who: &Person, options: &Options, style: &Style) -> Result<(Actor, Vec<String>), Box<dyn Error>> {
    let ((actor, notes), ..) = build(game, who, options, style)?;
    Ok((actor, notes))
}

/// The same, and how near it is to the game's model, part by part.
pub fn measure(game: &Game, who: &Person, options: &Options) -> Result<(Actor, Vec<String>, Vec<Fit>), Box<dyn Error>> {
    let ((actor, notes), m, _) = build(game, who, options, &Style::default())?;
    Ok((actor, notes, fit::fits(&m)))
}

/// The same with the game's own model and its pictures, to look at them side by side.
pub fn beside(game: &Game, who: &Person, options: &Options) -> Result<(Actor, Vec<String>, Models, Vec<Image>), Box<dyn Error>> {
    beside_styled(game, who, options, &Style::default())
}

/// Like [`beside`], with optional room face upgrades; `pictures` stay untouched game textures.
pub fn beside_styled(game: &Game, who: &Person, options: &Options, style: &Style) -> Result<(Actor, Vec<String>, Models, Vec<Image>), Box<dyn Error>> {
    let ((actor, notes), m, uses) = build(game, who, options, style)?;
    let pictures = uses.iter().map(|u| u.image(game, who).unwrap_or_else(|_| Image::from_fn(8, 8, |_, _| [128, 128, 128, 255]))).collect();
    Ok((actor, notes, m, pictures))
}

type Built = ((Actor, Vec<String>), Models, Vec<Use>);

/// So much of an outline, in percent, may be wrong from any side without another try.
const FINE: f32 = 0.5;

/// Of what is seen from near, clothes and all, the way of making it that looks most like the game's from ahead, from behind and from both sides.
fn build(game: &Game, who: &Person, options: &Options, style: &Style) -> Result<Built, Box<dyn Error>> {
    let first = build_with(game, who, options, style, lining::GAPS[0])?;
    let closed = options.closed && !who.hands && !who.is_creature();
    if closed || who.hands || who.is_creature() {
        return Ok(first);
    }
    let pictures = first.2.iter().map(|u| u.image(game, who).unwrap_or_else(|_| Image::from_fn(8, 8, |_, _| [128, 128, 128, 255]))).collect::<Vec<_>>();
    let judge = Judge::new(&first.1.full, &pictures, &first.1.still, &first.1.bind);
    let wrong = |b: &Built| -> Result<(f32, bool), Box<dyn Error>> {
        let sides = judge.of(&b.0.0, &b.0.0.write()?)?;
        Ok((sides.iter().map(Verdict::wrong).sum(), sides.iter().all(|v| v.gone <= FINE && v.other <= FINE)))
    };
    let (mut least, fine) = wrong(&first)?;
    let mut best = first;
    for gap in lining::GAPS[1..].iter().filter(|_| !fine) {
        let other = build_with(game, who, options, style, *gap)?;
        let all = wrong(&other)?.0;
        if all < least {
            (best, least) = (other, all);
        }
    }
    best.0.1.push(format!("from the four sides together {least:.1} % of the outline are not as in the game"));
    Ok(best)
}

/// `gap`: as far apart may the two sides of a cloth be that become one.
fn build_with(game: &Game, who: &Person, options: &Options, style: &Style, gap: f32) -> Result<Built, Box<dyn Error>> {
    let mut notes = vec![];
    let (skeleton, scale) = (game.skeleton(&who.skeleton).map_err(|e| format!("{}: {e}", who.skeleton))?, who.scale);

    let clips = if who.hands { holds(game, &skeleton)? } else { clips(game, &skeleton, who, options.crouches, &mut notes) };
    let first = clips.first().ok_or("no animation was found")?;
    let base = base(scale);
    let rest = first.locals(0.0, &skeleton.locals);
    // Arms before the own eyes stand where they are for the camera of their skeleton.
    let camera = skeleton.find(CAMERA).filter(|_| who.hands);
    let stands = |c: &Clip, t: f32| {
        let locals = c.locals(t, &rest);
        let from = camera.map_or(base, |b| base.after(&world(&skeleton, &locals, &Transform::IDENTITY)[b].inverse()));
        world(&skeleton, &locals, &from)
    };
    // Where everything is in a few moments of each animation, and of acts that lift the arms; the first is the pose at rest.
    let wide: Vec<Clip> = gesture::WIDE.iter().filter(|_| !who.is_creature() && !who.hands).filter_map(|f| game.motion(f).ok()).map(|m| Clip::new(0, m, &skeleton)).collect();
    let some = |n: usize| -> Vec<Vec<Transform>> {
        let each = clips.iter().chain(&wide).flat_map(|c| (0..n).map(move |i| (c, c.length * i as f32 / n as f32)));
        each.map(|(c, t)| stands(c, t)).collect()
    };

    let mut dressed = vec![];
    for part in who.parts.clone() {
        let part_tags = game.shape_part_tags(&part.model);
        match game.model(&part.model).and_then(|m| shape::read_with_tags(m, &part_tags, true)) {
            Ok(file) => dressed.push(Dressed { file, part }),
            Err(e) => notes.push(format!("left out: {}: {e}", part.model)),
        }
    }
    // Only the player crouches.
    let whole_seen = options.crouches;
    let (mut body, mut uses, part, has_shell) = gather(game, &dressed, &skeleton, who, !whole_seen, style, &mut notes);
    if body.triangles.is_empty() {
        return Err("nothing of it can be drawn".into());
    }
    if who.hands {
        body.compact();
        body.tri_tags.fill(0); // no arm is lost before the own eyes
    }
    let read = (body.triangles.len(), body.vertices.len());

    body.join();
    if whole_seen {
        body.things(&part);
        unmark_full_suit(&mut body);
    }
    let full = body.clone();
    let orig_uses = uses.clone();
    if style.baked_light {
        bake_styled_textures(game, who, &full, &mut uses);
    }
    let closed = options.closed && !who.hands && !who.is_creature();
    let bare = |v: &Vertex| v.group == Group::Rest && uses[v.texture].complexion.is_some();
    let cloth = |v: &Vertex| v.group == Group::Rest && uses[v.texture].complexion.is_none() && !uses[v.texture].cutout;
    let (skin, hidden) = cover::undress(&mut body, &some(3), bare, cloth, |v, pose| facing(v, pose, &skeleton));
    notes.push(format!("{hidden} of {skin} triangles of skin are under cloth in every pose and left out"));
    let whole = body.clone();
    // A closed skin is made over what is outside anyway.
    let mut under = HashMap::new();
    if !closed && !who.hands && !who.is_creature() && gap > 0.0 {
        let outer = |v: &Vertex| matches!(v.group, Group::Rest | Group::Thing);
        let hand: Vec<bool> = skeleton.names.iter().map(|n| ["Hand", "Finger", "Thumb"].iter().any(|h| n.contains(h))).collect();
        let (doubles, inner) = lining::one_side(&mut body, &some(2), gap, |v| outer(v) && uses[v.texture].complexion.is_none() && !v.holds.iter().any(|h| hand[h.0]));
        under = cover::under(&body, &some(1)[0], |v| outer(v) && uses[v.texture].complexion.is_none(), |v| outer(v) && !v.keep, |v, pose| facing(v, pose, &skeleton));
        notes.push(format!("{doubles} triangles of cloth are there twice and {inner} are its inside: left out; {} places are under it", under.len()));
    }
    // What moves of a face comes on top: in a crowd it would leave too little for nose and cheeks.
    // Non-talker crowd bodies (< TALKER) give up lids and mouth so those triangles go to skull, headgear, and hands.
    let crowd = closed && options.triangles < TALKER;
    if crowd {
        clear_crowd_face(&mut body);
    }
    let had_face_moves = !crowd && body.vertices.iter().any(|v| v.group == Group::Face && v.shift[0].iter().any(|x| x.abs() > 1e-4))
        && body.vertices.iter().any(|v| v.group == Group::Face && v.shift[1].iter().any(|x| x.abs() > 1e-4));
    let shares = if whole_seen { SHARES_WHOLE } else if crowd { SHARES_CLOSED } else { SHARES };
    let moving = if !crowd && body.vertices.iter().any(|v| v.group == Group::Face && v.keep) { MOVING } else { 0 };
    let mut spared = 0;
    let head_part_path = who.parts.iter().find(|p| p.role == Role::Head).map(|p| p.model.as_str());
    shares.iter().for_each(|(group, share)| {
        let share = if *group == Group::Hair && has_shell { if whole_seen { 0.08 } else if crowd { 0.09 } else { 0.12 } } else { *share };
        let budget = (options.triangles as f32 * share) as usize + if *group == Group::Face { moving } else { 0 };
        if *group == Group::Hair && has_shell {
            body.lessen_kept(*group, budget);
        } else if let Some(net) = (*group == Group::Face && !who.is_creature()).then(|| put_net(game, &mut body, head_part_path, budget, crowd, &skeleton, &mut notes)).flatten() {
            spared = budget.saturating_sub(net) + if crowd { FEWER_FAR } else if closed { FEWER } else { 0 };
        } else if *group == Group::Face && style.shared_head && !crowd && !who.is_creature() {
            if !try_shared_head(game, &mut body, head_part_path, budget, &mut notes) {
                body.lessen(*group, budget);
            }
        } else {
            body.lessen(*group, budget);
        }
    });
    // What a net leaves of the head's share stays unused: nobody gets more triangles than without it.
    let fewer = Options { triangles: options.triangles - spared, ..options.clone() };
    if whole_seen {
        body.keep_neck();
    }
    let left = options.triangles as f32 * (1.0 - shares.iter().map(|s| s.1).sum::<f32>());
    body.lessen(Group::Thing, (left * body.share_of_things() * THING) as usize);
    if closed {
        let all = Options { triangles: (fewer.triangles + if crowd { BACK_FAR } else { BACK }).min(options.triangles), ..options.clone() };
        if !close(game, who, &full, &mut body, &mut uses, &skeleton, &some(1), &all, spared > 0, &mut notes) {
            // Then the layers, and all as it is for them: the body is gone by now, and the head has fewer triangles.
            let mut layers = build(game, who, &Options { closed: false, ..options.clone() }, style)?;
            layers.0.1.push("no closed skin could be made".into());
            return Ok(layers);
        }
        notes.push("one closed skin".into());
    }
    let mut keep: Vec<usize> = skeleton.find(HEAD).into_iter().collect();
    let held = skeleton.find(WEAPON).filter(|_| !who.is_creature());
    keep.extend(held);
    let neck_bone = skeleton.find(NECK).filter(|_| !who.is_creature());
    // Whatever people do while they talk turns these.
    let named: Vec<usize> = if who.is_creature() || who.hands { vec![] } else { gesture::BONES.iter().map_while(|n| skeleton.find(n)).collect() };
    keep.extend(skeleton.find(gesture::BELOW).filter(|_| !named.is_empty()).into_iter().chain(named.iter().copied()));
    // The arms before the own eyes do nothing in talks, but gloves have to find their hands.
    let hands: Vec<usize> = if who.hands { gesture::BONES.iter().filter(|n| n.ends_with(" Hand")).filter_map(|n| skeleton.find(n)).collect() } else { vec![] };
    keep.extend(&hands);
    keep.sort_unstable();
    keep.dedup();
    let poses = some(6);
    let before: std::collections::HashSet<usize> = body.vertices.iter().flat_map(|v| v.holds.iter().map(|h| h.0)).collect();
    let mut most = options.bones;
    if !style.hangs.is_empty() {
        let own: Option<Vec<usize>> = style.hangs.iter().map(|h| skeleton.find(h.lines().last()?)).collect();
        keep = own.ok_or("a bone of the other body is not in the skeleton")?;
        keep.sort_unstable();
        most = keep.len();
    }
    let bones = body.fold(&skeleton.parents, &poses, &keep, most);
    if !style.hangs.is_empty() && bones != keep {
        return Err("it does not hang on the bones of the other body alone".into());
    }
    let worst = |b: &Body| poses.iter().map(|p| distance(&whole, b, p)).fold((0.0f32, 0.0f32), |a, b| (a.0.max(b.0), a.1.max(b.1)));
    body.two_bones();
    body.weld();
    // The ends that a closed skin is cut at are flat and go round its rim.
    body.lessen_caps(4, |tag| !closed || tag & 7 == 2);
    let head = skeleton.find(HEAD).filter(|h| bones.contains(h));
    let neck = head.map(|h| skeleton.bind[h].translation);
    let mut larger: Vec<(usize, V3, f32)> = head.zip(neck).map(|(h, n)| (h, n, HEAD_DETAIL)).into_iter().collect();
    if whole_seen {
        let (leg, foot, hand) = if has_shell { (0.98, FOOT, 0.90) } else { (LEG, FOOT, HAND) };
        for (name, by) in [("Thigh", leg), ("Calf", leg), ("Foot", foot), ("Hand", hand)] {
            let both = ["L", "R"].iter().filter_map(|side| skeleton.find(&format!("Bip01 {side} {name}"))).filter(|b| bones.contains(b));
            larger.extend(both.map(|b| (b, skeleton.bind[b].translation, by)));
        }
    } else if !who.is_creature() {
        for (name, by) in [("Calf", 1.15), ("Foot", 1.5)] {
            let both = ["L", "R"].iter().filter_map(|side| skeleton.find(&format!("Bip01 {side} {name}"))).filter(|b| bones.contains(b));
            larger.extend(both.map(|b| (b, skeleton.bind[b].translation, by)));
        }
    }
    let error = if closed { 0.0 } else { body.simplify(fewer.triangles, &some(2), |v| std::array::from_fn(|k| {
        v.position[k] + larger.iter().map(|(b, from, by)| (v.position[k] - from[k]) * v.holds.iter().filter(|h| h.0 == *b).map(|h| h.1).sum::<f32>() * (by - 1.0)).sum::<f32>()
    })) };
    cover::draw_in(&mut body, &under, &skeleton.bind);
    let whole_skin = closed.then(|| wrap::pieces(&body, |v| uses[v.texture].path == CLOSED));
    if let Some((pieces, open)) = whole_skin { notes.push(format!("skins that hang together: {pieces}; open edges: {open}")) }
    notes.push(format!("{} bones of {} that hold something; {} triangles of {}, moved by {error:.2} units", bones.len(), before.len(), body.triangles.len(), read.0));
    // What closes an end is only drawn when something has come off.
    if body.tri_tags.iter().filter(|t| !closed || **t & CAP_BITS == 0).count() > options.triangles {
        notes.push("the triangle budget cannot be reached".into());
    }
    let off = worst(&body);
    notes.push(format!("in the worst pose the surface is {:.2} units from the game's on average, {:.2} at most", off.0, off.1));

    let mut actor = Actor { id: who.id, ..Default::default() };
    let slot = |b: usize| bones.binary_search(&b).expect("a bone that was kept");
    let above = |b: usize| {
        let mut p = skeleton.parents[b];
        while let Some(q) = p.filter(|q| bones.binary_search(q).is_err()) {
            p = skeleton.parents[q];
        }
        p
    };
    // A bone's own scale goes into the points, so that the console only turns and moves.
    let own = |w: &[Transform], b: usize| Transform { scale: 1.0, ..w[b] };
    let local = |w: &[Transform], b: usize| above(b).map_or(own(w, b), |p| own(w, p).inverse().after(&own(w, b)));
    let still = &poses[0];
    // In a model somebody looks along +y. An animal turns no head.
    let faces = |b: usize| [[0.0, 1.0, 0.0], [0.0, 0.0, 1.0]].map(|v| if who.is_creature() { [0.0; 3] } else { turn(&skeleton.bind[b].inverse().rotation, v) });
    let name = |b: usize| if hands.contains(&b) { gesture::BONES.iter().position(|n| *n == skeleton.names[b]) } else { named.iter().position(|n| *n == b) };
    actor.bones = bones.iter().map(|&b| Bone { parent: above(b).map(slot), role: if Some(b) == head { 1 } else if Some(b) == held { 2 } else if Some(b) == neck_bone { 3 } else { 0 }, faces: faces(b), name: name(b).map_or(0, |n| n as u8 + 1), at: local(still, b).translation }).collect();
    actor.hangs = bones.iter().map(|&b| {
        let mut way: Vec<&str> = std::iter::successors(Some(b), |b| skeleton.parents[*b]).map(|b| &skeleton.names[b][..]).collect();
        way.reverse();
        way.iter().map(|n| format!("{n}\n")).collect()
    }).collect();
    if who.hands {
        // Every way to hold is a pose that stands still, so together they are one animation, a pose a second.
        let poses = clips.iter().map(|c| {
            let w = stands(c, 0.0);
            body.vertices.iter().for_each(|v| actor.reach = actor.reach.max(length(at(&v.holds, &w))));
            bones.iter().map(|&b| { let l = local(&w, b); (to_quat(&l.rotation), l.translation) }).collect()
        }).collect();
        actor.animations.push(Animation { role: 0, loops: false, rate: 1.0, travel: [0.0; 2], poses });
    }
    let mut grows = 0.0f32;
    let raised = if who.hands { vec![] } else { raised(game, &skeleton, who, &mut notes) };
    let one_for_all = raised.is_empty();
    for c in clips.iter().filter(|c| !who.hands && (c.role != 3 || one_for_all)).chain(&raised) {
        // A round of a loop ends where it starts, so its last pose is not kept.
        let wanted = match c.role {
            4 | 5 | 8 if whole_seen => STILL_RATE_WHOLE,
            4 | 5 | 8 => STILL_RATE,
            6 | 7 => FIGHT_RATE,
            _ => RATE,
        };
        let steps = match c.role.checked_sub(HOLD) {
            Some(kind) => HOLD_POSES[kind as usize],
            None => ((c.length * wanted).round() as usize).max(1),
        };
        let count = if c.loops { steps } else { steps + 1 };
        let rate = if c.length > 0.0 { steps as f32 / c.length } else { wanted };
        let poses = (0..count).map(|i| {
            let w = stands(c, i as f32 / rate);
            bones.iter().for_each(|&b| grows = grows.max((w[b].scale / still[b].scale - 1.0).abs()));
            for v in &body.vertices {
                actor.reach = actor.reach.max(length(at(&v.holds, &w)));
            }
            bones.iter().map(|&b| {
                let l = local(&w, b);
                (to_quat(&l.rotation), l.translation)
            }).collect()
        }).collect();
        actor.animations.push(Animation { role: c.role, loops: c.loops, rate, travel: c.travel(scale), poses });
    }
    if grows > 0.03 {
        notes.push(format!("a bone changes its size by {:.0}% in an animation, not here", grows * 100.0));
    }
    // Between two poses, and between two animations, a point can be a little farther out.
    actor.reach *= 1.05;

    // What lies at one place is one point, but for the two sides of a cloth: they face away from each other.
    let mut points: HashMap<Vec<u32>, Vec<(usize, V3)>> = HashMap::new();
    let place_of: Vec<usize> = body.vertices.iter().map(|v| {
        let holds: Vec<Hold> = v.holds.iter().map(|h| Hold { bone: slot(h.0), weight: h.1, at: h.2.map(|p| p * still[h.0].scale) }).collect();
        let size = head.map_or(1.0, |h| still[h].scale);
        let shift = v.shift.map(|s| s.map(|x| x * size));
        // Lips that lie on each other are two points: one of them goes down. Keep cap and unlit points separate from body points.
        let unlit = uses[v.texture].unlit;
        let key = holds
            .iter()
            .flat_map(|h| [h.bone as u32, h.weight.to_bits()].into_iter().chain(h.at.map(f32::to_bits)))
            .chain(shift.as_flattened().iter().map(|x| (x + 0.0).to_bits()))
            .chain([u32::from(v.group == Group::Cap), u32::from(unlit)])
            .collect();
        let n = facing(v, still, &skeleton);
        let here = points.entry(key).or_default();
        if let Some(p) = here.iter_mut().find(|p| dot(p.1, n) > -0.2 * length(p.1)) {
            p.1 = std::array::from_fn(|k| p.1[k] + n[k]);
            return p.0;
        }
        actor.points.push(Point { first: holds[0], second: holds.get(1).copied(), normal: [0.0; 3], shift, unlit });
        here.push((actor.points.len() - 1, n));
        actor.points.len() - 1
    }).collect();
    for (i, n) in points.into_values().flatten() {
        let p = &mut actor.points[i];
        let own = turn(&still[bones[p.leading()]].inverse().rotation, n);
        p.normal = own.map(|v| v / length(own).max(1e-6));
    }
    let used = pictures(game, &mut body, still, head, &uses, who, options, style, &mut actor, &mut notes);
    let has_tags = body.tri_tags.len() == body.triangles.len();
    for (ti, t) in body.triangles.iter().enumerate() {
        let Some((tex_slot, spot)) = used[body.vertices[t[0] as usize].texture] else { continue };
        let tile = sheet::tile(t.map(|i| body.vertices[i as usize].uv));
        let corner = |i: u32| {
            let v = &body.vertices[i as usize];
            Corner { point: place_of[i as usize], uv: spot.uv(std::array::from_fn(|k| v.uv[k] - tile[k])), color: v.color.map(|c| (c * 128.0).round().clamp(0.0, BRIGHTEST) as u8) }
        };
        actor.triangles.push((tex_slot, t.map(corner)));
        if has_tags {
            actor.triangle_tags.push(body.tri_tags[ti]);
        }
    }
    actor.height = body.vertices.iter().map(|v| at(&v.holds, still)[2]).fold(0.0, f32::max);
    let opens_now = actor.points.iter().filter(|p| p.shift[0].iter().any(|x| x.abs() > 1e-4)).count();
    let shuts_now = actor.points.iter().filter(|p| p.shift[1].iter().any(|x| x.abs() > 1e-4)).count();
    if style.shared_head && (actor.points.len() > MOST_POINTS || (had_face_moves && (opens_now == 0 || shuts_now == 0))) {
        return build_with(game, who, options, &Style { shared_head: false, ..style.clone() }, gap);
    }
    // With a net as many as it would have with what the net leaves: or somebody would keep triangles that were too many without it.
    let points = actor.points.len() * options.triangles / fewer.triangles;
    if points > MOST_POINTS && options.triangles > MOST_POINTS / 2 {
        return build_with(game, who, &Options { triangles: options.triangles * 9 / 10, ..options.clone() }, style, gap);
    }
    Ok(((actor, notes), Models { full, dressed: whole, made: body, still: poses.into_iter().next().unwrap_or_default(), bones: skeleton.names.clone(), bind: skeleton.bind.clone() }, orig_uses))
}

/// How many times larger than they are these count when the closed skin gives up triangles.
const LARGER: [(&str, f32); 4] = [("Hand", 2.0), ("Foot", 1.5), ("UpperArm", 1.4), ("Forearm", 1.15)];
/// Extra shoulder weight on crowd bodies (< TALKER) so hand priority does not collapse the shoulder into a spike.
const LARGER_CROWD_SHOULDER: (&str, f32) = ("Clavicle", 1.5);
const LARGER_HAT: f32 = 2.0;
/// What a net leaves of the head's share is not used, for its points are less often shared. A closed skin shares all of its own and gets so many back:
/// near by, and as one of a crowd, but never more than were ordered. What closes an end is not counted: it is only drawn when something has come off.
const BACK: usize = 24;
const BACK_FAR: usize = 4;
/// What a picture of a closed skin is called.
const CLOSED: &str = "a closed skin";
/// Who has as many triangles is talked to, and keeps the whole face.
const TALKER: usize = 800;
/// Shares of the head of others whose skin is closed: the skin gets what is saved.
const SHARES_CLOSED: [(Group, f32); 4] = [(Group::Mouth, 0.02), (Group::Face, 0.29), (Group::Eye, 0.02), (Group::Hair, 0.09)];

/// Puts a closed skin in the place of everything but the head and what sits on it. `full`: all of the game's; `body`: with the head finished.
#[allow(clippy::too_many_arguments)]
fn close(game: &Game, who: &Person, full: &Body, body: &mut Body, uses: &mut Vec<Use>, skeleton: &Skeleton, poses: &[Vec<Transform>], options: &Options, open: bool, notes: &mut Vec<String>) -> bool {
    let head = skeleton.find(HEAD);
    // A hat, a helmet or glasses: what hangs together and moves only with the head. A collar does not.
    let hat = full.alone(|v| v.group == Group::Rest && v.holds.iter().all(|h| Some(h.0) == head));
    let worn = |b: &Body, t: [u32; 3]| { let v = &b.vertices[t[0] as usize]; v.group == Group::Rest && hat.contains(&v.position.map(|x| (x + 0.0).to_bits())) };
    let is_hat = |i: usize| worn(full, full.triangles[i]);
    let is_in = |i: usize| { let t = full.triangles[i]; full.vertices[t[0] as usize].group == Group::Rest && !worn(full, t) };
    let lid = |i: usize| full.vertices[full.triangles[i][0] as usize].group == Group::Face;
    let mut images: Vec<Option<Image>> = vec![None; uses.len()];
    for i in (0..full.triangles.len()).filter(|&i| is_in(i) || is_hat(i)) {
        let t = full.vertices[full.triangles[i][0] as usize].texture;
        if images[t].is_none() { images[t] = uses[t].image(game, who).ok() }
    }
    let paints: Vec<Option<Paint>> = images.iter().enumerate().map(|(t, i)| i.as_ref().map(|image| Paint { image, skin: uses[t].complexion.is_some() })).collect();
    // What stays: the head, what is on it, and what closes it when it comes off.
    let stays: Vec<bool> = body.triangles.iter().zip(&body.tri_tags).map(|(t, tag)| match body.vertices[t[0] as usize].group { Group::Rest => false, Group::Cap => tag & 7 == 2, _ => true }).collect();
    let mut keep = stays.iter();
    body.triangles.retain(|_| *keep.next().expect("one each"));
    let mut keep = stays.iter();
    body.tri_tags.retain(|_| *keep.next().expect("one each"));
    let heads = body.tri_tags.iter().filter(|t| **t & CAP_BITS == 0).count();
    let extra_shoulder = (options.triangles < TALKER).then_some(LARGER_CROWD_SHOULDER);
    let larger: Vec<(usize, V3, f32)> = LARGER.iter().copied().chain(extra_shoulder).flat_map(|(n, by)| ["L", "R"].map(|s| (format!("Bip01 {s} {n}"), by))).chain([(HEAD.into(), LARGER_HAT)]).filter_map(|(n, by)| skeleton.find(&n).map(|b| (b, skeleton.bind[b].translation, by))).collect();
    let detail = |v: &Vertex| -> V3 { std::array::from_fn(|k| v.position[k] + larger.iter().map(|(b, from, by)| (v.position[k] - from[k]) * v.holds.iter().filter(|h| h.0 == *b).map(|h| h.1).sum::<f32>() * (by - 1.0)).sum::<f32>()) };
    let budget = options.triangles.saturating_sub(heads);
    let Some(made) = wrap::wrap(full, &is_in, &is_hat, &lid, skeleton, poses, budget, uses.len(), &paints, &detail, open) else { return false };
    notes.push(format!("{heads} triangles of head, {} of skin", made.body.triangles.len()));
    put_on(body, made.body);
    uses.extend(made.pictures.into_iter().zip(made.shares).zip(made.worn).map(|((p, share), worn)| Use { path: CLOSED.into(), cutout: p.rgba.iter().any(|c| c[3] == 0), dye: None, complexion: None, made: Some(p), share, worn, unlit: false, shine: [0.0; 3], glow: None }));
    true
}

/// The skin in place of the clothes, whose points go: a sheet of it has the same places in the same picture, and would be joined to them, with the light
/// of whichever side of the cloth came first.
fn put_on(body: &mut Body, skin: Body) {
    let first = body.vertices.len() as u32;
    body.vertices.extend(skin.vertices);
    body.triangles.extend(skin.triangles.iter().map(|t| t.map(|i| i + first)));
    body.tri_tags.extend(skin.tri_tags);
    body.compact();
}

/// Poses a second for who sits or lies: they hardly move, and the loops are long.
const STILL_RATE: f32 = 5.0;
/// The player's file has more poses than others, and every one is 480 bytes.
const STILL_RATE_WHOLE: f32 = 4.0;
/// For blows and hits, which everybody has and few are seen in.
const FIGHT_RATE: f32 = 10.0;

/// With a weapon raised the body hardly moves. So many poses are enough that no joint is ever more than a unit from where the game has it; bare fists
/// and long blades swing more and have eight, with which a joint is up to four units off for a moment.
pub const HOLD_POSES: [usize; 10] = [8, 6, 8, 2, 2, 2, 2, 2, 6, 6];
/// The role of the first of them, as `ANIMATION_HOLD` in `runtime/core/skin.h`.
pub const HOLD: u32 = 10;

/// How a body holds each kind of weapon, in place of the one movement for all.
fn raised(game: &Game, skeleton: &Skeleton, who: &Person, notes: &mut Vec<String>) -> Vec<Clip> {
    let all: Result<Vec<Clip>, String> = (HOLD..).zip(game.moves(who).holds).map(|(role, path)| Ok(Clip::new(role, game.motion(&path).map_err(|e| format!("{path}: {e}"))?, skeleton))).collect();
    all.unwrap_or_else(|e| { notes.push(format!("every weapon is held as a rifle: {e}")); vec![] })
}

/// The ways to hold a weapon before the own eyes: all of them, or the place of a pose would say nothing.
fn holds(game: &Game, skeleton: &Skeleton) -> Result<Vec<Clip>, String> {
    game.holds().iter().map(|path| Ok(Clip::new(0, game.motion(path).map_err(|e| format!("{path}: {e}"))?, skeleton))).collect()
}

/// Idle first, then what else there is.
fn clips(game: &Game, skeleton: &Skeleton, who: &Person, crouches: bool, notes: &mut Vec<String>) -> Vec<Clip> {
    let moves = game.moves(who);
    let mut found = vec![("idle", moves.idle), ("walk", moves.walk), ("run", moves.run), ("aim", moves.aim), ("sit", moves.sit), ("lie", moves.lie), ("strike", moves.strike), ("be hit", moves.hit)];
    if crouches {
        found.extend(["crouch", "creep"].into_iter().zip(moves.crouch));
    }
    let mut out = vec![];
    for (role, (name, path)) in found.into_iter().enumerate() {
        let Some(path) = path else {
            notes.push(format!("no animation to {name}"));
            continue;
        };
        match game.motion(&path) {
            Ok(motion) => {
                let clip = Clip::new(role as u32, motion, skeleton);
                notes.push(format!("{name}: {:.2} s, {} bones moved, {}", clip.length, clip.tracks(), if clip.loops { "goes round" } else { "once" }));
                out.push(clip);
            }
            Err(e) => notes.push(format!("{path}: {e}")),
        }
    }
    out
}

const CAP_BITS: u32 = (1 << 3) | (1 << 4);

/// One shape as this person has it.
struct Worn<'a> {
    part: &'a Part,
    /// Which of the files.
    from: usize,
    shape: &'a shape::Shape,
    name: &'a str,
    /// Default severing tag for untagged triangles in this shape (`2` for head/hat/hair/eyes/mouth).
    default_tag: u32,
    hung: shape::Hung,
    /// Its places in the picture, which is not the game's for a head.
    uvs: Vec<[f32; 2]>,
    /// `Vertex::shift` of each.
    shifts: Vec<[V3; 2]>,
    look: Use,
}

/// Everything drawn, in one body, the pictures it uses, and for each vertex the number of the file it is from. `talks`: its face can move.
fn gather(game: &Game, dressed: &[Dressed], skeleton: &Skeleton, who: &Person, talks: bool, style: &Style, notes: &mut Vec<String>) -> (Body, Vec<Use>, Vec<usize>, bool) {
    let mut worn: Vec<Worn> = vec![];
    let (mut bare, mut blended) = (0, 0);
    let mut lost = std::collections::BTreeSet::new();
    for (from, Dressed { file, part }) in dressed.iter().enumerate() {
        blended += file.blended;
        for shape in &file.shapes {
            let read = &file.model.shapes[shape.number];
            if !who.shows(part, &file.model, read) {
                continue;
            }
            let Some((path, complexion)) = who.picture(part, &file.model, read).filter(|p| game.exists(&p.0)) else {
                bare += 1;
                continue;
            };
            let look = Use {
                path,
                cutout: shape.cutout,
                dye: who.hair_color.filter(|_| read.material.hair),
                complexion,
                made: None,
                share: if shape.unlit { FACE } else { 1.0 },
                worn: false,
                unlit: shape.unlit,
                shine: shape.shine,
                glow: shape.glow.clone(),
            };
            let moved = game.face(who, part, read);
            let hung = file.hang(shape, moved.as_deref(), skeleton, !who.is_creature());
            lost.extend(hung.lost.iter().cloned());
            let moves = Some(HEAD).filter(|_| talks && part.role != Role::Worn).and_then(|h| skeleton.find(h)).zip(game.moves_of_face(who, part, read));
            let shifts = moves.map_or(vec![[[0.0; 3]; 2]; hung.positions.len()], |(head, moves)| {
                let own = skeleton.bind[head].inverse();
                let from = moved.as_deref().unwrap_or(&shape.positions);
                let there = moves.map(|m| {
                    let to: Vec<V3> = from.iter().zip(&m).map(|(p, d)| std::array::from_fn(|k| p[k] + d[k])).collect();
                    file.hang(shape, Some(&to), skeleton, !who.is_creature()).positions
                });
                (0..hung.positions.len()).map(|v| std::array::from_fn(|k| turn(&own.rotation, sub(there[k][v], hung.positions[v])).map(|x| x * own.scale))).collect()
            });
            let head_bone = skeleton.find(HEAD);
            let default_tag = match part.role {
                Role::Hair if !talks => 2 | crate::file::BATCH_HAIR,
                Role::Head | Role::Eye | Role::Mouth | Role::Hair | Role::HeadPart => 2,
                Role::Worn if !who.is_creature() && (file.model.bone.as_deref() == Some(HEAD) || (head_bone.is_some() && hung.holds.iter().all(|hs| hs.len() == 1 && Some(hs[0].0) == head_bone))) => 2,
                _ => 0,
            };
            worn.push(Worn { part, from, shape, name: &read.name, default_tag, hung, shifts, uvs: shape.uvs.clone(), look });
        }
    }
    for (n, what) in [(bare, "shapes without a texture left out"), (blended, "shapes that multiply what is behind them left out"), (lost.len(), "bones are not in the skeleton")] {
        if n > 0 {
            notes.push(format!("{n} {what}"));
        }
    }
    let mut triangles: Vec<Vec<[u32; 3]>> = worn.iter().map(|w| w.shape.triangles.clone()).collect();
    if who.hands {
        arms(&worn, skeleton, &mut triangles);
    }
    let mut features = None;
    let mut other: Option<(usize, Vec<u32>)> = None;
    let mut has_shell = false;
    if let Some(head) = worn.iter().position(|w| w.part.role == Role::Head) {
        match paint(game, who, &worn, head, style) {
            Ok((picture, standing, found, shell)) => {
                has_shell = shell;
                worn[head].look.made = Some(found.widen(&picture, &mut worn[head].uvs));
                features = Some(found);
                let count = |t: &[Vec<[u32; 3]>]| t.iter().map(Vec::len).sum::<usize>();
                let before = count(&triangles);
                standing.into_iter().for_each(|(i, t)| triangles[i] = t);
                notes.push(format!("{} triangles of hair and beard are painted on the skin", before - count(&triangles)));
            }
            Err(e) => notes.push(format!("nothing is painted on the head: {e}")),
        }
        other = face::halves(&worn[head].shape.positions, &worn[head].shape.uvs).map(|h| (head, h));
        if other.is_none() {
            notes.push("the two halves of the face are not alike".into());
        } else if style.split_sheet.is_none() {
            let h = &mut worn[head];
            if let Some(pic) = h.look.made.as_ref() {
                if let Some(diff) = face::mirror_half_if_symmetric(pic, &mut h.uvs, &triangles[head], 12.0) {
                    notes.push(format!("mirrored face half (diff {diff:.2}/255)"));
                }
            }
        }
    }

    let mut body = Body::default();
    let mut uses: Vec<Use> = vec![];
    let (mut head_at, mut from) = (None, vec![]);
    for (i, w) in worn.into_iter().enumerate() {
        let texture = uses.iter().position(|u| *u == w.look).unwrap_or_else(|| {
            uses.push(w.look.clone());
            uses.len() - 1
        });
        let first = body.vertices.len() as u32;
        if w.part.role == Role::Head {
            head_at = Some(first as usize);
        }
        let group = match w.part.role {
            Role::Head => Group::Face,
            Role::Eye => Group::Eye,
            Role::Mouth => Group::Mouth,
            Role::Hair | Role::HeadPart => Group::Hair,
            _ => Group::Rest,
        };
        let half = other.as_ref().filter(|o| o.0 == i).map(|o| &o.1);
        let push_vertex = |body: &mut Body, v: usize, group: Group, keep: bool, other_v: Option<(u32, f32)>| {
            body.vertices.push(Vertex {
                position: w.hung.positions[v], drawn: features.as_ref().filter(|_| group == Group::Face).map_or(w.hung.positions[v], |f| f.drawn(w.hung.positions[v])),
                normal: w.hung.normals[v], uv: w.uvs[v], color: w.shape.colors[v], texture, holds: w.hung.holds[v].clone(), group, keep, shift: w.shifts[v],
                other: other_v,
            });
        };
        let mut cap_remap: HashMap<u32, u32> = HashMap::new();
        let mut has_normal = false;
        let mut shape_tag_map: HashMap<[u32; 3], u32> = HashMap::new();
        let sorted_key = |mut t: [u32; 3]| {
            t.sort_unstable();
            t
        };
        for (ti, &t) in w.shape.triangles.iter().enumerate() {
            let tag = w.shape.tags.get(ti).copied().unwrap_or(0);
            let mut merged = if tag == 0 { w.default_tag } else { tag };
            if w.look.unlit && merged & CAP_BITS == 0 {
                merged |= crate::file::BATCH_UNLIT;
            }
            shape_tag_map.insert(sorted_key(t), merged);
        }
        for &t in &triangles[i] {
            let tag = shape_tag_map.get(&sorted_key(t)).copied().unwrap_or(w.default_tag);
            if tag & CAP_BITS == 0 {
                has_normal = true;
            }
        }
        if has_normal {
            for v in 0..w.hung.holds.len() {
                push_vertex(&mut body, v, group, w.look.unlit, half.map(|h| (h[v] + first, w.shape.positions[v][0])));
            }
            from.resize(body.vertices.len(), w.from);
        }
        for &t in &triangles[i] {
            let tag = shape_tag_map.get(&sorted_key(t)).copied().unwrap_or(w.default_tag);
            if tag & CAP_BITS != 0 {
                let mapped = t.map(|v| {
                    *cap_remap.entry(v).or_insert_with(|| {
                        let idx = body.vertices.len() as u32;
                        push_vertex(&mut body, v as usize, Group::Cap, true, None);
                        from.push(w.from);
                        idx
                    })
                });
                body.triangles.push(mapped);
            } else {
                body.triangles.push(t.map(|v| v + first));
            }
            body.tri_tags.push(tag);
        }
    }
    if let (true, Some(f), Some(first)) = (talks, &features, head_at) {
        keep_edges(&mut body, f, first);
    }
    (body, uses, from, has_shell)
}

/// Leaves of every model what is an arm; what closes the body where a limb was cut off is none.
fn arms(worn: &[Worn], skeleton: &Skeleton, triangles: &mut [Vec<[u32; 3]>]) {
    for from in 0..worn.iter().map(|w| w.from + 1).max().unwrap_or(0) {
        let own: Vec<usize> = (0..worn.len()).filter(|&i| worn[i].from == from).collect();
        let all: Vec<Vec<[u32; 3]>> = own.iter().map(|&i| {
            let cap = |k: usize| worn[i].shape.tags.get(k).is_some_and(|t| t & CAP_BITS != 0);
            triangles[i].iter().enumerate().filter(|(k, _)| !cap(*k)).map(|(_, t)| *t).collect()
        }).collect();
        let names: Vec<&str> = own.iter().map(|&i| worn[i].name).collect();
        let top = |i: usize, v: u32| worn[own[i]].hung.holds[v as usize].iter().max_by(|a, b| a.1.total_cmp(&b.1)).map_or(String::new(), |h| skeleton.names[h.0].clone());
        own.iter().zip(Person::arms(&names, &all, top)).for_each(|(&i, t)| triangles[i] = t);
    }
}

/// How many points of the lower lip, the upper one, the upper lid and the lower one are never given up on each half of a face.
const EDGES: [usize; 4] = [6, 5, 9, 4];
/// Points of a lip that are nearer to each other sideways are one over the other, in units.
const COLUMN: f32 = 0.12;
/// How far behind the edge of a lip its back is kept, in units.
const BEHIND: std::ops::Range<f32> = 0.2..0.9;
/// Two lips that touch are at most so far apart, in units.
const TOUCH: f32 = 0.35;

/// Lips and lids are little surface; without this the mouth opens to a point, or not at all, and lids leave a gap.
fn keep_edges(body: &mut Body, features: &face::Features, first: usize) {
    let face: Vec<Vertex> = body.vertices[first..].iter().filter(|v| v.group == Group::Face).cloned().collect();
    let half = |i: &usize| face[*i].other.is_none_or(|o| o.1 > -0.05);
    let far = |i: usize, k: usize| length(face[i].shift[k]);
    let most = |all: &[usize], k| all.iter().map(|&i| far(i, k)).fold(0.0, f32::max);
    let (opens, shuts) = (most(&features.lips, 0), (0..face.len()).map(|i| far(i, 1)).fold(0.0, f32::max));
    // The mouth is where skin that goes down lies on skin that stays, both looking ahead.
    let ahead = |i: usize| face[i].normal[1] > 0.4;
    let near: Vec<usize> = (0..face.len()).filter(|i| half(i) && ahead(*i) && features.lips.iter().any(|&l| length(sub(face[l].position, face[*i].position)) < 1.5)).collect();
    let (goes, stays): (Vec<usize>, Vec<usize>) = near.iter().filter(|&&i| far(i, 0) > 0.5 * opens || far(i, 0) < 0.3 * opens).partition(|&&i| far(i, 0) > 0.4 * opens);
    let touch = |of: &[usize], other: &[usize]| -> Vec<usize> { of.iter().copied().filter(|&i| other.iter().any(|&o| length(sub(face[i].position, face[o].position)) < TOUCH)).collect() };
    // Of each lip the ridge: what is behind it or on its outside would leave a slope from the corner of the mouth to its middle.
    let ridge = |of: Vec<usize>, up: f32| -> Vec<usize> {
        let p = |i: usize| face[i].position;
        of.iter().copied().filter(|&i| !of.iter().any(|&o| (p(o)[0] - p(i)[0]).abs() < COLUMN && (p(o)[2] - p(i)[2]) * up > 0.02)).collect()
    };
    // The edge of an upper lid, before and behind, and of the lower one what it comes to lie on. A head's bone has up, ahead and aside in this order.
    let falls: Vec<usize> = (0..face.len()).filter(|i| half(i) && far(*i, 1) > 0.6 * shuts).collect();
    let shut = |i: usize| { let (p, s) = (face[i].position, face[i].shift[1]); [p[0], p[1] + s[1], p[2] + s[0]] };
    let rests: Vec<usize> = (0..face.len()).filter(|i| half(i) && ahead(*i) && far(*i, 1) < 0.1 * shuts && falls.iter().any(|&f| length(sub(shut(f), face[*i].position)) < TOUCH)).collect();
    let places: Vec<V3> = face.iter().map(|v| v.position).collect();
    let mut kept = [ridge(touch(&goes, &stays), 1.0), ridge(touch(&stays, &goes), -1.0), falls, ridge(rests, 1.0)].iter().zip(EDGES).flat_map(|(of, n)| face::spread(&places, of, n)).collect::<Vec<_>>();
    // What is behind a lip bends with it: straight from the corner to the middle it would stand in the open mouth.
    let behind = |r: usize| (0..face.len()).filter(|&i| {
        let d = sub(face[r].position, face[i].position);
        half(&i) && d[0].abs() < 2.0 * COLUMN && BEHIND.contains(&d[1]) && d[2].abs() < 0.6 && (far(i, 0) > 0.4 * opens) == (far(r, 0) > 0.4 * opens)
    }).min_by(|a, b| length(sub(places[*a], places[r])).total_cmp(&length(sub(places[*b], places[r]))));
    let lips: Vec<usize> = kept.iter().copied().filter(|i| goes.contains(i) || stays.contains(i)).filter_map(behind).collect();
    kept.extend(lips);
    let both = kept.iter().flat_map(|&i| [Some(i + first), face[i].other.map(|o| o.0 as usize)]).flatten();
    let at: std::collections::HashSet<[u32; 3]> = both.map(|i| body.vertices[i].position.map(f32::to_bits)).collect();
    body.vertices.iter_mut().filter(|v| v.group == Group::Face && at.contains(&v.position.map(f32::to_bits))).for_each(|v| v.keep = true);
}

/// The picture of a head with brows, beard, short hair and the light on it, what is left of the shapes that were painted, and
/// where eyes and mouth are.
#[allow(clippy::type_complexity)]
fn paint(game: &Game, who: &Person, worn: &[Worn], head: usize, style: &Style) -> Result<(Image, Vec<(usize, Vec<[u32; 3]>)>, face::Features, bool), String> {
    let layers: Vec<usize> = (0..worn.len()).filter(|&i| matches!(worn[i].part.role, Role::HeadPart | Role::Hair)).collect();
    let pictures = layers.iter().map(|&i| worn[i].look.image(game, who)).collect::<Result<Vec<_>, _>>()?;
    let skin = worn[head].look.image(game, who)?;
    let surface = |i: usize, picture| Surface { positions: &worn[i].hung.positions, normals: &worn[i].hung.normals, uvs: &worn[i].shape.uvs, triangles: &worn[i].shape.triangles, picture };
    let of_head = surface(head, &skin);
    let over: Vec<Surface> = layers.iter().zip(&pictures).map(|(&i, p)| surface(i, p)).collect();
    let eyes: Vec<V3> = worn.iter().filter(|w| w.part.role == Role::Eye).map(|w| {
        let side = |k: usize| w.hung.positions.iter().fold((f32::MAX, f32::MIN), |a, p| (a.0.min(p[k]), a.1.max(p[k])));
        std::array::from_fn(|k| (side(k).0 + side(k).1) / 2.0)
    }).collect();
    let shells: Vec<bool> = layers.iter().zip(&over).map(|(&i, s)| worn[i].part.role == Role::Hair && face::is_shell(&of_head, s)).collect();
    let bumps = worn[head].look.path.strip_suffix(".dds").and_then(|p| game.picture(&format!("{p}_n.dds"), 512).ok());
    let bumps = bumps.map(|Picture { width, height, rgba }| Image { width, height, rgba });
    let slope_fn = if style.baked_light { slope_room } else { slope };
    let mut picture = face::paint_over(&of_head, &over, &shells, &eyes, bumps.as_ref(), slope_fn);
    if style.baked_light {
        let (strength, reach, floor) = SHADE_OF_FACE;
        let occluders: Vec<[V3; 3]> = worn.iter().flat_map(|w| w.shape.triangles.iter().map(|t| t.map(|i| w.hung.positions[i as usize]))).collect();
        if !eyes.is_empty() {
            let mouth_mask = mouth_mask(&eyes);
            face::bake_ao_and_bump_masked(&mut picture, &worn[head].hung.positions, &worn[head].hung.normals, &worn[head].shape.uvs, &worn[head].shape.triangles, &occluders, None, None, strength, reach, floor, Some(&mouth_mask));
        } else {
            face::bake_ao_and_bump(&mut picture, &worn[head].hung.positions, &worn[head].hung.normals, &worn[head].shape.uvs, &worn[head].shape.triangles, &occluders, None, None, strength, reach, floor);
        }
    }
    let features = face::features(&of_head, &eyes);
    let kept = layers.iter().zip(&over).zip(&shells).map(|((&i, s), &shell)| (i, if shell { s.triangles.to_vec() } else { face::standing(&of_head, s) })).collect();
    Ok((picture, kept, features, shells.into_iter().any(|s| s)))
}

/// How much of the shade of what is near a place of the face gets: none around the mouth and under the nose, all of it on the cheeks and
/// behind. `eyes`: their middles, in the pose the files were made in, where a person looks along +y.
fn mouth_mask(eyes: &[V3]) -> impl Fn(V3) -> f32 + Sync + use<> {
    let [ex, ey, ez]: V3 = std::array::from_fn(|k| eyes.iter().map(|e| e[k]).sum::<f32>() / eyes.len().max(1) as f32);
    move |at: V3| {
        if at[1] < ey - 1.5 { return 1.0; }
        let aside = ((at[0] - ex).abs() - 3.2).max(0.0);
        let above = (at[2] - (ez - 1.2)).max(0.0);
        let below = ((ez - 8.2) - at[2]).max(0.0);
        (aside.max(above).max(below) / 1.4).clamp(0.0, 1.0)
    }
}

/// Tuned micro-relief from normal maps for room faces (gentle contrast that does not crush dark skin).
pub fn slope_room(bent: V3, n: V3) -> f32 {
    let light = |n: V3| 0.70 + 0.34 * n[2] + 0.14 * n[1];
    (light(bent) / light(n)).clamp(0.60, 1.35)
}

/// The shade that people in rooms have in folds and under a chin: how strong, from how far away, and what is left of the light at least. The game has
/// none, and with twice as much they were darker than it by up to 18 of 255 and less like it.
const SHADE_OF_FACE: (f32, f32, f32) = (0.20, 10.0, 0.80);
const SHADE_OF_CLOTH: (f32, f32, f32) = (0.25, 12.0, 0.75);

/// Applies `_n.dds` bump relief and gentle geometric AO to non-head textures (skipping unlit and head already painted).
fn bake_styled_textures(game: &Game, who: &Person, full: &Body, uses: &mut [Use]) {
    let occluders: Vec<[V3; 3]> = full.triangles.iter().map(|t| t.map(|i| full.vertices[i as usize].position)).collect();
    let positions: Vec<V3> = full.vertices.iter().map(|v| v.position).collect();
    let normals: Vec<V3> = full.vertices.iter().map(|v| v.normal).collect();
    let uvs: Vec<[f32; 2]> = full.vertices.iter().map(|v| v.uv).collect();
    for (ti, u) in uses.iter_mut().enumerate() {
        if u.unlit || u.path == CLOSED || u.made.is_some() {
            continue;
        }
        let tris: Vec<[u32; 3]> = full.triangles.iter().copied().filter(|t| full.vertices[t[0] as usize].texture == ti).collect();
        if tris.is_empty() {
            continue;
        }
        let Ok(mut img) = u.image(game, who) else { continue };
        let bumps = (!u.cutout)
            .then(|| u.path.strip_suffix(".dds").and_then(|p| game.picture(&format!("{p}_n.dds"), 512).ok()))
            .flatten()
            .map(|Picture { width, height, rgba }| Image { width, height, rgba });
        // Strands of hair would shade each other, and the more the more there are: nothing is left of its colour.
        let (strength, reach, floor) = if u.cutout { (0.0, 0.0, 1.0) } else { SHADE_OF_CLOTH };
        let slope_ref: Option<&dyn Fn(V3, V3) -> f32> = bumps.as_ref().map(|_| &slope_room as &dyn Fn(V3, V3) -> f32);
        face::bake_ao_and_bump(&mut img, &positions, &normals, &uvs, &tris, &occluders, bumps.as_ref(), slope_ref, strength, reach, floor);
        u.made = Some(img);
    }
}

/// Splits a symmetric head's triangles into right-half (`sum(x) > 0`) and exact midline (`sum(x) == 0`) triangles
/// without dropping or duplicating center triangles.
fn split_right_and_midline(triangles: &[[u32; 3]], positions: &[V3], halves: &[u32]) -> (Vec<[u32; 3]>, Vec<[u32; 3]>) {
    use std::collections::HashSet;
    let sorted = |mut t: [u32; 3]| { t.sort_unstable(); t };
    let mirror = |t: [u32; 3]| [t[0], t[2], t[1]].map(|i| halves[i as usize]);
    let mut seen: HashSet<[u32; 3]> = HashSet::new();
    let mut right = Vec::new();
    let mut midline = Vec::new();
    for &t in triangles {
        let sx: f32 = t.iter().map(|&i| positions[i as usize][0]).sum();
        if sx > 0.0 {
            right.push(t);
            seen.insert(sorted(t));
            seen.insert(sorted(mirror(t)));
        }
    }
    for &t in triangles {
        let sx: f32 = t.iter().map(|&i| positions[i as usize][0]).sum();
        if sx == 0.0 && seen.insert(sorted(t)) {
            seen.insert(sorted(mirror(t)));
            midline.push(t);
        }
    }
    (right, midline)
}

/// Deterministic FNV-1a hash of the `keep` mask over `[first_face..first_face + n_base]`.
fn hash_keep_mask(body: &Body, first_face: usize, n_base: usize) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for i in 0..n_base {
        h ^= u64::from(body.vertices[first_face + i].keep);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// Returns the actual texture slot index for a newly packed sheet (`actor.textures.len()`).
fn packed_sheet_slot(_preset_slot: usize, existing_textures: usize) -> usize {
    existing_textures
}

/// Applies the shared symmetric feature-locked head reduction onto `Group::Face`.
/// Returns `false` if the head mesh is not symmetric or cannot be mapped cleanly, so callers fall back to `body.lessen`.
fn try_shared_head(game: &Game, body: &mut Body, head_path: Option<&str>, budget: usize, notes: &mut Vec<String>) -> bool {
    use meshopt::{SimplifyOptions, SimplifyVertex, VertexDataAdapter};
    use std::sync::{Mutex, OnceLock};

    let Some(path) = head_path else { return false };
    let mut rest_tris = Vec::new();
    let mut rest_tags = Vec::new();
    let mut own_tris = Vec::new();
    let mut own_tags = Vec::new();
    for (&t, &tag) in body.triangles.iter().zip(&body.tri_tags) {
        if body.vertices[t[0] as usize].group == Group::Face && tag & (8 | 16) == 0 {
            own_tris.push(t);
            own_tags.push(tag);
        } else {
            rest_tris.push(t);
            rest_tags.push(tag);
        }
    }
    if own_tris.is_empty() || own_tags.iter().any(|&t| t != own_tags[0]) {
        return false;
    }
    if !own_tris.iter().flatten().all(|&i| body.vertices[i as usize].other.is_some()) {
        return false;
    }
    // Load the un-morphed base head mesh once per `(path, budget, keep_hash)` so results are deterministic across parallel builds.
    static CACHE: OnceLock<Mutex<HashMap<(String, usize, u64), Vec<[u32; 3]>>>> = OnceLock::new();
    let Ok(base_model) = game.model(path) else { return false };
    let Ok(pf) = shape::read_with_tags(base_model, &[], false) else { return false };
    let Some(sh) = pf.shapes.first() else { return false };
    let n_base = sh.positions.len();
    let face_verts: Vec<usize> = own_tris.iter().flatten().copied().map(|i| i as usize).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    // Map base vertex index -> body vertex index only when vertex count, mirror mapping, and face triangles match 1-to-1.
    let first_face = *face_verts.first().unwrap_or(&0);
    if body.vertices.len() < first_face + n_base || face_verts.iter().any(|&v| v < first_face || v >= first_face + n_base) {
        return false;
    }
    let Some(halves) = face::halves(&sh.positions, &sh.uvs) else { return false };
    let halves_match = (0..n_base).all(|k| {
        let bv = &body.vertices[first_face + k];
        bv.group == Group::Face && bv.other.is_some_and(|(o, _)| o as usize == first_face + halves[k] as usize)
    });
    let tris_match = own_tris.len() == sh.triangles.len()
        && own_tris.iter().zip(&sh.triangles).all(|(a, b)| a == &b.map(|i| i + first_face as u32));
    if !halves_match || !tris_match {
        return false;
    }
    let keep_hash = hash_keep_mask(body, first_face, n_base);
    let base_key = (path.to_ascii_lowercase(), budget, keep_hash);
    let cache = CACHE.get_or_init(|| Mutex::new(HashMap::new()));
    let chosen_base = {
        let guard = cache.lock().unwrap_or_else(|e| e.into_inner());
        guard.get(&base_key).cloned()
    };
    let reduced_base = if let Some(cached) = chosen_base {
        cached
    } else {
        let (mut right, midline) = split_right_and_midline(&sh.triangles, &sh.positions, &halves);
        let adapter = VertexDataAdapter::new(meshopt::typed_to_bytes(&sh.positions), 12, 0).expect("three floats");
        let mut attrs = Vec::with_capacity(n_base * 5);
        for (n, uv) in sh.normals.iter().zip(&sh.uvs) {
            attrs.extend(*n);
            attrs.extend(*uv);
        }
        let weights = [4.0f32, 4.0, 4.0, 10.0, 10.0];
        let mut locks = vec![SimplifyVertex::None; n_base];
        let z_min = sh.positions.iter().map(|p| p[2]).fold(f32::MAX, f32::min);
        let z_max = sh.positions.iter().map(|p| p[2]).fold(f32::MIN, f32::max);
        let h = (z_max - z_min).max(1.0);
        // Protect midline, nose ridge, open boundaries, and both eye-rim + mouth-lip rings so moving face shifts stay intact.
        let mut edge_cnt: HashMap<(u32, u32), usize> = HashMap::new();
        for t in &sh.triangles {
            for k in 0..3 {
                let (mut a, mut b) = (t[k], t[(k + 1) % 3]);
                if a > b { std::mem::swap(&mut a, &mut b) }
                *edge_cnt.entry((a, b)).or_default() += 1;
            }
        }
        for (i, p) in sh.positions.iter().enumerate() {
            if p[0].abs() < 0.08 {
                locks[i] = SimplifyVertex::Protect;
            }
            if body.vertices[first_face + i].keep {
                locks[i] = SimplifyVertex::Lock;
            }
            if p[0].abs() < 0.55 && p[1] > 4.0 && p[2] > z_min + 0.35 * h && p[2] < z_min + 0.72 * h {
                locks[i] = SimplifyVertex::Protect;
            }
        }
        for t in &midline {
            for &i in t {
                locks[i as usize] = SimplifyVertex::Lock;
            }
        }
        for ((a, b), c) in edge_cnt {
            if c == 1 {
                locks[a as usize] = SimplifyVertex::Lock;
                locks[b as usize] = SimplifyVertex::Lock;
            }
        }
        let target_r = (budget.saturating_sub(midline.len()) / 2).max(60);
        let out = meshopt::simplify_with_attributes_and_locks(right.as_flattened(), &adapter, &attrs, &weights, 20, &locks, target_r * 3, 1e6, SimplifyOptions::ErrorAbsolute | SimplifyOptions::Permissive, None);
        right = out.as_chunks::<3>().0.to_vec();
        if right.len() > target_r {
            let mut soft_locks: Vec<SimplifyVertex> = (0..n_base).map(|i| {
                if body.vertices[first_face + i].keep {
                    SimplifyVertex::Lock
                } else if sh.positions[i][0].abs() < 0.08 {
                    SimplifyVertex::Protect
                } else {
                    SimplifyVertex::None
                }
            }).collect();
            for t in &midline {
                for &i in t {
                    soft_locks[i as usize] = SimplifyVertex::Lock;
                }
            }
            let out2 = meshopt::simplify_with_attributes_and_locks(right.as_flattened(), &adapter, &attrs, &weights, 20, &soft_locks, target_r * 3, 1e6, SimplifyOptions::ErrorAbsolute | SimplifyOptions::Permissive, None);
            right = out2.as_chunks::<3>().0.to_vec();
        }
        let left: Vec<[u32; 3]> = right.iter().map(|t| [t[0], t[2], t[1]].map(|i| halves[i as usize])).collect();
        right.extend(left);
        right.extend(midline);
        if let Ok(mut guard) = cache.lock() {
            guard.insert(base_key, right.clone());
        }
        right
    };
    if reduced_base.len() > budget + 32 || reduced_base.is_empty() {
        return false;
    }
    let tag = own_tags[0];
    let mapped: Vec<[u32; 3]> = reduced_base.iter().map(|t| t.map(|i| (first_face + i as usize) as u32)).collect();
    mapped.iter().flatten().for_each(|&i| body.vertices[i as usize].keep = true);
    let len = mapped.len();
    rest_tris.extend(mapped);
    rest_tags.extend(vec![tag; len]);
    body.triangles = rest_tris;
    body.tri_tags = rest_tags;
    body.compact();
    notes.push(format!("shared head topology: {len} triangles"));
    true
}

/// So many triangles are taken from the rest of the body for a net that is a little larger than the head's share.
const GIVES: usize = 4;
/// The same for the net of a crowd, whose lips never open: also the 12 that were teeth and tongue, and 2 for heads that had fewer of those.
const GIVES_FAR: usize = GIVES + 14;

/// Takes teeth and tongue away, and leaves each other triangle its tag. A beard over lips that never open does not move either.
fn shut(body: &mut Body) {
    body.vertices.iter_mut().for_each(|v| v.shift = [[0.0; 3]; 2]);
    let gone: Vec<usize> = (0..body.triangles.len()).filter(|&i| body.vertices[body.triangles[i][0] as usize].group == Group::Mouth).collect();
    for i in gone.into_iter().rev() {
        body.triangles.remove(i);
        if i < body.tri_tags.len() { body.tri_tags.remove(i); }
    }
}

/// The largest net that was drawn for all people in the place of the face, if the head is one of the game's own and its share is large enough. Gives the net's triangles.
fn put_net(game: &Game, body: &mut Body, head: Option<&str>, budget: usize, crowd: bool, skeleton: &Skeleton, notes: &mut Vec<String>) -> Option<usize> {
    // Behind lips that never open nobody sees teeth and tongue: a crowd's net has no hole there, and gets their triangles.
    let budget = budget + if crowd { GIVES_FAR } else { GIVES };
    let (net, triangles) = net::of(crowd).iter().map(|n| (n, n.triangles.len() * 2)).find(|n| n.1 <= budget)?;
    let file = shape::read_with_tags(game.model(head?).ok()?, &[], false).ok()?;
    let fine = file.shapes.first()?;
    let fits = net::put(body, &fine.uvs, &fine.triangles, net, &skeleton.bind);
    notes.push(if fits { format!("the head is the net of {triangles} triangles") } else { "no net fits this head".into() });
    if !fits { return None }
    if crowd { shut(body) }
    Some(triangles)
}

/// Where a vertex faces as the actor stands.
fn facing(v: &Vertex, still: &[Transform], skeleton: &Skeleton) -> V3 {
    let mut n = [0.0f32; 3];
    for h in &v.holds {
        let turned = turn(&still[h.0].after(&skeleton.bind[h.0].inverse()).rotation, v.normal);
        (0..3).for_each(|k| n[k] += turned[k] * h.1);
    }
    n.map(|v| v / length(n).max(1e-6))
}

/// The small slopes of a face are in its picture, seen in a light from above and ahead; the light on the whole face is the engine's.
pub fn slope(bent: V3, n: V3) -> f32 {
    // In a model somebody looks along +y.
    let light = |n: V3| 0.8 + 0.22 * n[2] + 0.1 * n[1];
    light(bent) / light(n)
}

/// How many more texels a face gets than clothes of the same size: it is looked at while it talks.
const FACE: f32 = 7.0;
/// How much of the difference to its neighbours a texel of a closed skin gets once more.
const CRISP: f32 = 0.55;

/// As how many times larger than they are face and eyes count when the 256 colours are chosen.
const FACE_COLORS: usize = 12;

/// The sheet with a palette; `near`: what is looked at from near. A straw hat would take all the colours otherwise.
fn index(sheet: &Image, near: &[Spot], alpha: Alpha, face_colors: usize) -> room::Indexed {
    let (width, height) = (sheet.width as usize, sheet.height as usize);
    let place = |s: &Spot, end: f32| { let [x, y] = s.uv([end; 2]); [(x * width as f32).round() as usize, (y * height as f32).round() as usize] };
    // More rows below, with the face again and again, which are cut off afterwards.
    let mut more: Vec<[u8; 4]> = near.iter().flat_map(|s| {
        let (low, high) = (place(s, f32::MIN), place(s, f32::MAX));
        (low[1]..high[1]).flat_map(move |y| sheet.rgba[y * width + low[0]..y * width + high[0]].iter().copied())
    }).collect::<Vec<_>>().repeat(face_colors - 1);
    more.truncate(more.len() / width * width);
    let rows = more.len() / width;
    let mut made = Image { width: sheet.width, height: sheet.height + rows as u32, rgba: [sheet.rgba.as_slice(), &more].concat() }.index(alpha);
    made.height = sheet.height;
    made.indices.truncate(width * height);
    made
}

/// Against the blur of being made small and drawn large again: what is lighter or darker than its neighbours is so a little more.
fn crisp(sheet: &mut Image, spot: &Spot) {
    let side = [sheet.width as usize, sheet.height as usize];
    if side[0] == 0 || side[1] == 0 { return }
    let place = |end: f32| -> [usize; 2] {
        let p = spot.uv([end; 2]);
        std::array::from_fn(|k| ((p[k] * side[k] as f32 - 0.5).round() as i32).clamp(0, side[k] as i32 - 1) as usize)
    };
    let (low, high, old) = (place(f32::MIN), place(f32::MAX), sheet.rgba.clone());
    if low[0] > high[0] || low[1] > high[1] { return }
    for (y, x) in (low[1]..=high[1]).flat_map(|y| (low[0]..=high[0]).map(move |x| (y, x))) {
        let at = |dx: i32, dy: i32| old[((y as i32 + dy).clamp(low[1] as i32, high[1] as i32) * side[0] as i32 + (x as i32 + dx).clamp(low[0] as i32, high[0] as i32)) as usize];
        for k in 0..3 {
            let near = [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().map(|d| f32::from(at(d.0, d.1)[k])).sum::<f32>() / 4.0;
            let own = f32::from(at(0, 0)[k]);
            sheet.rgba[y * side[0] + x][k] = (own + (own - near) * CRISP).round().clamp(0.0, 255.0) as u8;
        }
    }
}

/// Of what it counts a chest gives at most so much to what is worn on the head.
const CHEST_GIVES: f32 = 0.4;

/// What is worn on a head gets as many times more texels as its share says, and all of them from the largest closed skin that is not worn there, the
/// chest: all together count what they did, so that a face keeps its own. `of`: whether each is a closed skin, is worn on the head, and its share.
fn from_the_chest(pieces: &mut [Piece], of: &[(bool, bool, f32)]) {
    let more: Vec<f32> = pieces.iter().zip(of).map(|(p, o)| if o.1 { (o.2 - 1.0) * p.weight } else { 0.0 }).collect();
    let wish: f32 = more.iter().sum();
    let Some(chest) = (0..of.len()).filter(|&i| of[i].0 && !of[i].1).max_by(|&a, &b| pieces[a].weight.total_cmp(&pieces[b].weight)).filter(|_| wish > 0.0) else { return };
    let give = wish.min(pieces[chest].weight * CHEST_GIVES);
    pieces[chest].weight -= give;
    pieces.iter_mut().zip(more).for_each(|(p, m)| p.weight += m * give / wish);
}

/// Reads and colours the pictures that are left and puts them on one sheet (or two when `style.split_sheet` is set);
/// for each use its `(texture_slot, Spot)`.
#[allow(clippy::too_many_arguments)]
fn pictures(game: &Game, body: &mut Body, still: &[Transform], head: Option<usize>, uses: &[Use], who: &Person, options: &Options, style: &Style, actor: &mut Actor, notes: &mut Vec<String>) -> Vec<Option<(usize, Spot)>> {
    let mut covered = vec![(0.0f32, 0.0f32); uses.len()];
    let mut is_head_use = vec![false; uses.len()];
    for t in &body.triangles {
        let v = t.map(|i| &body.vertices[i as usize]);
        let p = v.map(|v| at(&v.holds, still));
        let area = length(cross(sub(p[1], p[0]), sub(p[2], p[0]))) / 2.0;
        let part = v.iter().flat_map(|v| &v.holds).filter(|h| Some(h.0) == head).map(|h| h.1).sum::<f32>() / 3.0;
        covered[v[0].texture].0 += area * part * if v[0].group == Group::Eye { EYE } else { 1.0 };
        covered[v[0].texture].1 += area * (1.0 - part);
        if matches!(v[0].group, Group::Face | Group::Eye | Group::Mouth | Group::Hair) {
            is_head_use[v[0].texture] = true;
        }
    }
    let has_closed = uses.iter().any(|u| u.path == CLOSED);
    let face_weight = if has_closed { 14.0 } else { FACE };
    let face_colors = if has_closed { 12 } else { FACE_COLORS };
    let mut out = vec![None; uses.len()];
    let sheet_groups: Vec<(usize, [u32; 2], Vec<usize>)> = if let Some((head_sz, body_sz)) = style.split_sheet {
        let head_ids: Vec<usize> = (0..uses.len()).filter(|&i| covered[i].0 + covered[i].1 > 0.0 && is_head_use[i]).collect();
        let body_ids: Vec<usize> = (0..uses.len()).filter(|&i| covered[i].0 + covered[i].1 > 0.0 && !is_head_use[i]).collect();
        let mut g = vec![];
        if !head_ids.is_empty() { g.push((0, head_sz, head_ids)) }
        if !body_ids.is_empty() { g.push((g.len(), body_sz, body_ids)) }
        g
    } else {
        let (screens, rest): (Vec<usize>, Vec<usize>) = (0..uses.len()).filter(|&i| covered[i].0 + covered[i].1 > 0.0).partition(|&i| style.own_screen.is_some() && uses[i].unlit);
        std::iter::once((0, options.sheet, rest)).chain(style.own_screen.filter(|_| !screens.is_empty()).map(|size| (1, size, screens))).collect()
    };
    actor.textures.clear();
    for (slot, [width, height], ids) in sheet_groups {
        let (mut pieces, mut of, mut cutout) = (vec![], vec![], false);
        for i in ids {
            let u = &uses[i];
            let image = match u.image(game, who) {
                Ok(i) => i,
                Err(e) => {
                    notes.push(format!("{}: {e}", u.path));
                    continue;
                }
            };
            cutout |= u.cutout;
            let uvs = body.triangles.iter().map(|t| t.map(|i| &body.vertices[i as usize])).filter(|v| v[0].texture == i).map(|v| v.map(|v| v.uv));
            let (low, high) = sheet::used(uvs);
            pieces.push(Piece { image, low, high, weight: covered[i].0 * if u.path != CLOSED { face_weight } else if u.cutout { u.share } else { 1.0 } + covered[i].1 * if u.worn { 1.0 } else { u.share } });
            of.push(i);
        }
        from_the_chest(&mut pieces, &of.iter().map(|&i| (uses[i].path == CLOSED, uses[i].worn, uses[i].share)).collect::<Vec<_>>());
        let free: Vec<usize> = (0..of.len()).filter(|&i| uses[of[i]].path == CLOSED).collect();
        for i in crate::wrap::turns(&mut pieces, &free, width, height) {
            body.vertices.iter_mut().filter(|v| v.texture == of[i]).for_each(|v| v.uv.reverse());
        }
        let Some((mut sheet, spots)) = sheet::pack(&pieces, width, height) else {
            notes.push(format!("{} pictures do not fit on a sheet {width}x{height}", pieces.len()));
            continue;
        };
        let tex_slot = packed_sheet_slot(slot, actor.textures.len());
        let mut local_spots: Vec<Option<Spot>> = vec![None; uses.len()];
        of.iter().zip(spots).for_each(|(&i, s)| {
            local_spots[i] = Some(s);
            out[i] = Some((tex_slot, s));
        });
        let mut straight = false;
        for &i in &free {
            let Some(s) = &local_spots[of[i]] else { continue };
            crisp(&mut sheet, s);
            // The only closed pictures with holes are glasses.
            if uses[of[i]].cutout {
                let [low, high] = [f32::MIN, f32::MAX].map(|end| { let p = s.uv([end; 2]); [p[0] * width as f32, p[1] * height as f32].map(|v| (v - 0.5).round() as usize) });
                straight |= glasses::straighten(&mut sheet, low, [high[0] + 1 - low[0], high[1] + 1 - low[1]]);
            }
        }
        let unlit_spots: Vec<Spot> = of.iter().copied().filter(|&i| uses[i].unlit).filter_map(|i| local_spots[i]).collect();
        mix_keeping_unlit(&mut sheet, &options.colors, &unlit_spots);
        let near: Vec<Spot> = of
            .iter()
            .copied()
            .filter(|&i| uses[i].unlit || straight && uses[i].path == CLOSED && uses[i].cutout || body.vertices.iter().any(|v| v.texture == i && matches!(v.group, Group::Face | Group::Eye)))
            .filter_map(|i| local_spots[i])
            .collect();
        // An edge that is open in part keeps that in the palette; drawn or not is decided where the texels are mixed.
        let mut made = index(&sheet, &near, if straight { Alpha::Blend } else if cutout { Alpha::Cutout } else { Alpha::Opaque }, face_colors);
        if straight { made.alpha = Alpha::Cutout }
        actor.textures.push(made);
        notes.push(format!("{} pictures on sheet {tex_slot} of {width}x{height}", pieces.len()));
    }
    out
}

/// How far the vertices of `from` are from the surface of `to` in a pose: on average and at most.
fn distance(from: &Body, to: &Body, pose: &[Transform]) -> (f32, f32) {
    let used: std::collections::BTreeSet<u32> = from.triangles.iter().flatten().copied().collect();
    let target: Vec<V3> = to.vertices.iter().map(|v| at(&v.holds, pose)).collect();
    let triangles: Vec<[V3; 3]> = to.triangles.iter().map(|t| t.map(|i| target[i as usize])).collect();
    let (mut sum, mut most) = (0.0f32, 0.0f32);
    for &i in &used {
        let p = at(&from.vertices[i as usize].holds, pose);
        let d = triangles.iter().map(|t| to_triangle(p, t)).fold(f32::MAX, f32::min).sqrt();
        sum += d;
        most = most.max(d);
    }
    (sum / used.len().max(1) as f32, most)
}

/// Applies unlit emission scaling or glow-map/uniform self-shine in place.
fn apply_self_light(image: &mut Image, unlit: bool, shine: [f32; 3], glow: Option<&Image>) {
    if unlit {
        let scale = if shine.iter().any(|&c| c > 0.0) { shine } else { [1.0; 3] };
        for p in &mut image.rgba {
            for k in 0..3 {
                p[k] = (f32::from(p[k]) * scale[k]).round().clamp(0.0, 255.0) as u8;
            }
        }
        return;
    }
    if !shine.iter().any(|&c| c > 0.0) {
        return;
    }
    if let Some(mask) = glow {
        if mask.width == 0 || mask.height == 0 || image.width == 0 || image.height == 0 {
            return;
        }
        let (w, h) = (image.width as usize, image.height as usize);
        let (mw, mh) = (mask.width as usize, mask.height as usize);
        for y in 0..h {
            let my = (y * mh / h).min(mh - 1);
            for x in 0..w {
                let mx = (x * mw / w).min(mw - 1);
                let g = mask.rgba[my * mw + mx];
                let p = &mut image.rgba[y * w + x];
                for k in 0..3 {
                    p[k] = (f32::from(p[k]) + f32::from(g[k]) * shine[k]).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    } else {
        for p in &mut image.rgba {
            for k in 0..3 {
                p[k] = (f32::from(p[k]) * (1.0 + shine[k])).round().clamp(0.0, 255.0) as u8;
            }
        }
    }
}

fn clear_crowd_face(body: &mut Body) {
    // Keep both upper and lower eye-socket rim vertices locked so non-talkers keep open eyes while unlocking mouth/cheek/jaw.
    let eyes: Vec<V3> = body.vertices.iter().filter(|v| v.group == Group::Eye).map(|v| v.position).collect();
    for v in body.vertices.iter_mut().filter(|v| matches!(v.group, Group::Face | Group::Mouth)) {
        let keep_eye_rim = v.group == Group::Face && v.keep && eyes.iter().any(|e| length(sub(*e, v.position)) < 2.5);
        if !keep_eye_rim {
            v.keep = false;
        }
        v.shift = [[0.0; 3]; 2];
    }
}

/// Mixes room/day `colors` across the packed sheet while preserving unlit spots unchanged.
fn mix_keeping_unlit(sheet: &mut Image, colors: &[[f32; 3]; 3], unlit_spots: &[Spot]) {
    if unlit_spots.is_empty() {
        sheet.mix(colors);
        return;
    }
    let before = sheet.rgba.clone();
    sheet.mix(colors);
    let (w, h) = (sheet.width as usize, sheet.height as usize);
    for s in unlit_spots {
        let [lx, ly] = s.uv([f32::MIN; 2]);
        let [hx, hy] = s.uv([f32::MAX; 2]);
        let x0 = (lx * w as f32).round().clamp(0.0, w as f32) as usize;
        let y0 = (ly * h as f32).round().clamp(0.0, h as f32) as usize;
        let x1 = (hx * w as f32).round().clamp(0.0, w as f32) as usize;
        let y1 = (hy * h as f32).round().clamp(0.0, h as f32) as usize;
        for y in y0..y1 {
            let row = y * w;
            sheet.rgba[row + x0..row + x1].copy_from_slice(&before[row + x0..row + x1]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 55.38. The two sides of a cloak have their points at the same places of the same picture. The skin keeps one side, and it has to keep its light:
    /// joined with the clothes' own points it had that of whichever side came first, and bright triangles on its back.
    #[test]
    fn a_sheet_of_the_skin_has_its_own_light() {
        let v = |x: f32, z: f32, y: f32| { let p = [x, -12.0, z]; Vertex { position: p, drawn: p, normal: [0.0, y, 0.0], uv: [x, z], color: [1.0; 3], texture: 0, holds: vec![(0, 1.0, p)], group: Group::Rest, keep: false, shift: [[0.0; 3]; 2], other: None } };
        let sheet = |y: f32| vec![v(0.0, 0.0, y), v(1.0, 0.0, y), v(0.0, 1.0, y)];
        // Its clothes are gone, but for their points.
        let mut body = Body { vertices: sheet(1.0), ..Default::default() };
        put_on(&mut body, Body { vertices: sheet(-1.0), triangles: vec![[0, 1, 2]], tri_tags: vec![0], ..Default::default() });
        body.weld();
        assert_eq!(body.triangles.len(), 1);
        assert!(body.triangles[0].iter().all(|&i| body.vertices[i as usize].normal[1] == -1.0));
    }

    /// 55.27. What a helmet gets more comes from the chest, not from a face or legs, and all together count what they did.
    #[test]
    fn the_texels_of_a_helmet_come_from_the_chest() {
        let image = Image::from_fn(8, 8, |_, _| [9, 9, 9, 255]);
        let made = |weights: &[f32], of: &[(bool, bool, f32)]| {
            let mut pieces: Vec<Piece> = weights.iter().map(|&weight| Piece { image: image.clone(), low: [0.0; 2], high: [1.0; 2], weight }).collect();
            from_the_chest(&mut pieces, of);
            pieces.iter().map(|p| p.weight).collect::<Vec<f32>>()
        };
        // A face, a helmet that asks for twice of what it is, a chest and legs.
        let all = [(false, false, 1.0), (true, true, 2.0), (true, false, 1.0), (true, false, 1.0)];
        assert_eq!(made(&[900.0, 100.0, 800.0, 400.0], &all), [900.0, 200.0, 700.0, 400.0]);
        // Never more than its part of the chest; and nothing where no chest is, or nothing is worn.
        assert_eq!(made(&[900.0, 1000.0, 800.0, 400.0], &all), [900.0, 1000.0 + 800.0 * CHEST_GIVES, 800.0 - 800.0 * CHEST_GIVES, 400.0]);
        assert_eq!(made(&[900.0, 100.0], &all[..2]), [900.0, 100.0]);
        assert_eq!(made(&[900.0, 800.0, 400.0], &[all[0], all[2], all[3]]), [900.0, 800.0, 400.0]);
    }

    /// 55.19. With the mask that `paint` itself uses: eyes beside each other along x, as in every head of the game, and the face along +y.
    #[test]
    fn the_shade_is_kept_from_the_mouth_and_lies_on_both_cheeks_alike() {
        let mask = mouth_mask(&[[-1.5, 5.0, 120.0], [1.5, 5.0, 120.0]]);
        for mouth in [[0.0, 6.5, 115.5], [2.5, 5.5, 115.5], [-2.5, 5.5, 115.5], [0.0, 7.5, 117.5]] { assert_eq!(mask(mouth), 0.0, "shade on the mouth at {mouth:?}") }
        for bare in [[5.2, 4.2, 116.0], [-5.2, 4.2, 116.0], [0.0, 5.5, 123.0], [0.0, 5.0, 108.0], [0.0, -4.0, 116.0]] { assert_eq!(mask(bare), 1.0, "no shade at {bare:?}") }
        for i in 0..400 {
            let at = [(i % 20) as f32 * 0.35, (i / 20) as f32 * 0.7 - 6.0, 114.0 + (i % 7) as f32];
            assert_eq!(mask(at), mask([-at[0], at[1], at[2]]), "one side of a face is not as the other at {at:?}");
        }
    }

    #[test]
    fn unlit_and_glow_textures_keep_their_own_light() {
        let mut screen = Image::from_fn(2, 2, |_, _| [100, 80, 60, 255]);
        apply_self_light(&mut screen, true, [1.5, 1.5, 1.5], None);
        assert_eq!(screen.rgba[0], [150, 120, 90, 255], "unlit shine must scale RGB");

        let mut unlit_zero = Image::from_fn(2, 2, |_, _| [100, 80, 60, 255]);
        apply_self_light(&mut unlit_zero, true, [0.0; 3], None);
        assert_eq!(unlit_zero.rgba[0], [100, 80, 60, 255], "unlit with zero shine must keep 1.0x RGB");

        let mut body = Image::from_fn(2, 2, |_, _| [20, 20, 20, 255]);
        let glow = Image::from_fn(2, 2, |x, _| if x == 0 { [100, 100, 100, 255] } else { [0, 0, 0, 255] });
        apply_self_light(&mut body, false, [1.0, 1.2, 0.5], Some(&glow));
        assert_eq!(body.rgba[0], [120, 140, 70, 255], "glow-mapped pixel must add glow * shine");
        assert_eq!(body.rgba[1], [20, 20, 20, 255], "unmasked pixel must stay unchanged");

        let mut lit_over = Image::from_fn(2, 2, |_, _| [100, 100, 100, 255]);
        apply_self_light(&mut lit_over, false, [0.5, 0.5, 0.5], None);
        assert_eq!(lit_over.rgba[0], [150, 150, 150, 255], "emissive shape without glow map adds self-shine");

        let lit = Image::from_fn(4, 4, |_, _| [200, 200, 200, 255]);
        let self_lit = Image::from_fn(4, 4, |_, _| [200, 200, 200, 255]);
        let piece = |image: Image| Piece { image, low: [0.0; 2], high: [1.0; 2], weight: 1.0 };
        let (mut sheet, spots) = sheet::pack(&[piece(lit), piece(self_lit)], 16, 8).unwrap();
        let dark = [[0.25, 0.0, 0.0], [0.0, 0.25, 0.0], [0.0, 0.0, 0.25]];
        mix_keeping_unlit(&mut sheet, &dark, &spots[1..]);
        let sample = |s: &Spot| {
            let [u, v] = s.uv([0.5, 0.5]);
            let x = (u * 16.0).floor().clamp(0.0, 15.0) as usize;
            let y = (v * 8.0).floor().clamp(0.0, 7.0) as usize;
            sheet.rgba[y * 16 + x]
        };
        assert!(sample(&spots[0])[0] < 80, "lit spot must be darkened by Grade: {:?}", sample(&spots[0]));
        assert_eq!(&sample(&spots[1])[..3], &[200, 200, 200], "unlit spot must ignore Grade: {:?}", sample(&spots[1]));
    }

    /// A straw hat has more texels and more different colours than the face under it.
    #[test]
    fn a_full_suit_thing_is_returned_to_rest() {
        let mut b = Body::default();
        // A large disconnected suit (80% of non-head area) and a small arm accessory (20%).
        let quad = |b: &mut Body, x0: f32, size: f32, group: Group| {
            let f = b.vertices.len() as u32;
            for (dx, dy) in [(0.0, 0.0), (size, 0.0), (0.0, size), (size, size)] {
                let p = [x0 + dx, dy, 0.0];
                b.vertices.push(Vertex { position: p, drawn: p, normal: [0.0, 0.0, 1.0], uv: [0.0; 2], color: [1.0; 3], texture: 0, holds: vec![(0, 1.0, p)], group, keep: false, shift: [[0.0; 3]; 2], other: None });
            }
            b.triangles.extend([[f, f + 1, f + 2], [f + 1, f + 3, f + 2]]);
        };
        let mut small = b.clone();
        quad(&mut small, 0.0, 1.0, Group::Thing);
        quad(&mut small, 5.0, 2.0, Group::Rest);
        unmark_full_suit(&mut small);
        assert!(small.vertices.iter().any(|v| v.group == Group::Thing), "small accessory stays Thing");

        quad(&mut b, 0.0, 2.0, Group::Thing);
        quad(&mut b, 5.0, 1.0, Group::Rest);
        unmark_full_suit(&mut b);
        assert!(b.vertices.iter().all(|v| v.group == Group::Rest), "full suit returns to Rest");
    }

    #[test]
    fn a_hat_does_not_take_the_colours_of_the_face() {
        let some = |x: u32, y: u32, k: u32| (x * 7919 + y * 104_729 + k * 31).wrapping_mul(2_654_435_761) >> 20;
        let hat = Image::from_fn(96, 96, |x, y| [(130 + some(x, y, 0) % 90) as u8, (90 + some(x, y, 1) % 80) as u8, (20 + some(x, y, 2) % 70) as u8, 255]);
        let face = Image::from_fn(32, 32, |x, y| [(80 + 2 * x + y) as u8, (45 + x + y) as u8, (35 + x / 2 + 2 * y / 3) as u8, 255]);
        let piece = |image: Image| Piece { image, low: [0.0; 2], high: [1.0; 2], weight: 1.0 };
        let (sheet, spots) = sheet::pack(&[piece(hat), piece(face)], 128, 128).unwrap();
        let far = |made: &room::Indexed, spot: &Spot| {
            let (low, high) = (spot.uv([f32::MIN; 2]), spot.uv([f32::MAX; 2]));
            let of = |v: f32| (v * 128.0).round() as usize;
            let all: Vec<usize> = (of(low[1])..of(high[1])).flat_map(|y| (of(low[0])..of(high[0])).map(move |x| y * 128 + x)).collect();
            all.iter().map(|&i| (0..3).map(|k| (f32::from(sheet.rgba[i][k]) - f32::from(made.palette[made.indices[i] as usize][k])).abs()).fold(0.0, f32::max)).sum::<f32>() / all.len() as f32
        };
        let made = index(&sheet, &spots[1..], Alpha::Opaque, FACE_COLORS);
        assert_eq!((made.width, made.height, made.indices.len(), made.palette.len()), (128, 128, 128 * 128, 256));
        assert!(far(&made, &spots[1]) < 2.0 && far(&made, &spots[0]) < 16.0, "face {}, hat {}", far(&made, &spots[1]), far(&made, &spots[0]));
    }

    #[test]
    fn crowd_clears_face_and_mouth_locks_and_shifts() {
        let mut b = Body::default();
        let v = |position: V3, group: Group, shift: [V3; 2]| Vertex { position, drawn: position, normal: [0.0, 0.0, 1.0], uv: [0.0; 2], color: [1.0; 3], texture: 0, holds: vec![], group, keep: true, shift, other: None };
        b.vertices.push(v([10.0, 0.0, 0.0], Group::Face, [[1.0; 3]; 2])); // mouth/cheek -> unlocked & zeroed
        b.vertices.push(v([1.0, 0.0, 0.0], Group::Face, [[0.0; 3], [1.0; 3]])); // upper eyelid near Eye -> stays locked, shift zeroed
        b.vertices.push(v([1.2, 0.0, 0.0], Group::Face, [[0.0; 3]; 2])); // lower eyelid near Eye (no shift) -> stays locked
        b.vertices.push(v([10.0, 0.0, 0.0], Group::Mouth, [[1.0; 3]; 2])); // mouth -> unlocked & zeroed
        b.vertices.push(v([0.0, 0.0, 0.0], Group::Eye, [[1.0; 3]; 2])); // eye -> untouched
        b.vertices.push(v([0.0, 0.0, 0.0], Group::Hair, [[1.0; 3]; 2])); // hair -> untouched
        clear_crowd_face(&mut b);
        assert!(!b.vertices[0].keep && b.vertices[0].shift == [[0.0; 3]; 2]);
        assert!(b.vertices[1].keep && b.vertices[1].shift == [[0.0; 3]; 2]);
        assert!(b.vertices[2].keep && b.vertices[2].shift == [[0.0; 3]; 2]);
        assert!(!b.vertices[3].keep && b.vertices[3].shift == [[0.0; 3]; 2]);
        assert!(b.vertices[4].keep && b.vertices[4].shift == [[1.0; 3]; 2]);
        assert!(b.vertices[5].keep && b.vertices[5].shift == [[1.0; 3]; 2]);
    }

    /// 55.22.
    #[test]
    fn what_is_behind_lips_that_never_open_is_left_out() {
        let groups = [Group::Face, Group::Mouth, Group::Eye, Group::Mouth, Group::Mouth, Group::Rest];
        let v = |g: Group| Vertex { position: [0.0; 3], drawn: [0.0; 3], normal: [0.0; 3], uv: [0.0; 2], color: [1.0; 3], holds: vec![], texture: 0, group: g, keep: false, shift: [[1.0; 3]; 2], other: None };
        let mut b = Body { vertices: groups.iter().flat_map(|&g| [v(g), v(g), v(g)]).collect(), triangles: (0..6).map(|i| [3 * i, 3 * i + 1, 3 * i + 2]).collect(), tri_tags: (10..16).collect() };
        shut(&mut b);
        assert!(b.vertices.iter().all(|v| v.shift == [[0.0; 3]; 2]), "a beard over them stays where it is");
        assert_eq!((b.triangles, b.tri_tags), (vec![[0, 1, 2], [6, 7, 8], [15, 16, 17]], vec![10, 12, 15]));
    }

    #[test]
    fn crisp_increases_local_contrast_on_closed_skin() {
        let base = Image::from_fn(8, 8, |x, _| if x < 4 { [100, 100, 100, 255] } else { [140, 140, 140, 255] });
        let (mut sheet, spots) = sheet::pack(&[Piece { image: base, low: [0.0; 2], high: [1.0; 2], weight: 1.0 }], 8, 8).unwrap();
        let before = sheet.rgba[3][0] as i32 - sheet.rgba[4][0] as i32;
        crisp(&mut sheet, &spots[0]);
        let after = sheet.rgba[3][0] as i32 - sheet.rgba[4][0] as i32;
        assert!(after.abs() > before.abs(), "edge contrast must grow: before={before} after={after}");
    }

    /// Counts visible (non-skin-occluded) and unoccluded eye pixels on left/right sides from the front using `preview::full`.
    fn eye_pixels(m: &Models) -> (usize, usize, usize, usize, usize, usize, usize) {
        let mut body = m.made.clone();
        for v in &mut body.vertices {
            v.texture = usize::from(v.group == Group::Eye);
            v.color = [1.0; 3];
        }
        let eye_tris = body.triangles.iter().filter(|t| body.vertices[t[0] as usize].texture == 1).count();
        let face_tris = body.triangles.iter().filter(|t| body.vertices[t[0] as usize].group == Group::Face).count();
        let mouth_tris = body.triangles.iter().filter(|t| body.vertices[t[0] as usize].group == Group::Mouth).count();
        let pics = vec![
            Image::from_fn(4, 4, |_, _| [16, 16, 16, 255]),
            Image::from_fn(4, 4, |_, _| [0, 255, 0, 255]),
        ];
        // Frame camera directly at the Eye centroid in rest pose (20 units straight ahead along +X / facing).
        let eye_pts: Vec<V3> = body.vertices.iter().filter(|v| v.group == Group::Eye).map(|v| at(&v.holds, &m.still)).collect();
        let z = if eye_pts.is_empty() { 116.0 } else { eye_pts.iter().map(|p| p[2]).sum::<f32>() / eye_pts.len() as f32 };
        let x = if eye_pts.is_empty() { 24.0 } else { eye_pts.iter().map(|p| p[0]).sum::<f32>() / eye_pts.len() as f32 + 20.0 };
        let cam = roomtool::preview::Camera { eye: [x, 0.0, z], yaw: std::f32::consts::PI, pitch: 0.0 };
        let count_green = |rgb: &[u8]| {
            let (w, h) = (roomtool::preview::WIDTH, roomtool::preview::HEIGHT);
            let (mut l, mut r) = (0usize, 0usize);
            for y in 0..h {
                for px in 0..w {
                    let off = (y * w + px) * 3;
                    if rgb[off + 1] > 180 && rgb[off] < 60 && rgb[off + 2] < 60 {
                        if px < w / 2 { l += 1 } else { r += 1 }
                    }
                }
            }
            (l, r)
        };
        let (left, right) = count_green(&crate::preview::full(&body, &pics, &m.still, &m.bind, &cam));
        let mut eye_only = body.clone();
        eye_only.triangles.retain(|t| eye_only.vertices[t[0] as usize].texture == 1);
        let (uleft, uright) = count_green(&crate::preview::full(&eye_only, &pics, &m.still, &m.bind, &cam));
        (left, right, uleft, uright, eye_tris, face_tris, mouth_tris)
    }

    #[test]
    #[ignore = "needs the game"]
    fn crowd_eyes_visible_from_front() {
        let game = Game::open(std::path::Path::new(&std::env::var("FNVPS2_GAME").expect("FNVPS2_GAME"))).unwrap();
        let people = game.people().unwrap();
        // Baselines (left_px, right_px) measured with `preview::full` sentinel eye mask.
        let cases = [
            ("00104C6A", 600, [128, 128], 87, 68),
            ("00104C76", 600, [128, 128], 36, 92),
            ("00104C71", 600, [128, 128], 59, 54),
            ("00104DF1", 600, [128, 128], 104, 109),
            ("000A4723", 600, [128, 64], 77, 109),
            ("00104E84", 1000, [256, 128], 147, 158),
        ];
        let mut bad = Vec::new();
        for (id, triangles, sheet, base_l, base_r) in cases {
            let who = people.who(id).unwrap();
            let opts = Options { triangles, sheet, ..Options::default() };
            let ((a, _), m, _) = build(&game, &who, &opts, &Style::default()).unwrap();
            let (l, r, ul, ur, eye_tris, face_tris, mouth_tris) = eye_pixels(&m);
            let min_l = base_l * 80 / 100;
            let min_r = base_r * 80 / 100;
            println!("{id} ({triangles}): vis=({l:3},{r:3}) min=({min_l:3},{min_r:3}) base=({base_l:3},{base_r:3}) unocc=({ul:3},{ur:3}) eye={eye_tris} face={face_tris} mouth={mouth_tris} total={}", a.triangles.len());
            if l < min_l || r < min_r {
                bad.push(format!("{id}: ({l},{r}) < 80% of ({base_l},{base_r}) = ({min_l},{min_r})"));
            }
        }
        assert!(bad.is_empty(), "eyes occluded below 80% of pre-02994211:\n{}", bad.join("\n"));
    }

    /// Law 55.29: the player's eyes looked shut, for his face had 240 triangles and no net is that small.
    #[test]
    fn the_players_share_is_enough_for_a_drawn_face() {
        let share = SHARES_WHOLE.iter().find(|s| s.0 == Group::Face).unwrap().1;
        let budget = (PLAYER_TRIANGLES as f32 * share) as usize + GIVES;
        let least = net::of(false).iter().map(|n| n.triangles.len() * 2).min().unwrap();
        assert!(budget >= least, "{budget} triangles for the face, and the smallest net has {least}");
    }

    #[test]
    fn shared_head_keeps_midline_hashes_keep_mask_and_uses_actual_slot() {
        // Bug 1: when head sheet fails to pack, body sheet must get slot 0 (actual len), not preset slot 1.
        assert_eq!(packed_sheet_slot(1, 0), 0, "skipped head sheet must not leave body pointing at OOB slot 1");
        assert_eq!(packed_sheet_slot(1, 1), 1, "present head sheet puts body at slot 1");

        // Bug 2: exact midline triangle (sum(x) == 0.0) must be kept once, not dropped.
        let pos = [[-1.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [2.0, 1.0, 0.0]];
        let halves = [1u32, 0, 2, 3];
        let tris = [[0, 1, 2], [1, 3, 2]];
        let (right, midline) = split_right_and_midline(&tris, &pos, &halves);
        assert_eq!(right.len(), 1);
        assert_eq!(midline.len(), 1, "midline triangle with sum(x)==0 must be preserved");
        assert_eq!(midline[0], [0, 1, 2]);

        // Bug 3: distinct keep masks must produce distinct cache keys.
        let mk = |k0: bool, k1: bool| {
            let mut b = Body::default();
            for keep in [k0, k1] {
                b.vertices.push(Vertex { position: [0.0; 3], drawn: [0.0; 3], normal: [0.0, 0.0, 1.0], uv: [0.0; 2], color: [1.0; 3], texture: 0, holds: vec![], group: Group::Face, keep, shift: [[0.0; 3]; 2], other: None });
            }
            b
        };
        assert_ne!(hash_keep_mask(&mk(true, false), 0, 2), hash_keep_mask(&mk(false, true), 0, 2));
        assert_eq!(hash_keep_mask(&mk(true, false), 0, 2), hash_keep_mask(&mk(true, false), 0, 2));
    }

    #[test]
    #[ignore = "needs the game"]
    fn room_faces_keep_points_and_face_moves() {
        let game = Game::open(std::path::Path::new(&std::env::var("FNVPS2_GAME").expect("FNVPS2_GAME"))).unwrap();
        let people = game.people().unwrap();
        let style = Style { split_sheet: Some(([256, 256], [256, 256])), baked_light: true, shared_head: true, ..Style::default() };
        for (id, triangles) in [("00104C0C", 1620usize), ("00104C67", 1618), ("00104E84", 1618), ("00104C7F", 1619), ("00153157", 989)] {
            let who = people.who(id).unwrap();
            let opts = Options { triangles, sheet: [256, 256], ..Options::default() };
            let (base_a, _) = make_person(&game, &who, &opts).unwrap();
            let base_bytes = base_a.write().unwrap();
            let (a, notes) = make_person_styled(&game, &who, &opts, &style).unwrap();
            let bytes = a.write().unwrap();
            let loaded = crate::preview::Loaded::new(&a, &bytes);
            assert!(loaded.is_ok(), "{id}: core_actor_check failed: {:?}", loaded.err());
            assert_eq!(a.textures.len(), 2, "{id}: expected 2 sheets, got {}", a.textures.len());
            assert!(a.textures.iter().all(|t| t.width == 256 && t.height == 256), "{id}: sheets must be 256x256");
            assert!(a.points.len() <= MOST_POINTS, "{id}: points {} > {MOST_POINTS}", a.points.len());
            let base_o = base_a.points.iter().filter(|p| p.shift[0].iter().any(|x| x.abs() > 1e-4)).count();
            let base_s = base_a.points.iter().filter(|p| p.shift[1].iter().any(|x| x.abs() > 1e-4)).count();
            let now_o = a.points.iter().filter(|p| p.shift[0].iter().any(|x| x.abs() > 1e-4)).count();
            let now_s = a.points.iter().filter(|p| p.shift[1].iter().any(|x| x.abs() > 1e-4)).count();
            println!("{id}: tris {}->{} pts {}->{} B {}->{} os ({base_o},{base_s})->({now_o},{now_s}) notes={}", base_a.triangles.len(), a.triangles.len(), base_a.points.len(), a.points.len(), base_bytes.len(), bytes.len(), notes.iter().filter(|n| n.contains("shared") || n.contains("sheet")).cloned().collect::<Vec<_>>().join(" | "));
            if base_o > 0 { assert!(now_o > 0, "{id}: mouth stopped moving!"); }
            if base_s > 0 { assert!(now_s > 0, "{id}: eyelids stopped moving!"); }
        }
    }

    /// 55.31. `FNVPS2_GAME=<folder> cargo test --release -p actor --lib -- --ignored few_poses`
    #[test]
    #[ignore = "needs the game"]
    fn few_poses_are_enough_to_hold_a_weapon() {
        let game = Game::open(std::path::Path::new(&std::env::var("FNVPS2_GAME").expect("FNVPS2_GAME"))).unwrap();
        let skeleton = game.skeleton("meshes\\characters\\_male\\skeleton.nif").unwrap();
        let people = game.people().unwrap();
        let clips = raised(&game, &skeleton, &gamedata::story::player(&people, 0x19, false).unwrap(), &mut vec![]);
        assert_eq!(clips.len(), HOLD_POSES.len());
        let bind = &skeleton.bind;
        let rest: Vec<Transform> = (0..bind.len()).map(|b| skeleton.parents[b].map_or(bind[b], |p| bind[p].inverse().after(&bind[b]))).collect();
        for (c, n) in clips.iter().zip(HOLD_POSES) {
            assert!(c.loops);
            let joints = |t: f32| world(&skeleton, &c.locals(t * c.length, &rest), &base(1.0)).iter().map(|t| t.translation).collect::<Vec<V3>>();
            let worst = (0..60).map(|i| {
                let t = i as f32 / 60.0 * n as f32;
                let (a, b, all) = (joints(t.floor() / n as f32), joints((t.floor() + 1.0) / n as f32), joints(t / n as f32));
                let far = |j: usize| length(std::array::from_fn(|k| a[j][k] + (b[j][k] - a[j][k]) * t.fract() - all[j][k]));
                (0..all.len()).filter(|&j| skeleton.names[j].starts_with("Bip01")).map(far).fold(0.0, f32::max)
            }).fold(0.0, f32::max);
            println!("kind {}: {n} poses in {:.2} s, {worst:.2} units off", c.role - HOLD + 1, c.length);
            assert!(worst < if n == 8 { 4.2 } else { 1.0 }, "kind {}: {worst:.2} units off", c.role - HOLD + 1);
        }
    }
}
