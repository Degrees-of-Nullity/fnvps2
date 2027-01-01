#include "stream.h"

#include <string.h>

constexpr uint32_t BLOCK = 16, SAMPLES = 28;
constexpr uint8_t END = 1, REPEAT = 2, FIRST = 4;
static_assert(STREAM_STAGE / SECTOR <= READ_MOST, "a piece is one read");
static_assert(STREAM_RING >= STREAM_PIECE, "the stage must come empty while the voice still has a whole piece (law 8.1)");
static_assert(MUSIC_STAGE / SECTOR <= READ_MOST && MUSIC_RING >= MUSIC_PIECE + 2 * STREAM_PART && MUSIC_RING % MUSIC_PIECE == 0);
static_assert(STREAM_PIECE % STREAM_PART == 0 && MUSIC_PIECE % STREAM_PART == 0 && MUSIC_STAGE % 64 == 0 && MUSIC_SLOTS >= 1);

static uint32_t slot_count(const Stream &s) { return s.slots > 1 ? (s.slots <= MUSIC_SLOTS ? s.slots : MUSIC_SLOTS) : 1; }
static uint8_t *slot_at(const Stream &s, uint32_t index) { return s.stage + index * (s.piece + SECTOR); }

const char *speech_check(const SpeechHeader *f, uint32_t bytes_read, uint32_t file_bytes) {
    if (bytes_read < sizeof *f || memcmp(f->magic, "SPCH", 4) != 0 || f->version != 1) return "speech: not a version 1 file";
    if (f->table == 0 || f->table > bytes_read / SECTOR || f->clips >= (f->table * SECTOR - sizeof *f) / 4) return "speech: table out of range";
    const uint32_t *first = reinterpret_cast<const uint32_t *>(f + 1);
    if (first[0] != f->table || first[f->clips] > file_bytes / SECTOR) return "speech: clips out of range";
    for (uint32_t i = 0; i < f->clips; i++) if (first[i] >= first[i + 1]) return "speech: clips out of order";
    return nullptr;
}

static float bytes_a_second(const Stream &s) { return float(s.head.rate) * (float(BLOCK) / float(SAMPLES)); }

// Also how a line ends by itself, or by a fault. What was heard of it stays known.
void stream_stop(Stream &s) {
    if (s.begun) s.stop = true;
    if (s.reading) s.stale = true;
    s.active = s.known = s.begun = false;
}

void stream_after_film(Stream &s, Reads &q, int who) {
    uint8_t *const stage = s.stage;
    const uint32_t piece = s.piece, ring = s.ring, slots = s.slots;
    const bool loops = s.loops;
    const uint32_t held = s.held, lost = s.lost, failed = s.failed;
    s = {};
    s.stage = stage, s.piece = piece, s.ring = ring, s.slots = slots, s.loops = loops;
    s.held = held, s.lost = lost, s.failed = failed, s.least = ring;
    if (!reads_drop(q, who)) s.reading = s.stale = true;
}

static uint32_t in_clip(const Stream &s, uint32_t at) { return s.loops && s.head.bytes ? at % s.head.bytes : at; }
static bool last(const Stream &s, uint32_t at) { return !s.loops && at == s.head.bytes; }

void stream_play(Stream &s, uint32_t number, uint32_t sector, uint32_t sectors, uint32_t from) {
    stream_stop(s);
    s.sector = sector;
    s.sectors = sectors;
    s.head = {};
    s.head.number = number;
    s.read = s.sent = s.heard = s.staged = 0;
    s.read_slot = s.write_slot = s.filled = s.slot_pos = 0;
    memset(s.slot_off, 0, sizeof s.slot_off);
    memset(s.slot_len, 0, sizeof s.slot_len);
    s.from = from;
    s.least = s.ring;
    s.active = true;
}

static bool begin(Stream &s) {
    ClipHead h;
    memcpy(&h, s.stage, sizeof h);
    const uint32_t first = (uint32_t(sizeof h) + h.mouths + BLOCK - 1) / BLOCK * BLOCK;
    if (h.number != s.head.number || h.mouths > MOST_MOUTHS || h.rate < 4000 || h.rate > STREAM_RATE || h.bytes == 0 || h.bytes % BLOCK != 0 ||
        h.samples > h.bytes / BLOCK * SAMPLES || h.bytes > s.sectors * SECTOR - first || s.from % s.ring != 0 || s.from >= h.bytes || (s.loops && (h.bytes % s.piece != 0 || h.bytes < s.ring)))
        return false;
    memcpy(s.mouth, s.stage + sizeof h, h.mouths);
    s.head = h;
    s.first = first;
    return s.known = true;
}

