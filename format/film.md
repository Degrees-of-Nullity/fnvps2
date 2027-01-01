# Opening film (`FILM` v3)

The opening film (`Data/Video/FNVIntro.bik`, laws `24.12` to `24.14`, `40.1` to `40.5`) lies behind the end of `LOADS.DAT`, located by four `u32` fields at offsets `56..72` of `LOADS.DAT`'s 80-byte head (`film_sector`, `film_bytes`, `film_kind`, `film_reserved`). A `film_sector` of `0` means no film is present (always `0` when `ERRANDS.DAT` is on the disc).

All integers are little-endian. Headers and the words table use standard IEEE CRC-32 (`runtime/core/crc.h`); chunk bodies use a fast 32-bit word add + rotate-left by 1 bit (`film_word_rot_sum()`, `#84`). Only version `3` is read.

## Header (sector 0 of the film, 2,048 bytes)
| Offset | Type | Field | Meaning |
|---|---|---|---|
| `0` | `[u8; 4]` | `magic` | `"FILM"` |
| `4` | `u32` | `version` | `3` |
| `8` | `u32` | `kind` | `1`: MPEG-2 I-frame video + stereo ADPCM (only supported kind; `2` retired after moving pictures passed PCSX2) |
| `12` | `u32` | `width` | `640`; multiple of `16` |
| `16` | `u32` | `height` | `336`; multiple of `16` |
| `20` | `u32` | `fps_num` | frame rate numerator (e.g. `30`) |
| `24` | `u32` | `fps_den` | frame rate denominator (e.g. `1`) |
| `28` | `u32` | `frames` | total video frames |
| `32` | `u32` | `sample_rate` | audio Hz, `<= 32000` (default `24000`) |
| `36` | `u32` | `channels` | `2` (stereo: left and right streams) |
| `40` | `u32` | `chunk_count` | number of sequential interleaved chunks |
| `44` | `u32` | `max_chunk_bytes` | upper bound of any single chunk (multiple of `2048`, `<= 768 KiB`; one `~610 KiB` piece costs `~6.9 ms` word sum + `~18.8 ms` audio/video copy in one PS2 picture, `#84`, `#88`) |
| `48` | `u32` | `total_bytes` | total bytes of header + words sectors + all chunks (`== film_bytes`) |
| `52` | `u32` | `duration_ms` | total duration in milliseconds |
| `56` | `u32` | `header_crc32` | CRC-32 of the 2,048-byte header sector with this field zero |
| `60` | `u32` | `words_sector` | `0` when there are no words; otherwise `1` (the sectors immediately behind the header) |
| `64` | `u32` | `words_bytes` | bytes of the words sectors: `0` or `ceil((32 + 264 * word_count) / 2048) * 2048` |
| `68` | `u32` | `word_count` | `0` to `64` |
| `72` | `u32` | `words_crc32` | CRC-32 of the entry bytes of the words table; `0` when there are no words |
| `76` | `u32` | `reserved` | `0` |
| `80..2048` | bytes | padding | zero |

## Words (behind the header, before the chunks)
When `word_count > 0`, its own sectors begin at sector `1` and occupy `words_bytes` bytes (a multiple of 2,048), so the chunks begin at sector `1 + words_bytes / 2048`. When `word_count == 0`, `words_sector`, `words_bytes` and `words_crc32` are zero and the chunks begin at sector `1`.

The words block has a 32-byte head and `word_count` entries of 264 bytes each (used bytes `bytes = 32 + 264 * word_count`; the rest of the last sector is zero):

| Offset | Type | Field | Meaning |
|---|---|---|---|
| `0` | `[u8; 4]` | `magic` | `"FWRD"` |
| `4` | `u32` | `version` | `1` |
| `8` | `u32` | `count` | `1` to `64`; equals `word_count` in the film header |
| `12` | `u32` | `bytes` | `32 + 264 * count` |
| `16` | `u32` | `crc32` | CRC-32 of entry bytes `[32 .. bytes]`; equals `words_crc32` in the film header |
| `20..32` | bytes | reserved | zero |

