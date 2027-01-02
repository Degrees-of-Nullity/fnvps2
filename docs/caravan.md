# Caravan: rules and opponent

This page describes the pure rules engine and opponent for Caravan (`runtime/play/caravan.h` and `runtime/play/caravan.cpp`). It knows no console, draws nothing, and reads no file. The menu page, card pictures, and reading decks from the player's copy belong to later work; Caravan stays `no` in [features.md](features.md) until it can be played.

The rules follow `third_party/NVForever/docs/spec-notes/caravan.md`, parts 2 to 7. NVForever's Caravan source code was not read for this implementation; all code in `runtime/play/` is written from scratch for this project. Laws `60.1` to `60.13` in [invariants.md](invariants.md) state what must hold, and REQ-122 in [requirements.md](requirements.md) tracks them.

## Memory layout

Every game object has a fixed size, uses zero heap allocation, and uses only `uint8_t`, `uint16_t`, and `uint32_t` fields with alignment at most 4 bytes. Sizes and offsets match identically on the 32-bit PlayStation 2 EE and 64-bit PCs, checked with `static_assert`.

| Struct | Bytes | Contents |
|---|---:|---|
| `CaravanCard` | 8 | `form` (u32), `suit` (u8), `rank` (u8), 2 bytes padding |
| `CaravanSlot` | 36 | one `base` card, up to `CARAVAN_MAX_MODS = 3` attached face cards, `mod_count`, padding |
| `CaravanTrack` | 868 | up to `CARAVAN_MAX_TRACK_CARDS = 24` slots, `count`, padding |
| `CaravanTable` | 5,208 | 2 sides by 3 tracks (`tracks[2][3]`) |
| `CaravanSide` | 2,248 | `deck[272]`, `hand[8]`, `deck_count`, `hand_count`, `opening_done`, `deck_total`, `deck_faces` |
| `CaravanMove` | 8 | `kind`, `hand_index`, `target_side`, `target_track`, `target_slot`, padding |
| `CaravanCurrency` | 8 | cap `value` (u32), `count` (u32) |
| `CaravanPurse` | 72 | `caps`, up to `CARAVAN_MAX_CURRENCIES = 8` other currencies, `other_count` |
| `CaravanBet` | 28 | `bid`, `ante`, `max_ante`, `player_funds`, `opp_funds`, `pot`, `accepted`, `settled`, padding |
| `CaravanRecord` | 20 | `winnings`, `losses`, `wins`, `games_lost`, `biggest_ante` |
| `CaravanGame` | 9,724 | `table`, `side[2]`, `phase`, `turn`, `winner`, `end_reason`, `sold[3]`, `moves`, `rng`, `initial_cards` |

