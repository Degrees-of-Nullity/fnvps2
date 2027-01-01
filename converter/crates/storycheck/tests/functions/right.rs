//! Law 22.4: what each function does when it is called rightly. The numbers are what NVForever answers (its crate `fnv-game`, functions/*.rs),
//! read there and not in our code; where we have less than it on purpose, the line says so.

use crate::world::*;
use story::small::id::*;
use story::NO_INSTANCE;
use storycheck::Now;

type Row = (&'static str, fn(&mut W));

// Actor values.
const STRENGTH: f32 = 5.0;
const CHARISMA: f32 = 8.0;
const HEALTH: f32 = 16.0;
const LEG: f32 = 25.0;
const BARTER: f32 = 32.0;
const SCIENCE: f32 = 40.0;
// `story::Do`.
const SPEAK: i32 = 1;
const MENU: i32 = 6;
const CHANGED: i32 = 8;
const FADES: i32 = 9;
const UNFADES: i32 = 10;
const USED: i32 = 11;
const SOUNDS: i32 = 12;
const ACT: i32 = 13;
const LOOKS: i32 = 14;
/// One line for each function with something behind it.
#[rustfmt::skip]
pub const ROWS: &[Row] = &[
    ("GetStage", |w| {
        w.is("GetStage", 0, &[I(QUEST)], 0.0); w.ask("SetStage", 0, &[I(QUEST), N(10.0)]); w.is("GetStage", 0, &[I(QUEST)], 10.0);
    }),
    ("GetStageDone", |w| {
        w.ask("SetStage", 0, &[I(QUEST), N(30.0)]); w.is("GetStageDone", 0, &[I(QUEST), N(30.0)], 1.0); w.is("GetStageDone", 0, &[I(QUEST), N(10.0)], 0.0);
    }),
    ("SetStage", |w| {
        w.does("SetStage", 0, &[I(QUEST), N(10.0)]); assert_eq!(w.p.stage(w.g.f(QUEST)), 10); w.does("SetStage", 0, &[I(QUEST), N(11.0)]); assert_eq!(w.p.stage(w.g.f(QUEST)), 10);
    }),
    ("StartQuest", |w| {
        w.is("GetQuestRunning", 0, &[I(CIRCLE)], 0.0); w.does("StartQuest", 0, &[I(CIRCLE)]); w.is("GetQuestRunning", 0, &[I(CIRCLE)], 1.0);
    }),
    ("StopQuest", |w| {
        w.does("StopQuest", 0, &[I(QUEST)]); w.is("GetQuestRunning", 0, &[I(QUEST)], 0.0); w.is("GetQuestCompleted", 0, &[I(QUEST)], 0.0);
    }),
    ("CompleteQuest", |w| {
        w.does("CompleteQuest", 0, &[I(QUEST)]); assert_eq!(w.p.quest_flags(w.g.f(QUEST)), 3); w.told(22, 0, QUEST);
    }),
    ("FailQuest", |w| {
        w.does("FailQuest", 0, &[I(QUEST)]); assert_eq!(w.p.quest_flags(w.g.f(QUEST)), 7);
    }),
    ("GetQuestRunning", |w| {
        w.is("GetQuestRunning", 0, &[I(QUEST)], 1.0); w.is("GetQuestRunning", 0, &[I(CIRCLE)], 0.0);
    }),
    ("GetQuestCompleted", |w| {
        w.is("GetQuestCompleted", 0, &[I(QUEST)], 0.0); w.ask("CompleteQuest", 0, &[I(QUEST)]); w.is("GetQuestCompleted", 0, &[I(QUEST)], 1.0);
    }),
    ("GetQuestFailed", |w| {
        w.ask("CompleteQuest", 0, &[I(QUEST)]); w.is("GetQuestFailed", 0, &[I(QUEST)], 0.0); w.ask("FailQuest", 0, &[I(QUEST)]); w.is("GetQuestFailed", 0, &[I(QUEST)], 1.0);
    }),
    ("SetObjectiveDisplayed", |w| {
        w.does("SetObjectiveDisplayed", 0, &[I(QUEST), N(10.0), N(1.0)]); assert_eq!(w.p.goal(w.g.f(QUEST), 10), 1); w.does("SetObjectiveDisplayed", 0, &[I(QUEST), N(10.0), N(0.0)]); assert_eq!(w.p.goal(w.g.f(QUEST), 10), 0); // nothing is asked of a quest that is over
        w.ask("CompleteQuest", 0, &[I(QUEST)]); w.does("SetObjectiveDisplayed", 0, &[I(QUEST), N(10.0), N(1.0)]); assert_eq!(w.p.goal(w.g.f(QUEST), 10), 0);
    }),
    ("SetObjectiveCompleted", |w| {
        w.does("SetObjectiveCompleted", 0, &[I(QUEST), N(20.0), N(1.0)]); assert_eq!((w.p.goal(w.g.f(QUEST), 20), w.p.goal(w.g.f(QUEST), 10)), (2, 0)); w.does("SetObjectiveCompleted", 0, &[I(QUEST), N(20.0), N(0.0)]); assert_eq!(w.p.goal(w.g.f(QUEST), 20), 0);
    }),
    ("GetObjectiveDisplayed", |w| {
        w.is("GetObjectiveDisplayed", 0, &[I(QUEST), N(10.0)], 0.0); w.p.set_goal(w.g.f(QUEST), 10, 1, 1); w.is("GetObjectiveDisplayed", 0, &[I(QUEST), N(10.0)], 1.0); w.is("GetObjectiveDisplayed", 0, &[I(QUEST), N(20.0)], 0.0);
    }),
    ("GetObjectiveCompleted", |w| {
        w.p.set_goal(w.g.f(QUEST), 10, 1, 1); w.is("GetObjectiveCompleted", 0, &[I(QUEST), N(10.0)], 0.0); w.p.set_goal(w.g.f(QUEST), 10, 2, 1); w.is("GetObjectiveCompleted", 0, &[I(QUEST), N(10.0)], 1.0);
    }),
    ("CompleteAllObjectives", |w| {
        w.p.set_goal(w.g.f(QUEST), 10, 1, 1); w.does("CompleteAllObjectives", 0, &[I(QUEST)]); assert_eq!((w.p.goal(w.g.f(QUEST), 10), w.p.goal(w.g.f(QUEST), 20)), (3, 2)); // those that nobody saw too
    }),
    ("ForceActiveQuest", |w| {
        w.does("ForceActiveQuest", 0, &[I(CLOCK)]); assert_eq!(w.p.now(Now::ActiveQuest), f32::from(w.f(CLOCK)));
    }),
    ("GetSecondsPassed", |w| {
        w.is("GetSecondsPassed", 0, &[], 0.0); w.run.instance = w.instance(CLOCK); for _ in 0..5 { w.p.tick(0.5); } let got = w.ask("GetSecondsPassed", 0, &[]); assert!((1.0..=1.5).contains(&got), "{got}"); // the clock's script runs in every second
    }),
    ("GetSelf", |w| {
        w.run.me = w.f(POTTER); let me = w.f(POTTER).into(); w.is("GetSelf", 0, &[], me); w.run.me = 0; w.is("GetSelf", 0, &[], 0.0);
    }),
    ("GetActionRef", |w| {
        w.run.other = w.f(ME); let me = w.f(ME).into(); w.is("GetActionRef", 0, &[], me); w.run.other = 0; w.is("GetActionRef", 0, &[], 0.0);
    }),
    ("IsActionRef", |w| {
        w.run.other = w.f(ME); w.is("IsActionRef", 0, &[I(ME)], 1.0); w.is("IsActionRef", 0, &[I(POTTER)], 0.0);
    }),
    ("GetLinkedRef", |w| {
        let till = w.f(TILL).into(); w.is("GetLinkedRef", LEDGER, &[], till); w.is("GetLinkedRef", KILN, &[], 0.0);
    }),
    ("GetParentRef", |w| {
        let smoke = w.f(SMOKE).into(); w.is("GetParentRef", ASH, &[], smoke); w.is("GetParentRef", SMOKE, &[], 0.0);
    }),
    ("GetRandomPercent", |w| {
        let all: Vec<f32> = (0..3000).map(|_| w.ask("GetRandomPercent", 0, &[])).collect(); assert!(all.iter().all(|x| (0.0..=99.0).contains(x) && x.fract() == 0.0) && all.contains(&0.0) && all.contains(&99.0)); let half = all.iter().filter(|x| **x < 50.0).count(); assert!((1350..1650).contains(&half), "{half}");
    }),
    ("GetIsID", |w| {
        w.is("GetIsID", POTTER, &[I(POTTER_KIND)], 1.0); w.is("GetIsID", POTTER, &[I(CAT_KIND)], 0.0); w.is("GetIsID", COAL_HEAP, &[I(COAL)], 1.0); w.is("GetIsID", POTTER, &[I(POTTER)], 1.0); // or itself
    }),
    ("GetIsReference", |w| {
        w.is("GetIsReference", POTTER, &[I(POTTER)], 1.0); w.is("GetIsReference", POTTER, &[I(CAT)], 0.0);
    }),
    ("GetIsRace", |w| {
        w.is("GetIsRace", POTTER, &[I(RACE)], 1.0); w.is("GetIsRace", POTTER, &[I(OTHER_RACE)], 0.0); w.is("GetIsRace", ME, &[I(OTHER_RACE)], 1.0);
    }),
    ("GetIsSex", |w| {
        w.is("GetIsSex", POTTER, &[N(1.0)], 1.0); w.is("GetIsSex", POTTER, &[N(0.0)], 0.0); w.is("GetIsSex", ME, &[N(0.0)], 1.0); w.p.set_sex(1); w.is("GetIsSex", ME, &[N(1.0)], 1.0);
    }),
    ("GetIsCreatureType", |w| {
        w.is("GetIsCreatureType", CAT, &[N(3.0)], 1.0); w.is("GetIsCreatureType", CAT, &[N(2.0)], 0.0); w.is("GetIsCreatureType", POTTER, &[N(0.0)], 0.0); // who is a person is none
    }),
    ("GetIsVoiceType", |w| {
        w.is("GetIsVoiceType", POTTER, &[I(VOICE)], 1.0); w.is("GetIsVoiceType", POTTER, &[I(VOICES)], 1.0); w.is("GetIsVoiceType", POTTER, &[I(PEOPLE)], 0.0); w.is("GetIsVoiceType", CAT, &[I(VOICE)], 0.0); w.is("GetIsVoiceType", CAT, &[I(VOICES)], 0.0);
    }),
    ("GetInFaction", |w| {
        w.is("GetInFaction", POTTER, &[I(GUILD)], 1.0); w.is("GetInFaction", POTTER, &[I(RIVALS)], 0.0); w.is("GetInFaction", CAT, &[I(GUILD)], 0.0);
    }),
    ("GetFactionRank", |w| {
        w.is("GetFactionRank", POTTER, &[I(GUILD)], 0.0); w.is("GetFactionRank", POTTER, &[I(RIVALS)], -1.0);
    }),
    ("SetFactionRank", |w| {
        w.does("SetFactionRank", POTTER, &[I(GUILD), N(3.0)]); w.is("GetFactionRank", POTTER, &[I(GUILD)], 3.0); w.does("SetFactionRank", POTTER, &[I(GUILD), N(300.0)]); w.is("GetFactionRank", POTTER, &[I(GUILD)], 127.0); w.does("SetFactionRank", POTTER, &[I(GUILD), N(-1.0)]); w.is("GetInFaction", POTTER, &[I(GUILD)], 0.0);
    }),
    ("AddToFaction", |w| {
        w.does("AddToFaction", CAT, &[I(GUILD), N(2.0)]); w.is("GetFactionRank", CAT, &[I(GUILD)], 2.0); w.is("GetInFaction", GUARD, &[I(GUILD)], 0.0);
    }),
    ("RemoveFromFaction", |w| {
        w.does("RemoveFromFaction", POTTER, &[I(GUILD)]); w.is("GetInFaction", POTTER, &[I(GUILD)], 0.0); w.is("GetFactionRank", POTTER, &[I(GUILD)], -1.0);
    }),
    ("IsInList", |w| {
        w.is("IsInList", POTTER, &[I(PEOPLE)], 1.0); w.is("IsInList", GUARD, &[I(PEOPLE)], 0.0); w.is("IsInList", COAL_HEAP, &[I(SUPPLIES)], 1.0);
    }),
    ("GetActorValue", |w| {
        w.is("GetActorValue", POTTER, &[N(STRENGTH)], 5.0); w.is("GetActorValue", POTTER, &[N(HEALTH)], 50.0); w.is("GetActorValue", POTTER, &[N(BARTER)], 20.0); w.is("GetActorValue", POTTER, &[N(LEG)], 100.0); w.is("GetActorValue", ME, &[N(STRENGTH)], 5.0);
    }),
    ("GetBaseActorValue", |w| {
        for who in [POTTER, ME] { w.ask("SetActorValue", who, &[N(STRENGTH), N(7.0)]); w.ask("ModActorValue", who, &[N(STRENGTH), N(1.0)]); w.is("GetBaseActorValue", who, &[N(STRENGTH)], 7.0); let whole = w.ask("GetBaseActorValue", who, &[N(HEALTH)]); w.ask("ModActorValue", who, &[N(HEALTH), N(10.0)]); w.is("GetBaseActorValue", who, &[N(HEALTH)], whole); }
    }),
    ("GetPermanentActorValue", |w| {
        for who in [POTTER, ME] { let whole = w.ask("GetPermanentActorValue", who, &[N(HEALTH)]); w.ask("DamageActorValue", who, &[N(HEALTH), N(10.0)]); w.is("GetPermanentActorValue", who, &[N(HEALTH)], whole); w.ask("ModActorValue", who, &[N(HEALTH), N(5.0)]); w.is("GetPermanentActorValue", who, &[N(HEALTH)], whole + 5.0); }
    }),
    ("SetActorValue", |w| {
        w.does("SetActorValue", POTTER, &[N(CHARISMA), N(9.0)]); w.is("GetActorValue", POTTER, &[N(CHARISMA)], 9.0); w.does("SetActorValue", POTTER, &[N(BARTER), N(44.0)]); w.is("GetActorValue", POTTER, &[N(BARTER)], 44.0); // of a skill of the player the points are set, and what comes of the attributes is added
        let natural = w.ask("GetActorValue", ME, &[N(SCIENCE)]); w.does("SetActorValue", ME, &[N(SCIENCE), N(10.0)]); w.is("GetActorValue", ME, &[N(SCIENCE)], natural + 10.0); w.does("SetActorValue", ME, &[N(STRENGTH), N(7.0)]); w.is("GetActorValue", ME, &[N(STRENGTH)], 7.0);
    }),
    ("ModActorValue", |w| {
        for who in [POTTER, ME] { w.does("ModActorValue", who, &[N(STRENGTH), N(2.0)]); w.is("GetActorValue", who, &[N(STRENGTH)], 7.0); w.does("ModActorValue", who, &[N(STRENGTH), N(-3.0)]); w.is("GetActorValue", who, &[N(STRENGTH)], 4.0); }
    }),
    ("DamageActorValue", |w| {
        for who in [POTTER, ME] { let whole = w.ask("GetActorValue", who, &[N(HEALTH)]); w.does("DamageActorValue", who, &[N(HEALTH), N(10.0)]); w.does("DamageActorValue", who, &[N(HEALTH), N(-5.0)]); w.is("GetActorValue", who, &[N(HEALTH)], whole - 15.0); w.does("DamageActorValue", who, &[N(STRENGTH), N(-2.0)]); w.is("GetActorValue", who, &[N(STRENGTH)], 3.0); } // the sign does not count
        w.does("DamageActorValue", POTTER, &[N(HEALTH), N(100.0)]); w.is("GetDead", POTTER, &[], 1.0);
    }),
    ("RestoreActorValue", |w| {
        for who in [POTTER, ME] { let whole = w.ask("GetActorValue", who, &[N(HEALTH)]); w.ask("DamageActorValue", who, &[N(HEALTH), N(20.0)]); w.does("RestoreActorValue", who, &[N(HEALTH), N(5.0)]); w.does("RestoreActorValue", who, &[N(HEALTH), N(-5.0)]); w.is("GetActorValue", who, &[N(HEALTH)], whole - 10.0); w.does("RestoreActorValue", who, &[N(HEALTH), N(100.0)]); w.is("GetActorValue", who, &[N(HEALTH)], whole); w.does("RestoreActorValue", who, &[N(STRENGTH), N(4.0)]); w.is("GetActorValue", who, &[N(STRENGTH)], 5.0); } // no more than was lost
    }),
    ("GetHealthPercentage", |w| {
        w.is("GetHealthPercentage", POTTER, &[], 1.0); w.ask("DamageActorValue", POTTER, &[N(HEALTH), N(20.0)]); w.is("GetHealthPercentage", POTTER, &[], 0.6); w.ask("ModActorValue", POTTER, &[N(HEALTH), N(20.0)]); w.is("GetHealthPercentage", POTTER, &[], 1.0); w.ask("KillActor", POTTER, &[]); w.is("GetHealthPercentage", POTTER, &[], 0.0);
    }),
    ("ResetHealth", |w| {
        for who in [POTTER, ME] { let whole = w.ask("GetActorValue", who, &[N(HEALTH)]); w.ask("DamageActorValue", who, &[N(HEALTH), N(20.0)]); w.ask("DamageActorValue", who, &[N(LEG), N(30.0)]); w.does("ResetHealth", who, &[]); w.is("GetActorValue", who, &[N(HEALTH)], whole); w.is("GetActorValue", who, &[N(LEG)], 100.0); }
    }),
    ("GetLevel", |w| {
        w.is("GetLevel", GUARD, &[], 7.0); w.is("GetLevel", ME, &[], 1.0); w.is("GetLevel", 0, &[], 1.0); // without somebody: the player
    }),
    ("SetLevel", |w| {
        w.does("SetLevel", ME, &[N(5.0)]); w.is("GetLevel", ME, &[], 5.0); w.is("GetActorValue", ME, &[N(24.0)], 1700.0); w.does("SetLevel", ME, &[N(300.0)]); assert!(w.ask("GetLevel", ME, &[]) >= 50.0); // with the experience that it begins with; of others there is no place for it in our state
    }),
    ("RewardXP", |w| {
        w.does("RewardXP", 0, &[N(50.7)]); w.told(23, 0, 0); w.is("GetActorValue", ME, &[N(24.0)], 50.0); w.does("RewardXP", 0, &[N(150.0)]); w.is("GetLevel", ME, &[], 2.0);
    }),
    ("ResetXP", |w| {
        w.ask("RewardXP", 0, &[N(50.0)]); w.does("ResetXP", 0, &[]); w.is("GetActorValue", ME, &[N(24.0)], 0.0);
    }),
    ("RewardKarma", |w| {
        w.does("RewardKarma", 0, &[N(50.0)]); w.does("RewardKarma", 0, &[N(-80.0)]); w.is("GetActorValue", ME, &[N(23.0)], -30.0);
    }),
    ("IsPlayerTagSkill", |w| {
        w.is("IsPlayerTagSkill", 0, &[N(SCIENCE)], 0.0); w.p.set_tag(1, 40); w.is("IsPlayerTagSkill", 0, &[N(SCIENCE)], 1.0); w.is("IsPlayerTagSkill", 0, &[N(0.0)], 0.0);
    }),
    ("SetPlayerTagSkill", |w| {
        w.does("SetPlayerTagSkill", 0, &[N(36.0), N(0.0)]); w.does("SetPlayerTagSkill", 0, &[N(37.0), N(1.0)]); w.does("SetPlayerTagSkill", 0, &[N(SCIENCE), N(0.0)]); assert_eq!((w.p.tag(0), w.p.tag(1)), (40, 37)); w.does("SetPlayerTagSkill", 0, &[N(36.0), N(4.0)]); w.is("IsPlayerTagSkill", 0, &[N(36.0)], 0.0);
    }),
    ("SetTagSkills", |w| {
        w.does("SetTagSkills", 0, &[N(3.0)]); assert_eq!((w.p.menu(), w.p.now(Now::MenuPoints)), (1048, 3.0)); w.told(MENU, 0, 0);
    }),
    ("ShowNameMenu", |w| {
        w.does("ShowNameMenu", 0, &[]); assert_eq!(w.p.menu(), 1051);
    }),
    ("GetPlayerName", |w| {
        w.does("GetPlayerName", 0, &[]); assert_eq!(w.p.menu(), 1051);
    }),
    ("ShowRaceMenu", |w| {
        w.does("ShowRaceMenu", 0, &[]); assert_eq!(w.p.menu(), 1036);
    }),
    ("ShowLoveTesterMenuParams", |w| {
        w.does("ShowLoveTesterMenuParams", 0, &[N(33.0)]); assert_eq!((w.p.menu(), w.p.now(Now::AttributePoints)), (1074, 33.0));
    }),
    ("AddSPECIALPoints", |w| {
        w.does("AddSPECIALPoints", 0, &[N(2.0)]); assert_eq!((w.p.menu(), w.p.now(Now::AttributePoints)), (1074, 37.0)); // two more than the five of each
    }),
    ("ShowTraitMenu", |w| {
        w.does("ShowTraitMenu", 0, &[]); assert_eq!(w.p.menu(), 1084);
    }),
    ("ShowRecipeMenu", |w| {
        w.does("ShowRecipeMenu", 0, &[I(GLAZES)]); assert_eq!((w.p.menu(), w.p.now(Now::Making)), (1077, f32::from(w.f(GLAZES))));
    }),
    ("ShowBarterMenu", |w| {
        w.does("ShowBarterMenu", POTTER, &[N(-150.0)]); assert_eq!((w.p.menu(), w.p.now(Now::Trader), w.p.now(Now::Discount)), (1053, f32::from(w.f(POTTER)), -100.0));
    }),
    ("SetSPECIALPoints", |w| {
        w.does("SetSPECIALPoints", 0, &[N(40.0)]); assert_eq!((w.p.menu(), w.p.now(Now::AttributePoints)), (1048, 40.0));
    }),
    ("SexChange", |w| {
        w.does("SexChange", ME, &[N(1.0)]); w.is("GetIsSex", ME, &[N(1.0)], 1.0); w.does("SexChange", ME, &[]); w.is("GetIsSex", ME, &[N(1.0)], 0.0); w.does("SexChange", ME, &[N(0.0)]); w.is("GetIsSex", ME, &[N(1.0)], 0.0); // of others it is the file's
    }),
    ("AddPerk", |w| {
        w.ask("AddPerk", 0, &[I(PERK)]); w.is("HasPerk", 0, &[I(PERK)], 1.0); w.is("GetActorValue", ME, &[N(STRENGTH)], 7.0); w.ask("AddPerk", 0, &[I(PERK)]); w.is("GetActorValue", ME, &[N(STRENGTH)], 7.0); // more ranks: elsewhere
        // For the teammates (1), or for somebody else: not the player's.
        w.ask("RemovePerk", 0, &[I(PERK)]); w.ask("AddPerk", 0, &[I(PERK), N(1.0)]); w.ask("AddPerk", POTTER, &[I(PERK)]); w.is("HasPerk", 0, &[I(PERK)], 0.0); w.is("GetActorValue", ME, &[N(STRENGTH)], 5.0);
        w.ask("AddPerk", 0, &[I(PERK), N(0.0)]); w.is("HasPerk", 0, &[I(PERK), N(0.0)], 1.0); w.is("HasPerk", 0, &[I(PERK), N(1.0)], 0.0);
    }),
    ("RemovePerk", |w| {
        w.ask("AddPerk", 0, &[I(PERK)]); w.ask("RemovePerk", 0, &[I(PERK)]); w.is("HasPerk", 0, &[I(PERK)], 0.0); w.is("GetActorValue", ME, &[N(STRENGTH)], 5.0);
        w.ask("AddPerk", 0, &[I(PERK)]); w.ask("RemovePerk", 0, &[I(PERK), N(1.0)]); w.ask("RemovePerk", POTTER, &[I(PERK)]); w.is("HasPerk", 0, &[I(PERK)], 1.0);
    }),
    ("RemoveSpell", |w| {
        w.is("RemoveSpell", ME, &[I(CRAVING)], 1.0); w.is("GetActorValue", ME, &[N(STRENGTH)], 5.0); w.p.set_habit(w.g.f(CRAVING), 1); w.is("GetActorValue", ME, &[N(STRENGTH)], 4.0);
        w.ask("RemoveSpell", POTTER, &[I(CRAVING)]); w.is("GetActorValue", ME, &[N(STRENGTH)], 4.0); w.ask("RemoveSpell", ME, &[I(CRAVING)]); w.is("GetActorValue", ME, &[N(STRENGTH)], 5.0);
    }),
    ("HasPerk", |w| {
        w.is("HasPerk", 0, &[I(PERK)], 0.0); w.p.set_perk(w.g.f(PERK), 1); w.is("HasPerk", 0, &[I(PERK)], 1.0);
    }),
    ("IsHardcore", |w| {
        w.is("IsHardcore", 0, &[], 0.0); w.ask("SetHardcore", 0, &[N(1.0)]); w.is("IsHardcore", 0, &[], 1.0);
    }),
    ("SetHardcore", |w| {
        w.does("SetHardcore", 0, &[N(0.5)]); w.is("IsHardcore", 0, &[], 1.0); w.does("SetHardcore", 0, &[N(0.0)]); w.is("IsHardcore", 0, &[], 0.0);
    }),
    ("GetPCMiscStat", |w| {
        w.is("GetPCMiscStat", 0, &[N(3.0)], 0.0); w.ask("ModPCMiscStat", 0, &[N(3.0), N(2.0)]); w.is("GetPCMiscStat", 0, &[N(3.0)], 2.0); w.is("GetPCMiscStat", 0, &[N(4.0)], 0.0);
    }),
    ("ModPCMiscStat", |w| {
        w.does("ModPCMiscStat", 0, &[N(3.0), N(2.0)]); w.does("ModPCMiscStat", 0, &[N(3.0), N(-0.5)]); w.is("GetPCMiscStat", 0, &[N(3.0)], 1.5);
    }),
    ("EnablePlayerControls", |w| {
        w.ask("DisablePlayerControls", 0, &[N(1.0); 7]); w.does("EnablePlayerControls", 0, &[N(1.0), N(0.0), N(0.0), N(0.0), N(0.0), N(0.0), N(1.0)]); assert_eq!(w.p.now(Now::Controls), 62.0); w.does("EnablePlayerControls", 0, &[N(0.0)]); assert_eq!(w.p.now(Now::Controls), 0.0); // those that are not named come back
    }),
    ("DisablePlayerControls", |w| {
        w.does("DisablePlayerControls", 0, &[]); assert_eq!(w.p.now(Now::Controls), 7.0); w.told(24, 0, 0); w.does("DisablePlayerControls", 0, &[N(0.0), N(0.0), N(0.0), N(1.0)]); assert_eq!(w.p.now(Now::Controls), 15.0);
    }),
    ("GetPlayerControlsDisabled", |w| {
        w.is("GetPlayerControlsDisabled", 0, &[], 0.0); w.ask("DisablePlayerControls", 0, &[]); w.is("GetPlayerControlsDisabled", 0, &[], 1.0); w.is("GetPlayerControlsDisabled", 0, &[N(0.0), N(1.0)], 1.0); w.is("GetPlayerControlsDisabled", 0, &[N(0.0), N(0.0), N(0.0), N(1.0)], 0.0);
    }),
    ("Autosave", |w| {
        w.does("Autosave", 0, &[]); w.told(26, 0, 0);
    }),
    ("AddItem", |w| {
        w.does("AddItem", ME, &[I(COAL), N(4.0)]); w.told(20, ME, COAL); w.is("GetItemCount", ME, &[I(COAL)], 4.0); w.does("AddItem", ME, &[I(SUPPLIES), N(2.0)]); w.is("GetItemCount", ME, &[I(COAL)], 6.0); w.is("GetItemCount", ME, &[I(SAND)], 2.0); for n in [0.0, -2.0] { w.does("AddItem", ME, &[I(COAL), N(n)]); w.is("GetItemCount", ME, &[I(COAL)], 6.0); } // it never takes
        w.does("AddItem", ME, &[I(TOKEN), N(3.0)]); assert_eq!(w.p.variable(w.g.var(TOKEN, 0)), 1.0); // told once, not three times
    }),
    ("RemoveItem", |w| {
        w.ask("AddItem", ME, &[I(COAL), N(4.0)]); w.does("RemoveItem", ME, &[I(COAL), N(3.0)]); w.is("GetItemCount", ME, &[I(COAL)], 1.0); for n in [0.0, -2.0] { w.does("RemoveItem", ME, &[I(COAL), N(n)]); w.is("GetItemCount", ME, &[I(COAL)], 1.0); } w.does("RemoveItem", ME, &[I(SUPPLIES), N(9.0)]); w.is("GetItemCount", ME, &[I(COAL)], 0.0); // it never gives
    }),
    ("RemoveAllItems", |w| {
        w.does("RemoveAllItems", SHELF, &[I(ME)]); w.is("GetItemCount", SHELF, &[I(SLIP)], 0.0); w.is("GetItemCount", ME, &[I(SLIP)], 4.0); w.is("GetItemCount", ME, &[I(SAND)], 3.0); w.does("RemoveAllItems", ME, &[]); w.is("GetItemCount", ME, &[I(SLIP)], 0.0);
    }),
    ("RemoveMe", |w| {
        w.ask("AddItem", ME, &[I(TOKEN), N(3.0)]); w.run = storycheck::For { me: 0, other: w.f(ME), instance: w.instance(TOKEN) }; w.does("RemoveMe", 0, &[]); w.is("GetItemCount", ME, &[I(TOKEN)], 2.0); w.does("RemoveMe", 0, &[I(SHELF)]); w.is("GetItemCount", ME, &[I(TOKEN)], 1.0); w.is("GetItemCount", SHELF, &[I(TOKEN)], 1.0); let args = w.args(&[]); assert!(w.p.call("RemoveMe", None, &args, w.run).1); // the rest of its script is not run
    }),
    ("GetItemCount", |w| {
        w.is("GetItemCount", SHELF, &[I(SLIP)], 4.0); w.is("GetItemCount", SHELF, &[I(SAND)], 3.0); w.is("GetItemCount", SHELF, &[I(SUPPLIES)], 3.0); w.is("GetItemCount", SHELF, &[I(COAL)], 0.0);
    }),
    ("EquipItem", |w| {
        w.does("EquipItem", ME, &[I(APRON)]); w.is("GetEquipped", ME, &[I(APRON)], 0.0); w.ask("AddItem", ME, &[I(APRON), N(1.0)]); w.does("EquipItem", ME, &[I(APRON)]); w.is("GetEquipped", ME, &[I(APRON)], 1.0); w.ask("AddItem", ME, &[I(TOKEN), N(1.0)]); w.does("EquipItem", ME, &[I(TOKEN)]); assert_eq!(w.p.variable(w.g.var(TOKEN, 0)), 2.0); w.is("GetEquipped", ME, &[I(APRON)], 1.0); w.ask("AddItem", ME, &[I(SALVE), N(2.0)]); w.does("EquipItem", ME, &[I(SALVE)]); w.is("GetItemCount", ME, &[I(SALVE)], 1.0); // eaten
    }),
    ("UnequipItem", |w| {
        w.ask("AddItem", ME, &[I(TOKEN), N(1.0)]); w.ask("EquipItem", ME, &[I(TOKEN)]); w.does("UnequipItem", ME, &[I(TOKEN)]); w.is("GetEquipped", ME, &[I(TOKEN)], 0.0); assert_eq!(w.p.variable(w.g.var(TOKEN, 0)), 3.0); w.is("GetItemCount", ME, &[I(TOKEN)], 1.0);
    }),
    ("GetEquipped", |w| {
        w.is("GetEquipped", ME, &[I(APRON)], 0.0); w.ask("AddItem", ME, &[I(APRON), N(1.0)]); w.is("GetEquipped", ME, &[I(APRON)], 0.0); w.ask("EquipItem", ME, &[I(APRON)]); w.is("GetEquipped", ME, &[I(APRON)], 1.0); w.is("GetEquipped", ME, &[I(SUPPLIES)], 0.0);
    }),
    ("AddNote", |w| {
        w.does("AddNote", 0, &[I(NOTE)]); w.told(28, 0, NOTE); w.is("GetHasNote", 0, &[I(NOTE)], 1.0); w.does("AddNote", 0, &[I(NOTE)]); w.silent(); // told once
    }),
    ("RemoveNote", |w| {
        w.ask("AddNote", 0, &[I(NOTE)]); w.does("RemoveNote", 0, &[I(NOTE)]); w.is("GetHasNote", 0, &[I(NOTE)], 0.0);
    }),
    ("GetHasNote", |w| {
        w.is("GetHasNote", 0, &[I(NOTE)], 0.0); w.ask("AddNote", 0, &[I(NOTE)]); w.is("GetHasNote", 0, &[I(NOTE)], 1.0);
    }),
    ("Enable", |w| {
        w.does("Enable", CAT, &[]); assert!(w.p.visible(w.g.f(CAT))); w.told(CHANGED, CAT, 0); let before = w.p.save(); w.does("Enable", ASH, &[]); assert_eq!(w.p.save(), before); // what follows another is switched only by it
    }),
    ("Disable", |w| {
        w.does("Disable", POTTER, &[]); assert!(!w.p.visible(w.g.f(POTTER))); w.does("Disable", ME, &[]); assert!(w.p.visible(w.g.f(ME))); // never the player
    }),
    ("GetDisabled", |w| {
        w.is("GetDisabled", CAT, &[], 1.0); w.is("GetDisabled", POTTER, &[], 0.0); w.is("GetDisabled", ASH, &[], 0.0); w.ask("Enable", SMOKE, &[]); w.is("GetDisabled", ASH, &[], 1.0);
    }),
    ("MarkForDelete", |w| {
        w.does("MarkForDelete", POTTER, &[]); assert!(!w.p.visible(w.g.f(POTTER))); w.told(CHANGED, POTTER, 0);
    }),
    ("MoveTo", |w| {
        w.does("MoveTo", POTTER, &[I(POST), N(1.0), N(2.0), N(3.0)]); for (axis, x) in [(0.0, 11.0), (1.0, 22.0), (2.0, 33.0)] { w.is("GetPos", POTTER, &[N(axis)], x); } w.is("GetInCell", POTTER, &[I(FIELD)], 1.0); let turned = w.ask("GetAngle", POTTER, &[N(2.0)]); assert!((turned - 57.29578).abs() < 1e-3); w.does("MoveTo", ME, &[I(POST)]); w.told(25, ME, FIELD);
    }),
    ("GetDistance", |w| {
        w.is("GetDistance", ME, &[I(POTTER)], 100.0); w.is("GetDistance", GUARD, &[I(POTTER)], 100.0); assert!(w.ask("GetDistance", ME, &[I(COAL_HEAP)]) >= 1e6); // in another place; NVForever says the largest number that there is
    }),
    ("GetPos", |w| {
        for (axis, x) in [(0.0, 0.0), (1.0, 400.0), (2.0, 90.0)] { w.is("GetPos", SMOKE, &[N(axis)], x); }
    }),
    ("SetPos", |w| {
        w.does("SetPos", POTTER, &[N(1.0), N(-7.5)]); w.is("GetPos", POTTER, &[N(1.0)], -7.5); w.is("GetPos", POTTER, &[N(0.0)], 100.0); w.does("SetPos", POTTER, &[N(1.0), N(1.0)]); w.told(CHANGED, POTTER, 0);
    }),
    ("GetAngle", |w| {
        let got = w.ask("GetAngle", POST, &[N(2.0)]); assert!((got - 57.29578).abs() < 1e-3, "{got}"); w.is("GetAngle", POST, &[N(0.0)], 0.0); // only how something is turned about the upright is kept
    }),
    ("SetAngle", |w| {
        w.does("SetAngle", POTTER, &[N(2.0), N(90.0)]); w.told(CHANGED, POTTER, 0); let got = w.ask("GetAngle", POTTER, &[N(2.0)]); assert!((got - 90.0).abs() < 1e-3, "{got}");
    }),
    ("GetInCell", |w| {
        w.is("GetInCell", ME, &[I(HALL)], 1.0); w.is("GetInCell", ME, &[I(YARD)], 0.0);
    }),
    ("GetInWorldspace", |w| {
        w.is("GetInWorldspace", POST, &[I(VALLEY)], 1.0); w.is("GetInWorldspace", ME, &[I(VALLEY)], 0.0);
    }),
    ("GetInSameCell", |w| {
        w.is("GetInSameCell", ME, &[I(POTTER)], 1.0); w.is("GetInSameCell", ME, &[I(COAL_HEAP)], 0.0);
    }),
    ("IsInInterior", |w| {
        w.is("IsInInterior", ME, &[], 1.0); w.is("IsInInterior", POST, &[], 0.0);
    }),
    ("Activate", |w| {
        w.does("Activate", SHELF, &[I(ME)]); w.told(USED, ME, SHELF); w.does("Activate", REEDS, &[I(ME)]); w.is("GetItemCount", ME, &[I(REED)], 0.0); w.does("Activate", KILN, &[I(ME), N(1.0)]); assert_eq!(w.p.goal(w.g.f(QUEST), 20), 1); // only with the second number its script runs
    }),
    ("Lock", |w| {
        w.does("Lock", SHELF, &[N(50.0)]); w.is("GetLocked", SHELF, &[], 1.0); // how hard it is to pick stays as in the file
    }),
    ("Unlock", |w| {
        w.does("Unlock", TILL, &[]); w.is("GetLocked", TILL, &[], 0.0);
    }),
    ("GetLocked", |w| {
        w.is("GetLocked", TILL, &[], 1.0); w.is("GetLocked", SHELF, &[], 0.0);
    }),
    ("GetOpenState", |w| {
        w.is("GetOpenState", DOOR, &[], 3.0); w.ask("SetOpenState", DOOR, &[N(1.0)]); w.is("GetOpenState", DOOR, &[], 1.0); w.is("GetOpenState", SHELF, &[], 3.0); w.is("GetOpenState", POTTER, &[], 0.0); // nobody opens people
    }),
    ("SetOpenState", |w| {
        w.does("SetOpenState", DOOR, &[N(1.0)]); w.is("GetOpenState", DOOR, &[], 1.0); w.does("SetOpenState", DOOR, &[N(0.0)]); w.told(CHANGED, DOOR, 0); w.is("GetOpenState", DOOR, &[], 3.0);
    }),
    ("SetDestroyed", |w| {
        w.does("SetDestroyed", KILN, &[N(1.0)]); w.is("GetDestroyed", KILN, &[], 1.0); w.ask("Activate", KILN, &[I(ME)]); w.silent(); w.does("SetDestroyed", KILN, &[N(0.0)]); w.is("GetDestroyed", KILN, &[], 0.0);
    }),
    ("GetDestroyed", |w| {
        w.is("GetDestroyed", SHELF, &[], 0.0); w.ask("SetDestroyed", SHELF, &[N(1.0)]); w.is("GetDestroyed", SHELF, &[], 1.0);
    }),
    ("SwapTexture", |w| {
        // Which of its pictures: 0 to 7 in bits 7 to 9. What a person has there says other things.
        let picture = |w: &W| w.p.flags(w.g.f(SHELF)) >> 7 & 7;
        w.does("SwapTexture", SHELF, &[N(5.0)]); assert_eq!(picture(w), 5); w.does("SwapTexture", SHELF, &[N(2.0)]); assert_eq!(picture(w), 2);
        w.does("SwapTexture", SHELF, &[N(99.0)]); assert_eq!(picture(w), 7); w.does("SwapTexture", SHELF, &[N(0.0)]); assert_eq!(picture(w), 0);
        let before = w.p.flags(w.g.f(POTTER)); w.ask("SwapTexture", POTTER, &[N(3.0)]); assert_eq!(w.p.flags(w.g.f(POTTER)), before);
    }),
    ("KillActor", |w| {
        w.does("KillActor", POTTER, &[I(ME)]); w.told(18, POTTER, ME); w.is("GetDead", POTTER, &[], 1.0); w.is("GetActorValue", POTTER, &[N(HEALTH)], 0.0); w.ask("SetEssential", 0, &[I(GUARD_KIND), N(1.0)]); w.does("KillActor", GUARD, &[I(ME)]); w.is("GetDead", GUARD, &[], 0.0); w.is("GetUnconscious", GUARD, &[], 1.0); // whom the story needs falls asleep
    }),
    ("GetDead", |w| {
        w.is("GetDead", POTTER, &[], 0.0); w.p.kill(w.g.f(POTTER), 0); w.is("GetDead", POTTER, &[], 1.0);
    }),
    ("GetDeadCount", |w| {
        w.is("GetDeadCount", 0, &[I(CAT_KIND)], 0.0); w.p.kill(w.g.f(CAT), 0); w.is("GetDeadCount", 0, &[I(CAT_KIND)], 1.0); w.is("GetDeadCount", 0, &[I(POTTER_KIND)], 0.0);
    }),
    ("ResurrectActor", |w| {
        w.ask("DamageActorValue", POTTER, &[N(STRENGTH), N(2.0)]); w.ask("KillActor", POTTER, &[]); w.does("ResurrectActor", POTTER, &[]); w.told(19, POTTER, 0); w.is("GetDead", POTTER, &[], 0.0); w.is("GetActorValue", POTTER, &[N(HEALTH)], 50.0); w.is("GetActorValue", POTTER, &[N(STRENGTH)], 5.0);
    }),
    ("SetUnconscious", |w| {
        w.does("SetUnconscious", POTTER, &[N(1.0)]); w.is("GetUnconscious", POTTER, &[], 1.0); w.does("SetUnconscious", POTTER, &[N(0.0)]); w.is("GetUnconscious", POTTER, &[], 0.0); w.ask("KillActor", POTTER, &[]); w.does("SetUnconscious", POTTER, &[N(1.0)]); w.is("GetDead", POTTER, &[], 0.0); w.is("GetUnconscious", POTTER, &[], 1.0); // the dead come back first
    }),
    ("GetUnconscious", |w| {
        w.is("GetUnconscious", POTTER, &[], 0.0); w.ask("SetUnconscious", POTTER, &[N(1.0)]); w.is("GetUnconscious", POTTER, &[], 1.0);
    }),
    ("SetRestrained", |w| {
        w.does("SetRestrained", POTTER, &[N(1.0)]); assert_eq!(w.p.flags(w.g.f(POTTER)) & 256, 256); w.does("SetRestrained", POTTER, &[N(0.0)]); assert_eq!(w.p.flags(w.g.f(POTTER)) & 256, 0);
    }),
    ("SayTo", |w| {
        w.does("SayTo", POTTER, &[I(ME), I(CALL)]); assert!(w.heard.iter().any(|o| (o.what_to_do, o.who) == (SPEAK, w.g.f(POTTER).into()))); w.is("IsTalking", POTTER, &[], 1.0); assert_eq!(w.p.variable(w.g.var(POTTER, 0)), 0.0); w.wait(20.0); assert_eq!(w.p.variable(w.g.var(POTTER, 0)), 1.0); // whoever waits for its end is told
    }),
    ("Say", |w| {
        w.does("Say", POTTER, &[I(CALL)]); w.is("IsTalking", POTTER, &[], 1.0); w.wait(20.0); w.is("IsTalking", POTTER, &[], 0.0);
    }),
    ("StartConversation", |w| {
        w.does("StartConversation", POTTER, &[I(ME)]); assert_eq!(w.p.talker(), w.f(POTTER)); let mut w = W::new(); w.does("StartConversation", POTTER, &[I(ME), I(COLD)]); assert_eq!(w.p.line(), w.f(105)); let mut w = W::new(); w.does("StartConversation", POTTER, &[I(GUARD), I(CALL)]); w.is("IsTalking", POTTER, &[], 1.0); assert_eq!(w.p.talker(), 0);
    }),
    ("IsTalking", |w| {
        w.is("IsTalking", POTTER, &[], 0.0); w.ask("Say", POTTER, &[I(CALL)]); w.is("IsTalking", POTTER, &[], 1.0); w.is("IsTalking", GUARD, &[], 0.0);
    }),
    ("GetTalkedToPC", |w| {
        w.is("GetTalkedToPC", POTTER, &[], 0.0); w.ask("StartConversation", POTTER, &[I(ME)]); w.is("GetTalkedToPC", POTTER, &[], 1.0); w.is("GetTalkedToPC", GUARD, &[], 0.0);
    }),
    ("AddTopic", |w| {
        w.does("AddTopic", 0, &[I(PRICE)]); w.does("AddTopic", 0, &[I(PRICE)]); assert_eq!(w.p.steps().iter().filter(|s| s.what == "topic_added").count(), 1);
    }),
    ("Look", |w| {
        w.does("Look", POTTER, &[I(ME)]); w.told(LOOKS, POTTER, ME);
    }),
    ("StopLook", |w| {
        w.does("StopLook", POTTER, &[]); w.told(LOOKS, POTTER, 0);
    }),
    ("EvaluatePackage", |w| {
        w.does("EvaluatePackage", POTTER, &[]); w.is("GetIsCurrentPackage", POTTER, &[I(IDLE)], 1.0); w.ask("SetStage", 0, &[I(QUEST), N(30.0)]); w.is("GetIsCurrentPackage", POTTER, &[I(IDLE)], 1.0); w.does("EvaluatePackage", POTTER, &[]); w.is("GetIsCurrentPackage", POTTER, &[I(STOKE)], 1.0);
    }),
    ("AddScriptPackage", |w| {
        w.is("GetIsCurrentPackage", POTTER, &[I(IDLE)], 1.0); w.does("AddScriptPackage", POTTER, &[I(STOKE)]); w.is("GetIsCurrentPackage", POTTER, &[I(STOKE)], 1.0); w.ask("EvaluatePackage", POTTER, &[]); w.is("GetIsCurrentPackage", POTTER, &[I(STOKE)], 1.0);
        // Ordered once more after it was done, it is done once more.
        let (potter, stoke) = (w.f(POTTER), w.f(STOKE));
        for _ in 0..2 { w.does("AddScriptPackage", POTTER, &[I(STOKE)]); assert_eq!(w.p.ordered(potter), stoke); w.p.package(potter, stoke, story::Event::OnPackageDone as i32); assert_eq!(w.p.ordered(potter), 0); }
    }),
    ("RemoveScriptPackage", |w| {
        w.ask("AddScriptPackage", POTTER, &[I(STOKE)]); w.does("RemoveScriptPackage", POTTER, &[]); w.is("GetIsCurrentPackage", POTTER, &[I(IDLE)], 1.0); assert_eq!(w.p.ordered(w.g.f(POTTER)), 0);
    }),
    ("GetIsCurrentPackage", |w| {
        w.is("GetIsCurrentPackage", POTTER, &[I(IDLE)], 1.0); w.is("GetIsCurrentPackage", POTTER, &[I(STOKE)], 0.0);
    }),
    ("SetGhost", |w| {
        w.does("SetGhost", POTTER, &[N(1.0)]); w.ask("DamageActorValue", POTTER, &[N(HEALTH), N(10.0)]); w.p.hurt_with(w.g.f(POTTER), 40.0, 0, 0); assert_ne!(w.p.flags(w.g.f(POTTER)) & 128, 0); w.is("GetDead", POTTER, &[], 0.0); w.does("SetGhost", POTTER, &[N(0.0)]); assert_eq!(w.p.flags(w.g.f(POTTER)) & 128, 0);
    }),
    ("SetEssential", |w| {
        w.does("SetEssential", 0, &[I(GUARD_KIND), N(1.0)]); assert_ne!(w.p.flags(w.g.f(GUARD)) & 1024, 0); w.does("SetEssential", 0, &[I(GUARD_KIND), N(0.0)]); assert_eq!(w.p.flags(w.g.f(GUARD)) & 1024, 0); w.does("SetEssential", 0, &[I(GUARD), N(1.0)]); assert_ne!(w.p.flags(w.g.f(GUARD)) & 1024, 0); // or who stands somewhere
    }),
    ("StartCombat", |w| {
        w.does("StartCombat", GUARD, &[I(ME)]); w.told(16, GUARD, ME); w.is("IsInCombat", GUARD, &[], 1.0); let me = w.f(ME).into(); w.is("GetCombatTarget", GUARD, &[], me);
    }),
    ("StopCombat", |w| {
        w.ask("StartCombat", GUARD, &[I(ME)]); w.does("StopCombat", GUARD, &[]); w.told(17, GUARD, ME); w.is("IsInCombat", GUARD, &[], 0.0);
    }),
    ("IsInCombat", |w| {
        w.is("IsInCombat", ME, &[], 0.0); w.ask("StartCombat", GUARD, &[I(ME)]); w.is("IsInCombat", GUARD, &[], 1.0); w.is("IsInCombat", ME, &[], 1.0); w.is("IsInCombat", POTTER, &[], 0.0);
    }),
    ("GetCombatTarget", |w| {
        w.is("GetCombatTarget", GUARD, &[], 0.0); w.ask("StartCombat", GUARD, &[I(POTTER)]); let who = w.f(POTTER).into(); w.is("GetCombatTarget", GUARD, &[], who);
    }),
    ("SetAlert", |w| {
        w.does("SetAlert", GUARD, &[N(1.0)]); w.is("GetIsAlerted", GUARD, &[], 1.0); w.does("SetAlert", GUARD, &[N(0.0)]); w.is("GetIsAlerted", GUARD, &[], 0.0);
    }),
    ("GetIsAlerted", |w| {
        w.is("GetIsAlerted", GUARD, &[], 0.0); w.ask("SetAlert", GUARD, &[N(1.0)]); w.is("GetIsAlerted", GUARD, &[], 1.0); w.is("GetIsAlerted", POTTER, &[], 0.0);
    }),
    ("GetShouldAttack", |w| {
        w.is("GetShouldAttack", POTTER, &[I(ME)], 0.0); w.ask("AddToFaction", ME, &[I(RIVALS), N(0.0)]); w.ask("SetEnemy", 0, &[I(GUILD), I(RIVALS)]); w.is("GetShouldAttack", POTTER, &[I(ME)], 1.0); w.is("GetShouldAttack", POTTER, &[I(0)], 1.0); // without a name: the player
    }),
    ("GetDetected", |w| {
        let who = w.f(GUARD); w.p.set_person(who, 0, 3); w.is("GetDetected", GUARD, &[I(ME)], 1.0); w.p.set_person(who, 0, 1); w.is("GetDetected", GUARD, &[I(ME)], 0.0); w.p.set_person(who, 0, 3); w.p.kill(who, 0); w.is("GetDetected", GUARD, &[I(ME)], 0.0); // the dead know of nobody
    }),
    ("GetLineOfSight", |w| {
        w.is("GetLineOfSight", GUARD, &[I(ME)], 1.0); w.is("GetLineOfSight", GUARD, &[I(COAL_HEAP)], 0.0); // walls do not count with us, only how far it is
    }),
    ("SetEnemy", |w| {
        w.ask("AddToFaction", ME, &[I(RIVALS), N(0.0)]); w.does("SetEnemy", 0, &[I(GUILD), I(RIVALS)]); let (a, b) = (w.f(POTTER), w.f(ME)); assert!(w.p.likes(a, b, 1) && w.p.likes(b, a, 1)); w.does("SetEnemy", 0, &[I(GUILD), I(RIVALS), N(1.0), N(0.0)]); assert!(!w.p.likes(a, b, 1) && w.p.likes(b, a, 1)); // each side by itself
    }),
    ("SetAlly", |w| {
        w.ask("AddToFaction", ME, &[I(RIVALS), N(0.0)]); w.does("SetAlly", 0, &[I(GUILD), I(RIVALS)]); let (a, b) = (w.f(POTTER), w.f(ME)); assert!(w.p.likes(a, b, 2) && w.p.likes(b, a, 2)); w.does("SetAlly", 0, &[I(GUILD), I(RIVALS), N(1.0), N(1.0)]); assert!(w.p.likes(a, b, 3) && w.p.likes(b, a, 3)); // with the other numbers: friends
    }),
    ("GetDisposition", |w| {
        w.is("GetDisposition", POTTER, &[I(ME)], 50.0); w.ask("AddToFaction", ME, &[I(RIVALS), N(0.0)]); w.ask("SetEnemy", 0, &[I(GUILD), I(RIVALS)]); w.is("GetDisposition", POTTER, &[I(ME)], 0.0); // NVForever counts it from the file and the charisma, which our files do not have
    }),
    ("IsSneaking", |w| {
        w.is("IsSneaking", ME, &[], 0.0); w.p.goes(1, 0); w.is("IsSneaking", ME, &[], 1.0); w.is("IsSneaking", 0, &[], 1.0); w.is("IsSneaking", POTTER, &[], 0.0);
    }),
    ("IsWeaponOut", |w| {
        w.is("IsWeaponOut", ME, &[], 0.0); w.p.goes(0, 1); w.is("IsWeaponOut", ME, &[], 1.0); w.is("IsWeaponOut", GUARD, &[], 0.0); w.ask("StartCombat", GUARD, &[I(ME)]); w.is("IsWeaponOut", GUARD, &[], 1.0);
    }),
    ("GetWeaponAnimType", |w| {
        w.is("GetWeaponAnimType", GUARD, &[], 2.0); w.is("GetWeaponAnimType", POTTER, &[], 1.0); // hands
    }),
    ("GetSitting", |w| {
        w.is("GetSitting", POTTER, &[], 0.0); let (who, seat) = (w.f(POTTER), w.f(STOOL)); w.p.set_person(who, seat, 0); w.is("GetSitting", POTTER, &[], 3.0);
    }),
    ("IsCurrentFurnitureRef", |w| {
        let (who, seat) = (w.f(POTTER), w.f(STOOL)); w.is("IsCurrentFurnitureRef", POTTER, &[I(STOOL)], 0.0); w.p.set_person(who, seat, 0); w.is("IsCurrentFurnitureRef", POTTER, &[I(STOOL)], 1.0); w.is("IsCurrentFurnitureRef", POTTER, &[I(KILN)], 0.0); w.is("IsCurrentFurnitureRef", POTTER, &[I(SEATS)], 1.0); w.is("IsCurrentFurnitureRef", POTTER, &[I(PEOPLE)], 0.0); // or one of a list
    }),
    ("PlayIdle", |w| {
        w.does("PlayIdle", POTTER, &[I(WAVE)]); w.told(ACT, POTTER, WAVE);
    }),
    ("PlayGroup", |w| {
        w.does("PlayGroup", POTTER, &[N(4.0)]); w.told(ACT, POTTER, 0); assert_eq!(w.heard[0].number, 4.0);
    }),
    ("ShowMessage", |w| {
        w.does("ShowMessage", 0, &[I(ASK), N(7.0)]); assert_eq!((w.p.menu(), w.p.message() as u16, w.p.now(Now::BoxValue)), (1001, w.f(ASK), 7.0)); w.does("ShowMessage", 0, &[I(HINT)]); w.told(7, 0, HINT); assert_eq!(w.p.message() as u16, w.f(ASK));
    }),
    ("GetButtonPressed", |w| {
        w.is("GetButtonPressed", 0, &[], -1.0); w.ask("ShowMessage", 0, &[I(ASK)]); w.p.press(1); w.run.instance = w.instance(CLOCK); w.is("GetButtonPressed", 0, &[], -1.0); w.run.instance = NO_INSTANCE; w.is("GetButtonPressed", 0, &[], 1.0); w.is("GetButtonPressed", 0, &[], -1.0); // once, and only for who asked
    }),
    ("MenuMode", |w| {
        w.is("MenuMode", 0, &[], 0.0); w.ask("ShowMessage", 0, &[I(ASK)]); w.is("MenuMode", 0, &[], 1.0); w.is("MenuMode", 0, &[N(1001.0)], 1.0); w.is("MenuMode", 0, &[N(1009.0)], 0.0);
    }),
    ("ApplyImageSpaceModifier", |w| {
        w.does("ApplyImageSpaceModifier", 0, &[I(DUSK)]); w.told(FADES, 0, DUSK); w.is("IsImageSpaceActive", 0, &[I(DUSK)], 1.0);
    }),
    ("RemoveImageSpaceModifier", |w| {
        w.ask("ApplyImageSpaceModifier", 0, &[I(DUSK)]); w.does("RemoveImageSpaceModifier", 0, &[I(DUSK)]); w.told(UNFADES, 0, DUSK); w.is("IsImageSpaceActive", 0, &[I(DUSK)], 0.0);
    }),
    ("IsImageSpaceActive", |w| {
        w.is("IsImageSpaceActive", 0, &[I(DUSK)], 0.0); w.ask("ApplyImageSpaceModifier", 0, &[I(DUSK)]); w.is("IsImageSpaceActive", 0, &[I(DUSK)], 1.0);
    }),
    ("PlaySound", |w| {
        w.does("PlaySound", 0, &[I(SOUND)]); w.told(SOUNDS, 0, SOUND);
    }),
    ("PlaySound3D", |w| {
        w.does("PlaySound3D", KILN, &[I(SOUND)]); w.told(SOUNDS, KILN, SOUND);
    }),
    ("GetCurrentTime", |w| {
        w.is("GetCurrentTime", 0, &[], 8.0); w.p.set_global(0, 21.5); w.is("GetCurrentTime", 0, &[], 21.5);
    }),
    ("SetGlobalTimeMultiplier", |w| {
        w.does("SetGlobalTimeMultiplier", 0, &[N(0.25)]); assert_eq!(w.p.now(Now::TimeSpeed), 0.25); w.does("SetGlobalTimeMultiplier", 0, &[N(0.0)]); assert_eq!(w.p.now(Now::TimeSpeed), 0.25); // it never stands still
        w.does("SetGlobalTimeMultiplier", 0, &[N(1e9)]); assert_eq!(w.p.now(Now::TimeSpeed), 100.0); // more is ours not to do: the clock would run over
    }),
    ("ShowMap", |w| {
        w.does("ShowMap", 0, &[I(POST)]); w.is("GetMapMarkerVisible", POST, &[], 1.0);
    }),
    ("GetMapMarkerVisible", |w| {
        w.is("GetMapMarkerVisible", POST, &[], 0.0); w.ask("ShowMap", 0, &[I(POST)]); w.is("GetMapMarkerVisible", POST, &[], 1.0); // 2 in NVForever where one can travel to: nobody travels so with us
    }),
    ("GetPlayerTeammate", |w| {
        w.is("GetPlayerTeammate", POTTER, &[], 0.0); w.ask("SetPlayerTeammate", POTTER, &[N(1.0)]); w.is("GetPlayerTeammate", POTTER, &[], 1.0);
    }),
    ("SetPlayerTeammate", |w| {
        w.does("SetPlayerTeammate", POTTER, &[N(1.0)]); w.is("GetPlayerTeammate", POTTER, &[], 1.0); w.does("SetPlayerTeammate", POTTER, &[N(0.0)]); w.is("GetPlayerTeammate", POTTER, &[], 0.0); w.does("SetPlayerTeammate", ME, &[N(1.0)]); w.is("GetPlayerTeammate", ME, &[], 0.0); // not one's own
    }),
    ("GetReputation", |w| {
        w.is("GetReputation", 0, &[I(FAME), N(1.0)], 0.0); w.ask("SetReputation", 0, &[I(FAME), N(1.0), N(12.5)]); w.is("GetReputation", 0, &[I(FAME), N(1.0)], 12.5); w.is("GetReputation", 0, &[I(FAME), N(0.0)], 0.0); w.is("GetReputation", 0, &[I(FAME), N(2.0)], 0.0);
    }),
    ("SetReputation", |w| {
        w.does("SetReputation", 0, &[I(FAME), N(0.0), N(30.0)]); w.is("GetReputation", 0, &[I(FAME), N(0.0)], 30.0); w.does("SetReputation", 0, &[I(FAME), N(0.0), N(2.0)]); w.is("GetReputation", 0, &[I(FAME), N(0.0)], 2.0);
    }),
    ("AddReputation", |w| {
        for (size, sum) in [(1.0, 1.0), (2.0, 3.0), (3.0, 7.0), (4.0, 14.0), (5.0, 26.0)] { w.does("AddReputation", 0, &[I(FAME), N(1.0), N(size)]); w.is("GetReputation", 0, &[I(FAME), N(1.0)], sum); } for _ in 0..9 { w.does("AddReputation", 0, &[I(FAME), N(1.0), N(5.0)]); } w.is("GetReputation", 0, &[I(FAME), N(1.0)], 100.0);
    }),
    ("RemoveReputation", |w| {
        w.ask("SetReputation", 0, &[I(FAME), N(1.0), N(15.0)]); w.does("RemoveReputation", 0, &[I(FAME), N(1.0), N(5.0)]); w.is("GetReputation", 0, &[I(FAME), N(1.0)], 3.0); w.does("RemoveReputation", 0, &[I(FAME), N(1.0), N(5.0)]); w.is("GetReputation", 0, &[I(FAME), N(1.0)], 0.0);
    }),
    ("GetReputationThreshold", |w| {
        w.is("GetReputationThreshold", 0, &[I(FAME), N(0.0)], 1.0); w.ask("SetReputation", 0, &[I(FAME), N(1.0), N(50.0)]); w.is("GetReputationThreshold", 0, &[I(FAME), N(1.0)], 5.0); w.is("GetReputationThreshold", 0, &[I(FAME), N(2.0)], 0.0); w.is("GetReputationThreshold", 0, &[I(FAME), N(0.0)], 0.0);
    }),
    ("Abs", |w| {
        w.is("Abs", 0, &[N(-2.5)], 2.5); w.is("Abs", 0, &[N(3.0)], 3.0);
    }),
    ("PlayerInRegion", |w| {
        w.is("PlayerInRegion", 0, &[I(REGION)], 0.0); w.outdoors(); w.is("PlayerInRegion", 0, &[I(REGION)], 1.0); w.ask("SetPos", ME, &[N(0.0), N(60.0)]); w.is("PlayerInRegion", 0, &[I(REGION)], 0.0);
    }),
    ("IsPlayerInRegion", |w| {
        w.is("IsPlayerInRegion", 0, &[I(REGION)], 0.0); w.outdoors(); w.is("IsPlayerInRegion", 0, &[I(REGION)], 1.0); w.ask("SetPos", ME, &[N(1.0), N(-60.0)]); w.is("IsPlayerInRegion", 0, &[I(REGION)], 0.0);
    }),
    ("GetOwnerLastTarget", |w| { // whom it hit last, and before that whom it fights
        w.is("GetOwnerLastTarget", POTTER, &[], 0.0);
        let [me, potter, guard] = [ME, POTTER, GUARD].map(|i| w.f(i));
        w.ask("StartCombat", POTTER, &[I(ME)]); w.is("GetOwnerLastTarget", POTTER, &[], me.into());
        w.p.hurt(guard, 1.0, potter); w.is("GetOwnerLastTarget", POTTER, &[], guard.into()); w.is("GetOwnerLastTarget", GUARD, &[], 0.0);
        w.p.hurt(potter, 1.0, me); w.is("GetOwnerLastTarget", ME, &[], potter.into()); w.is("GetOwnerLastTarget", POTTER, &[], guard.into());
    }),
    ("AddItemHealthPercent", |w| {
        w.does("AddItemHealthPercent", ME, &[I(AXE), N(2.0), N(0.5)]); w.is("GetItemCount", ME, &[I(AXE)], 2.0); w.does("AddItemHealthPercent", ME, &[I(AXE), N(-1.0), N(0.5)]); w.is("GetItemCount", ME, &[I(AXE)], 2.0); // nothing wears out with us
    }),
    ("SetQuestDelay", |w| {
        w.does("SetQuestDelay", 0, &[I(CLOCK), N(0.25)]); assert_eq!(w.p.delay(w.g.f(CLOCK)), 0.25); w.does("SetQuestDelay", 0, &[I(CLOCK), N(0.0)]); assert_eq!(w.p.delay(w.g.f(CLOCK)), 5.0); // the usual one
    }),
    ("IsLimbGone", |w| {
        w.is("IsLimbGone", POTTER, &[N(1.0)], 0.0);
        w.is("IsLimbGone", POTTER, &[N(5.0), N(1.0)], 0.0);
    }),
    ("GetKillingBlowLimb", |w| {
        w.is("GetKillingBlowLimb", POTTER, &[], -1.0);
    }),
    ("GetGameDifficulty", |w| {
        w.is("GetGameDifficulty", 0, &[], 2.0); // the usual one
        for level in 0..5u8 {
            w.p.difficulty(level.into()); w.is("GetGameDifficulty", 0, &[], level.into());
        }
    }),
];

/// Functions that do nothing here, and why. All answer 0, but for those in `CONSTANT` with another number.
pub const NOTHING: &[(&str, f32, &str)] = &[
    ("Unknown", 0.0, "stands for a function that the engine does not know"),
    ("Ignored", 0.0, "stands for one that the converter leaves out on purpose"),
    ("SetDisposition", 0.0, "what one person thinks of another is asked only through factions"),
    ("ModDisposition", 0.0, "the same"),
    ("GetSleeping", 0.0, "nobody lies in a bed"),
    ("GetFurnitureMarkerID", 0.0, "which side of a seat is not kept"),
    ("GetWeaponHealthPerc", 100.0, "nothing wears out"),
    ("SetScale", 0.0, "sizes are the file's"),
    ("ResetAI", 0.0, "NVForever: forgets the package that a script gave, and chooses anew"),
    ("PlayMusic", 0.0, "music is chosen by place"),
    ("PlayBink", 0.0, "no films"),
    ("GetDayOfWeek", 0.0, "NVForever: days passed, by seven"),
    ("ForceWeather", 0.0, "no weather"),
    ("ReleaseWeatherOverride", 0.0, "no weather"),
    ("GetXPForNextLevel", 0.0, "NVForever: what is missing until the next level"),
    ("ListAddForm", 0.0, "lists are the file's; NVForever does not have it either"),
    ("IsDLCInstalled", 0.0, "one game, nothing besides"),
    ("GetGroupMemberCount", 0.0, "nobody fights in groups"),
    ("GetGroupTargetCount", 0.0, "the same"),
    ("PlaceAtMe", 0.0, "nothing new can come into the world"),
    ("SetCellOwnership", 0.0, "nobody owns a place"),
    ("ShowTutorialMenu", 0.0, "NVForever: shows the message as a page of help"),
];
/// Those of them with a line in the engine all the same.
pub const CONSTANT: [&str; 4] = ["SetScale", "ResetAI", "GetFurnitureMarkerID", "GetWeaponHealthPerc"];

#[test]
fn every_function_does_what_it_should() {
    // All lines are tried, so that one sees all that is wrong.
    let mut wrong = vec![];
    for (name, row) in ROWS {
        if let Err(e) = std::panic::catch_unwind(|| row(&mut W::new())) {
            let why = e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
            wrong.push(format!("{name}: {}", why.replace('\n', " ")));
        }
    }
    assert!(wrong.is_empty(), "{} of {}:\n{}", wrong.len(), ROWS.len(), wrong.join("\n"));
}

#[test]
fn what_does_nothing_does_nothing() {
    for (name, answer, why) in NOTHING {
        assert!(!why.is_empty());
        let mut w = W::new();
        let call = crate::calls::all().into_iter().find(|c| c.name == *name).unwrap();
        let args = crate::wrong::right(&w, &call);
        let before = w.p.save();
        let (got, stops) = w.p.call(name, Some(w.f(POTTER)), &args, w.run);
        assert_eq!((got, stops), (*answer, false), "{name}");
        assert_eq!((w.p.orders(), w.p.save() == before), (vec![], true), "{name}");
    }
}
