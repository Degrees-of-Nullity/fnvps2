// For tests/bank.rs: a bank with its mixer.
#include "around.h"
#include <string.h>

struct Shelf {
    Bank bank;
    Mixer mixer;
    Around around;
};
struct ShelfVoice {
    uint32_t address, kind;
    float left, sides[2];
};

extern "C" {
const char *bnk_open(Shelf **out, const void *file, uint32_t bytes, uint32_t size) {
    Shelf *s = new Shelf{};
    *out = s;
    mix_start(s->mixer);
    around_start(s->around);
    return bank_open(s->bank, file, bytes, size);
}
void bnk_loud(Shelf *s, float loud) { s->mixer.loud = loud; }
void bnk_end(Shelf *s) { delete s; }
const char *bnk_take(Shelf *s, uint32_t part, const void *head) { return bank_take(s->bank, part, head); }
void bnk_leave(Shelf *s) {
    mix_silence(s->mixer, s->bank.from[1]);
    bank_leave(s->bank);
    around_start(s->around);
}
// How many pointers of the bank lead to this memory, whatever they are for.
uint32_t bnk_refers(const Shelf *s, const void *from, uint32_t bytes) {
    uint32_t n = 0;
    uintptr_t p;
    for (size_t at = 0; at + sizeof p <= sizeof s->bank; at += alignof(void *)) {
        memcpy(&p, reinterpret_cast<const char *>(&s->bank) + at, sizeof p);
        n += p >= uintptr_t(from) && p < uintptr_t(from) + bytes;
    }
    return n;
}
const char *bnk_blocks(const Shelf *s, const BankTake *t, uint32_t takes, uint32_t from, const uint8_t *data, uint32_t bytes) { return bank_blocks(s->bank, t, takes, from, data, bytes); }
uint32_t bnk_surface(const Shelf *s, const float *at, const float *normal) { return bank_surface(s->bank, at, normal); }
bool bnk_play(Shelf *s, const Listener *l, const Happening *h) { return bank_play(s->bank, s->mixer, *l, *h); }
void bnk_step(Shelf *s, const Listener *l, float dt, VoicesSet *out) {
    mix_step(s->mixer, *l, dt);
    mix_order(s->mixer, nullptr, *out);
}
void bnk_air(Shelf *s, const Listener *l, float dt, bool spoken, uint32_t gone, VoicesSet *out) {
    mix_step(s->mixer, *l, dt);
    around_step(s->around, s->bank, s->mixer, *l, dt, spoken, {[](const void *who, uint32_t form) { return form != *static_cast<const uint32_t *>(who); }, &gone});
    mix_order(s->mixer, nullptr, *out);
    around_order(s->around, s->mixer, *out);
    mix_sent(s->mixer);
    around_sent(s->around);
}
void bnk_order(const Shelf *s, VoicesSet *out) { mix_order(s->mixer, nullptr, *out); }
void bnk_sent(Shelf *s) { mix_sent(s->mixer); }
void bnk_voice(const Shelf *s, int i, ShelfVoice *v) {
    const Sounding &p = s->mixer.voices[i];
    *v = {p.source.address, p.source.kind, p.left, {p.sides[0], p.sides[1]}};
}
int bnk_noise(const Happening *h, uint32_t *step) {
    Noise n;
    return noise_of(*h, *step, n) ? int(n.sound) : -1;
}
}
