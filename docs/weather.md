# Weather: the design

This page describes the pure rules engine for regional weather, time-of-day blending, transitions, story overrides, haze/fog interpolation, and save state in `runtime/core/weather.h` and `runtime/core/weather.cpp`. The rules follow `third_party/NVForever/docs/spec-notes/world.md` (part 6), `current-weather-percent.md`, `jip-records-7.md` (part 4), and `jip-world-12.md` (part 1), written from scratch without reading NVForever's program code. No place names from the game appear here.

The engine's renderer, sky dome (law `10.50`), outdoor haze (`runtime/core/haze.h`), and save format (`format/save.md`) are **not** changed in this step; this page defines the pure rules and what the converter must eventually hand over.

## 1. What the converter hands over

All records are flat, fixed-size plain data with `alignof <= 4` so layouts match on 32-bit PS2 EE and 64-bit PC (checked with `static_assert`). No heap memory is allocated at runtime.

| Data | Layout | Purpose |
|---|---|---|
| `WeatherPoint` | `float x, y;` (8 B) | One polygon vertex in world units |
| `WeatherRegion` | `Form form; Form worldspace; uint16_t priority; uint8_t flags; uint8_t entry_count; uint16_t point_offset; uint16_t point_count; uint16_t entry_offset; uint16_t pad;` (16 B) | Overriding region (`RDAT` type 3, bit 0 = override) and its outline slice |
| `WeatherEntry` | `Form weather; Form global; int32_t chance;` (8 B) | One `WLST`/`RDWT` list entry |
| `WeatherClimate` | `Form form; uint8_t sunrise_begin; uint8_t sunrise_end; uint8_t sunset_begin; uint8_t sunset_end; uint8_t volatility; uint8_t entry_count; uint16_t entry_offset; uint16_t pad;` (12 B) | Worldspace climate (`CLMT`); times are 10-minute units (`value / 6.0` hours) |
| `WeatherDef` | `Form form; uint8_t trans_delta; uint8_t sun_glare; uint8_t flags; uint8_t has_six_times; uint8_t pad[2]; float fog_day_near, fog_day_far, fog_night_near, fog_night_far, fog_day_power, fog_night_power; uint8_t sky_upper[6][3], sky_lower[6][3], horizon[6][3], fog[6][3], ambient[6][3], sunlight[6][3];` (140 B) | One `WTHR` record: fade byte, classification bits (`1` Pleasant, `2` Cloudy, `4` Rainy, `8` Snow), fog ranges/powers, and 6-time RGB colors |
| `WeatherBlendSnap` | `float sky_upper[3], sky_lower[3], horizon[3], fog[3], ambient[3], sunlight[3], fog_near, fog_far, fog_power, sun_glare; uint8_t has_fog, valid, pad[2];` (92 B) | Exact shown blended values captured when interrupting a mid-fade toward a third sky |
| `WeatherSave` | `Form current, prev, last_list_pick, sampled_region; int16_t sampled_cell_x, sampled_cell_y; float fade, override_seconds, last_hour; uint32_t rng_lo, rng_hi; uint8_t held, script_active, has_sample, pad; int32_t last_hour_int; WeatherBlendSnap snap;` (132 B) | Exact save/load snapshot inside the save file (including any in-progress blended start) |

### Static table size budget (base game scale)

Based on the spec notes (~31 regions with weather blocks, ~98 weather records across base + DLC, ~20 climates, and typical 4–16 outline vertices per region):

| Table | Estimate | Bytes |
|---|---|---|
| `WeatherDef` (98 weathers) | 98 × 140 B | **13,720 B** |
| `WeatherClimate` (20 climates) | 20 × 12 B | **240 B** |
| `WeatherRegion` (31 regions) | 31 × 16 B | **496 B** |
| `WeatherEntry` (~120 list entries) | 120 × 8 B | **960 B** |
| `WeatherPoint` (~400 vertices) | 400 × 8 B | **3,200 B** |
| `WeatherState` / `WeatherSave` | 1 instance | **140 B / 132 B** |
| **Total main RAM overhead** | — | **~18.8 KiB** |

On the PlayStation 2's 32 MiB RAM, 18.8 KiB is negligible.

## 2. How a fade fits inside 4 MiB of PS2 video memory

`docs/opening.md` records that the current outdoor sky uses two 256 × 128 pictures (dome + clouds) plus 84 triangles, totaling **130 KiB** (16-bit textures = 128 KiB + ~2 KiB geometry).

