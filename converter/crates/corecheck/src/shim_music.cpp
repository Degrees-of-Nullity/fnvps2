// For tests/music.rs: speech, music and files at one disc, and the order that the console sends.
#include "around.h"
#include <string.h>

struct Desk {
    uint8_t speech_stage[STREAM_STAGE], a[64], music_stage[MUSIC_RING_STAGE], b[64]; // a, b: must stay as they are
    Stream speech;
    Music music;
    Reads q;
    Mixer mixer;
    Tunes tunes;
    Hears here;
    int wanted;
};
struct DeskFacts {
    int32_t tune, layer, set, starved, starvings, fade_starvings, known, speaks;
    uint32_t read, sent, heard, held, lost, failed;
    float level, spoken, quiet;
};

extern "C" {
Desk *desk_new(const Spot *spots, uint32_t spot_count, const TuneSet *sets, uint32_t set_count, const Tune *tunes, uint32_t tune_count) {
    Desk *d = new Desk{};
    memset(d->a, 0xa5, sizeof d->a), memset(d->b, 0xa5, sizeof d->b);
    d->speech.stage = d->speech_stage, d->speech.piece = STREAM_PIECE, d->speech.ring = STREAM_RING;
    music_start(d->music, d->music_stage, MUSIC_SLOTS);
    mix_start(d->mixer);
    d->tunes = {spots, sets, tunes, spot_count, set_count, tune_count};
    d->wanted = -1;
    return d;
}
bool desk_end(Desk *d) {
    bool whole = true;
    for (int i = 0; i < 64; i++) whole = whole && d->a[i] == 0xa5 && d->b[i] == 0xa5;
    delete d;
    return whole;
}
const char *desk_check(const Desk *d, uint32_t bytes, uint32_t from, uint32_t sectors) { return tunes_check(d->tunes, bytes, from, sectors); }
void desk_say(Desk *d, uint32_t number, uint32_t sector, uint32_t sectors) { stream_play(d->speech, number, sector, sectors); }
void desk_file(Desk *d, uint32_t sector, uint32_t sectors, uint8_t *to) { reads_ask(d->q, READ_FILE, {sector, sectors, to}); }
int desk_file_result(Desk *d) { return reads_result(d->q, READ_FILE); }
// Once a picture.
int desk_here(Desk *d, int place, const float *at, bool fight, float loud, float seconds) {
    d->here = {place, {at[0], at[1], at[2]}, fight, d->speech.active, loud};
    return d->wanted = music_choose(d->music, d->tunes, d->here, seconds);
}
// As ee/sound.cpp does before every order.
void desk_turn(Desk *d, float seconds) {
    stream_turn(d->speech, d->q, READ_SPEECH);
    reads_pass(d->q, seconds);
    music_step(d->music, d->tunes, d->here, d->wanted, 0, seconds);
    stream_turn(d->music.stream, d->q, READ_MUSIC, d->here.place >= 0);
}
// 1 more than who the piece is for; 0: none.
int desk_next(Desk *d, Read *r) { return reads_next(d->q, *r) ? d->q.now : 0; }
void desk_ended(Desk *d, bool good) { reads_ended(d->q, good); }
void desk_order(Desk *d, float effects, VoicesOrder *o) {
    const float sides[2] = {0.6f, 0.5f};
    d->mixer.loud = effects;
    mix_order(d->mixer, nullptr, o->set);
    speech_order(*o, d->speech, sides);
    music_order(*o, d->music, d->here.loud);
    mix_sent(d->mixer);
    stream_sent(d->speech);
    stream_sent(d->music.stream);
}
void desk_answer(Desk *d, uint32_t speech, uint32_t music, float since) {
    stream_answer(d->speech, speech, since);
    stream_answer(d->music.stream, music, since);
}
// Something without end beside the listener, for the options.
void desk_sound(Desk *d) {
    Source s{};
    s.level = 0.5f, s.near = 100, s.far = 1000, s.weight = 1, s.address = SPU_FIRST, s.rate = 22050, s.length = 100;
    mix_play(d->mixer, {}, s);
}
void desk_facts(const Desk *d, DeskFacts *f) {
    const Music &m = d->music;
    *f = {m.tune, m.layer, m.set, m.starved, int32_t(m.starvings), int32_t(m.fade_starvings), m.stream.known, d->speech.active, m.stream.read, m.stream.sent, m.stream.heard, d->speech.held, d->speech.lost + m.stream.lost, d->speech.failed + m.stream.failed, m.level, m.spoken, d->q.quiet};
}
void desk_after_film(Desk *d) {
    stream_after_film(d->speech, d->q, READ_SPEECH);
    music_after_film(d->music, d->q);
    d->wanted = -1;
}
}
