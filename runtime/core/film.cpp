// Opening film reader, sound-lead clock, and two-press skip state machine (format/film.md, proofs/tla/Film.tla).
#include "film.h"
#include "crc.h"

#include <string.h>

namespace {

uint32_t u32_le(const uint8_t *p) { return uint32_t(p[0]) | uint32_t(p[1]) << 8 | uint32_t(p[2]) << 16 | uint32_t(p[3]) << 24; }

bool chunk_bytes_ok(const FilmHeader &h) {
    if (h.chunk_count == 0 || h.max_chunk_bytes < FILM_HEAD_BYTES || h.max_chunk_bytes > FILM_MAX_CHUNK_BYTES || h.max_chunk_bytes % SECTOR != 0) return false;
    if (h.total_bytes < SECTOR || h.total_bytes % SECTOR != 0) return false;
    return uint64_t(SECTOR) + h.words_bytes + uint64_t(h.chunk_count) * SECTOR <= h.total_bytes;
}

void enter_draining(FilmPlayer &fp, Reads &q) {
    fp.state = FILM_DRAINING;
    for (uint32_t i = 0; i < FILM_SLOTS; ++i) {
        if (fp.slots[i].state == FSLOT_FULL) fp.slots[i].state = FSLOT_FREE;
    }
    if (fp.active_read_slot >= 0) {
        FilmSlot &s = fp.slots[fp.active_read_slot];
        if ((s.state == FSLOT_QUEUED || s.state == FSLOT_READING) && reads_drop(q, READ_FILE)) {
            s.state = FSLOT_FREE;
            fp.active_read_slot = -1;
        }
        // If reads_drop returned false, the in-flight piece is still coming; keep active_read_slot until reads_result != 0.
    }
}

} // namespace

uint32_t film_word_rot_sum(const uint8_t *data, uint32_t bytes) {
    uint32_t s = 0, i = 0;
    if ((reinterpret_cast<uintptr_t>(data) & 3u) == 0) {
        const auto *w = reinterpret_cast<const uint32_t *>(data);
        const uint32_t words = bytes >> 2;
        for (uint32_t k = 0; k < words; ++k) {
            s += w[k];
            s = (s << 1) | (s >> 31);
        }
        i = words << 2;
    } else {
        for (; i + 4 <= bytes; i += 4) {
            uint32_t v;
            memcpy(&v, data + i, 4);
            s += v;
            s = (s << 1) | (s >> 31);
        }
    }
    if (i < bytes) {
        uint32_t v = 0;
        memcpy(&v, data + i, bytes - i);
        s += v;
        s = (s << 1) | (s >> 31);
    }
    return s;
}

bool film_es_append(FilmEsBuf &e, const uint8_t *src, uint32_t n) {
    const uint32_t len = e.end - e.pos;
    if (n > e.cap - len) return false;
    if (n > e.cap - e.end) {
        memmove(e.buf, e.buf + e.pos, len);
        e.pos = 0;
        e.end = len;
        ++e.compacts;
    }
    if (n > 0) memcpy(e.buf + e.end, src, n);
    e.end += n;
    return true;
}

void film_es_consume(FilmEsBuf &e, uint32_t n) {
    e.pos += n;
    if (e.pos == e.end) {
        e.pos = 0;
        e.end = 0;
    }
}

uint32_t film_slice_qsc(const uint8_t *slice, uint32_t slice_len) {
    if (!slice || slice_len < 6) return 0;
    // Byte 4 MSB..LSB: qsc[4:0] (bits 7..3), extra_bit_slice (bit 2 = 0), first mba_inc (bit 1 = 1), first mb_type bit (bit 0).
    if ((slice[4] & 0x06u) != 0x02u) return 0;
    return (uint32_t(slice[4]) >> 3) & 0x1fu;
}

