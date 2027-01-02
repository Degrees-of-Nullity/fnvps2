# The wider world

Design for the pure engine rules of `REQ-129` (chapter 66 of [invariants.md](invariants.md)). This page covers Part 2 (**following through a door**) in `runtime/play/wider_pursuit.h` and `runtime/play/wider_pursuit.cpp`. It knows no console, draws nothing, reads no file, and allocates no heap memory.

Other pull requests for `REQ-129` cover Part 1 (levels and coming back), Part 3 (fast travel), and Part 4 (paid repair) as separate `runtime/play/wider_*` files.

Rules come from `third_party/NVForever/docs/spec-notes/combat-door-pursuit.md`. Items marked `[hypothesis]` or our choice in those notes are marked open in chapter 66.

## Part 2: Following through a door

### Eligibility when the player crosses a load door (law `66.5`)

When the player crosses a load door from `origin_room` to `dest_room`, an actor is noted as a **door pursuer** if and only if all hold:
1. It is currently in `origin_room`.
2. It is in active combat (`in_combat != 0`), targeting the player (`target_is_player != 0`), and had the player **detected** at the crossing (`detected_player != 0`). *(Open: `[hypothesis]` in the notes — an actor that had lost the player stays behind to search.)*
3. Its flat distance to the door in `origin_room` is at most `DOOR_PURSUIT_SEARCH_DIST = 1536.0f` (`fCombatSearchCheckDoorDistance`). *(Open: `[hypothesis]` reading of the game setting.)*
4. It is alive (`alive != 0`), enabled (`enabled != 0`), not restrained (`restrained == 0`), not fleeing (`fleeing == 0`), not a teammate/follower (`is_teammate == 0`), and able to open doors (`cant_open_doors == 0`).
5. It is not held by a Guard package with Continue During Combat (`guard_continue == 0`).
6. At least `DOOR_PURSUIT_COOLDOWN_S = 3.0f` have elapsed since its previous door pursuit crossing (anti-thrashing guard).
7. The door is unlocked, or the pursuer holds its key (`door_locked == 0 || has_key != 0`).

### Timing and arrival placement without stacking (law `66.6`)

- **Due time:** Once noted at `cross_time`, a pursuer crosses into `dest_room` after `DOOR_PURSUIT_DELAY_S = 1.7f` once it has reached within `DOOR_PURSUIT_REACH_U = 128.0f` of the door, and at the latest at `cross_time + 1.7f + (flat_dist / 300.0f)` (`DOOR_PURSUIT_RUN_SPEED = 300.0f`).
- **Side-stepped arrival (no stacking):** On arrival in `dest_room`, the pursuer is placed at the destination marker `(dest_x, dest_y, dest_z)` if no actor in `dest_room` stands within `DOOR_PURSUIT_APART_U = 64.0f` (flat). Otherwise, it tests lateral offsets along `(-sin(dest_yaw), cos(dest_yaw))` in alternating left/right steps of `64.0f`: `-64, +64, -128, +128, ...` (up to `MAX_ARRIVAL_PROBES = 16`).
- **Combat continuity:** The arriving pursuer keeps combat state targeting the player, clears origin-room foes, and records `last_crossed_time = now_s` (starting the `3.0 s` cooldown).

### Cancellation rules (law `66.7`)

A pending door pursuit is cancelled (without moving the actor, leaving it in `origin_room`) whenever:
- the player is no longer in `dest_room` (went straight back or moved to a third room);
- the pursuer died, was disabled, left combat, became restrained/fleeing, or lost the player as its target;
- the door became locked and the pursuer has no key.

### Room partition invariant and save/load snapshot (law `66.8`)

- **Exactly one room:** At every point — when noted, while waiting, when crossing, when cancelled, and across save/load — every actor belongs to **exactly one** room (`room_id` is a single scalar overwritten atomically on arrival, never cleared early and never duplicated into a second room list).
- **Save/load snapshot:** `PursuitSnapshot` is fixed-size, pointer-free, trivially copyable, and preserves player room, clock, door lock state, every actor's `room_id`/`alive`/combat/cooldown state, and every pending pursuit entry with its due time and door marker.

## Struct layouts and byte budget

All structs have alignment `<= 4` bytes (identical on 32-bit PS2 EE and 64-bit PC, enforced by `static_assert`).

| Struct | Size | Align | Purpose |
|---|---:|---:|---|
| `PursuitDoor` | 32 B | 4 B | `door_id` (u16), `origin_room` (u16), `dest_room` (u16), `locked` (u8), `pad` (u8), `origin_x/y` (2×f32), `dest_x/y/z` (3×f32), `dest_yaw` (f32) |
| `PursuitActor` | 28 B | 4 B | `actor_id` (u16), `room_id` (u16), `flags` (u8), `pad` (u8[3]), `pos_x/y/z` (12 B), `last_crossed_time` (f32), `dist_to_door` (f32) |
| `PendingPursuit` | 20 B | 4 B | `actor_idx` (u16), `door_idx` (u16), `origin_room` (u16), `dest_room` (u16), `active` (u8), `reached_door` (u8), `pad` (u8[2]), `cross_time` (f32), `max_due_time` (f32) |

Wait — exact byte sizes verified by `static_assert` in `runtime/play/wider_pursuit.h`:
- `PursuitDoor`: `32 B` (`8 + 8 + 12 + 4`).
- `PursuitActor`: `28 B` (`4 + 4 + 12 + 4 + 4`).
- `PendingPursuit`: `20 B` (`8 + 4 + 8`).

For **300 people** and up to **16 simultaneous pending pursuits**: `300 × 28 B = 8,400 B` actor state + `16 × 20 B = 320 B` pending queue = **8,720 B (8.5 KiB)** uncompressed in RAM and save.

## What was turned down and why

- **Removing the actor from `origin_room` when noted instead of at crossing.** Turned down because if the player returns, the actor dies, or a save is loaded before the due time, the actor would be in **zero rooms** and lost.
- **Appending the actor to `dest_room` before removing it from `origin_room`.** Turned down because any failure, cancellation, or save/load in between leaves the actor duplicated in **two rooms**.
- **Placing all simultaneous arrivals at the exact marker coordinates.** Turned down because two pursuers arriving at once would stack inside each other instead of fanning out `64 u` apart.
- **Allowing door pursuit without a cooldown.** Turned down because stepping back and forth through a door would drag fighters endlessly (`3.0 s` cooldown prevents thrashing).
