# Fighting: rounds, bare hands, and disarming

Design and memory layout for the combat extensions tracked under `REQ-128` (chapter 65 of [invariants.md](invariants.md)). Engine rules live in `runtime/play/` and know no console, no UI page, and no file I/O. UI pages and controller bindings follow separately.

## 1. Choosing which rounds are loaded

### Scope
The player may choose among the ammo kinds that fit a weapon (`Item::ammo`, either a single `ITEM` or a `LIST` of items) and that the player currently carries (`count_of(player, ammo) > 0`). Rules live in `runtime/play/rounds.{h,cpp}` and integrate with `runtime/play/battle.h`, `runtime/play/weapon.cpp`, `runtime/play/save.cpp`, and `runtime/play/keep.cpp`. Non-player actors continue loading the first fitting carried kind via `Story::rounds_of`.

### Memory layout
No heap allocation and no change to `story::State`:

- `RoundsEntry`: `{ story::Form weapon; story::Form ammo; }` (4 bytes).
- `RoundsChoices`: fixed array of `ROUNDS_SLOTS = 8` entries (`32 bytes`) stored inside `play::Battle`, maintained in most-recently-used order (slot 0 is newest).
- `Arms::swap_reload`: 1 `bool` flag indicating that an ammo swap happened while `wait > 0`, so reload starts once the between-shot wait expires without bringing the next shot forward.

### Save compatibility
`SAVE_VERSION` stays `10` and `sizeof(SaveHeader)` stays `128`. Choices are packed little-endian into `SaveTitle::zero[0..9]` (the 10 currently unused zero bytes at offsets `118..127` of `SaveHeader`):

- Bytes `0..1`: `active_ammo` (`uint16_t` LE) for the currently wielded weapon (`0` if none chosen).
- Bytes `2..9`: two 4-byte `(weapon, ammo)` LE pairs for the next two most recently chosen weapons distinct from the active weapon.

Saves written before this feature hold zeros in offsets `118..127`. `rounds_unpack` treats zero entries as absent and calls `rounds_right` to drop invalid forms, wrong item types, or duplicates, falling back to the first fitting carried kind. `format/save.md` is left untouched in this PR and should document offset `118` when format docs are updated.

### Cycle budget
`rounds_fit`, `rounds_list`, `rounds_of_player`, `rounds_choose`, and `rounds_next` scan at most `ROUNDS_SLOTS = 8` entries and the weapon's ammo list (typically at most 10 entries). On the 300 MHz EE, that is well under 500 cycles (~1.7 µs) on a swap, reload, or weapon switch, and zero extra cost per frame when idle.

### What was turned down, and why
- **Storing ammo choice inside `story::Held`:** would change `story::State` or repurpose `Held::worn` bits, touching `runtime/story/` and bumping `SAVE_VERSION`.
- **Moving loaded rounds out of inventory into a separate magazine counter:** risks losing or duplicating rounds across drops, sales, weapon switches, and saves. Keeping the magazine as a view over `count_of(player, rounds)` (`third_party/NVForever/docs/spec-notes/combat-rules.md` §8) makes round conservation structural.
- **Saving 1-byte list indices instead of `story::Form`:** a reordered ammo list would silently select the wrong ammo kind; 2-byte `Form` values are self-validating through `rounds_right`.