const char *film_check_header(const uint8_t *sector0, uint32_t size, uint32_t film_bytes, FilmHeader *out) {
    if (!sector0 || size < sizeof(FilmHeader) || size < SECTOR) return "film: header too short";
    if (memcmp(sector0, "FILM", 4) != 0) return "film: bad magic";
    FilmHeader h{};
    memcpy(&h.magic, sector0, 4);
    h.version = u32_le(sector0 + 4);
    h.kind = u32_le(sector0 + 8);
    h.width = u32_le(sector0 + 12);
    h.height = u32_le(sector0 + 16);
    h.fps_num = u32_le(sector0 + 20);
    h.fps_den = u32_le(sector0 + 24);
    h.frames = u32_le(sector0 + 28);
    h.sample_rate = u32_le(sector0 + 32);
    h.channels = u32_le(sector0 + 36);
    h.chunk_count = u32_le(sector0 + 40);
    h.max_chunk_bytes = u32_le(sector0 + 44);
    h.total_bytes = u32_le(sector0 + 48);
    h.duration_ms = u32_le(sector0 + 52);
    h.header_crc32 = u32_le(sector0 + 56);
    h.words_sector = u32_le(sector0 + 60);
    h.words_bytes = u32_le(sector0 + 64);
    h.word_count = u32_le(sector0 + 68);
    h.words_crc32 = u32_le(sector0 + 72);
    h.reserved = u32_le(sector0 + 76);
    if (h.version != FILM_VERSION) return "film: unsupported version";
    if (h.kind != FILM_KIND_MPEG2) return "film: unsupported kind";
    if (h.reserved != 0) return "film: non-zero reserved field";
    if (h.width == 0 || h.height == 0 || h.width > 640 || h.height > 512 || (h.width & 15) != 0 || (h.height & 15) != 0) return "film: bad dimensions";
    if (h.fps_num == 0 || h.fps_den == 0 || h.frames == 0) return "film: bad frame rate or count";
    if (h.channels != 2 || h.sample_rate == 0 || h.sample_rate > 32000) return "film: bad audio format";
    if (h.word_count > FILM_MAX_WORDS) return "film: bad words count";
    if (h.word_count == 0) {
        if (h.words_sector != 0 || h.words_bytes != 0 || h.words_crc32 != 0) return "film: words without count";
    } else {
        if (h.words_sector != 1) return "film: bad words sector";
        const uint64_t used = uint64_t(FILM_WORDS_HEAD) + uint64_t(h.word_count) * FILM_WORD_ENTRY;
        const uint64_t expected = (used + SECTOR - 1) / SECTOR * SECTOR;
        if (h.words_bytes != expected) return "film: bad words bytes";
    }
    if (!chunk_bytes_ok(h)) return "film: bad chunk bounds";
    if (film_bytes != 0 && h.total_bytes > film_bytes) return "film: total_bytes exceeds LOADS.DAT";
    uint8_t copy[SECTOR];
    memcpy(copy, sector0, SECTOR);
    memset(copy + 56, 0, 4);
    if (crc32(copy, SECTOR) != h.header_crc32) return "film: bad header crc";
    if (out) *out = h;
    return nullptr;
}

const char *film_check_words(const uint8_t *data, uint32_t bytes, uint32_t word_count, uint32_t duration_ms) {
    if (!data) return "words: missing table";
    if (word_count == 0 || word_count > FILM_MAX_WORDS) return "words: bad count";
    const uint32_t used = FILM_WORDS_HEAD + word_count * FILM_WORD_ENTRY;
    if (bytes < used) return "words: table cut short";
    if (memcmp(data, "FWRD", 4) != 0) return "words: bad magic";
    if (u32_le(data + 4) != FILM_WORDS_VERSION) return "words: unsupported version";
    if (u32_le(data + 8) != word_count) return "words: count does not match";
    if (u32_le(data + 12) != used) return "words: bad used bytes";
    for (uint32_t k = 20; k < FILM_WORDS_HEAD; k += 4)
        if (u32_le(data + k) != 0) return "words: non-zero reserved field";
    if (u32_le(data + 16) != crc32(data + FILM_WORDS_HEAD, word_count * FILM_WORD_ENTRY)) return "words: bad checksum";
    uint32_t previous_to = 0;
    for (uint32_t i = 0; i < word_count; ++i) {
        const uint8_t *e = data + FILM_WORDS_HEAD + i * FILM_WORD_ENTRY;
        const uint32_t from = u32_le(e), to = u32_le(e + 4);
        if (from >= to) return "words: time out of order";
        if (to > duration_ms) return "words: time no longer than duration";
        if (i > 0 && from < previous_to) return "words: overlap";
        previous_to = to;
        const uint8_t *text = e + 8;
        uint32_t end = FILM_WORD_TEXT;
        for (uint32_t k = 0; k < FILM_WORD_TEXT; ++k) {
            if (text[k] == 0) { end = k; break; }
        }
        if (end == FILM_WORD_TEXT) return "words: text does not end";
        if (end == 0) return "words: empty text";
        for (uint32_t k = end + 1; k < FILM_WORD_TEXT; ++k)
            if (text[k] != 0) return "words: text after end";
    }
    return nullptr;
}

