# How the people of the game fight

Written on 2026-12-24, 23:07, before anything here was measured. The user said that the enemies were never really tried: what is shown and tested is people of clay. That is so. The last fight of the town, against the
six raiders, was played to its end in PCSX2 and thirty times on the PC, but only its end was looked at: who is dead, and whether both come to the same. How somebody shoots, flees or gives up is tested with
rats of *Kilnlight* alone. Nobody has asked whether those six fight like people.

## What they can do, read in `minds.cpp`, beside NVForever
NVForever says itself that fighting is no matter of being like the original (`docs/design/combat-ai.md`); it is what a player of today expects, so it is the measure here, too. What was seen of the original in this very fight
is in its `docs/handoff/observer-jip-audit-2026-10-25.md`, 3.5.

| | NVForever | Ours |
|---|---|---|
| Until the first shot | 0.6 s after it sees somebody | 0.4 to 0.8 s |
| Distance with a gun | 80% of its reach, 400 to 2,500 units | 80% of its reach, 250 to 1,100 |
| On the way there | shoots, if it sees its enemy | only runs |
| There | cover for some seconds, a peek, shots; steps aside; crouches | **stands in the open and shoots until somebody is dead** |
| Several against one | spread round it, 35 degrees from one to the next | each goes straight, so they can stand in a heap |
| A friend in the line of fire | waits, steps aside | to be read |
| A wall between muzzle and enemy | waits, steps to where it is free | to be read |
| Empty | reloads | reloads, standing |
| Hurt | flees by the ratio of strengths; some heal themselves | flees by the same ratio (law 11.18); nobody heals themselves |
| Who comes to help | within 9,216 units | within 1,500 |

## What is measured
In the last fight of `tools/town.errands`, from stage 70 of 00104EAE until the last of the six is dead, 30 runs that differ by their chance, by a report that asks the engine once in a tenth of a second (`playcheck fighters`).
Townspeople and the six are counted apart.

| | Good is | Predicted |
|---|---|---|
| F1 | nobody alive and fighting does nothing (no step, no shot, no reload, no aim at somebody seen) for more than 3 s | held |
| F2 | who sees their enemy within reach shoots within 2 s | held |
| F3 | of the time of who fights with a gun at most half is spent standing still in the open | **broken: more than 80%** |
| F4 | two of one side are nearer than 100 units to each other for less than a tenth of the time | **broken** |
| F5 | no shot is begun with a friend or a wall in the way | broken, a few in a hundred |
| F6 | of their shots at the player 10 to 50% hit, and somebody who stands still in the open before all six has between 5 and 20 s | not known |
| F7 | nobody walks against something for more than 1 s | broken for one of them |
| F8 | all six come to the fight; none stays behind | held |
| F9 | the same in PCSX2, looked at in pictures: arms, weapon, steps and shots fit what the report says | feet slide while turning |

What is broken gets its law and its failing test first, with people of *Kilnlight* who carry guns, and **then the same is asked of the six**: a test with clay alone does not count here any more.

## What came out, before anything was mended
Measured on 2026-12-24, 23:45, with `playcheck fighters <files> tools/town.errands 30`: the engine of `joined`, 30 fights from one moment on, seconds are those of each person added up.

| | Those six | Prediction |
|---|---|---|
| F1 | 0 of 6,162 s; the longest is 1.8 s | right, but see "no ground" |
| F2 | 107 of 1,061 sights were without a shot for 2 s and more, 10%; the longest 4.5 s | **wrong, it is broken**: on the way they do not shoot |
| F3 | 4,303 of 5,169 s, **83%**; one stood for 41 s | right |
| F4 | any two: 18.3% of the time, 29 s at a stretch; each of them 13.4% (first written as 14.7% and 4.6%: the measure looked at the first pair only) | right |
| F5 | a friend in the way 42 of 1,671 shots, 2.5%; a wall 0 | right for friends, **wrong for walls** |
| F6 | **87% of the shots at the player hit**, and the player of code stands still when it shoots; who stands 600 before all six lives 10 to 14 s | the first half is broken, the second good |
| F7 | none; the longest is 0.2 s | **wrong, it holds** |
| F8 | none stays behind, **if the player runs to them** | right only then |
| no ground | 3,243 of 9,404 s, **34%**: they stand like posts, because the ground there is not loaded | nobody had thought of it |

