// Plain C names for testing runtime/core/film.{h,cpp} against a simulated disc (Reads).
#include "film.h"
#include "style.h"

struct FilmHarness {
    Reads q;
    FilmPlayer fp;
};

struct FilmStatus {
    uint8_t state;
    uint8_t active_read_slot;
    uint8_t active_dec_slot;
    uint8_t skipped;
    uint8_t read_failed;
    uint8_t bad_data;
    uint8_t memory_free;
    uint8_t pad;
    float hint_left;
    float audio_seconds;
    float video_seconds;
    uint32_t dropped_frames;
    uint32_t shown_frames;
    uint32_t next_read;
    uint32_t next_decode;
    uint32_t next_sector;
};

struct FilmWordOut {
    const char *text;
    uint32_t from_ms, to_ms;
    uint32_t part_from_ms, part_to_ms;
    uint32_t part, parts;
    uint32_t line_count;
    Line lines[FILM_WORD_LINES];
};

struct FilmChunkOut {
    uint32_t chunk_index;
    uint32_t pts_ms;
    uint32_t duration_ms;
    uint32_t video_frames;
    uint32_t audio_left_bytes;
    uint32_t audio_right_bytes;
    uint32_t video_bytes;
    uint32_t chunk_bytes;
    const uint8_t *audio_left;
    const uint8_t *audio_right;
    const uint8_t *video;
};

