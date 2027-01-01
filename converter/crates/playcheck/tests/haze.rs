//! 35.1, 35.5, 35.6: the one haze switch, indoors, world-visible pages, and firing reach.

use kilnlight::tale;
use playcheck::menus::{Page, PAGES};
use playcheck::playing::{Files, Input, Playing};
use playcheck::Aligned;
use std::sync::Mutex;

const PICTURE: f32 = 1.0 / 29.97;
static SWITCH: Mutex<()> = Mutex::new(());

fn files() -> (Files, Aligned) {
    let mut t = tale::make();
    t.story.known.time_scale = 0;
    t.story.define(0xF001, story::Kind::Global, t.story.globals.len());
    t.story.globals.push(12.0);
    t.story.known.hour = t.story.known_form(0xF001).unwrap();
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    (
        Files::new(&t.story.bytes(), &rooms, &casts, &t.looks).unwrap(),
        Aligned::new(&roomtool::style::ours().write().unwrap()),
    )
}

fn press(buttons: u16) -> Input {
    Input { pressed: buttons, held: buttons, ..Default::default() }
}

fn pause_page() -> Page {
    Page::Pause
}

fn hides_world(page: Page) -> bool {
    matches!(
        page,
        Page::Title | Page::Book | Page::Container | Page::Learn | Page::Perks | Page::Name | Page::Looks
            | Page::Attributes | Page::Skills | Page::Traits | Page::Recipes | Page::Lock | Page::Hack
    )
}

#[test]
fn haze_off_and_indoor_and_menu_send_the_same_words() {
    let _guard = SWITCH.lock().unwrap_or_else(|e| e.into_inner());
    let (f, font) = files();
    let mut p = Playing::new(&f, &[], Some(&font));
    for _ in 0..90 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    assert!(p.haze(None), "haze default on");
    p.set_land_flag(true);
    p.set_hour(12.0);
    p.step(Some(&Input::default()), PICTURE).unwrap();
    let (active, color) = p.scene_haze();
    assert!(active, "outdoors at noon with haze on must be active");
    assert_ne!(color, [0; 3]);

    // Pause leaves the world behind its panel: haze stays as before the page opened.
    p.step(Some(&press(16384)), PICTURE).unwrap();
    assert_eq!(p.state().page, pause_page() as i32);
    assert_eq!(p.scene_haze(), (true, color), "pause must keep the world's haze");
    p.step(Some(&press(16384)), PICTURE).unwrap();
    for _ in 0..10 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }

    // The one switch off leaves no haze in the scene either; restore it for every other test.
    p.haze(Some(false));
    p.step(Some(&Input::default()), PICTURE).unwrap();
    assert_eq!(p.scene_haze(), (false, [0; 3]), "switch off must be inactive");
    assert!(!p.haze(None));
    p.haze(Some(true));

    // Indoors with the switch on stays inactive.
    p.set_land_flag(false);
    p.step(Some(&Input::default()), PICTURE).unwrap();
    assert_eq!(p.scene_haze(), (false, [0; 3]), "indoors must be inactive");
}

/// 35.1: while the world is still seen through a page, outdoors haze is exactly as before the page opened;
/// only a page that hides the world altogether takes it off.
#[test]
fn haze_stays_on_wherever_the_world_is_seen_on_every_page() {
    let _guard = SWITCH.lock().unwrap_or_else(|e| e.into_inner());
    let (f, font) = files();
    let mut p = Playing::new(&f, &[], Some(&font));
    for _ in 0..90 {
        p.step(Some(&Input::default()), PICTURE).unwrap();
    }
    p.set_land_flag(true);
    p.set_hour(12.0);
    p.step(Some(&Input::default()), PICTURE).unwrap();
    let before = p.scene_haze();
    assert!(before.0 && before.1 != [0; 3]);
    for &page in &PAGES {
        let got = p.scene_haze_page(page);
        if hides_world(page) {
            assert_eq!(got, (false, [0; 3]), "{page:?} hides the world altogether");
        } else {
            assert_eq!(got, before, "{page:?} still shows the world and must keep the haze");
        }
    }
}

/// 35.6: the loaded story's farthest NPC firing range (`Weapon::most`, 0 -> 10,000) is inside the quarter-haze bound.
#[test]
fn haze_stays_under_a_quarter_at_the_loaded_storys_farthest_fire() {
    let _guard = SWITCH.lock().unwrap_or_else(|e| e.into_inner());
    let (f, font) = files();
    let p = Playing::new(&f, &[], Some(&font));
    let reach = p.fire_reach();
    assert!(reach > 0.0, "the loaded story must have a firing weapon");
    let amount = Playing::haze_fraction(reach);
    assert!(amount <= 0.25 + 1e-6, "haze {amount} at firing reach {reach} is over a quarter");
}
