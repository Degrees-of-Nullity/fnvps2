//! Tests for the wrist-computer Map tab (`laws 30.3, 30.4`).

use kilnlight::tale;
use playcheck::menus::button::{CIRCLE, R1, SELECT, SQUARE};
use playcheck::menus::{Game, Hud, Of, Page};
use playcheck::playing::{errands, Files, Input, Playing};
use playcheck::Aligned;
use story::Kind;

const PICTURE: f32 = 1.0 / 30.0;

fn style_aligned() -> Aligned {
    let t = tale::make();
    let things: Vec<(u32, u8)> = t.story.items.iter().map(|i| (t.story.forms[usize::from(i.form)].id, i.kind)).collect();
    let bytes = roomtool::style::ours_with(&things).write().unwrap();
    Aligned::new(&bytes)
}

#[test]
fn map_tab_preserves_digest_and_kilnlight_tabs() {
    // 1. Kilnlight without an exterior world keeps its exact 4-tab Journal (no Map tab).
    let base_tale = tale::make();
    let base_bytes = base_tale.story.bytes();
    let base_aligned = Aligned::new(&base_bytes);
    let mut g_base = Game::new(&base_aligned).unwrap();
    g_base.press(SELECT);
    assert_eq!(g_base.page(), Page::Book);
    for _ in 0..4 {
        g_base.press(R1);
    }
    assert_eq!(g_base.get(Of::Tab), 0, "Kilnlight without exterior world keeps 4 tabs");

    // 2. Adding a playable exterior world place enables the Map tab (tab 4 without aims).
    let mut world_tale = tale::make();
    let wform = world_tale.story.define(0x000D_A726, Kind::World, 0);
    world_tale.story.places[0].world = wform;
    world_tale.story.places[0].x = -18;
    world_tale.story.places[0].y = 0;
    world_tale.story.places[0].room = 0;
    let w_bytes = world_tale.story.bytes();
    let w_aligned = Aligned::new(&w_bytes);
    let style = style_aligned();
    let mut g_map = Game::new(&w_aligned).unwrap();
    g_map.press(SELECT);
    assert_eq!(g_map.page(), Page::Book);
    for _ in 0..4 {
        g_map.press(R1);
    }
    assert_eq!(g_map.get(Of::Tab), 4, "exterior world enables Map as tab 4 (no aims)");
    let hud = Hud { map_px: -71_000.0, map_py: 2_000.0, map_gx: -68_000.0, map_gy: -1_000.0, map_has_pos: 1, map_has_goal: 1, ..Hud::default() };
    let q_area = g_map.draw(&style, &hud);
    assert!(q_area.count > 10, "area grid map draws quads");
    g_map.press(SQUARE);
    let q_region = g_map.draw(&style, &hud);
    assert!(q_region.count > 10, "region grid map draws quads");
    g_map.press(R1);
    assert_eq!(g_map.get(Of::Tab), 0, "5th R1 wraps back to tab 0");
    assert!(g_map.intact());

    // 3. Viewing, toggling zoom, and closing Map leaves Playing::digest() unchanged.
    let rooms: Vec<_> = world_tale.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = world_tale.casts.into_iter().map(Some).collect();
    let files = Files::new(&w_bytes, &rooms, &casts, &world_tale.looks).unwrap();
    let list = errands(tale::ERRANDS);
    let mut untouched = Playing::new(&files, &list, None);
    let mut viewed = Playing::new(&files, &list, None);
    for _ in 0..60 {
        untouched.step(Some(&Input::default()), PICTURE).unwrap();
        viewed.step(Some(&Input::default()), PICTURE).unwrap();
    }
    let press = |p: &mut Playing, btn: u16| {
        p.step(Some(&Input { held: btn, pressed: btn, ..Default::default() }), PICTURE).unwrap();
        p.step(Some(&Input::default()), PICTURE).unwrap();
    };
    let wait_hears = |p: &mut Playing| {
        for _ in 0..20 {
            p.step(Some(&Input::default()), PICTURE).unwrap();
        }
    };
    press(&mut viewed, SELECT);
    wait_hears(&mut viewed);
    for _ in 0..4 {
        press(&mut viewed, R1);
        wait_hears(&mut viewed);
    }
    press(&mut viewed, SQUARE);
    wait_hears(&mut viewed);
    press(&mut viewed, SQUARE);
    wait_hears(&mut viewed);
    press(&mut viewed, CIRCLE);
    assert_eq!(viewed.digest(), untouched.digest(), "Map tab must not alter play_digest");
}

