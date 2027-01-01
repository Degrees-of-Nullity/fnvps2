//! The small story with one of each kind of form besides, all of the pottery.

use story::small::*;
use story::*;
use storycheck::{For, Order, Play};

pub const GUILD: u32 = 7001;
pub const RIVALS: u32 = 7002;
pub const VOICE: u32 = 7003;
pub const RACE: u32 = 7004;
pub const OTHER_RACE: u32 = 7005;
pub const SUPPLIES: u32 = 7006;
/// It holds itself.
pub const ENDLESS: u32 = 7007;
pub const NOTE: u32 = 7008;
pub const PERK: u32 = 7009;
pub const DUSK: u32 = 7010;
pub const SOUND: u32 = 7011;
pub const WAVE: u32 = 7012;
pub const VALLEY: u32 = 7013;
pub const FIELD: u32 = 7014;
pub const REGION: u32 = 7015;
pub const FAME: u32 = 7016;
pub const CRAVING: u32 = 7060;
pub const PEOPLE: u32 = 7017;
pub const VOICES: u32 = 7018;
pub const SEATS: u32 = 7019;
pub const AXE: u32 = 7020;
pub const APRON: u32 = 7021;
pub const SALVE: u32 = 7022;
/// With a script: its variable counts how often it came, was put on and was taken off.
pub const TOKEN: u32 = 7023;
pub const DOOR: u32 = 7030;
pub const BACK: u32 = 7031;
pub const POST: u32 = 7032;
pub const GUARD: u32 = 7033;
pub const GUARD_KIND: u32 = 7034;
pub const STOOL: u32 = 7035;
pub const HINT: u32 = 7040;
/// Named by something, and not on this disc.
pub const ELSEWHERE: u32 = 7050;

pub fn story() -> Small {
    let mut g = small();
    let s = &mut g.s;
    for (id, kind) in [(GUILD, Kind::Faction), (RIVALS, Kind::Faction), (VOICE, Kind::Voice), (WAVE, Kind::Idle), (VALLEY, Kind::World)] {
        s.define(id, kind, 0);
    }
    s.define(SOUND, Kind::Sound, NO_BODY.into());
    s.define(FAME, Kind::Reputation, 100);
    s.form(ELSEWHERE);
    let text = s.text("A list of glazes");
    for (id, kind) in [(NOTE, Kind::Note), (RACE, Kind::Race), (OTHER_RACE, Kind::Race)] {
        s.define(id, kind, text.into());
    }
    let world = s.form(VALLEY);
    s.region(REGION, world, &[vec![[-50.0, -50.0], [50.0, -50.0], [50.0, 50.0], [-50.0, 50.0]]]);
    let field = s.define(FIELD, Kind::Place, s.places.len());
    s.places.push(Place { form: field, world, ..Default::default() });

    let counts = s.place(&n().with(Op::GetOwn, 0).int(1).op(Op::Add).with(Op::SetOwn, 0));
    let token = script(s, 0, 1, &[(Event::OnAdd, 0, counts), (Event::OnEquip, 0, counts), (Event::OnUnequip, 0, counts)]);
    let first_dose = s.dose(30);
    for (id, name, kind, slots) in [(AXE, "An axe", 1, 0), (APRON, "An apron", 2, 4), (SALVE, "A salve", 3, 0), (TOKEN, "A token", 2, 8)] {
        let form = s.define(id, Kind::Item, s.items.len());
        let name = s.text(name);
        let instance = if id == TOKEN { s.instance(token, form) } else { NO_INSTANCE };
        let doses = u8::from(id == SALVE);
        s.items.push(Item { form, name, kind, slots, instance, first_dose, doses, seconds: if id == AXE { 1.0 } else { 0.0 }, ..Default::default() });
    }
    s.weapons.push(Weapon { item: s.known_form(AXE).unwrap(), kind: 2, pellets: 1, ..Default::default() });
    let (dusk, perk, hint) = (s.define(DUSK, Kind::Fade, 0), s.define(PERK, Kind::Perk, 0), s.define(HINT, Kind::Message, s.messages.len()));
    s.fades.push(Fade { form: dusk, keys: 1, seconds: 4.0, ..Default::default() });
    s.fade_keys.push(FadeKey::default());
    s.perks.push(Perk { form: perk, effects: 1, ..Default::default() });
    s.effects.push(Effect { value: 5, amount: 2 });
    let craving = s.define(CRAVING, Kind::Habit, 0);
    let first_dose = s.doses.len() as u16;
    s.doses.push(Dose { amount: 1, seconds: 0xffff, value: 5, how: DOSE_LENT | DOSE_TAKES | DOSE_FIXED, ..Default::default() });
    s.habits.push(Habit { form: craving, first_dose, doses: 1, ..Default::default() });
    s.messages.push(Message { form: hint, text, ..Default::default() });

    let guard_kind = person(s, GUARD_KIND, "The guard");
    let axe = s.form(AXE);
    let (first_item, _) = s.links([axe, 1]);
    s.persons.push(Person { level: 7, race: s.known_form(RACE).unwrap(), aggression: 1, first_item, items: 1, ..guard_kind });
    let [me, potter] = [id::MY_KIND, id::POTTER_KIND].map(|i| s.known_form(i).unwrap());
    let ansa = s.forms[potter as usize].index as usize;
    let (first_faction, _) = s.links([s.known_form(GUILD).unwrap()]);
    (s.persons[ansa].first_faction, s.persons[ansa].factions) = (first_faction, 1);
    (s.persons[ansa].race, s.persons[ansa].voice) = (s.known_form(RACE).unwrap(), s.known_form(VOICE).unwrap());
    let i = s.forms[me as usize].index as usize;
    s.persons[i].race = s.known_form(OTHER_RACE).unwrap();
    let cat = s.forms[s.known_form(id::CAT_KIND).unwrap() as usize].index as usize;
    s.persons[cat].flags |= 4 | 3 << 5; // a creature of kind 3

    let [hall, door, back] = [id::HALL, DOOR, BACK].map(|i| s.form(i));
    let base = s.known_form(id::KILN_KIND).unwrap();
    let blank = Placed { place: hall, instance: NO_INSTANCE, model: NO_BODY, count: 1, ..Default::default() };
    for (id, p) in [
        (DOOR, Placed { base, kind: 4, flags: 256, link: back, other: field, at: [0.0, -300.0, 0.0], ..blank }),
        (BACK, Placed { base, kind: 4, flags: 256, link: door, place: field, other: hall, ..blank }),
        (POST, Placed { kind: 2, place: field, at: [10.0, 20.0, 30.0], turn: [0.0, 0.0, 1.0], ..blank }),
        (GUARD, Placed { base: guard_kind.form, kind: 1, at: [200.0, 0.0, 0.0], ..blank }),
        (STOOL, Placed { base, kind: 8, at: [30.0, 60.0, 0.0], ..blank }),
    ] {
        let form = s.define(id, Kind::Placed, s.placed.len());
        s.placed.push(Placed { form, ..p });
    }
    for (id, holds) in [
        (SUPPLIES, vec![id::COAL, id::SAND]), (ENDLESS, vec![id::COAL, ENDLESS]), (PEOPLE, vec![id::POTTER_KIND, id::CAT_KIND]), (VOICES, vec![VOICE]), (SEATS, vec![STOOL]),
    ] {
        let holds: Vec<Form> = holds.into_iter().map(|i| s.form(i)).collect();
        let (first, count) = s.links(holds);
        s.define(id, Kind::List, s.lists.len());
        s.lists.push(ListEntry { first, count: count as u16 });
    }
    s.fits().unwrap();
    g.bytes = g.s.bytes();
    g
}