Each entry, at `32 + 264 * i`:

| Offset | Type | Field | Meaning |
|---|---|---|---|
| `0` | `u32` | `from_ms` | first millisecond of the line |
| `4` | `u32` | `to_ms` | first millisecond after the line; `from_ms < to_ms <= duration_ms` |
| `8` | `[u8; 256]` | `text` | Windows-1252 letters, 1 to 255 of them, then a `0` byte (the rest zero) |

Entries are in order and do not overlap: `from_ms[i] >= to_ms[i - 1]`. The text ends inside its 256 bytes (`text[255]` may be the ending zero, giving 255 letters). A broken or missing table means **no words**, never a broken film: playback goes on without words.

## Chunks (starting at sector 1, or after the words sectors, contiguous, zero seeks)
Each chunk starts on a 2,048-byte sector boundary and is padded with zeros to `chunk_bytes` (`<= max_chunk_bytes`, multiple of `2048`):

| Offset | Type | Field | Meaning |
|---|---|---|---|
| `0` | `[u8; 4]` | `magic` | `"FCHK"` |
| `4` | `u32` | `chunk_index` | `0..chunk_count - 1`, strictly sequential |
| `8` | `u32` | `pts_ms` | presentation start time of this chunk in ms |
| `12` | `u32` | `duration_ms` | duration covered by this chunk in ms |
| `16` | `u32` | `video_frames` | frames in this chunk |
| `20` | `u32` | `audio_left_bytes` | SPU2 ADPCM bytes for left channel (multiple of `16`) |
| `24` | `u32` | `audio_right_bytes` | SPU2 ADPCM bytes for right channel (multiple of `16`) |
| `28` | `u32` | `video_bytes` | raw video payload bytes |
| `32` | `u32` | `chunk_bytes` | total padded bytes of this chunk (multiple of `2048`) |
| `36` | `u32` | `payload_sum` | 32-bit word add + rotate-left 1 checksum of payload bytes `[64 .. 64 + audio_left + audio_right + video]` |
| `40..64` | bytes | reserved | zero (keeps payload 64-byte aligned for DMA/IPU) |

Payload layout:
1. `audio_left_bytes` of SPU2 ADPCM (16 bytes per 28 samples, continuous predictor across chunks).
2. `audio_right_bytes` of SPU2 ADPCM (16 bytes per 28 samples, continuous predictor across chunks).
3. `video_bytes`:
   - **`kind = 1`:** raw MPEG-2 4:2:0 Main Profile @ Main Level video elementary stream containing intra-only (`I`) frames. Each frame begins with `00 00 01 B3` sequence header + `sequence_extension` + `picture_header` + `picture_coding_extension` + slices; the final chunk ends with `00 00 01 B7` sequence end code.

## Playback rules (`runtime/core/film.{h,cpp}`, `proofs/tla/Film.tla`)
- Sound leads the clock; any video frame more than `100 ms` late is dropped and counted (`dropped_frames`).
- Law `24.13`: any button shows the skip hint for `3.0 s` without ending the film; while the hint is visible, `CROSS` or `START` ends playback immediately.
- Law `40.4`: the words table is checked before use (bounds, order, no overlap, text ends) and the playhead is the sound's clock. A sentence is split at spaces into parts of at most two lines of 560 dots; its parts share its time by their letters. Broken words mean no words.
- Law `40.5`: words are drawn in the 56-line black band below the 336-line picture, never on the picture and at or above line 425; the skip hint is in the band above the picture. They show whenever the "Subtitles" option is on, which it is from the start.
- On EOF, skip, or fatal read/CRC error, playback enters `FILM_DRAINING`, cancels unstarted queued reads, waits for any in-flight DVD piece to finish (`reads_drop` returning `false`), discards buffered chunks, and only then transitions to `FILM_DONE` so memory may be returned to the first room.
