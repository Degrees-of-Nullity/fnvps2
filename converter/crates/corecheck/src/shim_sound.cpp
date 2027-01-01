// For tests/sound.rs: a fight with its ear and mixer.
#include "hear.h"

struct Stage {
    const RoomHeader *room;
    Nav nav;
    Combat c;
    Ear ear;
    Mixer mixer;
};
struct StageFacts {
    float me[3], yaw, health, down, reloading;
    int32_t shots, hits, broken, wave, flying, burst[FIGHTERS], doing[FIGHTERS];
};

extern "C" {
const char *snd_check(const SoundHeader *f, uint32_t size) { return sounds_check(f, size); }
void snd_loudness(const Listener *l, const float *at, float *sides) { loudness(*l, at, sides); }

// Without a room there is no fight: the test sets the state by hand.
Stage *snd_stage(const RoomHeader *room, int count, uint32_t random, bool safe) {
    Stage *s = new Stage{};
    s->room = room;
    s->c.random = random;
    s->c.safe = safe;
    if (room) {
        nav_build(s->nav, room);
        combat_start(s->c, room, s->nav, count);
    }
    s->c.count = count;
    ear_start(s->ear);
    mix_start(s->mixer);
    return s;
}
void snd_end(Stage *s) { delete s; }
void snd_step(Stage *s, bool bot, const Wish *wish, float dt) {
    combat_step(s->c, s->room, s->nav, bot ? combat_bot(s->c, s->room, s->nav) : Orders{*wish, false, false}, dt);
}
int snd_hear(Stage *s, Noise *out) { return hear(s->ear, s->c, out); }
int snd_noises() { return NOISES; }
void snd_facts(const Stage *s, StageFacts *f) {
    const Combat &c = s->c;
    *f = {{c.me.feet[0], c.me.feet[1], c.me.feet[2]}, c.me.yaw, c.health, c.down, c.reloading, c.shots, c.hits, c.broken, c.wave, 0, {}, {}};
    for (const Pellet &p : c.pellets) f->flying += p.life > 0.0f;
    for (int i = 0; i < FIGHTERS; i++) f->burst[i] = c.fighters[i].shots, f->doing[i] = int(c.fighters[i].doing);
}
void snd_player(Stage *s, const float *feet, bool grounded) {
    for (int i = 0; i < 3; i++) s->c.me.feet[i] = feet[i];
    s->c.me.grounded = grounded;
}
void snd_pellet(Stage *s, int slot, const float *at, const float *speed, float life, float since_hurt) {
    Pellet &p = s->c.pellets[slot];
    for (int i = 0; i < 3; i++) p.at[i] = at[i], p.speed[i] = speed[i];
    p.life = life;
    s->c.since_hurt = since_hurt;
}
void snd_mix(Stage *s, const SoundHeader *f, const Noise *n, int count, const Listener *l, bool fire, float dt, VoicesSet *out) {
    mix(s->mixer, sounds_table(f), n, count, *l, fire, dt);
    mix_order(s->mixer, sounds_table(f), *out);
}
void snd_sent(Stage *s) { mix_sent(s->mixer); }
void snd_silence(Stage *s) { mix_silence(s->mixer); }
uint32_t snd_dropped(const Stage *s) { return s->mixer.dropped; }
}
