# Clothes of a side, armour training, and things that break

Design for the pure engine rules of `REQ-131` (chapter 68 of [invariants.md](invariants.md)). This page covers Part 1 (**clothes of a side** / faction disguises) in `runtime/play/sides.h` and `runtime/play/sides.cpp`. It knows no console, draws nothing, reads no file, and allocates no heap memory.

Later pull requests for `REQ-131` will add:
- **Part 2: Training for heavy armour** (power armour training checks, NPC exemption, and equipped armour on load).
- **Part 3: Things that break** (destruction stages, explosion chains, ordering, once-only transitions, and termination proof).

Rules come from `third_party/NVForever/docs/spec-notes/disguises.md` (parts 1–5 and Wave 6D-8) and `reputation.md`. Rules marked `[hypothesis]` or design choices in those notes are marked open in chapter 68.

## Part 1: Clothes of a side (faction disguises)

### Which pieces count and lifecycle (law `68.1`)

- **Six faction disguises (`SideId`):**
  - Five single-piece outfits (body armour carrying the faction outfit script; a standalone helmet without the script does **not** trigger a disguise):
    1. `SIDE_NCR` (has `ArmorNCRFactionNVEnemy`)
    2. `SIDE_LEGION` (has `ArmorVCaesarsLegionFactionEnemy`)
    3. `SIDE_BROTHERHOOD` (has `ArmorBrotherhoodSteelFactionEnemy`)
    4. `SIDE_KHANS` (has `ArmorGreatKhansFactionNVEnemy`)
    5. `SIDE_POWDER` (has `ArmorPowderGangerFactionNVEnemy`)
  - One two-piece outfit:
    6. `SIDE_WHITE_GLOVE` (requires **both** `WEAR_MASK` and `WEAR_BODY` of that side; has **no** `...Enemy` faction).
- **Equipment slots:** `EQUIP_BODY` and `EQUIP_MASK` (plus standalone `EQUIP_HELMET` which is ignored for disguise activation). Every active piece updates `active_sides` as a bitmask (`1u << side`).
- **Two sides worn at once:** Each side is tracked independently by its bit in `active_sides`. Removing one side's piece clears **only** that side's bit (when no qualifying outfit of that side remains equipped), keeping any other active side intact.
- **Reputation stashing & restoration:**
  - Transitioning `active_sides` from `0 -> non-zero` stashes the player's real `(fame, infamy)` per side into `stashed_fame[]` / `stashed_infamy[]`, sets `rep_stashed = 1`, and sets visible reputations to `0`.
  - Equipping a second disguise while `rep_stashed == 1` does **not** overwrite the stashed real reputations (otherwise real reputation would be overwritten with zeros and lost).
  - Real reputations are restored **only** when `active_sides` transitions `non-zero -> 0`, clearing `rep_stashed = 0`.
  - If the player earns fame or infamy while disguised, real reputation is updated consistently or cleared per side design. *(Open: interaction of mid-disguise reputation changes with stashed values is kept simple here: stashed values restore when all disguises come off.)*
- **Allied armour factions:** While `SIDE_NCR` is active, if `story_bos_allied_ncr` is set then `SIDE_BROTHERHOOD`'s armour faction is also treated as Friend; if `story_khans_allied_ncr` is set then `SIDE_KHANS`'s armour faction is also treated as Friend.
- **Enemy-of-side flag:** Each of the five single-piece outfits adds the player to its corresponding `...Enemy` faction (so rival sides treat the disguised player as an enemy). `SIDE_WHITE_GLOVE` has no `...Enemy` faction.

### Who is fooled, who sees through, and faction order (law `68.2`)

- **Sniffer pulse:** While any disguise is active (`active_sides != 0`), a pulse fires every `1.0 s` (`PULSE_INTERVAL_S = 1.0f`) with range `PULSE_RANGE_UNITS = 533.0f` (25 feet) and **requires line of sight** (`has_los != 0`).
  - Only actors flagged `ACTOR_SNIFFER` (never ordinary faction members) within `<= 533.0f` and with line of sight are affected.
  - Affected sniffers have their `pulse_timer` refreshed to `PULSE_DURATION_S = 5.0f`, removing them from the disguise armour faction while `pulse_timer > 0.0f`.
  - When the player moves away or breaks LOS, `pulse_timer` counts down and reaches `0.0f` after `5.0 s`, restoring the sniffer to the disguise armour faction.