void film_set_words(FilmPlayer &fp, const uint8_t *data, uint32_t bytes) {
    fp.words = nullptr;
    fp.words_bytes = 0;
    if (!data || fp.head.word_count == 0 || bytes != fp.head.words_bytes) return;
    if (film_check_words(data, bytes, fp.head.word_count, fp.head.duration_ms) != nullptr) return;
    if (u32_le(data + 16) != fp.head.words_crc32) return;
    fp.words = data;
    fp.words_bytes = bytes;
}

const char *film_check_chunk(const uint8_t *data, uint32_t size, uint32_t expected_index, uint32_t max_chunk_bytes, FilmChunkView *view) {
    if (!data || size < FILM_HEAD_BYTES) return "film: chunk too short";
    if (memcmp(data, "FCHK", 4) != 0) return "film: bad chunk magic";
    FilmChunkHeader h{};
    memcpy(&h.magic, data, 4);
    h.chunk_index = u32_le(data + 4);
    h.pts_ms = u32_le(data + 8);
    h.duration_ms = u32_le(data + 12);
    h.video_frames = u32_le(data + 16);
    h.audio_left_bytes = u32_le(data + 20);
    h.audio_right_bytes = u32_le(data + 24);
    h.video_bytes = u32_le(data + 28);
    h.chunk_bytes = u32_le(data + 32);
    h.payload_crc32 = u32_le(data + 36);
    if (h.chunk_index != expected_index) return "film: chunk out of order";
    if (h.chunk_bytes < FILM_HEAD_BYTES || h.chunk_bytes % SECTOR != 0 || h.chunk_bytes > max_chunk_bytes || h.chunk_bytes > size) return "film: bad chunk size";
    if ((h.audio_left_bytes & 15) != 0 || (h.audio_right_bytes & 15) != 0) return "film: unaligned audio";
    const uint64_t payload = uint64_t(h.audio_left_bytes) + h.audio_right_bytes + h.video_bytes;
    if (FILM_HEAD_BYTES + payload > h.chunk_bytes) return "film: payload exceeds chunk";
    if (film_word_rot_sum(data + FILM_HEAD_BYTES, uint32_t(payload)) != h.payload_crc32) return "film: bad chunk sum";
    if (view) {
        view->head = h;
        view->audio_left = data + FILM_HEAD_BYTES;
        view->audio_right = view->audio_left + h.audio_left_bytes;
        view->video = view->audio_right + h.audio_right_bytes;
    }
    return nullptr;
}

namespace {

struct WordPart { uint32_t start, len; };

uint32_t word_text_len(const char *text) {
    uint32_t len = 0;
    while (len < FILM_WORD_TEXT && text[len] != 0) ++len;
    return len;
}

uint32_t word_lines(const Letters &font, const char *text, uint32_t len, Line *out, uint32_t most) {
    char buf[FILM_WORD_TEXT];
    memcpy(buf, text, len);
    buf[len] = 0;
    return text_break(font, buf, int(FILM_WORD_WIDTH), out, most);
}

uint32_t word_parts(const Letters &font, const char *text, uint32_t len, WordPart *out, uint32_t most) {
    uint32_t pos = 0, count = 0;
    while (pos < len && count < most) {
        while (pos < len && text[pos] == ' ') ++pos;
        if (pos >= len) break;
        uint32_t best_end = 0, i = pos;
        while (i < len) {
            while (i < len && text[i] != ' ') ++i;
            const uint32_t candidate = i;
            Line tmp[FILM_WORD_LINES];
            if (word_lines(font, text + pos, candidate - pos, tmp, FILM_WORD_LINES) <= FILM_WORD_LINES) {
                best_end = candidate;
            } else {
                break;
            }
            while (i < len && text[i] == ' ') ++i;
            if (i >= len) break;
        }
        if (best_end == 0) {
            // One word longer than two lines: only then may a part end inside a word.
            char buf[FILM_WORD_TEXT];
            const uint32_t rest = len - pos;
            memcpy(buf, text + pos, rest);
            buf[rest] = 0;
            Line all[FILM_WORD_TEXT];
            const uint32_t n = text_break(font, buf, int(FILM_WORD_WIDTH), all, FILM_WORD_TEXT);
            uint32_t end = 1;
            if (n >= FILM_WORD_LINES) end = all[1].start + all[1].length;
            else if (n == 1) end = all[0].start + all[0].length;
            if (end == 0) end = 1;
            best_end = pos + (end < len - pos ? end : len - pos);
        }
        out[count++] = {pos, best_end - pos};
        pos = best_end;
    }
    if (count == 0 && len > 0) out[count++] = {0, len};
    return count;
}

} // namespace

