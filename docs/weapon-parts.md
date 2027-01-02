# Parts of weapons: the design

This page describes the pure rules engine for weapon modifications (up to three parts per weapon: scopes, extended magazines, silencers, focus optics, beam splitters, and so on) in `runtime/play/weapon_parts.h` and `runtime/play/weapon_parts.cpp`. The rules follow `third_party/NVForever/docs/spec-notes/weapon-mods.md` (parts 2 to 7) and `weapon-scopes.md` (parts 1, 2 and 5), written from scratch without reading NVForever's program code.

Per the original game and owner review on Issue #15:
- Attached parts can **never** be taken off (`allow_detach` and detach are left out). Because fitting a part cannot be undone, `weapon_parts_preview` reports all before/after stats and values *before* the player commits. When one gun from an equipped stack receives a part, the hand (`worn`) moves with that modded gun.
- Mending refuses `repaired_cond_q <= target.cond_q` (would waste a donor for nothing or create duplicate rows). `weapon_bag_pick_mend_donor` prefers plain unworn donors first, then plain sole-in-hand (`loses_hand = 1`), then modded unworn (`loses_mods = 1`), then modded sole-in-hand (`loses_mods = 1, loses_hand = 1`); `weapon_bag_mend` refuses to consume a modded donor without `confirm_lose_mods` or a sole-in-hand donor without `confirm_lose_hand`. When one gun from an equipped stack is mended, the hand (`worn`) moves with the repaired gun.
- Random NPC weapon mods (`npc-weapon-mods.md`, from a third-party mod rather than the original game) are left out; NPCs use only the parts given by the game's data.

The bag (`runtime/story/story.h`), save format (`format/save.md`), mod menu, weapon models, and converter tables are **not** changed in this step; this page specifies how the three mod bits will fit into them later with zero or minimal growth.

## 1. Pure rules layout

All structs in `runtime/play/weapon_parts.h` are fixed-size, plain data, with no heap allocation and alignment at most 4 bytes so sizes match on 32-bit PS2 EE and 64-bit PC (enforced with `static_assert`):

| Struct | Size (bytes) | Purpose |
|---|---|---|
| `WeaponModSlot` | 16 | One slot (`WMI1..3`): `item` (`Form`, 2 B), `effect` (`WeaponModEffect`, 1 B), `pad` (1 B), `value_a` (`float`, 4 B), `value_b` (`float`, 4 B), `item_value` (`uint32_t`, 4 B) |
| `WeaponModDef` | 56 | Mod definitions for one weapon: `weapon` (`Form`, 2 B), `scope_flags` (`uint8_t`, 1 B), `pad` (1 B), `slot[3]` (`WeaponModSlot`, 48 B), `has_mod_sound` (`uint8_t`, 1 B), `has_mod_dist_sound` (`uint8_t`, 1 B), `has_mod_reload` (`uint8_t`, 1 B), `pad2` (1 B) |
| `WeaponBaseStats` | 40 | Unmodified weapon stats passed to `weapon_parts_apply` |
| `WeaponModResult` | 44 | Computed weapon stats, `sound`, `sound_mode`, `reload_anim_mod`, `scoped`, `regen_every_4th`, `valid_mask` |
| `WeaponModPreview` | 100 | Read-only preview before attaching: `before`, `after`, `value_before`, `value_after`, `slot_index`, `effect`, `new_mask`, `ok` |
| `WeaponMendChoice` | 8 | Recommended mend donor: `donor_row` (`int32_t`, `-1` if none), `loses_mods` (`1` if donor has parts), `loses_hand` (`1` if donor is sole gun in hand), `pad[2]` |
| `WeaponBagRow` | 8 | Compact bag row: `item` (`Form`, 2 B), `count` (`uint16_t`, 2 B), `mods` (`uint8_t`, 1 B), `worn` (`uint8_t`, 1 B), `cond_q` (`uint16_t`, 2 B) |
| `WeaponBag` | 8 + 8 × N | Caller-owned fixed-capacity array (`rows`, `count`, `capacity`) |
| `WeaponQuick` | 16 | Quick-slot mirror for 5 weapons: `weapon[5]` (`Form`, 10 B), `mods[5]` (`uint8_t`, 5 B), `last` (`uint8_t`, 1 B) |

