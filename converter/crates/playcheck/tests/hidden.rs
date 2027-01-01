//! Sign for hidden or found while crouching (docs/invariants.md, 24.10).

use kilnlight::rats::more::{PEGS, PEG_GUN, RATS, RAT_KIND};
use kilnlight::{aim, tale};
use playcheck::playing::{errands, Files, Input, Playing, L3, R1};
use story::small::id;
use story::Form;

const PICTURE: f32 = 1.0 / 30.0;
const HEALTH: i32 = 16;

// story::Knows (runtime/story/story.h)
const KNOWS_NOT_ASKED: i32 = 0;
const KNOWS_SUSPECTS: i32 = 2;
const KNOWS_KNOWS: i32 = 3;

// play::Foe::Doing (runtime/play/battle.h)
const DOING_CALM: i32 = 0;
const DOING_STRIKES: i32 = 1;
const DOING_SHOOTS: i32 = 2;
const DOING_SEARCHES: i32 = 3;
const DOING_FLEES: i32 = 4;
const DOING_WARY: i32 = 5;
const DOING_THROWS: i32 = 6;

// story::PlacedState bits (runtime/story/story.h)
const FLAG_OFF: i32 = 1;
const FLAG_DEAD: i32 = 4;
const FLAG_GHOST: i32 = 128;
const FLAG_HELD: i32 = 256;
const FLAG_ASLEEP: i32 = 512;
const FLAG_MATE: i32 = 4096;

// Hud::sneak values (24.10)
const OFF: i32 = 0;
const HIDDEN: i32 = 1;
const DETECTED: i32 = 2;
const CAUTION: i32 = 3;
const DANGER: i32 = 4;

struct Set {
    files: Files,
    story: story::Story,
}
fn set() -> Set {
    let mut t = tale::make();
    let rat = t.story.known_form(RAT_KIND).unwrap();
    t.story.persons.iter_mut().find(|p| p.form == rat).unwrap().health = 20_000;
    let gun = t.story.known_form(PEG_GUN).unwrap();
    t.story.weapons.iter_mut().find(|w| w.item == gun).unwrap().sound = 1; // SOUND_LOUD
    let bytes = aim::table().behind(t.story.bytes());
    let rooms: Vec<_> = t.rooms.iter().map(room::Room::write).collect();
    let casts: Vec<_> = t.casts.into_iter().map(Some).collect();
    Set { files: Files::new(&bytes, &rooms, &casts, &t.looks).unwrap(), story: t.story }
}
impl Set {
    fn f(&self, id: u32) -> Form {
        self.story.known_form(id).unwrap()
    }
    fn yard(&self) -> Playing<'_> {
        let mut p = Playing::new(&self.files, &errands(tale::ERRANDS), None);
        while p.step(None, PICTURE).unwrap().errand < tale::OUT as i32 {}
        while press(&mut p, 0).room == 0 {}
        rest(&mut p, 20);
        p.set_value(HEALTH, 100_000.0);
        p
    }
}
fn press(p: &mut Playing, pressed: u16) -> playcheck::playing::State {
    p.step(Some(&Input { pressed, held: pressed, ..Default::default() }), PICTURE).unwrap()
}
fn rest(p: &mut Playing, pictures: i32) {
    for _ in 0..pictures {
        press(p, 0);
    }
}
fn crouch(p: &mut Playing, on: bool) {
    if (p.fight().low != 0) != on {
        press(p, L3);
        press(p, 0);
    }
    assert_eq!(p.fight().low != 0, on);
}
fn clear_all(p: &mut Playing, rats: &[Form]) {
    for &r in rats {
        p.sneak_probe(r, 0, KNOWS_NOT_ASKED, DOING_CALM, 0.0, false, false, false, 0, FLAG_DEAD | FLAG_GHOST | FLAG_ASLEEP | FLAG_HELD | FLAG_MATE | FLAG_OFF, Some(500.0));
    }
}