A naive double-buffered sky holding two full 32-bit skies at once would take `2 × 256 KiB = 512 KiB` (12.5% of the GS's 4,096 KiB VRAM). To keep the fade cheap on PS2:

1. **Same textures (most desert transitions):** re-tint the existing sky dome, clouds, horizon band, and haze color linearly using `WTHR NAM0`/`PNAM` colors blended by `fade`. Extra VRAM cost: **0 KiB**.
2. **Different textures (crossing between distinct sky sets):** allocate **one transient 128 KiB swap slot** (or **66 KiB** when stored as 8-bit paletted `PSMT8` + 1 KiB CLUT) only for the duration of the fade:
   - Outgoing sky stays in Slot A (128 KiB).
   - Incoming sky streams into Slot B (128 KiB) before `fade` advances past `0`.
   - Both layers draw in one extra dome pass (84 triangles) using GS alpha blending proportional to `fade` (128 = `1.0`).
   - Once `fade >= 1.0`, Slot B becomes the active sky and Slot A is released.
   - Peak extra VRAM during a texture-changing fade: **128 KiB** (3.1% of 4 MiB VRAM; or **66 KiB** / 1.6% in 8-bit paletted mode).
3. **Worst-case total sky VRAM:** **256 KiB** (6.25% of 4 MiB VRAM) in 16-bit, well below the frame/depth buffers and terrain texture cache.

## 3. Rules summary

- **Cell-grid lookup (`64.1`):** exterior cell is `(floor(x / 4096), floor(y / 4096))`. Region polygon membership uses exact edge/vertex inclusion (`cross == 0` within segment bounds counts as **inside**) plus even-odd ray casting. Only cell crossings, start, travel/door/load, worldspace change, and coming outdoors re-sample the outline.
- **Eligibility and RNG (`64.2`):** gated entries (`global != 0 && value != 0`) take priority over ungated entries. Weighted draw uses `splitmix64` seeded in state and saved; all-zero chances fall back to uniform.
- **Fade timing (`64.3`):** target weather `trans_delta` sets duration `0.01 + 0.24 × trans_delta / 255` game hours (converted from `SetWeatherTransitionTimeOverride` real seconds at timescale 30 when active). Walking starts a fade (`fade = 0`); start, teleport, unheld doors/loads, and `ForceWeather` snap (`fade = 1, prev = 0`).
- **Interrupting a fade (`64.3`, `64.5`):** `ForceWeather`, doors, and journeys may snap. Any smooth interruption (`SetWeather`, walking across a border, `ReleaseWeatherOverride`) never jumps:
  - **Reversing back** (`A -> B`, then `A` again while unmixed): swap `prev` and `current` and flip `fade = 1 - fade` (0 extra bytes, zero jump).
  - **Turning to a third sky** (`A -> B`, then `C` mid-fade): capture the exact currently shown blended values into `WeatherBlendSnap` (92 B, saved inside `WeatherSave`), set `current = C`, and reset `fade = 0`, blending linearly from the snapshot to `C`.
- **Haze and light continuity (`64.5`):** unset fog ranges (`far <= near`) fall back to the opposite day/night range; if both are unset, fog is disabled (`has_fog = 0`). During a fade, haze color, fog near/far/power, sky colors, ambient/sunlight RGB, and sun glare linearly interpolate by `fade`. Walking never snaps haze or light from one frame to the next.
- **Indoors (`64.1`, `64.4`):** sampled outdoor list stays unchanged indoors; `IsRaining`, `IsSnowing`, and wind speed return `0`.

## 4. What was turned down, and why

- **Our own rain, snow, or sandstorm shaders:** Issue #17 specifies following the original game — no custom weather FX of our own.
- **Using `XCLR` cell region lists for membership:** observed captures show membership is determined by polygon outline sampled on cell entry, not `XCLR`.
- **Per-frame polygon membership checks:** observed captures show walking across a polygon border inside a single 4,096-unit cell keeps the sampled region until entering another cell.
- **Heap-allocated polygons or dynamic `std::vector` lists:** breaks fixed-memory layout on PS2 EE and complicates save serialization.
- **Visual-only stretched 90-second fade diverging from script progress:** adds a second fade state machine and causes scripts and visuals to disagree; on PS2 the single authoritative game fade keeps both exact and tiny.
- **Always keeping two 32-bit skies resident (512 KiB):** wastes 12.5% of the GS's 4 MiB VRAM when color-only fades need 0 extra KiB and texture swaps need at most 66–128 KiB transiently.

## 5. Open choices (not settled by the spec notes)

| Choice | What we picked | Note |
|---|---|---|
| Point on polygon edge or vertex | Counts as **inside** | Exact collinear segment check avoids floating-point flicker and agrees between fast and slow oracles. |
| Overlapping overriding regions | Highest `priority`, then lowest `Form` | Marked `[hypothesis]` in `world.md` §6. |
| Indoors `IsRaining` / `IsSnowing` / wind | Return `0` indoors | Matches observed indoor `GetWindSpeed = 0` and outdoor-only weather FX. |
| 6-time `WTHR` midnight column | Ignored (night stays flat from `sunset_end` to `sunrise_begin`) | Matches observed night sky measurements in `world.md` §6. |
| `SetWeather` / border / release during an active fade | Reverse (`fade = 1 - fade`) when returning to `prev`; snapshot mixed values (`WeatherBlendSnap`, 92 B) for a third sky | Zero-jump continuity requested by owner review on #17. |
| `ReleaseWeatherOverride` fade | Fades to `last_list_pick` using its `trans_delta` | Spec notes record instant end of hold (`o36b`) without measuring fade duration. |
| Unlisted unheld script weather on load | Replaced by the list's roll | Matches `world.md` §6 `restore_saved` rule. |