/// 30.3: exterior_link indexes PLACED directly via g.doors[i], honours PLACED_ONE_LOCK before dp.link,
/// falls back to dp.half for two-lock doors (dp.link == 0), and discovers visible markers within 4,096 units.
#[test]
fn map_exterior_link_and_discovery_threshold() {
    let build = |one_lock: bool| {
        let mut t = tale::make();
        let wform = t.story.define(0x000D_A726, Kind::World, 0);
        // Interior room 0 + exterior room 1 (world = wform)
        t.story.places[0].world = 0;
        let ext_place = t.story.define(0x000E_19C5, Kind::Place, t.story.places.len());
        t.story.places.push(story::Place { form: ext_place, world: wform, x: -18, y: 0, room: 1, ..Default::default() });
        // Place a dummy non-door placed entry first so PLACED index != Form.
        let dummy = t.story.define(0x000F_0001, Kind::Placed, t.story.placed.len());
        t.story.placed.push(story::Placed { form: dummy, kind: 0, place: t.story.places[0].form, ..Default::default() });
        let out_marker = t.story.define(0x000F_0002, Kind::Placed, t.story.placed.len());
        let door = t.story.define(0x000F_0003, Kind::Placed, t.story.placed.len() + 1);
        t.story.placed.push(story::Placed {
            form: out_marker,
            kind: 4, // PLACED_DOOR
            flags: if one_lock { 256 } else { 0 }, // PLACED_ONE_LOCK
            place: ext_place,
            other: t.story.places[0].form,
            link: if one_lock { door } else { 0 },
            at: [-70_123.0, 2_345.0, 8_000.0],
            ..Default::default()
        });
        t.story.placed.push(story::Placed {
            form: door,
            kind: 4, // PLACED_DOOR
            flags: if one_lock { 256 } else { 0 }, // PLACED_ONE_LOCK
            place: t.story.places[0].form,
            other: ext_place,
            link: if one_lock { out_marker } else { 0 },
            half: [-69_500.0, 1_500.0, 8_000.0],
            ..Default::default()
        });
        let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
        let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
        (t.story.bytes(), rooms, casts, t.looks)
    };
    let press = |p: &mut Playing, btn: u16| {
        p.step(Some(&Input { held: btn, pressed: btn, ..Default::default() }), PICTURE).unwrap();
        p.step(Some(&Input::default()), PICTURE).unwrap();
    };
    // 1-lock door uses dp.link -> out_marker.at
    let (sb1, r1, c1, l1) = build(true);
    let f1 = Files::new(&sb1, &r1, &c1, &l1).unwrap();
    let mut p1 = Playing::new(&f1, &[], None);
    for _ in 0..30 {
        p1.step(Some(&Input::default()), PICTURE).unwrap();
    }
    press(&mut p1, SELECT);
    let (hp1, px1, py1, _, _, _) = p1.map_hud();
    assert!(hp1 && (px1 - -70_123.0).abs() < 1.0 && (py1 - 2_345.0).abs() < 1.0, "1-lock link: {hp1} {px1} {py1}");

    // 2-lock door (link == 0) falls back to dp.half
    let (sb2, r2, c2, l2) = build(false);
    let f2 = Files::new(&sb2, &r2, &c2, &l2).unwrap();
    let mut p2 = Playing::new(&f2, &[], None);
    for _ in 0..30 {
        p2.step(Some(&Input::default()), PICTURE).unwrap();
    }
    press(&mut p2, SELECT);
    let (hp2, px2, py2, _, _, _) = p2.map_hud();
    assert!(hp2 && (px2 - -69_500.0).abs() < 1.0 && (py2 - 1_500.0).abs() < 1.0, "2-lock half: {hp2} {px2} {py2}");

    // 4,096-unit discovery threshold in draw_map (menu_map.cpp): marker switches colour at <= 4,096.
    let mut wt = tale::make();
    let wform = wt.story.define(0x000D_A726, Kind::World, 0);
    wt.story.places[0].world = wform;
    wt.story.places[0].x = -18;
    wt.story.places[0].y = 0;
    wt.story.places[0].room = 0;
    let wbytes = wt.story.bytes();
    let wa = Aligned::new(&wbytes);
    let style = style_aligned();
    let mut g = Game::new(&wa).unwrap();
    g.press(SELECT);
    for _ in 0..4 {
        g.press(R1);
    }
    #[repr(C)]
    struct WmapMarkerRaw {
        id: u32,
        x: f32,
        y: f32,
        name_off: u16,
        kind: u8,
        flags: u8,
    }
    #[repr(C)]
    struct WmapViewRaw {
        world_form: u32,
        min_x: f32,
        min_y: f32,
        max_x: f32,
        max_y: f32,
        width: u16,
        height: u16,
        marker_count: u16,
        names_bytes: u16,
        markers: *const WmapMarkerRaw,
        names: *const u8,
        has_texture: bool,
    }
    let name = b"Point A\0";
    let marker = WmapMarkerRaw { id: 0x000F_0010, x: -71_680.0, y: 2_048.0, name_off: 0, kind: 1, flags: 1 };
    let view = WmapViewRaw {
        world_form: 0x000D_A726,
        min_x: -73_728.0,
        min_y: 0.0,
        max_x: -69_632.0,
        max_y: 4_096.0,
        width: 0,
        height: 0,
        marker_count: 1,
        names_bytes: name.len() as u16,
        markers: &marker,
        names: name.as_ptr(),
        has_texture: false,
    };
    let marker_col = |g: &Game, px: f32| {
        let q = g.draw(&style, &Hud { map: (&view as *const WmapViewRaw).cast(), map_px: px, map_py: 2_048.0, map_has_pos: 1, ..Hud::default() });
        q.list[..q.count as usize].iter().find(|x| x.width == 7 && x.height == 7).map(|x| x.color)
    };
    let far = marker_col(&g, -71_680.0 + 4_097.0);
    let near = marker_col(&g, -71_680.0 + 4_095.0);
    assert!(far.is_some() && near.is_some() && far != near, "marker colour flips at 4,096 u: far={far:?} near={near:?}");
}
