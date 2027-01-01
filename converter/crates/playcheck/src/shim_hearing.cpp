// What a game that is played on the PC sounds like: its bank and mixer, as `ee/sound.cpp` has them.
#include "playing.h"

#include <math.h>
#include <string.h>

struct Hearing {
    Bank bank;
    Mixer mixer;
    Around around;
    int room;
    Music music;
    Reads reads;
    const uint8_t *file;
    uint8_t stage[MUSIC_STAGE];
};
struct Event { // as in hearing.rs
    uint32_t cue, what, on;
    float far;
    int32_t known, voices;
};

extern "C" {
Hearing *hearing_new() {
    Hearing *h = new Hearing();
    mix_start(h->mixer);
    around_start(h->around);
    music_start(h->music, h->stage);
    h->room = -1;
    return h;
}
void hearing_free(Hearing *h) { delete h; }
const char *hearing_open(Hearing *h, const void *file, uint32_t bytes, uint32_t size) {
    h->file = static_cast<const uint8_t *>(file);
    return bank_open(h->bank, file, bytes, size);
}
// The room's sounds have changed: which one it is now, or -1.
int hearing_room(Hearing *h, const Playing *p) {
    if (p->game.travels || h->room == p->game.number) return -1;
    mix_silence(h->mixer, h->bank.from[1]);
    bank_leave(h->bank);
    around_start(h->around);
    return h->room = p->game.number;
}
const char *hearing_take(Hearing *h, uint32_t part, const void *head) { return bank_take(h->bank, part, head); }
const char *hearing_blocks(const Hearing *h, uint32_t part, const void *head, const void *data) {
    const BankPart &p = h->bank.parts[part];
    return bank_blocks(h->bank, static_cast<const BankTake *>(head), p.takes, 0, static_cast<const uint8_t *>(data), p.bytes);
}
int hearing_step(Hearing *h, const Playing *p, float dt, bool spoken, VoicesSet *out, Event *events, uint32_t *dropped) {
    const play::Game &g = p->game;
    Listener ear{{}, g.me.yaw};
    play::head_of(g, ear.at);
    h->mixer.loud = float(g.menus.options.effects) / float(LOUDNESS);
    mix_step(h->mixer, ear, dt);
    for (int i = 0; i < g.happen_count; ++i) {
        const Happening &n = g.happens[i];
        const float d[3] = {n.at[0] - ear.at[0], n.at[1] - ear.at[1], n.at[2] - ear.at[2]};
        const uint32_t before = h->mixer.start;
        const bool known = bank_play(h->bank, h->mixer, ear, n);
        events[i] = {n.cue, n.what, n.on, n.mine ? 0.0f : sqrtf(d[0] * d[0] + d[1] * d[1] + d[2] * d[2]), known, h->mixer.start != before};
    }
    around_step(h->around, h->bank, h->mixer, ear, dt, spoken, play::things_there(g));
    mix_order(h->mixer, nullptr, *out);
    around_order(h->around, h->mixer, *out);
    mix_sent(h->mixer);
    around_sent(h->around);
    *dropped = h->mixer.dropped;
    return g.happen_count;
}
// One order of music: what is read is there at once. `at`: where its voice reads next in the ring. Returns the bytes for its byte `to`.
uint32_t hearing_music(Hearing *h, const Playing *p, float dt, bool spoken, uint32_t at, StreamSet *set, uint8_t *data, uint32_t *to, int *tune) {
    const Tunes &tunes = h->bank.music;
    const Hears here = play::music_here(p->game, spoken);
    stream_answer(h->music.stream, at, dt);
    const int wanted = music_choose(h->music, tunes, here, dt);
    reads_pass(h->reads, dt);
    music_step(h->music, tunes, here, wanted, 0, dt);
    for (;;) {
        stream_turn(h->music.stream, h->reads, READ_MUSIC);
        Read r;
        if (!reads_next(h->reads, r)) break;
        memcpy(r.to, h->file + r.sector * size_t(SECTOR), r.sectors * size_t(SECTOR));
        reads_ended(h->reads, true);
    }
    static VoicesOrder o; // without speech, which is played beside it
    o.bytes = 0;
    music_order(o, h->music, here.loud);
    stream_sent(h->music.stream);
    *set = o.stream[1];
    memcpy(data, o.data, o.bytes);
    *to = o.bytes ? o.to - MUSIC_FIRST : 0;
    *tune = h->music.level > 0.0f ? h->music.tune : -1;
    return o.bytes;
}
// How loud a line is on both sides that is spoken at `at`; `everywhere`: the same on both.
void hearing_speech(const Playing *p, const float *at, bool everywhere, float *sides) {
    Listener ear{{}, p->game.me.yaw};
    play::head_of(p->game, ear.at);
    sides[0] = sides[1] = 0.70710678f;
    if (!everywhere) loudness(ear, at, sides);
}
int hearing_line(const Playing *p, int i, uint32_t *clip, float *at) {
    const play::Heard &h = p->game.heard[i];
    *clip = h.clip;
    for (int k = 0; k < 3; ++k) at[k] = h.at[k];
    return h.kind == play::Heard::HUSH ? 2 : h.who != 0;
}
}