Peak memory during an opponent decision is one `CaravanGame` (9,724 B) plus one scratch `CaravanTable` (5,208 B) for evaluating Joker moves: **14,932 B** (~14.6 KiB, under 0.05% of the PlayStation 2's 32 MiB main memory). Non-Joker moves copy only a single `CaravanTrack` (868 B).

## Integer arithmetic and derived state

All rules, betting, random numbers, and AI scoring use pure integer arithmetic with zero floating-point operations:

- `max_bet_bp` is stored in basis points (`0..10000`) instead of a float; the opponent bid is `uint64_t(funds) * bp / 10000` (at most `UINT32_MAX * 10000 < 2^46`, so it cannot overflow `uint64_t`).
- Opponent skill is an integer in `0..1000`, mapping face-card share linearly from `0` at `<= 10%` to `1000` at `>= 35%`.
- Random numbers come from `xorshift32` with `caravan_rng_below(rng, n)` computed as `(uint64_t(x) * n) >> 32`. The same seed and moves produce the exact same state and digest on every PC and console.
- A track's active suit and direction are always derived on demand from its last two base cards and any Queens attached to the last card. Nothing caches suit or direction, so Jack and Joker removals can never leave stale direction or suit state behind.

## Opponent and cycle budget

`caravan_ai_choose` streams over every candidate move in a fixed canonical order (hand cards across all targets, then Discard Track, then Discard Card) without allocating a move list on the stack or heap:

- Immediate winning moves score `+100000`; immediate losses score `-100000`.
- Non-terminal boards are scored in `int32_t` from sold tracks (`+400 + (v - 21) * 15`), caravans approaching 21 to 26 (`+v * 12`), busted tracks (`-350 - (v - 26) * 10`), breaking opponent sold tracks, and 2-track lead or threat bonuses.
- Lower skill adds an attack-hesitation penalty (`-((1000 - skill) * 500) / 1000`) to face cards targeting the opponent and adds uniform integer noise in `[-noise, +noise]` where `noise = ((1000 - skill) * 350) / 1000`.
- `caravan_ai_think_ms` returns an integer delay in `800..1400` ms.

On the 300 MHz PlayStation 2 EE, one 1/30 s picture has 10,000,000 cycles. A typical turn evaluates 20 to 60 legal moves, copying one 868 B track for non-Joker moves and running roughly 150 cycles of board evaluation per candidate: roughly 20,000 to 50,000 cycles (~0.17 ms). Even a heavy turn with 200 candidate moves stays under 300,000 cycles (under 1 ms, under 3% of one picture).

## Formal verification

`proofs/tla/Caravan.tla` (config `proofs/tla/caravan.cfg`, runs `CV-1` to `CV-6` in `proofs/tla/run.py`) checks phase transitions, fixed track bounds, end-check priority, progress, and termination with `InitHand = 3`, `InitDeck = 1`, `Tracks = 2`, `MaxTrack = 2`:

| Run | Change | States | Steps | Result |
|---|---|---:|---:|---|
| `CV-1` | none (clean model) | 4,300 | - | holds |
| `CV-2` | `discard_empty_track` | 650 | 7 | violates `Progress` |
| `CV-3` | `empty_before_sold` | 1,151 | 8 | violates `SoldWinsBeforeEmpty` |
| `CV-4` | `no_track_cap` (`MaxTrack = 1`) | 231 | 6 | violates `TrackBounds` |
| `CV-5` | `attack_in_opening` | 13 | 3 | violates `NoFaceInOpening` |
| `CV-6` | `stuck_opening` | 112 | 5 | violates `OpeningGuard` |

Two bounded ESBMC 9.0.3 checks (`--32`, Bitwuzla 0.9.0, each re-run with `-DREACHED` to prove non-vacuity) run via `python3 proofs/esbmc/run.py caravan`:

| Check | Proved | Time | Result |
|---|---|---:|---|
| `proofs/esbmc/caravan.cpp` | On two `CaravanTrack` values (`0..3` slots, up to `3` King/Queen modifiers each): `value <= 240`, `suit in 0..4` (`0` iff empty), `dir in 0..2` (`NONE` when `< 2` cards or equal adjacent base ranks), and exact `caravan_track_winner` sale/tie logic (`60.4`, `60.9`, `60.13`) | 3 s | holds |
| `proofs/esbmc/caravan_bet.cpp` | For arbitrary 32-bit caps purses (`total <= UINT32_MAX`), `bid <= opp_funds`, and `ante <= max_ante`: `pot == 2 * ante`, accepted bets settle, exact per-purse transfers (merchant first, carry remainder; loser pays exact ante), and refused double-settle leaves all purses unchanged (`60.2`) | 5 s | holds |

64-bit nonlinear divisions (`bid64 = uint64_t(of) * bp / 10000` and `bid / 10`) and multi-currency spending across unsorted denominations exceed ESBMC's solver budget and are covered instead by boundary and unit tests in `caravan_bet_currencies_and_payout`. Full-game move legality, phase transitions, and termination across up to `24`-card tracks and `272`-card decks are covered by `Caravan.tla` and the 10,000-game plain Rust oracle (`caravan_oracle_ten_thousand_games`).

## What was turned down and why

- **Heap containers (`std::vector`):** risk fragmentation on the console and complicate fixed-size saves and bounds proofs.
- **Floating-point math:** the EE FPU rounds towards zero while PCs round to nearest; integer math guarantees identical results everywhere.
- **Cached direction and suit fields:** easy to leave stale after Jack or Joker removes the last or second-to-last card.
- **Unbounded track or modifier arrays:** unbounded memory and unbounded King doubling overflow.
- **Stack move-list buffer:** risks either truncating legal moves or overflowing the EE stack.
- **Multi-ply minimax:** adds large branching cost and obscures the spec's skill-scaled noise and attack behavior.

## Open choices (not settled by the notes)

The NVForever notes left eight edge cases open. Each was posted on issue #6 and accepted as a provisional choice so somebody who knows the original better can find all eight in one place:

1. **Open — Asymmetric opening when one side discards** (`60.3`): the opponent lays the first card (from the notes' picture of the game); while either side has an empty track, Discard Track and face cards stay disabled, and a side with all 3 tracks filled may play numbered or Ace cards onto its own tracks (drawing 1) or discard and draw. Contract War begins permanently once all 6 tracks are non-empty.
2. **Open — Queen on a 1-card track and equal adjacent ranks after Jack or Joker** (`60.4`, `60.6`): direction is `NONE` (either direction allowed, repeating the last rank still forbidden). A Queen on a 1-card track sets the suit and leaves direction `NONE`. Multiple Queens flip direction once each and the latest sets the suit.
3. **Open — Direction and repeat-rank checks with Kings** (`60.4`, `60.7`): use printed base ranks (`1..10`); Kings affect value only.
4. **Open — Joker on an Ace with Queens present** (`60.8`): compares printed suits (`base.suit == target.base.suit`), removing every other numbered or Ace card of that suit across all 6 tracks while keeping the target Ace.
5. **Open — Fixed capacity limits** (`60.13`, project rules not in the notes): `CARAVAN_MAX_MODS = 3` attached face cards per base card (Queen, King, or Joker refused at 3; Jack stays allowed because it removes the slot), `CARAVAN_MAX_TRACK_CARDS = 24` base cards per track (a busted caravan over `26` can keep growing past `17`, so `24` is a project limit rather than a consequence of the notes), and `CARAVAN_MAX_DECK = 272`. When every caravan and card reaches its limit, the active side including the opponent AI can still discard.
6. **Open — Final-card win vs out-of-cards** (`60.9`): check 3-track sale first; out-of-cards loss applies only if the game did not end by sale.
7. **Open — Low-numbered decks and broke player vs positive bid** (`60.1`, `60.2`): decks validate `30..272` valid cards with unique non-zero forms (too few numbered cards loses cleanly by running out of cards); Accept requires `ante > 0` or `bid == 0`.
8. **Open — Results record** (`60.2`): `winnings` and `biggest_ante` store net `ante` won, matching the §7 observation `18, 0, 1/0, 18` for ante 18 and pot 36.