bool stream_turn(Stream &s, Reads &q, int who, bool allow_ask) {
    const uint32_t n = slot_count(s);
    bool deferred = false;
    if (const int result = reads_result(q, who)) {
        s.reading = false;
        if (s.stale) {
            s.stale = false;
        } else if (const bool head = !s.known; result < 0 || (head && !begin(s))) {
            s.failed++;
            stream_stop(s);
        } else if (head && s.from) {
            s.read = s.sent = s.heard = s.from; // what came with the head is not wanted
        } else {
            const uint32_t off = head ? s.first : (s.first + in_clip(s, s.read)) % SECTOR;
            const uint32_t chunk = !s.loops && s.head.bytes - s.read < s.piece ? s.head.bytes - s.read : s.piece;
            s.slot_off[s.write_slot] = off;
            s.slot_len[s.write_slot] = chunk;
            s.write_slot = (s.write_slot + 1) % n;
            s.filled++;
            s.staged = s.slot_off[s.read_slot] + s.slot_pos;
            s.read += chunk;
        }
    }
    if (s.stale && reads_drop(q, who)) s.reading = s.stale = false;
    if (!allow_ask && s.reading && q.now != who + 1 && reads_drop(q, who)) {
        s.reading = s.stale = false;
        deferred = true;
    }
    if (!allow_ask || !s.active || s.reading || (s.known && (s.filled >= n || last(s, s.read)))) return deferred;
    const uint32_t from = s.known ? (s.first + in_clip(s, s.read)) / SECTOR : 0;
    uint32_t sectors = s.piece / SECTOR + 1;
    if (sectors > s.sectors - from) sectors = s.sectors - from;
    reads_ask(q, who, {s.sector + from, sectors, slot_at(s, s.known ? s.write_slot : 0)});
    s.reading = true;
    return deferred;
}

uint32_t stream_order(Stream &s, StreamSet &set, uint8_t *data, uint32_t &to, bool rests) {
    set = {};
    s.order = {0, false, s.stop, false};
    set.stop = s.stop;
    if (s.stop || !s.known) return 0; // a voice is not stopped and started at once
    const uint32_t in_slot = s.filled ? s.slot_len[s.read_slot] - s.slot_pos : 0;
    uint32_t bytes = in_slot < STREAM_PART ? in_slot : uint32_t(STREAM_PART), whole = 0;
    if (!data || s.sent + bytes > s.heard + s.ring) bytes = 0; // the voice has still to pass there
    if (bytes > 0) {
        to = s.sent % s.ring;
        memcpy(data, slot_at(s, s.read_slot) + s.slot_off[s.read_slot] + s.slot_pos, bytes);
        whole = (bytes + 63) & ~63u;
        memset(data + bytes, 0, whole - bytes);
        // Every mark is set here: one that is wrong would send the voice elsewhere.
        for (uint32_t i = 1; i < whole; i += BLOCK) data[i] = 0;
        if (to == 0) data[1] = FIRST;
        if (last(s, s.sent + bytes)) data[bytes - BLOCK + 1] |= END;
        else if (to + bytes == s.ring) data[bytes - BLOCK + 1] |= END | REPEAT;
    }
    s.order.bytes = bytes;
    s.order.start = !s.begun && bytes > 0;
    set.start = s.order.start;
    const uint32_t end = s.sent + bytes;
    s.order.held = rests || (!last(s, end) && float(end - s.heard) < STREAM_GUARD * bytes_a_second(s));
    set.pitch = s.order.held ? 0 : uint16_t(uint32_t(s.head.rate) * VOICES_PITCH / 48000);
    return whole;
}

void stream_sent(Stream &s) {
    if (s.order.stop) s.stop = false;
    s.sent += s.order.bytes;
    if (s.order.bytes > 0) {
        s.slot_pos += s.order.bytes;
        if (s.slot_pos >= s.slot_len[s.read_slot]) {
            s.slot_pos = 0;
            s.read_slot = (s.read_slot + 1) % slot_count(s);
            s.filled--;
        }
        s.staged = s.slot_off[s.read_slot] + s.slot_pos;
    }
    if (s.order.start) s.begun = true;
    if (s.begun && s.order.held) s.held++;
}

void stream_answer(Stream &s, uint32_t at, float since) {
    const bool still = s.still;
    s.still = s.order.held;
    // An answer about an earlier line comes before this one's voice was started, or with it; and a voice that has
    // just been started may still show where it was before.
    // `at` is just behind the ring while its last block is played.
    if (!s.begun || s.order.start || at > s.ring) return;
    const uint32_t step = (at - s.heard) % s.ring, ahead = s.sent - s.heard;
    if (last(s, s.sent)) {
        // After the end the voice goes to the start of the ring, and stays there or goes on without a sound.
        if (step >= ahead || (step == 0 && since > 0.004f && !still)) {
            s.heard = s.head.bytes;
            stream_stop(s);
            return;
        }
    } else if (step > ahead || (!still && since * bytes_a_second(s) > float(ahead + STREAM_PART))) {
        // No order for so long that the voice went round again.
        s.lost++;
        stream_stop(s);
        return;
    }
    s.heard += step;
    if (s.sent >= s.piece && !last(s, s.sent) && ahead - step < s.least) s.least = ahead - step;
}

float stream_time(const Stream &s) {
    if (s.head.rate == 0) return 0.0f;
    const uint32_t samples = in_clip(s, s.heard) / BLOCK * SAMPLES;
    return float(samples < s.head.samples ? samples : s.head.samples) / float(s.head.rate);
}

float stream_left(const Stream &s) {
    if (!s.active) return 0.0f;
    if (!s.known || s.loops) return STREAM_WHOLE;
    const float left = float(s.head.samples) / float(s.head.rate) - stream_time(s);
    return left > 0.0f ? left : 0.0f;
}

float stream_mouth(const Stream &s) {
    if (!s.begun) return 0.0f;
    const float at = stream_time(s) * float(MOUTHS);
    const uint32_t i = uint32_t(at);
    if (i >= s.head.mouths) return 0.0f;
    const float now = s.mouth[i], next = i + 1 < s.head.mouths ? s.mouth[i + 1] : 0.0f;
    return (now + (next - now) * (at - float(i))) / 255.0f;
}