extern "C" {
uint32_t core_film_idec_skip_bits() { return FILM_IDEC_SKIP_BITS; }

uint32_t core_film_word_rot_sum(const uint8_t *data, uint32_t bytes) { return film_word_rot_sum(data, bytes); }

bool core_film_es_append(FilmEsBuf *e, const uint8_t *src, uint32_t n) { return film_es_append(*e, src, n); }

void core_film_es_consume(FilmEsBuf *e, uint32_t n) { film_es_consume(*e, n); }

uint32_t core_film_slice_qsc(const uint8_t *slice, uint32_t slice_len) { return film_slice_qsc(slice, slice_len); }

const char *core_film_check_header(const uint8_t *sector0, uint32_t size, uint32_t film_bytes, FilmHeader *out) {
    return film_check_header(sector0, size, film_bytes, out);
}

const char *core_film_check_words(const uint8_t *data, uint32_t bytes, uint32_t word_count, uint32_t duration_ms) {
    return film_check_words(data, bytes, word_count, duration_ms);
}

void core_film_set_words(FilmHarness *h, const uint8_t *data, uint32_t bytes) { film_set_words(h->fp, data, bytes); }

bool core_film_words_at_ms(const uint8_t *data, uint32_t word_count, uint32_t duration_ms, uint32_t now_ms, const StyleHeader *style, FilmWordOut *out) {
    FilmWordShown s{};
    if (!film_words_at_ms(data, word_count, duration_ms, now_ms, style_small(style), out ? &s : nullptr)) return false;
    if (out) {
        out->text = s.text;
        out->from_ms = s.from_ms;
        out->to_ms = s.to_ms;
        out->part_from_ms = s.part_from_ms;
        out->part_to_ms = s.part_to_ms;
        out->part = s.part;
        out->parts = s.parts;
        out->line_count = s.line_count;
        for (uint32_t i = 0; i < FILM_WORD_LINES; ++i) out->lines[i] = s.lines[i];
    }
    return true;
}

bool core_film_words_now(const FilmHarness *h, const StyleHeader *style, FilmWordOut *out) {
    FilmWordShown s{};
    if (!film_words_now(h->fp, style_small(style), out ? &s : nullptr)) return false;
    if (out) {
        out->text = s.text;
        out->from_ms = s.from_ms;
        out->to_ms = s.to_ms;
        out->part_from_ms = s.part_from_ms;
        out->part_to_ms = s.part_to_ms;
        out->part = s.part;
        out->parts = s.parts;
        out->line_count = s.line_count;
        for (uint32_t i = 0; i < FILM_WORD_LINES; ++i) out->lines[i] = s.lines[i];
    }
    return true;
}

int32_t core_film_word_line_width(const StyleHeader *style, const char *text, uint32_t len) {
    return text_width(style_small(style), text, len);
}

const char *core_film_check_chunk(const uint8_t *data, uint32_t size, uint32_t expected_index, uint32_t max_chunk_bytes, FilmChunkOut *out) {
    FilmChunkView view{};
    const char *err = film_check_chunk(data, size, expected_index, max_chunk_bytes, out ? &view : nullptr);
    if (!err && out) {
        out->chunk_index = view.head.chunk_index;
        out->pts_ms = view.head.pts_ms;
        out->duration_ms = view.head.duration_ms;
        out->video_frames = view.head.video_frames;
        out->audio_left_bytes = view.head.audio_left_bytes;
        out->audio_right_bytes = view.head.audio_right_bytes;
        out->video_bytes = view.head.video_bytes;
        out->chunk_bytes = view.head.chunk_bytes;
        out->audio_left = view.audio_left;
        out->audio_right = view.audio_right;
        out->video = view.video;
    }
    return err;
}

FilmHarness *core_film_new(const FilmHeader *head, uint32_t base_sector, uint8_t *slot0, uint8_t *slot1) {
    auto *h = new FilmHarness{};
    film_start(h->fp, *head, base_sector, slot0, slot1);
    return h;
}

void core_film_free(FilmHarness *h) { delete h; }

void core_film_input(FilmHarness *h, bool any_pressed, bool confirm_pressed, float dt) {
    film_input(h->fp, any_pressed, confirm_pressed, dt);
}

bool core_film_step_io(FilmHarness *h, bool allow_new_read) { return film_step_io(h->fp, h->q, allow_new_read); }

bool core_film_reads_next(FilmHarness *h, Read *piece) { return reads_next(h->q, *piece); }

void core_film_reads_ended(FilmHarness *h, bool good) { reads_ended(h->q, good); }

bool core_film_decode_begin(FilmHarness *h, FilmChunkOut *out) {
    FilmChunkView view{};
    if (!film_decode_begin(h->fp, &view)) return false;
    if (out) {
        out->chunk_index = view.head.chunk_index;
        out->pts_ms = view.head.pts_ms;
        out->duration_ms = view.head.duration_ms;
        out->video_frames = view.head.video_frames;
        out->audio_left_bytes = view.head.audio_left_bytes;
        out->audio_right_bytes = view.head.audio_right_bytes;
        out->video_bytes = view.head.video_bytes;
        out->chunk_bytes = view.head.chunk_bytes;
        out->audio_left = view.audio_left;
        out->audio_right = view.audio_right;
        out->video = view.video;
    }
    return true;
}

void core_film_decode_end(FilmHarness *h) { film_decode_end(h->fp); }

void core_film_leave(FilmHarness *h) { film_leave(h->fp, h->q); }

uint8_t core_film_timing(FilmHarness *h, float frame_pts_s, float now_s) { return uint8_t(film_timing(h->fp, frame_pts_s, now_s)); }

bool core_film_should_show(FilmHarness *h, float frame_pts_s) { return film_should_show(h->fp, frame_pts_s); }

void core_film_audio_advance(FilmHarness *h, float audio_s) { film_audio_advance(h->fp, audio_s); }

FilmAudioPlan core_film_audio_plan(const FilmAudioChan *ch, int next_ch, uint32_t stream_part, uint32_t stream_ring, bool eof, bool abort) {
    return film_audio_plan(ch, next_ch, stream_part, stream_ring, eof, abort);
}

void core_film_audio_commit(FilmAudioChan *ch, const FilmAudioPlan *plan) { film_audio_commit(ch, *plan); }

void core_film_status(const FilmHarness *h, FilmStatus *out) {
    out->state = uint8_t(h->fp.state);
    out->active_read_slot = uint8_t(h->fp.active_read_slot < 0 ? 255 : h->fp.active_read_slot);
    out->active_dec_slot = uint8_t(h->fp.active_dec_slot < 0 ? 255 : h->fp.active_dec_slot);
    out->skipped = uint8_t(h->fp.skipped);
    out->read_failed = uint8_t(h->fp.read_failed);
    out->bad_data = uint8_t(h->fp.bad_data);
    out->memory_free = uint8_t(film_memory_free(h->fp));
    out->pad = 0;
    out->hint_left = h->fp.hint_left;
    out->audio_seconds = h->fp.audio_seconds;
    out->video_seconds = h->fp.video_seconds;
    out->dropped_frames = h->fp.dropped_frames;
    out->shown_frames = h->fp.shown_frames;
    out->next_read = h->fp.next_read;
    out->next_decode = h->fp.next_decode;
    out->next_sector = h->fp.next_sector;
}
}