/// An argument: a form by its number, or a number.
#[derive(Clone, Copy, Debug)]
pub enum A { I(u32), N(f32) }
pub use A::{I, N};

pub struct W {
    pub g: Small,
    pub p: Play,
    pub run: For,
    /// What the last call wanted done.
    pub heard: Vec<Order>,
}
impl W {
    pub fn new() -> W {
        let g = story();
        let mut p = Play::new(&g.bytes).unwrap();
        p.enter(g.f(id::HALL));
        p.orders();
        W { g, p, run: For { me: 0, other: 0, instance: NO_INSTANCE }, heard: vec![] }
    }
    pub fn f(&self, id: u32) -> Form {
        if id == 0 { 0 } else { self.g.f(id) }
    }
    pub fn args(&self, args: &[A]) -> Vec<f32> {
        args.iter().map(|a| match a { I(id) => self.f(*id).into(), N(x) => *x }).collect()
    }
    /// `on` 0: on whom the script runs for.
    pub fn ask(&mut self, name: &str, on: u32, args: &[A]) -> f32 {
        let args = self.args(args);
        let got = self.p.call(name, Some(self.f(on)).filter(|f| *f != 0), &args, self.run);
        self.heard = self.p.orders();
        got.0
    }
    pub fn is(&mut self, name: &str, on: u32, args: &[A], wanted: f32) {
        let got = self.ask(name, on, args);
        assert_eq!(got, wanted, "{name} on {on} with {args:?}");
    }
    /// A statement: NVForever answers 0 to all of them.
    pub fn does(&mut self, name: &str, on: u32, args: &[A]) {
        self.is(name, on, args, 0.0);
    }
    /// Whether the last call asked for this: `story::Do`, who, what.
    pub fn told(&self, what: i32, who: u32, of: u32) {
        let (who, of) = (self.f(who), self.f(of));
        assert!(self.heard.iter().any(|o| (o.what_to_do, o.who, o.what) == (what, who.into(), of.into())), "{what} {who} {of}: {:?}", self.heard);
    }
    pub fn instance(&self, id: u32) -> u16 {
        let f = self.f(id);
        self.g.s.instances.iter().position(|i| i.owner == f).unwrap() as u16
    }
    pub fn wait(&mut self, seconds: f32) {
        for _ in 0..(seconds * 10.0) as u32 {
            self.p.tick(0.1);
        }
    }
    /// The player stands in the field.
    pub fn outdoors(&mut self) {
        let field = self.f(FIELD);
        self.ask("MoveTo", id::ME, &[I(POST)]);
        self.p.enter(field);
    }
    pub fn silent(&self) {
        assert!(self.heard.is_empty(), "{:?}", self.heard);
    }
}