## 2. How the three mod bits lie in the bag and in a save

A weapon's attached mods are a 3-bit mask (`0..=7`): bit 0 (`1`) is slot 1, bit 1 (`2`) is slot 2, bit 2 (`4`) is slot 3. Nothing outside `0..=7` is ever accepted or masked silently.

| Storage | Current layout | Where the 3 mod bits go | Extra bytes per entry | Total extra bytes in `State` |
|---|---|---|---|---|
| `Held` (`story.h`, 1,024 entries) | 8 B: `who` (2), `item` (2), `count` (2), `worn` (1), `loaded` (1). `worn` holds only `0` or `1`. | `worn` bit 0 = equipped (`0x01`), bits `1..=3` = `mods` (`0x0e`), bits `4..=7` reserved zero. Existing `worn != 0` / `worn = 0` sites must mask bit 0 and preserve bits `1..=3`. | **0 B** | **0 B** |
| `WornNow` (`story.h`, 30 entries) | 8 B: `who` (2), `item` (2), `float left` (4). | Pack `left` (`0.0..=1.0`) into `uint16_t` (`0..=65535`, matching `LaidNow::left`), freeing 2 B for `uint8_t mods; uint8_t pad;`. | **0 B** | **0 B** |
| `LaidNow` (`story.h`, 16 entries) | 16 B: `item` (2), `count` (2), `place` (2), `left` (2), `at[3]` (6), `when` (2). | Option A: side array `uint8_t laid_mods[LAID_MOST]` (16 B total, zero change to `LaidNow`). Option B: top 3 bits of `when` (0 B, reducing wrap from 65,536 to 8,192 days, >22 in-game years). Prefer Option A for clarity and 16-byte alignment. | 1 B (A) or 0 B (B) | **16 B** (or 0 B) |
| `Quick` (`format/save.md` header) | Offset `104..118` holds 5 weapon `Form`s, `aid`, `last`, `told`. Offset `118..128` has **10 zero reserved bytes**. | Pack 5 × 3 bits = 15 bits into a single `uint16_t` at offset `118..120`, leaving 8 bytes reserved. | — | **0 B** (uses reserved bytes) |

### Older save compatibility

- In save version 10, `Held::worn` is always `0` or `1`, so bits `1..=3` (`(worn >> 1) & 7`) naturally decode to `mods = 0`.
- Header bytes at offset `118..120` are strictly `0` in version 10, so all five quick-button mod masks decode to `0`.
- When `WornNow` or `LaidNow` is changed later, `SAVE_VERSION` in `runtime/play/save.h` must rise (per `format/save.md`), or a separate loader branch must convert version 10 `WornNow::left` (`float`) into `uint16_t` with `mods = 0` and zero-initialize `laid_mods[]`.

## 3. Memory budget for 50 parts on 34 weapons

The spec notes record 50 `IMOD` records across the base game (`FalloutNV.esm`) and 34 moddable weapons (upper bound for static tables; exact base-game count is verified when the converter table is built):

| Table / Data | Formula | Size |
|---|---|---|
| `WeaponModDef` table (34 weapons) | 34 × 56 B | **1,904 B** |
| 50 `IMOD` entries in `ITEMS` (`story::Item`, 44 B) | 50 × 44 B | **2,200 B** |
| `Held` extra bytes (1,024 entries) | 1,024 × 0 B | **0 B** |
| `WornNow` extra bytes (30 entries) | 30 × 0 B | **0 B** |
| `LaidNow` side array (`laid_mods[16]`) | 16 × 1 B | **16 B** |
| Save header `Quick` mod masks | reused from offset `118..120` | **0 B** |
| **Total static + state overhead** | `1,904 + 2,200 + 16` | **4,120 B** (~4.0 KiB) |

On the PlayStation 2's 32 MiB RAM, 4,120 bytes is negligible. Note that 3D models (`MWD1..7` / `WNM1..7`) and mod fire sounds (`WMS1` / `WMS2`) are separate assets to be budgeted when the converter writes them onto the disc.

## 4. Effect reckoning order

`weapon_parts_apply` applies effects strictly in two passes over set slot bits `0..=2`:

