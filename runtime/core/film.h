// Opening film reader, sound-lead clock, two-press skip state machine, and FILM v3 words
// (format/film.md, proofs/tla/Film.tla, laws 24.12–24.15 and 40.3–40.5).
// Knows nothing of the console: the caller drives disc reads through Reads (READ_FILE) and supplies input/time.
#pragma once
#include "reads.h"
#include "text.h"

constexpr uint32_t FILM_VERSION = 3;
constexpr uint32_t FILM_WORDS_VERSION = 1;
constexpr uint32_t FILM_MAX_WORDS = 64;
constexpr uint32_t FILM_WORD_TEXT = 256;
constexpr uint32_t FILM_WORD_ENTRY = 264;
constexpr uint32_t FILM_WORDS_HEAD = 32;
constexpr uint32_t FILM_WORD_WIDTH = 560;
constexpr uint32_t FILM_WORD_LINES = 2;
constexpr uint32_t FILM_KIND_MPEG2 = 1;
constexpr uint32_t FILM_SLOTS = 2;
constexpr uint32_t FILM_HEAD_BYTES = 64;
// ~610 KiB piece costs ~6.9 ms word sum + ~18.8 ms audio/video copy in one PS2 picture (#84, #88).
constexpr uint32_t FILM_MAX_CHUNK_BYTES = 768 * 1024;
// Bits skipped by PS2 IPU IDEC before MB 0's macroblock_type:
// 5-bit quantiser_scale_code + 1-bit extra_bit_slice + 1-bit first macroblock_address_increment.
constexpr uint32_t FILM_IDEC_SKIP_BITS = 5 + 1 + 1;
constexpr float FILM_HINT_SECONDS = 3.0f;
constexpr float FILM_LATE_SECONDS = 0.05f;     // sound leads; picture > 50 ms late is dropped and counted (#88)
constexpr float FILM_AHEAD_SECONDS = 0.05f;    // picture > 50 ms ahead of sound waits
constexpr float FILM_MAX_WAIT_SECONDS = 0.1f;  // never wait > 100 ms after last shown frame

struct FilmHeader {
    char magic[4]; // FILM
    uint32_t version, kind;
    uint32_t width, height;
    uint32_t fps_num, fps_den;
    uint32_t frames;
    uint32_t sample_rate, channels;
    uint32_t chunk_count, max_chunk_bytes;
    uint32_t total_bytes, duration_ms;
    uint32_t header_crc32;
    uint32_t words_sector, words_bytes, word_count, words_crc32, reserved;
};
static_assert(sizeof(FilmHeader) == 80);

struct FilmChunkHeader {
    char magic[4]; // FCHK
    uint32_t chunk_index;
    uint32_t pts_ms, duration_ms;
    uint32_t video_frames;
    uint32_t audio_left_bytes, audio_right_bytes;
    uint32_t video_bytes, chunk_bytes;
    uint32_t payload_crc32;
    uint32_t reserved[6];
};
static_assert(sizeof(FilmChunkHeader) == 64);

struct FilmChunkView {
    FilmChunkHeader head;
    const uint8_t *audio_left;
    const uint8_t *audio_right;
    const uint8_t *video;
};

enum FilmState : uint8_t { FILM_PLAYING, FILM_DRAINING, FILM_DONE };
enum FilmSlotState : uint8_t { FSLOT_FREE, FSLOT_QUEUED, FSLOT_READING, FSLOT_FULL, FSLOT_DECODING };
enum FilmTiming : uint8_t { FILM_SHOW = 0, FILM_DROP = 1, FILM_WAIT = 2 };
enum FilmAudioAction : uint8_t { FAUD_HOLD = 0, FAUD_START = 1, FAUD_STOP = 2 };

struct FilmAudioChan {
    uint32_t len, sent, heard;
    bool begun, stopped;
};

struct FilmAudioPlan {
    uint32_t upload_ch;
    uint32_t upload_bytes;
    FilmAudioAction act[2];
    bool hold[2];
};

struct FilmSlot {
    uint8_t *buf;
    FilmSlotState state;
    uint32_t chunk_index;
    uint32_t bytes;
};

struct FilmPlayer {
    FilmHeader head;
    uint32_t base_sector; // sector 0 of FILM container on disc (sector 1 is first chunk)
    uint32_t next_sector; // sector of next chunk to read
    uint32_t next_read;   // next chunk index to ask disc for
    uint32_t next_decode; // next chunk index decoder expects
    FilmState state;
    FilmSlot slots[FILM_SLOTS];
    int active_read_slot; // -1 if none queued/reading
    int active_dec_slot;  // -1 if none decoding
    float hint_left;      // > 0 while skip hint is visible (3.0 s)
    bool skipped;
    bool read_failed;
    bool bad_data;
    bool hint_was_up;     // mirrors Film.tla skipAllowed
    float audio_seconds;  // authoritative sound-lead clock
    float video_seconds;  // presentation time of next decoded frame
    float last_shown_s;   // wall time when the last picture was shown
    bool has_shown;
    uint32_t dropped_frames;
    uint32_t shown_frames;
    const uint8_t *words; // validated FILM v3 words block on disc, or null for no words
    uint32_t words_bytes;
};

