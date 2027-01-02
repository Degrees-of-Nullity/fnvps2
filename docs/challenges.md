# Challenges: the design

This page describes the pure rules engine for challenges (`CHAL` records: tracking kills, hits, damage, discoveries, items, crafting, stats, and scripted milestones, with deferred reward scripts and throttled notifications) in `runtime/play/challenges.h` and `runtime/play/challenges.cpp`. The rules follow `third_party/NVForever/docs/spec-notes/challenges.md`, written from scratch without reading NVForever's program code.

The save format (`format/save.md`), corner-message UI, Pip-Boy Challenges view, and converter tables are **not** changed in this step; this page defines how the converter hands them over and how much memory, save space, and CPU time they take.

## 1. Pure rules layout & converter hand-off

To avoid scanning all 105 base-game challenges (or all 184 across the six masters) on every kill or hit, the converter must emit `ChallengeDef` entries **sorted in non-decreasing order of `type` (`0..=13`)**, alongside a 15-entry `bucket_start[15]` index table where bucket `t` covers `[bucket_start[t], bucket_start[t + 1])`. `challenge_table_valid` refuses unsorted arrays or invalid bucket bounds.

All structs are fixed-size, plain data, with no heap allocation and alignment at most 4 bytes (identical on 32-bit PS2 EE and 64-bit PC, enforced with `static_assert`):

| Struct | Size (bytes) | Purpose |
|---|---|---|
| `ChallengeDef` | 24 | One `CHAL` record: `form` (2 B), `form1` (`SNAM`, 2 B), `form2` (`XNAM`, 2 B), `reward_script` (2 B), `threshold` (4 B), `interval` (4 B), `value1` (2 B), `value2` (2 B), `value3` (2 B), `type` (1 B), `flags` (1 B) |
| `ChallengeState` | 12 | Per-challenge mutable state (saved): `progress` (4 B), `frac_milli` (2 B, thousandths of a damage point), `times_completed` (2 B), `state_flags` (1 B: unlocked, completed, no_recurring), `pending_rewards` (1 B), `pad[2]` (2 B) |
| `ChallengeNotice` | 12 | Queued HUD notice: `form` (2 B), `kind` (1 B: none/progress/completed), `pad` (1 B), `progress` (4 B), `threshold` (4 B) |
| `ChallengeReward` | 8 | Dequeued deferred reward: `challenge` (2 B), `reward_script` (2 B), `times_completed` (2 B), `valid` (1 B), `pad` (1 B) |

## 2. Memory and save budget

| Data | Unit size | Base game (105) | All 6 masters (184) | In save? |
|---|---|---|---|---|
| `ChallengeDef[]` | 24 B | 2,520 B | 4,416 B | no (read-only in `STORY.DAT`) |
| `bucket_start[15]` | 2 B | 30 B | 30 B | no (read-only in `STORY.DAT`) |
| `ChallengeState[]` | 12 B | 1,260 B | 2,208 B | **yes** |
| `ChallengeNotice[8]` | 12 B | 96 B | 96 B | no (transient HUD queue) |
| **Total RAM** | — | **3,906 B** (~3.8 KiB) | **6,750 B** (~6.6 KiB) | — |
| **Total save** | — | **1,260 B** | **2,208 B** | well inside 1 MiB save budget |

### Older save compatibility

- In older saves without challenge state (version 10), every `ChallengeState` starts zero-initialized: `progress = 0`, `frac_milli = 0`, `times_completed = 0`, `state_flags = 0`, `pending_rewards = 0`.
- When challenge state is added to `runtime/story/story.h`, `SAVE_VERSION` in `runtime/play/save.h` must rise per `format/save.md`.

## 3. Cycle budget on the PlayStation 2

The PlayStation 2 EE runs at roughly 300 million cycles/s (`10,000,000` cycles per 1/30 s frame).

Because `ChallengeDef` is bucketed by `type`, one kill inspects only types `0`, `1`, and `2` (39 challenges across all six masters: 25 + 4 + 10; ~22 in the base game), never all 105 or 184:

- Base game kill (~22 entries × ~40–100 cycles each): **~1,000–2,500 cycles** (< 0.025 % of one frame).
- All six masters kill (39 entries × ~40–100 cycles each): **~1,600–3,900 cycles** (< 0.04 % of one frame).
- Damage hit (type 8: 20 entries in all masters): **~800–2,000 cycles**.
- Item acquire / craft / scripted (1–2 entries): **< 300 cycles**.

## 4. What happens during combat, death, and saving

- **No script runs inside a hit or kill**: completing a challenge only increments `pending_rewards` (saturating at `UINT8_MAX`). `challenge_pop_reward` drains one pending reward at a time in deterministic table order only while the player is alive (`player_alive == true`), so the reward script executes cleanly at the start of the next rules frame. The completion → misc stat `27` cascade carries a `depth == 0` guard, so even a recurring threshold-`0` stat-`27` challenge completes at most once per triggering completion and always terminates.
- **No fight is covered by messages**: notices enter an 8-entry queue that keeps at most one notice per challenge with the newest number (`form` deduplication, including after a fight). While `in_combat` is true, progress notices are suppressed and queued completion notices are released at most once every `2,500 ms` (`CHALLENGE_COMBAT_COOLDOWN_MS`). Out of combat, queued notices release immediately.
- **Exact reward delivery across death and save**: `pending_rewards` lives inside `ChallengeState` so saving stores both completion state and unrun rewards together. Loading after death restores the exact snapshot (`given + pending = done`).

## 5. What was turned down, and why

- **Linear scan of all 105/184 challenges on every event**: wastes ~3–5× more cycles on every kill and hit when sorting by `type` with a 30-byte `bucket_start[15]` table eliminates unrelated buckets completely.
- **Floating-point fractional accumulator for damage challenges (type 8)**: prone to rounding drift and NaN/Inf corruption across saves; `uint16_t frac_milli` (0..999) is exact, deterministic across PC and PS2 EE, and takes 2 bytes instead of 4.
- **Omitting `pending_rewards` from the save** (NVForever notes queued rewards are not saved): creates a window where saving between completion and reward execution permanently loses the reward (caught by `proofs/tla/Challenges.tla` mutant `CH-2`).
- **Running reward scripts synchronously inside a hit/kill**: breaks script reentrancy and can mutate actor state mid-combat step.
- **Showing every progress and completion banner immediately in combat**: floods the screen during rapid automatic fire or multi-kills; suppressing progress notices and throttling completions to one per 2.5 s keeps fights readable.

## 6. Open choices (not settled by the spec notes)

| Choice | What we picked | Note |
|---|---|---|
| Body part codes `3, 5, 6` (types 3, 8) | 1 head, 2 torso, 3 left arm, 4 right arm, 5 left leg, 6 right leg | Only 1, 2, 4 appear in masters; 3, 5, 6 follow limb-condition AV order 25–30 (`[hypothesis]`). |
| Weapon of a kill | Last-hit weapon, else held weapon, else fists | Marked `[hypothesis]` in `challenges.md`. |
| Friendly kills | Count if killer is player; player's own death never counts | Marked `[hypothesis]` in `challenges.md`. |
| Damage accounting (type 8) | Damage dealt after DT, fractional part kept in `frac_milli` (0..999) | Marked `[hypothesis]` in `challenges.md`. |
| Acquiring items (types 6, 10) | Any item added to player (includes barter, containers; putting the same item in a box and taking it out counts each time) | Marked `[hypothesis]` in `challenges.md`. |
| Threshold `0` | Completes at `1` | Marked `[hypothesis]` in `challenges.md`. |
| Excess progress in one step | Dropped (does not carry over on recurring challenges) | Marked `[hypothesis]` in `challenges.md`. |
| `ChallengeLocked` | Returns `1` iff `START_DISABLED && !unlocked` | Marked `[hypothesis]` in `challenges.md`. |
| Combat completion throttle | Progress suppressed; completions max 1 per 2,500 ms | Project readability rule to satisfy "no fight is covered by messages". |
| Saving `pending_rewards` | Saved inside `ChallengeState` | Prevents losing unrun rewards on save/load between finish and next frame. |