- **Seeing through is not attacking:** A sniffer removed from the armour faction falls back to its base faction (Neutral to the player unless low real reputation, a `PCEnemy` flag, or a personal grudge makes it hostile).
- **Sniffer alarm:** When a sniffer holding an active pulse enters combat with the player, it raises an assault alarm reaching alive faction members in the same loaded cell within `ALARM_RANGE_UNITS = 1900.0f` who do not ignore crime. *(Open: `[hypothesis]` for wide factions beyond the observed Techatticup capture.)*
- **Multi-faction relation precedence (Wave 6D-8):** Given an actor's ordered faction entries (`SNAM` order, up to `MAX_ACTOR_FACTIONS = 6`):
  - If any faction where the player is an `ALLY` is **not** flagged `PCEnemy` for that faction, return `REL_ALLY` regardless of faction order.
  - Wait — if a faction is both `ALLY` and flagged `PCEnemy` on that **same** faction, it evaluates to `REL_ENEMY` at that slot (not a free `ALLY`).
  - Otherwise, scan the actor's factions in order and return the **first** decisive entry: `REL_ENEMY` (if `PCEnemy` flag is set on that faction or base reaction is Enemy) or `REL_FRIEND` (if Friend reaction applies and not flagged `PCEnemy`).
  - Default if none decides: `REL_NEUTRAL`.
  - A personal crime grudge (`has_grudge != 0`) or existing combat (`in_combat != 0`) always makes the actor hostile regardless of faction relations. *(Open: placement order of runtime `AddToFaction` entries is `[hypothesis]` in the notes.)*

### Crimes, changing in front of witnesses, and mid-fight swaps (law `68.3`)

- **Witnessed crime blows cover:** A crime against a member of a side (kill not in self-defence, assault, seen theft/forced lock, caught pickpocket) witnessed by a member of that side (`witnessed != 0`) sets `blown_sides |= (1u << side)` (equivalent to `PCEnemy` on that side's armour faction). Because a `PCEnemy` flag on the friendly armour faction itself overrides its own friendship, the disguise no longer shields against that side.
- **Unseen crime keeps cover:** If `witnessed == 0`, `blown_sides` is unchanged and the disguise holds.
- **Changing clothes in front of witnesses:** Equipping or unequipping a disguise piece while a faction witness has line of sight (`witness_sees_change != 0`) blows cover for the affected side(s) (`blown_sides |= (1u << side)`) with those witnesses.
- **Changing clothes mid-fight:** Equipping or unequipping a disguise during active combat (`in_combat_with_player != 0`) **never** clears `in_combat` or `has_grudge`, and marks `blown_sides |= (1u << side)` for the actor's side so putting on an enemy's uniform mid-fight never resets hostility.

### Save/load preservation and conservation (law `68.4`)

- `DisguiseState` and `DisguiseActor` are fixed-size, trivially copyable plain-data structs with alignment `<= 4` B (identical on 32-bit PS2 EE and 64-bit PC, enforced by `static_assert`).
- Zero heap allocation. Saving and loading preserves `active_sides`, `blown_sides`, `equipped_body_side`, `equipped_mask_side`, `rep_stashed`, `stashed_fame[]`, `stashed_infamy[]`, `pulse_cooldown`, story ally flags, and actor `pulse_timer`, `has_grudge`, `in_combat`, and faction lists.
- Real reputation is never lost, duplicated, or corrupted across any sequence of equips, unequips, layered disguises, crimes, pulses, saves, and loads.

## Struct layouts and byte budget

| Struct | Size | Align | Purpose |
|---|---:|---:|---|
| `SideFactionSlot` | 4 B | 2 B | `faction_id` (u16), `base_rel` (u8), `is_armour_faction` (u8) |
| `DisguiseActor` | 36 B | 4 B | `actor_id` (u16), `side` (u8), `flags` (u8), `faction_count` (u8), `has_grudge` (u8), `in_combat` (u8), `pad` (u8), `pulse_timer` (f32), `factions[6]` (24 B) |
| `DisguiseState` | 36 B | 4 B | `active_sides` (u8), `blown_sides` (u8), `equipped_body_side` (u8), `equipped_mask_side` (u8), `rep_stashed` (u8), `story_bos_allied_ncr` (u8), `story_khans_allied_ncr` (u8), `pad` (u8), `pulse_cooldown` (f32), `stashed_fame[6]` (u16 × 6), `stashed_infamy[6]` (u16 × 6) |

Memory for the player's disguise state is **36 bytes** in RAM and **36 bytes** uncompressed in a save. Each active nearby actor adds **36 bytes** in RAM (for 32 nearby actors: **1,152 bytes** total).

## What was turned down and why

- **Stashing reputation on every equip event.** Turned down because equipping a second disguise while the first is already active would overwrite `stashed_fame` / `stashed_infamy` with `0`, permanently losing the player's real reputation when unequipping both.
- **Clearing combat or grudges when a disguise is equipped.** Turned down because changing clothes mid-fight must never stop an enemy who already knows the player is hostile.
- **Letting the pulse strip ordinary soldiers.** Turned down because only sniffers (`ACTOR_SNIFFER`) within `533` units with LOS are scripted to see through the disguise.
- **Treating `Ally` as unconditional over a self-flagged `PCEnemy`.** Turned down because the Wave 6D-8 observation confirmed that `Ally` + `PCEnemy` on the **same** faction evaluates to `Enemy (1)`.