// Fast 32-bit word add + rotate-left by 1 bit checksum for FILM chunk bodies (#84).
uint32_t film_word_rot_sum(const uint8_t *data, uint32_t bytes);

// Elementary-stream buffer with a read cursor: compacts via memmove only when a new piece needs the room (#84).
struct FilmEsBuf {
    uint8_t *buf;
    uint32_t cap;
    uint32_t pos;
    uint32_t end;
    uint32_t compacts;
};
inline uint32_t film_es_len(const FilmEsBuf &e) { return e.end - e.pos; }
inline const uint8_t *film_es_data(const FilmEsBuf &e) { return e.buf + e.pos; }
bool film_es_append(FilmEsBuf &e, const uint8_t *src, uint32_t n);
void film_es_consume(FilmEsBuf &e, uint32_t n);

// Returns 5-bit quantiser_scale_code (1..=31) when slice header holds extra_bit_slice=0 and mba_inc=1; 0 otherwise.
uint32_t film_slice_qsc(const uint8_t *slice, uint32_t slice_len);

// Null when header is valid; else static reason string. `film_bytes`: size from LOADS.DAT head.
const char *film_check_header(const uint8_t *sector0, uint32_t size, uint32_t film_bytes, FilmHeader *out);

// Null when the words table is whole and in order; else static reason string.
const char *film_check_words(const uint8_t *data, uint32_t bytes, uint32_t word_count, uint32_t duration_ms);

// Attaches a validated words block to the player; anything wrong means no words, never a broken film.
void film_set_words(FilmPlayer &fp, const uint8_t *data, uint32_t bytes);

// What is on the screen at `now_ms`: the active sentence, its active part (time shared by letters),
// and that part's at most two lines of at most FILM_WORD_WIDTH dots.
struct FilmWordShown {
    const char *text;        // the whole sentence, NUL-terminated inside its table entry
    uint32_t from_ms, to_ms; // the sentence's time
    uint32_t part_from_ms, part_to_ms; // the active part's share
    uint32_t part, parts;
    uint32_t line_count;     // 1 or 2
    Line lines[FILM_WORD_LINES]; // offsets and lengths relative to text
};
bool film_words_at_ms(const uint8_t *data, uint32_t word_count, uint32_t duration_ms, uint32_t now_ms, const Letters &font, FilmWordShown *out);
// Same for the film player, using the sound-lead clock (audio_seconds) as its time.
bool film_words_now(const FilmPlayer &fp, const Letters &font, FilmWordShown *out);
// Null when chunk is valid; fills `view` pointing inside `data`.
const char *film_check_chunk(const uint8_t *data, uint32_t size, uint32_t expected_index, uint32_t max_chunk_bytes, FilmChunkView *view);

// Initializes player over caller-owned slot buffers (each `head.max_chunk_bytes` bytes, 64-byte aligned).
void film_start(FilmPlayer &fp, const FilmHeader &head, uint32_t base_sector, uint8_t *slot0, uint8_t *slot1);

// Advances input (two-press skip law 24.13) and hint timer.
// `any_pressed`: any controller button newly pressed this frame.
// `confirm_pressed`: CROSS or START newly pressed this frame.
void film_input(FilmPlayer &fp, bool any_pressed, bool confirm_pressed, float dt);

// Pumps disc requests and draining logic against `Reads` (READ_FILE).
// Returns true once memory is safe to return (state == FILM_DONE and no active read or decode).
bool film_step_io(FilmPlayer &fp, Reads &q, bool allow_new_read = true);

// Forces transition out of FILM_PLAYING into FILM_DRAINING (dropping queued reads and full slots)
// before the caller's final drain loop (V-FILM #1, Film.tla LeaveEarly).
void film_leave(FilmPlayer &fp, Reads &q);

// Decoder handoff (FIFO chunk order):
bool film_decode_begin(FilmPlayer &fp, FilmChunkView *out);
void film_decode_end(FilmPlayer &fp);

// Audio-lead 3-way timing (#74.A, #88): > 50 ms late drops, > 50 ms ahead waits (at most 100 ms after last shown).
FilmTiming film_timing(FilmPlayer &fp, float frame_pts_s, float now_s);
bool film_should_show(FilmPlayer &fp, float frame_pts_s);
void film_audio_advance(FilmPlayer &fp, float audio_s);

// Pure stereo stream planner (#74.B, #78.2): starts both channels in one order once both have data;
// lets natural end run out without emitting stop; stops started channels once on abort.
FilmAudioPlan film_audio_plan(const FilmAudioChan ch[2], int next_ch, uint32_t stream_part, uint32_t stream_ring, bool eof, bool abort);
void film_audio_commit(FilmAudioChan ch[2], const FilmAudioPlan &plan);

// True only when safe to free/reset the region holding slot buffers.
inline bool film_memory_free(const FilmPlayer &fp) { return fp.state == FILM_DONE && fp.active_read_slot < 0 && fp.active_dec_slot < 0; }