bool film_words_at_ms(const uint8_t *data, uint32_t word_count, uint32_t duration_ms, uint32_t now_ms, const Letters &font, FilmWordShown *out) {
    (void)duration_ms;
    if (!data || !out || word_count == 0 || word_count > FILM_MAX_WORDS) return false;
    for (uint32_t i = 0; i < word_count; ++i) {
        const uint8_t *e = data + FILM_WORDS_HEAD + i * FILM_WORD_ENTRY;
        const uint32_t from = u32_le(e), to = u32_le(e + 4);
        if (now_ms < from || now_ms >= to) continue;
        const char *text = reinterpret_cast<const char *>(e + 8);
        const uint32_t len = word_text_len(text);
        WordPart parts[FILM_WORD_TEXT];
        const uint32_t nparts = word_parts(font, text, len, parts, FILM_WORD_TEXT);
        uint32_t total = 0;
        for (uint32_t k = 0; k < nparts; ++k) total += parts[k].len;
        if (total == 0) return false;
        const uint32_t span = to - from;
        uint32_t active = nparts - 1, before = 0, upto = total;
        uint32_t acc = 0;
        const auto boundary = [&](uint32_t letters) { return from + uint32_t(uint64_t(span) * letters / total); };
        for (uint32_t k = 0; k < nparts; ++k) {
            const uint32_t next = acc + parts[k].len;
            if (k + 1 == nparts || now_ms < boundary(next)) {
                active = k;
                before = acc;
                upto = next;
                break;
            }
            acc = next;
        }
        const WordPart &p = parts[active];
        Line tmp[FILM_WORD_LINES];
        const uint32_t lines = word_lines(font, text + p.start, p.len, tmp, FILM_WORD_LINES);
        if (lines == 0 || tmp[0].length == 0) return false;
        for (uint32_t k = 0; k < lines; ++k)
            if (tmp[k].length == 0) return false;
        out->text = text;
        out->from_ms = from;
        out->to_ms = to;
        out->part_from_ms = boundary(before);
        out->part_to_ms = boundary(upto);
        if (out->part_to_ms <= out->part_from_ms) out->part_to_ms = out->part_from_ms + 1;
        if (out->part_to_ms > to) out->part_to_ms = to;
        out->part = active;
        out->parts = nparts;
        out->line_count = lines > FILM_WORD_LINES ? FILM_WORD_LINES : lines;
        for (uint32_t k = 0; k < out->line_count; ++k)
            out->lines[k] = {p.start + tmp[k].start, tmp[k].length};
        return true;
    }
    return false;
}

bool film_words_now(const FilmPlayer &fp, const Letters &font, FilmWordShown *out) {
    if (!fp.words) return false;
    double ms = double(fp.audio_seconds) * 1000.0;
    uint32_t now_ms = 0;
    if (ms >= 4294967295.0) now_ms = 0xffffffffu;
    else if (ms > 0.0) now_ms = uint32_t(ms);
    return film_words_at_ms(fp.words, fp.head.word_count, fp.head.duration_ms, now_ms, font, out);
}

void film_start(FilmPlayer &fp, const FilmHeader &head, uint32_t base_sector, uint8_t *slot0, uint8_t *slot1) {
    memset(&fp, 0, sizeof fp);
    fp.head = head;
    fp.base_sector = base_sector;
    fp.next_sector = base_sector + 1 + head.words_bytes / SECTOR;
    fp.slots[0] = {slot0, FSLOT_FREE, 0, 0};
    fp.slots[1] = {slot1, FSLOT_FREE, 0, 0};
    fp.active_read_slot = -1;
    fp.active_dec_slot = -1;
    fp.hint_was_up = true;
    fp.state = FILM_PLAYING;
}

void film_input(FilmPlayer &fp, bool any_pressed, bool confirm_pressed, float dt) {
    if (fp.state != FILM_PLAYING) return;
    if (fp.hint_left > 0.0f) {
        if (confirm_pressed) {
            fp.skipped = true;
            fp.hint_was_up = true;
            fp.state = FILM_DRAINING;
            return;
        }
        fp.hint_left -= dt;
        if (fp.hint_left < 0.0f) fp.hint_left = 0.0f;
    } else if (any_pressed) {
        // First press shows the hint for 3 s; never skips on the first press (law 24.13).
        fp.hint_left = FILM_HINT_SECONDS;
    }
}

