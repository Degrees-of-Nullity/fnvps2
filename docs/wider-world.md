# The wider world

Design for the pure engine rules of `REQ-129` (chapter 66 of [invariants.md](invariants.md)). This page covers Part 1 (**levels and coming back**): encounter zones, level modifiers, leveled lists, cell respawn, merchant restock schedules, and their save/load preservation. The rules live in `runtime/play/wider_respawn.h` and `runtime/play/wider_respawn.cpp`, know no console, draw nothing, read no file, and allocate no heap memory.

Later pull requests for `REQ-129` will add Parts 2 to 4 (following through a door, fast travel, paid repair) as separate `runtime/play/wider_*` files and sections on this page.

Rules come from `third_party/NVForever/docs/spec-notes/` (`encounter-zones.md`, `simulation.md` §3–§4, `actors.md`, `actor-flags.md`). Rules marked `[hypothesis]` in those notes are marked open in chapter 66.

## Part 1: Levels and coming back

### Encounter zones and effective level (law `66.1`)

- **Zone precedence.** A placed reference's effective zone is:
  1. its own `XEZN` zone, if non-zero;
  2. else its authored cell's zone, if non-zero;
  3. else its worldspace's zone, if non-zero;
  4. else no zone (`0`).
  The authored cell counts, not the room or cell an actor later walked into. *(Open: this precedence order and worldspace fallback are `[hypothesis]` in the notes.)*
- **Zone level on first visit.** When a zone is first entered (its cell loads), its level is locked:
  - If `min_level > 0` and the zone does **not** set `ZONE_MATCH_PC_BELOW_MIN` (bit 1), `zone_level = max(player_level, min_level)`.
  - Otherwise (no minimum, or `ZONE_MATCH_PC_BELOW_MIN` is set), `zone_level = max(player_level, 1)`. *(Open: `ZONE_MATCH_PC_BELOW_MIN` is `[hypothesis]` in the notes; no base-game zone sets it.)*
  - Once locked (`locked != 0`), re-entering the zone at a higher or lower player level keeps the locked level, even across cell resets.
  - With the optional setting `no_lock_zone_levels` enabled, entering or querying recomputes `zone_level` from the current `player_level` instead of freezing it. Already-fixed references keep their fixed levels until their cell resets.
- **Reference level lock on cell load.** When a cell loads for the first time (or after a cell reset), every placed reference in it fixes its `fixed_level` from its effective zone's level (or the player's current level when unzoned), modified by its `XLCM` level modifier. *(Open: fixing the reference level until cell reset is `[hypothesis]` in the notes.)*

### Level modifiers and leveled lists (law `66.2`)