**What nobody had predicted, and what is worse than all the rest: they do not come.** From about 1,900 units away on, the piece of the land that people walk on is not in memory, and who is there waits (law 10.5). They set out for
the town 5,000 units from where the player is, so all six stand at the edge of the map until the player goes and gets them, and nobody of the town ever fights: **0 s in 30 runs**. With the player waiting in the town for 90 s
(`go 001073E8`, `wait 900` before the first `kill`) none of the six moved a step. The player of code hid it, because it runs to whom it is to kill.

The player died 9 times in 8 of the 30 fights, and with the whole list and `tools/chance.py` 36 times in 19 of 30 runs. Rays of everybody's shots and looks: 0.29 a picture, 15 at most.

**Is the measure worth anything?** Broken on purpose: nobody shoots any more: F2 80%, the longest 50 s. Who shoots is put to where another one stands: F5 59%. Two that are held in one place: `playcheck/tests/fighters.rs`.

## What came out, after it was mended
Measured on 2026-12-25, 01:20, with story version 14, 30 fights each, `playcheck fighters`. "Runs to them" is `tools/town.errands`; "waits" is the same with the player waiting in the town until they come.
Percentages of the six, before and after; townspeople after.

| | Runs to them | Townspeople | Waits | Townspeople |
|---|---|---|---|---|
| F1 | 0 -> 0.1%, 5.7 s at most: one who searches | 0 | 0 -> 0 | 0 |
| F2 | 10.1 -> 8.1%, **10 s at most** (before 4.5) | 2.6% | 7.8 -> 3.3% | 2.0% |
| F3 | 83.2 -> 47.6%, 41 -> 5 s at most | 49.2% | 85.2 -> 47.7% | 49.4% |
| F4 any two | 18.3 -> 3.5% | 0 | 21.0 -> 2.6% | 0.7% |
| F4 each | 13.4 -> 2.1% | 0 | 15.2 -> 1.6% | 0.6% |
| F5 friend | 2.5 -> 0% | 0 | 1.5 -> 0.2% | 0.1% |
| F5 wall | 0 -> 0 | 0.4% | 0 -> 0.2% | 0.4% |
| F6 | 87.5 -> 53.3% | - | 89.1 -> 40.7% | - |
| F7 | 0 -> 0 | 0.2% | 0 -> 0 | 0 |
| F8 | 0 -> 0 | 0 | 0 -> 5 of 198 | 0 |
| no ground | 34.5 -> 6.0% | 1.1% | 33.8 -> 7.3% | 0.1% |
| the player died | 9 -> 0 times | | 20 -> 3 times | |
| of the town died | 0.2 in a fight | | 1.3 in a fight | |
| rays a picture, at most | 0.29 -> 1.04, 15 -> 21 | | 0.17 -> 1.06, 15 -> 17 | |

Who stands still 600 before all six lives 17 s (13.7 to 20.4), before 13.4. F9 is not measured here.

**Not good yet:** F6 is a little over its 50% when the player runs to them. F2 has not become much better there, and its longest is worse: who looks for a place does not shoot. F3 is only just under its half.
A shot with a friend or a wall in its line is still possible when somebody moves in the same step.

**Decided on the way:** what spreads a shot is 0.10 where NVForever has 0.07, for F6; who fights walks up to 420 units to cover; looking for a place takes no more than 6 lines a picture; hits by a friend are counted for the player and for all mates, not for every pair.
Healing themselves was left out.

## The long stops without a shot (F2 again)
**The mark, written down on 2026-12-25, 01:50, before anything was changed or measured:** the longest F2 at most 4 s, and F2 at most 5% in both kinds of fight; F3, F4 and F5 not worse by more than a tenth; rays as law 11.38 has them.
F6 at most 50% when the player runs to them, if it comes by itself; the spread stays 0.10. **Guess:** who looks for a place stands without a shot meanwhile.

**The guess was wrong.** Who looks for a place does shoot. What kept them silent were the ways to the places found, aside and to cover (six tenths of such seconds), and after that a friend in the line. So they stop on the way for a shot
(law 11.41), who has been silent for long is content with less room beside a friend, and over a low wall they aim at the head (11.42). A friend behind somebody else was not seen before; now it is.

90 fights each on 2026-12-25, 02:35, files with story version 14 of 01:48, those who come; before -> after:

| | Runs to them | Waits in the town |
|---|---|---|
| F2 | 4.7 -> **2.4%** | 2.9 -> **0.9%** |
| F2, the longest | 8.2 -> **5.0 s, not 4** | 5.9 -> **8.7 s, not 4** (3.7 in the first 30) |
| F3 | 47.6 -> 50.1% | 50.8 -> 46.8% |
| F4 any two / each | 4.7 -> 4.3 / 2.7 -> 2.4% | 2.3 -> **2.7** / 1.6 -> 1.8%: a little more than a tenth worse |
| F5 friend / wall | 0 -> 0 / 0 -> 0 | 0.2 -> 0 / 0.1 -> 0.1% |
| F6 | 49.9 -> 48.0% | 40.0 -> 32.2% |
| the player died | 104 -> 78 times | 52 -> 43 times |
| won | 90 -> 90 | 89 -> 90 |
| rays a picture, at most | 1.11 -> 1.12, 22 -> 21 | 0.83 -> 0.88, 18 -> 18 |

Who stands still 600 before all six lives 8.5 s (4.9 to 12.2). The tables above say 17 because the player had Sneak 100 and a perk by mistake then (law 22.4), so "before" was measured again here.

**What is left of the long ones** is a friend who goes the same way in the same line: 8 of 13,335 sights in these 180 fights are over 4 s. **Tried and taken back:** to step first to the side away from that friend. The longest was
3.3 s in one try, but they spread so well that the player died 185 times instead of 52 in 90 fights and three were lost. Short steps first: worse for F4 and no better for F2. A stop only after 3 s: F2 4.2%.

`Runs to them` is `tools/town.errands` without its last wait at the spring, `waits` with `go 001073E8` and `wait 900` in its place. **As it is on `joining` that list does not end:** the six follow the player to the spring, the town does not.

## Hits from a friend: can the player win when they help the six?
The other way through the last fight (`tools/raid.errands`) ends with quest 0015EC5B at stage 100, or at 110 when one of the six turns on the player. **Predicted on 2026-12-25, 00:41, before measuring:** with the engine of
`joined` 10 of 30 raids end at 110, because two stray hits in a lifetime are enough; with the rule of NVForever none does.
**What came out** (30 raids from 29.5 to 30.225 pictures a second, 30/s among them; first person / from behind; both engines with the corrected player of code):

| | ends at 100 | ends at 110 | the player died |
|---|---|---|---|
| `joined` | 28 / 28 | **2 / 2** | 15 / 15 times |
| this branch | 29 / 30 | **0 / 0** | 0 / 0 times |

The prediction of 10 was too high: one stray hit was enough, not two, but most of them are not hits by the player. The one that is missing is another fault: at 30.15/s **the player of code shoots 00104E85 dead**, who
stands in front of 0010A212 and fights beside it (three hits, 44.7 the most; 1 of 90 short runs). It looks for walls in its line of fire, not for people; in one raid at 30/s it hit 00104E85 and 00104C7D 11 times each and 00104C6D 6 times.

## Who fights whom

Until 2026-12-25, 03:30, who had an enemy looked at nobody else. In the raid the player comes first, so all six of the town fought the player, and none of them the six
beside the player: 4 of 60 raids did not end. A hunter between two animals turned to whoever bit last, never got to shoot, and died in 2 of 60 hunts.
Now each looks about once in a round of thoughts and chooses as NVForever does (laws 11.45 and 11.46): 100,000 choices by chance are the same in both.

| | before | after |
|---|---|---|
| raids that end, of 60; deaths of the player in the worst | 56; 124 | **60**; 32 |
| fights of the town that end, of 60; deaths in the worst | 58; 8 | **60**; 8 |
| 90 fights of the town, they run to the player: deaths of the player; the longest F2 | 78; 5.0 s | **19**; 3.9 s |
| 90 fights, the player waits in the town: the same | 43; 8.7 s | **14**; 7.3 s |
| F2 / F3 / F4 any two / F6 of those who come, running | 2.4 / 50.1 / 4.3 / 48.0% | 1.9 / 51.1 / 5.0 / 49.8% |
| the same, waiting | 0.9 / 46.8 / 2.7 / 32.2% | 1.1 / **58.9** / 2.7 / **49.1%** |

F3 and F6 are worse for who waits in the town: those who come have more than one to look at now, and stand in the open for it. The player lives longer all the same.

## Severed and exploded limbs
`runtime/play/sever.{h,cpp}` handles six severable body parts (`SEVER_TORSO`, `SEVER_HEAD`, `SEVER_L_ARM`, `SEVER_R_ARM`, `SEVER_L_LEG`, `SEVER_R_LEG`), mapped to hit-location codes `{0, 1, 3, 5, 7, 10}` via `PART_LOC`, `sever_part_location`, and `sever_location_to_part`. `sever_chances` and `sever_decide` determine whether a blow cuts or bursts a part using a dedicated PRNG (`SeverState::random`) so visual dismemberment never consumes `chance(g.battle)` (law 21.37).