/// 24.10: priority (Danger > Caution > Detected > Hidden), MATE/HELD/DEAD/GHOST/ASLEEP/HEALTH/OFF/waits exclusions, standing & Hints off.
#[test]
fn hidden_states_follow_nvforever_priority_and_exclusions() {
    let set = set();
    let me = set.f(id::ME);
    let rats = RATS.map(|r| set.f(r));
    let [a, b, c] = rats;
    let mut p = set.yard();
    clear_all(&mut p, &rats);
    crouch(&mut p, true);
    assert_eq!(p.minds_sneak(), HIDDEN, "nobody aware -> Hidden");

    // Hostile KNOWS player without fighting player -> Detected (2).
    p.sneak_probe(a, 0, KNOWS_KNOWS, DOING_CALM, 0.0, false, false, false, 0, 0, None);
    assert_eq!(p.minds_sneak(), DETECTED, "KNOWS without combat -> Detected");
    // Hostile fighting NPC (not player) who KNOWS player -> Detected, not Danger.
    p.sneak_probe(a, b, KNOWS_KNOWS, DOING_SHOOTS, 0.0, false, false, false, 0, 0, None);
    assert_eq!(p.minds_sneak(), DETECTED, "fighting another NPC while knowing player -> Detected");

    // Caution beats Detected; wary_me == false does NOT trigger Caution.
    clear_all(&mut p, &rats);
    p.sneak_probe(a, 0, KNOWS_NOT_ASKED, DOING_WARY, 5.0, false, false, false, 0, 0, None);
    assert_eq!(p.minds_sneak(), HIDDEN, "wary of an NPC (not player) -> Hidden");
    p.sneak_probe(a, 0, KNOWS_KNOWS, DOING_CALM, 0.0, false, false, false, 0, 0, None);
    p.sneak_probe(b, 0, KNOWS_NOT_ASKED, DOING_WARY, 5.0, true, false, false, 0, 0, None);
    assert_eq!(p.minds_sneak(), CAUTION, "wary of player beats Detected");

    // Enemy == me && doing == SEARCHES -> Caution (State::Lost), NOT Danger.
    clear_all(&mut p, &rats);
    p.sneak_probe(a, me, KNOWS_NOT_ASKED, DOING_SEARCHES, 0.0, false, false, false, 0, 0, None);
    assert_eq!(p.minds_sneak(), CAUTION, "active combat in SEARCHES -> Caution");

    // Danger beats Caution and Detected.
    p.sneak_probe(b, 0, KNOWS_KNOWS, DOING_CALM, 0.0, false, false, false, 0, 0, None);
    p.sneak_probe(c, me, KNOWS_NOT_ASKED, DOING_SHOOTS, 0.0, false, false, false, 0, 0, None);
    assert_eq!(p.minds_sneak(), DANGER, "SHOOTS player -> Danger beats Caution & Detected");
    for doing in [DOING_CALM, DOING_STRIKES, DOING_THROWS, DOING_FLEES] {
        p.sneak_probe(c, me, KNOWS_NOT_ASKED, doing, 0.0, false, false, false, 0, 0, None);
        assert_eq!(p.minds_sneak(), DANGER, "enemy==me with doing={doing} -> Danger");
    }

    // Exclusions: DEAD, GHOST, ASLEEP, OFF (not visible), HEALTH <= 0.
    for flag in [FLAG_DEAD, FLAG_GHOST, FLAG_ASLEEP, FLAG_OFF] {
        clear_all(&mut p, &rats);
        p.sneak_probe(a, me, KNOWS_KNOWS, DOING_SHOOTS, 5.0, true, false, false, flag, 0, None);
        assert_eq!(p.minds_sneak(), HIDDEN, "flag {flag} excludes actor");
    }
    clear_all(&mut p, &rats);
    p.sneak_probe(a, me, KNOWS_KNOWS, DOING_SHOOTS, 5.0, true, false, false, 0, 0, Some(0.0));
    assert_eq!(p.minds_sneak(), HIDDEN, "health <= 0 excludes actor");

    // HELD excludes Caution and Detected.
    clear_all(&mut p, &rats);
    p.sneak_probe(a, 0, KNOWS_KNOWS, DOING_WARY, 5.0, true, false, false, FLAG_HELD, 0, None);
    assert_eq!(p.minds_sneak(), HIDDEN, "HELD excluded from Caution/Detected");

    // MATE excludes Caution (both wary and SEARCHES) and Detected, but still triggers Danger when fighting player.
    clear_all(&mut p, &rats);
    p.sneak_probe(a, 0, KNOWS_KNOWS, DOING_WARY, 5.0, true, false, false, FLAG_MATE, 0, None);
    assert_eq!(p.minds_sneak(), HIDDEN, "MATE excluded from wary/Detected");
    p.sneak_probe(a, me, KNOWS_NOT_ASKED, DOING_SEARCHES, 0.0, false, false, false, FLAG_MATE, 0, None);
    assert_eq!(p.minds_sneak(), HIDDEN, "MATE excluded from SEARCHES Caution");
    p.sneak_probe(a, me, KNOWS_NOT_ASKED, DOING_STRIKES, 0.0, false, false, false, FLAG_MATE, 0, None);
    assert_eq!(p.minds_sneak(), DANGER, "MATE actively fighting player still gives Danger");

    // w.waits: half-noticed without wary -> Hidden (#9519); waits fighting without sees/attacking -> Hidden; waits with sees or SHOOTS/STRIKES/THROWS -> Danger.
    clear_all(&mut p, &rats);
    p.sneak_probe(a, 0, KNOWS_SUSPECTS, DOING_CALM, 0.0, false, true, false, 0, 0, None);
    assert_eq!(p.minds_sneak(), HIDDEN, "waits + SUSPECTS without searching -> Hidden");
    p.sneak_probe(a, me, KNOWS_NOT_ASKED, DOING_CALM, 0.0, false, true, false, 0, 0, None);
    assert_eq!(p.minds_sneak(), HIDDEN, "waits + CALM without sees -> Hidden");
    p.sneak_probe(a, me, KNOWS_NOT_ASKED, DOING_FLEES, 0.0, false, true, false, 0, 0, None);
    assert_eq!(p.minds_sneak(), HIDDEN, "waits + FLEES without sees -> Hidden");
    p.sneak_probe(a, me, KNOWS_NOT_ASKED, DOING_CALM, 0.0, false, true, true, 0, 0, None);
    assert_eq!(p.minds_sneak(), DANGER, "waits + sees -> Danger");
    for doing in [DOING_SHOOTS, DOING_STRIKES, DOING_THROWS] {
        p.sneak_probe(a, me, KNOWS_NOT_ASKED, doing, 0.0, false, true, false, 0, 0, None);
        assert_eq!(p.minds_sneak(), DANGER, "waits + doing={doing} -> Danger");
    }

    // Hud::sneak is 0 while standing or when Hints option is off.
    clear_all(&mut p, &rats);
    p.sneak_probe(a, me, KNOWS_KNOWS, DOING_SHOOTS, 0.0, false, false, false, 0, 0, None);
    p.sneak_sync_hud(true, true);
    assert_eq!(p.sneak(), DANGER);
    p.sneak_sync_hud(false, true);
    assert_eq!(p.sneak(), OFF, "standing hides sign");
    p.sneak_sync_hud(true, false);
    assert_eq!(p.sneak(), OFF, "Hints off hides sign");
}