- **`XLCM` level modifier** applied to a base level (floored, clamped to `>= 1`):
  - `NONE`: 100 % (keeps the list's own `ALL_LEVELS` flag).
  - `EASY`: 50 % (forces `ALL_LEVELS` on).
  - `MEDIUM`: 75 % (keeps the list's own `ALL_LEVELS` flag).
  - `HARD`: 125 % (keeps the list's own `ALL_LEVELS` flag).
  - `BOSS`: 200 % (keeps the list's own `ALL_LEVELS` flag).
  *(Open: rounding down, clamping at 1, and keeping the list's flag for None/Medium/Hard/Boss are `[hypothesis]` in the notes.)*
- **Leveled list resolution (`LVLI`, `LVLN`, `LVLC`).** Given a list, a requesting `level`, a `count`, an optional global override value, and a deterministic RNG seed (`splitmix64`-style 64-bit state, portable across PC and PS2 EE):
  1. Effective `chance_none`: if `has_global != 0`, use `clamp(global_value, 0, 100)` (replacing `LVLD` in both directions); else `clamp(list.chance_none, 0, 100)`. Roll `0..99`; if `< chance_none`, yield nothing. *(Open: truncating and clamping out-of-range globals to `0..100` is `[hypothesis]`.)*
  2. Eligible entries: all entries with `entry.level <= level`. If none are eligible, yield nothing.
  3. Pool selection:
     - If `LVLF_USE_ALL` (bit 2): emit every eligible entry.
     - Else if `LVLF_ALL_LEVELS` (bit 0) or forced by `EASY`: pick one entry uniformly from all eligible entries.
     - Else: find the highest eligible `entry.level`, and pick one entry uniformly among eligible entries with that level.
  4. Count handling:
     - If `LVLF_EACH_ITEM` (bit 1): run steps 1–3 independently `count` times (each for 1 item).
     - Otherwise: run steps 1–3 once and multiply every resulting quantity by `count`.
  5. Nesting: an entry pointing to another leveled list recurses with that entry's `count`. A `LVLF_EACH_ITEM` sublist receives `entry.count` independent rolls; a non-`EACH_ITEM` sublist multiplies its result by `entry.count`, and enclosing multipliers apply to all of it. Recursion stops safely at `MAX_LEVELED_DEPTH = 16` or on a cycle (checked via a bitmask/stack of active list indices).
  6. Output is bounded to `MAX_LEVELED_PICKS` with an overflow flag rather than heap allocation or out-of-bounds writes.

### Cell respawn and merchant restock (law `66.3`)

- **Default delay.** `DEFAULT_RESPAWN_HOURS = 72` (`iHoursToRespawnCell`).
- **Elapsed time.** Measured in hours from `cell.last_left_hour`, the game hour when the player most recently **left** the cell — not calendar days, not time since the last reset, and not accumulated absences across visits.
- **When a cell resets.** Only when the player **enters** (loads) a cell that is currently unloaded, `zone.never_resets == 0` (unless overridden), `now_hour >= cell.last_left_hour + respawn_hours` (strictly: `71.99` does not reset, `72.0` resets), and `cell.last_left_hour` was recorded (i.e. the cell was previously visited and left). Staying inside the cell past 72 hours never triggers a cell reset; visiting at 40 hours resets `last_left_hour` when leaving again.
- **What resets on cell respawn.**
  - An **actor** resets (returns to alive, full health, default inventory/position, level re-fixed at current zone or player level) if and only if:
    - `ACTOR_RESPAWN` is set;
    - `ACTOR_ESSENTIAL` is clear;
    - `ACTOR_QUEST_IMPORTANT` is clear;
    - if dead, `corpse_quest_items == 0` (a corpse holding any quest item is protected until the item is removed).
    - Alive actors without `ACTOR_RESPAWN` keep their state; dead non-respawning actors remain dead.
  - A **container** resets (returns to authored state, clears player-placed items, re-rolls leveled inventory at effective level, restores lock) if and only if:
    - `CONT_RESPAWNS` is set;
    - `CONT_PLAYER_SAFE` is clear (player-owned safe storage never resets).
    - Containers without `CONT_RESPAWNS` or with `CONT_PLAYER_SAFE` keep their exact item count and contents across resets.
  - A cell's **zone level** does **not** reset on cell respawn (unless `no_lock_zone_levels` is enabled).
- **Merchant restock schedule.** A merchant container (`CONT_MERCHANT` and `CONT_RESPAWNS`, not `CONT_PLAYER_SAFE`) restocks (replaces contents with fresh leveled stock, clearing sold items) at each midnight starting a day `d` where `(d % 7) == restock_day_1` or `(d % 7) == restock_day_2`, even if the player never left the cell. Built-in defaults are `0` (Sunday) and `3` (Wednesday). A configured day outside `0..6` disables that slot; setting both outside `0..6` stops restocking. *(Open: the global weekday rule matches Ringo's box in the notes, while Chet's box differed and `GetDayOfWeek` numbering is `[hypothesis]`.)*

### Save/load consistency and conservation (law `66.4`)

- `RespawnSnapshot` copies every mutable zone lock, cell `last_left_hour`/`visited`/`player_inside`, actor alive/dead/corpse-quest-items/fixed-level/reset-count state, and container item-count/restock state into a fixed-size, plain-data struct with no pointers.
- Saving and loading preserves exact actor count, alive/dead status, quest-item corpse protection, zone level locks, `last_left_hour` (loading while inside keeps the player inside without triggering a reset; loading while away keeps the original `last_left_hour` so neither premature nor missed resets occur), and container contents.
- Every cell reset and merchant restock accounts for items and actors deterministically: protected actors are never duplicated or erased, non-respawning and safe-storage containers never lose or gain items, and the total actor count in a cell is invariant across any sequence of ticks, visits, resets, saves, and loads.

## Struct layouts and byte budget

All structs are trivially copyable, contain no pointers, and keep alignment `<= 4` bytes so layouts match identically on 32-bit PS2 EE and 64-bit PC (enforced by `static_assert` in `runtime/play/wider_respawn.h`).

| Struct | Size | Align | Purpose |
|---|---:|---:|---|
| `ZoneDef` | 8 B | 4 B | `zone_id` (u16), `min_level` (i8), `flags` (u8), `owner_rank` (i8), `pad` (u8[3]) |
| `ZoneState` | 4 B | 2 B | `level` (u8), `locked` (u8), `never_resets_override` (u8), `pad` (u8) |
| `CellRespawn` | 16 B | 4 B | `cell_id` (u16), `zone_idx` (u16), `last_left_hour` (f32), `last_reset_hour` (f32), `flags` (u8), `pad` (u8[3]) |
| `RespawnActor` | 12 B | 4 B | `actor_id` (u16), `cell_idx` (u16), `own_zone_idx` (u16), `flags` (u8), `xlcm` (u8), `fixed_level` (u8), `alive` (u8), `corpse_quest_items` (u8), `reset_count` (u8) |
| `RespawnContainer` | 12 B | 4 B | `cont_id` (u16), `cell_idx` (u16), `own_zone_idx` (u16), `flags` (u8), `fixed_level` (u8), `item_count` (u16), `last_restock_day` (i16) |
| `LeveledEntry` | 8 B | 2 B | `item_or_list` (u16), `level` (u16), `count` (u16), `is_list` (u8), `pad` (u8) |
| `LeveledList` | 12 B | 4 B | `list_id` (u16), `first_entry` (u16), `entry_count` (u16), `chance_none` (u8), `flags` (u8), `global_id` (u16), `pad` (u8[2]) |
| `LeveledPick` | 4 B | 2 B | `item_id` (u16), `count` (u16) |

### Budget for 300 people and 2,000 things

Assumes 32 encounter zones, 64 cells, 300 placed actors, and 2,000 placed containers/things:

| Table | Count | Entry | Runtime RAM | Mutable save bytes |
|---|---:|---:|---:|---:|
| `ZoneDef` (ROM/static) | 32 | 8 B | 256 B | 0 B |
| `ZoneState` | 32 | 4 B | 128 B | 128 B |
| `CellRespawn` | 64 | 16 B | 1,024 B | 1,024 B |
| `RespawnActor` | 300 | 12 B | 3,600 B | 2,400 B (8 B mutable: flags/level/alive/quest/reset/id) |
| `RespawnContainer` | 2,000 | 12 B | 24,000 B | 12,000 B (6 B mutable: level/item_count/last_restock_day) |
| **Total (uncompressed)** | | | **29,008 B (28.3 KiB)** | **15,552 B (15.2 KiB)** |

With LZ4 compression (`format/save.md`), untouched cells and default containers compress tightly, leaving typical saves far smaller than the uncompressed 15.2 KiB budget.

For the self-contained rule engine (`RespawnWorld`), fixed capacities hold `MAX_ZONES = 16`, `MAX_CELLS = 16`, `MAX_ACTORS = 32`, `MAX_CONTAINERS = 32`, keeping a single `RespawnWorld` and `RespawnSnapshot` small enough for stack allocation in tests and on the PS2 EE.

## Integration plan (not changed here)

`runtime/play/people.h`, `runtime/play/save.cpp`, and `format/save.md` are **not** modified by this pull request. When wired up on the PC with the game:

- `STORY.DAT` supplies immutable `ZoneDef`, `LeveledList`, and `LeveledEntry` tables plus base flags on actors and containers.
- `save.cpp` bumps the save version in `format/save.md` and appends the compressed `ZoneState`, `CellRespawn`, actor respawn state, and container respawn state after `State::laid_now`.
- `people.h` keeps its active-room `Walker` pool unchanged; on room enter, `wider_respawn` decides which placed actors and containers reset and at what `fixed_level` their leveled templates/inventories resolve before `people.cpp` populates the room.

## What was turned down and why

- **Heap containers (`std::vector`, `std::unordered_map`).** Turned down because `runtime/play` runs on the PS2 EE with 32 MiB RAM and no exceptions or fragmentation tolerance; fixed arrays and indices make RAM and save sizes exact.
- **Counting cell respawn in calendar days or midnights.** Turned down because the game observations in `simulation.md` §3 explicitly rule out calendar days (71 h across three midnights did not reset; 73 h did).
- **Accumulating separate absences across visits.** Turned down because two 40 h absences with a visit in between (80 h total) did not reset the container; the clock resets on leaving.
- **Global fixed 3-day grid from day 0 for merchant restock.** Turned down because day 20 was skipped and refills occurred on days `0` and `3` modulo `7`.
- **Re-rolling fixed references when the player levels up.** Turned down because a loaded encounter zone and its actors stay at their locked level until cell reset (unless the player enables `no_lock_zone_levels`).
