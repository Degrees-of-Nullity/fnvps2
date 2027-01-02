# Clothes of a side, armour training, and things that break

Design for the pure engine rules of `REQ-131` (chapter 68 of [invariants.md](invariants.md)). This page covers Part 3 (**things that break**) in `runtime/play/breaking.h` and `runtime/play/breaking.cpp`. It knows no console, draws nothing, reads no file, and allocates no heap memory.

Other pull requests for `REQ-131` cover Part 1 (clothes of a side) and Part 2 (training for heavy armour) as separate files.

Rules come from `third_party/NVForever/docs/spec-notes/destruction-stages.md` (parts 1, 2, and 4) and `combat-rules.md` (§11 step C7). Items marked `[hypothesis]` in those notes are marked open in chapter 68.

## Part 3: Things that break

### Stages, thresholds, and flags (law `68.7`)

- **Non-destructible objects:** An object with `stage_count == 0` or `max_health <= 0` stays at `current_stage = -1` and `model_damage_stage = 0`, and ignores damage cleanly without failing or aborting.
- **Threshold formula:** Stage `i` with `health_pct` (`0..100`) triggers when accumulated damage reaches `max_health * (100 - health_pct) / 100.0f` within tolerance `8e-6f * max_health` (matching the numerical policy of `combat-rules.md` §11).
- **Stage flags (`DestrStageFlag`):**
  - `STAGE_CAP_DAMAGE` (bit 0): stops a single hit at that stage's damage threshold **only** when the hit crosses from below the threshold to at-or-above it.
  - `STAGE_DISABLE` (bit 1): marks the object disabled (`disabled = 1`).
  - `STAGE_DESTROY` (bit 2): marks the object destroyed (`destroyed = 1`).
- **Model damage stage and replacement model:** `model_damage_stage` is the `damage_stage` (`0..8`) of the highest reached destruction stage (`0` when undamaged or without stages). `active_model_id` is the `model_id` (`DMDL`) of the highest reached stage that names one (`0` = intact base model). *(Open: keeping the replacement model through later stages without a `DMDL` is `[hypothesis]` in the notes.)*
- **Burning self-damage:** When an active stage has `self_damage_per_s > 0`, ticking `dt` adds `self_damage_per_s * dt` to accumulated damage. A destroyed object in a burning stage keeps advancing through self-damage, while external hits are ignored. *(Open: `[hypothesis]` #4798 in `combat-rules.md` §11.)*
- **`ClearDestruction`:** Resets `damage = 0`, `current_stage = -1`, `model_damage_stage = 0`, `active_model_id = 0`, `destroyed = 0`, `disabled = 0`, and `fired_mask = 0`, restoring the intact object.

### Blast chains and deterministic ordering (law `68.8`)

- **FIFO blast queue:** Explosions triggered by destruction stages are enqueued into a fixed-size FIFO ring buffer (`MAX_BLAST_QUEUE = 64`), never executed by C++ recursion.
- **Deterministic order:** When multiple objects or stages trigger within the same tick or blast, objects are scanned in ascending index order (`0 .. object_count - 1`) and stages in ascending index order (`0 .. stage_count - 1`).
- **No self-damage:** A destruction-stage blast never damages its own `emitter_idx`. *(Open: `[hypothesis]` #4798 in `combat-rules.md` §11.)*
- **Radius check:** A queued blast damages every other destructible object whose distance from the emitter is `<= blast.radius` (with linear or flat test damage carried in `blast.damage`).

### Once-only transitions and termination proof (law `68.9`)

- Each `(object, stage)` pair owns one bit in `fired_mask` (up to `MAX_STAGES_PER_OBJ = 8` stages).
- A stage may emit its side effects (`STAGE_DISABLE`, `STAGE_DESTROY`, explosion enqueue, `model_id` switch) **only** when its `fired_mask` bit is `0`; firing sets the bit to `1` irreversibly (until `ClearDestruction`).
- **Termination bound:** Because the finite set of `(object, stage)` pairs has size `N * S` (`N <= MAX_BREAK_OBJECTS`, `S <= MAX_STAGES_PER_OBJ`), and each pair can fire at most once, the sum of all blasts enqueued and drained during any chain — even a mutual blast loop (`A -> B -> A`) — is strictly bounded by `N * S`. Every chain terminates in finite steps with zero possibility of infinite recursion or livelock.

### Save/load preservation (law `68.10`)

- `BreakSnapshot` is fixed-size, pointer-free, and trivially copyable (alignment `<= 4` B, enforced by `static_assert`).
- It preserves `damage`, `current_stage`, `model_damage_stage`, `active_model_id`, `fired_mask`, `destroyed`, `disabled`, and `total_blasts_fired` for every object.
- Loading a saved snapshot never clears `fired_mask` and never re-fires an already-exploded stage.

## Struct layouts and byte budget

| Struct | Size | Align | Purpose |
|---|---:|---:|---|
| `DestrStage` | 20 B | 4 B | `health_pct` (u8), `damage_stage` (u8), `flags` (u8), `pad` (u8), `model_id` (u16), `pad2` (u16), `self_damage_per_s` (f32), `blast_damage` (f32), `blast_radius` (f32) |
| `BreakObject` | 32 B | 4 B | `obj_id` (u16), `stage_count` (u8), `fired_mask` (u8), `current_stage` (i8), `model_damage_stage` (u8), `destroyed` (u8), `disabled` (u8), `active_model_id` (u16), `pad` (u16), `max_health` (f32), `damage` (f32), `pos_x` (f32), `pos_y` (f32), `pos_z` (f32) |
| `BlastEvent` | 12 B | 4 B | `emitter_idx` (u16), `pad` (u16), `damage` (f32), `radius` (f32) |

For 64 destructible props (e.g. a yard of vehicles and traps): `64 × 32 B = 2,048 B` (**2 KiB**) in RAM and save.

## What was turned down and why

- **Immediate recursive blast calls.** Turned down because a chain of 50+ vehicles risks overflowing the PlayStation 2 EE stack and makes cross-object trigger order depend on recursion depth instead of ascending index order.
- **Letting an emitter's own blast damage itself.** Turned down because a vehicle exploding at stage 2 would immediately cascade into stage 4 from its own blast, skipping burning stages.
- **Re-deriving `fired_mask` solely from `damage` on load without saving `fired_mask`.** Turned down because any stage at the exact boundary or saved mid-chain could re-fire its explosion after loading.
