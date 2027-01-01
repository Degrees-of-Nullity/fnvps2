// For tests/stream.rs: a stream with its queue at the disc.
#include "stream.h"

struct Speaker {
    alignas(64) uint8_t stage[STREAM_STAGE];
    uint8_t beyond[64]; // must stay as it is
    Stream s;
    Reads q;
};
struct SpeakerFacts {
    uint32_t active, begun, reading, read, sent, heard, held, lost, failed, least;
    float time, mouth;
};

extern "C" {
Speaker *st_new() {
    Speaker *p = new Speaker{};
    p->s.stage = p->stage, p->s.piece = STREAM_PIECE, p->s.ring = STREAM_RING;
    for (uint8_t &b : p->beyond) b = 0xa5;
    return p;
}
// Whether nothing was written behind the stage.
bool st_end(Speaker *p) {
    bool whole = true;
    for (uint8_t b : p->beyond) whole &= b == 0xa5;
    delete p;
    return whole;
}
const char *st_check(const SpeechHeader *f, uint32_t bytes_read, uint32_t file_bytes) { return speech_check(f, bytes_read, file_bytes); }
void st_play(Speaker *p, uint32_t number, uint32_t sector, uint32_t sectors) { stream_play(p->s, number, sector, sectors); }
void st_stop(Speaker *p) { stream_stop(p->s); }
void st_turn(Speaker *p) { stream_turn(p->s, p->q, 0); }
uint32_t st_order(Speaker *p, StreamSet *set, uint8_t *data, uint32_t *to) { return stream_order(p->s, *set, data, *to); }
float st_left(Speaker *p) { return stream_left(p->s); }
void st_sent(Speaker *p) { stream_sent(p->s); }
void st_answer(Speaker *p, uint32_t at, float since) { stream_answer(p->s, at, since); }
void st_facts(const Speaker *p, SpeakerFacts *f) {
    const Stream &s = p->s;
    *f = {s.active, s.begun, s.reading, s.read, s.sent, s.heard, s.held, s.lost, s.failed, s.least, stream_time(s), stream_mouth(s)};
}
bool st_next(Speaker *p, Read *r) { return reads_next(p->q, *r); }
void st_ended(Speaker *p, bool good) { reads_ended(p->q, good); }
void st_file(Speaker *p, uint32_t sector, uint32_t sectors, uint8_t *to) { reads_ask(p->q, READ_FILE, {sector, sectors, to}); }
bool st_file_drop(Speaker *p) { return reads_drop(p->q, READ_FILE); }
int st_file_result(Speaker *p) { return reads_result(p->q, READ_FILE); }
}
