// A spoken line, or music, on its way from the disc to the SPU2, as a state machine without hardware.
//
//   disc --(a piece)--> stage --(a part with each order)--> ring in SPU2 memory --> voice
//
// The voice goes round in the ring. A part is written only where the voice has been already, and where the
// voice would come to a part that is not there yet it is held (pitch 0) until the part has come. The laws are
// in docs/invariants.md, 8; the file is described in format/speech.md.
#pragma once
#include "reads.h"

constexpr uint32_t STREAM_PIECE = 8 * STREAM_PART;        // bytes of sound read at a time: each read is a way of the drive, there and back
constexpr uint32_t STREAM_STAGE = STREAM_PIECE + SECTOR;  // sound does not begin with a sector
constexpr uint32_t MUSIC_PIECE = 8 * STREAM_PART, MUSIC_STAGE = MUSIC_PIECE + SECTOR;
constexpr uint32_t MUSIC_SLOTS = 4, MUSIC_RING_STAGE = MUSIC_SLOTS * MUSIC_STAGE;
constexpr float STREAM_GUARD = 0.2f;                      // seconds; an order is due more often than that
constexpr uint32_t STREAM_RATE = 32000;                   // samples a second at most: a part lasts longer than the guard
constexpr uint32_t MOUTHS = 30;                           // values a second
static_assert(STREAM_PART / 16 * 28 > STREAM_GUARD * STREAM_RATE);
static_assert(MUSIC_PIECE / 16 * 28 > (READ_PATIENCE + 1) * STREAM_RATE); // a piece lasts longer than one waits for the next, or the music runs dry

struct SpeechHeader {
    char magic[4]; // SPCH
    uint32_t version, clips, table; // table: sectors of this and the numbers after it
};
struct ClipHead {
    uint32_t number, samples, bytes;
    uint16_t rate, mouths;
};
static_assert(sizeof(SpeechHeader) == 16 && sizeof(ClipHead) == 16);
constexpr uint32_t MOST_MOUTHS = SECTOR - sizeof(ClipHead);
// `file`: the first `header.table` sectors. Null when it can be used.
const char *speech_check(const SpeechHeader *file, uint32_t bytes_read, uint32_t file_bytes);

struct Stream {
    // Set once: `slots` (0 or 1: one slot) * (`piece` + SECTOR) bytes at a multiple of 64; how much is read at a time, and how long the ring is.
    uint8_t *stage;
    uint32_t piece, ring, slots;
    bool loops; // comes round without end: its sound is a whole number of pieces, and what is counted below goes on beyond its length
    // The line.
    uint32_t sector, sectors, first; // first: where the sound begins in the clip
    uint32_t from;                   // bytes of the sound that are left out
    ClipHead head;
    uint8_t mouth[MOST_MOUTHS];
    // Bytes of its sound: read from the disc, given to the SPU2, played.
    uint32_t read, sent, heard, staged; // staged: where in the active slot the byte `sent` lies
    uint32_t read_slot, write_slot, filled, slot_pos;
    uint32_t slot_off[MUSIC_SLOTS], slot_len[MUSIC_SLOTS];
    bool active, known, begun;          // a line is wanted; its head has been read; the voice was started
    bool still;                         // the voice has been held since the last answer
    bool stop;                          // the voice has to be stopped
    bool reading, stale;                // a read is on its way; it is for a line that is no longer wanted
    struct {
        uint32_t bytes;
        bool start, stop, held;
    } order;                            // the last one made
    // For the report.
    uint32_t held, lost, failed;        // orders that held the voice; lines cut by too few orders; lines that could not be read
    uint32_t least;                     // bytes ahead of the voice at the worst moment since the first piece was given
};

// `sector`: on the disc. A line that is spoken is replaced. `from`: a multiple of the ring.
void stream_play(Stream &s, uint32_t number, uint32_t sector, uint32_t sectors, uint32_t from = 0);
void stream_stop(Stream &s);
void stream_after_film(Stream &s, Reads &q, int who);
// Takes what was read and asks for more when `allow_ask` is true (otherwise drops an unstarted queued read). Returns true if deferred.
bool stream_turn(Stream &s, Reads &q, int who, bool allow_ask = true);
// What goes to the driver. Returns how many bytes of `data` (STREAM_PART) go to the byte `to` of the ring.
// `data` null: somebody else's go with this order. `rests`: it stands still where it is.
uint32_t stream_order(Stream &s, StreamSet &set, uint8_t *data, uint32_t &to, bool rests = false);
// The order was taken: another can be made once it is answered.
void stream_sent(Stream &s);
// `at`: the driver's answer. `since`: seconds since the answer before.
void stream_answer(Stream &s, uint32_t at, float since);

float stream_time(const Stream &s);  // seconds heard
float stream_mouth(const Stream &s); // 0 to 1
// Seconds of the line that are still to be heard (docs/invariants.md, 39.3): nothing while none runs; STREAM_WHOLE while its length is not known yet, or its sound comes round.
constexpr float STREAM_WHOLE = 1.0e9f;
float stream_left(const Stream &s);