bool film_step_io(FilmPlayer &fp, Reads &q, bool allow_new_read) {
    if (fp.state == FILM_DONE) return true;

    // 1. Track active disc read state.
    if (fp.active_read_slot >= 0) {
        FilmSlot &s = fp.slots[fp.active_read_slot];
        if (q.now == READ_FILE + 1 && s.state == FSLOT_QUEUED) s.state = FSLOT_READING;
        if (const int res = reads_result(q, READ_FILE)) {
            if (res > 0 && fp.state == FILM_PLAYING) {
                if (s.bytes == 0) {
                    // Header sector of the chunk arrived: validate chunk_bytes and read the remaining sectors if needed.
                    if (memcmp(s.buf, "FCHK", 4) != 0) {
                        fp.bad_data = true;
                        s.state = FSLOT_FREE;
                        fp.active_read_slot = -1;
                        enter_draining(fp, q);
                    } else {
                        const uint32_t total = u32_le(s.buf + 32);
                        const uint32_t file_sectors = fp.head.total_bytes / SECTOR;
                        const uint32_t rel_sector = fp.next_sector - fp.base_sector;
                        if (total < SECTOR || total % SECTOR != 0 || total > fp.head.max_chunk_bytes ||
                            rel_sector >= file_sectors || total / SECTOR > file_sectors - rel_sector) {
                            fp.bad_data = true;
                            s.state = FSLOT_FREE;
                            fp.active_read_slot = -1;
                            enter_draining(fp, q);
                        } else {
                            s.bytes = total;
                            const uint32_t rest = total / SECTOR - 1;
                            if (rest == 0) {
                                s.state = FSLOT_FULL;
                                fp.active_read_slot = -1;
                                ++fp.next_sector;
                            } else {
                                s.state = FSLOT_QUEUED;
                                reads_ask(q, READ_FILE, {fp.next_sector + 1, rest, s.buf + SECTOR});
                                fp.next_sector += 1 + rest;
                            }
                        }
                    }
                } else {
                    s.state = FSLOT_FULL;
                    fp.active_read_slot = -1;
                }
            } else {
                // Failed read, or discarded after entering FILM_DRAINING.
                if (res < 0 && fp.state == FILM_PLAYING) fp.read_failed = true;
                s.state = FSLOT_FREE;
                fp.active_read_slot = -1;
                if (res < 0) enter_draining(fp, q);
            }
        }
    }

    // 2. If draining (skip, EOF, or read error), cancel queued reads and discard full slots.
    if (fp.state == FILM_DRAINING) {
        enter_draining(fp, q);
        if (fp.active_read_slot < 0 && fp.active_dec_slot < 0) {
            fp.state = FILM_DONE;
            return true;
        }
        return false;
    }

    // 3. Otherwise, ask for the next chunk header sector into a free slot.
    if (allow_new_read && fp.active_read_slot < 0 && fp.next_read < fp.head.chunk_count) {
        for (uint32_t i = 0; i < FILM_SLOTS; ++i) {
            if (fp.slots[i].state != FSLOT_FREE) continue;
            fp.slots[i].state = FSLOT_QUEUED;
            fp.slots[i].chunk_index = fp.next_read++;
            fp.slots[i].bytes = 0;
            fp.active_read_slot = int(i);
            reads_ask(q, READ_FILE, {fp.next_sector, 1, fp.slots[i].buf});
            break;
        }
    }
    return false;
}

void film_leave(FilmPlayer &fp, Reads &q) {
    if (fp.state == FILM_DONE) return;
    enter_draining(fp, q);
    if (fp.active_read_slot < 0 && fp.active_dec_slot < 0) fp.state = FILM_DONE;
}

bool film_decode_begin(FilmPlayer &fp, FilmChunkView *out) {
    if (fp.state != FILM_PLAYING || fp.active_dec_slot >= 0) return false;
    for (uint32_t i = 0; i < FILM_SLOTS; ++i) {
        FilmSlot &s = fp.slots[i];
        if (s.state != FSLOT_FULL || s.chunk_index != fp.next_decode) continue;
        if (film_check_chunk(s.buf, s.bytes, fp.next_decode, fp.head.max_chunk_bytes, out) != nullptr) {
            fp.bad_data = true;
            s.state = FSLOT_FREE;
            fp.state = FILM_DRAINING;
            return false;
        }
        s.state = FSLOT_DECODING;
        fp.active_dec_slot = int(i);
        return true;
    }
    return false;
}