`sever_from_limb_hit` and `sever_before_death` run synchronously before `OnDeath` and update the 6-bit gone mask in `PersonNow::zero[0]` (setting all six bits plus `story::LIMB_WHOLE_FROM_TORSO` on a torso burst) and record the killing hit location in `PersonNow::zero[1]` bits 0..3 (`sever_record_killing_limb`, `sever_mask`, `sever_gone`, `sever_apply_aim_mask`). Living actors with health above zero are refused by `sever_hit` (law 21.30).

To keep memory and physics bounded without heap allocation, `SeverState` holds a single static `SeverPiece` slot (`sizeof(SeverPiece) <= 160` bytes). A detached head uses 1 Verlet point (`HEAD_RADIUS = 8.5`, `HEAD_LAUNCH_SPEED = 200.0`); an arm or leg uses a 3-point stick chain solved in `LIMB_STICK_ROUNDS = 4` iterations (`LIMB_RADIUS = 5.5`, `LIMB_LAUNCH_SPEED = 180.0`). `sever_step` sweeps points with `sweep_point` at `SUBSTEP = 1/60 s` and settles after `CALM_HOLD = 0.75 s` of low motion or `SEVER_MAX_TIME = 5.0 s`. `sever_show` draws the piece alongside the pre-built stump and cap meshes described in `format/actor.md`.

## Hold-L1 target lock
`runtime/play/lock_on.cpp` splits hold-L1 targeting into a pure state machine (`lock_update(Lock &, const LockIn &)`) and a thin world adapter (`lock_step`). The adapter gathers candidate enemies via `build_slots` (reusing `aiming_gather` angles and reach, using horizontal angle alone inside `CLOSE_SQ = 150^2` and a 20-degree half-cone `TAN_CONE = 0.36397023` beyond it), verifies line of sight lazily in `mark_best_seen` so only chosen candidates pay raycast cost, and refreshes the locked target through `fill_locked_slot`.

Only living enemies within reach can be locked (no friendlies, corpses, or non-hostiles). Right-stick flicks call `pick_best` with `flick = true` to cycle left or right during an active lock or within the world-drop grace window (`lock_tune::WORLD_GRACE`), never from free aim or after a hard drop (`lock_drop_hard`). Releasing L1 clears the lock immediately so manual camera control returns cleanly; loading resets it via `lock_drop_load`. `proofs/tla/LockOn.tla` checks these transitions across flicks, target loss, VATS entry, and loading.

## Five difficulty levels
`runtime/play/fight.cpp` defines five damage multiplier rows (`level_deals`: `{2.0, 1.5, 1.0, 0.75, 0.5}` for damage dealt by the player; `level_bears`: `{0.5, 0.75, 1.0, 1.5, 2.0}` for damage borne by the player), following NVForever's `difficulty.rs` estimates because game data files do not store them. Any out-of-range index returns `1.0`.

`Options::level` (`runtime/play/menu.h`, `menu.cpp`) defaults to `story::USUAL_LEVEL` (Normal) and is clamped to `0..story::LEVELS - 1`. `level_of` (`runtime/play/strike.cpp`) applies the multiplier once per damage event (weapon hits, blasts, and falls in `runtime/play/play.cpp`). The choice persists with options and is unchanged by death.

## Blasts: fire, smoke, dust and knockback
`runtime/play/blast.cpp` runs projectile flight and detonation (`blast_throw`, `blast_step`, `blast_at`, `blast_show`, `blast_waits`), calling `fireball_at` (`runtime/play/fireball.cpp`) for the visual burst and `people_push_death` (`runtime/play/people.cpp`) -> `ragdoll_toss` for knockback. The upward impulse scales with blast force and fades linearly toward the blast radius so thrown bodies follow normal ragdoll and falling physics.

Visual bursts use a fixed 2-slot ring (`Battle::fireballs`, `FIREBALLS = 2`, lasting `FIREBALL_LASTS = 3.2 s`): `fireball_at` fills an empty slot or evicts the oldest one. Each burst produces up to `FIRE_SPRITES = 34` sprites (`2` glow flashes, `10` fire, `8` smoke, `8` dust, `6` embers) computed purely from `(f.which, f.age, f.size)` with a local LCG (`Dice`), so blasts consume no game RNG, need no save state, and render identically regardless of timestep subdivision. `fireballs_show` draws the younger blast first, and `Shower::put` drops any sprite whose screen area exceeds the remaining `FIRE_COVERS = 7` fill-rate budget.