1. **Additive pass**: sum `MOD_DAMAGE` (`+A`), `MOD_CLIP` (`+A`), `MOD_SPREAD` (`-A`), `MOD_WEIGHT` (`-A`), `MOD_CONDITION` (`+A`), `MOD_ZOOM` (`-A` from `sight_fov`), `MOD_SPLIT_BEAM` (`pellets + A`), `MOD_REGEN_SECONDS` (`+A`).
   Record flags for `MOD_SILENCE`, `MOD_SUPPRESSOR`, `MOD_CLIP` (mod reload animation), `MOD_ZOOM` (satisfies `SCOPE_FROM_MOD`), and `MOD_REGEN_SHOTS` (every 4th shot free).
2. **Multiplicative pass**: apply `MOD_RATE` (`fire_rate *= (1 + A)`), `MOD_PROJECTILE_SPEED` (`projectile_speed *= A` when not hitscan), `MOD_SPLIT_BEAM` (`damage *= 1.30`, and `min_spread *= B` when `B != 0`).
3. **Clamping pass**: replace any non-finite intermediate with the safe baseline/floor, then clamp: `damage >= 0`, `clip_size >= 0` (capped to `UINT16_MAX`), `min_spread >= 0`, `weight >= 0`, `max_condition >= 0`, `fire_rate >= 0`, `sight_fov >= 1`, `pellets >= 1` (capped to `UINT8_MAX`), `projectile_speed >= 0`, `regen_seconds >= 0.1` (when recharging).

Splitting additive and multiplicative passes ensures that attaching Focus Optics (`+3` damage) and Split Beam (`×1.30` damage) on a 22-damage weapon always yields `(22 + 3) × 1.30 = 32.50` regardless of which slot each mod occupies.

## 5. What was turned down, and why

- **Detaching attached parts (`allow_detach`)**: the original game never removes an attached weapon mod; keeping a separate unused branch would add dead code and extra test surface. Instead, `weapon_parts_preview` lets the player inspect changes before committing.
- **Random weapon mods on NPCs (`npc-weapon-mods.md`)**: comes from an external mod (JIP LN), not the original game. NPCs carry only the parts given by the game's data, with zero RNG calls.
- **Heap-allocated `ExtraData` per item instance**: breaks the engine's fixed-memory save layout, risks fragmentation on PS2 EE, and requires pointer serialization.
- **Widening `Held` from 8 B to 12 B**: costs `1,024 × 4 = 4,096 B` in every save and in memory for 1,024 inventory entries when `Held::worn` already has 7 unused bits.
- **Silent `& 7` masking on out-of-range mod masks**: the original game rejects values outside `0..=7` without modifying existing flags; silently masking hides bugs and corrupts inventory state.
- **Recomputing carried weight separately from `weapon_parts_weight`**: risks drift between display weight, encumbrance, and `MOD_WEIGHT` clamping.
- **Sharing a single bag row for plain and modded copies of the same weapon**: makes equipping, dropping, selling, or mending pick the wrong copy and breaks conservation of attached parts.

## 6. Open choices (not settled by the spec notes)

| Choice | What we picked | Note |
|---|---|---|
| Suppressor sound detection level | `SOUND_NORMAL` (GECK wiki) | NVForever currently maps Suppressor to `SOUND_SILENT` (`[hypothesis]` retained discrepancy); `SOUND_NORMAL` follows the documented wiki rule. |
| `MOD_RATE` target fields | Multiplies `fire_rate` by `(1 + A)` | Spec notes mark which exact fields "rate of fire" changes as `[hypothesis]`. |
| Mod reload animation trigger | Enabled when any attached mod has `MOD_CLIP` | Spec notes mark this trigger as `[hypothesis]`. |
| Distant sound on silenced weapon | None when `WMS1` lacks a second entry | Spec notes mark this fallback as `[hypothesis]`. |
| Carried weight with `MOD_WEIGHT` | Uses reduced weight (`>= 0`) | Spec notes mark `InventoryWeight` integration as `[hypothesis]`. |
| Night-vision "night" & sway "attacking" | Passed as `is_night` / `is_attacking` booleans | Callers define night hours (climate sunset end to sunrise begin) and attacking window (0.5 s `[hypothesis]`). |
