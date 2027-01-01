//! How each function is called: on whom, and with what. Read by `wrong.rs`, which makes the wrong calls from it.

/// On whom: `-` nobody is asked for; `placed` anything that stands somewhere; `person` somebody; `me` somebody, or without a name the player.
/// Then the arguments. A kind of form, or several with `/` between them; or a kind of number (`wrong.rs`, `number`). What may be left out has a `?`.
const CALLS: &str = "
Unknown -
GetStage - quest
GetStageDone - quest stage
SetStage - quest stage
StartQuest - quest
StopQuest - quest
CompleteQuest - quest
FailQuest - quest
GetQuestRunning - quest
GetQuestCompleted - quest
GetQuestFailed - quest
SetObjectiveDisplayed - quest goal yes
SetObjectiveCompleted - quest goal yes
GetObjectiveDisplayed - quest goal
GetObjectiveCompleted - quest goal
ForceActiveQuest - quest
GetSecondsPassed -
GetSelf -
GetActionRef -
IsActionRef - placed
GetLinkedRef placed
GetParentRef placed
GetRandomPercent -
GetIsID placed person/thing/item/placed
GetIsReference placed placed
GetIsRace person race
GetIsCreatureType person creature
GetIsSex person sex
GetIsVoiceType person voice/list
GetInFaction person faction
GetFactionRank person faction
SetFactionRank person faction rank
AddToFaction person faction rank
RemoveFromFaction person faction
IsInList placed list
GetActorValue person value
GetBaseActorValue person value
SetActorValue person value amount
ModActorValue person value amount
DamageActorValue person value amount
RestoreActorValue person value amount
GetHealthPercentage person
ResetHealth person
GetLevel me
SetLevel me level
RewardXP - amount
ResetXP -
RewardKarma - amount
IsPlayerTagSkill - skill
SetPlayerTagSkill - skill tag
SetTagSkills - points
ShowNameMenu -
ShowRaceMenu -
ShowLoveTesterMenuParams - points?
ShowTraitMenu -
AddSPECIALPoints - points
SetSPECIALPoints - points
SexChange me sex?
AddPerk me perk yes?
RemovePerk me perk yes?
HasPerk me perk yes?
RemoveSpell me habit
IsHardcore -
SetHardcore - yes
GetPCMiscStat - stat
ModPCMiscStat - stat amount
EnablePlayerControls - yes?
DisablePlayerControls - yes?
GetPlayerControlsDisabled - yes?
Autosave -
AddItem placed item/list count
RemoveItem placed item/list count
RemoveAllItems placed placed?
GetItemCount placed item/list
EquipItem person item
UnequipItem person item
GetEquipped person item/list
GetWeaponHealthPerc person
AddNote - note
RemoveNote - note
GetHasNote - note
Enable placed
Disable placed
GetDisabled placed
MarkForDelete placed
MoveTo placed placed amount? amount? amount?
GetDistance placed placed
GetPos placed axis
SetPos placed axis amount
GetAngle placed axis
SetAngle placed upright amount
SetScale placed amount
GetInCell placed place
GetInWorldspace placed world
GetInSameCell placed placed
Activate placed placed? yes?
Lock placed amount?
Unlock placed
GetLocked placed
GetOpenState placed
SetOpenState placed yes
SetDestroyed placed yes
GetDestroyed placed
SwapTexture placed amount
KillActor person placed?
GetDead placed
GetDeadCount - person
ResurrectActor person
SetUnconscious person yes
GetUnconscious placed
SetRestrained person yes
SayTo placed placed topic
Say placed topic
StartConversation person placed topic?
IsTalking placed
GetTalkedToPC placed
AddTopic - topic
Look person placed
StopLook person
EvaluatePackage person
AddScriptPackage person package
RemoveScriptPackage person
GetIsCurrentPackage person package
ResetAI person
SetGhost person yes
SetEssential - person/placed yes
StartCombat person placed
StopCombat person
IsInCombat person
GetCombatTarget person
SetAlert person yes
GetShouldAttack person placed?
GetDetected person placed
GetLineOfSight person placed
SetEnemy - faction faction
SetAlly - faction faction
GetDisposition person placed
SetDisposition person placed amount
ModDisposition person placed amount
IsSneaking me
IsWeaponOut person
IsLimbGone person amount amount?
GetSitting person
GetSleeping person
GetFurnitureMarkerID person
PlayIdle placed idle
PlayGroup placed group
ShowMessage - message amount?
GetButtonPressed -
MenuMode - menu?
ApplyImageSpaceModifier - fade
RemoveImageSpaceModifier - fade
IsImageSpaceActive - fade
PlaySound - sound
PlaySound3D placed sound
PlayMusic - amount
PlayBink - amount
GetCurrentTime -
GetDayOfWeek -
SetGlobalTimeMultiplier - speed
ForceWeather - amount
ReleaseWeatherOverride -
ShowMap - placed
GetMapMarkerVisible placed
GetPlayerTeammate placed
SetPlayerTeammate person yes
GetReputation - reputation side
AddReputation - reputation side size
GetReputationThreshold - reputation side3
GetXPForNextLevel -
ListAddForm - list item
Abs - amount
GetPlayerName -
IsDLCInstalled - amount
IsInInterior placed
PlayerInRegion - region
CompleteAllObjectives - quest
GetGroupMemberCount person
GetGroupTargetCount person
AddItemHealthPercent placed item/list count amount
PlaceAtMe placed item
SetCellOwnership - place person
ShowBarterMenu person percent?
ShowTutorialMenu - message
Ignored -
GetPermanentActorValue person value
SetQuestDelay - quest amount
GetIsAlerted person
IsCurrentFurnitureRef person placed/list
GetWeaponAnimType person
ShowRecipeMenu - category
RemoveMe - placed?
SetReputation - reputation side amount
RemoveReputation - reputation side size
IsPlayerInRegion - region
GetOwnerLastTarget person
GetKillingBlowLimb person
GetGameDifficulty -
";

pub struct Call {
    pub name: &'static str,
    pub on: &'static str,
    /// What it asks for, and whether it may be left out.
    pub args: Vec<(&'static str, bool)>,
}
pub fn all() -> Vec<Call> {
    CALLS.lines().filter(|l| !l.is_empty()).map(|l| {
        let mut w = l.split(' ');
        let (name, on) = (w.next().unwrap(), w.next().unwrap());
        Call { name, on, args: w.map(|a| (a.trim_end_matches('?'), a.ends_with('?'))).collect() }
    }).collect()
}