void film_decode_end(FilmPlayer &fp) {
    if (fp.active_dec_slot < 0) return;
    fp.slots[fp.active_dec_slot].state = FSLOT_FREE;
    fp.active_dec_slot = -1;
    ++fp.next_decode;
    if (fp.state == FILM_PLAYING && fp.next_decode >= fp.head.chunk_count) fp.state = FILM_DRAINING;
}

FilmTiming film_timing(FilmPlayer &fp, float frame_pts_s, float now_s) {
    if (fp.audio_seconds - frame_pts_s > FILM_LATE_SECONDS) {
        ++fp.dropped_frames;
        return FILM_DROP;
    }
    if (frame_pts_s - fp.audio_seconds > FILM_AHEAD_SECONDS && fp.has_shown && now_s - fp.last_shown_s < FILM_MAX_WAIT_SECONDS) return FILM_WAIT;
    ++fp.shown_frames;
    fp.video_seconds = frame_pts_s;
    fp.last_shown_s = now_s;
    fp.has_shown = true;
    return FILM_SHOW;
}

bool film_should_show(FilmPlayer &fp, float frame_pts_s) {
    return film_timing(fp, frame_pts_s, fp.audio_seconds) != FILM_DROP;
}

void film_audio_advance(FilmPlayer &fp, float audio_s) {
    if (audio_s > fp.audio_seconds) fp.audio_seconds = audio_s;
}

FilmAudioPlan film_audio_plan(const FilmAudioChan ch[2], int next_ch, uint32_t stream_part, uint32_t stream_ring, bool eof, bool abort) {
    FilmAudioPlan plan{};
    uint32_t idx = uint32_t(next_ch & 1);
    if (!abort) {
        if (!ch[0].begun && ch[0].sent == 0 && (ch[0].len >= 64 || (eof && ch[0].len >= 16))) idx = 0;
        else if (!ch[1].begun && ch[1].sent == 0 && (ch[1].len >= 64 || (eof && ch[1].len >= 16))) idx = 1;
        const FilmAudioChan &up = ch[idx];
        const uint32_t to = up.sent % stream_ring;
        const uint32_t room = stream_ring - to;
        const uint32_t cap = stream_part < room ? stream_part : room;
        // Keep SPU2 uploads 64-byte aligned and strictly inside STREAM_RING so wrap lands on to + bytes == STREAM_RING.
        uint32_t bytes = (up.len < cap ? up.len : cap) & ~63u;
        if (bytes == 0 && eof && up.len >= 16) bytes = (up.len < cap ? up.len : cap) & ~15u;
        if (bytes > 0 && up.sent + bytes <= up.heard + stream_ring) {
            plan.upload_ch = idx;
            plan.upload_bytes = bytes;
        }
    }
    uint32_t end[2] = {ch[0].sent, ch[1].sent};
    if (plan.upload_bytes > 0) end[plan.upload_ch] += plan.upload_bytes;
    const bool start_both = !abort && !ch[0].begun && !ch[1].begun && !ch[0].stopped && !ch[1].stopped && end[0] > 0 && end[1] > 0;
    for (int i = 0; i < 2; ++i) {
        if (start_both) plan.act[i] = FAUD_START;
        else if (abort && ch[i].begun && !ch[i].stopped) plan.act[i] = FAUD_STOP;
        else plan.act[i] = FAUD_HOLD;
        plan.hold[i] = !start_both && (end[i] <= ch[i].heard || (eof && ch[i].len == 0 && ch[i].heard >= ch[i].sent));
    }
    return plan;
}

void film_audio_commit(FilmAudioChan ch[2], const FilmAudioPlan &plan) {
    if (plan.upload_bytes > 0) {
        ch[plan.upload_ch].len -= plan.upload_bytes;
        ch[plan.upload_ch].sent += plan.upload_bytes;
    }
    for (int i = 0; i < 2; ++i) {
        if (plan.act[i] == FAUD_START) ch[i].begun = true;
        else if (plan.act[i] == FAUD_STOP) {
            ch[i].begun = false;
            ch[i].stopped = true;
        }
    }
}