/// 24.10: live gameplay updates Hidden -> Caution (on player gunshot) -> Hidden / Danger, keeps Hud::known (11.16), and respects Hints across saves.
#[test]
fn hidden_sign_updates_from_minds_and_options() {
    let set = set();
    let (gun, pegs, sly) = (set.f(PEG_GUN), set.f(PEGS), set.f(RATS[0]));
    let mut p = set.yard();
    p.kill(set.f(RATS[1]));
    p.kill(set.f(RATS[2]));
    p.give(gun, 1);
    p.give(pegs, 20);
    crouch(&mut p, true);
    assert_eq!(p.sneak(), HIDDEN);
    assert!(p.fight().known >= 1, "Hud::known stays wired for 11.16");

    // Player fires a loud shot near a non-alerted hostile while crouched -> wary_me triggers Caution.
    let (rat_at, ..) = p.walker(sly).unwrap();
    p.put([rat_at[0] + 450.0, rat_at[1] + 50.0, rat_at[2]]);
    p.sneak_probe(sly, 0, KNOWS_NOT_ASKED, DOING_CALM, 0.0, false, false, false, 0, 0, None);
    press(&mut p, R1);
    rest(&mut p, 12);
    // Turn away so the shot misses the rat (only sound reaches it).
    for _ in 0..95 {
        p.step(Some(&Input { look: [1.0, 0.0], ..Default::default() }), PICTURE).unwrap();
    }
    p.sneak_probe(sly, 0, KNOWS_NOT_ASKED, DOING_CALM, 0.0, false, false, false, 0, 0, None);
    let shots_before = p.fight().shots;
    press(&mut p, R1);
    assert!(p.fight().shots > shots_before, "expected loud shot to fire");
    assert_eq!(p.sneak(), CAUTION, "loud gunshot from player turns hostile wary -> Caution (feet={:?}, rat={rat_at:?})", p.state().feet);

    // Turning Hints off suppresses Hud::sneak and persists across save/load (SaveHeader::zero[2], 0 extra bytes).
    p.hints_option(Some(false));
    press(&mut p, 0);
    assert_eq!(p.sneak(), OFF);
    let saved = p.save(0x2410_2410).unwrap();
    let mut p2 = set.yard();
    p2.take(&saved, 0x2410_2410);
    press(&mut p2, 0);
    assert!(!p2.hints_option(None));
    crouch(&mut p2, true);
    assert_eq!(p2.sneak(), OFF, "loaded save with Hints off keeps sneak sign off");

    // Re-enable Hints and confront rat directly -> Danger, then kill -> Hidden.
    p2.hints_option(Some(true));
    p2.sneak_probe(sly, set.f(id::ME), KNOWS_KNOWS, DOING_SHOOTS, 0.0, false, false, false, 0, 0, None);
    press(&mut p2, 0);
    assert_eq!(p2.sneak(), DANGER);
    p2.kill(sly);
    press(&mut p2, 0);
    assert_eq!(p2.sneak(), HIDDEN);

    // Wary timer expiry clears Caution + wary_me cleanly back to Hidden.
    let r1 = set.f(RATS[1]);
    p2.sneak_probe(r1, 0, KNOWS_NOT_ASKED, DOING_WARY, 0.04, true, false, false, 0, FLAG_DEAD | FLAG_GHOST | FLAG_ASLEEP | FLAG_HELD | FLAG_MATE | FLAG_OFF, Some(500.0));
    if let Some((at, ..)) = p2.walker(r1) {
        p2.hold_yaw(r1, at, std::f32::consts::PI);
    }
    press(&mut p2, 0);
    assert_eq!(p2.sneak(), CAUTION, "active wary_me shows Caution");
    press(&mut p2, 0);
    press(&mut p2, 0);
    assert_eq!(p2.sneak(), HIDDEN, "expired wary_me drops back to Hidden");
}
